#!/usr/bin/env python3
"""Errors of the four real target compilers about an `extern fn` land on its name in the Canoa source."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from test_gradle_host import HOST_BODY, PLUGINS, find_gradle

REPO = Path(__file__).resolve().parents[1]
TARGETS = {
    'ts': {'platform': 'node'},
    'rust': {'out': 'generated'},
    'swift': {'module': 'App', 'out': 'Sources/App/Generated'},
    'kotlin': {'package': 'app', 'platform': 'jvm'},
}
TOOLS = {'ts': 'tsc', 'rust': 'rustc', 'swift': 'swiftc', 'kotlin': 'kotlinc'}
GOOD = {'ts': 'n + 1', 'rust': 'n + 1', 'swift': 'n + 1', 'kotlin': 'n + 1'}
WRONG = {'ts': '"é" + n', 'rust': '"é"', 'swift': '"é"', 'kotlin': '"é"'}
# The host function of each target: right, of another type, and under another name.
HOSTS = {
    'ts': ('canoa/host.ts', 'export function twice(n: number): number { return n * 2 }\n', 'number {', 'string {', 'n * 2', 'String(n)'),
    'rust': ('src/host.rs', 'pub fn twice(n: i64) -> i64 { n * 2 }\n', '-> i64', '-> bool', 'n * 2', 'n > 2'),
    'swift': ('Sources/App/Host.swift', 'func twice(_ n: Int) -> Int { n * 2 }\n', '-> Int', '-> Bool', 'n * 2', 'n > 2'),
    'kotlin': ('src/main/kotlin/app/Host.kt', 'package app\n\nfun twice(n: Long): Long = n * 2\n', '): Long', '): Boolean', 'n * 2', 'n > 2'),
}


def source(texts):
    lines = ''.join(f'  {target}`{text}`\n' for target, text in texts.items())
    return f'/* é😀 */ extern fn next(n: int): int {{\n{lines}}}\n\n/* é😀 */ extern fn twice(n: int): int\n\nexport fn main() {{ print(next(twice(1))) }}\n'


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8')


def check(binary, gradle, compiler, targets):
    environment = dict(os.environ, CANOA_BINARY=str(binary))
    with tempfile.TemporaryDirectory(prefix='canoa-native-errors-') as folder:
        root = Path(folder).resolve()
        write(root / 'node_modules/.keep', '')
        (root / 'node_modules/typescript').symlink_to(compiler, target_is_directory=True)
        write(root / 'package.json', '{"type":"module"}')
        write(root / 'Cargo.toml', '[workspace]\n[package]\nname = "app"\nversion = "0.1.0"\nedition = "2024"\n')
        write(root / 'src/lib.rs', 'pub mod host;\ninclude!("../generated/cn_root.rs");\n')
        write(root / 'Package.swift', '// swift-tools-version: 6.0\nimport PackageDescription\nlet package = Package(name: "App", targets: [.target(name: "App")])\n')
        write(root / 'settings.gradle.kts', 'rootProject.name = "app"\n')
        write(root / 'gradle.properties', 'org.gradle.daemon=false\norg.gradle.jvmargs=-Xmx1g\nkotlin.compiler.execution.strategy=in-process\n')
        write(root / 'build.gradle.kts', PLUGINS + HOST_BODY + '''
val canoaKotlin = layout.buildDirectory.dir("generated/canoa/kotlin")
val canoa by tasks.registering(Exec::class) {
    commandLine(System.getenv("CANOA_BINARY"), "build", "--target", "kotlin", "--out-dir", canoaKotlin.get().asFile.path)
}
kotlin.sourceSets.main { kotlin.srcDir(canoa.map { canoaKotlin.get() }) }
''')
        wrapper = root / 'gradlew'
        write(wrapper, f'#!/bin/sh\nexec "{gradle}" --offline "$@"\n')
        wrapper.chmod(0o755)
        app = root / 'canoa/main.cn'

        def run(chosen, expected):
            write(root / 'canoa.json', json.dumps({'src': 'canoa', 'targets': {name: TARGETS[name] for name in chosen}}))
            result = subprocess.run([str(binary), 'check', '--compile', '--message-format=json'], cwd=root, env=environment,
                                    text=True, capture_output=True, timeout=600)
            messages = [json.loads(line) for line in result.stdout.splitlines()]
            assert result.returncode == expected, (messages, result.stderr)
            return [m for m in messages if m.get('type') == 'diagnostic' and m['severity'] == 'error']

        def restore():
            write(app, source(GOOD))
            for path, text, *_ in HOSTS.values():
                write(root / path, text)

        restore()
        assert not run(targets, 0)
        for target in targets:
            # A wrong inline text: the tool names the text or the code around it (interop, section 12.3).
            write(app, source(GOOD | {target: WRONG[target]}))
            text = app.read_text(encoding='utf-8')
            errors = run([target], 1)
            name = text.index('next')
            inline = text.index(WRONG[target])
            places = {(name, name + 4), (inline, inline)}
            assert errors and all(e['code'] == 'CN4601' and e['file'] == 'canoa/main.cn' for e in errors), errors
            assert all((len(text.encode()[:e['span']['start']].decode()), len(text.encode()[:e['span']['end']].decode())) in places for e in errors), errors
            assert all(e['notes'][0] == f'Reported by `{TOOLS[target]}`.' for e in errors), errors

            # A host function of another type, and no host function.
            path, good, old_type, new_type, old_value, new_value = HOSTS[target]
            restore()
            text = app.read_text(encoding='utf-8')
            start = len(text[:text.index('twice')].encode())
            for host, verb in [(good.replace(old_type, new_type).replace(old_value, new_value), 'does not match'),
                               (good.replace('twice', 'other'), 'does not exist for')]:
                write(root / path, host)
                errors = run([target], 1)
                assert errors and all(e['code'] == 'CN4601' and e['file'] == 'canoa/main.cn' for e in errors), errors
                assert all(e['span'] == {'start': start, 'end': start + 5} for e in errors), errors
                assert all(f'{verb} `extern fn twice`' in e['message'] for e in errors), errors
                assert all(len(e['notes']) > 1 for e in errors), errors
            others = [other for other in targets if other != target]
            if others and target == targets[0]:
                assert not run(others, 0), 'A wrong host function of one target changed the result of another'
            restore()
            print(f'{target}: inline text, host type and missing host function map to the `extern fn`')
        assert not run(targets, 0)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--gradle', type=Path, default=find_gradle())
    parser.add_argument('--compiler', type=Path, default=REPO / 'tests/conformance/node_modules/tsc-oldest')
    parser.add_argument('--target', choices=TARGETS, action='append')
    args = parser.parse_args()
    check(args.binary.resolve(), args.gradle and args.gradle.resolve(), args.compiler.resolve(), args.target or list(TARGETS))
