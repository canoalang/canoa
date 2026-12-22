#!/usr/bin/env python3
"""Check the Canoa blocks of the user guides, run the marked ones, and resolve every link of website/.

A mark on the line before a fence says what the block is:

- no mark on a `canoa` block: a complete module `src/main.cn` that checks with no diagnostic and is formatted;
- `<!-- test: run -->` or `<!-- test: run 70 -->`: the same, and a program whose standard output is the next
  `text` block and whose exit status is the number (default 0); `test` in place of `run` runs `canoa test`;
  target names after the number, as in `run 70 ts rust kotlin`, are the only targets that run it;
- `<!-- test: error CN2001 ... -->`, and `warning` or `hint` in place of `error`: a module whose diagnostics
  have exactly these codes, each with that severity;
- `<!-- test: file todo.cn -->`: the module `src/todo.cn`, kept for the later blocks of the page;
- `<!-- test: shell -->`: commands run with bash in the session folder of the page, `canoa` on PATH;
  a next block marked `<!-- test: stdout -->` is their standard output;
- `<!-- test: write <path> -->` and `<!-- test: same <path> -->`: write the block to the session folder,
  or compare a file of the session folder with it.

A `text` block with no mark is the output of the `run` or `test` block before it, and nothing else.
The shell sessions need bash and Node.js on PATH, and each `--target` needs the tools of `canoa run`.

`--bless` formats the Canoa blocks of the named pages and writes the output of each program on the first target
into its `text` block. Review these changes as code, then run the test on every target.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[1]
FOLDERS = [ROOT / 'website/guide', ROOT / 'website/learn']
CONFIG = {'name': 'guide', 'src': 'src', 'targets': {
    'ts': {'platform': 'node'}, 'rust': {}, 'swift': {'module': 'Guide'},
    'kotlin': {'package': 'guide', 'platform': 'jvm'}}}
BLOCK = re.compile(r'^(?P<indent>[ \t]*)(?:<!-- test: (?P<mark>[^>]*?) -->\n(?P=indent))?(?P<fence>`{3,})'
                   r'(?P<tag>[\w-]+)\n(?P<body>.*?)\n(?P=indent)(?P=fence)$', re.M | re.S)


def blocks(text):
    found = []
    for m in BLOCK.finditer(text):
        # A block inside a list item is indented; its lines lose that indentation.
        lines = [line.removeprefix(m['indent']) for line in m['body'].split('\n')]
        found.append((m['mark'].split() if m['mark'] else [], m['tag'], '\n'.join(lines) + '\n'))
    # Every fence that opens with a tag must be a block above, so that no block escapes the test.
    assert len(found) == len(re.findall(r'^[ \t]*`{3,}[\w-]+$', text, re.M)), 'a fenced block was not parsed'
    return found


def invoke(arguments, cwd, env=None):
    return subprocess.run([str(a) for a in arguments], cwd=cwd, env=env, capture_output=True, text=True,
                          encoding='utf-8', timeout=300)


def source_diagnostics(binary, project):
    result = invoke([binary, 'check', '--message-format', 'json'], project)
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    # Project rows (no recorded API, no `typescript` package) belong to the scratch project, not to the block.
    return result, sorted({(r['code'], r['severity']) for r in rows
                           if r.get('type') == 'diagnostic' and r['file'] != 'canoa.json'})


def check_block(binary, project, where, mark, body, expected, targets, bless=False):
    """Check and run one block. Gives its text and its output, which only `bless` changes."""
    verb, args = (mark[0], mark[1:]) if mark else ('check', [])
    config = dict(CONFIG, **({'main': 'main.cn'} if verb == 'run' else {}))
    (project / 'canoa.json').write_text(json.dumps(config))
    name = args[0] if verb == 'file' else 'main.cn'
    (project / 'src' / name).write_text(body)
    result, found = source_diagnostics(binary, project)
    if verb in ('error', 'warning', 'hint'):
        assert args and found == sorted({(code, verb) for code in args}), (where, mark, found, result.stderr)
    else:
        assert verb in ('check', 'run', 'test', 'file'), (where, mark)
        assert result.returncode == 0 and not found, (where, found, result.stderr)
        formatted = invoke([binary, 'fmt', *([] if bless else ['--check']), f'src/{name}'], project)
        assert formatted.returncode == 0, (where, 'not formatted', formatted.stdout, formatted.stderr)
        body = (project / 'src' / name).read_text(encoding='utf-8')
    if verb in ('run', 'test'):
        status = int(args[0]) if args else 0
        targets = [target for target in targets if target in args[1:] or not args[1:]]
        assert set(args[1:]) <= set(CONFIG['targets']), (where, mark)
        assert expected is not None, (where, f'a {verb} block needs a text block with its output')
        for target in targets:
            ran = invoke([binary, verb, '--target', target], project)
            if bless:
                expected, bless = ran.stdout, False
            assert (ran.returncode, ran.stdout) == (status, expected), (where, target, ran.returncode, ran.stdout,
                                                                        ran.stderr)
    if verb != 'file':
        (project / 'src' / name).unlink()
    return body, expected


def check_page(binary, page, targets, tools, bless=False):
    source = page.read_text(encoding='utf-8')
    found = blocks(source)
    counts = {'checked': 0, 'run': 0, 'shell': 0}
    with tempfile.TemporaryDirectory(prefix='canoa guide ') as tmp:
        project, session = Path(tmp) / 'project', Path(tmp) / 'session'
        (project / 'src').mkdir(parents=True)
        session.mkdir()
        cwd = session
        for index, (mark, tag, body) in enumerate(found):
            where = f'{page.relative_to(ROOT)} block {index + 1}'
            following = found[index + 1] if index + 1 < len(found) else None
            verb = mark[0] if mark else None
            if verb in ('write', 'same'):
                path = cwd / mark[1]
                if verb == 'write':
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(body)
                else:
                    assert path.read_text(encoding='utf-8') == body, (where, path)
            elif verb == 'shell':
                assert tag == 'sh', where
                marker = Path(tmp) / 'pwd'
                env = dict(os.environ, PATH=f'{tools}{os.pathsep}{os.environ["PATH"]}')
                result = invoke(['bash', '-e', '-c', f'{body}pwd > "{marker}"'], cwd, env)
                assert result.returncode == 0, (where, result.stdout, result.stderr)
                cwd = Path(marker.read_text().strip())
                if following and following[0] == ['stdout']:
                    assert result.stdout == following[2], (where, result.stdout)
                counts['shell'] += 1
            elif verb == 'stdout':
                assert index and found[index - 1][0] == ['shell'], where
            elif tag == 'canoa':
                expected = following[2] if following and following[1] == 'text' and not following[0] else None
                text, output = check_block(binary, project, where, mark, body, expected, targets, bless)
                if (text, output) != (body, expected):
                    old = f'```canoa\n{body}```\n' + (f'\n```text\n{expected}```' if output is not None else '')
                    new = f'```canoa\n{text}```\n' + (f'\n```text\n{output}```' if output is not None else '')
                    assert source.count(old) == 1, (where, '--bless needs one unindented block with this text')
                    source = source.replace(old, new)
                counts['checked'] += 1
                counts['run'] += verb in ('run', 'test')
            else:
                assert not mark, (where, mark)
                # Shown output is tested output: a `text` block follows a block that produced it.
                assert tag != 'text' or (index and found[index - 1][1] == 'canoa'
                                         and found[index - 1][0][:1] in (['run'], ['test'])), where
    if bless:
        page.write_text(source, encoding='utf-8')
    return counts


def anchors(path):
    found, seen, fence = set(), {}, None
    for line in path.read_text(encoding='utf-8').splitlines():
        opening = re.match(r'\s*(`{3,}|~{3,})', line)
        if opening:
            fence = opening[1] if fence is None else (None if opening[1].startswith(fence) else fence)
            continue
        heading = None if fence else re.match(r'#{1,6}\s+(.*?)\s*#*$', line)
        if heading:
            text = re.sub(r'\[([^\]]*)\]\([^)]*\)', r'\1', heading[1])
            slug = re.sub(r'[^\w\- ]', '', text.lower()).replace(' ', '-')
            count = seen.get(slug, 0)
            seen[slug] = count + 1
            found.add(slug if count == 0 else f'{slug}-{count}')
    return found


def broken_links(pages):
    problems = []
    for page in pages:
        text = re.sub(r'(`{3,}).*?\1', '', page.read_text(encoding='utf-8'), flags=re.S)
        text = re.sub(r'`[^`\n]*`', '', text)
        for target in re.findall(r'\]\(([^)\s]+)\)', text):
            if re.match(r'[a-z][a-z+.-]*:', target):
                continue
            path, _, anchor = target.partition('#')
            destination = (page.parent / unquote(path)).resolve() if path else page
            if not destination.exists():
                problems.append(f'{page.relative_to(ROOT)}: {target}: no such file')
            elif anchor and destination.suffix == '.md' and anchor not in anchors(destination):
                problems.append(f'{page.relative_to(ROOT)}: {target}: no such heading')
    return problems


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--target', action='append', choices=('ts', 'rust', 'swift', 'kotlin'),
                        help='target that runs the programs (repeatable; default ts)')
    parser.add_argument('--page', action='append', type=Path, help='a page to test (repeatable; default every page)')
    parser.add_argument('--jobs', type=int, default=1, help='pages tested at the same time')
    parser.add_argument('--bless', action='store_true', help='write the format and the output of the named pages')
    args = parser.parse_args()
    if args.bless and not args.page:
        parser.error('--bless needs --page')
    binary = args.binary.resolve(strict=True)
    targets = list(dict.fromkeys(args.target or ['ts']))
    readme = (ROOT / 'README.md').read_text(encoding='utf-8')
    pages = []
    for folder in FOLDERS:
        index = (folder / 'README.md').read_text(encoding='utf-8')
        found = sorted(folder.glob('*.md'))
        unlinked = [page.name for page in found if page.name != 'README.md' and f']({page.name})' not in index]
        assert not unlinked, f'{folder.name}/README.md must link every page: {unlinked}'
        assert f']({(folder / "README.md").relative_to(ROOT)})' in readme, f'README.md must link {folder.name}'
        pages += found
    if args.page:
        pages = [page.resolve(strict=True) for page in args.page]
    else:
        problems = broken_links(sorted((ROOT / 'website').rglob('*.md')) + [ROOT / 'README.md'])
        assert not problems, '\n'.join(problems)
    totals = {'checked': 0, 'run': 0, 'shell': 0}
    with tempfile.TemporaryDirectory(prefix='canoa guide tools ') as tools:
        (Path(tools) / 'canoa').symlink_to(binary)
        with ThreadPoolExecutor(args.jobs) as pool:
            runs = [(page, pool.submit(check_page, binary, page, targets, tools, args.bless)) for page in pages]
        # Every page runs to its own first failure, so one run shows all the pages to correct.
        failed = [f'{page.name}: {run.exception()!r}' for page, run in runs if run.exception()]
        assert not failed, '\n'.join(failed)
        for _, run in runs:
            for key, value in run.result().items():
                totals[key] += value
    assert args.page or totals['checked'] and totals['run'] and totals['shell'], totals
    print(f"PASS: {totals['checked']} Canoa blocks checked, {totals['run']} programs run on "
          f"{', '.join(targets)}, {totals['shell']} shell blocks"
          + ('' if args.page else '; links of website/ resolve'))


if __name__ == '__main__':
    main()
