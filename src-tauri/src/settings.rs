use std::{
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use lyra_core::PlayerPreference;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::library;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub players: PlayerPreference,
    pub poll_interval_ms: u64,
    pub lyrics_folder: Option<PathBuf>,
    pub sync_offset_ms: i64,
    pub widget: WidgetSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            players: PlayerPreference::default(),
            poll_interval_ms: 500,
            lyrics_folder: None,
            sync_offset_ms: 0,
            widget: WidgetSettings::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WidgetSettings {
    pub enabled: bool,
    pub layout: String,
    pub lyrics_style: String,
    pub display: u32,
    pub position: Position,
    pub width: u32,
    pub min_width: u32,
    pub margin: u32,
    pub hide_after_paused_minutes: Option<u64>,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            layout: library::DEFAULT_LAYOUT.into(),
            lyrics_style: library::DEFAULT_STYLE.into(),
            display: 1,
            position: Position::Tray,
            width: 380,
            min_width: 120,
            margin: 8,
            hide_after_paused_minutes: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Position {
    Apps,
    Center,
    Tray,
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let defaults = Self::default();
                defaults.save(path).map_err(|e| format!("Can’t write the settings: {e}"))?;
                return Ok(defaults);
            }
            Err(error) => return Err(format!("Can’t read the settings: {error}")),
        };
        serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|error| format!("Mistake in the settings: {error}"))
    }

    pub fn set_widget(path: &Path, setting: &str, value: Value) -> Result<(), String> {
        Self::load(path)?;
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        let mut settings: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|error| error.to_string())?;
        settings["widget"][setting] = value;
        if let Err(error) = serde_json::from_value::<Self>(settings.clone()) {
            return Err(format!("“{setting}” can’t be that: {error}"));
        }
        serde_json::to_string_pretty(&settings)
            .map_err(io::Error::from)
            .and_then(|text| library::replace(path, &text))
            .map_err(|error| format!("Can’t save the settings: {error}"))
    }

    pub fn save_defaults(path: &Path) -> io::Result<()> {
        Self::default().save(path)
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        library::replace(path, &serde_json::to_string_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(json: &str) -> Result<Settings, String> {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("settings.json");
        std::fs::write(&path, json).expect("write");
        let result = Settings::load(&path);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), json, "must stay untouched");
        result
    }

    #[test]
    fn creates_the_file_and_reads_it_back() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("new").join("settings.json");
        assert_eq!(Settings::load(&path), Ok(Settings::default()));
        assert!(path.exists());
        assert_eq!(Settings::load(&path), Ok(Settings::default()));
    }

    #[test]
    fn fills_in_missing_fields() {
        let json = r#"{"players": {"onlyPreferred": false}, "widget": {"width": 200}}"#;
        let settings = load(json).expect("valid");
        assert!(!settings.players.only_preferred);
        assert_eq!(settings.players.preferred, ["spotify"]);
        assert_eq!(settings.widget.width, 200);
        assert_eq!(settings.widget.position, Position::Tray);
    }

    #[test]
    fn changing_one_setting_keeps_everything_else() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("settings.json");
        let before = r#"{"syncOffsetMs": 5, "mine": 1, "widget": {"width": 200}}"#;
        std::fs::write(&path, before).expect("write");
        Settings::set_widget(&path, "layout", "remote".into()).expect("saved");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("mine"), "{text}");
        assert!(text.find("syncOffsetMs") < text.find("mine"), "keeps the order");
        let settings = Settings::load(&path).expect("valid");
        assert_eq!((settings.sync_offset_ms, settings.widget.width), (5, 200));
        assert_eq!(settings.widget.layout, "remote");

        std::fs::write(&path, r#"{"syncOffsetMs": 5}"#).expect("write");
        Settings::set_widget(&path, "layout", "remote".into())
            .expect("saved without a widget section");
        let before = std::fs::read_to_string(&path).expect("read");
        let error = Settings::set_widget(&path, "width", "wide".into()).expect_err("no number");
        assert!(error.contains("width"), "{error}");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), before);

        std::fs::write(&path, "{oops").expect("write");
        assert!(Settings::set_widget(&path, "layout", "remote".into()).is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "{oops");
    }

    #[test]
    fn the_widget_stays_unless_told_to_hide() {
        let minutes = |json| load(json).expect("valid").widget.hide_after_paused_minutes;
        assert_eq!(minutes("{}"), None);
        assert_eq!(minutes(r#"{"widget": {"hideAfterPausedMinutes": 5}}"#), Some(5));
        assert_eq!(minutes(r#"{"widget": {"hideAfterPausedMinutes": null}}"#), None);
    }

    #[test]
    fn explains_what_is_wrong() {
        assert!(load("{oops").expect_err("broken").contains("line 1"));
        let error = load(r#"{"widget": {"position": "top"}}"#).expect_err("no such position");
        assert!(error.contains("top"));
    }

    #[test]
    fn accepts_a_byte_order_mark() {
        assert_eq!(load("\u{feff}{}"), Ok(Settings::default()));
    }
}
