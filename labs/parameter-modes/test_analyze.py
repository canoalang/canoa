"""Independent assessment and incomplete-evidence controls."""
from pathlib import Path
import subprocess
import hashlib
import json
import sys
import tempfile
import unittest

import analyze


def sample(failing_fallback=False):
    rows = []
    for workload, groups in analyze.ALIASES.items():
        for candidate, aliases in groups:
            failed = ((workload == 'machine' and candidate == 'every')
                      or (workload in ('tree', 'chain') and candidate == 'some')
                      or (failing_fallback and workload == 'machine' and candidate == 'some'))
            rows.append(dict(workload=workload, aliases=aliases, timeRatio=2 if failed else 1,
                             memoryRatio=1, withinBudget=None if workload == 'reducer-history' else not failed))
    return [('ubuntu-24.04', 'node', dict(comparisons=rows))]


class AssessmentTests(unittest.TestCase):
    def test_current_fallback_is_distinct_from_uniform_rules(self):
        result = analyze.assess(sample())
        self.assertEqual(result['singleRuleWithoutLine'], dict(every=False, some=False, two=True))
        self.assertTrue(result['currentEveryPathWithMachineTakeOver'])
        self.assertEqual(result['fallbackSelection']['machine'], 'take')
        self.assertEqual(result['formalFixedHostBaseline'], 'unverified')

    def test_one_variant_failure_invalidates_fallback(self):
        self.assertFalse(analyze.assess(sample() + sample(True))['currentEveryPathWithMachineTakeOver'])

    def test_independent_medians_discard_first_and_subtract_zero(self):
        rows = []
        for phase in ('size', 'zero'):
            for i in range(11):
                for role in ('reference', 'candidate'):
                    multiplier = 1 if role == 'reference' else 2
                    seconds = 999 if i == 0 else multiplier * (i if phase == 'size' else 0.1)
                    rows.append(dict(role=role, phase=phase, pair=i, seconds=seconds, rssKB=100 * multiplier))
        time, memory = analyze.medians(rows)
        self.assertAlmostEqual(time, 2)
        self.assertEqual(memory, 2)

    def test_incomplete_input_cannot_publish_results(self):
        with tempfile.TemporaryDirectory(prefix='l6-analysis-control-') as temp:
            root = Path(temp)
            output = root / 'published'
            result = subprocess.run([sys.executable, '-B', str(analyze.measure.LAB / 'analyze.py'),
                                     '--input', str(root), '--output', str(output)], capture_output=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn(b'twelve complete', result.stderr)
            self.assertFalse(output.exists())

    def test_bootstrap_revision_cannot_hide_changed_measured_code(self):
        with tempfile.TemporaryDirectory(prefix='l6-input-control-') as temp:
            root = Path(temp) / 'l6-measurements-ubuntu-24.04-node-123-1'
            root.mkdir()
            names = ('labs/parameter-modes/measure.py', 'labs/parameter-modes/workload_oracle.py',
                     'ci/record.py', 'labs/parameter-modes/src/copy-modes.ts', 'labs/parameter-modes/src/workloads.ts')
            hashes = {name: hashlib.sha256((analyze.measure.ROOT / name).read_bytes()).hexdigest() for name in names}
            hashes[names[0]] = '0' * 64
            report = dict(variant='node', runId='123', runAttempt='1', phase='measurements',
                          collectionComplete=True, checksComplete=True, taskComplete=False,
                          labGate='not-evaluated', workloads=list(analyze.measure.WORKLOADS), size=100,
                          target='ts', sourceHashes=hashes)
            path = root / 'l6-bench-node-report.json'
            path.write_text(json.dumps(report))
            with self.assertRaisesRegex(ValueError, 'input hash differs'):
                analyze.audit(path)

    def test_artifact_paths_cannot_escape_the_download(self):
        with self.assertRaisesRegex(ValueError, 'invalid artifact path'):
            analyze.artifact(Path('/tmp'), '../private-file')


if __name__ == '__main__':
    unittest.main()
