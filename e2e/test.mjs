import { spawn } from 'node:child_process';

const files = ['widget', 'own-blocks', 'locked-in', 'taskbar'];
const results = await Promise.all(
  files.map(
    (file) =>
      new Promise((done) => {
        let output = '';
        const args = [`e2e/${file}.mjs`, ...process.argv.slice(2)];
        const child = spawn(process.execPath, args, { stdio: ['ignore', 'pipe', 'pipe'] });
        for (const stream of [child.stdout, child.stderr]) {
          stream.on('data', (data) => (output += data));
        }
        child.on('close', (code) => {
          console.log(`${output}\n`);
          done(code);
        });
      }),
  ),
);
process.exit(results.every((code) => code === 0) ? 0 : 1);
