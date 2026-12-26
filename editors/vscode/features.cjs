'use strict';
// What the extension adds to the language server: commands, tasks, a run button and the Test Explorer.
const path = require('node:path');
const fs = require('node:fs');
const vscode = require('vscode');
const { targetOf, moduleOf, runTests } = require('./project.cjs');

const MAIN = /^[ \t]*export\s+(?:async\s+)?fn\s+main\s*\(/m;
/** The place of `main` in a text, with the comments out of the way. */
const findMain = text => MAIN.exec(text.replace(/"(?:[^"\\\n]|\\.)*"|\/\/.*|\/\*[\s\S]*?\*\//g,
  part => part.startsWith('"') ? part : part.replace(/[^\n]/g, ' ')));
const isCanoa = document => document?.languageId === 'canoa' && document.uri.scheme === 'file';

/** The folder of the `canoa.json` that owns a file. */
function owner(file) {
  for (let folder = path.dirname(file); ; folder = path.dirname(folder)) {
    if (fs.existsSync(path.join(folder, 'canoa.json'))) return folder;
    if (path.dirname(folder) === folder) return undefined;
  }
}

/** The project of the active file, else the only one of the workspace, else the one that the person picks. */
async function currentProject() {
  const active = vscode.window.activeTextEditor?.document;
  const own = active?.uri.scheme === 'file' && owner(active.uri.fsPath);
  if (own) return own;
  const found = await projects();
  if (found.length <= 1) return found[0];
  const pick = await vscode.window.showQuickPick(
    found.map(folder => ({ label: vscode.workspace.asRelativePath(folder), folder })), { placeHolder: 'Canoa project' });
  return pick?.folder;
}

async function projects() {
  const files = await vscode.workspace.findFiles('**/canoa.json', '**/{node_modules,.canoa,target,dist}/**', 200);
  return files.map(uri => path.dirname(uri.fsPath)).sort();
}

const setting = (folder, name) =>
  vscode.workspace.getConfiguration('canoa', vscode.Uri.file(folder)).get(name, '');

function task(binary, folder, definition) {
  const { command } = definition;
  const target = setting(folder, 'target');
  const targeted = target && ['run', 'test'].includes(command) && !definition.args?.includes('--target');
  const args = [command, ...(targeted ? ['--target', target] : []), ...(definition.args ?? [])];
  const scope = vscode.workspace.getWorkspaceFolder(vscode.Uri.file(folder)) ?? vscode.TaskScope.Workspace;
  const made = new vscode.Task(definition, scope, command, 'canoa',
    new vscode.ProcessExecution(binary, args, { cwd: folder }));
  if (command === 'build' || command === 'check') made.group = vscode.TaskGroup.Build;
  if (command === 'test') made.group = vscode.TaskGroup.Test;
  if (command === 'watch') made.isBackground = true;
  made.presentationOptions = { clear: true };
  return made;
}

function definitionOf(folder, command) {
  const scope = vscode.workspace.getWorkspaceFolder(vscode.Uri.file(folder));
  const relative = scope && path.relative(scope.uri.fsPath, folder).split(path.sep).join('/');
  return { type: 'canoa', command, ...(relative ? { folder: relative } : {}) };
}

