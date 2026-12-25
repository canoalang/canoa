#!/usr/bin/env python3
"""The gates of M2 to M6: spec/toolchain/testing.md, section 15. `ci/gate.sh <step>` starts this program.

Each item of a gate has a name, its text and a check. A check returns its problems; an item with no problem
holds. A check that cannot run here is a problem that names what is missing, so no item is skipped.
"""
import json
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
import tempfile
import time

EVIDENCE = Path('target/ci-evidence')
RUNNER = 'target/release/canoa_conformance'
CANOA = 'target/release/canoa'
MODES = ('normal', 'ownership-off', 'facts-conservative')
# A project that an earlier invocation wrote and this one did not is not evidence: CI starts from a clean tree.
STARTED = time.time()
KOTLIN = ('--kotlin-lib', str(Path('target/ci/kotlin/kotlinc/lib').resolve()))
FIXED_HOST = 'the fixed machine `canoa-bench` of section 12.4'


class Gate:
    def __init__(self, step):
        self.step = step
        self.sections = sections(Path(f'tests/gates/{step}.txt').read_text(encoding='utf-8'))
        self.list = None

    def run(self, name, *command, report=None, env=None):
        """The problems of one command, which `ci/record.py` runs and records."""
        name = f'{self.step}-{name}'
        options = ['--report', str(report)] if report else []
        code = subprocess.run([sys.executable, 'ci/record.py', name, *options, '--', *map(str, command)],
                              env=dict(os.environ, **(env or {}))).returncode
        return [f'`{shlex.join(map(str, command))}` ended with {code}: {EVIDENCE}/{name}.stderr'] if code else []

    def tests(self, name, *arguments):
        """`cargo test` with a filter that finds nothing is green, so the number of tests counts too."""
        problems = self.run(name, 'cargo', 'test', *arguments)
        text = (EVIDENCE / f'{self.step}-{name}.stdout').read_text(encoding='utf-8', errors='replace')
        if not problems and not any(int(count) for count in re.findall(r'test result: ok\. (\d+) passed', text)):
            problems.append(f'`cargo test {shlex.join(arguments)}` runs no test')
        return problems

    def cases(self, section, count):
        """The cases below the heading `# <section>` of the list pass; the spec names `count` of them."""
        paths = self.sections[section]
        problems = [] if len(paths) == count else [f'the list has {len(paths)} cases, not {count}']
        if self.list is None:
            self.list = self.run_list()
        rows, broken = self.list
        # The runner names a failed case in its report; without a report its own failure is the problem.
        problems += [] if rows else broken
        for path in paths:
            result = rows.get(path, 'no result') if (Path('tests') / path).exists() else 'the case does not exist'
            if result != 'ok':
                problems.append(f'{path}: {result}')
        return problems

    def run_list(self):
        """One run of every case of the list that exists: its results, and the problems of the command."""
        selection = EVIDENCE / f'{self.step}-cases.txt'
        report = EVIDENCE / f'{self.step}-cases.report.json'
        paths = [path for section in self.sections.values() for path in section if (Path('tests') / path).exists()]
        selection.write_text('\n'.join(paths) + '\n', encoding='utf-8')
        broken = self.run('cases', RUNNER, '--list', selection, '--mode', 'normal', *KOTLIN, '--json', report,
                          report=report)
        return results(report), broken

    def benchmarks(self, *workloads):
        return fixed_host() or self.run('bench', RUNNER, '--bench', *workloads, *KOTLIN)

    def examples(self, *names):
        return self.run('examples-' + names[0].replace('/', '-'), 'ci/examples.sh', *names,
                        env=dict(CANOA_BINARY=str(Path(CANOA).resolve())))


def sections(text):
    """The case paths of a gate list, by the heading `# <section>` above them."""
    found, name = {}, None
    for line in filter(None, map(str.strip, text.splitlines())):
        if line.startswith('#'):
            name = line[1:].strip()
            found[name] = []
        else:
            found[name].append(line.rstrip('/'))
    return found


