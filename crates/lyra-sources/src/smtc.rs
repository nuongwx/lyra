use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lyra_core::{Command, Error, Playback, PlaybackSource, PlaybackStatus, Repeat, Result, Track};
use windows::{
    Media::{
        Control::{
            GlobalSystemMediaTransportControlsSession as Session,
            GlobalSystemMediaTransportControlsSessionManager as SessionManager,
            GlobalSystemMediaTransportControlsSessionPlaybackInfo as PlaybackInfo,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
        },
        MediaPlaybackAutoRepeatMode as RepeatMode,
    },
    Storage::Streams::DataReader,
};

const TICKS_PER_MS: i64 = 10_000;
const MS_FROM_1601_TO_1970: i64 = 11_644_473_600_000;
const MAX_COVER_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Default, Clone, Copy)]
pub struct SmtcSource;

#[async_trait]
impl PlaybackSource for SmtcSource {
    fn id(&self) -> &'static str {
        "smtc"
    }

    async fn players(&self) -> Result<Vec<Playback>> {
        blocking(read_sessions).await
    }

    async fn cover(&self, player_id: &str) -> Result<Option<Vec<u8>>> {
        let player_id = player_id.to_owned();
        blocking(move || match find_session(&player_id)? {
            Some(session) => read_cover(&session),
            None => Ok(None),
        })
        .await
    }

    async fn control(&self, player_id: &str, command: Command) -> Result<bool> {
        let player_id = player_id.to_owned();
        let accepted = blocking(move || {
            find_session(&player_id)?.map(|session| run(&session, command)).transpose()
        })
        .await?;
        match accepted {
            None => Ok(false),
            Some(true) => Ok(true),
            Some(false) => Err(Error::Command("the player didn’t accept that".into())),
        }
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> windows::core::Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Source(error.to_string()))?
        .map_err(|error| Error::Source(error.to_string()))
}

fn find_session(player_id: &str) -> windows::core::Result<Option<Session>> {
    let sessions = SessionManager::RequestAsync()?.get()?.GetSessions()?;
    Ok(sessions
        .into_iter()
        .find(|session| session.SourceAppUserModelId().is_ok_and(|id| id == player_id)))
}

fn run(session: &Session, command: Command) -> windows::core::Result<bool> {
    match command {
        Command::PlayPause => session.TryTogglePlayPauseAsync()?.get(),
        Command::Next => session.TrySkipNextAsync()?.get(),
        Command::Previous => session.TrySkipPreviousAsync()?.get(),
        Command::Shuffle => {
            let on = shuffle(&session.GetPlaybackInfo()?).unwrap_or(false);
            session.TryChangeShuffleActiveAsync(!on)?.get()
        }
        Command::Repeat => {
            let next = match repeat(&session.GetPlaybackInfo()?).unwrap_or(Repeat::Off) {
                Repeat::Off => RepeatMode::List,
                Repeat::All => RepeatMode::Track,
                Repeat::One => RepeatMode::None,
            };
            session.TryChangeAutoRepeatModeAsync(next)?.get()
        }
        Command::Seek(position_ms) => {
            let start = session.GetTimelineProperties()?.StartTime()?.Duration;
            let ticks = i64::try_from(position_ms).unwrap_or(0).saturating_mul(TICKS_PER_MS);
            session.TryChangePlaybackPositionAsync(start.saturating_add(ticks))?.get()
        }
    }
}

fn shuffle(info: &PlaybackInfo) -> Option<bool> {
    info.IsShuffleActive().and_then(|on| on.Value()).ok()
}

fn repeat(info: &PlaybackInfo) -> Option<Repeat> {
    match info.AutoRepeatMode().and_then(|mode| mode.Value()).ok()? {
        RepeatMode::Track => Some(Repeat::One),
        RepeatMode::List => Some(Repeat::All),
        _ => Some(Repeat::Off),
    }
}

