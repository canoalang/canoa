#!/usr/bin/env python3
"""Compile error-page examples explicitly marked as complete runnable programs."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
MARKER = '<!-- runnable-examples -->'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    pages = [p for p in sorted((ROOT / 'website/errors').glob('CN*.md')) if MARKER in p.read_text()]
    if not pages:
        parser.error('no runnable diagnostic pages found')
    count = 0
    with tempfile.TemporaryDirectory(prefix='canoa error examples ') as tmp:
        project = Path(tmp)
        (project / 'src').mkdir()
        (project / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"Example"},"kotlin":{"package":"examples","platform":"jvm"}}}')
        for page in pages:
            text = page.read_text()
            failing = int('Severity: **warning**' not in text)
            programs = re.findall(r'```canoa\n(.*?)\n```', text, re.DOTALL)
            assert len(programs) == 2, f'{page}: expected failing and corrected programs'
            for index, program in enumerate(programs):
                (project / 'src/main.cn').write_text(program + '\n')
                result = subprocess.run([str(binary), 'check', '--message-format', 'json'], cwd=project,
                                        capture_output=True, text=True, timeout=30)
                messages = [json.loads(line) for line in result.stdout.splitlines()]
                codes = [message.get('code') for message in messages if message.get('type') == 'diagnostic']
                if index == 0:
                    assert result.returncode == failing and page.stem in codes, (page, result.stdout, result.stderr)
                else:
                    assert result.returncode == 0 and page.stem not in codes, (page, result.stdout, result.stderr)
                count += 1
    print(f'PASS: {count} runnable examples in {len(pages)} diagnostic pages')


if __name__ == '__main__':
    main()
