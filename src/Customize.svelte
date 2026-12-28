<script lang="ts">
  import { tick } from 'svelte';

  import { editFile, newFile, originalFile } from './lib/backend';
  import Board from './lib/Board.svelte';
  import Control from './lib/Control.svelte';
  import { Editor } from './lib/editor.svelte';
  import {
    type Arranged,
    add,
    duplicate,
    move,
    parentOf,
    type Place,
    remove,
    wrap,
  } from './lib/layout/arrange';
  import { glyph } from './lib/layout/actions';
  import { BLOCKS } from './lib/layout/new-blocks';
  import { change, outline, type JSONPath, type Part, valueAt } from './lib/layout/edit';
  import { type Custom, PLAIN, type Values, withOptions } from './lib/layout/custom';
  import { parseCustom, parseLayout, parseStyle } from './lib/layout/parse';
  import type { Rules } from './lib/layout/rules';
  import { fieldsOf, type Kind, NORMAL, NORMAL_SHARED, WHOLE } from './lib/layout/spec';
  import { DEFAULTS, STYLE, STYLE_GROUPS } from './lib/layout/style';
  import { Look, message } from './lib/look.svelte';
  import { Session } from './lib/session.svelte';
  import { SITUATIONS } from './lib/samples';
  import Stage from './lib/Stage.svelte';
  import { WIDGET } from './lib/widget-settings';

  const session = new Session();
  const editor = new Editor(session);
  const now = $derived(editor.now);
  const look = new Look(() => editor.now);
  const styleName = $derived(now.widget.lyricsStyle);
  const styleText = $derived(now.styles[styleName] ?? '{}');
  const problem = $derived(
    editor.problem || session.failure || session.preferences.problem || look.problem,
  );

  type Tab = 'widget' | 'whole' | 'style' | `/${string}`;
  let picked = $state<Tab>('style');
  const pick = (path: JSONPath) => (picked = `/${path.join('/')}`);
  let situation = $state(SITUATIONS[0]?.name ?? '');
  const parts = $derived.by(() => {
    try {
      parseLayout(now.layout);
      return outline(now.layout);
    } catch {
      return [];
    }
  });
  const part = $derived(parts.find(({ path }) => `/${path.join('/')}` === picked));
  const place = $derived<Tab>(
    picked.startsWith('/') && !part && parts.length > 0 ? 'whole' : picked,
  );
  const styleWorks = $derived.by(() => {
    try {
      parseStyle(styleText);
      return true;
    } catch {
      return false;
    }
  });

  interface Field {
    name: string;
    rule: Rules[string];
    value: unknown;
    normal: unknown;
    required?: boolean;
    set: (value: unknown) => void;
  }
  interface Group {
    title: string;
    fields: Field[];
    about?: string;
    rare?: boolean;
  }

  const groups = $derived.by((): Group[] => {
    if (place === 'widget') {
      return [
        {
          title: '',
          fields: Object.entries(WIDGET).map(([name, rule]) => widgetField(name, rule)),
        },
      ];
    }
    if (place === 'style') {
      if (!styleWorks) return [];
      return styleGroups((name) => ({
        value: valueAt(styleText, [name]),
        normal: atFirst([name]) ?? plain(DEFAULTS[name]),
        set: (value) => {
          writeStyle([name], value ?? atFirst([name]));
        },
      }));
    }
    if (place === 'whole') {
      if (parts.length === 0) return [];
      return [{ title: '', fields: layoutFields([], WHOLE, {}) }];
    }
    return part ? blockGroups(part) : [];
  });

  function widgetField(name: string, rule: Rules[string]): Field {
    const key = name as 'width';
    const value: unknown = now.widget[key];
    return {
      name,
      rule,
      value: value ?? 'never',
      normal: value ?? 'never',
      set: (value) => {
        if (value === undefined || Number.isNaN(value)) return;
        editor.set(key, (value === 'never' ? null : value) as number);
      },
    };
  }

  function blockGroups({ path, kind }: Part): Group[] {
    const { value, own, shared } = fieldsOf(kind);
    const first: Group = {
      title: '',
      fields: value.control
        ? layoutFields(path, { [kind]: value }, {}).map((field) => ({ ...field, required: true }))
        : [],
    };
    const others = layoutFields(path, shared, NORMAL_SHARED);
    const common: Group = { title: 'When, click, room and colours', fields: others, rare: true };
    if (kind === 'custom') return customGroups(path, first, own, common);
    if (kind !== 'lyrics') {
      first.fields.push(...layoutFields(path, own, NORMAL[kind]));
      if (['text', 'buttons', 'progress'].includes(kind)) {
        first.fields.push(...others.filter(({ name }) => name === 'color'));
        common.fields = others.filter(({ name }) => name !== 'color');
      }
      return [first, common];
    }
    const chosen = valueAt(now.layout, [...path, kind]);
    const name = typeof chosen === 'string' ? chosen : styleName;
    const text = now.styles[name] ?? '{}';
    return [
      first,
      ...styleGroups((option) => ({
        value: valueAt(now.layout, [...path, option]),
        normal: atFirst([...path, option]) ?? valueAt(text, [option]) ?? plain(DEFAULTS[option]),
        set: (value) => {
          writeLayout([...path, option], value ?? atFirst([...path, option]));
        },
      })),
      common,
    ];
  }

  function customGroups(path: JSONPath, first: Group, own: Rules, common: Group): Group[] {
    const name = String(valueAt(now.layout, [...path, 'custom']));
    const custom = customOf(name);
    const swap = (name: unknown) => {
      const text = change(now.layout, [...path, 'options'], undefined);
      const next = change(text, [...path, 'custom'], name);
      parseLayout(next);
      editor.write('layout', now.widget.layout, next, true);
    };
    first.fields = first.fields.map((field) => ({ ...field, set: swap }));
    const size = layoutFields(path, { height: own.height as Rules[string] }, { ...custom });
    const written = valueAt(now.layout, [...path, 'options']) as Values | undefined;
    const fields = Object.entries(custom.options).map(([option, rule]) => ({
      name: option,
      rule,
      value: written?.[option],
      normal: custom.normal[option],
      set: (value: unknown) => {
        const others = Object.entries({
          ...written,
          [option]: value as Values[string] | undefined,
        });
        const next = Object.fromEntries(
          others.filter(([, value]) => value !== undefined),
        ) as Values;
        withOptions(name, custom, next);
        writeLayout([...path, 'options'], Object.keys(next).length > 0 ? next : undefined);
      },
    }));
    return [
      { ...first, about: custom.about },
      { title: 'Its own options', fields: [...fields, ...size] },
      common,
    ];
  }

  function customOf(name: string): Custom {
    try {
      return parseCustom(now.blocks[name] ?? '');
    } catch {
      return PLAIN;
    }
  }

  function layoutFields(path: JSONPath, rules: Rules, normal: Record<string, unknown>): Field[] {
    return Object.entries(rules).map(([name, rule]) => ({
      name,
      rule,
      value: valueAt(now.layout, [...path, name]),
      normal: atFirst([...path, name]) ?? normal[name],
      set: (value) => {
        writeLayout([...path, name], value ?? atFirst([...path, name]));
      },
    }));
  }

  function styleGroups(
    field: (name: keyof typeof STYLE) => Pick<Field, 'value' | 'normal' | 'set'>,
  ): Group[] {
    return Object.entries(STYLE_GROUPS).map(([title, names]) => ({
      title,
      fields: names.map((name) => ({ name, rule: STYLE[name], ...field(name) })),
    }));
  }

  function atFirst(path: JSONPath): unknown {
    return original !== null && sameBlocks ? valueAt(original, path) : undefined;
  }

  function plain(value: unknown): unknown {
    return typeof value === 'string' ? value.replace(/^var\(--(\w+)\)$/, '$1') : value;
  }

  function arrange(change: () => Arranged) {
    try {
      const { text, path } = change();
      if (text === now.layout) return;
      parseLayout(text);
      editor.write('layout', now.widget.layout, text, true);
      pick(path);
    } catch (error) {
      fail(error);
    }
  }

  function addBlock(kind: Kind, to?: Place) {
    const { fresh } = BLOCKS[kind];
    if (!fresh) return;
    const inRow = (path: JSONPath) => path.at(-2) === 'row';
    const beside = part && part.path.length > 0 ? part.path : null;
    const end = parts[0]?.kind === 'column' ? ('bottom' as const) : ('right' as const);
    const next: Place = beside
      ? { beside, side: inRow(beside) ? 'right' : 'bottom' }
      : { beside: [], side: end };
    arrange(() => add(now.layout, fresh, to ?? next));
  }

  function removeBlock({ path }: Part) {
    arrange(() => ({ text: remove(now.layout, path), path: parentOf(path) }));
  }

  const among = $derived.by(() => {
    if (!part || part.path.length === 0) return null;
    const list = valueAt(now.layout, part.path.slice(0, -1));
    const inRow = part.path.at(-2) === 'row';
    return { inRow, index: Number(part.path.at(-1)), count: Array.isArray(list) ? list.length : 1 };
  });

  function step({ path }: Part, by: 1 | -1) {
    if (!among) return;
    const beside = [...path.slice(0, -1), among.index + by];
    const side = among.inRow ? (by < 0 ? 'left' : 'right') : by < 0 ? 'top' : 'bottom';
    arrange(() => move(now.layout, path, { beside, side }));
  }

  let newName = $state<string | null>(null);
  let nameField = $state<HTMLInputElement>();
  async function askName() {
    newName = newName === null ? '' : null;
    await tick();
    nameField?.focus();
  }
  async function makeLayout(event: SubmitEvent) {
    event.preventDefault();
    const name = newName?.trim() ?? '';
    try {
      if (name === '') return;
      await newFile('layout', name, change(now.layout, ['name'], name));
      editor.set('layout', name);
      newName = null;
    } catch (error) {
      fail(error);
    }
  }

  let blockName = $state<string | null>(null);
  let blockField = $state<HTMLInputElement>();
  async function askBlockName() {
    blockName = blockName === null ? '' : null;
    await tick();
    blockField?.focus();
  }
  async function makeBlock(event: SubmitEvent, { path }: Part, from: string) {
    event.preventDefault();
    const name = blockName?.trim() ?? '';
    const text = now.blocks[from];
    try {
      if (name === '' || text === undefined) return;
      await newFile('block', name, text);
      editor.made(name, text);
      const next = change(now.layout, [...path, 'custom'], name);
      editor.write('layout', now.widget.layout, next, true);
      blockName = null;
    } catch (error) {
      fail(error);
    }
  }

  function writeLayout(path: JSONPath, value: unknown) {
    const text = change(now.layout, path, value);
    parseLayout(text);
    editor.write('layout', now.widget.layout, text);
  }

  function writeStyle(path: JSONPath, value: unknown) {
    const text = change(styleText, path, value);
    parseStyle(text);
    editor.write('style', styleName, text);
  }

  const file = $derived(
    place === 'style'
      ? { kind: 'style' as const, name: styleName, text: styleText }
      : { kind: 'layout' as const, name: now.widget.layout, text: now.layout },
  );
  let original = $state<string | null>(null);
  const sameBlocks = $derived.by(() => {
    if (original === null || file.kind === 'style') return true;
    const shape = (parts: Part[]) =>
      parts.map(({ kind, path }) => `${kind} ${path.join('/')}`).join();
    return shape(outline(original)) === shape(parts);
  });
  $effect(() => {
    let old = false;
    original = null;
    originalFile(file.kind, file.name).then(
      (text) => {
        if (!old) original = text;
      },
      () => {},
    );
    return () => (old = true);
  });

  function fail(error: unknown) {
    editor.problem = message(error);
  }

  const EXPLAIN = 'explain';
  let explain = $state(localStorage.getItem(EXPLAIN) === 'yes');
  $effect(() => {
    localStorage.setItem(EXPLAIN, explain ? 'yes' : 'no');
  });
  let showRare = $state(false);

  function onkeydown(event: KeyboardEvent) {
    const inField =
      event.target instanceof HTMLElement && event.target.matches('input, select, textarea');
    if (event.key === 'Delete' && !inField && part && part.path.length > 0) removeBlock(part);
    const inText =
      event.target instanceof HTMLElement && event.target.matches('[type=text], textarea');
    if (!event.ctrlKey || inText) return;
    if (event.key === 'z') editor.undo();
    else if (event.key === 'y') editor.redo();
    else return;
    event.preventDefault();
  }

  const PLACES = [
    ['style', 'Lyrics style'],
    ['widget', 'Position and size'],
    ['whole', 'Whole layout'],
  ] as const;
