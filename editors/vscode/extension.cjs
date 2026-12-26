'use strict';

const vscode = require('vscode');
const { LanguageClient, State } = require('vscode-languageclient/node');
const { findCanoa, manifestFolder } = require('./binary.cjs');
const { register } = require('./features.cjs');

let client;
let features;
let pending = Promise.resolve();
let disposed = false;

function enqueue(action) {
  pending = pending.then(action, action);
  return pending;
}

async function stop() {
  const previous = client;
  client = undefined;
  features?.showState('stopped');
  if (previous) await previous.stop();
}

const findBinary = folder =>
  findCanoa(folder, vscode.workspace.getConfiguration('canoa').get('server.path', ''));

async function start(output) {
  if (disposed || client || !vscode.workspace.isTrusted) return;
  const document = vscode.workspace.textDocuments.find(document =>
    document.languageId === 'canoa' && document.uri.scheme === 'file');
  const folder = manifestFolder(document?.uri.fsPath, vscode.workspace.workspaceFolders?.[0]?.uri.fsPath);
  let next;
  features?.showState('starting');
  try {
    const command = findBinary(folder);
    next = new LanguageClient('canoa', 'Canoa', { command, args: ['lsp'] }, {
      documentSelector: [
        { scheme: 'file', language: 'canoa' }, { scheme: 'untitled', language: 'canoa' },
        { scheme: 'file', pattern: '**/canoa.json' },
      ],
      outputChannel: output,
      diagnosticPullOptions: { onChange: true, onSave: true },
    });
    await next.start();
    client = next;
    features?.showState('running', next.initializeResult?.serverInfo?.version);
    void features?.refreshTests();
    // The client starts a server that fails again, and gives up after some times.
    next.onDidChangeState(({ newState }) => {
      if (client !== next) return;
      if (newState === State.Stopped) features?.showState('stopped', 'The language server ended.');
      if (newState === State.Running) {
        features?.showState('running', next.initializeResult?.serverInfo?.version);
        void features?.refreshTests();
      }
    });
  } catch (error) {
    if (next) await next.stop().catch(() => {});
    features?.showState('stopped', error.message);
    output.appendLine(String(error));
    void vscode.window.showErrorMessage(`Canoa: ${error.message}`, 'Retry', 'Open Settings').then(choice => {
      if (choice === 'Retry') void enqueue(() => start(output));
      if (choice === 'Open Settings') {
        void vscode.commands.executeCommand('workbench.action.openSettings', 'canoa.server.path');
      }
    });
  }
}

async function activate(context) {
  disposed = false;
  const output = vscode.window.createOutputChannel('Canoa');
  const restart = () => enqueue(async () => {
    await stop();
    await start(output);
  });
  context.subscriptions.push(output,
    vscode.commands.registerCommand('canoa.restartServer', restart),
    vscode.workspace.onDidChangeConfiguration(event => {
      if (event.affectsConfiguration('canoa.server.path')) void restart();
    }),
    vscode.workspace.onDidGrantWorkspaceTrust(() => enqueue(() => start(output))),
  );
  features = register(context, { find: findBinary, getClient: () => client, output });
  await enqueue(() => start(output));
  return { tests: features.tests };
}

function deactivate() {
  disposed = true;
  features = undefined;
  return enqueue(stop);
}

module.exports = { activate, deactivate };
