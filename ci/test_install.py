#!/usr/bin/env python3
"""Verify `canoa install`, `add` and `remove` (TOOL14) against a registry on this computer."""
import base64
from contextlib import contextmanager
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading

BINARY = Path(sys.argv[1]).resolve()
LOCKS = ['package-lock.json', 'bun.lock', 'pnpm-lock.yaml']


def archive(package, files, links=()):
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode='w:gz') as tar:
        for path, text in {'package/package.json': json.dumps(package), **files}.items():
            info = tarfile.TarInfo(path)
            info.size = len(text.encode())
            tar.addfile(info, io.BytesIO(text.encode()))
        for path, target in links:
            info = tarfile.TarInfo(path)
            info.type, info.linkname = tarfile.SYMTYPE, target
            tar.addfile(info)
    return out.getvalue()


def address(name, version='1.0.0'):
    return f'/{name}/-/{name.split("/")[-1]}-{version}.tgz'


def sha512(data):
    return 'sha512-' + base64.b64encode(hashlib.sha512(data).digest()).decode()


class Registry:
    """The packages, what each address answers, and the requests that came."""

    def __init__(self, token=None):
        self.packages, self.archives, self.requests, self.failures = {}, {}, [], {}
        self.redirects, self.token = {}, token
        registry = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = 'HTTP/1.1'

            def do_GET(self):
                registry.answer(self)

            def log_message(self, *_):
                pass

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        self.server.handle_error = lambda *_: None  # The program can close a connection early.
        self.server.daemon_threads = True
        self.url = f'http://127.0.0.1:{self.server.server_port}/'
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def add(self, name, version, files=None, links=(), time=None, **fields):
        package = {'name': name, 'version': version, **fields}
        files = {f'package/{path}': text for path, text in (files or {'index.js': ''}).items()}
        files = {path.replace('package/!', ''): text for path, text in files.items()}
        data = archive(package, files, links)
        path = address(name, version)
        self.archives[path] = data
        document = self.packages.setdefault(name, {'name': name, 'versions': {}, 'dist-tags': {}, 'time': {}})
        place = {'tarball': self.url[:-1] + path, 'integrity': sha512(data)}
        document['versions'][version] = {**package, 'dist': place}
        if '-' not in version:
            document['dist-tags']['latest'] = version
        document['time'][version] = time or '2020-01-01T00:00:00.000Z'

    def answer(self, request):
        path = request.path.replace('%2f', '/')
        self.requests.append((path, request.headers.get('authorization')))
        status, body, headers = 404, b'{}', {}
        if self.failures.get(path, 0) > 0:
            self.failures[path] -= 1
            status = 503
        elif self.token and request.headers.get('authorization') != f'Bearer {self.token}':
            status = 401
        elif path in self.redirects:
            status, headers = 302, {'location': self.redirects[path]}
        elif path in self.archives:
            status, body = 200, self.archives[path]
        elif path[1:] in self.packages:
            document = dict(self.packages[path[1:]])
            if 'install-v1' in request.headers.get('accept', ''):
                document.pop('time')
                if 'versions' in document:
                    document['versions'] = {version: {key: value for key, value in fields.items() if key != 'libc'}
                                            for version, fields in document['versions'].items()}
            status, body = 200, json.dumps(document).encode()
        else:
            name, _, version = path[1:].rpartition('/')
            found = self.packages.get(name, {}).get('versions', {}).get(version)
            if found:
                status, body = 200, json.dumps(found).encode()
        request.send_response(status)
        for key, value in {'content-length': str(len(body)), **headers}.items():
            request.send_header(key, value)
        request.end_headers()
        request.wfile.write(body)


