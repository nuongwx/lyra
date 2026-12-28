import {
  createScanner,
  findNodeAtLocation,
  getNodeValue,
  type JSONPath,
  parseTree,
} from 'jsonc-parser';

import { change, inline } from './edit';

export type Side = 'left' | 'right' | 'top' | 'bottom';
export type Place = { beside: JSONPath; side: Side } | { in: JSONPath };
type Container = 'row' | 'column';

export interface Arranged {
  text: string;
  path: JSONPath;
}

interface Block {
  before: string[];
  after: string;
  head: string;
  tail: string;
  indent: number;
  list?: List;
}

interface List {
  kind: Container;
  blocks: Block[];
  gaps: string[] | null;
  end: string[];
  indent: number;
  lines: boolean;
}

const ROOT_OPTIONS = ['$schema', 'name', 'accent', 'font', 'css'];
const LINE_WIDTH = 100;
const LINE_COMMENT = 12;
const BLOCK_COMMENT = 13;
const LINE_BREAK = 14;
const END = 17;

export function add(text: string, block: object, place: Place): Arranged {
  return edit(text, () => leaf(inline(block)), place);
}

export function move(text: string, from: JSONPath, place: Place): Arranged {
  const result = edit(text, (root) => detach(root, from), place);
  return same(text, result.text) ? { text, path: from } : result;
}

export function duplicate(text: string, path: JSONPath): Arranged {
  const parent = parentOf(path);
  const node = parse(text);
  const block = find(node.root, path);
  const list = find(node.root, parent).list;
  if (!list) throw new Error('The outermost block can’t be copied');
  const copy: Block = { ...block, before: [], after: '' };
  const text2 = print(copy, -copy.indent);
  return edit(text, () => leaf(text2), {
    beside: path,
    side: list.kind === 'row' ? 'right' : 'bottom',
  });
}

export function remove(text: string, path: JSONPath): string {
  const { root, before, after } = parse(text);
  const parent = find(root, parentOf(path));
  detach(root, path);
  tidy(root, parent);
  return before + print(root, 0) + after;
}

export function wrap(text: string, path: JSONPath, kind: Container): Arranged {
  const { root, before, after } = parse(text);
  const list = find(root, parentOf(path)).list;
  if (path.length === 0 || !list) throw new Error('The outermost block can’t be put in another');
  const index = Number(path.at(-1));
  list.blocks[index] = around(find(root, path), kind);
  list.gaps = null;
  return { text: before + print(root, 0) + after, path: [...path, kind, 0] };
}

function edit(text: string, take: (root: Block) => Block, place: Place): Arranged {
  const file = parse(text);
  let { root } = file;
  const target = find(root, 'in' in place ? place.in : place.beside);
  const targetParent = target === root ? null : parentIn(root, target);
  const parents = listsOf(root);
  const block = take(root);
  if (block === target || within(block, target)) throw new Error('A block can’t go into itself');
  const from = parents.find(({ children }) => children.includes(block))?.parent;

  if ('in' in place) {
    insert(target, 0, block);
  } else {
    const { side } = place;
    const kind: Container = side === 'left' || side === 'right' ? 'row' : 'column';
    const first = side === 'left' || side === 'top';
    if (target !== root && targetParent) {
      const list = targetParent.list as List;
      const index = list.blocks.indexOf(target);
      if (list.kind === kind) insert(targetParent, first ? index : index + 1, block);
      else {
        const both = around(target, kind);
        insert(both, first ? 0 : 1, block);
        list.blocks[index] = both;
        list.gaps = null;
      }
    } else if (root.list && (root.list.kind === kind || root.list.blocks.length === 0)) {
      insert(root, first ? 0 : root.list.blocks.length, block);
    } else {
      if (from) tidy(root, from);
      root = aroundRoot(print(root, 0), kind);
      insert(root, first ? 0 : 1, block);
    }
  }
  if (from) tidy(root, from);
  return { text: file.before + print(root, 0) + file.after, path: pathOf(root, block) ?? [] };
}

