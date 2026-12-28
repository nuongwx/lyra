<script lang="ts">
  import { type Row, sungPart } from './rows';
  import type { Style } from './style';

  let {
    row,
    style,
    ms,
    progress,
  }: {
    row: Row;
    style: Style;
    ms: number;
    progress: number;
  } = $props();

  const SMALLEST = 0.7;

  let room = $state(0);
  let needed = $state(0);

  const long = $derived(style.long === 'scroll' && row.role !== 'singing' ? 'cut' : style.long);
  const tooWide = $derived(room > 0 && needed > room);
  const transform = $derived.by(() => {
    if (!tooWide) return undefined;
    if (long === 'shrink') return `scale(${room / needed})`;
    if (long !== 'scroll') return undefined;
    const part = Math.min(Math.max((progress - 0.15) / 0.65, 0), 1);
    return `translateX(${-part * (needed - room)}px)`;
  });
</script>

<div class="room" bind:clientWidth={room}>
  <span
    class={['line', long, { fits: !tooWide }]}
    style:transform
    style:max-width={long === 'shrink' ? `${100 / SMALLEST}%` : undefined}
    bind:offsetWidth={needed}
  >
    {#if row.dots}
      {#each [0, 1, 2] as dot (dot)}
        <span class="dot" style:opacity={0.25 + 0.75 * Math.min(Math.max(progress * 3 - dot, 0), 1)}
        ></span>
      {/each}
    {:else if row.words.length > 0}
      {#each row.words.map((word) => ({ ...word, part: sungPart(word, ms) })) as word, i (i)}
        <span
          class={[
            'word',
            style.words,
            { started: word.part > 0, now: word.part > 0 && word.part < 1 },
          ]}
          style:--upcoming={style.upcoming}
          style:--glow={style.singing}
          style:--left="{(1 - word.part) * 100}%"
          data-text={word.text}
        >
          {word.text}
        </span>
      {/each}
    {:else}
      {row.text}
    {/if}
  </span>
</div>

<style>
  .room {
    height: 1.4em;
    white-space: pre;
  }

  .room:has(.wrap) {
    height: auto;
    min-height: 1.4em;
  }

  .line {
    display: inline-block;
    max-width: 100%;
    vertical-align: top;
    transform-origin: left center;
  }

  .shrink,
  .cut {
    overflow-x: clip;
    text-overflow: ellipsis;
  }

  .scroll {
    max-width: none;
    transition: transform 60ms linear;
  }

  .wrap {
    display: -webkit-box;
    overflow: hidden;
    line-height: 1.2;
    white-space: pre-wrap;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .word {
    position: relative;
    display: inline-block;
    color: var(--upcoming);
    transition:
      color 120ms,
      text-shadow 200ms,
      transform 160ms;
  }

  .glow.started,
  .grow.started {
    color: inherit;
  }

  .glow.now {
    text-shadow:
      0 0 4px var(--glow),
      0 0 12px var(--glow);
  }

  .grow.now {
    transform: scale(1.12);
  }

  .fill::after {
    position: absolute;
    inset: 0;
    color: var(--glow);
    content: attr(data-text);
    clip-path: inset(-4px var(--left) -4px 0);
  }

  .dot {
    display: inline-block;
    width: 0.4em;
    height: 0.4em;
    margin: 0 0.3em 0 0;
    border-radius: 50%;
    vertical-align: middle;
    background: currentcolor;
    transition: opacity 120ms;
  }
</style>
