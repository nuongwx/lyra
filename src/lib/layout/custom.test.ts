import { describe, expect, it } from 'vitest';

import { withOptions } from './custom';
import { parseCustom, parseLayout } from './parse';
import { customBlocks } from './spec';

const texts = (files: Record<string, string>) =>
  Object.fromEntries(
    Object.entries(files).map(([path, text]) => [path.replace(/^.*\/|\.\w+$/g, ''), text]),
  );
const blocks = texts(
  import.meta.glob<string>('/blocks/*.html', { query: '?raw', import: 'default', eager: true }),
);
const layouts = texts(
  import.meta.glob<string>('/layouts/*.jsonc', { query: '?raw', import: 'default', eager: true }),
);

const block = (json: string) =>
  `<p>hi</p>\n<script type="application/json" id="lyra">${json}</script>`;
const mistake = (run: () => unknown) => {
  try {
    run();
  } catch (error) {
    return (error as Error).message;
  }
  return 'no mistake';
};

describe('custom blocks', () => {
  it('has built-in ones that say what they are for', () => {
    expect(Object.keys(blocks).sort()).toEqual(['record', 'starter', 'waves']);
    for (const html of Object.values(blocks)) {
      const { about, options, normal } = parseCustom(html);
      expect(about).not.toBe('');
      expect(Object.keys(options)).toEqual(Object.keys(normal));
      for (const rule of Object.values(options)) expect(rule.control).toBeDefined();
    }
  });

  it('fits the options that the built-in layouts give them', () => {
    for (const text of Object.values(layouts)) {
      for (const { value, options } of customBlocks(parseLayout(text).block)) {
        expect(() => withOptions(value, parseCustom(blocks[value] ?? ''), options)).not.toThrow();
      }
    }
  });

  it('needs no description', () => {
    expect(parseCustom('<b>hi</b>')).toMatchObject({ clicks: false, height: 40, options: {} });
  });

  it('fills in the options that are not set', () => {
    const custom = parseCustom(
      block('{ "options": { "speed": { "number": 2, "to": 5 }, "ink": { "color": "accent" } } }'),
    );
    expect(custom.normal).toEqual({ speed: 2, ink: 'var(--accent)' });
    expect(withOptions('x', custom, { speed: 4 })).toEqual({ speed: 4, ink: 'var(--accent)' });
    expect(mistake(() => withOptions('x', custom, { sped: 4 }))).toBe(
      'The block “x” has no “sped”. It can have speed or ink',
    );
    expect(mistake(() => withOptions('x', custom, { speed: 9 }))).toBe(
      '“speed” of the block “x” should be a number from 0 to 5, not 9',
    );
  });

  it('explains mistakes with the line in the HTML', () => {
    const said = (json: string) => mistake(() => parseCustom(block(json)));
    expect(said('{\n "wdith": 3 }')).toContain('Line 3: A block has no “wdith”');
    expect(said('{ "options": { "a": 4 } }')).toContain('Line 2: The option “a” needs one of');
    expect(said('{ "options": { "a": { "number": 9, "to": 5 } } }')).toContain('from 0 to 5');
    expect(said('{ "options": { "a": { "choice": "x", "of": ["y"] } } }')).toContain('“x”');
    expect(said('{ "options": { "accent": { "text": "" } } }')).toContain('can’t be called');
    expect(said('{ "options": [] }')).toContain('options in { }');
    expect(said('{ "options": { "a": { "color": "#12" } } }')).toContain('a colour');
  });
});

describe('level 3 in a layout', () => {
  it('takes CSS as one text or as lines', () => {
    const css = (value: string) => parseLayout(`{ "row": [], "css": ${value} }`).look.css;
    expect(css('".art { color: red }"')).toBe('.art { color: red }');
    expect(css('[".art {", "}"]')).toBe('.art {\n}');
    expect(mistake(() => css('4'))).toContain('“css” should be text');
  });

  it('checks names and options as far as the layout alone can tell', () => {
    const { block } = parseLayout(
      '{ "custom": "record", "options": { "seconds": 2 }, "behind": true, "class": "big blue" }',
    );
    expect(customBlocks(block)).toEqual([
      { kind: 'custom', value: 'record', options: { seconds: 2 }, behind: true, class: 'big blue' },
    ]);
    expect(mistake(() => parseLayout('{ "custom": "a", "class": "2" }'))).toContain('letters');
    expect(mistake(() => parseLayout('{ "custom": "a", "options": { "b": [] } }'))).toContain(
      'texts, numbers',
    );
  });
});
