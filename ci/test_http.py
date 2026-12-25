#!/usr/bin/env python3
"""Verify `http.fetch` on Node and `http.serve` on Rust against a peer on the loopback address."""
import argparse
import concurrent.futures
import http.client
import http.server
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import threading
import time

PROGRAMS = Path(__file__).resolve().parents[1] / 'tests/http'
PLAIN = 'text/plain; charset=utf-8'


def run(command, cwd, **environment):
    result = subprocess.run([str(part) for part in command], cwd=cwd, env={**os.environ, **environment},
                            capture_output=True, text=True, encoding='utf-8', timeout=600)
    assert result.returncode == 0, (command, result.stdout, result.stderr)
    return result.stdout


class Peer(http.server.BaseHTTPRequestHandler):
    """The server that the client of `fetch.cn` calls."""

    def log_message(self, *_):
        pass

    def answer(self, status, body, headers=()):
        self.send_response_only(status)
        for name, value in headers:
            self.send_header(name, value)
        self.send_header('content-length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        self.do_GET()

    def do_GET(self):
        if self.path == '/slow':
            time.sleep(1)
        if self.path == '/drop':
            self.connection.shutdown(socket.SHUT_RDWR)
            self.close_connection = True
        elif self.path == '/missing':
            self.answer(404, b'none')
        elif self.path == '/cookies':
            self.answer(200, b'', [('Set-Cookie', 'a=1'), ('X-Two', '1'), ('Set-Cookie', 'b=2'), ('x-two', '2')])
        else:
            body = self.rfile.read(int(self.headers.get('content-length', 0))).decode()
            name = self.headers.get('x-name')
            self.answer(200, f'{self.command} {self.path} {name} {body}'.encode(), [('B', '1'), ('A', '2')])


class Server(http.server.ThreadingHTTPServer):
    def handle_error(self, *_):
        pass  # The client of `/slow` leaves before its answer.


FETCHED = '''200 Headers { "a": "2", "b": "1", "content-length": "22" } GET /echo?a=%20b None 
200 Headers { "a": "2", "b": "1", "content-length": "19" } POST /echo ada olá
404 Headers { "content-length": "4" } none
200 Headers { "content-length": "0", "set-cookie": "a=1, b=2", "x-two": "1, 2" } 
Timeout timeout
Timeout timeout
InvalidUrl invalid URL
InvalidUrl invalid URL
InvalidUrl invalid URL
Network 
Network 
Network 
'''


def check_fetch(binary, node, root):
    (root / 'src').mkdir(parents=True)
    (root / 'canoa.json').write_text(json.dumps({'targets': {'ts': {'platform': 'node'}}}))
    shutil.copyfile(PROGRAMS / 'fetch.cn', root / 'src/main.cn')
    run([binary, 'build', '--target', 'ts', '--out-dir', root / 'ts'], root)
    (root / 'ts/run.mjs').write_text('import { cn_main } from "./src/main.cn.ts";\ncn_main();\n')
    server = Server(('127.0.0.1', 0), Peer)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        found = run([node, root / 'ts/run.mjs', f'http://127.0.0.1:{server.server_port}'], root)
    finally:
        server.shutdown()
    assert found == FETCHED, found
    print('http/fetch: methods, headers, bodies, limits and errors passed', flush=True)


def call(port, method, path, body=None, headers=None):
    connection = http.client.HTTPConnection('127.0.0.1', port, timeout=20)
    connection.request(method, path, body, headers or {})
    response = connection.getresponse()
    return response.status, dict(response.getheaders()), response.read().decode()


def raw(port, *parts):
    connection = socket.create_connection(('127.0.0.1', port), timeout=45)
    for part in parts:
        connection.sendall(part)
    return connection


def rest(connection):
    with connection:
        data = b''
        while part := connection.recv(65536):
            data += part
        return data


def check_limits(port, process):
    """The program gives `maxBodyBytes: 1000`; the server waits 30 seconds for a client."""
    assert call(port, 'POST', '/length', b'a' * 1000)[::2] == (200, '1000')
    status, headers, body = call(port, 'POST', '/length', b'a' * 1001)
    assert (status, headers['content-type'], body) == (413, PLAIN, 'body too large'), (status, body)
    head = b'POST /length HTTP/1.1\r\nhost: a\r\n'
    chunks = (b'1f4\r\n' + b'a' * 500 + b'\r\n') * 2 + b'1\r\na\r\n'
    # The length that a client names is no reason to wait for the body or to hold memory.
    for start in [head + b'content-length: 9000000000000\r\n\r\n', head + b'transfer-encoding: chunked\r\n\r\n' + chunks]:
        answer = rest(raw(port, start))
        assert answer.startswith(b'HTTP/1.1 413 ') and answer.endswith(b'body too large'), answer
    # A client that sends its whole body before it reads gets the answer, not a reset of the connection.
    assert call(port, 'POST', '/length', b'a' * 8000000)[::2] == (413, 'body too large')
    connection = raw(port, head + b'content-length: 9\r\n\r\nabc')
    connection.shutdown(socket.SHUT_WR)
    for connection in [connection, raw(port, head + b'transfer-encoding: chunked\r\n\r\nzz\r\n')]:
        answer = rest(connection)
        assert answer.startswith(b'HTTP/1.1 400 ') and answer.endswith(b'invalid body'), answer
    started = time.monotonic()
    silent, part, idle, body, reader = (raw(port, *parts) for parts in [
        [], [b'GET / HTTP/1.1\r\nhost'], [b'GET /count HTTP/1.1\r\nhost: a\r\n\r\n'],
        [head + b'content-length: 9\r\n\r\nabc'], [b'GET /large HTTP/1.1\r\nhost: a\r\n\r\n']])
    ends = [rest(connection) for connection in [silent, part, idle, body]]
    assert ends[0] == b'' and ends[2].startswith(b'HTTP/1.1 200 '), ends
    assert ends[3].startswith(b'HTTP/1.1 408 ') and ends[3].endswith(b'timeout'), ends
    assert 25 < time.monotonic() - started < 40, time.monotonic() - started
    if Path('/proc').is_dir():
        time.sleep(3)
        sockets = [os.readlink(path) for path in Path(f'/proc/{process}/fd').iterdir()]
        # The listener alone: the connection of the client that does not read is closed too.
        assert sum(name.startswith('socket:') for name in sockets) == 1, sockets
    reader.close()


def check_serve(binary, root):
    run([binary, 'new', root, '--template', 'api'], root.parent)
    shutil.copyfile(PROGRAMS / 'serve.cn', root / 'src/main.cn')
    run(['cargo', 'build', '--quiet'], root, CANOA_BINARY=str(binary),
        CARGO_TARGET_DIR=str(root / 'target'))
    program = root / 'target/debug' / (root.name + ('.exe' if os.name == 'nt' else ''))
    for port, status, text, error in [
            (70000, 70, '', 'canoa: trap: conversion out of range\n'), (None, 1, 'Network\n', '')]:
        with socket.socket() as taken:
            taken.bind(('127.0.0.1', 0))
            taken.listen()
            port = port or taken.getsockname()[1]
            ended = subprocess.run([program, str(port)], capture_output=True, text=True, timeout=20)
        assert (ended.returncode, ended.stdout, ended.stderr) == (status, text, error), ended
    with socket.socket() as free:
        free.bind(('127.0.0.1', 0))
        port = free.getsockname()[1]
    server = subprocess.Popen([program, str(port), '1000'], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        for _ in range(200):
            with socket.socket() as probe:
                if probe.connect_ex(('127.0.0.1', port)) == 0:
                    break
            time.sleep(0.05)
        status, headers, body = call(port, 'PUT', '/a%20b?x=1?&y=%C3%A1', 'olá'.encode(), {'X-Name': 'ada'})
        assert status == 201 and headers['content-type'] == 'application/json', (status, headers)
        assert headers['x-second'] == '2' and headers['content-length'] == str(len(body.encode())), headers
        assert 'date' in headers, headers
        seen = json.loads(body)
        assert seen == {'method': 'PUT', 'path': '/a%20b', 'query': 'x=1?&y=%C3%A1', 'body': 'olá', 'headers': {
            'accept-encoding': 'identity', 'content-length': '4', 'host': f'127.0.0.1:{port}',
            'x-name': 'ada'}}, seen
        assert list(seen['headers']) == sorted(seen['headers']), seen
        for target, path, query in [(f'http://127.0.0.1:{port}', '/', ''), ('HTTP://h/p?q', '/p', 'q'), ('*', '*', '')]:
            seen = json.loads(call(port, 'OPTIONS', target)[2])
            assert (seen['path'], seen['query']) == (path, query), (target, seen)
        # A trap answers 500, and the server goes on.
        for path in ['/trap', '/status', '/early', '/name', '/value']:
            status, headers, body = call(port, 'GET', path)
            assert (status, headers['content-type'], body) == (500, PLAIN, 'internal error'), (path, status, body)
        assert call(port, 'GET', '/count')[::2] == (200, '10')
        # The requests share the isolate: one that waits does not hold the others.
        started = time.monotonic()
        with concurrent.futures.ThreadPoolExecutor(10) as pool:
            slow = list(pool.map(lambda _: call(port, 'GET', '/slow')[::2], range(10)))
        assert slow == [(200, 'slow')] * 10 and time.monotonic() - started < 2, slow
        # A client that leaves does not stop its handler or the server.
        with socket.create_connection(('127.0.0.1', port)) as gone:
            gone.sendall(b'GET /slow HTTP/1.1\r\nhost: a\r\n\r\n')
        # Its request counts too: 10 before, 10 slow ones, this one, and each look at the count. A loaded machine takes a while.
        for looks in range(1, 101):
            counted = call(port, 'GET', '/count')[::2]
            if counted == (200, str(21 + looks)):
                break
            assert counted == (200, str(20 + looks)), (looks, counted)
            time.sleep(0.1)
        else:
            raise AssertionError('the request of the client that left never ran')
        check_limits(port, server.pid)
        assert server.poll() is None, 'the server ended'
    finally:
        server.kill()
        text, errors = server.communicate(timeout=20)
    assert text == 'before the trap\n', text
    assert errors.splitlines() == ['canoa: trap: index out of range', 'canoa: trap: conversion out of range',
                                   'canoa: trap: conversion out of range', 'canoa: trap: invalid argument',
                                   'canoa: trap: invalid argument'], errors
    print('http/serve: requests, traps, shared state and errors of the port passed', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default='node')
    arguments = parser.parse_args()
    binary = arguments.binary.resolve()
    with tempfile.TemporaryDirectory(prefix='canoa-http-') as folder:
        check_fetch(binary, arguments.node, Path(folder) / 'client')
        check_serve(binary, Path(folder) / 'server')


if __name__ == '__main__':
    main()
