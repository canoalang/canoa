"""Independently audit native counterexample reports and their raw streams."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import tomllib

import oracle

ROOT = Path(__file__).resolve().parents[2]
VARIANTS = ('rust', 'swift', 'swift-mainactor', 'node', 'bun', 'kotlin')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify_profile(report, variant, metadata, snapshots):
    commands = [record['command'] for record, _ in metadata.values()]
    def version(command, pattern):
        matches = [outcome for record, outcome in metadata.values() if record['command'] == command]
        require(len(matches) == 1, 'tool version record missing or repeated')
        require(re.search(pattern, matches[0]['stdout'] + matches[0]['stderr']), 'tool version differs')
    if variant == 'rust':
        profile = tomllib.loads(snapshots['Cargo.toml'].decode())['profile']['release']
        require(profile == {'opt-level': 3, 'lto': 'fat', 'codegen-units': 1}, 'Rust release profile differs')
        require(sum(command[:3] == ['cargo', '+stable', 'build'] and '--release' in command for command in commands) == 1, 'Rust release build missing')
        version(['rustc', '+stable', '--version'], rb'rustc 1\.(?:9[8-9]|[1-9][0-9]{2,})\.')
    elif variant.startswith('swift'):
        version(['swift', '--version'], rb'Swift version 6\.4\.2\b')
        builds = [command for command in commands if command[:4] == ['swift', 'build', '-c', 'release'] and command[-1] != '--show-bin-path']
        require(len(builds) == 1 and '-warnings-as-errors' in builds[0], 'strict Swift release build missing')
        require(('-default-isolation' in builds[0]) == (variant == 'swift-mainactor'), 'Swift isolation differs')
        if variant == 'swift-mainactor':
            require(builds[0][-4:] == ['-Xswiftc', '-default-isolation', '-Xswiftc', 'MainActor'], 'Swift MainActor flags differ')
        require('swiftLanguageModes: [.v6]' in snapshots['Package.swift'].decode(), 'Swift language mode differs')
        if report['host'].startswith(('macOS', 'Darwin')):
            require(['xcrun', '--sdk', 'macosx', '--show-sdk-path'] in commands and ['xcode-select', '-p'] in commands, 'Apple SDK evidence missing')
    elif variant in ('node', 'bun'):
        version(['node', '--version'], rb'^v26\.14\.0\s*$')
        if variant == 'bun':
            version(['bun', '--version'], rb'^1\.4\.')
        options = json.loads(snapshots['tsconfig.json'])['compilerOptions']
        for key, value in dict(target='es2025', lib=['es2025'], module='nodenext', moduleResolution='nodenext',
                               types=['node'], declaration=True, noEmit=True, allowImportingTsExtensions=True).items():
            require(options[key] == value, f'TypeScript option differs: {key}')
        for flag in ('strict', 'noUncheckedIndexedAccess', 'exactOptionalPropertyTypes', 'erasableSyntaxOnly',
                     'isolatedDeclarations', 'noPropertyAccessFromIndexSignature', 'noUnusedLocals', 'noUnusedParameters',
                     'noFallthroughCasesInSwitch', 'noImplicitReturns', 'noImplicitOverride', 'verbatimModuleSyntax'):
            require(options[flag] is True, f'TypeScript flag missing: {flag}')
        require(sum(len(command) == 4 and command[0] == 'node' and command[-2] == '-p' for command in commands) == 2, 'both TypeScript checks are required')
        for label, pin in [('oldest', b'6.0.3'), ('newest', b'7.0.2')]:
            versions = [command for command in commands if len(command) == 3 and command[0] == 'node' and f'tsc-{label}' in command[1] and command[-1] == '--version']
            require(len(versions) == 1, 'TypeScript version evidence missing')
            version(versions[0], re.escape(pin))
    else:
        version(['java', '-version'], rb'version "25[.\"]')
        builds = [command for command in commands if '-language-version' in command]
        require(len(builds) == 1, 'Kotlin build missing')
        command = builds[0]
        for flag, value in [('-language-version', '2.2'), ('-api-version', '2.2'), ('-jvm-target', '21')]:
            require(command[command.index(flag) + 1] == value, f'Kotlin {flag} differs')
        require('-Werror' in command, 'Kotlin warnings are not errors')
        versions = [command for command in commands if 'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler' in command and command[-1] == '-version']
        require(len(versions) == 1, 'Kotlin compiler version evidence missing')
        version(versions[0], rb'kotlinc-jvm 2\.4\.10\b')


def audit(folder, sha, allow_dirty=False):
    summaries = []
    for variant in VARIANTS:
        prefix = f'l8-{variant}-native-'
        report = json.loads((folder / f'{prefix}report.json').read_text())
        require(report['sha'] == sha and report['task'] == 'M2-03' and report['variant'] == variant, 'report identity differs')
        require(report['checksComplete'] is True and report['taskComplete'] is False, 'incomplete checks or false task completion')
        metadata = {}
        for row in report['commands']:
            name = Path(row['metadata']).name
            require(name.startswith(prefix) and name not in metadata, 'wrong or repeated command record')
            record = json.loads((folder / name).read_text())
            require(record['sha'] == sha, 'command revision differs')
            require(allow_dirty or record['trackedChanges'] is False, 'command ran on modified tracked sources')
            require(record['exit'] == record['commandExit'] == row['exit'], 'command exits disagree')
            stdout = (folder / Path(record['stdout']).name).read_bytes()
            stderr = (folder / Path(record['stderr']).name).read_bytes()
            metadata[name] = (record, dict(exit=record['exit'], stdout=stdout, stderr=stderr))

        def read(row):
            name = Path(row['metadata']).name
            require(name in metadata, 'check has no command record')
            return metadata[name]

        expected = {(case, mode, values) for case, values in oracle.cases() for mode in ('checked', 'proved')}
        actual = set()
        exercised = set()
        for row in report['checks']:
            case, mode, values = row['case'], row['mode'], tuple(row['values'])
            key = case, mode, values
            require(key in expected and key not in actual, 'missing, repeated or unexpected case')
            actual.add(key)
            record, outcome = read(row)
            name = Path(row['metadata']).name
            require(name not in exercised, 'multiple checks share a command')
            exercised.add(name)
            require(record['command'][-5:] == [mode, case, *map(str, values)], 'case argv differs')
            require(outcome == oracle.outcome(case, *values), 'native output, trace or trap differs')
        require(actual == expected, 'case matrix is incomplete')
        require(len(report['controls']) == len(oracle.CONTROLS), 'negative controls are incomplete')
        for row, (mode, case, *values) in zip(report['controls'], oracle.CONTROLS):
            require((row['mode'], row['case'], row['values'], row['rejected']) == (mode, case, values, True), 'negative control identity differs')
            record, outcome = read(row)
            name = Path(row['metadata']).name
            require(name not in exercised, 'negative control shares a command')
            exercised.add(name)
            require(record['command'][-5:] == [mode, case, *map(str, values)], 'negative control argv differs')
            wrong = dict(exit=0, stdout=b'100\n', stderr=b'') if mode != 'wrong_put' else dict(
                exit=70, stdout=b'f ran\n', stderr=b'canoa: trap: index out of range\n')
            require(outcome == wrong and outcome != oracle.outcome(case, *values), 'negative control did not expose the intended error')
        setup = [record for name, (record, outcome) in metadata.items() if name not in exercised]
        require(all(record['exit'] == 0 for record in setup), 'a setup command failed')
        commands = [record['command'] for record in setup]

        require(sum(command[:3] == ['cargo', '+1.98', 'run'] and command[-2:] == ['--bin', 'edge-marks'] for command in commands) == 1, 'computed edge marks missing')

        snapshots = {}
        for relative, digest in report['sourceHashes'].items():
            require(re.fullmatch(r'[a-f0-9]{64}', digest), 'invalid source hash')
            if relative.startswith('target/'):
                require(relative in report['inputSnapshots'], 'generated input has no snapshot')
                content = (folder / Path(report['inputSnapshots'][relative]).name).read_bytes()
                snapshots[Path(relative).name] = content
            else:
                content = (ROOT / relative).read_bytes()
            require(hashlib.sha256(content).hexdigest() == digest, f'source hash differs: {relative}')
        for suffix in ('rs', 'swift', 'kt', 'ts'):
            require(f'Edges.{suffix}' in snapshots, 'a generated native source is missing')
        verify_profile(report, variant, metadata, snapshots)
        summaries.append(dict(variant=variant, checks=len(actual), controls=len(report['controls'])))
    return summaries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    parser.add_argument('--sha', required=True)
    parser.add_argument('--allow-dirty', action='store_true', help='local development only; never final lab evidence')
    args = parser.parse_args()
    print(json.dumps(audit(args.evidence, args.sha, args.allow_dirty), indent=2))


if __name__ == '__main__':
    main()
