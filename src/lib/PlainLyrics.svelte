<script lang="ts">
  import type { LyricLine } from './types';

  let { lines }: { lines: LyricLine[] } = $props();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="lyrics" role="region" aria-label="Lyrics" tabindex="0">
  <p class="note">These lyrics have no timing, so they don’t scroll along.</p>
  <!-- eslint-disable-next-line svelte/require-each-key -->
  {#each lines as line}
    <p class="line">{line.text}</p>
  {/each}
</div>

<style>
  .lyrics {
    height: 100%;
    padding: 1.5rem;
    overflow-y: auto;
    scrollbar-color: var(--line) transparent;
  }

  .note {
    margin-bottom: 1.25rem;
    font-size: 0.875rem;
    color: var(--muted);
  }

  .line {
    min-height: 1.6em;
    font-size: calc(var(--lyric-size) * 0.7);
    font-weight: 500;
    line-height: 1.6;
  }
</style>
