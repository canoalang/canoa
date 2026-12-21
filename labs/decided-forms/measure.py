#!/usr/bin/env python3
"""C-12 and C-13 of ROAD (M2): each decided form against the other option, on the output of the compiler.

C-12 builds c12/main.cn, then edits the TypeScript and Kotlin output into the bare form of `Result`.
C-13 builds 400 exported record types, then removes each derived function that no code of the module names.
"""
import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
CONFIG = {'src': '.', 'targets': {'ts': {'platform': 'node', 'out': 'o/ts'}, 'rust': {'out': 'o/rust'},
                                  'swift': {'module': 'Gap', 'out': 'o/swift'},
                                  'kotlin': {'package': 'gap', 'platform': 'jvm', 'out': 'o/kotlin'}}}
TSCONFIG = {'compilerOptions': {
    'target': 'es2025', 'lib': ['es2025'], 'moduleResolution': 'nodenext', 'module': 'nodenext', 'noEmit': True,
    'allowImportingTsExtensions': True, 'types': ['node'], 'declaration': True, 'strict': True, 'noUncheckedIndexedAccess': True,
    'exactOptionalPropertyTypes': True, 'erasableSyntaxOnly': True, 'verbatimModuleSyntax': True,
    'isolatedDeclarations': True, 'noImplicitReturns': True}}
LAUNCH = 'package launch\n\nfun main(args: Array<String>) { kotlin.system.exitProcess(gap.main.cnMain(args)) }\n'

# C-13


def c13_source(records=400):
    """`records` exported record types of six fields; each has one function that copies a value and changes it."""
    lines = []
    for i in range(1, records + 1):
        lines.append(f'export type R{i} = {{ id: int, name: string, email: string, tags: string[], score: int, '
                     'active: bool }')
        lines.append(f'export fn f{i}(r: R{i}): R{i} {{ let c = r; c.score += {i}; return c }}')
    lines.append('export fn main() {\n  const r = f1({ id: 1, name: "a", email: "b", tags: [], score: 0, '
                 'active: true })\n  print(r.score)\n}')
    return '\n'.join(lines) + '\n'


DERIVED = re.compile(r'\b(?:fn|func|function|fun)\s+(?:<[^>]*>\s*)?(cn_(?:copy|eq|show|inner|cmp)_\w+)')
# The Rust trait and the Swift protocol that a derived function serves.
CONFORMANCE = re.compile(r'^(?:impl cn_rt::Cn\w+ for \w+|extension \w+: Cn\w+) \{\n(?:    .*\n)*?\}\n', re.M)
NAME = re.compile(r'\bcn_\w+')
# Each declaration starts with a comment that names its source line.
BLOCK = re.compile(r'\n\n(?=// [^\n]*\.(?:cn|canoa):\d)')


def strip(text):
    """The other option of C-13: the text with no derived function that no other code of the module names."""
    return strip_files({'': text})['']


def strip_files(texts, conformances=True):
    """Each text with no derived function that no code of `texts` names. With `conformances`, also the Rust
    traits and Swift protocols of derived functions and the derived equality of Rust, for a program that never
    compares or prints the types; without it, a lower bound for an app that may."""
    if conformances:
        texts = {name: CONFORMANCE.sub('', text).replace('#[derive(Clone, PartialEq)]', '#[derive(Clone)]')
                 for name, text in texts.items()}
    blocks = {name: BLOCK.split(text) for name, text in texts.items()}
    while True:
        total = Counter(word for parts in blocks.values() for part in parts for word in NAME.findall(part))
        kept = {name: [part for part in parts if not dead(part, total)] for name, parts in blocks.items()}
        if kept == blocks:
            return {name: '\n\n'.join(parts) for name, parts in blocks.items()}
        blocks = kept


def dead(block, total):
    found = DERIVED.search('\n'.join(block.split('\n')[:3]))
    return bool(found) and Counter(NAME.findall(block))[found[1]] == total[found[1]]


# C-12

