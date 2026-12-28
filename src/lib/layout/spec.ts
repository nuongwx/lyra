import type { Node } from 'jsonc-parser';

import { type Action, type ActionName, ACTIONS, ICONS } from './actions';
import type { Values as CustomValues } from './custom';
import { type Condition, type State, STATES } from './facts';
import {
  choice,
  color,
  either,
  list,
  Mistake,
  number,
  numberOr,
  onOff,
  orList,
  readFields,
  type Rule,
  type Rules,
  show,
  template,
  text,
  type Values,
  yes,
} from './rules';
import { DEFAULTS, STYLE } from './style';

const actionNames = Object.keys(ACTIONS) as ActionName[];
const stateNames = Object.keys(STATES) as State[];

const CONDITION = `(not )?(${stateNames.join('|')}|width *[<>] *\\d+)`;

const when: Rule<Condition[]> = {
  schema: {
    type: 'string',
    pattern: `^${CONDITION}( and ${CONDITION})*$`,
    description: `Only there while this is true. Join with “and”, turn around with “not”. “width > 240” is the width of the widget in pixels.\n${list(STATES)}`,
    examples: [...stateNames, 'width > 240', 'playing and not hover'],
  },
  control: { type: 'text', insert: [...stateNames, 'width > 240'], join: ' and ' },
  about: 'Only there while this is true. “not” in front turns it around.',
  read(node) {
    return text('')
      .read(node)
      .trim()
      .split(/\s+and\s+/)
      .map((part): Condition => {
        const [, not, rest = ''] = /^(not\s+)?(.*)$/.exec(part) ?? [];
        const width = /^width\s*([<>])\s*(\d+)$/.exec(rest);
        if (width) {
          return { not: !!not, compare: width[1] as '<' | '>', width: Number(width[2]) };
        }
        const state = stateNames.find((name) => name === rest);
        if (state) return { not: !!not, state };
        throw new Mistake(
          `has “${part}”, which is not known. There is ${stateNames.join(', ')} and “width > 240”`,
          node.offset,
        );
      });
  },
};

function action<const Extra extends string>(extra: readonly Extra[]): Rule<Action | Extra> {
  const names = [...actionNames, ...extra];
  return {
    schema: {
      description: 'What a click does. { "open": "…" } opens a file, folder, program or link.',
      anyOf: [
        { enum: names },
        {
          type: 'object',
          properties: { open: { type: 'string' } },
          required: ['open'],
          additionalProperties: false,
        },
      ],
    },
    control: { type: 'choice', options: names, open: true },
    about: 'What a click does. It can also open a file, folder, program or link.',
    read(node) {
      const name = names.find((name) => name === node.value);
      if (name) return name;
      const [key, value] = node.children?.[0]?.children ?? [];
      if (node.type === 'object' && node.children?.length === 1 && key?.value === 'open' && value) {
        return { open: text('').read(value) };
      }
      throw new Mistake(
        `should be ${orList(names)}, or { "open": "a file or link" }, not ${show(node)}`,
        node.offset,
      );
    },
  };
}

const iconNames = Object.keys(ICONS);
const icon: Rule<string> = {
  schema: {
    description: 'A name, or the code of any Segoe Fluent Icons symbol, such as E8B7.',
    anyOf: [{ enum: iconNames }, { type: 'string', pattern: '^[0-9A-Fa-f]{4}$' }],
  },
  read(node) {
    const value: unknown = node.value;
    if (typeof value === 'string' && (Object.hasOwn(ICONS, value) || /^[\da-f]{4}$/i.test(value)))
      return value;
    throw new Mistake(
      `should be ${orList(iconNames)}, or a code such as E8B7, not ${show(node)}`,
      node.offset,
    );
  },
};

export interface Button {
  icon: string;
  label: string;
  click: Action;
}

