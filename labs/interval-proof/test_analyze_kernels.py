"""End-to-end publication controls using the actual eight downloaded artifacts."""
import argparse
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

import analyze_kernels


class PublicationControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        analyze_kernels.collect(EVIDENCE, SHA)
        cls.temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.temp.cleanup)
        cls.folder = Path(cls.temp.name) / 'input'
        shutil.copytree(EVIDENCE, cls.folder)
        cls.path = sorted(cls.folder.rglob('l8-*-kernels-report.json'))[0]
        cls.report = json.loads(cls.path.read_text())

    def replace(self, path, data):
        original = path.read_bytes()
        self.addCleanup(path.write_bytes, original)
        path.write_bytes(data)

    def rejected_raw(self):
        with self.assertRaises(ValueError):
            analyze_kernels.raw_artifact(self.path, self.report)

    def test_seven_datasets_cannot_publish(self):
        directory = self.path.parent
        held = Path(self.temp.name) / 'held'
        directory.rename(held)
        self.addCleanup(held.rename, directory)
        with self.assertRaisesRegex(ValueError, 'eight datasets'):
            analyze_kernels.collect(self.folder, SHA)

    def test_changed_raw_stdout(self):
        row = self.report['commands'][0]
        record = self.report['rawMetadata'][row['metadata']]
        path = self.path.parent / Path(record['stdout']).name
        self.replace(path, path.read_bytes() + b'changed\n')
        self.rejected_raw()

    def test_changed_raw_metadata(self):
        row = self.report['commands'][0]
        path = self.path.parent / Path(row['metadata']).name
        record = json.loads(path.read_text())
        record['sha'] = 'different'
        self.replace(path, json.dumps(record).encode())
        self.rejected_raw()

    def test_changed_raw_rss(self):
        row = self.report['comparisons'][0]['trials'][0]
        path = self.path.parent / Path(row['rss']).name
        self.replace(path, str(row['rssKB'] + 1).encode())
        self.rejected_raw()

    def test_changed_raw_source_snapshot(self):
        snapshot = next(iter(self.report['inputSnapshots'].values()))
        path = self.path.parent / Path(snapshot).name
        self.replace(path, path.read_bytes() + b'\nchanged\n')
        self.rejected_raw()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--input', type=Path, required=True)
    parser.add_argument('--sha', required=True)
    args = parser.parse_args()
    EVIDENCE, SHA = args.input, args.sha
    unittest.main(argv=[sys.argv[0]])
