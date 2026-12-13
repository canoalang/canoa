"""Tests for the static inventory; source execution remains the conformance runner's job."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

MODULE = Path(__file__).with_name('diagnostic-coverage.py')
spec = importlib.util.spec_from_file_location('coverage_check', MODULE)
coverage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(coverage)


class CoverageTests(unittest.TestCase):
    def fixture(self, root):
        files = {
            'crates/canoa_base/src/codes.rs': '    error(1, "internal-panic"),\n    error(2003, "unknown-name"),\n    warning(9004, "unused-binding"),\n',
            'spec/language/diagnostics.md': '| CN0001 | `internal-panic` | error | 1 | rule |\n| CN2003 | `unknown-name` | error | 2 | rule |\n| CN9004 | `unused-binding` | warning | 3 | rule |\n',
            'tests/check/types-unknown-name.cn': 'print(missing) //~ unknown-name\n',
            'tests/check/values-unused.cn': 'const x = 1 //~ CN9004\n',
        }
        for path, text in files.items():
            output = root / path
            output.parent.mkdir(parents=True, exist_ok=True)
            output.write_text(text)

    def test_internal_codes_are_exempt_but_missing_pages_fail(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            self.fixture(root)
            report = coverage.audit(root)
            self.assertEqual(report['internalExempt'], 1)
            self.assertEqual(report['coveredByMarks'], 2)
            self.assertEqual(report['missingCases'], [])
            self.assertEqual(report['missingPages'], ['CN2003', 'CN9004'])
            self.assertFalse(report['passed'])

    def test_complete_inventory_needs_passing_execution_evidence_when_supplied(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            self.fixture(root)
            for code in ('CN2003', 'CN9004'):
                page = root / f'website/errors/{code}.md'
                page.parent.mkdir(parents=True, exist_ok=True)
                page.write_text(f'# {code}\n\nExplanation.\n')
            results = [{'path': 'check/types-unknown-name.cn', 'result': 'ok'},
                       {'path': 'check/values-unused.cn', 'result': 'FAILED'}]
            report = coverage.audit(root, results)
            self.assertEqual(report['verifiedCodes'], 1)
            self.assertFalse(report['passed'])
            results[1]['result'] = 'ok'
            self.assertTrue(coverage.audit(root, results)['passed'])
            self.assertEqual(coverage.audit(root, results), coverage.audit(root, results))

    def test_unknown_marks_and_changed_authority_fail(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            self.fixture(root)
            (root / 'tests/check/types-unknown-name.cn').write_text('x //~ unknown-code\n')
            authority = root / 'spec/language/diagnostics.md'
            authority.write_text(authority.read_text().replace('unknown-name', 'different-name'))
            report = coverage.audit(root)
            self.assertEqual(len(report['problems']), 2)
            self.assertIn('CN2003', report['missingCases'])


if __name__ == '__main__':
    unittest.main()
