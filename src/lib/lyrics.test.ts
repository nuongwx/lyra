import { describe, expect, it } from 'vitest';

import { activeLine, formatTime } from './lyrics';

const lines = [1_000, 2_000, 2_000, 5_000].map((timeMs) => ({ timeMs, text: '', words: [] }));

describe('activeLine', () => {
  it.each([
    [0, -1],
    [999, -1],
    [1_000, 0],
    [2_000, 2],
    [4_999, 2],
    [90_000, 3],
  ])('at %i ms is line %i', (position, index) => {
    expect(activeLine(lines, position)).toBe(index);
  });

  it('copes with no lines', () => {
    expect(activeLine([], 1_000)).toBe(-1);
  });
});

it('formats times', () => {
  expect(formatTime(0)).toBe('0:00');
  expect(formatTime(65_900)).toBe('1:05');
});
