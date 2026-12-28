import { type Node, type ParseError, parseTree, printParseErrorCode } from 'jsonc-parser';

import { type Custom, PLAIN, readCustom } from './custom';
import { Mistake } from './rules';
import { type Block, type Look, readRoot } from './spec';
import { readStyle, type Style } from './style';

const MAX_BLOCKS = 64;
const MAX_LEVELS = 8;

export interface Layout {
  block: Block;
  look: Look;
}

export function parseLayout(text: string): Layout {
  return parse(text, (node) => {
    const layout = readRoot(node);
    checkSize(layout.block, node);
    return layout;
  });
}

export function parseStyle(text: string): Partial<Style> {
  return parse(text, readStyle);
}

export function parseCustom(html: string): Custom {
  const found = /<script\b[^>]*\bid="lyra"[^>]*>([\s\S]*?)<\/script>/i.exec(html);
  if (!found) return PLAIN;
  const [whole, json = ''] = found;
  const start = found.index + whole.indexOf(json);
  return parse(html.slice(0, start).replace(/[^\n]/g, '') + json, readCustom);
}

function parse<T>(text: string, read: (node: Node) => T): T {
  try {
    if (text.trim() === '') throw new Mistake('The file is empty', 0);
    const errors: ParseError[] = [];
    const node = parseTree(text, errors, { allowTrailingComma: true });
    const [error] = errors;
    if (error) throw new Mistake(explain(error), error.offset);
    if (!node) throw new Mistake('There is nothing in this file', 0);
    return read(node);
  } catch (error) {
    if (!(error instanceof Mistake)) throw error;
    const line = text.slice(0, error.offset).split('\n').length;
    throw new Error(`Line ${line}: ${error.message}`, { cause: error });
  }
}

function explain({ error }: ParseError): string {
  const code = printParseErrorCode(error);
  const known: Record<string, string> = {
    CommaExpected: 'There is a comma missing before this',
    ColonExpected: 'There is a colon missing before this',
    CloseBraceExpected: 'There is a } missing',
    CloseBracketExpected: 'There is a ] missing',
    PropertyNameExpected: 'There should be a name in "quotes" here',
    ValueExpected: 'There is a value missing here',
    UnexpectedEndOfString: 'There is a closing " missing',
    InvalidSymbol: 'This needs "quotes" around it',
    InvalidEscapeCharacter: 'Write \\\\ or / instead of a single \\',
    EndOfFileExpected: 'There is something after the end',
  };
  return known[code] ?? code;
}

function checkSize(root: Block, node: Node): void {
  let count = 0;
  const visit = (block: Block, level: number) => {
    count += 1;
    if (level > MAX_LEVELS) {
      throw new Mistake(`Blocks go more than ${MAX_LEVELS} levels deep`, node.offset);
    }
    if (block.kind === 'row' || block.kind === 'column') {
      for (const child of block.value) visit(child, level + 1);
    }
  };
  visit(root, 1);
  if (count > MAX_BLOCKS) {
    throw new Mistake(`There are ${count} blocks, and ${MAX_BLOCKS} is the most`, node.offset);
  }
}
