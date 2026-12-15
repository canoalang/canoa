#!/usr/bin/env python3
"""Join diagnostic ownership with the existing strict coverage audit (M1-03)."""
import argparse
import csv
import importlib.util
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
spec = importlib.util.spec_from_file_location('coverage_check', ROOT / 'ci/diagnostic-coverage.py')
coverage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(coverage)


def load_owners():
    return json.loads((HERE / 'owners.json').read_text(encoding='utf-8'))


def rows(report, groups, results):
    if report['problems']:
        raise ValueError('; '.join(report['problems']))
    owners = {}
    for group in groups:
        if not all(group[key] for key in ('task', 'reason', 'codes')) or group['fixture'] not in ('source', 'project', 'native'):
            raise ValueError(f'invalid ownership group: {group}')
        for code in group['codes']:
            if code in owners:
                raise ValueError(f'duplicate owner: {code}')
            owners[code] = group
    required = {row['code'] for row in report['codes'] if not row['internal']}
    if required != owners.keys():
        raise ValueError(f'ownership mismatch: missing {sorted(required - owners.keys())}; extra {sorted(owners.keys() - required)}')
    output = []
    for row in report['codes']:
        if row['internal']:
            continue
        owner = owners[row['code']]
        cases = {mark.removeprefix('tests/').rsplit(':', 1)[0] for mark in row['marks']}
        failed = sorted(result['path'] for result in results or []
                        if result['result'] == 'FAILED'
                        and any(case == result['path'] or case.startswith(result['path'] + '/') for case in cases))
        if not cases:
            execution = 'unmarked'
        elif results is None:
            execution = 'not-run'
        elif row['verifiedMarks']:
            execution = 'passed'
        else:
            execution = 'failed' if failed else 'missing-result'
        proposed = f"tests/check/diagnostic-{row['name']}"
        proposed += '.cn' if owner['fixture'] == 'source' else '/canoa.json'
        output.append(dict(code=row['code'], name=row['name'], task=owner['task'],
                           reason=owner['reason'], marks=';'.join(row['marks']),
                           page='present' if row['page'] else 'missing', execution=execution,
                           failedCases=';'.join(failed),
                           sample=row['marks'][0].rsplit(':', 1)[0] if cases else proposed,
                           sampleStatus='existing' if cases else 'proposed', fixture=owner['fixture']))
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--results', type=Path, help='fresh conformance check JSON report')
    parser.add_argument('--output', type=Path, help='write TSV instead of standard output')
    args = parser.parse_args()
    try:
        results = coverage.load_results(args.results) if args.results else None
        report = coverage.audit(results=results)
        data = rows(report, load_owners(), results)
    except (OSError, ValueError, KeyError) as error:
        parser.error(str(error))
    stream = args.output.open('w', encoding='utf-8', newline='') if args.output else sys.stdout
    try:
        writer = csv.DictWriter(stream, fieldnames=list(data[0]), delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(data)
    finally:
        if args.output:
            stream.close()
    print(f"{len(data)} required; {report['internalExempt']} internal exemptions; "
          f"{report['coveredByMarks']} marked; {report['pagesPresent']} pages; "
          f"{report['verifiedCodes']} verified. Inventory only; no gate exemption.", file=sys.stderr)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
