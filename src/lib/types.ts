export interface Track {
  title: string;
  artist: string;
  album: string;
  durationMs: number | null;
}

export interface Playback {
  playerId: string;
  playerName: string;
  track: Track;
  status: 'playing' | 'paused' | 'stopped';
  positionMs: number;
  rate: number;
  shuffle: boolean | null;
  repeat: 'off' | 'one' | 'all' | null;
}

export interface Song extends Playback {
  songOffsetMs: number;
}

export interface LyricLine {
  timeMs: number | null;
  text: string;
  words: LyricWord[];
}

export interface LyricWord {
  timeMs: number;
  endMs: number | null;
  text: string;
}

export interface Lyrics {
  provider: string;
  synced: boolean;
  instrumental: boolean;
  lines: LyricLine[];
}

export type LyricsState =
  | { state: 'idle' }
  | { state: 'searching' }
  | { state: 'found'; lyrics: Lyrics }
  | { state: 'notFound' }
  | { state: 'error'; message: string };

export interface Preferences {
  syncOffsetMs: number;
  problem: string | null;
  lightTaskbar: boolean;
  layout: string;
  layoutNames: string[];
  styles: Record<string, string>;
  blocks: Record<string, string>;
  widget: WidgetSettings;
}

export interface WidgetSettings {
  enabled: boolean;
  layout: string;
  lyricsStyle: string;
  display: number;
  position: 'apps' | 'center' | 'tray';
  width: number;
  minWidth: number;
  margin: number;
  hideAfterPausedMinutes: number | null;
}
