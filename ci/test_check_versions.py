from pathlib import Path
import shutil
import tempfile
import unittest

import check_versions

ROOT = Path(__file__).resolve().parents[1]


class CheckVersions(unittest.TestCase):
    def test_the_repository_has_one_version(self):
        self.assertEqual(check_versions.problems(ROOT)[1], [])

    def test_another_tag_and_another_file_are_told(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in {'Cargo.toml', *(path.split(',')[0] for path in check_versions.versions(ROOT))}:
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(ROOT / name, root / name)
            version, found = check_versions.problems(root, 'v9.9.9')
            self.assertEqual(found, [f'the tag is v9.9.9, and the version of Cargo.toml needs v{version}'])
            self.assertEqual(check_versions.problems(root, f'v{version}')[1], [])
            manifest = root / 'editors/zed/extension.toml'
            manifest.write_text(manifest.read_text().replace(f'version = "{version}"', 'version = "9.9.9"'))
            self.assertEqual(check_versions.problems(root)[1],
                             [f'editors/zed/extension.toml has 9.9.9, and Cargo.toml has {version}'])


if __name__ == '__main__':
    unittest.main()
