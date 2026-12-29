'use strict';

// Run with VS Code's --extensionTestsPath and an isolated example workspace.
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const vscode = require('vscode');

exports.run = async () => {
  const binary = process.env.CANOA_TEST_BINARY;
  assert.ok(binary, 'Set CANOA_TEST_BINARY to the compiler executable');
  // The extension starts before this file runs, so a setting comes too late.
  assert.equal(process.env.CANOA_BINARY, binary);
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert.ok(folder, 'Open an isolated Canoa workspace containing src/main.cn');
  const uri = vscode.Uri.file(path.join(folder.uri.fsPath, 'src/main.cn'));
  const document = await vscode.workspace.openTextDocument(uri);
  await vscode.window.showTextDocument(document);
  const extension = vscode.extensions.getExtension('canoalang.canoa');
  assert.ok(extension);
  await extension.activate();

  async function complete(needle) {
    const at = document.getText().indexOf(needle) + needle.length;
    assert.ok(at >= needle.length);
    const result = await vscode.commands.executeCommand(
      'vscode.executeCompletionItemProvider', uri, document.positionAt(at),
    );
    // VS Code gives the label as an object when the item also shows its type beside the name.
    return result.items.map(item => ({ label: item.label.label ?? item.label, detail: item.detail }));
  }
  let items = await complete('user.');
  assert.ok(items.some(item => item.label === 'name' && item.detail === 'User.name: string'),
    JSON.stringify(items));
  assert.ok(items.some(item => item.label === 'age' && item.detail === 'User.age: int'),
    JSON.stringify(items));

  items = await complete('print(greet');
  assert.ok(items.some(item => item.label === 'greet' && item.detail.includes('user: User') && item.detail.includes('suffix: string')),
    JSON.stringify(items));
  items = await complete('print(identity');
  assert.ok(items.some(item => item.label === 'identity' && item.detail.includes('<T>') && item.detail.includes('value: T') && item.detail.includes(': T')),
    JSON.stringify(items));
  items = await complete('copied.');
  assert.ok(items.some(item => item.label === 'name' && item.detail === 'User.name: string'),
    JSON.stringify(items));
  assert.ok(items.some(item => item.label === 'age' && item.detail === 'User.age: int'),
    JSON.stringify(items));
  items = await complete('boxed.');
  assert.ok(items.some(item => item.label === 'value' && item.detail === 'Box.value: User'),
    JSON.stringify(items));
  items = await complete('boxed.value.');
  assert.ok(items.some(item => item.label === 'name' && item.detail === 'User.name: string'),
    JSON.stringify(items));
  assert.ok(items.some(item => item.label === 'age' && item.detail === 'User.age: int'),
    JSON.stringify(items));
  items = await complete('event.');
  assert.ok(items.some(item => item.label === 'value' && item.detail === 'Event.Value.value: User'),
    JSON.stringify(items));
  items = await complete('event.value.');
  assert.ok(items.some(item => item.label === 'name' && item.detail === 'User.name: string'),
    JSON.stringify(items));
  assert.ok(items.some(item => item.label === 'age' && item.detail === 'User.age: int'),
    JSON.stringify(items));
  items = await complete('result.');
  assert.ok(items.some(item => item.label === 'value' && item.detail === 'Result.Ok.value: User'),
    JSON.stringify(items));
  items = await complete('result.value.');
  assert.ok(items.some(item => item.label === 'name' && item.detail === 'User.name: string'),
    JSON.stringify(items));
  assert.ok(items.some(item => item.label === 'age' && item.detail === 'User.age: int'),
    JSON.stringify(items));
  items = await complete('unwrapped.');
  assert.ok(items.some(item => item.label === 'name' && item.detail === 'User.name: string'),
    JSON.stringify(items));
  assert.ok(items.some(item => item.label === 'age' && item.detail === 'User.age: int'),
    JSON.stringify(items));
  const call = document.getText().indexOf('greet(user,') + 'greet('.length;
  const signature = await vscode.commands.executeCommand(
    'vscode.executeSignatureHelpProvider', uri, document.positionAt(call),
  );
  assert.ok(signature?.signatures.some(item => item.label.includes('User') && item.label.includes('string')),
    JSON.stringify(signature));

  const hoverAt = document.getText().indexOf('greeting("Ada")') + 'greet'.length;
  assert.ok(hoverAt >= 'greet'.length);
  const hovers = await vscode.commands.executeCommand(
    'vscode.executeHoverProvider', uri, document.positionAt(hoverAt),
  );
  const markdown = (hovers ?? []).flatMap(hover => hover.contents)
    .map(content => typeof content === 'string' ? content : content.value).join('\n');
  for (const target of ['ts', 'rust', 'swift', 'kotlin']) {
    assert.ok(markdown.includes(`**${target}**`) && markdown.includes('```' + target), markdown);
  }
  for (const head of [
    'export function greeting(name: string): string [free]',
    'pub fn greeting(name: &str) -> String [free]',
    'nonisolated public func greeting(_ name: String) -> String [free]',
    'fun greeting(name: String): String [free]',
  ]) assert.ok(markdown.includes(head), markdown);
  assert.ok(markdown.includes('Greets native callers.'), markdown);

  // The answers that read the meaning of names, through the client of the extension with no setting.
  const nameAt = document.positionAt(document.getText().indexOf('user.name') + 'user.n'.length);
  const references = await vscode.commands.executeCommand('vscode.executeReferenceProvider', uri, nameAt);
  assert.ok(new Set(references.map(place => path.basename(place.uri.fsPath))).size === 2, JSON.stringify(references));
  const renamed = await vscode.commands.executeCommand('vscode.executeDocumentRenameProvider', uri, nameAt, 'title');
  assert.equal(renamed.size, 2, JSON.stringify(renamed));
  assert.equal(renamed.entries().flatMap(([, edits]) => edits).length, references.length);
  await assert.rejects(async () => vscode.commands.executeCommand('vscode.executeDocumentRenameProvider', uri, nameAt, 'age'));
  const whole = new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length));
  const hints = await vscode.commands.executeCommand('vscode.executeInlayHintProvider', uri, whole);
  const labels = hints.map(hint => typeof hint.label === 'string' ? hint.label : hint.label.map(part => part.value).join(''));
  assert.ok(labels.includes(': Box<User>') && labels.includes('suffix:'), JSON.stringify(labels));
  const legend = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokensLegend', uri);
  assert.ok(legend.tokenTypes.includes('enumMember'), JSON.stringify(legend));
  const tokens = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', uri);
  assert.ok(tokens.data.length > 0 && tokens.data.length % 5 === 0);

  const displayEdit = new vscode.WorkspaceEdit();
  const displaySource = "fn describe<T extends Display>(value: T): string { return string(value) } fn inspect(optional: string?) { const rendered = describe(optional); print(rendered.count()); const letter = '😀'; print(letter) }";
  displayEdit.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)), displaySource);
  assert.ok(await vscode.workspace.applyEdit(displayEdit));
  items = await complete('rendered.');
  assert.ok(items.some(item => item.label === 'count' && item.detail === 'impl string\nfn count(self): int'), JSON.stringify(items));
  items = await complete('print(letter');
  assert.ok(items.some(item => item.label === 'letter' && item.detail === 'const letter: char'), JSON.stringify(items));
  const displayCall = document.getText().indexOf('describe(optional)') + 'describe('.length;
  const displaySignature = await vscode.commands.executeCommand(
    'vscode.executeSignatureHelpProvider', uri, document.positionAt(displayCall),
  );
  // The label is the head of the declaration (editors-and-lsp 3.6, step 3).
  assert.ok(displaySignature?.signatures.some(item => item.label === 'fn describe<T extends Display>(value: T): string'),
    JSON.stringify(displaySignature));

  const errorEdit = new vscode.WorkspaceEdit();
  const errorSource = 'fn inspect(failure: Error) { print(failure.message) } fn make(): Error { return Error("failed") }';
  errorEdit.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)), errorSource);
  assert.ok(await vscode.workspace.applyEdit(errorEdit));
  items = await complete('failure.');
  for (const name of ['name', 'message']) assert.ok(items.some(item => item.label === name && item.detail === 'impl Error\nfn ' + name + '(self): string'), JSON.stringify(items));

  const errorCall = document.getText().indexOf('Error("failed")') + 'Error('.length;
  const errorSignature = await vscode.commands.executeCommand('vscode.executeSignatureHelpProvider', uri, document.positionAt(errorCall));
  assert.ok(errorSignature?.signatures.length && errorSignature.signatures.every(item => item.parameters?.length === 1), JSON.stringify(errorSignature));

  const voidEdit = new vscode.WorkspaceEdit();
  const voidSource = 'fn inspect(done: Result<void, string>) { if (done is .Ok) { _ = done.value } else { print(done.error) } } fn make(): Result<void, string> { return .Ok() }';
  voidEdit.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)), voidSource);
  assert.ok(await vscode.workspace.applyEdit(voidEdit));
  items = await complete('done.');
  assert.ok(!items.some(item => item.label === 'value'),
    JSON.stringify(items));
  items = await complete('print(done.');
  assert.ok(items.some(item => item.label === 'error' && item.detail === 'Result.Err.error: string'),
    JSON.stringify(items));
  const unitCall = document.getText().indexOf('.Ok()') + '.Ok('.length;
  const unitSignature = await vscode.commands.executeCommand(
    'vscode.executeSignatureHelpProvider', uri, document.positionAt(unitCall),
  );
  // A variant is not a declaration, so it may have no signature (3.6, step 2); it never offers a parameter.
  assert.ok(!(unitSignature?.signatures ?? []).some(item => item.parameters?.length), JSON.stringify(unitSignature));

  // The module of a crate, written with the keys: the list opens in the string and the choice replaces the whole path.
  const crate = path.join(folder.uri.fsPath, 'shapes');
  fs.mkdirSync(path.join(crate, 'src'), { recursive: true });
  fs.writeFileSync(path.join(crate, 'Cargo.toml'), '[package]\nname = "my-shapes"\n');
  fs.writeFileSync(path.join(crate, 'src/lib.rs'), 'pub mod flat {}\npub mod round {}\npub struct Circle;\n');
  const manifest = path.join(folder.uri.fsPath, 'Cargo.toml');
  const manifestBefore = fs.existsSync(manifest) ? fs.readFileSync(manifest, 'utf8') : undefined;
  fs.writeFileSync(manifest, '[package]\nname = "app"\n\n[dependencies]\nmy-shapes = { path = "shapes" }\n');
  const cursor = new vscode.Position(0, 'import {  } from "rust:my_shapes::'.length);
  await until('the module of the crate', async () => {
    // Another part of a window that starts can take the focus, and the list opens only in a text with the focus.
    const editor = await vscode.window.showTextDocument(document);
    const nativeEdit = new vscode.WorkspaceEdit();
    nativeEdit.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)),
      'import {  } from "rust:my_shapes::"\n');
    assert.ok(await vscode.workspace.applyEdit(nativeEdit));
    editor.selection = new vscode.Selection(cursor, cursor);
    await vscode.commands.executeCommand('type', { text: 'r' });
    for (let tries = 0; tries < 10; tries++) {
      await vscode.commands.executeCommand('acceptSelectedSuggestion');
      if (document.getText() === 'import {  } from "rust:my_shapes::round"\n') return true;
      await new Promise(resolve => setTimeout(resolve, 100));
    }
  });
  if (manifestBefore === undefined) fs.rmSync(manifest);
  else fs.writeFileSync(manifest, manifestBefore);

  // The hand-written files of the package: the names in the braces, and in the native text.
  for (const [target, file, source, raw, wanted] of [
    ['ts', 'clock.ts', 'export function openClock(): number { return 1 }\n', '', 'openClock'],
    ['rust', 'clock.rs', 'pub struct Clock { pub zone: u8 }\npub fn openClock() -> Clock { todo!() }\n', 'openClock().', 'zone'],
    ['swift', 'clock.swift', 'struct Clock { let zone: Int }\nfunc openClock() -> Clock { Clock(zone: 1) }\n', 'openClock().', 'zone'],
    ['kotlin', 'clock.kt', 'package app\nclass Clock(val zone: Int)\nfun openClock(): Clock = Clock(1)\n', 'openClock().', 'zone'],
  ]) {
    const native = path.join(folder.uri.fsPath, 'src', file);
    fs.writeFileSync(native, source);
    const names = target === 'swift' ? '' : '{ openClock } from ';
    for (const [text, label] of [
      [`import ${names}"${target}:./${file}"\nextern fn f() { ${target}\`${raw}¦\` }\n`, wanted],
      ...(names ? [[`import { ¦ } from "${target}:./${file}"\n`, 'openClock']] : []),
    ]) {
      const nativeEdit = new vscode.WorkspaceEdit();
      nativeEdit.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)),
        text.replace('¦', ''));
      assert.ok(await vscode.workspace.applyEdit(nativeEdit));
      const found = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', uri,
        document.positionAt(text.indexOf('¦')));
      const labels = found.items.map(item => typeof item.label === 'string' ? item.label : item.label.label);
      assert.ok(labels.includes(label), `${text}: ${labels.slice(0, 20)}`);
    }
    fs.rmSync(native);
  }

  const edit = new vscode.WorkspaceEdit();
  const text = 'export fn main() { const changed = 42; print(changed) }\n';
  edit.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)), text);
  assert.ok(await vscode.workspace.applyEdit(edit));
  assert.ok(document.isDirty, 'The changed buffer must remain unsaved');
  items = await complete('print(changed');
  assert.ok(items.some(item => item.label === 'changed' && item.detail === 'const changed: int'),
    JSON.stringify(items));
  await vscode.commands.executeCommand('canoa.restartServer');
  items = await complete('print(changed');
  assert.ok(items.some(item => item.label === 'changed' && item.detail === 'const changed: int'),
    'Restart must synchronize unsaved buffers');
  // Formatting of the unsaved buffer gives the text of `canoa fmt`.
  const formatEdits = await vscode.commands.executeCommand(
    'vscode.executeFormatDocumentProvider', uri, {tabSize: 2, insertSpaces: true},
  );
  const formatEdit = new vscode.WorkspaceEdit();
  formatEdit.set(uri, formatEdits ?? []);
  assert.ok(await vscode.workspace.applyEdit(formatEdit));
  assert.equal(document.getText(), 'export fn main() {\n  const changed = 42\n  print(changed)\n}\n');
  const diagnostics = new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      listener.dispose();
      reject(new Error('Canoa diagnostics were not delivered to the editor'));
    }, 10000);
    const listener = vscode.languages.onDidChangeDiagnostics(event => {
      if (event.uris.some(changed => changed.toString() === uri.toString()) &&
          vscode.languages.getDiagnostics(uri).some(diagnostic => diagnostic.severity === vscode.DiagnosticSeverity.Error)) {
        clearTimeout(timeout);
        listener.dispose();
        resolve();
      }
    });
  });
  const broken = new vscode.WorkspaceEdit();
  broken.replace(uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)),
    'export fn main() { const changed: int = "wrong"; print(changed) }\n');
  assert.ok(await vscode.workspace.applyEdit(broken));
  await diagnostics;
  await project(folder, extension);
  if (process.env.CANOA_TEST_RESULT) fs.writeFileSync(process.env.CANOA_TEST_RESULT, 'passed');
  console.log('Canoa extension host: imported types, generic inference, native hover, unsaved completion, restart, formatting and diagnostics passed');
};

