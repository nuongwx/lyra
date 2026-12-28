use serde::{Deserialize, Serialize};

const SAME_RECORDING_MS: u64 = 2_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: Option<u64>,
}

impl Track {
    pub fn same_song(&self, other: &Track) -> bool {
        self.title == other.title && self.artist == other.artist && self.album == other.album
    }

    pub fn same_recording(&self, other: &Track) -> bool {
        self.same_song(other)
            && match (self.duration_ms, other.duration_ms) {
                (Some(a), Some(b)) => a.abs_diff(b) <= SAME_RECORDING_MS,
                (a, b) => a == b,
            }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackStatus {
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    Off,
    One,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    PlayPause,
    Next,
    Previous,
    Shuffle,
    Repeat,
    Seek(u64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playback {
    pub player_id: String,
    pub player_name: String,
    pub track: Track,
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub rate: f64,
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: Option<u64>,
    pub text: String,
    #[serde(default)]
    pub words: Vec<LyricWord>,
}

impl LyricLine {
    pub fn new(time_ms: Option<u64>, text: &str) -> Self {
        Self { time_ms, text: text.into(), words: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub time_ms: u64,
    pub end_ms: Option<u64>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub provider: String,
    pub synced: bool,
    pub instrumental: bool,
    pub lines: Vec<LyricLine>,
}

impl Lyrics {
    pub fn synced(provider: &str, lines: Vec<LyricLine>) -> Self {
        Self { provider: provider.into(), synced: true, instrumental: false, lines }
    }

    pub fn plain(provider: &str, text: &str) -> Self {
        let lines = text.trim().lines().map(|line| LyricLine::new(None, line.trim())).collect();
        Self { provider: provider.into(), synced: false, instrumental: false, lines }
    }

    pub fn instrumental(provider: &str) -> Self {
        Self { provider: provider.into(), synced: false, instrumental: true, lines: Vec::new() }
    }

    pub fn is_best_possible(&self) -> bool {
        self.instrumental || self.lines.iter().any(|line| !line.words.is_empty())
    }

    pub fn better(first: Option<Self>, second: Option<Self>) -> Option<Self> {
        match (first, second) {
            (Some(a), Some(b)) if b.quality() > a.quality() => Some(b),
            (first, second) => first.or(second),
        }
    }

    pub fn quality(&self) -> u8 {
        if self.is_best_possible() {
            2
        } else {
            u8::from(self.synced)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum LyricsState {
    #[default]
    Idle,
    Searching,
    Found {
        lyrics: Lyrics,
    },
    NotFound,
    Error {
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn json_matches_the_frontend_types() {
        let playback = Playback {
            player_id: "Spotify.exe".into(),
            player_name: "Spotify".into(),
            track: Track {
                title: "T".into(),
                artist: "A".into(),
                album: "B".into(),
                duration_ms: None,
            },
            status: PlaybackStatus::Playing,
            position_ms: 5,
            rate: 1.0,
            shuffle: None,
            repeat: Some(Repeat::All),
        };
        assert_eq!(
            serde_json::to_value(playback).expect("json"),
            json!({
                "playerId": "Spotify.exe", "playerName": "Spotify",
                "track": { "title": "T", "artist": "A", "album": "B", "durationMs": null },
                "status": "playing", "positionMs": 5, "rate": 1.0,
                "shuffle": null, "repeat": "all",
            })
        );

        let word = LyricWord { time_ms: 7, end_ms: None, text: "la".into() };
        let line = LyricLine { words: vec![word], ..LyricLine::new(Some(7), "la") };
        let found = LyricsState::Found { lyrics: Lyrics::synced("x", vec![line]) };
        assert_eq!(
            serde_json::to_value(found).expect("json"),
            json!({
                "state": "found",
                "lyrics": {
                    "provider": "x", "synced": true, "instrumental": false,
                    "lines": [{
                        "timeMs": 7, "text": "la",
                        "words": [{ "timeMs": 7, "endMs": null, "text": "la" }],
                    }],
                },
            })
        );
        assert_eq!(
            serde_json::to_value(LyricsState::NotFound).expect("json"),
            json!({ "state": "notFound" })
        );
    }
}