class Project:
    def __init__(self, root, registry, npmrc=''):
        self.root, self.registry = root, registry
        root.mkdir(parents=True, exist_ok=True)
        self.user = root.parent / (root.name + '.npmrc')
        self.user.write_text(f'registry={registry.url}\n{npmrc}', encoding='utf-8')

    def write(self, **files):
        for name, value in files.items():
            path = self.path(name.replace('__', '/').replace('_', '.'))
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(value if isinstance(value, str) else json.dumps(value, indent=2) + '\n', encoding='utf-8')
        return self

    def path(self, name):
        return self.root / name

    def json(self, name):
        return json.loads(self.path(name).read_text(encoding='utf-8'))

    def run(self, *arguments, status=0, cwd=None):
        self.registry.requests.clear()
        environment = {key: value for key, value in os.environ.items() if 'proxy' not in key.lower()}
        environment.update(NPM_CONFIG_USERCONFIG=str(self.user), NPM_CONFIG_REGISTRY='')
        done = subprocess.run([str(BINARY), *arguments], cwd=cwd or self.root, env=environment, capture_output=True,
                              text=True, encoding='utf-8', timeout=60)
        assert done.returncode in (status if isinstance(status, tuple) else (status,)), (arguments, done.returncode, done.stdout, done.stderr)
        return done.stderr + done.stdout

    def fails(self, *arguments, says, cwd=None):
        """The command fails, says why, and changes no file."""
        before = self.files()
        text = self.run(*arguments, status=2, cwd=cwd)
        assert says in text, (says, text)
        assert self.files() == before, (arguments, sorted(before.items() ^ self.files().items()))

    def files(self):
        return {str(path.relative_to(self.root)): path.read_bytes() for path in self.root.rglob('*')
                if path.is_file() and '.canoa' not in path.parts}

    def installed(self):
        """The folder and the version of every package."""
        found = {}
        for path in self.root.glob('node_modules/**/package.json'):
            folder = path.parent.relative_to(self.root).as_posix()
            if '.canoa' not in path.parts:
                found[folder.replace('node_modules/', '')] = json.loads(path.read_text())['version']
        return found


@contextmanager
def case(name):
    with tempfile.TemporaryDirectory(prefix='canoa-install-') as folder:
        yield Path(folder).resolve()
    print(f'ok {name}')


def words(registry):
    registry.add('words', '1.2.0', {
        'canoa.json': json.dumps({'name': 'words', 'src': 'src', 'targets': {'ts': {'out': 'dist', 'platform': 'node'}}}),
        'src/count.cn': 'export fn count(text: string): int {\n  return text.split(" ").length\n}\n',
    })


def canoa_package(registry):
    words(registry)
    with case('a Canoa package from the registry') as folder:
        project = Project(folder / 'app', registry).write(canoa_json={
            'name': 'app', 'src': 'src', 'targets': {'ts': {'out': 'dist', 'platform': 'node'}}})
        project.write(src__main_cn='import { count } from "words/count"\n\nexport fn two(): int {\n  return count("a b")\n}\n')
        text = project.run('add', 'words')
        assert '+ words 1.2.0' in text and '1 package installed' in text, text
        assert project.json('package.json') == {'private': True, 'dependencies': {'words': '^1.2.0'}}
        assert project.json('canoa.json')['dependencies'] == {'words': './node_modules/words'}
        lock = project.json('package-lock.json')
        assert lock['lockfileVersion'] == 3 and lock['packages']['node_modules/words']['version'] == '1.2.0', lock
        before = project.files()
        assert 'no change' in project.run('install', cwd=project.path('src'))
        assert registry.requests == [] and project.files() == before
        project.run('check')
        # The entry goes away also when nothing is installed.
        shutil.rmtree(project.path('node_modules'))
        project.run('remove', 'words')
        assert 'dependencies' not in project.json('canoa.json') and project.json('package.json') == {'private': True}
        assert project.installed() == {}


