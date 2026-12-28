<script lang="ts">
  import ButtonList from './ButtonList.svelte';
  import { COLORS, type Control, type Rule } from './layout/rules';
  import { LABELS } from './widget-settings';

  let {
    name,
    rule,
    value,
    normal,
    required = false,
    styles = [],
    blocks = [],
    explain = false,
    onchange,
  }: {
    name: string;
    rule: Rule<unknown> & { control?: Control };
    value: unknown;
    normal?: unknown;
    required?: boolean;
    styles?: string[];
    blocks?: string[];
    explain?: boolean;
    onchange: (value: unknown) => void;
  } = $props();

  const id = $props.id();
  const OWN = '#ffd08a';

  const control = $derived(rule.control);
  const shown = $derived(value ?? normal);
  const about = $derived(
    rule.about ?? (rule.schema as { description?: string }).description?.split('\n')[0],
  );
  const opens = $derived(
    typeof shown === 'object' && shown !== null && 'open' in shown ? String(shown.open) : null,
  );
  let field = $state<HTMLInputElement>();
  const label = $derived(
    LABELS[name] ?? words(name).replace(/^./, (letter) => letter.toUpperCase()),
  );
  const isNumber = $derived(typeof shown === 'number');
  const colorName = $derived(
    shown === undefined
      ? ''
      : typeof shown === 'string' && Object.hasOwn(COLORS, shown)
        ? shown
        : 'own',
  );
  let problem = $state('');
  let draft = $state<string | null>(null);

  const asText = (value: unknown) =>
    typeof value === 'string' || typeof value === 'number' ? String(value) : '';

  function change(next: unknown) {
    try {
      onchange(next);
      problem = '';
    } catch (error) {
      problem = error instanceof Error ? error.message.replace(/^Line \d+: /, '') : String(error);
    }
  }

  function insert(word: string, join: string | undefined) {
    const text = typeof shown === 'string' ? shown : '';
    if (join !== undefined) {
      change(text === '' ? word : text + join + word);
      return;
    }
    const at = field?.selectionStart ?? text.length;
    change(text.slice(0, at) + word + text.slice(field?.selectionEnd ?? at));
  }

  function step(min: number, max: number) {
    return max <= 1 ? 0.05 : name.toLowerCase().includes('weight') ? 100 : 1;
  }

  function words(option: string) {
    return option.replace(/[A-Z]/g, (letter) => ` ${letter.toLowerCase()}`);
  }
</script>

