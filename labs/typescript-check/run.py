#!/usr/bin/env python3
"""Lab L4: the TypeScript stage of `canoa check`, and the editor API of `tsc`, on each version that is given."""
import argparse
import json
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(REPO / 'ci'))
from engine import Engine
from test_foreign import APP, TYPES

CONFIG = {'compilerOptions': {'target': 'es2025', 'module': 'esnext', 'moduleResolution': 'bundler', 'strict': True, 'noEmit': True,
                              'allowImportingTsExtensions': True, 'lib': ['es2025', 'dom', 'dom.iterable'], 'types': []}, 'include': ['src']}
RAW = '\nts```\nexport function label(): string { return document.title; }\n```\n'
# A written Canoa type, for each rule of interop 6.4.
CONVERSIONS = ['int', 'float', 'bool', 'string', 'char', 'Bytes', 'int?', 'int[]', 'Map<string, int>', 'Set<string>', '[int, string]', 'P', 'E', 'Error', '(n: int) => int']


def project(root, compiler, files):
    package = root / 'node_modules/nuclo'
    package.mkdir(parents=True)
    (package / 'package.json').write_text('{"name":"nuclo","type":"module","types":"./index.d.ts"}')
    (package / 'index.d.ts').write_text(TYPES)
    (root / 'node_modules/typescript').symlink_to(compiler, target_is_directory=True)
    (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"browser"}}}')
    (root / 'tsconfig.json').write_text(json.dumps(CONFIG))
    for name, text in files.items():
        (root / 'src').mkdir(exist_ok=True)
        (root / 'src' / name).write_text(text)


def canoa(binary, root, *flags):
    start = time.perf_counter()
    result = subprocess.run([binary, 'check', '--message-format=json', *flags], cwd=root, text=True, capture_output=True, timeout=120)
    took = time.perf_counter() - start
    assert result.returncode in (0, 1), result.stdout + result.stderr
    messages = [json.loads(line) for line in result.stdout.splitlines()]
    return took, [m for m in messages if m['type'] == 'diagnostic' and m['severity'] == 'error']


def rejections(binary, compiler):
    """The conversions of an `any` and of an `unknown` that `tsc` rejects at the Canoa binding."""
    head = 'type P = { x: int }\nenum E { A(x: int), B }\n'
    table = {}
    for source in ['any', 'unknown']:
        for type_ in CONVERSIONS:
            with tempfile.TemporaryDirectory(prefix='canoa-l4-') as folder:
                text = f'import {{ value }} from "ts:./lib.ts"\n{head}export fn main() {{\n  const it: {type_} = value()\n  consume(it)\n}}\nfn consume(it: {type_}) {{ }}\n'
                project(Path(folder), compiler, {'main.cn': text, 'lib.ts': f'export declare function value(): {source};\n'})
                errors = canoa(binary, folder)[1]
            assert all(e['code'] == 'CN4601' for e in errors), errors
            table[f'{source} -> {type_}'] = sorted({(e['code'], e['message'].split(':')[0], e['start']['line']) for e in errors})
    return table


def page_times(binary, compiler, modules, runs):
    files = {'app.cn': APP + RAW}
    files |= {f'page{n}.cn': APP.replace('export fn main', f'export fn page{n}') for n in range(1, modules)}
    with tempfile.TemporaryDirectory(prefix='canoa-l4-') as folder:
        root = Path(folder)
        project(root, compiler, files)
        assert not canoa(binary, root)[1]
        times = []
        for n in range(runs):
            (root / 'src/app.cn').write_text(APP + RAW + f'// edit {n}\n')
            times.append(canoa(binary, root)[0])
        return {'modules': modules, 'lines': sum(text.count('\n') for text in files.values()),
                'median_ms': round(statistics.median(times) * 1000), 'max_ms': round(max(times) * 1000)}


def engine(binary, compiler):
    """Hover in raw text and in generated code, completion, and an edit, with the time of each."""
    native = next(Path(compiler).resolve().parent.glob('@typescript/typescript-*/lib/tsc'))
    with tempfile.TemporaryDirectory(prefix='canoa-l4-') as folder:
        root = Path(folder).resolve()
        project(root, compiler, {'app.cn': APP + RAW})
        assert not canoa(binary, root)[1]
        file = root / '.canoa/check/ts/src/app.cn.ts'
        text = file.read_text()

        def at(word, inside):
            return len(text[:text.index(word) + inside].encode('utf-16-le')) // 2

        def timed(work):
            start = time.perf_counter()
            value = work()
            return value, round((time.perf_counter() - start) * 1000, 1)

        client, start = timed(lambda: Engine(str(native), str(root)))
        raw, raw_ms = timed(lambda: client.hover(str(file), at('document.title', 10)))
        member, member_ms = timed(lambda: client.hover(str(file), at('render(', 1)))
        found, completion_ms = timed(lambda: client.completion(str(file), at('document.title', 9)))
        file.write_text(text.replace('document.title', 'document.URL'))
        _, changed_ms = timed(lambda: client.changed(str(file), file.read_text()))
        after = client.hover(str(file), at('document.title', 10))
        client.stop()
    names = [entry['name'] for entry in found['entries']]
    assert raw['type'] == 'string' and raw['name'] == 'title' and 'title' in names and after['name'] == 'URL', (raw, after)
    return {'wire': client.wire, 'raw hover': raw['name'] + ': ' + raw['type'], 'library hover': member['name'] + ': ' + member['type'],
            'completions': len(names), 'start_ms': start, 'raw_hover_ms': raw_ms, 'hover_ms': member_ms, 'completion_ms': completion_ms, 'changed_ms': changed_ms}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('compilers', type=Path, nargs='+', help='folders of `typescript` packages')
    parser.add_argument('--runs', type=int, default=20)
    args = parser.parse_args()
    binary = str(args.binary.resolve())
    report = {'host': f'{platform.system()} {platform.machine()}', 'client_lines': len((HERE / 'engine.py').read_text().splitlines()), 'versions': {}}
    for compiler in args.compilers:
        version = json.loads((compiler / 'package.json').read_text())['version']
        table = rejections(binary, compiler.resolve())
        report['versions'][version] = {
            'accepted': [name for name, errors in table.items() if not errors],
            'rejections': table,
            'pages': [page_times(binary, compiler.resolve(), modules, args.runs) for modules in [1, 20]],
            'engine': engine(binary, compiler.resolve()) if int(version.split('.')[0]) >= 7 else None,
        }
    print(json.dumps(report, indent=1))
