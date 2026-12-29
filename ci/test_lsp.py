#!/usr/bin/env python3
"""Black-box regression checks against the real Canoa stdio server."""
import argparse
from pathlib import Path
import tempfile
import time


def exchange(binary, messages):
    # Wait for each response before sending future edits, matching an editor's
    # request lifecycle and avoiding intentionally stale queued requests.
    from bench_lsp import Client
    client = Client(binary)
    replies = {}
    notifications = []
    try:
        for message in messages:
            client.send(message)
            if 'id' in message:
                def matches(response):
                    if 'id' not in response:
                        notifications.append(response)
                    return response.get('id') == message['id']
                _, response = client.wait(matches)
                replies[message['id']] = response
        assert client.process.wait(timeout=5) == 0
        return replies, notifications
    finally:
        client.close()


def check(binary):
    with tempfile.TemporaryDirectory(prefix='canoa lsp café-') as folder:
        root = Path(folder)
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        (root / 'src').mkdir()
        (root / 'src/api.canoa').write_text('export type User = { name: string, age: int }\n', encoding='utf-8')
        uri = (root / 'src/main.cn').as_uri()
        saved = 'export fn main() { const saved = true; saved }'
        (root / 'src/main.cn').write_text(saved, encoding='utf-8')
        messages = [{'id': 0, 'method': 'textDocument/hover'},
                    {'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
                    {'method': 'initialized', 'params': {}}]

        def change(text, version, opening=False):
            document = {'uri': uri, 'version': version}
            if opening:
                document.update(languageId='canoa', text=text)
                messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': document}})
            else:
                messages.append({'method': 'textDocument/didChange', 'params': {
                    'textDocument': document, 'contentChanges': [{'text': text}]}})

        def complete(identifier, text, at):
            prefix = text[:at]
            position = {'line': prefix.count('\n'),
                        'character': len(prefix.rsplit('\n', 1)[-1].encode('utf-16-le')) // 2}
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': uri}, 'position': position}})

        text = ('import { User } from "./api"; export fn main() { '
                'const user: User = { name: "A", age: 1 }; user. }')
        change(text, 1, opening=True)
        complete(2, text, text.index('user.') + len('user.'))
        api_uri = (root / 'src/api.canoa').as_uri()
        messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': api_uri, 'languageId': 'canoa', 'version': 1,
            'text': 'export type User = { name: int, age: int }'}}})
        complete(10, text, text.index('user.') + len('user.'))
        messages.append({'method': 'textDocument/didClose', 'params': {'textDocument': {'uri': api_uri}}})
        complete(11, text, text.index('user.') + len('user.'))
        text = ('export fn main() { const outer = 1; if (true) { '
                'const outer = "shadow"; print(outer) }; print(outer) }')
        change(text, 2)
        complete(3, text, text.index('print(ou') + len('print(ou'))
        complete(4, text, text.rindex('print(ou') + len('print(ou'))
        text = '// 😀\nexport fn main() { const changed = 42; changed }'
        change(text, 3)
        complete(5, text, text.index('; changed') + len('; changed'))
        change('export fn main() {}', 2)
        complete(6, text, text.index('; changed') + len('; changed'))
        # Apply a ranged edit in UTF-16 coordinates to an unsaved buffer.
        start = text.index('42') - text.index('export')
        messages.append({'method': 'textDocument/didChange', 'params': {
            'textDocument': {'uri': uri, 'version': 4}, 'contentChanges': [{
                'range': {'start': {'line': 1, 'character': start},
                          'end': {'line': 1, 'character': start + 2}},
                'text': 'true'}]}})
        edited = text.replace('42', 'true')
        complete(12, edited, edited.index('; changed') + len('; changed'))
        messages.append({'method': 'textDocument/didClose', 'params': {'textDocument': {'uri': uri}}})
        complete(13, saved, saved.index('; saved') + len('; saved'))
        messages.extend([
            {'id': 7, 'method': 'textDocument/hover', 'params': {
                'textDocument': {'uri': uri}, 'position': {'line': -1, 'character': 0}}},
            {'id': 8, 'method': 'unknown'},
            {'id': 14, 'method': 'textDocument/hover', 'params': {
                'textDocument': {'uri': root.as_uri() + '/src/%é.cn'},
                'position': {'line': 0, 'character': 0}}},
            {'id': 9, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, notifications = exchange(binary, messages)
        assert replies[0]['error']['code'] == -32002
        assert replies[1]['result']['capabilities']['positionEncoding'] == 'utf-16'

        def details(identifier):
            response = replies[identifier]
            assert 'error' not in response, response
            return {item['label']: item.get('detail') for item in response['result']['items']}

        # The detail of an item is the head line of its target (editors-and-lsp 3.3 and 3.4).
        assert details(2).get('name') == 'User.name: string', replies[2]
        assert details(2).get('age') == 'User.age: int', replies[2]
        assert details(10).get('name') == 'User.name: int', replies[10]
        assert details(11).get('name') == 'User.name: string', replies[11]
        assert details(12).get('changed') == 'const changed: bool', replies[12]
        assert details(13).get('saved') == 'const saved: bool', replies[13]
        assert details(3).get('outer') == 'const outer: string', replies[3]
        assert details(4).get('outer') == 'const outer: int', replies[4]
        assert details(5).get('changed') == 'const changed: int', replies[5]
        assert details(6).get('changed') == 'const changed: int', replies[6]
        assert replies[7]['error']['code'] == -32602
        assert replies[8]['error']['code'] == -32601
        assert replies[9]['result'] is None
        assert replies[14].get('result') is None or replies[14].get('error', {}).get('code') == -32602
        assert any(message.get('method') == 'textDocument/publishDiagnostics' for message in notifications)
        print('LSP stdio: imported record types, shadowing, unsaved versions, UTF-16 and lifecycle passed')


def scene(binary, extension):
    """The five answers that the gate of M4 names, in one file with this extension."""
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-scene-') as directory:
        root = Path(directory)
        (root / 'src').mkdir()
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        path = root / f'src/main.{extension}'
        source = ('export fn main() {\n  const user = { name: "Ada" }\n  print( user.name )\n'
                  '  const age: int = "one"\n  print(age)\n}\n')
        path.write_text(source, encoding='utf-8')
        document = {'uri': path.as_uri()}
        at = {'textDocument': document, 'position': {'line': 2, 'character': 11}}
        inside = {'textDocument': document, 'position': {'line': 2, 'character': 14}}
        messages = [
            {'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
            {'method': 'initialized', 'params': {}},
            {'method': 'textDocument/didOpen', 'params': {'textDocument': {
                **document, 'languageId': 'canoa', 'version': 1, 'text': source}}},
            {'id': 2, 'method': 'textDocument/diagnostic', 'params': {'textDocument': document}},
            {'id': 3, 'method': 'textDocument/completion', 'params': inside},
            {'id': 4, 'method': 'textDocument/hover', 'params': at},
            {'id': 5, 'method': 'textDocument/definition', 'params': at},
            {'id': 6, 'method': 'textDocument/formatting', 'params': {
                'textDocument': document, 'options': {'tabSize': 2, 'insertSpaces': True}}},
            {'id': 7, 'method': 'shutdown'}, {'method': 'exit'}]
        replies, _ = exchange(binary, messages)
        found = [(item['code'], item['range']['start']['line']) for item in replies[2]['result']['items']]
        assert found == [('CN2121', 3)], replies[2]
        # A field of an anonymous shape has no owner to name, so its detail is the field alone.
        fields = {item['label']: item for item in replies[3]['result']['items']}
        assert fields['name']['kind'] == 5 and fields['name']['detail'] == 'name: string', replies[3]
        assert 'const user: { name: string }' in str(replies[4]['result']['contents']), replies[4]
        assert replies[5]['result'] == [{'uri': path.as_uri(), 'range': {
            'start': {'line': 1, 'character': 8}, 'end': {'line': 1, 'character': 12}}}], replies[5]
        assert replies[6]['result'] == [{'newText': 'user.name', 'range': {
            'start': {'line': 2, 'character': 8}, 'end': {'line': 2, 'character': 19}}}], replies[6]
        print(f'LSP stdio: diagnostics, completion, hover, definition and formatting in a .{extension} file passed')


def multi_root(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-roots-') as directory:
        root = Path(directory)
        messages = [{'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
                    {'method': 'initialized', 'params': {}}]
        for identifier, folder, value in [(2, 'a', '1'), (3, 'b', '"text"'), (4, 'loose', 'true')]:
            project = root / folder
            (project / 'src').mkdir(parents=True)
            if folder != 'loose':
                (project / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
            text = f'export fn main() {{ const local = {value}; print(local) }}'
            path = project / 'src/main.cn'
            path.write_text(text, encoding='utf-8')
            uri = path.as_uri()
            messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': uri, 'languageId': 'canoa', 'version': 1, 'text': text}}})
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': uri}, 'position': {
                    'line': 0, 'character': text.index('print(lo') + len('print(lo')}}})
        messages.extend([{'id': 5, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        for identifier, expected in [(2, 'const local: int'), (3, 'const local: string')]:
            items = replies[identifier]['result']['items']
            assert any(item['label'] == 'local' and item['detail'] == expected for item in items), replies[identifier]
        loose = replies[4].get('result') or {}
        assert not any(item['label'] == 'local' for item in loose.get('items', [])), replies[4]
        print('LSP stdio: independent package roots and loose syntax-only files passed')


def lambda_types(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-lambdas-') as directory:
        root = Path(directory)
        (root / 'src').mkdir()
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        source = ('let counter: int = 0; export fn main() { '
                  'const step = (value: int) => value + 1; '
                  'const result = step(41); print(result) }')
        path = root / 'src/main.cn'
        path.write_text(source, encoding='utf-8')
        messages = [
            {'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
            {'method': 'initialized', 'params': {}},
            {'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': source}}}]
        for identifier, position in [(2, source.index('=> value') + len('=> value')),
                                     (3, source.index('print(result') + len('print('))]:
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': path.as_uri()},
                'position': {'line': 0, 'character': position}}})
        messages.extend([{'id': 4, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        inside = {item['label']: item.get('detail', '') for item in replies[2]['result']['items']}
        outside = {item['label']: item.get('detail', '') for item in replies[3]['result']['items']}
        assert inside.get('value') == 'value: int', replies[2]
        assert outside.get('result') == 'const result: int', replies[3]
        assert outside.get('counter') == 'let counter: int', replies[3]
        assert 'value' not in outside, replies[3]
        assert 'step' in outside and 'int' in outside['step'], replies[3]
        print('LSP stdio: typed lambda parameters, inferred calls, lexical scope and module state passed')


def generic_record_types(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-records-') as directory:
        root = Path(directory)
        (root / 'src').mkdir()
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        api = root / 'src/api.canoa'
        declaration = ('export type User = { name: string, age: int }; '
                       'export type Box<T> = { value: T }; '
                       'export fn make<T>(value: T): Box<T> { return { value: value } }')
        api.write_text(declaration, encoding='utf-8')
        path = root / 'src/main.cn'
        source = ('import { User, Box, make } from "./api"; export fn main() { '
                  'const user: User = { name: "Ada", age: 1 }; '
                  'const wrapped = make(user); wrapped.value. }')
        path.write_text(source, encoding='utf-8')
        messages = [
            {'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
            {'method': 'initialized', 'params': {}},
            {'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': source}}}]

        def complete(identifier, position):
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': path.as_uri()},
                'position': {'line': 0, 'character': position}}})

        position = source.index('wrapped.value.') + len('wrapped.value.')
        complete(2, position)
        complete(3, source.index('wrapped.value.') + len('wrapped'))
        messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': api.as_uri(), 'languageId': 'canoa', 'version': 1,
            'text': declaration.replace('name: string', 'name: int')}}})
        complete(4, position)
        messages.append({'method': 'textDocument/didClose', 'params': {'textDocument': {'uri': api.as_uri()}}})
        complete(5, position)
        messages.extend([{'id': 6, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        details = {identifier: {item['label']: item.get('detail', '')
                               for item in replies[identifier]['result']['items']}
                   for identifier in [2, 3, 4, 5]}
        assert details[2].get('name') == 'User.name: string', replies[2]
        assert details[2].get('age') == 'User.age: int', replies[2]
        assert 'Box' in details[3].get('wrapped', '') and 'User' in details[3]['wrapped'], replies[3]
        assert details[4].get('name') == 'User.name: int', replies[4]
        assert details[5].get('name') == 'User.name: string', replies[5]
        print('LSP stdio: generic record applications, inferred fields and dependency invalidation passed')


def test_body_types(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-tests-') as directory:
        root = Path(directory)
        (root / 'src').mkdir()
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        path = root / 'src/tests.canoa'
        source = ('type User = { name: string }; type Box<T> = { value: T }; '
                  'test "first" { const user: Box<User> = { value: { name: "Ada" } }; '
                  'print(user.value.name) }; '
                  'test "second" { const count = 1; assertEqual(count, 1); print(count) }; '
                  'test `plain template` { const local = 1; print(local) }')
        path.write_text(source, encoding='utf-8')
        messages = [
            {'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
            {'method': 'initialized', 'params': {}},
            {'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': source}}}]
        for identifier, position in [(2, source.index('user.value.name') + len('user.value.')),
                                     (3, source.index('print(count') + len('print(')),
                                     (5, source.index('assertEqual') + len('assertE'))]:
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': path.as_uri()},
                'position': {'line': 0, 'character': position}}})
        messages.append({'id': 6, 'method': 'textDocument/documentSymbol', 'params': {
            'textDocument': {'uri': path.as_uri()}}})
        messages.extend([{'id': 4, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        first = {item['label']: item.get('detail', '') for item in replies[2]['result']['items']}
        second = {item['label']: item.get('detail', '') for item in replies[3]['result']['items']}
        assert first.get('name') == 'User.name: string', replies[2]
        assert second.get('count') == 'const count: int', replies[3]
        assert 'user' not in second, replies[3]
        assertions = {item['label']: item.get('detail', '') for item in replies[5]['result']['items']}
        assert 'actual: T' in assertions.get('assertEqual', ''), replies[5]
        assert 'expected: T' in assertions['assertEqual'], replies[5]
        symbols = {item['name']: item for item in replies[6]['result']}
        for name, literal in [('first', '"first"'), ('second', '"second"'),
                              ('plain template', '`plain template`')]:
            symbol = symbols[f'test "{name}"']
            assert symbol['kind'] == 12, symbol
            assert symbol['selectionRange']['start'] == {
                'line': 0, 'character': source.index(literal)}, symbol
        print('LSP stdio: library test bodies, generic fields and independent test scopes passed')


def generic_enum_types(binary, enum_type="Envelope<User>", variant="Value", with_try=False):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-enums-') as directory:
        root = Path(directory)
        (root / 'src').mkdir()
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        api = root / 'src/api.canoa'
        declaration = ('export type User = { name: string, age: int }; '
                       'export enum Envelope<T> { Empty, Value(value: T) }')
        api.write_text(declaration, encoding='utf-8')
        path = root / 'src/main.cn'
        source = ('import { User, Envelope } from "./api"; '
                  'fn inspect(event: Envelope<User>) { if (event is .Value) { '
                  'print(event.value.name) } }')
        source = source.replace("Envelope<User>", enum_type).replace("is .Value", "is ." + variant)
        if with_try:
            source += (' fn unwrap(event: Result<User, string>): Result<User, string> { '
                       'const unwrapped = try event; print(unwrapped.name); return .Ok(unwrapped) }')
        path.write_text(source, encoding='utf-8')
        messages = [
            {'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
            {'method': 'initialized', 'params': {}},
            {'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': source}}}]

        def complete(identifier, position):
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': path.as_uri()},
                'position': {'line': 0, 'character': position}}})

        position = source.index('event.value.name') + len('event.value.')
        complete(2, position)
        complete(3, source.index('event.value.name') + len('event.'))
        if with_try:
            complete(7, source.index('unwrapped.name') + len('unwrapped.'))
        messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': api.as_uri(), 'languageId': 'canoa', 'version': 1,
            'text': declaration.replace('name: string', 'name: int')}}})
        complete(4, position)
        if with_try:
            complete(8, source.index('unwrapped.name') + len('unwrapped.'))
        messages.append({'method': 'textDocument/didClose', 'params': {'textDocument': {'uri': api.as_uri()}}})
        complete(5, position)
        if with_try:
            complete(9, source.index('unwrapped.name') + len('unwrapped.'))
        messages.extend([{'id': 6, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        details = {identifier: {item['label']: item.get('detail', '')
                               for item in replies[identifier]['result']['items']}
                   for identifier in [2, 3, 4, 5]}
        # A payload field's head line names its variant and writes its type for this value.
        assert details[2].get('name') == 'User.name: string', replies[2]
        assert details[2].get('age') == 'User.age: int', replies[2]
        assert details[3].get('value') == f"{enum_type.split('<')[0]}.{variant}.value: User", replies[3]
        assert details[4].get('name') == 'User.name: int', replies[4]
        assert details[5].get('name') == 'User.name: string', replies[5]
        if with_try:
            for identifier, expected in [(7, 'string'), (8, 'int'), (9, 'string')]:
                fields = {item['label']: item.get('detail', '')
                          for item in replies[identifier]['result']['items']}
                assert fields.get('name') == f'User.name: {expected}', replies[identifier]
                assert fields.get('age') == 'User.age: int', replies[identifier]
        print(f'LSP stdio: {enum_type} payload types, narrowing and dependency invalidation passed')


def result_void_types(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-result-void-') as directory:
        root = Path(directory)
        (root / 'canoa.json').write_text('{"src":".","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        path = root / 'main.cn'
        source = ('fn inspect(value: Result<void, string>) { '
                  'if (value is .Ok) { _ = value.value } else { print(value.error) } } '
                  'fn make(): Result<void, string> { return .Ok() }')
        path.write_text(source, encoding='utf-8')
        messages = [
            {'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
            {'method': 'initialized', 'params': {}},
            {'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': source}}}]
        for identifier, needle in [(2, 'value.value'), (3, 'value.error')]:
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': path.as_uri()}, 'position': {
                    'line': 0, 'character': source.index(needle) + len('value.')}}})
        messages.append({'id': 4, 'method': 'textDocument/signatureHelp', 'params': {
            'textDocument': {'uri': path.as_uri()}, 'position': {
                'line': 0, 'character': source.index('.Ok()') + len('.Ok(')}}})
        messages.extend([{'id': 5, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        fields = {item['label']: item.get('detail', '') for item in replies[2]['result']['items']}
        assert 'value' not in fields, replies[2]
        fields = {item['label']: item.get('detail', '') for item in replies[3]['result']['items']}
        assert fields.get('error') == 'Result.Err.error: string', replies[3]
        # A variant is not a declaration, so a call of `.Ok` has no signature help (3.6, step 2).
        assert replies[4]['result'] is None, replies[4]
        print('LSP stdio: void Result hides payload fields')


def error_types(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-error-') as directory:
        root = Path(directory)
        (root / 'canoa.json').write_text('{"src":".","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        api, path = root / 'api.canoa', root / 'main.cn'
        declaration = 'export type Error = { message: int }'
        source = ('import { Error as UserError } from "./api"; '
                  'fn inspect(failure: Error, user: UserError) { print(failure.message); print(user.message) } '
                  'fn make(): Error { return Error("message") }')
        api.write_text(declaration, encoding='utf-8')
        path.write_text(source, encoding='utf-8')
        messages = [{'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
                    {'method': 'initialized', 'params': {}}]
        def complete(identifier, needle):
            messages.append({'id': identifier, 'method': 'textDocument/completion', 'params': {
                'textDocument': {'uri': path.as_uri()}, 'position': {
                    'line': 0, 'character': source.index(needle) + len(needle)}}})


        messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': source}}})
        complete(2, 'failure.')
        complete(3, 'user.')
        messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': api.as_uri(), 'languageId': 'canoa', 'version': 1,
            'text': declaration.replace('message: int', 'message: bool')}}})
        complete(4, 'failure.')
        complete(5, 'user.')
        messages.append({'id': 6, 'method': 'textDocument/signatureHelp', 'params': {
            'textDocument': {'uri': path.as_uri()}, 'position': {
                'line': 0, 'character': source.index('Error("message")') + len('Error(')}}})
        messages.extend([{'id': 7, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        for identifier in [2, 4]:
            fields = {item['label']: item for item in replies[identifier]['result']['items']}
            # A method marked `@property` is offered as a field; its detail is the head of the method (3.3, 3.4).
            assert fields['name']['detail'] == 'impl Error\nfn name(self): string', replies[identifier]
            assert fields['message']['detail'] == 'impl Error\nfn message(self): string', replies[identifier]
            assert fields['name']['kind'] == fields['message']['kind'] == 5, replies[identifier]
            assert 'stack' not in fields and 'cause' not in fields, replies[identifier]
        for identifier, expected in [(3, 'int'), (5, 'bool')]:
            fields = {item['label']: item for item in replies[identifier]['result']['items']}
            assert fields['message']['detail'] == f'Error.message: {expected}', replies[identifier]
            assert fields['message']['kind'] == 5, replies[identifier]
        signatures = replies[6]['result']['signatures']
        assert signatures and all(len(item['parameters']) == 1 for item in signatures), replies[6]
        assert all('string' in item['label'] and 'Error' in item['label'] for item in signatures), replies[6]
        print('LSP stdio: opaque Error properties, constructor and independent user-type invalidation passed')


def generic_display_types(binary):
    with tempfile.TemporaryDirectory(prefix='canoa-lsp-display-') as directory:
        root = Path(directory)
        (root / 'canoa.json').write_text('{"src":".","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        api, path = root / 'api.canoa', root / 'main.cn'
        declaration = ('export type User = { name: string }; '
                       'export type Box<T> = { value: T }; '
                       'export fn box<T>(value: T): Box<T> { return { value } }; '
                       'export fn text<T extends Display>(value: T): string { return string(value) }')
        source = ('import { User, box, text } from "./api"; '
                  'fn inspect(user: User, optional: string?) { const wrapped = box(user); '
                  'const rendered = text(wrapped); print(rendered.count()); '
                  'print(wrapped.value.name); print(text(optional)); '
                  "const letter = '😀'; print(letter) }")
        api.write_text(declaration, encoding='utf-8')
        path.write_text(source, encoding='utf-8')
        messages = [{'id': 1, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}},
                    {'method': 'initialized', 'params': {}},
                    {'method': 'textDocument/didOpen', 'params': {'textDocument': {
                        'uri': path.as_uri(), 'languageId': 'canoa', 'version': 1, 'text': source}}}]

        def request(identifier, method, needle):
            messages.append({'id': identifier, 'method': 'textDocument/' + method, 'params': {
                'textDocument': {'uri': path.as_uri()}, 'position': {
                    'line': 0, 'character': len(source[:source.index(needle) + len(needle)]
                                             .encode('utf-16-le')) // 2}}})

        request(2, 'completion', 'rendered.')
        request(3, 'completion', 'wrapped.value.')
        request(4, 'signatureHelp', 'text(optional')
        request(8, 'completion', 'print(letter')
        messages.append({'method': 'textDocument/didOpen', 'params': {'textDocument': {
            'uri': api.as_uri(), 'languageId': 'canoa', 'version': 1,
            'text': declaration.replace('name: string', 'name: int')}}})
        request(5, 'completion', 'wrapped.value.')
        request(6, 'completion', 'rendered.')
        source = source.replace("'😀'", '"text"')
        messages.append({'method': 'textDocument/didChange', 'params': {
            'textDocument': {'uri': path.as_uri(), 'version': 2},
            'contentChanges': [{'text': source}]}})
        request(9, 'completion', 'print(letter')
        messages.extend([{'id': 7, 'method': 'shutdown'}, {'method': 'exit'}])
        replies, _ = exchange(binary, messages)
        for identifier in [2, 6]:
            fields = {item['label']: item.get('detail', '') for item in replies[identifier]['result']['items']}
            assert fields.get('count') == 'impl string\nfn count(self): int', replies[identifier]
        for identifier, kind in [(3, 'string'), (5, 'int')]:
            fields = {item['label']: item.get('detail', '') for item in replies[identifier]['result']['items']}
            assert fields.get('name') == 'User.name: ' + kind, replies[identifier]
        for identifier, expected in [(8, 'char'), (9, 'string')]:
            fields = {item['label']: item.get('detail', '') for item in replies[identifier]['result']['items']}
            assert fields.get('letter') == 'const letter: ' + expected, replies[identifier]
        signatures = replies[4]['result']['signatures']
        # The label is the head of the function as declared (3.6, step 3).
        assert [item['label'] for item in signatures] == ['export fn text<T extends Display>(value: T): string'], replies[4]
        assert len(signatures[0]['parameters']) == 1, replies[4]
        print('LSP stdio: generic Display results, declared signature heads and nested dependency types passed')


def names(binary):
    """References, rename, semantic tokens and inlay hints of an unsaved buffer over two modules."""
    from bench_lsp import Client
    with tempfile.TemporaryDirectory(prefix='canoa lsp café-') as folder:
        root = Path(folder)
        (root / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}', encoding='utf-8')
        (root / 'src').mkdir()
        texts = {
            (root / 'src/api.canoa').as_uri():
                'export type User = { name: string, tags: string[] }\n'
                'export fn rename(user: User, name: string): User { return { ...user, name } }\n',
            (root / 'src/main.cn').as_uri():
                'import { User, rename } from "./api"\n'
                'export fn main() {\n'
                '  const old: User = { name: "😀", tags: [] }\n'
                '  const fresh = rename(old, "B")\n'
                '  let last = old\n'
                '  last.tags.push(fresh.name)\n'
                '  print(last.tags.length + old.tags.length)\n'
                '}\n',
        }
        (root / 'src/api.canoa').write_text(list(texts.values())[0], encoding='utf-8')
        (root / 'src/main.cn').write_text('', encoding='utf-8')
        api, main = texts
        client = Client(binary)
        try:
            count = 0

            def ask(method, params):
                nonlocal count
                count += 1
                client.send({'id': count, 'method': method, 'params': params})
                return client.wait(lambda message: message.get('id') == count and 'method' not in message)[1]

            def at(uri, needle):
                prefix = texts[uri][:texts[uri].index(needle) + len(needle)]
                last = prefix.rsplit('\n', 1)[-1]
                return {'textDocument': {'uri': uri}, 'position': {
                    'line': prefix.count('\n'), 'character': len(last.encode('utf-16-le')) // 2}}

            def apply(answer):
                for change in answer['result']['documentChanges']:
                    uri = change['textDocument']['uri']
                    lines = [line.encode('utf-16-le') for line in texts[uri].split('\n')]
                    for edit in reversed(change['edits']):
                        start, end = edit['range']['start'], edit['range']['end']
                        line = lines[start['line']]
                        lines[start['line']] = (line[:start['character'] * 2] + edit['newText'].encode('utf-16-le')
                                                + line[end['character'] * 2:])
                    texts[uri] = '\n'.join(line.decode('utf-16-le') for line in lines)

            capabilities = ask('initialize', {'rootUri': root.as_uri(), 'capabilities': {
                'textDocument': {'diagnostic': {}, 'rename': {'prepareSupport': True}},
                'workspace': {'workspaceEdit': {'documentChanges': True}}}})['result']['capabilities']
            client.send({'method': 'initialized', 'params': {}})
            client.send({'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': main, 'languageId': 'canoa', 'version': 1, 'text': texts[main]}}})

            found = ask('textDocument/references', {**at(main, 'fresh.name'), 'context': {'includeDeclaration': True}})
            assert [(place['uri'] == api, place['range']['start']['line']) for place in found['result']] == [
                (True, 0), (True, 1), (False, 2), (False, 5)], found
            assert len(ask('textDocument/documentHighlight', at(main, 'const old'))['result']) == 4

            whole = {'start': {'line': 0, 'character': 0}, 'end': {'line': 8, 'character': 0}}
            hints = {'textDocument': {'uri': main}, 'range': whole}
            labels = [hint['label'] for hint in ask('textDocument/inlayHint', hints)['result']]
            assert [label for label in labels if label != 'copy'] == [': User', 'name:', ': User'], labels
            # The copies come with the tier-2 job, 100 ms after the last change.
            deadline = time.monotonic() + 120
            while 'copy' not in labels:
                assert time.monotonic() < deadline, labels
                time.sleep(0.05)
                labels = [hint['label'] for hint in ask('textDocument/inlayHint', hints)['result']]

            legend = capabilities['semanticTokensProvider']['legend']['tokenTypes']
            data = ask('textDocument/semanticTokens/full', {'textDocument': {'uri': main}})['result']['data']
            assert len(data) % 5 == 0
            assert [legend[kind] for kind in data[3::5]][:5] == ['type', 'function', 'function', 'variable', 'type'], data

            place = ask('textDocument/prepareRename', at(main, '{ name'))
            assert place['result']['placeholder'] == 'name', place
            refused = ask('textDocument/rename', {**at(main, 'let last'), 'newName': 'old'})
            assert refused['error']['code'] == -32803, refused
            apply(ask('textDocument/rename', {**at(main, 'fresh.name'), 'newName': 'title'}))
            assert 'return { ...user, title: name }' in texts[api], texts
            assert '{ title: "😀", tags: [] }' in texts[main] and 'fresh.title' in texts[main], texts
            for uri, version in [(main, 2), (api, 1)]:
                if uri == main:
                    client.send({'method': 'textDocument/didChange', 'params': {
                        'textDocument': {'uri': uri, 'version': version}, 'contentChanges': [{'text': texts[uri]}]}})
                else:
                    client.send({'method': 'textDocument/didOpen', 'params': {'textDocument': {
                        'uri': uri, 'languageId': 'canoa', 'version': version, 'text': texts[uri]}}})
            for uri in texts:
                pull = ask('textDocument/diagnostic', {'textDocument': {'uri': uri}})
                assert [item for item in pull['result']['items'] if item['severity'] == 1] == [], pull
            ask('shutdown', None)
            client.send({'method': 'exit'})
            assert client.process.wait(timeout=5) == 0
        finally:
            client.close()
        print('LSP stdio: references, rename, semantic tokens and inlay hints passed')


def native_packages(binary):
    """The modules, the names and the members of Rust and Swift packages on the disk (editors-and-lsp, section 3.18)."""
    from bench_lsp import Client
    with tempfile.TemporaryDirectory(prefix='canoa lsp native café-') as directory:
        root = Path(directory).resolve()
        for path, text in {
            'canoa.json': '{"src":"src","targets":{"rust":{},"swift":{"module":"AppCore"}}}',
            'Cargo.toml': '[package]\nname = "app"\n\n[dependencies]\nmy-shapes = { path = "shapes" }\n',
            'shapes/Cargo.toml': '[package]\nname = "my-shapes"\n',
            'shapes/src/lib.rs': 'pub mod flat { pub struct Square; }\npub struct Circle;\nstruct Hidden;\n'
                                 'impl Circle { pub fn new() -> Self { Circle } pub fn area(&self) -> f64 { 1.0 } }\n',
            'Package.swift': '// swift-tools-version: 6.0\n',
            'Sources/Host/Clock.swift': 'public struct Clock {\n  public init() {}\n  public func now() -> Int { 1 }\n}\n',
            'src/main.cn': '',
        }.items():
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            (root / path).write_text(text, encoding='utf-8')
        uri = (root / 'src/main.cn').as_uri()
        types = ('import { Circle } from "rust:my_shapes"\nimport "swift:Host"\n'
                 'extern type Shape { rust`Circle` swift`Clock` }\n')
        client = Client(binary)
        try:
            client.send({'id': 0, 'method': 'initialize', 'params': {'rootUri': root.as_uri()}})
            assert ':' in client.wait(lambda m: m.get('id') == 0)[1]['result'][
                'capabilities']['completionProvider']['triggerCharacters']
            client.send({'method': 'initialized', 'params': {}})
            client.send({'method': 'textDocument/didOpen', 'params': {'textDocument': {
                'uri': uri, 'languageId': 'canoa', 'version': 1, 'text': ''}}})
            for version, (line, expected, absent, trigger) in enumerate([
                ('import { x } from "|"\n', {'rust:', 'swift:', 'std:json'}, {'ts:'}, '"'),
                ('import { x } from "rust:|"\n', {'my_shapes', 'crate'}, {'std:json'}, ':'),
                ('import { x } from "rust:my_shapes::|"\n', {'my_shapes::flat'}, {'crate'}, ':'),
                ('import { | } from "rust:my_shapes"\n', {'Circle', 'flat'}, {'Hidden'}, None),
                ('import "swift:|"\n', {'Host'}, {'crate'}, ':'),
                (types + 'extern fn f(shape: Shape): float { rust`shape.|` swift`1` }\n', {'area'}, {'new'}, '.'),
                (types + 'extern fn f(): Shape { rust`Circle::|` swift`Clock()` }\n', {'new'}, {'area'}, ':'),
                (types + 'extern fn f(shape: Shape): int { rust`1` swift`shape.|` }\n', {'now'}, {'init'}, '.'),
                (types + 'extern fn f(shape: Shape): int { rust`1` swift`|` }\n', {'Clock', 'shape'}, {'Circle'}, None),
                # The `use` of the text tells the module.
                (types + 'extern fn f(): float { rust`use my_shapes::{flat, Circle as Round}; let r: Round = q; r.|` swift`1` }\n',
                 {'area'}, {'new'}, '.'),
                (types + 'extern fn f(): float { rust`use other::{Circle}; let r: Circle = q; r.|` swift`1` }\n',
                 set(), {'area'}, '.'),
                # That of an inner block is not for a value from outside.
                (types + 'extern fn f(): float { rust`use other::Circle; let r: Circle = q; { use my_shapes::Circle; r.|` swift`1` }\n',
                 set(), {'area'}, '.'),
                (types + 'extern fn f(): float { rust`use my_shapes::Circle; let r: Circle = q; { use other::Circle; r.|` swift`1` }\n',
                 {'area'}, set(), '.'),
                # That of a branch is for its value.
                (types + 'extern fn f(): float { rust`let r = if k { use other::{Circle}; Circle::new() } else { panic!() }; r.|` swift`1` }\n',
                 set(), {'area'}, '.'),
                (types + 'extern fn f(): float { rust`let r = if k { use my_shapes::Circle as C; C::new() } else { panic!() }; r.|` swift`1` }\n',
                 {'area'}, set(), '.'),
                # `:` in the code of Canoa opens no list.
                ('fn f(value:|) {}\n', set(), {'int'}, ':'),
            ], 2):
                before, after = line.split('|')
                client.send({'method': 'textDocument/didChange', 'params': {
                    'textDocument': {'uri': uri, 'version': version}, 'contentChanges': [{'text': before + after}]}})
                params = {'textDocument': {'uri': uri}, 'position': {
                    'line': before.count('\n'), 'character': len(before.rsplit('\n', 1)[-1])}}
                if trigger:
                    params['context'] = {'triggerKind': 2, 'triggerCharacter': trigger}
                client.send({'id': version, 'method': 'textDocument/completion', 'params': params})
                answer = client.wait(lambda m: m.get('id') == version)[1]['result']
                found = {item['label'] for item in answer['items']}
                assert expected <= found and not absent & found, (line, sorted(found)[:40])
            # Hover and definition on written names: the comments, and the place of the name.
            sources = {
                'shapes/src/lib.rs':
                    'pub mod flat;\n/// A round one.\n#[derive(\n  Debug,\n  Clone\n)]\npub struct Circle;\nimpl Circle {\n'
                    '  /// The size.\n  #[inline]\n  pub fn area(&self) -> f64 { 1.0 }\n}\n'
                    '/* internal */\npub struct Note;\n/** In a block. */\npub extern "C" fn C() {}\n'
                    'pub fn size() {}\nmod a;\npub use a::Real as Round;\npub struct Aa;\npub struct Bb;\n',
                'shapes/src/a.rs': 'pub struct Real;\n/* no Round here */\n',
                'shapes/src/flat.rs': 'pub struct Square;\npub struct Circle;\n',
                'Sources/Host/Clock.swift':
                    '/// A watch.\npublic struct Clock {\n  /// Now.\n  @inlinable\n  public func now() -> Int { 1 }\n}\n'}
            for path, text in sources.items():
                (root / path).write_text(text, encoding='utf-8')
            lib, clock = 'shapes/src/lib.rs', 'Sources/Host/Clock.swift'
            raw = types + 'extern fn f(shape: Shape): float { rust`%s` swift`%s` }\n'
            version = 90
            # The text with `|` at the place, the parts of the hover and those that it must not have, the file and the
            # text that starts at the place of the definition.
            for text, shown, absent, file, declared in [
                ('import { C|ircle } from "rust:my_shapes"\n', ['struct Circle', 'A round one.', 'rust:my_shapes'], [],
                 lib, 'Circle;\nimpl'),
                ('import { Circle } from "rust:my_|shapes"\n', None, [], lib, 'pub mod flat;'),
                ('import { Note| } from "rust:my_shapes"\n', ['struct Note'], ['internal'], lib, 'Note;'),
                ('import { C| } from "rust:my_shapes"\n', ['fn C()', 'In a block.'], ['/'], lib, 'C() {}'),
                ('import { Round| } from "rust:my_shapes"\n', ['struct Real'], [], 'shapes/src/a.rs', 'Real;'),
                # The import that holds the place, and the entry in it.
                ('import { Circle } from "rust:my_shapes"\nimport { Cir|cle as Flat } from "rust:my_shapes::flat"\n',
                 ['rust:my_shapes::flat'], ['A round one.'], 'shapes/src/flat.rs', 'Circle;'),
                ('import { A|a as Bb, Bb as Aa } from "rust:my_shapes"\n', ['struct Aa'], [], lib, 'Aa;'),
                ('import { Aa as B|b, Bb as Aa } from "rust:my_shapes"\n', ['struct Aa'], [], lib, 'Aa;'),
                ('import { Aa as Bb, B|b as Aa } from "rust:my_shapes"\n', ['struct Bb'], [], lib, 'Bb;'),
                (raw % ('shape.ar|ea()', '1'), ['fn area(&self) -> f64', 'The size.'], [], lib, 'area('),
                (raw % ('1.0', 'shape.n|ow()'), ['func now() -> Int', 'Now.'], [], clock, 'now('),
                # The type of the package hides the protocol `Clock` that every Swift file has.
                (raw % ('1.0', 'Cl|ock()'), ['struct Clock', 'A watch.'], [], clock, 'Clock {'),
                # A parameter, a local and the parameter of a lambda.
                (raw % ('sh|ape.area()', '1'), None, [], None, None),
                (raw % ('{ let Circle = 1.0; Cir|cle }', '1'), None, [], None, None),
                *[('import { size } from "rust:my_shapes"\n' + raw % (one, '1'), None, [], None, None) for one in [
                    'Some(1.0).map(|size| si\0ze).unwrap()', 'g(|a: Vec<(f64, f64)>, (size, _)| si\0ze)',
                    '{ match x { A | B => 1 }; o.map(|size| si\0ze) }',
                    'if a > 0 { for size in 0..a { si\0ze } }', 'for (i, size) in v { si\0ze }']],
                *[('import { size } from "rust:my_shapes"\n' + raw % (one, '1'), ['fn size()'], [], lib, 'size()')
                  for one in ['a | size | b; si\0ze()', 'g(|m: Map<A, size>| si\0ze())']],
                *[(raw % ('1.0', one), None, [], None, None) for one in [
                    'a.map { min in\n m\0in + 1 }', '{ [x] min in m\0in + 1 }', '{ (min: Int) -> Int in m\0in }']],
            ]:
                mark = '\0' if '\0' in text else '|'
                before, after = text.split(mark)
                version += 1
                client.send({'method': 'textDocument/didChange', 'params': {
                    'textDocument': {'uri': uri, 'version': version}, 'contentChanges': [{'text': before + after}]}})
                params = {'textDocument': {'uri': uri}, 'position': {
                    'line': before.count('\n'), 'character': len(before.rsplit('\n', 1)[-1])}}
                answers = []
                for method in ['hover', 'definition']:
                    id = f'{method} {version}'
                    client.send({'id': id, 'method': f'textDocument/{method}', 'params': params})
                    answers.append(client.wait(lambda m: m.get('id') == id)[1]['result'])
                hover, found = answers
                assert (hover is None) == (shown is None), (text, hover)
                value = hover['contents']['value'].replace('```', '') if hover else ''
                assert all(part in value for part in shown or []), (text, hover)
                assert not any(part in value for part in absent), (text, hover)
                assert (found is None) == (file is None), (text, found)
                if file:
                    assert found[0]['uri'] == (root / file).as_uri(), (text, found)
                    start = found[0]['range']['start']
                    lines = ''.join(sources[file].splitlines(True)[start['line']:])
                    assert lines[start['character']:].startswith(declared), (text, found)
            client.send({'id': 1, 'method': 'shutdown'})
            client.wait(lambda m: m.get('id') == 1)
            client.send({'method': 'exit'})
            assert client.process.wait(timeout=5) == 0
        finally:
            client.close()
        print('LSP stdio: the names of Rust and Swift packages passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    binary = parser.parse_args().binary.resolve()
    for extension in ('cn', 'canoa'):
        scene(binary, extension)
    check(binary)
    multi_root(binary)
    lambda_types(binary)
    generic_record_types(binary)
    test_body_types(binary)
    generic_enum_types(binary)
    generic_enum_types(binary, "Result<User, string>", "Ok", with_try=True)
    result_void_types(binary)
    error_types(binary)
    generic_display_types(binary)
    names(binary)
    native_packages(binary)
