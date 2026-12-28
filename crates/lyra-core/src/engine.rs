use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{watch, Notify},
    task::JoinHandle,
    time::{Instant, MissedTickBehavior},
};

use crate::{
    select_player, Lyrics, LyricsResolver, LyricsState, Playback, PlaybackSource, PlayerPreference,
    Remote, Result, Track,
};

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub players: PlayerPreference,
    pub poll_interval: Duration,
    pub retry_after: Duration,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            players: PlayerPreference::default(),
            poll_interval: Duration::from_millis(500),
            retry_after: Duration::from_secs(15),
        }
    }
}

const POLLS_THAT_READ_THE_COVER: [u32; 3] = [1, 3, 8];

#[derive(Clone)]
pub struct EngineOutput {
    pub playback: watch::Receiver<Option<Playback>>,
    pub lyrics: watch::Receiver<LyricsState>,
    pub cover: watch::Receiver<Option<Arc<[u8]>>>,
    pub remote: Remote,
}

pub struct Engine {
    sources: Vec<Arc<dyn PlaybackSource>>,
    resolver: Arc<LyricsResolver>,
    config: EngineConfig,
    playback: watch::Sender<Option<Playback>>,
    lyrics: watch::Sender<LyricsState>,
    cover: watch::Sender<Option<Arc<[u8]>>>,
    nudge: Arc<Notify>,
    last_seen: Option<Track>,
    covered: Option<(String, Track, u32)>,
    lookup: Option<Lookup>,
}

struct Lookup {
    track: Track,
    task: Option<JoinHandle<Result<Option<Lyrics>>>>,
    retry_at: Option<Instant>,
}

impl Drop for Lookup {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

impl Engine {
    pub fn new(
        sources: Vec<Arc<dyn PlaybackSource>>,
        resolver: Arc<LyricsResolver>,
        config: EngineConfig,
    ) -> (Self, EngineOutput) {
        let (playback, playback_rx) = watch::channel(None);
        let (lyrics, lyrics_rx) = watch::channel(LyricsState::Idle);
        let (cover, cover_rx) = watch::channel(None);
        let nudge = Arc::new(Notify::new());
        let remote = Remote {
            sources: sources.clone(),
            playback: playback_rx.clone(),
            nudge: nudge.clone(),
        };
        let engine = Self {
            sources,
            resolver,
            config,
            playback,
            lyrics,
            cover,
            nudge,
            last_seen: None,
            covered: None,
            lookup: None,
        };
        (engine, EngineOutput { playback: playback_rx, lyrics: lyrics_rx, cover: cover_rx, remote })
    }

    pub async fn run(mut self) {
        let mut ticks = tokio::time::interval(self.config.poll_interval);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        while !(self.playback.is_closed() && self.lyrics.is_closed()) {
            tokio::select! {
                _ = ticks.tick() => {}
                () = self.nudge.notified() => {}
            }
            self.poll().await;
        }
    }

    async fn poll(&mut self) {
        let mut candidates = Vec::new();
        for source in &self.sources {
            match source.players().await {
                Ok(players) => candidates.extend(players),
                Err(error) => tracing::warn!(source = source.id(), %error, "source failed"),
            }
        }
        let current = self.playback.borrow().as_ref().map(|p| p.player_id.clone());
        let picked = select_player(candidates, &self.config.players, current.as_deref());

        self.update_lyrics(picked.as_ref().map(|p| &p.track)).await;
        self.update_cover(picked.as_ref()).await;
        self.playback.send_if_modified(|shown| {
            let changed = *shown != picked;
            *shown = picked;
            changed
        });
    }

    async fn update_cover(&mut self, picked: Option<&Playback>) {
        let Some(player) = picked else {
            self.covered = None;
            self.show_cover(None);
            return;
        };
        let polls = match &mut self.covered {
            Some((id, track, polls))
                if *id == player.player_id && track.same_song(&player.track) =>
            {
                *polls = polls.saturating_add(1);
                *polls
            }
            covered => {
                *covered = Some((player.player_id.clone(), player.track.clone(), 0));
                0
            }
        };
        if !POLLS_THAT_READ_THE_COVER.contains(&polls) {
            return;
        }
        for source in &self.sources {
            match source.cover(&player.player_id).await {
                Ok(Some(cover)) => return self.show_cover(Some(cover.into())),
                Ok(None) => {}
                Err(error) => tracing::debug!(source = source.id(), %error, "no cover"),
            }
        }
        self.show_cover(None);
    }

