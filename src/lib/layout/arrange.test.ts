import { describe, expect, it } from 'vitest';

import { add, duplicate, move, type Place, remove, wrap } from './arrange';
import { type Box, dropAt } from './drop';
import { valueAt } from './edit';
import { parseLayout } from './parse';

const LAYOUT = `// my widget
{
  "name": "Mine",
  "gap": 10,
  "row": [
    // the cover
    { "art": 34, "radius": 4 }, // big
    {
      "column": [
        { "lyrics": true },
        { "text": "{artist}", "size": 12 }
      ]
    },
    { "buttons": ["previous", "next"] }
    // the end
  ]
}
`;
const beside = (beside: (string | number)[], side: 'left' | 'right' | 'top' | 'bottom'): Place => ({
  beside,
  side,
});

describe('rearranging a file', () => {
  it('moves a block with its comments', () => {
    const { text, path } = move(LAYOUT, ['row', 0], beside(['row', 2], 'right'));
    expect(path).toEqual(['row', 2]);
    expect(text).toBe(`// my widget
{
  "name": "Mine",
  "gap": 10,
  "row": [
    {
      "column": [
        { "lyrics": true },
        { "text": "{artist}", "size": 12 }
      ]
    },
    { "buttons": ["previous", "next"] },
    // the cover
    { "art": 34, "radius": 4 } // big
    // the end
  ]
}
`);
  });

  it('keeps the text when nothing moves', () => {
    expect(move(LAYOUT, ['row', 0], beside(['row', 1], 'left')).text).toBe(LAYOUT);
    expect(move(LAYOUT, ['row', 0], beside([], 'left')).text).toBe(LAYOUT);
  });

  it('makes a column for a block dropped above another', () => {
    const { text, path } = move(LAYOUT, ['row', 0], beside(['row', 2], 'top'));
    expect(path).toEqual(['row', 1, 'column', 0]);
    expect(valueAt(text, ['row', 1])).toEqual({
      column: [{ art: 34, radius: 4 }, { buttons: ['previous', 'next'] }],
    });
    expect(text).toContain('// the cover');
    expect(() => parseLayout(text)).not.toThrow();
  });

  it('takes away a column that is not needed any more', () => {
    const { text } = move(LAYOUT, ['row', 1, 'column', 1], beside(['row', 0], 'left'));
    expect(valueAt(text, ['row'])).toEqual([
      { text: '{artist}', size: 12 },
      { art: 34, radius: 4 },
      { lyrics: true },
      { buttons: ['previous', 'next'] },
    ]);
    const options = LAYOUT.replace('"column": [', '"gap": 2, "column": [');
    const kept = remove(options, ['row', 1, 'column', 1]);
    expect(valueAt(kept, ['row', 1])).toEqual({ gap: 2, column: [{ lyrics: true }] });
    const gone = remove(kept, ['row', 1, 'column', 0]);
    expect(valueAt(gone, ['row', 1])).toEqual({ buttons: ['previous', 'next'] });
  });

  it('puts a new outermost block around everything', () => {
    const { text, path } = add(LAYOUT, { progress: 2, color: 'accent' }, beside([], 'bottom'));
    expect(path).toEqual(['column', 1]);
    expect(text).toBe(`// my widget
{
  "name": "Mine",
  "column": [
    {
      "gap": 10,
      "row": [
        // the cover
        { "art": 34, "radius": 4 }, // big
        {
          "column": [
            { "lyrics": true },
            { "text": "{artist}", "size": 12 }
          ]
        },
        { "buttons": ["previous", "next"] }
        // the end
      ]
    },
    { "progress": 2, "color": "accent" }
  ]
}
`);
    const single = add('{ "name": "A", "text": "{title}" }', { art: 34 }, beside([], 'left'));
    expect(valueAt(single.text, [])).toEqual({
      name: 'A',
      row: [{ art: 34 }, { text: '{title}' }],
    });
  });

  it('keeps short lists on one line and breaks long ones', () => {
    const short = '{ "row": [{ "art": 34 }] }';
    const { text } = add(short, { spacer: 8 }, beside(['row', 0], 'right'));
    expect(text).toBe('{ "row": [{ "art": 34 }, { "spacer": 8 }] }');
    const long = add(text, { text: '{title} '.repeat(9) }, beside(['row', 0], 'left')).text;
    expect(long.split('\n')).toHaveLength(5);
    expect(() => parseLayout(long)).not.toThrow();
  });

  it('copies, wraps and removes', () => {
    const copied = duplicate(LAYOUT, ['row', 1]);
    expect(copied.path).toEqual(['row', 2]);
    expect(valueAt(copied.text, ['row', 2])).toEqual(valueAt(LAYOUT, ['row', 1]));
    const wrapped = wrap(LAYOUT, ['row', 0], 'column');
    expect(valueAt(wrapped.text, wrapped.path)).toEqual({ art: 34, radius: 4 });
    expect(wrapped.path).toEqual(['row', 0, 'column', 0]);
    const empty = remove('{ "row": [{ "art": 34 }] }', ['row', 0]);
    expect(empty).toBe('{ "row": [] }');
    expect(add(empty, { art: 20 }, { in: [] }).text).toBe('{ "row": [{ "art": 20 }] }');
  });

  it('does not put a block into itself', () => {
    const inside = beside(['row', 1, 'column', 0], 'left');
    expect(() => move(LAYOUT, ['row', 1], inside)).toThrow('itself');
    expect(() => move(LAYOUT, [], inside)).toThrow();
    expect(() => remove(LAYOUT, [])).toThrow();
  });

  it('always leaves a valid layout with the same blocks', () => {
    const paths = [
      ['row', 0],
      ['row', 1],
      ['row', 1, 'column', 0],
      ['row', 1, 'column', 1],
      ['row', 2],
    ];
    const names = (text: string) => text.match(/art|lyrics|artist|buttons|\/\/ \w+/g)?.sort();
    for (const from of paths) {
      for (const to of [[], ...paths]) {
        if (from.every((step, i) => to[i] === step)) continue;
        for (const side of ['left', 'right', 'top', 'bottom'] as const) {
          const { text, path } = move(LAYOUT, from, beside(to, side));
          const what = `${from.join()} to ${side} of ${to.join()}\n${text}`;
          expect(() => parseLayout(text), what).not.toThrow();
          expect(names(text), what).toEqual(names(LAYOUT));
          expect(valueAt(text, path), what).toEqual(valueAt(LAYOUT, from));
        }
      }
    }
  });
});