const button: Rule<Button> = {
  schema: {
    anyOf: [
      { enum: actionNames },
      {
        type: 'object',
        description: 'Your own button.',
        properties: {
          icon: icon.schema,
          click: action([]).schema,
          label: { type: 'string', description: 'What it does, for screen readers.' },
        },
        required: ['icon', 'click'],
        additionalProperties: false,
      },
    ],
  },
  read(node) {
    const name = actionNames.find((name) => name === node.value);
    if (name) return { ...ACTIONS[name], click: name };
    if (node.type !== 'object') {
      throw new Mistake(
        `has ${show(node)}, which is not a button. There is ${orList(actionNames)}, or your own as { "icon": "folder", "click": … }`,
        node.offset,
      );
    }
    const own = readFields(node, { icon, click: action([]), label: text('') }, 'A button');
    if (own.icon === undefined || own.click === undefined) {
      throw new Mistake('has a button that needs both an icon and a click', node.offset);
    }
    const { click } = own;
    const label =
      own.label ?? (typeof click === 'string' ? ACTIONS[click].label : openLabel(click));
    return { icon: own.icon, label, click };
  },
};

function openLabel(click: { open: string } | { seek: number }): string {
  return 'open' in click ? `Open ${click.open}` : '';
}

const buttons: Rule<Button[]> = {
  schema: {
    type: 'array',
    items: { $ref: '#/$defs/button' },
    description: 'Buttons, in this order.',
  },
  control: { type: 'buttons' },
  read(node) {
    if (node.type === 'array') return (node.children ?? []).map((child) => button.read(child));
    throw new Mistake(`should be a list in [ ], not ${show(node)}`, node.offset);
  },
};

const blocks: Rule<Block[]> = {
  schema: { type: 'array', items: { $ref: '#/$defs/block' } },
  read(node) {
    if (node.type !== 'array') {
      throw new Mistake(`should be a list in [ ], not ${show(node)}`, node.offset);
    }
    return (node.children ?? []).map((child) => readBlock(child));
  },
};

const css: Rule<string> = {
  schema: {
    description:
      'Your own CSS for this widget. Blocks have their kind as a class, such as .text or .art, and the widget itself is :scope. A list has one line in each text.',
    anyOf: [{ type: 'string' }, { type: 'array', items: { type: 'string' } }],
    examples: ['.art { border-radius: 50% }'],
  },
  control: { type: 'code' },
  about:
    'Your own CSS. Blocks have their kind as a class, such as .text or .art, and the widget itself is :scope.',
  read(node) {
    if (node.type !== 'array') return text('').read(node);
    return (node.children ?? []).map((child) => text('').read(child)).join('\n');
  },
};

const className: Rule<string> = {
  schema: {
    type: 'string',
    pattern: '^[A-Za-z][\\w-]*( [A-Za-z][\\w-]*)*$',
    description: 'A name for your own CSS: “big” is .big there.',
  },
  control: { type: 'text' },
  read(node) {
    const value = text('').read(node);
    if (/^[a-z][\w-]*( [a-z][\w-]*)*$/i.test(value)) return value;
    throw new Mistake(`should be letters, numbers and -, not ${show(node)}`, node.offset);
  },
};

const customOptions: Rule<CustomValues> = {
  schema: {
    type: 'object',
    additionalProperties: { type: ['string', 'number', 'boolean'] },
    description: 'What this block lets you change. The file of the block says what there is.',
  },
  read(node) {
    if (node.type !== 'object') {
      throw new Mistake(`should be options in { }, not ${show(node)}`, node.offset);
    }
    const values: CustomValues = {};
    for (const { children: [key, value] = [] } of node.children ?? []) {
      if (!key || !value || !['string', 'number', 'boolean'].includes(value.type)) {
        throw new Mistake('should only have texts, numbers, true and false', node.offset);
      }
      values[String(key.value)] = value.value as string | number | boolean;
    }
    return values;
  },
};

const ALIGN = ['left', 'center', 'right'] as const;

