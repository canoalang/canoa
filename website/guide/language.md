# The Canoa language

This guide shows the language of Canoa 0.1 through small programs. Every program on
this page is checked by the compiler, and each program with an output was run on the
TypeScript target to give that output. The other targets give the same output.

The rules are in the specification: [`spec/language/`](../../spec/language/). The
[tour](../../spec/language/tour.md) has more samples. For the TypeScript habits that
Canoa reads in another way, see [TypeScript differences](typescript-differences.md).

## Contents

- [A program](#a-program)
- [Values and variables](#values-and-variables)
- [Numbers](#numbers)
- [Strings](#strings)
- [Records](#records)
- [Enums and match](#enums-and-match)
- [Optionals](#optionals)
- [Arrays, maps and sets](#arrays-maps-and-sets)
- [Functions and lambdas](#functions-and-lambdas)
- [Methods](#methods)
- [Generics](#generics)
- [Loops](#loops)
- [Errors](#errors)
- [Async](#async)
- [Modules and visibility](#modules-and-visibility)
- [Tests](#tests)
- [Not in 0.1](#not-in-01)

## A program

A source file ends in `.cn` or `.canoa`. Each file is a module. A program has an
`export fn main()`, and `print` writes one value and a line end.

<!-- test: run -->
```canoa
export fn main() {
  const name = "Canoa"
  print(`Hello, ${name}!`)
}
```

```text
Hello, Canoa!
```

`main` may also take the arguments, `main(args: string[])`, return the exit status
as an `int`, and be `async`. A module holds declarations only: a statement at the
top level is an error.

## Values and variables

`const` names a value that never changes. `let` names a value that can change. Each
binding holds its own value: assignment copies, also for a record or an array.

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

export fn main() {
  const a: Point = { x: 1, y: 2 }
  let b = a
  b.x = 10
  print(a)
  print(b)
}
```

```text
{ x: 1, y: 2 }
{ x: 10, y: 2 }
```

`const` is deep. A `const` array cannot `push`, and a `const` record cannot change a
field:

<!-- test: error CN3006 -->
```canoa
export fn main() {
  const xs = [1, 2, 3]
  xs.push(4)
}
```

A parameter is read-only. A parameter marked `&` changes the caller's variable, and
the call writes `&` too. `for (&x of xs)` changes each element in place.

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

fn shift(&p: Point, dx: int) {
  p.x += dx
}

export fn main() {
  let p: Point = { x: 0, y: 0 }
  shift(&p, 5)
  print(p.x)
  let scores = [1, 2, 3]
  for (&s of scores) {
    s = s * 2
  }
  print(scores)
}
```

```text
5
[2, 4, 6]
```

A change to a copy that no code reads again is the error `dead-change`. It is almost
always a mistake: write `users[0].active = true` to change the element.

<!-- test: error CN3007 -->
```canoa
type User = { name: string, active: bool = false }

export fn main() {
  const users: User[] = [{ name: "Ana" }]
  let first = users[0]
  first.active = true
  print(users)
}
```

The compiler removes the copies that no code can observe. `canoa check --copies` lists
the copies that stay. [Performance costs](performance.md) says what a copy costs.

## Numbers

`int` is a whole number from `int.MIN` to `int.MAX`, that is ±(2^53 - 1). `float` is a
64-bit floating-point number. `/` always gives a `float`; `a.div(b)` divides whole
numbers.

<!-- test: run -->
```canoa
export fn main() {
  const total = 7
  print(total / 2)
  print(total.div(2))
  print(total % 2)
  print(2 ** 10)
  print(Math.floor(2.7))
  const ratio: float = total
  print(ratio * 1.5)
  print(int.parse("42") ?? 0)
  print(int.parse("4x2") ?? 0)
  print(string(total).count())
}
```

```text
3.5
3
1
1024
2
10.5
42
0
1
```

- An `int` becomes a `float` where a `float` is expected. No other number and no
  text converts by itself: write `float(n)`, `string(n)`, `i32(n)`, or round with `Math.floor`,
  `Math.ceil`, `Math.round` or `Math.trunc`, which return an `int`.
- `+`, `-`, `*` and `**` on `int` trap with `integer overflow` when the result leaves
  the range. `a.div(b)` and `%` trap with `division by zero`.
- The fixed-width types `i8` to `u64` and `f32` exist for native code and bit work.
  Their whole-number arithmetic wraps, and the bit operators work only on them.

An `int` result from `/` is an error, and the message names the two ways out:

<!-- test: error CN2122 -->
```canoa
export fn main() {
  const total = 7
  const half: int = total / 2
  print(half)
}
```

## Strings

A `string` is an immutable sequence of Unicode scalars. A `char` is one scalar,
written `'c'`. A template hole takes any value that can be shown.

<!-- test: run -->
```canoa
export fn main() {
  const name = "Canoa"
  print(`Hello, ${name}!`)
  print(name.count())
  print(name.toUpperCase())
  print(name.slice(0, 3))
  print(name.at(0) ?? '?')
  print(name.indexOf("noa") ?? -1)
  print("a,b,,c".split(","))
  print("  trim me  ".trim())
  print("a-b-c".replaceAll("-", "+"))
  const [key, value] = "title=Ship it".splitOnce("=") ?? return
  print(key)
  print(value)
  for (const c of "ab") {
    print(c.code)
  }
}
```

```text
Hello, Canoa!
5
CANOA
Can
C
2
["a", "b", "", "c"]
trim me
a+b+c
title
Ship it
97
98
```

- `s.count()` counts scalars, so `"é".count()` is 1 on every target. There is no
  `s.length` and no `s[i]`: write `s.count()`, `s.isEmpty` or `s.at(i)`.
- A function that may find nothing returns an optional: `indexOf`, `at`, `before`,
  `after`, `stripPrefix`, `splitOnce`.
- `+` never turns a number into text. Write `` `n = ${n}` `` or `"n = " + string(n)`.
- Inside an array or a record, `print` writes a string in double quotes.

Text that grows in a loop uses a `TextWriter`:

<!-- test: run -->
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

```text
a,b
c,d

```

## Records

A record type has named fields. A field may have a default, and a field `name?: T`
is optional with the default `null`. A named record type is nominal: two types with
the same fields are different types.

<!-- test: run -->
```canoa
type User = { id: int, name: string, email?: string, admin: bool = false }

export fn main() {
  const ana: User = { id: 1, name: "Ana" }
  print(ana)
  const bob = { ...ana, id: 2, name: "Bob" }
  print(bob.name)
  const { name, admin } = bob
  print(`${name} ${admin}`)
  print(ana == bob)
  const ana2: User = { name: "Ana", id: 1 }
  print(ana == ana2)
}
```

```text
{ id: 1, name: "Ana", email: null, admin: false }
Bob
Bob false
false
true
```

- A record literal takes its type from the expected type, here `User`.
- `==` compares field by field.
- Fields are separated by `,`. A missing required field and an unknown field are
  errors.

## Enums and match

An enum lists its variants, and a variant may carry payload fields. `match` must
cover every variant. `.Circle(1)` is a variant of the expected type.

<!-- test: run -->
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
    print(area(shape))
  }
  print(shapes[1])
  print(describe(shapes[0]))
}
```

```text
3.141592653589793
6
0
Rect(2, 3)
a circle of radius 1
```

- A pattern in a variant is positional: `.Rect(w, h)` binds `width` to `w`.
- After `shape is .Circle`, `shape.radius` reads the payload by name.
- `match` also takes literals, tuples, records, `null`, `_`, alternatives `p | q` and
  guards `p if (c)`. An arm with a guard does not count for exhaustiveness.

A missing variant is the error `non-exhaustive`, which names it:

<!-- test: error CN2407 -->
```canoa
export enum Filter { All, Open, Done }

export fn count(filter: Filter): int {
  return match (filter) {
    .All => 3,
    .Open => 2,
  }
}
```

An enum with raw values maps to strings or numbers:

<!-- test: run -->
```canoa
enum Align: string { Left = "left", Center = "center", Right = "right" }

export fn main() {
  const align: Align = Align.from("right") ?? .Left
  print(align.raw)
  print(Align.all.length)
}
```

```text
right
3
```

## Optionals

`T?` holds a `T` or `null`. There is no `undefined`.

<!-- test: run -->
```canoa
type User = { name: string, email?: string }

fn domain(user: User): string? {
  const email = user.email ?? return null
  return email.after("@")
}

export fn main() {
  const ana: User = { name: "Ana", email: "ana@example.com" }
  const bob: User = { name: "Bob" }
  print(domain(ana) ?? "none")
  print(domain(bob) ?? "none")
  if (ana.email != null) {
    print(ana.email.count())
  }
  print(bob.email?.count())
  let note: string? = null
  note ??= "first"
  print(note)
}
```

```text
example.com
none
15
null
first
```

- `a ?? b` gives `b` when `a` is `null`. The right side may leave: `?? return`,
  `?? break`, `?? continue`, `?? trap("...")`.
- `x != null`, `x ?? return`, `is` and `match` narrow `x` to its type without `?`.
- `x!` gives the value, and traps with `null value` when it is `null`.

A condition is a `bool`. An optional is not:

<!-- test: error CN2325 -->
```canoa
export fn greet(name: string?) {
  if (name) {
    print(name)
  }
}
```

## Arrays, maps and sets

<!-- test: run -->
```canoa
export fn main() {
  let xs = [3, 1, 2]
  xs.push(4)
  xs.sort()
  print(xs)
  print(xs.map((x) => x * 10))
  print(xs.filter((x) => x % 2 == 0))
  print(xs.reduce((sum, x) => sum + x, 0))
  print(xs.indexOf(3) ?? -1)
  print(xs.at(9))
  print(xs.count((x) => x > 1))
  print(xs.includes(2))
  print(xs.join("-"))
  for (const [i, x] of xs.entries()) {
    print(`${i}: ${x}`)
  }
}
```

```text
[1, 2, 3, 4]
[10, 20, 30, 40]
[2, 4]
10
2
null
3
true
1-2-3-4
0: 1
1: 2
2: 3
3: 4
```

- `xs[i]` traps with `index out of range` when `i` is not a valid index. `xs.at(i)`
  returns an optional.
- `xs.sort()` sorts by value, ascending and stable. `xs.sortBy((u) => u.name)` takes a
  key.
- `[]` needs an expected type: `let names: string[] = []`.
- A tuple has 2 to 6 elements: `const pair: [string, int] = ["Ana", 31]`. Read it with
  `const [name, age] = pair` or with `pair[0]`.

`Map` and `Set` keep insertion order:

<!-- test: run -->
```canoa
export fn main() {
  let ages = Map<string, int>()
  ages.set("Ana", 31)
  ages.set("Bob", 27)
  print(ages.get("Ana") ?? 0)
  print(ages.has("Eve"))
  for (const [name, age] of ages) {
    print(`${name} is ${age}`)
  }
  print(ages)

  let byDay = Map<int, string[]>()
  byDay.set(1, [])
  byDay.get(1)!.push("write")
  print(byDay.get(1))

  let tags = Set<string>()
  tags.add("web")
  tags.add("web")
  print(tags.size)
}
```

```text
31
false
Ana is 31
Bob is 27
Map { "Ana": 31, "Bob": 27 }
["write"]
1
```

- `map[k]` is an error: use `get` and `set`. On a `let` map, `m.get(k)!` is a place
  that can change.
- A key is a `bool`, an `int`, a fixed-width whole number, a `char`, a `string` or an
  enum without payload. A `float` key is an error.

## Functions and lambdas

A `fn` writes the type of each parameter and its result type. A lambda is written
with parentheses, and takes its types from the expected function type.

<!-- test: run -->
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
  print(greet("Ana"))
  print(greet("Bob", "Hi"))
  print(sum(1, 2, 3))
  print(take(["a", "b", "c"], { limit: 2 }))
  print(twice((x) => x * 3, 2))
  const isEven = (n: int) => n % 2 == 0
  print([1, 2, 3, 4].filter(isEven))
}
```

```text
Hello, Ana!
Hi, Bob!
6
["a", "b"]
18
[2, 4]
```

- There are no named arguments and no overloads. An options record with defaults does
  that work, and `= {}` makes it optional.
- A lambda that returns a record literal puts it in parentheses:
  `(t) => ({ ...t, done: true })`.
- A `fn` inside a function is not in 0.1. Use a lambda in a `const`.

A lambda captures variables. A captured `let` that the lambda changes is shared:

<!-- test: run -->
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
  print(next())
}
```

```text
2
```

## Methods

An `impl` block adds functions to a record or an enum of the same module. There are
no classes. The receiver is `self`, and `&self` changes it. A function without `self`
is static.

<!-- test: run -->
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
  print(c.count)
  print(c.next())
}
```

```text
10
15
```

## Generics

Type parameters stand on `type`, `enum`, `fn` and `impl`. A constraint names
capabilities: `Equatable`, `Hashable`, `Comparable`, `Display` and `Json`. The compiler
derives them for each type; a program does not declare them.

<!-- test: run -->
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
  print(page(["a", "b", "c"], 2))
  print(largest([3, 9, 4]) ?? 0)
  print(describe([1, 2, 3]))
  print(largest<string>([]) ?? "none")
}
```

```text
{ items: ["a", "b"], total: 3 }
9
1; 2; 3
none
```

A call infers the type arguments; `largest<string>([])` writes them. A constraint is a
list of capabilities, not a shape.

## Loops

`for (const x of xs)` walks an array, a string, a map, a set or a range. `0..<n` stops
before `n`, and `1..=n` includes `n`. A label lets `break` and `continue` leave an outer
loop.

<!-- test: run -->
```canoa
export fn main() {
  for (const i of 0..<3) {
    print(i)
  }
  for (const i of (0..<10).step(4)) {
    print(i)
  }
  for (const i of (1..=2).reversed()) {
    print(i)
  }
  const grid = [[1, 2], [3, 4]]
  outer: for (const row of grid) {
    for (const x of row) {
      if (x == 3) {
        break outer
      }
      print(x)
    }
  }
  let n = 2
  while (n > 0) {
    print(n)
    n--
  }
}
```

```text
0
1
2
0
4
8
2
1
1
2
2
1
```

There is no `for (let i = 0; i < n; i++)`: loop over a range. `n++` and `n--` are
statements, not expressions.

## Errors

Canoa has two kinds of failure:

- An expected failure, such as bad input, is a value of type `Result<T, E>`, with the
  variants `.Ok(value)` and `.Err(error)`.
- A bug, such as an index out of range, is a trap. A trap ends the program with exit
  status 70. Canoa code cannot catch it.

`try e` gives the value of an `.Ok`, or returns the `.Err` from the function. A
function that returns `Result<T, Error>` converts any error that can be shown into an
`Error`.

<!-- test: run -->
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
    .Err(message) => print(message),
  }
  print(parsePort("8080").ok() ?? 0)
  print(parsePort("0").map((port) => port + 1))
  match (load(`{"port": 8080}`)) {
    .Ok(settings) => {
      print(`${settings.host}:${settings.port}`)
      return 0
    }
    .Err(error) => {
      print(error.message)
      return 1
    }
  }
}
```

```text
not a number: 80a
8080
Err("out of range: 0")
localhost:8080
```

- `r.map(f)`, `r.mapErr(f)`, `r.ok()` and `r.err()` work on any `Result`.
- `Error("text")` builds an `Error` with a `name` and a `message`.
- `try` on an optional is an error; write `?? return`.
- `main` and a `test` block do not return a `Result`, so `try` cannot stand in them.
  Use `match` there.
- There is no `throw` and no `catch`.

A `Result` that the program drops is an error. Handle it with `try` or `match`, or drop
it on purpose with `_ = f()`:

<!-- test: error CN2615 -->
```canoa
fn half(n: int): Result<int, string> {
  if (n % 2 != 0) {
    return .Err("odd")
  }
  return .Ok(n.div(2))
}

export fn main() {
  half(3)
}
```

A trap writes one line to standard error, here `canoa: trap: index out of range`, and
the program ends with status 70:

<!-- test: run 70 -->
```canoa
export fn main() {
  const xs = [1, 2, 3]
  print(xs[0])
  print(xs[5])
}
```

```text
1
```

`trap("message")` stops the program on purpose. Its type is `never`, so
`?? trap("no user")` is legal.

## Async

An `async fn` compiles to the native async form of each target. A call of an `async`
function needs `await` or `spawn`. `spawn f(x)` starts a task, which runs when the
current task reaches its next `await`. Two tasks never run at the same time.

<!-- test: run -->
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
  print(await load(1))
  const pages = await Task.all([2, 3].map((id) => spawn load(id)))
  print(pages)
}
```

```text
main
child
page 1
["page 2", "page 3"]
```

`Task.race`, cancellation, timeouts and workers are not in 0.1.

## Modules and visibility

A name is private to its file unless the file exports it. `export` makes a name visible
to the other modules of the project and to the packages that depend on it.

<!-- test: file todo.cn -->
```canoa
export type Todo = { id: int, title: string, done: bool = false }

export fn label(todo: Todo): string {
  return `${mark(todo)} ${todo.title}`
}

fn mark(todo: Todo): string {
  return todo.done ? "[x]" : "[ ]"
}
```

<!-- test: run -->
```canoa
import * as json from "std:json"
import { Todo, label } from "./todo"

export fn main() {
  const todo: Todo = { id: 1, title: "write the guide" }
  print(label(todo))
  print(json.encode(todo))
}
```

```text
[ ] write the guide
{"id":1,"title":"write the guide","done":false}
```

- A path starts with `./` or `../` and has no extension.
- A `std` module is imported as a name space: `import * as json from "std:json"`. The
  `std` modules are `std:json`, `std:time`, `std:env`, `std:process`, `std:html` and
  `std:http`. `print`, `assert`, `Map` and the other prelude names need no import.
- A package that `canoa.json` lists as a dependency is imported by its name:
  `import { Todo } from "shared/todo"`.
- `export { Todo } from "./todo"` exports a name again. There is no `export default`.
- A top-level `const` or `let` gets its value at its first use, not when a module
  imports the file.
- `public` adds a name to the native API that TypeScript, Rust, Swift and Kotlin code
  calls. `public` implies `export`. [The native boundary](native-boundary.md) lists
  what a `public` signature can hold.

## Tests

A `test` block stands in any module, next to the code that it tests. It sees the
private names of its module. Normal builds leave tests out. `canoa test` runs the tests
on each configured target and compares the results; `--target ts` runs one target.

<!-- test: test 1 -->
```canoa
import { Todo, label } from "./todo"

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

The second test expects the wrong text on purpose. `canoa test` writes one line for
each test, and the exit status is 1:

```text
ok a new todo is open
FAILED a done todo shows a mark: expected "[ ] b", got "[x] b" at main.cn:11
```

- `assertEqual(actual, expected)` fails with `expected <E>, got <A>`.
- A failed `assert` or `assertEqual` written in the test fails the test, and the run
  goes on with the next test.
- A test may `await`. It cannot use `try`; use `match` or `assert(r is .Ok)`.
- The name of a test is a plain string, unique in the package.

## Not in 0.1

These forms come in a later release, and each one is an error in 0.1. The
[tour](../../spec/language/tour.md#20-what-comes-after-01) names the decision of each.

- a `fn` inside a function: write a lambda in a `const`;
- `defer { ... }`;
- `interface` and `impl Interface for Type`;
- a record, a tuple or an enum with payload as a `Map` key or a `Set` element;
- `Task.race`, cancellation, timeouts, channels and workers;
- `http.fetch` on Rust, Swift and Kotlin: an `extern async fn` does that work;
- immutable record types (the word `readonly` is reserved for them);
- typed imports of Rust, Swift and Kotlin libraries: use `extern fn` and `extern type`;
- a package registry: a dependency is a folder named in `canoa.json`.

Regular expressions and random numbers are not in 0.1 either. Use `split`, `before`,
`after` and `replaceAll` for text.
