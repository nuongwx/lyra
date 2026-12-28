import { activeLine, formatTime } from '../lyrics';
import type { LyricLine, LyricsState, Playback } from '../types';

export const PLACEHOLDERS = {
  line: 'The line being sung. Empty while paused, before the first line and without synced lyrics',
  nextLine: 'The next line with words. Empty whenever line is',
  previousLine: 'The previous line with words',
  title: 'The name of the song',
  artist: 'Who it is by',
  album: 'The album',
  player: 'The app that is playing',
  position: 'How far into the song, such as 1:23',
  duration: 'How long the song is',
} as const;

export const STATES = {
  playing: 'Music is playing',
  paused: 'Music is paused',
  singing: 'There is a line to show, so {line} is not empty',
  synced: 'There are lyrics with timing',
  unsynced: 'There are lyrics, but without timing',
  noLyrics: 'No lyrics were found',
  instrumental: 'The song has no words',
  hover: 'The mouse is over the widget',
} as const;

export type Placeholder = keyof typeof PLACEHOLDERS;
export type State = keyof typeof STATES;

export interface Facts {
  values: Record<Placeholder, string>;
  states: ReadonlySet<State>;
  progress: { song: number; line: number };
  sung: Sung | null;
  playback: Playback;
}

export interface Sung {
  lines: LyricLine[];
  index: number;
  ms: number;
  endMs: number;
}

export type Condition = { not: boolean } & (
  { state: State } | { compare: '<' | '>'; width: number }
);

export function facts(
  playback: Playback,
  lyrics: LyricsState,
  positionMs: number,
  lyricsMs: number,
): Facts {
  const { track, status } = playback;
  const playing = status === 'playing';
  const states = new Set<State>([playing ? 'playing' : 'paused']);
  const values: Facts['values'] = {
    line: '',
    nextLine: '',
    previousLine: '',
    title: track.title,
    artist: track.artist,
    album: track.album,
    player: playback.playerName,
    position: formatTime(positionMs),
    duration: track.durationMs === null ? '' : formatTime(track.durationMs),
  };
  let sung: Sung | null = null;
  const progress = { song: part(positionMs, 0, track.durationMs), line: 0 };

  if (lyrics.state === 'notFound' || lyrics.state === 'error') states.add('noLyrics');
  if (lyrics.state === 'found') {
    const { synced, instrumental, lines } = lyrics.lyrics;
    states.add(instrumental ? 'instrumental' : synced ? 'synced' : 'unsynced');
    const index = synced && playing ? activeLine(lines, lyricsMs) : -1;
    const line = lines[index];
    if (line) {
      const hasWords = ({ text }: { text: string }) => text !== '';
      values.line = line.text || '♪';
      values.nextLine = lines.slice(index + 1).find(hasWords)?.text ?? '';
      values.previousLine = lines.slice(0, index).findLast(hasWords)?.text ?? '';
      const end = lines[index + 1]?.timeMs ?? track.durationMs;
      progress.line = part(lyricsMs, line.timeMs ?? 0, end);
      states.add('singing');
      sung = { lines, index, ms: lyricsMs, endMs: end ?? Infinity };
    }
  }
  return { values, states, progress, sung, playback };
}

function part(now: number, start: number, end: number | null): number {
  if (end === null || end <= start) return 0;
  return Math.round(Math.min(Math.max((now - start) / (end - start), 0), 1) * 1000) / 1000;
}

export function fill(text: string, values: Facts['values']): string {
  return text.replace(/\{([\w|]+)\}/g, (_, names: string) => {
    const known = names.split('|') as Placeholder[];
    return known.map((name) => values[name]).find((value) => value !== '') ?? '';
  });
}

export function holds(conditions: Condition[], states: ReadonlySet<State>, width: number): boolean {
  return conditions.every((condition) => {
    const met =
      'state' in condition
        ? states.has(condition.state)
        : condition.compare === '<'
          ? width < condition.width
          : width > condition.width;
    return met !== condition.not;
  });
}
