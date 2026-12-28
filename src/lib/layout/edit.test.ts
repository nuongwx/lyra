import { describe, expect, it } from 'vitest';

import { change, outline, valueAt } from './edit';
import { parseLayout } from './parse';
import { fieldsOf, NORMAL, WHOLE } from './spec';
import { STYLE, STYLE_GROUPS } from './style';

const LAYOUT = `{
  "gap": 10,
  "row": [
    // the cover
    { "art": 34, "radius": 4 }, // big
    { "column": [{ "text": "{title}" }, { "buttons": ["previous", "next"] }] }
  ]
}
`;

describe('changing a file', () => {
  it('touches only the value', () => {
    expect(change(LAYOUT, ['row', 0, 'radius'], 9)).toBe(
      LAYOUT.replace('"radius": 4', '"radius": 9'),
    );
    expect(change(LAYOUT, ['row', 0, 'opacity'], 0.5)).toBe(
      LAYOUT.replace('"radius": 4', '"radius": 4, "opacity": 0.5'),
    );
    expect(change(LAYOUT, ['accent'], '#fff')).toBe(
      LAYOUT.replace('  ]\n}', '  ],\n  "accent": "#fff"\n}'),
    );
    const own = { icon: 'folder', click: { open: 'D:/Music' } };
    expect(change(LAYOUT, ['row', 1, 'column', 1, 'buttons'], ['next', own])).toBe(
      LAYOUT.replace(
        '["previous", "next"]',
        '["next", { "icon": "folder", "click": { "open": "D:/Music" } }]',
      ),
    );
  });

  it('takes values out again', () => {
    const removed = change(LAYOUT, ['row', 0, 'radius'], undefined);
    expect(removed).toBe(LAYOUT.replace(', "radius": 4', ''));
    expect(valueAt(removed, ['row', 0, 'radius'])).toBeUndefined();
    expect(valueAt(removed, ['row', 0, 'art'])).toBe(34);
    expect(change(LAYOUT, ['gap'], undefined)).toContain('// the cover');
  });

  it('keeps text with special characters', () => {
    const text = 'a "quoted" $& \\ word';
    const changed = change(LAYOUT, ['row', 1, 'column', 0, 'text'], text);
    expect(valueAt(changed, ['row', 1, 'column', 0, 'text'])).toBe(text);
  });
});

it('lists the blocks from the outside in', () => {
  expect(outline(LAYOUT).map(({ kind, level, hint }) => [level, kind, hint])).toEqual([
    [0, 'row', ''],
    [1, 'art', ''],
    [1, 'column', ''],
    [2, 'text', '{title}'],
    [2, 'buttons', ''],
  ]);
  expect(outline(LAYOUT)[3]?.path).toEqual(['row', 1, 'column', 0]);
});

describe('the Customize window', () => {
  it('can change every option', () => {
    for (const kind of Object.keys(NORMAL) as (keyof typeof NORMAL)[]) {
      const { value, own, shared } = fieldsOf(kind);
      for (const [name, rule] of Object.entries({ ...own, ...shared })) {
        if (kind === 'custom' && name === 'options') continue;
        expect(rule.control, `${kind}.${name}`).toBeDefined();
      }
      const isContainer = kind === 'row' || kind === 'column';
      expect(value.control !== undefined, kind).toBe(!isContainer);
    }
    for (const rule of Object.values(WHOLE)) expect(rule.control).toBeDefined();
  });

  it('has a heading for every option of a style', () => {
    expect(Object.values(STYLE_GROUPS).flat().sort()).toEqual(Object.keys(STYLE).sort());
  });

  it('makes files that are valid', () => {
    expect(() => parseLayout(change(LAYOUT, ['row', 0, 'width'], 'content'))).not.toThrow();
    expect(() => parseLayout(change(LAYOUT, ['row', 0, 'width'], 'wide'))).toThrow('Line 5');
  });
});
