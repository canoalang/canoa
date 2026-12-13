# Canoa by example

This chapter shows the language of stage [0.1] through small programs. It is for two readers:

- a TypeScript developer who reads Canoa for the first time;
- the project owner, who reviews the design (O4 asks for this review of the one-page surface in section 18).

This chapter is **informative**. It states no rule of its own. Each section links to the normative chapter that holds the rules. When this chapter and a normative chapter disagree, the normative chapter wins; when a chapter and a decision disagree, the decision wins (`../README.md`).

## Contents

- [How to read the samples](#how-to-read-the-samples)
- [1. Canoa in five minutes](#1-canoa-in-five-minutes)
- [2. Values and variables](#2-values-and-variables)
- [3. Numbers](#3-numbers)
- [4. Text](#4-text)
- [5. Records](#5-records)
- [6. Enums and match](#6-enums-and-match)
- [7. Optionals](#7-optionals)
- [8. Arrays, maps and sets](#8-arrays-maps-and-sets)
- [9. Functions and lambdas](#9-functions-and-lambdas)
- [10. Methods with impl](#10-methods-with-impl)
- [11. Generics](#11-generics)
- [12. Errors: Result, try and traps](#12-errors-result-try-and-traps)
- [13. Async: await, spawn and Task](#13-async-await-spawn-and-task)
- [14. Modules, packages and visibility](#14-modules-packages-and-visibility)
- [15. Tests](#15-tests)
- [16. Reaching TypeScript, Rust, Swift and Kotlin](#16-reaching-typescript-rust-swift-and-kotlin)
- [17. A project](#17-a-project)
- [18. The surface on one page](#18-the-surface-on-one-page)
- [19. Three complete programs](#19-three-complete-programs)
- [20. What comes after 0.1](#20-what-comes-after-01)
  - [20.1 Costs of 0.1](#201-costs-of-01)
- [21. Chapter decisions](#21-chapter-decisions)

## How to read the samples

- A sample is a complete module in a file that ends in `.cn`, unless its first line is `// fragment`. A fragment uses names from the samples around it, and its lines are not one file. (CD-tour-3)
- A first line such as `// src/todo.cn` is a **caption**. It names the file, and it is not a line of the file. Text after a `:` in a caption says what the file needs, such as its target. A caption that ends in `(continued)` adds the lines of the sample to the end of the file of the earlier sample with that name, after one empty line; line numbers count from the first line of the earlier sample. A complete sample with no caption is the file `src/main.cn` of a package whose source folder is `src`. (CD-tour-3)
- A comment `// 3.5` after a `print` call shows the line that the call writes. `// a, then b` stands for several lines in that order. A comment after any other statement is a remark, not output. When the output of a sample comes from several statements, a `text` block after the sample shows all of it. (CD-tour-1)
- The text of a value follows STR7: a string inside an array or a record is in double quotes, and a float with no fraction is written without `.0` (`numbers-and-text.md`).
- `...` inside a sample or a table cell stands for code that is left out. It is not Canoa syntax, except in a spread (`{ ...todo }`) and a rest parameter (`...values: int[]`). (CD-tour-3)
- A comment `// error: ...` marks a line that `canoa check` rejects. The comment gives the diagnostic code or a short form of the message. The full message and its fix are in the normative chapter that the section names. (CD-tour-2)
- A box "Coming from TypeScript" at the end of a section lists what differs from TypeScript. The full table of TypeScript forms is `typescript-forms.md` (SYN14).
- There is no Canoa compiler yet. The outputs in this chapter come from the rules of the normative chapters and from TypeScript programs that do the same work (section 21 says which).

## 1. Canoa in five minutes

A small complete program:

```canoa
// src/main.cn
type Todo = { title: string, done: bool = false }

enum Filter { All, Open, Done }

fn visible(todos: Todo[], filter: Filter): Todo[] {
  return match (filter) {
    .All => todos,
    .Open => todos.filter((t) => !t.done),
    .Done => todos.filter((t) => t.done),
  }
}

fn finish(&todos: Todo[], title: string) {
  const i = todos.findIndex((t) => t.title == title) ?? return
  todos[i].done = true
}

export fn main() {
  let todos: Todo[] = [{ title: "write the spec" }, { title: "ship 0.1" }]
  finish(&todos, "write the spec")
  for (const todo of visible(todos, .Open)) {
    print(todo.title)
  }
  print(`${todos.count((t) => t.done)} of ${todos.length} done`)
}
```

`canoa run` prints:

```text
ship 0.1
1 of 2 done
```

The program reads almost like TypeScript. These ten things differ:

1. **Values, not references.** `const b = a` gives `b` its own value, also for a record or an array. A change to `b` never shows in `a` (VAL1).
2. **`const` is deep.** A `const` array cannot `push`, and a `const` record cannot change a field. Use `let` for a value that changes in place (VAL2).
3. **`&` changes the caller's variable.** `fn finish(&todos: Todo[])` may change its argument, and the call says so: `finish(&todos, "x")`. Other parameters are read-only (VAL5, VAL6).
4. **Two number types.** `int` is a whole number and `float` is a 64-bit floating-point number; `/` always gives a float, so `7 / 2` is `3.5`. Whole division is `(7).div(2)` (NUM1, NUM2).
5. **Enums replace unions.** `enum Filter { All, Open, Done }` and `match` replace `"all" | "open" | "done"` and `switch`. A union type is an error with a fix that writes the enum (SYN5, SYN6, TYP10).
6. **One empty value.** `string?` holds a string or `null`; there is no `undefined`. A condition must be a `bool`: write `if (name != null)`, not `if (name)` (TYP4, SYN17).
7. **Errors are values.** A function that can fail returns `Result<T, E>`, and `try` passes the error up. A bug, such as an index out of range, is a trap that ends the program (ERR1, ERR2).
8. **Functions declare their types.** `fn f(x: int): string` writes every parameter type and the result type. A lambda is always written with parentheses: `(t) => t.done` (SYN1, TYP8).
9. **No classes.** A type gets methods in an `impl` block: `impl Todo { fn label(self): string { ... } }`. The receiver is `self`, never `this` (SYN12).
10. **One equality, no `any`.** `==` compares values, also records and arrays; `===` is an error with a fix. There is no `any`: a TypeScript library value gets a Canoa type where the program uses it (SYN8, VAL10, FFI5).

The same code compiles to TypeScript, Rust, Swift and Kotlin. A program prints the same text and ends with the same exit status on each target (G1, G9). The exceptions are a closed list, such as time, the order in which ready tasks run, and the last bit of `Math.sin`; this sample depends on none of them (G10).

## 2. Values and variables

Normative text: `values-and-ownership.md`, `types-and-checking.md` section 7.

A binding has its own value. Assignment, a parameter, a field and an element all behave as copies (VAL1).

```canoa
type Point = { x: int, y: int }

export fn main() {
  const a: Point = { x: 1, y: 2 }
  let b = a
  b.x = 10
  print(a)                   // { x: 1, y: 2 }
  print(b)                   // { x: 10, y: 2 }
}
```

The compiler removes copies that no code can observe. `canoa check --copies` lists the copies that stay (VAL9).

`const` is deep, and a parameter is read-only (VAL2, VAL5):

```canoa
// fragment
const xs = [1, 2, 3]
xs.push(4)                   // error: xs is a const and cannot change

fn move(p: Point) {
  p.x = 0                    // error: the parameter p is read-only
}
```

A **place** is a variable, a field or an element that an assignment can change: `p`, `p.x`, `xs[i]`, `m.get(k)!`. A parameter marked `&` changes the caller's place, and the call marks the argument with `&` too (VAL6, SYN12):

```canoa
type Point = { x: int, y: int }

fn shift(&p: Point, dx: int) {
  p.x += dx
}

export fn main() {
  let p: Point = { x: 0, y: 0 }
  shift(&p, 5)
  print(p.x)                 // 5
  let scores = [1, 2, 3]
  for (&s of scores) {
    s = s * 2
  }
  print(scores)              // [2, 4, 6]
}
```

`for (&s of scores)` changes each element in place (SYN7).

A lambda captures variables, as in TypeScript. A captured `let` that the lambda changes is a **shared variable**, as a top-level `let` is (VAL1, VAL7):

```canoa
fn makeCounter(): () => int {
  let n = 0
  return () => {
    n += 1
    return n
  }
}

export fn main() {
  const next = makeCounter()
  next()
  print(next())              // 2
}
```

A change to a copy that no code reads again is an error, because it is almost always a mistake (VAL9):

```canoa
// fragment
let first = todos[0]
first.done = true            // error: dead-change; this changes a copy of todos[0]
todos[0].done = true         // this changes the element
```

Two `&` arguments of one call may not overlap: for a function `fn exchange(&a: int, &b: int)`, the call `exchange(&xs[0], &xs[1])` is an error, and the fix names `xs.swap(0, 1)` (VAL13, X1). `find` gives a read-only view, so `xs.find(f)!.done = true` is an error too; to change the element, use `findIndex` and then `xs[i]` (VAL13, X6).

When a `let` is a copy of an element and the code still uses it after the change, there is no error, because the copy may be wanted. `let user = users[0]; user.active = true; save(user)` changes the copy, and `users[0]` keeps its value; the hint W3 says so (VAL9).

> **Coming from TypeScript**
> - `const b = a; b.x = 1` does not change `a`. There is no aliasing of records, arrays, maps or sets.
> - `const` freezes the whole value, as `Object.freeze` would do deeply. TypeScript `const` only fixes the binding.
> - A function changes its argument only through an `&` parameter. TypeScript functions change any object that they get.
> - `structuredClone(x)` is `const b = a`.
> - `var` is an error. One `const` or `let` declares one name or one pattern and needs a first value: `let x: int` alone and `let a = 1, b = 2` are errors (SYN3).

## 3. Numbers

Normative text: `numbers-and-text.md` sections 2 to 7, `prelude-and-std.md` section 4.

`int` is a whole number from `int.MIN` to `int.MAX`, that is ±(2^53 - 1). It is `number` in TypeScript, `i64` in Rust, `Int` in Swift and `Long` in Kotlin. `float` is a 64-bit float (NUM1).

```canoa
export fn main() {
  const total = 7
  print(total / 2)               // 3.5
  print(total.div(2))            // 3
  print(total % 2)               // 1
  print(2 ** 10)                 // 1024
  print(Math.floor(2.7))         // 2
  print(Math.round(-2.5))        // -2
  const ratio: float = total
  print(ratio * 1.5)             // 10.5
  print(2.0)                     // 2
  print((0.1 + 0.2).toFixed(2))  // 0.30
  print(int.parse("42") ?? 0)    // 42
  print(int.parse("4x2") ?? 0)   // 0
}
```

The rules in short (NUM1, NUM2):

- `/` always gives a `float` and never traps. `const half: int = total / 2` is the error `division-gives-float`, whose message names `total.div(2)` and `Math.floor(total / 2)`.
- `a.div(b)` rounds toward zero. `%` has the sign of `a`. Both trap with `division by zero` when `b` is 0.
- `+`, `-`, `*` and `**` on `int` trap with `integer overflow` when the result leaves the range. A negative exponent traps with `negative exponent`.
- `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round` return an `int` and trap with `conversion out of range` for NaN, an infinity or a value out of range.
- An `int` becomes a `float` where a `float` is expected. No other number conversion is implicit.

Conversions are calls (NUM6):

```canoa
export fn main() {
  const big = 300
  print(float(big) / 7 > 42)     // true
  print(u8.wrap(big))            // 44
  print(string(big).count())     // 3
  print(char(65))                // A
  print(i32(big))                // 300
}
```

`int(x)` on a `float` is an error whose message names the four rounding functions `Math.floor`, `Math.ceil`, `Math.round` and `Math.trunc` (NUM6). The fixed-width types `i8` to `u64` and `f32` exist for native code and for bit work. `i32(x)` checks the range, so `i32(int.MAX)` traps with `conversion out of range`, and `i32.wrap(x)` keeps the low bits. The arithmetic of the whole-number types `i8` to `u64` wraps; `f32` computes as `float` does and rounds each result to 32 bits (NUM3).

The bit operators `& | ^ ~ << >>` work only on `i8` to `u64`, not on `int` (NUM3).

> **Coming from TypeScript**
> - `number` is two types: `int` and `float`. A literal with a `.` or an exponent is a `float`.
> - `7 / 2` is `3.5` in both languages, but `const n: int = 7 / 2` is an error. Use `(7).div(2)`.
> - Overflow of `int` is a trap, not a silent loss of precision.
> - `parseInt(s)` is `int.parse(s)`, which returns `int?`, not `NaN`.
> - `Math.random` and `Math.pow` do not exist. `**` is the power operator.
> - `"n = " + n` is an error: `+` never turns a number into text. Write `` `n = ${n}` `` or `"n = " + string(n)`.
> - `-2 ** 2` is an error; write `-(2 ** 2)` or `(-2) ** 2`. There is no prefix `+`.

## 4. Text

Normative text: `numbers-and-text.md` sections 8 to 13, `prelude-and-std.md` sections 5, 6 and 14.

A `string` is an immutable sequence of Unicode scalars. A `char` is one scalar, written `'c'` (STR1, SYN10).

```canoa
export fn main() {
  const name = "Canoa"
  print(`Hello, ${name}!`)           // Hello, Canoa!
  print(name.count())                // 5
  print(name.toUpperCase())          // CANOA
  print(name.slice(0, 3))            // Can
  print(name.at(0) ?? '?')           // C
  print(name.indexOf("noa") ?? -1)   // 2
  print("a,b,,c".split(","))         // ["a", "b", "", "c"]
  const [key, value] = "title=Ship it".splitOnce("=") ?? return
  print(key)                         // title
  print(value)                       // Ship it
  for (const c of "ab") {
    print(c.code)                    // 97, then 98
  }
}
```

- `s.count()` counts scalars. There is no `s.length` and no `s[i]`; both are errors with a fix (STR2).
- A function that may find nothing returns an optional: `indexOf`, `at`, `before`, `after`, `stripPrefix`, `splitOnce` (STR2, STR3).
- A template hole takes any value with the capability `Display`. `string(x)` gives the same text (STR4, STR7).
- `print` writes the text of one value and a line end. Inside an array or a record, a string is written in double quotes (STR7).

Text that grows in a loop uses `TextWriter` (STR4):

```canoa
fn csv(rows: string[][]): string {
  let out = TextWriter()
  for (const row of rows) {
    out.write(row.join(","))
    out.write("\n")
  }
  return out.toString()
}

export fn main() {
  print(csv([["a", "b"], ["c", "d"]]))
}
```

`html.escape(text)` of `std:html` makes text safe inside HTML (section 19.2).

> **Coming from TypeScript**
> - `s.length` is `s.count()`, and it counts scalars, not UTF-16 units. `"é".count()` is 1 on every target.
> - `s[i]` and `s.charAt(i)` are `s.at(i)`, which returns `char?`.
> - `s.indexOf(t)` returns `int?`, not -1.
> - `'x'` is a `char`, not a string. `'ab'` is an error. Write strings with `"` or `` ` ``.
> - `s.replace(a, b)`, `s.substring(a, b)` and regular expressions are not in 0.1. Use `replaceAll`, `slice`, `before`, `after` and `splitOnce`.
> - `String(x)` is `string(x)`.

## 5. Records

Normative text: `types-and-checking.md` sections 4.4 and 6.7.

A record type has named fields. A field may have a default value, and a field `name?: T` is optional with the default `null` (TYP2).

```canoa
type User = { id: int, name: string, email?: string, admin: bool = false }

export fn main() {
  const ana: User = { id: 1, name: "Ana" }
  print(ana)                 // { id: 1, name: "Ana", email: null, admin: false }
  const bob = { ...ana, id: 2, name: "Bob" }
  print(bob.name)            // Bob
  const { name, admin } = bob
  print(`${name} ${admin}`)  // Bob false
  print(ana == bob)          // false
  const ana2: User = { name: "Ana", id: 1 }
  print(ana == ana2)         // true
}
```

- A named record type is nominal: two types with the same fields are different types (TYP2).
- A record literal takes its type from the expected type: `const ana: User = { ... }` gives one. Without an expected type, a literal with no spread has an inline record type: `const p = { x: 1, y: 2 }` is a `{ x: int, y: int }`. An inline record where a named type is expected is the error `inline-to-named`; its fix writes the type where the literal is made (TYP2).
- A literal with spreads of one record type, and no expected type, has that type: `bob` is a `User` (TYP2).
- `==` compares field by field (VAL10).
- A missing required field, an unknown field, and a written field that a later spread gives again (`field-overwritten`) are errors (TYP2).
- The shorthand `{ name }` means `{ name: name }`.
- A record pattern `{ name, admin }` takes fields apart in `const`, `let`, a parameter, a `for` head and `match` (SYN1).

An inline record type `{ x: int, y: int }` is legal inside a module. A `public` signature names its record types (TYP2).

> **Coming from TypeScript**
> - `type User = { ... }` declares a new nominal type, not an alias of a shape.
> - Fields are separated by `,`. A `;` is an error with a fix.
> - `{ ...a, x: 1 }` works as in TypeScript, but `{ x: 1, ...a }` is an error when `a` also has `x`.
> - `a == b` compares the contents. TypeScript `===` compares identity.
> - Optional fields are `null` when absent. There is no `undefined`, and `"email" in user` does not exist.
> - There are no classes and no `interface`. Methods come in section 10.

## 6. Enums and match

Normative text: `grammar.md` sections 4.4 and 5.6, `types-and-checking.md` sections 3.8, 4.5 and 9.

An enum lists its variants. A variant may carry named payload fields (TYP3, SYN5):

```canoa
enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }

fn area(shape: Shape): float {
  return match (shape) {
    .Circle(r) => Math.PI * r * r,
    .Rect(w, h) => w * h,
    .Empty => 0,
  }
}

fn describe(shape: Shape): string {
  if (shape is .Circle) {
    return `a circle of radius ${shape.radius}`
  }
  return "another shape"
}

export fn main() {
  const shapes: Shape[] = [.Circle(1), .Rect(2, 3), .Empty]
  for (const shape of shapes) {
    print(area(shape))       // 3.141592653589793, then 6, then 0
  }
  print(shapes[1])           // Rect(2, 3)
  print(describe(shapes[0])) // a circle of radius 1
}
```

- `.Circle(1)` is a leading-dot name. It needs an expected type, here the element type `Shape`. Without one, it is an error that names the enum to write (SYN5).
- `match` must cover every value. A missing variant is the error `non-exhaustive`, which names the missing cases (SYN6).
- A pattern in a variant is positional: `.Rect(w, h)` binds the value of `width` to `w` and the value of `height` to `h`.
- `shape is .Circle` is a `bool`. After it, `shape.radius` reads the payload field by name (SYN6, TYP9).
- An expression arm ends with `,`. A block arm `{ ... }` has no comma.

`match` also takes literals, tuples, records, `null`, `_`, alternatives `p | q` and guards `p if (c)`:

```canoa
fn label(count: int, urgent: bool): string {
  return match ([count, urgent]) {
    [0, _] => "nothing",
    [_, true] => "urgent",
    [1, false] | [2, false] => "few",
    [n, false] if (n > 9) => "many",
    _ => "some",
  }
}
```

`[count, urgent]` is a tuple subject. An arm with a guard does not count for exhaustiveness, so the last arm `_` is needed. A pattern of the wrong type, such as `1` against this tuple, is the error `pattern-type`.

A `match` used as a value has a block arm only when the block leaves with `return`, `break`, `continue` or a trap (SYN6):

```canoa
// fragment
const width = match (shape) {
  .Rect(w, _) => w,
  _ => {
    return 0
  }
}
```

An enum with raw values maps to strings or numbers (SYN5):

```canoa
enum Align: string { Left = "left", Center = "center", Right = "right" }

export fn main() {
  const align: Align = Align.from("right") ?? .Left
  print(align.raw)           // right
  print(Align.all.length)    // 3
}
```

`Align.from(raw)` returns `Align?`. A string literal where an `Align` is expected is an error whose fix writes the variant.

> **Coming from TypeScript**
> - `type Mode = "light" | "dark"` is the error `union-type`; its fix writes `enum Mode: string { Light = "light", Dark = "dark" }`.
> - A discriminated union `{ kind: "circle", radius: number } | ...` is an enum with payloads.
> - `switch` and `case` do not exist. `match` is an expression and must be exhaustive.
> - `.Circle(1)` needs a known enum type. `Circle(1)` without the dot is an error.
> - TypeScript `enum` gives numbers by default. A Canoa enum without raw values has no number.

## 7. Optionals

Normative text: `types-and-checking.md` sections 4.6, 6.6 and 8.

`T?` holds a `T` or `null` (TYP4).

```canoa
type User = { name: string, email?: string }

fn domain(user: User): string? {
  const email = user.email ?? return null
  return email.after("@")
}

export fn main() {
  const ana: User = { name: "Ana", email: "ana@example.com" }
  const bob: User = { name: "Bob" }
  print(domain(ana) ?? "none")   // example.com
  print(domain(bob) ?? "none")   // none
  if (ana.email != null) {
    print(ana.email.count())     // 15
  }
  print(bob.email?.count())      // null
  let note: string? = null
  note ??= "first"
  print(note)                    // first
  const names = ["Ana", "Bob"]
  print(names.first()!)          // Ana
}
```

- `a ?? b` gives `b` when `a` is `null`. The right side may leave: `?? return`, `?? return null`, `?? break`, `?? continue`, `?? trap("...")` (ERR1).
- `x != null`, `x == null`, `x ?? return`, `is` and `match` narrow `x`: inside `if (ana.email != null)`, `ana.email` is a `string`. A narrowed `x` is a name or a path of fields from a name, never an index or a call. A later write to `x` ends the narrowing (TYP9).
- `a?.b` gives `null` when `a` is `null`.
- `x!` gives the value and traps with `null value` when it is `null`.
- `let note = null` is the error `null-no-type`; write `let note: string? = null`.
- A top-level `let` can change during any call, so a test of it does not narrow after a call. Take a local first: `const user = current ?? return` (TYP9).

> **Coming from TypeScript**
> - There is one empty value, `null`. `undefined` does not exist.
> - `if (user)` is an error. A condition is a `bool`: `if (user != null)`, `if (!text.isEmpty)`, `if (xs.length > 0)` (SYN17).
> - `T??` is an error. An optional of an optional does not exist.
> - Assignment through `?.` (`a?.b = 1`) is an error.

## 8. Arrays, maps and sets

Normative text: `prelude-and-std.md` sections 8 to 11, `types-and-checking.md` section 4.7.

```canoa
export fn main() {
  let xs = [3, 1, 2]
  xs.push(4)
  xs.sort()
  print(xs)                                // [1, 2, 3, 4]
  print(xs.map((x) => x * 10))             // [10, 20, 30, 40]
  print(xs.filter((x) => x % 2 == 0))      // [2, 4]
  print(xs.reduce((sum, x) => sum + x, 0)) // 10
  print(xs.indexOf(3) ?? -1)               // 2
  print(xs.at(9))                          // null
  print(xs.count((x) => x > 1))            // 3
  for (const [i, x] of xs.entries()) {
    print(`${i}: ${x}`)                    // 0: 1, then 1: 2, then 2: 3, then 3: 4
  }
  for (const i of 0..<3) {
    print(i)                               // 0, then 1, then 2
  }
}
```

- `xs[i]` traps with `index out of range` when `i` is not a valid index. `xs.at(i)` returns `T?` (ERR4).
- `xs.sort()` sorts by `compare`, ascending and stable, so numbers sort by value. `xs.sort((a, b) => b - a)` takes a comparator that returns a negative, zero or positive `int`, and `xs.sortBy((u) => u.name)` takes a key (STD1, VAL10).
- `reduce` needs its initial value.
- `[]` needs an expected type: `let names: string[] = []`.
- `Array.filled(3, 0)` is `[0, 0, 0]`.
- `0..<3` and `0..=2` are ranges; both give 0, 1 and 2. `(0..<10).step(2)` gives 0, 2, 4, 6 and 8, and `(0..<3).reversed()` gives 2, 1 and 0. A step that is not positive traps with `invalid argument` (SYN7, ERR2).

A `Map` and a `Set` keep insertion order (TYP5):

```canoa
export fn main() {
  let ages = Map<string, int>()
  ages.set("Ana", 31)
  ages.set("Bob", 27)
  print(ages.get("Ana") ?? 0)    // 31
  print(ages.has("Eve"))         // false
  for (const [name, age] of ages) {
    print(`${name} is ${age}`)   // Ana is 31, then Bob is 27
  }
  print(ages)                    // Map { "Ana": 31, "Bob": 27 }

  let byDay = Map<int, string[]>()
  byDay.set(1, [])
  byDay.get(1)!.push("write")
  print(byDay.get(1))            // ["write"]

  let tags: Set<string> = Set()
  tags.add("web")
  tags.add("web")
  print(tags.size)               // 1
}
```

- `m.get(k)!.push(x)` changes the value in the map: on a `let` map, `m.get(k)!` is a place that can change. An absent key traps with `null value` (TYP5, VAL4).
- A key type must be `Hashable`: `bool`, `int`, a fixed-width whole number, `char`, `string` or an enum without payload. A `float` key is an error; a record or tuple key is [next] (TYP5).
- `map[k]` is an error; use `get` and `set`.

A tuple has 2 to 6 elements: `const pair: [string, int] = ["Ana", 31]`. Read it with a pattern, `const [name, age] = pair`, or with a literal index, `pair[0]`.

> **Coming from TypeScript**
> - `new Map()` is `Map()`, and `new Set()` is `Set()`.
> - `xs.indexOf(x)`, `xs.find(f)` and `xs.at(i)` return an optional, not -1 or `undefined`.
> - `xs[i]` out of range is a trap, not `undefined`.
> - `xs.sort()` sorts numbers by value, not as text.
> - `for (let i = 0; i < n; i++)` does not exist. Write `for (const i of 0..<n)`.
> - `for (const k in obj)` and `x in xs` do not exist. Use `for (const [k, v] of map)` and `xs.includes(x)`.
> - `[a, b] = [b, a]` does not exist. Use `xs.swap(i, j)` or a third variable.

## 9. Functions and lambdas

Normative text: `grammar.md` section 5.4, `types-and-checking.md` sections 4.8, 6.5 and 11.

```canoa
fn greet(name: string, greeting: string = "Hello"): string {
  return `${greeting}, ${name}!`
}

fn sum(...values: int[]): int {
  return values.reduce((total, v) => total + v, 0)
}

type ListOptions = { limit: int = 10, reverse: bool = false }

fn take(xs: string[], options: ListOptions = {}): string[] {
  const list = options.reverse ? xs.toReversed() : xs
  return list.slice(0, options.limit)
}

fn twice(f: (x: int) => int, x: int): int {
  return f(f(x))
}

export fn main() {
  print(greet("Ana"))                         // Hello, Ana!
  print(greet("Bob", "Hi"))                   // Hi, Bob!
  print(sum(1, 2, 3))                         // 6
  print(take(["a", "b", "c"], { limit: 2 }))  // ["a", "b"]
  print(twice((x) => x * 3, 2))               // 18
  const isEven = (n: int) => n % 2 == 0
  print([1, 2, 3, 4].filter(isEven))          // [2, 4]
}
```

- A `fn` writes the type of each parameter and its result type. With no result type the result is `void`. A `fn` that returns a value and writes no result type is the error `missing-result-type` (TYP8).
- A `fn` body is a block. `fn f(): int => 1` is the error `fn-expression-body`.
- A parameter may have a default, `name?: T` means `name: T? = null`, and the last parameter may be a rest parameter `...xs: T[]` (SYN11).
- There are no named arguments. An options record with defaults does the same work, and `= {}` makes it optional (SYN11).
- A lambda is `(x) => expr` or `(x) => { ... }`. The parentheses are always written. A lambda takes its types from the expected function type; without one, its parameters write their types, as `isEven` does (TYP8).
- A lambda that returns a record literal puts it in parentheses: `(t) => ({ ...t, done: true })` (SYN1).
- A function type names its parameters: `(x: int) => int` (TYP6).
- A function with fewer parameters fits a function type with more: `filter` passes `(value, index)`, and `isEven` takes one (TYP6).
- A function inside a function is [next] (SYN19). Use a lambda in a `const`.
- An exported function is a `fn`. `export const f = (x: int) => x` is an error that shows the `fn` form (SYN4).

> **Coming from TypeScript**
> - `function f(x)` is `fn f(x: int): int`. The types are always written on a `fn`.
> - `x => x + 1` without parentheses is an error with a fix.
> - Overloads do not exist (SYN15). Use a default, an options record or two names.
> - `this` does not exist in a function. `arguments` does not exist.
> - A lambda has no default parameter and no rest parameter.

## 10. Methods with impl

Normative text: `grammar.md` section 5.4, `types-and-checking.md` sections 3.7 and 12.3.

An `impl` block adds functions to a type of the same module (SYN12):

```canoa
type Counter = { count: int = 0, step: int = 1 }

impl Counter {
  fn withStep(step: int): Counter {
    return { step }
  }

  fn next(self): int {
    return self.count + self.step
  }

  fn advance(&self) {
    self.count += self.step
  }
}

export fn main() {
  let c = Counter.withStep(5)
  c.advance()
  c.advance()
  print(c.count)             // 10
  print(c.next())            // 15
}
```

- `fn next(self)` reads the receiver. `fn advance(&self)` changes it, so the receiver must be a `let` or another place that can change.
- A function without `self` is static: `Counter.withStep(5)`.
- `impl` works for records and enums: `impl Shape { fn area(self): float { ... } }`.
- An `impl` takes no visibility word. Its functions are visible where the type is visible.
- A method and a field cannot have the same name.
- `c.next` without a call is an error; write the lambda `() => c.next()`.
- `impl` on a built-in type, or on a type of another module, is an error. A user `interface` with `impl Interface for Type` is [next] (TYP7).

> **Coming from TypeScript**
> - There are no classes, no constructors and no `new` for Canoa types. A record literal or a static function builds a value.
> - `this` is `self`, and it is a declared parameter.
> - A method that changes the receiver says so with `&self`.
> - There is no inheritance. An enum lists the cases that a class hierarchy would list.

## 11. Generics

Normative text: `types-and-checking.md` section 10.

```canoa
type Page<T> = { items: T[], total: int }

fn page<T>(xs: T[], size: int): Page<T> {
  return { items: xs.slice(0, size), total: xs.length }
}

fn largest<T extends Comparable>(xs: T[]): T? {
  return xs.max()
}

fn describe<T extends Display>(xs: T[]): string {
  return xs.map((x) => string(x)).join("; ")
}

export fn main() {
  print(page(["a", "b", "c"], 2))         // { items: ["a", "b"], total: 3 }
  print(largest([3, 9, 4]) ?? 0)           // 9
  print(describe([1, 2, 3]))               // 1; 2; 3
  print(largest<string>([]) ?? "none")     // none
}
```

- Type parameters stand on `type`, `enum`, `fn` and `impl`: `type Page<T>`, `enum Tree<T>`, `impl Page<T>` (TYP7).
- A constraint names capabilities: `<T extends Comparable & Display>`. The five capabilities are `Equatable`, `Hashable`, `Comparable`, `Display` and `Json`. The compiler derives them; a program does not declare them (TYP7).
- A call infers the type arguments. `largest<string>([])` writes them.
- In a generic body, `xs.first() ?? d` on a `T[]` is the error `optional-of-type-parameter`, because `T` itself may be optional. Write `T?` in the signature, or use `xs.length > 0 ? xs[0] : d` (TYP4).

> **Coming from TypeScript**
> - A constraint is a list of capabilities, not a shape. `<T extends { id: number }>` does not exist.
> - `keyof`, `typeof` in a type, mapped types, conditional types and intersections do not exist (SYN15).
> - A type argument has no default.
> - `any` and `unknown` do not exist.

## 12. Errors: Result, try and traps

Normative text: `execution.md` sections 5 and 6, `prelude-and-std.md` sections 3 and 12.

Canoa has two kinds of failure (ERR1, ERR2):

- An **expected failure**, such as bad input, is a value of type `Result<T, E>` with the variants `.Ok(value)` and `.Err(error)`.
- A **bug**, such as an index out of range, is a **trap**. A trap ends the current task, and a trap in the main task ends the program with exit status 70 (ERR3). Canoa code cannot catch a trap; only `std` stops one, in a `Task`, in the request handler of `http.serve` and in the test runner.

```canoa
import * as json from "std:json"

type Settings = { port: int, host: string = "localhost" }

fn parsePort(text: string): Result<int, string> {
  const port = int.parse(text) ?? return .Err(`not a number: ${text}`)
  if (port < 1 || port > 65535) {
    return .Err(`out of range: ${port}`)
  }
  return .Ok(port)
}

fn load(text: string): Result<Settings, Error> {
  const settings = try json.decode<Settings>(text)
  return .Ok(settings)
}

export fn main(): int {
  match (parsePort("80a")) {
    .Ok(port) => print(port),
    .Err(message) => print(message),       // not a number: 80a
  }
  print(parsePort("8080").ok() ?? 0)       // 8080
  match (load(`{"port": 8080}`)) {
    .Ok(settings) => {
      print(`${settings.host}:${settings.port}`)   // localhost:8080
      return 0
    }
    .Err(error) => {
      print(error.message)
      return 1
    }
  }
}
```

- `try e` gives the value of an `.Ok`, or returns the `.Err` from the nearest function. That function must return a `Result` (ERR1).
- `try` converts the error when the function returns `Result<T, Error>` and the error has the capability `Display`: here a `json.JsonError` becomes an `Error` (ERR1). For another error type, the fix writes `.mapErr(...)`.
- A dropped `Result` is the error `dropped-result`. Handle it with `try` or `match`, or drop it on purpose with `_ = f()` (SYN16).
- `try` on an optional is an error that names `?? return`.
- `main` and a `test` block do not return a `Result`, so `try` cannot stand directly in them. Use `match` there.
- `r.map(f)`, `r.mapErr(f)`, `r.ok()` and `r.err()` work on any `Result`.
- `Error("text")` builds an `Error` with `name` and `message`. `new Error(...)` is an error.

A trap writes one line to standard error and ends the program with status 70 (ERR3):

```canoa
export fn main() {
  const xs = [1, 2, 3]
  print(xs[5])
}
```

```text
canoa: trap: index out of range
```

The first line of a trap is `canoa: trap: ` followed by a text from a closed list (ERR2): `index out of range`, `null value`, `integer overflow`, `division by zero`, `conversion out of range`, `negative exponent`, `invalid char`, `invalid argument`, `assertion failed`, `foreign exception`, `wrong thread`, the two lines of module state (`<name> is used while it is being initialized` and `initializer of <name> failed`, VAL8), and the message of `trap("message")`. A second line `  at file:line` may follow. `trap(message)` has the type `never`, so `?? trap("no user")` is legal.

> **Coming from TypeScript**
> - `throw`, `try { } catch { }` and `finally` do not exist. `try` is an operator on a `Result`.
> - A function that can fail says so in its type. A caller cannot forget the error, because a dropped `Result` is an error.
> - A trap is not an exception. It ends the program; a test or a native caller sees it as a failure.
> - `JSON.parse(text)` is `json.decode<T>(text)`, which checks the shape and returns a `Result`.

## 13. Async: await, spawn and Task

Normative text: `execution.md` section 7, `prelude-and-std.md` section 13.

```canoa
import * as time from "std:time"

async fn load(id: int): string {
  await time.sleep(10 * id)
  return `page ${id}`
}

async fn child() {
  print("child")
}

export async fn main() {
  const task = spawn child()
  print("main")
  await task
  const first = await load(1)
  print(first)
  const pages = await Task.all([2, 3].map((id) => spawn load(id)))
  print(pages)
}
```

`canoa run` prints:

```text
main
child
page 1
["page 2", "page 3"]
```

- An `async fn` compiles to the native async form of each target: a `Promise`, a Rust future, a Swift `async` function, a Kotlin `suspend` function (ASY1).
- A call of an `async` function needs `await` or `spawn`. A call with neither is an error (ASY1).
- `await` stands only in an `async fn`, an `async` lambda or a `test` block.
- `spawn f(x)` starts a task and gives a `Task<T>`. The task starts when the current task reaches its next `await`, so the sample prints `main` before `child` (ASY5).
- `await Task.all(tasks)` waits for all tasks and gives the results in argument order.
- A task runs alone between two `await`s. Two tasks never run at the same time, so a top-level `let` needs no lock (ASY2).
- A trap in a spawned task stays in the task: `await task` raises it in the awaiting task. When no wait of the task has started at the moment the task traps, the runtime writes the trap line, the program goes on, and its exit status is 70 when it ends (ERR3, point 2; ASY6).
- `_ = spawn f(x)` drops a task whose result is a `Result` on purpose (SYN16).
- `spawn f(&x)` is an error, and so is a shared variable, such as a top-level `let`, passed with `&` to an `async` call. The fix passes the value and returns the new value (VAL13, X4).

> **Coming from TypeScript**
> - `Promise<T>`, `.then(...)` and `Promise.all` are `Task<T>`, `await` and `Task.all`.
> - A call of an `async` function without `await` is an error, not a floating promise. `spawn` says "run this without a wait".
> - `for await` does not exist.
> - `Task.race`, cancellation, timeouts and workers are [next] (ASY4).

## 14. Modules, packages and visibility

Normative text: `types-and-checking.md` sections 3.5 and 3.6, `execution.md` sections 3 and 4.

Each `.cn` file is a module. A name is private to its file unless the file exports it (MOD1, MOD2):

```canoa
// src/todo.cn
export type Todo = { id: int, title: string, done: bool = false }

export fn label(todo: Todo): string {
  return `${mark(todo)} ${todo.title}`
}

fn mark(todo: Todo): string {
  return todo.done ? "[x]" : "[ ]"
}
```

```canoa
// src/main.cn
import { Todo, label } from "./todo"
import * as json from "std:json"

export fn main() {
  const todo: Todo = { id: 1, title: "write the spec" }
  print(label(todo))         // [ ] write the spec
  print(json.encode(todo))   // {"id":1,"title":"write the spec","done":false}
}
```

- `export` makes a name visible to the other modules of the project and to the packages that depend on it.
- `public` adds the name to the native API, which TypeScript, Rust, Swift or Kotlin code calls. `public` implies `export` (MOD2, FFI8).
- A path starts with `./` or `../` for a module of the same package. It has no extension.
- A `std` module is imported as a name space only: `import * as json from "std:json"`. `import { encode } from "std:json"` is an error (MOD1).
- A package that `canoa.json` lists as a dependency is imported by its name: `import { Todo } from "shared/todo"` (PRJ4).
- `export { Todo } from "./todo"` re-exports a name.
- A module holds declarations only. A statement at the top level is an error; put it in `export fn main()` (MOD3).
- A program has `export fn main()`. It may be `async`, take `args: string[]` and return the exit status as an `int` (MOD3).
- Top-level `const` and `let` bindings are **module state**. Each one gets its value at its first use, not when another module imports the file (VAL8). Import cycles are legal (MOD8).

The `std` modules of 0.1 are `std:json`, `std:time`, `std:env`, `std:process`, `std:html` and `std:http` (STD4). `print`, `assert`, `Map` and the other prelude names need no import.

> **Coming from TypeScript**
> - `export default` does not exist. Import names in braces or as a name space.
> - A file has no side effects when another file imports it.
> - `console.log(x)` is `print(x)`.

## 15. Tests

Normative text: `execution.md` section 8.

A `test` block stands in any module, next to the code that it tests (MOD4):

```canoa
// src/todo.cn (continued)
test "a new todo is open" {
  const todo: Todo = { id: 1, title: "a" }
  assert(!todo.done, "a new todo must be open")
  assertEqual(label(todo), "[ ] a")
}

test "a done todo shows a mark" {
  const todo: Todo = { id: 2, title: "b", done: true }
  assertEqual(label(todo), "[ ] b")
}
```

The second test expects the wrong text on purpose. `canoa test` builds one test program for each target of the package, runs it, and compares the results (MOD4). The test program of each target writes one protocol line for each test:

```text
ok a new todo is open
FAILED a done todo shows a mark: expected "[ ] b", got "[x] b" at todo.cn:19
```

- `assertEqual(actual, expected)` fails with the message `expected <E>, got <A>`, where `<E>` is the text of `expected` and `<A>` the text of `actual`, each by STR7, so a string stands in double quotes.
- The file is `todo.cn`, the path relative to the source folder `src`. Line 19 is the line of the failed `assertEqual`: the nine lines of the sample in section 14, one empty line, and then the lines of this sample (CD-tour-3).
- `canoa test` then writes one line for each test. Here each test gives the same protocol line and the same output on every target, so the lines are the protocol lines: `ok a new todo is open` and `FAILED a done todo shows a mark: expected "[ ] b", got "[x] b" at todo.cn:19`. A test whose result differs between targets gets the line `FAILED <name>` and then one line for each target, and the list of the differences that G10 allows follows the last test (`../toolchain/testing.md`, section 9). Standard error gets `1 passed, 1 failed, 0 need the host project`, and the exit code is 1, because a test fails.
- The name of a test is a plain string literal, unique in the package.
- A failed `assert` or `assertEqual` written directly in the test fails the test, and the run goes on with the next test. Anywhere else, such as in a function that the test calls, it is the trap `assertion failed`. That fails the test too: the protocol line shows `trap: assertion failed` and the line of the keyword `test`, and the tool starts the test program again at the next test (MOD4; `execution.md`, section 8.4).
- A test may `await`. It cannot use `try`; use `match` or `assert(r is .Ok)`.
- A test sees the private names of its module. Normal builds leave tests out.

> **Coming from TypeScript**
> - No test framework and no `describe` or `it`. The test runner is part of `canoa`.
> - One test run covers four targets. A test that passes on TypeScript and fails on Swift is a failure.

## 16. Reaching TypeScript, Rust, Swift and Kotlin

Normative text: `interop.md`.

Portable Canoa code compiles to all four targets. When a program needs a platform API, it uses one of three levels, and the spelling of each level 2 and level 3 form marks it (G5, FFI1; `interop.md`, section 2):

| Level | Forms | Mark |
| --- | --- | --- |
| 1. Portable code | the rest of this chapter | none |
| 2. Typed target code | `extern fn`, `extern type`, foreign imports, foreign TypeScript values, `#if` | the word `extern`; the prefixes `ts:`, `rust:`, `swift:`, `kotlin:` in an import; the form `#if` |
| 3. Raw target code | the text of an inline `extern fn` or an `extern type`, a top-level raw block, the text of an attribute | a tag `ts`, `rust`, `swift` or `kotlin` followed by a fence of backticks; `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)` |

### 16.1 `extern fn`

An `extern fn` declares a function that is written in a target language (FFI2). Without a body, a hand-written **host** function implements it on each target:

```canoa
// src/device.cn
extern fn deviceName(): string

export fn greeting(): string {
  return `Hello from ${deviceName()}`
}
```

| Target | The host function |
| --- | --- |
| TypeScript | `export function deviceName(): string` in `host.ts` of the source folder, here `src/host.ts` |
| Rust | `pub fn device_name() -> String` in the module `crate::host`, which the user declares with `mod host;` in the crate root that includes the generated tree: `src/lib.rs` in the templates, never `src/main.rs` of a package that also has `src/lib.rs`, because that file is a second crate (`interop.md`, section 3.2; PRJ2) |
| Swift | `func deviceName() -> String`, top level, in the Swift module of `canoa.json` |
| Kotlin | `fun deviceName(): String`, top level, in the Kotlin package of `canoa.json` |

With a body of raw entries, the compiler writes the function itself. A target with no entry uses the host form:

```canoa
extern fn nowMs(): int { ts`Date.now()` kotlin`System.currentTimeMillis()` }
```

- An `extern async fn` is a native async function.
- An `extern fn` that returns `Result<T, Error>` turns a native exception into `.Err` (ERR5). Any other native exception is the trap `foreign exception`.
- ``extern type View { ts`HTMLElement` swift`UIView` }`` names a native type. Canoa code passes it around as a reference and cannot look inside it (TYP12).
- The target compiler checks each raw entry. Canoa does not read raw text (FFI3).

### 16.2 Foreign TypeScript values

A `ts:` import gives a **foreign value**: a TypeScript value with no Canoa type (FFI4, FFI5). Canoa code may use its members, call it, `await` it and assign to its members. The project's own `tsc` checks each use:

```canoa
// src/main.cn: target ts, platform browser
import { document, HTMLInputElement } from "ts:global"

export fn main() {
  const input = document.querySelector("#name") as HTMLInputElement
  const button = document.querySelector("#greet")!
  button.addEventListener("click", () => {
    const name: string = input.value
    const greeting = name.isEmpty ? "Hello!" : `Hello, ${name}!`
    document.getElementById("out")!.textContent = greeting
  })
}
```

- `as HTMLInputElement` gives the foreign value a TypeScript type for `tsc`; it checks nothing at run time. `!` traps with `null value` when the value is `null` or `undefined`. With `Date` imported from `ts:global`, `new Date()` builds a foreign value; `as` and `new` on a Canoa value are errors (FFI7).
- `const name: string = input.value` gives the value a Canoa type. A position in the code where a Canoa type is written is a **conversion position**: a `const` or `let` with a written type, an assignment to a Canoa place, an argument of a Canoa function, a `return` from a Canoa function, a field of a record literal of a known type, and the other positions of `interop.md`, section 6.4. The check happens there, and a record or an array is copied there (FFI5).
- These operations need a Canoa type first: `==` and `!=` (except with `null`), `<` and the other comparisons, arithmetic and `+`, a template hole, `for`, `match` and `is`, a pattern, `??` and `try`, and an argument of a generic parameter, such as `print(input.value)`. With a foreign operand each one is the error `foreign-needs-type`, whose message shows the typed `const` (`interop.md`, section 6.3).
- A Canoa value given to foreign code is a copy, unless Canoa code never uses it again (FFI5).
- A lambda given to foreign code is a callback. Its parameters with no written type are foreign values.
- `import { z } from "ts:zod"` and `import * as fs from "ts:node:fs"` work the same way for npm packages and Node modules.

`rust:`, `swift:` and `kotlin:` imports add a native import to the generated file. Their names are usable only in raw text and in `extern type` entries. Typed access to Rust, Swift and Kotlin libraries is [later] (FFI6).

### 16.3 `#if`

`#if` keeps code for some targets, platforms or build modes (SYN13, FFI4):

```canoa
#if (browser) {
  fn storageKey(): string {
    return "web.notes"
  }
} #else {
  fn storageKey(): string {
    return "notes"
  }
}

export fn saved(count: int): string {
  let text = `saved ${count} notes in ${storageKey()}`
  #if (debug) {
    text = `${text} (debug build)`
  }
  return text
}
```

- The condition names are a closed list: the targets `ts`, `rust`, `swift`, `kotlin`; the platforms `browser`, `node`, `bun`, `deno`, `android`, `jvm`; the systems `ios`, `macos`, `linux`, `windows`; and `debug`. They combine with `!`, `&&`, `||` and parentheses.
- `#if` stands at the top level, in an `impl` and in a block. It is not an expression.
- `#else #if` is an error. A chain nests: `#else { #if (c) { ... } }`.
- `canoa check` checks every branch one time, with the set of configurations in which the branch exists. A use of a name that does not exist in one of those configurations is the error `missing-in-configuration`. Two declarations of one name, such as the two `storageKey` functions, are legal when their sets do not overlap and their signatures are equal (`interop.md`, section 7.3).

Attributes put native text in front of one generated declaration: `@rust(#[inline])`, `@swift(@available(*, deprecated))`, `@kotlin(@Deprecated("..."))`, `@ts(/** @deprecated */)` (SYN13).

> **Coming from TypeScript**
> - A TypeScript library is still one `import` away, with a `ts:` prefix. Its values need a Canoa type before Canoa code computes with them.
> - `any` from a library is an error where a Canoa type is written. `tsc` reports it at the Canoa position.
> - A project with the one target `ts` uses the DOM with no `#if`.

## 17. A project

Normative text: `../toolchain/cli-and-projects.md`, sections 4 to 11, and `../toolchain/npm-and-vite.md`, sections 5 to 8 (PRJ1 to PRJ7, TOOL5).

Canoa lives inside the project of each ecosystem. A template writes a standard Vite, Cargo, SwiftPM or Gradle project with Canoa in it (G7, PRJ3):

```sh
npm create canoa@latest my-app
```

`create-canoa` asks for a template and an extension, and then runs `canoa new <dir> --template <name> --ext cn|canoa`. The templates are `web` (Vite), `api` (Cargo, a server on `http.serve`), `swift` (SwiftPM; `--ios` adds a SwiftUI app), `kotlin` (Gradle; `--android` adds an Android module), `library` (a shared package) and `workspace` (all of them around one `shared/`). Each template has a `package.json` that pins `canoa` and has the scripts `dev`, `build`, `test` and `check`. There is no Node or Bun template in 0.1.

`canoa init` adds Canoa to a project that exists: it writes `canoa.json` and prints the lines to add to the manifest of the ecosystem. It does not edit the manifest (G7, PRJ3).

Each package has a `canoa.json` (PRJ1):

```json
{
  "name": "web",
  "src": "src",
  "main": "main.cn",
  "dependencies": { "shared": "../shared" },
  "targets": {
    "ts": { "platform": "browser", "serverPlatform": "node" }
  }
}
```

The other targets are `"rust": {}`, `"swift": { "module": "AppCore" }` and `"kotlin": { "package": "dev.example.app", "platform": "android" }`. An unknown key is an error.

How each ecosystem builds the Canoa sources (PRJ2):

| Ecosystem | Canoa sources | Generated code | The hook |
| --- | --- | --- | --- |
| Vite | `src/` | in memory | the plugin `canoa/vite` in `vite.config.ts` |
| Node, Bun, Deno | `src/` | `x.cn.ts` next to `x.cn` | `canoa build` or `canoa watch`; Bun also has the loader `canoa/bun` |
| Cargo | `src/` | `$OUT_DIR/canoa/`, or `src/canoa/` with `"out": "src/canoa"` for a crate that must build without Canoa | `build.rs` of the template runs `canoa build --target rust --out-dir $OUT_DIR/canoa --message-format json` and prints the `cargo::rerun-if-changed` lines; `src/lib.rs` includes the tree (TGT3, PRJ2); a program such as the template `api` adds `src/main.rs`, which calls `api::canoa::main::cn_main` (`execution.md`, section 3.5) |
| SwiftPM, Xcode | `Sources/<Target>/canoa/`, with `exclude: ["canoa"]` in the target | `Sources/<Target>/Generated/` | `canoa build` or `canoa watch`; a Run Script phase in Xcode |
| Gradle | `src/main/canoa/` | a folder that Gradle gives to the task | one task in the build file runs `canoa build --target kotlin` |

A program starts from a small hand-written entry file that calls the start function `cn_main` (MOD3). For Vite it is `src/entry.ts`, which `index.html` names:

```ts
// src/entry.ts
import { cn_main } from "./main.cn";
cn_main();
```

For Rust it is `fn main` in `src/main.rs`, for Swift `main.swift`, and for Kotlin `fun main`.

The commands (TOOL5):

| Command | Work |
| --- | --- |
| `canoa new <dir> --template <name>` | writes a project from a template (PRJ3) |
| `canoa init` | adds `canoa.json` to a project that exists (PRJ3) |
| `canoa check` | parse, check, and run `tsc` on the TypeScript output; `--compile` also runs each target compiler (FFI11); `--copies` lists the copies (VAL9) |
| `canoa build [--target t] [--out-dir dir] --debug\|--release` | writes the generated code; the default is every target and `--debug` |
| `canoa watch` | builds again after each change |
| `canoa run [--target t]` | builds the program in a scratch host (a project that the tool writes and owns under `.canoa/test/<target>/`) and runs it; the default target is the first in `canoa.json` |
| `canoa test [--target t]` | runs the tests on every target, or on one (MOD4) |
| `canoa fmt` | formats the sources: 2 spaces for each level, 100 columns, each statement on its own line, and a `;` only before a statement that would otherwise continue the line above (`grammar.md`, section 10) |
| `canoa fix [files]` | applies the fixes that are marked safe |
| `canoa lsp` | the language server for editors |
| `canoa sync` | writes the tool folder `.canoa/` |

The Vite plugin uses `canoa service --stdio`, and `canoa --exe-path` prints the path of the binary. Every command except `canoa lsp`, `canoa service` and `canoa --exe-path` takes `--message-format human|json` and `--timings` (TOOL5).

The exit code of a command is 0 for success, 1 for errors in the program, 2 for configuration errors and 3 for an internal error (TOOL5). `canoa run` returns the exit status of the program when its build has no error. A build hook finds the compiler through `CANOA_BINARY`, then `node_modules/canoa`, then `PATH` (PRJ5). Every generated file starts with `// Generated by canoa from <source path>. Do not edit.` (PRJ6)

> **Coming from TypeScript**
> - `npm run dev` with Vite works as before. A `.cn` file is a module that TypeScript files import.
> - A TypeScript file imports `./todos.cn` under Vite and Bun, and the generated `./todos.cn.ts` with files on disk (FFI8).

## 18. The surface on one page

Every form of the language of 0.1, one line each. The grammar is `grammar.md`; the TypeScript forms that Canoa rejects, each with its fix, are in `typescript-forms.md` (SYN14, SYN15). O4 asks the owner to review two spellings on this page: the leading dot of enum variants (`.Circle(1)`, SYN5) and `impl` with `self` (SYN12).

**Modules and declarations**

| Form | Sample |
| --- | --- |
| named import | `import { Todo, label } from "./todo"` |
| package import | `import { Todo } from "shared/todo"` |
| `std` import | `import * as json from "std:json"` |
| foreign import | `import { z } from "ts:zod"`, `import * as fs from "ts:node:fs"`, `import { document } from "ts:global"` |
| native import | `import "swift:Foundation"`, `import { File } from "kotlin:java.io"`, `import { HashMap } from "rust:std::collections"` |
| re-export | `export { Todo } from "./todo"` |
| binding | `const limit = 10`, `let count: int = 0` |
| record type | `type Todo = { id: int, title: string, done: bool = false, note?: string }` |
| type alias | `type Pair = [string, int]`, `type Check = (value: int) => bool` |
| generic type | `type Page<T> = { items: T[], total: int }` |
| enum | `enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }` |
| raw-value enum | `enum Align: string { Left = "left", Right = "right" }` |
| function | `fn area(width: float, height: float = 1): float { return width * height }` |
| parameters | `fn f(a: int, b: int = 2, c?: string, ...rest: int[]) { ... }` |
| `&` parameter | `fn add(&todos: Todo[], title: string) { ... }` |
| async function | `async fn load(id: int): Result<User, Error> { ... }` |
| generic function | `fn largest<T extends Comparable>(xs: T[]): T? { ... }` |
| methods | `impl Todo { fn label(self): string { return self.title } }` |
| functions inside `impl` | `fn label(self): string { ... }` reads, `fn toggle(&self) { ... }` changes, `fn blank(): Todo { ... }` is static; each on its own line |
| visibility | `export fn f() { ... }`, `public fn f() { ... }`, no word for private |
| entry point | `export async fn main(args: string[]): int { ... }` |
| test | `test "a todo toggles" { ... }` |
| host extern | `extern fn deviceName(): string` |
| inline extern | ``extern fn nowMs(): int { ts`Date.now()` kotlin`System.currentTimeMillis()` }`` |
| extern type | ``extern type View { ts`HTMLElement` swift`UIView` }`` |
| raw block | a tag and a fence of three backticks at the top level (`interop.md`, section 4.2) |
| conditional code | `#if (swift && ios) { ... } #else { ... }` |
| attribute | `@rust(#[inline])` before a declaration |
| comments | `// line`, `/* block */`, `/** doc */` |

**Statements**

| Form | Sample |
| --- | --- |
| assignment | `x = 1`, `todo.done = true`, `xs[i] = 0`, `m.get(k)! = v` |
| compound assignment | `n += 1`, `-= *= %= ??=`; `/=` on floats; `&= \|= ^= <<= >>=` on `i8` to `u64` |
| step | `n++`, `n--` (statements, not expressions) |
| drop on purpose | `_ = store.save(todo)` |
| call, await, spawn, try | `f(x)`, `await time.sleep(10)`, `spawn refresh()`, `try save(todo)` |
| if | `if (a) { ... } else if (b) { ... } else { ... }` |
| while | `while (n > 0) { n-- }`, `while (true) { ... }` |
| for | `for (const x of xs) { ... }` |
| for with a pattern | `for (const [k, v] of map) { ... }`, `for (const [i, x] of xs.entries()) { ... }` |
| for over a range | `for (const i of 0..<n) { ... }`, `for (const i of (0..=10).step(2)) { ... }` |
| for that changes | `for (&x of xs) { x = x * 2 }` |
| label | `outer: for (const row of rows) { ... break outer ... }` |
| leave | `return`, `return x`, `break`, `continue` |
| match statement | `match (r) { .Ok(v) => print(v), .Err(e) => { print(e.message) } }` |
| conditional code | `#if (debug) { print("debug build") }` |

**Expressions**

| Form | Sample |
| --- | --- |
| literals | `42`, `0xFF_FF`, `3.14`, `1e3`, `true`, `null`, `'c'`, `"text"`, `` `Hello, ${name}!` `` |
| array, tuple | `[1, 2, 3]`, `["Ana", 31]` (a tuple `[string, int]`) |
| record | `{ title: "a", done: false }`, `{ title }`, `{ ...todo, done: true }` |
| variant | `.Circle(1)`, `.Empty`, `Shape.Empty`, `.Ok(value)`, `.Err(error)` |
| lambda | `(x) => x + 1`, `(t) => ({ ...t, done: true })`, `(n: int) => { return n * 2 }`, `async (id) => await load(id)` |
| call | `f(x)`, `f<T>(x)`, `v.m()`, `Type.f()`, `Map()`, `Set(values)`, `Error("text")`, `string(x)` |
| `&` argument | `add(&todos, "write")` |
| member, index | `user.name`, `xs[i]`, `pair[0]` |
| optional | `a?.b`, `a ?? b`, `a!`, `a ?? return`, `a ?? trap("missing")` |
| conditional | `done ? "[x]" : "[ ]"` |
| match | `match (shape) { .Circle(r) => r * 2, _ => 0 }` |
| test of a variant | `shape is .Circle` |
| error and async | `try e`, `await e`, `spawn f(x)` |
| arithmetic | `+ - * / % **`, unary `-` |
| comparison | `== != < <= > >=` |
| logic | `&& \|\| !` |
| bits (`i8` to `u64`) | `& \| ^ ~ << >>` |
| ranges | `0..<n`, `1..=n` |
| foreign type assertion | `document.querySelector("#a") as HTMLInputElement` (foreign values only) |
| foreign construction | `new Date()` (a foreign type, here `Date` from `ts:global`) |

**Patterns** (in `const`, `let`, parameters, `for` heads and `match`; only the first four are legal outside `match`)

| Form | Sample |
| --- | --- |
| name | `x` |
| wildcard | `_` |
| tuple | `[a, b]` |
| record | `{ title, done: isDone }` |
| literal | `0`, `"GET"`, `true` |
| variant | `.Empty`, `.Circle(r)`, `.Rect(w, _)` |
| null | `null` |
| alternatives | `.Rect(_, _) \| .Empty` |
| guard | `n if (n > 9)` |

**Types**

| Form | Sample |
| --- | --- |
| primitive | `bool`, `int`, `float`, `char`, `string` |
| fixed width | `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` |
| result only | `void`, `never` |
| optional, array, tuple | `string?`, `int[]`, `[string, int]` |
| record | a named type, or an inline `{ x: int, y: int }` (not in a `public` signature) |
| function | `(value: int) => bool`, `async (id: int) => User` |
| prelude | `Map<string, int>`, `Set<string>`, `Result<T, E>`, `Task<T>`, `Error`, `Bytes`, `TextWriter` |
| constraint | `<T extends Comparable & Display>` |

**Not in Canoa** (each is an error; where a Canoa form does the same work, the message names it): `class`, `interface`, `this`, `new` on a Canoa type, `var`, `function`, `===`, `undefined`, `any`, `unknown`, `number`, union types, `throw`, `catch`, `switch`, `case`, `typeof`, `keyof`, `x in xs`, `for (;;)`, `do ... while`, `loop`, `for await`, `Promise`, overloads, operator functions, named arguments, `map[k]`, `s.length`, `s[i]`, `export default`, a top-level statement, `x => e` without parentheses, `fn f(): T => e`.

## 19. Three complete programs

### 19.1 A todo list with a filter (portable)

This program uses no target form, so it runs the same on TypeScript, Rust, Swift and Kotlin (G1).

```canoa
// todos/src/main.cn
enum Filter { All, Open, Done }

type Todo = { id: int, title: string, done: bool = false }

type Store = { todos: Todo[], nextId: int = 1 }

impl Store {
  fn add(&self, title: string): Result<int, string> {
    const text = title.trim()
    if (text.isEmpty) {
      return .Err("a title is required")
    }
    if (self.todos.some((t) => t.title == text)) {
      return .Err(`"${text}" is already in the list`)
    }
    const id = self.nextId
    self.todos.push({ id, title: text })
    self.nextId += 1
    return .Ok(id)
  }

  fn toggle(&self, id: int): bool {
    const i = self.todos.findIndex((t) => t.id == id) ?? return false
    self.todos[i].done = !self.todos[i].done
    return true
  }

  fn visible(self, filter: Filter): Todo[] {
    return self.todos.filter((t) => shows(filter, t))
  }
}

fn shows(filter: Filter, todo: Todo): bool {
  return match (filter) {
    .All => true,
    .Open => !todo.done,
    .Done => todo.done,
  }
}

fn line(todo: Todo): string {
  const mark = todo.done ? "[x]" : "[ ]"
  return `  ${mark} ${todo.id}. ${todo.title}`
}

export fn main() {
  let store: Store = { todos: [] }
  const titles = ["write the spec", "build the lab", "  ", "write the spec", "ship 0.1"]
  for (const title of titles) {
    match (store.add(title)) {
      .Ok(id) => print(`added ${id}`),
      .Err(message) => print(`skipped: ${message}`),
    }
  }
  if (!store.toggle(1)) {
    print("no todo 1")
  }
  if (!store.toggle(9)) {
    print("no todo 9")
  }
  const filters: Filter[] = [.All, .Open, .Done]
  for (const filter of filters) {
    print(`${filter}:`)
    const shown = store.visible(filter)
    if (shown.length == 0) {
      print("  (none)")
    }
    for (const todo of shown) {
      print(line(todo))
    }
  }
}

test "a blank title is refused" {
  let store: Store = { todos: [] }
  assert(store.add("   ") is .Err, "a blank title must fail")
  assertEqual(store.todos.length, 0)
}

test "toggle marks a todo done" {
  let store: Store = { todos: [] }
  _ = store.add("a")
  assert(store.toggle(1))
  assertEqual(store.visible(.Done).length, 1)
}
```

`canoa run` prints:

```text
added 1
added 2
skipped: a title is required
skipped: "write the spec" is already in the list
added 3
no todo 9
All:
  [x] 1. write the spec
  [ ] 2. build the lab
  [ ] 3. ship 0.1
Open:
  [ ] 2. build the lab
  [ ] 3. ship 0.1
Done:
  [x] 1. write the spec
```

Both tests pass on every target, so `canoa test` writes `ok a blank title is refused` and `ok toggle marks a todo done`, one line for each test, and ends with exit code 0 (`execution.md`, section 8.6).

What the program shows:

- `Store` is a value. `add` and `toggle` change it through `&self`, so `store` is a `let`.
- `add` returns a `Result`, and `main` handles it with a `match` statement. `_ = store.add("a")` in the test drops the `Result` on purpose.
- `?? return false` leaves `toggle` when no todo has the id.
- `self.todos[i].done = ...` changes the element in place. A copy (`let todo = self.todos[i]`) would be the error `dead-change`.

### 19.2 Fetch JSON and render a list in a web page

This program has the one target `ts` with the platform `browser`. It uses `std:http` for the request and foreign TypeScript values for the DOM.

```html
<!-- index.html -->
<input id="search" placeholder="Search">
<p id="status">Loading...</p>
<ul id="users"></ul>
<script type="module" src="/src/entry.ts"></script>
```

```canoa
// web/src/main.cn
import * as http from "std:http"
import * as html from "std:html"
import { document, HTMLInputElement } from "ts:global"

type User = { id: int, name: string, email?: string }

let users: User[] = []

async fn loadUsers(): Result<User[], Error> {
  const response = try await http.fetch({ url: "/users.json", timeoutMs: 5000 })
  if (response.status != 200) {
    return .Err(Error(`The server answered ${response.status}.`))
  }
  return .Ok(try response.json<User[]>())
}

fn row(user: User): string {
  const email = user.email ?? "no email"
  return `<li>${html.escape(user.name)} <small>${html.escape(email)}</small></li>`
}

fn matches(user: User, text: string): bool {
  return user.name.toLowerCase().includes(text.trim().toLowerCase())
}

fn render(text: string) {
  const shown = users.filter((u) => matches(u, text))
  const list = document.getElementById("users")!
  list.innerHTML = shown.length > 0 ? shown.map(row).join("") : "<li>No user matches.</li>"
}

export async fn main() {
  const search = document.querySelector("#search") as HTMLInputElement
  search.addEventListener("input", () => {
    const text: string = search.value
    render(text)
  })
  const status = document.getElementById("status")!
  match (await loadUsers()) {
    .Ok(loaded) => {
      users = loaded
      status.textContent = `${users.length} users`
      render("")
    }
    .Err(error) => {
      status.textContent = `Cannot load the users: ${error.message}`
    }
  }
}
```

With `public/users.json` as `[{"id": 1, "name": "Ana", "email": "ana@example.com"}, {"id": 2, "name": "Bob"}]`, the page shows "2 users" and two items. Typing `an` leaves the item of Ana.

What the program shows:

- `try await http.fetch(...)` gives a `Response` or returns the `http.HttpError` as an `Error`. `try response.json<User[]>()` checks the shape of the JSON and returns a `json.JsonError` as an `Error` (ERR1, STD3).
- A missing `email` in the JSON is `null` in the record, because the field is optional (STD3).
- `html.escape` makes the names safe in `innerHTML`.
- `search` and `status` are foreign values. `search.value` gets the Canoa type `string` at the typed `const`, where `tsc` checks it (FFI5).
- `list.innerHTML = ...` assigns a Canoa string to a foreign member.
- `shown.map(row)` passes a named function as a value.
- `users` is a top-level `let`: module state that the callback reads (VAL8).
- The callback is registered before the `await`, so the page answers input while the request runs (ASY2).

### 19.3 An HTTP handler with validation (`std:http` on Rust)

This program has the one target `rust`. `http.serve` runs a server on one thread; each request runs the handler in its own task (STD4, ASY3).

```canoa
// api/src/main.cn
import * as http from "std:http"
import * as env from "std:env"

type NewTodo = { title: string, day?: int }

type Todo = { id: int, title: string, day?: int, done: bool = false }

type Problem = { error: string }

let todos: Todo[] = []
let nextId = 1

fn validate(input: NewTodo): Result<NewTodo, string> {
  const title = input.title.trim()
  if (title.isEmpty) {
    return .Err("title: must not be empty")
  }
  if (title.count() > 80) {
    return .Err("title: at most 80 characters")
  }
  const day = input.day
  if (day != null && (day < 1 || day > 31)) {
    return .Err("day: must be from 1 to 31")
  }
  return .Ok({ title, day })
}

fn badRequest(message: string): http.Response {
  const problem: Problem = { error: message }
  return http.Response.json(400, problem)
}

fn create(request: http.Request): http.Response {
  const input = match (request.json<NewTodo>()) {
    .Ok(value) => value,
    .Err(error) => {
      return badRequest(`${error.path}: ${error.message}`)
    }
  }
  const valid = match (validate(input)) {
    .Ok(value) => value,
    .Err(message) => {
      return badRequest(message)
    }
  }
  const todo: Todo = { id: nextId, title: valid.title, day: valid.day }
  nextId += 1
  todos.push(todo)
  return http.Response.json(201, todo)
}

async fn handle(request: http.Request): http.Response {
  if (request.path != "/todos") {
    return http.Response.text(404, "not found")
  }
  return match (request.method) {
    "GET" => http.Response.json(200, todos),
    "POST" => create(request),
    _ => http.Response.text(405, "method not allowed"),
  }
}

export async fn main(): int {
  const port = int.parse(env.get("PORT") ?? "8080") ?? 8080
  print(`listening on port ${port}`)
  match (await http.serve({ port }, handle)) {
    .Ok(_) => {
      return 0
    }
    .Err(error) => {
      print(`cannot listen: ${error.message}`)
      return 1
    }
  }
}

test "a blank title gives 400" {
  const body = `{"title": "  "}`
  const request: http.Request = {
    method: "POST",
    path: "/todos",
    query: "",
    headers: http.Headers(),
    body: body.bytes(),
  }
  const response = await handle(request)
  assertEqual(response.status, 400)
  assertEqual(response.text() ?? "", `{"error":"title: must not be empty"}`)
}
```

A session with `curl` (`canoa run`, then a second shell):

```sh
curl -s localhost:8080/todos
# []
curl -s -X POST localhost:8080/todos -d '{"title": "ship 0.1", "day": 12}'
# {"id":1,"title":"ship 0.1","day":12,"done":false}   (status 201)
curl -s -X POST localhost:8080/todos -d '{"title": "plan", "day": 40}'
# {"error":"day: must be from 1 to 31"}                (status 400)
curl -s -X DELETE localhost:8080/todos
# method not allowed                                   (status 405)
```

What the program shows:

- Validation is two steps that return a `Result`: the JSON shape (`request.json<NewTodo>()`) and the rules (`validate`). Each step answers 400 with a JSON body.
- A `match` used as a value leaves the function from a block arm: the block of the arm `.Err(message)` holds `return badRequest(message)` (SYN6).
- `match (request.method)` matches string literals. The arm `_` makes it exhaustive.
- `todos` and `nextId` are module state. Two handlers never run at the same time, so the program needs no lock (ASY2).
- A trap in a handler writes the trap line to standard error and answers 500 with the body `internal error`; the server goes on, and the exit status does not change (ERR3, point 3; `prelude-and-std.md`, section 19.5). On Swift every trap stops the process (ERR3, point 5), but this program has only the target `rust`.
- The test builds a `Request` as a record literal and awaits the handler.

## 20. What comes after 0.1

This chapter describes [0.1]. These forms come later; each is named in its decision:

| Stage | Form | Decision |
| --- | --- | --- |
| [next] | `defer { ... }` | SYN18 |
| [next] | a `fn` inside a function | SYN19 |
| [next] | `interface` and `impl Interface for Type` | TYP7 |
| [next] | a record, a tuple or an enum with payload as a `Map` key or a `Set` element | TYP5 |
| [next] | `Task.race`, cancellation, timeouts, channels, workers | ASY4 |
| [next] | `http.fetch` on Rust, Swift and Kotlin; a server that runs on several threads (isolates, ASY3) | STD4, ASY4 |
| [next] | immutable record types; the word `readonly` is reserved for them now | VAL11, SYN4, O6 |
| [next] | foreign TypeScript types in signatures without `extern type` | FFI5 |
| [next] | a `class` that implements a foreign interface or extends a foreign class; `is` on a foreign value; `match` on a foreign enum | FFI7 |
| [next] | legal forms of `U?` on a type parameter that may be optional | TYP4 |
| [next] | a Node loader for `.cn` files; a SwiftPM build tool plugin; a Gradle plugin; the crate `canoa-build` | PRJ2 |
| [later] | raw expressions and raw statements | FFI3 |
| [later] | typed imports of Rust, Swift and Kotlin libraries | FFI6 |
| [later] | a package registry | PRJ4 |

A form of a later stage is an error in 0.1. A lambda in a `const` replaces a local `fn`, and an `extern async fn` replaces `http.fetch` on a native target.

### 20.1 Costs of 0.1

Some costs stay in 0.1. O13 lists twelve, and asks the documentation to name each one with its way out:

1. A copy of a record or a collection is a deep copy. The compiler removes the copies that no code observes, and `canoa check --copies` lists the rest (VAL9). Immutable record types that share their parts are [next] (VAL11, O6).
2. The range checks of `int` make arithmetic kernels 1.3 to 2 times slower. The fixed-width types `i8` to `u64` wrap and have no check (NUM3).
3. A value that native code passes to a `public` function is checked at every depth: a read-only `int[]` parameter checks every element at each native call (FFI9). A `float[]` parameter is never checked, and a fixed-width array such as `i32[]` is not checked on Rust, Swift and Kotlin.
4. A `public` function that stores an argument copies it.
5. A function that returns a part of module state copies that part (a cached page of 52.8 kB: 99 times slower in Rust).
6. A call of a function value costs 3.2 times a direct call in Rust.
7. `Map` keeps insertion order, which costs 1.25 times in Rust.
8. `==` on two short equal strings costs 7 to 8 ns more on Swift.
9. `i64` and `u64` are `bigint` in TypeScript, 2.8 to 65 times slower than `number`. Use `int` unless the value needs 64 bits.
10. A loop over a string by index is quadratic, because no target has a constant-time scalar index. Use `for (const c of s)` (STR2).
11. `let user = users[0]; user.active = true; save(user)` changes a copy, and `users[0]` keeps its value. The hint W3 says so; the way out is `users[0].active = true` or `for (&u of users)` (VAL9).
12. A reference cycle through native objects (`extern type` values) is never freed on Rust and Swift. Host code breaks the cycle (TYP12).

## 21. Chapter decisions

### 21.1 Decisions of this chapter

This chapter is informative. Its decisions fix how the chapter presents samples (CD-tour-1 to CD-tour-3). CD-tour-4 is withdrawn.

| ID | Rule | Section |
| --- | --- | --- |
| CD-tour-1 | A comment after a `print` call shows the line that the call writes, by the text rules of STR7, and `// a, then b` stands for several lines in that order. A comment after any other statement is a remark, not output. When the output comes from several statements, a `text` block after the sample shows all of it. | How to read the samples |
| CD-tour-2 | A comment `// error: ...` gives the diagnostic code or a short form of the message, not the full message. The normative chapter holds the message and the fix. | How to read the samples |
| CD-tour-3 | A sample is a complete module unless its first line is `// fragment`; a fragment uses the names of the samples around it. A first comment line that names a file is a caption, not a line of the file; text after a `:` says what the file needs. A caption that ends in `(continued)` appends the sample to the file of the earlier sample with that name, after one empty line, and line numbers count from the first line of that file. A complete sample with no caption is `src/main.cn` of a package whose source folder is `src`. `...` stands for code that is left out, except in a spread and a rest parameter. | How to read the samples |
| CD-tour-4 | Withdrawn: TGT3 and PRJ2 put the include in `src/lib.rs`, and a program adds `src/main.rs` (`execution.md`, section 3.5; `../toolchain/cli-and-projects.md`, section 10.3). | 17 |

### 21.2 How the samples were checked

There is no Canoa compiler, so no Canoa sample was compiled or run. Each sample was checked by hand against `grammar.md` (the forms, the end of a statement, the comma rules of `match`) and against `prelude-and-std.md` (every prelude and `std` name and its signature).

The printed outputs were checked with TypeScript programs that do the same work, run with Bun 1.4.5 and checked with `tsc` 7.0.2 in strict mode:

- the program of section 19.1, translated by hand: the output and both tests match;
- the handler logic of section 19.3, translated by hand without a server: the five answers of the `curl` session and the test match;
- the values behind the outputs of sections 1 to 13 (number division and rounding, `toFixed`, string and array functions, JSON text);
- the order of the output of section 13, with `spawn` modelled as a start in a microtask (ASY5), and the counts and loop lines of sections 7 and 8.

A script checked the form of this chapter: balanced fences with a language tag, the number of cells in each table row, the anchors of the contents, the width of each Canoa line (at most 100 columns, the width of `canoa fmt`), that the `canoa.json` sample parses as JSON, that the output block of section 19.1 equals the output of its translation, and that line 19 of `todo.cn` (CD-tour-3) holds the failed `assertEqual` of section 15.

The behaviour on Rust, Swift and Kotlin, the program of section 19.2 in a browser, and the server of section 19.3 were not verified here.
