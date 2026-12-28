import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { counter, equal, folder, start, startPlayer, until, wait } from './app.mjs';

const [exe = 'target/debug/lyra.exe', pictures] = process.argv.slice(2);
if (pictures) mkdirSync(pictures, { recursive: true });

const PROFILE = folder('e2e');
const LAYOUT = `{
  // my own
  "gap": 8,
  "row": [
    { "art": 34, "radius": 4 }, // the cover
    { "column": [{ "lyrics": true, "after": 0 }, { "text": "{title}", "size": 12, "color": "muted" }] },
    { "buttons": ["previous", "playPause", "next", "shuffle", "repeat", "customize", { "icon": "folder", "click": { "open": "D:/not there" } }], "size": 14, "gap": 0 },
    { "progress": 4, "click": "seek", "width": 60 }
  ]
}
`;
const LYRICS = `[00:01.00]<00:01.00>I <00:01.40>was <00:01.80>counting <00:02.60>every <00:03.20>corner
[00:05.00]
[00:07.00]And the river kept its own time under all the bridges we had ever thought to name
[00:12.00]窓を閉めて
[00:20.00]Let the morning find us home
`;
const layoutFile = (name) => join(PROFILE, 'layouts', `${name}.jsonc`);
const read = (name) => readFileSync(layoutFile(name), 'utf8');
const original = (name) => readFileSync(`layouts/${name}.jsonc`, 'utf8');
const settings = () => JSON.parse(readFileSync(join(PROFILE, 'settings.json'), 'utf8'));
const mine = `mine ${Date.now()}`;

const { test, fail, finish } = counter();
const player = startPlayer();
const app = await start(exe, {
  profile: 'e2e',
  port: 9_333,
  files: {
    'allowed.json': '[]',
    'layouts/e2e.jsonc': LAYOUT,
    'layouts/song-and-line.jsonc': original('song-and-line'),
    'styles/karaoke.jsonc': readFileSync('styles/karaoke.jsonc', 'utf8'),
    'lyrics/The Placeholder Band - Every Corner.lrc': LYRICS,
  },
  settings: {
    players: { preferred: ['test_player'], onlyPreferred: true },
    pollIntervalMs: 200,
    widget: { enabled: false, layout: 'e2e', lyricsStyle: 'karaoke' },
  },
});

