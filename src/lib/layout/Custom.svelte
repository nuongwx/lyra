<script lang="ts">
  import { blockPage } from '../backend';
  import { rerunWhenChanged } from '../rerun';
  import { type Action, isActionName } from './actions';
  import type { View } from './view';
  import type { Custom, Values } from './custom';

  let {
    name,
    html,
    custom,
    options,
    height,
    view,
  }: {
    name: string;
    html: string;
    custom: Custom;
    options: Values;
    height: string;
    view: View;
  } = $props();

  const THEME = ['text', 'muted', 'accent', 'cover', 'hover', 'track', 'font'];

  const PING_MS = 4_000;

  let frame = $state<HTMLIFrameElement>();
  let ready = $state(false);
  let answered = true;

  const progress = $derived(/progress/i.test(html) ? view.facts.progress : { song: 0, line: 0 });
  const cover = $derived(view.cover);
  const theme = $derived(view.theme);
  const settings = $derived(JSON.stringify(options));
  const news = $derived(
    JSON.stringify({ values: view.facts.values, states: [...view.facts.states], progress }),
  );

  function send(message: object) {
    frame?.contentWindow?.postMessage({ lyra: message }, '*');
  }

  $effect(() => {
    if (!ready || !frame) return;
    rerunWhenChanged(theme);
    const style = getComputedStyle(frame);
    const colors = Object.fromEntries(
      THEME.map((name) => [name, style.getPropertyValue(`--${name}`).trim()]),
    );
    send({ theme: colors, options: JSON.parse(settings) as Values });
  });
  $effect(() => {
    if (!ready) return;
    let old = false;
    const show = (art: Blob | null) => {
      if (!old) send({ art });
    };
    if (cover) {
      fetch(cover)
        .then((answer) => answer.blob())
        .then(show, () => {
          show(null);
        });
    } else show(null);
    return () => (old = true);
  });
  $effect(() => {
    if (ready) send(JSON.parse(news) as object);
  });

  $effect(() => {
    const timer = setInterval(() => {
      if (!answered) {
        view.stuck(name);
        return;
      }
      answered = false;
      send({ ping: true });
    }, PING_MS);
    return () => {
      clearInterval(timer);
    };
  });

  function isAction(action: unknown): action is Action {
    if (typeof action === 'string') return isActionName(action);
    return (
      typeof action === 'object' &&
      action !== null &&
      (('open' in action && typeof action.open === 'string') ||
        ('seek' in action && typeof action.seek === 'number'))
    );
  }

  function messageIn(data: unknown): Record<string, unknown> | null {
    if (typeof data !== 'object' || data === null || !('lyra' in data)) return null;
    const { lyra } = data;
    return typeof lyra === 'object' ? (lyra as Record<string, unknown> | null) : null;
  }

  function onmessage({ source, data }: MessageEvent) {
    if (!frame || source !== frame.contentWindow) return;
    const message = messageIn(data);
    if (!message) return;
    answered = true;
    if (message.ready) ready = true;
    if (typeof message.problem === 'string') {
      view.report(`Mistake in the block “${name}”. ${message.problem.slice(0, 200)}`);
    }
    const clicked = navigator.userActivation.isActive && document.activeElement === frame;
    if (!custom.clicks || !clicked) return;
    if (message.click) frame.parentElement?.click();
    if (isAction(message.act)) view.run(message.act);
    else if (message.act !== undefined) {
      view.report(`The block “${name}” asks for something lyra can’t do`);
    }
  }
</script>

<svelte:window {onmessage} />

<iframe
  title={name}
  sandbox="allow-scripts"
  tabindex="-1"
  data-ready={ready || undefined}
  class={{ clicks: custom.clicks }}
  style:height
  bind:this={frame}
  {...blockPage(name, html)}
></iframe>

<style>
  iframe {
    display: block;
    width: 100%;
    border: 0;
    color-scheme: normal;
    pointer-events: none;
  }

  .clicks {
    pointer-events: auto;
  }
</style>
