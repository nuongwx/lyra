<script lang="ts">
  import { flip } from 'svelte/animate';
  import { backOut, cubicOut, linear } from 'svelte/easing';
  import { prefersReducedMotion } from 'svelte/motion';

  import type { Facts } from './facts';
  import LyricsLine from './LyricsLine.svelte';
  import { type Row, rows } from './rows';
  import type { Style } from './style';

  let { facts, style }: { facts: Facts; style: Style } = $props();

  const EASINGS = { smooth: cubicOut, linear, bounce: backOut };

  let last: Row[] = [];
  const shown = $derived.by(() => {
    const next = rows(facts, style);
    if (JSON.stringify(next) !== JSON.stringify(last)) last = next;
    return last;
  });
  const easing = $derived(EASINGS[style.easing]);
  const duration = $derived(
    style.change === 'none' || prefersReducedMotion.current ? 0 : style.duration,
  );
  const fonts = $derived(
    [style.font, style.cjkFont].filter((name) => name !== '').map((name) => JSON.stringify(name)),
  );

  const rolls = $derived(style.change === 'roll');
  const keyOf = (row: Row) => (rolls ? row.key : `${row.role} ${row.key}`);

  function arrive(_: Element, { leaving }: { leaving: boolean }) {
    const { change } = style;
    const way = leaving ? -1 : 1;
    return {
      duration: leaving && change !== 'roll' ? 0 : duration,
      easing,
      css: (t: number, u: number) => {
        const opacity = `opacity: ${Math.min(Math.max(t, 0), 1)};`;
        if (change === 'slide') return `${opacity} transform: translateX(${u * 24}px);`;
        if (change === 'roll') return `${opacity} transform: translateY(${u * 100 * way}%);`;
        return opacity;
      },
    };
  }
</script>

<div
  class="view"
  style:text-align={style.align}
  style:font-family={fonts.length > 0
    ? [...(style.font ? [] : ['var(--font)']), ...fonts, 'var(--font)'].join(', ')
    : undefined}
  style:font-style={style.italic ? 'italic' : undefined}
  style:text-shadow={style.shadow > 0 ? `0 0 ${style.shadow}px ${style.shadowColor}` : undefined}
  style:-webkit-text-stroke={style.outline > 0
    ? `${style.outline * 2}px ${style.outlineColor}`
    : undefined}
  style:--moves="{duration}ms"
>
  <div class="lines" style:gap="{style.gap}px">
    {#each shown as row (keyOf(row))}
      <div
        class={['lyric', row.role]}
        style:font-size="{row.role === 'singing' ? style.size : style.otherSize}px"
        style:font-weight={row.role === 'singing' ? style.weight : style.otherWeight}
        style:color={style[row.role]}
        animate:flip={{ duration: rolls ? duration : 0, easing }}
        in:arrive={{ leaving: false }}
        out:arrive={{ leaving: true }}
      >
        <LyricsLine {row} {style} ms={facts.sung?.ms ?? 0} progress={facts.progress.line} />
      </div>
    {/each}
  </div>
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    justify-content: center;
    max-height: 40px;
    overflow: clip;
    overflow-clip-margin: 4px;
    line-height: 1.4;
    paint-order: stroke fill;
  }

  .lines {
    position: relative;
    display: flex;
    flex: none;
    flex-direction: column;
  }

  .lyric {
    flex: none;
    width: 100%;
    transition: color var(--moves);
  }
</style>
