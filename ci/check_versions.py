#!/usr/bin/env python3
"""One version for everything that a tag releases (npm-and-vite.md, section 4.1, and TOOL8).

Usage: check_versions.py [--tag v<version>]. Prints the version of the workspace.
"""
import argparse
import json
from pathlib import Path
import sys
import tomllib


def versions(root):
    """The version in each file that carries one. The packages of npm/ get theirs from prepare.py."""
    toml = lambda path: tomllib.loads((root / path).read_text())
    vscode_lock = json.loads((root / 'editors/vscode/package-lock.json').read_text())
    return {
        'editors/vscode/package.json': json.loads((root / 'editors/vscode/package.json').read_text())['version'],
        'editors/vscode/package-lock.json': vscode_lock['version'],
        'editors/vscode/package-lock.json, packages': vscode_lock['packages']['']['version'],
        'editors/zed/extension.toml': toml('editors/zed/extension.toml')['version'],
        'editors/zed/Cargo.toml': toml('editors/zed/Cargo.toml')['package']['version'],
        'editors/zed/Cargo.lock': next(package['version'] for package in toml('editors/zed/Cargo.lock')['package']
                                       if package['name'] == toml('editors/zed/Cargo.toml')['package']['name']),
        'grammars/tree-sitter-canoa/package.json':
            json.loads((root / 'grammars/tree-sitter-canoa/package.json').read_text())['version'],
    }


def problems(root, tag=None):
    version = tomllib.loads((root / 'Cargo.toml').read_text())['workspace']['package']['version']
    found = [f'{path} has {other}, and Cargo.toml has {version}'
             for path, other in versions(root).items() if other != version]
    if tag is not None and tag != f'v{version}':
        found.append(f'the tag is {tag}, and the version of Cargo.toml needs v{version}')
    return version, found


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--tag')
    version, found = problems(Path(__file__).resolve().parents[1], parser.parse_args().tag)
    if found:
        sys.exit('\n'.join(found))
    print(version)
