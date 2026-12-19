#!/usr/bin/env python3
"""Compile real native callers of the supported public function boundary on four targets."""
import argparse
import os
from pathlib import Path
import shutil
import tempfile
import subprocess
import json
from test_examples import run

SOURCE = '''public fn greet_person(name: string): string { return "Hello, " + name }
public fn identity_string(value: string): string { return value }
public fn sum(left: int, right: int): int { return left + right }
public fn ratio(value: float): float { return value / 2.0 }
public fn choose(value: bool): bool { return !value }
public fn mix(a: u8, b: i16, c: u32, d: i64, e: u64): string { return `${a} ${b} ${c} ${d} ${e}` }
public fn grow(value: u64): u64 { return value + 1 }
public fn half(value: f32): f32 { return value / 2 }
public fn next_char(value: char): char { return char(value.code + 1) }
public fn summary(data: Bytes): Bytes { return Bytes.from([u8(data.length), data[0]]) }
public fn same_bytes(data: Bytes): Bytes { return data }
public fn ping() { print("ready") }
public async fn fetch_note(id: int): string { return await note(id) }
public async fn fetch_first(data: Bytes): u8 { return data[0] }
async fn note(id: int): string { return `note ${id}` }
'''
EXPECTED = 'ready\nHello, Ada\n42\n1.5\ntrue\n255 -3 4000000000 -5 18446744073709551615\n0\n0.05000000074505806\n98\n2 7 9\nnote 7\n'


