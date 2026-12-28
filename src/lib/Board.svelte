<script lang="ts">
  import type { Look } from './look.svelte';
  import { COVER, SITUATIONS, SONG } from './samples';
  import Strip from './Strip.svelte';
  import type { WidgetSettings } from './types';

  let {
    look,
    light,
    widget,
    chosen,
    onchoose,
  }: {
    look: Look;
    light: boolean;
    widget: WidgetSettings;
    chosen?: string;
    onchoose?: (name: string) => void;
  } = $props();
</script>

<div class="board">
  {#each SITUATIONS as at (at.name)}
    {const isLight = $derived(light !== (at.otherTheme ?? false))}
    <figure class={{ chosen: chosen === at.name }}>
      <figcaption>
        {at.otherTheme ? (isLight ? 'Light taskbar' : 'Dark taskbar') : at.name}
      </figcaption>
      <div
        class={['taskbar', { light: isLight }]}
        style:width="{at.narrow ? Math.min(widget.minWidth, widget.width) : widget.width}px"
        inert
      >
        <Strip
          {look}
          light={isLight}
          playback={{ ...SONG, status: at.paused ? 'paused' : 'playing' }}
          lyrics={at.lyrics}
          positionMs={at.atMs}
          lyricsMs={at.atMs}
          cover={COVER}
          hover={at.hover}
          lit={at.hover}
          run={() => {}}
        />
      </div>
      {#if onchoose}
        <button
          aria-label="Show {at.name} above"
          onclick={() => {
            onchoose(at.name);
          }}
        ></button>
      {/if}
    </figure>
  {/each}
</div>

<style>
  .board {
    display: flex;
    flex-wrap: wrap;
    gap: 14px 16px;
  }

  figure {
    position: relative;
  }

  button {
    position: absolute;
    inset: -4px;
    border: 0;
    border-radius: 8px;
    background: none;
    cursor: pointer;
  }

  .board figure > button:hover:not(:disabled) {
    outline: 1px solid var(--line);
    background: none;
  }

  .chosen figcaption {
    color: var(--active);
  }

  figcaption {
    margin-bottom: 4px;
    font-size: 12px;
    color: var(--muted);
  }

  .taskbar {
    height: 48px;
    overflow: hidden;
    border-radius: 6px;
    background: #1c1c1c;
  }

  .taskbar.light {
    background: #eee;
  }
</style>
