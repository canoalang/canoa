"""Black-box output/exit controls and checks of the required paired protocol."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

import measure


class ProtocolTests(unittest.TestCase):
    def test_order_discard_and_startup_subtraction(self):
        calls = []

        def run(workload, mode, n, role, phase, pair):
            calls.append((n, role, phase, pair))
            seconds = 999 if pair == 0 else (pair if role == 'reference' else 2 * pair)
            if phase == 'zero':
                seconds = 0.1 if role == 'reference' else 0.2
            rss = (100 if role == 'reference' else 150) + pair
            return dict(role=role, phase=phase, pair=pair, seconds=seconds, rssKB=rss)

        result = measure.comparison('tree', 'every', ['every'], 100, run)
        self.assertEqual(len(result['checks']), 4)
        self.assertEqual(len(result['trials']), 44)
        self.assertEqual(calls[:4], [(1, 'reference', 'check', 1), (1, 'candidate', 'check', 1),
                                    (0, 'reference', 'check', 0), (0, 'candidate', 'check', 0)])
        self.assertEqual([(r, p, i) for _, r, p, i in calls[4:]],
                         [(r, p, i) for p in ('size', 'zero') for i in range(11) for r in ('reference', 'candidate')])
        self.assertEqual(result['medians']['reference']['size'], 5.5)
        self.assertAlmostEqual(result['medians']['reference']['netSeconds'], 5.4)
        self.assertAlmostEqual(result['timeRatio'], 2)
        self.assertAlmostEqual(result['memoryRatio'], 155.5 / 105.5)
        self.assertFalse(result['withinBudget'])

    def test_nonpositive_net_time_is_a_failure(self):
        rows = [dict(role=r, phase=p, pair=i, seconds=1, rssKB=10)
                for r in ('reference', 'candidate') for p in ('size', 'zero') for i in range(11)]
        with self.assertRaisesRegex(RuntimeError, 'size is too small'):
            measure.summarize(rows, 1.5)

    def test_memory_budget_is_independent_of_time(self):
        rows = [dict(role=r, phase=p, pair=i, seconds=2 if p == 'size' else 1,
                     rssKB=100 if r == 'reference' else 200)
                for r in ('reference', 'candidate') for p in ('size', 'zero') for i in range(11)]
        result = measure.summarize(rows, 1.5)
        self.assertEqual(result['timeRatio'], 1)
        self.assertEqual(result['memoryRatio'], 2)
        self.assertFalse(result['withinBudget'])
        self.assertIsNone(measure.summarize(rows, None)['withinBudget'])

    def test_missing_retained_trial_is_a_failure(self):
        with self.assertRaisesRegex(RuntimeError, 'ten retained trials'):
            measure.summarize([], 1.5)

    def test_preflight_never_collects_timing_pairs(self):
        calls = []

        def run(w, m, n, r, p, i):
            calls.append(p)
            return {}

        result = measure.comparison('chain', 'some', ['some', 'take'], 100, run, check_only=True)
        self.assertEqual(calls, ['check'] * 4)
        self.assertEqual(result['trials'], [])
        self.assertNotIn('timeRatio', result)


class NativeFailureControls(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='l6-measure-control-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        # Exercise the collector's real subprocess/stream path, without depending
        # on a platform's installed GNU time for a failure-control unit test.
        timer = self.root / 'timer.py'
        timer.write_text('#!/usr/bin/env python3\nimport pathlib,subprocess,sys\n'
                         'pathlib.Path(sys.argv[sys.argv.index("-o")+1]).write_text("42\\n")\n'
                         'raise SystemExit(subprocess.run(sys.argv[sys.argv.index("--")+1:]).returncode)\n')
        timer.chmod(0o755)
        self.session = measure.Session('test-control')
        self.session.time = str(timer)

    def run_control(self, code):
        program = self.root / 'program.py'
        program.write_text(code)
        programs = dict(work=[sys.executable, str(program)])
        return measure.comparison('reducer', 'every', ['every'], 100,
                                  lambda w, m, n, r, p, i: self.session.trial(programs, w, m, n, r, p, i))

    def test_wrong_output_stops_before_any_timing_pair(self):
        with self.assertRaisesRegex(RuntimeError, 'outputs differ'):
            self.run_control('print("wrong")\n')
        self.assertEqual(len(self.session.report['commands']), 1)
        command = self.session.report['commands'][0]
        metadata = json.loads((measure.ROOT / command['metadata']).read_text())
        self.assertEqual(metadata['exit'], 0)
        self.assertEqual((measure.ROOT / metadata['stdout']).read_bytes(), b'wrong\n')
        self.assertIn('-check-', command['metadata'])

    def test_correct_output_with_failed_exit_is_rejected(self):
        with self.assertRaisesRegex(RuntimeError, 'command failed'):
            self.run_control('import sys\nprint("696339265")\nsys.exit(7)\n')
        self.assertEqual(len(self.session.report['commands']), 1)
        metadata = json.loads((measure.ROOT / self.session.report['commands'][0]['metadata']).read_text())
        self.assertEqual(metadata['exit'], 7)
        self.assertEqual((measure.ROOT / metadata['stdout']).read_bytes(), b'696339265\n')


if __name__ == '__main__':
    unittest.main()
