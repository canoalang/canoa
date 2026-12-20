#!/usr/bin/env python3
"""Check real service mirrors against a native TypeScript consumer."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

REPO = Path(__file__).resolve().parents[1]


def check(binary, node, compiler):
    with tempfile.TemporaryDirectory(prefix='canoa-mirror-') as folder:
        parent = Path(folder).resolve()  # The service answers with real paths.
        root, shared = parent / 'app', parent / 'shared'
        for package in [root, shared]:
            (package / 'src').mkdir(parents=True)
        target = {'ts': {'platform': 'browser', 'out': '.'}}
        (shared / 'canoa.json').write_text(json.dumps(dict(name='shared', src='src', targets=target)))
        (shared / 'src/user.cn').write_text('export type User = { name: string }')
        (root / 'canoa.json').write_text(json.dumps(dict(name='app', src='src', targets=target, dependencies={'shared': '../shared'})))
        (root / 'src/api.canoa').write_text('import { User } from "shared/user"; export fn greet(user: User): string { return user.name }; export fn identity<T>(value: T): T { return value }; export type Box<T> = { value: T }; export fn box<T>(value: T): Box<T> { return { value: value } }; export enum Outcome<T, E> { Success(value: T), Failure(error: E), Empty }; export fn outcome<T>(value: T): Outcome<T, string> { return .Success(value) }; export fn result<T>(value: T): Result<T, string> { return .Ok(value) }; export fn done(): Result<void, string> { return .Ok() }; export fn describe<T extends Display>(value: T): string { return string(value) }; export fn letter(value: char): char { return value }; export fn makeError(message: string): Error { return Error(message) }; export fn errorResult(value: Error): Result<int, Error> { return .Err(value) }; fn hidden() {}')
        (root / 'src/index.cn').write_text('export { greet, Box } from "./api"\nexport { User } from "shared/user"\n')
        removable = root / 'src/removable.cn'
        removable.write_text('export const value: int = 2')
        def exchange(messages):
            wire = bytearray()
            for identifier, (method, params) in enumerate(messages):
                body = json.dumps(dict(jsonrpc='2.0', id=identifier, method=method, params=params)).encode()
                wire.extend(f'Content-Length: {len(body)}\r\n\r\n'.encode() + body)
            run = subprocess.run([str(binary), 'service', '--stdio'], cwd=root, input=wire,
                                 capture_output=True, timeout=30)
            assert run.returncode == 0, run.stderr.decode()
            data, results = run.stdout, []
            while data:
                headers, data = data.split(b'\r\n\r\n', 1)
                length = int(dict(line.split(b':', 1) for line in headers.split(b'\r\n'))[b'Content-Length'])
                reply = json.loads(data[:length])
                data = data[length:]
                assert reply['id'] == len(results) and 'error' not in reply, reply
                results.append(reply['result'])
            assert len(results) == len(messages)
            return results

        assert not exchange([('project', {}), ('shutdown', {})])[0]['diagnostics']
        mirror = root / '.canoa/types/src/api.d.canoa.ts'
        text = mirror.read_text()
        assert 'import type { User } from "../cn_deps/shared/src/user.cn";' in text
        assert 'export declare function identity<T>(value: T,' in text
        assert 'Box<T>' in text and 'value: T' in text, text
        assert 'Outcome<T, E>' in text and 'kind' in text and 'Success' in text, text
        assert 'hidden' not in text
        assert (root / '.canoa/types/cn_deps/shared/src/user.d.cn.ts').is_file()
        initial = mirror.stat().st_mtime_ns
        results = exchange([('runtime', dict(platform='browser', mode='debug')),
                            ('update', dict(path=removable.as_posix(), text=None)), ('shutdown', {})])
        assert removable.as_posix() in results[1]['changed']
        assert not (root / '.canoa/types/src/removable.d.cn.ts').exists()
        assert mirror.stat().st_mtime_ns == initial
        entry = root / 'src/entry.ts'
        entry.write_text('import { greet, identity, box, outcome, result as checkedResult, done, makeError, errorResult, describe, letter } from "./api.canoa"; import type { Box, Outcome } from "./api.canoa"; const user = identity({name:"Ada"}, value => ({...value})); const wrapped: Box<{name:string}> = box(user, value => ({...value})); const text: string = greet(wrapped.value); const result: Outcome<{name:string},string> = outcome(user, value => ({...value})); if (result.kind === "Success") { const name: string = result.value.name; void name; } const canonical = checkedResult(user, value => ({...value})); if (canonical.kind === "Ok") { const name: string = canonical.value.name; void name; } const ready = done(); if (ready.kind === "Ok") { const unit: undefined = ready.value; void unit; } const failure = makeError("failed"); const failureName: string = failure.name; const attempted = errorResult(failure); if (attempted.kind === "Err") { const message: string = attempted.error.message; void message; } const described: string = describe(user, value => ({...value}), value => value.name, value => value.name); const scalar: number = letter(0x1f600); void scalar; void described; void failureName; void text;')
        (root / 'tsconfig.json').write_text(json.dumps(dict(extends='./.canoa/tsconfig.json', compilerOptions=dict(target='ES2024', module='ESNext', moduleResolution='Bundler', strict=True, noEmit=True, types=[]), include=['src/**/*.ts'])))
        command = [node, str(compiler), '-p', str(root / 'tsconfig.json')]
        good = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert good.returncode == 0, good.stdout + good.stderr
        assert 'export { greet } from "./api.canoa";' in (root / '.canoa/types/src/index.d.cn.ts').read_text()
        entry.write_text('import { greet } from "./index.cn"; import type { Box, User } from "./index.cn"; const user: User = {name:"Ada"}; const box: Box<string> = {value: greet(user)}; void box;')
        reexported = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert reexported.returncode == 0, reexported.stdout + reexported.stderr
        entry.write_text('import { greet } from "./api.canoa"; greet({name: 42});')
        bad = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert bad.returncode != 0 and 'TS2322' in bad.stdout, bad.stdout + bad.stderr
        entry.write_text('import type { Box } from "./api.canoa"; const bad: Box<{name:string}> = {value:{name:42}}; void bad;')
        bad_generic = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert bad_generic.returncode != 0 and 'TS2322' in bad_generic.stdout, bad_generic.stdout + bad_generic.stderr
        entry.write_text('import type { Outcome } from "./api.canoa"; const bad: Outcome<{name:string},string> = {kind:"Success",value:{name:42}}; void bad;')
        bad_enum = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert bad_enum.returncode != 0 and 'TS2322' in bad_enum.stdout, bad_enum.stdout + bad_enum.stderr
        entry.write_text('import { result } from "./api.canoa"; const typed = result({name:"Ada"}, value => ({...value})); const bad: typeof typed = {kind:"Ok",value:{name:42}}; void bad;')
        bad_result = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert bad_result.returncode != 0 and 'TS2322' in bad_result.stdout, bad_result.stdout + bad_result.stderr
        entry.write_text('import { done } from "./api.canoa"; const typed = done(); const bad: typeof typed = {kind:"Ok",value:1}; void bad;')
        bad_unit = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert bad_unit.returncode != 0 and 'TS2322' in bad_unit.stdout, bad_unit.stdout + bad_unit.stderr
        entry.write_text('import { makeError } from "./api.canoa"; const typed = makeError("failed"); typed.message = "changed";')
        readonly_error = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert readonly_error.returncode != 0 and 'TS2540' in readonly_error.stdout, readonly_error.stdout + readonly_error.stderr
        entry.write_text('import { makeError } from "./api.canoa"; const typed = makeError("failed"); const forged: typeof typed = {name:"Error",message:"failed"}; void forged;')
        opaque_error = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert opaque_error.returncode != 0 and any(code in opaque_error.stdout for code in ['TS2741', 'TS2739', 'TS2322']), opaque_error.stdout + opaque_error.stderr
        entry.write_text('import { describe } from "./api.canoa"; describe({name:"Ada"}, value => ({...value}), value => value.name.length, value => value.name);')
        bad_display = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert bad_display.returncode != 0 and any(code in bad_display.stdout for code in ['TS2322', 'TS2345']), bad_display.stdout + bad_display.stderr
        entry.write_text('import { letter } from "./api.canoa"; letter("A");')
        bad_char = subprocess.run(command, text=True, capture_output=True, timeout=30)
        assert bad_char.returncode != 0 and 'TS2345' in bad_char.stdout, bad_char.stdout + bad_char.stderr
        print('Declaration mirror: sibling types, generics, stable writes, deletion and native type errors passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default='node')
    parser.add_argument('--compiler', type=Path, default=REPO / 'tests/conformance/node_modules/tsc-oldest/bin/tsc')
    args = parser.parse_args()
    check(args.binary.resolve(), args.node, args.compiler.resolve())
