#!/usr/bin/env python3
"""Build local editor packages without publishing or changing the compiler."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess

from generate import ROOT, generate


def run(*args, cwd=ROOT, env=None):
    subprocess.run([str(arg) for arg in args], cwd=cwd, env=env, check=True)


def build(tree_sitter, vsce, wasi_sdk):
    generate()
    grammar = ROOT / 'grammars/tree-sitter-canoa'
    dist = ROOT / 'dist/editors'
    dist.mkdir(parents=True, exist_ok=True)
    run(tree_sitter, 'generate', '--abi', '14', cwd=grammar)
    wasm = dist / 'canoa.wasm'
    env = dict(os.environ, TREE_SITTER_WASI_SDK_PATH=str(wasi_sdk),
               XDG_CACHE_HOME=str(ROOT / 'dist/cache'))
    run(tree_sitter, 'build', '--wasm', '--output', wasm, cwd=grammar, env=env)
    # Keep a local, pinned source repository so Zed can also rebuild the grammar.
    snapshot = dist / 'grammar-repo'
    snapshot.mkdir(exist_ok=True)
    for name in ('grammar.js', 'keywords.json', 'package.json'):
        shutil.copy2(grammar / name, snapshot / name)
    shutil.copytree(grammar / 'src', snapshot / 'src', dirs_exist_ok=True)
    run('git', 'init', '-q', snapshot)
    run('git', 'add', '.', cwd=snapshot)
    staged = subprocess.run(['git', 'diff', '--cached', '--quiet'], cwd=snapshot)
    if staged.returncode == 1:
        run('git', '-c', 'user.name=Canoa grammar', '-c', 'user.email=grammar@localhost',
            '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'Update local Canoa grammar', cwd=snapshot)
    elif staged.returncode != 0:
        raise SystemExit(staged.returncode)
    rev = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=snapshot, text=True).strip()
    zed = dist / 'zed'
    shutil.copytree(ROOT / 'editors/zed', zed, dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns('target'))
    manifest = (zed / 'extension.toml').read_text()
    manifest += '\n[grammars.canoa]\nrepository = ' + json.dumps(snapshot.as_uri()) + '\nrev = ' + json.dumps(rev) + '\n'
    (zed / 'extension.toml').write_text(manifest)
    (zed / 'grammars').mkdir(exist_ok=True)
    shutil.copy2(wasm, zed / 'grammars/canoa.wasm')
    run('cargo', 'build', '--locked', '--release', '--target', 'wasm32-wasip2',
        cwd=ROOT / 'editors/zed')
    shutil.copy2(ROOT / 'editors/zed/target/wasm32-wasip2/release/canoa_zed.wasm',
                 zed / 'extension.wasm')
    run('npm', 'ci', '--ignore-scripts', '--no-audit', '--no-fund', cwd=ROOT / 'editors/vscode')
    version = json.loads((ROOT / 'editors/vscode/package.json').read_text())['version']
    run(vsce, 'package', '--allow-missing-repository', '--out', dist / f'canoa-{version}.vsix', cwd=ROOT / 'editors/vscode')
    print(f'Packages: {dist}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tree-sitter', default=shutil.which('tree-sitter'))
    parser.add_argument('--vsce', default=shutil.which('vsce'))
    parser.add_argument('--wasi-sdk', default=os.environ.get('WASI_SDK_PATH'))
    args = parser.parse_args()
    if not all((args.tree_sitter, args.vsce, args.wasi_sdk)):
        parser.error('provide --tree-sitter, --vsce and --wasi-sdk (or put tools on PATH and set WASI_SDK_PATH)')
    build(args.tree_sitter, args.vsce, args.wasi_sdk)
