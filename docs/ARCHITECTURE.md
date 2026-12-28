# Architecture

```
 PlaybackSource ──► Engine ──► LyricsResolver ──► LyricsProvider
 (SMTC, demo)         │              │            (local, LRCLIB)
                      │              └──► LyricsCache (files)
                      ▼
       src-tauri: events to the UI, `act` commands back
                      ▼
     src: widget and lyrics window (Svelte)
```

| Part                  | Job                                                          |
| --------------------- | ------------------------------------------------------------ |
| `crates/lyra-core`    | Types, traits, the engine and the fallback chain. No I/O.    |
| `crates/lyra-sources` | One module per way to learn what is playing                  |
| `crates/lyra-lyrics`  | One module per lyrics service, LRC parsing, the cache        |
| `crates/lyra-taskbar` | Puts a window inside the Windows 11 taskbar                  |
| `crates/lyra-probe`   | Command-line check of the two above                          |
| `src-tauri`           | The desktop app: settings, widget, window, tray icon, events |
| `src`                 | The UI                                                       |
| `src/lib/layout`      | The layout format: checks, schema and drawing                |
| `layouts`, `styles`   | The built-in layouts and lyrics styles, and their schemas    |
| `blocks`              | The built-in custom blocks, and the script that runs in all  |
| `e2e`                 | Tests of the real app                                        |

`lyra-core` depends on none of the others.

## Commands

| Command        | What it does                                                  |
| -------------- | ------------------------------------------------------------- |
| `pnpm dev`     | Runs the app and reloads on changes                           |
| `pnpm build`   | Builds the installers into `target/release/bundle`            |
| `pnpm check`   | Lint, types and tests: everything CI runs                     |
| `pnpm e2e`     | Tests the built app itself, out of sight. Windows only        |
| `pnpm format`  | Formats all code                                              |
| `pnpm schema`  | Updates `layouts/layout.schema.json` after a format change    |
| `pnpm probe`   | Prints what is playing and which lyrics are found, with no UI |
| `pnpm web:dev` | Runs just the UI in a browser, with made-up lyrics            |

Set `LYRA_DEMO=1` before `pnpm dev` to pretend a song is playing.

## Song and lyrics

- The engine polls twice a second. The UI runs its own clock in between (`clock.ts`).
- A song must look the same on two polls before it is looked up: players update the title
  before the duration.
- The cover is read again on later polls of a new song: players send the title first.
- Lyrics are published before the playback they belong to, so a new song never shows with the
  old words.
- Line timing is used within 3 seconds of the song's length, word timing within 1. Otherwise the
  lyrics show without timing.
- "Has no lyrics" is cached for a day. "Could not ask" is retried after 15 seconds.
- Lyrics with word timing are cached for good, with line timing for 30 days, without for 7.
- Once line timing is found, lyra looks for word timing for at most 2 more seconds.
- `LOOKUP_VERSION` in `cache.rs` goes up when lookups improve, which makes old answers stale.
- Calls to the Windows media controls block, so they run on a thread for that. One player that is
  closing must not hide the others.

## The widget in the taskbar