</script>

<svelte:window {onkeydown} />

{#snippet controls(fields: Field[])}
  {#each fields as { name, rule, value, normal, required, set } (name)}
    <Control
      {name}
      {rule}
      {value}
      {normal}
      {required}
      {explain}
      styles={Object.keys(now.styles)}
      blocks={Object.keys(now.blocks)}
      onchange={set}
    />
  {/each}
{/snippet}

<div class="window">
  <header>
    <label>
      Layout
      <select
        value={now.widget.layout}
        onchange={({ currentTarget }) => {
          editor.set('layout', currentTarget.value);
          if (part) picked = 'whole';
          blockName = null;
        }}
      >
        {#each now.layoutNames as name (name)}<option>{name}</option>{/each}
      </select>
    </label>
    <label>
      Lyrics style
      <select
        value={styleName}
        onchange={({ currentTarget }) => {
          editor.set('lyricsStyle', currentTarget.value);
        }}
      >
        {#each Object.keys(now.styles) as name (name)}<option>{name}</option>{/each}
      </select>
    </label>
    <button onclick={askName} aria-expanded={newName !== null}>New layout…</button>
    {#if newName !== null}
      <form onsubmit={makeLayout}>
        <input
          type="text"
          aria-label="Name of the new layout"
          placeholder="Name, starts as a copy"
          bind:this={nameField}
          bind:value={newName}
        />
        <button>Make it</button>
      </form>
    {/if}
    <span class="room"></span>
    <button
      disabled={!editor.canUndo}
      onclick={() => {
        editor.undo();
      }}
    >
      Undo
    </button>
    <button
      disabled={!editor.canRedo}
      onclick={() => {
        editor.redo();
      }}
    >
      Redo
    </button>
  </header>

  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

  <Stage
    {look}
    {session}
    light={now.lightTaskbar}
    widget={now.widget}
    {parts}
    selected={part?.path}
    bind:situation
    onselect={pick}
    onmove={(from: JSONPath, to: Place) => {
      arrange(() => move(now.layout, from, to));
    }}
    onadd={addBlock}
  />

  <div class="panes">
    <nav aria-label="What to change">
      {#each PLACES as [id, title] (id)}
        <button class={{ chosen: place === id }} onclick={() => (picked = id)}>{title}</button>
      {/each}
      <h2>Blocks</h2>
      {#each parts as { path, kind, hint, level } (path.join('/'))}
        <button
          class={{ chosen: part?.path === path }}
          style:padding-left="{10 + level * 14}px"
          onclick={() => pick(path)}
        >
          <i>{glyph(BLOCKS[kind].icon)}</i>
          {hint || BLOCKS[kind].title}
        </button>
      {/each}
    </nav>

    <main>
      <div class="title">
        <h1>
          {part ? BLOCKS[part.kind].title : PLACES.find(([id]) => id === place)?.[1]}
        </h1>
        <label class="explain"><input type="checkbox" bind:checked={explain} /> Explain</label>
      </div>
      {#if part && among}
        <div class="tools">
          <button
            aria-label="Move back"
            disabled={among.index === 0}
            onclick={() => {
              step(part, -1);
            }}
          >
            {among.inRow ? '←' : '↑'}
          </button>
          <button
            aria-label="Move on"
            disabled={among.index === among.count - 1}
            onclick={() => {
              step(part, 1);
            }}
          >
            {among.inRow ? '→' : '↓'}
          </button>
          <button
            onclick={() => {
              arrange(() => duplicate(now.layout, part.path));
            }}
          >
            Copy
          </button>
          <button
            onclick={() => {
              arrange(() => wrap(now.layout, part.path, among.inRow ? 'column' : 'row'));
            }}
          >
            Put in a {among.inRow ? 'column' : 'row'}
          </button>
          <button
            onclick={() => {
              removeBlock(part);
            }}
          >
            Remove
          </button>
        </div>
      {/if}
      {#if part?.kind === 'custom'}
        <div class="tools">
          <button onclick={() => editFile('block', part.hint).catch(fail)}>
            Open the HTML of “{part.hint}”
          </button>
          <button onclick={askBlockName} aria-expanded={blockName !== null}>New block…</button>
          {#if blockName !== null}
            <form
              onsubmit={(event: SubmitEvent) => {
                void makeBlock(event, part, part.hint);
              }}
            >
              <input
                type="text"
                aria-label="Name of the new block"
                placeholder="Name, starts as a copy"
                bind:this={blockField}
                bind:value={blockName}
              />
              <button>Make it</button>
            </form>
          {/if}
        </div>
      {/if}
      {#key `${place} ${now.widget.layout} ${styleName}`}
        {#each groups as { title, fields, rare, about } (title)}
          {#if rare}
            {const used = $derived(fields.filter(({ value }) => value !== undefined).length)}
            <details bind:open={showRare}>
              <summary>{title}{used > 0 ? ` (${used} set)` : ''}</summary>
              {@render controls(fields)}
            </details>
          {:else}
            {#if title}<h2>{title}</h2>{/if}
            {@render controls(fields)}
            {#if about}<p class="about">{about}</p>{/if}
          {/if}
        {:else}
          <p>There is a mistake in this file. Fix it there, and the controls come back.</p>
        {/each}
      {/key}
      {#if place !== 'widget'}
        <footer>
          <button onclick={() => editFile(file.kind, file.name).catch(fail)}>
            Open “{file.name}” as a file
          </button>
          {#if original !== null && original !== file.text}
            <button
              onclick={() => {
                if (original) editor.write(file.kind, file.name, original);
              }}
            >
              Back to the original
            </button>
          {/if}
        </footer>
      {/if}
    </main>

    <section aria-label="Preview">
      <h2>In every situation</h2>
      <Board
        {look}
        light={now.lightTaskbar}
        widget={now.widget}
        chosen={situation}
        onchoose={(name: string) => (situation = name)}
      />
    </section>
  </div>
</div>

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
    font-family: 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
    font-size: 14px;
  }

  header {
    display: flex;
    gap: 8px 16px;
    align-items: center;
    padding: 12px 16px;
    border-bottom: 1px solid var(--line);
  }

  header .room {
    flex: 1;
  }

  .panes {
    display: grid;
    flex: 1;
    grid-template-columns: 190px minmax(260px, 1fr) minmax(300px, 420px);
    min-height: 0;
  }

  nav,
  main,
  section {
    min-width: 0;
    padding: 12px 16px 24px;
    overflow: auto;
    scrollbar-color: #3a5a55 transparent;
    scrollbar-width: thin;
  }

  nav {
    padding-inline: 8px;
    border-right: 1px solid var(--line);
  }

  section {
    border-left: 1px solid var(--line);
  }

  nav button {
    display: block;
    width: 100%;
    padding: 7px 10px;
    overflow: hidden;
    border: 0;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    background: none;
  }

  nav i {
    margin-right: 6px;
    font-style: normal;
    font-family: 'Segoe Fluent Icons', 'Segoe MDL2 Assets', sans-serif;
    color: var(--muted);
  }

  .title,
  .tools,
  form {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .title {
    justify-content: space-between;
    margin-bottom: 8px;
  }

  h1 {
    font-weight: 600;
    font-size: 18px;
  }

  .explain {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
    color: var(--muted);
  }

  .about {
    margin: 4px 0 8px;
    font-size: 12px;
    color: var(--muted);
  }

  .tools {
    flex-wrap: wrap;
    margin-bottom: 10px;
  }

  summary {
    margin: 14px 0 6px;
    font-weight: 600;
    font-size: 13px;
    color: var(--active);
    cursor: pointer;
  }

  nav .chosen {
    background: var(--line);
  }

  nav h2 {
    padding-left: 10px;
  }

  h2 {
    margin: 18px 0 6px;
    font-weight: 600;
    font-size: 13px;
    color: var(--active);
  }

  h2:first-child {
    margin-top: 0;
  }

  .problem {
    padding: 8px 16px;
    color: #1d1400;
    background: var(--active);
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 20px;
  }

  .window :global(:is(select, input:not([type='range']), textarea, header button, main button)) {
    font: inherit;
  }

  .window :global(:is(select, input[type='text'], input[type='number'], textarea)) {
    padding: 4px 8px;
    border: 1px solid #3a5a55;
    border-radius: 4px;
    color: var(--text);
    background: #0b1716;
  }

  .window :global(select option) {
    background: #0b1716;
  }

  .window :global(:is(header, footer, li, .tools) button) {
    padding: 4px 12px;
    border: 1px solid #3a5a55;
    border-radius: 4px;
    color: var(--text);
    background: none;
  }

  .window :global(li button) {
    padding: 2px 4px;
  }

  .window :global(button:hover:not(:disabled)) {
    background-color: #1b3331;
  }

  .window :global(button:disabled) {
    opacity: 0.4;
  }

  .window :global(input) {
    accent-color: var(--active);
  }

  nav button {
    font: inherit;
    color: var(--text);
  }
</style>
