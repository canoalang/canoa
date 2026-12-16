"""Build one pinned native profile and compare exact counterexample outcomes."""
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

import oracle

ROOT = Path(__file__).resolve().parents[2]
LAB = Path(__file__).resolve().parent
VARIANTS = ('rust', 'swift', 'swift-mainactor', 'node', 'bun', 'kotlin')


class Session:
    def __init__(self, variant, *, kind='native', phase='native-counterexamples'):
        self.variant = variant
        self.prefix = f'l8-{variant}-{kind}-'
        self.evidence = ROOT / 'target/ci-evidence'
        self.build = ROOT / f'target/interval-{kind}' / variant
        self.evidence.mkdir(parents=True, exist_ok=True)
        self.build.mkdir(parents=True, exist_ok=True)
        for path in self.evidence.glob(f'{self.prefix}*'):
            path.unlink()
        self.serial = 0
        self.env = dict(os.environ, RUSTFLAGS='-D warnings')
        self.env.pop('CARGO_ENCODED_RUSTFLAGS', None)
        self.report = dict(task='M2-03', phase=phase, variant=variant,
                           sha=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
                           host=platform.platform(), machine=platform.machine(), kernel=platform.release(),
                           image=os.environ.get('ImageOS'), imageVersion=os.environ.get('ImageVersion'),
                           runId=os.environ.get('GITHUB_RUN_ID'), runAttempt=os.environ.get('GITHUB_RUN_ATTEMPT'),
                           sourceHashes={}, inputSnapshots={}, binaryHashes={}, commands=[], checks=[], controls=[],
                           taskComplete=False, checksComplete=False, formalFixedHostBaseline='unverified')

    def source(self, path):
        relative = str(path.relative_to(ROOT))
        content = path.read_bytes()
        self.report['sourceHashes'][relative] = hashlib.sha256(content).hexdigest()
        if relative.startswith('target/'):
            key = hashlib.sha256(relative.encode()).hexdigest()[:12]
            snapshot = self.evidence / f'{self.prefix}input-{key}-{path.name}'
            snapshot.write_bytes(content)
            self.report['inputSnapshots'][relative] = str(snapshot.relative_to(ROOT))
        return path

    def record(self, label, command, expected=None, pattern=None):
        self.serial += 1
        name = f'{self.prefix}{label.lower().replace("_", "-")}-{self.serial:04d}'
        result = subprocess.run([sys.executable, str(ROOT / 'ci/record.py'), name, '--', *map(str, command)],
                                cwd=ROOT, env=self.env, capture_output=True)
        metadata_path = self.evidence / f'{name}.metadata.json'
        if not metadata_path.is_file():
            raise RuntimeError(f'{label}: recorder failed: {result.stderr.decode(errors="replace")}')
        metadata = json.loads(metadata_path.read_text())
        if metadata['sha'] != self.report['sha']:
            raise RuntimeError('revision changed during collection')
        stdout = (ROOT / metadata['stdout']).read_bytes()
        stderr = (ROOT / metadata['stderr']).read_bytes()
        row = dict(metadata=str(metadata_path.relative_to(ROOT)), exit=metadata['exit'])
        self.report['commands'].append(row)
        actual = dict(exit=metadata['exit'], stdout=stdout, stderr=stderr)
        if expected is None:
            if result.returncode or metadata['exit'] or metadata['commandExit']:
                raise RuntimeError(f'{label}: setup failed; see retained streams')
        elif actual != expected or result.returncode != expected['exit'] or metadata['commandExit'] != expected['exit']:
            raise RuntimeError(f'{label}: native outcome differs from oracle; see retained streams')
        if pattern and not re.search(pattern, (stdout + stderr).decode(errors='replace')):
            raise RuntimeError(f'{label}: required tool version differs')
        return row, stdout

    def generate(self):
        paths = [*sorted((LAB / 'src').rglob('*.rs')), *sorted((LAB / 'native').glob('*.tmpl')),
                 LAB / 'Cargo.toml', LAB / 'Cargo.lock', LAB / 'generate.py', LAB / 'oracle.py',
                 LAB / 'run_native.py', ROOT / 'ci/record.py']
        for path in paths:
            self.source(path)
        row, _ = self.record('analysis', ['cargo', '+1.98', 'run', '--locked', '--manifest-path',
                                         LAB / 'Cargo.toml', '--bin', 'edge-marks'])
        metadata = json.loads((ROOT / row['metadata']).read_text())
        marks = self.source(ROOT / metadata['stdout'])
        generated = self.build / 'generated'
        self.record('generate', [sys.executable, '-B', LAB / 'generate.py', '--marks', marks, '--out', generated])
        for path in generated.iterdir():
            self.source(path)
        return generated

    def build_program(self, generated, kotlin_lib, name='Edges'):
        variant = self.variant
        if variant == 'rust':
            self.record('cargo-version', ['cargo', '+stable', '--version'])
            _, version = self.record('rust-version', ['rustc', '+stable', '--version'])
            match = re.search(rb'rustc 1\.(\d+)\.', version)
            if not match or int(match[1]) < 98:
                raise RuntimeError('Rust stable must meet the 1.98 minimum')
            manifest = self.build / 'Cargo.toml'
            manifest.write_text('[package]\nname="interval_native"\nversion="0.0.0"\nedition="2024"\n'
                                f'[workspace]\n[[bin]]\nname="{name.lower()}"\npath="generated/{name}.rs"\n'
                                '[profile.release]\nopt-level=3\nlto="fat"\ncodegen-units=1\n')
            self.source(manifest)
            target = self.build / 'rust-target'
            self.record('build', ['cargo', '+stable', 'build', '--offline', '--release', '--manifest-path', manifest, '--target-dir', target])
            command = [str(target / 'release' / name.lower())]
        elif variant.startswith('swift'):
            self.record('swift-version', ['swift', '--version'], pattern=r'Swift version 6\.4\.2\b')
            if platform.system() == 'Darwin':
                self.record('apple-sdk', ['xcrun', '--sdk', 'macosx', '--show-sdk-path'])
                self.record('xcode-path', ['xcode-select', '-p'])
            package = self.build / 'swift'
            folder = package / 'Sources' / name
            folder.mkdir(parents=True, exist_ok=True)
            for source in generated.glob('*.swift'):
                shutil.copyfile(source, folder / source.name)
                self.source(folder / source.name)
            manifest = package / 'Package.swift'
            manifest.write_text('// swift-tools-version: 6.2\nimport PackageDescription\n'
                                'let package = Package(name: "IntervalNative", products: ['
                                f'.executable(name: "{name}", targets: ["{name}"])], targets: ['
                                f'.executableTarget(name: "{name}")], swiftLanguageModes: [.v6])\n')
            self.source(manifest)
            build = ['swift', 'build', '-c', 'release', '--package-path', package, '-Xswiftc', '-warnings-as-errors']
            if variant == 'swift-mainactor':
                build += ['-Xswiftc', '-default-isolation', '-Xswiftc', 'MainActor']
            self.record('build', build)
            _, output = self.record('bin-path', [*build, '--show-bin-path'])
            folder = Path(output.decode().strip())
            if not folder.is_absolute():
                raise RuntimeError('SwiftPM product directory must be absolute')
            command = [str(folder / name)]
        elif variant in ('node', 'bun'):
            self.record('node-version', ['node', '--version'], pattern=r'^v26\.14\.0\s*$')
            if variant == 'bun':
                self.record('bun-version', ['bun', '--version'], pattern=r'^1\.4\.')
            package = generated / 'package.json'
            package.write_text('{"private":true,"type":"module"}\n')
            self.source(package)
            options = dict(target='es2025', lib=['es2025'], module='nodenext', moduleResolution='nodenext',
                           noEmit=True, allowImportingTsExtensions=True, types=['node'], declaration=True,
                           strict=True, noUncheckedIndexedAccess=True, exactOptionalPropertyTypes=True,
                           erasableSyntaxOnly=True, isolatedDeclarations=True, noPropertyAccessFromIndexSignature=True,
                           noUnusedLocals=True, noUnusedParameters=True, noFallthroughCasesInSwitch=True,
                           noImplicitReturns=True, noImplicitOverride=True, verbatimModuleSyntax=True,
                           typeRoots=[str(ROOT / 'tests/conformance/node_modules/@types')])
            config = generated / 'tsconfig.json'
            config.write_text(json.dumps(dict(compilerOptions=options, include=[f'{name}.ts']), indent=2) + '\n')
            self.source(config)
            for label, pin in [('oldest', '6.0.3'), ('newest', '7.0.2')]:
                compiler = ROOT / f'tests/conformance/node_modules/tsc-{label}/bin/tsc'
                self.record(f'tsc-{label}-version', ['node', compiler, '--version'], pattern=re.escape(pin))
                self.record(f'tsc-{label}', ['node', compiler, '-p', config])
            command = [variant, str(generated / f'{name}.ts')]
        else:
            self.record('java-version', ['java', '-version'], pattern=r'version "25[.\"]')
            names = ('kotlin-compiler-embeddable', 'kotlin-stdlib', 'kotlin-script-runtime', 'kotlin-reflect',
                     'kotlin-daemon-embeddable', 'annotations', 'kotlinx-coroutines-core-jvm')
            jars = []
            for artifact in names:
                pin = '1.10.2' if artifact == 'kotlinx-coroutines-core-jvm' else '2.4.10'
                candidates = [kotlin_lib / f'{artifact}-{pin}.jar'] if artifact != 'annotations' else sorted(kotlin_lib.glob('annotations-[0-9]*.jar'))
                candidates += [kotlin_lib / f'{artifact}.jar', kotlin_lib / f'{artifact.removesuffix("-embeddable")}.jar']
                if artifact == 'kotlin-compiler-embeddable':
                    candidates.append(kotlin_lib / 'kotlin-compiler.jar')
                jars.append(next(path.resolve() for path in candidates if path.is_file()))
            self.report['kotlinJarHashes'] = {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in jars}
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
            if folder.exists():
                shutil.rmtree(folder)
            self.record('build', [*compiler, '-language-version', '2.2', '-api-version', '2.2', '-Werror',
                                 '-jvm-target', '21', '-cp', library, '-d', folder, *sorted(generated.glob('*.kt'))])
            for path in folder.rglob('*.class'):
                self.report['binaryHashes'][str(path.relative_to(ROOT))] = hashlib.sha256(path.read_bytes()).hexdigest()
            command = ['java', '-cp', f'{folder}{os.pathsep}{library}', f'{name}Kt']
        if variant not in ('node', 'bun', 'kotlin'):
            path = Path(command[0])
            self.report['binaryHashes'][str(path.relative_to(ROOT))] = hashlib.sha256(path.read_bytes()).hexdigest()
        return command

    def check(self, program):
        for case, values in oracle.cases():
            for mode in ('checked', 'proved'):
                row, _ = self.record(f'{case}-{mode}', [*program, mode, case, *map(str, values)],
                                     expected=oracle.outcome(case, *values))
                self.report['checks'].append(dict(row, case=case, mode=mode, values=values))
        for mode, case, *values in oracle.CONTROLS:
            wrong = dict(exit=0, stdout=b'100\n', stderr=b'') if mode != 'wrong_put' else dict(
                exit=70, stdout=b'f ran\n', stderr=b'canoa: trap: index out of range\n')
            assert wrong != oracle.outcome(case, *values)
            row, _ = self.record(mode, [*program, mode, case, *map(str, values)], expected=wrong)
            self.report['controls'].append(dict(row, mode=mode, case=case, values=values, rejected=True))
        self.report['checksComplete'] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--variant', choices=VARIANTS, required=True)
    parser.add_argument('--kotlin-lib', type=Path, default=ROOT / 'target/ci/kotlin/kotlinc/lib')
    args = parser.parse_args()
    session = Session(args.variant)
    try:
        generated = session.generate()
        session.check(session.build_program(generated, args.kotlin_lib))
    finally:
        path = session.evidence / f'{session.prefix}report.json'
        path.write_text(json.dumps(session.report, indent=2) + '\n')
        print(path)


if __name__ == '__main__':
    main()
