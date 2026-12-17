'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const missing = 'Run `npm install`, or put canoa on PATH, or set CANOA_BINARY.';
const isFile = candidate => {
  try { return fs.statSync(candidate).isFile(); } catch (_) { return false; }
};

function findCanoa(start, configured = '', env = process.env) {
  const override = env.CANOA_BINARY || configured;
  if (override) {
    if (!fs.existsSync(override)) {
      const setting = env.CANOA_BINARY ? 'CANOA_BINARY' : 'canoa.server.path';
      throw new Error(`${setting} names \`${override}\`, which does not exist.`);
    }
    return override;
  }
  const executable = process.platform === 'win32' ? 'canoa.exe' : 'canoa';
  for (let folder = start; folder; folder = path.dirname(folder)) {
    const candidate = path.join(folder, 'node_modules/canoa');
    if (fs.existsSync(candidate)) {
      const real = fs.realpathSync(candidate);
      const name = `@canoa/cli-${process.platform}-${process.arch}`;
      for (const suffix of process.platform === 'linux' ? ['', '-musl'] : ['']) {
        const binary = path.join(path.dirname(real), name + suffix, executable);
        if (isFile(binary)) return binary;
      }
      throw new Error(`\`${real}\` has no package ${name}. Run \`npm install\`.`);
    }
    if (path.dirname(folder) === folder) break;
  }
  for (const folder of (env.PATH || '').split(path.delimiter)) {
    if (!folder) continue;
    for (const name of process.platform === 'win32' ? ['canoa.exe', 'canoa.cmd'] : ['canoa']) {
      const candidate = path.join(folder, name);
      if (!isFile(candidate)) continue;
      try {
        const resolved = execFileSync(name.endsWith('.cmd') ? `"${candidate}"` : candidate, ['--exe-path'], {
          encoding: 'utf8', timeout: 10000, windowsHide: true,
          shell: name.endsWith('.cmd'), env,
        }).split(/\r?\n/)[0].trim();
        if (resolved && isFile(resolved)) return resolved;
      } catch (_) { /* The first PATH candidate is authoritative. */ }
      throw new Error(missing);
    }
  }
  throw new Error(missing);
}

function manifestFolder(document, fallback) {
  for (let folder = document && path.dirname(document); folder; folder = path.dirname(folder)) {
    if (fs.existsSync(path.join(folder, 'canoa.json'))) return folder;
    if (path.dirname(folder) === folder) break;
  }
  return fallback;
}
module.exports = { findCanoa, manifestFolder };
