#!/usr/bin/env python3
"""Install the built local extensions for VS Code and Zed."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / 'dist/editors'
version = json.loads((ROOT / 'editors/vscode/package.json').read_text())['version']
vsix = DIST / f'canoa-{version}.vsix'
zed = DIST / 'zed'
if not vsix.is_file() or not (zed / 'grammars/canoa.wasm').is_file() or not (zed / 'extension.wasm').is_file():
    raise SystemExit('Build the extensions first: python3 editors/build.py --help')
code = shutil.which('code')
if code is None:
    raise SystemExit('VS Code CLI (code) is not on PATH')
zed_data = 'Library/Application Support/Zed' if sys.platform == 'darwin' else '.local/share/zed'
destination = Path.home() / zed_data / 'extensions/installed/canoa'
if destination.exists() or destination.is_symlink():
    if not destination.is_symlink() or destination.resolve() != zed.resolve():
        raise SystemExit(f'Another Canoa extension already exists at {destination}; refusing to replace it')
subprocess.run([code, '--install-extension', str(vsix), '--force'], check=True)
destination.parent.mkdir(parents=True, exist_ok=True)
if not destination.is_symlink():
    destination.symlink_to(zed, target_is_directory=True)
os.utime(destination, follow_symlinks=False)
print(f'Zed local extension installed: {destination} -> {zed}')