def versions(registry):
    registry.add('base', '1.0.0')
    registry.add('base', '1.4.0')
    registry.add('base', '2.0.0')
    registry.add('base', '3.0.0-beta.1')
    registry.packages['base']['dist-tags']['next'] = '3.0.0-beta.1'
    registry.add('old', '1.0.0', dependencies={'base': '^1.0.0'})
    registry.add('new', '1.0.0', dependencies={'base': '^2.0.0'})
    registry.add('@acme/ui', '0.3.1', peerDependencies={'base': '1 || 2'})
    with case('ranges, tags, aliases, scopes and two versions of a package') as folder:
        project = Project(folder / 'app', registry).write(package_json={'name': 'app'})
        project.run('install', 'base@^1.0.0', 'new', 'old', '@acme/ui', 'beta@npm:base@next')
        assert project.json('package.json')['dependencies'] == {
            '@acme/ui': '^0.3.1', 'base': '^1.0.0', 'beta': 'npm:base@^3.0.0-beta.1', 'new': '^1.0.0', 'old': '^1.0.0'}
        assert project.installed() == {'base': '1.4.0', 'new': '1.0.0', 'new/base': '2.0.0', 'old': '1.0.0',
                                       '@acme/ui': '0.3.1', 'beta': '3.0.0-beta.1'}, project.installed()
        project.run('install', 'old', '--dev')
        package = project.json('package.json')
        assert package['devDependencies'] == {'old': '^1.0.0'} and 'old' not in package['dependencies']
        project.run('add', 'base@2')
        assert project.installed()['base'] == '2.0.0' and project.installed()['old/base'] == '1.4.0'
        assert 'new/base' not in project.installed()
        project.fails('add', 'base@^9', says='base')
        project.fails('add', 'nothing-here', says='The registry has no package `nothing-here`')
        project.fails('add', '../evil', says='no package of a registry')
        project.fails('remove', 'nothing-here', says='no dependency')


def frozen(registry):
    with case('--frozen-lockfile') as folder:
        project = Project(folder / 'app', registry).write(package_json={'dependencies': {'old': '1'}})
        project.fails('install', '--frozen-lockfile', says='the project has none')
        project.run('install')
        project.run('install', '--frozen-lockfile')
        project.write(package_json={'dependencies': {'old': '1', 'new': '1'}})
        project.fails('install', '--frozen-lockfile', says='is not up to date')


def platforms(registry):
    registry.add('for-here', '1.0.0', optionalDependencies={'mac': '1', 'gone': '1', 'glibc': '1', 'musl': '1', 'any': '1'})
    registry.add('mac', '1.0.0', os=['no-system'])
    registry.add('glibc', '1.0.0', os=['linux'], libc=['glibc'])
    registry.add('musl', '1.0.0', os=['linux'], libc=['musl'])
    registry.add('any', '1.0.0')
    registry.add('only-mac', '1.0.0', os=['no-system'])
    with case('optional packages and packages for other systems') as folder:
        project = Project(folder / 'app', registry).write(package_json={'dependencies': {'for-here': '1'}})
        project.run('install')
        found = set(project.installed())
        assert {'for-here', 'any'} <= found and not {'mac', 'gone'} & found, found
        if sys.platform == 'linux':
            assert len({'glibc', 'musl'} & found) == 1, found
        lock = project.json('package-lock.json')['packages']
        assert lock['node_modules/mac']['optional'] and lock['node_modules/musl']['libc'] == ['musl'], lock
        project.fails('add', 'only-mac', says='does not run on')


