"""Audit twelve downloaded L6 artifacts and persist raw trials plus the assessment."""
import argparse
import base64
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import sys

import measure
import workload_oracle

HOSTS = ('ubuntu-24.04', 'xcode-27')
ALIASES = {'reducer': [('every', ['every', 'some', 'two', 'take'])],
           'reducer-history': [('every', ['every', 'some', 'two', 'take'])],
           'machine': [('every', ['every']), ('some', ['some', 'two', 'take'])],
           'tree': [('every', ['every']), ('some', ['some', 'take']), ('two', ['two'])],
           'chain': [('every', ['every']), ('some', ['some', 'take']), ('two', ['two'])]}
FALLBACK = dict(reducer='every', machine='take', tree='every', chain='every')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def artifact(root, relative):
    path = Path(relative)
    require(not path.is_absolute() and '..' not in path.parts, 'invalid artifact path')
    return root / path.name


def medians(rows):
    values = {}
    for role in ('reference', 'candidate'):
        retained = [r for r in rows if r['role'] == role and r['pair'] != 0]
        size = [r for r in retained if r['phase'] == 'size']
        zero = [r for r in retained if r['phase'] == 'zero']
        require(len(size) == len(zero) == 10, 'ten retained samples required per phase/role')
        net = statistics.median(r['seconds'] for r in size) - statistics.median(r['seconds'] for r in zero)
        memory = statistics.median(r['rssKB'] for r in size)
        require(net > 0 and memory > 0, 'nonpositive net time or unavailable peak memory')
        values[role] = (net, memory)
    return (values['candidate'][0] / values['reference'][0],
            values['candidate'][1] / values['reference'][1])


