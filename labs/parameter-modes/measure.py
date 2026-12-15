"""Collect one L6 variant's paired release measurements; does not adopt a rule."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
import zipfile

import workload_oracle as oracle

ROOT = Path(__file__).resolve().parents[2]
LAB = Path(__file__).resolve().parent
VARIANTS = ('node', 'bun', 'rust', 'swift', 'swift-mainactor', 'kotlin')
WORKLOADS = ('reducer', 'machine', 'tree', 'chain', 'reducer-history')


def groups(workload):
    if workload in ('reducer', 'reducer-history'):
        return [('every', ['every', 'some', 'two', 'take'])]
    if workload == 'machine':
        return [('every', ['every']), ('some', ['some', 'two', 'take'])]
    return [('every', ['every']), ('some', ['some', 'take']), ('two', ['two'])]


def expected(workload, mode, n, target):
    if workload in ('tree', 'chain'):
        return oracle.expected_e9(workload, 16 if workload == 'tree' else 3000, n)
    return oracle.expected(workload, mode, n, target, traced=False)


def summarize(trials, budget):
    medians = {}
    for role in ('reference', 'candidate'):
        medians[role] = {}
        for phase in ('size', 'zero'):
            rows = [r for r in trials if r['role'] == role and r['phase'] == phase and r['pair'] > 0]
            if len(rows) != 10:
                raise RuntimeError('each role/phase needs ten retained trials')
            medians[role][phase] = statistics.median(r['seconds'] for r in rows)
        medians[role]['netSeconds'] = medians[role]['size'] - medians[role]['zero']
        if medians[role]['netSeconds'] <= 0:
            raise RuntimeError('the size is too small')
        rows = [r for r in trials if r['role'] == role and r['phase'] == 'size' and r['pair'] > 0]
        medians[role]['peakRssKB'] = statistics.median(r['rssKB'] for r in rows)
        if medians[role]['peakRssKB'] <= 0:
            raise RuntimeError('peak memory is unavailable')
    time_ratio = medians['candidate']['netSeconds'] / medians['reference']['netSeconds']
    memory_ratio = medians['candidate']['peakRssKB'] / medians['reference']['peakRssKB']
    return dict(medians=medians, timeRatio=time_ratio, memoryRatio=memory_ratio, budget=budget,
                withinBudget=None if budget is None else time_ratio <= budget and memory_ratio <= budget)


def comparison(workload, candidate, aliases, size, run, check_only=False):
    result = dict(workload=workload, candidate=candidate, aliases=aliases, size=size, checks=[], trials=[])
    for n in dict.fromkeys((size // 100, 1, 0)):
        for role, mode in [('reference', 'reference'), ('candidate', candidate)]:
            result['checks'].append(run(workload, mode, n, role, 'check', n))
    if check_only:
        return result
    for phase, n in [('size', size), ('zero', 0)]:
        for pair in range(11):
            for role, mode in [('reference', 'reference'), ('candidate', candidate)]:
                result['trials'].append(run(workload, mode, n, role, phase, pair))
    result.update(summarize(result['trials'], None if workload == 'reducer-history' else 1.5))
    return result


class Session:
    def __init__(self, variant):
        self.variant = variant
        self.prefix = f'l6-bench-{variant}-'
        self.evidence = ROOT / 'target/ci-evidence'
        self.build = ROOT / 'target/parameter-bench' / variant
        self.evidence.mkdir(parents=True, exist_ok=True)
        self.build.mkdir(parents=True, exist_ok=True)
        for path in self.evidence.glob(f'{self.prefix}*'):
            path.unlink()
        self.serial = 0
        self.env = dict(os.environ, RUSTFLAGS='-D warnings')
        self.env.pop('CARGO_ENCODED_RUSTFLAGS', None)
        sha = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
        self.report = dict(task='M2-01', variant=variant, sha=sha, taskComplete=False,
                           labGate='not-evaluated', formalFixedHostBaseline='unverified',
                           target='ts' if variant in ('node', 'bun') else 'swift' if variant.startswith('swift') else variant,
                           host=platform.platform(), machine=platform.machine(), kernel=platform.release(),
                           logicalCpus=os.cpu_count(), image=os.environ.get('ImageOS'),
                           imageVersion=os.environ.get('ImageVersion'), sourceHashes={}, binaryHashes={},
                           commands=[], comparisons=[], streamsBase64={}, inputSnapshots={})
        self.time = '/usr/bin/time' if platform.system() == 'Linux' else 'gtime'

    def source(self, path):
        relative = path.relative_to(ROOT).as_posix()
        content = path.read_bytes()
        self.report['sourceHashes'][relative] = hashlib.sha256(content).hexdigest()
        if relative.startswith('target/') and not path.is_relative_to(self.evidence):
            key = hashlib.sha256(relative.encode()).hexdigest()[:12]
            snapshot = self.evidence / f'{self.prefix}input-{key}-{path.name}'
            snapshot.write_bytes(content)
            self.report['inputSnapshots'][relative] = str(snapshot.relative_to(ROOT))
        return path

    def record(self, name, command, pattern=None):
        self.serial += 1
        stage = f'{self.prefix}{name}-{self.serial:04d}'
        completed = subprocess.run([sys.executable, str(ROOT / 'ci/record.py'), stage, '--', *map(str, command)],
                                   cwd=ROOT, env=self.env, capture_output=True)
        path = self.evidence / f'{stage}.metadata.json'
        if not path.is_file():
            raise RuntimeError(f'recorder failed: {completed.stderr.decode(errors="replace")}')
        metadata = json.loads(path.read_text())
        if metadata['sha'] != self.report['sha']:
            raise RuntimeError('the checked-out revision changed during collection')
        self.report['commands'].append(dict(metadata=str(path.relative_to(ROOT)), exit=metadata['exit']))
        stdout = (ROOT / metadata['stdout']).read_bytes()
        stderr = (ROOT / metadata['stderr']).read_bytes()
        print(f'{stage}: exit {completed.returncode}', flush=True)
        if completed.returncode or metadata['exit']:
            raise RuntimeError(f'{stage}: command failed; see retained streams')
        if pattern and not re.search(pattern, (stdout + stderr).decode(errors='replace')):
            raise RuntimeError(f'{stage}: the tool version differs')
        return metadata, stdout, stderr

    def materialize(self, language, original, kind):
        marker = dict(rust='const TRACE: bool = true;', swift='let TRACE = true',
                      kotlin='private const val TRACE = true', ts='const TRACE = true')[language]
        text = self.source(LAB / 'src' / original).read_text()
        if text.count(marker) != 1:
            raise RuntimeError('expected one trace constant')
        path = self.evidence / f'{self.prefix}{kind}{Path(original).suffix}'
        path.write_text(text.replace(marker, marker.replace('true', 'false')))
        return self.source(path)

    def stream(self, data):
        digest = hashlib.sha256(data).hexdigest()
        self.report['streamsBase64'][digest] = base64.b64encode(data).decode('ascii')
        return digest

    def trial(self, programs, workload, mode, n, role, phase, pair):
        kind = 'e9' if workload in ('tree', 'chain') else 'work'
        arguments = [workload, str(16 if workload == 'tree' else 3000), mode] if kind == 'e9' else [workload, mode]
        tag = f'{workload}-{mode}-{phase}-{pair}'
        rss = self.evidence / f'{self.prefix}{tag}-{self.serial + 1:04d}.rss'
        metadata, stdout, stderr = self.record(tag, [self.time, '-f', '%M', '-o', rss, '--',
                                                    *programs[kind], *arguments, str(n)])
        target = 'ts' if self.variant in ('node', 'bun') else self.variant
        if stdout != expected(workload, mode, n, target):
            raise RuntimeError(f'{tag}: the outputs differ')
        raw_rss = rss.read_text()
        if not re.fullmatch(r'\d+\s*', raw_rss):
            raise RuntimeError(f'{tag}: invalid GNU time memory report')
        return dict(role=role, phase=phase, pair=pair, n=n, seconds=metadata['elapsedSeconds'],
                    rssKB=int(raw_rss), exit=metadata['exit'], stdout=self.stream(stdout), stderr=self.stream(stderr),
                    metadata=self.report['commands'][-1]['metadata'], rss=str(rss.relative_to(ROOT)))

    def build_programs(self, kotlin_lib):
        variant = self.variant
        language = 'ts' if variant in ('node', 'bun') else 'swift' if variant.startswith('swift') else variant
        files = dict(ts=('copy-modes.ts', 'workloads.ts'), rust=('copy-modes.rs', 'workloads.rs'),
                     swift=('copy-modes.swift', 'workloads.swift'), kotlin=('CopyModes.kt', 'Workloads.kt'))[language]
        sources = {kind: self.materialize(language, file, kind) for kind, file in zip(('e9', 'work'), files)}
        if language == 'ts':
            self.record('node-version', ['node', '--version'], r'^v26\.14\.0\s*$')
            if variant == 'bun':
                self.record('bun-version', ['bun', '--version'], r'^1\.4\.')
            ts = self.build / 'ts'
            ts.mkdir(exist_ok=True)
            (ts / 'package.json').write_text('{"private":true,"type":"module"}\n')
            for kind, source in sources.items():
                shutil.copyfile(source, ts / f'{kind}.ts')
                self.source(ts / f'{kind}.ts')
            options = dict(target='es2025', lib=['es2025'], module='nodenext', moduleResolution='nodenext',
                           noEmit=True, allowImportingTsExtensions=True, types=['node'], declaration=True,
                           strict=True, noUncheckedIndexedAccess=True, exactOptionalPropertyTypes=True,
                           erasableSyntaxOnly=True, verbatimModuleSyntax=True, isolatedDeclarations=True,
                           noImplicitOverride=True, noPropertyAccessFromIndexSignature=True, noImplicitReturns=True,
                           noFallthroughCasesInSwitch=True, noUnusedLocals=True, noUnusedParameters=True,
                           typeRoots=[str(ROOT / 'tests/conformance/node_modules/@types')])
            (ts / 'tsconfig.json').write_text(json.dumps(dict(compilerOptions=options, include=['*.ts']), indent=2))
            self.source(ts / 'package.json')
            self.source(ts / 'tsconfig.json')
            for label, pin in [('oldest', '6.0.3'), ('newest', '7.0.2')]:
                compiler = ROOT / f'tests/conformance/node_modules/tsc-{label}/bin/tsc'
                self.record(f'tsc-{label}-version', ['node', compiler, '--version'], re.escape(pin))
                self.record(f'tsc-{label}', ['node', compiler, '-p', ts / 'tsconfig.json'])
            flags = ['--stack-size=4096'] if variant == 'node' else []
            return {kind: [variant, *flags, str(ts / f'{kind}.ts')] for kind in sources}
        if language == 'rust':
            self.record('cargo-version', ['cargo', '+stable', '--version'])
            _, version, _ = self.record('rust-version', ['rustc', '+stable', '--version'])
            match = re.search(rb'rustc 1\.(\d+)\.', version)
            if not match or int(match[1]) < 98:
                raise RuntimeError('Rust stable must meet the 1.98 minimum')
            manifest = self.build / 'Cargo.toml'
            text = '[package]\nname="parameter_bench"\nversion="0.0.0"\nedition="2024"\n[workspace]\n'
            for kind, path in sources.items():
                text += f'[[bin]]\nname="{kind}"\npath={json.dumps(str(path))}\n'
            text += '[profile.release]\nopt-level=3\nlto="fat"\ncodegen-units=1\n'
            manifest.write_text(text)
            self.source(manifest)
            target = self.build / 'rust-target'
            self.record('rust-build', ['cargo', '+stable', 'build', '--offline', '--release', '--manifest-path', manifest, '--target-dir', target])
            return {kind: [str(target / 'release' / kind)] for kind in sources}
        if language == 'swift':
            self.record('swift-version', ['swift', '--version'], r'Swift version 6\.4\.2\b')
            if platform.system() == 'Darwin':
                self.record('apple-sdk', ['xcrun', '--sdk', 'macosx', '--show-sdk-path'])
                self.record('xcode-path', ['xcode-select', '-p'])
            package = self.build / 'swift'
            for kind, source in sources.items():
                folder = package / 'Sources' / kind
                folder.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, folder / 'Bench.swift')
                self.source(folder / 'Bench.swift')
            manifest = package / 'Package.swift'
            manifest.write_text('// swift-tools-version: 6.2\nimport PackageDescription\n'
                                'let package = Package(name: "ParameterBench", products: ['
                                '.executable(name: "e9", targets: ["e9"]), .executable(name: "work", targets: ["work"])], '
                                'targets: [.executableTarget(name: "e9"), .executableTarget(name: "work")], swiftLanguageModes: [.v6])\n')
            self.source(manifest)
            command = ['swift', 'build', '-c', 'release', '--package-path', package, '-Xswiftc', '-warnings-as-errors']
            if variant == 'swift-mainactor':
                command += ['-Xswiftc', '-default-isolation', '-Xswiftc', 'MainActor']
            self.record('swift-build', command)
            _, stdout, _ = self.record('swift-bin-path', [*command, '--show-bin-path'])
            folder = Path(stdout.decode().strip())
            if not folder.is_absolute():
                raise RuntimeError('SwiftPM did not return an absolute product directory')
            return {kind: [str(folder / kind)] for kind in sources}
        self.record('java-version', ['java', '-version'], r'version "25[.\"]')
        names = ('kotlin-compiler-embeddable', 'kotlin-stdlib', 'kotlin-script-runtime', 'kotlin-reflect',
                 'kotlin-daemon-embeddable', 'annotations', 'kotlinx-coroutines-core-jvm')
        jars = []
        for name in names:
            pin = '1.10.2' if name == 'kotlinx-coroutines-core-jvm' else '2.4.10'
            candidates = [kotlin_lib / f'{name}-{pin}.jar'] if name != 'annotations' else sorted(kotlin_lib.glob('annotations-[0-9]*.jar'))
            candidates += [kotlin_lib / f'{name}.jar', kotlin_lib / f'{name.removesuffix("-embeddable")}.jar']
            if name == 'kotlin-compiler-embeddable':
                candidates.append(kotlin_lib / 'kotlin-compiler.jar')
            jars.append(next(path.resolve() for path in candidates if path.is_file()))
        self.report['kotlinJarHashes'] = {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in jars}
        with zipfile.ZipFile(jars[1]) as jar:
            manifest = jar.read('META-INF/MANIFEST.MF').decode()
        if not re.search(r'(?m)^Implementation-Version: 2\.4\.10\b', manifest):
            raise RuntimeError('the Kotlin standard library must be 2.4.10')
        if hashlib.sha256(jars[6].read_bytes()).hexdigest() != '5ca175b38df331fd64155b35cd8cae1251fa9ee369709b36d42e0a288ccce3fd':
            raise RuntimeError('the coroutines jar differs from pinned 1.10.2')
        compiler = ['java', '--enable-native-access=ALL-UNNAMED', '-cp', os.pathsep.join(map(str, jars)),
                    'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler', '-no-stdlib', '-no-reflect']
        self.record('kotlin-version', [*compiler, '-version'], r'kotlinc-jvm 2\.4\.10\b')
        library = os.pathsep.join(map(str, (jars[1], jars[6])))
        programs = {}
        for kind, source in sources.items():
            folder = self.build / f'kotlin-{kind}'
            self.record(f'kotlin-build-{kind}', [*compiler, '-language-version', '2.2', '-api-version', '2.2',
                        '-Werror', '-jvm-target', '21', '-cp', library, '-d', folder, source])
            programs[kind] = ['java', '-Xss4096k', '-cp', f'{folder}{os.pathsep}{library}',
                              'ParameterCopies' if kind == 'e9' else 'ParameterWorkloads']
        return programs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--variant', choices=VARIANTS, required=True)
    parser.add_argument('--size', type=int, default=100, help='common repetitions; at least 100 so size/100 is nonzero')
    parser.add_argument('--workloads', nargs='+', choices=WORKLOADS, default=list(WORKLOADS))
    parser.add_argument('--kotlin-lib', type=Path, default=ROOT / 'target/ci/kotlin/kotlinc/lib')
    parser.add_argument('--check-only', action='store_true', help='build/check release sources without collecting timing pairs')
    args = parser.parse_args()
    if args.size < 100:
        parser.error('size must be at least 100')
    session = Session(args.variant)
    report = session.report
    report.update(size=args.size, workloads=args.workloads, runId=os.environ.get('GITHUB_RUN_ID'),
                  runAttempt=os.environ.get('GITHUB_RUN_ATTEMPT'), phase='preflight' if args.check_only else 'measurements',
                  collectionComplete=False, checksComplete=False)
    try:
        for path in (LAB / 'measure.py', LAB / 'workload_oracle.py', ROOT / 'ci/record.py'):
            session.source(path)
        if platform.system() == 'Darwin':
            _, cpu, _ = session.record('cpu-model', ['sysctl', '-n', 'machdep.cpu.brand_string'])
            report['cpuModel'] = cpu.decode().strip()
        else:
            cpuinfo = Path('/proc/cpuinfo').read_text()
            report['cpuModel'] = next((line.partition(':')[2].strip() for line in cpuinfo.splitlines()
                                       if line.startswith('model name')), platform.processor())
        session.record('gnu-time-version', [session.time, '--version'], r'GNU [Tt]ime')
        programs = session.build_programs(args.kotlin_lib)
        report['programs'] = programs
        for command in programs.values():
            binary = Path(command[0])
            if binary.is_absolute() and binary.is_file():
                report['binaryHashes'][str(binary.relative_to(ROOT))] = hashlib.sha256(binary.read_bytes()).hexdigest()
        for workload in args.workloads:
            for candidate, aliases in groups(workload):
                run = lambda w, m, n, r, p, i: session.trial(programs, w, m, n, r, p, i)
                result = comparison(workload, candidate, aliases, args.size, run, args.check_only)
                report['comparisons'].append(result)
        for path, digest in report['sourceHashes'].items():
            if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
                raise RuntimeError('an input changed during collection')
        report['checksComplete'] = True
        report['collectionComplete'] = not args.check_only
    except (OSError, RuntimeError, StopIteration, zipfile.BadZipFile, KeyError) as error:
        report['error'] = str(error) or 'a required toolchain jar is missing'
        print(report['error'], file=sys.stderr)
    (session.evidence / f'{session.prefix}report.json').write_text(json.dumps(report, indent=2) + '\n')
    return 0 if report['checksComplete'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
