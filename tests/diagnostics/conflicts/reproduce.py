"""Reproduce the conflict audit at the current checkout; retain raw command evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/debug/canoa')
    parser.add_argument('--output', type=Path, default=ROOT / 'target/diagnostic-conflicts')
    args = parser.parse_args()
    binary = args.binary.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    evidence = dict(sha=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
                    binarySha256=hashlib.sha256(binary.read_bytes()).hexdigest(), commands=[])

    def run(name, command, folder):
        started = time.monotonic()
        result = subprocess.run(command, cwd=folder, capture_output=True, timeout=120)
        (output / f'{name}.stdout').write_bytes(result.stdout)
        (output / f'{name}.stderr').write_bytes(result.stderr)
        evidence['commands'].append(dict(name=name, command=command, exit=result.returncode,
                                         elapsedSeconds=round(time.monotonic() - started, 6)))
        return result

    with tempfile.TemporaryDirectory(prefix='canoa-conflicts-') as directory:
        temporary = Path(directory)
        cases = {
            'inference-int': 'export const value = 40 + 2\n',
            'inference-string': 'export const value = "a" + "b"\n',
            'fixed-int': 'export const value: int = 40 + 2\n',
            'fixed-string': 'export const value: string = "a" + "b"\n',
            'transition-array': 'export fn count(xs: int[]): int { return 1 }\n',
            'timings': 'export fn value(): int { return 42 }\n',
        }
        for name, source in cases.items():
            folder = temporary / name
            (folder / 'src').mkdir(parents=True)
            (folder / 'src/main.cn').write_text(source, encoding='utf-8')
            manifest = dict(src='src', targets=dict(rust=dict(out='generated')))
            (folder / 'canoa.json').write_text(json.dumps(manifest), encoding='utf-8')
            command = [str(binary), 'build' if name == 'timings' else 'check', '--message-format', 'json']
            if name == 'timings':
                command.append('--timings')
            result = run(name, command, folder)
            messages = [json.loads(line) for line in result.stdout.splitlines()]
            evidence['commands'][-1].update(source=source, messages=messages)

        for extension in ('cn', 'canoa'):
            folder = temporary / f'starter-{extension}'
            folder.mkdir()
            (folder / 'package.json').write_text('{"name":"starter","type":"module"}', encoding='utf-8')
            run(f'starter-{extension}-init', [str(binary), 'init', '--ext', extension,
                                            '--message-format', 'json'], folder)
            result = run(f'starter-{extension}-check', [str(binary), 'check', '--message-format', 'json'], folder)
            evidence['commands'][-1]['messages'] = [json.loads(line) for line in result.stdout.splitlines()]
            evidence['commands'][-1]['sources'] = {
                path.relative_to(folder).as_posix(): path.read_text(encoding='utf-8')
                for path in sorted((folder / 'src').glob(f'*.{extension}'))}

        folder = temporary / 'summary'
        (folder / 'src').mkdir(parents=True)
        shutil.copyfile(Path(__file__).with_name('summary.rs'), folder / 'src/main.rs')
        manifest = '[package]\nname="summary-probe"\nversion="0.0.0"\nedition="2024"\n[workspace]\n[dependencies]\n'
        for crate in ('canoa_base', 'canoa_syntax', 'canoa_check'):
            manifest += f'{crate} = {{ path = {json.dumps((ROOT / "crates" / crate).as_posix())} }}\n'
        (folder / 'Cargo.toml').write_text(manifest, encoding='utf-8')
        run('equal-summaries', ['cargo', 'run', '--offline', '--manifest-path', str(folder / 'Cargo.toml'),
                                '--target-dir', str(ROOT / 'target/conflict-probes/summary')], ROOT)
    (output / 'observed.json').write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
    print(output / 'observed.json')
    # This records observed behavior, including expected program errors. It grants no waiver.
    return 0 if all(row['exit'] == 0 for row in evidence['commands']
                    if row['name'].endswith('-init') or row['name'] == 'equal-summaries') else 1


if __name__ == '__main__':
    raise SystemExit(main())
