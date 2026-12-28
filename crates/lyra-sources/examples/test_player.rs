#[cfg(not(windows))]
fn main() {
    println!("Only for Windows");
}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    player::run()
}

#[cfg(windows)]
mod player {
    use std::{
        sync::mpsc::{channel, RecvTimeoutError},
        time::{Duration, Instant},
    };

    use windows::{
        core::{Result, HSTRING},
        Foundation::{TimeSpan, TypedEventHandler},
        Media::{
            MediaPlaybackAutoRepeatMode as Repeat, MediaPlaybackStatus, MediaPlaybackType,
            Playback::MediaPlayer, SystemMediaTransportControls as Controls,
            SystemMediaTransportControlsButton as Button,
            SystemMediaTransportControlsTimelineProperties as Timeline,
        },
        Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
    };

    const SONGS: [(&str, &str, u64); 3] = [
        ("Every Corner", "The Placeholder Band", 40),
        (
            "Một bài hát có cái tên dài đến mức không thể nào vừa trên thanh tác vụ",
            "Ban nhạc Mẫu",
            50,
        ),
        ("夜の窓", "見本", 30),
    ];
    const COVER: &[u8] = include_bytes!("../../../src-tauri/icons/128x128.png");

    enum Event {
        Press(Button),
        Seek(i64),
        Shuffle(bool),
        Repeat(Repeat),
    }

    struct Player {
        controls: Controls,
        song: usize,
        playing: bool,
        repeat: Repeat,
        position: Duration,
        since: Instant,
    }

    pub fn run() -> Result<()> {
        let media = MediaPlayer::new()?;
        media.CommandManager()?.SetIsEnabled(false)?;
        let controls = media.SystemMediaTransportControls()?;
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        controls.SetShuffleEnabled(false)?;
        controls.SetAutoRepeatMode(Repeat::None)?;

        let (send, events) = channel();
        let to = send.clone();
        controls.ButtonPressed(&TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                '_,
                windows::Media::SystemMediaTransportControlsButtonPressedEventArgs,
            >| {
                let _ = to.send(Event::Press(args.ok()?.Button()?));
                Ok(())
            },
        ))?;
        let to = send.clone();
        controls.PlaybackPositionChangeRequested(&TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                '_,
                windows::Media::PlaybackPositionChangeRequestedEventArgs,
            >| {
                let _ = to.send(Event::Seek(args.ok()?.RequestedPlaybackPosition()?.Duration));
                Ok(())
            },
        ))?;
        let to = send.clone();
        controls.ShuffleEnabledChangeRequested(&TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                '_,
                windows::Media::ShuffleEnabledChangeRequestedEventArgs,
            >| {
                let _ = to.send(Event::Shuffle(args.ok()?.RequestedShuffleEnabled()?));
                Ok(())
            },
        ))?;
        controls.AutoRepeatModeChangeRequested(&TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                '_,
                windows::Media::AutoRepeatModeChangeRequestedEventArgs,
            >| {
                let _ = send.send(Event::Repeat(args.ok()?.RequestedAutoRepeatMode()?));
                Ok(())
            },
        ))?;

        let mut player = Player {
            controls,
            song: 0,
            playing: true,
            repeat: Repeat::None,
            position: Duration::ZERO,
            since: Instant::now(),
        };
        player.start(0)?;
        loop {
            match events.recv_timeout(Duration::from_millis(500)) {
                Ok(event) => player.answer(&event)?,
                Err(RecvTimeoutError::Timeout) if player.now() >= player.length() => {
                    player.start(if player.repeat == Repeat::Track { 0 } else { 1 })?;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }

    impl Player {
        fn length(&self) -> Duration {
            Duration::from_secs(SONGS[self.song].2)
        }

        fn now(&self) -> Duration {
            let since = if self.playing { self.since.elapsed() } else { Duration::ZERO };
            self.position + since
        }

        fn answer(&mut self, event: &Event) -> Result<()> {
            match *event {
                Event::Press(Button::Next) => {
                    println!("next");
                    self.start(1)
                }
                Event::Press(Button::Previous) => {
                    println!("previous");
                    self.start(SONGS.len() - 1)
                }
                Event::Press(button @ (Button::Play | Button::Pause)) => {
                    self.position = self.now();
                    self.since = Instant::now();
                    self.playing = button == Button::Play;
                    println!("{}", if self.playing { "play" } else { "pause" });
                    self.report()
                }
                Event::Press(button) => {
                    println!("button {}", button.0);
                    Ok(())
                }
                Event::Seek(ticks) => {
                    self.position =
                        Duration::from_millis(u64::try_from(ticks / 10_000).unwrap_or(0));
                    self.since = Instant::now();
                    println!("seek to {:.1} s", self.position.as_secs_f64());
                    self.report()
                }
                Event::Shuffle(on) => {
                    println!("shuffle {on}");
                    self.controls.SetShuffleEnabled(on)
                }
                Event::Repeat(mode) => {
                    self.repeat = mode;
                    println!(
                        "repeat {}",
                        ["off", "one", "all"][usize::try_from(mode.0).unwrap_or(0)]
                    );
                    self.controls.SetAutoRepeatMode(mode)
                }
            }
        }

        fn start(&mut self, by: usize) -> Result<()> {
            self.song = (self.song + by) % SONGS.len();
            self.position = Duration::ZERO;
            self.since = Instant::now();
            let (title, artist, _) = SONGS[self.song];
            println!("song: {title}");
            let display = self.controls.DisplayUpdater()?;
            display.SetType(MediaPlaybackType::Music)?;
            let music = display.MusicProperties()?;
            music.SetTitle(&HSTRING::from(title))?;
            music.SetArtist(&HSTRING::from(artist))?;
            music.SetAlbumTitle(&HSTRING::from("Placeholders"))?;
            let cover = if self.song == 2 { None } else { Some(cover()?) };
            display.SetThumbnail(cover.as_ref())?;
            display.Update()?;
            self.report()
        }

        fn report(&self) -> Result<()> {
            let status = if self.playing {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            };
            self.controls.SetPlaybackStatus(status)?;
            let span = |time: Duration| TimeSpan {
                Duration: i64::try_from(time.as_millis()).unwrap_or(0) * 10_000,
            };
            let timeline = Timeline::new()?;
            timeline.SetStartTime(span(Duration::ZERO))?;
            timeline.SetMinSeekTime(span(Duration::ZERO))?;
            timeline.SetEndTime(span(self.length()))?;
            timeline.SetMaxSeekTime(span(self.length()))?;
            timeline.SetPosition(span(self.position))?;
            self.controls.UpdateTimelineProperties(&timeline)
        }
    }

    fn cover() -> Result<RandomAccessStreamReference> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(COVER)?;
        writer.StoreAsync()?.get()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        RandomAccessStreamReference::CreateFromStream(&stream)
    }
}
