#!/usr/bin/env python3
"""Check and run a project whose Canoa code uses a typed user-interface library, with the real tsc and Node."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

REPO = Path(__file__).resolve().parents[1]
# The shape of nuclo 0.3: global tag builders, attributes that may be functions, a typed event and a generic list.
TYPES = '''declare global {
  interface NucloEvent<T> { readonly target: T | null; preventDefault(): void }
  interface NucloInput { value: string }
  type NucloNode = { readonly tag: string };
  type NucloChild = NucloNode | string | (() => string | number);
  type NucloAttributes<T> = { value?: string | (() => string); onInput?: (event: NucloEvent<T>) => void; onClick?: (event: NucloEvent<T>) => void };
  const div: (...children: (NucloChild | NucloAttributes<unknown>)[]) => NucloNode;
  const li: typeof div;
  const button: typeof div;
  const input: (attributes: NucloAttributes<NucloInput>) => NucloNode;
}
export function list<T>(items: () => Iterable<T>, render: (item: T, index: number) => NucloNode): NucloNode;
export function render(node: NucloNode): void;
export function update(): void;
export function text(): string;
export function fire(tag: string, value: string): void;
'''
CODE = '''let root;
const on = [];
const make = (tag) => (...children) => { const node = { tag, children }; on.push(node); return node; };
for (const tag of ["div", "li", "button", "input"]) globalThis[tag] = make(tag);
export const list = (items, render) => ({ tag: "list", items, render });
const show = (node) => {
  if (typeof node === "function") return String(node());
  if (typeof node === "string") return node;
  if (node.tag === "list") return Array.from(node.items(), (item, index) => show(node.render(item, index))).join("");
  if (node.children === undefined) return "";
  return `<${node.tag}>${node.children.map(show).join("")}</${node.tag}>`;
};
let shown = "";
export const render = (node) => { root = node; update(); };
export const update = () => { shown = show(root); };
export const text = () => shown;
export const fire = (tag, value) => {
  for (const node of [...on]) if (node.tag === tag) for (const part of node.children) {
    part.onInput?.({ target: { value }, preventDefault() {} });
    part.onClick?.({ target: null, preventDefault() {} });
  }
};
'''
APP = '''import { div, input, button, li, NucloInput } from "ts:global"
import { list, update, render } from "ts:nuclo"

type Todo = { title: string, done: bool = false }

let todos: Todo[] = []
let draft = ""

fn add() {
  if (draft != "") {
    todos.push({ title: draft })
    draft = ""
  }
}

export fn main() {
  render(div(
    div(() => `${todos.length} to do`),
    input({ value: () => draft, onInput: (e) => { draft = (e.target as NucloInput).value } }),
    button("Add", { onClick: () => { add(); update() } }),
    list(() => todos, (t, index) => li(t.title, () => index)),
    list(() => todos, (t: Todo) => li(t.done ? "done" : "open"))
  ))
}
'''
ENTRY = '''import { main } from "./generated/src/app.cn.ts";
import { fire, text } from "nuclo";
main();
console.log(text());
fire("input", "milk");
fire("button", "");
console.log(text());
'''
SHOWN = '<div><div>{n} to do</div><input></input><button>Add</button>{items}</div>\n'
SHOWN = [SHOWN.format(n=0, items=''), SHOWN.format(n=1, items='<li>milk0</li><li>open</li>')]
# Each wrong use, and the text in the Canoa source where tsc must put its error.
WRONG = [
    ('render(div(', 'render(li, div(', 'div(', 'TS2554'),
    ('onInput: (e) => { draft = (e.target as NucloInput).value }', 'onInput: (e) => { draft = e.key }', 'e.key', 'TS2339'),
    ('() => index', '() => { const n: string = index; return n }', 'const n', 'TS2322'),
    ('(t: Todo) => li(t.done ? "done" : "open")', '(t: string) => li(t)', 't: string', 'TS2322'),
]


def check(binary, node, compilers):
    for compiler in compilers:
        with tempfile.TemporaryDirectory(prefix='canoa-foreign-') as folder:
            root = Path(folder)
            package = root / 'node_modules/nuclo'
            package.mkdir(parents=True)
            (package / 'package.json').write_text(json.dumps({'name': 'nuclo', 'type': 'module', 'exports': {'.': {'types': './index.d.ts', 'import': './index.js'}}}))
            (package / 'index.d.ts').write_text(TYPES)
            (package / 'index.js').write_text(CODE)
            (root / 'node_modules/typescript').symlink_to(compiler, target_is_directory=True)
            (root / 'package.json').write_text('{"type":"module"}')
            (root / 'canoa.json').write_text(json.dumps({'src': 'src', 'targets': {'ts': {'platform': 'node', 'out': 'generated'}}}))
            (root / 'src').mkdir()
            app = root / 'src/app.cn'
            app.write_text(APP)

            def run(command, *flags, expected=0):
                result = subprocess.run([str(binary), command, '--message-format=json', *flags], cwd=root, text=True, capture_output=True, timeout=60)
                messages = [json.loads(line) for line in result.stdout.splitlines()]
                assert result.returncode == expected and not result.stderr, (messages, result.stderr)
                return [m for m in messages if m['type'] == 'diagnostic' and m['severity'] == 'error']

            assert not run('check')
            assert not run('build')
            (root / 'entry.ts').write_text(ENTRY)
            ran = subprocess.run([node, 'entry.ts'], cwd=root, text=True, capture_output=True, timeout=30)
            assert ran.returncode == 0 and ran.stdout.splitlines(keepends=True) == SHOWN, ran.stdout + ran.stderr
            for old, new, place, code in WRONG:
                assert APP.count(old) == 1
                source = APP.replace(old, new)
                app.write_text(source)
                errors = run('check', expected=1)
                start = source.index(new) + new.index(place)
                assert any(e['code'] == 'CN4601' and e['file'] == 'src/app.cn' and code in e['message'] and e['span']['start'] == start for e in errors), (new, start, errors)
    print(f'Foreign library: typed callbacks, errors at their Canoa places and a Node import of the output passed with {len(compilers)} compilers')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default=shutil.which('node'))
    parser.add_argument('--compilers', type=Path, nargs='+', default=[REPO / 'tests/conformance/node_modules' / name for name in ['tsc-oldest', 'tsc-newest']])
    args = parser.parse_args()
    check(args.binary.resolve(), args.node, [path.resolve() for path in args.compilers])
