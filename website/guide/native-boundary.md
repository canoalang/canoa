# The native boundary

TypeScript, Rust, Swift and Kotlin code calls Canoa through `public` declarations.
Canoa calls native code through `extern fn`. Both meet at the boundary, where a
Canoa value becomes a native value and back. This page lists what crosses the boundary
in 0.1 and its limits. The rules are in
[interop, section 9](../../spec/language/interop.md#9-the-boundary) and
[section 10](../../spec/language/interop.md#10-native-code-calls-canoa).

## Contents

- [Public declarations](#public-declarations)
- [What a public signature holds](#what-a-public-signature-holds)
- [Parameters and results](#parameters-and-results)
- [Values from native code are checked](#values-from-native-code-are-checked)
- [No Json constraint](#no-json-constraint)
- [Public constants](#public-constants)
- [The thread rule](#the-thread-rule)
- [Calling native code](#calling-native-code)
- [Not in 0.1](#not-in-01)

## Public declarations

`export` makes a name visible to the other modules and packages. `public` also makes
it part of the native API of every target. A package without `main` is a library:
native code calls its `public` declarations.

<!-- test: shell -->
```sh
mkdir stats && cd stats
```

<!-- test: write canoa.json -->
```json
{
  "name": "stats",
  "src": "src",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Stats" },
    "kotlin": { "package": "dev.example.stats", "platform": "jvm" }
  }
}
```

<!-- test: write src/stats.cn -->
```canoa
public fn total(values: int[]): int {
  return values.reduce((sum, v) => sum + v, 0)
}

public fn average(values: float[]): float {
  if (values.length == 0) {
    return 0
  }
  return values.reduce((sum, v) => sum + v, 0.0) / float(values.length)
}
```

`canoa sync` records the native API of each target in `.canoa/api/<target>.txt`:

<!-- test: shell -->
```sh
canoa sync
cat .canoa/api/ts.txt .canoa/api/rust.txt .canoa/api/swift.txt .canoa/api/kotlin.txt
```

<!-- test: stdout -->
```text
canoa-api 1 ts

module stats
fn average: export function average(values: readonly number[]): number [free]
fn total: export function total(values: readonly number[]): number [free]
canoa-api 1 rust

module stats
fn average: pub fn average(values: &[f64]) -> f64 [free]
fn total: pub fn total(values: &[i64]) -> i64 [free]
canoa-api 1 swift

module stats
fn average: nonisolated public func average(_ values: [Double]) -> Double [free]
fn total: nonisolated public func total(_ values: [Int]) -> Int [free]
canoa-api 1 kotlin

module stats
fn average: fun average(values: List<Double>): Double [free]
fn total: fun total(values: List<Long>): Long [free]
```

- A name is `camelCase` in TypeScript, Swift and Kotlin, and `snake_case` in Rust.
  Types keep their names. A Swift function has no argument labels. Two `public` names
  that are equal on one target are the error [CN4008](../errors/CN4008.md).
- Commit the `.canoa/api/` files. When an edit changes a native signature,
  `canoa check` warns [CN4501](../errors/CN4501.md) on each target, with the old and
  the new signature. `canoa sync` records the new one.
- The editor shows the native signature of each target when you hover a `public`
  declaration.

## What a public signature holds

A `public` signature names only `public` types, prelude types and `extern type`s.
These cross the boundary:

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `bool` | `boolean` | `bool` | `Bool` | `Boolean` |
| `int` | `number` | `i64` | `Int` | `Long` |
| `float` | `number` | `f64` | `Double` | `Double` |
| `i64`, `u64` | `bigint` | `i64`, `u64` | `Int64`, `UInt64` | `Long`, `ULong` |
| `string` | `string` | `&str`; `String` when returned | `String` | `String` |
| `T?` | `T \| undefined` | `Option<T>` | `T?` | `T?` |
| `T[]`, read-only | `readonly T[]` | `&[T]` | `[T]` | `List<T>` |
| `T[]`, returned | `T[]` | `Vec<T>` | `[T]` | `MutableList<T>` |
| a `public` record or enum | the generated type | the generated type | the generated type | the generated class |
| `(x: A) => R` | a function | `Rc<dyn Fn(A) -> R>` | `@MainActor` closure | a function type |
| `async fn` | returns a `Promise` | `async fn` | `async` | `suspend` |

[Interop, section 9.2](../../spec/language/interop.md#92-native-types-at-the-boundary)
gives every row: the other fixed-width numbers, `char`, `Bytes`, `Map`, `Set`, tuples,
`&` parameters, `extern type`, `Result`, `Error` and type parameters.

A type with no row cannot stand in a `public` signature, at any depth: `Task<T>`,
`TextWriter`, a range, `never`, and in 0.1 every type of a `std` module. It is the
error [CN4005](../errors/CN4005.md). Declare a `public type` with the fields that native
code needs, and convert.

<!-- test: error CN4005 -->
```canoa
import * as json from "std:json"

public fn parse(text: string): Result<int, json.JsonError> {
  return json.decode<int>(text)
}
```

An inline record type is [CN4006](../errors/CN4006.md); declare a `public type`.

<!-- test: error CN4006 -->
```canoa
public fn width(size: { width: int, height: int }): int {
  return size.width
}
```

A parameter of a `public` function is a name, not a pattern:
[CN4011](../errors/CN4011.md). Take it by name and destructure it in the body.

<!-- test: error CN4011 -->
```canoa
public type Size = { width: int, height: int }

public fn area({ width, height }: Size): int {
  return width * height
}
```

## Parameters and results

- **A read-only parameter is a view.** Native code does not change it and does not
  keep it after the call. To keep it, it copies it. TypeScript and Kotlin refuse a
  change only at the first level; below it, the rule is a contract.
- **An `&` parameter** may change during the call only.
- **A result belongs to the caller.** Native code returns a new value that nothing
  else holds.
- **A parameter of function type is kept.** Native code may store it and call it later,
  on the thread of the isolate. Such a parameter has no `&`:
  [CN4014](../errors/CN4014.md). Take the function without `&` and return the new one.
- **Defaults do not cross.** A native caller passes every argument. For `name?: T` it
  passes the absent value of the target: `undefined`, `None`, `nil` or `null`.
- **A body never changes the signature.** Data parameters stay read-only and the
  result stays owned. Only the Swift isolation follows the body.

<!-- test: error CN4014 -->
```canoa
public fn retry(&next: () => int): int {
  return next()
}
```

## Values from native code are checked

A value that enters Canoa from native code is checked. An `int` must be a whole number
from `int.MIN` to `int.MAX`, at every depth of the value; else the call traps with
`conversion out of range`. On TypeScript, `i8` to `u32` and `i64`, `u64` are checked
too, and `char` is checked on TypeScript and Kotlin.

The check of a collection is one pass over its elements at each call. A `float[]`
parameter is never checked, and a fixed-width array such as `i32[]` is not checked on
Rust, Swift and Kotlin. [Performance costs](performance.md) lists this cost.

A trap in a library reaches the native caller:

| Target | The caller sees |
| --- | --- |
| TypeScript | an `Error` marked as a trap; `cn_isTrap(e)` of the runtime tests it |
| Kotlin | the exception `CnTrap` |
| Rust | a panic with the payload `CnTrap` |
| Swift | `fatalError`; the process stops |

The library above, called from Node:

<!-- test: write use.mjs -->
```js
import { total } from "./gen/src/stats.cn.ts";
import { cn_isTrap } from "./gen/cn_rt.ts";

console.log(total([1, 2, 3]));
try {
  total([1, 2.5]);
} catch (error) {
  console.log(cn_isTrap(error), error.message);
}
```

<!-- test: shell -->
```sh
canoa build --target ts --out-dir gen
node use.mjs
```

<!-- test: stdout -->
```text
6
true canoa: trap: conversion out of range
```

Two limits in 0.1:

- A TypeScript file that calls an `export` function that is not `public` calls its
  internal form. No check runs and no trap becomes `CnTrap`. Call a `public` function
  when you need the checks.
- A part whose type is a type parameter of a generic `public` function is not checked.
  Only the native caller knows the type argument. Native code must pass values in
  range there.

## No Json constraint

In 0.1 a type parameter of a `public` function or of an `extern fn` has no `Json`
constraint: [CN4015](../errors/CN4015.md). The codec of a Canoa type is not part of
the native API.

<!-- test: error CN4015 -->
```canoa
public fn save<T extends Json>(value: T): string {
  return ""
}
```

Pass the JSON text as a `string`, and decode it in Canoa:

```canoa
import * as json from "std:json"

public type Todo = { id: int, title: string, done: bool = false }

public fn decodeTodo(text: string): Result<Todo, Error> {
  return .Ok(try json.decode<Todo>(text))
}
```

## Public constants

A `public` top-level binding is a `const` with one name. Its type is `bool`, `int`,
`float`, a fixed-width number, `char`, `string` or a `public` enum without payload, and
its value is one literal or one variant. Native code reads it as a constant.

<!-- test: error CN4013 -->
```canoa
public enum Level { Low, High }

public const limit = 10

public const level: Level = .High

public let counter = 0
```

`public let counter` is the error [CN4013](../errors/CN4013.md). Native code reaches
other module state through a `public fn`.

## The thread rule

Native code calls Canoa on the thread of the isolate. In 0.1 a process has one isolate.

| Target | The thread of the isolate |
| --- | --- |
| TypeScript | the realm: each page or worker has its own module state |
| Rust | the thread that called `cn_isolate()`; `cn_main` calls it for a program |
| Swift | the main actor; `swiftc` refuses other calls |
| Kotlin | the thread of `cnMain`, or else the first thread that uses Canoa module state |

A `public` function is **free** when it takes no function value, and neither it nor a
function that it calls uses module state, `spawn` or an `extern fn`. Any thread may
call a free function. The recorded API marks it `[free]`, as above. In a debug build of Rust and
Kotlin, a use of module state on another thread traps with `wrong thread`. A release
build does not check.

## Calling native code

An `extern fn` declares a function written in a target language. Without a body, a
hand-written host function implements it on each target. With raw entries, the
compiler writes the function, and a target with no entry uses the host function.

```canoa
extern fn deviceName(): string

extern fn nowMs(): int { ts`Date.now()` kotlin`System.currentTimeMillis()` }

export fn greeting(): string {
  return `Hello from ${deviceName()} at ${nowMs()}`
}
```

| Target | The host function of `deviceName` |
| --- | --- |
| TypeScript | `export function deviceName(): string` in `host.ts` of the source folder |
| Rust | `pub fn device_name() -> String` in the module `crate::host` |
| Swift | `func deviceName() -> String`, top level, in the Swift module of `canoa.json` |
| Kotlin | `fun deviceName(): String`, top level, in the Kotlin package of `canoa.json` |

A function of the package itself stands beside its module, in one file for each target:
`extern fn changedAt(path: string): int from "./changeAt"` calls the function of that name in
`changeAt.ts`, `change_at.rs`, `ChangeAt.swift` or `ChangeAt.kt`: each file has the name style of its
language. Case, `_`, `-` and spaces do not count, so `ChangeAt.rs` and `"./change-at"` work too. Only
the targets of your `canoa.json` need a file. Such code also works in `canoa run`, in `canoa test` and
in a package that others use.

- Canoa does not read host files or raw text; the target compilers check them.
  `canoa check` runs the project's `tsc` when the project has the `typescript` package,
  and `canoa check --compile` runs the compiler of every target.
- An `extern fn` that returns `Result<T, Error>` turns a native exception into `.Err`.
  Any other native exception is the trap `foreign exception`.
- `extern type` names a native type. Canoa code passes its values around as references
  and cannot look inside them.
- An `extern fn` inside an `impl` is not supported in 0.1: write a top-level `extern fn`
  and call it from the `impl`.
- On the TypeScript target, a `ts:` import gives TypeScript values, such as
  `import { document } from "ts:global"`. A value from it needs a Canoa type before
  Canoa code computes with it: `const name: string = input.value`.
- `#if (ts) { ... } #else { ... }` keeps code for some targets, platforms or build modes.

The [tour, section 16](../../spec/language/tour.md#16-reaching-typescript-rust-swift-and-kotlin)
and [the examples](../../examples/README.md) show complete host projects.

## Not in 0.1

These boundary forms come in a later release
([interop, section 14](../../spec/language/interop.md#14-later-stages)):

- a `Json` constraint in a `public` or `extern fn` signature;
- the types of `std` modules at the boundary;
- TypeScript types in signatures without `extern type`;
- the check of a value whose type is a type parameter;
- native access to module state other than constants;
- more than one isolate in a process;
- typed imports of Rust, Swift and Kotlin libraries, and raw expressions inside Canoa
  functions (both in a later stage).