def results(report):
    """The result of each case of a report of the runner; none when it wrote no report."""
    try:
        rows = json.loads(report.read_text(encoding='utf-8'))
    except OSError:
        return {}
    return {row['path']: ' '.join(filter(None, (row['result'], row.get('reason')))) for row in rows}


def fixed_host():
    """A budget counts only on the fixed machine: 8 cores and the governor `performance` (section 12.4)."""
    files = Path('/sys/devices/system/cpu').glob('cpu[0-9]*/cpufreq/scaling_governor')
    governors = sorted({file.read_text(encoding='utf-8').strip() for file in files}) or ['unknown']
    cores = os.cpu_count()
    if cores >= 8 and governors == ['performance']:
        return []
    return [f'needs {FIXED_HOST}; this host has {cores} cores and the governor {", ".join(governors)}']


def needs_macos():
    return [] if platform.system() == 'Darwin' else ['macOS: needs the runner `xcode-27`']


def assessment(lab):
    """The written result of a lab, or a problem that names the file."""
    path = Path(f'labs/{lab}/results/assessment.json')
    if path.exists():
        return json.loads(path.read_text(encoding='utf-8')), []
    return {}, [f'{path} does not exist']


# M2


def labs_m2(_):
    problems = []
    modes, missing = assessment('parameter-modes')
    problems += missing
    if not (any(modes.get('singleRuleWithoutLine', {}).values()) or modes.get('currentEveryPathWithMachineTakeOver')):
        problems.append('L6: no rule passes the four programs')
    strings, missing = assessment('swift-text')
    problems += missing
    if not strings.get('nativeStorageMeetsL7'):
        problems.append('L7: the map cache or the text scan is above 1.5 on Swift')
    proof, missing = assessment('interval-proof')
    problems += missing
    if proof.get('labGate') != 'met':
        problems.append(f'L8: `numeric-loop-int` (O21) needs a run on {FIXED_HOST}')
    return problems


def every_mode(gate):
    report = EVIDENCE / 'm2-modes.report.json'
    modes = [word for mode in MODES for word in ('--mode', mode)]
    problems = gate.run('modes', RUNNER, 'conformance/run', *modes, *KOTLIN, '--json', report, report=report)
    problems += [f'{path}: {result}' for path, result in results(report).items() if result != 'ok'
                 and not result.startswith('skip')]
    return problems + gate.run('probes', RUNNER, 'conformance/run', '--mode', 'probe', '--mode', 'probe-off',
                               '--target', 'ts', '--target', 'kotlin', *KOTLIN)


def copies(_):
    """The review of a list is the work of a person; the gate sees only that the list exists."""
    # A case of the area `tests` has no copies.txt (testing, section 5.8, step 2).
    cases = sorted(case for case in Path('tests/conformance/run').glob('*/*/') if case.parent.name != 'tests')
    missing = [case.relative_to('tests') for case in cases if not (case / 'copies.txt').exists()]
    return [f'{len(missing)} of {len(cases)} cases have no copies.txt; the first is {missing[0]}'] if missing else []


REFERENCE = re.compile(r'(?<![A-Za-z0-9_])(Rc|Arc)<')
FUNCTION_VALUE = re.compile(r"dyn (for<'a+> )?((::)?std::ops::)?Fn\(")
# A local: a `let`, or a parameter of a function head, which binds the clone that a capture passes.
CELL_BEFORE = re.compile(r'(?<![A-Za-z0-9_])(let (mut )?|fn [A-Za-z0-9_]+[^(]*\((.*, )?)'
                         r'(r#)?[A-Za-z_][A-Za-z0-9_]*: (::)?std::rc::$')
CELL_AFTER = re.compile(r'(::)?std::cell::(Cell|RefCell)<')


RAW = re.compile(r'rust`([^`]+)`')


