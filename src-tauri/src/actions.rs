use std::path::Path;

use lyra_core::{Command, EngineOutput};
use serde::Deserialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::{oneshot, Mutex};

use crate::{
    allowed::{shown, Allowed},
    shell, CurrentConfig,
};

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    PlayPause,
    Next,
    Previous,
    Shuffle,
    Repeat,
    Seek(u64),
    OpenLyrics,
    OpenPlayer,
    Menu,
    Customize,
    Open(String),
}

pub async fn run(window: &WebviewWindow, action: Action) -> Result<(), String> {
    let app = window.app_handle();
    let command = match action {
        Action::PlayPause => Command::PlayPause,
        Action::Next => Command::Next,
        Action::Previous => Command::Previous,
        Action::Shuffle => Command::Shuffle,
        Action::Repeat => Command::Repeat,
        Action::Seek(position_ms) => Command::Seek(position_ms),
        Action::OpenLyrics => {
            shell::open_lyrics(app);
            return Ok(());
        }
        Action::Customize => {
            shell::open_customize(app);
            return Ok(());
        }
        Action::Menu => return shell::popup_menu(window).map_err(|error| error.to_string()),
        Action::OpenPlayer => return open_player(app),
        Action::Open(target) => return open_if_allowed(app, &target).await,
    };
    let remote = app.state::<EngineOutput>().remote.clone();
    remote.send(command).await.map_err(|error| error.to_string())
}

async fn open_if_allowed(app: &AppHandle, target: &str) -> Result<(), String> {
    if !is_link(target) && !Path::new(target).is_absolute() {
        return Err(format!("Can’t open {target}: it has to be a full path or a link"));
    }
    let allowed = app.state::<Mutex<Allowed>>();
    let Ok(mut allowed) = allowed.try_lock() else {
        return Err("lyra is already asking whether to open something".into());
    };
    if allowed.has(target) {
        return open(app, target);
    }
    if !ask(app, target).await {
        return Ok(());
    }
    let remembered = allowed.add(target);
    open(app, target)?;
    remembered
}

async fn ask(app: &AppHandle, target: &str) -> bool {
    const YES: &str = "Open";
    let (answer, answered) = oneshot::channel();
    let question = format!(
        "This layout wants to open:\n\n{}\n\n\
         Only open it if you know what it is. lyra will not ask about it again.",
        shown(target)
    );
    app.dialog()
        .message(question)
        .title("lyra")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom("Don’t open".into(), YES.into()))
        .show_with_result(move |pressed| {
            let _ =
                answer.send(matches!(pressed, MessageDialogResult::Custom(label) if label == YES));
        });
    answered.await.unwrap_or(false)
}

fn open_player(app: &AppHandle) -> Result<(), String> {
    let player = app.state::<EngineOutput>().playback.borrow().clone();
    let Some(player) = player else {
        let players = app.state::<CurrentConfig>().borrow().settings.players.clone();
        let target = players.preferred.iter().find_map(|name| player_link(name));
        return open(app, &target.ok_or("Don’t know which player to open")?);
    };
    let target = player_link(&player.player_id)
        .ok_or_else(|| format!("Don’t know how to open {}", player.player_name))?;
    open(app, &target)
}

fn player_link(player_id: &str) -> Option<String> {
    if player_id.to_lowercase().contains("spotify") {
        Some("spotify:".into())
    } else if player_id.contains('!') {
        Some(format!("shell:AppsFolder\\{player_id}"))
    } else {
        None
    }
}

fn open(app: &AppHandle, target: &str) -> Result<(), String> {
    let opened = if is_link(target) {
        app.opener().open_url(target, None::<&str>)
    } else if Path::new(target).exists() {
        app.opener().open_path(target, None::<&str>)
    } else {
        return Err(format!("Can’t find {target}"));
    };
    opened.map_err(|error| format!("Can’t open {target}: {error}"))
}

fn is_link(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_ui_sends() {
        let read = |json| serde_json::from_str::<Action>(json).expect("valid");
        assert_eq!(read(r#""playPause""#), Action::PlayPause);
        assert_eq!(read(r#"{"seek": 1500}"#), Action::Seek(1_500));
        assert_eq!(read(r#"{"open": "D:/Music"}"#), Action::Open("D:/Music".into()));
        assert!(serde_json::from_str::<Action>(r#""fly""#).is_err());
    }

    #[test]
    fn tells_links_from_paths() {
        assert!(is_link("https://example.com"));
        assert!(is_link("spotify:"));
        assert!(!is_link("D:/Music"));
        assert!(!is_link("C:\\Windows\\notepad.exe"));
    }

    #[test]
    fn knows_how_to_open_players() {
        assert_eq!(player_link("Spotify.exe").as_deref(), Some("spotify:"));
        assert_eq!(player_link("A.B_c!App").as_deref(), Some("shell:AppsFolder\\A.B_c!App"));
        assert_eq!(player_link("vlc.exe"), None);
    }
}