TS_BARE = [
    ('import {', 'class CnErr { error: string; constructor(error: string) { this.error = error; } }\nimport {'),
    ('function digit(c: number): CnResult<number, string> {', 'function digit(c: number): number | CnErr {'),
    ('return { kind: "Ok", value: cn_t4 };', 'return cn_t4;'),
    ('return { kind: "Err", error: cn_t5 };', 'return new CnErr(cn_t5);'),
    ('function sum(codes: number[]): CnResult<number, string> {', 'function sum(codes: number[]): number | CnErr {'),
    ('const cn_t6: CnResult<number, string> = digit(cn_t5);', 'const cn_t6: number | CnErr = digit(cn_t5);'),
    ('if ((cn_t6 as CnResult<number, string>).kind === "Err") {\n'
     '      return { kind: "Err", error: (cn_t6 as unknown as Extract<CnResult<number, string>, '
     '{ readonly kind: "Err" }>).error };',
     'if (cn_t6 instanceof CnErr) {\n      return cn_t6;'),
    ('(cn_t6 as unknown as Extract<CnResult<number, string>, { readonly kind: "Ok" }>).value;', 'cn_t6;'),
    ('return { kind: "Ok", value: cn_t9 };', 'return cn_t9;'),
    ('const cn_t10: CnResult<number, string> = sum(codes);', 'const cn_t10: number | CnErr = sum(codes);'),
    ('cn_resultOk(cn_t10);', 'cn_t10 instanceof CnErr ? undefined : cn_t10;'),
]
KOTLIN_BARE = [
    ('return Result.Ok<Long, String>(cn_t4)', 'return Result.OkLong<Long, String>(cn_t4)'),
    ('(cn_t3 as Result.Ok<Long, String>).value', '(cn_t3 as Result.OkLong<Long, String>).value'),
    ('return Result.Ok<Long, String>(cn_t6)', 'return Result.OkLong<Long, String>(cn_t6)'),
    ('cnResultOk(cn_t7)', '(cn_t7 as? Result.OkLong<Long, String>)?.value'),
]
# One `Ok` class for each primitive payload type: an `Ok` of an `int` holds a `Long`, not a box.
KOTLIN_RUNTIME = [('    class Ok<T, E>(@JvmField var value: T) : Result<T, E>\n',
                   '    class Ok<T, E>(@JvmField var value: T) : Result<T, E>\n'
                   '    class OkLong<T, E>(@JvmField var value: Long) : Result<T, E>\n')]


def edit(text, pairs):
    for old, new in pairs:
        if text.count(old) != 1:
            raise ValueError(f'the output holds {text.count(old)} copies of {old!r}')
        text = text.replace(old, new)
    return text


# Runs


def run(command, cwd, env=None):
    start = time.perf_counter()
    done = subprocess.run(command, cwd=cwd, env=env, capture_output=True, text=True)
    took = time.perf_counter() - start
    if done.returncode != 0:
        raise RuntimeError(f'{" ".join(map(str, command))} in {cwd}: status {done.returncode}\n'
                           f'{done.stdout[-2000:]}{done.stderr[-2000:]}')
    return took, done.stdout


def best(repeat, command, cwd, env=None):
    return min(run(command, cwd, env)[0] for _ in range(repeat))


def build(canoa, folder, source):
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    (folder / 'canoa.json').write_text(json.dumps(CONFIG))
    (folder / 'main.cn').write_text(source)
    run([canoa, 'build'], folder)
    return folder / 'o'


def variant(out, target, name, change):
    """A copy of the output of `target` with `change` applied to each file that it names."""
    folder = out.parent / 'variants' / target / name
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(out / target, folder)
    for file, pairs in change.items():
        path = folder / file
        path.write_text(pairs(path.read_text()) if callable(pairs) else edit(path.read_text(), pairs))
    return folder


def kotlin_build(folder, tools, sources):
    classpath = tools['coroutines']
    return [tools['kotlinc'], '-cp', classpath, '-d', str(folder / 'build'), *sources]


