import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { counter, equal, folder, start, until, wait } from './app.mjs';

const [exe = 'target/debug/lyra.exe'] = process.argv.slice(2);

const layout = (...blocks) => `{ "row": [${blocks.join(', ')}] }`;
const CLICKS = '<script type="application/json" id="lyra">{ "clicks": true }</script>';
const CURIOUS = `${CLICKS}
<b id="result"></b><b>{title}</b>
<script>
  const worked = [];
  const attempt = async (name, what) => {
    try {
      const result = await Promise.race([what(), new Promise((_, no) => setTimeout(no, 1500))]);
      if (result) worked.push(name);
    } catch {}
  };
  const get = (address) => () => fetch(address, { mode: 'no-cors' }).then(() => true);
  const picture = (src) => () => new Promise((yes, no) => {
    Object.assign(new Image(), { onload: () => yes(true), onerror: no, src });
  });
  Promise.all([
    attempt('the page around it', () => parent.document.body),
    attempt('Tauri', () => window.__TAURI_INTERNALS__?.invoke('now')),
    attempt('Tauri by address', get('http://ipc.localhost/now')),
    attempt('the network', get('http://127.0.0.1:9335/json/version')),
    attempt('a picture from the network', picture('http://tauri.localhost/favicon.ico')),
    attempt('storage', () => localStorage),
    attempt('cookies', () => { document.cookie = 'a=b'; return document.cookie; }),
    attempt('a window', () => window.open('about:blank')),
    attempt('the widget’s address', () => { top.location = 'about:blank'; return false; }),
  ]).then(() => {
    lyra.act('playPause');
    document.querySelector('#result').textContent = 'worked: ' + worked.join(', ');
  });
</script>
`;

const { test, fail, finish } = counter();
const app = await start(exe, {
  profile: 'e2elocked',
  port: 9_335,
  files: {
    'layouts/e2e.jsonc': layout('{ "text": "first {title}" }'),
    'blocks/curious.html': CURIOUS,
    'blocks/stuck.html': '<script>addEventListener("load", () => { for (;;); });</script>',
  },
  settings: { widget: { enabled: false, layout: 'e2e' }, pollIntervalMs: 200 },
  env: { LYRA_DEMO: '1' },
});

try {
  const widget = await app.page('localhost');
  await widget.size(420, 48);
  await widget.open(`${await widget.run('location.origin')}/index.html?view=widget`);
  await widget.until('the widget', `document.body.innerText.includes('first ')`);
  const use = (text) => writeFileSync(join(folder('e2elocked'), 'layouts/e2e.jsonc'), text);
  const shown = (name) => `!!$('iframe[title="${name}"][data-ready]')`;
  const ready = (name) => widget.until(`the block ${name}`, shown(name));

  console.log('Locked in');
  await test('cannot reach anything else, or click by itself', async () => {
    use(layout('{ "custom": "curious" }', '{ "buttons": ["repeat"] }'));
    await widget.click(`$('button', 'Repeat')`);
    await ready('curious');
    const curious = await app.page('/curious.html', 'iframe');
    await curious.until('its attempts', `$('#result').textContent !== ''`);
    equal(await curious.run(`$('#result').textContent`), 'worked: ', 'what it could do');
    await wait(400);
    const playing = `document.documentElement.classList.contains('playing')`;
    equal(await curious.run(playing), true, 'still playing');
    curious.close();
  });
  await test('leaves the widget alone when it hangs', async () => {
    use(layout('{ "custom": "stuck", "width": 40 }', '{ "text": "still {title}" }'));
    await widget.until('the text', `document.body.innerText.includes('still ')`);
    await wait(1_000);
    const before = Date.now();
    await widget.run('1 + 1');
    if (Date.now() - before > 300) throw new Error(`The widget took ${Date.now() - before} ms`);
    use(layout('{ "custom": "record" }'));
    await until('blocks to work again', () => widget.run(shown('record')), 25_000);
  });

  console.log('Menu');
  const settingsFile = join(folder('e2elocked'), 'settings.json');
  const settings = () => JSON.parse(readFileSync(settingsFile, 'utf8'));
  const pick = async (item) => {
    await widget.click(`$('button', 'Menu')`);
    return app.menu(item);
  };
  use(layout('{ "buttons": ["menu"] }'));
  await test('changes the style', async () => {
    const items = await pick('Lyrics style > karaoke');
    for (const item of ['Customize…', 'Layout > e2e (on)', 'Lyrics style > simple (on)']) {
      if (!items.includes(item)) throw new Error(`No “${item}” in:\n${items.join('\n')}`);
    }
    await until('the style', () => settings().widget.lyricsStyle === 'karaoke');
  });
  await test('opens Customize', async () => {
    await pick('Customize…');
    (await app.page('view=customize')).close();
  });
  await test('changes the layout', async () => {
    await pick('Layout > record');
    await until('the layout', () => settings().widget.layout === 'record');
    await ready('waves');
  });
  await test('quits', async () => {
    const now = settings();
    now.widget.layout = 'e2e';
    writeFileSync(settingsFile, JSON.stringify(now));
    await pick('Quit lyra');
    await until('the end', () => {
      try {
        return !process.kill(app.pid, 0);
      } catch {
        return true;
      }
    });
  });
} catch (error) {
  fail(error);
} finally {
  app.stop();
}
finish();
