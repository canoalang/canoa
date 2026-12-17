#!/usr/bin/env python3
"""Run the printed JVM init hook through a real pinned Gradle/Kotlin application."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

GRADLE_VERSION = '9.8.1'
GRADLE_SHA256 = 'dce76f55f8e251a3a1f130eb120f30b3d271de2b76c9b0729d316b5a1b6dc01f'
KOTLIN_VERSION = '2.4.10'
PLUGINS = f'''plugins {{
    kotlin("jvm") version "{KOTLIN_VERSION}"
    application
}}
'''
HOST_BODY = '''group = "example"
repositories { mavenCentral() }
java {
    sourceCompatibility = JavaVersion.VERSION_21
    targetCompatibility = JavaVersion.VERSION_21
}
kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_21)
        allWarningsAsErrors.set(true)
    }
}
application { mainClass.set("EntryKt") }
'''


def run(arguments, root, environment, expected=0, timeout=240):
    result = subprocess.run([str(value) for value in arguments], cwd=root, env=environment,
                            text=True, capture_output=True, timeout=timeout)
    if expected is not None:
        assert result.returncode == expected, (f'{arguments}: exit {result.returncode}\n'
                                                f'{result.stdout}{result.stderr}')
    return result


def gradle_task(executable, arguments, root, environment, offline_only):
    command = [executable, '--console=plain', '-q', *arguments]
    offline = run([*command, '--offline'], root, environment, expected=None)
    if offline.returncode == 0:
        return offline
    if offline_only:
        raise AssertionError(f'Offline Gradle failed:\n{offline.stdout}{offline.stderr}')
    online = run(command, root, environment, expected=None)
    assert online.returncode == 0, (f'Offline Gradle:\n{offline.stdout}{offline.stderr}\n'
                                    f'Pinned dependency resolution:\n{online.stdout}{online.stderr}')
    print('Pinned Gradle/Kotlin dependency resolution needed an online retry.')
    return online


def check(binary, gradle, offline_only):
    environment = dict(os.environ, CANOA_BINARY=str(binary))
    version = run([gradle, '--version'], Path.cwd(), environment).stdout
    assert f'Gradle {GRADLE_VERSION}' in version, version
    print('\n'.join(line for line in version.splitlines()
                    if line.startswith(('Gradle ', 'Kotlin:', 'Launcher JVM:'))))
    with tempfile.TemporaryDirectory(prefix='canoa-gradle-host-') as folder:
        root = Path(folder)
        build = root / 'build.gradle.kts'
        original = PLUGINS + '\n' + HOST_BODY
        build.write_text(original, encoding='utf-8')
        original_bytes = build.read_bytes()
        (root / 'settings.gradle.kts').write_text('rootProject.name = "canoa-gradle-host"\n', encoding='utf-8')
        (root / 'gradle.properties').write_text(
            'org.gradle.daemon=false\norg.gradle.workers.max=2\n'
            'org.gradle.jvmargs=-Xmx1g\nkotlin.compiler.execution.strategy=in-process\n', encoding='utf-8')
        initialized = run([binary, 'init', '--message-format=json'], root, environment)
        assert build.read_bytes() == original_bytes, 'init modified the host build file'
        messages = [json.loads(line) for line in initialized.stdout.splitlines()]
        assert messages[-1]['exit'] == 0, messages
        hooks = [message['message'].split('build.gradle.kts:\n', 1)[1].rstrip() + '\n'
                 for message in messages if message.get('type') == 'note'
                 and message.get('message', '').startswith('build.gradle.kts:\n')]
        assert len(hooks) == 1, messages
        hook = hooks[0]
        imports = [line for line in hook.splitlines() if line.startswith('import ')]
        body = '\n'.join(line for line in hook.splitlines() if not line.startswith('import ')).lstrip()
        # Merge the exact printed hook: imports at the header, body after plugins.
        build.write_text('\n'.join(imports) + '\n\n' + PLUGINS + '\n' + body + '\n' + HOST_BODY,
                         encoding='utf-8')
        manifest = json.loads((root / 'canoa.json').read_text(encoding='utf-8'))
        assert manifest['src'] == 'src/main/canoa', manifest
        assert manifest['targets']['kotlin'] == {'package': 'example', 'platform': 'jvm'}, manifest
        source = root / manifest['src']
        sources = {path: path.read_bytes() for path in source.rglob('*') if path.is_file()}
        assert len(sources) == 2, sources
        kotlin = root / 'src/main/kotlin'
        kotlin.mkdir(parents=True)
        (kotlin / 'Entry.kt').write_text(
            'fun main(args: Array<String>) { kotlin.system.exitProcess(example.main.cnMain(args)) }\n',
            encoding='utf-8')
        wrapper_arguments = [':wrapper', '--gradle-version', GRADLE_VERSION,
                             '--distribution-type', 'bin',
                             '--gradle-distribution-sha256-sum', GRADLE_SHA256]
        archive = gradle.parent.parent.parent / f'gradle-{GRADLE_VERSION}-bin.zip'
        if archive.is_file():
            digest = hashlib.sha256()
            with archive.open('rb') as stream:
                for chunk in iter(lambda: stream.read(1024 * 1024), b''):
                    digest.update(chunk)
            assert digest.hexdigest() == GRADLE_SHA256
            wrapper_arguments.extend(['--gradle-distribution-url', archive.as_uri()])
        gradle_task(gradle, wrapper_arguments, root, environment, offline_only)
        wrapper = root / ('gradlew.bat' if os.name == 'nt' else 'gradlew')
        properties = (root / 'gradle/wrapper/gradle-wrapper.properties').read_text(encoding='utf-8')
        assert f'gradle-{GRADLE_VERSION}-bin.zip' in properties, properties
        assert f'distributionSha256Sum={GRADLE_SHA256}' in properties, properties
        assert (root / 'gradle/wrapper/gradle-wrapper.jar').is_file()
        previous_generated = None
        for mode in ('debug', 'debug', 'release'):
            result = gradle_task(wrapper, ['run', f'-PcanoaRelease={str(mode == "release").lower()}'],
                                 root, environment, offline_only)
            assert result.stdout == 'Hello, world!\n', (mode, result.stdout, result.stderr)
            assert {path: path.read_bytes() for path in sources} == sources
            files = root / 'build/generated/canoa/kotlin'
            stamps = {path.relative_to(files): path.stat().st_mtime_ns for path in files.rglob('*.kt')}
            assert stamps, 'the printed hook produced no Kotlin sources'
            if mode == 'debug' and previous_generated is not None:
                assert stamps == previous_generated, 'unchanged debug sources were rewritten'
            previous_generated = stamps
        entry = root / 'build/classes/kotlin/main/EntryKt.class'
        bytecode = entry.read_bytes()
        assert bytecode[:4] == bytes.fromhex('cafebabe')
        assert int.from_bytes(bytecode[6:8], 'big') == 65, 'the JVM host did not emit Java 21 bytecode'
        generated = root / 'build/generated/canoa/kotlin'
        assert sum(path.name == 'cn_rt.kt' for path in generated.glob('*.kt')) == 1
        healthy = run([binary, 'check', '--compile', '--message-format=json'], root, environment)
        messages = [json.loads(line) for line in healthy.stdout.splitlines()]
        assert messages[-1]['exit'] == 0 and messages[-1]['errors'] == 0, messages
        native = kotlin / 'Broken.kt'
        bad = 'val value: String = 42\n'
        native.write_text(bad, encoding='utf-8')
        failed = run([binary, 'check', '--compile', '--message-format=json'], root, environment, expected=1)
        messages = [json.loads(line) for line in failed.stdout.splitlines()]
        errors = [message for message in messages if message.get('type') == 'diagnostic'
                  and message.get('code') == 'CN4601']
        assert len(errors) == 1, messages
        error = errors[0]
        assert error['file'] == 'src/main/kotlin/Broken.kt', error
        assert 'String' in error['message'] and 'val value: String = 42' in error['rendered'], error
        assert messages[-1]['exit'] == 1 and messages[-1]['errors'] == 1, messages
        assert native.read_text(encoding='utf-8') == bad
        native.write_text('val value: String = "fixed"\n', encoding='utf-8')
        repaired = run([binary, 'check', '--compile', '--message-format=json'], root, environment)
        assert json.loads(repaired.stdout.splitlines()[-1])['errors'] == 0
        assert {path: path.read_bytes() for path in sources} == sources
    print(f'Gradle {GRADLE_VERSION}/KGP {KOTLIN_VERSION}: untouched JVM starter debug/release, '
          'real wrapper compile checks, native Kotlin error mapping and recovery passed')


def find_gradle():
    executable = 'gradle.bat' if os.name == 'nt' else 'gradle'
    installed = shutil.which(executable)
    if installed:
        return installed
    distribution = Path.home() / '.gradle/wrapper/dists' / f'gradle-{GRADLE_VERSION}-bin'
    candidates = sorted(distribution.glob(f'*/gradle-{GRADLE_VERSION}/bin/{executable}'))
    return str(candidates[0]) if candidates else None


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--gradle', type=Path, default=find_gradle())
    parser.add_argument('--offline-only', action='store_true', help='fail instead of resolving uncached pinned dependencies')
    args = parser.parse_args()
    if args.gradle is None:
        parser.error(f'provide --gradle pointing to Gradle {GRADLE_VERSION}')
    check(args.binary.resolve(), args.gradle.resolve(), args.offline_only)
