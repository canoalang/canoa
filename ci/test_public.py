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

public type Button = { label: string, press: (todo: Todo) => int }
let kept: ((n: int) => int)? = null

public fn each(list: int[], act: (n: int) => int): int {
  let sum = 0
  for (const n of list) { sum += act(n) }
  return sum
}
public fn find(list: Todo[], test: (todo: Todo) => bool): Todo? {
  for (const todo of list) { if (test(todo)) { return todo } }
  return null
}
public fn keep(act: ((n: int) => int)?) { kept = act }
public fn fire(n: int): int { return kept == null ? 0 : kept(n) }
public fn adder(by: int): (n: int) => int { return (n) => n + by }
public fn maybe_adder(by: int?): ((n: int) => int)? {
  if (by == null) { return null }
  return adder(by)
}
public fn press(button: Button, id: int): int { return button.press({ id, title: button.label }) }
public fn button(label: string): Button { return { label, press: (todo) => todo.id } }
public fn twice(act: (run: (n: int) => int) => int): int { return act((n) => n * 2) }
public async fn wait(act: async (n: int) => int): int { return await act(2) }
public async fn later(by: int): (n: int) => int { return (n) => n + by }
public fn describe(error: Error): string { return error.message }
public fn fail(text: string): Error { return Error(text) }
public fn load(ok: bool): Result<int, Error> { return ok ? .Ok(1) : .Err(Error("no")) }

