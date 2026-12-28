use std::time::Instant;

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder, Wry,
};
use tauri_plugin_opener::OpenerExt;

use crate::{library::Library, settings::Settings, Called, Changed, CurrentConfig, Paths};

const LYRICS: &str = "lyrics";
const CUSTOMIZE: &str = "customize";
const SETTINGS: &str = "settings";
const LYRICS_FOLDER: &str = "lyrics-folder";
const LAYOUT: (&str, &str) = ("layout", "Layout");
const STYLE: (&str, &str) = ("lyricsStyle", "Lyrics style");
const USE: &str = ":";
const EDIT: &str = "/edit";
const FOLDER: &str = "/folder";
const QUIT: &str = "quit";
const TRAY: &str = "lyra";

pub fn show_widget(app: &AppHandle) {
    let enabled = app.state::<CurrentConfig>().borrow().settings.widget.enabled;
    if cfg!(not(windows)) || !enabled {
        return open_lyrics(app);
    }
    app.state::<Called>().send_replace(Some(Instant::now()));
    if let Err(error) = app.emit("called", ()) {
        tracing::warn!(%error, "could not reach the widget");
    }
}

pub fn open_lyrics(app: &AppHandle) {
    open_window(app, "main");
}

pub fn open_customize(app: &AppHandle) {
    open_window(app, "customize");
}

fn open_window(app: &AppHandle, label: &'static str) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = show_window(&app, label) {
            tracing::error!(%error, "could not open the window {label}");
        }
    });
}

fn show_window(app: &AppHandle, label: &str) -> tauri::Result<()> {
    let window = match app.get_webview_window(label) {
        Some(window) => window,
        None => {
            let mut windows = app.config().app.windows.iter();
            let config = windows.find(|w| w.label == label).ok_or(tauri::Error::WindowNotFound)?;
            WebviewWindowBuilder::from_config(app, config)?.build()?
        }
    };
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id, label| MenuItem::with_id(app, id, label, true, None::<&str>);
    let config = app.state::<CurrentConfig>().borrow().clone();
    let choices = |(setting, title), names: Vec<&String>, chosen: &str| {
        let menu = Submenu::new(app, title, true)?;
        for name in names {
            let id = format!("{setting}{USE}{name}");
            let chosen = name == chosen;
            menu.append(&CheckMenuItem::with_id(app, id, name, true, chosen, None::<&str>)?)?;
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        let edit = format!("Edit “{chosen}”");
        menu.append(&MenuItem::with_id(
            app,
            format!("{setting}{EDIT}"),
            edit,
            true,
            None::<&str>,
        )?)?;
        let folder = format!("{setting}{FOLDER}");
        menu.append(&MenuItem::with_id(app, folder, "Open folder", true, None::<&str>)?)?;
        tauri::Result::Ok(menu)
    };
    let widget = &config.settings.widget;
    let layouts = choices(LAYOUT, config.layout_names.iter().collect(), &widget.layout)?;
    let styles = choices(STYLE, config.styles.keys().collect(), &widget.lyrics_style)?;
    Menu::with_items(
        app,
        &[
            &item(LYRICS, "Open lyrics")?,
            &item(CUSTOMIZE, "Customize…")?,
            &PredefinedMenuItem::separator(app)?,
            &layouts,
            &styles,
            &PredefinedMenuItem::separator(app)?,
            &item(SETTINGS, "Edit settings")?,
            &item(LYRICS_FOLDER, "Open lyrics folder")?,
            &PredefinedMenuItem::separator(app)?,
            &item(QUIT, "Quit lyra")?,
        ],
    )
}

pub fn on_menu(app: &AppHandle, id: &str) {
    let paths = app.state::<Paths>();
    let open = |path: &std::path::Path| {
        if let Err(error) = app.opener().open_path(path.to_string_lossy(), None::<&str>) {
            tracing::error!(%error, "could not open {}", path.display());
        }
    };
    match id {
        LYRICS => open_lyrics(app),
        CUSTOMIZE => open_customize(app),
        SETTINGS => open(&paths.settings),
        LYRICS_FOLDER => open(&paths.lyrics),
        QUIT => app.exit(0),
        _ => {
            let library = app.state::<Library>();
            let widget = app.state::<CurrentConfig>().borrow().settings.widget.clone();
            for ((setting, _), folder, chosen) in [
                (LAYOUT, &library.layouts, &widget.layout),
                (STYLE, &library.styles, &widget.lyrics_style),
            ] {
                match id.strip_prefix(setting) {
                    Some(FOLDER) => open(folder.dir()),
                    Some(EDIT) => match folder.editable(chosen) {
                        Ok(path) => open(&path),
                        Err(error) => tracing::error!(%error, "could not make a copy of {chosen}"),
                    },
                    Some(rest) => {
                        let name = rest.strip_prefix(USE).unwrap_or_default();
                        let set = Settings::set_widget(&paths.settings, setting, name.into());
                        app.state::<Changed>().notify_one();
                        if let Err(error) = set {
                            tracing::error!(error, "could not change the {setting}");
                        }
                    }
                    None => {}
                }
            }
        }
    }
}

pub fn refresh_tray_menu(app: &AppHandle) -> tauri::Result<()> {
    match app.tray_by_id(TRAY) {
        Some(tray) => tray.set_menu(Some(menu(app)?)),
        None => Ok(()),
    }
}

pub fn add_tray_icon(app: &AppHandle) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("lyra")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_widget(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg(windows)]
pub fn popup_menu(window: &WebviewWindow) -> tauri::Result<()> {
    use tauri::menu::ContextMenu;

    let app = window.app_handle();
    let menu = menu(app)?;
    let tray = app.tray_by_id(TRAY).ok_or(tauri::Error::WindowNotFound)?;
    tray.set_menu(Some(menu.clone()))?;
    let owner = tray.with_inner_tray_icon(|icon| icon.window_handle() as isize)?;
    let handle = menu.hpopupmenu()?;
    let over = window.hwnd()?.0 as isize;
    app.run_on_main_thread(move || {
        if let Err(error) = lyra_taskbar::show_menu(owner, handle, over) {
            tracing::warn!(%error, "could not show the menu");
        }
        drop(menu);
    })
}

#[cfg(not(windows))]
pub fn popup_menu(window: &WebviewWindow) -> tauri::Result<()> {
    window.popup_menu(&menu(window.app_handle())?)
}
