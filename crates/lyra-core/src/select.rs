use serde::{Deserialize, Serialize};

use crate::{Playback, PlaybackStatus};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerPreference {
    pub preferred: Vec<String>,
    pub only_preferred: bool,
}

impl Default for PlayerPreference {
    fn default() -> Self {
        Self { preferred: vec!["spotify".into()], only_preferred: true }
    }
}

impl PlayerPreference {
    fn rank(&self, player_id: &str) -> Option<usize> {
        let id = player_id.to_lowercase();
        self.preferred.iter().position(|wanted| id.contains(&wanted.to_lowercase()))
    }
}

pub fn select_player(
    candidates: Vec<Playback>,
    preference: &PlayerPreference,
    current: Option<&str>,
) -> Option<Playback> {
    candidates
        .into_iter()
        .filter(|p| !p.track.title.trim().is_empty() && !p.track.artist.trim().is_empty())
        .filter(|p| p.status != PlaybackStatus::Stopped)
        .filter_map(|p| match preference.rank(&p.player_id) {
            None if preference.only_preferred => None,
            rank => Some((rank.unwrap_or(usize::MAX), p)),
        })
        .min_by_key(|(rank, p)| {
            (p.status != PlaybackStatus::Playing, *rank, current.is_none_or(|id| id != p.player_id))
        })
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Track;

    fn player(id: &str, artist: &str, status: PlaybackStatus) -> Playback {
        Playback {
            player_id: id.into(),
            player_name: id.into(),
            track: Track {
                title: "Song".into(),
                artist: artist.into(),
                album: String::new(),
                duration_ms: None,
            },
            status,
            position_ms: 0,
            rate: 1.0,
            shuffle: None,
            repeat: None,
        }
    }

    fn pick(players: Vec<Playback>, only_preferred: bool, current: Option<&str>) -> Option<String> {
        let preference = PlayerPreference { only_preferred, ..Default::default() };
        select_player(players, &preference, current).map(|p| p.player_id)
    }

    use PlaybackStatus::{Paused, Playing, Stopped};

    #[test]
    fn follows_only_preferred_players_by_default() {
        let players = vec![player("MSEdge", "A", Playing), player("Spotify.exe", "A", Paused)];
        assert_eq!(pick(players, true, None).as_deref(), Some("Spotify.exe"));
        assert_eq!(pick(vec![player("MSEdge", "A", Playing)], true, None), None);
    }

    #[test]
    fn playing_beats_preferred_when_others_are_allowed() {
        let players = vec![player("Spotify.exe", "A", Paused), player("MSEdge", "A", Playing)];
        assert_eq!(pick(players, false, None).as_deref(), Some("MSEdge"));
    }

    #[test]
    fn sticks_with_the_current_player_on_a_tie() {
        let players = vec![player("one", "A", Paused), player("two", "A", Paused)];
        assert_eq!(pick(players, false, Some("two")).as_deref(), Some("two"));
    }

    #[test]
    fn skips_sessions_without_an_artist_and_stopped_ones() {
        let players =
            vec![player("Spotify.exe", " ", Playing), player("Spotify.exe", "A", Stopped)];
        assert_eq!(pick(players, false, None), None);
    }
}