const OPTIONS = {
  when,
  click: action([]),
  width: numberOr(
    number(1, 2000, ''),
    'content',
    'Pixels, or “content” to take only the room it needs.',
  ),
  padding: number(0, 40, 'Room inside the block, in pixels.'),
  color: color('Of the words and symbols.'),
  background: color('Behind the block.'),
  radius: number(0, 99, 'Round corners, in pixels.'),
  opacity: number(0, 1, 'From 0, invisible, to 1.'),
  behind: onOff('Behind the other blocks, as wide and high as the whole widget.'),
  class: className,
};

const gap = number(0, 100, 'Room between the parts, in pixels.');
const align = choice(ALIGN, 'Where it goes when there is room to spare.');

const OWN_OPTIONS = {
  row: { gap, align },
  column: { gap },
  text: {
    size: number(6, 40, 'In pixels. 14 unless you say otherwise.'),
    weight: number(100, 900, '400 is regular, 600 is bold.'),
    align,
    italic: onOff('Slanted.'),
  },
  lyrics: STYLE,
  art: {},
  image: { size: number(4, 200, 'Height in pixels.') },
  buttons: { gap, size: number(8, 40, 'Of the symbols, in pixels.') },
  progress: {
    of: choice(['song', 'line'], 'What it follows. The song unless you say otherwise.'),
    click: action(['seek']),
  },
  spacer: {},
  custom: {
    height: number(4, 48, 'In pixels. The block itself says what is normal.'),
    options: customOptions,
  },
};

interface Contents {
  row: Block[];
  column: Block[];
  text: string;
  lyrics: string | true;
  art: number;
  image: string;
  buttons: Button[];
  progress: number;
  spacer: number | true;
  custom: string;
}

const ABOUT: { [K in Kind]: { about: string; value: Rule<Contents[K]> } } = {
  row: { about: 'Blocks side by side.', value: blocks },
  column: { about: 'Blocks below each other.', value: blocks },
  text: { about: 'One line of text.', value: template },
  lyrics: {
    about:
      'The line being sung and the ones around it. Takes every option of a style, which then wins over the style.',
    value: {
      ...either(
        yes(''),
        text(''),
        'true for the style chosen in the menu, or the name of a style, such as “karaoke”.',
      ),
      control: { type: 'style' },
      about: 'What you change below wins over the style.',
    },
  },
  art: { about: 'The cover, this many pixels wide.', value: number(8, 48, 'Pixels.') },
  image: {
    about: 'A picture: a full path, or a file in the layouts folder.',
    value: text('For example logo.png or D:/Pictures/logo.png.'),
  },
  buttons: { about: 'Buttons you can click.', value: buttons },
  progress: { about: 'A bar, this many pixels thick.', value: number(1, 48, 'Pixels.') },
  spacer: {
    about: 'Empty room: this many pixels, or true for all that is left.',
    value: numberOr(number(0, 2000, ''), true, 'Pixels, or true for all that is left.'),
  },
  custom: {
    about: 'A block of your own, made with HTML: a file in the blocks folder.',
    value: {
      ...text('The name of the file, without .html. record, waves and starter come with lyra.'),
      control: { type: 'block' },
    },
  },
};

const ROOT = {
  $schema: text(''),
  name: text('What to call it.'),
  accent: color('What “accent” means in this layout.'),
  font: text('A font on this computer.'),
  css,
};

export const NORMAL_SHARED: Values<typeof OPTIONS> = {
  padding: 0,
  radius: 0,
  opacity: 1,
  behind: false,
};

export const NORMAL = {
  row: { gap: 0, align: 'left' },
  column: { gap: 0 },
  text: { size: 14, weight: 400, align: 'left', italic: false },
  lyrics: DEFAULTS,
  art: {},
  image: { size: 32 },
  buttons: { gap: 4, size: 16 },
  progress: { of: 'song' },
  spacer: {},
  custom: {},
} satisfies { [K in Kind]: Values<(typeof OWN_OPTIONS)[K]> };

export type Kind = keyof Contents;
type BlockOf<K extends Kind> = { kind: K; value: Contents[K] } & Omit<
  Values<typeof OPTIONS>,
  keyof (typeof OWN_OPTIONS)[K]
> &
  Values<(typeof OWN_OPTIONS)[K]>;
