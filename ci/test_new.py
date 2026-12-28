#!/usr/bin/env python3
"""Verify offline canonical scaffolds, preservation and admitted native starters."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

TEMPLATES = ['web', 'api', 'swift', 'kotlin', 'library', 'workspace']


def verify_embedded_list():
    project = Path(__file__).resolve().parents[1] / 'crates/canoa_project'
    module = project / 'src/templates.rs'
    folder = project / 'templates'
    source = module.read_text(encoding='utf-8')
    referenced = {(folder / path).resolve()
                  for path in re.findall(r'seed!\(\s*"([^"]+)"\s*\)', source)}
    referenced.update((module.parent / path).resolve()
                      for path in re.findall(r'include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)', source))
    files = {path.resolve() for path in folder.rglob('*') if path.is_file()}
    assert files == referenced, ('unlisted', files - referenced, 'missing', referenced - files)
    manifests = list(folder.rglob('Cargo.toml'))
    assert not manifests, ('`cargo package` leaves these folders out', manifests)


def invoke(binary, cwd, *arguments, offline=False, restricted=False):
    environment = dict(os.environ)
    if offline:
        environment['PATH'] = str(cwd / 'no-external-tools')
    return subprocess.run([str(binary), *arguments], cwd=cwd, env=environment,
                          capture_output=True, text=True, encoding='utf-8', timeout=300,
                          **({'umask': 0o077} if restricted and os.name != 'nt' else {}))


def summary(result, status=0):
    assert result.returncode == status, (result.returncode, result.stdout, result.stderr)
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    assert rows and rows[-1]['type'] == 'summary', rows
    assert rows[-1]['command'] == 'new' and rows[-1]['exit'] == status, rows
    return rows[-1]


def verify_tree(root, extension, version):
    files = [path for path in root.rglob('*') if path.is_file()]
    assert files and (root / 'package.json').is_file(), root
    for path in files:
        data = path.read_bytes()
        if path.name == '.gitkeep':
            assert data == b'', path
            continue
        if path.suffix == '.jar':
            with zipfile.ZipFile(path) as archive:
                assert archive.testzip() is None, path
                assert 'org/gradle/wrapper/GradleWrapperMain.class' in archive.namelist(), path
            continue
        text = data.decode('utf-8')
        assert data.endswith(b'\n') and not data.endswith(b'\n\n'), path
        for placeholder in ['<name>', '<Name>', '<n>', '<ext>', '<version>', '<pkg>']:
            assert placeholder not in text, (path, placeholder)
        if path.name == 'package.json':
            declared = json.loads(text).get('devDependencies', {}).get('canoa')
            if declared is not None:
                assert declared == version, (path, declared)
    wrong = '.canoa' if extension == 'cn' else '.cn'
    assert not any(path.suffix == wrong for path in files), (root, extension)
    assert any(path.suffix == '.' + extension for path in files), root
    if os.name != 'nt':
        for path in files:
            if path.name in ['gradlew', 'canoa-xcode.sh']:
                assert path.stat().st_mode & 0o777 == 0o755, path
    return len(files)


def check_host(binary, project, template):
    environment = {**os.environ, 'CANOA_BINARY': str(binary),
                   'PATH': str(binary.parent) + os.pathsep + os.environ['PATH']}
    original = {path: path.read_bytes() for path in project.rglob('*') if path.is_file()
                and not any(part in ['.canoa', '.build', '.gradle', 'build']
                            for part in path.relative_to(project).parts)}
    for script in ['build', 'test']:
        result = subprocess.run(['npm', 'run', script], cwd=project, env=environment,
                                capture_output=True, text=True, encoding='utf-8', timeout=600)
        assert result.returncode == 0, (project, script, result.stdout, result.stderr)
    if template == 'swift':
        program = project / '.build/release' / project.name
    else:
        built = subprocess.run([str(project / 'gradlew'), '--offline', '--console=plain',
                                '--quiet', '-PcanoaRelease=true', 'installDist'],
                               cwd=project, env=environment, capture_output=True,
                               text=True, encoding='utf-8', timeout=300)
        assert built.returncode == 0, (built.stdout, built.stderr)
        program = project / 'build/install' / project.name / 'bin' / project.name
    for arguments, expected in [([], 'Hello, world!\n'), (['😀'], 'Hello, 😀!\n')]:
        result = subprocess.run([str(program), *arguments], cwd=project, env=environment,
                                capture_output=True, text=True, encoding='utf-8', timeout=30)
        assert result.returncode == 0 and result.stdout == expected, (program, result)
    assert {path: path.read_bytes() for path in original} == original
    print(f'new/{template}: native host build/test, release entry and Unicode arguments passed', flush=True)


def check(binary, native, hosts):
    verify_embedded_list()
    version_result = invoke(binary, binary.parent, '--version')
    assert version_result.returncode == 0, version_result.stderr
    version = version_result.stdout.strip().removeprefix('canoa ')
    with tempfile.TemporaryDirectory(prefix='canoa-new-café-') as folder:
        root = Path(folder)
        (root / 'canoa.json').write_text('not a valid project', encoding='utf-8')
        projects = {}
        for template in TEMPLATES:
            for extension in ['cn', 'canoa']:
                destination = root / 'projects' / f'sample-{template}-{extension}'
                result = invoke(binary, root, 'new', str(destination), '--template', template,
                                '--ext', extension, '--message-format', 'json', offline=True)
                created = summary(result)
                assert not result.stderr, result.stderr
                assert created['written'] == verify_tree(destination, extension, version), created
                projects[template, extension] = destination
                for project in destination.rglob('canoa.json'):
                    formatted = invoke(binary, project.parent, 'fmt', '--check', offline=True)
                    assert formatted.returncode == 0, (project, formatted.stderr)
                before = {path: path.read_bytes() for path in destination.rglob('*') if path.is_file()}
                refused = invoke(binary, root, 'new', str(destination), '--template', template,
                                 '--message-format', 'json', offline=True)
                summary(refused, 2)
                assert {path: path.read_bytes() for path in before} == before
                print(f'new/{template}/{extension}: offline files, exact version, extension and preservation passed')

        for template, flags in [('swift', ['--ios']), ('kotlin', ['--android']),
                                ('workspace', ['--ios', '--android'])]:
            destination = root / f'mobile-{template}'
            result = invoke(binary, root, 'new', str(destination), '--template', template,
                            *flags, '--message-format', 'json', offline=True, restricted=True)
            assert summary(result)['written'] == verify_tree(destination, 'cn', version)
            ios = destination / ('swift/App' if template == 'workspace' else 'App')
            if '--ios' in flags:
                assert (ios / 'canoa-xcode.sh').is_file(), ios
            if '--android' in flags:
                assert any(destination.rglob('AndroidManifest.xml')), destination

        destination = root / 'empty'
        destination.mkdir()
        human = invoke(binary, root, 'new', 'empty', '--template', 'library', offline=True)
        assert human.returncode == 0 and not human.stdout, (human.stdout, human.stderr)
        assert human.stderr == ('Created empty with the template library.\n\n'
                                '  cd empty\n  canoa install\n  npm run dev\n'), human.stderr
        named = root / '12 café example'
        summary(invoke(binary, root, 'new', str(named), '--template', 'library',
                       '--message-format', 'json', offline=True))
        assert json.loads((named / 'canoa.json').read_text())['name'] == 'app-12-caf--example'

        occupied = root / 'occupied'
        occupied.mkdir()
        sentinel = occupied / 'user.txt'
        sentinel.write_bytes(b'user bytes\n')
        summary(invoke(binary, root, 'new', str(occupied), '--template', 'library',
                       '--message-format', 'json', offline=True), 2)
        assert list(occupied.iterdir()) == [sentinel] and sentinel.read_bytes() == b'user bytes\n'
        if os.name != 'nt':
            link = root / 'linked'
            link.symlink_to(occupied, target_is_directory=True)
            summary(invoke(binary, root, 'new', str(link), '--template', 'library',
                           '--message-format', 'json', offline=True), 2)
            assert link.is_symlink() and sentinel.read_bytes() == b'user bytes\n'

        for words in [[], ['project'], ['--template', 'library'],
                      ['a', 'b', '--template', 'library'],
                      ['a', '--template', 'web', '--ios'],
                      ['a', '--template', 'api', '--android'],
                      ['a', '--template', 'unknown']]:
            bad = invoke(binary, root, 'new', *words, '--message-format', 'json', offline=True)
            summary(bad, 2)

        for template in native:
            for extension in ['cn', 'canoa']:
                project = projects[template, extension]
                checked = invoke(binary, project, 'check')
                assert checked.returncode == 0, (project, checked.stdout, checked.stderr)
                tested = invoke(binary, project, 'test', '--message-format', 'json')
                assert tested.returncode == 0, (project, tested.stdout, tested.stderr)
                rows = [json.loads(line) for line in tested.stdout.splitlines()]
                assert any(row.get('type') == 'test' and row['result'] == 'ok' for row in rows), rows
                assert not any(row.get('code') in ['CN0002', 'CN4601', 'CN4602'] for row in rows), rows
                print(f'new/{template}/{extension}: canonical checks and native greeting tests passed')
        for template in hosts:
            for extension in ['cn', 'canoa']:
                check_host(binary, projects[template, extension], template)
        assert (root / 'canoa.json').read_text() == 'not a valid project'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--native', action='append', choices=['swift', 'kotlin', 'library'],
                        default=[], help='also run admitted starters on their configured native targets')
    parser.add_argument('--host', action='append', choices=['swift', 'kotlin'], default=[],
                        help='also run the generated native host build/test scripts and release entry')
    args = parser.parse_args()
    check(args.binary.resolve(), args.native, args.host)
