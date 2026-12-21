#!/usr/bin/env python3
"""Exercise recorded API synchronization through the real CLI without native compilers."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

TARGETS = {'ts': {'platform': 'browser'}, 'rust': {},
           'swift': {'module': 'SyncApi'}, 'kotlin': {'platform': 'jvm', 'package': 'example'}}
INTEGER = 'public fn count(): int { return 1 }\n'
STRING = 'public fn count(): string { return "one" }\n'


def check(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-sync-é-') as directory:
        root = Path(directory)
        (root / 'src').mkdir()
        source = root / 'src/api.cn'
        source.write_text(INTEGER, encoding='utf-8')
        targets = {name: dict(options, out=f'generated/{name}') for name, options in TARGETS.items()}

        def manifest(selected):
            (root / 'canoa.json').write_text(json.dumps({'src': 'src', 'targets': selected}), encoding='utf-8')

        def run(command, *flags, expected=0):
            # Sync must work without Node, Cargo, Swift, Gradle or any other native compiler.
            env = dict(os.environ)
            if command == 'sync':
                env['PATH'] = str(root / 'no-native-tools')
            result = subprocess.run([str(binary), command, '--message-format=json', *flags], cwd=root,
                                    env=env, text=True, capture_output=True, timeout=30)
            assert result.returncode == expected, result.stdout + result.stderr
            assert not result.stderr, result.stderr
            messages = [json.loads(line) for line in result.stdout.splitlines()]
            assert messages[-1]['type'] == 'summary' and messages[-1]['command'] == command, messages
            assert messages[-1]['exit'] == expected, messages
            return messages

        def diagnostics(messages, code):
            return [message for message in messages if message.get('code') == code]

        def state():
            return {path.relative_to(root).as_posix(): (path.read_bytes(), path.stat().st_mtime_ns)
                    for path in (root / '.canoa').rglob('*') if path.is_file()}

        def clean_check():
            messages = run('check')
            assert not diagnostics(messages, 'CN4501') and not diagnostics(messages, 'CN4502'), messages
            return messages

        manifest(targets)
        missing = diagnostics(run('check'), 'CN4502')
        assert len(missing) == 4 and all(message['file'] == 'canoa.json' for message in missing), missing
        assert not (root / '.canoa').exists(), 'A read-only check created tool files'

        synced = run('sync')
        assert synced[-1]['written'] >= 6 and synced[-1]['errors'] == 0, synced
        assert not (root / 'generated').exists(), 'Sync emitted native source output folders'
        for target in targets:
            api = root / f'.canoa/api/{target}.txt'
            assert api.read_text(encoding='utf-8').startswith(f'canoa-api 1 {target}\n'), api
        assert (root / '.canoa/types/src/api.d.cn.ts').is_file()
        assert (root / '.canoa/types/.canoa-manifest.json').is_file()
        assert (root / '.canoa/tsconfig.json').is_file()
        before = state()
        assert all(path.startswith(('.canoa/api/', '.canoa/types/')) or path == '.canoa/tsconfig.json'
                   for path in before), before.keys()
        repeated = run('sync')
        assert repeated[-1]['written'] == 0 and repeated[-1]['removed'] == 0, repeated
        assert state() == before, 'Unchanged sync rewrote tool bytes or modification times'
        clean_check()
        assert state() == before, 'Check rewrote recorded APIs or mirrors'

        source.write_text(INTEGER.replace('return 1', 'return 2'), encoding='utf-8')
        clean_check()
        assert run('sync')[-1]['written'] == 0
        assert state() == before, 'A pure body edit changed the recorded native signatures'

        source.write_text(STRING, encoding='utf-8')
        changed = diagnostics(run('check'), 'CN4501')
        assert len(changed) == 4, changed
        for diagnostic in changed:
            assert diagnostic['file'] == 'src/api.cn' and diagnostic['span'] == {'start': 10, 'end': 15}, diagnostic
            assert diagnostic['notes'] == ['Run `canoa sync` to record the new API.'], diagnostic
            assert 'was `' in diagnostic['message'] and 'now `' in diagnostic['message'], diagnostic
        assert state() == before, 'A signature check silently updated its baseline'
        run('sync', '--release')
        clean_check()

        # A declaration under `#if` ends with the mark of its condition; a change of the condition alone is a change.
        source.write_text('#if (debug) {\n  ' + STRING + '}\n', encoding='utf-8')
        run('sync')
        for target in targets:
            api = (root / f'.canoa/api/{target}.txt').read_text(encoding='utf-8')
            assert api.endswith(' [free] [if debug]\n'), api
        source.write_text('#if (!debug) {\n  ' + STRING + '}\n', encoding='utf-8')
        marked = diagnostics(run('check'), 'CN4501')
        assert len(marked) == 4 and all(
            '[free] [if debug]` and is now `' in d['message'] and d['message'].endswith('[free] [if !debug]`.')
            for d in marked), marked
        source.write_text(STRING, encoding='utf-8')
        run('sync')
        clean_check()
        last_good = state()
        source.write_text('public fn count(): string { return 42 }\n', encoding='utf-8')
        run('sync', expected=1)
        assert state() == last_good, 'An invalid source changed the last good tool files'
        source.write_text(STRING, encoding='utf-8')

        api = root / '.canoa/api/ts.txt'
        api.write_bytes(b'\xff\xfeinvalid API')
        invalid = state()
        warnings = diagnostics(run('check'), 'CN4502')
        assert len(warnings) == 1 and 'target `ts`' in warnings[0]['message'], warnings
        assert state() == invalid, 'Checking an invalid UTF-8 record modified it'
        run('sync')
        clean_check()

        # A removed entry points to its surviving source module, then to the manifest once deleted.
        source.write_text('fn helper() {}\n', encoding='utf-8')
        removed = diagnostics(run('check'), 'CN4501')
        assert len(removed) == 4, removed
        assert all(d['file'] == 'src/api.cn' and d['span'] == {'start': 0, 'end': 0} and 'is gone' in d['message'] for d in removed), removed
        source.unlink()
        removed_file = diagnostics(run('check'), 'CN4501')
        assert len(removed_file) == 4, removed_file
        assert all(d['file'] == 'canoa.json' and d['span'] == {'start': 0, 'end': 0} for d in removed_file), removed_file
        source.write_text(STRING, encoding='utf-8')
        run('sync')

        sentinels = {'.canoa/api/rust.txt': b'custom API header\nkeep me\n',
                     '.canoa/api/unknown.txt': b'unknown API\n',
                     '.canoa/notes.txt': b'user notes\n',
                     '.canoa/maps/custom.map': b'user map\n',
                     '.canoa/check/sentinel': b'user check\n',
                     '.canoa/types/custom.keep': b'user type file\n'}
        for path, content in sentinels.items():
            file = root / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(content)
        kept = {path: (root / path).stat().st_mtime_ns for path in sentinels}
        manifest({target: targets[target] for target in ['ts', 'swift']})
        pruned = run('sync')
        assert pruned[-1]['removed'] == 1, pruned
        assert not (root / '.canoa/api/kotlin.txt').exists()
        for path, content in sentinels.items():
            file = root / path
            assert file.read_bytes() == content and file.stat().st_mtime_ns == kept[path], path
        clean_check()
        assert not (root / 'generated').exists()
        print('Sync: four API baselines, read-only checks, stable writes, signature/UTF-8/removal diagnostics and owned-file preservation passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    args = parser.parse_args()
    check(args.binary.resolve())
