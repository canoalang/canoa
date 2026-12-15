"""Tests for the static inventory; source execution remains the conformance runner's job."""
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

MODULE = Path(__file__).with_name('diagnostic-coverage.py')
spec = importlib.util.spec_from_file_location('coverage_check', MODULE)
coverage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(coverage)


def fixture(root):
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


class CoverageTests(unittest.TestCase):
    def test_internal_codes_are_exempt_but_missing_pages_fail(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            fixture(root)
            report = coverage.audit(root)
            self.assertEqual(report['internalExempt'], 1)
            self.assertEqual(report['coveredByMarks'], 2)
            self.assertEqual(report['missingCases'], [])
            self.assertEqual(report['missingPages'], ['CN2003', 'CN9004'])
            self.assertFalse(report['passed'])

    def test_complete_inventory_needs_passing_execution_evidence_when_supplied(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            fixture(root)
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
            fixture(root)
            (root / 'tests/check/types-unknown-name.cn').write_text('x //~ unknown-code\n')
            authority = root / 'spec/language/diagnostics.md'
            authority.write_text(authority.read_text().replace('unknown-name', 'different-name'))
            report = coverage.audit(root)
            self.assertEqual(len(report['problems']), 2)
            self.assertIn('CN2003', report['missingCases'])

    def test_malformed_native_source_keeps_marks_on_runner_lines(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            fixture(root)
            path = root / 'tests/check/types-unknown-name.cn'
            # U+2028 is not a physical newline for the runner. CRLF is one.
            path.write_bytes('// text\u2028\r\n'.encode() + b'// \xff //~ CN2003\r\n')
            results = [{'path': 'check/types-unknown-name.cn', 'result': 'ok'}]
            report = coverage.audit(root, results)
            self.assertEqual(report['problems'], [])
            self.assertEqual(report['codes'][1]['verifiedMarks'], ['tests/check/types-unknown-name.cn:2'])
            path.rename(path.with_suffix('.ts'))
            self.assertEqual(len(coverage.audit(root)['problems']), 1)


@unittest.skipUnless(os.name == 'posix', 'gate.sh runs on Linux and macOS')
class GateTests(unittest.TestCase):
    def run_gate(self, failure='', met=False, elapsed=10, l5_elapsed=10, strict=True, complete=False):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture(root)
            for subdir in ('bin', 'ci', 'tests/gates', 'target/release', 'target/conformance'):
                (root / subdir).mkdir(parents=True, exist_ok=True)
            (root / 'tests/gates/met.txt').write_text('m1\n' if met else '')
            for file in ('gate.sh', 'diagnostic-coverage.py', 'record.py'):
                shutil.copyfile(MODULE.with_name(file), root / 'ci' / file)
            if complete:
                for code in ('CN2003', 'CN9004'):
                    page = root / f'website/errors/{code}.md'
                    page.parent.mkdir(parents=True, exist_ok=True)
                    page.write_text(f'# {code}\n\nExplanation.\n')
            if failure == 'audit':
                (root / 'spec/language/diagnostics.md').write_text('')
            # A previously successful report must not survive a new run with no result.
            (root / 'target/ci-evidence').mkdir(parents=True)
            (root / 'target/ci-evidence/checks.report.json').write_text(
                '[{"path":"check/types-unknown-name.cn","result":"ok"}]'
            )
            (root / 'tests/gates/m1.txt').write_text('conformance/run/one\ncheck/types-unknown-name.cn\n')
            paths = [f'conformance/run/case-{i}' for i in range(20)]
            (root / 'tests/gates/l5.txt').write_text('\n'.join(paths) + '\n')
            for i, path in enumerate(paths):
                source = root / 'tests' / path / 'main.cn'
                source.parent.mkdir(parents=True)
                source.write_text(f'export fn main() {{ print({i}) }}\n')
            commands = {
                'bin/cargo': '[ "$GATE_FAILURE" != build ] || exit 2',
                'bin/date': 'count=$(cat clock 2>/dev/null || echo 0)\n'
                            'case "$count" in 0) echo 0;; 1|2) echo "$GATE_ELAPSED";; '
                            '*) echo "$((GATE_ELAPSED + GATE_L5_ELAPSED))";; esac\n'
                            'echo "$((count + 1))" > clock',
                'bin/python3': (
                    'if [ "$1" = -B ]; then [ "$GATE_FAILURE" != unit ] || exit 2; exit 0; fi\n'
                    'exec "$GATE_PYTHON" "$@"'
                ),
                'target/release/canoa_conformance': """kind="$1"
selection= report=
while [ "$#" -gt 0 ]; do
  case "$1" in
    --list) selection="$2"; shift ;;
    --json) report="$2"; shift ;;
  esac
  shift
done
case "$kind" in
  --list)
    if [ -f clock ]; then [ "$GATE_FAILURE" != timed ] || exit 1
    else [ "$GATE_FAILURE" != warmup ] || exit 1; fi
    "$GATE_PYTHON" - "$selection" "$report" <<'PYJSON'
import json,sys
from pathlib import Path
rows = [dict(path=path, result='ok', runs=[dict(mode='normal', target=target, variant='test', end='trap: test')
        for target in ('ts','rust','swift','kotlin')] if path.startswith('conformance/') else [])
        for path in Path(sys.argv[1]).read_text().splitlines()]
Path(sys.argv[2]).write_text(json.dumps(rows))
PYJSON
    ;;
  check)
    case "$GATE_FAILURE" in
      check) exit 1 ;;
      missing) exit 0 ;;
      malformed) printf '[]' > "$report" ;;
      *)
        if [ "$GATE_COMPLETE" = 1 ]; then
          printf '[{"path":"check/types-unknown-name.cn","result":"ok","runs":[]},{"path":"check/values-unused.cn","result":"ok","runs":[]}]' > "$report"
        else
          printf '[{"path":"check/types-unknown-name.cn","result":"ok","runs":[]}]' > "$report"
        fi
        ;;
    esac
    ;;
esac""",
            }
            for path, script in commands.items():
                command = root / path
                command.write_text('#!/bin/sh\n' + script + '\n')
                command.chmod(0o755)
            args = ['sh', 'ci/gate.sh', 'm1']
            if strict:
                args.append('--fail-on-test-error')
            env = dict(os.environ, PATH=f'{root}/bin:{os.environ["PATH"]}',
                       GATE_FAILURE=failure, GATE_ELAPSED=str(elapsed), GATE_L5_ELAPSED=str(l5_elapsed),
                       GATE_COMPLETE='1' if complete else '0', GATE_PYTHON=sys.executable, GITHUB_SHA='a' * 40)
            result = subprocess.run(args, cwd=root, env=env, capture_output=True, text=True, timeout=10)
            evidence = root / 'target/ci-evidence/gate-result.json'
            result.gate = json.loads(evidence.read_text()) if evidence.exists() else None
            return result

    def test_existing_tests_and_audit_errors_are_fatal_in_ci(self):
        for failure in ('build', 'warmup', 'timed', 'unit', 'check', 'missing', 'malformed', 'audit'):
            with self.subTest(failure=failure):
                result = self.run_gate(failure=failure)
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertNotIn('is not yet in tests/gates/met.txt', result.stdout)

    def test_missing_coverage_and_budget_remain_milestone_obligations(self):
        result = self.run_gate(elapsed=60)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn('m1 warm suite: 60 seconds', result.stdout)
        self.assertIn('is not yet in tests/gates/met.txt (result 1)', result.stdout)
        self.assertEqual(self.run_gate(met=True).returncode, 1)

    def test_each_suite_budget_is_enforced_independently_after_the_gate_is_met(self):
        result = self.run_gate(met=True, complete=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertTrue(result.gate['met'])
        self.assertEqual(result.gate['coverageExit'], 0)
        for durations in (dict(elapsed=60), dict(l5_elapsed=60)):
            with self.subTest(durations=durations):
                result = self.run_gate(met=True, complete=True, **durations)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertEqual(result.gate['result'], 1)

    def test_the_default_milestone_probe_remains_advisory(self):
        result = self.run_gate(failure='warmup', strict=False)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn('is not yet in tests/gates/met.txt (result 1)', result.stdout)


if __name__ == '__main__':
    unittest.main()