/** Registers the features. `find` gives the compiler for a folder; `getClient` the running language client. */
function register(context, { find, getClient, output }) {
  const add = (...items) => context.subscriptions.push(...items);

  // Commands and tasks.
  const start = async command => {
    if (!vscode.workspace.isTrusted) {
      void vscode.window.showWarningMessage('Trust this workspace to run Canoa.');
      return;
    }
    const folder = await currentProject();
    if (!folder) {
      void vscode.window.showErrorMessage('No canoa.json is above this file or in this workspace.');
      return;
    }
    try {
      await saveAll();
      return await vscode.tasks.executeTask(task(find(folder), folder, definitionOf(folder, command)));
    } catch (error) {
      void vscode.window.showErrorMessage(error.message);
    }
  };
  for (const command of ['run', 'test', 'check', 'build']) {
    add(vscode.commands.registerCommand(`canoa.${command}`, () => start(command)));
  }
  add(vscode.commands.registerCommand('canoa.showOutput', () => output.show()));
  add(vscode.tasks.registerTaskProvider('canoa', {
    async provideTasks() {
      if (!vscode.workspace.isTrusted) return [];
      const made = [];
      for (const folder of await projects()) {
        let binary;
        try { binary = find(folder); } catch (_) { continue; }
        for (const command of ['check', 'build', 'test', 'run', 'watch', 'fmt']) {
          made.push(task(binary, folder, definitionOf(folder, command)));
        }
      }
      return made;
    },
    resolveTask(given) {
      const root = given.scope?.uri?.fsPath ?? vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
      if (!root || !given.definition.command) return undefined;
      const folder = path.join(root, given.definition.folder ?? '');
      try { return task(find(folder), folder, given.definition); } catch (_) { return undefined; }
    },
  }));

  // The run button of `main`, above it and in the title of the editor.
  const mainContext = editor => vscode.commands.executeCommand('setContext', 'canoa.hasMain',
    isCanoa(editor?.document) && Boolean(findMain(editor.document.getText())));
  add(vscode.window.onDidChangeActiveTextEditor(mainContext));
  add(vscode.workspace.onDidChangeTextDocument(event => {
    const editor = vscode.window.activeTextEditor;
    if (event.document === editor?.document) void mainContext(editor);
  }));
  void mainContext(vscode.window.activeTextEditor);
  add(vscode.languages.registerCodeLensProvider({ scheme: 'file', language: 'canoa' }, {
    provideCodeLenses(document) {
      const found = findMain(document.getText());
      if (!found) return [];
      const at = document.positionAt(found.index + found[0].length);
      return [new vscode.CodeLens(document.lineAt(at.line).range, { title: '$(play) Run', command: 'canoa.run' })];
    },
  }));

  // The state of the server, in the status bar of a Canoa file.
  const status = vscode.languages.createLanguageStatusItem('canoa.server', { language: 'canoa' });
  status.name = 'Canoa';
  status.command = { title: 'Show Output', command: 'canoa.showOutput' };
  add(status);
  const showState = (state, detail) => {
    status.text = { starting: 'Canoa: starting', running: `Canoa ${detail ?? ''}`.trim(), stopped: 'Canoa: stopped' }[state];
    status.detail = state === 'running' ? 'language server' : detail;
    status.busy = state === 'starting';
    status.severity = vscode.LanguageStatusSeverity[state === 'stopped' ? 'Error' : 'Information'];
    status.command = state === 'stopped'
      ? { title: 'Restart', command: 'canoa.restartServer' } : { title: 'Show Output', command: 'canoa.showOutput' };
  };
  showState('stopped');

  const tests = registerTests({ add, find, getClient });
  return { showState, refreshTests: tests.refresh, tests };
}

/** Saves every changed file. The function of VS Code leaves out a file that an edit changed and no tab shows. */
const saveAll = () => Promise.all(vscode.workspace.textDocuments
  .filter(document => document.isDirty && !document.isUntitled).map(document => document.save()));

