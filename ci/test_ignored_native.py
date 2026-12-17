"""Run every opt-in conformance test on Linux with the real native toolchains."""
import os
from pathlib import Path
import subprocess
import sys

OUTPUTS = (
    'BIND_MATCH', 'ENUM_IMPORT', 'ENUM_MATCH', 'GUARD', 'LABEL', 'MATCH',
    'OR_MATCH', 'PAYLOAD_DERIVED', 'PAYLOAD_MATCH', 'PAYLOAD_MUTATION',
    'PAYLOAD', 'PUBLIC_PAYLOAD_MUTATION', 'SOURCE_MATCH',
    'SOURCE_PAYLOAD_IMPORT', 'SOURCE_PAYLOAD', 'STRUCT_MATCH',
    'VARIANT_SOURCE', 'WHOLE_MATCH',
)


def main():
    if sys.platform != 'linux':
        raise SystemExit('This gate requires Linux GNU time; other hosts need a separate gate.')
    root = Path(__file__).resolve().parent.parent
    env = os.environ.copy()
    work = root / 'target/ignored-native'
    for name in OUTPUTS:
        env[f'CANOA_{name}_OUT'] = str(work / name.lower())
    env['CANOA_SELF_TEST_DIR'] = str(work / 'self-test')
    command = ['cargo', 'test', '-p', 'canoa_conformance', '--bin', 'canoa_conformance', '--']
    listing = subprocess.run(command + ['--ignored', '--list'], cwd=root, env=env,
                             text=True, capture_output=True, check=True)
    count = sum(line.endswith(': test') for line in listing.stdout.splitlines())
    if count < 22:
        raise SystemExit(f'Expected at least 22 native conformance tests, discovered {count}.')
    print(f'Running all {count} ignored native tests; Linux GNU time is required.', flush=True)
    return subprocess.run(command + ['--ignored', '--test-threads=1', '--nocapture'],
                          cwd=root, env=env).returncode


if __name__ == '__main__':
    raise SystemExit(main())