def damaged(registry):
    registry.add('changed', '1.0.0')
    registry.archives[address('changed')] = archive({'name': 'changed', 'version': '1.0.0'}, {'package/evil.js': ''})
    registry.add('upwards', '1.0.0', {'../../evil.js': 'evil'})
    registry.add('absolute', '1.0.0', {'!/tmp/evil.js': 'evil'})
    registry.add('linked', '1.0.0', links=[('package/out', '../../..')], files={'index.js': '', 'out/evil.js': 'evil'})
    registry.add('named', '1.0.0', dependencies={'../../evil': '1'})
    registry.add('cut', '1.0.0')
    registry.archives[address('cut')] = registry.archives[address('cut')][:-20]
    registry.packages['cut']['versions']['1.0.0']['dist']['integrity'] = sha512(registry.archives[address('cut')])
    with case('damaged and hostile packages') as folder:
        project = Project(folder / 'app', registry).write(package_json={'dependencies': {'old': '1'}})
        project.run('install')
        project.fails('add', 'changed', says='another content than expected')
        project.fails('add', 'cut', says='damaged')
        project.fails('add', 'named', says='no package name')
        for name in ['upwards', 'absolute', 'linked']:
            # Refused, or installed inside of its folder: both are right.
            project.run('add', name, status=(0, 2))
            inside = project.path('node_modules') / name
            assert all(path.is_relative_to(inside) for path in folder.rglob('evil.js')), name
        assert not Path('/tmp/evil.js').exists()


def private(registry):
    other = Registry()
    secret = Registry(token='s3cret')
    secret.add('@acme/lib', '1.0.0', dependencies={'any': '1'})
    secret.add('@acme/far', '1.0.0')
    secret.add('@acme/moved', '1.0.0')
    for name in ['far', 'moved']:
        path = address(f'@acme/{name}')
        other.archives[path] = secret.archives[path]
    secret.packages['@acme/far']['versions']['1.0.0']['dist']['tarball'] = other.url[:-1] + address('@acme/far')
    secret.redirects[address('@acme/moved')] = other.url[:-1] + address('@acme/moved')
    with case('a private registry, and its token goes nowhere else') as folder:
        host = secret.url.removeprefix('http:')
        project = Project(folder / 'app', registry, f'@acme:registry={secret.url}\n{host}:_authToken=s3cret\n')
        project.write(package_json={})
        project.run('add', '@acme/lib', '@acme/far', '@acme/moved')
        assert set(project.installed()) == {'@acme/lib', '@acme/far', '@acme/moved', 'any'}
        assert all(token is None for _, token in registry.requests + other.requests) and other.requests
        assert all(token == 'Bearer s3cret' for _, token in secret.requests)
        project.user.write_text(f'registry={registry.url}\n@acme:registry={secret.url}\n{host}:_authToken=wrong\n')
        project.fails('add', '@acme/lib@1.0.0', says='Check the token')
        assert 'wrong' not in project.run('add', '@acme/lib@1.0.0', status=2)


def refused(registry):
    with case('more than one lockfile, unknown ones, and workspaces') as folder:
        project = Project(folder / 'two', registry).write(package_json={})
        for names, says in [(['package-lock.json', 'bun.lock'], 'more than one lockfile: package-lock.json, bun.lock'),
                            (['pnpm-lock.yaml', 'yarn.lock'], 'more than one lockfile'), (['yarn.lock'], 'does not know yarn.lock'),
                            (['bun.lockb'], '--save-text-lockfile'), (['npm-shrinkwrap.json'], 'does not know npm-shrinkwrap.json')]:
            for name in names:
                project.path(name).write_text('{}')
            project.fails('add', 'any', says=says)
            for name in names:
                project.path(name).unlink()
        project.write(package_json={'packageManager': 'pnpm@11.0.0'}).fails('add', 'any', says='Run `pnpm install` one time')
        project.write(package_json={'workspaces': ['a']}).fails('install', says='workspaces')
        project.write(package_json={'dependencies': {'x': 'file:../x'}}).fails('install', says='x')
        (folder / 'package.json').write_text('{"workspaces":["packages/*"]}')
        member = Project(folder / 'packages/a', registry).write(package_json={})
        member.fails('add', 'any', says='belongs to the workspace')
        Project(folder / 'other/a', registry).write(package_json={}).run('add', 'any')
        empty = Project(folder / 'packages/b/c', registry)
        empty.fails('add', 'any', says='workspace')
    with case('no project') as folder:
        Project(folder / 'app', registry).fails('install', says='No canoa.json and no package.json')


