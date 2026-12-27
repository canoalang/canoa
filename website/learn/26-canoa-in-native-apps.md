# 26. Canoa inside a native app

You do not have to write a whole program in Canoa. Often the best start is one part of an app that
exists: the rules for a price, a discount or a form, which must be the same on the web, on the
server and on the phones. You write that part once in Canoa, and each app calls it as if it were
code of its own language.

This chapter builds such a library and calls it from Node, a Cargo crate, a Swift package, a Gradle
project and a Vite project. It also shows what happens at the border, and how to change the library
without breaking the apps.

## Contents

- [A library](#a-library)
- [What the apps see](#what-the-apps-see)
- [Two ways to build](#two-ways-to-build)
- [Node](#node)
- [Cargo](#cargo)
- [Swift package](#swift-package)
- [Gradle](#gradle)
- [Vite](#vite)
- [Add Canoa to a project](#add-canoa-to-a-project)
- [The border checks the values](#the-border-checks-the-values)
- [Who owns a value](#who-owns-a-value)
- [Results and traps](#results-and-traps)
- [Async functions and callbacks](#async-functions-and-callbacks)
- [Threads](#threads)
- [What can be public](#what-can-be-public)
- [Change the library](#change-the-library)
- [Not in 0.1](#not-in-01)
- [Reference](#reference)
- [Exercises](#exercises)

## A library

A package without `"main"` is a library. This one lists all four targets:

<!-- test: shell -->
```sh
mkdir market && cd market && mkdir pricing && cd pricing
```

<!-- test: write canoa.json -->
```json
{
  "name": "pricing",
  "src": "src",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Pricing" },
    "kotlin": { "package": "dev.example.pricing", "platform": "jvm" }
  }
}
```

`export` makes a name visible to other Canoa modules. `public` goes further: the name is part of the
library for native code, with a fixed name and fixed types on each target.

<!-- test: write src/receipt.cn -->
```canoa
public type Line = { name: string, cents: int, count: int = 1 }

public type Receipt = { lines: Line[], total: int, note?: string }

public enum Discount { None, Share(part: float), Member(card: string) }

public const currency = "EUR"

public fn formatCents(cents: int): string {
  const rest = string(cents % 100).padStart(2, "0")
  return `${cents.div(100)}.${rest} ${currency}`
}

public fn addLine(&lines: Line[], line: Line) {
  const at = lines.findIndex((old) => old.name == line.name && old.cents == line.cents)
  if (at == null) {
    lines.push(line)
  } else {
    lines[at].count += line.count
  }
}

public fn makeReceipt(lines: Line[], discount: Discount): Result<Receipt, string> {
  const sum = lines.reduce((sum, line) => sum + line.cents * line.count, 0)
  match (discount) {
    .None => {
      return .Ok({ lines, total: sum })
    }
    .Share(part) => {
      if (part < 0 || part > 1) {
        return .Err(`${part} is not a part of the price`)
      }
      return .Ok({ lines, total: Math.round(float(sum) * (1 - part)), note: "discount" })
    }
    .Member(card) => {
      return .Ok({ lines, total: sum - Math.min(sum, 500), note: `card ${card}` })
    }
  }
}

test "a line with the same name and price is counted" {
  let lines: Line[] = [{ name: "rope", cents: 1250 }]
  addLine(&lines, { name: "rope", cents: 1250, count: 2 })
  addLine(&lines, { name: "hook", cents: 300 })
  assertEqual(lines.map((line) => line.count), [3, 1])
}

test "a discount never gives money back" {
  const lines: Line[] = [{ name: "hook", cents: 300 }]
  assertEqual(makeReceipt(lines, .Member("7")).map((receipt) => receipt.total), .Ok(0))
  assertEqual(makeReceipt(lines, .Share(0.1)).map((receipt) => receipt.total), .Ok(270))
  assertEqual(makeReceipt(lines, .Share(2)).ok(), null)
}
```

The tests belong to the library. They run without any app, and `canoa test` runs them on every
target:

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok a line with the same name and price is counted
ok a discount never gives money back
```

## What the apps see

`canoa sync` writes the native side of each `public` name into `.canoa/api/`, one file for each
target:

<!-- test: shell -->
```sh
canoa sync
cat .canoa/api/rust.txt
```

<!-- test: stdout -->
```text
canoa-api 1 rust

module receipt
enum Discount: pub enum Discount { None, Share { part: f64 }, Member { card: String } }
type Line: pub struct Line { pub name: String, pub cents: i64, pub count: i64 }
type Receipt: pub struct Receipt { pub lines: ::std::vec::Vec<Line>, pub total: i64, pub note: ::std::option::Option<String> }
fn addLine: pub fn add_line(lines: &mut ::std::vec::Vec<Line>, line: &Line) [free]
const currency: pub const CURRENCY: &'static str
fn formatCents: pub fn format_cents(cents: i64) -> String [free]
fn makeReceipt: pub fn make_receipt(lines: &[Line], discount: &Discount) -> ::std::result::Result<Receipt, String> [free]
```

The same function on all four:

| Target | `makeReceipt` |
| --- | --- |
| TypeScript | `makeReceipt(lines: readonly Line[], discount: Discount): CnResult<Receipt, string>` |
| Rust | `make_receipt(lines: &[Line], discount: &Discount) -> Result<Receipt, String>` |
| Swift | `makeReceipt(_ lines: [Line], _ discount: Discount) -> CnResult<Receipt, String>` |
| Kotlin | `makeReceipt(lines: List<Line>, discount: Discount): Result<Receipt, String>` |

And the types:

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| a function `addLine` | `addLine` | `add_line` | `addLine`, no labels | `addLine` |
| a record `Line` | an object type | a `struct` | a `struct` | a `class` |
| `note?: string` | `note?: string` | `Option<String>` | `String?` | `String?` |
| an enum value `.Share(0.1)` | `{ kind: "Share", part: 0.1 }` | `Discount::Share { part: 0.1 }` | `.share(part: 0.1)` | `Discount.Share(0.1)` |
| `.None` of an enum | `{ kind: "None" }` | `Discount::None` | `.none` | `Discount.None` |
| `Result` | `{ kind: "Ok", value }`, `{ kind: "Err", error }` | `Result` | `.ok(...)`, `.err(...)` | `Result.Ok`, `Result.Err` |
| `const currency` | `currency` | `CURRENCY` | `currency` | `currency` |

There is no wrapper object and no conversion to JSON. A `Line` is a normal struct or object of the
language, and the app can make one, print one or put it into its own collections.
[The native boundary](../guide/native-boundary.md) has the table for every other type.

**Default values do not cross.** `count: int = 1` helps Canoa callers. Native code writes every
field and passes every argument. For an optional one it passes `undefined`, `None`, `nil` or `null`.

## Two ways to build

`canoa build` writes source files of the target, and the compiler of the app compiles them together
with the rest. There are two ways to connect the two:

1. **Build the library into the app.** Run `canoa build --target ts --out-dir <folder of the app>` in
   the library. This is the shortest way, good for a script or a first try.
2. **Give the app a `canoa.json`.** It lists the library under `"dependencies"`, and the build of the
   app starts the Canoa compiler. After a change of the library, the next build of the app has it.
   Use this for real projects.

The Node example uses the first way, all others the second.

## Node

<!-- test: shell -->
```sh
mkdir ../till
canoa build --target ts --out-dir ../till/pricing
cd ../till && find . -type f | sort
```

<!-- test: stdout -->
```text
./pricing/.canoa-manifest.json
./pricing/cn_rt.ts
./pricing/src/receipt.cn.ts
```

`receipt.cn.ts` is your module, `cn_rt.ts` is the small runtime that all modules share. Both are
plain TypeScript with written types:

<!-- test: write till.ts -->
```ts
import { addLine, formatCents, makeReceipt, type Line } from "./pricing/src/receipt.cn.ts";

const lines: Line[] = [{ name: "rope", cents: 1250, count: 1 }];
addLine(lines, { name: "hook", cents: 300, count: 2 });

for (const part of [0.1, 2]) {
  const result = makeReceipt(lines, { kind: "Share", part });
  if (result.kind === "Ok") {
    console.log(formatCents(result.value.total), result.value.note);
  } else {
    console.log(result.error);
  }
}
```

<!-- test: shell -->
```sh
node till.ts
```

<!-- test: stdout -->
```text
16.65 EUR discount
2 is not a part of the price
```

Node, Deno and Bun run these files as they are. When `tsc` checks your project, set
`"allowImportingTsExtensions": true` and `"noEmit": true` in `tsconfig.json`.

A TypeScript file sees the `export` names of a Canoa module too. Do not call them from native code:
such a function is internal, checks nothing, and may keep or change what you pass.

## Cargo

The crate has its own `canoa.json`. It has no Canoa code, only the dependency:

<!-- test: shell -->
```sh
mkdir ../till-rust && cd ../till-rust && mkdir src
```

<!-- test: write Cargo.toml -->
```toml
[package]
name = "till"
version = "0.1.0"
edition = "2024"
```

<!-- test: write src/main.rs -->
```rust
use till::canoa;
use till::canoa::pricing::receipt::{Discount, Line, add_line, format_cents, make_receipt};

fn main() {
    canoa::cn_isolate();
    let mut lines = vec![Line { name: "rope".to_string(), cents: 1250, count: 1 }];
    add_line(&mut lines, &Line { name: "hook".to_string(), cents: 300, count: 2 });

    for part in [0.1, 2.0] {
        match make_receipt(&lines, &Discount::Share { part }) {
            Ok(receipt) => println!("{} {:?}", format_cents(receipt.total), receipt.note),
            Err(problem) => println!("{problem}"),
        }
    }
}
```

`canoa init` in the folder of the crate writes three files: a `build.rs`, which runs `canoa build`
before Cargo compiles, a first `canoa.json`, and a `src/lib.rs` that includes the generated code:

<!-- test: shell -->
```sh
canoa init > advice.txt 2>&1
ls build.rs canoa.json
cat src/lib.rs
```

<!-- test: stdout -->
```text
build.rs
canoa.json
include!(concat!(env!("OUT_DIR"), "/canoa/cn_root.rs"));
```

Add the dependency to `canoa.json`, and run the crate as always:

<!-- test: write canoa.json -->
```json
{
  "name": "till",
  "src": "src",
  "dependencies": { "pricing": "../pricing" },
  "targets": {
    "rust": {}
  }
}
```

<!-- test: shell -->
```sh
cargo run --quiet --offline
```

<!-- test: stdout -->
```text
16.65 EUR Some("discount")
2 is not a part of the price
```

- The `include!` line adds a module `canoa` to the crate. A name of the library has the path
  `canoa::<package>::<module>::<name>`. When your crate has a `src/lib.rs` already, add the line to
  it.
- `canoa::cn_isolate()` says "Canoa code runs on this thread". Call it once at the start; see
  [Threads](#threads).
- `cargo` runs `build.rs` again only when a Canoa file changed. `build.rs` belongs to you and can hold
  other steps.
- A library with `async` functions needs the crate `tokio`. `canoa build` says so with the line that
  you add to `Cargo.toml`.

## Swift package

Swift compiles the files that are in the folder of a target, so the generated files stand there:

<!-- test: shell -->
```sh
mkdir ../TillSwift && cd ../TillSwift && mkdir -p Sources/Till/canoa
```

<!-- test: write canoa.json -->
```json
{
  "name": "till",
  "src": "Sources/Till/canoa",
  "dependencies": { "pricing": "../pricing" },
  "targets": {
    "swift": { "module": "Till" }
  }
}
```

The folder `canoa` is the place for Canoa code of the app itself. Here it is empty. `exclude` tells
SwiftPM to ignore it:

<!-- test: write Package.swift -->
```swift
// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "Till",
    platforms: [.macOS(.v15)],
    targets: [
        .executableTarget(name: "Till", exclude: ["canoa"]),
    ],
    swiftLanguageModes: [.v6]
)
```

<!-- test: write Sources/Till/main.swift -->
```swift
var lines = [Line(name: "rope", cents: 1250, count: 1)]
addLine(&lines, Line(name: "hook", cents: 300, count: 2))

for part in [0.1, 2.0] {
    switch makeReceipt(lines, .share(part: part)) {
    case .ok(let receipt): print(formatCents(receipt.total), receipt.note ?? "")
    case .err(let problem): print(problem)
    }
}
```

<!-- test: shell -->
```sh
canoa build
ls Sources/Till/Generated
swift run --quiet
```

<!-- test: stdout -->
```text
cn_rec.swift
cn_rt.swift
pricing.receipt.cn.swift
16.65 EUR discount
2 is not a part of the price
```

- All Canoa modules become one Swift module, the one that `canoa.json` names. So there is no import
  here, and two modules cannot both export a type with the same name
  ([CN4705](../errors/CN4705.md)).
- SwiftPM has no step that runs before the build. Run `canoa build` before `swift build`, or keep
  `canoa watch` open while you work.
- Either ignore the folder `Generated` in Git, as the templates do, or commit it, so that other people
  can build the package without Canoa.
- For an app in Xcode, put the code into a Swift package and add the package to the app.
  `canoa new ios-app --template swift --ios` writes the files, with a script that runs Canoa in the
  build of Xcode, and prints the steps to do in Xcode.

## Gradle

This part needs Gradle with the Kotlin plugin, so the test of this page does not run it. The output
of the program is the same as in the other examples.

The `canoa.json` stands next to `build.gradle.kts`:

```json
{
  "name": "till",
  "src": "src/main/canoa",
  "dependencies": { "pricing": "../pricing" },
  "targets": {
    "kotlin": { "package": "dev.example.till", "platform": "jvm" }
  }
}
```

`canoa init` prints a task for `build.gradle.kts` that runs the compiler before Kotlin and adds the
output folder to the sources. Paste it into the file. Then `./gradlew run` is enough.

```kotlin
package dev.example.till

import dev.example.till.pricing.receipt.Discount
import dev.example.till.pricing.receipt.Line
import dev.example.till.pricing.receipt.addLine
import dev.example.till.pricing.receipt.formatCents
import dev.example.till.pricing.receipt.makeReceipt

fun main() {
    val lines = mutableListOf(Line("rope", 1250, 1))
    addLine(lines, Line("hook", 300, 2))

    for (part in listOf(0.1, 2.0)) {
        when (val result = makeReceipt(lines, Discount.Share(part))) {
            is Result.Ok -> println("${formatCents(result.value.total)} ${result.value.note}")
            is Result.Err -> println(result.error)
        }
    }
}
```

- The Kotlin package is the one of the app, then the name of the Canoa package, then the module:
  `dev.example.till.pricing.receipt`.
- `Result` is not `kotlin.Result`. It is a type of the Canoa runtime in the package
  `dev.example.till`; another package imports `dev.example.till.Result`.
- For Android the platform is `"android"`, and the rest is equal. To start with such a project, use
  `canoa new my-app --template kotlin --android`.

## Vite

With Vite nothing is written to disk. A plugin compiles a Canoa file when the browser asks for it, and
a change shows at once in the page. This part needs packages from npm, so the test of this page does
not run it.

```json
{
  "name": "till",
  "dependencies": { "pricing": "../pricing" },
  "targets": {
    "ts": { "platform": "browser" }
  }
}
```

```ts
// vite.config.ts
import { defineConfig } from "vite";
import canoa from "canoa/vite";

export default defineConfig({ plugins: [canoa()] });
```

A TypeScript file can import only the Canoa modules of its own package. So one small module of the
app passes on the names of the library. This is `src/prices.cn`:

```txt
export { Discount, Line, Receipt, formatCents, makeReceipt } from "pricing/receipt"
```

Its name is not `pricing.cn`: a module of the app cannot have the name of a dependency.

```ts
// src/entry.ts
import { formatCents, makeReceipt, type Line } from "./prices.cn";

const lines: Line[] = [{ name: "rope", cents: 1250, count: 1 }];
const result = makeReceipt(lines, { kind: "Member", card: "17" });

document.querySelector("#total")!.textContent =
  result.kind === "Ok" ? formatCents(result.value.total) : result.error;
```

With Vite the import ends in `.cn`, and with files on disk in `.cn.ts`. For the types,
`tsconfig.json` starts with `"extends": "./.canoa/tsconfig.json"`, a file that `canoa sync` and the
plugin write. `canoa new my-page --template web` makes a project with all of this.

## Add Canoa to a project

`canoa init` looks at the folder and knows four kinds of projects:

| It finds | It writes | You do |
| --- | --- | --- |
| `Cargo.toml` | `canoa.json`, `build.rs`, `src/lib.rs` | add the `include!` line when `src/lib.rs` exists |
| `Package.swift` | `canoa.json` | add `exclude: ["canoa"]`, run `canoa build` before `swift build` |
| `build.gradle.kts` | `canoa.json` | paste the printed task |
| `package.json` | `canoa.json` | add the scripts and `canoa` as a development dependency |

It never changes a file that exists. What you must add yourself, it prints. When the project has no
Canoa code yet, it also writes a small example, except in a crate.

Two lines for `.gitignore` are part of the advice: everything in `.canoa/` can be made again, except
`.canoa/api/`, which you [commit](#change-the-library).

## The border checks the values

Canoa trusts its own values: an `int` is always whole and in range. Native code can pass anything
that its types allow, so a `public` function first checks what it gets. In Node:

<!-- test: shell -->
```sh
cd ../till
```

<!-- test: write wrong.ts -->
```ts
import { formatCents, makeReceipt } from "./pricing/src/receipt.cn.ts";
import { cn_isTrap } from "./pricing/cn_rt.ts";

function attempt(work: () => unknown) {
  try {
    console.log(work());
  } catch (error) {
    console.log(cn_isTrap(error), String(error));
  }
}

attempt(() => formatCents(1250));
attempt(() => formatCents(12.5));
attempt(() => makeReceipt([{ name: "rope", cents: 2 ** 60, count: 1 }], { kind: "None" }));
```

<!-- test: shell -->
```sh
node wrong.ts
```

<!-- test: stdout -->
```text
12.50 EUR
true Error: canoa: trap: conversion out of range
true Error: canoa: trap: conversion out of range
```

- The check goes into arrays and records: the third call has a wrong `cents` inside a `Line`.
- On Rust, Swift and Kotlin an `int` is a 64-bit number, and the check is the range: only numbers
  from `int.MIN` to `int.MAX` pass, because a larger one could not exist on TypeScript.
- The check is for numbers. It does not test whether a TypeScript caller passes a string where a
  number belongs; the type checker of the app does that.
- A long array costs one pass at each call. Pass a long list once and not in a loop.

Values that come from outside, such as a request, are not a case for this check. Decode them with
[`std:json`](16-json.md), which gives an error that you can handle.

## Who owns a value

The rules are the ones of Canoa, and the native types show them where the language can:

- **A parameter is read only.** The library does not change it and does not keep it. `readonly
  Line[]`, `&[Line]` and `List<Line>` say so. After the call you may change your list.
- **An `&` parameter is changed in place**, only during the call: `addLine(lines, ...)` in TypeScript
  and Kotlin, `&mut lines` in Rust, `&lines` in Swift.
- **A result is yours.** The `lines` in a receipt are a copy, so a later change of your list does not
  reach it, and the other way round.

## Results and traps

The library has two ways to say "no", as in all Canoa code (see [Errors](13-errors.md)).

**A `Result` is a value**, and the caller must look at it. Use it for all that can go wrong in normal
use. The type of the error should be an enum of yours or a `string`, not `Error`, so that the app can
react to each case.

**A trap is a bug**: a wrong number at the border, an index out of range, a failed `assert`. What the
app sees depends on the language:

| Target | The app sees |
| --- | --- |
| TypeScript | an `Error`; `cn_isTrap(error)` of `cn_rt.ts` tells it apart |
| Kotlin | the exception `CnTrap` |
| Rust | a panic with the payload `CnTrap` |
| Swift | the process ends |

An app may catch the trap at the edge, to write a log or to keep a server alive. It should not use it
to handle an expected case, also because Swift cannot catch it at all.

## Async functions and callbacks

A `public async fn` is an async function of the target, and a function parameter is a function of the
target. Another library:

<!-- test: shell -->
```sh
mkdir ../clock && cd ../clock
```

<!-- test: write canoa.json -->
```json
{
  "name": "clock",
  "src": "src",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Clock" },
    "kotlin": { "package": "dev.example.clock", "platform": "jvm" }
  }
}
```

<!-- test: write src/countdown.cn -->
```canoa
import * as time from "std:time"

public async fn countdown(from: int, tick: (left: int) => void): string {
  for (const left of (1..=from).reversed()) {
    tick(left)
    await time.sleep(5)
  }
  return "start"
}
```

<!-- test: write count.ts -->
```ts
import { countdown } from "./gen/src/countdown.cn.ts";

console.log(await countdown(2, (left) => console.log(left)));
```

<!-- test: shell -->
```sh
canoa sync
grep -h "^fn" .canoa/api/rust.txt .canoa/api/swift.txt .canoa/api/kotlin.txt
canoa build --target ts --out-dir gen
node count.ts
```

<!-- test: stdout -->
```text
fn countdown: pub async fn countdown(from: i64, tick: ::std::rc::Rc<dyn ::std::ops::Fn(i64) -> ()>) -> String
fn countdown: @MainActor public func countdown(_ from: Int, _ tick: @escaping @MainActor (Int) -> Void) async -> String
fn countdown: suspend fun countdown(from: Long, tick: (Long) -> Unit): String
2
1
start
```

The library may keep a function that you pass and call it later. That is why Swift says `@escaping`
and Rust wants an `Rc`.

A callback is also the way to give the library something that only the app has: its database, its HTTP
client, its clock. The library asks for a function, `load: (id: int) => Line[]`, and stays free of
platform code. The other way is an `extern fn`, which the app must implement; see
[Functions of the host project](24-calling-native-code.md#functions-of-the-host-project).

## Threads

Canoa code runs on one thread. In an app this is normally the main thread:

| Target | The thread |
| --- | --- |
| TypeScript | each page or worker has its own copy of the module state |
| Rust | the thread that called `canoa::cn_isolate()` |
| Swift | the main actor; the Swift compiler refuses other calls |
| Kotlin | the first thread that uses the state of a module; on Android, the main thread |

A function that needs no module state, no `spawn`, no `extern fn` and no function parameter is
**free**: any thread may call it, also many threads at once. `[free]` in `.canoa/api/` shows it.
`formatCents` and `addLine` above are free, and a server can call them from every worker.

A function without the mark is `@MainActor` on Swift, so call it from the main actor or with `await`.

For heavy work on many threads, give the library free functions with plain values, and let the app
manage the threads.

## What can be public

A `public` signature uses `public` types, the basic types, arrays, maps, sets, tuples, optionals,
`Result` and functions. Some things stay inside Canoa:

<!-- test: error CN4005 CN4006 -->
```canoa
import * as json from "std:json"

public fn area(size: { width: int, height: int }): int {
  return size.width * size.height
}

public fn decode(text: string): Result<int, json.JsonError> {
  return json.decode<int>(text)
}
```

- An inline record has no name that native code could use. Declare a `public type`.
- Types of the standard library do not cross. Convert to a type of yours.
- A type that is only `export` or private does not cross either
  ([CN4007](../errors/CN4007.md)).
- A `public` value is a `const` with a simple literal. Give access to other state with a function.
- The functions in the `impl` of a `public type` are public too. For a function `price(self)` of
  `Line`, the app writes `line.price()` in Rust, Swift and Kotlin, and `Line_price(line)` in
  TypeScript.

Keep the public part small. Ten functions with clear types are easier to call from four languages,
and easier to keep stable, than everything that the library has inside.

## Change the library

Four apps depend on the signatures. The files in `.canoa/api/` are the memory: commit them. When a
change of the code changes a signature, `canoa check` says so on each target. Here `formatCents` gets
a second parameter:

<!-- test: shell -->
```sh
cd ../pricing
sed -i.old 's/fn formatCents(cents: int)/fn formatCents(cents: int, sign: string?)/' src/receipt.cn
canoa check 2>&1 | grep "CN4501"
```

<!-- test: stdout -->
```text
warning[CN4501]: The native API of `formatCents` changed on target `kotlin`: it was `fun formatCents(cents: Long): String [free]` and is now `fun formatCents(cents: Long, sign: String?): String [free]`.
warning[CN4501]: The native API of `formatCents` changed on target `rust`: it was `pub fn format_cents(cents: i64) -> String [free]` and is now `pub fn format_cents(cents: i64, sign: ::std::option::Option<&str>) -> String [free]`.
warning[CN4501]: The native API of `formatCents` changed on target `swift`: it was `nonisolated public func formatCents(_ cents: Int) -> String [free]` and is now `nonisolated public func formatCents(_ cents: Int, _ sign: String?) -> String [free]`.
warning[CN4501]: The native API of `formatCents` changed on target `ts`: it was `export function formatCents(cents: number): string [free]` and is now `export function formatCents(cents: number, sign: string | undefined): string [free]`.
```

It is a warning and not an error, because you may want the change. Then:

1. think about the callers: a new parameter breaks each of them, since defaults do not cross;
2. if you want it, run `canoa sync` and commit the new files together with the code. The change of the
   API is then easy to see in a review;
3. if you do not, add a second function next to the old one, for example `formatCentsWith`.

What breaks a native caller, and what does not:

| Change | Effect on the apps |
| --- | --- |
| a new `public` function or type | none |
| a new body with the same signature | none for the compiler; the tests must tell |
| a new field in a record | breaks code that makes the record, also when the field has a default |
| a new variant of an enum | breaks a `switch`, `when` or `match` that lists all cases |
| a renamed function, field or variant | breaks its users |
| a new parameter, also an optional one | breaks its callers |
| a function that is no longer free | breaks callers on other threads |

A dependency is a folder, such as `"../pricing"`, and `canoa.json` holds no version. In one repository
all apps use the same state. For apps in other repositories, publish the library as an npm package,
and add it with `canoa add <package>`; then `package.json` holds the version, and each app updates
on its own. This needs no Node. See [Modules](14-modules.md).

## Not in 0.1

- a registry for Canoa packages, and versions in `canoa.json`;
- ready packages for npm, crates.io, Maven or a Swift binary: the apps compile source files;
- a TypeScript file that imports a module of a dependency directly;
- types of `std` modules in public signatures;
- more than one thread with module state in a process.

## Reference

| Form | Meaning |
| --- | --- |
| `public fn`, `public type`, `public enum`, `public const` | part of the native API |
| `"dependencies": { "pricing": "../pricing" }` | use a library of another folder |
| `canoa build --target ts --out-dir dir` | write the source files of one target into a folder |
| `canoa init` | add Canoa to a Cargo, SwiftPM, Gradle or npm project |
| `canoa sync` | record the native API in `.canoa/api/` |
| `canoa check` | compare the API with the record |
| `cn_isTrap`, `CnTrap` | recognize a trap in the app |
| `canoa::cn_isolate()` | choose the Canoa thread in Rust |

| Host | The compiler runs | The call |
| --- | --- | --- |
| Node | `canoa build` | `import { f } from "./src/m.cn.ts"` |
| Vite | in the plugin `canoa/vite` | `import { f } from "./m.cn"` |
| Cargo | in `build.rs` | `canoa::pkg::m::f()` |
| SwiftPM | `canoa build` before `swift build` | `f()` |
| Gradle | in a task | `import base.pkg.m.f` |

| Code | Reason |
| --- | --- |
| [CN4005](../errors/CN4005.md), [CN4006](../errors/CN4006.md), [CN4007](../errors/CN4007.md) | a type that cannot cross the border |
| [CN4008](../errors/CN4008.md) | two public names that are equal on one target |
| [CN4501](../errors/CN4501.md) | the native API changed |
| [CN4502](../errors/CN4502.md) | no recorded API; run `canoa sync` |
| [CN5109](../errors/CN5109.md) | a module has the name of a dependency |

## Exercises

1. What are the native names of `public fn totalOf(lines: Line[]): int` in Rust and in Kotlin, and
   what is the type of its result?
2. The app must show a receipt with a date, and Canoa has no calendar. Give two ways to get the text
   of the date into the library.
3. Write a `public` function `parseCents(text: string): int?` that reads `"12.50"` as 1250, and
   returns `null` for everything else. Which of `null`, a `Result` and a trap is right for a text
   that a user typed?
4. `public type Line` gets the field `taxFree: bool = false`. Which apps still compile?

<details>
<summary>Answers</summary>

1. `total_of(lines: &[Line]) -> i64` in Rust, and `totalOf(lines: List<Line>): Long` in Kotlin.
2. Pass the finished text as a parameter, `date: string`, or pass a function
   `today: () => string` when the library decides when it needs the date. A third way is an
   `extern fn`, but then each app must have a function with that name.
3. `null` is enough when there is only one reason to say no. A `Result` with an enum is better when the
   app shows different messages. A trap is wrong: a typing mistake is not a bug of the program.

<!-- test: test -->
```canoa
public fn parseCents(text: string): int? {
  const parts = text.split(".")
  if (parts.length != 2 || parts[1].count() != 2) {
    return null
  }
  const whole = int.parse(parts[0])
  const rest = int.parse(parts[1])
  if (whole == null || rest == null || whole < 0 || rest < 0) {
    return null
  }
  return whole * 100 + rest
}

test "a price has two digits after the point" {
  assertEqual(parseCents("12.50"), 1250)
  assertEqual(parseCents("0.05"), 5)
  assertEqual(parseCents("12.5"), null)
  assertEqual(parseCents("a.50"), null)
  assertEqual(parseCents("1.-5"), null)
}
```

```text
ok a price has two digits after the point
```

4. Only apps that never make a `Line` themselves. The default does not cross, so every place that
   writes a `Line` needs the new field.

</details>

---

[Previous: TypeScript libraries](25-typescript-libraries.md) · [Contents](README.md) · [Next: HTTP](27-http.md)
