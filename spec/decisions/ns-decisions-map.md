# The 163 decisions of NucloScript and what Canoa does with each

## Contents

1. [Purpose](#1-purpose)
2. [How to read the table](#2-how-to-read-the-table)
3. [Summary](#3-summary)
4. [The ten changes that a NucloScript developer notices first](#4-the-ten-changes-that-a-nucloscript-developer-notices-first)
5. [The table](#5-the-table)
6. [NucloScript decisions that no Canoa decision covers](#6-nucloscript-decisions-that-no-canoa-decision-covers)

## 1. Purpose

This file is for the project owner, who wrote NucloScript, the proof of concept (POC) that Canoa replaces. NucloScript has 163 numbered decisions in the table "Decisions that this table makes" of `nuclo-specs/nns-poc/nns-specs/nns-equivalence-table.md`. This file shows, for every one of them, what Canoa does.

The file holds no rule of its own. Every rule that it names is a rule of a Canoa decision in this folder, and the decision wins over the short sentence here. The one exception is the name `type-without-eq` and the safe fix of the error of row 96, which ruling R1-038 gives to `../language/grammar.md` with no decision. The error itself is a rule of SYN12. The digest of the 163 decisions is `canoa-specs/survey/poc-spec-decisions.md`; this file uses its numbers and its names of the decisions.

"NS n" names decision n of NucloScript. A Canoa decision is named by its ID (SYN6, VAL4, ...), as in [README.md](README.md).

## 2. How to read the table

The table of section 5 has one row for each NS decision, in the order of the NS numbers. A row has five cells:

- **NS**: the number of the NucloScript decision.
- **Name**: a short name of the NucloScript decision.
- **Status**: what Canoa does with the main rule of the NucloScript decision. The status is one of five words. Take the first test that holds, in this order:
  1. **not decided**: no Canoa decision covers the main rule. Section 6 lists these rows, and each one is a point for the design lead.
  2. **later**: the decision, or the part of a decision, that covers the main rule has the stage [next] or [later]. The Canoa cell names the stage.
  3. **kept**: Canoa has the same rule. The Canoa rule may be more exact, or may add a check, but a NucloScript program that follows the rule means the same thing.
  4. **dropped**: the construct is not in Canoa under any spelling: a decision rejects it (SYN15 lists most of these), it was a second spelling of another construct, or it was a step of the POC tools or generators that Canoa does not need. When a construct of another kind meets the need, the sentence names it.
  5. **changed**: every other row. The construct is in Canoa, under the same or another spelling, and its rule differs in a way that a NucloScript developer sees.
- **Canoa**: the IDs of the Canoa decisions that hold the rule. A tag such as [next] after an ID names the stage of the part that the row needs. "(none)" means that no decision covers the row. The ID of an open question, such as O3, names the question whose answer can change the rule of the row.
- **What changed and why**: one or two sentences. "The same" starts the sentence when the status is kept.

When a NucloScript decision has parts with different fates, the status names the fate of the main rule, and the sentence names the other parts.

## 3. Summary

Counts by status, for each of the four tables of the digest (sections 4.1 to 4.4 of `poc-spec-decisions.md`; the second column gives the title of each table):

| NS range | What the rows are | kept | changed | dropped | later | not decided | Rows |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 to 45 | the design of version 3 | 17 | 24 | 2 | 2 | 0 | 45 |
| 46 to 98 | TypeScript forms, narrowing, prelude, modules, workers | 14 | 22 | 13 | 4 | 0 | 53 |
| 99 to 131 | forms from other languages, overloads, `std` modules, string-literal types | 2 | 17 | 8 | 6 | 0 | 33 |
| 132 to 163 | checks of the target compilers, project files, bytes, crypto, HTTP, JSON speed | 3 | 15 | 9 | 5 | 0 | 32 |
| Total | | 36 | 78 | 32 | 17 | 0 | 163 |

What the counts say:

- **The core model is kept.** Mutable value semantics (NS 31, VAL1), no `Ref<T>` (NS 32), captured variables (NS 12), one thread (NS 1), no exceptions with `Result` and `try` (NS 13, NS 40), strings of scalars (NS 5, whose `length` changes), insertion order (NS 8), the ECMAScript text of a `float` (NS 6), lazy module state (NS 21), `extern` (NS 17, NS 28) and the two levels `export` and `public` (NS 80) stay. Most "changed" rows in the range 1 to 45 keep the idea and make the rule exact, or change a spelling so that a TypeScript developer reads it right (G3).
- **Most changes are spellings and numbers.** The `int` width, `/`, `enum`, ranges, the `&` mark, methods, the `length` of a string and the end of a statement change because the meaning of the NucloScript form differed from TypeScript or was ambiguous. Section 4 shows the ten that a developer meets first.
- **Most drops are second spellings and workarounds.** Forms from other languages (overloads, operator functions, shadowing, `>>>`, type templates), second spellings of TypeScript forms, and the tool workarounds that came from a project layout of its own (`sources`, the edit of `Cargo.toml`, the reader of the Gradle cache) are gone. G4 (one way) and G7 (inside the ecosystem's project) are the two goals behind them.
- **Later** holds `defer` (NS 38), the local `fn` (NS 68, 75, 89), workers (NS 97, 134), `std:regex` (NS 108), `std:async` (NS 119), the calendar (NS 121), `#sourceLocation` (NS 133), `std:crypto` (NS 140, 142) and `fetch` on Rust (NS 144), all at the stage [next]. It also holds the weak reference (NS 39), `std:collections` (NS 107), `std:bigint` (NS 122) and `std:decimal` (NS 123), at the stage [later]. Thirteen rows are at the stage [next], and four at the stage [later].
- **Not decided** holds no row, and no row of another status has a part with no decision, except the name `type-without-eq` and the safe fix of the error of row 96 (section 1). The rulings of the design lead closed every point of section 6.

## 4. The ten changes that a NucloScript developer notices first

Each change has a NucloScript sample (before) and a Canoa sample (after). The NucloScript samples use the syntax of the POC.

### 4.1 `int` is the 53-bit safe integer, and `long` is gone (NS 2, NS 22)

In NucloScript `int` had 32 bits, and a larger value needed `long`. In Canoa `int` is exact from -(2^53 - 1) to 2^53 - 1 and traps when a result leaves that range (NUM1). On the fixed-width whole-number types (`i8` to `u64`), `+`, `-` and `*` wrap, for hashing and bit work (NUM3).

```nucloscript
const big: long = 3000000000
const total: int = count * 1000      // traps above 2^31 - 1
```

```canoa
fn sizes(count: int) {
  const big: int = 3000000000        // int holds every whole number up to 2^53 - 1
  const total = count * 1000         // traps only outside -(2^53 - 1) to 2^53 - 1
  let hash: u32 = 2166136261
  hash = hash * 16777619             // u32 wraps
  print(`${big} ${total} ${hash}`)
}
```

### 4.2 `/` always gives a `float` (NS 2, NS 4)

In NucloScript `7 / 2` on two `int` gave `3`. In Canoa `/` is real division and gives `3.5`, as in TypeScript (NUM2). Whole division is `a.div(b)`; it rounds toward zero and traps on zero. A `float` from `/` where an `int` is expected is an error with a fix.

```nucloscript
fn half(n: int): int { return n / 2 }           // 7 / 2 is 3
```

```canoa
fn half(n: int): int { return n.div(2) }        // for n = 7 the result is 3
fn mean(a: int, b: int): float { return (a + b) / 2 }   // 7 / 2 is 3.5
```

### 4.3 Sum types are `enum`, and a variant is written with its enum or with a leading dot (NS 10, NS 19, NS 57)

In NucloScript a union was a `type` with `|`, and a bare variant name was found from the expected type. In Canoa a sum type is an `enum` with named payload fields (SYN5, TYP3). A variant is `Shape.Circle(2.0)`, or `.Circle(2.0)` where the expected type is the enum or its optional. A `match` arm that is an expression ends with a comma (SYN6), and alternatives are written `p | q`.

```nucloscript
type Shape = Circle(float) | Rect(float, float) | Empty

fn area(s: Shape): float {
  return match (s) {
    Circle(r) => 3.14 * r * r
    Rect(w, h) => w * h
    Empty => 0.0
  }
}
```

```canoa
enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }

fn area(s: Shape): float {
  return match (s) {
    .Circle(r) => 3.14 * r * r,
    .Rect(w, h) => w * h,
    .Empty => 0.0,
  }
}

fn show(s: Shape) {
  if (s is .Circle) { print(s.radius) }     // narrowed: the payload field is read by name
}
```

### 4.4 Ranges say which end is in (NS 20, NS 61)

In NucloScript `a..b` included `b`. In Canoa there is no `a..b`: `a..<b` leaves `b` out and `a..=b` includes it (SYN7).

```nucloscript
for (const i of 1..10) { print(i) }
```

```canoa
fn loops(xs: string[]) {
  for (const i of 1..=10) { print(i) }
  for (const i of 0..<xs.length) { print(xs[i]) }
}
```

### 4.5 A `fn` writes its result type, and has a block body (NS 48, NS 55)

In NucloScript a `fn` could infer its result type and could have an expression body. In Canoa a `fn` that returns a value writes its result type (TYP8), and `fn f(): R => expr` is rejected (SYN15). A lambda still infers its result type.

```nucloscript
fn double(n: int) => n * 2
fn label(t: Todo) { return `${t.id}: ${t.title}` }
```

```canoa
type Todo = { id: int, title: string, done: bool }

fn double(n: int): int { return n * 2 }
fn label(t: Todo): string { return `${t.id}: ${t.title}` }
const triple = (n: int) => n * 3
```

### 4.6 A string has no `length`, and `'c'` is a `char` (NS 5, NS 56)

In NucloScript `s.length` counted scalars and `'text'` was a second spelling of `"text"`. In Canoa `s.count()` counts scalars and costs a pass over the text; `s.length` and `s[i]` are errors that name `s.count()`, `s.isEmpty`, `for (const c of s)` and `s.chars()` (STR2). `'c'` is a `char` literal, single-quoted text of another length is an error that says "use double quotes", and a `char` is never compared with a string (SYN10).

```nucloscript
const n = name.length
const sep = ','
```

```canoa
fn show(name: string) {
  const n = name.count()
  for (const c of name) {
    if (c == ',') { print("comma") }   // c is a char, and ',' is a char literal
  }
  const sep = ","                      // text takes double quotes
  if (!name.isEmpty) { print(`${n} ${name.split(sep)}`) }
}
```

### 4.7 `&` stands on the parameter name, and a changing call is a method with `&self` (NS 33, NS 45)

In NucloScript an `&` parameter was written `todo: &Todo`, and `x.f()` passed `x` with `&` when the first parameter of `f` was `&T`. In Canoa the mark stands on the parameter name, `&todo: Todo` (VAL6). A method lives in `impl Type { }` and takes `self` or `&self`; a plain function is called only as `name(value)` (SYN12).

```nucloscript
fn toggle(todo: &Todo) { todo.done = !todo.done }

toggle(&todos[0])
todos[0].toggle()          // the dot-call passes &todos[0]
```

```canoa
type Todo = { id: int, title: string, done: bool }

impl Todo {
  fn toggle(&self) { self.done = !self.done }
}

fn rename(&todo: Todo, title: string) { todo.title = title }

fn demo() {
  let todos: Todo[] = [{ id: 1, title: "Milk", done: false }]
  todos[0].toggle()
  rename(&todos[0], "Oat milk")
  print(todos)
}
```

### 4.8 A program starts in `export fn main()` (NS 51)

In NucloScript a statement at the top level of a file ran first in `main`. In Canoa a module holds declarations only: a top-level statement is an error, and when the module has no `main`, the fix moves the statements into `export fn main()` (MOD3). No code of a module runs at import (VAL8, MOD8).

```nucloscript
import { load } from "./data"

const items = load()
print(items.length)
```

```canoa
import { load } from "./data"

export fn main() {
  const items = load()
  print(items.length)
}
```

### 4.9 No named arguments: options are a record (NS 50)

In NucloScript a call could give an argument by name. In Canoa there are no named arguments; options are a record parameter with optional fields and field defaults, and the parameter can have the default `{}` (SYN11).

```nucloscript
fn button(label: string, size: int = 14, bold: bool = false) { }

button("Save", bold: true)
```

```canoa
type ButtonOptions = { size: int = 14, bold: bool = false }

fn button(label: string, options: ButtonOptions = {}) {
  print(`${label} ${options.size} ${options.bold}`)
}

fn demo() {
  button("Save", { bold: true })
}
```

### 4.10 Async is native, and a task starts only with `spawn` (NS 14, NS 23, NS 98)

In NucloScript TypeScript output compiled `async` to generators, and a call of an `async fn` with no `await` started a task that read its arguments later. In Canoa every target uses its native async (ASY1). A task starts only with `spawn f(x)`, which evaluates the arguments at the spawn; the body does not start before the current task reaches its next `await` or ends (ASY5). A call with no `await` and no `spawn` is an error.

```nucloscript
const t = load(1)          // a task; it reads its arguments later
const user = await t
```

```canoa
type User = { id: int, name: string }

async fn load(id: int): User { return { id, name: "Ana" } }

export async fn main() {
  const task = spawn load(1)
  const other = await load(2)
  const user = await task
  print(`${user.name} ${other.name}`)
}
```

## 5. The table

| NS | Name | Status | Canoa | What changed and why |
| --- | --- | --- | --- | --- |
| 1 | One thread | kept | ASY3, FFI10, ASY4 [next] | The same: one isolate runs all Canoa code in 0.1, and native code calls Canoa on the thread of the isolate (a free function of FFI10 from any thread); workers are [next]. |
| 2 | `int` is 32 bits and traps | changed | NUM1, O3 | `int` is exact from -(2^53 - 1) to 2^53 - 1 and still traps on overflow, because the number lab showed that 32 bits gain no speed and make every larger value a `bigint` in TypeScript. |
| 3 | `float` is binary64 | kept | NUM2 | The same IEEE 754 binary64 with no trap; Canoa adds that `+ - * /`, `%`, `Math.sqrt`, the rounding functions and every conversion give the same bits on every target. |
| 4 | No implicit number conversion | changed | NUM2, NUM3, NUM4, NUM6 | `int` converts to `float` implicitly because that conversion is exact, the fixed-width types never convert implicitly, and a literal still takes the expected type when that type holds its value. |
| 5 | Strings of Unicode scalars | changed | STR1, STR2, STR5 | Equality and order by scalar stay, but `length` is gone: `s.count()` costs a pass, and its value differs from the TypeScript `length`, so it has another name. |
| 6 | Text of a `float` | kept | NUM5 | The same ECMAScript `Number::toString` text, now with an exact rule for the digits and a table of values in the conformance suite. |
| 7 | Index trap, `get(i)` | changed | ERR4, STD1 | `xs[i]` still traps out of range; the optional read is `xs.at(i)`, the TypeScript name, and a negative position counts from the end. |
| 8 | Insertion order of `Map` and `Set` | kept | TYP5 | The same, and Canoa also fixes the place of a key that is set again or deleted and inserted again, and makes `delete` O(1) amortized on every target. |
| 9 | No `T??` | kept | TYP4 | The same, and a type parameter that a signature writes as `T?` cannot be bound to an optional type, and a generic body uses no optional of a type parameter that can be (TYP4), so a generic body has one `null` too. |
| 10 | Variant from the expected type | changed | SYN5, O4 | A variant is `Shape.Circle(2.0)` anywhere or `.Circle(2.0)` where the enum or its optional is expected; a bare `Circle(2.0)` is an error, so variant names never enter the module scope. |
| 11 | Built-in capabilities | changed | TYP7, VAL10 | Five capabilities (`Equatable`, `Hashable`, `Comparable`, `Display`, `Json`) come from one table with a conformance case for each cell, and a `float` is not `Hashable`. |
| 12 | Lambda capture | kept | VAL1, VAL7 | The same model: a lambda captures variables, a captured `let` that changes is a shared variable, and its type must be plain data, so no cycle can form. |
| 13 | `try` is a prefix operator | kept | ERR1 | The same prefix operator (it binds like `await`); Canoa adds one built-in conversion to `Error` and the fix `.mapErr`. |
| 14 | An `async` call needs `await` | changed | ASY1, ASY2 | A call of an `async fn` needs `await` or `spawn`, and every `await` is a point where other tasks may run, because native async on four targets gives no other rule. |
| 15 | Tasks: `spawn`, `join`, `cancel` | changed | ASY1, ASY4 [next] | `spawn f(x)` gives a `Task<T>`, `await task` gives its result and `Task.all` waits for many; `join` is gone and cancellation is [next]. |
| 16 | A trap stops the process | changed | ERR2, ERR3 | A trap ends the current task: in the main task the program exits with status 70, a spawned task keeps the trap for its `await`, and every trap stops the process only on Swift and on Rust with `panic = "abort"`. |
| 17 | No `host` | kept | FFI2 | The same: `extern fn` is the one mechanism, with a direct call and no install step. |
| 18 | Names per target | changed | MOD5, MOD2, ID3 | Names follow one table: a module is a path in TypeScript, a module in Rust, a package in Kotlin and one file of the one Swift module; `public` names are converted by a fixed rule and must be unique after conversion, and other names may be mangled with the reserved prefix. |
| 19 | `type` is a record or a union | changed | SYN4, SYN5, TYP11 | `type` declares a record or an alias and a union is an `enum`, so `type X = A \| B` has no second reading. |
| 20 | `a..b` includes `b` | changed | SYN7 | `a..b` is gone: `a..<b` and `a..=b` say which end is in, and a range is a value with `.reversed()` and `.step(n)`. |
| 21 | Top level at first use | kept | VAL8 | The same, with four states of the cell and two fixed trap lines for a use while the initializer runs and after it failed. |
| 22 | `long` | changed | NUM1, NUM3 | There is no `long`: `int` holds timestamps, sizes and ids, and `i64` is a wrapping fixed-width type that is a `bigint` in TypeScript. |
| 23 | TypeScript async as generators | dropped | ASY1, ASY5 | TypeScript output uses native `async` functions; the start rule of ASY5 replaces the ordering that the generators kept. |
| 24 | A trap stops the TypeScript runtime | changed | ERR3, TGT2 | A trap in the main task writes its line and ends the program; in a browser it writes the line with `console.error`, and the page goes on. TypeScript code that calls a `public` function gets the `CnTrap` exception. |
| 25 | Target files and `#if` | changed | SYN13, FFI4 | `#if` stays in 0.1 with a closed list of names; a target variant file (`net.swift.cn`) is [next] and must export the same names with the same signatures as the base module. |
| 26 | Typed foreign names from `.d.ns` files | changed | FFI5, FFI6 [later], FFI11 | There are no declaration files: a `ts:` import gives foreign values that the project's `tsc` checks, FFI5b is [next], and importers for Swift, Kotlin and Rust are [later]. |
| 27 | Labels and `new` on foreign values | changed | FFI5, FFI7, SYN11 | `new Name(...)` and `as Name` are legal on foreign TypeScript values, and there are no labeled or named arguments. |
| 28 | `extern` | kept | FFI2, FFI3 | The same idea, with two exact forms: the host form (a function in a host file) and the inline form (one native expression for each target). |
| 29 | `attempt` and `hop` at the boundary | changed | ERR5, FFI10 | A foreign function that can fail declares the result `Result<T, Error>`, any other foreign exception is a trap, and native code calls Canoa on the thread of the isolate; there is no `attempt` and no `hop`. |
| 30 | Native Swift `String` | kept | STR1, STR5 | The same native `String`; generated Swift compares strings with runtime functions on the UTF-8 bytes, because Swift `==` uses canonical equivalence. |
| 31 | Mutable value semantics | kept | VAL1, VAL2, VAL3 | The same owner decision, with a static ownership pass in place of the run-time marks of the POC. |
| 32 | No `Ref<T>` | kept | VAL1, VAL7 | The same: shared variables, `&` parameters and module state do the work of `Ref<T>`. |
| 33 | `&` parameters | changed | VAL6, VAL13 | The mark stands on the parameter name (`&p: Point`), and an `async fn` may take an `&` parameter; `spawn f(&x)` and a lambda value that captures an `&` parameter are the errors X4 and X5. |
| 34 | Exclusive access through `&` | changed | VAL13, VAL6, VAL12 | Six errors (X1 to X6), decided from the text of one function, replace the run-time trap; every other overlap is answered with a copy, and copy in, copy out protects shared variables. |
| 35 | `#if` | changed | SYN13, FFI4 | `#if (cond) { } #else { }` stands on declarations and statements (the expression form is gone), with a closed list of platform names, and Swift and Rust keep a system condition as a native condition. |
| 36 | Raw target code | changed | FFI3 | Raw text stands in two places only, the expression of an inline `extern fn` and a top-level raw block; raw expressions and holes are [later]. |
| 37 | Assignment operators | changed | SYN3, NUM2 | The same forms plus `??=` and the bit forms, but `/=` exists only on `float` and `f32`, because `/` on two `int` gives a `float`. |
| 38 | `defer` | later | SYN18 [next] | `defer` is [next] (the word is reserved now); it runs when its block ends and never after a trap. |
| 39 | `weak` | later | TYP12 [later], VAL7 | Canoa has no weak reference in 0.1: a cycle through native objects is freed on TypeScript and Kotlin, not on Rust and Swift, and host code breaks it; a weak reference to a value of an `extern type` is [later]. |
| 40 | `??` with an exit | kept | ERR1, TYP9 | The same `?? return`, `?? break` and `?? continue`; `p ?? return` also starts a narrowing fact. |
| 41 | Rest parameter | kept | SYN11 | The same form, `...xs: T[]`. |
| 42 | A value becomes a variant | changed | SYN5, TYP8 | Only a variant with the mark `from` takes a value by itself, by the kind of the value; every other variant is written (SYN5, CD-types-87). |
| 43 | Collections change in place | kept | VAL2, TYP5, STD1 | The same: a `let` collection changes in place, and STD1 rule 3 adds `toSorted` and `toReversed` for a new array; `insert` and `removeAt` are not in 0.1, and `splice` serves (STD1). |
| 44 | `for (&x of xs)` | kept | SYN7, VAL6, VAL13 | The same, and X3 rejects a body that uses `xs` other than through `x`. |
| 45 | Dot-call with `&` | changed | SYN12, O4 | A method lives in `impl Type { }` and takes `self` or `&self`, and a plain function is called only as `name(value)`, so a call that changes its first argument is always visible. |
| 46 | Record literal with no expected type | changed | TYP2, PRJ7, FFI9 | An inline record type keeps the order in which its fields are written, never becomes a named record by itself (the fix writes the type at the literal), and is an error in a `public` signature. |
| 47 | A keyword as a field name | kept | SYN4, MOD5 | The same: any word except `_`, also a keyword or a reserved word of SYN4, is a field name and a member name (`{ type: "text" }`, `e.type`); MOD5 escapes it on each target. |
| 48 | Result type from the `return`s | changed | TYP8 | A `fn` writes its result type (none means `void`, and a missing one is an error with a fix), so the summary of a module is syntax only; a lambda still infers it. |
| 49 | String methods with TypeScript names | kept | STR3, STD1 | The same TypeScript names, each defined on scalars and proved by a table of cases. |
| 50 | Named arguments and `name?: T` | changed | SYN11 | `name?: T` stays and means `name: T? = null`, and named arguments are gone: options are a record parameter with optional fields and field defaults. |
| 51 | Statements at the top level | dropped | MOD3, VAL8, MOD8 | A top-level statement is an error, and when the module has no `main` its fix moves the statement into `export fn main()`, because no code of a module runs at import. |
| 52 | `print` of any value | changed | STR7, TYP7, TOOL2 | A fixed table gives the text of every type, `Map` and `Set` now print, and the text functions are IR items, not generated source text. |
| 53 | Optional record fields | changed | TYP2, SYN5, TYP8 | Optional fields stay, but a record literal becomes a variant only by the mark `from` (see NS 42). |
| 54 | A lambda with fewer parameters | kept | TYP6, STD1 | The same TypeScript rule; a function value that is passed, a named function included, gets exactly the arguments of its own type: lowering wraps it on every target (TYP6). |
| 55 | `fn` with an expression body | dropped | SYN15 | `fn f(): R => expr` is a second spelling and is rejected; write a block, or a lambda in a `const`. |
| 56 | Single-quoted strings | dropped | SYN10, SYN15 | `'c'` is a `char` literal now, and single-quoted text of another length is an error that says "use double quotes". |
| 57 | TypeScript type spellings | dropped | SYN14, SYN15, TYP10, TYP11 | `number`, `T \| null` and `interface` are errors with fixes, `type X = A \| B` is an error whose fix writes an `enum`, and only the alias form stays; untagged unions are [later]. |
| 58 | Inline unions | dropped | SYN5, TYP10 | Every enum is declared with `enum` and has the name written there, so no type takes a name from its position. |
| 59 | Narrowing of a read-only path | kept | TYP9 | The same: a fact about a path whose root is read-only (a `const`, a parameter without `&`, `self`, a loop variable without `&`, a name that a `match` pattern binds) lasts to the end of its scope, also inside lambdas. |
| 60 | An assignment as a lambda body | dropped | SYN1, SYN3 | Assignment is a statement, so the body is a block: `() => { count += 1 }`. |
| 61 | `a..<b` | kept | SYN7 | The same form; a range is a value with `.reversed()` and `.step(n)`, and the emitters write native counted loops. |
| 62 | An operator at the start of a line | changed | SYN2 | The end of a statement never depends on spaces: a closed list of tokens continues a line, and a line that starts with `+` or `-` is an error with a hint. |
| 63 | Literal default values | changed | SYN11, VAL12 | A default is any expression without `await` that names no other parameter; it is evaluated at each call that leaves the argument out, and where it is passed at the call, a hidden function of the callee's module computes it. |
| 64 | Hexadecimal and binary literals | kept | NUM4 | The same, plus `0o`; a literal takes any expected type that holds its value, such as `u64`. |
| 65 | A guard on a `match` arm | changed | SYN6 | A guard is written `pattern if (cond)`, with parentheses, as every condition of Canoa. An arm with a guard covers no value in the exhaustiveness check (SYN6). |
| 66 | Destructuring | changed | SYN1 | Record and tuple patterns stand in `const`, `let`, `for`, parameters and `match`, but an array has no pattern. |
| 67 | `trap` and `assert` | kept | STD1, ERR2, ERR3, MOD4 | The same prelude functions; their traps follow ERR3, a failed `assert` written directly in a `test` block fails that test only, and `assert` takes an optional message (MOD4). |
| 68 | Local `fn` | later | SYN19 [next] | A local `fn` is [next]; until then use a lambda in a `const`, or a private function of the module when it calls itself. |
| 69 | `match` on an optional | kept | SYN6 | The same: `null` is a pattern. |
| 70 | A variant with the name of a type | changed | SYN5, TYP10 | The collision cannot happen, because variants live inside their enum, and `type X = A \| B` is always an error with the `enum` fix. |
| 71 | Bit operators | changed | NUM3, SYN8 | Bit operators exist only on `i8` to `u64` and keep the TypeScript precedence, so `x & 1 == 0` is a type error and never a silent difference. |
| 72 | Constant defaults and record field defaults | changed | TYP2, SYN11, VAL12 | Field defaults stay and are evaluated at each literal that leaves the field out, and a parameter default may be any expression without `await` (NS 63); a field default follows the rules of a parameter default, and its names are resolved in the module of the record (SYN11). |
| 73 | Nested patterns and parameter patterns | kept | SYN1, SYN6, TGT7 | The same: patterns nest and stand in the parameters of a `fn` and of a lambda; only an array has no pattern (NS 66). |
| 74 | Narrowing of a path of a local `let` | changed | TYP9 | One flow rule replaces the list of cases: a write to the path or to a prefix ends a fact, and a top-level `let` is narrowed until the next call, `await`, operation on a foreign value that can run TypeScript code or hidden call (TYP9, point 4). |
| 75 | A local `fn` that calls itself | later | SYN19 [next] | It comes with the local `fn` in [next]. |
| 76 | List methods written in NucloScript | changed | STD1, STD2 | A prelude function is an intrinsic that each emitter maps to native code, proved by an equivalence test, not NucloScript code copied into each file. |
| 77 | Import forms for target code | changed | FFI4, MOD1 | The foreign forms stay (a default import only for `ts:`), and an import of a Canoa module may now use `as` and `* as` too. |
| 78 | A pattern of a type | dropped | TYP10, TYP13 | There is no union of types and no run-time type test, so no pattern tests a type. |
| 79 | Style notes | dropped | SYN14, SYN15, G4 | There is no second spelling, so no lint is needed: each TypeScript form is an error with a fix. |
| 80 | `export` and `public` | kept | MOD2, FFI9 | The same two levels; Canoa adds that no body can change a `public` native signature and that `canoa check` compares it with the recorded API. |
| 81 | How long a null check of a `let` holds | kept | TYP9 | The same corrections: the flow rule of TYP9 (points 2 to 4) closes the four unsound forms. |
| 82 | The small standard library | changed | STD1, STR3, NUM2 | The names are TypeScript's: `Math.round` rounds a half toward plus infinity, `Math.floor` gives an `int` and traps out of range, and `split("")` is an error that names `s.chars()`. |
| 83 | A method call in a generic function | kept | TYP4, TYP5, TYP7, TYP8 | The same: inside the generic body, `m.get(k)` on a `Map<string, V>` is a `V?` when `V` cannot be bound to an optional type (for example, when the signature writes `V?`); when `V` can be bound to an optional type, the call is an error unless its value is dropped, the fix writes `V?` in the signature, and the call becomes legal in [next] (TYP4). |
| 84 | Bit operators with assignment | changed | SYN3, VAL12, TOOL2 | The forms stay on the whole-number types, the place is evaluated one time (so `xs[next()] \|= 1` is legal), and sugar is lowered in step 5, not in the parser. |
| 85 | Pattern defaults and the rest of a list | dropped | SYN1, SYN6 | An array has no pattern, and a pattern has no default and no rest (SYN1), so `[first, ...rest]`, `[a, b = 0]` and `{ size = 10 }` are gone. |
| 86 | Narrowing of a top-level `let` | dropped | TYP9, G11 | No type rule reads the body of another function: a fact about a shared variable ends at every call, every `await`, every operation on a foreign value that can run TypeScript code and every hidden call that syntax shows (TYP9, point 4; VAL8). |
| 87 | Tuples | changed | TYP5, TYP7, SYN1, STR7, TGT4 | The `[A, B]` type stays, with tuple patterns, `Map.entries()` and the text `["a", 1]`, but a tuple is not `Hashable` (so it is not a key in 0.1) and has at most six elements; `pair[0]` with a literal index reads a part (TYP5). |
| 88 | An alias in an import of a module | kept | MOD1, MOD5 | The same form: the alias is a name of the importing file only, and the generated names follow MOD5, where no rename depends on a collision. |
| 89 | Local `async fn`, local functions that call each other | later | SYN19 [next] | It comes with the local `fn` in [next]. |
| 90 | One prelude module for each folder | dropped | STD2, TGT6, TOOL13 | A prelude function is an intrinsic that each emitter maps to native code, and what a target lacks is in the one runtime copy of the build unit, so no prelude module is written for a folder. |
| 91 | The standard library, second part | changed | NUM5, STR2, STD1, SYN7 | `int.parse` and `float.parse` accept the whole text and nothing else, `s.chars()` gives a `char[]`, and the comparator of `toSorted` returns an `int`, as in TypeScript. |
| 92 | Narrowing after an `if` and after a change of a part | kept | TYP9 | The same: a fact holds where it holds at the end of each branch that goes on, and a write below the path keeps it. |
| 93 | One name for each export, by rename | dropped | MOD5, ID3 | MOD5 drops it: no rename depends on a collision, a name that is not `public` may be mangled with the reserved prefix, `public` names must be unique after conversion, and the closed list "Target names" of MOD5 gives the errors for the names that one target cannot hold (changed in the chapter review). |
| 94 | Generic records with no name, tuples with no expected type | changed | TYP2, TYP5, PRJ7, TGT4 | On Rust, Swift and Kotlin an inline record type is one generic type for each ordered list of field names (`CnRec_x_y<A, B>`), declared one time for the build unit, and an array literal with no expected type is an array when its element types are equal after the implicit conversions, else a tuple. |
| 95 | Intersections and structural records | changed | TYP2, TYP7, SYN15 | Named records are nominal: a record does not go where another named record is expected, and the conversion is written `{ ...a }`; the intersection type `A & B` is rejected (SYN15), and `&` joins capabilities only in a constraint (TYP7). |
| 96 | `interface` removed, `type Name { }` | changed | SYN4, SYN12, TYP7 | `interface` is reserved for the user-defined interfaces of [next], and the decisions write a record type only as `type Name = { ... }`. `type Name { ... }` without `=` is an error in a user file, because a `type` with no `=` part is a form of the prelude dialect (SYN12; `../language/prelude-and-std.md`, CD-prelude-2); the name `type-without-eq` and the safe fix that inserts `=` come from `../language/grammar.md`. |
| 97 | Workers | later | ASY4 [next] | Workers are [next]: more isolates, messages are copies, and each isolate has its own top-level `let`s. |
| 98 | A task from a call with no `await` | dropped | ASY1, SYN15 | Rejected: a task starts only with `spawn f(x)`, which evaluates its arguments at the spawn. |
| 99 | Operators and small forms | changed | SYN1, SYN3, SYN8, SYN15, ERR4, NUM2, NUM6, FFI7 | `**`, `??=`, `xs?.[i]` and `x!` stay; `1 < x < 5`, `x in xs` and `xs[^1]` are rejected; `\|\|=`, `&&=` and `**=` are not in the list of SYN3, a pattern stands only in the places of SYN1 and an index is an `int` (ERR4), so the swap `[a, b] = [b, a]` and `xs[1..<3]` are errors; a conversion is a call (`int(x)`) because `as` exists only on foreign values; `let a = 1, b = 2` is an error whose fix writes two declarations (SYN3). |
| 100 | Patterns in `match` | changed | SYN6 | The list of patterns is closed: relational, range and list patterns, `as` bindings and a `match` with no subject are not in it, and a guard does their work. |
| 101 | `is` | changed | SYN6, TYP3, TYP9 | `value is .Variant` is a `bool` that narrows and takes no payload pattern; after it the payload fields are read by name. |
| 102 | Loops and declarations from other languages | changed | SYN7, SYN10, SYN12, SYN15, TYP7, MOD1, MOD3, O4 | `do while`, `loop` and `for await` are errors with fixes (SYN7), a trailing lambda is rejected, `impl` with `self` stays and gives real methods, and `import * as m` stays; `for ... where` is not a loop of SYN7, a constraint is written only `<T extends C>`, or `<T extends C & D>` for several capabilities (TYP7), `r"..."` is not a literal of SYN10, and `await` at the top level is the top-level statement error of MOD3; a default type argument is rejected (SYN15). |
| 103 | Overloads | dropped | SYN15 | Rejected: one name in one scope is one function. |
| 104 | Operator functions | dropped | SYN15, TYP7 | Rejected: on a type that is not a number, `==`, `!=` and the order operators come from the built-in capabilities only. |
| 105 | Types from other languages | changed | SYN5, SYN4, TYP1, TYP10, STD1, VAL11, O6 | A union with values is `enum Align: string { ... }` with `.raw`, `Align.from(raw)` and `Align.all`, `never` stays, `type Bit = 0 \| 1` is an error with the `enum` fix, `Partial`, `Required`, `Pick`, `Omit`, `Record` and `nameof` are not prelude names (TYP1, STD1), and `readonly` is reserved for the immutable record types of [next], whose form O6 keeps open. |
| 106 | Library functions from other languages | changed | STD1, NUM3, NUM6, ERR1, SYN10, G4 | The prelude is the table of TypeScript names of STD1, wrapping arithmetic is a fixed-width type, `x.toFixed(d)` replaces `formatFixed`, a template hole is an expression with no format specification (SYN10), and the other names of the row are not in 0.1 (STD1). |
| 107 | `std:collections` | later | STD4 [later] | `std:collections` (a deque, a heap and a sorted map) is [later]. |
| 108 | `std:regex` | later | STD4 [next], STD2 | `std:regex` is [next], and it binds the engine of each target in place of a matcher written in the language. |
| 109 | Tests | changed | MOD4 | `canoa test` runs each test on every configured target and compares the results; a failed `assert` written directly in a `test` block fails that test, a trap fails its test, and the run goes on. |
| 110 | Derived JSON | changed | STD3 | `json.encode` and `json.decode<T>` follow one wire table: a variant with a payload is an object with `"kind"` first, and an `i64` is a string, so no value loses precision. |
| 111 | C-style `for`, `by`, labels, `spawn` as a statement | changed | SYN7, TGT7, ASY1, ASY5 | A C-style `for` is an error with a fix, `by` is `.step(n)`, labels stay in the IR and are printed as native labels, and `spawn f(x)` evaluates its arguments at the spawn. |
| 112 | `>>>` | dropped | NUM3 | There is no `>>>`: `>>` on an unsigned type shifts in zeros. |
| 113 | Alternatives that bind | changed | SYN6 | Alternatives are written `p \| q`; each alternative binds the same names with the same types (SYN6). |
| 114 | Defaults that are not constants | changed | SYN11, VAL12 | A caller in another file need not pass the argument: a hidden function of the callee's module computes the default. |
| 115 | Explicit type arguments | kept | SYN1 | The same rule: after a name, `<` starts type arguments when the matching `>` is followed by `(`. |
| 116 | Attributes | changed | SYN13 | `@ts`, `@rust`, `@swift` and `@kotlin` stay, but their text is put verbatim in front of one generated declaration (`@rust(#[inline])`, where NucloScript wrote `@rust(inline)` and added the `#[ ]`), and `@ts(...)` now writes its text into the TypeScript output instead of being ignored. |
| 117 | Shadowing in one block | dropped | SYN3, SYN15 | Rejected, as TypeScript rejects it. |
| 118 | Order of records | changed | VAL10, TYP7 | A derived `compare` gives the order, so `<` and `T extends Comparable` agree on records, tuples, arrays and enums. |
| 119 | `std:async` by polling | later | ASY4 [next], STD4 [next] | Cancellation, `Task.race`, channels and timeouts are [next], on native primitives and never by polling. |
| 120 | `NAN`, `INFINITY` and `b"..."` | changed | NUM6, STD4, STR6, SYN10 | `float.NaN` and `float.Infinity` are in the prelude (`std:math` is [no]), binary data is `Bytes` (`s.bytes()`), and `b"..."` is not a literal of SYN10. |
| 121 | Calendar and UUID | later | STD4 [next] | Calendars, time zones and `std:random` are [next], and a UUID is `randomUUID()` of `std:crypto` [next] (STD4); `std:time` in 0.1 has `now`, `monotonic` and `sleep`. |
| 122 | `std:bigint` | later | STD4 [later] | `std:bigint` is [later], with the native type where the target has one (STD2). |
| 123 | `std:decimal` | later | STD4 [later] | `std:decimal` is [later], with the native type where the target has one (STD2). |
| 124 | `match` over the values of a string or int type | changed | SYN5, SYN6, TYP10 | A set of names is a raw-value enum, whose `match` is exhaustive over its variants, and a string literal where the enum is expected is an error with the exact fix. |
| 125 | `keyof` and `typeof` | dropped | SYN15 | Rejected with the other type templates. |
| 126 | An open string type | dropped | TYP10 | A union that holds `string` is not a type in 0.1. |
| 127 | String values in a union | dropped | TYP10 | There is no union of types in 0.1; untagged unions are [later]. |
| 128 | Templates `T["k"]` | dropped | SYN15 | Rejected with the other type templates. |
| 129 | A prefix for the names of the Swift runtime | changed | ID3, MOD5 | Every generated helper name has the reserved prefix (`cn_`, or `Cn` or `cn` and an upper-case letter), and a user name with that prefix is an error. |
| 130 | `std:process` and `std:io` | changed | STD4, TEST1 | `args()` and `exit(code)` are in `std:process` and `get(name)` is in `std:env`, on Rust, Swift, Kotlin and TypeScript on a server platform; no decision of 0.1 gives a function that reads standard input, and `std:io` (standard input, output with no line feed) is [next] (STD4). |
| 131 | Records that hold themselves | kept | VAL10, MOD8 | The same: such a record is legal; name resolution marks the field as indirect, also across modules, and the emitter boxes it (`Box` in Rust, an indirect box in Swift). |
| 132 | Errors of the target compilers in the source file | changed | FFI11, TOOL2, TOOL7, TOOL11 | `canoa check --compile` runs the build tool of each target inside the host project and maps its errors through the span map; the editor runs only the TypeScript check, on save. |
| 133 | `#sourceLocation` in Swift | later | TOOL11 [next] | `#sourceLocation` lines are [next]; 0.1 has the span maps of TOOL11. |
| 134 | Foreign imports in the module of a worker | later | ASY4 [next] | It comes with workers in [next]. |
| 135 | Labeled arguments of a foreign call in Swift | dropped | FFI5, FFI2, FFI9 | Swift code is reached through `extern` and host files, and a Swift function at the boundary has no argument labels. |
| 136 | Named arguments of a foreign call in Kotlin | dropped | FFI5, FFI2, SYN11 | Kotlin code is reached through `extern` and host files, and there are no named arguments. |
| 137 | `byte` and `byte[]` | changed | NUM3, STR6 | `u8` is a whole-number type with wrapping arithmetic and bit operators, and `Bytes` is the immutable native byte buffer; `u8[]` stays an ordinary array. |
| 138 | `byte[]` in the standard library | changed | STR6, STD4 | Every `std` function that takes or gives binary data uses `Bytes`; `std:bytes`, `std:crypto` and `std:random` are [next]. |
| 139 | Bytes in `std:fs` and `std:http` | changed | STD4, STR6 | The bodies of `Request` and `Response` are `Bytes`, so no second form for bytes exists; `std:fs` is [next]. |
| 140 | HMAC | later | STD4 [next] | `std:crypto` is [next]. |
| 141 | Bit operators on `byte` | changed | NUM3 | `u8` has every bit operator, shifts included, and its arithmetic wraps. |
| 142 | `std:crypto` written in the language | later | STD4 [next], STD2 | `std:crypto` is [next], with the native digest of each target, because no digest is written in the language when the target has one. |
| 143 | `cargo check` for the Rust check | changed | FFI11, G7 | `cargo check --message-format=json` runs inside the user's Cargo project, so no package is made in a temporary folder. |
| 144 | `std:http` client on Rust | later | STD4 [next] | `fetch` on the native targets is [next]; 0.1 has `fetch` on TypeScript and `serve` on Rust. |
| 145 | A wrong name in a foreign import | changed | FFI11, TOOL11 | `canoa check --compile` maps every error of a target compiler to a Canoa position through the span map, so an error in a foreign import is reported as any other error is. |
| 146 | `wrappingAdd` of a `long` | changed | NUM3 | Wrapping arithmetic is the plain `+`, `-` and `*` of `i64` and `u64`, native on every target. |
| 147 | `nns build` writes crates into `Cargo.toml` | dropped | G7, TGT6, TOOL13 | The compiler never edits a manifest; `canoa check` prints the exact line to add. |
| 148 | A `rust:` import of a crate that `Cargo.toml` lacks | changed | FFI11, TOOL11 | `cargo check` in the user's project reports the missing crate, and the span map puts the error at the import. |
| 149 | `sources` of the Rust target | dropped | G7, PRJ1, PRJ2 | Native files stay in the native project, which builds them; Canoa copies no native file. |
| 150 | TypeScript checks only with a `ts` target | kept | FFI4, FFI11, SYN13 | The same: a foreign name and an `#if` branch are checked only for the configured targets that they can belong to. |
| 151 | Errors of the files of `sources` | dropped | G7, FFI2, FFI11 | There is no `sources` list; a host function that does not fit its `extern` is an error at the `extern` line. |
| 152 | `sources` of the Swift and Kotlin targets | dropped | G7, PRJ2 | Native files stay in the native project, which builds them. |
| 153 | The `extern` file of the TypeScript target | changed | FFI2, PRJ1 | The host functions of TypeScript are in `<src>/host.ts`, a fixed place, so `canoa.json` has no key for the file. |
| 154 | `examples/social-app` as a project | changed | TEST5, PRJ2, PRJ4 | The examples are one workspace of standard ecosystem projects with Canoa inside them, and CI builds, runs and tests each one. |
| 155 | Android classes for the Kotlin check | dropped | FFI11, G7 | The Gradle compile task of the project knows its class path, so Canoa reads no Gradle cache. |
| 156 | One run of each compiler in `--compile` | kept | FFI11 | The same: one run of the build tool of each configured target. |
| 157 | `modules` and `moduleName` of the Swift target | dropped | G7, FFI11 | `swift build` in the user's package builds its modules, so `canoa.json` names none. |
| 158 | A JSON schema for the project file | kept | PRJ1, TOOL8 | The same: `canoa.json` has a schema, the VS Code extension carries it, and an unknown key is an error. |
| 159 | `check_examples.sh` | changed | TEST5, TEST1, TEST2 | CI builds, runs and tests every example on every change, and the conformance suite proves that the checker is the only gate for portable code. |
| 160 | The Rust check writes no `Cargo.lock` | dropped | FFI11, G7 | The check runs `cargo check` in the user's project, so no shadow package leaves a lock file to remove. |
| 161 | `toJsonText` | changed | STD3, TOOL2 | `json.encode` is a typed writer, derived as IR, that calls the native writers of the runtime; on TypeScript a type whose memory shape is its wire shape uses `JSON.stringify`. |
| 162 | The writers of `std:json` | changed | STD3 | The writers are functions of the runtime (`writeQuoted`, `writeInt`, ...) that no Canoa code calls. |
| 163 | A JSON parser over code points | changed | STD3, STD2 | Each target reads JSON with a native reader (`JSON.parse` on TypeScript), and no JSON parser is written in the language. |

## 6. NucloScript decisions that no Canoa decision covers

This section lists what the table could not map to a Canoa decision. This file adds no rule for any of them; the design lead decides each point. A form that a closed list of a decision leaves out is not listed here, because that decision rules it out and the sentence of its row says so: the compound assignments of SYN3, the places of a pattern in SYN1, the patterns of SYN6, the loops of SYN7, the literals of SYN10, the prelude types of TYP1 and the implicit conversions of TYP8 are such lists. Ruling R1-038 of the design lead confirms this reading for SYN1, SYN3, SYN7, SYN10 and TYP1. TYP8 states that its list is closed (R1-035). Section 5.6 of `../language/grammar.md` gives the patterns of SYN6 as a closed list.

**Rows with the status "not decided":** none.

**Parts of rows of other states that have no decision:** only the name `type-without-eq` and the safe fix of the error of row 96, which ruling R1-038 gives to `../language/grammar.md` (section 1).

The rulings R1-032 to R1-042 of the design lead (`canoa-specs/survey/design-lead-rulings.md`, Part 6) closed every point that this section listed: the five rows with the status "not decided" (NS 39, 47, 107, 122 and 123), and the parts of the rows NS 42, 43, 53, 65, 67, 72, 87, 95, 96, 99, 100, 102, 106, 113, 121 and 130. The rows of section 5 now give the rule for each point.
