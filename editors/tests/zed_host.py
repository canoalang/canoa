#!/usr/bin/env python3
"""Smoke-test the built adapter in an isolated Linux/macOS Zed instance.

Checks configured and pnpm compiler discovery. Typed completion itself is
checked by the shared protocol regression and VS Code extension-host suites.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import tempfile
import time


def scenario(editor, binary, extension, npm):
    root = Path(tempfile.mkdtemp(prefix='canoa zed café-'))
    data, project = root / 'data', root / 'project'
    (project / 'src').mkdir(parents=True)
    (project / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
    (data / 'config').mkdir(parents=True)
    (data / 'extensions/installed').mkdir(parents=True)
    (data / 'extensions/installed/canoa').symlink_to(extension, target_is_directory=True)
    settings = {'session': {'trust_all_worktrees': True}, 'auto_update': False}
    if npm:
        real = project / 'node_modules/.pnpm/canoa/node_modules/canoa'
        real.mkdir(parents=True)
        (real / 'package.json').write_text('{}', encoding='utf-8')
        (project / 'node_modules/canoa').symlink_to(real, target_is_directory=True)
        platform = 'darwin' if os.uname().sysname == 'Darwin' else 'linux'
        arch = 'arm64' if os.uname().machine in ('arm64', 'aarch64') else 'x64'
        native = real.parent / f'@canoa/cli-{platform}-{arch}/canoa'
        native.parent.mkdir(parents=True)
        native.symlink_to(binary)
    else:
        settings['lsp'] = {'canoa': {'binary': {'path': str(binary), 'arguments': ['lsp']}}}
    (data / 'config/settings.json').write_text(json.dumps(settings), encoding='utf-8')
    (project / 'src/main.cn').write_text('export fn main() { print(42) }\n', encoding='utf-8')
    command = [editor, '--user-data-dir', str(data), str(project), str(project / 'src/main.cn')]
    if shutil.which('xvfb-run'):
        command = ['xvfb-run', '-a', *command]
    process = subprocess.Popen(command, env=dict(os.environ, RUST_LOG='info', CANOA_BINARY=''),
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                               start_new_session=True)
    passed = False
    try:
        log = data / 'logs/Zed.log'
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            time.sleep(.1)
            text = log.read_text(encoding='utf-8', errors='replace') if log.exists() else ''
            if 'Failed to start language server "canoa"' in text or 'Failed to load extension: canoa' in text:
                raise RuntimeError(f'Zed rejected the adapter; inspect {log}')
            if 'starting language server process.' in text:
                time.sleep(.5)
                text = log.read_text(encoding='utf-8', errors='replace')
                if 'Failed to start language server "canoa"' in text:
                    raise RuntimeError(f'Zed could not launch the compiler; inspect {log}')
                if npm:
                    assert '.pnpm/canoa/node_modules/@canoa/cli-' in text
                passed = True
                break
        if not passed:
            raise RuntimeError(f'Zed startup timed out; inspect {log}')
    finally:
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        process.wait(timeout=5)
        if passed:
            shutil.rmtree(root)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--zed', required=True, help='native editor executable, not its CLI launcher')
    args = parser.parse_args()
    if os.name != 'posix':
        parser.error('this host smoke currently requires Linux or macOS')
    extension = Path(__file__).resolve().parents[2] / 'dist/editors/zed'
    assert (extension / 'extension.wasm').read_bytes()[:8] == b'\0asm\r\0\1\0', 'Build the WASI component first'
    for npm in (False, True):
        scenario(args.zed, args.binary.resolve(), extension, npm)
    print('Zed native host: WASI component, configured compiler and pnpm discovery passed')