function insert(container: Block, index: number, block: Block): void {
  const { list } = container;
  if (!list) throw new Error('Only a row or a column can hold other blocks');
  list.blocks.splice(index, 0, block);
  list.gaps = null;
}

function detach(root: Block, path: JSONPath): Block {
  const block = find(root, path);
  const list = path.length > 0 ? find(root, parentOf(path)).list : undefined;
  if (!list) throw new Error('The outermost block has to stay');
  list.blocks.splice(list.blocks.indexOf(block), 1);
  list.gaps = null;
  return block;
}

function tidy(root: Block, container: Block): void {
  const parent = parentIn(root, container);
  if (!parent?.list || !container.list) return;
  const { blocks } = container.list;
  const [only] = blocks;
  const siblings = parent.list.blocks;
  if (!only) {
    siblings.splice(siblings.indexOf(container), 1);
    parent.list.gaps = null;
    tidy(root, parent);
  } else if (blocks.length === 1 && isPlain(container)) {
    only.before = [...container.before, ...only.before];
    only.after ||= container.after;
    siblings[siblings.indexOf(container)] = only;
    parent.list.gaps = null;
  }
}

function isPlain({ head, tail, list }: Block): boolean {
  return (
    /^\{\s*"(row|column)"\s*:\s*\[$/.test(head) && /^\]\s*,?\s*\}$/.test(tail) && !list?.end.length
  );
}

function leaf(text: string): Block {
  const block = parse(text).root;
  return { ...block, before: [], after: '' };
}

function around(block: Block, kind: Container): Block {
  const { before, after, indent } = block;
  block.before = [];
  block.after = '';
  return {
    before,
    after,
    head: `{ "${kind}": [`,
    tail: '] }',
    indent,
    list: { kind, blocks: [block], gaps: null, end: [], indent, lines: false },
  };
}

function aroundRoot(text: string, kind: Container): Block {
  const all = getNodeValue(treeOf(text)) as Record<string, unknown>;
  let inside = text;
  const lines: string[] = [];
  for (const name of ROOT_OPTIONS) {
    if (!(name in all)) continue;
    inside = change(inside, [name], undefined);
    lines.push(`  ${JSON.stringify(name)}: ${JSON.stringify(all[name])},\n`);
  }
  return {
    before: [],
    after: '',
    head: `{\n${lines.join('')}  "${kind}": [`,
    tail: ']\n}',
    indent: 0,
    list: { kind, blocks: [leaf(inside)], gaps: null, end: [], indent: 2, lines: true },
  };
}

function treeOf(text: string) {
  const node = parseTree(text, [], { allowTrailingComma: true });
  if (node?.type !== 'object') throw new Error('There is no layout in this file');
  return node;
}

function parse(text: string): { root: Block; before: string; after: string } {
  const indentAt = (offset: number) => {
    const start = text.lastIndexOf('\n', offset - 1) + 1;
    return /^[ \t]*/.exec(text.slice(start))?.[0].length ?? 0;
  };
  const read = (node: ReturnType<typeof treeOf>): Block => {
    const end = node.offset + node.length;
    const block = { before: [], after: '', indent: indentAt(node.offset) };
    const kind = (['row', 'column'] as const).find(
      (kind) => findNodeAtLocation(node, [kind])?.type === 'array',
    );
    const array = kind && findNodeAtLocation(node, [kind]);
    if (!array) return { ...block, head: text.slice(node.offset, end), tail: '' };

    const last = array.offset + array.length - 1;
    const nodes = array.children ?? [];
    const blocks = nodes.map(read);
    const starts = [...nodes.map(({ offset }) => offset), last];
    const ends = [array.offset + 1, ...nodes.map(({ offset, length }) => offset + length)];
    const gaps = starts.map((start, i) => text.slice(ends[i], start));
    const rest: string[] = [];
    gaps.forEach((gap, i) => {
      for (const { comment, behind } of comments(gap)) {
        const previous = blocks[i - 1];
        if (behind && previous) previous.after = [previous.after, comment].join(' ').trim();
        else (blocks[i]?.before ?? rest).push(comment);
      }
    });
    return {
      ...block,
      head: text.slice(node.offset, array.offset + 1),
      tail: text.slice(last, end),
      list: {
        kind,
        blocks,
        gaps,
        end: rest,
        indent: indentAt(array.offset),
        lines: gaps.some((gap) => gap.includes('\n')),
      },
    };
  };
  const node = treeOf(text);
  return {
    root: read(node),
    before: text.slice(0, node.offset),
    after: text.slice(node.offset + node.length),
  };
}

