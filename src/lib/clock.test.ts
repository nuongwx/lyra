import { describe, expect, it } from 'vitest';

import { PlaybackClock } from './clock';
import type { Playback } from './types';

function playback(positionMs: number, changes: Partial<Playback> = {}): Playback {
  return {
    playerId: 'p',
    playerName: 'P',
    track: { title: 'T', artist: 'A', album: '', durationMs: 60_000 },
    status: 'playing',
    positionMs,
    rate: 1,
    shuffle: null,
    repeat: null,
    ...changes,
  };
}

describe('PlaybackClock', () => {
  it('runs on between updates and stops at the end', () => {
    const clock = new PlaybackClock();
    clock.sync(playback(10_000), 100);
    expect(clock.position(600)).toBe(10_500);
    expect(clock.position(999_999)).toBe(60_000);
  });

  it('stands still while paused', () => {
    const clock = new PlaybackClock();
    clock.sync(playback(10_000, { status: 'paused' }), 0);
    expect(clock.position(5_000)).toBe(10_000);
  });

  it('smooths jitter but follows a skip at once', () => {
    const clock = new PlaybackClock();
    clock.sync(playback(10_000), 0);
    clock.sync(playback(10_400), 500);
    expect(clock.position(500)).toBeCloseTo(10_490);
    clock.sync(playback(40_000), 1_000);
    expect(clock.position(1_000)).toBe(40_000);
  });

  it('starts over for a new song, even at a similar position', () => {
    const clock = new PlaybackClock();
    clock.sync(playback(200), 0);
    const next = { title: 'Next', artist: 'A', album: '', durationMs: 60_000 };
    clock.sync(playback(0, { track: next }), 0);
    expect(clock.position(0)).toBe(0);
  });

  it('is zero when nothing plays', () => {
    const clock = new PlaybackClock();
    clock.sync(playback(10_000), 0);
    clock.sync(null, 10);
    expect(clock.position(500)).toBe(0);
  });
});