def raw_texts(root=Path('tests')):
    """The Rust raw text of the sources of the cases that holds a counted reference: TGT3 does not cover it."""
    return {raw for path in root.rglob('*') if path.suffix in ('.cn', '.canoa')
            # A check case may hold bytes that are not UTF-8 on purpose.
            for raw in RAW.findall(path.read_text(encoding='utf-8', errors='replace')) if REFERENCE.search(raw)}


def counted_references(name, text, raw=()):
    """The lines of a generated Rust file that hold an `Rc<` outside the three forms of TGT3, or an `Arc<` that is not the
    waker of the main task (CD-rust-42).
    A hit inside a text of `raw` is the code of the developer."""
    lines = []
    for number, line in enumerate(text.splitlines(), 1):
        written = [range(at, at + len(piece)) for piece in raw for at in [line.find(piece)] if at >= 0]
        for hit in REFERENCE.finditer(line):
            if any(hit.start() in place for place in written):
                continue
            before, after = line[:hit.start()], line[hit.end():]
            if not (hit[1] == 'Rc' and (
                    FUNCTION_VALUE.match(after)
                    or CELL_BEFORE.search(before) and CELL_AFTER.match(after)
                    or name.startswith('cn_rt') and after.startswith('CnTaskData<'))
                    or hit[1] == 'Arc' and name.startswith('cn_rt') and after.startswith(('CnMain>', 'Self>'))):
                lines.append(number)
    return lines


def reference_counts(_):
    """Reads the projects that the item `modes` wrote: the shared one and the ones of cases with host files."""
    problems = []
    raw = raw_texts()
    for mode in MODES:
        files = [(root, file) for root in Path('target/conformance', mode).glob('rust*/src/canoa')
                 for file in root.rglob('*.rs')]
        fresh = {root for root, file in files if file.stat().st_mtime >= STARTED}
        files = [(root, file) for root, file in files if root in fresh]
        if not files:
            problems.append(f'target/conformance/{mode}/rust/src/canoa holds no file')
        for root, file in sorted(files):
            text = file.read_text(encoding='utf-8')
            name = file.relative_to(root).as_posix()
            problems += [f'{file}:{number}' for number in counted_references(name, text, raw)]
    return problems


def solver(gate):
    bench = ('cargo', 'bench', '-p', 'canoa_project', '--bench', 'compiler')
    return fixed_host() or gate.run('compiler', *bench) + gate.run('linear', *bench, '--', '--linear')


def decided_forms(_):
    """ERR1 and TGT1 decided the forms and leave one task to M2: a written measurement of each."""
    texts = [path.read_text(encoding='utf-8') for folder in ('benchmarks', 'labs')
             for path in Path(folder).glob('**/*.md') if 'target' not in path.parts]
    return [f'no page below benchmarks/ or labs/ has the measurement of {name}' for name in ('C-12', 'C-13')
            if not any(name in text for text in texts)]


# M3


def rows(gate):
    problems = gate.tests('row-set', '-p', 'canoa_conformance', 'every_key_has_its_row_cases')
    report = EVIDENCE / 'm3-rows.report.json'
    broken = gate.run('rows', RUNNER, 'check', '--mode', 'normal', *KOTLIN, '--json', report, report=report)
    found = {path: result for path, result in results(report).items()
             if re.match(r'check/syntax-(ts-|lambda-(parameter|result-type)(-\d+)?$)', path)}
    problems += [f'{path}: {result}' for path, result in found.items() if result != 'ok'] if found else broken
    case = Path('tests/check/syntax-ts-unary-power/case.cn')
    marked = [line for line in case.read_text(encoding='utf-8').splitlines() if '//~' in line]
    if '-x ** 2' not in marked[0] or not any('-2 ** 2' in line for line in marked[1:]):
        problems.append(f'{case} does not mark `-x ** 2` first and `-2 ** 2` later')
    return problems


def formatter(gate):
    return (gate.tests('format-cases', '-p', 'canoa_fmt')
            + gate.tests('format-corpus', '-p', 'canoa_cli', '--test', 'cli', 'formatter_preserves_the_valid_corpus'))


