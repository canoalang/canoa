"""Independently audit all ten hosted L7 datasets before publishing a conclusion."""
import argparse
import base64
from functools import lru_cache
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import sys

import oracle
import run as collector

HOSTS = ('ubuntu-24.04', 'xcode-27')
VARIANTS = ('swift', 'swift-mainactor', 'node', 'bun', 'kotlin')
TS_FLAGS = ('strict', 'noUncheckedIndexedAccess', 'exactOptionalPropertyTypes', 'erasableSyntaxOnly',
            'verbatimModuleSyntax', 'isolatedDeclarations', 'noImplicitOverride',
            'noPropertyAccessFromIndexSignature', 'noImplicitReturns', 'noFallthroughCasesInSwitch',
            'noUnusedLocals', 'noUnusedParameters')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def retained(root, relative):
    path = Path(relative)
    require(not path.is_absolute() and '..' not in path.parts, 'invalid artifact path')
    return root / path.name


@lru_cache(maxsize=None)
def expected(workload, n):
    return oracle.expected(workload, n)


def typescript_config(snapshots):
    configs = [json.loads(base64.b64decode(data, validate=True)) for path, data in snapshots.items()
               if path.endswith('/tsconfig.json')]
    require(len(configs) == 1, 'one TypeScript config snapshot required')
    options = configs[0]['compilerOptions']
    require(all(options.get(flag) is True for flag in TS_FLAGS), 'incomplete strict TypeScript profile')


def ratios(trials):
    values = {}
    for role in ('reference', 'candidate'):
        kept = [r for r in trials if r['role'] == role and r['pair'] > 0]
        size = [r for r in kept if r['phase'] == 'size']
        zero = [r for r in kept if r['phase'] == 'zero']
        require(len(size) == len(zero) == 10, 'ten retained trials required per role and phase')
        net = statistics.median(r['seconds'] for r in size) - statistics.median(r['seconds'] for r in zero)
        rss = statistics.median(r['rssKB'] for r in size)
        require(net > 0 and rss > 0, 'nonpositive net time or unavailable RSS')
        values[role] = dict(netSeconds=net, peakRssKB=rss,
                            size=statistics.median(r['seconds'] for r in size),
                            zero=statistics.median(r['seconds'] for r in zero))
    return (values['candidate']['netSeconds'] / values['reference']['netSeconds'],
            values['candidate']['peakRssKB'] / values['reference']['peakRssKB'],
            values['candidate']['netSeconds'] - values['reference']['netSeconds'], values)


