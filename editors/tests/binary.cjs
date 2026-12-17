'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { findCanoa, manifestFolder } = require('../vscode/binary.cjs');
const root = fs.mkdtempSync(path.join(os.tmpdir(), 'canoa-discovery-'));
try {
  const binary = path.join(root, process.platform === 'win32' ? 'canoa.exe' : 'canoa');
  fs.writeFileSync(binary, 'binary');
  const env = { ...process.env, CANOA_BINARY: binary, PATH: '' };
  assert.equal(findCanoa(root, '', env), binary);
  assert.throws(() => findCanoa(root, '', { CANOA_BINARY: root + '/missing' }), /does not exist/);
  assert.equal(findCanoa(root, binary, { PATH: '' }), binary);
  assert.throws(() => findCanoa(root, '', { PATH: '' }), /Run `npm install`/);
  const real = path.join(root, 'node_modules/.pnpm/canoa/node_modules/canoa');
  fs.mkdirSync(real, { recursive: true });
  fs.writeFileSync(path.join(real, 'package.json'), '{}');
  fs.symlinkSync(real, path.join(root, 'node_modules/canoa'), 'junction');
  assert.throws(() => findCanoa(root, '', { PATH: '' }), /has no package @canoa/);
  const native = path.join(path.dirname(real), `@canoa/cli-${process.platform}-${process.arch}`, path.basename(binary));
  fs.mkdirSync(path.dirname(native), { recursive: true });
  fs.writeFileSync(native, 'native');
  assert.equal(findCanoa(path.join(root, 'src'), '', { PATH: '' }), native);
  if (process.platform === 'linux') {
    fs.rmSync(native);
    const musl = path.join(path.dirname(native) + '-musl', path.basename(binary));
    fs.mkdirSync(path.dirname(musl), { recursive: true });
    fs.writeFileSync(musl, 'musl');
    assert.equal(findCanoa(root, '', { PATH: '' }), musl);
  }
  fs.writeFileSync(path.join(root, 'canoa.json'), '{}');
  assert.equal(manifestFolder(path.join(root, 'src/nested/main.cn'), undefined), root);
  assert.equal(manifestFolder(undefined, root), root);
  if (process.platform !== 'win32') {
    const wrapperFolder = path.join(root, 'wrapper');
    fs.mkdirSync(wrapperFolder);
    const wrapper = path.join(wrapperFolder, 'canoa');
    fs.writeFileSync(wrapper, `#!/bin/sh\n[ "$1" = --exe-path ] || exit 9\nprintf '%s\\n' '${binary}'\n`, { mode: 0o755 });
    assert.equal(findCanoa(undefined, '', { PATH: wrapperFolder }), binary);
    const directoryCandidate = path.join(root, 'directory-candidate');
    fs.mkdirSync(path.join(directoryCandidate, 'canoa'), { recursive: true });
    assert.equal(findCanoa(undefined, '', { PATH: directoryCandidate + path.delimiter + wrapperFolder }), binary);
  }
  console.log('Canoa compiler discovery: overrides, pnpm layout, missing packages, musl and PATH wrappers passed');
} finally { fs.rmSync(root, { recursive: true, force: true }); }