def audit(path):
    root = path.parent
    match = re.fullmatch(r'l6-measurements-(ubuntu-24\.04|xcode-27)-(node|bun|rust|swift|swift-mainactor|kotlin)-(\d+)-(\d+)', root.name)
    require(match is not None, 'artifact directory must retain its workflow artifact name')
    host, variant, run_id, attempt = match.groups()
    report = json.loads(path.read_text())
    require(report['variant'] == variant and report['runId'] == run_id and report['runAttempt'] == attempt, 'run identity differs')
    require(report['collectionComplete'] and report['checksComplete'] and report['phase'] == 'measurements', 'collection incomplete')
    require(report['taskComplete'] is False and report['labGate'] == 'not-evaluated', 'collector must not adopt a rule')
    require(report['workloads'] == list(measure.WORKLOADS) and report['size'] >= 100, 'workload scope differs')
    language = 'ts' if variant in ('node', 'bun') else 'swift' if variant.startswith('swift') else variant
    require(report['target'] == language, 'target differs')
    ports = {'ts': ('copy-modes.ts', 'workloads.ts'), 'rust': ('copy-modes.rs', 'workloads.rs'),
             'swift': ('copy-modes.swift', 'workloads.swift'), 'kotlin': ('CopyModes.kt', 'Workloads.kt')}[language]
    repo_inputs = {'labs/parameter-modes/measure.py', 'labs/parameter-modes/workload_oracle.py', 'ci/record.py'}
    repo_inputs.update(f'labs/parameter-modes/src/{name}' for name in ports)
    require({p for p in report['sourceHashes'] if not p.startswith('target/')} == repo_inputs, 'repository input scope differs')
    generated = {}
    for relative, digest in report['sourceHashes'].items():
        if relative.startswith('target/ci-evidence/'):
            source = artifact(root, relative)
        elif relative.startswith('target/'):
            source = artifact(root, report['inputSnapshots'][relative])
        else:
            require(relative in repo_inputs, 'unexpected repository input')
            source = measure.ROOT / relative
        content = source.read_bytes()
        require(hashlib.sha256(content).hexdigest() == digest, f'input hash differs: {relative}')
        if relative.startswith('target/'):
            generated[digest] = base64.b64encode(content).decode('ascii')
    marker = dict(rust='const TRACE: bool = true;', swift='let TRACE = true',
                  kotlin='private const val TRACE = true', ts='const TRACE = true')[language]
    for kind, original in zip(('e9', 'work'), ports):
        source = measure.LAB / 'src' / original
        generated_path = root / f'l6-bench-{variant}-{kind}{source.suffix}'
        require(generated_path.read_text() == source.read_text().replace(marker, marker.replace('true', 'false')),
                'release source differs beyond its trace constant')
    streams = dict(report['streamsBase64'])
    for digest, encoded in streams.items():
        require(hashlib.sha256(base64.b64decode(encoded, validate=True)).hexdigest() == digest, 'stream hash differs')
    commands = {}
    for record in report['commands']:
        metadata = json.loads(artifact(root, record['metadata']).read_text())
        require(metadata['sha'] == report['sha'] and metadata['trackedChanges'] is False, 'command revision/state differs')
        require(metadata['exit'] == record['exit'] == 0 and metadata['commandExit'] == 0, 'a command failed')
        commands[record['metadata']] = metadata
    expected_rows = [(workload, candidate, aliases) for workload in measure.WORKLOADS for candidate, aliases in ALIASES[workload]]
    require([(r['workload'], r['candidate'], r['aliases']) for r in report['comparisons']] == expected_rows, 'mode coverage differs')
    trial_commands = set()
    for case in report['comparisons']:
        require(case['size'] == report['size'], 'comparison size differs')
        order = [(phase, pair, role) for phase in ('size', 'zero') for pair in range(11) for role in ('reference', 'candidate')]
        require([(r['phase'], r['pair'], r['role']) for r in case['trials']] == order, 'paired trial order differs')
        checks = [(n, role) for n in dict.fromkeys((report['size'] // 100, 1, 0)) for role in ('reference', 'candidate')]
        require([(r['n'], r['role']) for r in case['checks']] == checks, 'output check coverage differs')
        for row in case['checks'] + case['trials']:
            require(row['exit'] == 0 and math.isfinite(row['seconds']) and row['seconds'] >= 0 and row['rssKB'] >= 0, 'invalid trial values')
            if row['phase'] != 'check':
                require(row['n'] == (report['size'] if row['phase'] == 'size' else 0), 'trial input differs')
            metadata = commands[row['metadata']]
            require(row['metadata'] not in trial_commands, 'a command was reused')
            trial_commands.add(row['metadata'])
            require(metadata['elapsedSeconds'] == row['seconds'], 'wall time differs from native recorder')
            mode = 'reference' if row['role'] == 'reference' else case['candidate']
            workload = case['workload']
            kind = 'e9' if workload in ('tree', 'chain') else 'work'
            args = [workload, str(16 if workload == 'tree' else 3000), mode] if kind == 'e9' else [workload, mode]
            command = metadata['command']
            timer = '/usr/bin/time' if host == 'ubuntu-24.04' else 'gtime'
            require(command[:4] == [timer, '-f', '%M', '-o'] and command[5:] == ['--', *report['programs'][kind], *args, str(row['n'])], 'native command differs')
            require(command[4].endswith('/' + row['rss']), 'RSS path differs')
            raw_rss = artifact(root, row['rss']).read_text()
            require(re.fullmatch(r'\d+\s*', raw_rss) is not None and int(raw_rss) == row['rssKB'], 'RSS differs from GNU time')
            for field in ('stdout', 'stderr'):
                content = artifact(root, metadata[field]).read_bytes()
                require(hashlib.sha256(content).hexdigest() == row[field], f'{field} differs from retained stream')
                require(base64.b64decode(streams[row[field]], validate=True) == content, 'stream dictionary differs')
            require(base64.b64decode(streams[row['stdout']]) == measure.expected(workload, mode, row['n'], report['target']), 'output differs from oracle')
        time_ratio, memory_ratio = medians(case['trials'])
        require(math.isclose(time_ratio, case['timeRatio'], rel_tol=1e-12) and math.isclose(memory_ratio, case['memoryRatio'], rel_tol=1e-12), 'reported ratios differ')
        budget = None if case['workload'] == 'reducer-history' else 1.5
        require(case['budget'] == budget and case['withinBudget'] == (None if budget is None else time_ratio <= 1.5 and memory_ratio <= 1.5), 'budget assessment differs')
    setup = []
    for relative, metadata in commands.items():
        if relative not in trial_commands:
            entry = dict(command=metadata['command'], exit=metadata['exit'])
            for field in ('stdout', 'stderr'):
                content = artifact(root, metadata[field]).read_bytes()
                digest = hashlib.sha256(content).hexdigest()
                streams[digest] = base64.b64encode(content).decode('ascii')
                entry[field] = digest
            setup.append(entry)
    compact = {k: v for k, v in report.items() if k not in ('commands', 'inputSnapshots', 'streamsBase64')}
    compact.update(hostLabel=host, setupCommands=setup, streamsBase64=streams, generatedInputsBase64=generated)
    for case in compact['comparisons']:
        for row in case['checks'] + case['trials']:
            row.pop('metadata')
            row.pop('rss')
    return host, variant, compact


def assess(reports):
    single = {mode: True for mode in ('every', 'some', 'two')}
    fallback = True
    worst = {workload: [0, 0] for workload in FALLBACK}
    for _, _, report in reports:
        lookup = {(row['workload'], mode): row for row in report['comparisons'] for mode in row['aliases']}
        for workload, selected in FALLBACK.items():
            for mode in single:
                single[mode] &= lookup[workload, mode]['withinBudget']
            row = lookup[workload, selected]
            fallback &= row['withinBudget']
            worst[workload][0] = max(worst[workload][0], row['timeRatio'])
            worst[workload][1] = max(worst[workload][1], row['memoryRatio'])
    return dict(singleRuleWithoutLine=single, currentEveryPathWithMachineTakeOver=fallback,
                fallbackSelection=FALLBACK, worstFallbackRatios=worst,
                history='measured without budget under C-10', formalFixedHostBaseline='unverified')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--input', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=measure.LAB / 'results')
    args = parser.parse_args()
    try:
        reports = [audit(path) for path in sorted(args.input.rglob('l6-bench-*-report.json'))]
        require(len(reports) == 12 and {(h, v) for h, v, _ in reports} == {(h, v) for h in HOSTS for v in measure.VARIANTS}, 'need exactly twelve complete host/variant reports')
        require(len({r['size'] for _, _, r in reports}) == 1, 'input size differs')
        # audit() checks every measured repository input against this checkout.
        # Bootstrap-only recovery commits may differ without changing those inputs.
        assessment = assess(reports)
        assessment['producerRevisions'] = sorted({r['sha'] for _, _, r in reports})
        assessment['workflowRuns'] = sorted({r['runId'] for _, _, r in reports})
        args.output.mkdir(parents=True, exist_ok=True)
        for host, variant, report in reports:
            (args.output / f'{host}-{variant}.json').write_text(json.dumps(report, separators=(',', ':')) + '\n')
        (args.output / 'assessment.json').write_text(json.dumps(assessment, indent=2) + '\n')
        lines = ['# L6 hosted ratios', '', 'Raw trial data and streams are retained in the adjacent JSON files.', '',
                 '| Workload | Host / variant | Candidate aliases | Time | Peak RSS | Budget result |',
                 '| --- | --- | --- | ---: | ---: | --- |']
        for host, variant, report in reports:
            for row in report['comparisons']:
                verdict = 'unbudgeted' if row['budget'] is None else 'pass' if row['withinBudget'] else 'fail'
                lines.append(f"| {row['workload']} | {host} / {variant} | {', '.join(row['aliases'])} | {row['timeRatio']:.4f} | {row['memoryRatio']:.4f} | {verdict} |")
        lines += ['', 'This table does not adopt a language rule or establish the fixed-host regression baseline.', '']
        (args.output / 'ratios.md').write_text('\n'.join(lines))
        print(json.dumps(assessment, indent=2))
        return 0
    except (ValueError, OSError, KeyError, TypeError) as error:
        print(f'L6 audit failed: {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    raise SystemExit(main())
