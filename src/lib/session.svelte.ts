import { onMount } from 'svelte';

import { connect } from './backend';
import { PlaybackClock } from './clock';
import type { LyricsState, Preferences, Song } from './types';

const STEP_MS = 50;

export class Session {
  playback = $state.raw<Song | null>(null);
  lyrics = $state.raw<LyricsState>({ state: 'idle' });
  preferences = $state.raw<Preferences>({
    syncOffsetMs: 0,
    problem: null,
    lightTaskbar: false,
    layout: '',
    layoutNames: [],
    styles: {},
    blocks: {},
    widget: {
      enabled: true,
      layout: '',
      lyricsStyle: '',
      display: 1,
      position: 'tray',
      width: 380,
      minWidth: 120,
      margin: 8,
      hideAfterPausedMinutes: null,
    },
  });
  cover = $state<string | null>(null);
  calls = $state(0);
  positionMs = $state(0);
  failure = $state('');

  lyricsMs = $derived(
    this.positionMs + this.preferences.syncOffsetMs + (this.playback?.songOffsetMs ?? 0),
  );

  constructor() {
    const clock = new PlaybackClock();

    onMount(() => {
      connect({
        playback: (next) => {
          clock.sync(next, performance.now());
          this.playback = next;
        },
        lyrics: (next) => (this.lyrics = next),
        preferences: (next) => (this.preferences = next),
        cover: (next) => (this.cover = next),
        called: () => (this.calls += 1),
      }).catch((error: unknown) => (this.failure = String(error)));

      const timer = setInterval(() => {
        this.positionMs = Math.floor(clock.position(performance.now()) / STEP_MS) * STEP_MS;
      }, STEP_MS);
      return () => {
        clearInterval(timer);
      };
    });
  }
}