try {
  const widget = await app.page('localhost');
  const home = (await widget.run('location.origin')) + '/index.html';
  const heard = (what) => until(`the player to hear “${what}”`, () => player.heard.includes(what));

  console.log('Lyrics window');
  await test('shows the song and its lyrics', () =>
    widget.until('the lyrics', `document.body.innerText.includes('Let the morning find us home')`));
  if (pictures) await widget.picture(join(pictures, 'lyrics.png'));

  console.log('Widget');
  await widget.size(420, 48);
  await widget.open(`${home}?view=widget`);
  await test('shows the line being sung, and the cover', async () => {
    await widget.until('a line', `$$('.lyric').length > 0`);
    await widget.until('the cover', `$('.art img')?.naturalWidth > 0`);
    equal(await widget.run(`$$('[title]').length`), 0, 'number of tooltips');
  });
  await test('pauses and plays', async () => {
    await widget.click(`$('button', 'Pause')`);
    await heard('pause');
    await widget.click(`$('button', 'Play')`);
    await heard('play');
    await widget.until('the pause button', `$('button', 'Pause')`);
  });
  await test('seeks to where the bar is clicked', async () => {
    await widget.click(`$('.progress')`, 0.5);
    const seek = await until('seeking', () => player.heard.find((line) => line.startsWith('seek')));
    const at = Number(/[\d.]+/.exec(seek)[0]);
    if (Math.abs(at - 20) > 1.5) throw new Error(`Went to ${at} s, not about 20 s`);
  });
  await test('turns on shuffle, and repeat in three steps', async () => {
    await widget.click(`$('button', 'Shuffle')`);
    await heard('shuffle true');
    await widget.until('shuffle to light up', `$('button', 'Shuffle').ariaPressed === 'true'`);
    for (const mode of ['all', 'one', 'off']) {
      await widget.click(`$('button', 'Repeat')`);
      await heard(`repeat ${mode}`);
      const lit = mode !== 'off';
      await widget.until(`repeat ${mode}`, `$('button', 'Repeat').ariaPressed === '${lit}'`);
      await wait(250);
    }
  });
  await test('goes to the next song and back', async () => {
    await widget.click(`$('button', 'Next song')`);
    await heard('next');
    await widget.until('the next title', `document.body.innerText.includes('Một bài hát')`);
    await widget.click(`$('button', 'Next song')`);
    await widget.until('the song without a cover', `document.body.innerText.includes('夜の窓')`);
    await widget.until('a symbol for the cover', `!$('.art img') && $('.art .icon')`);
    await widget.click(`$('button', 'Previous song')`);
    await widget.until('the title before', `document.body.innerText.includes('Một bài hát')`);
    await widget.click(`$('button', 'Previous song')`);
    await widget.until('the first song', `document.body.innerText.includes('Every Corner')`);
  });
  const allowed = () => JSON.parse(readFileSync(join(PROFILE, 'allowed.json'), 'utf8'));
  await test('asks before it opens something, and a no is a no', async () => {
    await widget.click(`$('button', 'Open D:/not there')`);
    await wait(300);
    await widget.click(`$('button', 'Open D:/not there')`);
    await widget.until('a message', `$('.message')?.innerText.includes('already asking')`);
    const question = app.answer('Don’t open');
    if (!question.includes('D:/not there')) throw new Error(question);
    await widget.open(`${home}?view=widget`);
    await widget.until('the widget', `$('.strip:not(.message)')`);
    await wait(500);
    equal(await widget.run(`!!$('.strip.message')`), false, 'a message');
    equal(allowed(), [], 'what is allowed');
  });
  await test('says when it can’t open something', async () => {
    await widget.click(`$('button', 'Open D:/not there')`);
    app.answer('Open');
    await widget.until('a message', `$('.message')?.innerText.includes('Can’t find D:/not there')`);
    await widget.open(`${home}?view=widget`);
    await widget.until('the widget', `$('.strip:not(.message)')`);
  });
  await test('asks only once', async () => {
    equal(allowed(), ['D:/not there'], 'what is allowed');
    await widget.click(`$('button', 'Open D:/not there')`);
    await widget.until('a message', `$('.message')?.innerText.includes('Can’t find D:/not there')`);
    await widget.open(`${home}?view=widget`);
    await widget.until('the widget', `$('.strip:not(.message)')`);
  });
  await test('takes changes made in another program, and explains mistakes', async () => {
    writeFileSync(layoutFile('e2e'), LAYOUT.replace('"art": 34', '"art": 20'));
    await widget.until('a smaller cover', `$('.art').style.width === '20px'`);
    writeFileSync(layoutFile('e2e'), LAYOUT.replace('"art": 34', '"art": 900'));
    await widget.until('the mistake', `document.body.innerText.includes('Line 5')`);
    writeFileSync(layoutFile('e2e'), LAYOUT);
    await widget.until('the cover', `$('.art')?.style.width === '34px'`);
  });

  console.log('Customize');
  await widget.click(`$('button', 'Customize')`);
  const editor = await app.page('view=customize');
  await editor.size(1100, 820);
  await editor.until('the blocks', `$$('nav button').length > 6`);
  const block = (selector, x, y) => editor.at(`$('.stage ${selector}')`, x, y);
  const chip = (name) => editor.at(`$('.bar button', '${name}')`);
  const saved = (what, check, name = 'e2e') =>
    until(`the file to have ${what}`, () => check(read(name)));
  const press = (name) => editor.click(`$('button', '${name}')`);

  await test('drags a block, and the widget follows', async () => {
    await editor.drag(await block('.art'), await block('.progress', 0.9), () =>
      editor.until('the line where it goes', `$('.stage .line')`),
    );
    await saved('the cover last', (text) =>
      /"progress"[^\n]*\n\s*\{ "art".*\/\/ the cover/.test(text),
    );
    await widget.until('the cover last', `$('.row').lastElementChild.classList.contains('art')`);
  });
  await test('undoes and redoes with the keyboard', async () => {
    await editor.key('z', { ctrl: true });
    await saved('the old order', (text) => text === LAYOUT);
    await editor.key('y', { ctrl: true });
    await saved('the new order', (text) => text !== LAYOUT);
    await press('Undo');
    await saved('the old order', (text) => text === LAYOUT);
  });
  await test('stacks a new block under another', async () => {
    await editor.drag(await chip('Text'), await block('.buttons', 0.5, 0.95));
    await saved('a column', (text) =>
      /"column": \[\s*\{ "buttons".*\s*\{ "text": "\{title\}" \}/.test(text),
    );
    await press('Undo');
    await saved('no column', (text) => text === LAYOUT);
  });
  await test('stops a drag with Escape', async () => {
    await editor.drag(await block('.art'), await block('.buttons'), () => editor.key('Escape'));
    await wait(300);
    equal(read('e2e'), LAYOUT, 'file');
  });
  await test('adds, copies, wraps and removes a block', async () => {
    await editor.click(`$('.stage')`, 0.5, 0.97);
    await editor.click(`$$('nav button').find((b) => words(b) === 'Cover')`);
    await press('Space');
    await saved('a space', (text) => /"art".*\s*\{ "spacer": 12 \}/.test(text));
    await press('Copy');
    await saved('two', (text) => text.match(/"spacer"/g)?.length === 2);
    await press('Put in a column');
    await saved('a column', (text) => /"column": \[\{ "spacer": 12 \}\]/.test(text));
    await press('Remove');
    await saved('one', (text) => text.match(/"spacer"/g)?.length === 1);
    for (let i = 0; i < 4; i++) await editor.key('z', { ctrl: true });
    await saved('nothing new', (text) => text === LAYOUT);
  });
  await test('removes with the Delete key', async () => {
    const { x, y } = await block('.art');
    await editor.drag({ x, y }, { x, y });
    await editor.until('the cover to be chosen', `$('h1').textContent.trim() === 'Cover'`);
    await editor.key('Delete');
    await saved('no cover', (text) => !text.includes('"art"'));
    await widget.until('no cover', `!$('.art')`);
    await press('Undo');
    await widget.until('the cover', `$('.art')`);
  });
  await test('moves a slider in one step', async () => {
    await editor.click(`$$('nav button').find((b) => words(b) === 'Cover')`);
    const from = await editor.at(`control('Size').querySelector('[type=range]')`, 0.65);
    await editor.drag(from, { x: from.x - 60, y: from.y });
    await saved('a smaller cover', (text) => Number(/"art": (\d+)/.exec(text)[1]) < 34);
    await editor.click(`control('Size').querySelector('.number')`);
    await editor.key('z', { ctrl: true });
    await wait(1_000);
    if (read('e2e') !== LAYOUT) await press('Undo');
    await saved('the old size', (text) => text === LAYOUT);
  });
  await test('types text, refuses mistakes and inserts words', async () => {
    await editor.click(`$$('nav button').find((b) => words(b) === '{title}')`);
    const field = `control('Text').querySelector('input')`;
    await editor.run(`const e = ${field}; e.focus(); e.select()`);
    await editor.type('{titel}');
    await editor.until('the mistake', `control('Text').innerText.includes('not known')`);
    equal(read('e2e'), LAYOUT, 'file');
    await editor.run(`const e = ${field}; e.focus(); e.select()`);
    await editor.type('by ');
    await editor.click(`$('.words button', '{artist}')`);
    await saved('the new text', (text) => text.includes('"text": "by {artist}"'));
    await widget.until(
      'the new text',
      `/by (The Placeholder|Ban nhạc|見本)/.test(document.body.innerText)`,
    );
  });
  await test('sets when it shows, a click, a colour and own buttons', async () => {
    await editor.click(`$('summary')`);
    await editor.click(`$('.words button', 'playing')`);
    await editor.click(`$('.words button', 'width > 240')`);
    await editor.set(`control('A click does').querySelector('select')`, 'openPlayer', 'change');
    await editor.set(`control('Colour').querySelector('select')`, 'own', 'change');
    await editor.set(`control('Colour').querySelector('[type=color]')`, '#ff8800');
    await saved('all of it', (text) =>
      ['"when": "playing and width > 240"', '"click": "openPlayer"', '"color": "#ff8800"'].every(
        (part) => text.includes(part),
      ),
    );
    await editor.click(`$$('nav button').find((b) => words(b) === 'Buttons')`);
    await editor.set(`control('Buttons').querySelector('.input > select')`, 'own', 'change');
    await editor.set(
      `control('Buttons').querySelector('li:last-child input')`,
      'https://a.example',
    );
    await saved('the button', (text) => text.includes('{ "open": "https://a.example" }'));
    await widget.until('the button', `$('button', 'Open https://a.example')`);
  });
  await test('makes a new layout and leaves the old one alone', async () => {
    const before = read('e2e');
    await press('New layout…');
    await editor.until('the field', `document.activeElement.matches('form input')`);
    await editor.type(mine);
    await editor.key('Enter');
    await until('the new layout to be in use', () => settings().widget.layout === mine);
    await editor.until('its name in the list', `$('header select').value === '${mine}'`);
    await editor.drag(await chip('Progress bar'), await editor.at(`$('.stage')`, 0.5, 0.98));
    await saved('the bar below everything', (text) => /"column": \[\s*\{/.test(text), mine);
    equal(read('e2e'), before, 'the old file');
    await press('New layout…');
    await editor.until('the field', `document.activeElement.matches('form input')`);
    await editor.type(mine.toUpperCase());
    await editor.key('Enter');
    await editor.until('a message', `$('.problem')?.innerText.includes('already')`);
    await press('New layout…');
  });
  await test('goes back to a file as it came', async () => {
    await editor.set(`$('header select')`, 'song-and-line', 'change');
    await until('the layout to change', () => settings().widget.layout === 'song-and-line');
    await editor.until(
      'its blocks',
      `$$('nav button').some((b) => words(b) === '{title} · {artist}')`,
    );
    await editor.click(`$$('nav button').find((b) => words(b) === 'Buttons')`);
    await press('Remove');
    await saved('no buttons', (text) => !text.includes('"buttons"'), 'song-and-line');
    await press('Back to the original');
    await saved('all', (text) => text === original('song-and-line'), 'song-and-line');
  });
  await test('changes the size and place of the widget', async () => {
    await press('Position and size');
    await editor.set(`control('Width').querySelector('[type=range]')`, 300);
    await editor.set(`control('Position').querySelector('select')`, 'center', 'change');
    await until('the settings', () => {
      const { width, position, layout } = settings().widget;
      return width === 300 && position === 'center' && layout === 'song-and-line';
    });
  });
  await test('changes a lyrics style', async () => {
    await press('Lyrics style');
    await editor.set(`control('Singing').querySelector('select')`, 'cover', 'change');
    const style = () => readFileSync(join(PROFILE, 'styles/karaoke.jsonc'), 'utf8');
    await until('the style', () => /"singing": "cover"/.test(style()));
    await editor.click(`control('Singing').querySelector('.reset')`);
    await until('the old style', () => /"singing": "accent"/.test(style()));
  });
  await test('shows every situation', async () => {
    const names = await editor.run(`$$('.board figcaption').map(words)`);
    equal(names.length, 10, 'number of situations');
    for (let i = 0; i < names.length; i++) {
      await editor.run(`$$('.board figure > button')[${i}].click()`);
      await editor.until(names[i], `$$('.board figure')[${i}].classList.contains('chosen')`);
    }
    await editor.point(await editor.at(`$('.board figure > button')`));
    await editor.until('the highlight', `$('.board figure > button').matches(':hover')`);
    const behind = await editor.run(
      `getComputedStyle($('.board figure > button')).backgroundColor`,
    );
    equal(behind, 'rgba(0, 0, 0, 0)', 'the colour over a preview under the mouse');
    await editor.set(`$('.bar select')`, '', 'change');
    await editor.until('the song that is playing', `$('.stage').innerText.trim() !== ''`);
  });
  if (pictures) await editor.picture(join(pictures, 'customize.png'));

  console.log('Lyrics styles, with the song playing');
  await widget.size(300, 48);
  const styles = await editor.run(
    `$$('header select')[1].innerText.split('\\n').map((s) => s.trim())`,
  );
  for (const style of styles) {
    await test(style, async () => {
      await editor.set(`$$('header select')[1]`, style, 'change');
      await until('the style in the settings', () => settings().widget.lyricsStyle === style);
      while (!(await widget.run(`document.body.innerText.includes('The Placeholder Band')`))) {
        await widget.click(`$('button', 'Next song')`);
        await wait(400);
      }
      await widget.until('lyrics', `$$('.lyric').length > 0`);
      await wait(700);
      if (pictures) await widget.picture(join(pictures, `style-${style}.png`));
    });
  }

  console.log('In general');
  await test('says when the player is closed', async () => {
    player.stop();
    await widget.until('that nothing is playing', `document.body.innerText.includes('Nothing is')`);
  });
  await test('has no errors in any window', () => {
    const all = new Set([...widget.problems, ...editor.problems].map((p) => p.slice(0, 200)));
    equal([...all].slice(0, 5), [], 'list of errors');
  });
} catch (error) {
  fail(error);
} finally {
  app.stop();
  player.stop();
}
finish();
