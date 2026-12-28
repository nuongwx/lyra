import { parentOf, type Place, type Side } from './arrange';
import type { JSONPath } from './edit';
import type { Kind } from './spec';

export interface Box {
  path: JSONPath;
  kind: Kind;
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface Drop {
  place: Place;
  line: Pick<Box, 'left' | 'top' | 'right' | 'bottom'>;
}

const EDGE_SHARE = 0.28;
const MAX_EDGE_PX = 28;

export function isIn(path: JSONPath, outer: JSONPath): boolean {
  return outer.every((step, i) => path[i] === step);
}

export function boxAt(boxes: Box[], x: number, y: number): Box | undefined {
  return boxes
    .filter((box) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom)
    .sort((a, b) => b.path.length - a.path.length)[0];
}

export function dropAt(boxes: Box[], x: number, y: number, moved?: JSONPath): Drop | null {
  const root = boxes.find((box) => box.path.length === 0);
  if (!root) return null;
  if (y < root.top) return beside(root, 'top');
  if (y > root.bottom) return beside(root, 'bottom');
  if (x < root.left) return beside(root, 'left');
  if (x > root.right) return beside(root, 'right');

  const hit = boxAt(boxes, x, y) ?? root;
  if (moved && isIn(hit.path, moved)) return null;
  const { kind, path } = hit;
  if (kind === 'row' || kind === 'column') {
    const nearest = boxes
      .filter((box) => box.path.length === path.length + 2 && isIn(box.path, path))
      .map((box) => {
        const from = kind === 'row' ? x - middle(box).x : y - middle(box).y;
        return { box, from };
      })
      .sort((a, b) => Math.abs(a.from) - Math.abs(b.from))[0];
    if (!nearest) return { place: { in: path }, line: hit };
    const sides: [Side, Side] = kind === 'row' ? ['left', 'right'] : ['top', 'bottom'];
    return beside(nearest.box, sides[nearest.from < 0 ? 0 : 1]);
  }

  const parent = boxes.find((box) => path.length > 0 && same(box.path, parentOf(path)));
  const fromLeft = x - hit.left;
  const fromTop = y - hit.top;
  const width = hit.right - hit.left;
  const height = hit.bottom - hit.top;
  const inRow = parent?.kind !== 'column';
  const [across, size] = inRow ? [fromTop, height] : [fromLeft, width];
  const edge = Math.min(size * EDGE_SHARE, MAX_EDGE_PX);
  if (across < edge || across > size - edge) {
    const sides: [Side, Side] = inRow ? ['top', 'bottom'] : ['left', 'right'];
    const target = parent && parent.path.length > 0 ? parent : hit;
    if (moved && isIn(target.path, moved)) return null;
    return beside(target, sides[across < edge ? 0 : 1]);
  }
  if (inRow) return beside(hit, fromLeft < width / 2 ? 'left' : 'right');
  return beside(hit, fromTop < height / 2 ? 'top' : 'bottom');
}

function beside(box: Box, side: Side): Drop {
  const line = { left: box.left, top: box.top, right: box.right, bottom: box.bottom };
  if (side === 'left') line.right = line.left;
  else if (side === 'right') line.left = line.right;
  else if (side === 'top') line.bottom = line.top;
  else line.top = line.bottom;
  return { place: { beside: box.path, side }, line };
}

function middle({ left, right, top, bottom }: Box) {
  return { x: (left + right) / 2, y: (top + bottom) / 2 };
}

function same(a: JSONPath, b: JSONPath): boolean {
  return a.length === b.length && isIn(a, b);
}