/** Asks until `probe` gives a value. */
async function until(what, probe) {
  for (let end = Date.now() + 15000; Date.now() < end;) {
    const value = await probe();
    if (value) return value;
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  throw new Error(`No ${what} after 15 seconds`);
}

/** The features that see a whole project, on the project `second`: its files `shapes`, `uses` and `checks` and on `canoa.json`. */
async function project(folder, extension) {
  const at = name => vscode.Uri.joinPath(folder.uri, 'second', name);
  const text = async uri => (await vscode.workspace.openTextDocument(uri)).getText();
  const errors = uri => vscode.languages.getDiagnostics(uri).filter(item => item.severity === vscode.DiagnosticSeverity.Error);

  // A file that no editor shows has its errors in the Problems view.
  const uses = at('src/uses.cn');
  await until('diagnostic of a closed file', () => errors(uses).length === 1);

  // The quick fix of a missing name writes its import.
  const document = await vscode.workspace.openTextDocument(uses);
  const name = document.positionAt(document.getText().indexOf('Shape'));
  // VS Code cancels the question, whole or for the slower providers, when an extension registers a provider of actions at
  // that time. The editor asks again, as here.
  const fix = await until('import of `Shape`', async () => {
    const fixes = await vscode.commands.executeCommand('vscode.executeCodeActionProvider', uses, new vscode.Range(name, name), 'quickfix')
      .then(undefined, error => { if (error.name !== 'Canceled') throw error; return []; });
    const found = fixes.find(action => action.title === 'Import `Shape` from "./shapes"');
    if (!found) console.log('No import of `Shape` in', JSON.stringify(fixes.map(action => action.title)));
    return found;
  });
  assert.ok(fix.isPreferred, JSON.stringify(fix));
  assert.ok(await vscode.workspace.applyEdit(fix.edit));
  assert.ok(document.getText().startsWith('import { Shape } from "./shapes"\n'), document.getText());
  await document.save();
  await until('clean file', () => errors(uses).length === 0);

  // Navigation and folding.
  const shape = document.positionAt(document.getText().lastIndexOf('shape'));
  const types = await vscode.commands.executeCommand('vscode.executeTypeDefinitionProvider', uses, shape);
  assert.deepEqual(types.map(place => path.basename((place.uri ?? place.targetUri).fsPath)), ['shapes.cn']);
  const folds = await vscode.commands.executeCommand('vscode.executeFoldingRangeProvider', uses);
  assert.ok(folds.length === 1 && folds[0].start === 2, JSON.stringify(folds));
  const [selection] = await vscode.commands.executeCommand('vscode.executeSelectionRangeProvider', uses, [shape]);
  assert.ok(selection.parent?.parent, JSON.stringify(selection));
  const symbols = await vscode.commands.executeCommand('vscode.executeWorkspaceSymbolProvider', 'Shape');
  assert.ok(symbols.some(symbol => symbol.name === 'Shape'), JSON.stringify(symbols));

  // A file that moves takes its imports with it.
  const move = new vscode.WorkspaceEdit();
  move.renameFile(at('src/shapes.cn'), at('src/geometry/shapes.cn'));
  assert.ok(await vscode.workspace.applyEdit(move));
  await until('import of the moved file', async () => (await text(uses)).startsWith('import { Shape } from "./geometry/shapes"\n'));
  assert.ok(document.isDirty, 'A moved import waits for a save');
  assert.ok(await document.save(), 'The file of the moved import must be saved');
  const saved = fs.readFileSync(uses.fsPath, 'utf8');
  assert.ok(saved.includes('./geometry/shapes'), saved + '\n---\n' + document.getText() + document.isDirty);

  // The run button, the tasks and the commands.
  const main = at('src/main.cn');
  const program = await vscode.workspace.openTextDocument(main);
  const whole = new vscode.Range(new vscode.Position(0, 0), program.positionAt(program.getText().length));
  const edit = new vscode.WorkspaceEdit();
  edit.replace(main, whole, '/*\nexport fn main() {} */\nexport fn main() { print("started") }\n');
  assert.ok(await vscode.workspace.applyEdit(edit));
  await program.save();
  const lenses = await vscode.commands.executeCommand('vscode.executeCodeLensProvider', main, 10);
  assert.ok(lenses.length === 1 && lenses[0].range.start.line === 2 && lenses[0].command.command === 'canoa.run', JSON.stringify(lenses));
  const tasks = await vscode.tasks.fetchTasks({ type: 'canoa' });
  assert.deepEqual([...new Set(tasks.map(task => task.name.split(' ')[0]))].sort(), ['build', 'check', 'fmt', 'run', 'test', 'watch'], JSON.stringify(tasks.map(task => task.name)));
  const commands = await vscode.commands.getCommands(true);
  for (const command of extension.packageJSON.contributes.commands) assert.ok(commands.includes(command.command), command.command);
  await vscode.window.showTextDocument(program);
  const ended = new Promise(resolve => {
    const listener = vscode.tasks.onDidEndTaskProcess(event => {
      if (event.execution.task.name === 'check') { listener.dispose(); resolve(event.exitCode); }
    });
  });
  await vscode.commands.executeCommand('canoa.check');
  if (await ended !== 0) {
    const { spawnSync } = require('node:child_process');
    const { stdout, stderr } = spawnSync(process.env.CANOA_TEST_BINARY, ['check'], { cwd: at('.').fsPath, encoding: 'utf8' });
    assert.fail(`Check Project must pass:\n${stdout}${stderr}`);
  }

  // The Test Explorer lists the tests and shows their results.
  const { controller, profile, refresh } = extension.exports.tests;
  await until('test item', async () => { await refresh(); return controller.items.size === 1; });
  const [[, file]] = [...controller.items];
  assert.deepEqual([...file.children].map(([, item]) => item.label), ['adds', 'fails']);
  const results = [];
  const create = controller.createTestRun;
  controller.createTestRun = request => {
    const run = create.call(controller, request);
    return { enqueued() {}, started() {}, appendOutput: text => results.push(['output', text]), end: () => run.end(),
      passed: item => results.push(['passed', item.label]), skipped: item => results.push(['skipped', item.label]),
      failed: (item, message) => results.push(['failed', item.label, message.message, message.location?.range.start.line]),
      errored: (item, message) => results.push(['errored', item.label, message.message]) };
  };
  const run = include => profile.runHandler(new vscode.TestRunRequest(include), new vscode.CancellationTokenSource().token);
  await run();
  assert.deepEqual(results.filter(([kind]) => kind !== 'output'),
    [['passed', 'adds'], ['failed', 'fails', 'wrong sum', 4]], JSON.stringify(results));
  assert.ok(results.some(([kind, text]) => kind === 'output' && text.includes('from the test')), JSON.stringify(results));
  // One test runs alone, at its line after an edit that is not saved, and a file runs all its tests.
  results.length = 0;
  const above = new vscode.WorkspaceEdit();
  above.insert(file.uri, new vscode.Position(0, 0), '\n\n');
  assert.ok(await vscode.workspace.applyEdit(above));
  await run([file.children.get('adds')]);
  assert.deepEqual(results.filter(([kind]) => kind !== 'output'), [['passed', 'adds']], JSON.stringify(results));
  assert.ok(!results.some(([kind, text]) => kind === 'output' && text.includes('wrong sum')), JSON.stringify(results));
  results.length = 0;
  await run([file]);
  assert.deepEqual(results.map(([kind]) => kind).filter(kind => kind !== 'output'), ['passed', 'failed'], JSON.stringify(results));
  // A test that an edit removes just before the run is skipped, and the others run.
  results.length = 0;
  const removal = new vscode.WorkspaceEdit();
  const { range } = file.children.get('fails');
  const stale = [...file.children].map(([, item]) => item);
  const checks = await vscode.workspace.openTextDocument(file.uri);
  removal.delete(file.uri, new vscode.Range(range.start.line, 0, checks.lineCount, 0));
  const removed = checks.getText(new vscode.Range(range.start.line, 0, checks.lineCount, 0));
  const place = new vscode.Position(range.start.line, 0);
  assert.ok(await vscode.workspace.applyEdit(removal));
  await run(stale);
  assert.deepEqual(results.filter(([kind]) => kind !== 'output'), [['skipped', 'fails'], ['passed', 'adds']], JSON.stringify(results));
  const back = new vscode.WorkspaceEdit();
  // With the test comes one with a name that is taken: an error, and no broken run.
  back.insert(file.uri, place, `${removed}\ntest "adds" {}\n`);
  assert.ok(await vscode.workspace.applyEdit(back));
  results.length = 0;
  await refresh();
  await run([file.children.get('fails')]);
  assert.ok(results.some(([kind, , text]) => kind === 'errored' && text.includes('CN2624')), JSON.stringify(results));
  const single = new vscode.WorkspaceEdit();
  single.delete(file.uri, new vscode.Range(checks.lineCount - 2, 0, checks.lineCount, 0));
  assert.ok(await vscode.workspace.applyEdit(single));
  await refresh();
  // A project with an error runs no test and says why.
  results.length = 0;
  const bad = new vscode.WorkspaceEdit();
  bad.insert(main, new vscode.Position(0, 0), 'const wrong: int = ""\n');
  assert.ok(await vscode.workspace.applyEdit(bad));
  await run();
  const errored = results.filter(([kind]) => kind === 'errored');
  assert.ok(errored.length === 2 && errored[0][2].includes('CN2121'), JSON.stringify(results));

  // canoa.json has the diagnostics of the server; an unnamed file has those of the parser.
  const config = at('canoa.json');
  const manifest = await vscode.workspace.openTextDocument(config);
  assert.equal(manifest.languageId, 'jsonc');
  const wrong = new vscode.WorkspaceEdit();
  wrong.insert(config, new vscode.Position(0, 1), '"sorce": "x",');
  assert.ok(await vscode.workspace.applyEdit(wrong));
  await until('diagnostic of canoa.json', () => vscode.languages.getDiagnostics(config).some(item => item.source === 'canoa'));
  const unnamed = await vscode.workspace.openTextDocument({ language: 'canoa', content: 'fn broken( {\n' });
  await until('diagnostic of an unnamed file', () => errors(unnamed.uri).length > 0);
}