public enum Mode { On, Off(reason: string) }
impl Mode {
  fn toggle(&self) { self = match (self) { .On => .Off("t"), .Off(_) => .On } }
  fn set(&self, text: string): bool {
    self = .Off(text)
    return true
  }
}
public type Roll<T> = { items: T[], next?: int }
impl Roll<T> {
  fn first(self): T? { return self.items.at(0) }
  fn add(&self, item: T) { self.items.push(item) }
  fn one(item: T): Roll<T> { return { items: [item] } }
  fn map<U>(self, act: (item: T) => U): Roll<U> {
    return { items: self.items.map((item) => act(item)), next: self.next }
  }
}
public fn twin<T>(x: T): T[] { return [x, x] }
public fn position<T extends Equatable>(list: T[], item: T): int? { return list.indexOf(item) }
public fn biggest<T extends Comparable>(list: T[]): T? {
  let best: T? = null
  for (const item of list) { if (best == null || item > best) { best = item } }
  return best
}
public fn join<T extends Display>(list: T[]): string { return list.map((item) => `${item}`).join("-") }
public fn turn<T>(&a: T, &b: T) {
  const old = a
  a = b
  b = old
}
public fn none<T>(): T? { return null }
public fn group<K extends Hashable, V>(keys: K[], value: V): Map<K, V> {
  let out = Map<K, V>()
  for (const key of keys) { out.set(key, value) }
  return out
}
public type Ids = int[]
public type Pairs<A> = [A, A][]
public extern type When { ts`Date` rust`std::time::Duration` swift`Duration` kotlin`java.time.Duration` }
export extern type Hidden { ts`Date` rust`std::time::Duration` swift`Duration` kotlin`java.time.Duration` }
public fn pairs(ids: Ids): Pairs<int> { return ids.map((n) => [n, n + 1]) }
public fn same_time(when: When): When { return when }
public fn hidden_time(when: Hidden?): Hidden? { return when }
public enum Level { Low, High }
public const max_size: int = -3
public const greeting = "hi"
public const level: Level = .High
public const mark: char = 'x'
public const most: u64 = 18446744073709551615
public const rate: f32 = 0.5
public fn size_plus(): int {
  const maxSize = 5
  return maxSize + max_size
}
public fn bump(&n: int) { n += 1 }
public fn trade(&a: int, &b: int): int {
  const old = a
  a = b
  b = old
  return a - b
}
public fn tail(&s: string) { s += "x" }
public fn cut(&s: string, &n: int?): string? {
  n = (n ?? 0) + 1
  s += "y"
  return s == "y" ? null : s
}
public fn fill(&list: int[]?, &pair: [int, string]) {
  if (list != null) { list.push(pair[0]) } else { list = [1] }
  pair = [pair[0] + 1, pair[1]]
}
public fn next_adder(&n: int): (by: int) => int {
  n += 1
  return (by) => by + 1
}
public async fn tick(&n: int): int {
  n += 1
  return n * 2
}
'''
TYPES_EXPECTED = (
    '1:Ada 2:Lin\n1 of 2 done\n2:Bob\n0:blank\n10\n5 none\na 7\n2 1 3\n2\n0 12 1\nright\nAda 0\n4\n1 empty\n3\n12 Bob\n0 14 0\n7 9 true\n5 6 8 4 9\nbad worse no\nt true u\n2 1 5 -4\nax y 5\n1 2 1\n3 8 4 8\n1 2 2 1 2\n2 1 3 1-2 b a 2\n-3 2 hi 120 18446744073709551615 0.5\n4 5 6\n')
EXPECTED = 'ready\nHello, Ada\n42\n1.5\ntrue\n255 -3 4000000000 -5 18446744073709551615\n0\n0.05000000074505806\n98\n2 7 9\nnote 7\n'


def check(binary, node, cargo, swiftc, java, kotlin_lib, targets):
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
console.log(todos.each([1, 2, 3], n => n * 2), todos.find(list, todo => todo.id === 2).title);
console.log(todos.fire(7), (todos.keep(n => n * 2), todos.fire(7)), (todos.keep(null), todos.fire(7)));
console.log(todos.adder(3)(4), todos.maybeAdder(4)(5), todos.maybeAdder(null) === undefined);
console.log(todos.press({ label: "x", press: todo => todo.id }, 5), todos.button("y").press({ id: 6, title: "" }), todos.twice(run => run(4)), await todos.wait(async n => n * 2), (await todos.later(4))(5));
console.log(todos.describe(todos.fail("bad")), todos.describe({ name: "Error", message: "worse" }), todos.load(false).error.message);
let mode = todos.Mode_toggle({ kind: "On" }); const set = todos.Mode_set(mode, "u"); console.log(mode.reason, set.result, set.p0.reason);
const traded = todos.trade(5, 1); console.log(todos.bump(1), traded.p0, traded.p1, traded.result);
const cut = todos.cut("", 4); console.log(todos.tail("a"), cut.p0, cut.p1); assert.equal(cut.result, undefined);
const filled = todos.fill(null, [1, "p"]); const again = todos.fill(filled.p0, filled.p1); console.log(again.p0.join(" "), again.p1[0] - 2);
const made = todos.nextAdder(2); const ticked = await todos.tick(3); console.log(made.p0, made.result(7), ticked.p0, ticked.result);
const copy = value => value, same = (a, b) => a === b, show = value => String(value);
const page = { items: [], next: 2 }; todos.Roll_add(page, 1, copy); const mapped = todos.Roll_map(page, n => n + 1, copy, copy);
console.log(todos.Roll_first(page, copy), mapped.items[0], mapped.next, todos.Roll_one(1, copy).items[0], todos.twin(1, copy).length);
const turned = todos.turn("a", "b", copy); assert.equal(todos.none(copy), undefined);
console.log(todos.twin(1, copy).length, todos.position([1, 2], 2, copy, same), todos.biggest([1, 3], copy, same, (a, b) => a - b), todos.join([1, 2], copy, show, show), turned.p0, turned.p1, todos.group(["x", "y"], 1, copy, copy, same).size);
assert.throws(() => todos.Roll_first({ items: [], next: 0.5 }, copy), error => error.message.includes("conversion out of range"));
console.log(todos.maxSize, todos.sizePlus(), todos.greeting, todos.mark, String(todos.most), todos.rate); assert.equal(todos.level, "High");
const pairs = todos.pairs([3]), when = new Date(5); console.log(pairs[0][1], todos.sameTime(when).getTime(), todos.hiddenTime(new Date(6)).getTime());
for (const bad of [() => todos.bump(0.5), () => todos.cut("", 0.5), () => todos.fill([0.5], [1, ""]), () => todos.nextAdder(1).result(0.5)])
  assert.throws(bad, error => error.message.includes("conversion out of range"));
for (const bad of [() => todos.each([1], () => 0.5), () => todos.adder(1)(0.5), () => todos.maybeAdder(1)(0.5), () => todos.twice(run => run(0.5)), () => (todos.keep(() => 0.5), todos.fire(1))])
  assert.throws(bad, error => error.message.includes("conversion out of range"));
await assert.rejects(() => todos.wait(async () => 0.5), error => error.message.includes("conversion out of range"));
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
    canoa::cn_isolate();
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
    use std::rc::Rc;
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
    let list = [Todo { id: 2, title: "Bob".to_string(), done: false, note: None }];
    println!("{} {}", each(&[1, 2, 3], Rc::new(|n| n * 2)), find(&list, Rc::new(|todo| todo.id == 2)).unwrap().title);
    let idle = fire(7); keep(Some(Rc::new(|n| n * 2))); let doubled = fire(7); keep(None); println!("{idle} {doubled} {}", fire(7));
    println!("{} {} {}", adder(3)(4), maybe_adder(Some(4)).unwrap()(5), maybe_adder(None).is_none());
    println!("{} {} {} {} {}", press(&Button { label: "x".to_string(), press: Rc::new(|todo| todo.id) }, 5), (button("y").press)(&Todo::blank(6)), twice(Rc::new(|run| run(4))), now(wait(Rc::new(|n| Box::pin(async move { n * 2 })))), now(later(4))(5));
    println!("{} {} {}", describe(&fail("bad")), describe(&canoa::cn_rt::CnError::new("worse")), load(false).unwrap_err().message);
    let mut mode = Mode::On; mode.toggle(); let Mode::Off { reason } = mode.clone() else { panic!() }; print!("{reason} {} ", mode.set("u")); let Mode::Off { reason } = mode else { panic!() }; println!("{reason}");
    let (mut n, mut a, mut b) = (1, 5, 1); bump(&mut n); let left = trade(&mut a, &mut b); println!("{n} {a} {b} {left}");
    let (mut s, mut empty, mut n) = ("a".to_string(), String::new(), Some(4)); tail(&mut s); assert!(cut(&mut empty, &mut n).is_none()); println!("{s} {empty} {}", n.unwrap());
    let (mut numbers, mut pair) = (None, (1, "p".to_string())); fill(&mut numbers, &mut pair); fill(&mut numbers, &mut pair); let numbers = numbers.unwrap(); println!("{} {} {}", numbers[0], numbers[1], pair.0 - 2);
    let (mut n, mut m) = (2, 3); let made = next_adder(&mut n); let ticked = now(tick(&mut m)); println!("{n} {} {m} {ticked}", made(7));
    let mut page = Roll { items: vec![], next: Some(2) }; page.add(&1i64); let mapped = page.map(Rc::new(|n| *n + 1));
    println!("{} {} {} {} {}", page.first().unwrap(), mapped.items[0], mapped.next.unwrap(), Roll::one(&1i64).items[0], twin(&1i64).len());
    let (mut x, mut y) = ("a".to_string(), "b".to_string()); turn(&mut x, &mut y); assert!(none::<i64>().is_none());
    println!("{} {} {} {} {x} {y} {}", twin(&1i64).len(), position(&[1i64, 2], &2).unwrap(), biggest(&[1i64, 3]).unwrap(), join(&[1i64, 2]), group(&["x".to_string(), "y".to_string()], &1i64).keys().len());
    assert!(LEVEL == Level::High); println!("{MAX_SIZE} {} {GREETING} {} {MOST} {RATE}", size_plus(), MARK as u32);
    let ids: Ids = vec![3]; let pairs: Pairs<i64> = pairs(&ids); let when: When = std::time::Duration::from_millis(5); println!("{} {} {}", pairs[0].1, same_time(&when).as_millis(), hidden_time(Some(&std::time::Duration::from_millis(6))).unwrap().as_millis());
    for call in [|| { Roll::<i64> { items: vec![], next: Some(i64::MAX) }.first(); }, || { bump(&mut i64::MAX.clone()); }, || { cut(&mut String::new(), &mut Some(i64::MAX)); }, || { fill(&mut Some(vec![i64::MAX]), &mut (1, String::new())); }, || { total(&[vec![1], vec![i64::MAX]]); }, || { maybe(Some(i64::MAX)); }, || { swap(&(i64::MAX, String::new())); }, || { Todo { id: i64::MAX, title: String::new(), done: false, note: None }.label(); },
        || { area(&Shape::Circle { center: Point { x: 0, y: i64::MIN }, radius: 1.0 }); }, || { shift(&mut Point { x: i64::MAX, y: 0 }, 1); }, || { now(size(&[i64::MAX])); },
        || { each(&[1], Rc::new(|_| i64::MAX)); }, || { adder(1)(i64::MAX); }, || { maybe_adder(Some(1)).unwrap()(i64::MAX); }, || { twice(Rc::new(|run| run(i64::MAX))); }, || { keep(Some(Rc::new(|_| i64::MAX))); fire(1); }, || { now(wait(Rc::new(|_| Box::pin(async { i64::MAX })))); }] {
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
                program = output / 'target/debug' / ('entry.exe' if os.name == 'nt' else 'entry')
                (output / 'Cargo.toml').write_text('''[package]
