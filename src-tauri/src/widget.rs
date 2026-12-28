use std::{
    thread,
    time::{Duration, Instant},
};

use lyra_core::{Playback, PlaybackStatus};
use lyra_taskbar::{fit, is_alive, Align, Outline, Placement, Prober, Taskbar, Watcher, Wish};
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::watch;

use crate::{
    config::Config,
    settings::{Position, WidgetSettings},
};

const UPDATE_EVERY: Duration = Duration::from_millis(400);
const MEASURE_EVERY: Duration = Duration::from_secs(15);
const BUTTONS_MOVE_FOR: Duration = Duration::from_millis(1_200);
const TASKBAR_SETTLES_WITHIN: Duration = Duration::from_secs(3);
const STAYS_WHEN_CALLED_FOR: Duration = Duration::from_secs(60);

type Error = Box<dyn std::error::Error>;

pub fn start(
    app: AppHandle,
    config: watch::Receiver<Config>,
    playback: watch::Receiver<Option<Playback>>,
    called: watch::Receiver<Option<Instant>>,
) -> std::io::Result<()> {
    thread::Builder::new().name("taskbar".into()).spawn(move || {
        let prober = match Prober::new() {
            Ok(prober) => prober,
            Err(error) => return tracing::error!(%error, "no taskbar widget"),
        };
        let mut host =
            Host { app, prober, guest: None, made: 0, measured: None, moving_until: None };
        let watcher = Watcher::new();
        let mut last_error = String::new();
        let mut quiet = Quiet::default();
        loop {
            let (widget, has_problem) = {
                let config = config.borrow();
                (config.settings.widget.clone(), config.problem.is_some())
            };
            let status = playback.borrow().as_ref().map(|playback| playback.status);
            let paused_for = quiet.update(status, Instant::now());
            let limit = widget
                .hide_after_paused_minutes
                .map(|minutes| Duration::from_secs(minutes.saturating_mul(60)));
            let called = called.borrow().is_some_and(|at| at.elapsed() < STAYS_WHEN_CALLED_FOR);
            let wanted = widget.enabled && (has_problem || called || !is_over(paused_for, limit));
            let error = host.update(&widget, wanted).err().map_or(String::new(), |e| e.to_string());
            if error != last_error && !error.is_empty() {
                tracing::warn!(error, "could not update the taskbar widget");
            }
            last_error = error;
            if watcher.wait(UPDATE_EVERY) {
                host.expect_moves_for(BUTTONS_MOVE_FOR);
            }
        }
    })?;
    Ok(())
}

fn is_over(paused_for: Option<Duration>, limit: Option<Duration>) -> bool {
    paused_for.zip(limit).is_some_and(|(paused_for, limit)| paused_for >= limit)
}

#[derive(Default)]
struct Quiet(Option<Instant>);

impl Quiet {
    fn update(&mut self, status: Option<PlaybackStatus>, now: Instant) -> Option<Duration> {
        if status == Some(PlaybackStatus::Playing) {
            self.0 = None;
            return None;
        }
        Some(now.saturating_duration_since(*self.0.get_or_insert(now)))
    }
}

struct Host {
    app: AppHandle,
    prober: Prober,
    guest: Option<Guest>,
    made: u32,
    measured: Option<Measured>,
    moving_until: Option<Instant>,
}

struct Measured {
    at: Instant,
    settings: WidgetSettings,
    outline: Outline,
    placement: Option<Placement>,
}

struct Guest {
    window: WebviewWindow,
    handle: isize,
    taskbar: Taskbar,
    dpi: u32,
    shown: Option<Placement>,
}

impl Host {
    fn expect_moves_for(&mut self, time: Duration) {
        self.moving_until = self.moving_until.max(Some(Instant::now() + time));
    }

