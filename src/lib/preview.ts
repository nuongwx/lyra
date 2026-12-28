import type { FileKind, Listener } from './backend';
import type { Action } from './layout/actions';
import { COVER, LYRICS, SONG } from './samples';
import type { LyricsState, Preferences, Song, WidgetSettings } from './types';

const builtIn = {
  layout: byName(
    import.meta.glob<string>('/layouts/*.jsonc', { query: '?raw', import: 'default', eager: true }),
  ),
  style: byName(
    import.meta.glob<string>('/styles/*.jsonc', { query: '?raw', import: 'default', eager: true }),
  ),
  block: byName(
    import.meta.glob<string>('/blocks/*.html', { query: '?raw', import: 'default', eager: true }),
  ),
};
const files = {
  layout: { ...builtIn.layout },
  style: { ...builtIn.style },
  block: { ...builtIn.block },
};

function byName(texts: Record<string, string>): Record<string, string> {
  return Object.fromEntries(
    Object.entries(texts).map(([path, text]) => [path.replace(/^.*\/|\.\w+$/g, ''), text]),
  );
}

const query = new URLSearchParams(location.search);
const state = query.get('state') ?? 'synced';
const lyrics: Record<string, LyricsState> = LYRICS;
const durationMs = SONG.track.durationMs ?? 0;
const song: Song = { ...SONG };
let widget: WidgetSettings = {
  enabled: true,
  layout: query.get('layout') ?? 'two-lines',
  lyricsStyle: query.get('style') ?? 'simple',
  display: 1,
  position: 'tray',
  width: 380,
  minWidth: 120,
  margin: 8,
  hideAfterPausedMinutes: null,
};
let positionMs = Number(query.get('at'));
let since = performance.now();
let send = () => {};
let sendPreferences = () => {};

function position(): number {
  const elapsed = song.status === 'playing' ? performance.now() - since : 0;
  return (positionMs + elapsed) % durationMs;
}

function jump(to: number) {
  positionMs = to;
  since = performance.now();
}

function preferences(): Preferences {
  return {
    syncOffsetMs: 0,
    problem: null,
    lightTaskbar: query.has('light'),
    layout: files.layout[widget.layout] ?? '',
    layoutNames: Object.keys(files.layout),
    styles: { ...files.style },
    blocks: { ...files.block },
    widget,
  };
}

export function connect(listener: Listener): void {
  send = () => {
    listener.playback(state === 'idle' ? null : { ...song, positionMs: position() });
  };
  sendPreferences = () => {
    listener.preferences(preferences());
  };
  sendPreferences();
  listener.lyrics(lyrics[state] ?? { state: 'idle' });
  listener.cover(COVER);
  send();
  setInterval(send, 500);
}

export function act(action: Action): void {
  if (typeof action === 'object') {
    if ('open' in action) throw new Error(`Can’t open ${action.open} in the preview`);
    jump(action.seek);
  } else if (action === 'playPause') {
    jump(position());
    song.status = song.status === 'playing' ? 'paused' : 'playing';
  } else if (action === 'next' || action === 'previous') jump(0);
  else if (action === 'shuffle') song.shuffle = !song.shuffle;
  else if (action === 'repeat') {
    song.repeat = song.repeat === 'off' ? 'all' : song.repeat === 'all' ? 'one' : 'off';
  }
  send();
}

export function setSongOffset(offsetMs: number): void {
  song.songOffsetMs = offsetMs;
  send();
}

export function setWidget(setting: string, value: unknown): void {
  widget = { ...widget, [setting]: value };
  sendPreferences();
}

export function saveFile(kind: FileKind, name: string, text: string): void {
  files[kind][name] = text;
  sendPreferences();
}

export function originalFile(kind: FileKind, name: string): string | null {
  return builtIn[kind][name] ?? null;
}
