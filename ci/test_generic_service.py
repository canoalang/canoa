#!/usr/bin/env python3
"""Execute typed function and state fixtures as service-produced JavaScript in Node and Bun."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from bench_lsp import Client

REPO = Path(__file__).resolve().parents[1]
FIXTURE = REPO / 'tests/conformance/run/functions/generic-functions'
IMPORT = re.compile(r'(\b(?:from|import)\s*)([\'"])([^\'"]+)\2')


def javascript_imports(code, modules):
    def replace(match):
        prefix, quote, name = match.groups()
        if name in ('virtual:canoa/runtime', './cn_rt.ts', '../cn_rt.ts'):
            target = './runtime.mjs'
        else:
            assert name in modules, f'Unexpected generated import: {name}'
            target = modules[name]
        return f'{prefix}{quote}{target}{quote}'
    return IMPORT.sub(replace, code)


def run(binary, node, bun, fixture=FIXTURE):
    sources = sorted(path for path in fixture.iterdir() if path.suffix in ('.cn', '.canoa'))
    assert sources and len({path.stem for path in sources}) == len(sources)
    expected = (fixture / 'expected.txt').read_text(encoding='utf-8')
    entry_source = next(source for source in sources if source.stem == 'main')
    modules = {f'./{name}': f'./{source.stem}.mjs' for source in sources
               for name in (source.stem, source.name, source.name + '.ts')}
    with tempfile.TemporaryDirectory(prefix='canoa-generic-service-') as folder:
        root = Path(folder).resolve()  # The service takes real paths.
        (root / 'src').mkdir()
        for source in sources:
            shutil.copyfile(source, root / 'src' / source.name)
        (root / 'canoa.json').write_text(json.dumps({
            'src': 'src', 'main': entry_source.name, 'targets': {'ts': {'platform': 'browser', 'out': '.'}},
        }), encoding='utf-8')
        client = Client(binary, ('service', '--stdio'), cwd=root)
        identifier = 0

        def request(method, params=None):
            nonlocal identifier
            identifier += 1
            client.send({'id': identifier, 'method': method, 'params': params or {}})
            unexpected = []
            def matches(message):
                if message.get('id') != identifier:
                    unexpected.append(message)
                return message.get('id') == identifier
            _, reply = client.wait(matches)
            assert not unexpected, unexpected
            assert 'error' not in reply, reply
            result = reply['result']
            if isinstance(result, dict):
                assert not result.get('diagnostics'), result
            return result

        try:
            request('project')
            executions = 0
            for platform in ('browser', 'node', 'bun', 'deno'):
                for mode in ('debug', 'release'):
                    output = root / f'{platform}-{mode}'
                    output.mkdir()
                    options = {'platform': platform, 'mode': mode}
                    runtime = request('runtime', options)
                    assert isinstance(runtime['code'], str), runtime
                    (output / 'runtime.mjs').write_text(runtime['code'], encoding='utf-8')
                    for source in sources:
                        transformed = request('transform', {
                            **options, 'path': (root / 'src' / source.name).as_posix(),
                        })
                        assert isinstance(transformed['code'], str), transformed
                        assert transformed['map']['version'] == 3, transformed['map']
                        assert transformed['map']['sourcesContent'] == [
                            source.read_bytes().decode('utf-8')], transformed['map']
                        code = javascript_imports(transformed['code'], modules)
                        (output / f'{source.stem}.mjs').write_text(code, encoding='utf-8')
                    (output / 'entry.mjs').write_text(
                        'import { cn_main } from "./main.mjs";\nawait cn_main();\n', encoding='utf-8')
                    syntax_errors = []
                    for module in sorted(output.glob('*.mjs')):
                        parsed = subprocess.run([node, '--check', module], cwd=output,
                                                capture_output=True, text=True, timeout=30)
                        if parsed.returncode:
                            syntax_errors.append(f'{module.name}: {parsed.stdout}{parsed.stderr}')
                    assert not syntax_errors, (f'{platform}/{mode}: JavaScript syntax leaked\n'
                                               + '\n'.join(syntax_errors))
                    for engine, executable in [('node', node), ('bun', bun)]:
                        result = subprocess.run([executable, output / 'entry.mjs'], cwd=output,
                                                capture_output=True, text=True, timeout=30)
                        assert result.returncode == 0, (
                            f'{platform}/{mode}/{engine}: status {result.returncode}\n'
                            f'{result.stdout}{result.stderr}')
                        assert result.stdout == expected, (
                            f'{platform}/{mode}/{engine}: expected {expected!r}, got {result.stdout!r}\n'
                            f'{result.stderr}')
                        executions += 1
            request('shutdown')
            assert client.process.wait(timeout=5) == 0
        finally:
            client.close()
    print(f'Service {fixture.name}: {len(sources)} modules, four platforms, debug/release, '
          f'Node and Bun; {executions} JavaScript executions passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default=shutil.which('node'))
    parser.add_argument('--bun', default=shutil.which('bun'))
    args = parser.parse_args()
    if not args.node or not args.bun:
        parser.error('provide both --node and --bun to verify the JavaScript engines')
    for fixture in (FIXTURE, REPO / 'tests/conformance/run/functions/local-lambdas',
                    REPO / 'tests/conformance/run/modules/private-state',
                    REPO / 'tests/conformance/run/types/generic-records',
                    REPO / 'tests/conformance/run/types/generic-import-names',
                    REPO / 'tests/conformance/run/types/generic-enums',
                    REPO / 'tests/conformance/run/errors/result-propagation',
                    REPO / 'tests/conformance/run/errors/result-void',
                    REPO / 'tests/conformance/run/errors/error-conversion',
                    REPO / 'tests/conformance/run/types/generic-display',
                    REPO / 'tests/conformance/run/errors/error-aggregate',
                    REPO / 'tests/conformance/run/text/characters'):
        run(args.binary.resolve(), args.node, args.bun, fixture)
