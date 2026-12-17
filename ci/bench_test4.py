#!/usr/bin/env python3
"""Record TEST4's in-memory compiler measurements and a separate real stdio edit probe.

Build the harness with cargo build --release -p canoa_project --bench compiler.
Pass its executable via --compiler-bench; a diagnosed fixture is blocked, never green.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time
from bench_lsp import Client

REPO = Path(__file__).resolve().parents[1]


def command(*arguments):
    return subprocess.run(arguments, cwd=REPO, text=True, capture_output=True, check=True).stdout.strip()


def machine():
    cpu = Path('/proc/cpuinfo')
    model = next((line.split(':', 1)[1].strip() for line in cpu.read_text().splitlines()
                  if line.startswith('model name')), platform.processor()) if cpu.is_file() else platform.processor()
    governors = sorted({path.read_text().strip() for path in Path('/sys/devices/system/cpu').glob('cpu[0-9]*/cpufreq/scaling_governor')})
    return {'platform': platform.platform(), 'cpu_model': model, 'logical_cpus': os.cpu_count(),
            'kernel': platform.release(), 'governors': governors, 'load_average': os.getloadavg() if hasattr(os, 'getloadavg') else None,
            'qualified_benchmark_machine': False,
            'qualification_note': 'Local measurement; fixed CI class, exclusive machine use and same-CPU main baseline are not established.'}


def transport(binary, root, rounds):
    client = Client(binary, cwd=root)
    try:
        client.send({'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}})
        initialized = client.wait(lambda message: message.get('id') == 1)[1]
        client.send({'method': 'initialized', 'params': {}})
        path = root / 'src/m000.cn'
        original = path.read_text(encoding='utf-8')
        client.send({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': original}}})
        def diagnostics(version):
            return client.wait(lambda message: message.get('method') == 'textDocument/publishDiagnostics'
                               and message['params'].get('uri') == path.as_uri()
                               and message['params'].get('version') == version)
        assert not diagnostics(1)[1]['params']['diagnostics']
        samples = []
        for version in range(2, rounds + 2):
            changed = original.replace('state0 + value', 'state0 + value + 1', 1) if version % 2 == 0 else original
            started = time.perf_counter()
            client.send({'method': 'textDocument/didChange', 'params': {
                'textDocument': {'uri': path.as_uri(), 'version': version}, 'contentChanges': [{'text': changed}]}})
            finished, message = diagnostics(version)
            assert not message['params']['diagnostics'], message
            samples.append((finished - started) * 1000)
        client.send({'id': 2, 'method': 'shutdown'})
        client.wait(lambda message: message.get('id') == 2)
        client.send({'method': 'exit'})
        assert client.process.wait(timeout=5) == 0
        return {'scope': 'supplemental stdio transport; distinct from specified eight-thread in-memory API',
                'server_info': initialized.get('result', {}).get('serverInfo'), 'rounds': rounds,
                'samples_ms': samples, 'median_ms': statistics.median(samples), 'max_ms': max(samples),
                'budget_ms': 50, 'within_budget': max(samples) <= 50}
    finally:
        client.close()


def measure(binary, benchmark, subset, rounds):
    with tempfile.TemporaryDirectory(prefix='canoa-test4-') as directory:
        root = Path(directory)
        arguments = [str(benchmark), '--rounds', str(rounds), '--write-fixture', str(root)]
        if subset:
            arguments.append('--admitted-subset')
        result = subprocess.run(arguments, cwd=REPO, text=True, capture_output=True, timeout=300)
        assert result.returncode in [0, 1, 2], result.stderr
        assert result.stdout.strip(), result.stderr
        report = json.loads(result.stdout)
        sha = hashlib.sha256()
        for path in sorted((root / 'src').glob('*.cn')):
            sha.update(path.name.encode() + b'\0' + path.read_bytes())
        report.update(machine=machine(), fixture_sha256=sha.hexdigest(),
                      compiler_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                      harness_sha256=hashlib.sha256(benchmark.read_bytes()).hexdigest(),
                      git_commit=command('git', 'rev-parse', 'HEAD'),
                      git_worktree_dirty=bool(command('git', 'status', '--porcelain')),
                      rustc_version=command('rustc', '--version'),
                      release_profile={'opt-level': 3, 'lto': 'fat', 'codegen-units': 1, 'strip': 'symbols'},
                      rustflags=os.environ.get('RUSTFLAGS', ''),
                      recorded_utc=time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()))
        if report['status'] == 'blocked-by-language-diagnostics':
            report['stdio'] = {'status': 'skipped-invalid-fixture'}
        else:
            report['stdio'] = transport(binary, root, rounds)
        return report, result.returncode


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--compiler-bench', type=Path, required=True)
    parser.add_argument('--admitted-subset', action='store_true')
    parser.add_argument('--rounds', type=int, default=10)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error('--rounds must be positive')
    report, status = measure(args.binary.resolve(), args.compiler_bench.resolve(), args.admitted_subset, args.rounds)
    text = json.dumps(report, indent=2) + '\n'
    if args.output:
        args.output.write_text(text, encoding='utf-8')
    print(text, end='')
    if not report.get('stdio', {}).get('within_budget', True):
        status = 1
    raise SystemExit(status)
