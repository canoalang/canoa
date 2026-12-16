"""Reproduce the TEST1 corpus map from testing section 10.3 and an original POC checkout."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
CLASSES = dict(unchanged=18, respelled=62, rewritten=60, check=13, parked=22)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def rows(spec):
    table = spec.split('### 10.3 ', 1)[1].split('### 10.4 ', 1)[0]
    result = []
    for line in table.splitlines():
        if not re.match(r'^\| \d+ \|', line):
            continue
        cells = [cell.strip().strip('`') for cell in line.strip('|').split('|')]
        number, source, kind, destination, step = cells[:5]
        note = '|'.join(cells[5:]).strip()
        authority = 'testing section 10.3'
        milestone = step
        if step not in ('M1', 'M2', 'M3', 'M5', '—'):
            if kind != 'unchanged' or 'golden file kept' not in step:
                raise ValueError(f'row {number}: unresolved milestone {step!r}')
            # Section 10.4 assigns every unchanged case except e02 to M2.
            milestone = 'M2'
            authority = 'testing section 10.4: unchanged cases except e02 belong to M2'
        if kind == 'parked':
            if milestone != '—' or destination != 'none':
                raise ValueError(f'row {number}: a parked case has a destination or milestone')
            milestone, destination = None, None
        result.append(dict(row=int(number), pocPath=source, classification=kind,
                           destination=destination, milestone=milestone,
                           rawStep=step, milestoneAuthority=authority, note=note))
    if [row['row'] for row in result] != list(range(1, 176)):
        raise ValueError('section 10.3 must contain each row 1–175 once, in order')
    if Counter(row['classification'] for row in result) != CLASSES:
        raise ValueError('section 10.3 classes differ from section 10.4')
    return table, result


def material(root, path):
    file = root / path
    return dict(path=path, availability='present' if file.is_file() else 'missing',
                sha256=digest(file.read_bytes()) if file.is_file() else None)


def sources(root, entry):
    """Include transitive local helper modules; native and std imports are listed separately."""
    found, imports = {}, set()
    pending = [entry]
    while pending:
        relative = pending.pop()
        if relative in found:
            continue
        found[relative] = material(root, relative)
        if found[relative]['availability'] == 'missing':
            continue
        text = (root / relative).read_text()
        for module in re.findall(r'^\s*import\b[^\n]*?\bfrom\s*["\']([^"\']+)["\']', text, re.M):
            imports.add(module)
            if module.startswith('.'):
                path = ((root / relative).parent / module).with_suffix('.ns').resolve()
                try:
                    pending.append(path.relative_to(root.resolve()).as_posix())
                except ValueError as error:
                    raise ValueError(f'{relative}: helper {module} leaves the original checkout') from error
    return [found[key] for key in sorted(found)], sorted(imports)


def collect(spec, legacy, checkout):
    table, entries = rows(spec)
    for row in entries:
        original = row['pocPath']
        source = 'vscode-extension/' + original if original.startswith('test/') else original
        row['sources'], row['imports'] = sources(legacy, source)
        expected = (Path(source).parent / 'expected.txt' if original.startswith('examples/')
                    else Path(source).with_suffix('.expected'))
        row['originalOutput'] = material(legacy, expected.as_posix())
        kind = row['classification']
        policy = ('none' if kind == 'parked' else 'diagnostic-marks' if kind == 'check'
                  else 'new-golden' if 'golden file is new' in row['note'] else 'keep-original-output')
        row['oracle'] = policy
        destination = row['destination']
        if destination is None:
            row['destinationAvailability'] = 'parked'
        else:
            path = checkout / 'tests' / destination
            row['destinationAvailability'] = 'present-unverified' if path.exists() else 'pending-port'
        # Existence and equal hashes do not prove that all target executions passed.
        row['executionEvidence'] = 'not-evaluated'
    summary = dict(classifications=dict(Counter(row['classification'] for row in entries)),
                   milestones=dict(Counter(row['milestone'] or 'parked' for row in entries)),
                   destinations=dict(Counter(row['destinationAvailability'] for row in entries)),
                   missingSources=[file['path'] for row in entries for file in row['sources']
                                   if file['availability'] == 'missing'],
                   missingOriginalOutputs=[row['originalOutput']['path'] for row in entries
                                           if row['originalOutput']['availability'] == 'missing'])
    return dict(schemaVersion=1, authority='spec/toolchain/testing.md sections 10.3–10.4',
                specTableSha256=digest(table.encode()), sourceRoot='nuclo-specs/nns-poc',
                summary=summary, programs=entries)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy-root', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=ROOT / 'benchmarks/corpus-map.json')
    parser.add_argument('--verify', action='store_true')
    args = parser.parse_args()
    result = collect((ROOT / 'spec/toolchain/testing.md').read_text(), args.legacy_root, ROOT)
    text = json.dumps(result, indent=2, ensure_ascii=False) + '\n'
    if args.verify:
        if args.output.read_text() != text:
            raise ValueError('corpus map differs from the specification, source material or destinations')
    else:
        args.output.write_text(text)
    print(json.dumps(result['summary'], indent=2))


if __name__ == '__main__':
    main()
