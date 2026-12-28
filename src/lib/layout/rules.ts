import type { Node } from 'jsonc-parser';

import { PLACEHOLDERS } from './facts';

export class Mistake extends Error {
  constructor(
    message: string,
    readonly offset: number,
  ) {
    super(message);
  }
}

export type Control =
  | { type: 'number'; min: number; max: number; also?: string | true; start?: number }
  | { type: 'choice'; options: readonly string[]; open?: true }
  | { type: 'text'; insert?: readonly string[]; join?: string }
  | { type: 'switch' | 'color' | 'lines' | 'buttons' | 'style' | 'block' | 'code' };

export interface Rule<T> {
  schema: object;
  control?: Control;
  about?: string;
  read(node: Node): T;
}

export function show(node: Node): string {
  if (node.type === 'array') return 'a list';
  if (node.type === 'object') return 'a block';
  return node.type === 'string' ? `“${String(node.value)}”` : String(node.value);
}

export function number(min: number, max: number, description: string): Rule<number> {
  return {
    schema: { type: 'number', minimum: min, maximum: max, description },
    control: { type: 'number', min, max },
    read(node) {
      const value: unknown = node.value;
      if (typeof value === 'number' && value >= min && value <= max) return value;
      throw new Mistake(`should be a number from ${min} to ${max}, not ${show(node)}`, node.offset);
    },
  };
}

export function text(description: string): Rule<string> {
  return {
    schema: { type: 'string', description },
    control: { type: 'text' },
    read(node) {
      const value: unknown = node.value;
      if (typeof value === 'string') return value;
      throw new Mistake(`should be text in quotes, not ${show(node)}`, node.offset);
    },
  };
}

export function choice<const T extends string>(
  options: readonly T[],
  description: string,
): Rule<T> {
  return {
    schema: { enum: options, description },
    control: { type: 'choice', options },
    read(node) {
      const found = options.find((option) => option === node.value);
      if (found !== undefined) return found;
      throw new Mistake(`should be ${orList(options)}, not ${show(node)}`, node.offset);
    },
  };
}

export function yes(description: string): Rule<true> {
  return {
    schema: { const: true, description },
    read(node) {
      if (node.value === true) return true;
      throw new Mistake(`should be true, not ${show(node)}`, node.offset);
    },
  };
}

export const onOff = (description: string): Rule<boolean> => ({
  schema: { type: 'boolean', description },
  control: { type: 'switch' },
  read(node) {
    if (typeof node.value === 'boolean') return node.value;
    throw new Mistake(`should be true or false, not ${show(node)}`, node.offset);
  },
});

export function numberOr<const T extends string | true>(
  usual: Rule<number>,
  also: T,
  description: string,
): Rule<number | T> {
  const other: Rule<string | true> = also === true ? yes('') : choice([also], '');
  const rule = either(usual, other as Rule<T>, description);
  if (usual.control?.type === 'number') rule.control = { ...usual.control, also };
  return rule;
}

export function either<A, B>(a: Rule<A>, b: Rule<B>, description: string): Rule<A | B> {
  return {
    schema: { anyOf: [a.schema, b.schema], description },
    read(node) {
      try {
        return a.read(node);
      } catch {
        return b.read(node);
      }
    },
  };
}

export const COLORS: Record<string, string> = {
  text: 'var(--text)',
  muted: 'var(--muted)',
  accent: 'var(--accent)',
  cover: 'var(--cover)',
};
const COLOR = /^(#([\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})|[a-z]+|[a-z-]+\(.+\))$/i;

export function color(description: string): Rule<string> {
  return {
    schema: {
      type: 'string',
      description: `${description} text, muted, accent, cover (the strongest colour of the cover) or any CSS colour such as #ffd08a.`,
      examples: [...Object.keys(COLORS), '#ffd08a'],
    },
    control: { type: 'color' },
    about: description,
    read(node) {
      const value: unknown = node.value;
      if (typeof value === 'string' && COLOR.test(value)) return COLORS[value] ?? value;
      throw new Mistake(
        `should be text, muted, accent, cover or a colour such as #ffd08a, not ${show(node)}`,
        node.offset,
      );
    },
  };
}

export function orList(words: readonly string[]): string {
  const last = words.at(-1) ?? '';
  return words.length < 2 ? last : `${words.slice(0, -1).join(', ')} or ${last}`;
}

export function list(table: Record<string, string>): string {
  return Object.entries(table)
    .map(([name, about]) => `${name}: ${about}.`)
    .join('\n');
}

export const template: Rule<string> = {
  schema: {
    type: 'string',
    description: `Any words and placeholders. {line|title} shows the title while there is no line.\n${list(PLACEHOLDERS)}`,
    examples: ['{line|title}', '{nextLine|artist}', '{title} · {artist}'],
  },
  control: { type: 'text', insert: Object.keys(PLACEHOLDERS).map((name) => `{${name}}`) },
  read(node) {
    const value = text('').read(node);
    for (const [whole, names = ''] of value.matchAll(/\{([^{}]*)\}/g)) {
      const unknown = names.split('|').find((name) => !Object.hasOwn(PLACEHOLDERS, name));
      if (unknown !== undefined) {
        const known = Object.keys(PLACEHOLDERS).join(', ');
        throw new Mistake(`has “${whole}”, which is not known. There is ${known}`, node.offset);
      }
    }
    return value;
  },
};

export type Rules = Record<string, Rule<unknown>>;
export type Values<R extends Rules> = { [K in keyof R]?: ReturnType<R[K]['read']> };

export function readFields<R extends Rules>(node: Node, rules: R, what: string): Values<R> {
  const values: Record<string, unknown> = {};
  for (const property of node.children ?? []) {
    const [key, value] = property.children ?? [];
    if (!key || !value) throw new Mistake('is not finished', property.offset);
    const name = String(key.value);
    const rule = Object.hasOwn(rules, name) ? rules[name] : undefined;
    if (!rule) {
      const known = Object.keys(rules).filter((rule) => rule !== '$schema');
      throw new Mistake(
        `${what} has no “${name}”. It can have ${known.join(', ')}`,
        property.offset,
      );
    }
    if (name in values) throw new Mistake(`${what} has “${name}” twice`, property.offset);
    try {
      values[name] = rule.read(value);
    } catch (error) {
      if (error instanceof Mistake && /^(should|has) /.test(error.message)) {
        throw new Mistake(`“${name}” ${error.message}`, error.offset);
      }
      throw error;
    }
  }
  return values as Values<R>;
}
