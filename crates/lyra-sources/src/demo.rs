use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use async_trait::async_trait;
use lyra_core::{Command, Playback, PlaybackSource, PlaybackStatus, Repeat, Result, Track};

const ID: &str = "demo-spotify";
const DURATION_MS: u64 = 213_000;
const COVER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
<rect width="64" height="64" fill="#8a3ffc"/><circle cx="32" cy="32" r="22" fill="#ffd08a"/>
<circle cx="32" cy="32" r="7" fill="#8a3ffc"/></svg>"##;

pub struct DemoSource(Mutex<Player>);

struct Player {
    playing: bool,
    position_ms: u64,
    since: Instant,
    shuffle: bool,
    repeat: Repeat,
}

impl Default for DemoSource {
    fn default() -> Self {
        Self(Mutex::new(Player {
            playing: true,
            position_ms: 0,
            since: Instant::now(),
            shuffle: false,
            repeat: Repeat::Off,
        }))
    }
}

impl DemoSource {
    fn player(&self) -> MutexGuard<'_, Player> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Player {
    fn position(&self) -> u64 {
        let elapsed = u64::try_from(self.since.elapsed().as_millis()).unwrap_or(0);
        (self.position_ms + if self.playing { elapsed } else { 0 }) % DURATION_MS
    }

    fn jump(&mut self, position_ms: u64) {
        self.position_ms = position_ms;
        self.since = Instant::now();
    }

    fn run(&mut self, command: Command) {
        match command {
            Command::PlayPause => {
                self.jump(self.position());
                self.playing = !self.playing;
            }
            Command::Next | Command::Previous => self.jump(0),
            Command::Seek(position_ms) => self.jump(position_ms),
            Command::Shuffle => self.shuffle = !self.shuffle,
            Command::Repeat => {
                self.repeat = match self.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                }
            }
        }
    }
}

#[async_trait]
impl PlaybackSource for DemoSource {
    fn id(&self) -> &'static str {
        "demo"
    }

    async fn players(&self) -> Result<Vec<Playback>> {
        let player = self.player();
        Ok(vec![Playback {
            player_id: ID.into(),
            player_name: "Demo".into(),
            track: Track {
                title: "Never Gonna Give You Up".into(),
                artist: "Rick Astley".into(),
                album: "Whenever You Need Somebody".into(),
                duration_ms: Some(DURATION_MS),
            },
            status: if player.playing { PlaybackStatus::Playing } else { PlaybackStatus::Paused },
            position_ms: player.position(),
            rate: 1.0,
            shuffle: Some(player.shuffle),
            repeat: Some(player.repeat),
        }])
    }

    async fn cover(&self, player_id: &str) -> Result<Option<Vec<u8>>> {
        Ok((player_id == ID).then(|| COVER.into()))
    }

    async fn control(&self, player_id: &str, command: Command) -> Result<bool> {
        if player_id == ID {
            self.player().run(command);
        }
        Ok(player_id == ID)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pausing_keeps_the_position() {
        let demo = DemoSource::default();
        let mut player = demo.player();
        player.run(Command::Seek(50_000));
        player.run(Command::PlayPause);
        let position = player.position();
        assert!((50_000..50_500).contains(&position));
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(player.position(), position);
    }
}
