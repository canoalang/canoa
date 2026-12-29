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
import re
import sys
import tempfile
import time


def scenario(editor, binary, extension, npm, session=False):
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
    elif session:
        # A live session: the compiler runs behind a script that records its LSP traffic.
        wrapper = root / 'canoa-lsp'
        wrapper.write_text(f'#!/bin/sh\ntee -a "{root}/in.log" | "{binary}" "$@" | tee -a "{root}/out.log"\n', encoding='utf-8')
        wrapper.chmod(0o755)
        settings['lsp'] = {'canoa': {'binary': {'path': str(wrapper), 'arguments': ['lsp']}}}
    else:
        settings['lsp'] = {'canoa': {'binary': {'path': str(binary), 'arguments': ['lsp']}}}
    (data / 'config/settings.json').write_text(json.dumps(settings), encoding='utf-8')
    (project / 'src/main.cn').write_text('export fn main() { print(missing) }\n' if session else 'export fn main() { print(42) }\n', encoding='utf-8')
    (project / 'src/api.canoa').write_text('export fn twice(value: int): int { return value * 2 }\n', encoding='utf-8')
    command = [editor, '--user-data-dir', str(data), str(project), str(project / 'src/main.cn'), str(project / 'src/api.canoa')]
    if shutil.which('xvfb-run'):
        command = ['xvfb-run', '-a', *command]
    # Zed on macOS ignores the data folder for its log: all sessions append to one file.
    log = Path.home() / 'Library/Logs/Zed/Zed.log' if sys.platform == 'darwin' else data / 'logs/Zed.log'
    before = log.stat().st_size if log.exists() else 0

    def new_log():
        content = log.read_bytes() if log.exists() else b''
        # A shorter file is a new one: Zed rotated the log.
        return content[before if len(content) >= before else 0:].decode('utf-8', errors='replace')

    process = subprocess.Popen(command, env=dict(os.environ, RUST_LOG='info', CANOA_BINARY=''),
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                               start_new_session=True)
    passed = False
    try:
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            time.sleep(.1)
            text = new_log()
            if 'Failed to start language server "canoa"' in text or 'Failed to load extension: canoa' in text:
                raise RuntimeError(f'Zed rejected the adapter; inspect {log}')
            # Zed only logs a bad query: it drops the language, or ignores the capture that it does not know.
            if 'failed to load language Canoa' in text or re.search(r'in Canoa \w+ TreeSitter query', text):
                raise RuntimeError(f'Zed rejected a query of the language; inspect {log}')
            if session:
                sent = (root / 'in.log').read_text(encoding='utf-8') if (root / 'in.log').exists() else ''
                answers = (root / 'out.log').read_text(encoding='utf-8') if (root / 'out.log').exists() else ''
                opened = re.findall(r'"method":"textDocument/didOpen","params":\{"textDocument":\{"uri":"[^"]*\.(cn|canoa)","languageId":"canoa"', sent)
                # The server answers the pull of diagnostics (editors-and-lsp 2.6) with CN2003 for `missing` in main.cn.
                if {'cn', 'canoa'} <= set(opened) and '"result":{"items":[{"code":"CN2003"' in answers:
                    passed = True
                    break
            elif 'starting language server process.' in text:
                time.sleep(.5)
                text = new_log()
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
    scenario(args.zed, args.binary.resolve(), extension, False, session=True)
    print('Zed native host: WASI component, configured compiler, pnpm discovery, .cn and .canoa sessions with diagnostics passed')
