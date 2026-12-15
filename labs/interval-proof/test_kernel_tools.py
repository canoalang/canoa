import unittest

import generate_kernels
import kernel_oracle
import run_kernels


class FakeSession(run_kernels.Session):
    def __init__(self):
        self.variant = 'rust'
        self.report = dict(checks=[], comparisons=[], collectionComplete=False)

    def hardware(self):
        pass

    def probe(self, program, workload, form, repeats, size):
        self.report['checks'].append(dict(workload=workload, form=form, repeats=repeats, size=size))

    def trial(self, program, workload, form, repeats, role, phase, pair):
        seconds = 1 if phase == 'zero' else 2 if role == 'reference' else 3
        return dict(role=role, phase=phase, pair=pair, n=repeats,
                    seconds=1000 if pair == 0 else seconds, rssKB=100 if role == 'reference' else 150)


class KernelToolsTests(unittest.TestCase):
    def test_eleven_ordered_pairs_then_eleven_zero_pairs(self):
        session = FakeSession()
        session.measure(['program'], ['sum'])
        self.assertEqual(len(session.report['comparisons']), 3)
        for comparison in session.report['comparisons']:
            trials = comparison['trials']
            self.assertEqual(len(trials), 44)
            for phase, rows in [('size', trials[:22]), ('zero', trials[22:])]:
                self.assertEqual([(r['role'], r['phase'], r['pair']) for r in rows],
                                 [(role, phase, pair) for pair in range(11) for role in ['reference', 'candidate']])
            self.assertEqual(comparison['timeRatio'], 2)
            self.assertEqual(comparison['memoryRatio'], 1.5)
        self.assertFalse(session.report['collectionComplete'])

    def test_calibration_never_becomes_a_published_measurement(self):
        session = FakeSession()
        session.measure(['program'], ['sum'], calibrate=True)
        self.assertEqual(session.report['phase'], 'calibration')
        self.assertFalse(session.report['collectionComplete'])
        self.assertTrue(all(len(c['trials']) == 4 and 'timeRatio' not in c for c in session.report['comparisons']))

    def test_all_kernel_marks_and_counters_are_required(self):
        text = (generate_kernels.LAB / 'marks.txt').read_text()
        marks, counters = generate_kernels.read_marks(text)
        self.assertEqual((len(marks), len(counters)), (27, 6))
        lines = text.splitlines()
        for damaged in ['\n'.join(line for line in lines if not line.startswith('sum.add ')),
                        text + next(line for line in lines if line.startswith('sum.add '))]:
            with self.assertRaises(ValueError):
                generate_kernels.read_marks(damaged)

    def test_exact_small_matrix_checksum(self):
        self.assertEqual(kernel_oracle.value('matmul', 0), 0)
        self.assertEqual(kernel_oracle.value('matmul', 1), 3)
        self.assertEqual(kernel_oracle.value('matmul', 2), 107)

    def test_full_dataset_golden_values(self):
        expected = dict(sum=499766434, sumBytes=127497546, dot=86244, fib=9227465,
                        sieve=348513, format=1377780, bsearch=100011, matmul=1203833266)
        for workload, result in expected.items():
            self.assertEqual(kernel_oracle.value(workload, kernel_oracle.SIZES[workload]), result, workload)

    def test_rust_parentheses_preserve_expression_precedence(self):
        self.assertEqual(generate_kernels.unparen('((x + y))'), 'x + y')
        self.assertEqual(generate_kernels.unparen('(x) + (y)'), '(x) + (y)')


if __name__ == '__main__':
    unittest.main()