def audit(path):
    root = path.parent
    match = re.fullmatch(r'l7-measurements-(ubuntu-24\.04|xcode-27)-(swift|swift-mainactor|node|bun|kotlin)-(\d+)-(\d+)', root.name)
    require(match is not None, 'retain the workflow artifact directory name')
    host, variant, run_id, attempt = match.groups()
    report = json.loads(path.read_text())
    require((report['variant'], report['runId'], report['runAttempt']) == (variant, run_id, attempt), 'run identity differs')
    require(report['phase'] == 'measurements' and report['collectionComplete'] and report['checksComplete'], 'collection incomplete')
    require(report['taskComplete'] is False and report['labGate'] == 'not-evaluated', 'collector must not adopt a representation')
    require(report['formalFixedHostBaseline'] == 'unverified', 'fixed-host baseline was not established')
    require(report['foreignStringPolicy'] == 'unchecked in 0.1; validation is a separate cost experiment', 'boundary policy differs')
    require(isinstance(report['size'], int) and report['size'] >= 100, 'invalid size')
    swift = variant.startswith('swift')
    native = 'Text.swift' if swift else 'Boundary.kt' if variant == 'kotlin' else 'boundary.ts'
    inputs = {'labs/swift-text/run.py', 'labs/swift-text/oracle.py', 'ci/record.py',
              'labs/parameter-modes/measure.py', 'labs/parameter-modes/workload_oracle.py',
              f'labs/swift-text/src/{native}'}
    require({p for p in report['sourceHashes'] if not p.startswith('target/')} == inputs, 'repository input scope differs')
    snapshots = {}
    for relative, digest in report['sourceHashes'].items():
        if relative.startswith('target/'):
            source = retained(root, report['inputSnapshots'][relative])
        else:
            require(relative in inputs, 'unexpected repository input')
            source = collector.ROOT / relative
        content = source.read_bytes()
        require(hashlib.sha256(content).hexdigest() == digest, f'input hash differs: {relative}')
        if relative.startswith('target/'):
            snapshots[relative] = base64.b64encode(content).decode('ascii')
    copies = [p for p in snapshots if p.endswith('/' + native)]
    if variant != 'kotlin':
        require(len(copies) == 1, 'one compiled native source snapshot required')
        require(base64.b64decode(snapshots[copies[0]]) == (collector.LAB / 'src' / native).read_bytes(), 'compiled source differs')
    if variant in ('node', 'bun'):
        typescript_config(snapshots)
    require(bool(report['binaryHashes']) == (swift or variant == 'kotlin'), 'binary fingerprint scope differs')
    for relative, digest in report['binaryHashes'].items():
        require(relative.startswith('target/') and '..' not in Path(relative).parts and re.fullmatch('[0-9a-f]{64}', digest), 'invalid binary fingerprint')
    if variant == 'kotlin':
        pins = report['kotlinJarHashes']
        require(len(pins) == 7 and all(re.fullmatch('[0-9a-f]{64}', v) for v in pins.values()), 'Kotlin artifact fingerprint scope differs')
        require(any(name.startswith('kotlinx-coroutines-core-jvm') and digest ==
                    '5ca175b38df331fd64155b35cd8cae1251fa9ee369709b36d42e0a288ccce3fd'
                    for name, digest in pins.items()), 'coroutines pin differs')
    streams = report['streamsBase64']
    for digest, encoded in streams.items():
        require(hashlib.sha256(base64.b64decode(encoded, validate=True)).hexdigest() == digest, 'stream dictionary hash differs')
    commands = {}
    records = {}
    compact_commands = []
    negative = {r['metadata'] for r in report['checks'] if r['kind'] == 'negative-control'}
    for row in report['commands']:
        require(row['metadata'] not in commands, 'duplicate command metadata')
        metadata = json.loads(retained(root, row['metadata']).read_text())
        code = 7 if row['metadata'] in negative else 0
        require(metadata['sha'] == report['sha'] and metadata['trackedChanges'] is False, 'command revision or tracked state differs')
        require(metadata['run'] == run_id and metadata['attempt'] == attempt, 'command workflow identity differs')
        require(all(metadata[key] == report[field] for key, field in
                    [('platform', 'host'), ('machine', 'machine'), ('image', 'image'), ('imageVersion', 'imageVersion')]),
                'command host context differs')
        require(metadata['exit'] == metadata['commandExit'] == row['exit'] == code, 'unexpected command exit')
        require(math.isfinite(metadata['elapsedSeconds']) and metadata['elapsedSeconds'] >= 0, 'invalid command elapsed time')
        for field in ('stdout', 'stderr'):
            content = retained(root, metadata[field]).read_bytes()
            require(hashlib.sha256(content).hexdigest() == row[field], f'{field} hash differs')
            require(base64.b64decode(streams[row[field]], validate=True) == content, 'raw stream differs')
        commands[row['metadata']] = metadata
        records[row['metadata']] = row
        compact_commands.append(dict(row, record=metadata))
    used = set()

    def check(row, arguments, output, code=0):
        require(row['metadata'] in commands and row['metadata'] not in used, 'missing or reused command')
        used.add(row['metadata'])
        metadata = commands[row['metadata']]
        require(metadata['command'] == [*report['program'], *arguments] and row['exit'] == code, 'checked native command differs')
        require(all(row[field] == records[row['metadata']][field] for field in ('stdout', 'stderr')), 'checked stream differs from command')
        require(base64.b64decode(streams[row['stdout']]) == output, 'checked output differs from oracle')
        return metadata

    require([r['kind'] for r in report['checks']] == (['facts', 'negative-control'] if swift else ['facts']), 'semantic check coverage differs')
    check(report['checks'][0], ['facts'], oracle.facts(swift))
    if swift:
        check(report['checks'][1], ['native-control'], b'native canonical map collapsed keys\n', 7)
    workloads = ('map-cache', 'text-scan', 'ascii-count') if swift else ('ascii', 'bmp', 'pairs', 'invalid-end')
    require([r['workload'] for r in report['comparisons']] == list(workloads), 'workload coverage differs')
    for case in report['comparisons']:
        workload = case['workload']
        checks = [(n, role) for n in dict.fromkeys((report['size'] // 100, 1, 0)) for role in ('reference', 'candidate')]
        require([(r['n'], r['role']) for r in case['checks']] == checks, 'preflight coverage differs')
        for row in case['checks']:
            check(row, [workload, row['role'], str(row['n'])], expected(workload, row['n']))
        order = [(phase, pair, role) for phase in ('size', 'zero') for pair in range(11) for role in ('reference', 'candidate')]
        require([(r['phase'], r['pair'], r['role']) for r in case['trials']] == order, 'trial order differs')
        for row in case['trials']:
            require(row['metadata'] in commands and row['metadata'] not in used, 'missing or reused trial')
            used.add(row['metadata'])
            metadata = commands[row['metadata']]
            n = report['size'] if row['phase'] == 'size' else 0
            require(row['n'] == n and row['exit'] == 0 and row['seconds'] == metadata['elapsedSeconds'], 'trial values differ')
            require(isinstance(row['rssKB'], int) and row['rssKB'] >= 0, 'invalid RSS')
            timer = '/usr/bin/time' if host == 'ubuntu-24.04' else 'gtime'
            command = metadata['command']
            require(command[:4] == [timer, '-f', '%M', '-o'] and command[5:] ==
                    ['--', *report['program'], workload, row['role'], str(n)], 'timed native command differs')
            require(command[4].endswith('/' + row['rss']), 'RSS output path differs')
            raw_rss = retained(root, row['rss']).read_text()
            require(re.fullmatch(r'\d+\s*', raw_rss) is not None and int(raw_rss) == row['rssKB'], 'retained RSS differs')
            for field in ('stdout', 'stderr'):
                require(row[field] == records[row['metadata']][field], 'trial stream differs from command')
            require(base64.b64decode(streams[row['stdout']]) == expected(workload, n), 'timed output differs from oracle')
        time, memory, added, medians = ratios(case['trials'])
        require(all(math.isclose(value, case['medians'][role][key], rel_tol=1e-12)
                    for role, fields in medians.items() for key, value in fields.items()), 'reported absolute medians differ')
        require(math.isclose(time, case['timeRatio'], rel_tol=1e-12) and
                math.isclose(memory, case['memoryRatio'], rel_tol=1e-12), 'reported ratios differ')
        budget = 1.5 if swift and workload != 'ascii-count' else None
        require(case['budget'] == budget and case['withinBudget'] ==
                (None if budget is None else time <= budget and memory <= budget), 'budget verdict differs')
        if not swift:
            require(case['checksPerformed'] == report['size'] * 128 and
                    math.isclose(added, case['addedNetSeconds'], rel_tol=1e-12, abs_tol=1e-15), 'boundary cost differs')
    setup = [metadata for name, metadata in commands.items() if name not in used]
    def version(command, pattern):
        found = []
        for row in report['commands']:
            if commands[row['metadata']]['command'] == command:
                found.append(base64.b64decode(streams[row['stdout']]) + base64.b64decode(streams[row['stderr']]))
        require(len(found) == 1 and re.search(pattern, found[0]), 'tool version differs')
    version(['/usr/bin/time' if host == 'ubuntu-24.04' else 'gtime', '--version'], rb'GNU [Tt]ime')
    if swift:
        version(['swift', '--version'], rb'Swift version 6\.4\.2\b')
        builds = [m['command'] for m in setup if m['command'][:4] == ['swift', 'build', '-c', 'release']
                  and m['command'][-1] != '--show-bin-path']
        require(len(builds) == 1 and '-warnings-as-errors' in builds[0], 'strict Swift release build missing')
        require(('-default-isolation' in builds[0]) == (variant == 'swift-mainactor'), 'Swift isolation configuration differs')
        if variant == 'swift-mainactor':
            require(builds[0][-4:] == ['-Xswiftc', '-default-isolation', '-Xswiftc', 'MainActor'], 'MainActor flags differ')
        if host == 'xcode-27':
            require(any(m['command'] == ['xcrun', '--sdk', 'macosx', '--show-sdk-path'] for m in setup), 'Apple SDK check missing')
    elif variant in ('node', 'bun'):
        version(['node', '--version'], rb'^v26\.14\.0\s*$')
        if variant == 'bun':
            version(['bun', '--version'], rb'^1\.4\.')
        for label, pin in [('oldest', b'6.0.3'), ('newest', b'7.0.2')]:
            versions = [m['command'] for m in setup if len(m['command']) == 3 and m['command'][0] == 'node'
                        and m['command'][1].endswith(f'/tsc-{label}/bin/tsc') and m['command'][2] == '--version']
            require(len(versions) == 1, 'TypeScript version check missing')
            version(versions[0], re.escape(pin))
            require(any(m['command'][:2] == versions[0][:2] and m['command'][2:3] == ['-p'] for m in setup), 'TypeScript compile missing')
    else:
        version(['java', '-version'], rb'version "25[.\"]')
        versions = [m['command'] for m in setup if m['command'][-1:] == ['-version']
                    and 'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler' in m['command']]
        require(len(versions) == 1, 'Kotlin compiler version check missing')
        version(versions[0], rb'kotlinc-jvm 2\.4\.10\b')
        builds = [m['command'] for m in setup if 'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler' in m['command']
                  and '-d' in m['command']]
        flags = ['-language-version', '2.2', '-api-version', '2.2', '-Werror', '-jvm-target', '21']
        require(len(builds) == 1 and '-language-version' in builds[0], 'Kotlin build missing')
        position = builds[0].index('-language-version')
        require(builds[0][position:position + len(flags)] == flags, 'strict Kotlin flags differ')
    compact = dict(report, hostLabel=host, commands=compact_commands, generatedInputsBase64=snapshots)
    compact.pop('inputSnapshots')
    return host, variant, compact


def assess(reports):
    require(len(reports) == 10 and {(h, v) for h, v, _ in reports} ==
            {(h, v) for h in HOSTS for v in VARIANTS}, 'need exactly ten complete host/variant reports')
    require(len({r['size'] for _, _, r in reports}) == 1, 'input size differs')
    rows = [c for _, v, r in reports if v.startswith('swift') for c in r['comparisons'] if c['budget'] is not None]
    require(len(rows) == 8, 'eight budgeted Swift comparisons required')
    return dict(nativeStorageMeetsL7=all(r['withinBudget'] for r in rows),
                representationConclusion='written review required',
                formalFixedHostBaseline='unverified', foreignStringPolicy='unchecked in 0.1',
                producerRevisions=sorted({r['sha'] for _, _, r in reports}),
                workflowRuns=sorted({r['runId'] for _, _, r in reports}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--input', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=collector.LAB / 'results')
    args = parser.parse_args()
    try:
        reports = [audit(p) for p in sorted(args.input.rglob('l7-*-report.json'))]
        assessment = assess(reports)
        args.output.mkdir(parents=True, exist_ok=True)
        lines = ['# L7 hosted ratios', '', 'All raw trials and streams are in adjacent JSON files.', '',
                 '| Workload | Host / variant | Time ratio | RSS ratio | Added seconds | Verdict |',
                 '| --- | --- | ---: | ---: | ---: | --- |']
        for host, variant, report in reports:
            (args.output / f'{host}-{variant}.json').write_text(json.dumps(report, separators=(',', ':')) + '\n')
            for case in report['comparisons']:
                verdict = 'unbudgeted' if case['budget'] is None else 'pass' if case['withinBudget'] else 'fail'
                added = f"{case['addedNetSeconds']:.6f}" if 'addedNetSeconds' in case else '—'
                lines.append(f"| {case['workload']} | {host} / {variant} | {case['timeRatio']:.6f} | {case['memoryRatio']:.6f} | {added} | {verdict} |")
        (args.output / 'ratios.md').write_text('\n'.join(lines) + '\n')
        (args.output / 'assessment.json').write_text(json.dumps(assessment, indent=2) + '\n')
        print(json.dumps(assessment, indent=2))
        return 0
    except (ValueError, OSError, KeyError, TypeError, IndexError) as error:
        print(f'L7 audit failed: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