export type Block = { [K in Kind]: BlockOf<K> }[Kind];
export type Look = Values<Pick<typeof ROOT, 'accent' | 'font' | 'css'>>;

const kinds = Object.keys(ABOUT) as Kind[];

export function fieldsOf(kind: Kind): { value: Rule<unknown>; own: Rules; shared: Rules } {
  const own: Rules = OWN_OPTIONS[kind];
  const shared = Object.entries(OPTIONS).filter(([name]) => !Object.hasOwn(own, name));
  return { value: ABOUT[kind].value, own, shared: Object.fromEntries(shared) };
}

export const WHOLE: Rules = { accent: ROOT.accent, font: ROOT.font, css: ROOT.css };

export function isKind(name: string): name is Kind {
  return Object.hasOwn(ABOUT, name);
}

function optionsOf(kind: Kind): Rules {
  return { ...OPTIONS, ...OWN_OPTIONS[kind] };
}

function kindOf(node: Node): Kind {
  if (node.type !== 'object') {
    throw new Mistake(`There should be a block in { } here, not ${show(node)}`, node.offset);
  }
  const names = (node.children ?? []).map((property): unknown => property.children?.[0]?.value);
  const [kind, second] = kinds.filter((kind) => names.includes(kind));
  if (!kind) {
    throw new Mistake(`This block needs one of ${kinds.join(', ')}`, node.offset);
  }
  if (second) {
    throw new Mistake(
      `This block has both “${kind}” and “${second}”. Make it two blocks`,
      node.offset,
    );
  }
  return kind;
}

function readBlock(node: Node, extra: Rules = {}): Block {
  const kind = kindOf(node);
  const rules: Rules = { [kind]: ABOUT[kind].value, ...optionsOf(kind), ...extra };
  const { [kind]: value, ...options } = readFields(node, rules, `“${kind}”`);
  return { ...options, kind, value } as Block;
}

export function readRoot(node: Node): { block: Block; look: Look } {
  const block = readBlock(node, ROOT) as Block & Look;
  return { block, look: { accent: block.accent, font: block.font, css: block.css } };
}

export function schema(): object {
  const ref = (name: string) => ({ $ref: `#/$defs/${name}` });
  const schemas = (rules: Rules) =>
    Object.fromEntries(Object.entries(rules).map(([name, rule]) => [name, rule.schema]));
  const variant = (kind: Kind, extra: object) => ({
    type: 'object',
    description: ABOUT[kind].about,
    properties: {
      [kind]: ABOUT[kind].value.schema,
      ...Object.fromEntries(Object.keys(OPTIONS).map((name) => [name, ref(name)])),
      ...Object.fromEntries(
        Object.keys(OWN_OPTIONS[kind]).map((name) => [name, ref(`${kind}.${name}`)]),
      ),
      ...extra,
    },
    required: [kind],
    additionalProperties: false,
  });
  return {
    $schema: 'http://json-schema.org/draft-07/schema#',
    title: 'lyra layout',
    description: 'What the lyra taskbar widget shows. Blocks hold other blocks.',
    allowTrailingCommas: true,
    anyOf: kinds.map((kind) => variant(kind, schemas(ROOT))),
    $defs: {
      ...schemas(OPTIONS),
      ...Object.fromEntries(
        kinds.flatMap((kind) =>
          Object.entries(schemas(OWN_OPTIONS[kind])).map(([name, rule]) => [
            `${kind}.${name}`,
            rule,
          ]),
        ),
      ),
      button: button.schema,
      block: { anyOf: kinds.map((kind) => variant(kind, {})) },
    },
  };
}

export function styleNames(block: Block): (string | true)[] {
  if (block.kind === 'lyrics') return [block.value];
  if (block.kind === 'row' || block.kind === 'column') return block.value.flatMap(styleNames);
  return [];
}

export function customBlocks(block: Block): Extract<Block, { kind: 'custom' }>[] {
  if (block.kind === 'custom') return [block];
  if (block.kind === 'row' || block.kind === 'column') return block.value.flatMap(customBlocks);
  return [];
}
