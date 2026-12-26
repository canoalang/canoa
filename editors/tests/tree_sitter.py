#!/usr/bin/env python3
"""Check interpolation, opaque target text, declarations, code in progress and the captures of the Zed queries."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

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
assert '(raw_content [9, 5] - [12, 0])' in tree, tree
assert '(raw_content [13, 5] - [13, 30])' in tree, tree
assert '(identifier [14, 3] - [14, 11])' in tree, tree
# The text of a target attribute is opaque; only its parentheses nest.
assert tree.count('(attribute_text ') == 3, tree
assert '(attribute_content [15, 6] - [15, 15])' in tree, tree
assert '(attribute_content [15, 24] - [15, 41])' in tree, tree
assert '(attribute_content [16, 4] - [16, 35])' in tree, tree
assert '(identifier [17, 3] - [17, 7])' in tree, tree
assert 'ERROR' not in tree and 'MISSING' not in tree, tree

queries = ROOT / 'editors/zed/languages/canoa'
for query in queries.glob('*.scm'):
    run('query', '--quiet', query, fixture)


def captures(query, path):
    # The (capture, first line, last line, text) of each capture; the CLI prints the text only for one line.
    pattern = r'capture: (?:\d+ - )?([\w.]+), start: \((\d+), \d+\), end: \((\d+), \d+\)(?:, text: `(.*)`)?'
    return [(name, int(start), int(end), text)
            for name, start, end, text in re.findall(pattern, run('query', queries / f'{query}.scm', path))]


def outline(path):
    # An item, its context words and its name, as Zed shows them, with the lines of the item.
    items = []
    for name, start, end, text in captures('outline', path):
        if name == 'item':
            items.append([start, end, []])
        elif name != 'annotation':
            # A name that is an item itself comes before its item.
            if not items or text in names_as_items:
                continue
            items[-1][2].append(text)
    return [(' '.join(words), start, end) for start, end, words in items if words]


names_as_items = {text for name, _, _, text in captures('outline', fixture) if name == 'item'}
assert {'id', 'title', 'of', 'Circle', 'Words'} <= names_as_items and 'from' not in names_as_items, names_as_items
assert outline(fixture) == [
    ('export fn greet ( )', 1, 8), ('fn afterRaw ( )', 14, 14), ('fn area ( )', 17, 17),
    ('export type Todo', 19, 19), ('enum Shape', 20, 20), ('const limits', 21, 21),
    ('impl Todo', 23, 29), ('async fn delete ( )', 25, 28), ('let store', 32, 32),
    ('extern type View', 35, 35), ('extern fn deviceName ( )', 36, 36),
    ('test "a todo toggles"', 38, 40), ('export fn main ( )', 42, 42)], outline(fixture)

injected = [(text, name) for name, _, _, text in captures('injections', fixture)]
assert [text for text, name in injected if name == 'injection.language'] == [
    'ts', 'rust', 'rust', 'swift', 'ts', 'ts', 'kotlin'], injected
assert [text for text, name in injected if name == 'injection.content'][1:] == [
    'fn native() { /* raw */ }', '#[inline]', '@inline(__always)', '/** @deprecated Use `area2`. */', 'HTMLElement', 'a`b'], injected

runs = [(text, start) for name, start, _, text in captures('runnables', fixture) if name == 'run']
assert runs == [('test', 38), ('main', 42)], runs
tasks = json.loads((queries / 'tasks.json').read_text())
tags = set(re.findall(r'#set! tag ([\w-]+)', (queries / 'runnables.scm').read_text()))
assert tags == {tag for task in tasks for tag in task.get('tags', [])}, tags

around = {(name, start, end) for name, start, end, _ in captures('textobjects', fixture)}
assert {('function.around', 25, 28), ('class.around', 23, 29), ('comment.around', 24, 24), ('function.around', 38, 40)} <= around, around
assert ('comment.inclusive', 24, 24, '// A method can have the name of a keyword.') in captures('overrides', fixture)

highlighted = {(name, start, text) for name, start, _, text in captures('highlights', fixture)}
assert {('type', 19, 'Todo'), ('variant', 20, 'Circle'), ('keyword', 20, 'from'), ('function', 25, 'delete'),
        ('variable.parameter', 25, 'test'), ('type', 25, 'JsonError'), ('property', 26, 'type'),
        ('keyword', 27, 'of'), ('variant', 27, 'Circle')} <= highlighted, highlighted
assert not {('keyword', 25, 'test'), ('keyword', 26, 'type'), ('keyword', 27, 'type'), ('keyword', 27, 'from')} & highlighted, highlighted

# Code in progress: the declarations around it stay in the outline.
top = ['export fn', 'fn', 'fn a(', 'fn a<T', 'fn a():', 'type A =', 'enum E {', 'impl', 'const', 'const x = a.',
       'const x = "abc', 'export', 'test "abc', '@rust(', '@', '"', "'", '}']
inside = ['user.', 'const x =', 'if (x', 'if (x) {', 'call(', 'x ?', 'a < b', '{ type:', 'fn', 'type', 'return "a']
with tempfile.TemporaryDirectory() as folder:
    source = Path(folder) / 'progress.cn'
    for text, line in [(text, 0) for text in top] + [(text, 1) for text in inside]:
        lines = ['fn before() {', '  call()', '}', '', 'export fn after(): int {', '  return 1', '}', 'test "last" { }', '']
        lines.insert(4 if line == 0 else 1, text)
        source.write_text('\n'.join(lines))
        # `export` alone joins the declaration after it, as the words before `fn` do.
        names = {item.replace('export export', 'export') for item, _, _ in outline(source)}
        assert {'fn before ( )', 'export fn after ( )', 'test "last"'} <= names, (text, names)

# Every source that must compile parses with no error.
files = sorted(path for folder in ('tests/conformance/run', 'examples', 'crates/canoa_check/prelude')
               for path in (ROOT / folder).rglob('*') if path.suffix in ('.cn', '.canoa') and path.is_file())
assert files
with tempfile.NamedTemporaryFile('w', suffix='.txt') as listing:
    listing.write('\n'.join(map(str, files)))
    listing.flush()
    run('parse', '--quiet', '--paths', listing.name)
print(f'Tree-sitter: target text, declarations, code in progress, Zed queries and {len(files)} sources passed')
