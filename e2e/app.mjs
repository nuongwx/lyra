import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

const { identifier } = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'));

export const folder = (profile) => join(process.env.APPDATA, `${identifier}.${profile}`);

export const wait = (ms) => new Promise((done) => setTimeout(done, ms));

export async function until(what, check, ms = 8_000) {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) {
    try {
      const found = await check();
      if (found) return found;
      last = undefined;
    } catch (error) {
      last = error;
    }
    await wait(60);
  }
  throw new Error(`Waited in vain for: ${what}${last ? ` (${last.message})` : ''}`);
}

export async function start(exe, { profile, port, files, settings, env }) {
  const all = { ...files, 'settings.json': JSON.stringify(settings, null, 2) };
  for (const [name, text] of Object.entries(all)) {
    const path = join(folder(profile), name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
  }
  const child = spawn(
    'pwsh',
    ['-NoProfile', '-File', 'e2e/start-hidden.ps1', resolve(exe), '240'],
    {
      env: {
        ...process.env,
        ...env,
        LYRA_PROFILE: profile,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1`,
      },
      stdio: ['ignore', 'pipe', 'inherit'],
      windowsHide: true,
    },
  );
  let output = '';
  child.stdout.on('data', (data) => (output += data));
  await until('lyra to start', () => /^\d+/.test(output), 20_000);
  const pid = Number.parseInt(output, 10);
  const stop = () => {
    spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], { windowsHide: true });
    child.kill();
  };
  const menu = (pick = '') => {
    const args = ['-NoProfile', '-File', 'e2e/menu.ps1', '-Id', String(pid), '-Pick', pick];
    const { stdout, stderr } = spawnSync('pwsh', args, { windowsHide: true, encoding: 'utf8' });
    return (stdout + stderr).trim().split(/\r?\n/);
  };
  const answer = (press) => {
    const args = ['-NoProfile', '-File', 'e2e/dialog.ps1', '-Id', String(pid), '-Press', press];
    const { stdout, stderr } = spawnSync('pwsh', args, { windowsHide: true, encoding: 'utf8' });
    return (stdout + stderr).trim();
  };
  return { pid, menu, answer, stop, page: (part, type) => page(port, part, type) };
}

export function startPlayer() {
  const child = spawn('target/debug/examples/test_player.exe', {
    stdio: ['ignore', 'pipe', 'inherit'],
    windowsHide: true,
  });
  const heard = [];
  child.stdout.on('data', (data) => heard.push(...String(data).trim().split(/\r?\n/)));
  return { heard, stop: () => child.kill() };
}

async function page(port, part, wanted = 'page') {
  const target = await until(
    `the window ${part}`,
    async () => {
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      return targets.find(({ type, url }) => type === wanted && url.includes(part));
    },
    20_000,
  );
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, fail) => {
    socket.onopen = done;
    socket.onerror = fail;
  });
  let last = 0;
  const waiting = new Map();
  const problems = [];
  socket.onmessage = ({ data }) => {
    const { id, result, error, method, params } = JSON.parse(data);
    if (id) {
      const { done, fail } = waiting.get(id);
      waiting.delete(id);
      if (error) fail(new Error(error.message));
      else done(result);
    } else if (method === 'Runtime.exceptionThrown') {
      const { exception, text } = params.exceptionDetails;
      problems.push(exception?.description ?? text);
    } else if (method === 'Log.entryAdded' && params.entry.level === 'error') {
      problems.push(params.entry.text);
    } else if (method === 'Runtime.consoleAPICalled' && params.type === 'error') {
      problems.push(params.args.map(({ value, description }) => value ?? description).join(' '));
    }
  };
  const send = (method, params = {}) =>
    new Promise((done, fail) => {
      waiting.set(++last, { done, fail });
      socket.send(JSON.stringify({ id: last, method, params }));
    });
  for (const domain of ['Runtime', 'Log', 'Page']) await send(`${domain}.enable`);

  const run = async (code) => {
    const body = /^\s*(const|let|return|if|for)\b/.test(code) ? code : `return (${code})`;
    const { result, exceptionDetails } = await send('Runtime.evaluate', {
      expression: `(async () => {
        const $$ = (selector) => [...document.querySelectorAll(selector)];
        const words = (e) => e.textContent.replace(/[\\ue000-\\uf8ff]/g, '').trim();
        const $ = (selector, text) =>
          $$(selector).find((e) => text === undefined || e.ariaLabel === text || words(e) === text);
        const control = (name) => $$('.control').find((c) => words(c.querySelector('label')) === name);
        ${body}
      })()`,
      awaitPromise: true,
      returnByValue: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? 'failed');
    return result.value;
  };
  await until(`${part} to load`, () =>
    run('document.readyState === "complete" && location.href !== "about:blank"'),
  );
  const mouse = (type, { x, y }, more = {}) =>
    send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...more });
  const point = (to) => mouse('mouseMoved', to, { button: 'none' });
  const at = (find, partX = 0.5, partY = 0.5) =>
    until(`the element ${find}`, () =>
      run(`const e = ${find};
        if (!e) return null;
        e.scrollIntoViewIfNeeded();
        const r = e.getBoundingClientRect();
        return r.width ? { x: r.left + r.width * ${partX}, y: r.top + r.height * ${partY} } : null`),
    );
  return {
    problems,
    run,
    at,
    point,
    until: (what, code) => until(what, () => run(code)),
    async click(find, partX, partY) {
      const to = await at(find, partX, partY);
      await point(to);
      await mouse('mousePressed', to, { buttons: 1 });
      await mouse('mouseReleased', to);
    },
    async drag(from, to, during) {
      await point(from);
      await mouse('mousePressed', from, { buttons: 1 });
      for (let i = 1; i <= 6; i++) {
        const step = {
          x: from.x + ((to.x - from.x) * i) / 6,
          y: from.y + ((to.y - from.y) * i) / 6,
        };
        await mouse('mouseMoved', step, { buttons: 1 });
      }
      await during?.();
      await mouse('mouseReleased', to);
    },
    type: (text) => send('Input.insertText', { text }),
    async key(key, { ctrl = false } = {}) {
      const codes = { Delete: 46, Escape: 27, Enter: 13, Tab: 9 };
      const windowsVirtualKeyCode = codes[key] ?? key.toUpperCase().charCodeAt(0);
      const text = key === 'Enter' ? { text: '\r' } : {};
      const event = { key, windowsVirtualKeyCode, modifiers: ctrl ? 2 : 0 };
      const type = key === 'Enter' ? 'keyDown' : 'rawKeyDown';
      await send('Input.dispatchKeyEvent', { type, ...event, ...text });
      await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
    },
    set: (find, value, event = 'input') =>
      run(`const e = ${find};
        e.value = ${JSON.stringify(value)};
        e.dispatchEvent(new Event('${event}', { bubbles: true }))`),
    async open(url) {
      await send('Page.navigate', { url });
      await wait(400);
    },
    size: (width, height) =>
      send('Emulation.setDeviceMetricsOverride', {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: false,
      }),
    async picture(file) {
      const { data } = await send('Page.captureScreenshot', { format: 'png' });
      writeFileSync(file, Buffer.from(data, 'base64'));
    },
    close: () => socket.close(),
  };
}

export function counter() {
  let passed = 0;
  let failed = 0;
  return {
    async test(name, steps) {
      try {
        await steps();
        passed += 1;
        console.log(`  ok    ${name}`);
      } catch (error) {
        failed += 1;
        console.log(`  FAIL  ${name}\n        ${error.message}`);
      }
    },
    fail(error) {
      failed += 1;
      console.log(error);
    },
    finish() {
      console.log(`\n${passed} passed, ${failed} failed`);
      process.exit(failed > 0 ? 1 : 0);
    },
  };
}

export function equal(actual, expected, what = 'value') {
  const [a, b] = [actual, expected].map((value) => JSON.stringify(value));
  if (a !== b) throw new Error(`${what} is ${a}, not ${b}`);
}
