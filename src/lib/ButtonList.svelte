<script lang="ts">
  import { ACTIONS, type ActionName, glyph, ICONS, isActionName } from './layout/actions';

  type Own = { icon?: string; label?: string; click?: unknown };
  type Written = string | Own;

  let {
    id,
    value,
    onchange,
  }: { id: string; value: Written[]; onchange: (value: Written[]) => void } = $props();

  const actions = Object.entries(ACTIONS) as [ActionName, { icon: string; label: string }][];
  const OWN: Own = { icon: 'star', click: { open: 'https://' } };

  function look(button: Written): { icon: string; label: string } {
    if (typeof button === 'string') {
      return isActionName(button) ? ACTIONS[button] : { icon: 'more', label: button };
    }
    return { icon: button.icon ?? 'more', label: button.label ?? 'Your own button' };
  }

  function opens(button: Written): string | null {
    if (typeof button === 'string') return null;
    const { click } = button;
    const open = typeof click === 'object' && click !== null && 'open' in click && click.open;
    return typeof open === 'string' ? open : null;
  }

  function replace(i: number, button: Written) {
    onchange(value.map((old, n) => (n === i ? button : old)));
  }

  function move(from: number, by: number) {
    const next = [...value];
    const [button] = next.splice(from, 1);
    if (button !== undefined) next.splice(from + by, 0, button);
    onchange(next);
  }
</script>

<ul>
  {#each value as button, i (i)}
    {const { icon, label } = $derived(look(button))}
    {const open = $derived(opens(button))}
    <li>
      <span class="icon">{glyph(icon)}</span>
      {#if typeof button === 'object' && open !== null}
        <select
          aria-label="Symbol"
          value={icon}
          onchange={({ currentTarget }) => {
            replace(i, { ...button, icon: currentTarget.value });
          }}
        >
          {#if !(icon in ICONS)}<option>{icon}</option>{/if}
          {#each Object.keys(ICONS) as name (name)}<option>{name}</option>{/each}
        </select>
        <input
          type="text"
          aria-label="File, folder, program or link to open"
          value={open}
          oninput={({ currentTarget }) => {
            replace(i, { ...button, click: { open: currentTarget.value } });
          }}
        />
      {:else}
        <span class="label">{label}</span>
      {/if}
      <button
        aria-label="Move {label} left"
        disabled={i === 0}
        onclick={() => {
          move(i, -1);
        }}
      >
        ←
      </button>
      <button
        aria-label="Move {label} right"
        disabled={i === value.length - 1}
        onclick={() => {
          move(i, 1);
        }}
      >
        →
      </button>
      <button
        aria-label="Remove {label}"
        onclick={() => {
          onchange(value.filter((_, n) => n !== i));
        }}
      >
        ✕
      </button>
    </li>
  {/each}
</ul>
<select
  {id}
  value=""
  onchange={({ currentTarget }) => {
    onchange([...value, currentTarget.value === 'own' ? OWN : currentTarget.value]);
    currentTarget.value = '';
  }}
>
  <option value="" disabled>Add a button…</option>
  {#each actions as [name, { label }] (name)}<option value={name}>{label}</option>{/each}
  <option value="own">Open a file or link</option>
</select>

<style>
  ul {
    margin-bottom: 6px;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
    min-height: 32px;
  }

  .icon {
    flex: none;
    width: 24px;
    font-family: 'Segoe Fluent Icons', 'Segoe MDL2 Assets', sans-serif;
  }

  .label {
    flex: 1;
  }

  input {
    flex: 1 0 100%;
    order: 1;
    margin-bottom: 6px;
  }

  li select {
    flex: 1;
    min-width: 0;
  }

  button {
    min-width: 26px;
  }
</style>
