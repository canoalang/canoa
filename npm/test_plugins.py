#!/usr/bin/env python3
"""Exercise Vite and Bun with the actual Canoa compiler service."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

REPO = Path(__file__).resolve().parents[1]
PACKAGE = REPO / 'npm/canoa'


def services(binary, root):
    """The `canoa service` processes of `binary` that still run in `root` (Linux: `/proc`)."""
    found = []
    for entry in Path('/proc').iterdir():
        try:
            args = (entry / 'cmdline').read_bytes().split(b'\0')
            cwd = Path(os.readlink(entry / 'cwd'))
        except (OSError, ValueError):
            continue
        if Path(os.fsdecode(args[0])).name == binary.name and args[1:2] == [b'service'] and cwd.is_relative_to(root):
            found.append(int(entry.name))
    return found


def check(binary, node, bun, suite):
    env = dict(os.environ, CANOA_BINARY=str(binary))
    with tempfile.TemporaryDirectory(prefix='canoa plugins café ') as folder:
        root = Path(folder)
        # npm/canoa/test writes its fixtures under TMPDIR, so the check for a left service covers them.
        env.update(TMPDIR=str(root), PATH=os.pathsep.join([str(Path(bun).parent), env.get('PATH', '')]))
        (root / 'src').mkdir()
        (root / 'node_modules').mkdir()
        (root / 'node_modules/canoa').symlink_to(PACKAGE, target_is_directory=True)
        (root / 'package.json').write_text('{"private":true,"type":"module"}')
        (root / 'canoa.json').write_text(json.dumps(dict(name='plugins', src='src', targets={'ts': {'platform': 'browser', 'out': '.'}})))
        source = root / 'src/greet.cn'
        source.write_text('export fn greet(name: string): string { return `hello ${name}` }\n')
        (root / 'src/math.canoa').write_text('export fn double(value: int): int { return value * 2 }\n')
        (root / 'src/entry.mjs').write_text('import { greet } from "./greet.cn"; import { double } from "./math.canoa"; console.log(JSON.stringify([greet("Ada"), double(21)]));\n')
        (root / 'src/export.mjs').write_text('import { greet } from "./greet.cn"; import { double } from "./math.canoa"; export const result = [greet("Ada"), double(21)];\n')
        (root / 'preload.ts').write_text('import { plugin } from "bun"; import canoa from "canoa/bun"; plugin(await canoa());\n')
        (root / 'src/language.test.ts').write_text('import { test, expect } from "bun:test"; import { greet } from "./greet.cn"; import { double } from "./math.canoa"; test("typed Canoa exports", () => { expect(greet("Ada")).toBe("hello Ada"); expect(double(21)).toBe(42); });\n')

        def run(args, status=0, expected=None):
            result = subprocess.run([str(arg) for arg in args], cwd=root, env=env, text=True, capture_output=True, timeout=90)
            assert (result.returncode == 0) == (status == 0), (args, result.stdout, result.stderr)
            if expected is not None:
                assert result.stdout == expected, (args, result.stdout, result.stderr)
            if sys.platform.startswith('linux'):
                deadline = time.monotonic() + 5
                while (left := services(binary, root.resolve())) and time.monotonic() < deadline:
                    time.sleep(0.05)
                assert not left, (args, 'left a canoa service running', left)
            return result

        if suite in ["all", "client"]:
            runner = root / 'service-test.mjs'
            harness = (REPO / 'npm/tests/service.mjs.in').read_text()
            runner.write_text(harness.replace('SERVICE_MODULE', json.dumps((PACKAGE / 'lib/service.js').as_uri())))
            run([node, runner])
        if suite in ["all", "vite"]:
            runner = root / 'vite-test.mjs'
            harness = (REPO / 'npm/tests/vite.mjs.in').read_text()
            runner.write_text(harness.replace('VITE_MODULE', json.dumps((PACKAGE / 'node_modules/vite/dist/node/index.js').as_uri())).replace('from CANOA_PLUGIN;', 'from ' + json.dumps((PACKAGE / 'lib/vite.js').as_uri()) + ';'))
            run([node, runner])
            run([node, root / 'dist/entry.js'], expected='["hello Ada",42]\n')
            run([node, '--test', PACKAGE / 'test/vite.test.ts'])
        if suite in ["all", "bun"]:
            run([node, '--test', PACKAGE / 'test/bun/loader.test.ts'])
            for mode in ['development', 'production']:
                env['NODE_ENV'] = mode
                run([bun, '--preload', './preload.ts', './src/entry.mjs'], expected='["hello Ada",42]\n')
                tested = run([bun, 'test', '--preload', './preload.ts', './src/language.test.ts'])
                assert '1 pass' in tested.stderr and '0 fail' in tested.stderr, tested.stderr
            source.write_text('export fn greet(name: string): string { return 42 }\n')
            bad = run([bun, '--preload', './preload.ts', './src/entry.mjs'], status=1)
            assert 'CN' in bad.stderr and 'greet.cn' in bad.stderr, bad.stderr
        print(f'PASS: real plugin integration suite ({suite})')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default='node')
    parser.add_argument('--suite', choices=['all', 'vite', 'bun', 'client'], default='all')
    parser.add_argument('--bun', default=shutil.which('bun') or str(Path.home() / '.bun/bin/bun'))
    args = parser.parse_args()
    check(args.binary.resolve(), args.node, args.bun, args.suite)
