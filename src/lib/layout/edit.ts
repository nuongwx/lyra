import {
  applyEdits,
  findNodeAtLocation,
  getNodeValue,
  type JSONPath,
  modify,
  parseTree,
} from 'jsonc-parser';

import { isKind, type Kind } from './spec';

export type { JSONPath };

export function change(text: string, path: JSONPath, value: unknown): string {
  const parent = nodeAt(text, path.slice(0, -1));
  const written = parent ? text.slice(parent.offset, parent.offset + parent.length) : '';
  if (written.includes('\n')) {
    return applyEdits(
      text,
      modify(text, path, value, { formattingOptions: { insertSpaces: true, tabSize: 2 } }),
    );
  }
  const edits = modify(text, path, value, {}).map((edit) => ({
    ...edit,
    content:
      value === undefined
        ? edit.content
        : edit.content.replace(JSON.stringify(value), () => inline(value)).replace(/^,"/, ', "'),
  }));
  return applyEdits(text, edits);
}

export function valueAt(text: string, path: JSONPath): unknown {
  const node = nodeAt(text, path);
  return node && getNodeValue(node);
}

function nodeAt(text: string, path: JSONPath) {
  const root = parseTree(text, [], { allowTrailingComma: true });
  return root && findNodeAtLocation(root, path);
}

export function inline(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(inline).join(', ')}]`;
  if (typeof value === 'object' && value !== null) {
    const parts = Object.entries(value).map(([key, v]) => `${JSON.stringify(key)}: ${inline(v)}`);
    return `{ ${parts.join(', ')} }`;
  }
  return JSON.stringify(value);
}

export interface Part {
  path: JSONPath;
  kind: Kind;
  level: number;
  hint: string;
  behind: boolean;
}

export function outline(text: string): Part[] {
  const parts: Part[] = [];
  const visit = (block: Record<string, unknown>, path: JSONPath, level: number) => {
    const kind = Object.keys(block).find(isKind);
    if (!kind) return;
    const value = block[kind];
    parts.push({
      path,
      kind,
      level,
      hint: typeof value === 'string' ? value : '',
      behind: block.behind === true,
    });
    if ((kind === 'row' || kind === 'column') && Array.isArray(value)) {
      value.forEach((child: Record<string, unknown>, i) => {
        visit(child, [...path, kind, i], level + 1);
      });
    }
  };
  const root = valueAt(text, []);
  if (typeof root === 'object' && root !== null) visit(root as Record<string, unknown>, [], 0);
  return parts;
}
