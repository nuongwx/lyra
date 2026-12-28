import cover from '../assets/sample-cover.svg?no-inline';
import type { LyricLine, Lyrics, LyricsState, Song } from './types';

const WORDS = [
  'Streetlights hum a tune for no one',
  'Windows fold their yellow squares away',
  '',
  'I was counting every corner',
  'You were counting every day',
  'And the river kept its own time under all the bridges we had ever thought to name',
  'Slow, slow, slow',
  'Let the morning find us walking',
  'Let the morning find us home',
];
export const LINE_MS = 3_000;
const BREATH_MS = 600;
const DURATION_MS = (WORDS.length + 1) * LINE_MS;

function line(text: string, i: number, timing: 'words' | 'lines' | 'none'): LyricLine {
  const timeMs = (i + 1) * LINE_MS;
  const parts = timing === 'words' ? (text.match(/\S+\s*/g) ?? []) : [];
  const each = (LINE_MS - BREATH_MS) / Math.max(parts.length, 1);
  return {
    timeMs: timing === 'none' ? null : timeMs,
    text,
    words: parts.map((part, n) => ({
      timeMs: Math.round(timeMs + n * each),
      endMs: Math.round(timeMs + (n + 1) * each),
      text: part,
    })),
  };
}

function lyrics(timing: 'words' | 'lines' | 'none'): Lyrics {
  const lines = WORDS.map((text, i) => line(text, i, timing));
  return { provider: 'sample', synced: timing !== 'none', instrumental: false, lines };
}

export const LYRICS = {
  idle: { state: 'idle' },
  searching: { state: 'searching' },
  words: { state: 'found', lyrics: lyrics('words') },
  synced: { state: 'found', lyrics: lyrics('lines') },
  plain: { state: 'found', lyrics: lyrics('none') },
  instrumental: {
    state: 'found',
    lyrics: { ...lyrics('none'), instrumental: true, lines: [] },
  },
  notFound: { state: 'notFound' },
  error: { state: 'error', message: 'LRCLIB: timed out' },
} satisfies Record<string, LyricsState>;

export const COVER = cover;

export const SONG: Song = {
  playerId: 'sample',
  playerName: 'Spotify',
  track: {
    title: 'Every Corner',
    artist: 'The Placeholder Band',
    album: 'Placeholders',
    durationMs: DURATION_MS,
  },
  status: 'playing',
  positionMs: 0,
  rate: 1,
  shuffle: false,
  repeat: 'off',
  songOffsetMs: 0,
};

export interface Situation {
  name: string;
  lyrics: LyricsState;
  atMs: number;
  paused?: boolean;
  hover?: boolean;
  narrow?: boolean;
  otherTheme?: boolean;
}

const during = (line: number, part: number) => (line + 1 + part) * LINE_MS;

export const SITUATIONS: Situation[] = [
  { name: 'Singing', lyrics: LYRICS.words, atMs: during(3, 0.45) },
  { name: 'Long line, no word timing', lyrics: LYRICS.synced, atMs: during(5, 0.45) },
  { name: 'Pause in the singing', lyrics: LYRICS.words, atMs: during(2, 0.5) },
  { name: 'Before the first line', lyrics: LYRICS.words, atMs: LINE_MS / 2 },
  { name: 'Paused', lyrics: LYRICS.words, atMs: during(3, 0.45), paused: true },
  { name: 'Lyrics without timing', lyrics: LYRICS.plain, atMs: during(3, 0.45) },
  { name: 'No lyrics', lyrics: LYRICS.notFound, atMs: during(3, 0.45) },
  { name: 'Mouse over it', lyrics: LYRICS.words, atMs: during(3, 0.45), hover: true },
  { name: 'Little room', lyrics: LYRICS.words, atMs: during(3, 0.45), narrow: true },
  { name: 'Other taskbar colour', lyrics: LYRICS.words, atMs: during(3, 0.45), otherTheme: true },
];