def check(binary, node, rustc, swiftc, java, kotlin_lib, targets):
    with tempfile.TemporaryDirectory(prefix='canoa-public-') as folder:
        root = Path(folder)
        (root / 'src').mkdir()
        (root / 'canoa.json').write_text(json.dumps({'src': 'src', 'targets': {
            'ts': {'platform': 'node'}, 'rust': {}, 'swift': {'module': 'PublicApi'},
            'kotlin': {'platform': 'jvm', 'package': 'example'}}}), encoding='utf-8')
        source = root / 'src/api.cn'
        source.write_text(SOURCE, encoding='utf-8')
        for target in targets:
            output = root / target
            run([binary, 'build', '--target', target, '--out-dir', output], root)
            if target == 'ts':
                entry = output / 'Entry.mjs'
                entry.write_text(r'''import assert from "node:assert/strict";
import { greetPerson, identityString, sum, ratio, choose, ping, mix, grow, half, nextChar, summary, sameBytes, fetchNote, fetchFirst } from "./src/api.cn.ts";
for (const value of [1.5, NaN, Infinity, 9007199254740992]) {
  assert.throws(() => sum(value, 0), error => error[Symbol.for("canoa.trap")] === true && error.message.includes("conversion out of range"));
}
assert.throws(() => greetPerson(42), error => error[Symbol.for("canoa.trap")] === true);
assert.equal(greetPerson("\ud800"), "Hello, \ufffd");
assert.equal(identityString("\ud800x\udc00\ud83d\ude00"), "\ufffdx\ufffd😀");
ping(); console.log(greetPerson("Ada")); console.log(sum(20,22)); console.log(ratio(3)); console.log(choose(false));
for (const bad of [[256,0,0,0n,0n],[1.5,0,0,0n,0n],[0,-32769,0,0n,0n],[0,0,-1,0n,0n],[0,0,0,2n**63n,0n],[0,0,0,0n,-1n]])
  assert.throws(() => mix(...bad), error => error[Symbol.for("canoa.trap")] === true && error.message.includes("conversion out of range"));
assert.ok(Object.is(sum(-0, -0), 0)); assert.equal(mix(-0, -0, -0, 0n, 0n), "0 0 0 0 0");
console.log(mix(255, -3, 4000000000, -5n, 18446744073709551615n)); console.log(String(grow(18446744073709551615n))); console.log(half(0.1)); console.log(nextChar(97)); console.log([...summary(new Uint8Array([7, 8])), sameBytes(new Uint8Array([9]))[0]].join(" "));
for (const bad of [0xD800, 0x110000, -1, 97.5, "a"]) assert.throws(() => nextChar(bad), error => error.message.includes("invalid char"));
console.log(await fetchNote(7));
for (const call of [() => fetchNote(1.5), () => fetchFirst(new Uint8Array([]))]) await assert.rejects(call, error => error[Symbol.for("canoa.trap")] === true);
''', encoding='utf-8')
                actual = run([node, entry], output)
            elif target == 'rust':
                entry = output / 'entry.rs'
                entry.write_text('''include!("cn_root.rs");
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let trap = std::panic::catch_unwind(|| canoa::api::sum(i64::MAX, 0)).unwrap_err();
    assert_eq!(trap.downcast_ref::<canoa::cn_rt::CnTrap>().unwrap().line, "canoa: trap: conversion out of range");
    assert_eq!(canoa::api::identity_string("Ada"), "Ada");
    canoa::api::ping(); println!("{}", canoa::api::greet_person("Ada")); println!("{}", canoa::api::sum(20,22)); println!("{}", canoa::api::ratio(3.0)); println!("{}", canoa::api::choose(false));
    println!("{}", canoa::api::mix(255, -3, 4000000000, -5, u64::MAX)); println!("{}", canoa::api::grow(u64::MAX)); println!("{}", canoa::api::half(0.1) as f64); println!("{}", canoa::api::next_char('a') as u32);
    let data = canoa::api::summary(&[7, 8]); println!("{} {} {}", data[0], data[1], canoa::api::same_bytes(&[9])[0]);
    println!("{}", now(canoa::api::fetch_note(7)));
    for call in [|| { now(canoa::api::fetch_note(i64::MAX)); }, || { now(canoa::api::fetch_first(&[])); }] {
        let trap = std::panic::catch_unwind(call).unwrap_err();
        assert!(trap.is::<canoa::cn_rt::CnTrap>());
    }
}
fn now<T>(body: impl std::future::Future<Output = T>) -> T {
    let mut body = std::pin::pin!(body);
    match body.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("no wait was expected"),
    }
}
''', encoding='utf-8')
                program = output / ('entry.exe' if os.name == 'nt' else 'entry')
                run([rustc, '--edition=2024', '-D', 'warnings', entry, '-o', program], output)
                actual = run([program], output)
            elif target == 'swift':
                entry = output / 'entry.swift'
                entry.write_text('''import Foundation
@main struct Entry { @MainActor static func main() async {
    if CommandLine.arguments.contains("--invalid-int") { _ = sum(Int.max, 0); fatalError("invalid integer was accepted") }
    precondition(identityString("Ada") == "Ada");
    ping(); print(greetPerson("Ada")); print(sum(20,22)); print(ratio(3)); print(choose(false))
    print(mix(255, -3, 4000000000, -5, UInt64.max)); print(grow(UInt64.max)); print(Double(half(0.1))); print(nextChar("a").value); print(summary([7, 8])[0], summary([7, 8])[1], sameBytes([9])[0])
    print(await fetchNote(7))
} }
''', encoding='utf-8')
                program = output / 'entry'
                run([swiftc, '-parse-as-library', '-swift-version', '6', '-warnings-as-errors', *sorted(output.glob('*.swift')), '-o', program], output)
                actual = run([program], output)
                run([swiftc, '-parse-as-library', '-swift-version', '6', '-warnings-as-errors', '-default-isolation', 'MainActor', *sorted(output.glob('*.swift')), '-o', program], output)
                assert run([program], output) == EXPECTED
                invalid = subprocess.run([program, '--invalid-int'], cwd=output, capture_output=True, text=True, timeout=20)
                assert invalid.returncode != 0 and 'conversion out of range' in invalid.stderr, invalid.stderr[-3000:]
            else:
                jars = []
                for name in ['kotlin-compiler-embeddable', 'kotlin-stdlib', 'kotlin-script-runtime', 'kotlin-reflect', 'kotlin-daemon-embeddable', 'annotations', 'kotlinx-coroutines-core-jvm']:
                    matches = sorted(kotlin_lib.glob(f'{name}-[0-9]*.jar'))
                    if not matches:
                        matches = [path for path in [kotlin_lib / f'{name}.jar', kotlin_lib / f"{name.removesuffix('-embeddable')}.jar"] if path.is_file()]
                    assert matches, f'missing {name} in {kotlin_lib}'
                    jars.append(str(matches[0]))
                compiler = os.pathsep.join(jars)
                library = os.pathsep.join([jars[1], jars[5], jars[6]])
                entry = output / 'Entry.kt'
                entry.write_text(r'''fun main() {
    val trap = runCatching { example.api.sum(Long.MAX_VALUE, 0L) }.exceptionOrNull()
    check(trap?.javaClass?.simpleName == "CnTrap" && trap.message == "canoa: trap: conversion out of range")
    check(example.api.greetPerson("\uD800") == "Hello, \uFFFD")
    check(example.api.identityString("\uD800x\uDC00\uD83D\uDE00") == "\uFFFDx\uFFFD😀")
    example.api.ping(); println(example.api.greetPerson("Ada")); println(example.api.sum(20L,22L)); println(example.api.ratio(3.0)); println(example.api.choose(false))
    println(example.api.mix(255u, -3, 4000000000u, -5L, ULong.MAX_VALUE)); println(example.api.grow(ULong.MAX_VALUE)); println(example.api.half(0.1f).toDouble()); println(example.api.nextChar(97))
    val data = example.api.summary(byteArrayOf(7, 8)); println("${data[0]} ${data[1]} ${example.api.sameBytes(byteArrayOf(9))[0]}")
    check(runCatching { example.api.nextChar(0xD800) }.exceptionOrNull()?.message == "canoa: trap: invalid char")
    kotlinx.coroutines.runBlocking {
        println(example.api.fetchNote(7L))
        check(runCatching { example.api.fetchNote(Long.MAX_VALUE) }.exceptionOrNull()?.message == "canoa: trap: conversion out of range")
        check(runCatching { example.api.fetchFirst(byteArrayOf()) }.exceptionOrNull()?.message == "canoa: trap: index out of range")
    }
}
''', encoding='utf-8')
                classes = output / 'classes'
                run([java, '--enable-native-access=ALL-UNNAMED', '-cp', compiler, 'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler', '-no-stdlib', '-no-reflect', '-language-version', '2.2', '-api-version', '2.2', '-Werror', '-jvm-target', '21', '-cp', library, '-d', classes, *sorted(output.glob('*.kt'))], output)
                actual = run([java, '-cp', str(classes) + os.pathsep + library, 'EntryKt'], output)
            assert actual == EXPECTED, f'{target}: {actual!r}'
            print(f'public functions: {target} native caller passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('--node', default=shutil.which('node'))
    parser.add_argument('--rustc', default=shutil.which('rustc'))
    parser.add_argument('--swiftc', default=shutil.which('swiftc'))
    parser.add_argument('--java', default=shutil.which('java'))
    parser.add_argument('--kotlin-lib', type=Path, required=True)
    parser.add_argument('--target', action='append', choices=['ts', 'rust', 'swift', 'kotlin'])
    args = parser.parse_args()
    check(args.binary.resolve(), args.node, args.rustc, args.swiftc, args.java, args.kotlin_lib.resolve(), args.target or ['ts', 'rust', 'swift', 'kotlin'])
