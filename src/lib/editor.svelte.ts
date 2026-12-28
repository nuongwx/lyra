import { type FileKind, saveFile, setWidget } from './backend';
import { message } from './look.svelte';
import type { Session } from './session.svelte';
import type { Preferences, WidgetSettings } from './types';

type Setting = keyof WidgetSettings;
type Change =
  | { setting: Setting; value: WidgetSettings[Setting] }
  | { file: FileKind; name: string; text: string };
interface Step {
  undo: Change;
  redo: Change;
  at: number;
}

const ONE_STEP_MS = 800;
const SETTLED_MS = 1_500;

export class Editor {
  #session: Session;
  #ahead = $state.raw<Preferences | null>(null);
  #past = $state.raw<Step[]>([]);
  #future = $state.raw<Step[]>([]);
  #waiting: Record<string, Change> = {};
  #saving = false;
  #settle: ReturnType<typeof setTimeout> | undefined;

  problem = $state('');
  now = $derived.by(() => this.#ahead ?? this.#session.preferences);
  canUndo = $derived(this.#past.length > 0);
  canRedo = $derived(this.#future.length > 0);

  constructor(session: Session) {
    this.#session = session;
  }

  set<S extends Setting>(setting: S, value: WidgetSettings[S]): void {
    this.#change({ setting, value });
  }

  write(file: FileKind, name: string, text: string, alone = false): void {
    this.#change({ file, name, text }, alone);
  }

  made(name: string, text: string): void {
    this.#ahead = { ...this.now, blocks: { ...this.now.blocks, [name]: text } };
  }

  undo(): void {
    const step = this.#past.at(-1);
    if (!step || !this.#replace(step.redo, step.undo)) return;
    this.#past = this.#past.slice(0, -1);
    this.#future = [...this.#future, step];
  }

  redo(): void {
    const step = this.#future.at(-1);
    if (!step || !this.#replace(step.undo, step.redo)) return;
    this.#future = this.#future.slice(0, -1);
    this.#past = [...this.#past, { ...step, at: 0 }];
  }

  #change(redo: Change, alone = false): void {
    const undo = this.#current(redo);
    if (!undo || same(undo, redo)) return;
    const last = this.#past.at(-1);
    const at = alone ? -Infinity : performance.now();
    if (!alone && last && target(last.redo) === target(redo) && at - last.at < ONE_STEP_MS) {
      this.#past = [...this.#past.slice(0, -1), { undo: last.undo, redo, at }];
    } else {
      this.#past = [...this.#past, { undo, redo, at }];
    }
    this.#future = [];
    this.#apply(redo);
  }

  #replace(expected: Change, next: Change): boolean {
    const current = this.#current(expected);
    if (current && same(current, expected)) {
      this.#apply(next);
      return true;
    }
    this.#past = [];
    this.#future = [];
    this.problem = 'That was changed somewhere else since, so it can’t be undone here.';
    return false;
  }

  #current(change: Change): Change | null {
    const { layout, styles, blocks, widget } = this.now;
    if ('setting' in change) return { setting: change.setting, value: widget[change.setting] };
    if (change.file === 'layout') {
      return change.name === widget.layout ? { ...change, text: layout } : null;
    }
    const text = (change.file === 'style' ? styles : blocks)[change.name];
    return text === undefined ? null : { ...change, text };
  }

  #apply(change: Change): void {
    this.problem = '';
    const { now } = this;
    if ('file' in change) {
      const { file, name, text } = change;
      this.#ahead =
        file === 'layout'
          ? { ...now, layout: text }
          : file === 'style'
            ? { ...now, styles: { ...now.styles, [name]: text } }
            : { ...now, blocks: { ...now.blocks, [name]: text } };
    } else if (change.setting === 'layout') {
      this.#ahead = null;
    } else {
      this.#ahead = { ...now, widget: { ...now.widget, [change.setting]: change.value } };
    }
    this.#waiting[target(change)] = change;
    if (!this.#saving) void this.#save();
  }

  async #save(): Promise<void> {
    this.#saving = true;
    clearTimeout(this.#settle);
    try {
      for (;;) {
        const changes = Object.values(this.#waiting);
        if (changes.length === 0) break;
        this.#waiting = {};
        for (const change of changes) {
          if ('setting' in change) await setWidget(change.setting, change.value);
          else await saveFile(change.file, change.name, change.text);
        }
      }
    } catch (error) {
      this.#waiting = {};
      this.problem = message(error);
    }
    this.#saving = false;
    this.#settle = setTimeout(() => (this.#ahead = null), SETTLED_MS);
  }
}

function target(change: Change): string {
  return 'setting' in change ? change.setting : `${change.file}/${change.name}`;
}

function same(a: Change, b: Change): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
