<script lang="ts">
  import { onMount, tick } from 'svelte';

  import { previewed, previewReady } from './lib/backend';
  import Board from './lib/Board.svelte';
  import { parseLayout } from './lib/layout/parse';
  import { Look, message } from './lib/look.svelte';
  import type { Preferences } from './lib/types';

  const LOAD_MS = 600;

  let preferences = $state.raw<Preferences | null>(null);
  let height = $state(0);
  const look = new Look(() => {
    if (!preferences) throw new Error('Not loaded yet');
    return preferences;
  });

  onMount(async () => {
    try {
      const wanted = await previewed();
      parseLayout(wanted.layout);
      preferences = wanted;
      await tick();
      if (look.problem) throw new Error(look.problem);
      for (let i = 0; i < 50 && document.querySelector('iframe:not([data-ready])'); i++) {
        await new Promise((done) => setTimeout(done, 100));
      }
      await new Promise((done) => setTimeout(done, LOAD_MS));
      if (look.problem) throw new Error(look.problem);
      await previewReady('', height);
    } catch (error) {
      await previewReady(message(error), 0);
    }
  });
</script>

{#if preferences}
  <div class="page" bind:offsetHeight={height}>
    <Board {look} light={preferences.lightTaskbar} widget={preferences.widget} />
  </div>
{/if}

<style>
  .page {
    padding: 16px;
    font-family: 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
  }
</style>