    fn update(&mut self, widget: &WidgetSettings, wanted: bool) -> Result<(), Error> {
        let taskbar = Taskbar::find(widget.display);
        let dpi = taskbar.and_then(|taskbar| Some(taskbar.outline().ok()?.dpi));
        if let Some(guest) = self
            .guest
            .take_if(|g| Some(g.taskbar) != taskbar || Some(g.dpi) != dpi || !is_alive(g.handle))
        {
            tracing::info!("the taskbar or its scaling changed, making a new widget");
            self.measured = None;
            if is_alive(guest.handle) {
                guest.window.destroy()?;
            }
        }
        let Some(taskbar) = taskbar else { return Ok(()) };

        let placement = if wanted { self.placement(taskbar, widget)? } else { None };
        if placement.is_some() && self.guest.is_none() {
            self.guest = Some(self.make_guest(taskbar)?);
        }
        if let Some(guest) = self.guest.as_mut().filter(|guest| guest.shown != placement) {
            match placement {
                Some(placement) => taskbar.place(guest.handle, placement)?,
                None => taskbar.hide(guest.handle)?,
            }
            guest.shown = placement;
        }
        if let Some(guest) = self.guest.as_ref().filter(|guest| guest.shown.is_some()) {
            taskbar.keep_above_its_buttons(guest.handle)?;
        }
        Ok(())
    }

    fn placement(
        &mut self,
        taskbar: Taskbar,
        widget: &WidgetSettings,
    ) -> Result<Option<Placement>, Error> {
        let outline = taskbar.outline()?;
        if self.measured.as_ref().is_none_or(|known| known.outline != outline) {
            self.expect_moves_for(TASKBAR_SETTLES_WITHIN);
        }
        let moving = self.moving_until.is_some_and(|until| Instant::now() < until);
        if let Some(known) = self.measured.as_ref().filter(|_| !moving) {
            if known.at.elapsed() < MEASURE_EVERY && known.settings == *widget {
                return Ok(known.placement);
            }
        }
        let wish = Wish {
            width: widget.width,
            min_width: widget.min_width,
            margin: widget.margin,
            align: match widget.position {
                Position::Apps => Align::Apps,
                Position::Center => Align::Center,
                Position::Tray => Align::Tray,
            },
        };
        let placement = self.prober.measure(taskbar)?.and_then(|space| fit(space, wish));
        self.measured =
            Some(Measured { at: Instant::now(), settings: widget.clone(), outline, placement });
        Ok(placement)
    }

    fn make_guest(&mut self, taskbar: Taskbar) -> Result<Guest, Error> {
        self.made += 1;
        let url = WebviewUrl::App("index.html?view=widget".into());
        let window = WebviewWindowBuilder::new(&self.app, format!("widget-{}", self.made), url)
            .title("lyra widget")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .build()?;
        let handle = window.hwnd()?.0 as isize;
        let adopted = taskbar.adopt(handle).and_then(|()| taskbar.outline());
        match adopted {
            Ok(outline) => Ok(Guest { window, handle, taskbar, dpi: outline.dpi, shown: None }),
            Err(error) => {
                window.destroy()?;
                Err(error.into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_pause_from_when_the_music_stopped() {
        let start = Instant::now();
        let mut quiet = Quiet::default();
        let mut after = |seconds, status| {
            quiet
                .update(status, start + Duration::from_secs(seconds))
                .map(|paused| paused.as_secs())
        };
        let (playing, paused) = (Some(PlaybackStatus::Playing), Some(PlaybackStatus::Paused));
        assert_eq!(after(0, playing), None);
        assert_eq!(after(10, paused), Some(0));
        assert_eq!(after(40, paused), Some(30));
        assert_eq!(after(50, playing), None);
        assert_eq!(after(60, paused), Some(0));
        assert_eq!(after(70, None), Some(10), "closing the player is quiet, too");
    }

    #[test]
    fn hides_only_during_a_long_enough_pause() {
        let seconds = |seconds| Some(Duration::from_secs(seconds));
        assert!(!is_over(None, seconds(0)), "playing");
        assert!(is_over(seconds(0), seconds(0)), "at once");
        assert!(!is_over(seconds(299), seconds(300)));
        assert!(is_over(seconds(300), seconds(300)));
        assert!(!is_over(seconds(9_999), None), "turned off");
    }
}