BUN = '''{
  "lockfileVersion": 1,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "app",
      "dependencies": {
        "old": "^1.0.0",
      },
    },
  },
  "packages": {
    "base": ["base@1.0.0", "URL/base/-/base-1.0.0.tgz", {}, "HASH base 1.0.0"],

    "old": ["old@1.0.0", "URL/old/-/old-1.0.0.tgz", { "dependencies": { "base": "^1.0.0" } }, "HASH old 1.0.0"],
  }
}
'''
PNPM = '''lockfileVersion: '9.0'

settings:
  autoInstallPeers: true
  excludeLinksFromLockfile: false

importers:

  .:
    dependencies:
      old:
        specifier: ^1.0.0
        version: 1.0.0

packages:

  base@1.0.0:
    resolution: {integrity: HASH base 1.0.0}

  old@1.0.0:
    resolution: {integrity: HASH old 1.0.0}

snapshots:

  base@1.0.0: {}

  old@1.0.0:
    dependencies:
      base: 1.0.0
'''


def locked(folder, registry, name):
    """A project with the package `old` and a lockfile of this name. npm has none yet."""
    project = Project(folder / name, registry)
    project.write(package_json={'name': 'app', 'dependencies': {'old': '^1.0.0'}})
    text = {'bun.lock': BUN, 'pnpm-lock.yaml': PNPM}.get(name, '').replace('URL/', registry.url)
    for package in ['base', 'old']:
        text = text.replace(f'HASH {package} 1.0.0', sha512(registry.archives[address(package)]))
    if text:
        project.path(name).write_text(text, encoding='utf-8')
    return project, text


def lockfiles(registry):
    for name in LOCKS[1:]:
        with case(f'a project keeps {name}') as folder:
            project, text = locked(folder, registry, name)
            project.run('install', '--frozen-lockfile')
            # The lockfile wins over the newer 1.4.0.
            assert project.installed() == {'base': '1.0.0', 'old': '1.0.0'}
            project.run('add', 'new')
            assert project.installed() == {'base': '1.0.0', 'old': '1.0.0', 'new': '1.0.0', 'new/base': '2.0.0'}
            assert [lock for lock in LOCKS if project.path(lock).exists()] == [name]
            project.run('install', '--frozen-lockfile')
            project.run('remove', 'new')
            assert project.path(name).read_text(encoding='utf-8') == text


def peers(registry):
    for version in ['1.0.0', '1.5.0', '2.0.0']:
        registry.add('host', version)
    registry.add('plugin', '1.0.0', peerDependencies={'host': '^1.0.0'})
    registry.add('user', '1.0.0', dependencies={'host': '^2.0.0'})
    with case('peer dependencies') as folder:
        for name in LOCKS:
            project, _ = locked(folder, registry, name)
            project.run('add', 'user')
            assert project.installed()['host'] == '2.0.0'
            # The package for the plugin takes the place next to it.
            project.run('add', 'plugin')
            found = project.installed()
            assert found['host'] == '1.5.0' and found['user/host'] == '2.0.0', (name, found)
            project.run('install', '--frozen-lockfile')
            assert registry.requests == []
            # Without a wish for a version, the plugin says which one is right.
            project.run('add', 'host')
            assert project.json('package.json')['dependencies']['host'] == '^1.5.0'
            if name == 'package-lock.json':
                project.fails('add', 'host@2', says='npm takes no such pair')
                project.write(_npmrc='legacy-peer-deps=true\n')
            text = project.run('add', 'host@2')
            assert 'plugin wants `host` ^1.0.0, and the version here is 2.0.0' in text, text
            assert project.installed()['host'] == '2.0.0'