def c13(canoa, work, tools, repeat):
    out = build(canoa, work / 'c13', c13_source())
    files = {'ts': 'main.cn.ts', 'rust': 'main.cn.rs', 'swift': 'main.cn.swift', 'kotlin': 'main.kt'}
    rows = []
    for target, file in files.items():
        folders = {name: variant(out, target, name, change) for name, change in
                   (('decided', {}), ('used-only', {file: strip}))}
        sizes = {name: (folder / file).stat().st_size for name, folder in folders.items()}
        commands = {}
        if target == 'ts' and tools.get('ts_modules'):
            for folder in folders.values():
                (folder / 'tsconfig.json').write_text(json.dumps({**TSCONFIG, 'include': ['*.ts']}))
                (folder / 'package.json').write_text('{"type": "module"}\n')
                (folder / 'node_modules').symlink_to(tools['ts_modules'])
            commands['tsc'] = lambda f: [tools['node'], Path(tools['ts_modules'], 'tsc-newest/bin/tsc'), '-p', '.']
        if target == 'rust':
            for level in ('0', '3'):
                commands[f'rustc -C opt-level={level}'] = lambda f, level=level: [
                    'rustc', '--edition', '2024', '--crate-type', 'lib', '-C', f'opt-level={level}', 'cn_root.rs',
                    '--out-dir', 'build']
        if target == 'swift':
            for level in ('-Onone', '-O'):
                commands[f'swiftc {level}'] = lambda f, level=level: [
                    'swiftc', '-parse-as-library', '-module-name', 'Gap', '-wmo', level, '-c',
                    'main.cn.swift', 'cn_rec.swift', 'cn_rt.swift', '-o', 'build.o']
        if target == 'kotlin' and tools.get('kotlinc'):
            commands['kotlinc'] = lambda f: kotlin_build(f, tools, ['main.kt', 'cn_rt.kt'])
        for label, command in commands.items():
            seconds = {name: best(repeat, command(folder), folder) for name, folder in folders.items()}
            rows.append({'target': target, 'step': label, 'decided': seconds['decided'],
                         'usedOnly': seconds['used-only'], 'ratio': seconds['decided'] / seconds['used-only']})
        rows.append({'target': target, 'step': 'bytes of main', 'decided': sizes['decided'],
                     'usedOnly': sizes['used-only'], 'ratio': sizes['decided'] / sizes['used-only']})
    return rows


def app_rows(canoa, work, app):
    """The bytes of the modules of a real project, and of the same modules with no derived function that no code
    names. Its types may be compared or printed, so the Rust traits and Swift protocols stay: a lower bound."""
    app = Path(app).resolve()
    config = json.loads((app / 'canoa.json').read_text())
    folder = work / 'apps' / app.name
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(app / config['src'], folder / config['src'])
    for target, settings in config['targets'].items():
        settings['out'] = f'o/{target}'
    (folder / 'canoa.json').write_text(json.dumps(config))
    run([canoa, 'build'], folder)
    rows = []
    for target in config['targets']:
        out = folder / 'o' / target
        texts = {path: path.read_text() for path in sorted(out.rglob('*')) if path.is_file()
                 and path.suffix in ('.ts', '.rs', '.swift', '.kt')
                 and not path.name.startswith(('cn_rt', 'cn_root', 'cn_rec'))}
        stripped = strip_files(texts, conformances=False)
        decided = sum(len(text.encode()) for text in texts.values())
        used = sum(len(text.encode()) for text in stripped.values())
        rows.append({'app': app.name, 'target': target, 'step': 'bytes of the modules', 'decided': decided,
                     'usedOnly': used, 'ratio': decided / used})
    return rows


def c12(canoa, work, tools, repeat):
    out = build(canoa, work / 'c12', (HERE / 'c12/main.cn').read_text())
    rows = []
    ts = {name: variant(out, 'ts', name, change) for name, change in
          (('decided', {}), ('bare', {'main.cn.ts': TS_BARE}))}
    for folder in ts.values():
        (folder / 'entry.ts').write_text('import { cn_main } from "./main.cn.ts";\ncn_main();\n')
    runners = {'node': [tools['node'], 'entry.ts'],
               'node, callee not inlined': [tools['node'], '--max-inlined-bytecode-size=0', 'entry.ts']}
    if tools.get('bun'):
        runners['bun'] = [tools['bun'], 'entry.ts']
    for label, command in runners.items():
        rows.append(c12_row('ts', label, {name: nanoseconds(repeat, command, folder) for name, folder in ts.items()}))
    if tools.get('kotlinc'):
        kt = {name: variant(out, 'kotlin', name, change) for name, change in
              (('decided', {}), ('bare', {'main.kt': KOTLIN_BARE, 'cn_rt.kt': KOTLIN_RUNTIME}))}
        for folder in kt.values():
            (folder / 'launch.kt').write_text(LAUNCH)
            run(kotlin_build(folder, tools, ['main.kt', 'cn_rt.kt', 'launch.kt']), folder)
        classpath = os.pathsep.join(['build', tools['stdlib'], tools['coroutines']])
        java = {'jvm': [tools['java'], '-cp', classpath, 'launch.LaunchKt'],
                'jvm, callee not inlined': [tools['java'], '-XX:CompileCommand=quiet',
                                            '-XX:CompileCommand=dontinline,gap.main.CnFile::digit',
                                            '-cp', classpath, 'launch.LaunchKt']}
        for label, command in java.items():
            rows.append(c12_row('kotlin', label,
                                {name: nanoseconds(repeat, command, folder) for name, folder in kt.items()}))
    return rows


