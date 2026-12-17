"""Exercise verified Gradle installation and cache repair with loopback ZIP fixtures."""
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import io
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import unittest
import zipfile

CI = Path(__file__).resolve().parent
VERSION = '9.8.1'


def distribution(reported=VERSION):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, 'w') as archive:
        program = zipfile.ZipInfo(f'gradle-{VERSION}/bin/gradle')
        program.create_system = 3
        program.external_attr = 0o100755 << 16
        archive.writestr(program, f'#!/bin/sh\n[ "$1" = "--version" ] || exit 42\nprintf "Gradle {reported}\\n"\n')
        archive.writestr(f'gradle-{VERSION}/lib/verified.txt', 'verified contents\n')
    return stream.getvalue()


class InstallGradleTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        (self.root / 'ci').mkdir()
        shutil.copyfile(CI / 'fetch-verified.sh', self.root / 'ci/fetch-verified.sh')
        self.payload = distribution()
        self.requests = []

        class Handler(BaseHTTPRequestHandler):
            def do_GET(handler):
                self.requests.append(handler.path)
                handler.send_response(200)
                handler.send_header('Content-Length', str(len(self.payload)))
                handler.end_headers()
                handler.wfile.write(self.payload)

            def log_message(self, *_):
                pass

        server = HTTPServer(('127.0.0.1', 0), Handler)
        self.addCleanup(server.server_close)
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        self.addCleanup(worker.join, 2)
        self.addCleanup(server.shutdown)
        self.url = f'http://127.0.0.1:{server.server_port}'
        self.prepare_script()

    def prepare_script(self):
        script = (CI / 'install-gradle.sh').read_text(encoding='utf-8')
        digest = hashlib.sha256(self.payload).hexdigest()
        # Substitute only trusted fixture constants in the temporary test copy.
        script, count = re.subn(r'(?m)^  [a-f0-9]{64} \\$', lambda _: f'  {digest} \\', script)
        self.assertEqual(count, 1)
        script = script.replace('https://services.gradle.org/distributions/gradle-$version-bin.zip', self.url + '/primary.zip')
        script = script.replace('https://downloads.gradle.org/distributions/gradle-$version-bin.zip', self.url + '/mirror.zip')
        (self.root / 'ci/install-gradle.sh').write_text(script, encoding='utf-8')

    def install(self):
        return subprocess.run(['bash', 'ci/install-gradle.sh'], cwd=self.root,
                              capture_output=True, text=True, timeout=15)

    @property
    def folder(self):
        return self.root / f'target/ci/gradle/gradle-{VERSION}'

    @property
    def archive(self):
        return self.root / f'target/ci/gradle/gradle-{VERSION}-bin.zip'

    def test_cold_install_and_verified_warm_cache_rebuild_the_extracted_tree(self):
        first = self.install()
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        self.assertIn(f'Gradle {VERSION}', first.stdout)
        self.assertEqual(self.archive.read_bytes(), self.payload)
        self.assertEqual(self.requests, ['/primary.zip'])
        (self.folder / 'bin/gradle').write_text('#!/bin/sh\nexit 99\n')
        (self.folder / 'lib/untrusted-extra.jar').write_bytes(b'stale cache data')
        warm = self.install()
        self.assertEqual(warm.returncode, 0, warm.stdout + warm.stderr)
        self.assertIn('Using verified cached', warm.stdout)
        self.assertFalse((self.folder / 'lib/untrusted-extra.jar').exists())
        self.assertEqual(self.requests, ['/primary.zip'])
        self.archive.write_bytes(b'corrupt archive')
        repaired = self.install()
        self.assertEqual(repaired.returncode, 0, repaired.stdout + repaired.stderr)
        self.assertEqual(self.archive.read_bytes(), self.payload)
        self.assertEqual(self.requests, ['/primary.zip', '/primary.zip'])

    def test_wrong_download_digest_is_never_extracted(self):
        self.payload = b'unverified distribution'
        failed = self.install()
        self.assertNotEqual(failed.returncode, 0)
        self.assertIn('SHA-256 mismatch', failed.stderr)
        self.assertFalse(self.archive.exists())
        self.assertFalse(self.folder.exists())
        self.assertEqual(self.requests, ['/primary.zip', '/mirror.zip'])

    def test_version_probe_must_succeed_with_the_pinned_version(self):
        self.payload = distribution(reported='9.8.0')
        self.prepare_script()
        failed = self.install()
        self.assertNotEqual(failed.returncode, 0)

    def test_real_host_proof_rejects_a_missing_gradle_executable(self):
        failed = subprocess.run([sys.executable, str(CI / 'test_gradle_host.py'),
                                 sys.executable, '--gradle', str(self.root / 'missing-gradle')],
                                cwd=self.root, text=True, capture_output=True, timeout=10)
        self.assertNotEqual(failed.returncode, 0)
        self.assertIn('missing-gradle', failed.stderr)


if __name__ == '__main__':
    unittest.main()
