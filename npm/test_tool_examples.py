#!/usr/bin/env python3
"""Build and execute the checked-in Vite and Bun examples in temporary copies."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PACKAGE = ROOT / 'npm/canoa'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default='node')
    parser.add_argument('--bun', default=shutil.which('bun') or str(Path.home() / '.bun/bin/bun'))
    args = parser.parse_args()
    env = dict(os.environ, CANOA_BINARY=str(args.binary.resolve()))
    for name in ['vite', 'bun']:
        source = ROOT / 'examples/tools' / name
        before = {p.relative_to(source): p.read_bytes() for p in source.rglob('*') if p.is_file()}
        with tempfile.TemporaryDirectory(prefix=f'canoa-{name}-example-') as folder:
            work = Path(folder) / name
            shutil.copytree(source, work)
            modules = work / 'node_modules'
            modules.mkdir()
            for package, target in [('canoa', PACKAGE), ('vite', PACKAGE / 'node_modules/vite'),
                                    ('typescript', PACKAGE / 'node_modules/typescript')]:
                (modules / package).symlink_to(target, target_is_directory=True)

            def run(command):
                result = subprocess.run([str(arg) for arg in command], cwd=work, env=env,
                                        capture_output=True, text=True, timeout=90)
                assert result.returncode == 0, (command, result.stdout, result.stderr)
                return result.stdout

            run([args.binary.resolve(), 'sync'])
            messages = run([args.binary.resolve(), 'check', '--compile', '--message-format=json'])
            summary = json.loads(messages.splitlines()[-1])
            assert summary['errors'] == 0 and summary['warnings'] == 0, messages
            run([args.binary.resolve(), 'fmt', '--check'])
            expected = (work / 'expected.txt').read_text()
            if name == 'vite':
                run([args.node, PACKAGE / 'node_modules/vite/bin/vite.js', 'build', '--ssr', 'src/entry.ts'])
                assert run([args.node, work / 'dist/entry.js']) == expected
            else:
                assert run([args.bun, 'src/entry.ts']) == expected
                run([args.bun, 'test'])
        assert before == {p.relative_to(source): p.read_bytes() for p in source.rglob('*') if p.is_file()}
    print('PASS: checked-in Vite and Bun examples, native checks and unchanged source files')


if __name__ == '__main__':
    main()
