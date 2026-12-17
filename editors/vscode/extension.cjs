'use strict';

const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');
const { findCanoa, manifestFolder } = require('./binary.cjs');

let client;
let pending = Promise.resolve();
let disposed = false;

function enqueue(action) {
  pending = pending.then(action, action);
  return pending;
}

async function stop() {
  const previous = client;
  client = undefined;
  if (previous) await previous.stop();
}

async function start(output) {
  if (disposed || client || !vscode.workspace.isTrusted) return;
  const document = vscode.workspace.textDocuments.find(document =>
    document.languageId === 'canoa' && document.uri.scheme === 'file');
  const folder = manifestFolder(document?.uri.fsPath, vscode.workspace.workspaceFolders?.[0]?.uri.fsPath);
  const configured = vscode.workspace.getConfiguration('canoa').get('server.path', '');
  let next;
  try {
    const command = findCanoa(folder, configured);
    next = new LanguageClient('canoa', 'Canoa', { command, args: ['lsp'] }, {
      documentSelector: [{ scheme: 'file', language: 'canoa' }], outputChannel: output,
    });
    await next.start();
    client = next;
  } catch (error) {
    if (next) await next.stop().catch(() => {});
    output.appendLine(String(error));
    void vscode.window.showErrorMessage(String(error), 'Retry').then(choice => {
      if (choice === 'Retry') void enqueue(() => start(output));
    });
  }
}

async function activate(context) {
  disposed = false;
  const output = vscode.window.createOutputChannel('Canoa');
  context.subscriptions.push(output,
    vscode.commands.registerCommand('canoa.restartServer', () => enqueue(async () => {
      await stop();
      await start(output);
    })),
    vscode.workspace.onDidGrantWorkspaceTrust(() => enqueue(() => start(output))),
  );
  await enqueue(() => start(output));
}

function deactivate() {
  disposed = true;
  return enqueue(stop);
}

module.exports = { activate, deactivate };