def inside(registry):
    # Only the lockfile of bun names these, so only it needs them in the registry.
    registry.add('in', '1.0.0', dependencies={'deep': '1', 'deeper': '1'})
    registry.add('deep', '1.0.0', dependencies={'low': '1'})
    registry.add('low', '1.0.0')
    registry.add('deeper', '1.0.0')
    registry.add('box', '1.0.0', {
        'node_modules/in/package.json': '{"name":"in","version":"1.0.0","dependencies":{"deep":"1","deeper":"1"}}',
        'node_modules/deep/package.json': '{"name":"deep","version":"1.0.0","dependencies":{"low":"1"}}',
        'node_modules/low/package.json': '{"name":"low","version":"1.0.0"}',
        'node_modules/in/node_modules/deeper/package.json': '{"name":"deeper","version":"1.0.0"}',
    }, dependencies={'in': '1'}, bundleDependencies=['in'])
    with case('packages in the archive of a package') as folder:
        for name in LOCKS:
            project, _ = locked(folder, registry, name)
            project.write(package_json={'name': 'app', 'dependencies': {'old': '^1.0.0'}, 'bundleDependencies': ['old']})
            project.run('add', 'box')
            assert project.installed()['old'] == '1.0.0'
            project.run('add', 'any')
            # bun gives `deeper` the higher place, where `in` finds it too.
            assert set(project.installed()) - {'box/deeper'} == {
                'old', 'any', 'base', 'box', 'box/in', 'box/deep', 'box/low', 'box/in/deeper',
            }, (name, project.installed())


def traps(registry):
    registry.add('endless', '1.0.0', {
        'node_modules/b/package.json': json.dumps({'name': 'b', 'dependencies': {'../../b': '1', '../.././b': '1', '.././../b': '1'}}),
    }, dependencies={'b': '1'}, bundleDependencies=['b'])
    registry.add('b', '1.0.0')
    registry.add('named', '1.0.0', {'canoa.json': '{"name":"x\\u001b[31m"}'})
    registry.add('lines', '1.0.0', {'cli.js': '#!/usr/bin/env node\r\n1\r\n'}, bin='cli.js')
    with case('links out of the project, and texts for the terminal') as folder:
        project = Project(folder / 'app', registry).write(package_json={}, canoa_json={'name': 'app'})
        text = project.run('add', 'named', 'lines')
        assert '\x1b' not in text and 'cannot import it' in text, text
        assert project.path('node_modules/lines/cli.js').read_bytes() == b'#!/usr/bin/env node\n1\r\n'
        project.run('add', 'endless')
        assert 'no change' in project.run('install')
        if os.name != 'nt':
            outside = folder / 'outside'
            (outside / 'new').mkdir(parents=True)
            for path in ['mine', 'new/mine']:
                (outside / path).write_text('')
            for name in ['.bin', '.canoa']:
                shutil.rmtree(project.path('node_modules') / name)
            for link in ['.bin', '.canoa', 'lines/node_modules']:
                project.path('node_modules').joinpath(link).symlink_to(outside)
            project.path('package.json').rename(outside / 'package.json')
            project.path('package.json').symlink_to(outside / 'package.json')
            project.run('add', 'any')
            assert (outside / 'mine').exists() and (outside / 'new/mine').exists()
            assert project.path('package.json').is_symlink() and 'any' in project.json('package.json')['dependencies']


def together(registry):
    with case('two runs at the same time') as folder:
        project = Project(folder / 'app', registry).write(package_json={})
        environment = {**os.environ, 'NPM_CONFIG_USERCONFIG': str(project.user)}
        runs = [subprocess.Popen([str(BINARY), 'add', name], cwd=project.root, env=environment, text=True,
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT) for name in ['any', 'old', 'new']]
        done = [(run.communicate(timeout=60)[0], run.returncode) for run in runs]
        assert any(code == 0 for _, code in done), done
        assert all(code == 0 or 'at the same time' in text for text, code in done), done
        project.run('install', '--frozen-lockfile')
        named = project.json('package.json')['dependencies']
        assert len(named) == sum(code == 0 for _, code in done) and set(named) <= set(project.installed()), (named, done)


