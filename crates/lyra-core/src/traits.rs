use async_trait::async_trait;

use crate::{Command, Lyrics, Playback, Result, Track};

#[async_trait]
pub trait PlaybackSource: Send + Sync {
    fn id(&self) -> &'static str;

    async fn players(&self) -> Result<Vec<Playback>>;

    async fn cover(&self, _player_id: &str) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

    async fn control(&self, _player_id: &str, _command: Command) -> Result<bool> {
        Ok(false)
    }
}

#[async_trait]
pub trait LyricsProvider: Send + Sync {
    fn id(&self) -> &'static str;

    fn is_local(&self) -> bool {
        false
    }

    async fn fetch(&self, track: &Track) -> Result<Option<Lyrics>>;
}

#[async_trait]
pub trait LyricsCache: Send + Sync {
    async fn get(&self, track: &Track) -> Option<Option<Lyrics>>;

    async fn put(&self, track: &Track, lyrics: Option<&Lyrics>);
}
