#!/usr/bin/env python3
"""Black-box compiler service protocol, emitted JavaScript and update recovery."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from bench_lsp import Client

SOURCE = 'export fn greet(name: string): string { return `hello ${name}` }\n'
MANIFEST = {'name': 'test', 'src': 'src', 'targets': {'ts': {'platform': 'browser', 'out': '.'}}}


def run(binary, node):
    with tempfile.TemporaryDirectory(prefix='canoa service café-') as directory:
        root = Path(directory).resolve()  # The service answers with real paths.
        (root / 'src').mkdir()
        manifest = root / 'canoa.json'
        manifest.write_text(json.dumps(MANIFEST), encoding='utf-8')
        source = root / 'src/greet.cn'
        source.write_text(SOURCE, encoding='utf-8')
        sibling = root / 'src/sibling.canoa'
        client = Client(binary, ('service', '--stdio'), cwd=root)
        identifier = 0

        def request(method, params=None, error=None):
            nonlocal identifier
            identifier += 1
            client.send({'id': identifier, 'method': method, **({'params': params} if params is not None else {})})
            unexpected = []
            def matches(message):
                if message.get('id') != identifier:
                    unexpected.append(message)
                return message.get('id') == identifier
            _, message = client.wait(matches)
            assert unexpected == [], unexpected
            if error is not None:
                assert message.get('error', {}).get('code') == error, message
                return message
            assert 'error' not in message, message
            return message['result']

        def transform(path=source, platform='browser', mode='debug'):
            return request('transform', {'path': path.as_posix(), 'platform': platform, 'mode': mode})

        def update(path, text):
            if text is None:
                path.unlink(missing_ok=True)
            else:
                path.write_text(text, encoding='utf-8')
            return request('update', {'path': path.as_posix(), 'text': text})

        def execute(code, runtime, expected):
            (root / 'runtime.mjs').write_text(runtime, encoding='utf-8')
            code = code.replace('"virtual:canoa/runtime"', '"./runtime.mjs"').replace("'virtual:canoa/runtime'", "'./runtime.mjs'")
            (root / 'greet.mjs').write_text(code, encoding='utf-8')
            (root / 'entry.mjs').write_text('import { greet } from "./greet.mjs"; console.log(greet("Ada"));\n', encoding='utf-8')
            result = subprocess.run([node, root / 'entry.mjs'], cwd=root, capture_output=True, text=True, timeout=20)
            assert result.returncode == 0 and result.stdout == expected, (result.stdout, result.stderr)

        try:
            project = request('project', {})
            assert project['root'] == root.as_posix(), project
            assert project['packages'][0]['src'] == (root / 'src').as_posix(), project
            assert project['serverPlatform'] == 'node' and project['optimize'] == [], project
            assert project['diagnostics'] == [], project
            healthy = transform()
            assert isinstance(healthy['code'], str) and healthy['diagnostics'] == [], healthy
            assert healthy['map']['version'] == 3 and healthy['map']['sources'] == ['greet.cn'], healthy['map']
            assert healthy['map']['sourcesContent'] == [source.read_bytes().decode('utf-8')], healthy['map']
            runtime = request('runtime', {'platform': 'browser', 'mode': 'debug'})['code']
            assert isinstance(runtime, str) and 'cn_print' in runtime
            execute(healthy['code'], runtime, 'hello Ada\n')
            commented_source = '// ordinary leading comment\n' + SOURCE
            assert update(source, commented_source)['changed'] == []
            commented = transform()
            assert commented['code'] == healthy['code'], 'A leading comment changed executable JavaScript'
            assert commented['map']['sourcesContent'] == [commented_source]
            assert commented['map']['mappings'] != healthy['map']['mappings'], 'Comment edit retained stale source lines'
            assert update(source, SOURCE)['changed'] == []
            restored = transform()
            assert restored['code'] == healthy['code']
            assert restored['map']['sourcesContent'] == [SOURCE]
            assert restored['map']['mappings'] == healthy['map']['mappings']
            mirror = root / '.canoa/types'
            assert list(mirror.rglob('greet.d.cn.ts')), 'The service did not generate its TypeScript mirror'
            before = {path: path.read_bytes() for path in mirror.rglob('*') if path.is_file()}
            bad = 'export fn bad(): int { return "wrong" }\n'
            update(sibling, bad)
            assert isinstance(transform()['code'], str), 'An unrelated erroneous module blocked a healthy transform'
            broken = transform(sibling)
            assert broken['code'] is None and broken['map'] is None and broken['diagnostics'], broken
            assert {path: path.read_bytes() for path in mirror.rglob('*') if path.is_file()} == before, 'An erroneous build replaced the last good mirror'
            assert request('project', {})['diagnostics'], 'Project omitted the sibling diagnostic'
            changed = update(sibling, 'export fn bad(): int { return 1 }\n')['changed']
            assert sibling.as_posix() in changed, changed
            assert transform(sibling)['diagnostics'] == []
            changed_source = SOURCE.replace('hello', 'hi')
            changed = update(source, changed_source)['changed']
            assert source.as_posix() in changed, changed
            assert transform()['code'] != healthy['code']
            assert update(source, changed_source)['changed'] == []
            removed = update(sibling, None)['changed']
            assert sibling.as_posix() in removed, removed
            request('transform', {'path': sibling.as_posix(), 'platform': 'browser', 'mode': 'debug'}, error=-32602)
            assert request('update', {'path': (root / 'outside.txt').as_posix(), 'text': 'ignored'})['changed'] == []
            # Notifications, including shutdown/update, are ignored without mutation.
            client.send({'method': 'unknown', 'params': {}})
            client.send({'method': 'shutdown'})
            client.send({'method': 'update', 'params': {'path': source.as_posix(), 'text': bad}})
            assert isinstance(transform()['code'], str)
            request('unknown', {}, error=-32601)
            request('project', {'unexpected': True}, error=-32602)
            request('transform', {'path': 'relative.cn', 'platform': 'browser', 'mode': 'debug'}, error=-32602)
            request('runtime', {'platform': 'wrong', 'mode': 'debug'}, error=-32602)
            request('runtime', {'platform': 'browser', 'mode': 'wrong'}, error=-32602)
            request('update', {'path': source.as_posix(), 'text': 1}, error=-32602)
            for platform in ('browser', 'node', 'bun', 'deno'):
                for mode in ('debug', 'release'):
                    module = transform(platform=platform, mode=mode)['code']
                    runtime = request('runtime', {'platform': platform, 'mode': mode})['code']
                    assert isinstance(module, str) and isinstance(runtime, str)
                    execute(module, runtime, 'hi Ada\n')
            assert update(manifest, '{')['changed'] == []
            invalid = request('project', {})
            assert invalid['packages'] == [] and invalid['diagnostics'], invalid
            request('transform', {'path': source.as_posix(), 'platform': 'browser', 'mode': 'debug'}, error=-32001)
            update(manifest, json.dumps(MANIFEST))
            assert request('project', {})['diagnostics'] == []
            assert isinstance(transform()['code'], str)
            # Framing/JSON errors do not destroy the service session.
            for raw, expected in [(b'{', -32700), (b'{"jsonrpc":"2.0","id":7}', -32600)]:
                client.process.stdin.write(f'Content-Length: {len(raw)}\r\n\r\n'.encode() + raw)
                client.process.stdin.flush()
                _, message = client.wait(lambda message: message.get('id') is None)
                assert message.get('error', {}).get('code') == expected, message
            request('shutdown')
            assert client.process.wait(timeout=5) == 0
        finally:
            client.close()
        # A valid non-TypeScript project reports the prescribed error and exits cleanly.
        manifest.write_text('{"src":"src","targets":{"rust":{}}}', encoding='utf-8')
        client = Client(binary, ('service', '--stdio'), cwd=root)
        try:
            request('project', {}, error=-32002)
            request('runtime', {'platform': 'node', 'mode': 'debug'}, error=-32002)
            request('shutdown')
            assert client.process.wait(timeout=5) == 0
        finally:
            client.close()
        print('Compiler service: protocol, JavaScript runtime, source maps, mirror, updates and recovery passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default=shutil.which('node'), help='Node.js for emitted JavaScript execution')
    args = parser.parse_args()
    if not args.node:
        parser.error('provide --node to verify emitted JavaScript and runtime')
    run(args.binary.resolve(), args.node)
