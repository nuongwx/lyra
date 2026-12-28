<script lang="ts">
  import { activeLine } from './lyrics';
  import type { LyricLine } from './types';

  const HANDS_OFF_MS = 4_000;

  let { lines, positionMs }: { lines: LyricLine[]; positionMs: number } = $props();

  let view: HTMLElement;
  let height = $state(0);
  let browsing = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let placed = false;

  const active = $derived(activeLine(lines, positionMs));

  $effect(() => {
    if (browsing || height === 0) return;
    const line = view.children[Math.max(active, 0)];
    if (!(line instanceof HTMLElement)) return;
    const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
    view.scrollTo({
      top: line.offsetTop - (height - line.offsetHeight) * 0.4,
      behavior: placed && !calm ? 'smooth' : 'instant',
    });
    placed = true;
  });

  $effect(() => () => {
    clearTimeout(timer);
  });

  function browse() {
    browsing = true;
    clearTimeout(timer);
    timer = setTimeout(() => (browsing = false), HANDS_OFF_MS);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={['lyrics', { browsing }]}
  role="region"
  aria-label="Lyrics"
  tabindex="0"
  bind:this={view}
  bind:clientHeight={height}
  onwheel={browse}
  onpointerdown={browse}
  ontouchmove={browse}
  onkeydown={browse}
>
  <!-- eslint-disable-next-line svelte/require-each-key -->
  {#each lines as line, i}
    <p
      class={['line', { past: i < active, active: i === active }]}
      aria-current={i === active || undefined}
    >
      {line.text || '♪'}
    </p>
  {/each}
</div>

<style>
  .lyrics {
    position: relative;
    height: 100%;
    padding-inline: 1.5rem;
    overflow-y: auto;
    scrollbar-width: none;
    mask-image: linear-gradient(transparent, #000 18%, #000 78%, transparent);
  }

  .lyrics::before,
  .lyrics::after {
    display: block;
    height: 60%;
    content: '';
  }

  .lyrics::before {
    height: 40%;
  }

  .line {
    padding-block: 0.32em;
    font-size: var(--lyric-size);
    font-weight: 650;
    line-height: 1.2;
    color: var(--upcoming);
    text-wrap: balance;
    overflow-wrap: anywhere;
    transition: color 250ms ease-out;
  }

  .past {
    color: var(--past);
  }

  .active {
    color: var(--active);
  }

  .browsing .line:not(.active) {
    color: var(--muted);
  }
</style>
