"""Exercise real subprocess exits and durable CI evidence, without a native toolchain."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name('record.py').resolve()


class RecordTests(unittest.TestCase):
    def run_record(self, directory, code, *, report=False, l5=False, selection=None):
        args = [sys.executable, str(SCRIPT), 'test']
        if report:
            args += ['--report', 'target/ci-evidence/result.json']
        if l5:
            args += ['--l5']
        args += ['--', sys.executable, '-c', code]
        if selection:
            args += ['--list', selection]
        return subprocess.run(args, cwd=directory, capture_output=True, text=True,
                              env=dict(os.environ, GITHUB_SHA='a' * 40), timeout=10)

    def metadata(self, directory):
        return json.loads((Path(directory) / 'target/ci-evidence/test.metadata.json').read_text())

    def test_command_failure_retains_both_streams_and_status(self):
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_record(directory, 'import sys; print("out"); print("err", file=sys.stderr); sys.exit(7)')
            self.assertEqual(result.returncode, 7, result.stdout + result.stderr)
            report = self.metadata(directory)
            self.assertEqual(report['sha'], 'a' * 40)
            self.assertEqual(report['commandExit'], 7)
            self.assertEqual(report['exit'], 7)
            self.assertGreaterEqual(report['elapsedSeconds'], 0)
            self.assertEqual((Path(directory) / report['stdout']).read_text(), 'out\n')
            self.assertEqual((Path(directory) / report['stderr']).read_text(), 'err\n')

    def test_missing_compiler_still_writes_evidence(self):
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                [sys.executable, str(SCRIPT), 'missing', '--', str(Path(directory) / 'missing-compiler')],
                cwd=directory, capture_output=True, text=True,
                env=dict(os.environ, GITHUB_SHA='a' * 40), timeout=10)
            self.assertEqual(result.returncode, 127, result.stdout + result.stderr)
            data = json.loads((Path(directory) / 'target/ci-evidence/missing.metadata.json').read_text())
            self.assertEqual(data['commandExit'], 127)
            self.assertTrue((Path(directory) / data['stderr']).read_text())

    def test_success_cannot_reuse_a_stale_report(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'target/ci-evidence/result.json'
            path.parent.mkdir(parents=True)
            path.write_text('[{"path":"check/a.cn","result":"ok","runs":[]}]')
            result = self.run_record(directory, 'pass', report=True)
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertFalse(path.exists())
            self.assertIn('reportError', self.metadata(directory))

    def test_failed_case_cannot_pass_with_a_zero_producer_exit(self):
        with tempfile.TemporaryDirectory() as directory:
            result = self.run_record(directory, '''from pathlib import Path
Path('target/ci-evidence/result.json').write_text('[{"path":"check/a.cn","result":"FAILED","runs":[]}]')''', report=True)
            self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
            self.assertEqual(self.metadata(directory)['casePaths'], ['check/a.cn'])

    def test_a_skipped_case_passes_and_an_expected_failure_fails_only_in_a_list(self):
        with tempfile.TemporaryDirectory() as directory:
            (Path(directory) / 'selection.txt').write_text('check/a.cn\n')
            for result, in_list in [('skip', 0), ('xfail', 1)]:
                code = f"""from pathlib import Path
Path('target/ci-evidence/result.json').write_text('[{{"path":"check/a.cn","result":"{result}","runs":[]}}]')"""
                self.assertEqual(self.run_record(directory, code, report=True).returncode, 0)
                self.assertEqual(self.run_record(directory, code, report=True, selection='selection.txt').returncode,
                                 in_list)

    def test_reports_actual_variants_and_keeps_incomplete_coverage_distinct(self):
        with tempfile.TemporaryDirectory() as directory:
            payload = [{'path': 'conformance/run/a', 'result': 'ok', 'runs': [
                {'mode': 'normal', 'target': 'rust', 'variant': 'stable', 'end': 'exit: 0'}]}]
            code = f"from pathlib import Path; Path('target/ci-evidence/result.json').write_text({json.dumps(payload)!r})"
            result = self.run_record(directory, code, report=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(self.metadata(directory)['variants'], ['normal/rust/stable/native'])
            data = {'requiredCodes': 2, 'verifiedCodes': 1, 'passed': False}
            code = f"from pathlib import Path; Path('target/ci-evidence/result.json').write_text({json.dumps(data)!r})"
            result = self.run_record(directory, code, report=True)
            self.assertEqual(result.returncode, 3, result.stdout + result.stderr)
            self.assertFalse(self.metadata(directory)['summary']['passed'])


    def test_a_report_must_contain_the_selected_cases(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'selection.txt').write_text('check/expected.cn\n')
            code = "from pathlib import Path; Path('target/ci-evidence/result.json').write_text('[{\"path\":\"check/other.cn\",\"result\":\"ok\",\"runs\":[]}]')"
            result = self.run_record(directory, code, report=True, selection='selection.txt')
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn('selected cases', self.metadata(directory)['reportError'])

    def test_l5_requires_distinct_inputs_and_each_target_for_each_program(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            paths = [f'conformance/run/program-{i}' for i in range(20)]
            for i, path in enumerate(paths):
                source = root / 'tests' / path / 'main.cn'
                source.parent.mkdir(parents=True)
                source.write_text(f'export fn main() {{ print({i}) }}\n')
            (root / 'selection.txt').write_text('\n'.join(paths) + '\n')
            rows = [dict(path=path, result='ok', runs=[
                dict(mode='normal', target=target, variant='test',
                     end='trap: deliberate' if i == 0 else 'exit: 0')
                for target in ('ts', 'rust', 'swift', 'kotlin')]) for i, path in enumerate(paths)]

            def run():
                code = f"from pathlib import Path; Path('target/ci-evidence/result.json').write_text({json.dumps(rows)!r})"
                return self.run_record(directory, code, report=True, l5=True, selection='selection.txt')

            result = run()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(len(set(self.metadata(directory)['inputHashes'].values())), 20)
            first = root / 'tests' / paths[0] / 'main.cn'
            original = first.read_bytes()
            first.write_bytes((root / 'tests' / paths[1] / 'main.cn').read_bytes())
            result = run()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn('distinct', self.metadata(directory)['reportError'])
            first.write_bytes(original)
            rows[1]['runs'].pop()
            result = run()
            self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
            self.assertIn('four targets', self.metadata(directory)['reportError'])


if __name__ == '__main__':
    unittest.main()
