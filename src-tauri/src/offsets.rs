use std::{collections::BTreeMap, io::ErrorKind, path::PathBuf};

use lyra_core::Track;

const MAX_OFFSET_MS: i64 = 60_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offsets {
    path: PathBuf,
    songs: BTreeMap<String, i64>,
    unreadable: Option<String>,
}

impl Offsets {
    pub fn load(path: PathBuf) -> Self {
        let (songs, unreadable) = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(songs) => (songs, None),
                Err(error) => (BTreeMap::new(), Some(error.to_string())),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => (BTreeMap::new(), None),
            Err(error) => (BTreeMap::new(), Some(error.to_string())),
        };
        if let Some(problem) = &unreadable {
            tracing::error!(problem, "can't use {}", path.display());
        }
        Self { path, songs, unreadable }
    }

    pub fn get(&self, track: &Track) -> i64 {
        self.songs.get(&key(track)).copied().unwrap_or(0)
    }

    pub fn set(&mut self, track: &Track, offset_ms: i64) -> Result<(), String> {
        if let Some(problem) = &self.unreadable {
            return Err(format!("Mistake in {}: {problem}", self.path.display()));
        }
        let mut songs = self.songs.clone();
        match offset_ms.clamp(-MAX_OFFSET_MS, MAX_OFFSET_MS) {
            0 => songs.remove(&key(track)),
            offset_ms => songs.insert(key(track), offset_ms),
        };
        serde_json::to_string_pretty(&songs)
            .map_err(std::io::Error::from)
            .and_then(|text| std::fs::write(&self.path, text))
            .map_err(|error| format!("Can’t save the timing: {error}"))?;
        self.songs = songs;
        Ok(())
    }
}

fn key(track: &Track) -> String {
    format!("{} - {} ({})", track.artist, track.title, track.album)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(album: &str) -> Track {
        Track { title: "T".into(), artist: "A".into(), album: album.into(), duration_ms: None }
    }

    #[test]
    fn remembers_each_song_and_forgets_zero() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("offsets.json");
        let mut offsets = Offsets::load(path.clone());
        offsets.set(&track("studio"), 300).expect("save");
        offsets.set(&track("live"), -200).expect("save");
        let mut offsets = Offsets::load(path.clone());
        assert_eq!((offsets.get(&track("studio")), offsets.get(&track("live"))), (300, -200));
        offsets.set(&track("live"), 0).expect("save");
        assert!(!std::fs::read_to_string(path).expect("read").contains("live"));
    }

    #[test]
    fn never_overwrites_a_file_it_cannot_read() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("offsets.json");
        std::fs::write(&path, "{oops").expect("write");
        assert!(Offsets::load(path.clone()).set(&track(""), 100).is_err());
        assert_eq!(std::fs::read_to_string(path).expect("read"), "{oops");
    }
}
