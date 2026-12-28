import fallback from '../../layouts/two-lines.jsonc?raw';
import { prepareCss } from './layout/css';
import { type Custom, PLAIN, type Values, withOptions } from './layout/custom';
import { type Layout, parseCustom, parseLayout, parseStyle } from './layout/parse';
import { customBlocks, styleNames } from './layout/spec';
import type { Style } from './layout/style';
import type { Preferences } from './types';

const BLOCKS_REST_MS = 3_000;

interface Known {
  html: string;
  custom: Custom;
}

export class Look {
  #lastLayout: Layout = parseLayout(fallback);
  #lastStyles: Record<string, Partial<Style>> = {};
  #lastCss = '';
  #lastBlocks: Record<string, Known> = {};
  #reported = $state.raw<{ problem: string; blocks: string } | null>(null);
  #resting = $state.raw<string | null>(null);
  #stuckBefore = '';
  #preferences: () => Preferences;

  constructor(preferences: () => Preferences) {
    this.#preferences = preferences;
  }

  #layout = $derived.by(() => {
    const text = this.#preferences().layout;
    let problem = '';
    try {
      if (text) this.#lastLayout = parseLayout(text);
    } catch (error) {
      problem = `Mistake in the layout. ${message(error)}`;
    }
    return { ...this.#lastLayout, problem };
  });

  #styles = $derived.by(() => {
    const { styles: texts, widget } = this.#preferences();
    const byName: Record<string, Partial<Style>> = {};
    let problem = '';
    for (const wanted of styleNames(this.#layout.block)) {
      const name = wanted === true ? widget.lyricsStyle : wanted;
      const text = texts[name];
      try {
        if (text !== undefined) this.#lastStyles[name] = parseStyle(text);
        else if (wanted !== true) {
          throw new Error(`There is no such style. There is ${Object.keys(texts).join(', ')}`);
        }
      } catch (error) {
        problem ||= `Mistake in the lyrics style “${name}”. ${message(error)}`;
      }
      byName[name] = this.#lastStyles[name] ?? {};
    }
    return { byName, chosen: widget.lyricsStyle, problem };
  });

  #css = $derived.by(() => {
    let problem = '';
    try {
      this.#lastCss = prepareCss(this.#layout.look.css ?? '');
    } catch (error) {
      problem = `Mistake in the CSS of the layout. ${message(error)}`;
    }
    return { text: this.#lastCss, problem };
  });

  #blockFiles = $derived.by(() => {
    const { blocks } = this.#preferences();
    const names = customBlocks(this.#layout.block).map(({ value }) => value);
    return JSON.stringify(Object.fromEntries(names.map((name) => [name, blocks[name] ?? null])));
  });

  #blocks = $derived.by(() => {
    const files = JSON.parse(this.#blockFiles) as Record<string, string | null>;
    const byName: Record<string, Known> = {};
    let problem = '';
    for (const [name, html] of Object.entries(files)) {
      try {
        if (html === null) {
          const known = Object.keys(this.#preferences().blocks).join(', ');
          throw new Error(`There is no such block. There is ${known}`);
        }
        this.#lastBlocks[name] = { html, custom: parseCustom(html) };
      } catch (error) {
        problem ||= `Mistake in the block “${name}”. ${message(error)}`;
      }
      byName[name] = this.#lastBlocks[name] ?? { html: '', custom: PLAIN };
    }
    for (const { value, options } of customBlocks(this.#layout.block)) {
      try {
        if (problem === '') withOptions(value, byName[value]?.custom ?? PLAIN, options);
      } catch (error) {
        problem = `Mistake in the layout. ${message(error)}`;
      }
    }
    return { byName, problem };
  });

  layout = $derived<Layout>(this.#layout);
  css = $derived(this.#css.text);
  problem = $derived(
    this.#layout.problem ||
      this.#css.problem ||
      this.#styles.problem ||
      this.#blocks.problem ||
      (this.#reported?.blocks === this.#blockFiles ? this.#reported.problem : ''),
  );

  custom({ value: name, options }: { value: string; options?: Values }) {
    const { html, custom } = this.#blocks.byName[name] ?? { html: '', custom: PLAIN };
    try {
      return { html, custom, options: withOptions(name, custom, options) };
    } catch {
      return { html, custom, options: custom.normal };
    }
  }

  get resting(): boolean {
    return this.#resting === this.#blockFiles;
  }

  stuck(name: string): void {
    const files = this.#blockFiles;
    if (this.#resting === files) return;
    this.report(`The block “${name}” does not answer. A script in it may never end`);
    this.#resting = files;
    if (this.#stuckBefore !== files) {
      setTimeout(() => {
        if (this.#resting === files) this.#resting = null;
      }, BLOCKS_REST_MS);
    }
    this.#stuckBefore = files;
  }

  report(problem: string): void {
    this.#reported = { problem, blocks: this.#blockFiles };
  }

  style(name: string | true): Partial<Style> {
    return this.#styles.byName[name === true ? this.#styles.chosen : name] ?? {};
  }
}

export function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
