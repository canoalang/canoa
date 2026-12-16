"""Audit packed L8 kernel evidence independently of the collector's summaries."""
import argparse
import base64
import hashlib
import json
import math
from pathlib import Path
import re
import statistics

from audit_native import ROOT, VARIANTS, require, verify_profile
import kernel_oracle as oracle

FORMS = ('checked', 'proved', 'reference', 'wrapping32')
REPEATS = dict(sum=500, sumBytes=1000, dot=100, fib=2, sieve=2, format=5, bsearch=5, matmul=40)
COMPARISONS = (('proved-native', 'reference', 'proved'), ('checked-native', 'reference', 'checked'),
               ('proved-wrapping32', 'wrapping32', 'proved'))


def decode(encoded):
    return base64.b64decode(encoded, validate=True)


def audit(report, sha, allow_dirty=False, measurements=False):
    variant = report['variant']
    require(variant in VARIANTS and report['sha'] == sha and report['task'] == 'M2-03', 'report identity differs')
    require(report['checksComplete'] is True and report['taskComplete'] is False, 'incomplete checks or false task completion')
    require(report['phase'] == ('measurements' if measurements else 'kernel-correctness'), 'wrong evidence phase')
    require(report['collectionComplete'] is measurements, 'incorrect collection completion')
    require(report['formalFixedHostBaseline'] == 'unverified' and report['labGate'] == 'not-evaluated', 'unsupported gate claim')
    require(not report.get('integrityError'), 'collection integrity failed')
    streams = {key: decode(value) for key, value in report['streamsBase64'].items()}
    require(all(hashlib.sha256(data).hexdigest() == key for key, data in streams.items()), 'stream hash differs')
    metadata = {}
    order = {}
    for index, row in enumerate(report['commands']):
        name = row['metadata']
        require(Path(name).name.startswith(f'l8-{variant}-kernels-') and name not in metadata, 'wrong or repeated command')
        record = report['rawMetadata'][name]
        require(record['sha'] == sha and (allow_dirty or record['trackedChanges'] is False), 'wrong revision or modified sources')
        require(all(record[key] == report[field] for key, field in
                    [('platform', 'host'), ('machine', 'machine'), ('image', 'image'), ('imageVersion', 'imageVersion'),
                     ('run', 'runId'), ('attempt', 'runAttempt')]), 'command host or workflow identity differs')
        require(record['exit'] == record['commandExit'] == row['exit'], 'command exits disagree')
        require(math.isfinite(record['elapsedSeconds']) and record['elapsedSeconds'] >= 0, 'invalid elapsed time')
        metadata[name] = record, dict(exit=row['exit'], stdout=streams[row['stdout']], stderr=streams[row['stderr']])
        order[name] = index
    require(set(metadata) == set(report['rawMetadata']), 'unreferenced raw command records')
    snapshots = {}
    for relative, digest in report['sourceHashes'].items():
        require(not Path(relative).is_absolute() and '..' not in Path(relative).parts, 'invalid source path')
        content = decode(report['inputSnapshotsBase64'][relative]) if relative.startswith('target/') else (ROOT / relative).read_bytes()
        require(hashlib.sha256(content).hexdigest() == digest, f'source hash differs: {relative}')
        if relative.startswith('target/'):
            snapshots[Path(relative).name] = content
    for name in ('run_kernels.py', 'generate_kernels.py', 'kernel_oracle.py', 'kernels.cn', 'run_native.py'):
        require(f'labs/interval-proof/{name}' in report['sourceHashes'], 'missing producer source')
    lab = ROOT / 'labs/interval-proof'
    required = [*sorted((lab / 'src').rglob('*.rs')), *sorted((lab / 'kernels').glob('*.tmpl')),
                lab / 'Cargo.toml', lab / 'Cargo.lock', lab / 'generate.py', ROOT / 'ci/record.py',
                ROOT / 'labs/parameter-modes/measure.py', ROOT / 'labs/parameter-modes/workload_oracle.py']
    for target, suffix in [('rust', 'rs'), ('swift', 'swift'), ('kotlin', 'kt'), ('ts', 'ts')]:
        required.append(ROOT / f'crates/canoa_emit_{target}/runtime/cn_rt.{suffix}')
    require(all(str(path.relative_to(ROOT)) in report['sourceHashes'] for path in required), 'missing analysis, runtime or template source')
    suffix = 'swift' if variant.startswith('swift') else 'ts' if variant in ('node', 'bun') else 'kt' if variant == 'kotlin' else 'rs'
    require(f'Kernels.{suffix}' in snapshots and f'cn_rt.{suffix}' in snapshots, 'generated kernel or runtime source missing')
    verify_profile(report, variant, metadata, snapshots)
    hashes = report['binaryHashes']
    require(bool(hashes) == (variant not in ('node', 'bun')) and all(
        name.startswith('target/interval-kernels/') and '..' not in Path(name).parts and re.fullmatch('[0-9a-f]{64}', digest)
        for name, digest in hashes.items()), 'binary fingerprints differ')
    program = metadata[report['checks'][0]['metadata']][0]['command'][:-4]
    if variant in ('node', 'bun'):
        require(len(program) == 2 and program[0] == variant and program[1].endswith(
            f'/target/interval-kernels/{variant}/generated/Kernels.ts'), 'TypeScript program differs')
    elif variant == 'kotlin':
        require(len(program) == 4 and program[:2] == ['java', '-cp'] and program[-1] == 'KernelsKt' and
                any(name.endswith('/KernelsKt.class') for name in hashes), 'Kotlin program differs')
        jars = report['kotlinJarHashes']
        require(len(jars) == 7 and all(re.fullmatch('[0-9a-f]{64}', value) for value in jars.values()) and any(
            name.startswith('kotlinx-coroutines-core-jvm') and digest ==
            '5ca175b38df331fd64155b35cd8cae1251fa9ee369709b36d42e0a288ccce3fd'
            for name, digest in jars.items()), 'Kotlin artifact pins differ')
    else:
        require(len(program) == 1 and len(hashes) == 1 and program[0].endswith('/' + next(iter(hashes))), 'native program differs')
    commands = [record['command'] for record, _ in metadata.values()]
    require(sum(command[:3] == ['cargo', '+1.98', 'run'] and command[-1].endswith('/interval-proof/Cargo.toml')
                for command in commands) == 1, 'computed kernel marks missing')
    exercised = set()
    last = -1

    def check(row, workload, form, repeats, size, stress=False):
        nonlocal last
        require((row['workload'], row['form'], row['repeats'], row['size'], row['stress']) ==
                (workload, form, repeats, size, stress), 'case matrix differs')
        name = row['metadata']
        require(name in metadata and name not in exercised and order[name] > last, 'case missing, shared or out of order')
        last = order[name]
        exercised.add(name)
        record, outcome = metadata[name]
        require(record['command'] == [*program, form, workload, str(repeats), str(size)], 'case argv differs')
        expected = dict(exit=0, stdout=b'2295000000\n', stderr=b'') if workload == 'wide-bytes' else dict(
            exit=70, stdout=b'', stderr=b'canoa: trap: integer overflow\n') if stress else dict(
            exit=0, stdout=oracle.expected(workload, repeats, size), stderr=b'')
        require(outcome == expected, 'kernel output or overflow trap differs')

    expected_checks = []
    for workload in oracle.WORKLOADS:
        for size in (0, 1, 9):
            for repeats in (0, 1, 3):
                for form in FORMS:
                    expected_checks.append((workload, form, repeats, size, False))
        expected_checks.extend((workload, form, 1, oracle.SIZES[workload], False) for form in FORMS)
    for workload in ('overflow-sum', 'overflow-dot', 'overflow-format', 'overflow-sieve', 'wide-bytes'):
        expected_checks.extend((workload, form, 1, 0, True) for form in ('checked', 'proved'))
    require(len(report['checks']) >= len(expected_checks), 'incomplete kernel cases')
    for row, expected in zip(report['checks'], expected_checks):
        check(row, *expected)
    base_count = len(expected_checks)
    if measurements:
        require(report['sizes'] == oracle.SIZES and report['repeats'] == REPEATS, 'dataset or fixed repetitions differ')
        hardware = report['hardware']
        require(hardware['models'] and all(hardware['models']) and hardware['logicalCores'] > 0 and
                hardware['probeNodeVersion'] == '26.14.0' and report['kernel'], 'hardware evidence missing')
        probes = [(record, outcome) for record, outcome in metadata.values() if record['command'][:3] ==
                  ['node', '--input-type=module', '-e']]
        require(len(probes) == 1 and json.loads(probes[0][1]['stdout']) == hardware, 'CPU probe differs')
        require(any(b'GNU ' in outcome['stdout'] + outcome['stderr'] and record['command'][-1:] == ['--version']
                    for record, outcome in metadata.values()), 'GNU time version missing')
        require(len(report['comparisons']) == 24, 'comparison matrix incomplete')
        preflights = []
        for comparison, (workload, (name, reference, candidate)) in zip(report['comparisons'],
                ((w, c) for w in oracle.WORKLOADS for c in COMPARISONS)):
            size = REPEATS[workload]
            extent = oracle.SIZES[workload]
            budget = 4.0 if variant == 'kotlin' and workload == 'matmul' else 2.2 if variant == 'kotlin' else 2.0
            require((comparison['workload'], comparison['name'], comparison['reference'], comparison['candidate'],
                     comparison['extent'], comparison['size'], comparison['startValue']) ==
                    (workload, name, reference, candidate, extent, size, budget), 'comparison identity differs')
            cases = [(workload, form, n, extent, False) for form in (reference, candidate)
                     for n in dict.fromkeys((size // 100, 1, 0))]
            require(len(comparison['checks']) == len(cases), 'missing preflight')
            for row, expected in zip(comparison['checks'], cases):
                check(row, *expected)
                preflights.append(row)
            trials = comparison['trials']
            require(len(trials) == 44, 'missing timed trial')
            schedule = [(phase, n, pair, role, form) for phase, n in [('size', size), ('zero', 0)]
                        for pair in range(11) for role, form in [('reference', reference), ('candidate', candidate)]]
            for row, (phase, n, pair, role, form) in zip(trials, schedule):
                require((row['workload'], row['form'], row['role'], row['phase'], row['pair'], row['n']) ==
                        (workload, form, role, phase, pair, n), 'trial order or identity differs')
                key = row['metadata']
                require(key in metadata and key not in exercised and order[key] > last, 'shared or reordered trial')
                last = order[key]
                exercised.add(key)
                record, outcome = metadata[key]
                command = record['command']
                timer = '/usr/bin/time' if report['host'].startswith('Linux') else 'gtime'
                require(command[:4] == [timer, '-f', '%M', '-o'] and command[5] == '--' and Path(command[4]).name == Path(row['rss']).name
                        and command[6:] == [*program, form, workload, str(n), str(extent)], 'timed command differs')
                require(outcome == dict(exit=0, stdout=oracle.expected(workload, n, extent), stderr=b''), 'timed output differs')
                require(row['seconds'] == record['elapsedSeconds'] and re.fullmatch(r'\d+\s*', row['rssRaw']) and
                        row['rssKB'] == int(row['rssRaw']) > 0, 'timing or RSS differs')
            medians = {}
            for role in ('reference', 'candidate'):
                medians[role] = {phase: statistics.median(r['seconds'] for r in trials if r['role'] == role and
                                 r['phase'] == phase and r['pair'] > 0) for phase in ('size', 'zero')}
                medians[role]['netSeconds'] = medians[role]['size'] - medians[role]['zero']
                medians[role]['peakRssKB'] = statistics.median(r['rssKB'] for r in trials if r['role'] == role and
                                                            r['phase'] == 'size' and r['pair'] > 0)
                require(medians[role]['netSeconds'] > 0, 'the size is too small')
            time = medians['candidate']['netSeconds'] / medians['reference']['netSeconds']
            rss = medians['candidate']['peakRssKB'] / medians['reference']['peakRssKB']
            require(comparison['medians'] == medians and comparison['timeRatio'] == time and comparison['memoryRatio'] == rss and
                    comparison['budget'] == budget and comparison['withinBudget'] == (time <= budget and rss <= budget), 'summary differs')
        require(report['checks'][base_count:] == preflights, 'preflight inventory differs')
    else:
        require(len(report['checks']) == base_count and report['comparisons'] == [], 'unexpected measurement data')
    require(all(record['exit'] == 0 for name, (record, _) in metadata.items() if name not in exercised), 'setup failed')
    return dict(variant=variant, checks=len(report['checks']), comparisons=len(report['comparisons']),
                timed=sum(len(c['trials']) for c in report['comparisons']))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--sha', required=True)
    parser.add_argument('--allow-dirty', action='store_true', help='local development only')
    parser.add_argument('--measurements', action='store_true')
    args = parser.parse_args()
    print(json.dumps(audit(json.loads(args.report.read_text()), args.sha, args.allow_dirty, args.measurements), indent=2))


if __name__ == '__main__':
    main()
