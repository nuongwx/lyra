#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod allowed;
mod blocks;
#[cfg(windows)]
mod capture;
mod config;
mod library;
mod offsets;
mod preview;
mod settings;
mod shell;
#[cfg(windows)]
mod widget;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use lyra_core::{Engine, EngineConfig, EngineOutput, LyricsState, Playback, PlaybackSource};
use lyra_lyrics::{build_resolver, LyricsConfig};
use lyra_sources::{default_sources, DemoSource};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{ipc::Response, App, AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::{watch, Mutex, Notify};
use tracing_subscriber::EnvFilter;

use actions::Action;
use allowed::Allowed;
use config::{Config, Preferences};
use library::{Folder, Library};
use offsets::Offsets;
use settings::Settings;

type CurrentConfig = watch::Receiver<Config>;
type CurrentOffsets = watch::Sender<Offsets>;
type Called = watch::Sender<Option<Instant>>;
type Changed = Arc<Notify>;

const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

struct Paths {
    settings: PathBuf,
    lyrics: PathBuf,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Song {
    #[serde(flatten)]
    playback: Playback,
    song_offset_ms: i64,
}

fn song(output: &EngineOutput, offsets: &CurrentOffsets) -> Option<Song> {
    let playback = output.playback.borrow().clone()?;
    let song_offset_ms = offsets.borrow().get(&playback.track);
    Some(Song { playback, song_offset_ms })
}

#[derive(Serialize)]
struct Now {
    playback: Option<Song>,
    lyrics: LyricsState,
    preferences: Preferences,
}

#[tauri::command]
fn now(
    output: State<'_, EngineOutput>,
    config: State<'_, CurrentConfig>,
    offsets: State<'_, CurrentOffsets>,
) -> Now {
    Now {
        playback: song(&output, &offsets),
        lyrics: output.lyrics.borrow().clone(),
        preferences: config.borrow().preferences(),
    }
}

#[tauri::command]
fn cover(output: State<'_, EngineOutput>) -> Response {
    Response::new(output.cover.borrow().as_deref().unwrap_or_default().to_vec())
}

#[tauri::command]
async fn image(path: PathBuf, library: State<'_, Library>) -> Result<Response, String> {
    if is_on_network(&path) {
        return Err(format!("Can’t show {}: pictures have to be on this computer", path.display()));
    }
    let path = library.layouts.dir().join(path);
    let problem = |error| format!("Can’t show {}: {error}", path.display());
    let size = tokio::fs::metadata(&path).await.map_err(problem)?.len();
    if size > MAX_IMAGE_BYTES {
        return Err(format!("{} is too big for a layout", path.display()));
    }
    tokio::fs::read(&path).await.map(Response::new).map_err(problem)
}

fn is_on_network(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = path.components().next() else { return false };
    !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
}

#[tauri::command]
async fn act(window: WebviewWindow, action: Action) -> Result<(), String> {
    actions::run(&window, action).await
}

#[tauri::command]
fn set_song_offset(
    offset_ms: i64,
    output: State<'_, EngineOutput>,
    offsets: State<'_, CurrentOffsets>,
) -> Result<(), String> {
    let playback = output.playback.borrow().clone().ok_or("Nothing is playing")?;
    let mut result = Ok(());
    offsets.send_modify(|offsets| result = offsets.set(&playback.track, offset_ms));
    result
}

#[tauri::command]
fn set_widget(
    setting: &str,
    value: Value,
    paths: State<'_, Paths>,
    changed: State<'_, Changed>,
) -> Result<(), String> {
    Settings::set_widget(&paths.settings, setting, value)?;
    changed.notify_one();
    Ok(())
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum FileKind {
    Layout,
    Style,
    Block,
}

impl Library {
    fn folder(&self, kind: FileKind) -> &Folder {
        match kind {
            FileKind::Layout => &self.layouts,
            FileKind::Style => &self.styles,
            FileKind::Block => &self.blocks,
        }
    }
}

#[tauri::command]
fn save_file(
    kind: FileKind,
    name: &str,
    text: &str,
    library: State<'_, Library>,
    changed: State<'_, Changed>,
) -> Result<(), String> {
    library.folder(kind).save(name, text)?;
    changed.notify_one();
    Ok(())
}

#[tauri::command]
fn new_file(
    kind: FileKind,
    name: &str,
    text: &str,
    library: State<'_, Library>,
    changed: State<'_, Changed>,
) -> Result<(), String> {
    library.folder(kind).create(name, text)?;
    changed.notify_one();
    Ok(())
}

#[tauri::command]
fn original_file(kind: FileKind, name: &str, library: State<'_, Library>) -> Option<&'static str> {
    library.folder(kind).built_in(name)
}

#[tauri::command]
fn edit_file(
    kind: FileKind,
    name: &str,
    app: AppHandle,
    library: State<'_, Library>,
) -> Result<(), String> {
    let path = library.folder(kind).editable(name).map_err(|error| error.to_string())?;
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|error| error.to_string())
}

fn context() -> tauri::Context {
    let mut context = tauri::generate_context!();
    if let Ok(profile) = std::env::var("LYRA_PROFILE") {
        if !profile.is_empty() && profile.chars().all(|c| c.is_ascii_alphanumeric()) {
            context.config_mut().identifier = format!("{}.{profile}", context.config().identifier);
        }
    }
    context
}

fn main() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,lyra=debug,lyra_core=debug"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|first| first == "preview") {
        preview::run(args.collect());
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| shell::show_widget(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol(blocks::SCHEME, blocks::serve)
        .invoke_handler(tauri::generate_handler![
            now,
            cover,
            image,
            act,
            set_song_offset,
            set_widget,
            save_file,
            new_file,
            original_file,
            edit_file
        ])
        .on_menu_event(|app, event| shell::on_menu(app, event.id().as_ref()))
        .setup(|app| setup(app))
        .build(context());

    match app {
        Ok(app) => app.run(|_, event| {
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        }),
        Err(error) => {
            tracing::error!(%error, "lyra could not start");
            std::process::exit(1);
        }
    }
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let config_dir = app.path().app_config_dir()?;
    let cache_dir = app.path().app_cache_dir()?;
    let handle = app.handle().clone();

    let settings_path = config_dir.join("settings.json");
    let library = Library::open(&config_dir);
    let changed = Changed::default();
    let config = config::watch(settings_path.clone(), library.clone(), changed.clone());
    let offsets = CurrentOffsets::new(Offsets::load(config_dir.join("offsets.json")));
    if let Err(error) = Settings::save_defaults(&config_dir.join("settings.defaults.json")) {
        tracing::warn!(%error, "could not write the default settings");
    }
    let settings = config.borrow().settings.clone();

    let lyrics_dir = settings.lyrics_folder.clone().unwrap_or_else(|| config_dir.join("lyrics"));
    let (engine, output) = build_engine(&settings, &lyrics_dir, &cache_dir)?;
    app.manage(output.clone());
    app.manage(config.clone());
    app.manage(library);
    app.manage(changed);
    app.manage(offsets.clone());
    app.manage(Mutex::new(Allowed::load(config_dir.join("allowed.json"))));
    app.manage(Paths { settings: settings_path, lyrics: lyrics_dir });
    tauri::async_runtime::spawn(engine.run());
    tauri::async_runtime::spawn(forward(handle.clone(), output.clone(), config.clone(), offsets));

    let called = Called::new(None);
    app.manage(called.clone());
    shell::add_tray_icon(&handle)?;
    #[cfg(windows)]
    widget::start(handle.clone(), config, output.playback, called.subscribe())?;
    if cfg!(not(windows)) || !settings.widget.enabled {
        shell::open_lyrics(&handle);
    }
    Ok(())
}

fn build_engine(
    settings: &Settings,
    lyrics_dir: &Path,
    cache_dir: &Path,
) -> Result<(Engine, EngineOutput), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(lyrics_dir)
        .unwrap_or_else(|error| tracing::warn!(%error, "could not create the lyrics folder"));

    let sources: Vec<Arc<dyn PlaybackSource>> = if std::env::var_os("LYRA_DEMO").is_some() {
        vec![Arc::new(DemoSource::default())]
    } else {
        default_sources()
    };
    if sources.is_empty() {
        tracing::warn!("no playback source for this platform yet; set LYRA_DEMO=1 to try the UI");
    }

    let resolver = build_resolver(LyricsConfig {
        local_dir: Some(lyrics_dir.to_owned()),
        cache_dir: Some(cache_dir.join("lyrics")),
    })?;
    let config = EngineConfig {
        players: settings.players.clone(),
        poll_interval: Duration::from_millis(settings.poll_interval_ms.max(100)),
        ..EngineConfig::default()
    };
    Ok(Engine::new(sources, Arc::new(resolver), config))
}

async fn forward(
    app: AppHandle,
    mut output: EngineOutput,
    mut config: CurrentConfig,
    offsets: CurrentOffsets,
) {
    let mut changed_offsets = offsets.subscribe();
    loop {
        let sent = tokio::select! {
            biased;
            Ok(()) = config.changed() => {
                let preferences = config.borrow_and_update().preferences();
                if let Err(error) = shell::refresh_tray_menu(&app) {
                    tracing::warn!(%error, "could not update the menu");
                }
                app.emit("preferences", preferences)
            }
            Ok(()) = output.lyrics.changed() => {
                let state = output.lyrics.borrow_and_update().clone();
                app.emit("lyrics", state)
            }
            Ok(()) = output.cover.changed() => {
                output.cover.mark_unchanged();
                app.emit("cover", ())
            }
            Ok(()) = output.playback.changed() => {
                output.playback.mark_unchanged();
                app.emit("playback", song(&output, &offsets))
            }
            Ok(()) = changed_offsets.changed() => app.emit("playback", song(&output, &offsets)),
            else => return,
        };
        if let Err(error) = sent {
            tracing::warn!(%error, "could not reach the windows");
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_lets_the_widget_get_clicks_in_the_taskbar() {
        let windows_10_and_later = "{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}";
        assert!(include_str!("../windows-app-manifest.xml").contains(windows_10_and_later));
    }

    #[test]
    fn tells_network_paths_from_local_ones() {
        let network = [
            "//server/x.png",
            r"\\server\x.png",
            r"\\server\share\x.png",
            r"\\?\UNC\server\share\x.png",
            r"\\.\UNC\server\share\x.png",
        ];
        for path in network {
            assert!(is_on_network(Path::new(path)), "{path}");
        }
        for path in ["D:/a.png", r"\\?\D:\a.png", "logo.png", "../logo.png", "/a.png", "art/a.png"]
        {
            assert!(!is_on_network(Path::new(path)), "{path}");
        }
    }
}
