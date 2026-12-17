"""Verify the pinned compiler ZIP before extraction, including restored caches."""
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import io
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import threading
import unittest
import zipfile

CI = Path(__file__).resolve().parent


def compiler(version='2.4.10'):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, 'w') as archive:
        program = zipfile.ZipInfo('kotlinc/bin/kotlinc')
        program.create_system = 3
        program.external_attr = 0o100755 << 16
        archive.writestr(program, f'#!/bin/sh\nprintf "kotlinc-jvm {version}\\n"\n')
        archive.writestr('kotlinc/lib/kotlin-compiler.jar', 'verified compiler')
    return stream.getvalue()


class InstallKotlinTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        (self.root / 'ci').mkdir()
        shutil.copyfile(CI / 'fetch-verified.sh', self.root / 'ci/fetch-verified.sh')
        self.payload = compiler()
        self.requests = []

        class Handler(BaseHTTPRequestHandler):
            def do_GET(handler):
                self.requests.append(handler.path)
                payload = self.payload if handler.path == '/compiler.zip' else b'verified coroutines'
                handler.send_response(200)
                handler.send_header('Content-Length', str(len(payload)))
                handler.end_headers()
                handler.wfile.write(payload)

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
        script = (CI / 'install-kotlin.sh').read_text()
        script = re.sub(r'473dd[a-f0-9]+', hashlib.sha256(self.payload).hexdigest(), script)
        script = re.sub(r'5ca175[a-f0-9]+', hashlib.sha256(b'verified coroutines').hexdigest(), script)
        script = script.replace('https://github.com/JetBrains/kotlin/releases/download/v2.4.10/kotlin-compiler-2.4.10.zip', self.url + '/compiler.zip')
        script = re.sub(r'https://[^\s]+/kotlinx-coroutines-core-jvm-1.10.2.jar', self.url + '/coroutines.jar', script)
        (self.root / 'ci/install-kotlin.sh').write_text(script)

    def install(self):
        return subprocess.run(['bash', 'ci/install-kotlin.sh'], cwd=self.root,
                              capture_output=True, text=True, timeout=15)

    @property
    def folder(self):
        return self.root / 'target/ci/kotlin/kotlinc'

    def test_verified_archive_repairs_extracted_tools_and_corrupt_cache(self):
        first = self.install()
        self.assertEqual(first.returncode, 0, first.stderr)
        (self.folder / 'bin/kotlinc').write_text('exit 99\n')
        (self.folder / 'lib/untrusted.jar').touch()
        warm = self.install()
        self.assertEqual(warm.returncode, 0, warm.stderr)
        self.assertIn('Using verified cached compiler.zip', warm.stdout)
        self.assertFalse((self.folder / 'lib/untrusted.jar').exists())
        archive = self.folder.parent / 'compiler.zip'
        archive.write_bytes(b'corrupt cache')
        repaired = self.install()
        self.assertEqual(repaired.returncode, 0, repaired.stderr)
        self.assertEqual(archive.read_bytes(), self.payload)
        self.assertEqual(self.requests.count('/compiler.zip'), 2)

    def test_bad_digest_is_never_extracted(self):
        self.payload = b'unverified archive'
        result = self.install()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('SHA-256 mismatch', result.stderr)
        self.assertFalse(self.folder.exists())

    def test_wrong_compiler_version_fails_the_probe(self):
        self.payload = compiler('2.4.9')
        self.prepare_script()
        self.assertNotEqual(self.install().returncode, 0)


if __name__ == '__main__':
    unittest.main()
