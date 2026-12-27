'use strict';

// Exercise the actual activation module without requiring a running editor.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const root = path.resolve(__dirname, '../vscode');
const manifest = JSON.parse(fs.readFileSync(path.join(root, 'package.json')));
const starts = [];
const commands = new Map();
const states = [];
let stopped = 0;
let failNext = false;
let settings;
const vscode = {
  window: { createOutputChannel: () => ({ dispose() {}, appendLine() {} }), showErrorMessage: async () => undefined },
  workspace: { isTrusted: true, textDocuments: [], workspaceFolders: [], onDidGrantWorkspaceTrust: () => ({ dispose() {} }), onDidChangeConfiguration: listener => { settings = listener; return { dispose() {} }; }, getConfiguration: namespace => {
    assert.equal(namespace, 'canoa');
    return { get: (key, fallback) => {
      assert.equal(key, 'server.path');
      assert.equal(fallback, '');
      return '/compiler with spaces/canoa';
    } };
  } },
  commands: { registerCommand: (name, handler) => {
    commands.set(name, handler);
    return { dispose() {} };
  } },
};
class LanguageClient {
  constructor(id, name, server, options) {
    assert.equal(id, 'canoa');
    assert.equal(name, 'Canoa');
    assert.deepEqual(JSON.parse(JSON.stringify(server)), {
      command: '/compiler with spaces/canoa', args: ['lsp'],
    });
    assert.deepEqual(JSON.parse(JSON.stringify(options.documentSelector)), [
      { scheme: 'file', language: 'canoa' }, { scheme: 'untitled', language: 'canoa' },
      { scheme: 'file', pattern: '**/canoa.json' },
    ]);
  }
  onDidChangeState(listener) { this.changed = listener; }
  async start() { starts.push(this); if (failNext) { failNext = false; throw new Error("test start failure"); } }
  async stop() { stopped++; }
}
const context = { module: { exports: {} }, require: name => {
  if (name === 'vscode') return vscode;
  if (name === './binary.cjs') return { findCanoa: (_folder, configured) => configured, manifestFolder: () => undefined };
  if (name === './features.cjs') return { register: () => ({ showState: state => states.push(state), refreshTests: async () => {} }) };
  assert.equal(name, 'vscode-languageclient/node');
  return { LanguageClient, State: { Stopped: 1, Running: 2 } };
} };
vm.runInNewContext(fs.readFileSync(path.join(root, manifest.main), 'utf8'), context);
(async () => {
  assert.ok(manifest.activationEvents.includes('onLanguage:canoa'));
  assert.ok(manifest.dependencies['vscode-languageclient']);
  const subscriptions = [];
  await context.module.exports.activate({ subscriptions });
  assert.equal(starts.length, 1);
  // A new path of the compiler starts the server again; another setting does not.
  for (const changed of ['canoa.target', 'canoa.server.path']) settings({ affectsConfiguration: key => key === changed });
  await new Promise(resolve => setTimeout(resolve, 10));
  assert.deepEqual([starts.length, stopped], [2, 1]);
  starts.shift();
  stopped = 0;
  starts[0].changed({ newState: 1 });
  assert.equal(states.at(-1), 'stopped', 'The status item must show a server that ended');
  starts[0].changed({ newState: 2 });
  assert.equal(states.at(-1), 'running');
  assert.equal(subscriptions.length, 4);
  await Promise.all([commands.get('canoa.restartServer')(), commands.get('canoa.restartServer')()]);
  assert.equal(starts.length, 3);
  assert.equal(stopped, 2);
  await context.module.exports.deactivate();
  await context.module.exports.deactivate();
  assert.equal(stopped, 3);
  vscode.workspace.isTrusted = false;
  await context.module.exports.activate({ subscriptions: [] });
  assert.equal(starts.length, 3, 'Restricted Mode must not start a server');
  await context.module.exports.deactivate();
  vscode.workspace.isTrusted = true;
  failNext = true;
  await context.module.exports.activate({ subscriptions: [] });
  assert.equal(stopped, 4, 'Failed starts must clean up their client');
  assert.equal(states.at(-1), 'stopped', 'The status item must show a failed start');
  await commands.get('canoa.restartServer')();
  assert.equal(starts.length, 5, 'A failed start must allow retry');
  await context.module.exports.deactivate();
  assert.equal(stopped, 5);
  console.log('Canoa extension lifecycle checks passed');
})().catch(error => { console.error(error); process.exitCode = 1; });
