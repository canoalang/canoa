# 33. Cheat sheet

The language on one page, for a reader who knows it a little and forgot one form. Each block is a
complete program that the tests run on the four targets. The links go to the chapter that explains.

## Contents

- [A program](#a-program)
- [Variables and types](#variables-and-types)
- [Numbers](#numbers)
- [Text](#text)
- [Control flow](#control-flow)
- [Functions](#functions)
- [Records and tuples](#records-and-tuples)
- [Enums and match](#enums-and-match)
- [Optionals](#optionals)
- [Arrays](#arrays)
- [Maps and sets](#maps-and-sets)
- [Methods and generics](#methods-and-generics)
- [Errors](#errors)
- [Async](#async)
- [Modules](#modules)
- [Tests](#tests)
- [The standard library](#the-standard-library)
- [Platform and native code](#platform-and-native-code)
- [From TypeScript](#from-typescript)
- [Commands](#commands)
- [Exercises](#exercises)

## A program

<!-- test: run -->
```canoa
// A comment to the end of the line.
/* A comment
   of several lines. */
export fn main(args: string[]) {
  print("one value and a line end")
  print(args.length)
}
```

```text
one value and a line end
0
```

`main` can also be `export async fn main()`, and it can give an `int`, the exit status of the
program. [Chapter 1](01-getting-started.md)

## Variables and types

<!-- test: run -->
```canoa
export fn main() {
  const fixed = 1
  let count = 0
  count += 1
  let names: string[] = []
  const copy = names
  names.push("Ann")
  print(fixed + count)
  print(copy)
  print(names)
}
```

```text
2
[]
["Ann"]
```

| Type | Values |
| --- | --- |
| `bool` | `true`, `false` |
| `int` | whole numbers to 2^53 - 1, and a trap beyond |
| `float` | 64-bit numbers with a fraction |
| `i8` `i16` `i32` `i64` `u8` `u16` `u32` `u64` `f32` | numbers of a fixed width |
| `string`, `char` | text, one character: `"a"`, `'a'` |
| `T[]`, `Map<K, V>`, `Set<T>` | collections |
| `T?` | a `T` or `null` |
| `[A, B]` | a tuple |
| `{ x: int }` | a record |
| `(a: A) => R`, `async (a: A) => R` | a function |
| `Result<T, E>`, `Task<T>` | a value or an error, a running call |
| `Bytes`, `TextWriter`, `Range`, `Error` | a block of bytes, a text that grows, `0..<n`, a general error |
| `void`, `never` | no value, no return |

An assignment, an argument that is stored and a `return` copy the value, unless the compiler can
move it. [Chapter 2](02-values-and-variables.md), [chapter 20](20-ownership-and-performance.md)

## Numbers

<!-- test: run -->
```canoa
export fn main() {
  print(7 + 2 * 3)
  print(7.div(2))
  print(7 % 2)
  print(7 / 2)
  print(2 ** 10)
  print(Math.round(2.5))
  print(Math.max(3, 9, 4))
  print(float(3) + 0.5)
  print((10.0 / 3).toFixed(2))
  print(int.parse("42") ?? 0)
  print(int.parse("4x") == null)
  const low: u8 = u8.wrap(300)
  print(low)
  const bits: u8 = 0b1010
  print(bits & 0b0110)
}
```

```text
13
3
1
3.5
1024
3
9
3.5
3.33
42
true
44
2
```

`int` and `float` do not mix by themselves: write `float(n)`, or `Math.round(x)` and its family.
[Chapter 3](03-numbers.md), [chapter 22](22-bits-and-bytes.md)

## Text

<!-- test: run -->
```canoa
export fn main() {
  const s = "  Olá, mundo  ".trim()
  print(`${s} has ${s.count()} characters`)
  print(s.toUpperCase())
  print(s.split(", "))
  print(s.slice(0, 3))
  print(s.indexOf("m") ?? -1)
  print(s.startsWith("Olá") && s.includes("mun"))
  print(s.replaceAll("o", "0"))
  print(s.after(", ") ?? "")
  print("7".padStart(3, "0"))
  for (const c of "né") {
    print(`${c} ${c.code}`)
  }
  let out = ""
  for (const word of ["a", "b", "c"]) {
    out += `${word};`
  }
  print(out)
}
```

```text
Olá, mundo has 10 characters
OLÁ, MUNDO
["Olá", "mundo"]
Olá
5
true
Olá, mund0
mundo
007
n 110
é 233
a;b;c;
```

[Chapter 4](04-text.md) has the table of every method.

## Control flow

<!-- test: run -->
```canoa
export fn main() {
  const n = 7
  if (n > 5 && n != 6) {
    print("large")
  } else if (n == 0) {
    print("zero")
  } else {
    print("small")
  }
  const size = n % 2 == 0 ? "even" : "odd"
  print(size)
  for (const i of 0..<3) {
    print(i)
  }
  for (const i of (0..=10).step(5)) {
    print(i)
  }
  let left = 2
  while (left > 0) {
    left -= 1
  }
  outer: for (const a of 1..=3) {
    for (const b of 1..=3) {
      if (a * b == 4) {
        print(`${a} * ${b}`)
        break outer
      }
      if (b > a) {
        continue outer
      }
    }
  }
}
```

```text
large
odd
0
1
2
0
5
10
2 * 2
```

Conditions are `bool`: write `xs.length > 0`, not `xs.length`. Bodies have braces.
[Chapter 5](05-control-flow.md)

## Functions

<!-- test: run -->
```canoa
fn power(base: int, exponent: int = 2): int {
  return base ** exponent
}

fn total(...values: int[]): int {
  return values.reduce((sum, value) => sum + value, 0)
}

fn add(&list: string[], item: string) {
  list.push(item)
}

fn twice(f: (n: int) => int): (n: int) => int {
  return (n) => f(f(n))
}

export fn main() {
  print(power(3))
  print(power(2, 5))
  print(total(1, 2, 3))
  let list: string[] = []
  add(&list, "a")
  print(list)
  const plusTen = twice((n) => n + 5)
  print(plusTen(1))
}
```

```text
9
32
6
["a"]
11
```

A parameter is read-only. `&name` in the declaration and `&` at the call let the function change the
variable of the caller. [Chapter 6](06-functions-and-lambdas.md)

## Records and tuples

<!-- test: run -->
```canoa
type Point = { x: int, y: int = 0, label: string? }

export fn main() {
  const a: Point = { x: 1, y: 2, label: "a" }
  const b = { ...a, x: 5 }
  const { x, y } = b
  print(x + y)
  print(b)
  print(a == b)
  let moved = a
  moved.x += 10
  print(`${a.x} ${moved.x}`)
  const pair: [string, int] = ["Ann", 3]
  const [name, age] = pair
  print(`${name} ${age}`)
}
```

```text
7
{ x: 5, y: 2, label: "a" }
false
1 11
Ann 3
```

[Chapter 7](07-records-and-tuples.md)

## Enums and match

<!-- test: run -->
```canoa
enum Level { Low, High }

enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }

fn area(shape: Shape): float {
  return match (shape) {
    .Circle(radius) => Math.PI * radius ** 2,
    .Rect(width, height) if (width < 0 || height < 0) => 0,
    .Rect(width, height) => width * height,
    .Empty => 0,
  }
}

export fn main() {
  const level: Level = .High
  print(level)
  print(area(.Rect(2, 3)))
  print(area(.Empty))
  const shape: Shape = .Circle(1.5)
  if (shape is .Circle) {
    print(shape.radius)
  }
  const grade = match (87) {
    100 => "best",
    points if (points >= 80) => "good",
    _ => "fine",
  }
  print(grade)
}
```

```text
High
6
0
1.5
good
```

A `match` over an enum handles every variant, or has `_`. [Chapter 8](08-enums-and-match.md)

## Optionals

<!-- test: run -->
```canoa
type User = { name: string, email: string? }

fn find(id: int): User? {
  return id == 1 ? { name: "Ann", email: null } : null
}

export fn main() {
  const user = find(1)
  print(user?.name ?? "nobody")
  print(find(2)?.name ?? "nobody")
  if (user != null) {
    print(user.name)
  }
  const sure = find(1)!
  print(sure.email == null)
  const guest: User = find(3) ?? { name: "guest", email: null }
  print(guest.name)
}
```

```text
Ann
nobody
Ann
true
guest
```

There is no `undefined`. `!` traps on `null`. [Chapter 9](09-optionals.md)

## Arrays

<!-- test: run -->
```canoa
export fn main() {
  let xs = [3, 1, 2]
  xs.push(5, 4)
  print(xs[0])
  print(xs.at(9) ?? -1)
  print(xs.length)
  xs.sort()
  print(xs)
  print(xs.map((x) => x * 2).filter((x) => x > 4))
  print(xs.reduce((sum, x) => sum + x, 0))
  print(xs.find((x) => x > 3) ?? 0)
  print(xs.count((x) => x % 2 == 1))
  print(xs.slice(1, 3))
  print([...xs, 9].toReversed())
  print(xs.max() ?? 0)
  print(xs.includes(3))
  print(["a", "b"].join("-"))
  for (const [i, x] of xs.entries().slice(0, 2)) {
    print(`${i}: ${x}`)
  }
  for (&x of xs) {
    x += 100
  }
  print(xs)
  const people = [{ name: "Zoe", age: 30 }, { name: "Ann", age: 41 }]
  print(people.toSorted((a, b) => compare(a.name, b.name)).map((p) => p.name))
  print(Array.filled(3, 0))
}
```

```text
3
-1
5
[1, 2, 3, 4, 5]
[6, 8, 10]
15
4
3
[2, 3]
[9, 5, 4, 3, 2, 1]
5
true
a-b
0: 1
1: 2
[101, 102, 103, 104, 105]
["Ann", "Zoe"]
[0, 0, 0]
```

`xs[i]` traps when `i` is out of range; `xs.at(i)` gives an optional. [Chapter 10](10-arrays.md)

## Maps and sets

<!-- test: run -->
```canoa
export fn main() {
  let ages: Map<string, int> = Map([["Ann", 41], ["Bo", 25]])
  ages.set("Cy", 7)
  print(ages.get("Ann") ?? 0)
  print(ages.has("Dee"))
  ages.delete("Bo")
  for (const [name, age] of ages) {
    print(`${name} ${age}`)
  }
  let counts: Map<char, int> = Map()
  for (const c of "banana") {
    counts.set(c, (counts.get(c) ?? 0) + 1)
  }
  print(counts)
  let seen: Set<int> = Set([1, 2, 2])
  seen.add(3)
  print(seen.size)
  print(seen.has(2))
}
```

```text
41
false
Ann 41
Cy 7
Map { "b": 1, "a": 3, "n": 2 }
3
true
```

A key is a `bool`, an `int`, a fixed-width whole number, a `char`, a `string` or an enum without
values. A map keeps the order of the insertions. [Chapter 11](11-maps-and-sets.md)

## Methods and generics

<!-- test: run -->
```canoa
type Stack<T> = { items: T[] }

impl Stack<T> {
  fn empty(): Stack<T> {
    return { items: [] }
  }

  fn push(&self, item: T) {
    self.items.push(item)
  }

  fn peek(self): T? {
    return self.items.last()
  }
}

fn largest<T extends Comparable>(xs: T[]): T? {
  let best = xs.first() ?? return null
  for (const x of xs) {
    if (compare(x, best) > 0) {
      best = x
    }
  }
  return best
}

export fn main() {
  let stack: Stack<string> = Stack.empty()
  stack.push("a")
  stack.push("b")
  print(stack.peek() ?? "-")
  print(largest([4, 9, 2]) ?? 0)
}
```

```text
b
9
```

`self` reads, `&self` changes, no `self` is a function of the type. The capabilities are
`Equatable`, `Hashable`, `Comparable`, `Display`, `Joinable` and `Json`.
[Chapter 12](12-methods.md), [chapter 19](19-generics.md)

## Errors

<!-- test: run -->
```canoa
enum OrderError { NoAmount, BadNumber(text: string) }

fn amount(text: string): Result<int, OrderError> {
  if (text.isEmpty) {
    return .Err(.NoAmount)
  }
  const n = int.parse(text) ?? return .Err(.BadNumber(text))
  return .Ok(n)
}

fn price(text: string): Result<int, OrderError> {
  const n = try amount(text)
  return .Ok(n * 12)
}

export fn main() {
  for (const text of ["3", "", "x"]) {
    match (price(text)) {
      .Ok(value) => print(value),
      .Err(error) => print(error),
    }
  }
  assert(1 + 1 == 2, "numbers work")
}
```

```text
36
NoAmount
BadNumber("x")
```

There is no `throw` and no `catch`. `trap("text")`, a failed `assert`, a wrong index and an `int`
that is too large stop the program with the status 70. [Chapter 13](13-errors.md)

## Async

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn slow(n: int): int {
  await time.sleep(n)
  return n * 2
}

export async fn main() {
  print(await slow(1))
  const a = spawn slow(3)
  const b = spawn slow(2)
  print((await a) + (await b))
  const tasks = [5, 1, 3].map((n) => spawn slow(n))
  print(await Task.all(tasks))
}
```

```text
2
10
[10, 2, 6]
```

The return type is `int` and not a promise. `spawn` starts a call; without it, calls run one after
the other. [Chapter 18](18-async.md)

## Modules

```txt
import { Item, total } from "./shop"              names of a module of the package
import { total as sum } from "./shop"             with another name
import * as shop from "../lib/shop"               all of them: shop.total(...)
import { greet } from "shared/greet"              a module of a package in "dependencies"
import * as json from "std:json"                  the standard library
import { marked } from "ts:marked"                an npm package, on the target ts
```

`export` makes a name visible to other modules, `public` also to native code. A name without either
belongs to its module. [Chapter 14](14-modules.md)

## Tests

<!-- test: test -->
```canoa
fn slug(title: string): string {
  return title.trim().toLowerCase().split(" ").join("-")
}

test "a slug has no spaces" {
  assertEqual(slug(" Hello World "), "hello-world")
  assert(!slug("a b").includes(" "))
}
```

```text
ok a slug has no spaces
```

[Chapter 15](15-testing.md)

## The standard library

<!-- test: run -->
```canoa
import * as html from "std:html"
import * as json from "std:json"

type Item = { name: string, price: float, tags: string[] }

export fn main() {
  const item: Item = { name: "tea", price: 9.5, tags: ["hot"] }
  const text = json.encode(item)
  print(text)
  match (json.decode<Item>(text)) {
    .Ok(value) => print(value == item),
    .Err(error) => print(`${error.path}: ${error.message}`),
  }
  print(html.escape("<b>"))
}
```

```text
{"name":"tea","price":9.5,"tags":["hot"]}
true
&lt;b&gt;
```

| Module | Names |
| --- | --- |
| `std:json` | `encode(value)`, `decode<T>(text)`, `Value`, `JsonError` ([chapter 16](16-json.md)) |
| `std:time` | `now()`, `monotonic()`, `await sleep(ms)` |
| `std:env` | `get(name)` |
| `std:process` | `args()`, `exit(code)` |
| `std:html` | `escape(text)` ([chapter 17](17-standard-library.md)) |
| `std:http` | `fetch` on `ts`, `serve` on `rust`, `Request`, `Response`, `Headers` ([chapter 27](27-http.md)) |

## Platform and native code

<!-- test: run -->
```canoa
#if (ts) {
  fn home(): string {
    return "JavaScript"
  }
} #else {
  fn home(): string {
    return "a native program"
  }
}

extern fn half(x: float): float { ts`x / 2` rust`x / 2.0` swift`x / 2` kotlin`x / 2` }

export fn main() {
  print(home().isEmpty)
  print(half(5))
}
```

```text
false
2.5
```

The names in a condition are the targets, the platforms (`browser`, `node`, `bun`, `deno`,
`android`, `jvm`), the systems (`ios`, `macos`, `linux`, `windows`) and `debug`.
[Chapter 23](23-platform-code.md), [chapter 24](24-calling-native-code.md)

## From TypeScript

| TypeScript | Canoa |
| --- | --- |
| `function f(a: number): number` | `fn f(a: int): int` |
| `console.log(a, b)` | ``print(`${a} ${b}`)`` |
| `===`, `!==` | `==`, `!=`, which compare the content |
| `'text'` | `"text"`; `'a'` is one `char` |
| `s.length` | `s.count()`, `s.isEmpty` |
| `undefined`, `x?: T` | `null`, `x: T?` |
| `"a" \| "b"`, a union of objects | an `enum` |
| `class` with methods | a `type` and an `impl` |
| `interface` for a shape | a `type` |
| `switch` | `match` |
| `throw`, `try { } catch` | `Result`, `.Err(...)`, `try f()` |
| `Promise<T>`, `Promise.all` | `async fn f(): T`, `Task.all` |
| `for (let i = 0; i < n; i++)` | `for (const i of 0..<n)` |
| `arr.sort((a, b) => a - b)` | `arr.sort()` |
| `a = b` shares an object | `a = b` copies the value |
| `Math.random()`, `RegExp`, `Date` | not in 0.1 |

The full list is in [TypeScript differences](../guide/typescript-differences.md), and
[chapter 34](34-common-errors.md) shows the message for each frequent one.

## Commands

| Command | What it does |
| --- | --- |
| `canoa run [--target t] [-- args]` | builds and runs the program |
| `canoa test [--target t] [file[:line]]` | runs all tests, or those of a file or a line |
| `canoa check`, `canoa check --copies` | finds errors; lists the copies |
| `canoa fmt`, `canoa fix` | formats; applies the safe corrections |
| `canoa build [--target t [--out-dir d]] [--release]` | writes the code of the targets |
| `canoa watch`, `canoa sync` | builds at each change; records the native API |
| `canoa new <dir> --template <name>`, `canoa init` | a new project; Canoa in this project |
| `canoa install`, `canoa add <package>`, `canoa remove <package>` | the packages of npm, with the lockfile of npm, bun or pnpm |

[Chapter 28](28-toolchain.md)

## Exercises

1. Without looking up, write a program that counts the words of a text and prints the three most
   frequent ones. Then compare.

<details>
<summary>Answer</summary>

<!-- test: run -->
```canoa
export fn main() {
  const text = "the cat and the dog and the bird"
  let counts: Map<string, int> = Map()
  for (const word of text.split(" ")) {
    counts.set(word, (counts.get(word) ?? 0) + 1)
  }
  const ranked = counts.entries().toSorted((a, b) => compare(b[1], a[1]))
  for (const [word, count] of ranked.slice(0, 3)) {
    print(`${word}: ${count}`)
  }
}
```

```text
the: 3
and: 2
cat: 1
```

The sort is stable, so words with the same count keep the order in which they came.

</details>

---

[Previous: Project: a web page and its service](32-project-web.md) · [Contents](README.md) · [Next: Common errors](34-common-errors.md)
