"""The starter of npm-and-vite.md, section 3.8, with a stand-in executable, on a pseudo-terminal and without one."""
import json
import os
from pathlib import Path
import pty
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
FOLDER = 'Folder of the new project [canoa-app]: '
TEMPLATE = 'Template (web, api, swift, kotlin, library, workspace) [web]: '
EXTENSION = 'Extension of the source files (cn, canoa) [cn]: '


def main():
    with tempfile.TemporaryDirectory(prefix='create canoa ') as folder:
        root = Path(folder)
        package = root / 'node_modules/create-canoa'
        shutil.copytree(ROOT / 'create-canoa/bin', package / 'bin')
        shutil.copy(ROOT / 'create-canoa/package.json', package)
        shutil.copytree(ROOT / 'canoa/lib', root / 'node_modules/canoa/lib')
        shutil.copy(ROOT / 'canoa/package.json', root / 'node_modules/canoa')
        started = root / 'arguments.json'
        binary = root / 'stand-in'
        binary.write_text('#!/usr/bin/env node\nimport("node:fs").then((fs) => {\n'
                          '  fs.writeFileSync(process.env.STARTED, JSON.stringify(process.argv.slice(2)));\n'
                          '  process.exitCode = 5;\n});\n')
        binary.chmod(0o755)
        environment = {**os.environ, 'CANOA_BINARY': str(binary), 'STARTED': str(started), 'TERM': 'dumb'}
        command = ['node', str(package / 'bin/create-canoa.js')]

        def terminal(arguments, talk):
            """Answers each question of `talk` when it comes, and returns the status and what was started."""
            started.unlink(missing_ok=True)
            controller, device = pty.openpty()
            process = subprocess.Popen([*command, *arguments], stdin=device, stdout=device, stderr=device,
                                       env=environment, start_new_session=True)
            os.close(device)
            shown, limit = '', time.monotonic() + 30
            for question, answer in talk:
                while question not in shown:
                    assert time.monotonic() < limit, (question, shown)
                    shown += os.read(controller, 4096).decode()
                shown = shown.split(question, 1)[1]
                os.write(controller, answer.encode())
            status = process.wait(timeout=30)
            os.close(controller)
            return status, json.loads(started.read_text()) if started.exists() else None

        def piped(arguments, **changes):
            started.unlink(missing_ok=True)
            result = subprocess.run([*command, *arguments], stdin=subprocess.DEVNULL, capture_output=True, text=True,
                                    env={**environment, **changes}, timeout=30)
            return result, json.loads(started.read_text()) if started.exists() else None

        # An empty answer takes the default, and the status of `canoa new` passes through.
        assert terminal([], [(FOLDER, '\r'), (TEMPLATE, '\r'), (EXTENSION, '\r')]) == (
            5, ['new', 'canoa-app', '--template', 'web', '--ext', 'cn'])
        # A wrong template and a wrong extension ask again.
        assert terminal([], [(FOLDER, 'my app\r'), (TEMPLATE, 'site\r'), (TEMPLATE, 'api\r'),
                             (EXTENSION, 'ts\r'), (EXTENSION, 'canoa\r')]) == (
            5, ['new', 'my app', '--template', 'api', '--ext', 'canoa'])
        # Only a missing value is asked, and both forms of a flag count.
        assert terminal(['--template=api', 'one'], [(EXTENSION, '\r')]) == (
            5, ['new', '--ext', 'cn', '--template=api', 'one'])
        assert terminal(['--ext', 'cn', '--template', 'web'], [(FOLDER, 'two\r')]) == (
            5, ['new', 'two', '--ext', 'cn', '--template', 'web'])
        assert terminal(['--template', 'web', '--ext', 'cn', '--', 'three'], []) == (
            5, ['new', '--template', 'web', '--ext', 'cn', '--', 'three'])
        # The help needs no answer.
        assert terminal(['--help'], []) == (5, ['new', '--help'])
        # Ctrl-C and Ctrl-D at a question end with 130, and nothing starts.
        for key in ['\x03', '\x04']:
            assert terminal([], [(FOLDER, key)]) == (130, None), repr(key)
            assert terminal(['here'], [(TEMPLATE, key)]) == (130, None), repr(key)

        # Without a terminal nothing is asked, and the arguments pass unchanged.
        for arguments in [[], ['app'], ['a b', '--template', 'web', '$(x)']]:
            result, passed = piped(arguments)
            assert (result.returncode, result.stdout, result.stderr, passed) == (5, '', '', ['new', *arguments]), result
        result, passed = piped(['app'], CANOA_BINARY=str(root / 'missing'))
        assert result.returncode == 2 and passed is None and 'create-canoa: cannot start' in result.stderr, result
        result, passed = piped(['app'], CANOA_BINARY='')
        assert result.returncode == 2 and passed is None and 'optional dependencies' in result.stderr, result
    print('PASS: create-canoa asks for the missing values and starts canoa new')


if __name__ == '__main__':
    main()
