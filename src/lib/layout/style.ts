import type { Node } from 'jsonc-parser';

import {
  choice,
  color,
  Mistake,
  number,
  onOff,
  type Rule,
  show,
  template,
  text,
  type Values,
  readFields,
} from './rules';

const idle: Rule<string[]> = {
  schema: {
    type: 'array',
    items: template.schema,
    description:
      'Lines to show when nothing is sung: while paused, before the first line and without synced lyrics.',
  },
  control: { type: 'lines' },
  read(node) {
    if (node.type === 'array') return (node.children ?? []).map((child) => template.read(child));
    throw new Mistake(`should be a list in [ ], not ${show(node)}`, node.offset);
  },
};

export const STYLE = {
  before: number(0, 3, 'How many lines to show before the one being sung.'),
  after: number(0, 3, 'How many lines to show after the one being sung.'),
  align: choice(['left', 'center', 'right'], 'Where lines go when there is room to spare.'),
  gap: number(0, 20, 'Room between lines, in pixels.'),
  font: text('A font on this computer.'),
  cjkFont: text('A font for Chinese, Japanese and Korean, for what the other one lacks.'),
  size: number(6, 40, 'Of the line being sung, in pixels.'),
  otherSize: number(6, 40, 'Of the other lines, in pixels.'),
  weight: number(100, 900, 'Of the line being sung. 400 is regular, 600 is bold.'),
  otherWeight: number(100, 900, 'Of the other lines.'),
  italic: onOff('Slanted.'),
  outline: number(0, 6, 'Thickness of a line around the letters, in pixels.'),
  outlineColor: color('Of the outline.'),
  shadow: number(0, 20, 'How far a shadow spreads, in pixels.'),
  shadowColor: color('Of the shadow. A bright one looks like a glow.'),
  sung: color('Of the lines that are over.'),
  singing: color('Of the line being sung, or of its sung words when words is on.'),
  upcoming: color('Of the lines, and words, still to come.'),
  long: choice(
    ['shrink', 'scroll', 'wrap', 'cut'],
    'A line that does not fit gets smaller, moves along as it is sung, takes two rows or ends in dots.',
  ),
  change: choice(['none', 'fade', 'slide', 'roll'], 'How the next line arrives.'),
  duration: number(0, 2000, 'How long that takes, in milliseconds.'),
  easing: choice(['smooth', 'linear', 'bounce'], 'How it speeds up and slows down.'),
  words: {
    ...choice(
      ['none', 'fill', 'glow', 'grow'],
      'What the words do as they are sung. Only for songs with word timing, unless guessWords is on.',
    ),
    about: 'Only where the timing of the words is known or guessed.',
  },
  guessWords: onOff('Without word timing, spread the words evenly over the line.'),
  pause: {
    ...template,
    schema: {
      type: 'string',
      description:
        'For a pause in the singing: dots, or any words and placeholders, such as ♪ or {title}. Empty shows nothing.',
      examples: ['dots', '♪', '{title}', ''],
    },
  },
  idle,
};

export const DEFAULTS = {
  before: 0,
  after: 1,
  align: 'left',
  gap: 0,
  font: '',
  cjkFont: '',
  size: 14,
  otherSize: 12,
  weight: 600,
  otherWeight: 400,
  italic: false,
  outline: 0,
  outlineColor: '#000',
  shadow: 0,
  shadowColor: '#000',
  sung: 'var(--muted)',
  singing: 'var(--text)',
  upcoming: 'var(--muted)',
  long: 'shrink',
  change: 'fade',
  duration: 180,
  easing: 'smooth',
  words: 'none',
  guessWords: false,
  pause: '♪',
  idle: ['{title}', '{artist}'],
} satisfies Required<Values<typeof STYLE>>;

export const STYLE_GROUPS: Record<string, (keyof typeof STYLE)[]> = {
  Colour: ['singing', 'upcoming', 'sung'],
  Movement: ['words', 'guessWords', 'change', 'duration', 'easing', 'long'],
  Lines: ['before', 'after', 'align', 'gap'],
  Font: ['size', 'weight', 'otherSize', 'otherWeight', 'italic', 'font', 'cjkFont'],
  Edges: ['outline', 'outlineColor', 'shadow', 'shadowColor'],
  'Nothing to sing': ['pause', 'idle'],
};

export type Style = Required<Values<typeof STYLE>>;

const FILE = { $schema: text(''), name: text('What to call it.'), ...STYLE };

export function readStyle(node: Node): Partial<Style> {
  if (node.type !== 'object') {
    throw new Mistake(`There should be options in { } here, not ${show(node)}`, node.offset);
  }
  return readFields(node, FILE, 'A lyrics style');
}

export function mergeStyle(
  style: Partial<Style>,
  block: Partial<Style> & { color?: string },
): Style {
  const merged: Record<string, unknown> = { ...DEFAULTS, ...style };
  if (block.color !== undefined) merged.singing = block.color;
  for (const name of Object.keys(STYLE) as (keyof Style)[]) {
    if (block[name] !== undefined) merged[name] = block[name];
  }
  return merged as unknown as Style;
}

export function styleSchema(): object {
  return {
    $schema: 'http://json-schema.org/draft-07/schema#',
    title: 'lyra lyrics style',
    description: 'How lyrics look in the lyra taskbar widget. Leave out what should stay normal.',
    allowTrailingCommas: true,
    type: 'object',
    properties: Object.fromEntries(Object.entries(FILE).map(([name, rule]) => [name, rule.schema])),
    additionalProperties: false,
  };
}