function comments(gap: string): { comment: string; behind: boolean }[] {
  const scanner = createScanner(gap, false);
  const found: { comment: string; behind: boolean }[] = [];
  let sameLine = true;
  for (let kind: number = scanner.scan(); kind !== END; kind = scanner.scan()) {
    if (kind === LINE_BREAK) sameLine = false;
    if (kind !== LINE_COMMENT && kind !== BLOCK_COMMENT) continue;
    const comment = scanner.getTokenValue().trim();
    const end = scanner.getTokenOffset() + scanner.getTokenLength();
    found.push({ comment, behind: sameLine && /^[ \t\r]*(\n|$)/.test(gap.slice(end)) });
  }
  return found;
}

function print({ head, tail, list }: Block, by: number): string {
  if (!list) return shift(head, by);
  const { gaps, blocks } = list;
  const inside = gaps
    ? gaps.map((gap, i) => shift(gap, by) + (blocks[i] ? print(blocks[i], by) : '')).join('')
    : printList(list, by, head.length + tail.length);
  return shift(head, by) + inside + shift(tail, by);
}

function printList({ blocks, end, indent, lines }: List, by: number, around: number): string {
  const base = Math.max(indent + by, 0);
  const hasComments = end.length > 0 || blocks.some((b) => b.before.length > 0 || b.after);
  if (!lines && !hasComments) {
    const line = blocks.map((block) => print(block, base - block.indent)).join(', ');
    if (!line.includes('\n') && base + around + line.length <= LINE_WIDTH) return line;
  }
  if (blocks.length === 0 && !hasComments) return '';
  const start = `\n${' '.repeat(base + 2)}`;
  const printed = blocks.map((block, i) => {
    const comma = i < blocks.length - 1 ? ',' : '';
    const after = block.after && ` ${block.after}`;
    return [...block.before, print(block, base + 2 - block.indent) + comma + after];
  });
  const all = [...printed.flat(), ...end];
  return all.map((line) => start + line).join('') + `\n${' '.repeat(base)}`;
}

function shift(text: string, by: number): string {
  if (by === 0) return text;
  return text.replace(
    /\n([ \t]*)(?=\S|$)/g,
    (_, spaces: string) => `\n${' '.repeat(Math.max(spaces.length + by, 0))}`,
  );
}

export function parentOf(path: JSONPath): JSONPath {
  return path.slice(0, -2);
}

function find(root: Block, path: JSONPath): Block {
  let block: Block | undefined = root;
  for (let i = 1; i < path.length; i += 2) block = block?.list?.blocks[Number(path[i])];
  if (!block) throw new Error('That block is no longer there');
  return block;
}

function listsOf(block: Block): { parent: Block; children: Block[] }[] {
  if (!block.list) return [];
  const { blocks } = block.list;
  return [{ parent: block, children: [...blocks] }, ...blocks.flatMap(listsOf)];
}

function parentIn(root: Block, block: Block): Block | null {
  return listsOf(root).find(({ children }) => children.includes(block))?.parent ?? null;
}

function within(outer: Block, block: Block): boolean {
  return listsOf(outer).some(({ children }) => children.includes(block));
}

function pathOf(from: Block, block: Block): JSONPath | null {
  if (from === block) return [];
  for (const [i, child] of (from.list?.blocks ?? []).entries()) {
    const rest = pathOf(child, block);
    if (rest && from.list) return [from.list.kind, i, ...rest];
  }
  return null;
}

function same(a: string, b: string): boolean {
  const value = (text: string) => JSON.stringify(getNodeValue(treeOf(text)));
  return value(a) === value(b);
}
