#!/usr/bin/env python3
"""The TypeScript engine of the language server over stdio, against real `typescript` packages (editors-and-lsp, section 4).

Each package gives one session: hover, completion and signature help at Canoa positions, on the DOM, on an npm package
and in raw `ts` text; then the engine is killed, and Canoa's own answers come back.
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

from bench_lsp import Client

REPO = Path(__file__).resolve().parent.parent
TYPES = '''export interface Node {
  /** The tag of the node. */
  readonly tag: string;
  append(...children: (Node | string)[]): void;
}
/** Makes a node. */
export function make(tag: string, text?: string): Node;
export function show(node: Node): void;
'''
APP = '''import { document } from "ts:global"
import { make, show as render } from "ts:nuclo"

extern fn area(value: int): int { ts`Math.floor(Math.max(1, /* café 🛶 */ value))` }

ts```
export function label(): string { return document.title; }
```

let page = document.body

export fn main() {
  const text = "é🛶"; const node = make("p", text)
  render(node)
  const tag: string = node.tag
  print(tag)
  document
    .createElement("p", 1)
    .append("x")
  page.append("a", "b")
  print(area(2))
}
'''
ENDED = 'The TypeScript engine stopped. Suggestions on TypeScript values are off until the language server restarts.'


class Session:
    def __init__(self, binary, root):
        self.client = Client(binary)
        self.pid = self.client.process.pid
        self.root = root
        self.uri = (root / 'src/main.cn').as_uri()
        self.text = APP
        self.id = 0
        self.version = 1
        self.shown = []
        self.request('initialize', {'rootUri': root.as_uri(), 'capabilities': {'textDocument': {'diagnostic': {}}}})
        self.client.send({'method': 'initialized', 'params': {}})
        self.client.send({'method': 'textDocument/didOpen', 'params': {
            'textDocument': {'uri': self.uri, 'languageId': 'canoa', 'version': 1, 'text': APP}}})

    def request(self, method, params=None):
        self.id += 1
        self.client.send({'id': self.id, 'method': method, 'params': params})

        def mine(message):
            if message.get('method') == 'window/showMessage':
                self.shown.append(message['params'])
            return 'method' not in message and message.get('id') == self.id
        return self.client.wait(mine)[1]['result']

    def change(self, old, new):
        assert self.text.count(old) == 1, old
        self.text = self.text.replace(old, new)
        self.version += 1
        self.client.send({'method': 'textDocument/didChange', 'params': {
            'textDocument': {'uri': self.uri, 'version': self.version}, 'contentChanges': [{'text': self.text}]}})

    def save(self):
        (self.root / 'src/main.cn').write_text(self.text, encoding='utf-8')
        self.client.send({'method': 'textDocument/didSave', 'params': {'textDocument': {'uri': self.uri}}})

    def position(self, offset):
        before = self.text[:offset]
        return {'line': before.count('\n'), 'character': len(before.rsplit('\n', 1)[-1].encode('utf-16-le')) // 2}

    def ask(self, method, needle):
        """The answer at the end of `needle`, which `|` can mark before its end."""
        before, _, after = needle.partition('|')
        assert self.text.count(before + after) == 1, needle
        at = self.text.index(before + after) + len(before)
        return self.request(f'textDocument/{method}', {'textDocument': {'uri': self.uri}, 'position': self.position(at)})

    def hover(self, needle, word):
        """The text of a hover, whose range must be `word` around the place."""
        answer = self.ask('hover', needle)
        if answer is None:
            return None
        before, _, after = needle.partition('|')
        at = self.text.index(before + after) + len(before)
        start = self.text.rindex(word, 0, at + len(word))
        assert start <= at <= start + len(word), (needle, word)
        assert answer['range'] == {'start': self.position(start), 'end': self.position(start + len(word))}, answer
        return answer['contents']['value']

    def children(self):
        listed = subprocess.run(['ps', '-A', '-o', 'pid=,ppid=,args='], text=True, capture_output=True, check=True).stdout
        rows = [line.split(None, 2) for line in listed.splitlines()]
        return [int(pid) for pid, parent, args in rows if int(parent) == self.pid and '--api' in args]

    def engine(self):
        """Waits until the engine answers: the open file starts it, with no save."""
        for _ in range(300):
            if '```ts' in (self.hover('document\n    .create|Element', 'createElement') or ''):
                return
            time.sleep(0.1)
        raise AssertionError('the engine never answered')


def stop(pid):
    os.kill(pid, signal.SIGSTOP)
    for _ in range(100):
        if 'T' in subprocess.run(['ps', '-o', 'stat=', '-p', str(pid)], text=True, capture_output=True, check=True).stdout:
            return
        time.sleep(0.05)
    raise AssertionError('the engine does not stop')


def gone(pid):
    for _ in range(100):
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return True
        time.sleep(0.05)
    return False


def project(root, typescript):
    package = root / 'node_modules/nuclo'
    package.mkdir(parents=True)
    (package / 'package.json').write_text(json.dumps({'name': 'nuclo', 'type': 'module', 'types': './index.d.ts'}))
    (package / 'index.d.ts').write_text(TYPES)
    (root / 'node_modules/typescript').symlink_to(typescript, target_is_directory=True)
    (root / 'package.json').write_text('{"type":"module","dependencies":{"nuclo":"1"}}')
    (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"browser"}}}')
    (root / 'tsconfig.json').write_text(json.dumps({'compilerOptions': {
        'target': 'es2025', 'lib': ['es2025', 'dom'], 'module': 'esnext', 'moduleResolution': 'bundler', 'strict': True, 'types': []}}))
    (root / 'src').mkdir()
    (root / 'src/host.ts').write_text(
        'export interface Shape { side: number }\nexport const side = 1;\nconst hidden = 2;\nconsole.log(hidden);\n')
    (root / 'src/main.cn').write_text(APP, encoding='utf-8')


def names(answer):
    return [item['label'] for item in answer['items']]


def signature(answer):
    chosen = answer['signatures'][answer['activeSignature']]
    start, end = chosen['parameters'][answer['activeParameter']]['label']
    return chosen['label'], chosen['label'].encode('utf-16-le')[start * 2:end * 2].decode('utf-16-le')


def check(binary, typescript):
    with tempfile.TemporaryDirectory(prefix='canoa engine café-') as folder:
        root = Path(folder).resolve()
        project(root, typescript)
        session = Session(binary, root)
        try:
            session.engine()
            engines = session.children()
            assert len(engines) == 1, engines

            answer = session.hover('document\n    .create', 'createElement')
            assert answer.startswith('```ts\ncreateElement: { <K extends keyof HTMLElementTagNameMap>(') and 'MDN' in answer, answer
            for needle, word, start in [
                ('const node = ma', 'make', '```ts\nmake: (tag: string, text?: string | undefined) => Node\n```\n\nMakes a node.'),
                ('render(no', 'node', '```ts\nnode: Node\n```'),
                ('string = node.ta', 'tag', '```ts\ntag: string\n```\n\nThe tag of the node.'),
                ('\n  pa', 'page', '```ts\npage: HTMLElement\n```'),
                ('page.app', 'append', '```ts\nappend: (...nodes: (string | Node)[]) => void\n```'),
                # Raw text: the DOM and the parameter of the function; a keyword says nothing.
                ('Math.fl', 'floor', '```ts\nfloor: (x: number) => number\n```'),
                ('return document.ti', 'title', '```ts\ntitle: string\n```'),
                (' */ val', 'value', '```ts\nvalue: number\n```'),
            ]:
                answer = session.hover(needle, word)
                assert answer and answer.startswith(start), (needle, answer)
            assert session.ask('hover', 'export func') is None
            # A value of Canoa keeps the answer of Canoa.
            assert session.hover('make("p", te', 'text') == '```canoa\nconst text: string\n```'

            # The gate of M7: a completion right after `document.`, in a text that is not saved.
            session.change('  print(area(2))\n', '  document.\n  print(area(2))\n')
            answer = session.ask('completion', '  document.|\n  print')
            assert {'createElement', 'body', 'title'} <= set(names(answer)), answer
            place = session.position(session.text.index('  document.\n') + len('  document.'))
            item = next(item for item in answer['items'] if item['label'] == 'title')
            assert item['textEdit'] == {'range': {'start': place, 'end': place}, 'newText': 'title'} and 'data' not in item, item
            assert session.request('completionItem/resolve', item) == item
            session.change('  document.\n', '  const name: string = node.ta\n')
            answer = session.ask('completion', 'name: string = node.ta')
            assert sorted(names(answer)) == ['append', 'tag'], answer
            start = session.text.index('name: string = node.ta') + len('name: string = node.')
            assert answer['items'][0]['textEdit']['range'] == {
                'start': session.position(start), 'end': session.position(start + 2)}, answer
            session.change('  const name: string = node.ta\n', '  page. = null\n')
            assert 'append' in names(session.ask('completion', '  page.| = null'))
            session.change('  page. = null\n', '')
            assert 'title' in names(session.ask('completion', 'return document.'))
            # A foreign value fits no typed place before its `as`; an error in another function changes nothing.
            session.change('  print(area(2))\n', '  print(node.)\n  print(area(2))\n')
            session.change('export fn main() {', 'fn wrong(): int { return "é🛶, a text" }\n\nexport fn main() {')
            assert sorted(names(session.ask('completion', '  print(node.|)'))) == ['append', 'tag']
            session.change('  print(node.)\n', '')
            session.change('fn wrong(): int { return "é🛶, a text" }\n\n', '')
            # The names of a function that nothing calls yet.
            session.change('export fn main() {', 'fn later() { page. }\n\nexport fn main() {')
            assert 'append' in names(session.ask('completion', 'later() { page.| }'))
            session.change('fn later() { page. }\n\n', '')

            # The modules, their names, and the types after `as` (section 3.18).
            head = 'import { document } from "ts:global"\n'
            for line, expected, absent in [
                ('import { x } from "ts:|"\n', {'nuclo', 'global', './'}, {'std:json'}),
                ('import { x } from "ts:./|"\n', {'./host.ts'}, {'nuclo'}),
                ('import { | } from "ts:nuclo"\n', {'Node', 'make', 'show'}, {'type', 'default'}),
                ('import { Node, sh| } from "ts:nuclo"\n', {'make', 'show'}, {'Node'}),
                ('import { | } from "ts:./host.ts"\n', {'Shape', 'side'}, {'hidden'}),
                ('import { Doc| } from "ts:global"\n', {'Document', 'HTMLElement', 'document', 'console'}, {'type'}),
                ('import * as host from "ts:./host.ts"\nfn f() { const a = document.body as host.| }\n', {'Shape'}, {'side'}),
                ('import { Node } from "ts:nuclo"\nfn f() { const a = document.body as | }\n', {'Node', 'string'}, set()),
                ('import * as host from "ts:./host.ts"\nfn f() { host.| }\n', {'side'}, {'Shape'}),
                ('extern fn f(size: int): int { ts`| }\n', {'size', 'Math', 'document', 'HTMLElement'}, set()),
                ('extern fn f(size: int): int { ts`|` }\n', {'size', 'Math', 'document', 'HTMLElement'}, set()),
                ('extern type T { ts`HTMLE|` }\n', {'HTMLElement'}, set()),
            ]:
                before = session.text
                session.change(head, head + line.replace('|', ''))
                answer = names(session.ask('completion', line))
                assert expected <= set(answer) and not absent & set(answer), (line, answer[:40])
                assert len(answer) == len(set(answer)), line
                session.change(session.text, before)
            # Hover and definition on imported names, on a member and on a module.
            before = session.text
            session.change(head, head + 'import { show, make as build } from "ts:nuclo"\nimport { side, Shape } from "ts:./host.ts"\nimport { EventInit } from "ts:global"\n')
            for needle, shown, file, line in [
                ('import { sh|ow', 'show: (', 'node_modules/nuclo/index.d.ts', 'show('),
                ('make as bu|ild', 'build: (', 'node_modules/nuclo/index.d.ts', 'make('),
                ('import { si|de', 'side: ', 'src/host.ts', 'side'),
                ('side, Sha|pe', 'interface Shape', 'src/host.ts', 'Shape'),
                ('from "ts:./ho|st', None, 'src/host.ts', None),
                ('import { docu|ment', 'document: Document', None, 'var document'),
            ]:
                answer = session.ask('hover', needle)
                assert shown is None or shown in answer['contents']['value'], (needle, answer)
                place, = session.ask('definition', needle)
                if file:
                    assert place['uri'] == (root / file).as_uri(), (needle, place)
                    text = (root / file).read_text(encoding='utf-8')
                    assert line is None or line in text.splitlines()[place['range']['start']['line']], (needle, place)
                else:
                    assert place['uri'].endswith('lib.dom.d.ts'), place
            for name in ['Document', 'Promise', 'Array', 'Map']:
                before_name = session.text
                session.change('import { EventInit }', 'import { %s }' % name)
                found = session.ask('hover', 'import { %s|%s }' % (name[:2], name[2:]))['contents']['value']
                assert f'interface {name}' in found, found
                session.change(session.text, before_name)
            assert 'interface EventInit' in session.ask('hover', 'import { Event|Init')['contents']['value']
            assert session.ask('definition', 'import { Event|Init')[0]['uri'].endswith('lib.dom.d.ts')
            session.change(session.text, before)
            # The definition of a name of Canoa is never in a generated file, also when that file is next to the source.
            generated = root / 'src/main.cn.ts'
            assert not generated.exists()
            shutil.copy(root / '.canoa/check/ts/src/main.cn.ts', generated)
            session.change('export fn main() {', 'export fn main() {\n  const spot = document.body\n  spot.click()')
            assert session.ask('definition', 'sp|ot.click')[0]['uri'] == session.uri
            session.change('\n  const spot = document.body\n  spot.click()', '')
            generated.unlink()
            # The fields of an object literal, and a type of a module where a question about names was open.
            other = root / 'src/kinds.cn'
            text = 'import { x } from "ts:global"\nexport extern type El { ts`HTMLElement` }\n'
            other.write_text(text.replace('import { x } from "ts:global"\n', ''), encoding='utf-8')
            session.change(head, head + 'import { El } from "./kinds"\nextern fn show(e: El): int { ts`e.scrollIntoView({ beh })` }\n')
            session.client.send({'method': 'workspace/didChangeWatchedFiles', 'params': {
                'changes': [{'uri': other.as_uri(), 'type': 1}]}})
            session.save()
            for _ in range(100):
                answer = names(session.ask('completion', 'e.scrollIntoView({ beh|'))
                if 'behavior?' in answer:
                    break
                time.sleep(0.1)
            field = next(item for item in session.ask('completion', 'e.scrollIntoView({ beh|')['items']
                         if item['label'] == 'behavior?')
            assert field['textEdit']['newText'] == field['filterText'] == 'behavior', field
            session.client.send({'method': 'textDocument/didOpen', 'params': {
                'textDocument': {'uri': other.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': text}}})
            answer = session.request('textDocument/completion', {
                'textDocument': {'uri': other.as_uri()}, 'position': {'line': 0, 'character': 9}})
            assert 'document' in names(answer)
            answer = names(session.ask('completion', 'e.scrollIntoView({ beh|'))
            assert 'behavior?' in answer and 'document' not in answer, answer[:20]
            session.change(session.text, before)
            other.unlink()
            session.client.send({'method': 'textDocument/didClose', 'params': {'textDocument': {'uri': other.as_uri()}}})
            session.client.send({'method': 'workspace/didChangeWatchedFiles', 'params': {
                'changes': [{'uri': other.as_uri(), 'type': 3}]}})
            session.engine()

            for needle, label, parameter in [
                ('make("p", ', '(tag: string, text?: string | undefined) => Node', 'text?: string | undefined'),
                ('.createElement("p", ', '(tagName: string, options?: ', 'options?: '),
                ('page.append("a", "b', '(...nodes: (string | Node)[]) => void', '...nodes: (string | Node)[]'),
                ('Math.floor(', '(x: number) => number', 'x: number'),
                ('Math.max(1, ', '(...values: number[]) => number', '...values: number[]'),
            ]:
                answer = session.ask('signatureHelp', needle)
                text, active = signature(answer)
                if needle.startswith('.create'):
                    assert len(answer['signatures']) == 3 and answer['activeSignature'] == 0, answer
                    assert active.startswith(parameter), answer
                else:
                    assert text == label and active == parameter, answer
            assert session.ask('signatureHelp', 'print(area(')['signatures'][0]['label'].startswith('extern fn area('), 'Canoa'

            # A new module of a later save is part of the program of the engine.
            other = root / 'src/other.cn'
            text = 'import { document } from "ts:global"\nexport fn fill() {\n  const head = document.head\n  head.append("c")\n}\n'
            other.write_text(text)
            session.client.send({'method': 'textDocument/didOpen', 'params': {
                'textDocument': {'uri': other.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': text}}})
            session.change('let page', 'import { fill } from "./other"\nlet page')
            session.change('  print(area(2))\n', '  fill()\n  print(area(2))\n')
            session.save()
            for _ in range(300):
                answer = session.request('textDocument/hover', {
                    'textDocument': {'uri': other.as_uri()}, 'position': {'line': 3, 'character': 4}})
                if '```ts' in answer['contents']['value']:
                    break
                time.sleep(0.1)
            assert answer['contents']['value'] == '```ts\nhead: HTMLHeadElement\n```', answer
            assert session.shown == [] and session.children() == engines

            session.request('shutdown')
            session.client.send({'method': 'exit'})
            assert session.client.process.wait(timeout=5) == 0
            assert all(map(gone, engines)), 'an engine is left'
        finally:
            session.client.close()

        session = Session(binary, root)
        try:
            session.engine()
            engine, = session.children()
            os.kill(engine, signal.SIGKILL)
            assert gone(engine)
            for _ in range(2):
                assert session.hover('render(no', 'node') == '```canoa\nconst node: {foreign}\n```'
            assert session.shown == [{'type': 2, 'message': ENDED}], session.shown
            session.save()
            time.sleep(1)
            assert session.children() == [], 'the engine started again'
            # The input ends before `exit`.
            session.client.process.stdin.close()
            assert session.client.process.wait(timeout=5) == 1
        finally:
            session.client.close()

        session = Session(binary, root)
        try:
            session.engine()
            engine, = session.children()
            # An engine that is slow: after 2 seconds the answer is Canoa's, and the engine stays on.
            stop(engine)
            start = time.monotonic()
            assert session.hover('render(no', 'node') == '```canoa\nconst node: {foreign}\n```'
            assert 1.9 < time.monotonic() - start < 4
            os.kill(engine, signal.SIGCONT)
            assert session.hover('render(no', 'node') == '```ts\nnode: Node\n```'
            assert session.shown == [], session.shown
            # An engine that does not end is killed after 1 second.
            stop(engine)
            session.request('shutdown')
            session.client.send({'method': 'exit'})
            assert session.client.process.wait(timeout=5) == 0
            assert gone(engine), 'a stopped engine is left'
        finally:
            session.client.close()

        session = Session(binary, root)
        try:
            session.engine()
            engine, = session.children()
            session.client.process.kill()
            assert gone(engine), 'an engine outlives a killed server'
        finally:
            session.client.close()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--typescript', type=Path, nargs='+', default=[REPO / 'tests/conformance/node_modules/tsc-newest'],
                        help='folders of `typescript` packages from 7.0, with their platform package installed')
    args = parser.parse_args()
    versions = []
    for package in args.typescript:
        versions.append(json.loads((package / 'package.json').read_text())['version'])
        check(args.binary.resolve(), package.resolve())
    print(f'TypeScript engine: hover, completion, signature help and the end of the engine passed with {", ".join(versions)}')
