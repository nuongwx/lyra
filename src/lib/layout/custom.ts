import type { Node } from 'jsonc-parser';

import {
  choice,
  color,
  COLORS,
  list as describe,
  Mistake,
  number,
  onOff,
  orList,
  readFields,
  type Rule,
  type Rules,
  show,
  text,
} from './rules';

export type Values = Record<string, string | number | boolean>;

export interface Custom {
  about: string;
  clicks: boolean;
  width?: number;
  height: number;
  options: Rules;
  normal: Values;
}

const HEIGHT = 40;

const KINDS = {
  number: 'a number, with “from” and “to”',
  color: 'a colour',
  choice: 'one of the words in “of”',
  switch: 'true or false',
  text: 'any text',
};
type OptionKind = keyof typeof KINDS;
const kinds = Object.keys(KINDS) as OptionKind[];

const TAKEN = [...Object.keys(COLORS), 'art', 'font', 'hover', 'track', 'progress'];

const about = text('');

const words: Rule<string[]> = {
  schema: {},
  read(node) {
    if (node.type === 'array') return (node.children ?? []).map((child) => about.read(child));
    throw new Mistake(`should be a list in [ ], not ${show(node)}`, node.offset);
  },
};

const anyNumber = number(-1e6, 1e6, '');

function readOption(name: string, node: Node): { rule: Rule<unknown>; normal: Values[string] } {
  const names = (node.children ?? []).map((property) => String(property.children?.[0]?.value));
  const kind = kinds.find((kind) => names.includes(kind));
  if (node.type !== 'object' || !kind) {
    throw new Mistake(
      `The option “${name}” needs one of ${kinds.join(', ')}.\n${describe(KINDS)}`,
      node.offset,
    );
  }
  const value = node.children
    ?.find((property) => property.children?.[0]?.value === kind)
    ?.children?.at(1) as Node;
  const what = `The option “${name}”`;
  switch (kind) {
    case 'number': {
      const fields = { number: anyNumber, from: anyNumber, to: anyNumber, about };
      const { from = 0, to = 100, about: says = '' } = readFields(node, fields, what);
      const rule = number(from, to, says);
      return { rule, normal: rule.read(value) };
    }
    case 'choice': {
      const { of = [], about: says = '' } = readFields(
        node,
        { choice: about, of: words, about },
        what,
      );
      const rule = choice(of, says);
      return { rule, normal: rule.read(value) };
    }
    case 'color': {
      const rule = color(readFields(node, { color: about, about }, what).about ?? '');
      return { rule, normal: rule.read(value) };
    }
    case 'switch': {
      const rule = onOff(readFields(node, { switch: onOff(''), about }, what).about ?? '');
      return { rule, normal: rule.read(value) };
    }
    case 'text': {
      const rule = text(readFields(node, { text: about, about }, what).about ?? '');
      return { rule, normal: rule.read(value) };
    }
  }
}

export function readCustom(node: Node): Custom {
  const normal: Values = {};
  const options: Rule<Rules> = {
    schema: {},
    read(list) {
      if (list.type !== 'object') {
        throw new Mistake(`should be options in { }, not ${show(list)}`, list.offset);
      }
      const rules: Rules = {};
      for (const { children: [key, value] = [], offset } of list.children ?? []) {
        const name = String(key?.value);
        if (!value) throw new Mistake('is not finished', offset);
        if (!/^[a-z][\w-]*$/i.test(name) || TAKEN.includes(name)) {
          throw new Mistake(`An option can’t be called “${name}”`, offset);
        }
        const option = readOption(name, value);
        rules[name] = option.rule;
        normal[name] = option.normal;
      }
      return rules;
    },
  };
  const fields = {
    about,
    clicks: onOff(''),
    width: number(4, 2000, ''),
    height: number(4, 48, ''),
    options,
  };
  const read = readFields(node, fields, 'A block');
  return {
    about: read.about ?? '',
    clicks: read.clicks ?? false,
    ...(read.width !== undefined && { width: read.width }),
    height: read.height ?? HEIGHT,
    options: read.options ?? {},
    normal,
  };
}

export const PLAIN: Custom = { about: '', clicks: false, height: HEIGHT, options: {}, normal: {} };

export function withOptions(name: string, { options, normal }: Custom, own: Values = {}): Values {
  const values = { ...normal };
  for (const [option, value] of Object.entries(own)) {
    const rule = Object.hasOwn(options, option) ? options[option] : undefined;
    if (!rule) {
      const known = Object.keys(options);
      const has = known.length > 0 ? `It can have ${orList(known)}` : 'It has no options';
      throw new Error(`The block “${name}” has no “${option}”. ${has}`);
    }
    try {
      const type = typeof value as 'string' | 'number' | 'boolean';
      values[option] = rule.read({ type, value, offset: 0, length: 0 }) as Values[string];
    } catch (error) {
      if (!(error instanceof Mistake)) throw error;
      throw new Error(`“${option}” of the block “${name}” ${error.message}`, { cause: error });
    }
  }
  return values;
}
