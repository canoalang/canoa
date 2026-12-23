#!/usr/bin/env python3
"""Rehearse the release of npm-and-vite.md, section 4.4, without a publication.

  rehearse.py pack <folder> --version <v> --binary <platform>=<file>...   steps 2 and 5: every tarball, and SHA256SUMS;
      step 8: the archives of the GitHub Release in <folder>/release, with their SHA256SUMS. With --public, npm can
      publish the tarballs.
  rehearse.py install <folder>                                            steps 4 and 6: on the machine of one platform
"""
import argparse
import base64
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import threading
from urllib.parse import unquote
import zipfile

from prepare import LICENSES, prepare

SUMS = 'SHA256SUMS'


def run(command, cwd, environment=None, status=0):
    # `which` gives `npm.cmd` on Windows.
    print('+', *command, flush=True)
    result = subprocess.run([shutil.which(command[0]) or command[0], *command[1:]], cwd=cwd, env=environment,
                            stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding='utf-8', timeout=300)
    print(result.stdout + result.stderr, end='', flush=True)
    assert result.returncode == status, f'the status is {result.returncode}, not {status}'
    return result


def checksum(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_sums(folder, files):
    (folder / SUMS).write_text(''.join(f'{checksum(path)}  {path.name}\n' for path in files), newline='\n')


def archives(folder, staged, version):
    """The archive of each executable for a machine without Node, with the license files."""
    folder.mkdir()
    for package in sorted(staged.glob('cli-*')):
        platform = package.name.removeprefix('cli-')
        names = ['canoa.exe' if platform.startswith('win32-') else 'canoa', *LICENSES]
        base = folder / f'canoa-{version}-{platform}'
        if platform.startswith('win32-'):
            with zipfile.ZipFile(f'{base}.zip', 'w', zipfile.ZIP_DEFLATED) as archive:
                for name in names:
                    archive.write(package / name, name)
        else:
            with tarfile.open(f'{base}.tar.gz', 'w:gz') as archive:
                for name in names:
                    info = archive.gettarinfo(package / name, name)
                    info.uid = info.gid = 0
                    info.uname = info.gname = ''
                    info.mode = 0o755 if name == 'canoa' else 0o644
                    with open(package / name, 'rb') as file:
                        archive.addfile(info, file)
    write_sums(folder, sorted(folder.iterdir()))


def pack(folder, version, binaries, public=False):
    folder.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix='canoa-pack-') as temporary:
        staged = Path(temporary) / 'npm'
        prepare(staged, version, binaries, public)
        for package in sorted(staged.iterdir()):
            run(['npm', 'pack', '--ignore-scripts', '--pack-destination', str(folder.resolve())], package)
        archives(folder / 'release', staged, version)
    tarballs = sorted(folder.glob('*.tgz'))
    assert len(tarballs) == len(binaries) + 2, tarballs
    for path in tarballs:
        with tarfile.open(path) as archive:
            modes = {member.name.removeprefix('package/'): member.mode & 0o777 for member in archive if member.isfile()}
            meta = json.load(archive.extractfile('package/package.json'))
        assert meta['version'] == version and 'scripts' not in meta, path.name
        assert ('private' in meta) != public and meta['repository']['url'].endswith('/canoalang/canoa.git'), path.name
        if meta['name'].startswith('@canoa/cli-'):
            assert set(modes) == {'package.json', *meta['files']} and modes[meta['files'][0]] == 0o755, (path.name, modes)
        else:
            assert 'README.md' in modes and all(name.startswith(
                ('bin/', 'lib/', 'package.json', 'README.md', 'LICENSE-')) for name in modes), (path.name, modes)
        assert {'LICENSE-APACHE', 'LICENSE-MIT'} <= set(modes) and meta['license'] == 'MIT OR Apache-2.0', path.name
    write_sums(folder, tarballs)
    print(f'PASS: {len(tarballs)} tarballs of {version}')


