import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { counter, equal, folder, start, until, wait } from './app.mjs';

const [exe = 'target/debug/lyra.exe', pictures] = process.argv.slice(2);
if (pictures) mkdirSync(pictures, { recursive: true });

const PROFILE = folder('e2eblocks');
const layoutFile = join(PROFILE, 'layouts/e2e.jsonc');
const blockFile = (name) => join(PROFILE, 'blocks', `${name}.html`);
const read = () => readFileSync(layoutFile, 'utf8');
const layout = (...blocks) => `{\n  "row": [\n    ${blocks.join(',\n    ')}\n  ]\n}\n`;
const RECORD = layout(
  '{ "custom": "waves", "behind": true }',
  '{ "custom": "record", "options": { "seconds": 2 } }',
  '{ "text": "{title}", "class": "big" }',
);
const mine = `mine ${Date.now()}`;

const { test, fail, finish } = counter();
const app = await start(exe, {
  profile: 'e2eblocks',
  port: 9_334,
  files: {
    'layouts/e2e.jsonc': RECORD,
    'blocks/count.html': `<img src="dot.png"><script>
      window.arts = window.themes = window.news = 0;
      addEventListener('message', ({ data: { lyra } }) => {
        if ('art' in lyra) arts += 1;
        if (lyra.theme) themes += 1;
        if (lyra.values) news += 1;
      });
    </script>`,
    'blocks/dot.png': readFileSync('src-tauri/icons/128x128.png'),
    'blocks/wrong.html': '<p>hi</p>\n<script>\n  nope();\n</script>',
  },
  settings: { widget: { enabled: false, layout: 'e2e' }, pollIntervalMs: 200 },
  env: { LYRA_DEMO: '1' },
});