<div class="control">
  <label for={id}>{label}</label>
  {#if !required && value !== undefined && JSON.stringify(normal) !== JSON.stringify(value)}
    <button
      class="reset"
      onclick={() => {
        change(undefined);
      }}
    >
      Reset
    </button>
  {/if}
  <div class="input">
    {#if control?.type === 'number'}
      {const { min, max, also, start = 100 } = $derived(control)}
      <div class="line">
        {#if also !== undefined}
          <select
            value={shown === undefined ? '' : isNumber ? 'number' : 'also'}
            aria-label="{label}, kind"
            onchange={({ currentTarget }) => {
              change(
                currentTarget.value === 'also'
                  ? also
                  : currentTarget.value === 'number'
                    ? Math.max(min, Math.min(max, start))
                    : undefined,
              );
            }}
          >
            {#if normal === undefined}<option value="">Automatic</option>{/if}
            <option value="also">{also === true ? 'All that is left' : words(also)}</option>
            <option value="number">A number</option>
          </select>
        {/if}
        {#if also === undefined || isNumber}
          <input
            {id}
            type="range"
            {min}
            max={Math.min(max, 600)}
            step={step(min, max)}
            value={isNumber ? shown : min}
            oninput={({ currentTarget }) => {
              change(currentTarget.valueAsNumber);
            }}
          />
          <input
            class="number"
            type="number"
            aria-label="{label}, as a number"
            {min}
            {max}
            step={step(min, max)}
            value={isNumber ? shown : ''}
            onchange={({ currentTarget }) => {
              change(currentTarget.value === '' ? undefined : currentTarget.valueAsNumber);
            }}
          />
        {/if}
      </div>
    {:else if control?.type === 'choice'}
      <select
        {id}
        value={opens === null ? (shown ?? '') : 'own'}
        onchange={({ currentTarget }) => {
          change(
            currentTarget.value === 'own' ? { open: 'https://' } : currentTarget.value || undefined,
          );
        }}
      >
        {#if normal === undefined}<option value="">Nothing special</option>{/if}
        {#each control.options as option (option)}<option value={option}>
            {words(option)}
          </option>{/each}
        {#if control.open}<option value="own">open a file or link</option>{/if}
      </select>
      {#if opens !== null}
        <input
          type="text"
          aria-label="File, folder, program or link to open"
          value={opens}
          oninput={({ currentTarget }) => {
            change({ open: currentTarget.value });
          }}
        />
      {/if}
    {:else if control?.type === 'style'}
      <select
        {id}
        value={shown === true ? '' : shown}
        onchange={({ currentTarget }) => {
          change(currentTarget.value || true);
        }}
      >
        <option value="">The one picked above</option>
        {#each styles as style (style)}<option value={style}>always {style}</option>{/each}
      </select>
    {:else if control?.type === 'block'}
      <select
        {id}
        value={shown}
        onchange={({ currentTarget }) => {
          change(currentTarget.value);
        }}
      >
        {#each blocks as block (block)}<option>{block}</option>{/each}
      </select>
    {:else if control?.type === 'code'}
      <textarea
        {id}
        class="code"
        rows="8"
        spellcheck="false"
        placeholder={'.art {\n  border-radius: 50%;\n}'}
        value={draft ?? (Array.isArray(shown) ? shown.join('\n') : asText(shown))}
        oninput={({ currentTarget: { value } }) => {
          draft = value;
          const lines = value.split('\n');
          change(value.trim() === '' ? undefined : lines.length > 1 ? lines : value);
        }}
        onblur={() => (draft = null)}></textarea>
    {:else if control?.type === 'switch'}
      <input
        {id}
        type="checkbox"
        checked={shown === true}
        onchange={({ currentTarget }) => {
          change(currentTarget.checked);
        }}
      />
    {:else if control?.type === 'color'}
      <div class="line">
        <select
          {id}
          value={colorName}
          onchange={({ currentTarget }) => {
            change(currentTarget.value === 'own' ? OWN : currentTarget.value || undefined);
          }}
        >
          {#if normal === undefined}<option value="">Automatic</option>{/if}
          {#each Object.keys(COLORS) as color (color)}<option value={color}>{color}</option>{/each}
          <option value="own">my own</option>
        </select>
        {#if colorName === 'own'}
          <input
            type="color"
            aria-label="{label}, picker"
            value={/^#[\da-f]{6}$/i.test(String(shown)) ? shown : OWN}
            oninput={({ currentTarget }) => {
              change(currentTarget.value);
            }}
          />
          <input
            type="text"
            aria-label="{label}, as text"
            value={shown}
            oninput={({ currentTarget }) => {
              change(currentTarget.value);
            }}
          />
        {/if}
      </div>
    {:else if control?.type === 'lines'}
      <textarea
        {id}
        rows="2"
        value={Array.isArray(shown) ? shown.join('\n') : ''}
        oninput={({ currentTarget }) => {
          change(currentTarget.value.split('\n'));
        }}></textarea>
    {:else if control?.type === 'buttons'}
      <ButtonList {id} value={Array.isArray(shown) ? shown : []} onchange={change} />
    {:else}
      <input
        {id}
        type="text"
        bind:this={field}
        value={shown ?? ''}
        oninput={({ currentTarget }) => {
          change(
            currentTarget.value === '' && normal === undefined ? undefined : currentTarget.value,
          );
        }}
      />
      {#if control?.type === 'text' && control.insert}
        {const { join } = $derived(control)}
        <div class="words">
          {#each control.insert as word (word)}
            <button
              onclick={() => {
                insert(word, join);
              }}
            >
              {word}
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </div>

  {#if problem}
    <p class="problem" role="alert">{problem}</p>
  {:else if about && explain}
    <p class="about">{about}</p>
  {/if}
</div>

<style>
  .control {
    display: grid;
    grid-template:
      'label input reset' minmax(32px, auto)
      '. about about' auto / minmax(90px, 128px) minmax(0, 1fr) 40px;
    gap: 0 10px;
    align-items: start;
    padding: 2px 0;
  }

  label {
    padding-top: 6px;
    line-height: 1.35;
  }

  .input {
    display: flex;
    grid-area: input;
    flex-direction: column;
    gap: 6px;
    justify-content: center;
    min-width: 0;
    min-height: 32px;
  }

  .line {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .line select {
    flex: none;
    max-width: 130px;
  }

  .about,
  .problem {
    grid-area: about;
    margin-bottom: 6px;
    font-size: 12px;
    line-height: 1.35;
    color: var(--muted);
  }

  .problem {
    color: var(--active);
  }

  .reset {
    grid-area: reset;
    padding: 8px 0 0;
    border: 0;
    font-size: 12px;
    text-align: right;
    color: var(--muted);
    background: none;
  }

  .reset:hover {
    color: var(--text);
  }

  .words {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .words button {
    padding: 1px 7px;
    border: 1px solid var(--line);
    border-radius: 99px;
    font-size: 12px;
    color: var(--muted);
    background: none;
  }

  .words button:hover {
    color: var(--text);
  }

  input[type='range'] {
    flex: 1;
    min-width: 60px;
  }

  input[type='checkbox'] {
    align-self: start;
    width: 16px;
    height: 16px;
  }

  input[type='text'],
  textarea {
    width: 100%;
    min-width: 0;
  }

  .code {
    font-family: 'Cascadia Mono', Consolas, monospace !important;
    font-size: 12px !important;
    white-space: pre;
    resize: vertical;
  }

  .number {
    width: 62px;
  }
</style>
