use std::{
    io::ErrorKind,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use lyra_core::{Lyrics, LyricsCache, Track};
use serde::{Deserialize, Serialize};

const LOOKUP_VERSION: u32 = 1;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Serialize, Deserialize)]
struct Entry {
    #[serde(default)]
    version: u32,
    track: Track,
    stored_at: u64,
    lyrics: Option<Lyrics>,
}

impl Entry {
    fn is_fresh(&self, now: u64) -> bool {
        if self.version != LOOKUP_VERSION {
            return false;
        }
        let keep = match &self.lyrics {
            Some(lyrics) if lyrics.is_best_possible() => return true,
            Some(lyrics) if lyrics.synced => 30 * DAY,
            Some(_) => 7 * DAY,
            None => DAY,
        };
        now.saturating_sub(self.stored_at) < keep.as_secs()
    }
}

pub struct FileCache {
    dir: PathBuf,
}

impl FileCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, track: &Track) -> PathBuf {
        let label = format!("{}\n{}\n{}", track.artist, track.title, track.album);
        self.dir.join(format!("{:016x}.json", fnv1a(label.as_bytes())))
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

#[async_trait]
impl LyricsCache for FileCache {
    async fn get(&self, track: &Track) -> Option<Option<Lyrics>> {
        let path = self.path(track);
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    tracing::warn!(%error, "could not read the lyrics cache");
                }
                return None;
            }
        };
        let entry: Entry = serde_json::from_slice(&bytes)
            .inspect_err(|error| tracing::warn!(%error, "ignoring a damaged cache entry"))
            .ok()?;
        (entry.track.same_recording(track) && entry.is_fresh(unix_now())).then_some(entry.lyrics)
    }

    async fn put(&self, track: &Track, lyrics: Option<&Lyrics>) {
        let entry = Entry {
            version: LOOKUP_VERSION,
            track: track.clone(),
            stored_at: unix_now(),
            lyrics: lyrics.cloned(),
        };
        let write = async {
            let bytes = serde_json::to_vec(&entry)?;
            tokio::fs::create_dir_all(&self.dir).await?;
            let path = self.path(track);
            let partial = path.with_extension("tmp");
            tokio::fs::write(&partial, bytes).await?;
            tokio::fs::rename(&partial, &path).await
        };
        if let Err(error) = write.await {
            tracing::warn!(%error, "could not write the lyrics cache");
        }
    }
}

#[cfg(test)]
mod tests {
    use lyra_core::{LyricLine, LyricWord};

    use super::*;

    fn track(duration_ms: u64) -> Track {
        Track {
            title: "T".into(),
            artist: "A".into(),
            album: "B".into(),
            duration_ms: Some(duration_ms),
        }
    }

    #[tokio::test]
    async fn round_trips_hits_and_misses() {
        let dir = tempfile::tempdir().expect("dir");
        let cache = FileCache::new(dir.path().join("nested"));
        assert_eq!(cache.get(&track(1_000)).await, None);

        cache.put(&track(1_000), None).await;
        assert_eq!(cache.get(&track(1_000)).await, Some(None));

        let lyrics = Lyrics::plain("x", "la");
        cache.put(&track(1_000), Some(&lyrics)).await;
        assert_eq!(cache.get(&track(1_000)).await, Some(Some(lyrics)));
        assert_eq!(cache.get(&track(90_000)).await, None, "another recording");
    }

    #[test]
    fn a_song_keeps_its_file_name_in_every_version() {
        let cache = FileCache::new(PathBuf::new());
        assert_eq!(cache.path(&track(1)), PathBuf::from("b1aa511a81a6d49e.json"));
    }

    #[tokio::test]
    async fn survives_a_damaged_entry() {
        let dir = tempfile::tempdir().expect("dir");
        let cache = FileCache::new(dir.path().into());
        std::fs::write(cache.path(&track(1)), "{oops").expect("write");
        assert_eq!(cache.get(&track(1)).await, None);
    }

    #[test]
    fn the_better_the_lyrics_the_longer_they_stay_fresh() {
        let entry =
            |lyrics| Entry { version: LOOKUP_VERSION, track: track(1), stored_at: 0, lyrics };
        let days = |count: u64| count * DAY.as_secs();
        assert!(!entry(None).is_fresh(days(2)));
        assert!(entry(Some(Lyrics::plain("x", "la"))).is_fresh(days(2)));
        assert!(!entry(Some(Lyrics::plain("x", "la"))).is_fresh(days(8)));
        let mut line = LyricLine::new(Some(0), "la");
        let synced = entry(Some(Lyrics::synced("x", vec![line.clone()])));
        assert!(synced.is_fresh(days(29)) && !synced.is_fresh(days(31)));
        line.words = vec![LyricWord { time_ms: 0, end_ms: None, text: "la".into() }];
        let mut words = entry(Some(Lyrics::synced("x", vec![line])));
        assert!(words.is_fresh(days(999)));
        words.version = 0;
        assert!(!words.is_fresh(1), "from before lyra looked for word timing");
    }
}