name = "entry"
version = "0.0.0"
edition = "2024"
[[bin]]
name = "entry"
path = "entry.rs"
[dependencies]
tokio = { version = "1.54.1", features = ["rt", "sync", "time"] }
''', encoding='utf-8')
                run([cargo, 'rustc', '--quiet', '--', '-D', 'warnings'], output)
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
    if CommandLine.arguments.contains("--invalid-result") { _ = each([1]) { _ in Int.max }; fatalError("invalid integer was accepted") }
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
    print(each([1, 2, 3]) { $0 * 2 }, find(list) { $0.id == 2 }!.title)
    let idle = fire(7); keep { $0 * 2 }; let doubled = fire(7); keep(nil); print(idle, doubled, fire(7))
    print(adder(3)(4), maybeAdder(4)!(5), maybeAdder(nil) == nil)
    print(press(Button(label: "x", press: { $0.id }), 5), button("y").press(Todo.blank(6)), twice { $0(4) }, await wait { $0 * 2 }, await later(4)(5))
    guard case .err(let failed) = load(false) else { fatalError("load") }
    print(describe(fail("bad")), describe(CnError("worse")), failed.message)
    var mode = Mode.on; mode.toggle(); guard case .off(let first) = mode else { fatalError("mode") }; let changed = mode.set("u")
    guard case .off(let second) = mode else { fatalError("mode") }; print(first, changed, second)
    var n = 1, a = 5, b = 1; bump(&n); let left = trade(&a, &b); print(n, a, b, left)
    var s = "a", empty = "", some: Int? = 4; tail(&s); precondition(cut(&empty, &some) == nil); print(s, empty, some!)
    var numbers: [Int]? = nil, both = CnTuple2(1, "p"); fill(&numbers, &both); fill(&numbers, &both); print(numbers![0], numbers![1], both.p0 - 2)
    var start = 2, count = 3; let made = nextAdder(&start); let ticked = await tick(&count); print(start, made(7), count, ticked)
    var page = Roll<Int>(items: [], next: 2); page.add(1); let mapped = page.map { $0 + 1 }; print(page.first()!, mapped.items[0], mapped.next!, Roll.one(1).items[0], twin(1).count)
    var x = "a", y = "b"; turn(&x, &y); let nothing: Int? = none(); precondition(nothing == nil)
    print(twin(1).count, position([1, 2], 2)!, biggest([1, 3])!, join([1, 2]), x, y, group(["x", "y"], 1).cnSize)
    precondition(level == .high); print(maxSize, sizePlus(), greeting, mark.value, most, rate)
    let ids: Ids = [3]; let both2: Pairs<Int> = pairs(ids); let when: When = .seconds(5); print(both2[0].p1, sameTime(when).components.seconds, hiddenTime(.seconds(6))!.components.seconds)
} }
''', encoding='utf-8')
                program = output / 'entry'
                run([swiftc, '-parse-as-library', '-swift-version', '6', '-warnings-as-errors', *sorted(output.glob('*.swift')), '-o', program], output)
                actual = run([program], output)
                run([swiftc, '-parse-as-library', '-swift-version', '6', '-warnings-as-errors', '-default-isolation', 'MainActor', *sorted(output.glob('*.swift')), '-o', program], output)
                assert run([program], output) == EXPECTED + TYPES_EXPECTED
                for argument in ['--invalid-int', '--invalid-part', '--invalid-result']:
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
    println("${example.todos.each(listOf(1L, 2L, 3L)) { it * 2 }} ${example.todos.find(list) { it.id == 2L }!!.title}")
    val idle = example.todos.fire(7L); example.todos.keep { it * 2 }; val doubled = example.todos.fire(7L); example.todos.keep(null); println("$idle $doubled ${example.todos.fire(7L)}")
    println("${example.todos.adder(3L)(4L)} ${example.todos.maybeAdder(4L)!!(5L)} ${example.todos.maybeAdder(null) == null}")
    println("${example.todos.press(example.todos.Button("x") { it.id }, 5L)} ${example.todos.button("y").press(example.todos.Todo.blank(6L))} ${example.todos.twice { run -> run(4L) }} ${example.todos.wait { it * 2 }} ${example.todos.later(4L)(5L)}")
    println("${example.todos.describe(example.todos.fail("bad"))} ${example.todos.describe(example.CnError("Error", "worse"))} ${(example.todos.load(false) as example.Result.Err).error.message}")
    val mode = example.todos.Mode.On.let { (it as example.todos.Mode).toggle() }; val set = mode.set("u")
    println("${(mode as example.todos.Mode.Off).reason} ${set.result} ${(set.p0 as example.todos.Mode.Off).reason}")
    val traded = example.todos.trade(5L, 1L); println("${example.todos.bump(1L)} ${traded.p0} ${traded.p1} ${traded.result}")
    val s = StringBuilder("a"); val empty = StringBuilder(); example.todos.tail(s); val cut = example.todos.cut(empty, 4L); check(cut.result == null); println("$s $empty ${cut.p1}")
    val filled = example.todos.fill(null, example.CnTuple2(1L, "p")); val again = example.todos.fill(filled.p0, filled.p1); println("${again.p0!!.joinToString(" ")} ${again.p1.v0 - 2}")
    val made = example.todos.nextAdder(2L); val ticked = example.todos.tick(3L); println("${made.p0} ${made.result(7L)} ${ticked.p0} ${ticked.result}")
    val copy = { n: Long -> n }; val text = { s: String -> s }; val same = { a: Long, b: Long -> a == b }; val show = { n: Long -> n.toString() }; val longs = { ArrayList<Long>() }; val strings = { ArrayList<String>() }
    val page = example.todos.Roll<Long>(mutableListOf(), 2L); page.add(1L, copy, longs); val mapped = page.map({ it + 1L }, copy, copy, longs, longs)
    println("${page.first(copy, longs)} ${mapped.items[0]} ${mapped.next} ${example.todos.Roll.one(1L, copy, longs).items[0]} ${example.todos.twin(1L, copy, longs).size}")
    val turned = example.todos.turn("a", "b", text, strings); check(example.todos.none<Long>(copy, longs) == null)
    println("${example.todos.twin(1L, copy, longs).size} ${example.todos.position(listOf(1L, 2L), 2L, copy, same, longs)} ${example.todos.biggest(listOf(1L, 3L), copy, same, { a, b -> a.compareTo(b).toLong() }, longs)} ${example.todos.join(listOf(1L, 2L), copy, show, show, longs)} ${turned.p0} ${turned.p1} ${example.todos.group(listOf("x", "y"), 1L, text, copy, { a, b -> a == b }, strings, longs).size}")
    check(example.todos.level == example.todos.Level.High); println("${example.todos.maxSize} ${example.todos.sizePlus()} ${example.todos.greeting} ${example.todos.mark} ${example.todos.most} ${example.todos.rate}")
    val ids: example.todos.Ids = mutableListOf(3L); val pairs: example.todos.Pairs<Long> = example.todos.pairs(ids); val time: example.todos.When = java.time.Duration.ofMillis(5); println("${pairs[0].v1} ${example.todos.sameTime(time).toMillis()} ${example.todos.hiddenTime(java.time.Duration.ofMillis(6))!!.toMillis()}")
    check(example.todos.total(emptyList()) == 0L && example.todos.sumMap(emptyMap()) == 0L && example.todos.letters(emptySet()) == 0L)
    check(example.todos.word("\uD800") == "\uFFFD")
    val big = Long.MAX_VALUE
    for (bad in listOf<() -> Unit>({ example.todos.total(listOf(mutableListOf(big))) }, { example.todos.maybe(big) }, { example.todos.sumMap(mapOf("a" to big)) }, { example.todos.swap(example.CnTuple2(big, "")) },
        { example.todos.Todo(big, "", false, null).label() }, { example.todos.area(example.todos.Shape.Circle(example.todos.Point(0L, big), 1.0)) }, { example.todos.shift(example.todos.Point(big, 0L), 1L) },
        { example.todos.Roll<Long>(mutableListOf(), big).first(copy, longs) }, { example.todos.bump(big) }, { example.todos.cut(StringBuilder(), big) }, { example.todos.fill(mutableListOf(big), example.CnTuple2(1L, "")) }, { example.todos.nextAdder(1L).result(big) },
        { example.todos.each(listOf(1L)) { big } }, { example.todos.adder(1L)(big) }, { example.todos.maybeAdder(1L)!!(big) }, { example.todos.twice { run -> run(big) } }, { example.todos.keep { big }; example.todos.fire(1L) }))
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
    parser.add_argument('--cargo', default=shutil.which('cargo'))
    parser.add_argument('--swiftc', default=shutil.which('swiftc'))
    parser.add_argument('--java', default=shutil.which('java'))
    parser.add_argument('--kotlin-lib', type=Path, required=True)
    parser.add_argument('--target', action='append', choices=['ts', 'rust', 'swift', 'kotlin'])
    args = parser.parse_args()
    check(args.binary.resolve(), args.node, args.cargo, args.swiftc, args.java, args.kotlin_lib.resolve(), args.target or ['ts', 'rust', 'swift', 'kotlin'])