def nanoseconds(repeat, command, folder):
    """The best time of one call of `digit` in nanoseconds: the program prints its best time of 100,000 calls."""
    lines = [run(command, folder)[1].split() for _ in range(repeat)]
    checks = {line[0] for line in lines}
    if len(checks) != 1:
        raise RuntimeError(f'the runs in {folder} disagree: {checks}')
    return min(float(line[1]) for line in lines) * 1e6 / 100_000


def c12_row(target, runner, ns):
    return {'target': target, 'runner': runner, 'decided': ns['decided'], 'bare': ns['bare'],
            'ratio': ns['decided'] / ns['bare']}


def tools_from(args):
    lib = Path(args.kotlin_lib) if args.kotlin_lib else None
    return {'node': shutil.which('node'), 'bun': shutil.which('bun'), 'java': shutil.which('java'),
            'ts_modules': args.ts_modules and str(Path(args.ts_modules).resolve()),
            'kotlinc': lib and str(lib.parent / 'bin/kotlinc'), 'stdlib': lib and str(lib / 'kotlin-stdlib.jar'),
            'coroutines': lib and str(lib / 'kotlinx-coroutines-core-jvm.jar')}


def versions(tools):
    def first(command):
        try:
            done = subprocess.run(command, capture_output=True, text=True)
            return (done.stdout or done.stderr).strip().splitlines()[0]
        except (OSError, IndexError):
            return None
    found = {'host': f'{platform.system()} {platform.machine()}, {os.cpu_count()} cores', 'node': first(['node', '--version']),
             'bun': tools['bun'] and first([tools['bun'], '--version']), 'rustc': first(['rustc', '--version']),
             'swiftc': first(['swiftc', '--version']), 'java': first([tools['java'], '-version'])}
    if tools['kotlinc']:
        found['kotlinc'] = first([tools['kotlinc'], '-version'])
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--canoa', required=True, help='the canoa binary')
    parser.add_argument('--work', default=str(HERE / 'target'), help='the build folder')
    parser.add_argument('--kotlin-lib', help='the lib folder of kotlinc')
    parser.add_argument('--ts-modules', help='a node_modules folder with tsc-newest and @types/node')
    parser.add_argument('--repeat', type=int, default=3)
    parser.add_argument('--only', choices=['c12', 'c13'])
    parser.add_argument('--app', action='append', default=[], help='a Canoa project for the bytes of C-13')
    parser.add_argument('--out', default=str(HERE / 'results'))
    args = parser.parse_args()
    tools = tools_from(args)
    work, out = Path(args.work).resolve(), Path(args.out)
    out.mkdir(exist_ok=True)
    canoa = str(Path(args.canoa).resolve())
    for name, measure in (('c12', c12), ('c13', c13)):
        if args.only in (None, name):
            report = {'versions': versions(tools), 'repeat': args.repeat, 'rows': measure(canoa, work, tools,
                                                                                            args.repeat)}
            if name == 'c13':
                report['apps'] = [row for app in args.app for row in app_rows(canoa, work, app)]
            (out / f'{name}.json').write_text(json.dumps(report, indent=2) + '\n')
            for row in report['rows'] + report.get('apps', []):
                print(name, json.dumps(row))
    return 0


if __name__ == '__main__':
    sys.exit(main())
