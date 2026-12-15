"""Publish L8 tables only after all eight hosted measurement datasets audit."""
import argparse
import base64
import csv
import io
import json
from pathlib import Path
import re

import audit_kernels
from audit_native import VARIANTS, require

MATRIX = {(host, variant) for host, variants in [('ubuntu-24.04', VARIANTS),
          ('xcode-27', ('swift', 'swift-mainactor'))] for variant in variants}


def raw_artifact(path, report):
    folder = path.parent
    for row in report['commands']:
        record = report['rawMetadata'][row['metadata']]
        require(json.loads((folder / Path(row['metadata']).name).read_text()) == record, 'raw command metadata differs')
        for field in ('stdout', 'stderr'):
            require((folder / Path(record[field]).name).read_bytes() ==
                    base64.b64decode(report['streamsBase64'][row[field]], validate=True), 'raw stream differs')
    for relative, snapshot in report['inputSnapshots'].items():
        require((folder / Path(snapshot).name).read_bytes() ==
                base64.b64decode(report['inputSnapshotsBase64'][relative], validate=True), 'raw source snapshot differs')
    for comparison in report['comparisons']:
        for trial in comparison['trials']:
            require((folder / Path(trial['rss']).name).read_text() == trial['rssRaw'], 'raw RSS differs')


def collect(folder, sha):
    reports = {}
    run_ids = set()
    for path in sorted(folder.rglob('l8-*-kernels-report.json')):
        match = re.fullmatch(r'l8-measurements-(ubuntu-24\.04|xcode-27)-(rust|swift|swift-mainactor|node|bun|kotlin)-(\d+)-(\d+)',
                             path.parent.name)
        require(match is not None, 'retain the workflow artifact directory name')
        host, variant, run, attempt = match.groups()
        key = host, variant
        require(key in MATRIX and key not in reports, 'unexpected or repeated dataset')
        report = json.loads(path.read_text())
        require((report['variant'], report['runId'], report['runAttempt']) == (variant, run, attempt), 'workflow artifact identity differs')
        require(report['host'].startswith('Linux' if host == 'ubuntu-24.04' else ('macOS', 'Darwin')), 'artifact host differs')
        audit_kernels.audit(report, sha, measurements=True)
        raw_artifact(path, report)
        reports[key] = report
        run_ids.add(run)
    require(set(reports) == MATRIX and len(run_ids) == 1, 'eight datasets from one measurement run are required')
    return reports


def render(reports):
    require(set(reports) == MATRIX, 'incomplete matrix cannot publish')
    lines = ['# L8 hosted per-kernel results', '',
             'Time and RSS ratios divide candidate by reference. No aggregate score or formal fixed-host gate is adopted.', '',
             '| Host / profile | Kernel | Proved / native time | Proved / native RSS | Checked / native time | Proved / wrapping32 time | Proved / wrapping32 RSS | Start | Native comparison |',
             '| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |']
    csv_text = io.StringIO()
    columns = ('host', 'variant', 'workload', 'comparison', 'referenceNetSeconds', 'candidateNetSeconds',
               'referencePeakRssKB', 'candidatePeakRssKB', 'timeRatio', 'memoryRatio', 'startValue', 'withinBudget')
    writer = csv.DictWriter(csv_text, fieldnames=columns, lineterminator='\n')
    writer.writeheader()
    provenance = next(iter(reports.values()))
    totals = dict(producerSha=provenance['sha'], runId=provenance['runId'],
                  datasets=len(reports), checks=0, timed=0, comparisons=0, nativeMisses=[])
    for (host, variant), report in sorted(reports.items()):
        totals['checks'] += len(report['checks'])
        totals['comparisons'] += len(report['comparisons'])
        by_workload = {}
        for comparison in report['comparisons']:
            totals['timed'] += len(comparison['trials'])
            reference = comparison['medians']['reference']
            candidate = comparison['medians']['candidate']
            writer.writerow(dict(host=host, variant=variant, workload=comparison['workload'], comparison=comparison['name'],
                                 referenceNetSeconds=reference['netSeconds'], candidateNetSeconds=candidate['netSeconds'],
                                 referencePeakRssKB=reference['peakRssKB'], candidatePeakRssKB=candidate['peakRssKB'],
                                 **{key: comparison[key] for key in ('timeRatio', 'memoryRatio', 'startValue', 'withinBudget')}))
            by_workload.setdefault(comparison['workload'], {})[comparison['name']] = comparison
        for workload, comparisons in by_workload.items():
            proved, checked, wrapping = (comparisons[name] for name in ('proved-native', 'checked-native', 'proved-wrapping32'))
            verdict = 'fits both' if proved['withinBudget'] else 'miss'
            if not proved['withinBudget']:
                totals['nativeMisses'].append(dict(host=host, variant=variant, workload=workload,
                                                  timeRatio=proved['timeRatio'], memoryRatio=proved['memoryRatio'], startValue=proved['startValue']))
            lines.append(f'| {host} / {variant} | {workload} | {proved["timeRatio"]:.6f} | {proved["memoryRatio"]:.6f} | '
                         f'{checked["timeRatio"]:.6f} | {wrapping["timeRatio"]:.6f} | {wrapping["memoryRatio"]:.6f} | '
                         f'{proved["startValue"]:.1f} | {verdict} |')
    totals.update(labGate='not-evaluated', formalFixedHostBaseline='unverified',
                  scoringDecision='numeric-loop aggregate and reference view unresolved')
    return '\n'.join(lines) + '\n', csv_text.getvalue(), totals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--input', type=Path)
    mode.add_argument('--verify', type=Path, help='audit a published packed archive and reproduce its tables')
    parser.add_argument('--sha', required=True)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.verify:
        folder = args.verify
        expected = {f'{host}-{variant}.json' for host, variant in MATRIX}
        require({p.name for p in folder.glob('*.json')} == expected | {'assessment.json'}, 'published dataset inventory differs')
        reports = {}
        for host, variant in sorted(MATRIX):
            report = json.loads((folder / f'{host}-{variant}.json').read_text())
            require(report['variant'] == variant and report['host'].startswith(
                'Linux' if host == 'ubuntu-24.04' else ('macOS', 'Darwin')), 'published dataset identity differs')
            audit_kernels.audit(report, args.sha, measurements=True)
            reports[host, variant] = report
        require(len({r['runId'] for r in reports.values()}) == 1, 'published workflow run differs')
        markdown, csv_text, totals = render(reports)
        require((folder / 'ratios.md').read_text() == markdown and (folder / 'ratios.csv').read_text() == csv_text and
                json.loads((folder / 'assessment.json').read_text()) == totals, 'published tables or assessment differ')
        print(json.dumps(totals, indent=2))
        return
    if args.output is None:
        parser.error('--input requires --output')
    reports = collect(args.input, args.sha)
    markdown, csv_text, totals = render(reports)
    args.output.mkdir(parents=True, exist_ok=True)
    for (host, variant), report in sorted(reports.items()):
        (args.output / f'{host}-{variant}.json').write_text(json.dumps(report, separators=(',', ':')) + '\n')
    (args.output / 'ratios.md').write_text(markdown)
    (args.output / 'ratios.csv').write_text(csv_text)
    (args.output / 'assessment.json').write_text(json.dumps(totals, indent=2) + '\n')
    print(json.dumps(totals, indent=2))


if __name__ == '__main__':
    main()