# M4


def scenes(gate):
    return (gate.tests('language-server', '-p', 'canoa_lsp')
            + gate.run('scenes', sys.executable, 'ci/test_lsp.py', CANOA))


# M5


def labs_m5(_):
    server = assessment('rust-server')[1]
    problems = [f'L3: {problem}; its two runs are from a shared desktop and need {FIXED_HOST}' for problem in server]
    versions = json.loads(Path('labs/typescript-check/results/linux-x64.json').read_text(encoding='utf-8'))['versions']
    for wanted in ('6.0', '7.0', '7.1'):
        found = [(name, data) for name, data in versions.items() if re.fullmatch(re.escape(wanted) + r'\.\d+', name)]
        if not found:
            problems.append(f'L4: no result of a stable TypeScript {wanted}')
        for name, data in found:
            slowest = max(page['median_ms'] for page in data['pages'])
            if slowest >= 1000 and wanted != '6.0':  # O19: the budget holds from 7.0
                problems.append(f'L4: the check takes {slowest} ms with TypeScript {name}; the gate is under 1000 ms')
            if data['accepted']:
                problems.append(f'L4: TypeScript {name} accepts {", ".join(data["accepted"])}')
    return problems


def load_test(_):
    """Section 14.2 leaves the load test to the job `bench`, so this item checks that the job runs it."""
    problems = [] if Path('ci/load-test.sh').exists() else ['ci/load-test.sh does not exist']
    workflow = Path('.github/workflows/ci.yml').read_text(encoding='utf-8')
    if './ci/load-test.sh' not in workflow:
        problems.append('no job `bench` of .github/workflows/ci.yml runs ./ci/load-test.sh')
    return problems


def awaits_in_loops(text):
    """The numbers of the lines inside a loop of printed Swift that hold `await`."""
    ends, lines = [], []
    for number, line in enumerate(text.splitlines(), 1):
        indent = len(line) - len(line.lstrip())
        if ends and line.strip().startswith('}') and indent == ends[-1]:
            ends.pop()
        if ends and re.search(r'\bawait\b', line):
            lines.append(number)
        if re.match(r'\s*(\w+: )?(for|while|repeat)\b.*\{$', line):
            ends.append(indent)
    return lines


def render_loop(gate):
    with tempfile.TemporaryDirectory(dir=EVIDENCE) as folder:
        out = Path(folder).resolve()
        source = Path('benchmarks/render').resolve()
        copy = out / 'render'
        copy.mkdir()
        for path in (source / 'canoa.json', *source.glob('*.cn')):
            (copy / path.name).write_text(path.read_text(encoding='utf-8'), encoding='utf-8')
        command = [str(Path(CANOA).resolve()), 'build', '--release', '--target', 'swift', '--out-dir', str(out / 'swift')]
        built = subprocess.run(command, cwd=copy, capture_output=True, text=True)
        if built.returncode:
            return [f'`canoa build` of benchmarks/render ended with {built.returncode}: {built.stderr.strip()}']
        files = [path for path in (out / 'swift').rglob('*.swift') if not path.name.startswith('cn_rt')]
        texts = {path.name: path.read_text(encoding='utf-8') for path in files}
    if not any(re.search(r'\b(for|while)\b', text) for text in texts.values()):
        return ['the Swift output of benchmarks/render holds no loop']
    return [f'{name}:{line}: `await` inside a loop' for name, text in texts.items() for line in awaits_in_loops(text)]


# M6


def lab_l9(_):
    folder = Path('labs/android-text/results')
    log = (folder / 'android.txt').read_text(encoding='utf-8')
    level = int(re.search(r'\bsdk=(\d+)', log)[1])
    problems = [] if level == 34 else [f'L9: the run is on API {level}, not on API 34, the floor of TGT5']
    differs = re.findall(r'android != jvm: +([1-9]\d*)', (folder / 'compare.txt').read_text(encoding='utf-8'))
    return problems + [f'L9: {count} results differ from the JVM' for count in differs]


