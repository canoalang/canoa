#!/usr/bin/env python3
"""Run typed suggestion checks inside a real VS Code extension host."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def run(binary, code):
    repository = Path(__file__).resolve().parents[2]
    with tempfile.TemporaryDirectory(prefix='canoa editor café-') as directory:
        root = Path(directory)
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"EditorApi"},"kotlin":{"platform":"jvm","package":"example"}}}', encoding='utf-8')
        (root / 'src').mkdir()
        (root / 'src/api.canoa').write_text('export type User = { name: string, age: int }\nexport fn greet(user: User, suffix: string): string { return user.name + suffix }\nexport fn identity<T>(value: T): T { return value }\nexport type Box<T> = { value: T }\nexport enum Event<T> { Empty, Value(value: T) }\nexport fn wrapEvent<T>(value: T): Event<T> { return .Value(value) }\nexport fn wrapResult<T>(value: T): Result<T, string> { return .Ok(value) }\nexport fn wrap<T>(value: T): Box<T> { return { value } }\n/** Greets native callers. */\npublic fn greeting(name: string): string { return name }\n', encoding='utf-8')
        (root / 'src/main.cn').write_text(
            'import { User, greet, identity, greeting, wrap, wrapEvent, wrapResult } from "./api"; fn extract(value: Result<User, string>): Result<User, string> { const unwrapped = try value; print(unwrapped.name); return .Ok(unwrapped) }; export fn main() { '
            'const user: User = { name: "A", age: 1 }; print(user.name); print(greet(user, "!")); const copied = identity(user); print(copied.name); print(identity(user).name); const boxed = wrap(user); print(boxed.value.name); const event = wrapEvent(user); if (event is .Value) { print(event.value.name) }; const result = wrapResult(user); if (result is .Ok) { print(result.value.name) }; print(greeting("Ada")) }\n', encoding='utf-8')
        # A second project of the folder, for the features that see a whole project.
        (root / 'second/src').mkdir(parents=True)
        (root / 'second/canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        (root / 'second/src/main.cn').write_text('export fn main() {}\n', encoding='utf-8')
        (root / 'second/src/shapes.cn').write_text('export type Shape = { side: int }\n', encoding='utf-8')
        (root / 'second/src/uses.cn').write_text('export fn area(shape: Shape): int {\n  return shape.side * shape.side\n}\n', encoding='utf-8')
        (root / 'second/src/checks.cn').write_text('test "adds" { print("from the test") }\n\ntest "fails" {\n  const sum = 1 + 1\n  assert(sum == 3, "wrong sum")\n}\n', encoding='utf-8')
        command = [code, '--wait', '--new-window', '--disable-gpu', '--no-sandbox',
                   '--disable-workspace-trust', '--disable-extensions',
                   '--user-data-dir', str(root / 'user-data'),
                   '--extensions-dir', str(root / 'extensions'),
                   '--extensionDevelopmentPath=' + str(repository / 'editors/vscode'),
                   '--extensionTestsPath=' + str(repository / 'editors/tests/extension-host.cjs'),
                   str(root)]
        xvfb = shutil.which('xvfb-run')
        if xvfb:
            # On Wayland the window would open on the desktop of the user, which can take the focus from it.
            command = [xvfb, '-a', *command, '--ozone-platform=x11']
        result = subprocess.run(command, env=dict(os.environ, CANOA_TEST_BINARY=str(binary.resolve()), CANOA_BINARY=str(binary.resolve()),
                                             CANOA_TEST_RESULT=str(root / 'host-result')),
                                capture_output=True, text=True, timeout=180)
        expected = 'Canoa extension host: imported types, generic inference, native hover, unsaved completion, references, rename, semantic tokens, inlay hints, restart, formatting, diagnostics, project features, tasks and Test Explorer passed'
        passed = (root / 'host-result').is_file() and (root / 'host-result').read_text() == 'passed'
        if result.returncode != 0 or not passed:
            raise SystemExit(f'VS Code host checks failed ({result.returncode}):\n'
                             + result.stdout[-8000:] + result.stderr[-8000:])
        print(expected)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--code', default=shutil.which('code'))
    args = parser.parse_args()
    if not args.code:
        parser.error('provide --code with a VS Code executable')
    run(args.binary, args.code)
