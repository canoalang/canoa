"""Collect L6 correctness and logical-copy observations; this does not evaluate the timing gate."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import zipfile

import workload_oracle

ROOT = Path(__file__).resolve().parents[2]
LAB = Path(__file__).resolve().parent
LEGACY = LAB.parent / 'ownership-model'
BUILD = ROOT / 'target/parameter-modes'
EVIDENCE = ROOT / 'target/ci-evidence'
PREFIX = 'l6-sem-'
ORIGINALS = {'reducer': '03-reducer', 'machine': '07-state-machine'}
PORTS = {'rust': ('rs', 'tree.rs', 'copy-modes.rs', 'workloads.rs'), 'swift': ('swift', 'tree.swift', 'copy-modes.swift', 'workloads.swift'),
         'kotlin': ('kt', 'Tree.kt', 'CopyModes.kt', 'Workloads.kt')}


def expected(shape, depth):
    values = range((1 << depth) - 1, (1 << (depth + 1)) - 1) if shape == 'tree' else [depth]
    digest = 0
    for value in values:
        digest = (digest * 31 + value) % 1_000_000_007
    count = 1 << depth if shape == 'tree' else 1
    return f'{shape} {count} {digest} {count}\n'.encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--kotlin-lib', type=Path, required=True,
                        help='pinned kotlinc lib folder or Gradle 9.8.1 lib folder')
    parser.add_argument('--node-stack-kib', type=int,
                        help='optional experimental Node stack capacity; the default launch is also recorded')
    parser.add_argument('--jvm-stack-kib', type=int,
                        help='optional experimental JVM stack capacity; the default launch is also recorded')
    args = parser.parse_args()
    if any(size is not None and size <= 0 for size in (args.node_stack_kib, args.jvm_stack_kib)):
        parser.error('stack capacities must be positive')
    BUILD.mkdir(parents=True, exist_ok=True)
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    profile = ('default' if args.node_stack_kib is None and args.jvm_stack_kib is None
               else f'node{args.node_stack_kib or "default"}-jvm{args.jvm_stack_kib or "default"}')
    prefix = f'{PREFIX}{profile}-'
    for path in EVIDENCE.glob(f'{prefix}*'):
        path.unlink()
    report = dict(task='M2-01', phase='semantic-and-workload-copy-baseline', profile=profile, taskComplete=False,
                  labGate='not-evaluated', host=platform.platform(), machine=platform.machine(),
                  logicalCpus=os.cpu_count(), kernel=platform.release(), image=os.environ.get('ImageOS'),
                  imageVersion=os.environ.get('ImageVersion'),
                  commands=[], cases=[], controls=[], sourceHashes={})
    environment = dict(os.environ, RUSTFLAGS='-D warnings')
    environment.pop('CARGO_ENCODED_RUSTFLAGS', None)

    def source(path):
        report['sourceHashes'][path.relative_to(ROOT).as_posix()] = hashlib.sha256(path.read_bytes()).hexdigest()
        return path

    def release_source(path, language):
        marker = {'rust': 'const TRACE: bool = true;', 'swift': 'let TRACE = true',
                  'kotlin': 'private const val TRACE = true', 'ts': 'const TRACE = true'}[language]
        content = source(path).read_text()
        if content.count(marker) != 1:
            raise RuntimeError(f'{language}: expected one trace constant')
        generated = EVIDENCE / f'{prefix}{language}-{path.stem}-release{path.suffix}'
        generated.write_text(content.replace(marker, marker.replace('true', 'false')))
        return source(generated)

    def port(language, case):
        extension, tree, copies, workloads = PORTS[language]
        if case in ('workloads-release', 'copies-release'):
            return release_source(LAB / 'src' / (workloads if case == 'workloads-release' else copies), language)
        return source(LEGACY / language / f'{ORIGINALS[case]}.{extension}' if case in ORIGINALS
                      else LAB / 'src' / dict(tree=tree, copies=copies, workloads=workloads)[case])

    def record(name, command):
        name = prefix + name.replace('.', '-')
        result = subprocess.run([sys.executable, str(ROOT / 'ci/record.py'), name, '--', *map(str, command)],
                                cwd=ROOT, env=environment, capture_output=True)
        path = EVIDENCE / f'{name}.metadata.json'
        if not path.is_file():
            raise RuntimeError(f'{name}: recorder failed: {result.stderr.decode(errors="replace")}')
        metadata = json.loads(path.read_text())
        report['sha'] = metadata['sha']
        report['commands'].append(dict(name=name, exit=metadata['exit'],
                                       metadata=f'target/ci-evidence/{name}.metadata.json'))
        stdout = (ROOT / metadata['stdout']).read_bytes()
        stderr = (ROOT / metadata['stderr']).read_bytes()
        print(f"{name}: exit {result.returncode}", flush=True)
        return result.returncode, stdout, stderr

    def checked(name, command, pattern=None):
        code, stdout, stderr = record(name, command)
        if code or (pattern and not re.search(pattern, (stdout + stderr).decode(errors='replace'))):
            raise RuntimeError(f'{name}: command failed or tool version differs; see its retained streams')
        return stdout

    def run_case(target, variant, case, command, golden):
        code, stdout, stderr = record(f'{target}-{variant}-{case}', command)
        ok = code == 0 and stdout == golden
        report['cases'].append(dict(target=target, variant=variant, case=case, ok=ok))
        if not ok:
            print(f'{target}/{variant}/{case}: output or exit differs', file=sys.stderr)

    def exercises(target, variant, programs):
        for case, stem in ORIGINALS.items():
            golden = source(LEGACY / f'programs/{stem}.expected.txt').read_bytes()
            source(LEGACY / f'programs/{stem}.canoa')
            run_case(target, variant, case, programs[case], golden)
        for shape, depths in [('tree', (0, 4, 16)), ('chain', (0, 10, 3000))]:
            for depth in depths:
                run_case(target, variant, f'{shape}-{depth}', programs['tree'] + [shape, str(depth)],
                         expected(shape, depth))

        for shape, depths in [('tree', (0, 4, 16)), ('chain', (0, 10, 3000))]:
            for depth in depths:
                shape_name, count, digest, _ = expected(shape, depth).decode().split()
                leaves = int(count)
                nodes = (1 << (depth + 1)) - 1 if shape == 'tree' else depth + 1
                for mode in ('reference', 'every', 'some', 'two', 'take'):
                    if mode in ('some', 'take'):
                        sites = nodes - 1
                        expanded = (sum(level * (1 << level) for level in range(depth + 1))
                                    if shape == 'tree' else depth * (depth + 1) // 2)
                    else:
                        sites = 0 if mode == 'two' and depth == 0 else leaves
                        expanded = sites
                    golden = f'{shape_name} {count} {digest} {sites} {expanded}\n'.encode()
                    run_case(target, variant, f'copies-{mode}-{shape}-{depth}',
                             programs['copies'] + [shape, str(depth), mode], golden)

        for shape, depths in [('tree', (0, 4, 16)), ('chain', (0, 10, 3000))]:
            for depth in depths:
                for mode in workload_oracle.MODES:
                    for n in (0, 1):
                        run_case(target, variant, f'release-{mode}-{shape}-{depth}-{n}',
                                 programs['copies-release'] + [shape, str(depth), mode, str(n)],
                                 workload_oracle.expected_e9(shape, depth, n))

        for case in ('workloads', 'workloads-release'):
            for workload in workload_oracle.WORKLOADS:
                for mode in workload_oracle.MODES:
                    for n in (0, 1):
                        run_case(target, variant, f'{case}-{workload}-{mode}-{n}',
                                 programs[case] + [workload, mode, str(n)],
                                 workload_oracle.expected(workload, mode, n, target, traced=case == 'workloads'))

    def workload_controls(engine, program):
        for workload, mode, control, message in [
            ('machine-cases', 'some', '--alias-control', b'machine input aliases result'),
            ('reducer-retained', 'some', '--shallow-control', b'reducer input aliases result'),
            ('reducer-retained', 'two', '--meta-control', b'reducer metadata aliases result'),
        ]:
            code, _, stderr = record(f'{engine}-{workload}-{control[2:]}', program + [workload, mode, '1', control])
            report['controls'].append(dict(engine=engine, kind=f'{workload}-{control[2:]}',
                                           ok=code != 0 and message in stderr))

    try:
        source(LAB / 'verify.py')
        source(LAB / 'workload_oracle.py')
        source(ROOT / 'ci/record.py')
        if platform.system() == 'Darwin':
            report['cpuModel'] = checked('cpu-model', ['sysctl', '-n', 'machdep.cpu.brand_string']).decode().strip()
        else:
            cpuinfo = Path('/proc/cpuinfo')
            report['cpuModel'] = next((line.partition(':')[2].strip()
                                       for line in cpuinfo.read_text().splitlines()
                                       if line.startswith('model name')), platform.processor()) if cpuinfo.exists() else platform.processor()
        checked('node-version', ['node', '--version'], r'^v26\.14\.0\s*$')
        checked('node-v8-options', ['node', '--v8-options'], r'--stack[-_]size')
        checked('bun-version', ['bun', '--version'], r'^1\.4\.')
        checked('swift-version', ['swiftc', '--version'], r'Swift version 6\.4\.2\b')
        checked('java-version', ['java', '-version'], r'version "25[.\"]')
        ts = BUILD / 'ts'
        (ts / 'legacy').mkdir(parents=True, exist_ok=True)
        (ts / 'src').mkdir(exist_ok=True)
        for name in ('03-reducer.ts', '07-state-machine.ts', 'cn_rt.ts', 'probe.ts'):
            shutil.copyfile(source(LEGACY / 'ts' / name), ts / 'legacy' / name)
        for name in ('tree.ts', 'copy-modes.ts', 'workloads.ts'):
            shutil.copyfile(source(LAB / 'src' / name), ts / 'src' / name)
        shutil.copyfile(release_source(LAB / 'src/workloads.ts', 'ts'), ts / 'src/workloads-release.ts')
        shutil.copyfile(release_source(LAB / 'src/copy-modes.ts', 'ts'), ts / 'src/copies-release.ts')
        (ts / 'package.json').write_text('{"private":true,"type":"module"}\n')
        options = dict(target='es2025', lib=['es2025'], module='nodenext', moduleResolution='nodenext',
                       noEmit=True, allowImportingTsExtensions=True, types=['node'], declaration=True,
                       strict=True, noUncheckedIndexedAccess=True, exactOptionalPropertyTypes=True,
                       erasableSyntaxOnly=True, verbatimModuleSyntax=True, isolatedDeclarations=True,
                       noImplicitOverride=True, noPropertyAccessFromIndexSignature=True,
                       noImplicitReturns=True, noFallthroughCasesInSwitch=True,
                       noUnusedLocals=True, noUnusedParameters=True,
                       typeRoots=[str(ROOT / 'tests/conformance/node_modules/@types')])
        (ts / 'tsconfig.json').write_text(json.dumps(dict(compilerOptions=options, include=['**/*.ts']), indent=2))
        for version, pin in [('oldest', '6.0.3'), ('newest', '7.0.2')]:
            compiler = ROOT / f'tests/conformance/node_modules/tsc-{version}/bin/tsc'
            checked(f'tsc-{version}-version', ['node', compiler, '--version'], re.escape(pin))
            checked(f'tsc-{version}', ['node', compiler, '-p', ts / 'tsconfig.json'])
        for engine in ('node', 'bun'):
            flags = [f'--stack-size={args.node_stack_kib}'] if engine == 'node' and args.node_stack_kib else []
            programs = {case: [engine, *flags, str(ts / f'legacy/{stem}.ts')] for case, stem in ORIGINALS.items()}
            programs['tree'] = [engine, *flags, str(ts / 'src/tree.ts')]
            programs['copies'] = [engine, *flags, str(ts / 'src/copy-modes.ts')]
            programs['copies-release'] = [engine, *flags, str(ts / 'src/copies-release.ts')]
            programs['workloads'] = [engine, *flags, str(ts / 'src/workloads.ts')]
            programs['workloads-release'] = [engine, *flags, str(ts / 'src/workloads-release.ts')]
            exercises('ts', engine, programs)
            workload_controls(engine, programs['workloads'])
            for kind, message in [('alias', b'leaf aliases input'), ('shallow', b'leaf children alias input')]:
                code, _, stderr = record(f'{engine}-{kind}-control', programs['tree'] + ['tree', '4', f'--{kind}-control'])
                report['controls'].append(dict(engine=engine, kind=kind, ok=code != 0 and message in stderr))
        code, stdout, stderr = record('node-default-stack', ['node', ts / 'src/tree.ts', 'chain', '3000'])
        stack_limit = b'Maximum call stack size exceeded' in stderr
        report['defaultNodeStack'] = dict(exit=code, stackLimitSeen=stack_limit,
                                         ok=(code == 0 and stdout == expected('chain', 3000)) or (code != 0 and stack_limit))
        report['nodeStackKiB'] = args.node_stack_kib

        for variant in ('1.98', 'stable'):
            checked(f'rust-{variant}-version', ['rustc', f'+{variant}', '--version'],
                    r'rustc 1\.98\.' if variant == '1.98' else r'rustc ')
            programs = {}
            for case in ('reducer', 'machine', 'tree', 'copies', 'copies-release', 'workloads', 'workloads-release'):
                program = port('rust', case)
                if case in ORIGINALS:
                    source(LEGACY / 'rust/cn_rt.rs')
                folder = BUILD / f'rust-{variant}-{case}'
                folder.mkdir(exist_ok=True)
                manifest = ('[package]\nname="parameter_probe"\nversion="0.0.0"\nedition="2024"\n'
                            '[workspace]\n[[bin]]\nname="probe"\npath=' + json.dumps(program.as_posix()) +
                            '\n[profile.release]\nopt-level=3\nlto="fat"\ncodegen-units=1\n')
                (folder / 'Cargo.toml').write_text(manifest)
                checked(f'build-rust-{variant}-{case}', ['cargo', f'+{variant}', 'build', '--offline', '--release',
                        '--manifest-path', folder / 'Cargo.toml', '--target-dir', folder / 'target'])
                programs[case] = [str(folder / 'target/release/probe')]
            exercises('rust', variant, programs)

        for variant in ('default', 'mainactor'):
            programs = {}
            for case in ('reducer', 'machine', 'tree', 'copies', 'copies-release', 'workloads', 'workloads-release'):
                program = port('swift', case)
                sources = [source(LEGACY / 'swift/cn_rt.swift'), program] if case in ORIGINALS else [program]
                binary = BUILD / f'swift-{variant}-{case}'
                flags = ['-default-isolation', 'MainActor'] if variant == 'mainactor' else []
                checked(f'build-swift-{variant}-{case}', ['swiftc', '-swift-version', '6', '-O', '-warnings-as-errors',
                        '-parse-as-library', *flags, *sources, '-o', binary])
                programs[case] = [str(binary)]
            exercises('swift', variant, programs)

        names = ('kotlin-compiler-embeddable', 'kotlin-stdlib', 'kotlin-script-runtime', 'kotlin-reflect',
                 'kotlin-daemon-embeddable', 'annotations', 'kotlinx-coroutines-core-jvm')
        jars = []
        for name in names:
            pin = '1.10.2' if name == 'kotlinx-coroutines-core-jvm' else '2.4.10'
            candidates = ([args.kotlin_lib / f'{name}-{pin}.jar'] if name != 'annotations'
                          else sorted(args.kotlin_lib.glob('annotations-[0-9]*.jar')))
            candidates += [args.kotlin_lib / f'{name}.jar', args.kotlin_lib / f'{name.removesuffix("-embeddable")}.jar']
            if name == 'kotlin-compiler-embeddable':
                candidates.append(args.kotlin_lib / 'kotlin-compiler.jar')
            jars.append(next(path for path in candidates if path.is_file()).resolve())
        report['kotlinJarHashes'] = {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in jars}
        with zipfile.ZipFile(jars[1]) as jar:
            manifest = jar.read('META-INF/MANIFEST.MF').decode()
        if not re.search(r'(?m)^Implementation-Version: 2\.4\.10\b', manifest):
            raise RuntimeError('the Kotlin standard library must be 2.4.10')
        coroutines = hashlib.sha256(jars[6].read_bytes()).hexdigest()
        if coroutines != '5ca175b38df331fd64155b35cd8cae1251fa9ee369709b36d42e0a288ccce3fd':
            raise RuntimeError('the coroutines jar differs from the pinned 1.10.2 artifact')
        compiler = ['java', '--enable-native-access=ALL-UNNAMED', '-cp', os.pathsep.join(map(str, jars)),
                    'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler', '-no-stdlib', '-no-reflect']
        checked('kotlin-version', [*compiler, '-version'], r'kotlinc-jvm 2\.4\.10\b')
        library = os.pathsep.join(map(str, (jars[1], jars[6])))
        programs = {}
        jvm_flags = [f'-Xss{args.jvm_stack_kib}k'] if args.jvm_stack_kib else []
        for case in ('reducer', 'machine', 'tree', 'copies', 'copies-release', 'workloads', 'workloads-release'):
            program = port('kotlin', case)
            sources = [source(LEGACY / 'kotlin/cn_rt.kt'), program] if case in ORIGINALS else [program]
            folder = BUILD / f'kotlin-{case}'
            checked(f'build-kotlin-{case}', [*compiler, '-language-version', '2.2', '-api-version', '2.2',
                    '-Werror', '-jvm-target', '21', '-cp', library, '-d', folder, *sources])
            main_class = {'tree': 'ParameterTree', 'copies': 'ParameterCopies', 'copies-release': 'ParameterCopies', 'workloads': 'ParameterWorkloads', 'workloads-release': 'ParameterWorkloads'}.get(case, 'MainKt')
            programs[case] = ['java', *jvm_flags, '-cp', f'{folder}{os.pathsep}{library}', main_class]
        exercises('kotlin', 'jvm', programs)
        workload_controls('kotlin', programs['workloads'])
        default_command = [part for part in programs['tree'] if not part.startswith('-Xss')]
        code, stdout, stderr = record('jvm-default-stack', default_command + ['chain', '3000'])
        stack_limit = b'StackOverflowError' in stderr
        report['defaultJvmStack'] = dict(exit=code, stackLimitSeen=stack_limit,
                                        ok=(code == 0 and stdout == expected('chain', 3000)) or (code != 0 and stack_limit))
        report['jvmStackKiB'] = args.jvm_stack_kib
        for kind, message in [('alias', b'leaf aliases input'), ('shallow', b'leaf children alias input')]:
            code, _, stderr = record(f'kotlin-{kind}-control', programs['tree'] + ['tree', '4', f'--{kind}-control'])
            report['controls'].append(dict(engine='kotlin', kind=kind, ok=code != 0 and message in stderr))
    except (OSError, RuntimeError, StopIteration, zipfile.BadZipFile, KeyError) as error:
        report['error'] = str(error) or 'a required toolchain jar is missing'
        print(report['error'], file=sys.stderr)
    report['baselinePassed'] = ('error' not in report and len(report['cases']) == 1386 and len(report['controls']) == 15
                                and report['defaultNodeStack']['ok'] and report['defaultJvmStack']['ok']
                                and all(row['ok'] for row in report['cases'] + report['controls']))
    (EVIDENCE / f'{prefix}report.json').write_text(json.dumps(report, indent=2) + '\n')
    return 0 if report['baselinePassed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
