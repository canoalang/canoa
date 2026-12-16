"""Mutation controls for an actual collected kernel report."""
import argparse
import base64
import copy
import hashlib
import json
from pathlib import Path
import sys
import unittest

import audit_kernels


class AuditControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = json.loads(REPORT.read_text())
        audit_kernels.audit(cls.original, SHA, ALLOW_DIRTY, MEASUREMENTS)

    def setUp(self):
        self.report = copy.deepcopy(self.original)

    def rejected(self):
        with self.assertRaises(ValueError):
            audit_kernels.audit(self.report, SHA, ALLOW_DIRTY, MEASUREMENTS)

    def test_missing_case(self):
        self.report['checks'].pop(0)
        self.rejected()

    def test_changed_case_argv(self):
        row = self.report['checks'][0]
        self.report['rawMetadata'][row['metadata']]['command'][-1] = '100'
        self.rejected()

    def test_changed_stdout(self):
        row = next(r for r in self.report['commands'] if r['metadata'] == self.report['checks'][0]['metadata'])
        data = b'wrong\n'
        key = hashlib.sha256(data).hexdigest()
        self.report['streamsBase64'][key] = base64.b64encode(data).decode()
        row['stdout'] = key
        self.rejected()

    def test_disagreeing_exit(self):
        row = self.report['checks'][0]
        self.report['rawMetadata'][row['metadata']]['commandExit'] = 70
        self.rejected()

    def test_changed_workflow_identity(self):
        row = self.report['checks'][0]
        self.report['rawMetadata'][row['metadata']]['run'] = 'different-run'
        self.rejected()

    def test_substituted_program(self):
        row = self.report['checks'][1]
        self.report['rawMetadata'][row['metadata']]['command'][0] = 'other-program'
        self.rejected()

    def test_changed_source_snapshot(self):
        relative = next(iter(self.report['inputSnapshotsBase64']))
        content = base64.b64decode(self.report['inputSnapshotsBase64'][relative]) + b'\nchanged\n'
        self.report['inputSnapshotsBase64'][relative] = base64.b64encode(content).decode()
        self.rejected()

    def test_relaxed_release_profile_with_matching_hash(self):
        variant = self.report['variant']
        name = 'Cargo.toml' if variant == 'rust' else 'Package.swift' if variant.startswith('swift') else 'tsconfig.json'
        if variant == 'kotlin':
            row = next(r for r in self.report['rawMetadata'].values() if '-Werror' in r['command'])
            row['command'].remove('-Werror')
        else:
            relative = next(r for r in self.report['inputSnapshotsBase64'] if r.endswith('/' + name))
            content = base64.b64decode(self.report['inputSnapshotsBase64'][relative])
            if variant == 'rust':
                content = content.replace(b'opt-level=3', b'opt-level=0')
            elif variant.startswith('swift'):
                content = content.replace(b'swiftLanguageModes: [.v6]', b'swiftLanguageModes: [.v5]')
            else:
                config = json.loads(content)
                config['compilerOptions']['noUncheckedIndexedAccess'] = False
                content = json.dumps(config).encode()
            self.report['inputSnapshotsBase64'][relative] = base64.b64encode(content).decode()
            self.report['sourceHashes'][relative] = hashlib.sha256(content).hexdigest()
        self.rejected()

    def test_false_task_completion(self):
        self.report['taskComplete'] = True
        self.rejected()

    def test_calibration_cannot_be_published(self):
        self.report['phase'] = 'calibration'
        self.rejected()

    def test_modified_tracked_sources(self):
        self.report['rawMetadata'][self.report['commands'][0]['metadata']]['trackedChanges'] = True
        with self.assertRaises(ValueError):
            audit_kernels.audit(self.report, SHA, False, MEASUREMENTS)

    def test_missing_timed_trial(self):
        if not MEASUREMENTS:
            self.skipTest('measurement control')
        self.report['comparisons'][0]['trials'].pop()
        self.rejected()

    def test_reversed_timed_pair(self):
        if not MEASUREMENTS:
            self.skipTest('measurement control')
        rows = self.report['comparisons'][0]['trials']
        rows[0], rows[1] = rows[1], rows[0]
        self.rejected()

    def test_changed_rss(self):
        if not MEASUREMENTS:
            self.skipTest('measurement control')
        self.report['comparisons'][0]['trials'][1]['rssKB'] += 1
        self.rejected()

    def test_changed_summary(self):
        if not MEASUREMENTS:
            self.skipTest('measurement control')
        self.report['comparisons'][0]['timeRatio'] += 1
        self.rejected()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--report', type=Path, required=True)
    parser.add_argument('--sha', required=True)
    parser.add_argument('--allow-dirty', action='store_true')
    parser.add_argument('--measurements', action='store_true')
    args = parser.parse_args()
    REPORT, SHA, ALLOW_DIRTY, MEASUREMENTS = args.report, args.sha, args.allow_dirty, args.measurements
    unittest.main(argv=[sys.argv[0]])
