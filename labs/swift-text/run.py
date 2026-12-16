"""Build and check one L7 variant, optionally retaining paired release measurements."""
import argparse
import base64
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

import oracle

ROOT = Path(__file__).resolve().parents[2]
LAB = Path(__file__).resolve().parent
sys.path.insert(0, str(LAB.parent / 'parameter-modes'))
from measure import summarize

VARIANTS = ('swift', 'swift-mainactor', 'node', 'bun', 'kotlin')


class Session:
    def __init__(self, variant):
        self.variant = variant
        self.prefix = f'l7-{variant}-'
        self.evidence = ROOT / 'target/ci-evidence'
        self.build = ROOT / 'target/swift-text' / variant
        self.evidence.mkdir(parents=True, exist_ok=True)
        self.build.mkdir(parents=True, exist_ok=True)
        for path in self.evidence.glob(f'{self.prefix}*'):
            path.unlink()
        self.serial = 0
        self.report = dict(task='M2-02', variant=variant, sha=subprocess.check_output(
            ['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
            host=platform.platform(), machine=platform.machine(), kernel=platform.release(),
            logicalCpus=os.cpu_count(), image=os.environ.get('ImageOS'), imageVersion=os.environ.get('ImageVersion'),
            runId=os.environ.get('GITHUB_RUN_ID'), runAttempt=os.environ.get('GITHUB_RUN_ATTEMPT'),
            sourceHashes={}, inputSnapshots={}, binaryHashes={}, commands=[], checks=[], comparisons=[],
            streamsBase64={}, taskComplete=False, labGate='not-evaluated', formalFixedHostBaseline='unverified',
            foreignStringPolicy='unchecked in 0.1; validation is a separate cost experiment')

    def source(self, path):
        content = path.read_bytes()
        relative = str(path.relative_to(ROOT))
        self.report['sourceHashes'][relative] = hashlib.sha256(content).hexdigest()
        if relative.startswith('target/'):
            key = hashlib.sha256(relative.encode()).hexdigest()[:12]
            snapshot = self.evidence / f'{self.prefix}input-{key}-{path.name}'
            snapshot.write_bytes(content)
            self.report['inputSnapshots'][relative] = str(snapshot.relative_to(ROOT))
        return path

    def record(self, label, command, expected=None, pattern=None, control=None):
        self.serial += 1
        name = f'{self.prefix}{label}-{self.serial:04d}'
        result = subprocess.run([sys.executable, str(ROOT / 'ci/record.py'), name, '--', *map(str, command)],
                                cwd=ROOT, capture_output=True)
        metadata_path = self.evidence / f'{name}.metadata.json'
        metadata = json.loads(metadata_path.read_text())
        stdout = (ROOT / metadata['stdout']).read_bytes()
        stderr = (ROOT / metadata['stderr']).read_bytes()
        if metadata['sha'] != self.report['sha']:
            raise RuntimeError('revision changed during collection')
        row = dict(metadata=str(metadata_path.relative_to(ROOT)), exit=metadata['exit'])
        for field, content in [('stdout', stdout), ('stderr', stderr)]:
            digest = hashlib.sha256(content).hexdigest()
            self.report['streamsBase64'][digest] = base64.b64encode(content).decode('ascii')
            row[field] = digest
        self.report['commands'].append(row)
        print(f'{name}: exit {result.returncode}', flush=True)
        if control:
            if not metadata['exit'] or control not in stdout + stderr:
                raise RuntimeError(f'{label}: negative control did not fail as required')
        elif result.returncode or metadata['exit'] or metadata['commandExit']:
            raise RuntimeError(f'{label}: command failed; see retained streams')
        if expected is not None and stdout != expected:
            raise RuntimeError(f'{label}: output differs from independent oracle')
        if pattern and not re.search(pattern, (stdout + stderr).decode(errors='replace')):
            raise RuntimeError(f'{label}: required tool version differs')
        return row, metadata, stdout

    def build_program(self, kotlin_lib):
        variant = self.variant
        swift = variant.startswith('swift')
        file = 'Text.swift' if swift else 'Boundary.kt' if variant == 'kotlin' else 'boundary.ts'
        source = self.source(LAB / 'src' / file)
        if swift:
            self.record('swift-version', ['swift', '--version'], pattern=r'Swift version 6\.4\.2\b')
            if platform.system() == 'Darwin':
                self.record('apple-sdk', ['xcrun', '--sdk', 'macosx', '--show-sdk-path'])
                self.record('xcode-path', ['xcode-select', '-p'])
            package = self.build / 'swift'
            folder = package / 'Sources/Bench'
            folder.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, folder / 'Text.swift')
            self.source(folder / 'Text.swift')
            manifest = package / 'Package.swift'
            manifest.write_text('// swift-tools-version: 6.2\nimport PackageDescription\n'
                                'let package = Package(name: "SwiftText", products: ['
                                '.executable(name: "Bench", targets: ["Bench"])], targets: ['
                                '.executableTarget(name: "Bench")], swiftLanguageModes: [.v6])\n')
            self.source(manifest)
            command = ['swift', 'build', '-c', 'release', '--package-path', package, '-Xswiftc', '-warnings-as-errors']
            if variant == 'swift-mainactor':
                command += ['-Xswiftc', '-default-isolation', '-Xswiftc', 'MainActor']
            self.record('build', command)
            _, _, stdout = self.record('bin-path', [*command, '--show-bin-path'])
            folder = Path(stdout.decode().strip())
            if not folder.is_absolute():
                raise RuntimeError('SwiftPM product directory must be absolute')
            program = folder / 'Bench'
            self.report['binaryHashes'][str(program.relative_to(ROOT))] = hashlib.sha256(program.read_bytes()).hexdigest()
            return [str(program)]
        if variant in ('node', 'bun'):
            self.record('node-version', ['node', '--version'], pattern=r'^v26\.14\.0\s*$')
            if variant == 'bun':
                self.record('bun-version', ['bun', '--version'], pattern=r'^1\.4\.')
            folder = self.build / 'ts'
            folder.mkdir(exist_ok=True)
            shutil.copyfile(source, folder / 'boundary.ts')
            self.source(folder / 'boundary.ts')
            (folder / 'package.json').write_text('{"private":true,"type":"module"}\n')
            options = dict(target='es2025', lib=['es2025'], module='nodenext', moduleResolution='nodenext',
                           noEmit=True, allowImportingTsExtensions=True, types=['node'], declaration=True,
                           strict=True, noUncheckedIndexedAccess=True, exactOptionalPropertyTypes=True,
                           erasableSyntaxOnly=True, isolatedDeclarations=True, noPropertyAccessFromIndexSignature=True,
                           noUnusedLocals=True, noUnusedParameters=True, noFallthroughCasesInSwitch=True,
                           noImplicitReturns=True, noImplicitOverride=True, verbatimModuleSyntax=True,
                           typeRoots=[str(ROOT / 'tests/conformance/node_modules/@types')])
            (folder / 'tsconfig.json').write_text(json.dumps(dict(compilerOptions=options, include=['*.ts']), indent=2))
            self.source(folder / 'package.json')
            self.source(folder / 'tsconfig.json')
            for label, pin in [('oldest', '6.0.3'), ('newest', '7.0.2')]:
                compiler = ROOT / f'tests/conformance/node_modules/tsc-{label}/bin/tsc'
                self.record(f'tsc-{label}-version', ['node', compiler, '--version'], pattern=re.escape(pin))
                self.record(f'tsc-{label}', ['node', compiler, '-p', folder / 'tsconfig.json'])
            return [variant, str(folder / 'boundary.ts')]
        self.record('java-version', ['java', '-version'], pattern=r'version "25[.\"]')
        names = ('kotlin-compiler-embeddable', 'kotlin-stdlib', 'kotlin-script-runtime', 'kotlin-reflect',
                 'kotlin-daemon-embeddable', 'annotations', 'kotlinx-coroutines-core-jvm')
        jars = []
        for name in names:
            pin = '1.10.2' if name == 'kotlinx-coroutines-core-jvm' else '2.4.10'
            candidates = [kotlin_lib / f'{name}-{pin}.jar'] if name != 'annotations' else sorted(kotlin_lib.glob('annotations-[0-9]*.jar'))
            candidates += [kotlin_lib / f'{name}.jar', kotlin_lib / f'{name.removesuffix("-embeddable")}.jar']
            if name == 'kotlin-compiler-embeddable':
                candidates.append(kotlin_lib / 'kotlin-compiler.jar')
            jars.append(next(p.resolve() for p in candidates if p.is_file()))
        self.report['kotlinJarHashes'] = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in jars}
        with zipfile.ZipFile(jars[1]) as jar:
            manifest = jar.read('META-INF/MANIFEST.MF').decode()
        if not re.search(r'(?m)^Implementation-Version: 2\.4\.10\b', manifest):
            raise RuntimeError('Kotlin standard library must be 2.4.10')
        if hashlib.sha256(jars[6].read_bytes()).hexdigest() != '5ca175b38df331fd64155b35cd8cae1251fa9ee369709b36d42e0a288ccce3fd':
            raise RuntimeError('coroutines artifact differs from pinned 1.10.2')
        compiler = ['java', '--enable-native-access=ALL-UNNAMED', '-cp', os.pathsep.join(map(str, jars)),
                    'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler', '-no-stdlib', '-no-reflect']
        self.record('kotlin-version', [*compiler, '-version'], pattern=r'kotlinc-jvm 2\.4\.10\b')
        library = os.pathsep.join(map(str, (jars[1], jars[6])))
        folder = self.build / 'classes'
        self.record('build', [*compiler, '-language-version', '2.2', '-api-version', '2.2', '-Werror',
                             '-jvm-target', '21', '-cp', library, '-d', folder, source])
        for path in folder.rglob('*.class'):
            self.report['binaryHashes'][str(path.relative_to(ROOT))] = hashlib.sha256(path.read_bytes()).hexdigest()
        return ['java', '-cp', f'{folder}{os.pathsep}{library}', 'Boundary']

    def trial(self, program, workload, role, n, phase, pair):
        timer = '/usr/bin/time' if platform.system() == 'Linux' else 'gtime'
        rss = self.evidence / f'{self.prefix}rss-{self.serial + 1:04d}.txt'
        row, metadata, _ = self.record(f'{workload}-{role}-{phase}-{pair}',
            [timer, '-f', '%M', '-o', rss, '--', *program, workload, role, str(n)],
            expected=oracle.expected(workload, n))
        raw_rss = rss.read_text()
        if not re.fullmatch(r'\d+\s*', raw_rss):
            raise RuntimeError('invalid GNU time memory report')
        return dict(row, role=role, phase=phase, pair=pair, n=n, seconds=metadata['elapsedSeconds'],
                    rssKB=int(raw_rss), rss=str(rss.relative_to(ROOT)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--variant', choices=VARIANTS, required=True)
    parser.add_argument('--kotlin-lib', type=Path, default=ROOT / 'target/ci/kotlin/kotlinc/lib')
    parser.add_argument('--measure', action='store_true')
    parser.add_argument('--size', type=int, default=100)
    args = parser.parse_args()
    if args.size < 100:
        parser.error('size must be at least 100')
    session = Session(args.variant)
    report = session.report
    report.update(size=args.size, phase='measurements' if args.measure else 'correctness', collectionComplete=False, checksComplete=False)
    try:
        for path in (LAB / 'run.py', LAB / 'oracle.py', LAB.parent / 'parameter-modes/measure.py',
                     LAB.parent / 'parameter-modes/workload_oracle.py', ROOT / 'ci/record.py'):
            session.source(path)
        if platform.system() == 'Darwin':
            _, _, cpu = session.record('cpu-model', ['sysctl', '-n', 'machdep.cpu.brand_string'])
            report['cpuModel'] = cpu.decode().strip()
        else:
            report['cpuModel'] = next((line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines()
                                       if line.startswith('model name')), platform.machine())
        if args.measure:
            timer = '/usr/bin/time' if platform.system() == 'Linux' else 'gtime'
            session.record('gnu-time-version', [timer, '--version'], pattern=r'GNU [Tt]ime')
        program = session.build_program(args.kotlin_lib)
        report['program'] = program
        swift = args.variant.startswith('swift')
        row, _, _ = session.record('facts', [*program, 'facts'], expected=oracle.facts(swift))
        report['checks'].append(dict(row, kind='facts'))
        if swift:
            row, _, _ = session.record('native-control', [*program, 'native-control'], control=b'native canonical map collapsed keys')
            report['checks'].append(dict(row, kind='negative-control'))
        workloads = oracle.SWIFT_WORKLOADS if swift else oracle.BOUNDARY_WORKLOADS
        for workload in workloads:
            result = dict(workload=workload, checks=[], trials=[])
            for n in dict.fromkeys((args.size // 100, 1, 0)):
                for role in ('reference', 'candidate'):
                    row, _, _ = session.record(f'{workload}-{role}-check-{n}', [*program, workload, role, str(n)],
                                               expected=oracle.expected(workload, n))
                    result['checks'].append(dict(row, n=n, role=role))
            if args.measure:
                for phase, n in [('size', args.size), ('zero', 0)]:
                    for pair in range(11):
                        for role in ('reference', 'candidate'):
                            result['trials'].append(session.trial(program, workload, role, n, phase, pair))
                result.update(summarize(result['trials'], 1.5 if swift and workload != 'ascii-count' else None))
                if not swift:
                    medians = result['medians']
                    result['addedNetSeconds'] = medians['candidate']['netSeconds'] - medians['reference']['netSeconds']
                    result['checksPerformed'] = args.size * 128
            report['comparisons'].append(result)
        report['checksComplete'] = True
        report['collectionComplete'] = args.measure
    except (OSError, RuntimeError, ValueError, KeyError, StopIteration, zipfile.BadZipFile) as error:
        report['error'] = str(error) or 'required toolchain artifact is missing'
        print(report['error'], file=sys.stderr)
    (session.evidence / f'{session.prefix}report.json').write_text(json.dumps(report, indent=2) + '\n')
    return 0 if report['checksComplete'] and (not args.measure or report['collectionComplete']) else 1


if __name__ == '__main__':
    raise SystemExit(main())
