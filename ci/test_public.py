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
TYPES = '''public enum Align: string { Left = "left", Right = "right" }
public type Point = { x: int, y: int }
public enum Shape { Dot, Circle(center: Point, radius: float), Poly(points: Point[], align: Align?) }
public type Todo = { id: int, title: string, done: bool = false, note?: string }
public type Page<T> = { items: T[], next?: int }

impl Todo {
  fn label(self): string { return `${self.id}:${self.title}` }
  fn rename(&self, title: string) { self.title = title }
  fn blank(id: int): Todo { return { id, title: "blank" } }
}

public fn add_todo(&list: Todo[], title: string): Todo {
  const todo: Todo = { id: list.length + 1, title }
  list.push(todo)
  return todo
}
public fn progress(list: Todo[]): string {
  let done = 0
  for (const todo of list) {
    if (todo.done) { done++ }
  }
  return `${done} of ${list.length} done`
}
public fn total(rows: int[][]): int {
  let sum = 0
  for (const row of rows) { for (const n of row) { sum += n } }
  return sum
}
public fn maybe(value: int?): int? { return value }
public fn word(value: string?): string { return value ?? "none" }
public fn swap(pair: [int, string]): [string, int] { return [pair[1], pair[0]] }
public fn count(words: string[]): Map<string, int> {
  let out = Map<string, int>()
  for (const word of words) { out.set(word, (out.get(word) ?? 0) + 1) }
  return out
}
public fn sum_map(map: Map<string, int>): int {
  let sum = 0
  for (const value of map.values()) { sum += value }
  return sum
}
public fn letters(set: Set<char>): int { return set.size }
public fn area(shape: Shape): float {
  return match (shape) {
    .Dot => 0.0,
    .Circle(_, radius) => radius * radius * 3.0,
    .Poly(points, _) => float(points.length),
  }
}
public fn flip(align: Align): Align { return align == .Left ? .Right : .Left }
public fn first(page: Page<Todo>): string { return `${page.items[0].title} ${page.next ?? 0}` }
public fn shift(&point: Point, by: int) { point.x += by }
public fn parse(text: string): Result<int, string> { return text == "" ? .Err("empty") : .Ok(1) }
public async fn size(list: int[]): int { return list.length }
'''
TYPES_EXPECTED = (
    '1:Ada 2:Lin\n1 of 2 done\n2:Bob\n0:blank\n10\n5 none\na 7\n2 1 3\n2\n0 12 1\nright\nAda 0\n4\n1 empty\n3\n')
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
        (root / 'src/todos.cn').write_text(TYPES, encoding='utf-8')
        for target in targets:
            output = root / target
            run([binary, 'build', '--target', target, '--out-dir', output], root)
            if target == 'ts':
                entry = output / 'Entry.mjs'
                entry.write_text(r'''import assert from "node:assert/strict";
import { greetPerson, identityString, sum, ratio, choose, ping, mix, grow, half, nextChar, summary, sameBytes, fetchNote, fetchFirst } from "./src/api.cn.ts";
import * as todos from "./src/todos.cn.ts";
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
const list = []; const ada = todos.addTodo(list, "Ada"); todos.addTodo(list, "Lin"); console.log(list.map(todos.Todo_label).join(" "));
list[0].done = true; assert.equal(ada.done, false); console.log(todos.progress(list));
todos.Todo_rename(list[1], "Bob"); console.log(todos.Todo_label(list[1])); console.log(todos.Todo_label(todos.Todo_blank(0)));
console.log(todos.total([[1, 2], [3, 4]])); console.log(todos.maybe(5), todos.word(null)); console.log(todos.swap([7, "a"]).join(" "));
const counts = todos.count(["x", "y", "x"]); console.log(counts.get("x"), counts.get("y"), todos.sumMap(counts)); console.log(todos.letters(new Set([97, 98])));
const center = { x: 1, y: 2 }; console.log(todos.area({ kind: "Dot" }), todos.area({ kind: "Circle", center, radius: 2 }), todos.area({ kind: "Poly", points: [center], align: undefined }));
console.log(todos.flip("left")); console.log(todos.first({ items: list })); todos.shift(center, 3); console.log(center.x);
console.log(todos.parse("a").value, todos.parse("").error); console.log(await todos.size([1, 2, 3]));
assert.equal(todos.maybe(null), undefined); assert.ok(Object.is(todos.maybe(-0), 0)); assert.equal(todos.word("\ud800"), "\ufffd");
for (const bad of [() => todos.total([[1], [1.5]]), () => todos.maybe(1.5), () => todos.sumMap(new Map([["a", NaN]])), () => todos.swap([1.5, "a"]), () => todos.progress([{ ...ada, id: 0.5 }]),
  () => todos.Todo_label({ ...ada, id: 0.5 }), () => todos.first({ items: [{ ...ada, id: 0.5 }] }), () => todos.area({ kind: "Circle", center: { x: 1, y: 0.5 }, radius: 1 }), () => todos.shift({ x: 0.5, y: 0 }, 1)])
  assert.throws(bad, error => error[Symbol.for("canoa.trap")] === true && error.message.includes("conversion out of range"));
assert.throws(() => todos.letters(new Set([0xD800])), error => error.message.includes("invalid char"));
await assert.rejects(() => todos.size([1.5]), error => error.message.includes("conversion out of range"));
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
    types();
}
fn types() {
    use canoa::todos::*;
    let mut list = Vec::new();
    let ada = add_todo(&mut list, "Ada"); add_todo(&mut list, "Lin"); println!("{} {}", list[0].label(), list[1].label());
    list[0].done = true; assert!(!ada.done); println!("{}", progress(&list));
    list[1].rename("Bob"); println!("{}", list[1].label()); println!("{}", Todo::blank(0).label());
    println!("{}", total(&[vec![1, 2], vec![3, 4]])); println!("{} {}", maybe(Some(5)).unwrap(), word(None)); let pair = swap(&(7, "a".to_string())); println!("{} {}", pair.0, pair.1);
    let counts = count(&["x".to_string(), "y".to_string(), "x".to_string()]); println!("{} {} {}", counts.get(&"x".to_string()).unwrap(), counts.get(&"y".to_string()).unwrap(), sum_map(&counts));
    println!("{}", letters(&canoa::cn_rt::CnSet::from_values(vec!['a', 'b'])));
    let mut center = Point { x: 1, y: 2 }; println!("{} {} {}", area(&Shape::Dot), area(&Shape::Circle { center: center.clone(), radius: 2.0 }), area(&Shape::Poly { points: vec![center.clone()], align: None }));
    println!("{}", flip(Align::Left).raw()); println!("{}", first(&Page { items: list, next: None })); shift(&mut center, 3); println!("{}", center.x);
    println!("{} {}", parse("a").unwrap(), parse("").unwrap_err()); println!("{}", now(size(&[1, 2, 3])));
    for call in [|| { total(&[vec![1], vec![i64::MAX]]); }, || { maybe(Some(i64::MAX)); }, || { swap(&(i64::MAX, String::new())); }, || { Todo { id: i64::MAX, title: String::new(), done: false, note: None }.label(); },
        || { area(&Shape::Circle { center: Point { x: 0, y: i64::MIN }, radius: 1.0 }); }, || { shift(&mut Point { x: i64::MAX, y: 0 }, 1); }, || { now(size(&[i64::MAX])); }] {
        let trap = std::panic::catch_unwind(call).unwrap_err();
        assert_eq!(trap.downcast_ref::<canoa::cn_rt::CnTrap>().unwrap().line, "canoa: trap: conversion out of range");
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
    if CommandLine.arguments.contains("--invalid-part") { _ = total([[1], [Int.max]]); fatalError("invalid integer was accepted") }
    var list: [Todo] = []
    let ada = addTodo(&list, "Ada"); _ = addTodo(&list, "Lin"); print(list[0].label(), list[1].label())
    list[0].done = true; precondition(!ada.done); print(progress(list))
    list[1].rename("Bob"); print(list[1].label()); print(Todo.blank(0).label())
    print(total([[1, 2], [3, 4]])); print(maybe(5)!, word(nil)); let pair = swap(CnTuple2(7, "a")); print(pair.p0, pair.p1)
    let counts = count(["x", "y", "x"]); print(counts.cnGet("x")!, counts.cnGet("y")!, sumMap(counts)); print(letters(CnSet(values: ["a", "b"])))
    var center = Point(x: 1, y: 2); print(Int(area(.dot)), Int(area(.circle(center: center, radius: 2))), Int(area(.poly(points: [center], align: nil))))
    print(flip(.left).rawValue); print(first(Page(items: list, next: nil))); shift(&center, 3); print(center.x)
    guard case .ok(let value) = parse("a"), case .err(let error) = parse("") else { fatalError("parse") }
    print(value, error); print(await size([1, 2, 3]))
} }
''', encoding='utf-8')
                program = output / 'entry'
                run([swiftc, '-parse-as-library', '-swift-version', '6', '-warnings-as-errors', *sorted(output.glob('*.swift')), '-o', program], output)
                actual = run([program], output)
                run([swiftc, '-parse-as-library', '-swift-version', '6', '-warnings-as-errors', '-default-isolation', 'MainActor', *sorted(output.glob('*.swift')), '-o', program], output)
                assert run([program], output) == EXPECTED + TYPES_EXPECTED
                for argument in ['--invalid-int', '--invalid-part']:
                    invalid = subprocess.run([program, argument], cwd=output, capture_output=True, text=True, timeout=20)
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
        types()
    }
}
suspend fun types() {
    val list = mutableListOf<example.todos.Todo>()
    val ada = example.todos.addTodo(list, "Ada"); example.todos.addTodo(list, "Lin"); println("${list[0].label()} ${list[1].label()}")
    list[0].done = true; check(!ada.done); println(example.todos.progress(list))
    list[1].rename("Bob"); println(list[1].label()); println(example.todos.Todo.blank(0L).label())
    println(example.todos.total(listOf(mutableListOf(1L, 2L), mutableListOf(3L, 4L)))); println("${example.todos.maybe(5L)} ${example.todos.word(null)}")
    val pair = example.todos.swap(example.CnTuple2(7L, "a")); println("${pair.v0} ${pair.v1}")
    val counts = example.todos.count(listOf("x", "y", "x")); println("${counts["x"]} ${counts["y"]} ${example.todos.sumMap(counts)}"); println(example.todos.letters(setOf(97, 98)))
    val center = example.todos.Point(1L, 2L)
    println("${example.todos.area(example.todos.Shape.Dot).toLong()} ${example.todos.area(example.todos.Shape.Circle(center, 2.0)).toLong()} ${example.todos.area(example.todos.Shape.Poly(mutableListOf(center), null)).toLong()}")
    println(example.todos.flip(example.todos.Align.Left).raw); println(example.todos.first(example.todos.Page(list, null))); example.todos.shift(center, 3L); println(center.x)
    println("${(example.todos.parse("a") as example.Result.Ok).value} ${(example.todos.parse("") as example.Result.Err).error}"); println(example.todos.size(listOf(1L, 2L, 3L)))
    check(example.todos.total(emptyList()) == 0L && example.todos.sumMap(emptyMap()) == 0L && example.todos.letters(emptySet()) == 0L)
    check(example.todos.word("\uD800") == "\uFFFD")
    val big = Long.MAX_VALUE
    for (bad in listOf<() -> Unit>({ example.todos.total(listOf(mutableListOf(big))) }, { example.todos.maybe(big) }, { example.todos.sumMap(mapOf("a" to big)) }, { example.todos.swap(example.CnTuple2(big, "")) },
        { example.todos.Todo(big, "", false, null).label() }, { example.todos.area(example.todos.Shape.Circle(example.todos.Point(0L, big), 1.0)) }, { example.todos.shift(example.todos.Point(big, 0L), 1L) }))
        check(runCatching(bad).exceptionOrNull()?.message == "canoa: trap: conversion out of range")
    check(runCatching { example.todos.letters(setOf(0xD800)) }.exceptionOrNull()?.message == "canoa: trap: invalid char")
}
''', encoding='utf-8')
                classes = output / 'classes'
                run([java, '--enable-native-access=ALL-UNNAMED', '-cp', compiler, 'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler', '-no-stdlib', '-no-reflect', '-language-version', '2.2', '-api-version', '2.2', '-Werror', '-jvm-target', '21', '-cp', library, '-d', classes, *sorted(output.glob('*.kt'))], output)
                actual = run([java, '-cp', str(classes) + os.pathsep + library, 'EntryKt'], output)
            assert actual == EXPECTED + TYPES_EXPECTED, f'{target}: {actual!r}'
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
