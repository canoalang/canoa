#!/usr/bin/env python3
"""Exercise the user test runner on actual native scratch hosts."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

TARGETS = ['ts', 'rust', 'swift', 'kotlin']
SOURCE = '''let count: int = 0
let evaluated: int = 0

fn next(): int { count++; return count }
fn fail() { assert(false, "must not become the trap message") }
fn message(): string { evaluated++; return "ignored" }
fn actual(): int { evaluated++; return 7 }
fn expected(): int { const before = evaluated; evaluated++; return before + 5 }
fn noValues(): never[] { evaluated++; return [] }

test "first 😀" {
  print("before")
  assertEqual(next(), 1)
  assertEqual(1, 1)
  const emptyValues: never[] = []
  assertEqual(emptyValues, emptyValues)
  const emptyTuples: [never, int][] = []
  assertEqual(emptyTuples, emptyTuples)
  assertEqual(noValues(), noValues())
  assertEqual(evaluated, 2)
  evaluated = 0
  const localCondition = true
  assert(localCondition)
  let mutableNumber = 1
  mutableNumber = 2
  assertEqual(mutableNumber, 2)
  assertEqual(true ? 7 : 9, 7)
  assert(true, message())
  assertEqual(actual(), expected())
  assertEqual(evaluated, 3)
}

test "direct failure" {
  if (true) {
    assert(false, "first\\nsecond 😀")
  }
  count = 100
}

test "state survives direct failure" {
  assertEqual(next(), 2)
}

test "string equality failure" {
  assertEqual("actual\\nvalue", "expected")
}

test "helper trap" {
  print("before trap")
  fail()
}

test "fresh after trap" {
  assertEqual(next(), 1)
}

test "copy isolation" {
  const original = [1]
  let copied = original
  copied[0] = 9
  assertEqual(original[0], 1)
  assertEqual(copied[0], 9)
}
'''

AGGREGATES = '''import { makeImported } from "./types"
type Item = { type: string, values: int[] }
type Box<T> = { value: T }
enum Stage: string { Draft = "draft", Done = "done" }
enum Envelope<T> { Empty, Value(value: T) }

test "array display" { assertEqual(["Ada", "Lin"], ["Grace"]) }
test "tuple display" {
  const actual: [string, int] = ["Ada", 1]
  const expected: [string, int] = ["Lin", 2]
  assertEqual(actual, expected)
}
test "generic record display" {
  const actual: Box<Item> = { value: { type: "Ada", values: [1] } }
  const expected: Box<Item> = { value: { type: "Lin", values: [2, 3] } }
  assertEqual(actual, expected)
}
test "generic enum display" {
  const actual: Envelope<Box<Item>> = .Value({ value: { type: "Ada", values: [1] } })
  const expected: Envelope<Box<Item>> = .Empty
  assertEqual(actual, expected)
}
test "result display" {
  const actual: Result<Box<Item>, string> = .Ok({ value: { type: "Ada", values: [1] } })
  const expected: Result<Box<Item>, string> = .Err("failed")
  assertEqual(actual, expected)
}
test "void result display" {
  const actual: Result<void, string> = .Ok()
  const expected: Result<void, string> = .Err("failed")
  assertEqual(actual, expected)
}
test "opaque error display" { assertEqual(Error("actual"), Error("expected")) }
test "error array display" { assertEqual([Error("actual")], [Error("expected")]) }
test "optional display" {
  const actual: string? = "Ada"
  const expected: string? = null
  assertEqual(actual, expected)
}
test "raw enum display" { assertEqual(Stage.Draft, Stage.Done) }
test "null message" { assert(false, null) }
test "imported display" { assertEqual(makeImported("Ada"), makeImported("Lin")) }
'''
AGGREGATES += r'test "control display" { assertEqual("\u{1b}\u{0}\t\r\"\\😀", "") }' + '\n'
AGGREGATES += 'test "NaN equality" { assertEqual(0.0 / 0.0, 0.0 / 0.0) }\n'
AGGREGATES += r'test "unicode equality" { assertEqual("é", "e\u{301}") }' + '\n'
AGGREGATES += 'test "integer equality" { assertEqual(1, 2) }\n'
AGGREGATES += 'test "mutable equality" { let value = 1; value = 2; assertEqual(value, 1) }\n'
AGGREGATES += 'test "conditional equality" { assertEqual(true ? 7 : 9, 8) }\n'

ASYNC = '''let log: string[] = []

async fn note(name: string): int {
  log.push(name)
  return log.length
}
async fn stop(): int {
  const values: int[] = []
  return values[log.length]
}

test "awaits a call" {
  assertEqual(await note("a"), 1)
  const second = spawn note("b")
  assertEqual(log, ["a"])
  assertEqual(await second, 2)
}

test "fails after a wait" {
  const count = await note("c")
  assertEqual(count, 9)
}

test "waits for its tasks" {
  const kept = spawn note("d")
}

test "stays synchronous" { assertEqual(log, ["a", "b", "c", "d"]) }

test "traps after a wait" {
  print("before")
  print(await stop())
}

test "unobserved trap" {
  const lost = spawn stop()
  await note("e")
}

test "fresh state" { assertEqual(await note("f"), 1) }
'''

CONDITIONAL = '''#if (ts) {
  test "ts build" { assert(true) }
} #else {
  fn two(): int { return 2 }
  #if (linux || macos || windows || jvm) {
    test "native build" { assertEqual(two(), 2) }
  } #else {
    test "no build" { assert(false) }
  }
}
#if (debug) {
  test "debug only" { assertEqual(1, 2) }
}
test "every build" { assert(true) }
'''


def invoke(binary, root, *flags, command='test', environment=None):
    return subprocess.run([str(binary), command, *flags], cwd=root,
                          env=os.environ if environment is None else environment,
                          capture_output=True, text=True, encoding='utf-8', timeout=300)


def messages(result, status):
    assert result.returncode == status, (result.returncode, result.stdout, result.stderr)
    decoded = [json.loads(line) for line in result.stdout.splitlines()]
    assert decoded and decoded[-1]['type'] == 'summary', decoded
    assert decoded[-1]['command'] == 'test' and decoded[-1]['exit'] == status, decoded
    if status in (0, 1):
        assert not any(item.get('type') == 'diagnostic' and item.get('severity') == 'error'
                       for item in decoded), (result.stdout, result.stderr)
        assert not any(item.get('code') == 'CN4602' for item in decoded), result.stdout
    return [item for item in decoded if item['type'] == 'test']


def check(binary, targets):
    with tempfile.TemporaryDirectory(prefix='canoa-tests-café-') as folder:
        root = Path(folder)
        source = root / 'src'
        source.mkdir()
        config = {'src': 'src', 'targets': {
            target: {'ts': {'platform': 'node'}, 'rust': {},
                     'swift': {'module': 'TestHost'},
                     'kotlin': {'platform': 'jvm', 'package': 'example'}}[target]
            for target in reversed(targets)}}
        (root / 'canoa.json').write_text(json.dumps(config), encoding='utf-8')
        path = source / 'a.canoa'
        path.write_text(SOURCE, encoding='utf-8')
        (source / 'z.cn').write_text('test "last module" { assert(true) }\n', encoding='utf-8')
        original = {p: p.read_bytes() for p in root.rglob('*') if p.is_file()}
        expected_names = ['first 😀', 'direct failure', 'state survives direct failure',
                          'string equality failure', 'helper trap', 'fresh after trap', 'copy isolation', 'last module']
        assertion_line = SOURCE.splitlines().index('    assert(false, "first\\nsecond 😀")') + 1
        equality_line = SOURCE.splitlines().index('  assertEqual("actual\\nvalue", "expected")') + 1
        trap_line = SOURCE.splitlines().index('test "helper trap" {') + 1
        for target in targets:
            for mode in ['--debug', '--release']:
                result = invoke(binary, root, '--target', target, mode, '--message-format', 'json')
                tests = messages(result, 1)
                assert [test['name'] for test in tests] == expected_names, tests
                assert [test['result'] for test in tests] == ['ok', 'failed', 'ok', 'failed', 'failed', 'ok', 'ok', 'ok'], tests
                assert all(test['module'] == ('z' if test['name'] == 'last module' else 'a') for test in tests), tests
                assert tests[0]['targets'][0]['output'] == 'before\n', tests[0]
                assert tests[4]['targets'][0]['output'] == 'before trap\n', tests[4]
                assert tests[1]['message'] == 'first\\nsecond 😀', tests[1]
                assert tests[1]['file'] == 'a.canoa' and tests[1]['line'] == assertion_line, tests[1]
                assert tests[3]['message'] == 'expected "expected", got "actual\\nvalue"', tests[3]
                assert tests[3]['line'] == equality_line, tests[3]
                assert tests[4]['message'] == 'trap: assertion failed' and tests[4]['line'] == trap_line, tests[4]
                assert 'canoa: trap:' not in result.stderr, result.stderr
                assert {p: p.read_bytes() for p in original} == original
            if target == 'ts':
                entry = root / '.canoa/test/ts/cn_entry.ts'
                node = shutil.which('node')
                assert node and entry.is_file(), entry
                unknown = subprocess.run([node, str(entry), 'not a known test 😀'], cwd=root,
                                         capture_output=True, text=True, timeout=30)
                assert unknown.returncode == 2 and not unknown.stdout, unknown
                assert unknown.stderr == 'canoa: unknown test not a known test 😀\n', unknown.stderr
                selected = subprocess.run([node, str(entry), 'fresh after trap'], cwd=root,
                                          capture_output=True, text=True, timeout=30)
                assert selected.returncode == 0 and selected.stdout == 'ok fresh after trap\nok copy isolation\nok last module\n', selected
                assert not selected.stderr, selected.stderr
            print(f'test/{target}: library, direct failure, equality, trap restart, state and JSON passed')
        combined = messages(invoke(binary, root, '--message-format', 'json'), 1)
        assert all([entry['target'] for entry in test['targets']] == targets for test in combined), combined
        assert all('G10' not in test['rendered'] for test in combined), combined
        human = invoke(binary, root)
        assert human.returncode == 1 and '5 passed, 3 failed, 0 need the host project' in human.stderr, human.stderr
        assert human.stdout == ''.join(test['rendered'] for test in combined), (human.stdout, combined)
        for flags in [['--ownership', 'off'], ['--facts', 'conservative']]:
            alternate = messages(invoke(binary, root, '--message-format', 'json', *flags), 1)
            assert alternate == combined, (flags, alternate, combined)
        (source / 'z.cn').unlink()
        path.write_text(ASYNC, encoding='utf-8')
        for flags in [['--debug'], ['--release']]:
            waited = messages(invoke(binary, root, '--message-format', 'json', *flags), 1)
            assert [test['result'] for test in waited] == ['ok', 'failed', 'ok', 'ok', 'failed', 'failed', 'ok'], waited
            assert [test['message'] for test in waited if test['result'] == 'failed'] == [
                'expected 9, got 3', 'trap: index out of range', 'trap: index out of range'], waited
            assert waited[4]['targets'][0]['output'] == 'before\n', waited[4]

        path.write_text(CONDITIONAL, encoding='utf-8')
        for flag, status, results in [('--debug', 1, {'debug only': 'failed', 'every build': 'ok'}),
                                      ('--release', 0, {'every build': 'ok'})]:
            kept = messages(invoke(binary, root, '--message-format', 'json', flag), status)
            ran = {test['name']: [entry['target'] for entry in test['targets']] for test in kept}
            builds = {'ts build': [t for t in targets if t == 'ts'], 'native build': [t for t in targets if t != 'ts']}
            assert ran == {name: on for name, on in builds.items() if on} | {name: targets for name in results}, kept
            assert {test['name']: test['result'] for test in kept} == dict.fromkeys(ran, 'ok') | results, kept

        path.write_text('let count: int = 0\n'
                        'test "é" { count = 1 }\n'
                        'test "trap between names" { trap("expected") }\n'
                        'test "e\\u{301}" { assertEqual(count, 0) }\n'
                        'test "last" { assert(true) }\n', encoding='utf-8')
        unicode_names = messages(invoke(binary, root, '--message-format', 'json'), 1)
        assert [test['name'] for test in unicode_names] == ['é', 'trap between names', 'e\u0301', 'last'], unicode_names
        assert [test['result'] for test in unicode_names] == ['ok', 'failed', 'ok', 'ok'], unicode_names

        path.write_text('test "one" { assert(true) }\n', encoding='utf-8')
        for flags in [[], ['--ownership', 'off'], ['--facts', 'conservative']]:
            passed = messages(invoke(binary, root, '--message-format', 'json', *flags), 0)
            assert len(passed) == 1 and passed[0]['result'] == 'ok', passed
        path.write_text('export fn main() { print("main only") }\ntest "omitted" { trap("test executed") }\n', encoding='utf-8')
        config['main'] = 'a.canoa'
        (root / 'canoa.json').write_text(json.dumps(config), encoding='utf-8')
        for target in targets:
            run = invoke(binary, root, '--target', target, command='run')
            assert run.returncode == 0 and run.stdout == 'main only\n', (target, run.stdout, run.stderr)
            # An ordinary build writes no test: neither its name nor its body is in the output.
            with tempfile.TemporaryDirectory(prefix='canoa-build-') as out:
                build = invoke(binary, root, '--target', target, '--out-dir', out, command='build')
                assert build.returncode == 0, (target, build.stdout, build.stderr)
                written = [p for p in Path(out).rglob('*') if p.is_file()]
                assert written, (target, build.stdout)
                for file in written:
                    text = file.read_text(encoding='utf-8')
                    assert 'omitted' not in text and 'test executed' not in text, (target, file)
        del config['main']
        (root / 'canoa.json').write_text(json.dumps(config), encoding='utf-8')
        path.write_text('test "checked normally" { const number: int = "wrong" }\n', encoding='utf-8')
        checked = invoke(binary, root, command='check')
        assert checked.returncode == 1, (checked.stdout, checked.stderr)
        path.write_text('test "same" {}\ntest "same" {}\n', encoding='utf-8')
        duplicate = invoke(binary, root)
        assert duplicate.returncode == 1, (duplicate.stdout, duplicate.stderr)
        path.write_text('test "one" { assert(true) }\n', encoding='utf-8')
        missing = invoke(binary, root, '--target', targets[0],
                         environment={**os.environ, 'PATH': str(root / 'missing-tools')})
        assert missing.returncode == 2, (missing.stdout, missing.stderr)
        if os.name != 'nt' and 'ts' in targets and len(targets) > 1:
            tools = root / 'bad-tools'
            tools.mkdir()
            node = tools / 'node'
            node.write_text('#!/bin/sh\nexit 1\n', encoding='utf-8')
            node.chmod(0o755)
            partial = messages(invoke(binary, root, '--message-format', 'json',
                               environment={**os.environ, 'PATH': str(tools) + os.pathsep + os.environ['PATH']}), 2)
            assert len(partial) == 1 and partial[0]['result'] == 'ok', partial
            assert [item['target'] for item in partial[0]['targets']] == [target for target in targets if target != 'ts'], partial
        path.write_text(AGGREGATES, encoding='utf-8')
        imported_types = source / 'types.canoa'
        imported_types.write_text(
            'export type ImportedItem = { type: string, values: int[] }\n'
            'export type ImportedBox<T> = { value: T }\n'
            'export fn makeImported(value: string): ImportedBox<ImportedItem> {\n'
            '  return { value: { type: value, values: [1] } }\n'
            '}\n', encoding='utf-8')
        aggregate_results = messages(invoke(binary, root, '--message-format', 'json'), 1)
        assert [test['message'] for test in aggregate_results] == [
            'expected ["Grace"], got ["Ada", "Lin"]',
            'expected ["Lin", 2], got ["Ada", 1]',
            'expected { value: { type: "Lin", values: [2, 3] } }, got { value: { type: "Ada", values: [1] } }',
            'expected Empty, got Value({ value: { type: "Ada", values: [1] } })',
            'expected Err("failed"), got Ok({ value: { type: "Ada", values: [1] } })',
            'expected Err("failed"), got Ok()',
            'expected Error: expected, got Error: actual',
            'expected [Error: expected], got [Error: actual]',
            'expected null, got "Ada"',
            'expected "done", got "draft"',
            'assertion failed',
            'expected { value: { type: "Lin", values: [1] } }, got { value: { type: "Ada", values: [1] } }',
            r'expected "", got "\u{1b}\u{0}\t\r\"\\😀"',
            'expected NaN, got NaN',
            'expected "e\u0301", got "é"',
            'expected 2, got 1',
            'expected 1, got 2',
            'expected 8, got 7',
        ], aggregate_results
        assert all(test['result'] == 'failed' for test in aggregate_results), aggregate_results
        imported_types.unlink()
        if os.name != 'nt' and 'ts' in targets and len(targets) > 1:
            # Inject host output around real Node protocol lines. Source #if is
            # still gated; this tests byte comparison without admitting it here.
            path.write_text('test "output difference" { assert(true) }\n'
                            'test "second difference" { assert(true) }\n', encoding='utf-8')
            shim = root / 'different-output'
            shim.mkdir()
            node = shim / 'node'
            node.write_text('#!/usr/bin/env python3\n'
                            'import subprocess, sys\n'
                            f'result = subprocess.run([{shutil.which("node")!r}, *sys.argv[1:]], capture_output=True)\n'
                            'output = result.stdout\n'
                            'if any(argument.endswith("cn_entry.ts") for argument in sys.argv[1:]):\n'
                            '    for name in (b"output difference", b"second difference"):\n'
                            '        line = b"ok " + name + b"\\n"\n'
                            '        output = output.replace(line, b"javascript\\n" + line)\n'
                            'sys.stdout.buffer.write(output)\n'
                            'sys.stderr.buffer.write(result.stderr)\n'
                            'sys.exit(result.returncode)\n', encoding='utf-8')
            node.chmod(0o755)
            different_run = invoke(binary, root, '--message-format', 'json',
                                   environment={**os.environ, 'PATH': str(shim) + os.pathsep + os.environ['PATH']})
            different = messages(different_run, 1)
            assert len(different) == 2 and all(test['result'] == 'failed' for test in different), different
            outputs = {item['target']: item['output'] for item in different[0]['targets']}
            assert outputs['ts'] == 'javascript\n', outputs
            assert all(output == '' for target, output in outputs.items() if target != 'ts'), outputs
            assert 'FAILED output difference' in different[0]['rendered'], different
            notes = [json.loads(line) for line in different_run.stdout.splitlines()]
            assert sum(item.get('type') == 'note' and 'Results differ between targets.' in item.get('message', '')
                       for item in notes) == 1, notes
        path.write_text('', encoding='utf-8')
        empty = messages(invoke(binary, root, '--message-format', 'json'), 0)
        assert empty == [], empty

        library = root / 'library'
        library.mkdir()
        (library / 'canoa.json').write_text(json.dumps({
            'name': 'helper', 'src': '.', 'targets': config['targets']}), encoding='utf-8')
        (library / 'api.cn').write_text(
            'export fn value(): int { return 7 }\n'
            'test "dependency test must be omitted" { trap("dependency ran") }\n', encoding='utf-8')
        config.update(name='runner', dependencies={'helper': 'library'})
        (root / 'canoa.json').write_text(json.dumps(config), encoding='utf-8')
        path.write_text('import { value } from "helper/api"\n'
                        'test "root only" { assertEqual(value(), 7) }\n', encoding='utf-8')
        dependency = messages(invoke(binary, root, '--message-format', 'json'), 0)
        assert [item['name'] for item in dependency] == ['root only'], dependency
        (source / 'host.cn').write_text(
            'extern fn hosted(): int\n'
            'test "host required" { assertEqual(hosted(), 7) }\n', encoding='utf-8')
        hosted = messages(invoke(binary, root, '--message-format', 'json'), 0)
        assert [item['name'] for item in hosted] == ['root only', 'host required'], hosted
        assert hosted[1]['result'] == 'needs-host', hosted
        assert all(item['result'] == 'needs-host' for item in hosted[1]['targets']), hosted
        with (source / 'host.cn').open('a', encoding='utf-8') as file:
            file.write('fn invalid(): int { return "wrong" }\n')
        invalid_host = invoke(binary, root, '--message-format', 'json')
        assert invalid_host.returncode == 1, (invalid_host.stdout, invalid_host.stderr)
        diagnostics = [json.loads(line) for line in invalid_host.stdout.splitlines()]
        assert any(item.get('code') == 'CN2121' for item in diagnostics), diagnostics
        assert not any(item.get('code') == 'CN0002' for item in diagnostics), diagnostics
        print('test: target comparison/order, all checking modes, normal-build omission and source errors passed')
        print('test: empty library, dependency exclusion and host-required tests passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--target', action='append', choices=TARGETS)
    args = parser.parse_args()
    check(args.binary.resolve(), [target for target in TARGETS if target in (args.target or TARGETS)])