    fn show_cover(&self, cover: Option<Arc<[u8]>>) {
        self.cover.send_if_modified(|shown| {
            let changed = *shown != cover;
            *shown = cover;
            changed
        });
    }

    async fn update_lyrics(&mut self, track: Option<&Track>) {
        let Some(track) = track else {
            self.last_seen = None;
            self.lookup = None;
            self.show(LyricsState::Idle);
            return;
        };

        let new_song = self.last_seen.as_ref().is_none_or(|seen| !seen.same_song(track));
        let settled = self.last_seen.as_ref().is_some_and(|seen| seen.same_recording(track));
        self.last_seen = Some(track.clone());

        if new_song {
            self.lookup = None;
            self.show(LyricsState::Searching);
        }

        let now = Instant::now();
        let up_to_date = self.lookup.as_ref().is_some_and(|lookup| {
            lookup.track.same_recording(track) && lookup.retry_at.is_none_or(|at| now < at)
        });
        if settled && !up_to_date {
            self.show(LyricsState::Searching);
            let resolver = self.resolver.clone();
            let wanted = track.clone();
            self.lookup = Some(Lookup {
                track: track.clone(),
                task: Some(tokio::spawn(async move { resolver.resolve(&wanted).await })),
                retry_at: None,
            });
        }

        self.collect_result().await;
    }

    async fn collect_result(&mut self) {
        let Some(lookup) = &mut self.lookup else { return };
        let Some(task) = lookup.task.take_if(|task| task.is_finished()) else { return };
        let state = match task.await {
            Ok(Ok(Some(lyrics))) => LyricsState::Found { lyrics },
            Ok(Ok(None)) => LyricsState::NotFound,
            Ok(Err(error)) => LyricsState::Error { message: error.to_string() },
            Err(error) => LyricsState::Error { message: format!("lookup crashed: {error}") },
        };
        if matches!(state, LyricsState::Error { .. }) {
            lookup.retry_at = Some(Instant::now() + self.config.retry_after);
        }
        self.show(state);
    }

    fn show(&self, state: LyricsState) {
        self.lyrics.send_if_modified(|shown| {
            let changed = *shown != state;
            *shown = state;
            changed
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    };

    use async_trait::async_trait;

    use super::*;
    use crate::{Command, Error, LyricsProvider, PlaybackStatus};

    #[derive(Default)]
    struct FakePlayer(Mutex<Option<Track>>);

    impl FakePlayer {
        fn play(&self, title: &str, duration_ms: u64) {
            *self.0.lock().expect("lock") = Some(Track {
                title: title.into(),
                artist: "A".into(),
                album: String::new(),
                duration_ms: Some(duration_ms),
            });
        }
    }

    #[async_trait]
    impl PlaybackSource for FakePlayer {
        fn id(&self) -> &'static str {
            "fake"
        }
        async fn players(&self) -> Result<Vec<Playback>> {
            let track = self.0.lock().expect("lock").clone();
            Ok(track
                .map(|track| Playback {
                    player_id: "spotify".into(),
                    player_name: "Spotify".into(),
                    track,
                    status: PlaybackStatus::Playing,
                    position_ms: 0,
                    rate: 1.0,
                    shuffle: None,
                    repeat: None,
                })
                .into_iter()
                .collect())
        }
        async fn cover(&self, _: &str) -> Result<Option<Vec<u8>>> {
            Ok(self.0.lock().expect("lock").as_ref().map(|t| t.title.clone().into_bytes()))
        }
        async fn control(&self, player_id: &str, command: Command) -> Result<bool> {
            if command == Command::Next {
                self.play("skipped to", 1_000);
            }
            Ok(player_id == "spotify" && command == Command::Next)
        }
    }

    #[derive(Default)]
    struct Echo(AtomicUsize);

    #[async_trait]
    impl LyricsProvider for Echo {
        fn id(&self) -> &'static str {
            "echo"
        }
        async fn fetch(&self, track: &Track) -> Result<Option<Lyrics>> {
            let call = self.0.fetch_add(1, Ordering::SeqCst);
            match track.title.as_str() {
                "down" if call == 0 => Err(Error::Provider("offline".into())),
                "slow" => {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    Ok(Some(Lyrics::plain("echo", "slow")))
                }
                title => Ok(Some(Lyrics::plain("echo", title))),
            }
        }
    }