try {
  const widget = await app.page('localhost');
  const home = (await widget.run('location.origin')) + '/index.html';
  await widget.size(420, 48);
  await widget.open(`${home}?view=widget`);
  const use = (text) => writeFileSync(layoutFile, text);
  const ready = (name) =>
    widget.until(`the block ${name}`, `$('iframe[title="${name}"][data-ready]')`);

  const said = (text) =>
    `($('.message')?.innerText ?? $('.badge')?.ariaLabel ?? '').includes(${JSON.stringify(text)})`;

  console.log('Own blocks');
  await test('a record that spins, over waves', async () => {
    await ready('record');
    await ready('waves');
    const record = await app.page('/record.html', 'iframe');
    await record.until(
      'the options',
      `getComputedStyle(document.documentElement).getPropertyValue('--seconds') === '2'`,
    );
    await record.until(
      'spinning',
      `getComputedStyle($('.record')).animationPlayState === 'running'`,
    );
    await record.until('the theme', `/#|rgb/.test(getComputedStyle(document.body).color)`);
    record.close();
    const [behind, all] = await widget.run(
      `['.behind', '.widget'].map((s) => $(s).getBoundingClientRect()).map((r) => [r.width, r.height])`,
    );
    equal(behind, all, 'size of the waves');
    if (pictures) {
      await wait(500);
      await widget.picture(join(pictures, 'record.png'));
    }
  });
  await test('has the song, the options and clicks', async () => {
    use(layout('{ "custom": "starter", "options": { "size": 20 } }'));
    await ready('starter');
    const starter = await app.page('/starter.html', 'iframe');
    await starter.until(
      'words',
      `$('span').textContent.length > 2 && !$('span').textContent.includes('{')`,
    );
    equal(await starter.run('getComputedStyle(document.body).fontSize'), '20px', 'size');
    if (pictures) await widget.picture(join(pictures, 'starter.png'));
    const { x, y } = await widget.at(`$('iframe')`, 0, 0.5);
    await widget.drag({ x: x + 5, y }, { x: x + 5, y });
    await starter.until('the pause', `document.documentElement.classList.contains('paused')`);
    await widget.drag({ x: x + 5, y }, { x: x + 5, y });
    await starter.until('playing', `document.documentElement.classList.contains('playing')`);
    starter.close();
  });
  await test('hears only of what changes, and can show pictures beside it', async () => {
    use(layout('{ "custom": "count" }'));
    await ready('count');
    const count = await app.page('/count.html', 'iframe');
    await count.until('its picture', `$('img').naturalWidth === 128`);
    await count.run('window.arts = window.themes = window.news = 0');
    await wait(3_000);
    const [arts, themes, news] = await count.run('[arts, themes, news]');
    equal([arts, themes], [0, 0], 'covers and themes sent again');
    if (news > 8) throw new Error(`${news} messages in 3 seconds`);
    count.close();
  });
  await test('names the line of a mistake in a script', async () => {
    use(layout('{ "custom": "wrong" }'));
    await widget.until('the mistake', said('Line 3: Uncaught ReferenceError'));
    writeFileSync(blockFile('wrong'), '<p>fixed</p>');
    await widget.until('no mistake', `!$('.badge, .message')`);
    writeFileSync(blockFile('wrong'), '<p>hi</p>\n<script>\n  nope();\n</script>');
  });
  await test('says what is wrong with a name or an option', async () => {
    use(layout('{ "custom": "recrd" }'));
    await widget.until('the name', said('There is no such block'));
    use(layout('{ "custom": "record", "options": { "sped": 3 } }'));
    await widget.until('the option', said('has no “sped”'));
    use(RECORD);
    await widget.until('no mistake', `!$('.badge, .message')`);
  });

  console.log('Own CSS');
  await test('changes the widget, also over its options', async () => {
    use(
      RECORD.replace(
        '"row"',
        '"css": ".big { color: #ff0000; padding-left: 9px }\\n@keyframes a { to { opacity: 0 } }",\n  "row"',
      ).replace('"class"', '"color": "muted", "class"'),
    );
    await widget.until('red', `getComputedStyle($('.big')).color === 'rgb(255, 0, 0)'`);
    equal(await widget.run(`getComputedStyle($('.big')).paddingLeft`), '9px', 'padding');
  });
  await test('explains mistakes and keeps what worked', async () => {
    use(RECORD.replace('"row"', '"css": ".big { colr: red }",\n  "row"'));
    await widget.until('the mistake', said('“colr: red” is not known'));
    const red = `$('.big') && getComputedStyle($('.big')).color === 'rgb(255, 0, 0)'`;
    await until('the widget again, still red', () => widget.run(red), 12_000);
    use(RECORD);
    await widget.until('no mistake', `!$('.badge, .message')`);
  });

  console.log('In Customize');
  use(RECORD.replace('{ "text"', '{ "buttons": ["customize"] }, { "text"'));
  await widget.click(`$('button', 'Customize')`);
  const editor = await app.page('view=customize');
  await editor.size(1100, 820);
  use(RECORD);
  await editor.until('the blocks', `$$('nav button').some((b) => words(b) === 'record')`);
  const saved = (what, check) => until(`the file to have ${what}`, () => check(read()));
  const press = (name) => editor.click(`$('button', '${name}')`);
  const go = (name) => editor.click(`$$('nav button').find((b) => words(b) === '${name}')`);

  await test('has controls for the options of a block', async () => {
    await go('record');
    await editor.until('the options', `control('Seconds')`);
    await editor.set(`control('Seconds').querySelector('[type=range]')`, 7);
    await saved('the speed', (text) => text.includes('"options": { "seconds": 7 }'));
    await editor.click(`control('Seconds').querySelector('.reset')`);
    await saved('no options but what the layout had', (text) => !text.includes('"seconds": 7'));
    await editor.set(`control('Vinyl').querySelector('select')`, 'accent', 'change');
    await saved('the colour', (text) => text.includes('"vinyl": "accent"'));
    if (pictures) await editor.picture(join(pictures, 'customize-block.png'));
  });
  await test('swaps a block for another', async () => {
    await editor.set(`control('Block').querySelector('select')`, 'starter', 'change');
    await saved('the starter', (text) => text.includes('{ "custom": "starter" }'));
    await editor.until('its options', `control('Shape')`);
    await editor.set(`control('Shape').querySelector('select')`, 'square', 'change');
    await saved('the shape', (text) => text.includes('"shape": "square"'));
  });
  await test('makes a new block from this one', async () => {
    await press('New block…');
    await editor.until('the field', `document.activeElement.matches('form input')`);
    await editor.type(mine);
    await editor.key('Enter');
    await saved('the new block', (text) => text.includes(`"custom": "${mine}"`));
    equal(
      readFileSync(blockFile(mine), 'utf8'),
      readFileSync('blocks/starter.html', 'utf8'),
      'file',
    );
    await ready(mine);
    writeFileSync(blockFile(mine), '<i>changed by hand</i>');
    await widget.until('the options to be refused', said('has no “shape”'));
    await editor.until('no options', `!control('Shape')`);
    const own = await app.page(encodeURIComponent(mine), 'iframe');
    await own.until('the new text', `document.body.textContent.includes('changed by hand')`);
    own.close();
  });
  await test('adds an own block by dragging, and undoes it', async () => {
    const before = read();
    const chip = await editor.at(`$('.bar button', 'Own block')`);
    await editor.drag(chip, await editor.at(`$('.stage .text')`, 0.9));
    await saved(
      'another block',
      (text) => text.split('"custom"').length === before.split('"custom"').length + 1,
    );
    await press('Undo');
    await saved('what was there', (text) => text === before);
  });
  await test('changes the CSS while typing, only in the widget', async () => {
    use(RECORD);
    await editor.until('the record', `$$('nav button').some((b) => words(b) === 'record')`);
    await go('Whole layout');
    const area = `control('Own CSS').querySelector('textarea')`;
    const color = await editor.run(`getComputedStyle($('h1')).color`);
    await editor.run(`${area}.focus()`);
    await editor.type('* { color: #00ff00 }');
    await saved('the CSS', (text) => text.includes('"css": "* { color: #00ff00 }"'));
    await widget.until('green', `getComputedStyle($('.big')).color === 'rgb(0, 255, 0)'`);
    await editor.until('green', `getComputedStyle($('.stage .big')).color === 'rgb(0, 255, 0)'`);
    equal(await editor.run(`getComputedStyle($('h1')).color`), color, 'colour of the window');
    await editor.type('\n.big { font-weight: 900 }');
    await saved('two lines', (text) =>
      /"css": \[\s*"\* \{ color: #00ff00 \}",\s*"\.big/.test(text),
    );
    equal(await editor.run(`${area}.value.split('\\n').length`), 2, 'lines in the field');
    if (pictures) await editor.picture(join(pictures, 'customize-css.png'));
    await editor.run(`const e = ${area}; e.select()`);
    await editor.key('Delete');
    await saved('no CSS', (text) => !text.includes('"css"'));
  });

  await test('has no errors in any window', () => {
    const all = new Set([...widget.problems, ...editor.problems].map((p) => p.slice(0, 200)));
    equal([...all].slice(0, 5), [], 'list of errors');
  });
} catch (error) {
  fail(error);
} finally {
  app.stop();
}
finish();
