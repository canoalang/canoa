#!/usr/bin/env python3
"""Offline regressions for ci/load-test.sh: the judge of each kind and the rule of `tests/gates/met.txt`.

The script runs in a temporary root with a `cargo` that builds nothing and a `lab` that prints a written result.
"""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent

RESULT = """handler 127.0.0.1:1, api 127.0.0.1:2
check page     / equal, 218 bytes
11 pairs of runs of 5 s, 32 connections, the first pair dropped

kind      handler med      api med handler min-max  api min-max    ratio
  page pair 0: handler 83673 req/s, api 78026 req/s
page            83673        78026 37795-167442 45966-130820    {page}
list            68457        63648 34152-104248 42468-112824    1.076
summary         80176        65572 28887-94978 29676-106491    {summary}
"""


class LoadTest(unittest.TestCase):
    def run_script(self, met, page='1.072', summary='1.150', lab_status=0, lab_error=''):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'ci').mkdir()
            shutil.copy(ROOT / 'ci/load-test.sh', root / 'ci/load-test.sh')
            (root / 'examples/api').mkdir(parents=True)
            (root / 'tests/gates').mkdir(parents=True)
            (root / 'tests/gates/met.txt').write_text(met)
            release = root / 'labs/rust-server/target/release'
            release.mkdir(parents=True)
            (root / 'result.txt').write_text(RESULT.format(page=page, summary=summary))
            lab = release / 'lab'
            lab.write_text('#!/bin/sh\n'
                           f'[ "$1" = compare ] || exit 9\n'
                           f'cat "{root}/result.txt"\n'
                           f'[ -z "{lab_error}" ] || echo "{lab_error}" >&2\n'
                           f'exit {lab_status}\n')
            lab.chmod(0o755)
            bin_dir = root / 'bin'
            bin_dir.mkdir()
            (bin_dir / 'cargo').write_text(f'#!/bin/sh\necho "$PWD $*" >> "{root}/cargo-calls"\n')
            (bin_dir / 'cargo').chmod(0o755)
            compiler = root / 'canoa'
            compiler.write_text('#!/bin/sh\n')
            compiler.chmod(0o755)
            env = dict(os.environ, PATH=f'{bin_dir}{os.pathsep}{os.environ["PATH"]}', CANOA_BINARY=str(compiler))
            done = subprocess.run(['bash', str(root / 'ci/load-test.sh')], env=env, capture_output=True, text=True,
                                  timeout=60)
            calls = (root / 'cargo-calls').read_text().splitlines()
            return done, calls, root

    def test_builds_both_servers_in_release_mode(self):
        done, calls, root = self.run_script('')
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(calls, [f'{root}/examples/api build --release',
                                 f'{root}/labs/rust-server build --release --locked --bins'])

    def test_every_kind_within_the_budget_passes(self):
        done, _, _ = self.run_script('m5\n')
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn('load test: every kind is within 1.2', done.stdout)

    def test_a_miss_fails_only_after_m5_is_met(self):
        done, _, _ = self.run_script('m5\n', summary='1.223')
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn('load test: summary: the handler is 1.223 times api/, above 1.2', done.stdout)
        done, _, _ = self.run_script('m1\nm4\n', summary='1.223')
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn('load test: summary: the handler is 1.223 times api/, above 1.2', done.stdout)
        self.assertIn('m5 is not in tests/gates/met.txt', done.stdout)

    def test_a_failed_comparison_is_reported(self):
        done, _, _ = self.run_script('m5\n', lab_status=1, lab_error='the answers differ: list /api/todos')
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn('the answers differ', done.stdout + done.stderr)
        self.assertIn('load test: the comparison ended with 1', done.stdout)


if __name__ == '__main__':
    unittest.main()