def registry(tarballs):
    """A registry on 127.0.0.1 that has only these tarballs."""
    packages, files = {}, {}
    for path in tarballs:
        with tarfile.open(path) as archive:
            meta = json.load(archive.extractfile('package/package.json'))
        packages[meta['name']], files[path.name] = meta, path.read_bytes()

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            name = unquote(self.path.split('?')[0]).removeprefix('/')
            if name in files:
                kind, body = 'application/octet-stream', files[name]
            elif name in packages:
                meta = packages[name]
                file = next(path.name for path in tarballs if path.name.startswith(
                    name.replace('@', '').replace('/', '-') + '-' + meta['version']))
                digest = base64.b64encode(hashlib.sha512(files[file]).digest()).decode()
                dist = {'tarball': f'http://127.0.0.1:{self.server.server_port}/{file}', 'integrity': f'sha512-{digest}'}
                kind, body = 'application/json', json.dumps({
                    'name': name, 'dist-tags': {'latest': meta['version']},
                    'versions': {meta['version']: {**meta, 'dist': dist}}}).encode()
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header('content-type', kind)
            self.send_header('content-length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, packages


def install(folder):
    sums = dict(reversed(line.split('  ')) for line in (folder / SUMS).read_text().splitlines())
    tarballs = sorted(folder.glob('*.tgz'))
    assert sums == {path.name: checksum(path) for path in tarballs}, 'a tarball differs from SHA256SUMS'
    server, packages = registry(tarballs)
    version = packages['canoa']['version']
    with tempfile.TemporaryDirectory(prefix='canoa install ') as temporary:
        root = Path(temporary)
        environment = {name: value for name, value in os.environ.items()
                       if name != 'CANOA_BINARY' and not name.lower().startswith('npm_')}
        environment.update(npm_config_registry=f'http://127.0.0.1:{server.server_port}/', npm_config_cache=str(root / 'cache'),
                           npm_config_userconfig=str(root / 'npmrc'), npm_config_audit='false', npm_config_fund='false',
                           npm_config_update_notifier='false', npm_config_yes='true')
        platform = run(['node', '-p', 'process.platform + "-" + process.arch'], root, environment).stdout.strip()
        consumer = root / 'consumer'
        consumer.mkdir()
        (consumer / 'package.json').write_text('{"private": true}\n')
        run(['npm', 'install', f'canoa@{version}'], consumer, environment)
        # The package manager chose the package of this machine, and only that one.
        installed = consumer / 'node_modules/@canoa'
        assert [path.name for path in installed.iterdir()] == [f'cli-{platform}'], list(installed.iterdir())
        assert run(['npx', '--no-install', 'canoa', '--version'], consumer, environment).stdout == f'canoa {version}\n'

        run(['npm', 'create', f'canoa@{version}', 'app', '--', '--template', 'library', '--ext', 'cn'], consumer, environment)
        launcher = str(consumer / 'node_modules/canoa/bin/canoa.js')
        run(['node', launcher, 'check'], consumer / 'app', environment)

        meta = installed / f'cli-{platform}/package.json'
        text = meta.read_text()
        meta.write_text(text.replace(f'"version": "{version}"', '"version": "9.9.9"'))
        assert 'has the version 9.9.9' in run(['node', launcher], consumer, environment, 2).stderr
        shutil.rmtree(installed)
        assert f'@canoa/cli-{platform}' in run(['node', launcher], consumer, environment, 2).stderr
    server.shutdown()
    print(f'PASS: {platform} installs, creates and checks a project with canoa {version}')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    packing = commands.add_parser('pack')
    packing.add_argument('folder', type=Path)
    packing.add_argument('--version', required=True)
    packing.add_argument('--binary', action='append', required=True, metavar='PLATFORM=FILE')
    packing.add_argument('--public', action='store_true')
    commands.add_parser('install').add_argument('folder', type=Path)
    args = parser.parse_args()
    if args.command == 'pack':
        pack(args.folder, args.version, args.binary, args.public)
    else:
        install(args.folder)


if __name__ == '__main__':
    main()
