#!/usr/bin/env python3
"""Audit the complete TEST fixed-test 8 obligation; missing coverage never passes by milestone."""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INCOMPLETE = 3  # Distinguish missing coverage from uncaught errors (exit 1).


def audit(root=ROOT, results=None):
    source = (root / 'crates/canoa_base/src/codes.rs').read_text(encoding='utf-8')
    rows = [(int(code), name, severity) for severity, code, name in re.findall(
        r'^\s*(error|warning|hint)\((\d+), "([^"]+)"\),', source, re.M)]
    problems = []
    if not rows:
        problems.append("CODES has no rows")
    if [r[0] for r in rows] != sorted(set(r[0] for r in rows)):
        problems.append('CODES must be sorted and unique')
    if len({r[1] for r in rows}) != len(rows):
        problems.append('diagnostic names must be unique')
    authority = [(int(code), name, severity) for code, name, severity in re.findall(
        r'^\| CN(\d{4}) \| `([^`]+)` \| (error|warning|hint) \|',
        (root / 'spec/language/diagnostics.md').read_text(encoding='utf-8'), re.M)]
    if rows != authority:
        problems.append('CODES differs from the normative diagnostic table')
    names = {name: f'CN{code:04}' for code, name, _ in rows}
    codes = {f'CN{code:04}' for code, _, _ in rows}
    marks = {code: [] for code in codes}
    for path in sorted((root / 'tests/check').rglob('*')):
        if not path.is_file() or not (path.suffix in {'.cn', '.canoa', '.ts', '.rs', '.swift', '.kt'} or path.name == 'canoa.json'):
            continue
        try:
            # Only native source can enter the runner as an empty non-UTF-8 module.
            errors = 'replace' if path.suffix in {'.cn', '.canoa'} else 'strict'
            text = path.read_bytes().decode('utf-8', errors=errors)
        except UnicodeDecodeError:
            problems.append(f'{path.relative_to(root).as_posix()}: expected UTF-8 outside Canoa source')
            continue
        for line, content in enumerate(text.split('\n'), 1):
            if '//~' not in content:
                continue
            words = content.split('//~', 1)[1].split()
            if not words:
                problems.append(f'{path.relative_to(root).as_posix()}:{line}: empty diagnostic mark')
            for mark in words:
                code = names.get(mark, mark)
                if code not in codes:
                    problems.append(f'{path.relative_to(root).as_posix()}:{line}: unknown mark {mark}')
                elif int(code[2:]) < 1000:
                    problems.append(f'{path.relative_to(root).as_posix()}:{line}: internal codes have no check cases')
                else:
                    marks[code].append(f'{path.relative_to(root).as_posix()}:{line}')
    verified = {row['path'] for row in results or [] if row['result'] == 'ok'}
    result = []
    for number, name, severity in rows:
        code = f'CN{number:04}'
        page = root / f'website/errors/{code}.md'
        passed_marks = [mark for mark in marks[code] if any(mark.removeprefix('tests/').split(':', 1)[0] == case or mark.removeprefix('tests/').split(':', 1)[0].startswith(case + '/') for case in verified)]
        result.append({'verifiedMarks': passed_marks, 'code': code, 'name': name, 'severity': severity,
                       'internal': number < 1000, 'category': category(number),
                       'marks': marks[code], 'page': page.is_file() and bool(page.read_text(encoding='utf-8').strip())})
    required = [r for r in result if not r['internal']]
    missing_cases = [r['code'] for r in required if not r['marks']]
    missing_pages = [r['code'] for r in required if not r['page']]
    groups = {}
    for group in sorted({r['category'] for r in required}):
        selected = [r for r in required if r['category'] == group]
        groups[group] = {'required': len(selected), 'missingCases': sum(not r['marks'] for r in selected),
                         'missingPages': sum(not r['page'] for r in selected)}
    return {'totalCodes': len(rows), 'internalExempt': len(rows) - len(required),
            'requiredCodes': len(required), 'coveredByMarks': len(required) - len(missing_cases),
            'pagesPresent': len(required) - len(missing_pages), 'verifiedCodes': sum(bool(r['verifiedMarks']) for r in required) if results is not None else None, 'missingCases': missing_cases,
            'missingPages': missing_pages, 'categories': groups, 'problems': problems, 'codes': result,
            'passed': not problems and not missing_cases and not missing_pages and (results is None or all(r['verifiedMarks'] for r in required))}


def category(number):
    if number < 1000:
        return 'internal'
    if number < 1500:
        return 'lexing-and-grammar'
    if number < 2000:
        return 'typescript-forms'
    if number < 3000:
        return 'names-types-and-checking'
    if number < 4000:
        return 'ownership'
    if number < 5000:
        return 'interop-and-native-tools'
    if number < 9000:
        return 'project-and-tooling'
    return 'warnings'


def load_results(path):
    rows = json.loads(path.read_text(encoding='utf-8'))
    if not isinstance(rows, list) or not rows or any(
        not isinstance(row, dict) or not isinstance(row.get('path'), str)
        or not row['path'] or row.get('result') not in ('ok', 'FAILED')
        for row in rows
    ):
        raise ValueError('expected a nonempty conformance report with paths and results')
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--json', type=Path, help='write the deterministic inventory')
    parser.add_argument('--audit', action='store_true', help='report missing coverage without failing; never a gate')
    parser.add_argument('--results', type=Path, help='runner JSON report proving marked cases passed')
    options = parser.parse_args()
    try:
        results = load_results(options.results) if options.results else None
    except (OSError, ValueError) as error:
        parser.error(f'invalid --results: {error}')
    report = audit(results=results)
    if options.json:
        options.json.parent.mkdir(parents=True, exist_ok=True)
        options.json.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(f"diagnostics: {report['requiredCodes']} required; {report['coveredByMarks']} marked; "
          f"{report['pagesPresent']} error pages")
    if report['verifiedCodes'] is not None:
        print(f"  {report['verifiedCodes']} codes verified by passing check cases")
    for name, counts in report['categories'].items():
        print(f"  {name}: {counts['required']} codes, {counts['missingCases']} missing cases, "
              f"{counts['missingPages']} missing pages")
    for problem in report['problems']:
        print(f'ERROR {problem}')
    print('Coverage means a mark exists; run canoa_conformance check to verify executable expectations.')
    if report['problems']:
        return 2
    return 0 if options.audit or report['passed'] else INCOMPLETE


if __name__ == '__main__':
    raise SystemExit(main())
