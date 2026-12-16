import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import run_native


class CollectorTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.root_patch = patch.object(run_native, 'ROOT', self.root)
        self.root_patch.start()
        self.addCleanup(self.root_patch.stop)
        # macOS platform.platform() may start `file` through subprocess too.
        # Keep host discovery outside this fixture's mocked Git command.
        host_patch = patch.object(run_native.platform, 'platform', return_value='test-host')
        host_patch.start()
        self.addCleanup(host_patch.stop)
        with patch.object(run_native.subprocess, 'check_output', return_value='test-sha\n'):
            self.session = run_native.Session('swift')

    def recorder(self, exit=0, stdout=b'', stderr=b'', command_exit=None, sha='test-sha', process_exit=None):
        def execute(command, **_kwargs):
            name = command[2]
            self.assertRegex(name, r'^[a-z0-9-]+$')
            folder = self.root / 'target/ci-evidence'
            for stream, data in [('stdout', stdout), ('stderr', stderr)]:
                (folder / f'{name}.{stream}').write_bytes(data)
            metadata = dict(sha=sha, exit=exit, commandExit=exit if command_exit is None else command_exit,
                            stdout=f'target/ci-evidence/{name}.stdout', stderr=f'target/ci-evidence/{name}.stderr')
            (folder / f'{name}.metadata.json').write_text(json.dumps(metadata))
            return subprocess.CompletedProcess(command, exit if process_exit is None else process_exit, b'', b'')
        return execute

    def test_expected_traps_preserve_all_streams_and_exit(self):
        expected = dict(exit=70, stdout=b'f ran\n', stderr=b'canoa: trap: index out of range\n')
        with patch.object(run_native.subprocess, 'run', side_effect=self.recorder(**expected)):
            row, stdout = self.session.record('sumBytes_checked', ['program'], expected=expected)
        self.assertEqual(row['exit'], 70)
        self.assertEqual(stdout, b'f ran\n')

    def test_changed_trace_and_disagreeing_exit_are_rejected(self):
        expected = dict(exit=70, stdout=b'', stderr=b'canoa: trap: index out of range\n')
        for changes in [dict(stdout=b'f ran\n'), dict(command_exit=0), dict(process_exit=0)]:
            actual = dict(expected, **{k: v for k, v in changes.items() if k in expected})
            actual.update({k: v for k, v in changes.items() if k not in expected})
            with patch.object(run_native.subprocess, 'run', side_effect=self.recorder(**actual)):
                with self.assertRaises(RuntimeError):
                    self.session.record('probe', ['program'], expected=expected)

    def test_revision_changes_and_wrong_tool_versions_are_rejected(self):
        with patch.object(run_native.subprocess, 'run', side_effect=self.recorder(sha='other')):
            with self.assertRaises(RuntimeError):
                self.session.record('setup', ['compiler'])
        with patch.object(run_native.subprocess, 'run', side_effect=self.recorder(stdout=b'wrong compiler\n')):
            with self.assertRaises(RuntimeError):
                self.session.record('setup', ['compiler'], pattern=r'Swift version 6\.4\.2\b')

    def test_missing_recorder_output_is_rejected(self):
        with patch.object(run_native.subprocess, 'run', return_value=subprocess.CompletedProcess([], 2, b'', b'failure')):
            with self.assertRaises(RuntimeError):
                self.session.record('setup', ['compiler'])

    def test_profile_cleanup_never_removes_another_profiles_evidence(self):
        evidence = self.root / 'target/ci-evidence'
        sibling = evidence / 'l8-swift-mainactor-native-report.json'
        sibling.write_text('{}')
        with patch.object(run_native.subprocess, 'check_output', return_value='test-sha\n'):
            run_native.Session('swift')
        self.assertTrue(sibling.is_file())


if __name__ == '__main__':
    unittest.main()
