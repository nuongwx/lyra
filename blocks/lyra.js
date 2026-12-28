(() => {
  const root = document.documentElement;
  const listeners = [];
  const texts = [];
  let artAddress = null;
  let states = [];
  let news = {};

  const tell = (message) => parent.postMessage({ lyra: message }, '*');

  const lyra = {
    now: null,
    on(listener) {
      listeners.push(listener);
      if (lyra.now) listener(lyra.now);
    },
    act(action) {
      tell({ act: action });
    },
  };
  window.lyra = Object.freeze({
    get now() {
      return lyra.now;
    },
    on: lyra.on,
    act: lyra.act,
  });

  const base = document.createElement('style');
  base.textContent = `
    * { box-sizing: border-box; }
    html, body { height: 100%; margin: 0; overflow: hidden; background: transparent; }
    body { color: var(--text); font: 14px var(--font), 'Segoe UI', sans-serif; cursor: default; user-select: none; }
  `;
  root.prepend(base);

  function fill(text, values) {
    return text.replace(/\{([\w|]+)\}/g, (whole, names) => {
      const known = names.split('|').filter((name) => name in values);
      if (known.length === 0) return whole;
      return known.map((name) => values[name]).find((value) => value !== '') ?? '';
    });
  }

  function findTexts() {
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      const inCode = node.parentElement?.closest('script, style');
      if (!inCode && /\{[\w|]+\}/.test(node.data)) texts.push({ node, written: node.data });
    }
  }

  function show() {
    const { values } = lyra.now;
    for (const { node, written } of texts) {
      const text = fill(written, values);
      if (node.data !== text) node.data = text;
    }
  }

  function take({ art, theme, ...changed }) {
    if (art !== undefined) {
      if (artAddress) URL.revokeObjectURL(artAddress);
      artAddress = art && URL.createObjectURL(art);
      root.style.setProperty('--art', artAddress ? `url("${artAddress}")` : 'none');
    }
    for (const [name, value] of Object.entries(theme ?? {})) {
      root.style.setProperty(`--${name}`, value);
    }
    for (const [name, value] of Object.entries(changed.options ?? {})) {
      root.style.setProperty(`--${name}`, String(value));
    }
    if (changed.progress) {
      root.style.setProperty('--progress', changed.progress.song);
      root.style.setProperty('--line-progress', changed.progress.line);
    }
    if (changed.states) {
      root.classList.remove(...states);
      states = changed.states;
      root.classList.add(...states);
    }
    news = { ...news, ...changed, art: artAddress };
    if (!news.values || !news.options) return;
    lyra.now = Object.freeze(news);
    show();
    for (const listener of listeners) {
      try {
        listener(lyra.now);
      } catch (error) {
        reportError(error);
      }
    }
  }

  addEventListener('message', ({ source, data }) => {
    if (source !== parent || !data?.lyra) return;
    if (data.lyra.ping) tell({ pong: true });
    else take(data.lyra);
  });

  addEventListener('error', ({ message, lineno }) => {
    tell({ problem: lineno ? `Line ${lineno}: ${message}` : message });
  });
  addEventListener('unhandledrejection', ({ reason }) => {
    tell({ problem: String(reason?.message ?? reason) });
  });

  addEventListener('contextmenu', (event) => {
    event.preventDefault();
    tell({ act: 'menu' });
  });
  addEventListener('click', (event) => {
    if (event.defaultPrevented) return;
    const button = event.target instanceof Element && event.target.closest('[data-click]');
    if (button) tell({ act: button.dataset.click });
    else if (!event.target.closest?.('button, a, input, select')) tell({ click: true });
  });

  addEventListener('DOMContentLoaded', () => {
    findTexts();
    if (lyra.now) show();
    tell({ ready: true });
  });
})();
