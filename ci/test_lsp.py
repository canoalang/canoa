#!/usr/bin/env python3
"""Black-box regression checks against the real Canoa stdio server."""
import argparse
from pathlib import Path
import tempfile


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
            return {item['label']: item['detail'] for item in response['result']['items']}

        assert details(2).get('name') == 'name: string', replies[2]
        assert details(2).get('age') == 'age: int', replies[2]
        assert details(10).get('name') == 'name: int', replies[10]
        assert details(11).get('name') == 'name: string', replies[11]
        assert details(12).get('changed') == 'changed: bool', replies[12]
        assert details(13).get('saved') == 'saved: bool', replies[13]
        assert details(3).get('outer') == 'outer: string', replies[3]
        assert details(4).get('outer') == 'outer: int', replies[4]
        assert details(5).get('changed') == 'changed: int', replies[5]
        assert details(6).get('changed') == 'changed: int', replies[6]
        assert replies[7]['error']['code'] == -32602
        assert replies[8]['error']['code'] == -32601
        assert replies[9]['result'] is None
        assert replies[14].get('result') is None or replies[14].get('error', {}).get('code') == -32602
        assert any(message.get('method') == 'textDocument/publishDiagnostics' for message in notifications)
        print('LSP stdio: imported record types, shadowing, unsaved versions, UTF-16 and lifecycle passed')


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
        for identifier, expected in [(2, 'local: int'), (3, 'local: string')]:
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
        assert outside.get('result') == 'result: int', replies[3]
        assert outside.get('counter') == 'counter: int', replies[3]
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
        assert details[2].get('name') == 'name: string', replies[2]
        assert details[2].get('age') == 'age: int', replies[2]
        assert 'Box' in details[3].get('wrapped', '') and 'User' in details[3]['wrapped'], replies[3]
        assert details[4].get('name') == 'name: int', replies[4]
        assert details[5].get('name') == 'name: string', replies[5]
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
        assert first.get('name') == 'name: string', replies[2]
        assert second.get('count') == 'count: int', replies[3]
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
        assert details[2].get('name') == 'name: string', replies[2]
        assert details[2].get('age') == 'age: int', replies[2]
        assert details[3].get('value') == 'value: User', replies[3]
        assert details[4].get('name') == 'name: int', replies[4]
        assert details[5].get('name') == 'name: string', replies[5]
        if with_try:
            for identifier, expected in [(7, 'string'), (8, 'int'), (9, 'string')]:
                fields = {item['label']: item.get('detail', '')
                          for item in replies[identifier]['result']['items']}
                assert fields.get('name') == f'name: {expected}', replies[identifier]
                assert fields.get('age') == 'age: int', replies[identifier]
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
        assert fields.get('error') == 'error: string', replies[3]
        signatures = replies[4]['result']['signatures']
        assert signatures and all(not item['parameters'] for item in signatures), replies[4]
        assert all('value: void' not in item['label'] for item in signatures), replies[4]
        print('LSP stdio: void Result hides payload fields and has a zero-argument Ok constructor')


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
            assert fields['name']['detail'] == 'name: string', replies[identifier]
            assert fields['message']['detail'] == 'message: string', replies[identifier]
            assert fields['name']['kind'] == fields['message']['kind'] == 10, replies[identifier]
            assert 'stack' not in fields and 'cause' not in fields, replies[identifier]
        for identifier, expected in [(3, 'int'), (5, 'bool')]:
            fields = {item['label']: item for item in replies[identifier]['result']['items']}
            assert fields['message']['detail'] == f'message: {expected}', replies[identifier]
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
            assert fields.get('count') == 'fn count(): int', replies[identifier]
        for identifier, kind in [(3, 'string'), (5, 'int')]:
            fields = {item['label']: item.get('detail', '') for item in replies[identifier]['result']['items']}
            assert fields.get('name') == 'name: ' + kind, replies[identifier]
        for identifier, expected in [(8, 'char'), (9, 'string')]:
            fields = {item['label']: item.get('detail', '') for item in replies[identifier]['result']['items']}
            assert fields.get('letter') == 'letter: ' + expected, replies[identifier]
        signatures = replies[4]['result']['signatures']
        assert signatures and all('value: string?' in item['label']
                                  and item['label'].endswith(': string')
                                  for item in signatures), replies[4]
        print('LSP stdio: generic Display results, optional arguments and nested dependency types passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    binary = parser.parse_args().binary.resolve()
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