- The widget is a child window of the taskbar. Windows 11 has no supported way to do this.
  Everything that depends on the inside of the taskbar is in `lyra-taskbar`.
  [Deskband11Lib](https://github.com/airtaxi/Deskband11Lib) (MIT) does the same job.
- It needs `WS_EX_LAYERED`, or the taskbar takes its mouse clicks. Windows allows that for a child
  window only if `windows-app-manifest.xml` names Windows 8 or later.
- `SetParent` comes before the layered style, or a title bar shows.
- Test clicks with a real mouse. Messages sent to the window arrive either way.
- The buttons are measured through UI Automation, which takes Explorer about 10 ms. That happens for
  a second after a window comes or goes, when the tray changes its size, and otherwise every 15
  seconds. `Watcher` listens for the windows.
- Only `DesktopWindowContentBridge` is measured. A search of the whole taskbar would walk through
  lyra's own page.
- Taskbars on other displays have no `TrayNotifyWnd`, so their tray is found by `SystemTrayIcon`.
- A change of the display scaling makes a new widget. Explorer reports the old places of its buttons
  for a moment after it, so lyra keeps measuring for 3 seconds.
- The menu belongs to the window of the tray icon. Opened from the widget, its keys go to the page and
  Escape does not close it.
- The page does not notice that the pointer leaves while the menu is open. `show_menu` tells it.
- Explorer can add windows on top of the widget later. `keep_above_its_buttons` moves it back up.
- `Prober` stays on the thread that made it.
- Explorer destroys the widget when it restarts. Its label stays taken, so the next one gets a new
  label.
- A window made inside an event handler locks up on Windows, so `shell.rs` makes them elsewhere.
- The question before opening something has no parent window: that would be the taskbar, which would
  stand still. Enter means no.

## The UI

- `spec.ts`, `style.ts` and `rules.ts` describe the format once. The checks, types, messages,
  schemas and the controls of the Customize window come from there.
- `edit.ts` changes single values in the text, which keeps comments.
- `drop.ts` turns a point into a place, `arrange.ts` moves the text there. `Stage.svelte` measures
  and draws.
- The editor uses pointer events: Tauri takes over browser drag and drop on Windows.
- `Strip.svelte` draws both the widget and the preview board.
- `lyra preview` shows its window outside the screen: Windows does not draw a hidden one.
- The clock is a timer, not animation frames, which would redraw far more often.
- `backend.ts` listens for events first and asks for the state after, so nothing is missed.

## Custom blocks and safety

- A custom block runs in a sandboxed frame from an address of its own (`blocks.rs`). The headers
  forbid everything but its own code. It only has the messages in `blocks/lyra.js`.
- An action needs a click in the block.
- A block that stops answering `ping` stops all blocks for 3 seconds, because they share a process.
- lyra's own script goes in front of a block on one line, so line numbers in mistakes are right.
- Own CSS goes into `@scope`, so it stays inside the widget.
- The app asks before a layout opens a file, folder, program or link for the first time
  (`allowed.rs`). It asks before looking whether the file exists.
- Pictures on network paths are refused before the file is touched.
- `allowed.json` and `offsets.json` are never overwritten when they cannot be read.

## Adding to the layout format

- A block: `Contents`, `ABOUT` and `OWN_OPTIONS` in `spec.ts`, then `Block.svelte`.
- An option for lyrics: `STYLE` and `DEFAULTS` in `style.ts`, then `Lyrics.svelte` or
  `LyricsLine.svelte`.
- A placeholder or condition: `facts.ts`.
- An action: `actions.ts` and `src-tauri/src/actions.rs`.

Then run `pnpm schema` and update the [wiki](https://github.com/nuongwx/lyra/wiki).

## Adding a playback source

1. Implement `PlaybackSource` in a new module in `lyra-sources`, with platform-specific
   dependencies under `[target.'cfg(...)'.dependencies]`.
2. Add it to `default_sources()`.
3. Check it with `pnpm probe`.

`cover` and `control` are optional. Report the position at the moment of reading, as
`position_now` in `smtc.rs` does.

## Adding a lyrics provider

1. Implement `LyricsProvider` in a new module in `lyra-lyrics`. `Ok(None)` is "has none", `Err` is
   "could not ask".
2. Add it to `build_resolver()`. The first synced answer wins, otherwise the first unsynced one.

## Data shared by Rust and TypeScript

| Rust                        | TypeScript          |
| --------------------------- | ------------------- |
| `lyra-core/src/model.rs`    | `src/lib/types.ts`  |
| `src-tauri/src/config.rs`   | `src/lib/types.ts`  |
| `src-tauri/src/settings.rs` | `src/lib/types.ts`  |
| `src-tauri/src/actions.rs`  | `layout/actions.ts` |

A test in `model.rs` pins the JSON of the first pair.

## Testing the real app

```
pnpm tauri build --debug --no-bundle
cargo build -p lyra-sources -p lyra-taskbar --examples
pnpm e2e
```

`pnpm e2e` takes another .exe as its argument. It runs lyra on a desktop of its own, each copy with
its own settings (`LYRA_PROFILE`), and never takes the mouse or the focus. `test_player.rs` is a
silent player and `fake_taskbar.rs` a stand-in for the taskbar. Clicks in the real taskbar need a
person.
