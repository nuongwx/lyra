<script lang="ts">
  import { tick } from 'svelte';

  import type { Place } from './layout/arrange';
  import { glyph } from './layout/actions';
  import { type Box, boxAt, type Drop, dropAt, isIn } from './layout/drop';
  import type { JSONPath, Part } from './layout/edit';
  import { BLOCKS } from './layout/new-blocks';
  import type { Kind } from './layout/spec';
  import type { Look } from './look.svelte';
  import { rerunWhenChanged } from './rerun';
  import { COVER, SITUATIONS, SONG } from './samples';
  import type { Session } from './session.svelte';
  import Strip from './Strip.svelte';
  import type { WidgetSettings } from './types';

  let {
    look,
    session,
    light,
    widget,
    parts,
    selected,
    situation = $bindable(),
    onselect,
    onmove,
    onadd,
  }: {
    look: Look;
    session: Session;
    light: boolean;
    widget: WidgetSettings;
    parts: Part[];
    selected: JSONPath | undefined;
    situation: string;
    onselect: (path: JSONPath) => void;
    onmove: (from: JSONPath, place: Place) => void;
    onadd: (kind: Kind, place?: Place) => void;
  } = $props();

  interface Drag {
    kind: Kind;
    path?: JSONPath;
    click?: JSONPath;
    startX: number;
    startY: number;
    x: number;
    y: number;
    moving: boolean;
    drop: Drop | null;
  }

  const HEIGHT = 48;
  const MAX_SCALE = 2.25;
  const MARGIN = 26;
  const MOVED = 5;
  const MIN_SIZE = 14;
  const NEW = (Object.keys(BLOCKS) as Kind[]).filter((kind) => BLOCKS[kind].fresh);

  let stage = $state<HTMLElement>();
  let room = $state(0);
  let boxes = $state.raw<Box[]>([]);
  let over = $state.raw<Box | undefined>();
  let drag = $state.raw<Drag | null>(null);
  let dragged = false;

  const live = $derived(situation === '' && session.playback !== null);
  const at = $derived(SITUATIONS.find(({ name }) => name === situation) ?? SITUATIONS[0]);
  const isLight = $derived(light !== (!live && (at?.otherTheme ?? false)));
  const width = $derived(
    !live && at?.narrow ? Math.min(widget.minWidth, widget.width) : widget.width,
  );
  const scale = $derived(Math.max(0.5, Math.min(MAX_SCALE, (room - 2 * MARGIN) / width)));
  const front = $derived(boxes.filter(({ path }) => !hidden(path)));
  const chosen = $derived(selected && boxes.find(({ path }) => same(path, selected)));
  const tooTall = $derived.by(() => {
    const root = boxes.find(({ path }) => path.length === 0);
    return root !== undefined && (root.bottom - root.top) / scale > HEIGHT;
  });
  const source = $derived(
    drag?.moving && drag.path ? boxes.find(({ path }) => same(path, drag?.path ?? [])) : undefined,
  );

  $effect(() => {
    rerunWhenChanged(look.layout, look.problem, parts, scale, width, at, live);
    if (live) rerunWhenChanged(session.positionMs, session.lyrics, session.playback);
    void tick().then(measure);
  });

  function measure() {
    if (!stage) return;
    const { left, top } = stage.getBoundingClientRect();
    const known = Object.fromEntries(parts.map((part) => [`/${part.path.join('/')}`, part]));
    boxes = [...stage.querySelectorAll<HTMLElement>('[data-block]')].flatMap((element) => {
      const part = known[element.dataset['block'] ?? ''];
      if (!part) return [];
      const at = element.getBoundingClientRect();
      const x = Math.max(MIN_SIZE - at.width, 0) / 2;
      const y = Math.max(MIN_SIZE - at.height, 0) / 2;
      return {
        path: part.path,
        kind: part.kind,
        left: at.left - left - x,
        right: at.right - left + x,
        top: at.top - top - y,
        bottom: at.bottom - top + y,
      };
    });
  }

  function hidden(path: JSONPath) {
    return parts.find((part) => same(part.path, path))?.behind;
  }

  function same(a: JSONPath, b: JSONPath) {
    return a.length === b.length && isIn(a, b);
  }

  function point(event: PointerEvent) {
    const { left, top } = stage?.getBoundingClientRect() ?? { left: 0, top: 0 };
    return { x: event.clientX - left, y: event.clientY - top };
  }

  function start(event: PointerEvent, what: Pick<Drag, 'kind' | 'path' | 'click'>) {
    const { x, y } = point(event);
    dragged = false;
    drag = { ...what, startX: x, startY: y, x, y, moving: false, drop: null };
  }

  function press(event: PointerEvent) {
    if (event.button !== 0) return;
    const { x, y } = point(event);
    const hit = boxAt(front, x, y);
    if (!hit) return;
    const moved = chosen && chosen.path.length > 0 && isIn(hit.path, chosen.path) ? chosen : hit;
    start(event, { kind: moved.kind, path: moved.path, click: hit.path });
  }

  function onpointermove(event: PointerEvent) {
    const { x, y } = point(event);
    if (!drag) {
      over =
        event.target instanceof Node && stage?.contains(event.target)
          ? boxAt(front, x, y)
          : undefined;
      return;
    }
    const moving = drag.moving || Math.hypot(x - drag.startX, y - drag.startY) > MOVED;
    if (!moving || drag.path?.length === 0) return;
    dragged = true;
    over = undefined;
    const inside = stage && x >= 0 && y >= 0 && x <= stage.clientWidth && y <= stage.clientHeight;
    drag = { ...drag, x, y, moving, drop: inside ? dropAt(front, x, y, drag.path) : null };
  }

  function onpointerup() {
    const done = drag;
    drag = null;
    if (!done) return;
    if (!done.moving) {
      if (done.click) onselect(done.click);
    } else if (done.drop) {
      if (done.path) onmove(done.path, done.drop.place);
      else onadd(done.kind, done.drop.place);
    }
  }

  function outline(box: Pick<Box, 'left' | 'top' | 'right' | 'bottom'>, by = 0) {
    const { left, top, right, bottom } = box;
    return `left: ${left - by}px; top: ${top - by}px; width: ${right - left + 2 * by}px; height: ${bottom - top + 2 * by}px`;
  }
