"""Build and verify all eight kernels in one native profile."""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import platform
import re
import shutil
import sys

import generate_kernels
import kernel_oracle
from run_native import LAB, ROOT, Session as NativeSession, VARIANTS
sys.path.insert(0, str(LAB.parent / 'parameter-modes'))
from measure import summarize

# Fixed counts are checked in before any published measurement run.
REPEATS = dict(sum=500, sumBytes=1000, dot=100, fib=2, sieve=2, format=5, bsearch=5, matmul=40)
COMPARISONS = (('proved-native', 'reference', 'proved'), ('checked-native', 'reference', 'checked'),
               ('proved-wrapping32', 'wrapping32', 'proved'))


class Session(NativeSession):
    def __init__(self, variant):
        super().__init__(variant, kind='kernels', phase='kernel-correctness')
        self.report.update(collectionComplete=False, comparisons=[], labGate='not-evaluated',
                           scoringDecision='numeric-loop aggregate and reference view unresolved')

    def hardware(self):
        script = ('import os from "node:os"; const c = os.cpus(); console.log(JSON.stringify({'
                  'models:[...new Set(c.map(x=>x.model))],logicalCores:c.length,'
                  'reportedMHz:[...new Set(c.map(x=>x.speed))],probeNodeVersion:process.versions.node}));')
        _, output = self.record('hardware', ['node', '--input-type=module', '-e', script])
        data = json.loads(output)
        if not data['models'] or not all(data['models']) or data['logicalCores'] < 1 or data['probeNodeVersion'] != '26.14.0':
            raise RuntimeError('CPU model or pinned hardware probe is unavailable')
        self.report['hardware'] = data
        self.timer = '/usr/bin/time' if platform.system() == 'Linux' else 'gtime'
        self.record('timer-version', [self.timer, '--version'], pattern=r'GNU [Tt]ime')

    def seal(self):
        self.report['rawMetadata'] = {}
        self.report['streamsBase64'] = {}
        for row in self.report['commands']:
            metadata = json.loads((ROOT / row['metadata']).read_text())
            self.report['rawMetadata'][row['metadata']] = metadata
            for field in ('stdout', 'stderr'):
                data = (ROOT / metadata[field]).read_bytes()
                digest = hashlib.sha256(data).hexdigest()
                row[field] = digest
                self.report['streamsBase64'][digest] = base64.b64encode(data).decode()
        self.report['inputSnapshotsBase64'] = {relative: base64.b64encode((ROOT / snapshot).read_bytes()).decode()
                                              for relative, snapshot in self.report['inputSnapshots'].items()}
        for relative, digest in self.report['sourceHashes'].items():
            if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != digest:
                raise RuntimeError(f'input changed during collection: {relative}')

    def generate(self):
        paths = [*sorted((LAB / 'src').rglob('*.rs')), *sorted((LAB / 'kernels').glob('*.tmpl')),
                 LAB / 'Cargo.toml', LAB / 'Cargo.lock', LAB / 'generate.py', LAB / 'generate_kernels.py',
                 LAB / 'kernel_oracle.py', LAB / 'run_kernels.py', LAB / 'run_native.py', LAB / 'kernels.cn',
                 LAB.parent / 'parameter-modes/measure.py', LAB.parent / 'parameter-modes/workload_oracle.py',
                 ROOT / 'ci/record.py']
        for target, file in generate_kernels.FILES.items():
            suffix = file.removesuffix('.tmpl').split('.')[-1]
            paths.append(ROOT / f'crates/canoa_emit_{target}/runtime/cn_rt.{suffix}')
        for path in paths:
            self.source(path)
        row, _ = self.record('analysis', ['cargo', '+1.98', 'run', '--locked', '--manifest-path', LAB / 'Cargo.toml'])
        metadata = json.loads((ROOT / row['metadata']).read_text())
        marks = self.source(ROOT / metadata['stdout'])
        ports = self.build / 'ports'
        self.record('generate', [sys.executable, '-B', LAB / 'generate_kernels.py', '--marks', marks, '--out', ports])
        language = 'swift' if self.variant.startswith('swift') else 'ts' if self.variant in ('node', 'bun') else self.variant
        generated = self.build / 'generated'
        generated.mkdir(exist_ok=True)
        for path in (ports / language).iterdir():
            shutil.copyfile(path, generated / path.name)
            self.source(generated / path.name)
        return generated

    def check(self, program):
        for workload in kernel_oracle.WORKLOADS:
            for size in (0, 1, 9):
                for repeats in (0, 1, 3):
                    for form in generate_kernels.FORMS:
                        self.probe(program, workload, form, repeats, size)
            for form in generate_kernels.FORMS:
                self.probe(program, workload, form, 1, kernel_oracle.SIZES[workload])
        for workload in ('overflow-sum', 'overflow-dot', 'overflow-format', 'overflow-sieve', 'wide-bytes'):
            expected = dict(exit=0, stdout=b'2295000000\n', stderr=b'') if workload == 'wide-bytes' else dict(
                exit=70, stdout=b'', stderr=b'canoa: trap: integer overflow\n')
            for form in ('checked', 'proved'):
                row, _ = self.record(workload + '-' + form, [*program, form, workload, '1', '0'], expected=expected)
                self.report['checks'].append(dict(row, workload=workload, form=form, repeats=1, size=0, stress=True))
        self.report['checksComplete'] = True

    def probe(self, program, workload, form, repeats, size):
        expected = dict(exit=0, stdout=kernel_oracle.expected(workload, repeats, size), stderr=b'')
        row, _ = self.record(workload + '-' + form, [*program, form, workload, str(repeats), str(size)], expected=expected)
        self.report['checks'].append(dict(row, workload=workload, form=form, repeats=repeats, size=size, stress=False))

    def trial(self, program, workload, form, repeats, role, phase, pair):
        rss = self.evidence / f'{self.prefix}{self.serial + 1:04d}.rss'
        expected = dict(exit=0, stdout=kernel_oracle.expected(workload, repeats, kernel_oracle.SIZES[workload]), stderr=b'')
        row, _ = self.record(f'{workload}-{form}-{phase}-{pair}',
                             [self.timer, '-f', '%M', '-o', rss, '--', *program, form, workload,
                              str(repeats), str(kernel_oracle.SIZES[workload])], expected=expected)
        metadata = json.loads((ROOT / row['metadata']).read_text())
        raw_rss = rss.read_text()
        if not re.fullmatch(r'\d+\s*', raw_rss) or int(raw_rss) <= 0:
            raise RuntimeError('GNU time peak RSS is unavailable')
        return dict(row, workload=workload, form=form, role=role, phase=phase, pair=pair, n=repeats,
                    seconds=metadata['elapsedSeconds'], rssKB=int(raw_rss), rssRaw=raw_rss,
                    rss=str(rss.relative_to(ROOT)))

    def measure(self, program, workloads, calibrate=False):
        self.report['phase'] = 'calibration' if calibrate else 'measurements'
        self.report['sizes'] = kernel_oracle.SIZES
        self.report['repeats'] = REPEATS
        self.hardware()
        for workload in workloads:
            for name, reference, candidate in COMPARISONS:
                comparison = dict(workload=workload, name=name, reference=reference, candidate=candidate,
                                  extent=kernel_oracle.SIZES[workload], size=REPEATS[workload], trials=[], checks=[])
                self.report['comparisons'].append(comparison)
                for form in (reference, candidate):
                    for repeats in dict.fromkeys((REPEATS[workload] // 100, 1, 0)):
                        before = len(self.report['checks'])
                        self.probe(program, workload, form, repeats, kernel_oracle.SIZES[workload])
                        comparison['checks'].append(self.report['checks'][before])
                for phase, repeats in [('size', REPEATS[workload]), ('zero', 0)]:
                    for pair in range(1 if calibrate else 11):
                        for role, form in [('reference', reference), ('candidate', candidate)]:
                            comparison['trials'].append(self.trial(program, workload, form, repeats, role, phase, pair))
                budget = 4.0 if self.variant == 'kotlin' and workload == 'matmul' else 2.2 if self.variant == 'kotlin' else 2.0
                comparison['startValue'] = budget
                if not calibrate:
                    comparison.update(summarize(comparison['trials'], budget))
        self.report['collectionComplete'] = not calibrate and tuple(workloads) == kernel_oracle.WORKLOADS


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--variant', choices=VARIANTS, required=True)
    parser.add_argument('--kotlin-lib', type=Path, default=ROOT / 'target/ci/kotlin/kotlinc/lib')
    phase = parser.add_mutually_exclusive_group()
    phase.add_argument('--measure', action='store_true')
    phase.add_argument('--calibrate', action='store_true')
    parser.add_argument('--workloads', choices=kernel_oracle.WORKLOADS, nargs='+', default=list(kernel_oracle.WORKLOADS))
    args = parser.parse_args()
    session = Session(args.variant)
    try:
        generated = session.generate()
        program = session.build_program(generated, args.kotlin_lib, name='Kernels')
        session.check(program)
        if args.measure and tuple(args.workloads) != kernel_oracle.WORKLOADS:
            raise ValueError('a published matrix must include all eight workloads')
        if args.measure or args.calibrate:
            session.measure(program, args.workloads, args.calibrate)
    finally:
        try:
            session.seal()
        except Exception as error:
            session.report['checksComplete'] = False
            session.report['collectionComplete'] = False
            session.report['integrityError'] = str(error)
            raise
        finally:
            path = session.evidence / f'{session.prefix}report.json'
            path.write_text(json.dumps(session.report, indent=2) + '\n')
            print(path)


if __name__ == '__main__':
    main()