    fn start() -> (Arc<FakePlayer>, Arc<Echo>, EngineOutput) {
        let player = Arc::new(FakePlayer::default());
        let echo = Arc::new(Echo::default());
        let resolver = Arc::new(LyricsResolver::new(vec![echo.clone()], None));
        let (engine, output) = Engine::new(vec![player.clone()], resolver, EngineConfig::default());
        tokio::spawn(engine.run());
        (player, echo, output)
    }

    fn words(output: &EngineOutput) -> Option<String> {
        match &*output.lyrics.borrow() {
            LyricsState::Found { lyrics } => Some(lyrics.lines[0].text.clone()),
            _ => None,
        }
    }

    async fn seconds(count: u64) {
        tokio::time::sleep(Duration::from_secs(count)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn follows_song_changes_and_stops() {
        let (player, echo, output) = start();
        player.play("one", 1_000);
        seconds(3).await;
        assert_eq!(words(&output).as_deref(), Some("one"));
        player.play("two", 90_000);
        seconds(3).await;
        assert_eq!(words(&output).as_deref(), Some("two"));
        assert_eq!(echo.0.load(Ordering::SeqCst), 2, "one lookup per song");

        *player.0.lock().expect("lock") = None;
        seconds(1).await;
        assert_eq!(*output.lyrics.borrow(), LyricsState::Idle);
        assert_eq!(*output.playback.borrow(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_cover_follows_the_song() {
        let (player, _, output) = start();
        player.play("one", 1_000);
        seconds(2).await;
        assert_eq!(output.cover.borrow().as_deref(), Some("one".as_bytes()));
        player.play("two", 1_000);
        seconds(2).await;
        assert_eq!(output.cover.borrow().as_deref(), Some("two".as_bytes()));
        *player.0.lock().expect("lock") = None;
        seconds(1).await;
        assert!(output.cover.borrow().is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn commands_reach_the_player_and_show_at_once() {
        let (player, _, output) = start();
        assert!(output.remote.send(Command::Next).await.is_err(), "nothing plays yet");
        player.play("one", 1_000);
        seconds(1).await;
        output.remote.send(Command::Next).await.expect("sent");
        tokio::time::sleep(Duration::from_millis(1)).await;
        let title = output.playback.borrow().as_ref().map(|p| p.track.title.clone());
        assert_eq!(title.as_deref(), Some("skipped to"));
        let refused = output.remote.send(Command::Shuffle).await.expect_err("not supported");
        assert!(refused.to_string().contains("Spotify"));
    }

    #[tokio::test(start_paused = true)]
    async fn drops_a_slow_answer_for_a_skipped_song() {
        let (player, _, output) = start();
        player.play("slow", 1_000);
        seconds(2).await;
        player.play("next", 1_000);
        seconds(20).await;
        assert_eq!(words(&output).as_deref(), Some("next"));
    }

    #[tokio::test(start_paused = true)]
    async fn looks_again_when_the_duration_arrives_late() {
        let (player, echo, _output) = start();
        player.play("one", 1_000);
        seconds(2).await;
        player.play("one", 200_000);
        seconds(2).await;
        assert_eq!(echo.0.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn retries_after_an_error() {
        let (player, _, output) = start();
        player.play("down", 1_000);
        seconds(3).await;
        assert!(matches!(*output.lyrics.borrow(), LyricsState::Error { .. }));
        seconds(20).await;
        assert_eq!(words(&output).as_deref(), Some("down"));
    }
}
