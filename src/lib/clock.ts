import type { Playback } from './types';

const JITTER_MS = 400;

export class PlaybackClock {
  #playback: Playback | null = null;
  #position = 0;
  #at = 0;

  sync(playback: Playback | null, now: number): void {
    const before = this.#playback;
    const drift = (playback?.positionMs ?? 0) - this.position(now);
    const steady =
      before?.status === 'playing' &&
      playback?.status === 'playing' &&
      before.playerId === playback.playerId &&
      before.track.title === playback.track.title &&
      before.track.artist === playback.track.artist &&
      Math.abs(drift) <= JITTER_MS;

    this.#position = steady
      ? this.position(now) + Math.max(drift, 0) * 0.5 + Math.min(drift, 0) * 0.1
      : (playback?.positionMs ?? 0);
    this.#at = now;
    this.#playback = playback;
  }

  position(now: number): number {
    if (!this.#playback) return 0;
    const { status, rate, track } = this.#playback;
    const elapsed = status === 'playing' ? Math.max(now - this.#at, 0) * rate : 0;
    return Math.min(this.#position + elapsed, track.durationMs ?? Infinity);
  }
}