def folders(registry):
    registry.add('tool', '1.0.0', {'cli.js': '#!/usr/bin/env node\nconsole.log("tool")\n'}, bin={'tool': 'cli.js', '../up': 'cli.js'},
                 scripts={'postinstall': 'node -e "require(\'fs\').writeFileSync(\'ran\', \'\')"'})
    registry.packages['canoa'] = {'name': 'canoa', 'time': {}}
    with case('commands, scripts, links of pnpm, and packages that nobody needs') as folder:
        project = Project(folder / 'app', registry).write(package_json={'dependencies': {'tool': '1'}, 'devDependencies': {'canoa': '0.1.0'}})
        text = project.run('install')
        assert 'runs no script' in text and 'tool@1.0.0' in text and 'no version of `canoa`' in text, text
        assert not list(folder.rglob('ran'))
        names = {path.name for path in project.path('node_modules/.bin').iterdir()}
        # As in npm, only the last part of the name of a command counts.
        assert names == ({'tool', 'tool.cmd', 'up', 'up.cmd'} if os.name == 'nt' else {'tool', 'up'}), names
        project.run('install', '--frozen-lockfile')
        assert registry.requests == []
        outside = folder / 'outside'
        outside.mkdir()
        (outside / 'package.json').write_text('{"name":"any","version":"1.0.0"}')
        extra = project.path('node_modules/extra')
        extra.mkdir()
        (extra / 'package.json').write_text('{"name":"extra","version":"1.0.0"}')
        if os.name != 'nt':
            project.path('node_modules/any').symlink_to(outside)
            project.path('node_modules/@acme').symlink_to(outside)
        project.run('add', 'any', '@acme/ui', 'base@2')
        assert set(project.installed()) == {'any', 'tool', '@acme/ui', 'base'}
        assert [path.name for path in outside.iterdir()] == ['package.json']
        project.run('remove', 'tool')
        assert not project.path('node_modules/.bin').exists()


def network(registry):
    registry.add('busy', '1.0.0')
    registry.add('young', '1.0.0')
    registry.add('young', '1.1.0', time='2999-01-01T00:00:00.000Z')
    with case('a busy registry, no registry, and young versions') as folder:
        project = Project(folder / 'app', registry).write(package_json={})
        registry.failures.update({'/busy': 1, address('busy'): 1})
        project.run('add', 'busy')
        registry.failures['/busy'] = 9
        project.fails('add', 'busy', says='503')
        registry.failures.clear()
        project.write(_npmrc='min-release-age=7\n')
        project.run('add', 'young')
        assert project.installed()['young'] == '1.0.0'
        # pnpm wants one day when the project says nothing.
        project, _ = locked(folder, registry, 'pnpm-lock.yaml')
        project.run('add', 'young')
        assert project.installed()['young'] == '1.0.0'
        project.path('pnpm-workspace.yaml').write_text('minimumReleaseAge: 0\n')
        project.run('add', 'young')
        assert project.installed()['young'] == '1.1.0'
        project = Project(folder / 'app', registry)
        project.write(_npmrc='registry=http://127.0.0.1:9/\n')
        project.fails('add', 'any', says='127.0.0.1:9')
    with case('the JSON form') as folder:
        project = Project(folder / 'app', registry).write(package_json={})
        rows = [json.loads(line) for line in project.run('add', 'any', '--message-format', 'json').splitlines()]
        assert rows[-1]['type'] == 'summary' and rows[-1]['command'] == 'install' and rows[-1]['written'] == 1, rows


def main():
    registry = Registry()
    for check in [canoa_package, versions, frozen, platforms, damaged, private, refused, lockfiles, peers, inside, traps, together, folders, network]:
        check(registry)


if __name__ == '__main__':
    main()
