<script lang="ts">
  import { type Action, ACTIONS, glyph } from './actions';
  import CustomFrame from './Custom.svelte';
  import Self from './Block.svelte';
  import { fill, holds } from './facts';
  import Lyrics from './Lyrics.svelte';
  import { type Block, type Button, NORMAL } from './spec';
  import { mergeStyle } from './style';
  import type { View } from './view';

  let {
    block,
    view,
    inside,
    path = '',
  }: { block: Block; view: View; inside?: 'row' | 'column'; path?: string } = $props();

  const facts = $derived(view.facts);
  const visible = $derived(holds(block.when ?? [], facts.states, view.width));
  const words = $derived(block.kind === 'text' ? fill(block.value, facts.values) : '');
  const fades = $derived(block.kind === 'text' && /line/i.test(block.value));

  const custom = $derived(block.kind === 'custom' ? view.custom(block) : null);
  const customHeight = $derived(block.kind === 'custom' ? block.height : undefined);
  const width = $derived(block.width ?? custom?.custom.width);

  const style = $derived(
    Object.entries({
      width: typeof width === 'number' ? `${width}px` : undefined,
      padding: block.padding && `${block.padding}px`,
      color: block.color,
      background: block.background,
      'border-radius': block.radius && `${block.radius}px`,
      opacity: block.opacity,
    })
      .filter(([, value]) => value !== undefined)
      .map(([name, value]) => `${name}: ${value}`)
      .join('; '),
  );
  const sizing = $derived([
    'block',
    block.kind,
    inside && `in-${inside}`,
    width === 'content' ? 'content' : width !== undefined && 'fixed',
    { behind: block.behind },
    block.class,
  ]);

  const press = $derived({
    ...(block.click && clickable(block.click)),
    ...(view.marks && { 'data-block': path || '/' }),
  });

  function clickable(action: Action | 'seek') {
    const go = (event: MouseEvent | KeyboardEvent) => {
      event.stopPropagation();
      if (action !== 'seek') {
        view.run(action);
        return;
      }
      const { durationMs } = facts.playback.track;
      if (durationMs === null || !(event instanceof MouseEvent)) return;
      const bar = (event.currentTarget as HTMLElement).getBoundingClientRect();
      const part = Math.min(Math.max((event.clientX - bar.left) / bar.width, 0), 1);
      view.run({ seek: Math.round(part * durationMs) });
    };
    return {
      role: 'button',
      tabindex: 0,
      onclick: go,
      onkeydown: (event: KeyboardEvent) => {
        if (event.key === 'Enter' || event.key === ' ') go(event);
      },
    };
  }

  function look({ click, icon, label }: Button): Button & { on?: boolean } {
    const { status, shuffle, repeat } = facts.playback;
    if (click === 'playPause' && icon === ACTIONS.playPause.icon) {
      return status === 'playing'
        ? { click, icon: 'pause', label: 'Pause' }
        : { click, icon, label: 'Play' };
    }
    if (click === 'shuffle') return { click, icon, label, on: shuffle === true };
    if (click === 'repeat') {
      const on = repeat === 'one' || repeat === 'all';
      return { click, icon: repeat === 'one' ? 'repeatOne' : icon, label, on };
    }
    return { click, icon, label };
  }
</script>

