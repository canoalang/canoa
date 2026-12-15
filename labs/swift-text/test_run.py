"""The collector must reject plausible output from a failed command, and wrong output."""
import sys
import unittest

import oracle
from run import Session


class FailureControls(unittest.TestCase):
    def test_wrong_output_is_rejected(self):
        session = Session('control')
        with self.assertRaisesRegex(RuntimeError, 'output differs'):
            session.record('wrong', [sys.executable, '-c', 'print(123)'], expected=b'456\n')

    def test_nonzero_exit_with_correct_output_is_rejected(self):
        session = Session('control')
        with self.assertRaisesRegex(RuntimeError, 'command failed'):
            session.record('failed', [sys.executable, '-c', 'print(123);raise SystemExit(7)'], expected=b'123\n')

    def test_negative_control_must_actually_fail(self):
        session = Session('control')
        with self.assertRaisesRegex(RuntimeError, 'negative control'):
            session.record('not-failed', [sys.executable, '-c', 'print("expected message")'], control=b'expected message')

    def test_boundary_oracle_rejects_unpaired_surrogates(self):
        self.assertEqual(oracle.facts(False), b'1 1 1 1 1 0 0 0 0 0 0 1 1\n')
        for workload in (*oracle.SWIFT_WORKLOADS, *oracle.BOUNDARY_WORKLOADS):
            self.assertEqual(oracle.expected(workload, 0), b'0\n')


if __name__ == '__main__':
    unittest.main()
