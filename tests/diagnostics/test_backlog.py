"""Ownership and execution evidence must not hide diagnostic gaps."""
import unittest

import backlog


class BacklogTests(unittest.TestCase):
    def setUp(self):
        self.codes = [
            dict(code='CN0001', name='internal-panic', internal=True,
                 marks=[], verifiedMarks=[], page=False),
            dict(code='CN2003', name='unknown-name', internal=False,
                 marks=['tests/check/unknown.cn:2'], verifiedMarks=[], page=True),
        ]
        self.owners = [dict(task='M1-04', reason='Scalar lookup',
                            fixture='source', codes=['CN2003'])]

    def test_failed_execution_is_distinct_from_missing_results_and_pages(self):
        for results, expected in [(None, 'not-run'), ([], 'missing-result'),
                                  ([dict(path='check/unknown.cn', result='FAILED')], 'failed')]:
            with self.subTest(expected=expected):
                row = backlog.rows(dict(codes=self.codes, problems=[]), self.owners, results)[0]
                self.assertEqual(row['execution'], expected)
                self.assertEqual(row['marks'], 'tests/check/unknown.cn:2')
                self.assertEqual(row['page'], 'present')
        self.codes[1]['verifiedMarks'] = ['tests/check/unknown.cn:2']
        self.assertEqual(backlog.rows(dict(codes=self.codes, problems=[]), self.owners, [])[0]['execution'], 'passed')

    def test_ownership_must_cover_each_required_code_exactly_once(self):
        for owners in [[], self.owners * 2,
                       self.owners + [dict(self.owners[0], codes=['CN2699'])],
                       [dict(self.owners[0], reason='')]]:
            with self.subTest(owners=owners), self.assertRaises(ValueError):
                backlog.rows(dict(codes=self.codes, problems=[]), owners, None)
        with self.assertRaises(ValueError):
            backlog.rows(dict(codes=self.codes, problems=['bad mark']), self.owners, None)

    def test_unmarked_code_gets_a_proposed_path_without_execution_credit(self):
        self.codes[1].update(marks=[], page=False)
        row = backlog.rows(dict(codes=self.codes, problems=[]), self.owners, None)[0]
        self.assertEqual(row['execution'], 'unmarked')
        self.assertEqual(row['sample'], 'tests/check/diagnostic-unknown-name.cn')
        self.assertEqual(row['sampleStatus'], 'proposed')
        self.assertEqual(row['page'], 'missing')

    def test_directory_results_and_partial_failures_keep_their_evidence(self):
        self.codes[1]['marks'] = ['tests/check/project/src/main.cn:3', 'tests/check/unknown.cn:2']
        self.codes[1]['verifiedMarks'] = ['tests/check/unknown.cn:2']
        results = [dict(path='check/project', result='FAILED'),
                   dict(path='check/unknown.cn', result='ok')]
        row = backlog.rows(dict(codes=self.codes, problems=[]), self.owners, results)[0]
        self.assertEqual(row['execution'], 'passed')
        self.assertEqual(row['failedCases'], 'check/project')
        self.codes[1].update(marks=[], verifiedMarks=[])
        for kind in ('native', 'project'):
            owners = [dict(self.owners[0], fixture=kind)]
            row = backlog.rows(dict(codes=self.codes, problems=[]), owners, None)[0]
            self.assertEqual(row['sample'], 'tests/check/diagnostic-unknown-name/canoa.json')

    def test_real_inventory_has_complete_ownership_and_stable_order(self):
        report = backlog.coverage.audit()
        owners = backlog.load_owners()
        rows = backlog.rows(report, owners, None)
        self.assertEqual(len(rows), report['requiredCodes'])
        self.assertEqual([row['code'] for row in rows], sorted(row['code'] for row in rows))
        self.assertEqual(rows, backlog.rows(report, owners, None))
        self.assertTrue(all(row['task'] and row['reason'] for row in rows))


if __name__ == '__main__':
    unittest.main()