{#if visible}
  {#if block.kind === 'row' || block.kind === 'column'}
    <div
      class={['grows', sizing]}
      {style}
      style:gap={block.gap === undefined ? undefined : `${block.gap}px`}
      style:justify-content={block.kind === 'row' ? block.align : undefined}
      {...press}
    >
      {#each block.value as child, i (i)}
        <Self block={child} {view} inside={block.kind} path="{path}/{block.kind}/{i}" />
      {/each}
    </div>
  {:else if block.kind === 'text'}
    <p
      class={['grows', sizing]}
      {style}
      style:font-size="{block.size ?? NORMAL.text.size}px"
      style:font-weight={block.weight}
      style:font-style={block.italic ? 'italic' : undefined}
      style:text-align={block.align}
      {...press}
    >
      {#if fades}
        {#key words}<span class="fades">{words}</span>{/key}
      {:else}
        {words}
      {/if}
    </p>
  {:else if block.kind === 'lyrics'}
    <div class={['grows', sizing]} {style} {...press}>
      <Lyrics {facts} style={mergeStyle(view.style(block.value), block)} />
    </div>
  {:else if block.kind === 'art'}
    <div
      class={sizing}
      {style}
      style:width="{block.value}px"
      style:height="{block.value}px"
      {...press}
    >
      {#if view.cover}
        <img src={view.cover} alt="" draggable="false" />
      {:else}
        <span class="icon" style:font-size="{block.value / 2}px">{glyph('music')}</span>
      {/if}
    </div>
  {:else if block.kind === 'image'}
    <div class={sizing} {style} {...press}>
      {#await view.picture(block.value) then address}
        <img
          src={address}
          alt=""
          draggable="false"
          style:height="{block.size ?? NORMAL.image.size}px"
        />
      {:catch}
        <span class="icon" role="img" aria-label="Can’t show {block.value}">{glyph('E783')}</span>
      {/await}
    </div>
  {:else if block.kind === 'buttons'}
    <div class={sizing} {style} style:gap="{block.gap ?? NORMAL.buttons.gap}px" {...press}>
      {#each block.value.map(look) as { icon, label, on, click }, i (i)}
        <button
          class={['icon', { on }]}
          style:font-size="{block.size ?? NORMAL.buttons.size}px"
          aria-label={label}
          aria-pressed={on}
          onclick={(event) => {
            event.stopPropagation();
            view.run(click);
          }}
        >
          {glyph(icon)}
        </button>
      {/each}
    </div>
  {:else if block.kind === 'progress'}
    <div class={['grows', sizing]} {style} {...press}>
      <div class="track" style:height="{block.value}px">
        <div style:transform="scaleX({facts.progress[block.of ?? NORMAL.progress.of]})"></div>
      </div>
    </div>
  {:else if custom}
    <div class={[{ grows: width === undefined }, sizing]} {style} {...press}>
      {#key custom.html}
        {#if !view.resting}<CustomFrame
            name={String(block.value)}
            {...custom}
            height={block.behind ? '100%' : `${customHeight ?? custom.custom.height}px`}
            {view}
          />{/if}
      {/key}
    </div>
  {:else if block.kind === 'spacer'}
    <div
      class={[{ grows: block.value === true }, sizing]}
      {style}
      style:flex-basis={block.value === true ? undefined : `${block.value}px`}
    ></div>
  {/if}
{/if}

<style>
  .block {
    min-width: 0;
    flex: none;
  }

  .in-row.grows {
    flex: 1 1 0;
  }

  .in-row.content {
    flex: 0 1 auto;
  }

  .in-row.fixed {
    flex: none;
  }

  .in-column:not(.grows),
  .in-column.content {
    align-self: flex-start;
  }

  .in-column.content {
    max-width: 100%;
  }

  .row,
  .column {
    display: flex;
  }

  .row {
    align-items: center;
  }

  .column {
    flex-direction: column;
  }

  .block.behind {
    position: absolute !important;
    inset: -4px 0;
    z-index: -1;
    width: auto !important;
    height: auto !important;
    overflow: hidden;
    border-radius: 8px;
  }

  .behind > img {
    width: 100%;
    height: 100% !important;
    object-fit: cover;
  }

  p {
    overflow: hidden;
    line-height: 1.4;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  p:empty::before {
    content: ' ';
    white-space: pre;
  }

  .fades {
    animation: appear 180ms ease-out;
  }

  .art {
    display: grid;
    place-items: center;
    overflow: hidden;
    background: var(--hover);
  }

  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  img {
    display: block;
  }

  .icon {
    font-family: 'Segoe Fluent Icons', 'Segoe MDL2 Assets', sans-serif;
    line-height: 1;
  }

  .buttons {
    display: flex;
    align-items: center;
  }

  button {
    padding: 6px;
    border: 0;
    border-radius: 4px;
    color: inherit;
    background: none;
    cursor: default;
  }

  button:hover {
    background: var(--hover);
  }

  button:active {
    opacity: 0.6;
  }

  .on {
    color: var(--accent);
  }

  .progress {
    margin-block: -6px;
    padding-block: 6px;
  }

  .track {
    overflow: hidden;
    border-radius: 99px;
    background: var(--track);
  }

  .track div {
    height: 100%;
    background: currentcolor;
    transform-origin: left;
  }

  @keyframes appear {
    from {
      opacity: 0.3;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .fades {
      animation: none;
    }
  }
</style>
