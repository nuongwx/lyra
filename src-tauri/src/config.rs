use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde::Serialize;
use tokio::sync::watch;

use crate::{
    library::Library,
    settings::{Settings, WidgetSettings},
    Changed,
};

const CHECK_EVERY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub settings: Settings,
    pub layout: String,
    pub layout_names: BTreeSet<String>,
    pub styles: BTreeMap<String, String>,
    pub blocks: BTreeMap<String, String>,
    pub problem: Option<String>,
    pub light_taskbar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    sync_offset_ms: i64,
    problem: Option<String>,
    light_taskbar: bool,
    layout: String,
    layout_names: BTreeSet<String>,
    styles: BTreeMap<String, String>,
    blocks: BTreeMap<String, String>,
    widget: WidgetSettings,
}

impl Config {
    pub fn load(path: &Path, library: &Library) -> Self {
        let mut config = Self {
            settings: Settings::default(),
            layout: String::new(),
            layout_names: BTreeSet::new(),
            styles: BTreeMap::new(),
            blocks: BTreeMap::new(),
            problem: None,
            light_taskbar: false,
        };
        config.problem = config.read_settings(path);
        config.refresh(library);
        config
    }

    fn read_settings(&mut self, path: &Path) -> Option<String> {
        match Settings::load(path) {
            Ok(settings) => {
                self.settings = settings;
                None
            }
            Err(problem) => {
                tracing::error!(problem, "keeping the previous settings");
                Some(problem)
            }
        }
    }

    fn refresh(&mut self, library: &Library) {
        self.light_taskbar = is_taskbar_light();
        self.layout_names = library.layouts.names();
        let mut problems = Vec::new();
        match library.layouts.read(&self.settings.widget.layout) {
            Ok(layout) => self.layout = layout,
            Err(problem) => problems.push(problem),
        }
        self.styles = library.styles.read_all(&mut problems);
        self.blocks = library.blocks.read_all(&mut problems);
        let wanted = &self.settings.widget.lyrics_style;
        if !self.styles.contains_key(wanted) {
            problems.extend(library.styles.read(wanted).err());
        }
        self.problem = self.problem.take().or(problems.into_iter().next());
    }

    pub fn preferences(&self) -> Preferences {
        Preferences {
            sync_offset_ms: self.settings.sync_offset_ms,
            problem: self.problem.clone(),
            light_taskbar: self.light_taskbar,
            layout: self.layout.clone(),
            layout_names: self.layout_names.clone(),
            styles: self.styles.clone(),
            blocks: self.blocks.clone(),
            widget: self.settings.widget.clone(),
        }
    }
}

pub fn watch(path: PathBuf, library: Library, changed: Changed) -> watch::Receiver<Config> {
    let mut seen = modified(&path);
    let (sender, receiver) = watch::channel(Config::load(&path, &library));
    let mut settings_problem = Settings::load(&path).err();
    tauri::async_runtime::spawn(async move {
        while !sender.is_closed() {
            let _ = tokio::time::timeout(CHECK_EVERY, changed.notified()).await;
            let now = modified(&path);
            let file_changed = now != seen;
            seen = now;
            sender.send_if_modified(|config| {
                let before = config.clone();
                if file_changed {
                    settings_problem = config.read_settings(&path);
                }
                config.problem = settings_problem.clone();
                config.refresh(&library);
                *config != before
            });
        }
    });
    receiver
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|file| file.modified()).ok()
}

fn is_taskbar_light() -> bool {
    #[cfg(windows)]
    return lyra_taskbar::is_light();
    #[cfg(not(windows))]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mistake_keeps_the_previous_settings_and_layout() {
        let dir = tempfile::tempdir().expect("dir");
        let library = Library::open(dir.path());
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"syncOffsetMs": 250, "widget": {"layout": "remote"}}"#)
            .expect("write");
        let mut config = Config::load(&path, &library);
        let remote = library.layouts.read("remote").expect("built in");
        assert_eq!((&config.layout, &config.problem), (&remote, &None));

        std::fs::write(&path, "{oops").expect("write");
        assert!(config.read_settings(&path).is_some());
        assert_eq!(config.settings.sync_offset_ms, 250);

        std::fs::write(&path, r#"{"widget": {"layout": "nope"}}"#).expect("write");
        assert_eq!(config.read_settings(&path), None);
        config.refresh(&library);
        assert_eq!(config.layout, remote);
        assert!(config.problem.take().expect("told").contains("nope"));

        std::fs::write(&path, r#"{"widget": {"lyricsStyle": "nah"}}"#).expect("write");
        assert_eq!(config.read_settings(&path), None);
        config.refresh(&library);
        let problem = config.problem.expect("told");
        assert!(problem.contains("nah") && problem.contains("karaoke"), "{problem}");
    }
}
