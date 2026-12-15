"""Mutation tests against a complete set of collected native artifacts."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

import audit_native


class AuditControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.temp.cleanup)
        cls.folder = Path(cls.temp.name)
        for variant in audit_native.VARIANTS:
            for path in EVIDENCE.glob(f'l8-{variant}-native-*'):
                shutil.copyfile(path, cls.folder / path.name)
        audit_native.audit(cls.folder, SHA, ALLOW_DIRTY)

    def replace(self, path, data):
        original = path.read_bytes()
        self.addCleanup(path.write_bytes, original)
        path.write_bytes(data)

    def edit_report(self, variant, change):
        path = self.folder / f'l8-{variant}-native-report.json'
        report = json.loads(path.read_text())
        change(report)
        self.replace(path, (json.dumps(report) + '\n').encode())

    def rejected(self):
        with self.assertRaises(ValueError):
            audit_native.audit(self.folder, SHA, ALLOW_DIRTY)

    def test_missing_case_is_rejected(self):
        self.edit_report('rust', lambda report: report['checks'].pop())
        self.rejected()

    def test_missing_negative_control_is_rejected(self):
        self.edit_report('rust', lambda report: report['controls'].pop())
        self.rejected()

    def test_changed_stdout_effect_is_rejected(self):
        report = json.loads((self.folder / 'l8-rust-native-report.json').read_text())
        metadata = json.loads((self.folder / Path(report['checks'][0]['metadata']).name).read_text())
        path = self.folder / Path(metadata['stdout']).name
        self.replace(path, b'f ran\n' + path.read_bytes())
        self.rejected()

    def test_disagreeing_command_exit_is_rejected(self):
        report = json.loads((self.folder / 'l8-rust-native-report.json').read_text())
        path = self.folder / Path(report['checks'][0]['metadata']).name
        metadata = json.loads(path.read_text())
        metadata['commandExit'] = 70
        self.replace(path, json.dumps(metadata).encode())
        self.rejected()

    def test_changed_generated_source_is_rejected(self):
        report = json.loads((self.folder / 'l8-rust-native-report.json').read_text())
        relative = next(name for name in report['sourceHashes'] if name.endswith('Edges.rs'))
        path = self.folder / Path(report['inputSnapshots'][relative]).name
        self.replace(path, path.read_bytes() + b'// changed\n')
        self.rejected()

    def test_relaxed_strict_flag_is_rejected_even_with_a_matching_hash(self):
        def change(report):
            relative = next(name for name in report['sourceHashes'] if name.endswith('tsconfig.json'))
            path = self.folder / Path(report['inputSnapshots'][relative]).name
            config = json.loads(path.read_text())
            config['compilerOptions']['noUncheckedIndexedAccess'] = False
            content = json.dumps(config).encode()
            self.replace(path, content)
            report['sourceHashes'][relative] = hashlib.sha256(content).hexdigest()
        self.edit_report('node', change)
        self.rejected()

    def test_false_lab_completion_is_rejected(self):
        self.edit_report('rust', lambda report: report.update(taskComplete=True))
        self.rejected()

    def test_wrong_swift_version_is_rejected(self):
        report = json.loads((self.folder / 'l8-swift-native-report.json').read_text())
        for row in report['commands']:
            metadata = json.loads((self.folder / Path(row['metadata']).name).read_text())
            if metadata['command'] == ['swift', '--version']:
                path = self.folder / Path(metadata['stdout']).name
                self.replace(path, b'Swift version 6.5.0\n')
                break
        else:
            self.fail('version record missing')
        self.rejected()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--evidence', type=Path, required=True)
    parser.add_argument('--sha', required=True)
    parser.add_argument('--allow-dirty', action='store_true')
    args = parser.parse_args()
    EVIDENCE, SHA, ALLOW_DIRTY = args.evidence, args.sha, args.allow_dirty
    unittest.main(argv=[sys.argv[0]])