describe('dropping on the widget', () => {
  const box = (
    path: Box['path'],
    kind: Box['kind'],
    [left, top, right, bottom]: [number, number, number, number],
  ): Box => ({ path, kind, left, top, right, bottom });
  const boxes = [
    box([], 'row', [10, 10, 500, 90]),
    box(['row', 0], 'art', [10, 10, 90, 90]),
    box(['row', 1], 'column', [110, 20, 400, 80]),
    box(['row', 1, 'column', 0], 'lyrics', [110, 20, 400, 50]),
    box(['row', 1, 'column', 1], 'text', [110, 50, 400, 80]),
    box(['row', 2], 'buttons', [420, 30, 500, 70]),
  ];
  const at = (x: number, y: number, moved?: Box['path']) => dropAt(boxes, x, y, moved)?.place;

  it('goes beside, above or below what is there', () => {
    expect(at(30, 50)).toEqual(beside(['row', 0], 'left'));
    expect(at(70, 50)).toEqual(beside(['row', 0], 'right'));
    expect(at(50, 12)).toEqual(beside(['row', 0], 'top'));
    expect(at(250, 25)).toEqual(beside(['row', 1, 'column', 0], 'top'));
    expect(at(250, 77)).toEqual(beside(['row', 1, 'column', 1], 'bottom'));
    expect(at(115, 35)).toEqual(beside(['row', 1], 'left'));
  });

  it('knows the gaps and the room around', () => {
    expect(at(96, 50)).toEqual(beside(['row', 0], 'right'));
    expect(at(5, 50)).toEqual(beside([], 'left'));
    expect(at(250, 95)).toEqual(beside([], 'bottom'));
    expect(dropAt([box([], 'row', [0, 0, 9, 9])], 5, 5)?.place).toEqual({ in: [] });
  });

  it('stays where it is when dropped on itself', () => {
    expect(at(50, 50, ['row', 0])).toBeUndefined();
    expect(at(250, 35, ['row', 1])).toBeUndefined();
  });
});
