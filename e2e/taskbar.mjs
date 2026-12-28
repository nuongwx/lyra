import { spawn, spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { join, resolve } from 'node:path';

import { counter, equal, folder, start, until, wait } from './app.mjs';

const [exe = 'target/debug/lyra.exe', pictures] = process.argv.slice(2);
const PROFILE = 'e2etaskbar';
const TRAY = 300;
const NOTICED_MS = 2_500;

const ask = (order) =>
  new Promise((done, fail) => {
    const socket = connect(9_339, '127.0.0.1', () => socket.write(`${order}\n`));
    let text = '';
    socket.on('data', (data) => (text += data));
    socket.on('end', () => done(JSON.parse(text)));
    socket.on('error', fail);
  });
const standIn = spawn(
  'pwsh',
  [
    '-NoProfile',
    '-File',
    'e2e/start-hidden.ps1',
    resolve('target/debug/examples/fake_taskbar.exe'),
    '110',
  ],
  { windowsHide: true, stdio: ['ignore', 'pipe', 'inherit'] },
);
let standInId = '';
standIn.stdout.on('data', (data) => (standInId += data));

const { test, fail, finish } = counter();
const settingsFile = join(folder(PROFILE), 'settings.json');
const settings = {
  players: { preferred: ['demo'], onlyPreferred: true },
  widget: { width: 380, minWidth: 120, margin: 8, position: 'tray' },
};
const set = (widget) => {
  Object.assign(settings.widget, widget);
  writeFileSync(settingsFile, JSON.stringify(settings));
};
const the = (what, check, ms = 8_000) =>
  until(
    what,
    async () => {
      const seen = await ask('look');
      const [widget, second] = seen.widgets;
      if (!widget || second || !check(widget, seen)) throw new Error(JSON.stringify(seen));
      return widget;
    },
    ms,
  );
const width = (wanted) => (widget) => widget.visible && widget.width === wanted;
let app;

try {
  const { width: bar, y } = await until('the stand-in taskbar', () => ask('look'), 15_000);
  const buttonsEnd = bar / 2;
  const trayFor = (room) => bar - buttonsEnd - room - 16;
  app = await start(exe, {
    profile: PROFILE,
    port: 9_336,
    files: {},
    settings,
    env: { LYRA_DEMO: '1' },
  });

  console.log('Taskbar');
  await test('sits beside the tray and can get clicks', async () => {
    const widget = await the('the widget', width(380), 25_000);
    const { x, height, layered } = widget;
    equal([x, widget.y, height, layered], [bar - TRAY - 8 - 380, y, 48, true], 'the window');
  });
  await test('draws the layout', async () => {
    const page = await app.page('view=widget');
    await page.until('the song', `document.body.innerText.includes('Never Gonna Give You Up')`);
    if (pictures) await page.picture(join(pictures, 'taskbar.png'));
    equal(page.problems, [], 'errors');
    page.close();
  });
  await test('follows the settings', async () => {
    set({ width: 250, position: 'apps' });
    await the('its new place', (widget) => width(250)(widget) && widget.x === buttonsEnd + 8);
    set({ position: 'center', margin: 20 });
    const middle = Math.trunc((bar - TRAY - buttonsEnd - 40 - 250) / 2) + buttonsEnd + 20;
    await the('the middle', (widget) => Math.abs(widget.x - middle) <= 1);
    set({ width: 380, position: 'tray', margin: 8 });
    await the('380 pixels', width(380));
  });
  await test('shrinks when the tray grows, hides, and comes back', async () => {
    await ask(`tray ${trayFor(200)}`);
    await the('200 pixels', width(200), NOTICED_MS);
    await ask(`tray ${trayFor(100)}`);
    await the('no widget', ({ visible }) => !visible, NOTICED_MS);
    await ask(`tray ${TRAY}`);
    await the('380 pixels', width(380), NOTICED_MS);
  });
  await test('makes room for a new app at once', async () => {
    const room = bar - TRAY - buttonsEnd - 16;
    await ask(`app ${room - 150}`);
    await the('150 pixels', width(150), NOTICED_MS);
  });
  await test('comes back after Explorer restarts', async () => {
    await ask('restart');
    await the('a new widget', (widget) => width(380)(widget) && widget.layered, 15_000);
  });
  await test('waits until the taskbar has settled after a change', async () => {
    await ask(`settle ${bar - TRAY - buttonsEnd - 16 - 150}`);
    await the('149 pixels', width(149), 1_500 + NOTICED_MS);
    await ask('restart');
    await the('a new widget', width(380), 15_000);
  });
  await test('stays above what Explorer adds later', async () => {
    await ask('cover');
    await the('the widget on top', ({ visible, first }) => visible && first, NOTICED_MS);
  });
  await test('moves to another display at the top, and back when it is unplugged', async () => {
    await ask('plug');
    set({ display: 2 });
    const { x, y } = await the('the other display', (widget) => {
      return widget.on === 'other' && width(380)(widget);
    });
    equal([x, y], [bar - 8 - 380, 0], 'the place');
    await ask('unplug');
    await the('the main display', (widget) => widget.on === 'main' && width(380)(widget));
  });
  await test('goes and comes with the setting', async () => {
    set({ enabled: false });
    await the('no widget', ({ visible }) => !visible);
    set({ enabled: true });
    await the('the widget', width(380));
  });
  await test('stops glowing once the menu is closed', async () => {
    const page = await app.page('view=widget');
    const glows = `$('.strip').matches(':hover')`;
    await page.point({ x: 40, y: 20 });
    await page.until('the glow', glows);
    await page.run(`document.body.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true }))`);
    equal(app.menu('(close)'), ['closed'], 'the menu');
    await page.until('no glow', `!${glows}`);
    page.close();
  });
  await test('quits', async () => {
    const page = await app.page('view=widget');
    await page.run(`document.body.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true }))`);
    app.menu('Quit lyra');
    await wait(500);
    equal((await ask('look')).widgets, [], 'widgets left');
  });
} catch (error) {
  fail(error);
} finally {
  app?.stop();
  const id = Number.parseInt(standInId, 10);
  if (id) spawnSync('taskkill', ['/PID', String(id), '/F'], { windowsHide: true });
  standIn.kill();
}
finish();
