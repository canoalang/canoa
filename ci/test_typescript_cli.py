#!/usr/bin/env python3
"""Exercise CLI TypeScript checking, native diagnostics and watch recovery with real tsc."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
from test_watch import Watching

REPO = Path(__file__).resolve().parents[1]


def check(binary, compiler):
    with tempfile.TemporaryDirectory(prefix='canoa-native-é-') as folder:
        root = Path(folder)
        (root / 'src').mkdir()
        (root / 'node_modules').mkdir()
        (root / 'node_modules/typescript').symlink_to(compiler, target_is_directory=True)
        (root / 'canoa.json').write_text(json.dumps({'src': 'src', 'targets': {'ts': {'platform': 'browser', 'out': 'generated'}}}))
        (root / 'src/api.cn').write_text('export fn greet(name: string): string { return name }')
        native = root / 'src/native-é.ts'
        native.write_text('export const value: string = 42;\n')

        def run(command, *flags):
            result = subprocess.run([str(binary), command, '--message-format=json', *flags], cwd=root, text=True, capture_output=True, timeout=40)
            assert not result.stderr, result.stderr
            messages = [json.loads(line) for line in result.stdout.splitlines()]
            return result, messages

        bad, messages = run('check', '--timings')
        assert bad.returncode == 1, messages
        diagnostic = next(m for m in messages if m['type'] == 'diagnostic' and m['file'] == 'src/native-é.ts')
        assert diagnostic['code'] == 'CN4601' and 'TS2322' in diagnostic['message'], diagnostic
        assert diagnostic['start'] == {'line': 1, 'column': 14}, diagnostic
        assert 'src/native-é.ts:1:14' in diagnostic['rendered'], diagnostic
        assert messages[-1]['errors'] == 1 and messages[-1]['exit'] == 1, messages
        assert any(m['type'] == 'timing' and m['phase'] == 'typescript' for m in messages), messages
        human = subprocess.run([str(binary), 'check'], cwd=root, text=True, capture_output=True, timeout=40)
        assert human.returncode == 1 and not human.stdout, human
        assert 'src/native-é.ts:1:14' in human.stderr and 'TS2322' in human.stderr, human.stderr
        built, messages = run('build')
        assert built.returncode == 0 and messages[-1]['errors'] == 0, messages
        # Native checks never modify the user's native file.
        assert native.read_text() == 'export const value: string = 42;\n'
        watch = Watching(binary, root)
        try:
            assert watch.round(timeout=40)['errors'] == 1
            native.write_text('export const value: string = "fixed";\n')
            fixed = watch.round(timeout=40)
            assert fixed['errors'] == 0 and fixed['exit'] == 0, fixed
            watch.quiet()
            native.write_text('export const value: string = 42;\n')
            assert watch.round(timeout=40)['errors'] == 1
            native.unlink()
            assert watch.round(timeout=40)['errors'] == 0
            # Config changes schedule another check despite an unchanged Canoa snapshot.
            config = root / 'tsconfig.json'
            config.write_text('{broken')
            invalid = watch.round(timeout=40)
            assert invalid['warnings'] >= 1, invalid
            config.unlink()
            assert watch.round(timeout=40)['warnings'] == 0
            watch.stop()
        finally:
            watch.close()
        good, messages = run('check')
        assert good.returncode == 0 and messages[-1]['errors'] == 0, messages
        (root / 'node_modules/typescript').unlink()
        missing, messages = run('check')
        assert missing.returncode == 0 and any(m.get('code') == 'CN5202' for m in messages), messages
        strict, messages = run('check', '--compile')
        assert strict.returncode == 2 and any(m.get('code') == 'CN5201' for m in messages), messages
        print('CLI TypeScript: real native errors, human/JSON status, build separation, watch repair/delete/config and missing-tool warning passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--compiler', type=Path, default=REPO / 'tests/conformance/node_modules/tsc-oldest')
    args = parser.parse_args()
    check(args.binary.resolve(), args.compiler.resolve())