/** The Test Explorer: the tests come from the symbols of the server and the results from `canoa test`. */
function registerTests({ add, find, getClient }) {
  const controller = vscode.tests.createTestController('canoa', 'Canoa');
  add(controller);
  // The project folder and the test name of each item; an item with no entry is a file.
  const known = new WeakMap();

  async function refresh() {
    const client = getClient();
    if (!client) return;
    const symbols = await client.sendRequest('workspace/symbol', { query: 'test "' }).catch(() => undefined);
    if (!symbols) return;
    const files = new Map();
    for (const symbol of symbols) {
      const name = /^test "([\s\S]*)"$/.exec(symbol.name)?.[1];
      if (name === undefined) continue;
      const uri = client.protocol2CodeConverter.asUri(symbol.location.uri);
      const list = files.get(uri.toString()) ?? { uri, tests: [] };
      files.set(uri.toString(), list);
      list.tests.push({ name, range: client.protocol2CodeConverter.asRange(symbol.location.range) });
    }
    const items = [];
    for (const [id, { uri, tests }] of files) {
      const folder = owner(uri.fsPath);
      if (!folder) continue;
      const file = controller.items.get(id) ?? controller.createTestItem(id, vscode.workspace.asRelativePath(uri), uri);
      known.set(file, { folder });
      tests.sort((a, b) => a.range.start.compareTo(b.range.start));
      // Two tests with one name are an error of the program, and the tree takes one item for an id.
      const names = new Map(tests.map(test => [test.name, test]));
      file.children.replace([...names.values()].map(({ name, range }) => {
        const item = file.children.get(name) ?? controller.createTestItem(name, name, uri);
        item.range = range;
        known.set(item, { folder, name, module: moduleOf(folder, uri.fsPath) });
        return item;
      }));
      items.push(file);
    }
    controller.items.replace(items);
  }

  const run = everyTarget => async (request, token) => {
    const run = controller.createTestRun(request);
    const excluded = new Set(request.exclude ?? []);
    const wanted = new Map();
    const collect = item => {
      if (excluded.has(item)) return;
      if (item.children.size) { item.children.forEach(collect); return; }
      const { folder, name } = known.get(item) ?? {};
      if (name === undefined) return;
      wanted.set(folder, [...(wanted.get(folder) ?? []), item]);
      run.enqueued(item);
    };
    if (request.include) request.include.forEach(collect); else controller.items.forEach(collect);
    try {
      await saveAll();
      const some = request.include || excluded.size;
      // The lines of the tests, after the last edit.
      if (some) await refresh();
      for (const [folder, items] of wanted) {
        if (token.isCancellationRequested) break;
        // An edit can have removed a test since the request.
        const live = items.filter(item => item.parent.children.get(item.id) === item && controller.items.get(item.parent.id) === item.parent);
        items.filter(item => !live.includes(item)).forEach(item => run.skipped(item));
        if (live.length) await runFolder(run, folder, live, some ? placesOf(folder, live) : [], everyTarget, token);
      }
    } finally {
      run.end();
    }
  };

  /** The operands of `canoa test`: a file when all its tests are wanted, else the line of each test. */
  function placesOf(folder, items) {
    const files = new Map();
    for (const item of items) files.set(item.parent, [...(files.get(item.parent) ?? []), item]);
    return [...files].flatMap(([file, tests]) => {
      const name = path.relative(folder, file.uri.fsPath);
      return tests.length === file.children.size ? [name] : tests.map(test => `${name}:${test.range.start.line + 1}`);
    });
  }

  async function runFolder(run, folder, items, places, everyTarget, token) {
    const waiting = new Map(items.map(item => [`${known.get(item).module}\n${known.get(item).name}`, item]));
    items.forEach(item => run.started(item));
    const print = (text, item) => run.appendOutput(text.replace(/\r?\n/g, '\r\n'), undefined, item);
    const failures = [];
    const onLine = line => {
      if (line.type === 'failure' || line.type === 'diagnostic' && line.severity === 'error') failures.push(line.rendered ?? line.message);
      if (line.type !== 'test') {
        if (line.rendered) print(line.rendered);
        return;
      }
      const key = `${line.module}\n${line.name}`;
      const item = waiting.get(key);
      if (!item) return;
      waiting.delete(key);
      for (const target of line.targets ?? []) {
        if (target.output) print(`${line.targets.length > 1 ? `[${target.target}]\n` : ''}${target.output}`, item);
      }
      print(line.rendered ?? '', item);
      if (line.result === 'ok') run.passed(item);
      else if (line.result === 'failed') {
        const failed = (line.targets ?? []).filter(target => target.result === 'failed').map(target => target.target);
        const where = line.targets?.length > 1 && failed.length ? ` (${failed.join(', ')})` : '';
        const message = new vscode.TestMessage((line.message ?? 'The test failed.') + where);
        // The file can be another one that the test calls; its path starts at the source folder.
        const { module } = known.get(item);
        if (line.line && line.file?.replace(/\.(cn|canoa)$/, '') === module) {
          message.location = new vscode.Location(item.uri, new vscode.Position(line.line - 1, 0));
        }
        run.failed(item, message);
      } else run.skipped(item);
    };
    try {
      const target = everyTarget ? undefined : targetOf(folder, setting(folder, 'target'));
      const { errors } = await runTests({
        command: find(folder), folder, target, places, onLine,
        onCancel: stop => token.onCancellationRequested(stop),
      });
      if (errors) { print(errors); failures.push(errors.trim()); }
    } catch (error) {
      failures.push(error.message);
    }
    // A test with no result did not run: the project has an error, or the target needs a tool.
    for (const item of waiting.values()) {
      if (token.isCancellationRequested || !failures.length) run.skipped(item);
      else run.errored(item, new vscode.TestMessage(failures.join('\n')));
    }
  }

  controller.refreshHandler = refresh;
  const profile = controller.createRunProfile('Run', vscode.TestRunProfileKind.Run, run(false), true);
  controller.createRunProfile('Run on every target', vscode.TestRunProfileKind.Run, run(true), false);
  let timer;
  const soon = document => {
    if (document && !isCanoa(document)) return;
    clearTimeout(timer);
    timer = setTimeout(() => void refresh(), 500);
  };
  add(vscode.workspace.onDidSaveTextDocument(soon), vscode.workspace.onDidChangeTextDocument(event => soon(event.document)),
    vscode.workspace.onDidDeleteFiles(() => soon()), vscode.workspace.onDidRenameFiles(() => soon()),
    { dispose: () => clearTimeout(timer) });
  return { refresh, controller, profile };
}

module.exports = { register };