def zed(_):
    return ['no check reads the diagnostics and the completion inside Zed for a .cn and a .canoa file; '
            'editors/tests/zed_host.py shows only that Zed starts the server']


def install(gate):
    problems = gate.run('packages', sys.executable, '-B', 'npm/test_packages.py')
    if not Path('.github/workflows/release.yml').exists():
        problems.append('.github/workflows/release.yml does not exist: no job publishes `canoa` or runs the install test')
    return problems + ['the package `canoa` is not published, so `npm install canoa` has no result on '
                       'linux-x64, linux-arm64, darwin-arm64, darwin-x64, win32-x64 and win32-arm64']


GATES = {
    'm2': [
        ('labs', 'Labs L6, L7 and L8 meet their gates.', labs_m2),
        ('corpus', 'The 99 corpus cases of M1 and M2 pass on four targets.', lambda gate: gate.cases('corpus', 99)),
        ('traps', 'The traps index-out-of-range and null-value pass.', lambda gate: gate.cases('traps', 2)),
        ('modes', 'Every run case passes in every mode.', every_mode),
        ('copies', 'Every run case has a copies.txt.', copies),
        ('random', 'The random programs pass.',
         lambda gate: gate.run('random', RUNNER, '--random', 'tests/random/seeds.txt', *KOTLIN)),
        ('ownership', 'The cases of the ownership lab pass.', lambda gate: gate.cases('ownership', 53)),
        ('index-rule', 'The cases of the index rule pass.', lambda gate: gate.cases('index-rule', 3)),
        ('reference-counts', 'The generated Rust holds an Rc and an Arc only in the forms of TGT3.', reference_counts),
        ('benchmarks', 'The ten workloads of M2 are inside their budgets.',
         lambda gate: gate.benchmarks('reducer-in-place', 'reducer-immutable', 'recount', 'state-machine',
                                      'numeric-loop-int', 'numeric-loop-float', 'matmul', 'map-cache', 'derived-list',
                                      'tree-leaves')),
        ('compiler', 'The facts step is inside 10 ms, and the four hard inputs are linear.', solver),
        ('forms', 'C-12 and C-13 are measured.', decided_forms),
    ],
    'm3': [
        ('corpus', 'The 25 rewritten corpus cases of M3 pass.', lambda gate: gate.cases('corpus', 25)),
        ('corpus-check', 'The 13 corpus check cases pass.', lambda gate: gate.cases('corpus-check', 13)),
        ('rows', 'The row cases of every key of SYN14 pass.', rows),
        ('rejected', 'One check case for each row of SYN15 passes.', lambda gate: gate.cases('rejected', 17)),
        ('ownership', 'One check case for each error of VAL13 passes.', lambda gate: gate.cases('ownership', 8)),
        ('fixed-width', 'The table of the fixed-width types passes.', lambda gate: gate.cases('fixed-width', 1)),
        ('benchmarks', 'numeric-loop-i32 and numeric-loop-i64 are inside their budgets.',
         lambda gate: gate.benchmarks('numeric-loop-i32', 'numeric-loop-i64')),
        ('tests', 'The six cases of `canoa test` pass.', lambda gate: gate.cases('tests', 6)),
        ('formatter', 'The formatter cases pass; the formatter is idempotent and keeps each golden file.', formatter),
    ],
    'm4': [
        ('hosts', 'The four host projects build from a fresh clone.',
         lambda gate: gate.examples('hosts/vite', 'hosts/cargo', 'hosts/swiftpm', 'hosts/gradle')),
        ('shared', '`canoa test` in examples/shared gives one list for four targets.',
         lambda gate: gate.examples('shared')),
        ('scenes', 'The scenes of the language server pass.', scenes),
        ('edit', 'An edit gives its diagnostics in 50 ms.',
         lambda gate: fixed_host() or gate.run('compiler', 'cargo', 'bench', '-p', 'canoa_project', '--bench', 'compiler')),
    ],
    'm5': [
        ('labs', 'Labs L3 and L4 meet their gates.', labs_m5),
        ('corpus', 'The 16 corpus cases of M5 pass.', lambda gate: gate.cases('corpus', 16)),
        ('async', 'The cases for async pass.', lambda gate: gate.cases('async', 8)),
        ('test-await', 'The case for a test with `await` passes.', lambda gate: gate.cases('test-await', 1)),
        ('target-code', 'The cases for target code pass.', lambda gate: gate.cases('target-code', 9)),
        ('foreign', 'The cases for foreign values pass.', lambda gate: gate.cases('foreign', 8)),
        ('ts-import', 'A TypeScript file imports a Canoa module.', lambda gate: gate.cases('ts-import', 1)),
        ('json', 'The JSON wire table and the decode rules pass.', lambda gate: gate.cases('json', 25)),
        ('web-and-api', 'web/ and api/ build and run; the contract test passes.',
         lambda gate: gate.examples('web', 'api', 'contract')),
        ('wrong-host-function', 'A wrong host function is an error at the extern line.',
         lambda gate: gate.cases('wrong-host-function', 4)),
        ('benchmarks', 'The five workloads of M5 are inside their budgets.',
         lambda gate: gate.benchmarks('render', 'json-encode', 'json-decode', 'text-scan', 'module-state')),
        ('load-test', 'The load test passes: api/ is within 1.2 of the hand-written handler.', load_test),
        ('render-loop', 'The Swift render loop has no actor hop.', render_loop),
    ],
    'm6': [
        ('labs', 'Lab L9 meets its gate.', lab_l9),
        ('swift', 'examples/swift builds and passes its tests on Linux and macOS.',
         lambda gate: gate.examples('swift') + needs_macos()),
        ('kotlin', 'examples/kotlin and its Android module build and pass their tests.',
         lambda gate: gate.examples('kotlin')),
        ('contract', 'The contract test passes from Swift and from Kotlin.', lambda gate: gate.examples('contract')),
        ('zed', 'Zed opens both extensions with diagnostics and completion.', zed),
        ('install', '`npm install canoa`, `canoa new` and `canoa check` pass on every published platform.', install),
    ],
}


