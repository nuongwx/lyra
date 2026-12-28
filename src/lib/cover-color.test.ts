import { expect, it } from 'vitest';

import { strongest } from './cover-color';

const pixels = (...groups: [count: number, r: number, g: number, b: number][]) =>
  new Uint8ClampedArray(
    groups.flatMap(([count, ...rgb]) => Array.from({ length: count }, () => [...rgb, 255]).flat()),
  );
const hue = (color: string | null) => Number(/hsl\((\d+)/.exec(color ?? '')?.[1]);
const lightness = (color: string | null) => Number(/(\d+)%\)/.exec(color ?? '')?.[1]);

it('finds the colour in a mostly dark cover', () => {
  const color = strongest(pixels([900, 12, 12, 14], [120, 220, 40, 40]), false);
  expect(hue(color)).toBeLessThan(5);
});

it('stays readable on dark and light taskbars', () => {
  const navy = pixels([1024, 10, 20, 120]);
  expect(lightness(strongest(navy, false))).toBeGreaterThanOrEqual(70);
  expect(lightness(strongest(navy, true))).toBeLessThanOrEqual(40);
});

it('gives up on a cover without colour', () => {
  expect(strongest(pixels([512, 0, 0, 0], [512, 200, 200, 200]), false)).toBeNull();
});
