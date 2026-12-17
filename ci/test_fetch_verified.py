"""Exercise the downloader with real curl and shasum, against loopback only."""
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import subprocess
import tempfile
import threading
import unittest

SCRIPT = Path(__file__).with_name("fetch-verified.sh").resolve()
PAYLOAD = b"complete fixture"
DIGEST = hashlib.sha256(PAYLOAD).hexdigest()


class FetchVerifiedTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.dest = Path(temp.name) / "pinned fixture.jar"
        self.responses = []
        self.requests = []
        self.retry_after = "1"

        class Handler(BaseHTTPRequestHandler):
            def do_GET(handler):
                self.requests.append(handler.path)
                status, data, size = self.responses.pop(0)
                handler.send_response(status)
                handler.send_header("Content-Length", str(size))
                if status in (301, 302, 303, 307, 308):
                    handler.send_header("Location", "/verified.jar")
                if status == 429:
                    handler.send_header("Retry-After", self.retry_after)
                handler.end_headers()
                handler.wfile.write(data)

            def log_message(self, *_):
                pass

        server = HTTPServer(("127.0.0.1", 0), Handler)
        self.addCleanup(server.server_close)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        self.addCleanup(thread.join, 2)
        self.addCleanup(server.shutdown)
        self.url = f"http://127.0.0.1:{server.server_port}/pinned.jar"

    def fetch(self, *mirrors):
        return subprocess.run(["bash", str(SCRIPT), str(self.dest), DIGEST, self.url, *mirrors],
                              capture_output=True, text=True, timeout=10)

    def assert_no_file(self):
        self.assertEqual(list(self.dest.parent.iterdir()), [])

    def test_redirects_preserve_the_digest_requirement(self):
        for data, success in [(PAYLOAD, True), (b"wrong", False)]:
            with self.subTest(success=success):
                self.responses.extend([(307, b"", 0), (200, data, len(data))])
                result = self.fetch()
                self.assertEqual(result.returncode == 0, success, result.stderr)
                self.assertEqual(self.requests[-2:], ["/pinned.jar", "/verified.jar"])
                if success:
                    self.assertEqual(self.dest.read_bytes(), PAYLOAD)
                    self.dest.unlink()
                else:
                    self.assert_no_file()

    def test_throttled_cold_download_then_verified_warm_hit(self):
        self.responses.extend([(429, b"", 0), (200, PAYLOAD, len(PAYLOAD))])
        result = self.fetch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.dest.read_bytes(), PAYLOAD)
        self.assertEqual(len(self.requests), 2)
        result = self.fetch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Using verified cached", result.stdout)
        self.assertEqual(len(self.requests), 2)

    def test_throttle_stops_after_two_retries(self):
        self.responses.extend([(429, b"", 0)] * 3)
        self.assertNotEqual(self.fetch().returncode, 0)
        self.assertEqual(len(self.requests), 3)
        self.assert_no_file()

    def test_retry_after_beyond_budget_does_not_hang(self):
        self.retry_after = "120"
        self.responses.append((429, b"", 0))
        self.assertNotEqual(self.fetch().returncode, 0)
        self.assertEqual(len(self.requests), 1)
        self.assert_no_file()

    def test_exhausted_primary_uses_verified_mirror(self):
        self.responses.extend([(429, b"", 0)] * 3 + [(200, PAYLOAD, len(PAYLOAD))])
        result = self.fetch(self.url.replace("pinned.jar", "mirror.jar"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.dest.read_bytes(), PAYLOAD)
        self.assertEqual(self.requests, ["/pinned.jar"] * 3 + ["/mirror.jar"])

    def test_mirror_cannot_bypass_digest(self):
        self.responses.extend([(404, b"", 0), (200, b"wrong", 5)])
        result = self.fetch(self.url.replace("pinned.jar", "mirror.jar"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("SHA-256 mismatch", result.stderr)
        self.assert_no_file()

    def test_corrupt_cache_is_replaced(self):
        self.dest.write_bytes(b"bad cache")
        self.responses.append((200, PAYLOAD, len(PAYLOAD)))
        result = self.fetch()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.dest.read_bytes(), PAYLOAD)
        self.assertEqual(len(self.requests), 1)

    def test_wrong_digest_and_partial_transfer_are_not_installed(self):
        for data, size in [(b"wrong", 5), (PAYLOAD[:5], len(PAYLOAD))]:
            with self.subTest(data=data):
                self.dest.write_bytes(b"bad cache")
                self.responses.append((200, data, size))
                result = self.fetch()
                self.assertNotEqual(result.returncode, 0)
                self.assert_no_file()


if __name__ == "__main__":
    unittest.main()
