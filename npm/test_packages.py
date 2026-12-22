import json
import os
from pathlib import Path
import subprocess
import tempfile
import tarfile
import shutil
from prepare import prepare


def check():
    env = dict(os.environ)
    env.pop('CANOA_BINARY', None)
    def run(args, cwd=None, status=0):
        p = subprocess.run(args, env=env, cwd=cwd, text=True, capture_output=True, timeout=60)
        assert p.returncode == status, (args, p.stdout, p.stderr)
        return p
    platform = run(['node', '-e', "console.log(process.platform + '-' + process.arch)"]).stdout.strip()
    with tempfile.TemporaryDirectory(prefix='canoa npm ') as tmp:
        root = Path(tmp)
        binary = root / 'fake binary'
        binary.write_text('#!/usr/bin/env node\nif (process.argv[2] === "--version") { console.log("canoa 0.1.0"); process.exit(0); }\nconsole.log(JSON.stringify(process.argv.slice(2)));\nprocess.exit(7);\n')
        binary.chmod(0o755)
        main = prepare(root / 'stage', '0.1.0', [f'{platform}={binary}'])
        launcher = main / 'bin/canoa.js'
        assert 'optional dependencies' in run(['node', str(launcher)], status=2).stderr
        env['CANOA_BINARY'] = str(binary)
        args = ['space here', '$(literal)', '--flag']
        assert json.loads(run(['node', str(launcher), *args], status=7).stdout) == args
        env['CANOA_BINARY'] = str(root / 'missing')
        assert 'cannot start' in run(['node', str(launcher)], status=2).stderr
        env.pop('CANOA_BINARY')
        for version, assignment in [('0.2.0', f'{platform}={binary}'), ('latest', f'{platform}={binary}'), ('0.1.0', f'other-x64={binary}')]:
            try:
                prepare(root / 'bad', version, [assignment])
            except ValueError:
                pass
            else:
                raise AssertionError('invalid package input accepted')
        assert not (root / 'bad').exists()
        try:
            prepare(root / 'stage', '0.1.0', [f'{platform}={binary}'])
        except FileExistsError:
            pass
        else:
            raise AssertionError('occupied destination accepted')
        tarballs = []
        for folder in (main.parent / f'cli-{platform}', main):
            meta = json.loads((folder / 'package.json').read_text())
            assert meta['private'] and 'scripts' not in meta
            run(['npm', 'pack', '--dry-run', '--ignore-scripts', '--json'], folder)
            packed = json.loads(run(['npm', 'pack', '--ignore-scripts', '--json'], folder).stdout)
            item = packed[0] if isinstance(packed, list) else next(iter(packed.values()))
            # The packed files and the version, as evidence of the host that ran the test.
            print(f"packed {item['name']}@{item['version']} ({item['filename']}): {' '.join(f['path'] for f in item['files'])}")
            tarballs.append(str(folder / item['filename']))
        with tarfile.open(tarballs[0]) as archive:
            filename = 'canoa.exe' if platform.startswith('win32-') else 'canoa'
            assert archive.getmember(f'package/{filename}').mode & 0o777 == 0o755
        with tarfile.open(tarballs[1]) as archive:
            assert 'package/lib/binary.d.ts' in archive.getnames()
            assert 'package/src/binary.ts' not in archive.getnames()
        consumer = root / 'consumer'
        consumer.mkdir()
        (consumer / 'package.json').write_text('{"private":true,"type":"module"}')
        run(['npm', 'install', '--offline', '--ignore-scripts', '--no-audit', '--no-fund', *tarballs], consumer)
        installed = consumer / 'node_modules/canoa/bin/canoa.js'
        assert json.loads(run(['node', str(installed), *args], status=7).stdout) == args
        meta = json.loads((installed.parent.parent / 'package.json').read_text())
        assert meta['optionalDependencies'] == {f'@canoa/cli-{platform}': '0.1.0'}
        platform_meta = consumer / f'node_modules/@canoa/cli-{platform}/package.json'
        text = platform_meta.read_text()
        platform_meta.write_text(text.replace('"0.1.0"', '"0.0.9"'))
        assert 'has the version 0.0.9' in run(['node', str(installed)], status=2).stderr
        platform_meta.write_text(text)
        real = os.environ.get('CANOA_TEST_BINARY')
        if real:
            env['CANOA_BINARY'] = str(Path(real).resolve())
            assert '0.1.0' in run(['node', str(installed), '--version']).stdout
            # `canoa check` through the installed launcher passes the status of the real executable through.
            (consumer / 'canoa.json').write_text('{"src":"src","targets":{"ts":{"platform":"node"}}}')
            (consumer / 'src').mkdir()
            (consumer / 'src/main.cn').write_text('export fn main() {\n  print("ok")\n}\n')
            run(['node', str(installed), 'check'], consumer)
            (consumer / 'src/main.cn').write_text('export fn main() {\n  const x: int = "no"\n  print(x)\n}\n')
            failed = run(['node', str(installed), 'check'], consumer, status=1)
            assert 'CN' in failed.stdout + failed.stderr, failed
        shutil.rmtree(consumer / f'node_modules/@canoa/cli-{platform}')
        env.pop('CANOA_BINARY', None)
        run(['node', str(installed)], status=2)
    print('PASS: offline tarballs and launcher')


if __name__ == '__main__':
    check()
