import tempfile
from pathlib import Path
import unittest

import map_corpus


class CorpusMap(unittest.TestCase):
    def test_all_original_rows_and_milestones_are_accounted_for(self):
        spec = (map_corpus.ROOT / 'spec/toolchain/testing.md').read_text()
        with tempfile.TemporaryDirectory() as folder:
            result = map_corpus.collect(spec, Path(folder), Path(folder))
        self.assertEqual(len(result['programs']), 175)
        self.assertEqual(result['summary']['milestones'],
                         dict(M1=2, M2=97, M3=38, M5=16, parked=22))
        derived = [r['row'] for r in result['programs'] if r['rawStep'] != (r['milestone'] or '—')]
        self.assertEqual(derived, [7, 25, 33, 54, 101, 103, 109, 125])
        self.assertEqual(len(result['summary']['missingSources']), 175)
        self.assertEqual(len(result['summary']['missingOriginalOutputs']), 175)
        self.assertEqual(result['programs'][0]['oracle'], 'new-golden')
        self.assertEqual(result['programs'][1]['oracle'], 'keep-original-output')
        self.assertEqual({r['oracle'] for r in result['programs'] if r['classification'] == 'check'},
                         {'diagnostic-marks'})
        self.assertTrue(all(r['executionEvidence'] == 'not-evaluated' for r in result['programs']))

    def test_transitive_helpers_and_changed_bytes_are_observable(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'main.ns').write_text('import { a } from "./a"\n')
            (root / 'a.ns').write_text('import { b } from "./b"\n')
            (root / 'b.ns').write_text('export const b = 1\n')
            before, imports = map_corpus.sources(root, 'main.ns')
            self.assertEqual([f['path'] for f in before], ['a.ns', 'b.ns', 'main.ns'])
            self.assertEqual(imports, ['./a', './b'])
            (root / 'b.ns').write_text('export const b = 2\n')
            after, _ = map_corpus.sources(root, 'main.ns')
            self.assertNotEqual(before, after)
            (root / 'b.ns').unlink()
            after, _ = map_corpus.sources(root, 'main.ns')
            self.assertEqual(after[1]['availability'], 'missing')
            self.assertIsNone(after[1]['sha256'])

    def test_empty_oracle_is_distinct_from_absent_material(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            absent = map_corpus.material(root, 'empty.expected')
            (root / 'empty.expected').write_bytes(b'')
            present = map_corpus.material(root, 'empty.expected')
            self.assertEqual(absent['availability'], 'missing')
            self.assertEqual(present['availability'], 'present')
            self.assertEqual(present['sha256'], map_corpus.digest(b''))

    def test_helpers_cannot_escape_the_original_checkout(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'main.ns').write_text('import { x } from "../outside"\n')
            with self.assertRaisesRegex(ValueError, 'leaves the original checkout'):
                map_corpus.sources(root, 'main.ns')

    def test_duplicate_or_unknown_spec_rows_cannot_silently_publish(self):
        spec = (map_corpus.ROOT / 'spec/toolchain/testing.md').read_text()
        for changed in [spec.replace('| 175 |', '| 174 |'),
                        spec.replace('| M1 | cause: NUM;', '| unknown | cause: NUM;', 1)]:
            with self.assertRaises(ValueError):
                map_corpus.rows(changed)


if __name__ == '__main__':
    unittest.main()
