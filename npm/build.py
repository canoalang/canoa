#!/usr/bin/env python3
"""Regenerate or verify package JavaScript and declarations without install scripts."""
import argparse
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true')
    parser.add_argument('--node', default='node')
    parser.add_argument('--compiler', type=Path, default=ROOT / 'canoa/node_modules/typescript/bin/tsc')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='canoa-package-') as folder:
        subprocess.run([args.node, str(args.compiler.resolve()), '-p', str(ROOT / 'canoa/tsconfig.json'),
                        '--outDir', folder], check=True)
        for source in sorted(Path(folder).iterdir()):
            destination = ROOT / 'canoa/lib' / source.name
            text = source.read_text()
            if args.write:
                destination.parent.mkdir(exist_ok=True)
                destination.write_text(text)
            elif not destination.exists() or destination.read_text() != text:
                raise SystemExit(f'{destination} is stale; run python3 npm/build.py --write')
    print('Package JavaScript and declarations match their source')


if __name__ == '__main__':
    main()