fn read_cover(session: &Session) -> windows::core::Result<Option<Vec<u8>>> {
    let Ok(thumbnail) = session.TryGetMediaPropertiesAsync()?.get()?.Thumbnail() else {
        return Ok(None);
    };
    let stream = thumbnail.OpenReadAsync()?.get()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_COVER_BYTES {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream)?;
    let loaded = reader.LoadAsync(size as u32)?.get()?;
    let mut bytes = vec![0; loaded as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(Some(bytes))
}

fn read_sessions() -> windows::core::Result<Vec<Playback>> {
    let sessions = SessionManager::RequestAsync()?.get()?.GetSessions()?;
    Ok(sessions
        .into_iter()
        .filter_map(|session| {
            read_session(&session)
                .inspect_err(|error| tracing::debug!(%error, "skipping a media session"))
                .ok()
        })
        .collect())
}

fn read_session(session: &Session) -> windows::core::Result<Playback> {
    let media = session.TryGetMediaPropertiesAsync()?.get()?;
    let info = session.GetPlaybackInfo()?;
    let timeline = session.GetTimelineProperties()?;
    let player_id = session.SourceAppUserModelId()?.to_string();

    let status = match info.PlaybackStatus()? {
        Status::Playing => PlaybackStatus::Playing,
        Status::Paused | Status::Changing => PlaybackStatus::Paused,
        _ => PlaybackStatus::Stopped,
    };
    let rate = info.PlaybackRate().and_then(|rate| rate.Value()).unwrap_or(1.0);
    let start = timeline.StartTime()?.Duration;
    let duration_ms = to_ms(timeline.EndTime()?.Duration - start);

    Ok(Playback {
        player_name: display_name(&player_id),
        player_id,
        track: Track {
            title: media.Title()?.to_string(),
            artist: media.Artist()?.to_string(),
            album: media.AlbumTitle()?.to_string(),
            duration_ms: Some(duration_ms).filter(|ms| *ms > 0),
        },
        status,
        position_ms: position_now(
            to_ms(timeline.Position()?.Duration - start),
            timeline.LastUpdatedTime()?.UniversalTime / TICKS_PER_MS - MS_FROM_1601_TO_1970,
            unix_now_ms(),
            rate,
            duration_ms,
            status,
        ),
        rate,
        shuffle: shuffle(&info),
        repeat: repeat(&info),
    })
}

fn to_ms(ticks: i64) -> u64 {
    u64::try_from(ticks / TICKS_PER_MS).unwrap_or(0)
}

fn unix_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

fn position_now(
    reported_ms: u64,
    reported_at_ms: i64,
    now_ms: i64,
    rate: f64,
    duration_ms: u64,
    status: PlaybackStatus,
) -> u64 {
    if status != PlaybackStatus::Playing || reported_at_ms <= 0 {
        return reported_ms;
    }
    let elapsed = u64::try_from(now_ms - reported_at_ms).unwrap_or(0);
    let position = reported_ms.saturating_add((elapsed as f64 * rate.max(0.0)) as u64);
    if duration_ms > 0 {
        position.min(duration_ms)
    } else {
        position
    }
}

fn display_name(player_id: &str) -> String {
    let name = player_id.rsplit('!').next().unwrap_or(player_id);
    name.strip_suffix(".exe").unwrap_or(name).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use PlaybackStatus::{Paused, Playing};

    #[test]
    fn advances_the_position_only_while_playing() {
        assert_eq!(position_now(10_000, 1_000, 4_000, 1.0, 60_000, Playing), 13_000);
        assert_eq!(position_now(10_000, 1_000, 4_000, 2.0, 60_000, Playing), 16_000);
        assert_eq!(position_now(10_000, 1_000, 4_000, 1.0, 60_000, Paused), 10_000);
    }

    #[test]
    fn copes_with_odd_clocks() {
        assert_eq!(position_now(10_000, -5, 4_000, 1.0, 60_000, Playing), 10_000);
        assert_eq!(position_now(10_000, 9_000, 4_000, 1.0, 60_000, Playing), 10_000);
        assert_eq!(position_now(10_000, 1, 900_000, 1.0, 60_000, Playing), 60_000);
    }

    #[test]
    fn shortens_player_names() {
        assert_eq!(display_name("Spotify.exe"), "Spotify");
        assert_eq!(display_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(display_name("MSEdge"), "MSEdge");
    }
}
