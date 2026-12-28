<script lang="ts">
  import type { Snippet } from 'svelte';

  import { loadPicture } from './backend';
  import { coverColor } from './cover-color';
  import type { Action } from './layout/actions';
  import Block from './layout/Block.svelte';
  import type { View } from './layout/view';
  import { facts } from './layout/facts';
  import type { Look } from './look.svelte';
  import type { LyricsState, Song } from './types';

  let {
    look,
    light,
    playback,
    lyrics,
    positionMs,
    lyricsMs,
    cover,
    hover = false,
    lit = false,
    message = '',
    marks = false,
    run,
    children,
  }: {
    look: Look;
    light: boolean;
    playback: Song | null;
    lyrics: LyricsState;
    positionMs: number;
    lyricsMs: number;
    cover: string | null;
    hover?: boolean;
    lit?: boolean;
    message?: string;
    marks?: boolean;
    run: (action: Action) => void;
    children?: Snippet;
  } = $props();

  let width = $state(0);

  let coverTint = $state<string | null>(null);
  $effect(() => {
    let old = false;
    const show = (color: string | null) => {
      if (!old) coverTint = color;
    };
    if (cover)
      coverColor(cover, light).then(show, () => {
        show(null);
      });
    else show(null);
    return () => (old = true);
  });

  const view = $derived.by((): View | null => {
    if (!playback) return null;
    const now = facts(playback, lyrics, positionMs, lyricsMs);
    const states = hover ? new Set([...now.states, 'hover' as const]) : now.states;
    return {
      facts: { ...now, states },
      width,
      cover,
      marks,
      run,
      picture: loadPicture,
      style: (name) => look.style(name),
      custom: (block) => look.custom(block),
      report: (problem) => {
        look.report(problem);
      },
      resting: look.resting,
      stuck: (name) => {
        look.stuck(name);
      },
      theme: [light, coverTint, look.layout.look.accent, look.layout.look.font, look.css].join(),
    };
  });

  const css = $derived(look.css);
  const progress = $derived(css.includes('progress') ? view?.facts.progress : undefined);

  function clickable(action: Action) {
    return {
      role: 'button',
      tabindex: 0,
      onclick: () => {
        run(action);
      },
      onkeydown: (event: KeyboardEvent) => {
        if (event.key === 'Enter') run(action);
      },
    };
  }
</script>

<div class={['widget', { light, lit }]} bind:clientWidth={width}>
  {#if message}
    <div class="strip message" {...clickable('menu')}><p>{message}</p></div>
  {:else if view}
    <div
      class={['strip', ...view.facts.states]}
      style:--progress={progress?.song}
      style:--line-progress={progress?.line}
      style:--accent={look.layout.look.accent}
      style:--cover={coverTint ?? undefined}
      style:--font={look.layout.look.font && JSON.stringify(look.layout.look.font)}
      {...clickable('openLyrics')}
    >
      {#if css}<svelte:element this={'style'}>{css}</svelte:element>{/if}
      <Block block={look.layout.block} {view} inside="row" />
      {@render children?.()}
    </div>
  {:else}
    <div class="strip message" {...clickable('openPlayer')}>
      <p>Nothing is playing<br /><span>Click to open your player</span></p>
    </div>
  {/if}
</div>

<style>
  .widget {
    --text: #fff;
    --muted: #ffffffa6;
    --accent: #ffd08a;
    --cover: var(--accent);
    --font: 'Segoe UI Variable Text', 'Segoe UI';
    --hover: #ffffff14;
    --track: #ffffff2e;

    height: 100%;
    font-family: var(--font), sans-serif;
    font-size: 14px;
    color: var(--text);
    cursor: default;
    user-select: none;
  }

  .light {
    --text: #000000e4;
    --muted: #0000009e;
    --accent: #9a5b00;
    --hover: #0000000d;
    --track: #00000024;
  }

  .strip {
    position: relative;
    isolation: isolate;
    font-family: var(--font), 'Segoe UI', sans-serif;
    display: flex;
    align-items: center;
    height: 100%;
    padding: 0 10px;
    border: 4px solid transparent;
    border-inline: 0;
    border-radius: 8px;
    background: transparent padding-box;
    transition: background-color 300ms;
  }

  .message span {
    color: var(--muted);
  }

  .lit .strip,
  .strip:hover {
    background-color: var(--hover);
  }

  .message p {
    display: -webkit-box;
    overflow: hidden;
    font-size: 12px;
    line-height: 16px;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
</style>
