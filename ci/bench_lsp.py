#!/usr/bin/env python3
"""Supplemental real stdio latency probe, distinct from the formal TEST4 fixture.

Measures host and transport cost on 500 scalar modules / 100,000 lines. The
prescribed rich language mix, eight-thread in-memory calls and fixed hardware
comparison remain separate requirements of testing section 12.6.
"""
import argparse
import hashlib
import os
import platform
import json
from pathlib import Path
import queue
import statistics
import subprocess
import tempfile
import threading
import time


def project(root):
    source = root / 'src'
    source.mkdir()
    total = 0
    for module in range(500):
        lines = [f'import {{ f0 as base }} from "./m{module - 1:03}"'] if module else []
        for function in range(100 if module == 0 else 10):
            lines.extend([f'export fn f{function}(value: int): int {{',
                          '  let result = ' + ('base(value)' if module else 'value')])
            lines.extend(f'  result += {1 + (module * 17 + function * 7 + step) % 97}' for step in range(13))
            lines.extend(['  return result', '}'])
        target = 2000 if module == 0 else 196 + (module <= 196)
        assert len(lines) <= target
        lines.extend(['// pad'] * (target - len(lines)))
        total += len(lines)
        (source / f'm{module:03}.cn').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    assert total == 100000
    return source / 'm000.cn'


class Client:
    def __init__(self, binary, arguments=('lsp',), cwd=None):
        self.process = subprocess.Popen([str(binary), *arguments], cwd=cwd, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.messages = queue.Queue()
        threading.Thread(target=self.reader, daemon=True).start()

    def reader(self):
        try:
            while True:
                headers = {}
                while True:
                    line = self.process.stdout.readline()
                    if not line:
                        raise EOFError('Language server closed stdout')
                    if line in (b'\r\n', b'\n'):
                        break
                    key, value = line.decode().split(':', 1)
                    headers[key.lower()] = value.strip()
                body = self.process.stdout.read(int(headers['content-length']))
                self.messages.put((time.perf_counter(), json.loads(body)))
        except Exception as error:
            self.messages.put((time.perf_counter(), error))

    def send(self, message):
        body = json.dumps(dict(jsonrpc='2.0', **message)).encode()
        self.process.stdin.write(f'Content-Length: {len(body)}\r\n\r\n'.encode() + body)
        self.process.stdin.flush()

    def wait(self, predicate):
        while True:
            at, message = self.messages.get(timeout=120)
            if isinstance(message, Exception):
                raise message
            if predicate(message):
                return at, message

    def close(self):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()


def benchmark(binary, rounds):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-latency-') as directory:
        root = Path(directory)
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        edited = project(root)
        checked = subprocess.run([str(binary), 'check', '--message-format', 'json'], cwd=root,
                                 capture_output=True, text=True, timeout=120)
        assert checked.returncode == 0, checked.stdout[-8000:] + checked.stderr[-2000:]
        client = Client(binary)
        try:
            client.send({'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}})
            client.wait(lambda message: message.get('id') == 1)
            client.send({'method': 'initialized', 'params': {}})
            uri = edited.as_uri()
            original = edited.read_text(encoding='utf-8')
            client.send({'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': uri, 'languageId': 'canoa', 'version': 1, 'text': original}}})
            _, initial = client.wait(lambda message: message.get('method') == 'textDocument/publishDiagnostics'
                                     and message['params'].get('version') == 1)
            assert initial['params']['diagnostics'] == [], initial
            samples = []
            for version in range(2, rounds + 2):
                text = original.replace('  result += 1\n', f'  result += {version % 2 + 2}\n', 1)
                started = time.perf_counter()
                client.send({'method': 'textDocument/didChange', 'params': {
                    'textDocument': {'uri': uri, 'version': version}, 'contentChanges': [{'text': text}]}})
                finished, message = client.wait(lambda message: message.get('method') == 'textDocument/publishDiagnostics'
                                                and message['params'].get('version') == version)
                assert message['params']['diagnostics'] == [], message
                samples.append((finished - started) * 1000)
            client.send({'id': 2, 'method': 'shutdown'})
            client.wait(lambda message: message.get('id') == 2)
            client.send({'method': 'exit'})
            assert client.process.wait(timeout=5) == 0
            return {'fixture': 'supplemental scalar stdio; not formal TEST4',
                    'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
                    'host': platform.platform(), 'logical_cpus': os.cpu_count(), 'modules': 500,
                    'lines': 100000, 'edited_module_lines': 2000, 'rounds': rounds,
                    'budget_ms': 50, 'median_ms': round(statistics.median(samples), 3),
                    'max_ms': round(max(samples), 3), 'samples_ms': [round(value, 3) for value in samples],
                    'within_budget': max(samples) <= 50}
        finally:
            client.close()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--rounds', type=int, default=10)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error('--rounds must be positive')
    result = benchmark(args.binary.resolve(), args.rounds)
    text = json.dumps(result, indent=2) + '\n'
    if args.output:
        args.output.write_text(text, encoding='utf-8')
    print(text, end='')
    raise SystemExit(0 if result['within_budget'] else 1)