def main(step, *chosen):
    items = [item for item in GATES[step] if not chosen or item[0] in chosen]
    unknown = set(chosen) - {item[0] for item in items}
    if unknown:
        print(f'{step} has no item {", ".join(sorted(unknown))}', file=sys.stderr)
        return 2
    started = time.monotonic()
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    # An item that does not run must not inherit the evidence of an earlier run.
    for old in EVIDENCE.glob(f'{step}-*'):
        old.unlink()
    gate = Gate(step)
    built = gate.run('build', 'cargo', 'build', '--release', '-p', 'canoa_conformance', '-p', 'canoa_cli')
    found = [(name, text, built or check(gate)) for name, text, check in items]
    print(f'\ngate {step}')
    for name, text, problems in found:
        print(f'{"FAILED" if problems else "ok"} {name}: {text}')
        for problem in problems:
            print(f'  {problem}')
    failed = sum(bool(problems) for _, _, problems in found)
    met = step in Path('tests/gates/met.txt').read_text(encoding='utf-8').split()
    code = int(failed > 0 and (met or bool(chosen)))
    (EVIDENCE / f'{step}-result.json').write_text(json.dumps(dict(
        milestone=step, complete=not chosen, result=int(failed > 0), exit=code, met=met,
        elapsedSeconds=round(time.monotonic() - started, 6),
        items=[dict(name=name, text=text, problems=problems) for name, text, problems in found],
    ), indent=2) + '\n', encoding='utf-8')
    print(f'gate {step}: {len(found) - failed} of {len(GATES[step])} items hold, {failed} failed')
    if not met:
        print(f'{step} is not yet in tests/gates/met.txt (result {int(failed > 0)})')
    return code


if __name__ == '__main__':
    raise SystemExit(main(*sys.argv[1:]))
