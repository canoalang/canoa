"""The smallest client of `tsc --api`: the two wire forms, hover and completion at a UTF-16 position."""
import json
import subprocess


class Engine:
    def __init__(self, tsc, root):
        self.child = subprocess.Popen([tsc, '--api', '--async', '--cwd', root], stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.next = 0
        first = self.call('initialize', {})
        # 7.1 renamed the first field of the handshake, gave the first snapshot a method of its own,
        # names a project by a handle, and names a symbol by a reference.
        self.wire = '7.0' if 'useCaseSensitiveFileNames' in first else '7.1'
        self.open = [f'{root}/.canoa/check/ts/tsconfig.json']
        opened = self.call('updateSnapshot' if self.wire == '7.0' else 'createSnapshot', {'openProjects': self.open})
        project = opened['projects'][0]
        self.project = project.get('handle', project['id'])
        self.snapshot = opened['snapshot']

    def call(self, method, params):
        self.next += 1
        body = json.dumps({'jsonrpc': '2.0', 'id': self.next, 'method': method, 'params': params}).encode()
        self.child.stdin.write(b'Content-Length: %d\r\n\r\n' % len(body) + body)
        self.child.stdin.flush()
        while True:
            size = None
            while line := self.child.stdout.readline().strip():
                name, value = line.split(b':', 1)
                if name.lower() == b'content-length':
                    size = int(value)
            if size is None:
                raise EOFError(f'{method}: the engine stopped')
            answer = json.loads(self.child.stdout.read(size))
            if answer.get('id') == self.next:
                if 'error' in answer:
                    raise ValueError(f'{method}: {answer["error"]}')
                return answer['result']

    def ask(self, method, **params):
        return self.call(method, {'snapshot': self.snapshot, 'project': self.project, **params})

    def reference(self, symbol):
        return symbol['id'] if self.wire == '7.0' else symbol['reference']

    def hover(self, file, position):
        symbol = self.ask('getSymbolAtPosition', file=file, position=position)
        if symbol and symbol['flags'] & 2097152:  # Alias
            symbol = self.ask('getAliasedSymbol', symbol=self.reference(symbol))
        type_ = self.ask('getTypeAtPosition', file=file, position=position)
        text = self.ask('typeToString', type=type_['id'], flags=1)
        doc = self.ask('getDocumentationComment', symbol=self.reference(symbol)) if symbol else ''
        return {'name': symbol and symbol['name'], 'type': text, 'doc': doc}

    def completion(self, file, position):
        return self.ask('getCompletionsAtPosition', file=file, position=position, triggerCharacter='.')

    def changed(self, file, text):
        old = self.snapshot
        if self.wire == '7.0':
            new = self.call('updateSnapshot', {'fileChanges': {'changed': [file]}})
        else:
            # Without `openProjects` the project stays dirty and answers from the old text.
            changes = {'openProjects': self.open, 'fileSystem': {'kind': 'layer', 'files': {file: text}}}
            new = self.call('updateSnapshot', {'snapshot': old, 'changes': changes})
        self.snapshot = new['snapshot']
        self.call('release', {'snapshot': old})

    def stop(self):
        self.child.stdin.close()
        self.child.wait(5)
