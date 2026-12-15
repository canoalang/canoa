"""Independent L7 threshold, incomplete-evidence and changed-source controls."""
import hashlib
import base64
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import analyze


def reports():
    result = []
    for host in analyze.HOSTS:
        for variant in analyze.VARIANTS:
            workloads = ('map-cache', 'text-scan', 'ascii-count') if variant.startswith('swift') else ('ascii', 'bmp', 'pairs', 'invalid-end')
            comparisons = [dict(workload=w, budget=1.5 if variant.startswith('swift') and w != 'ascii-count' else None,
                                withinBudget=True if variant.startswith('swift') and w != 'ascii-count' else None) for w in workloads]
            result.append((host, variant, dict(size=100, sha='test', runId='123', comparisons=comparisons)))
    return result


class AuditControls(unittest.TestCase):
    def test_incomplete_strict_typescript_profile_is_rejected(self):
        options = dict(strict=True, noUncheckedIndexedAccess=True, exactOptionalPropertyTypes=True,
                       erasableSyntaxOnly=True, verbatimModuleSyntax=True, isolatedDeclarations=True,
                       noImplicitOverride=True, noPropertyAccessFromIndexSignature=True, noImplicitReturns=True,
                       noFallthroughCasesInSwitch=True, noUnusedLocals=True, noUnusedParameters=True)
        def snapshot(value):
            return {'target/ts/tsconfig.json': base64.b64encode(json.dumps({'compilerOptions': value}).encode()).decode()}
        analyze.typescript_config(snapshot(options))
        for flag in ('erasableSyntaxOnly', 'isolatedDeclarations', 'noPropertyAccessFromIndexSignature'):
            missing = dict(options)
            missing.pop(flag)
            with self.assertRaisesRegex(ValueError, 'incomplete strict'):
                analyze.typescript_config(snapshot(missing))

    def test_independent_medians_discard_first_and_subtract_zero(self):
        trials = []
        for phase in ('size', 'zero'):
            for pair in range(11):
                for role in ('reference', 'candidate'):
                    factor = 1 if role == 'reference' else 2
                    seconds = 999 if pair == 0 else factor * (pair if phase == 'size' else 0.1)
                    trials.append(dict(role=role, phase=phase, pair=pair, seconds=seconds, rssKB=100 * factor))
        time, rss, added, medians = analyze.ratios(trials)
        self.assertEqual(time, 2)
        self.assertEqual(rss, 2)
        self.assertAlmostEqual(added, 5.4)
        self.assertAlmostEqual(medians['reference']['netSeconds'], 5.4)

    def test_one_failed_swift_row_invalidates_the_gate(self):
        data = reports()
        self.assertTrue(analyze.assess(data)['nativeStorageMeetsL7'])
        data[0][2]['comparisons'][0]['withinBudget'] = False
        self.assertFalse(analyze.assess(data)['nativeStorageMeetsL7'])

    def test_boundary_measurements_cannot_change_policy(self):
        result = analyze.assess(reports())
        self.assertEqual(result['foreignStringPolicy'], 'unchecked in 0.1')
        self.assertEqual(result['representationConclusion'], 'written review required')
        self.assertEqual(result['formalFixedHostBaseline'], 'unverified')

    def test_missing_variant_cannot_pass(self):
        with self.assertRaisesRegex(ValueError, 'ten complete'):
            analyze.assess(reports()[:-1])

    def test_incomplete_input_cannot_publish(self):
        with tempfile.TemporaryDirectory(prefix='l7-audit-control-') as directory:
            root = Path(directory)
            output = root / 'published'
            result = subprocess.run([sys.executable, '-B', str(Path(analyze.__file__)), '--input', str(root),
                                     '--output', str(output)], capture_output=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn(b'ten complete', result.stderr)
            self.assertFalse(output.exists())

    def test_changed_collector_cannot_hide_behind_a_revision(self):
        with tempfile.TemporaryDirectory(prefix='l7-source-control-') as directory:
            root = Path(directory) / 'l7-measurements-ubuntu-24.04-node-123-1'
            root.mkdir()
            names = ('labs/swift-text/run.py', 'labs/swift-text/oracle.py', 'ci/record.py',
                     'labs/parameter-modes/measure.py', 'labs/parameter-modes/workload_oracle.py',
                     'labs/swift-text/src/boundary.ts')
            hashes = {name: hashlib.sha256((analyze.collector.ROOT / name).read_bytes()).hexdigest() for name in names}
            hashes[names[0]] = '0' * 64
            report = dict(variant='node', runId='123', runAttempt='1', size=100, phase='measurements',
                          collectionComplete=True, checksComplete=True, taskComplete=False,
                          labGate='not-evaluated', formalFixedHostBaseline='unverified', sourceHashes=hashes,
                          foreignStringPolicy='unchecked in 0.1; validation is a separate cost experiment')
            path = root / 'l7-node-report.json'
            path.write_text(json.dumps(report))
            with self.assertRaisesRegex(ValueError, 'input hash differs'):
                analyze.audit(path)

    def test_artifact_paths_cannot_escape(self):
        with self.assertRaisesRegex(ValueError, 'invalid artifact path'):
            analyze.retained(Path('/tmp'), '../private')


if __name__ == '__main__':
    unittest.main()
