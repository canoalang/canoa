#!/usr/bin/env python3
"""Run one CI command and retain its streams, exit, revision and actual report."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import time

ARTIFACTS = Path('target/ci-evidence')


def revision():
    try:
        sha = subprocess.check_output(['git', 'rev-parse', 'HEAD'], stderr=subprocess.DEVNULL, text=True).strip()
        dirty = subprocess.run(['git', 'diff', '--quiet', 'HEAD'], stderr=subprocess.DEVNULL).returncode != 0
        return sha, dirty
    except (OSError, subprocess.CalledProcessError):
        return os.environ.get('GITHUB_SHA'), None


def input_hash(case):
    root = Path('tests') / case
    if not root.resolve().is_relative_to(Path('tests').resolve()) or not root.is_dir():
        raise ValueError(f'invalid program folder: {case}')
    files = sorted(path for path in root.rglob('*') if path.is_file()
                   and (path.suffix in ('.cn', '.canoa') or path.name == 'canoa.json'))
    if not files:
        raise ValueError(f'no program source: {case}')
    digest = hashlib.sha256()
    for path in files:
        if not path.resolve().is_relative_to(root.resolve()):
            raise ValueError(f'linked program source: {path}')
        content = path.read_bytes()
        digest.update(path.relative_to(root).as_posix().encode() + b'\0')
        digest.update(len(content).to_bytes(8, 'little'))
        digest.update(content)
    return digest.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('name')
    parser.add_argument('--report', type=Path)
    parser.add_argument('--l5', action='store_true', help='verify twenty distinct four-target programs')
    if '--' not in sys.argv:
        parser.error('separate the command with --')
    split = sys.argv.index('--')
    args = parser.parse_args(sys.argv[1:split])
    command = sys.argv[split + 1:]
    if not re.fullmatch('[a-z0-9-]+', args.name) or not command:
        parser.error('use a simple record name and a command')
    if args.report and not args.report.resolve().is_relative_to(Path('target').resolve()):
        parser.error('reports belong under target/')
    if args.l5 and (not args.report or '--list' not in command):
        parser.error('--l5 requires --report and a --list command')
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.unlink(missing_ok=True)
    stdout = ARTIFACTS / f'{args.name}.stdout'
    stderr = ARTIFACTS / f'{args.name}.stderr'
    started = time.monotonic()
    with stdout.open('wb') as out, stderr.open('wb') as err:
        try:
            command_exit = subprocess.run(command, stdout=out, stderr=err).returncode
        except OSError as error:
            command_exit = 127 if isinstance(error, FileNotFoundError) else 126
            err.write((str(error) + '\n').encode())
    elapsed = time.monotonic() - started
    code = command_exit if command_exit >= 0 else 128 + min(-command_exit, 127)
    sha, dirty = revision()
    data = dict(sha=sha, trackedChanges=dirty, command=command, commandExit=command_exit,
                elapsedSeconds=round(elapsed, 6), stdout=stdout.as_posix(), stderr=stderr.as_posix(),
                platform=platform.platform(), machine=platform.machine(),
                image=os.environ.get('ImageOS'), imageVersion=os.environ.get('ImageVersion'),
                run=os.environ.get('GITHUB_RUN_ID'), attempt=os.environ.get('GITHUB_RUN_ATTEMPT'),
                job=os.environ.get('GITHUB_JOB'), casePaths=[], variants=[])
    if not sha:
        data['revisionError'] = 'the source revision is unavailable'
        code = code or 2
    if args.report:
        data['report'] = args.report.as_posix()
        try:
            report = json.loads(args.report.read_text(encoding='utf-8'))
            if isinstance(report, list):
                if not report or any(not isinstance(row, dict) or not isinstance(row.get('path'), str)
                                     or row.get('result') not in ('ok', 'FAILED', 'skip', 'xfail') for row in report):
                    raise ValueError('expected nonempty conformance results')
                data['casePaths'] = [row['path'] for row in report]
                if len(set(data['casePaths'])) != len(report):
                    raise ValueError('duplicate case results')
                data['variants'] = sorted({'/'.join((run['mode'], run['target'], run['variant'], run.get('engine', 'native')))
                                           for row in report for run in row['runs']})
                # A case with an `unsupported` target passes (testing.md, section 6.6); a case of a gate list has no
                # `xfail` entry (CD-testing-49), so in a list only an expected failure fails.
                passes = ('ok', 'skip') if '--list' in command else ('ok', 'skip', 'xfail')
                if any(row['result'] not in passes for row in report):
                    code = code or 1
                if '--list' in command:
                    selection = Path(command[command.index('--list') + 1])
                    selected = [line.strip().rstrip('/') for line in selection.read_text(encoding='utf-8').splitlines()
                                if line.strip() and not line.lstrip().startswith('#')]
                    data['selection'] = selection.as_posix()
                    if len(set(selected)) != len(selected) or set(selected) != set(data['casePaths']):
                        raise ValueError('the report differs from the selected cases')
                if args.l5:
                    if len(report) != 20 or any(not row['path'].startswith('conformance/run/') for row in report):
                        raise ValueError('L5 selects exactly twenty run programs')
                    data['inputHashes'] = {row['path']: input_hash(row['path']) for row in report}
                    if len(set(data['inputHashes'].values())) != 20:
                        raise ValueError('L5 requires twenty distinct program inputs')
                    if code == 0:
                        targets = {'ts', 'rust', 'swift', 'kotlin'}
                        if any({run['target'] for run in row['runs']} != targets for row in report):
                            raise ValueError('every L5 program must run on four targets')
                        if {run['target'] for row in report for run in row['runs'] if run['end'].startswith('trap: ')} != targets:
                            raise ValueError('L5 needs a verified trap on every target')
            elif isinstance(report, dict):
                data['summary'] = {key: value for key, value in report.items()
                                   if isinstance(value, (str, int, float, bool)) or value is None}
                if isinstance(report.get('variants'), list):
                    data['variants'] = report['variants']
                if isinstance(report.get('casePaths'), dict):
                    data['casePaths'] = sorted({path for paths in report['casePaths'].values() for path in paths})
                if report.get('passed') is False and 'requiredCodes' in report:
                    code = code or 3
            else:
                raise ValueError('expected a JSON result object or case list')
        except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
            data['reportError'] = str(error)
            code = code or 2
    data['exit'] = code
    (ARTIFACTS / f'{args.name}.metadata.json').write_text(json.dumps(data, indent=2) + '\n', encoding='utf-8')
    sys.stdout.buffer.write(stdout.read_bytes())
    sys.stderr.buffer.write(stderr.read_bytes())
    for key in ('reportError', 'revisionError'):
        if key in data:
            print(f"{args.name}: {data[key]}", file=sys.stderr)
    print(f'{args.name}: exit {code}, {elapsed:.2f} seconds', flush=True)
    return code


if __name__ == '__main__':
    raise SystemExit(main())
