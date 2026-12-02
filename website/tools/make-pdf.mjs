// Prints the help page to public/help.pdf with headless Edge.
// Usage: npm run build, then npm run pdf, then npm run build again (so dist/ has the new PDF).
// It serves dist/ with `astro preview` for a moment, because the built pages use root links.
import { spawn, execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { tmpdir } from 'node:os';

const edge = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const port = 4329;
if (!existsSync('dist/help/index.html')) throw new Error('Build first: dist/help/index.html is missing');

const server = spawn('npx', ['astro', 'preview', '--port', String(port)], { shell: true, stdio: 'ignore' });
try {
  const url = `http://localhost:${port}/help/`;
  for (let i = 0; ; i++) {
    try { if ((await fetch(url)).ok) break; } catch {}
    if (i > 60) throw new Error('astro preview did not start');
    await new Promise((r) => setTimeout(r, 500));
  }
  execFileSync(edge, [
    '--headless=new', '--disable-gpu', '--no-pdf-header-footer',
    `--user-data-dir=${resolve(tmpdir(), 'rc-edge-profile')}`,
    `--print-to-pdf=${resolve('public/help.pdf')}`,
    url,
  ], { stdio: 'inherit' });
  console.log('Wrote public/help.pdf');
} finally {
  if (process.platform === 'win32') execFileSync('taskkill', ['/pid', String(server.pid), '/T', '/F'], { stdio: 'ignore' });
  else server.kill();
}
