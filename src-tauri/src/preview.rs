use std::{ffi::OsString, path::PathBuf, time::Duration};

use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow};

use crate::{
    config::{Config, Preferences},
    library::Library,
};

const USAGE: &str = "\
lyra preview LAYOUT [PICTURE] [--style STYLE]

Draws a layout in every situation and saves that as a PNG, or says what is wrong.

  LAYOUT   a file, or the name of a layout in lyra
  PICTURE  where to save it. Otherwise beside the layout file, or in this folder
  STYLE    a lyrics style, as a file or by name. Otherwise the one in use";

const COLUMNS: f64 = 2.0;
const BOARD_PADDING_AND_GAP: f64 = 32.0;
const GIVE_UP_AFTER: Duration = Duration::from_secs(20);

#[derive(Debug, PartialEq, Eq)]
struct Job {
    layout: PathBuf,
    picture: PathBuf,
    style: Option<PathBuf>,
}

pub fn run(args: Vec<OsString>) -> ! {
    let Some(job) = parse(args) else { quit(Err(USAGE.into())) };
    let app = tauri::Builder::default()
        .register_uri_scheme_protocol(crate::blocks::SCHEME, crate::blocks::serve)
        .invoke_handler(tauri::generate_handler![crate::image, previewed, preview_ready])
        .setup(move |app| {
            let config_dir = app.path().app_config_dir()?;
            let library = Library::open(&config_dir);
            let config = match load(&job, &library, &config_dir.join("settings.json")) {
                Ok(config) => config,
                Err(problem) => quit(Err(problem)),
            };
            let width =
                f64::from(config.settings.widget.width) * COLUMNS + BOARD_PADDING_AND_GAP + 16.0;
            app.manage(library);
            app.manage(config.preferences());
            app.manage(job);
            let url = WebviewUrl::App("index.html?view=preview".into());
            tauri::WebviewWindowBuilder::new(app, "preview", url)
                .inner_size(width, 600.0)
                .position(-20_000.0, 0.0)
                .decorations(false)
                .skip_taskbar(true)
                .focused(false)
                .build()?;
            std::thread::spawn(|| {
                std::thread::sleep(GIVE_UP_AFTER);
                quit(Err("The preview took too long".into()));
            });
            Ok(())
        })
        .build(crate::context());
    match app {
        Ok(app) => app.run(|_, _| {}),
        Err(error) => quit(Err(error.to_string())),
    }
    quit(Err("The preview was closed".into()))
}

fn quit(result: Result<String, String>) -> ! {
    match result {
        Ok(message) => {
            println!("{message}");
            std::process::exit(0)
        }
        Err(problem) => {
            eprintln!("{problem}");
            std::process::exit(1)
        }
    }
}

fn parse(args: Vec<OsString>) -> Option<Job> {
    let mut files = Vec::new();
    let mut style = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--style" {
            style = Some(args.next()?.into());
        } else if arg.to_string_lossy().starts_with("--") {
            return None;
        } else {
            files.push(PathBuf::from(arg));
        }
    }
    let mut files = files.into_iter();
    let layout = files.next()?;
    let picture = files.next().unwrap_or_else(|| layout.with_extension("png"));
    files.next().is_none().then_some(Job { layout, picture, style })
}

fn load(job: &Job, library: &Library, settings: &std::path::Path) -> Result<Config, String> {
    let mut config = Config::load(settings, library);
    let read = |file: &PathBuf, folder: &crate::Folder| {
        if file.is_file() {
            let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
            return Ok(text.trim_start_matches('\u{feff}').to_owned());
        }
        folder.read(&file.to_string_lossy())
    };
    config.layout = read(&job.layout, &library.layouts)?;
    if let Some(style) = &job.style {
        let text = read(style, &library.styles)?;
        let name = style.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        config.styles.insert(name.clone(), text);
        config.settings.widget.lyrics_style = name;
    }
    Ok(config)
}

#[tauri::command]
fn previewed(preferences: State<'_, Preferences>) -> Preferences {
    preferences.inner().clone()
}

#[tauri::command]
async fn preview_ready(app: AppHandle, window: WebviewWindow, problem: String, height: f64) {
    if !problem.is_empty() {
        quit(Err(problem));
    }
    let picture = app.state::<Job>().picture.clone();
    if let Err(error) = take(&window, picture, height).await {
        quit(Err(error.to_string()));
    }
}

#[cfg(windows)]
async fn take(window: &WebviewWindow, picture: PathBuf, height: f64) -> tauri::Result<()> {
    let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
    window.set_size(tauri::LogicalSize::new(size.width, height))?;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let path = picture.clone();
    crate::capture::save(window, &path, move |result| {
        quit(match result {
            Ok(()) => Ok(format!("Saved {}", picture.display())),
            Err(error) => Err(format!("Can’t save {}: {error}", picture.display())),
        })
    })
}

#[cfg(not(windows))]
async fn take(_: &WebviewWindow, _: PathBuf, _: f64) -> tauri::Result<()> {
    quit(Err("Pictures only work on Windows so far. The layout has no mistakes".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_was_asked() {
        let job = |args: &[&str]| parse(args.iter().map(OsString::from).collect());
        let expected = |layout: &str, picture: &str, style: Option<&str>| {
            Some(Job {
                layout: layout.into(),
                picture: picture.into(),
                style: style.map(Into::into),
            })
        };
        assert_eq!(job(&["a.jsonc"]), expected("a.jsonc", "a.png", None));
        assert_eq!(job(&["remote", "b.png"]), expected("remote", "b.png", None));
        assert_eq!(
            job(&["--style", "karaoke", "a.jsonc"]),
            expected("a.jsonc", "a.png", Some("karaoke"))
        );
        for wrong in [&[][..], &["a", "b", "c"], &["a", "--style"], &["a", "--help"]] {
            assert_eq!(job(wrong), None, "{wrong:?}");
        }
    }
}
