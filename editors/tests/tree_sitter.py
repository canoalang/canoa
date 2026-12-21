#!/usr/bin/env python3
"""Check interpolation, opaque raw fences, recovery and all shipped Zed queries."""
import argparse
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('tree_sitter')
args = parser.parse_args()
grammar = ROOT / 'grammars/tree-sitter-canoa'
fixture = ROOT / 'editors/tests/highlighting.cn'
env = dict(os.environ, XDG_CACHE_HOME=str(ROOT / 'dist/cache'))

def run(*arguments):
    return subprocess.run([args.tree_sitter, *map(str, arguments)], cwd=grammar, env=env,
                          check=True, text=True, capture_output=True).stdout

tree = run('parse', fixture)
assert tree.count('(interpolation ') == 3, tree
assert '(raw_text [9, 0] - [12, 3])' in tree, tree
assert '(raw_text [13, 0] - [13, 31])' in tree, tree
assert '(identifier [14, 3] - [14, 11])' in tree, tree
# A target attribute is one token whose text is opaque; only its parentheses nest.
assert tree.count('(target_attribute ') == 3, tree
assert '(attribute_text [15, 6] - [15, 15])' in tree, tree
assert '(attribute_parens [15, 31] - [15, 41]' in tree, tree
assert '(attribute_text [16, 4] - [16, 35])' in tree, tree
assert '(identifier [17, 3] - [17, 7])' in tree, tree
assert 'ERROR' not in tree and 'MISSING' not in tree, tree
for query in (ROOT / 'editors/zed/languages/canoa').glob('*.scm'):
    run('query', '--quiet', query, fixture)
files = sorted((ROOT / 'tests/conformance/run').rglob('*.cn'))
if files:
    run('parse', '--quiet', *files)
print(f'Tree-sitter: nested interpolation, raw fences, target attributes, recovery, Zed queries and {len(files)} run sources passed')
