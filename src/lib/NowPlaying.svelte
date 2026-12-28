<script lang="ts">
  import { setSongOffset } from './backend';
  import { formatTime } from './lyrics';
  import type { Song } from './types';

  const STEP_MS = 100;

  let { playback, positionMs, synced }: { playback: Song; positionMs: number; synced: boolean } =
    $props();

  let problem = $state('');
  const offsetMs = $derived(playback.songOffsetMs);
  const offset = $derived(`${offsetMs > 0 ? '+' : ''}${(offsetMs / 1000).toFixed(1)} s`);

  function shift(to: number) {
    setSongOffset(to).then(
      () => (problem = ''),
      (error: unknown) => (problem = String(error)),
    );
  }

  const durationMs = $derived(playback.track.durationMs ?? 0);
  const progress = $derived(durationMs > 0 ? positionMs / durationMs : 0);
</script>

<footer class={{ paused: playback.status !== 'playing' }}>
  <div class="bar" style:transform="scaleX({progress})"></div>
  <div class="song">
    <p class="title" title={playback.track.title}>{playback.track.title}</p>
    <p class={['artist', { problem }]} title={problem || playback.track.artist}>
      {problem || playback.track.artist}
    </p>
  </div>
  {#if synced}
    <div class="timing" role="group" aria-label="Lyrics timing for this song">
      <button
        title="Lyrics later"
        aria-label="Lyrics later"
        onclick={() => {
          shift(offsetMs - STEP_MS);
        }}
      >
        −
      </button>
      <button
        title="Lyrics timing for this song. Click to reset"
        onclick={() => {
          shift(0);
        }}
      >
        {offset}
      </button>
      <button
        title="Lyrics sooner"
        aria-label="Lyrics sooner"
        onclick={() => {
          shift(offsetMs + STEP_MS);
        }}
      >
        +
      </button>
    </div>
  {/if}
  <p class="time">
    {#if playback.status !== 'playing'}Paused{:else}{formatTime(positionMs)}{/if}
    {#if durationMs > 0}<span>/ {formatTime(durationMs)}</span>{/if}
  </p>
</footer>

<style>
  footer {
    position: relative;
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.9rem 1.5rem;
    border-top: 2px solid var(--line);
  }

  .bar {
    position: absolute;
    inset: -2px 0 auto;
    height: 2px;
    background: var(--active);
    transform-origin: left;
  }

  .paused .bar {
    background: var(--muted);
  }

  .song {
    flex: 1;
    min-width: 0;
  }

  .song p {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title {
    font-weight: 600;
  }

  .artist,
  .time {
    font-size: 0.875rem;
    color: var(--muted);
  }

  .artist.problem {
    color: var(--active);
  }

  .timing {
    display: flex;
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }

  .timing button {
    min-width: 1.75rem;
    padding: 0.25rem;
    border: 0;
    border-radius: 4px;
    font: inherit;
    color: var(--muted);
    background: none;
  }

  .timing button:hover {
    color: var(--text);
    background: var(--line);
  }

  .time {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
</style>