</script>

<svelte:window
  {onpointermove}
  {onpointerup}
  onpointercancel={() => (drag = null)}
  onkeydown={(event: KeyboardEvent) => {
    if (event.key === 'Escape') drag = null;
  }}
/>

<section class={{ dragging: drag?.moving }} aria-label="The widget">
  <div class="bar">
    <span class="hint">Add</span>
    {#each NEW as kind (kind)}
      <button
        class="new"
        onpointerdown={(event) => {
          if (event.button === 0) start(event, { kind });
        }}
        onclick={() => {
          if (!dragged) onadd(kind);
        }}
      >
        <span class="icon">{glyph(BLOCKS[kind].icon)}</span>
        {BLOCKS[kind].title}
      </button>
    {/each}
    <span class="room"></span>
    <select aria-label="Situation to show" bind:value={situation}>
      {#if session.playback}<option value="">Playing now</option>{/if}
      {#each SITUATIONS as { name } (name)}<option>{name}</option>{/each}
    </select>
  </div>

  <div
    class="stage"
    role="presentation"
    style:height="{HEIGHT * scale + 2 * MARGIN}px"
    bind:this={stage}
    bind:clientWidth={room}
    onpointerdown={press}
    onpointerleave={() => (over = undefined)}
  >
    <div
      class={['taskbar', { light: isLight }]}
      style:width="{width}px"
      style:margin-left="{(-width * scale) / 2}px"
      style:top="{MARGIN}px"
      style:transform="scale({scale})"
      onloadcapture={measure}
      inert
    >
      {#if live}
        <Strip
          {look}
          light={isLight}
          playback={session.playback}
          lyrics={session.lyrics}
          positionMs={session.positionMs}
          lyricsMs={session.lyricsMs}
          cover={session.cover}
          marks
          run={() => {}}
        />
      {:else if at}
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
          marks
          run={() => {}}
        />
      {/if}
    </div>

    {#if over && over !== chosen}<div class="over" style={outline(over)}></div>{/if}
    {#if source}<div class={['source', { light: isLight }]} style={outline(source)}></div>{/if}
    {#if chosen && !drag?.moving}
      <div class="chosen" style={outline(chosen, 2)}></div>
    {/if}
    {#if drag?.drop}<div class="line" style={outline(drag.drop.line, 2)}></div>{/if}
    {#if drag?.moving}
      <div class="ghost" style:left="{drag.x + 12}px" style:top="{drag.y + 12}px">
        <span class="icon">{glyph(BLOCKS[drag.kind].icon)}</span>
        {BLOCKS[drag.kind].title}
      </div>
    {/if}
  </div>
  {#if (selected && !chosen && boxes.length > 0) || tooTall}
    <p class="hint">
      {tooTall
        ? 'This is taller than the taskbar, so the edges are cut off.'
        : 'The block you picked is hidden in this situation. Choose another one above.'}
    </p>
  {/if}
</section>

<style>
  section {
    padding: 10px 16px 12px;
    border-bottom: 1px solid var(--line);
    background: #0b1716;
    user-select: none;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .room {
    flex: 1;
  }

  .hint {
    font-size: 12px;
    color: var(--muted);
  }

  .new {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 4px 10px;
    border: 1px solid var(--line);
    border-radius: 99px;
    font: inherit;
    font-size: 13px;
    color: var(--text);
    background: var(--background);
    cursor: grab;
    touch-action: none;
  }

  .icon {
    font-family: 'Segoe Fluent Icons', 'Segoe MDL2 Assets', sans-serif;
    font-size: 14px;
    line-height: 1;
  }

  .stage {
    position: relative;
    cursor: pointer;
    touch-action: none;
  }

  .dragging,
  .dragging .stage,
  .dragging .new {
    cursor: grabbing;
  }

  .taskbar {
    position: absolute;
    left: 50%;
    height: 48px;
    border-radius: 5px;
    background: #1c1c1c;
    transform-origin: top left;
  }

  .taskbar.light {
    background: #eee;
  }

  .over,
  .chosen,
  .source,
  .line,
  .ghost {
    position: absolute;
    border-radius: 4px;
    pointer-events: none;
  }

  .over {
    outline: 1px solid #7fb8ad;
  }

  .chosen {
    outline: 2px solid var(--active);
  }

  .source {
    background: #1c1c1cb8;
  }

  .source.light {
    background: #eeeeeeb8;
  }

  .line {
    background: #4cc9ff;
    box-shadow: 0 0 6px #4cc9ff;
  }

  .ghost {
    z-index: 1;
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 4px 10px;
    font-size: 13px;
    white-space: nowrap;
    color: #1d1400;
    background: var(--active);
  }
</style>
