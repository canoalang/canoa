'use strict';
// The folder of a project, its first target, and what `canoa test --message-format json` says. No editor here.
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');

/** The value of a JSON text with comments (PRJ1); `undefined` when it is broken. */
function parseConfig(text) {
  const blank = (text, what) => text.replace(new RegExp(`"(?:[^"\\\\]|\\\\.)*"|${what}`, 'g'),
    part => part.startsWith('"') ? part : ' ');
  const plain = blank(text.replace(/^\uFEFF/, ''), String.raw`\/\/[^\r\n]*|\/\*[\s\S]*?\*\/`);
  try { return JSON.parse(blank(plain, String.raw`,(?=\s*[}\]])`)); } catch (_) { return undefined; }
}

function readConfig(folder) {
  try { return parseConfig(fs.readFileSync(path.join(folder, 'canoa.json'), 'utf8')); } catch (_) { return undefined; }
}

/** The target that a run uses: the setting, else the first target of `canoa.json`. */
function targetOf(folder, configured) {
  return configured || Object.keys(readConfig(folder)?.targets ?? {})[0];
}

/** The module name that the test runner gives a file. */
function moduleOf(folder, file) {
  const source = path.join(folder, readConfig(folder)?.src ?? 'src');
  return path.relative(source, file).split(path.sep).join('/').replace(/\.(cn|canoa)$/, '');
}

/**
 * Runs `canoa test` in `folder`, for all tests or for the `places` (`<file>` or `<file>:<line>`), and gives each JSON line to `onLine`. Resolves to the exit code and the errors.
 */
function runTests({ command, folder, target, places = [], onLine, onCancel }) {
  return new Promise((resolve, reject) => {
    const args = ['test', '--message-format', 'json', ...(target ? ['--target', target] : []), ...(places.length ? ['--', ...places] : [])];
    const child = spawn(command, args, { cwd: folder, windowsHide: true });
    let rest = '';
    let errors = '';
    onCancel?.(() => child.kill());
    child.stdout.setEncoding('utf8');
    child.stderr.setEncoding('utf8');
    const line = text => {
      if (!text.trim()) return;
      let value;
      try { value = JSON.parse(text); } catch (_) { errors += text + '\n'; return; }
      onLine(value);
    };
    child.stdout.on('data', data => {
      const lines = (rest + data).split(/\r?\n/);
      rest = lines.pop();
      lines.forEach(line);
    });
    child.stderr.on('data', data => { errors += data; });
    child.on('error', reject);
    child.on('close', code => { line(rest); resolve({ code, errors }); });
  });
}

module.exports = { parseConfig, targetOf, moduleOf, runTests };
