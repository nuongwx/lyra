import { describe, expect, it } from 'vitest';

import type { LyricsState, Playback } from '../types';
import { facts, fill, holds } from './facts';
import { parseLayout, parseStyle } from './parse';
import { rows, sungPart } from './rows';
import { schema, styleNames } from './spec';
import { mergeStyle, styleSchema } from './style';

const builtIn = import.meta.glob<string>('/layouts/*.jsonc', {
  query: '?raw',
  import: 'default',
  eager: true,
});

const builtInStyles = import.meta.glob<string>('/styles/*.jsonc', {
  query: '?raw',
  import: 'default',
  eager: true,
});

const mistake = (text: string, parse: (text: string) => unknown = parseLayout) => {
  try {
    parse(text);
  } catch (error) {
    return (error as Error).message;
  }
  return 'no mistake';
};

describe('layout files', () => {
  it('has built-in ones that are all valid', () => {
    expect(Object.keys(builtIn).length).toBeGreaterThanOrEqual(5);
    for (const [path, text] of Object.entries(builtIn)) {
      expect(() => parseLayout(text), path).not.toThrow();
    }
  });

  it('keeps the schema files up to date', async () => {
    const text = (schema: object) => `${JSON.stringify(schema, null, 2)}\n`;
    await expect(text(schema())).toMatchFileSnapshot('../../../layouts/layout.schema.json');
    await expect(text(styleSchema())).toMatchFileSnapshot('../../../styles/style.schema.json');
  });

  it('points only at definitions that exist', () => {
    const root = schema() as { $defs: Record<string, unknown> };
    const used = [...JSON.stringify(root).matchAll(/#\/\$defs\/([\w.]+)/g)].map(([, name]) => name);
    expect(used.filter((name) => !(String(name) in root.$defs))).toEqual([]);
  });

  it('allows comments and trailing commas', () => {
    expect(parseLayout('{ "text": "{title}", /* hi */ "size": 12, }').block).toEqual({
      kind: 'text',
      value: '{title}',
      size: 12,
    });
  });

  it('reads nested blocks, buttons and what goes for the whole layout', () => {
    const { block, look } = parseLayout(`{
      "accent": "#ffd08a", "row": [
        { "buttons": ["next", { "icon": "folder", "click": { "open": "D:/Music" } }] },
        { "text": "x", "color": "muted", "when": "playing and not hover and width > 240" }
      ] }`);
    expect(look.accent).toBe('#ffd08a');
    expect(block).toMatchObject({
      kind: 'row',
      value: [
        {
          kind: 'buttons',
          value: [
            { icon: 'next', click: 'next', label: 'Next song' },
            { icon: 'folder', click: { open: 'D:/Music' }, label: 'Open D:/Music' },
          ],
        },
        {
          color: 'var(--muted)',
          when: [
            { not: false, state: 'playing' },
            { not: true, state: 'hover' },
            { not: false, compare: '>', width: 240 },
          ],
        },
      ],
    });
  });

  it('says what is wrong and on which line', () => {
    expect(mistake('{\n  "text": "a",\n  "colour": "red"\n}')).toMatch(
      /^Line 3: “text” has no “colour”\. It can have .*color/,
    );
    expect(mistake('{ "row": [\n{ "text": "a", "size": "big" } ] }')).toBe(
      'Line 2: “size” should be a number from 6 to 40, not “big”',
    );
    expect(mistake('{ "text": "{titel}" }')).toContain('“text” has “{titel}”, which is not known');
    expect(mistake('{ "text": "a", "when": "sunny" }')).toContain('“when” has “sunny”');
    expect(mistake('{ "buttons": ["fly"] }')).toContain('“buttons” has “fly”');
    expect(mistake('{ "size": 3 }')).toContain('needs one of row, column');
    expect(mistake('{ "text": "a", "art": 3 }')).toContain('both “text” and “art”');
    expect(mistake('{ "row": [\n  "text"\n] }')).toContain('Line 2: There should be a block');
    expect(mistake('{ "art": 34 "size": 3 }')).toContain('comma missing');
    expect(mistake('{ "text": "a", "click": "seek" }')).toContain('“click” should be');
    expect(mistake('')).toContain('empty');
  });

  it('does not take over names every object has', () => {
    expect(mistake('{ "text": "{constructor}" }')).toContain('not known');
    expect(mistake('{ "text": "a", "toString": 1 }')).toContain('has no “toString”');
  });

  it('limits how much there can be', () => {
    const deep = (levels: number): string =>
      levels === 1 ? '{ "text": "a" }' : `{ "row": [${deep(levels - 1)}] }`;
    expect(mistake(deep(8))).toBe('no mistake');
    expect(mistake(deep(9))).toContain('levels deep');
    const wide = Array(64).fill('{ "spacer": 1 }').join();
    expect(mistake(`{ "row": [${wide}] }`)).toContain('65 blocks');
  });
});

const playback: Playback = {
  playerId: 'p',
  playerName: 'P',
  track: { title: 'Title', artist: 'Artist', album: '', durationMs: 10_000 },
  status: 'playing',
  positionMs: 0,
  rate: 1,
  shuffle: null,
  repeat: null,
};
const synced: Extract<LyricsState, { state: 'found' }> = {
  state: 'found',
  lyrics: {
    provider: 'test',
    synced: true,
    instrumental: false,
    lines: [
      { timeMs: 1_000, text: 'one', words: [] },
      { timeMs: 2_000, text: '', words: [] },
      { timeMs: 3_000, text: 'two', words: [] },
    ],
  },
};

describe('facts', () => {
  const at = (ms: number, lyrics: LyricsState = synced, status: Playback['status'] = 'playing') =>
    facts({ ...playback, status }, lyrics, ms, ms);

  it('knows the lines around the current one', () => {
    expect(at(1_500).values).toMatchObject({ previousLine: '', line: 'one', nextLine: 'two' });
    expect(at(2_500).values).toMatchObject({ previousLine: 'one', line: '♪', nextLine: 'two' });
    expect(at(9_000).values).toMatchObject({ previousLine: 'one', line: 'two', nextLine: '' });
  });

  it('has no line before the first, while paused, and without timing', () => {
    const plain = { ...synced, lyrics: { ...synced.lyrics, synced: false } };
    for (const { values } of [at(0), at(1_500, synced, 'paused'), at(1_500, plain)]) {
      expect(values).toMatchObject({ line: '', nextLine: '', previousLine: '' });
    }
    expect([...at(0, plain).states]).toEqual(['playing', 'unsynced']);
    expect(at(1_500).states.has('singing')).toBe(true);
    expect(at(1_500, synced, 'paused').states.has('singing')).toBe(false);
    expect([...at(0, { state: 'notFound' }, 'paused').states]).toEqual(['paused', 'noLyrics']);
  });

  it('measures the song and the line', () => {
    expect(at(2_500).progress).toEqual({ song: 0.25, line: 0.5 });
    expect(at(6_500).progress).toEqual({ song: 0.65, line: 0.5 });
  });

  it('fills in text, falling back to the next name', () => {
    expect(fill('{line|title}', at(0).values)).toBe('Title');
    expect(fill('{line|title}', at(1_500).values)).toBe('one');
    expect(fill('{title} · {artist} {album}', at(0).values)).toBe('Title · Artist ');
  });

  it('checks conditions', () => {
    const { block } = parseLayout(
      '{ "text": "a", "when": "playing and not hover and width > 99" }',
    );
    const check = (states: ('playing' | 'hover')[], width: number) =>
      holds(block.when ?? [], new Set(states), width);
    expect(check(['playing'], 100)).toBe(true);
    expect(check(['playing', 'hover'], 100)).toBe(false);
    expect(check(['playing'], 99)).toBe(false);
    expect(check([], 100)).toBe(false);
  });
});

describe('lyrics styles', () => {
  const at = (ms: number, lyrics: LyricsState = synced) => facts(playback, lyrics, ms, ms);
  const style = (text = '{}', block = {}) => mergeStyle(parseStyle(text), block);
  const texts = (ms: number, text?: string) =>
    rows(at(ms), style(text)).map(({ role, text, dots }) => [role, dots ? '...' : text]);

  it('has built-in ones that are all valid, and used by name', () => {
    expect(Object.keys(builtInStyles).length).toBeGreaterThanOrEqual(6);
    for (const [path, text] of Object.entries(builtInStyles)) {
      expect(() => parseStyle(text), path).not.toThrow();
    }
    const { block } = parseLayout('{ "row": [{ "lyrics": "karaoke" }, { "lyrics": true }] }');
    expect(styleNames(block)).toEqual(['karaoke', true]);
  });

  it('says what is wrong and on which line', () => {
    expect(mistake('{\n "words": "explode"\n}', parseStyle)).toBe(
      'Line 2: “words” should be none, fill, glow or grow, not “explode”',
    );
    expect(mistake('{ "sise": 3 }', parseStyle)).toContain('A lyrics style has no “sise”');
    expect(mistake('[]', parseStyle)).toContain('options in { }');
    expect(mistake('{ "lyrics": 3 }')).toContain('“lyrics” should be');
  });

  it('lets the block win over the style, and the style over the defaults', () => {
    const merged = style('{ "size": 20, "weight": 700, "singing": "accent" }', {
      size: 15,
      color: '#123456',
      when: [],
    });
    expect(merged).toMatchObject({ size: 15, weight: 700, singing: '#123456', change: 'fade' });
    expect(merged).not.toHaveProperty('when');
    expect(style('{}', { color: 'red', singing: 'blue' }).singing).toBe('blue');
  });

  it('shows the lines around the current one, without empty ones', () => {
    expect(texts(1_500)).toEqual([
      ['singing', 'one'],
      ['upcoming', 'two'],
    ]);
    expect(texts(3_500, '{ "before": 1 }')).toEqual([
      ['sung', 'one'],
      ['singing', 'two'],
    ]);
  });

  it('fills pauses the way the style says', () => {
    expect(texts(2_500, '{ "after": 0 }')).toEqual([['singing', '♪']]);
    expect(texts(2_500, '{ "after": 0, "pause": "dots" }')).toEqual([['singing', '...']]);
    expect(texts(2_500, '{ "after": 0, "pause": "{title}" }')).toEqual([['singing', 'Title']]);
  });

  it('has something to show before the first line', () => {
    expect(texts(0)).toEqual([
      ['singing', 'Title'],
      ['upcoming', 'Artist'],
    ]);
    expect(texts(0, '{ "after": 0, "idle": ["{artist}", "x"] }')).toEqual([['singing', 'Artist']]);
  });

  it('keeps the key of a line as it moves up', () => {
    const next = rows(at(1_500), style())[1]?.key;
    expect(rows(at(3_500), style())[0]?.key).toBe(next);
  });

  it('uses real word timing, and only guesses when asked', () => {
    const line = { timeMs: 1_000, text: 'la di 歌詞', words: [] };
    const words = [
      { timeMs: 1_000, endMs: null, text: 'la ' },
      { timeMs: 1_200, endMs: 1_300, text: 'di' },
    ];
    const wordsOf = (
      lines: Extract<LyricsState, { state: 'found' }>['lyrics']['lines'],
      text: string,
    ) => rows(at(1_100, { ...synced, lyrics: { ...synced.lyrics, lines } }), style(text))[0]?.words;

    expect(wordsOf([{ ...line, words }], '{ "words": "fill" }')).toEqual([
      { text: 'la ', startMs: 1_000, endMs: 1_200 },
      { text: 'di', startMs: 1_200, endMs: 1_300 },
    ]);
    expect(wordsOf([{ ...line, words }], '{}')).toEqual([]);
    expect(wordsOf([line], '{ "words": "fill" }')).toEqual([]);
    const guessed = wordsOf([line], '{ "words": "fill", "guessWords": true }');
    expect(guessed?.map(({ text }) => text)).toEqual(['la ', 'di ', '歌', '詞']);
    expect(guessed?.at(-1)?.endMs).toBeCloseTo(1_000 + 8 * 130);
  });

  it('knows how much of a word is sung', () => {
    const word = { text: 'la', startMs: 100, endMs: 200 };
    expect([50, 100, 150, 200, 900].map((ms) => sungPart(word, ms))).toEqual([0, 0, 0.5, 1, 1]);
    expect(sungPart({ ...word, endMs: 100 }, 101)).toBe(1);
  });
});
