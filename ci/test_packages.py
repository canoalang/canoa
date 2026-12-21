#!/usr/bin/env python3
"""End-to-end sibling package imports, LSP overlays, safe outputs and watch."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from bench_lsp import Client
from test_examples import run
from test_watch import Watching

TARGETS = {'ts': {'platform': 'node'}, 'rust': {}, 'swift': {'module': 'Example'},
           'kotlin': {'platform': 'jvm', 'package': 'example'}}
API = 'export type User = { name: string }\nexport fn answer(): int { return 42 }\n'
MAIN = ('import { answer, User } from "shared/api"\n'
        'export fn main() { const user: User = { name: "Ada" }; '
        'print(user.name); const value: int = answer(); print(value) }\n')


def fixture(root):
    app, shared = root / 'app', root / 'shared'
    for directory, meta in [(app, {'name': 'app', 'src': 'src', 'main': 'main.cn', 'dependencies': {'shared': '../shared'}, 'targets': TARGETS}),
                            (shared, {'name': 'shared', 'src': 'src', 'targets': TARGETS})]:
        (directory / 'src').mkdir(parents=True)
        (directory / 'canoa.json').write_text(json.dumps(meta), encoding='utf-8')
    (app / 'src/main.cn').write_text(MAIN, encoding='utf-8')
    (shared / 'src/api.cn').write_text(API, encoding='utf-8')
    return app, shared


def lsp(binary, app, shared):
    client = Client(binary)
    uri = (app / 'src/main.cn').as_uri()
    dependency = (shared / 'src/api.cn').as_uri()

    def request(identifier, method, params=None):
        client.send({'id': identifier, 'method': method, **({'params': params} if params is not None else {})})
        return client.wait(lambda message: message.get('id') == identifier)[1]

    def open_file(path, text):
        client.send({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': path, 'languageId': 'canoa', 'version': 1, 'text': text}}})

    def completion(identifier):
        at = MAIN.index('user.name') + len('user.')
        prefix = MAIN[:at]
        response = request(identifier, 'textDocument/completion', {'textDocument': {'uri': uri},
            'position': {'line': prefix.count('\n'), 'character': len(prefix.rsplit('\n', 1)[-1])}})
        assert 'error' not in response, response
        return {item['label']: item.get('detail') for item in response['result']['items']}

    try:
        request(1, 'initialize', {'rootUri': app.as_uri()})
        client.send({'method': 'initialized', 'params': {}})
        open_file(uri, MAIN)
        assert completion(2).get('name') == 'User.name: string'
        open_file(dependency, API.replace('name: string', 'name: int'))
        assert completion(3).get('name') == 'User.name: int', 'Unsaved dependency type did not reach the importing package'
        client.send({'method': 'textDocument/didClose', 'params': {'textDocument': {'uri': dependency}}})
        assert completion(4).get('name') == 'User.name: string', 'Closing the dependency did not restore its saved type'
        request(5, 'shutdown')
        client.send({'method': 'exit'})
        assert client.process.wait(timeout=5) == 0
    finally:
        client.close()
    print('packages: LSP graph loading, unsaved dependency types and close restore passed')


def watch(binary, app, shared, output):
    watched = Watching(binary, app, '--target', 'ts', '--out-dir', str(output))
    api = shared / 'src/api.cn'
    try:
        assert watched.round()['exit'] == 0
        generated = next((output / 'cn_deps/shared').rglob('api.cn.ts'))
        original = generated.read_bytes()
        watched.quiet()
        api.write_text(API.replace('return 42', 'return 43'), encoding='utf-8')
        changed = watched.round()
        assert changed['exit'] == 0 and changed['written'] > 0, changed
        assert generated.read_bytes() != original, 'Dependency body edit did not update native output'
        preserved = generated.read_bytes()
        watched.quiet()
        api.write_text(API.replace('answer(): int { return 42', 'answer(): string { return "changed"'), encoding='utf-8')
        assert watched.round()['exit'] == 1
        assert generated.read_bytes() == preserved, 'A failed check replaced the last good output'
        watched.quiet()
        api.unlink()
        assert watched.round()['exit'] == 1
        watched.quiet()
        api.write_text(API, encoding='utf-8')
        assert watched.round()['exit'] == 0
        watched.stop()
    finally:
        watched.close()
    print('packages: watch dependency body/signature/deletion/recovery passed')


def ownership(binary):
    # Nested dependencies under src='.' expose mistakes that sibling paths hide.
    with tempfile.TemporaryDirectory(prefix='canoa package ownership-') as directory:
        app, shared = fixture(Path(directory))
        nested = app / 'shared'
        shutil.move(shared, nested)
        shared = nested
        config = json.loads((app / 'canoa.json').read_text(encoding='utf-8'))
        config.update(src='.', main='src/main.cn', dependencies={'shared': './shared'})
        (app / 'canoa.json').write_text(json.dumps(config), encoding='utf-8')
        api = shared / 'src/api.cn'
        main = app / 'src/main.cn'
        api.write_text(API.replace('export fn', 'export   fn'), encoding='utf-8')
        original = api.read_bytes()
        run([binary, 'fmt'], app)
        assert api.read_bytes() == original, 'Default fmt rewrote dependency-owned source'
        denied = subprocess.run([str(binary), 'fmt', 'shared/src/api.cn'], cwd=app, capture_output=True, text=True)
        assert denied.returncode == 2, (denied.returncode, denied.stdout, denied.stderr)
        api.write_text(API.replace('export fn', 'export function'), encoding='utf-8')
        main.write_text(MAIN.replace('export fn', 'export function'), encoding='utf-8')
        original = api.read_bytes()
        fixed = subprocess.run([str(binary), 'fix'], cwd=app, capture_output=True, text=True)
        assert fixed.returncode in (0, 1), (fixed.returncode, fixed.stdout, fixed.stderr)
        assert api.read_bytes() == original, 'Default fix rewrote dependency-owned source'
        assert 'export fn main' in main.read_text(encoding='utf-8'), fixed.stderr
        denied = subprocess.run([str(binary), 'fix', 'shared/src/api.cn'], cwd=app, capture_output=True, text=True)
        assert denied.returncode == 2, (denied.returncode, denied.stdout, denied.stderr)
    print('packages: fmt/fix preserve nested dependency-owned files and reject explicit operands')


def native(target, output, tools, kotlin_lib):
    if target == 'ts':
        entry = output / 'entry.mjs'
        entry.write_text('import { cn_main } from "./src/main.cn.ts"; cn_main();\n', encoding='utf-8')
        return run([tools[target], entry], output)
    if target == 'rust':
        entry = output / 'entry.rs'
        entry.write_text('include!("cn_root.rs"); fn main() { std::process::exit(canoa::main::cn_main(std::env::args_os())); }\n', encoding='utf-8')
        executable = output / ('program.exe' if os.name == 'nt' else 'program')
        run([tools[target], '--edition=2024', '-D', 'warnings', entry, '-o', executable], output)
        return run([executable], output)
    if target == 'swift':
        entry = output / 'entry.swift'
        entry.write_text('import Foundation\n@main struct Entry { static func main() async { exit(await cnMain([])) } }\n', encoding='utf-8')
        executable = output / 'program'
        run([tools[target], '-parse-as-library', '-swift-version', '6', '-warnings-as-errors',
             *sorted(output.rglob('*.swift')), '-o', executable], output)
        return run([executable], output)
    jars = []
    for name in ('kotlin-compiler-embeddable', 'kotlin-stdlib', 'kotlin-script-runtime',
                 'kotlin-reflect', 'kotlin-daemon-embeddable', 'annotations', 'kotlinx-coroutines-core-jvm'):
        matches = sorted(kotlin_lib.glob(f'{name}-[0-9]*.jar'))
        assert matches, f'missing {name} in {kotlin_lib}'
        jars.append(str(matches[0]))
    compiler = os.pathsep.join(jars)
    library = os.pathsep.join((jars[1], jars[5], jars[6]))
    entry = output / 'Entry.kt'
    entry.write_text('fun main(args: Array<String>) { kotlin.system.exitProcess(example.main.cnMain(args)) }\n', encoding='utf-8')
    classes = output / 'classes'
    run([tools[target], '--enable-native-access=ALL-UNNAMED', '-cp', compiler,
         'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler', '-no-stdlib', '-no-reflect',
         '-language-version', '2.2', '-api-version', '2.2', '-Werror', '-jvm-target', '21',
         '-cp', library, '-d', classes, *sorted(output.rglob('*.kt'))], output)
    return run([tools[target], '-cp', str(classes) + os.pathsep + library, 'EntryKt'], output)


def check(binary, targets, tools, kotlin_lib, skip_watch):
    with tempfile.TemporaryDirectory(prefix='canoa packages café-') as temporary:
        root = Path(temporary)
        app, shared = fixture(root)
        run([binary, 'check'], app)
        before = {path: path.read_bytes() for path in shared.rglob('*') if path.is_file()}
        for target in TARGETS:
            output = root / target
            run([binary, 'build', '--target', target, '--out-dir', output], app)
            files = [path for path in output.rglob('*') if path.is_file()]
            assert files and all(path.resolve().is_relative_to(output.resolve()) for path in files)
            # A second build of the unchanged root and shared package writes and removes nothing.
            built = {path: path.read_bytes() for path in files}
            again = run([binary, 'build', '--target', target, '--out-dir', output, '--message-format', 'json'], app)
            summary = json.loads(again.splitlines()[-1])
            assert summary['written'] == 0 and summary['removed'] == 0, (target, summary)
            assert {path: path.read_bytes() for path in output.rglob('*') if path.is_file()} == built, target
            manifest = json.loads((output / '.canoa-manifest.json').read_text(encoding='utf-8'))
            assert all('..' not in Path(item['path']).parts for item in manifest['files']), manifest
            if target == 'ts':
                assert list((output / 'cn_deps/shared').rglob('api.cn.ts')), files
            if target in targets:
                actual = native(target, output, tools, kotlin_lib)
                assert actual == 'Ada\n42\n', (target, actual)
        assert {path: path.read_bytes() for path in shared.rglob('*') if path.is_file()} == before
        print(f'packages: CLI graph, four-target safe emission; native {", ".join(targets)} passed')
        lsp(binary, app, shared)
        if not skip_watch:
            watch(binary, app, shared, root / 'watch')
        ownership(binary)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--native', action='append', choices=tuple(TARGETS))
    parser.add_argument('--node', default=shutil.which('node'))
    parser.add_argument('--rustc', default=shutil.which('rustc'))
    parser.add_argument('--swiftc', default=shutil.which('swiftc'))
    parser.add_argument('--java', default=shutil.which('java'))
    parser.add_argument('--kotlin-lib', type=Path)
    parser.add_argument('--skip-watch', action='store_true')
    args = parser.parse_args()
    targets = list(dict.fromkeys(args.native or ['rust']))
    tools = {'ts': args.node, 'rust': args.rustc, 'swift': args.swiftc, 'kotlin': args.java}
    for target in targets:
        if tools[target] is None:
            parser.error(f'provide a native {target} tool executable')
    if 'kotlin' in targets and args.kotlin_lib is None:
        parser.error('--native kotlin requires --kotlin-lib')
    check(args.binary.resolve(), targets, tools, args.kotlin_lib.resolve() if args.kotlin_lib else None, args.skip_watch)
