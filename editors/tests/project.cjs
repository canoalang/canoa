'use strict';
// The parts of the VS Code extension that need no editor: canoa.json and the lines of `canoa test`.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { parseConfig, targetOf, moduleOf, runTests } = require('../vscode/project.cjs');

(async () => {
  assert.deepEqual(parseConfig('\uFEFF{ // a "comment"\n "a": "x // y", /* , } */ "b": [1, /* last */ ], "c": "\\\\", }'),
    { a: 'x // y', b: [1], c: '\\' });
  assert.equal(parseConfig('{'), undefined);
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'canoa project-'));
  try {
    assert.equal(targetOf(folder, ''), undefined);
    fs.writeFileSync(path.join(folder, 'canoa.json'), '{ "src": "lib", "targets": { "rust": {}, "ts": {} } }');
    assert.equal(targetOf(folder, ''), 'rust');
    assert.equal(targetOf(folder, 'ts'), 'ts');
    assert.equal(moduleOf(folder, path.join(folder, 'lib/api/user.cn')), 'api/user');
    assert.equal(moduleOf(folder, path.join(folder, 'lib/main.canoa')), 'main');
    // A fake compiler that cuts a line in two and says something that is not JSON.
    const fake = path.join(folder, 'fake.cjs');
    fs.writeFileSync(fake, `#!${process.execPath}
process.stdout.write('{"type":"test","na');
setTimeout(() => { process.stdout.write('me":"é"}\\nplain\\n' + JSON.stringify(process.argv.slice(2))); process.exitCode = 1; }, 50);`);
    fs.chmodSync(fake, 0o755);
    const lines = [];
    const run = { command: fake, folder, onLine: line => lines.push(line) };
    const result = await runTests({ ...run, target: 'ts', places: ['lib/main.cn:3'] });
    assert.deepEqual(lines, [{ type: 'test', name: 'é' }, ['test', '--message-format', 'json', '--target', 'ts', '--', 'lib/main.cn:3']]);
    assert.deepEqual(result, { code: 1, errors: 'plain\n' });
    await assert.rejects(runTests({ ...run, command: path.join(folder, 'missing') }));
  } finally {
    fs.rmSync(folder, { recursive: true });
  }
  console.log('Canoa project checks passed');
})().catch(error => { console.error(error); process.exitCode = 1; });
