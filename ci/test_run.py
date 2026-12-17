#!/usr/bin/env python3
"""Exercise real scratch hosts, program arguments/status and incremental ownership."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

SOURCE = '''import { next } from "./counter"

export fn main(args: string[]): int {
  const title = (value: string) => "scratch " + value
  print(title("run"))
  print(next())
  print(next())
  print(args.length)
  for (const argument of args) { print(argument) }
  return 7
}
'''
EXPECTED = 'scratch run\n1\n2\n2\nspace arg\n😀\n'


def invoke(binary, root, *arguments, environment=None):
    return subprocess.run([str(binary), 'run', *arguments], cwd=root,
                          env={**(os.environ if environment is None else environment),
                               'CARGO_TARGET_DIR': str(root / 'outside-target')},
                          capture_output=True, text=True,
                          encoding='utf-8', timeout=240)


def check(binary, targets):
    with tempfile.TemporaryDirectory(prefix='canoa-scratch-café-') as folder:
        root = Path(folder)
        (root / 'src').mkdir()
        (root / 'Cargo.toml').write_text('[workspace]\nmembers = []\n', encoding='utf-8')
        (root / 'canoa.json').write_text(json.dumps({
            'src': 'src', 'main': 'main.cn', 'targets': {
                'ts': {'platform': 'node'}, 'rust': {},
                'swift': {'module': 'HostName'},
                'kotlin': {'platform': 'jvm', 'package': 'example'}}}), encoding='utf-8')
        main = root / 'src/main.cn'
        main.write_text(SOURCE, encoding='utf-8')
        (root / 'src/counter.canoa').write_text(
            'let count: int = 0\nexport fn next(): int { count++; return count }\n', encoding='utf-8')
        unused = root / 'src/unused.cn'
        unused.write_text('export fn unused(): int { return 99 }\n', encoding='utf-8')
        original = {path: path.read_bytes() for path in root.rglob('*') if path.is_file()}
        for target in targets:
            first = invoke(binary, root, '--target', target, '--debug',
                           '--message-format', 'json', '--', 'space arg', '😀')
            assert first.returncode == 7 and first.stdout == EXPECTED, (target, first.returncode, first.stdout, first.stderr)
            messages = [json.loads(line) for line in first.stderr.splitlines()]
            assert messages[-1]['type'] == 'summary' and messages[-1]['command'] == 'run', messages
            assert messages[-1]['exit'] == 0 and messages[-1]['errors'] == 0, messages
            scratch = root / '.canoa/test' / target
            assert scratch.is_dir(), scratch
            assert not any('unused' in path.name for path in scratch.rglob('*')), scratch
            generated = {path: (path.read_bytes(), path.stat().st_mtime_ns)
                         for path in scratch.rglob('*')
                         if path.is_file() and (path.suffix in ['.ts', '.swift', '.rs', '.kt', '.kts']
                                                or path.name in ['Cargo.toml', 'package.json'])
                         and not any(part in ['target', '.build', '.gradle', 'build']
                                     for part in path.relative_to(scratch).parts)}
            cache = scratch / {'ts': 'cache-marker', 'rust': 'target/cache-marker',
                               'swift': '.build/cache-marker', 'kotlin': 'build/cache-marker'}[target]
            cache.parent.mkdir(parents=True, exist_ok=True)
            cache.write_bytes(b'keep native build caches\n')
            repeated = invoke(binary, root, '--target', target, '--debug', '--', 'space arg', '😀')
            assert repeated.returncode == 7 and repeated.stdout == EXPECTED, (target, repeated.stdout, repeated.stderr)
            assert {path: (path.read_bytes(), path.stat().st_mtime_ns) for path in generated} == generated
            assert cache.read_bytes() == b'keep native build caches\n'
            release = invoke(binary, root, '--target', target, '--release', '--', 'space arg', '😀')
            assert release.returncode == 7 and release.stdout == EXPECTED, (target, release.returncode, release.stdout, release.stderr)
            assert {path: path.read_bytes() for path in original} == original
            assert not (root / 'outside-target').exists(), 'scratch Cargo target-dir must override the environment'
            print(f'run/{target}: arguments, status, debug/repeat/release and scratch ownership passed')

        unused.write_text('export fn unused(): int { return "wrong" }\n', encoding='utf-8')
        invalid = invoke(binary, root, '--target', targets[0], '--message-format', 'json')
        assert invalid.returncode == 1 and not invalid.stdout, (invalid.returncode, invalid.stdout, invalid.stderr)
        assert any(message.get('type') == 'diagnostic' for message in map(json.loads, invalid.stderr.splitlines()))
        unused.write_bytes(original[unused])

        for target in targets:
            missing = invoke(binary, root, '--target', target,
                             environment={**os.environ, 'PATH': str(root / 'missing-tools')})
            assert missing.returncode == 2 and not missing.stdout, (target, missing.returncode, missing.stdout, missing.stderr)
            assert 'needs' in missing.stderr, missing.stderr
        main.write_text('export fn main() { trap("expected") }\n', encoding='utf-8')
        for target in targets:
            trapped = invoke(binary, root, '--target', target)
            assert trapped.returncode == 70 and not trapped.stdout, (target, trapped.returncode, trapped.stdout, trapped.stderr)
            assert 'canoa: trap: expected' in trapped.stderr, trapped.stderr
        print('run: whole-unit source checks, missing tools and status-70 traps passed')
        main.unlink()
        nested = root / 'src/type/when.cn'
        nested.parent.mkdir()
        nested.write_text(SOURCE.replace('"./counter"', '"../counter"'), encoding='utf-8')
        config = root / 'canoa.json'
        settings = json.loads(config.read_text(encoding='utf-8'))
        settings['main'] = 'type/when.cn'
        config.write_text(json.dumps(settings), encoding='utf-8')
        for target in targets:
            moved = invoke(binary, root, '--target', target, '--', 'space arg', '😀')
            assert moved.returncode == 7 and moved.stdout == EXPECTED, (target, moved.returncode, moved.stdout, moved.stderr)
            scratch = root / '.canoa/test' / target
            assert not any(path.name.startswith('main.cn.') for path in scratch.rglob('*')
                           if path.is_file() and not any(part in ['target', '.build', 'build']
                                                        for part in path.relative_to(scratch).parts))
        print('run: moved entries, native keyword paths and stale generated-file removal passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--target', action='append', choices=['ts', 'rust', 'swift', 'kotlin'])
    args = parser.parse_args()
    check(args.binary.resolve(), args.target or ['ts', 'rust', 'swift', 'kotlin'])
