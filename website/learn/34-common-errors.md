# 34. Common errors

These are the errors that a TypeScript developer meets first. Each one has a small program that
gives it, the message of the compiler, the reason, and the corrected program. Search this page for
the code that you see, such as `CN2121`. Every code also has a page of its own in
[`website/errors/`](../errors/CN2121.md).

The second part is about programs that compile and stop at run time with a *trap*, and about the
few mistakes that nothing reports.

## Contents

- [TypeScript forms](#typescript-forms)
- [Names and types](#names-and-types)
- [Values that may be null](#values-that-may-be-null)
- [Enums and match](#enums-and-match)
- [Changes and copies](#changes-and-copies)
- [Results and async](#results-and-async)
- [Modules](#modules)
- [Other TypeScript forms](#other-typescript-forms)
- [Warnings](#warnings)
- [Errors of the project](#errors-of-the-project)
- [Traps](#traps)
- [No message, and still wrong](#no-message-and-still-wrong)
- [Reference](#reference)
- [Exercises](#exercises)

## TypeScript forms

These errors come in the first hour. The code is TypeScript, and Canoa has another form or none.
Most of them have a safe fix: run `canoa fix` one time after you paste TypeScript, and look at
what is left.

### CN1501: text in single quotes

<!-- test: error CN1501 -->
```canoa
export fn greet(name: string): string {
  return 'Hello, ' + name
}
```

> [CN1501](../errors/CN1501.md): A string takes double quotes. `'c'` is one `char`.

Text has double quotes. Single quotes hold one character, a `char`, such as `'a'`
([chapter 4](04-text.md)).

`canoa fix` corrects this one.

```canoa
export fn greet(name: string): string {
  return "Hello, " + name
}
```

### CN1502: the word function

<!-- test: error CN1502 -->
```canoa
export function double(n: int): int {
  return n * 2
}
```

> [CN1502](../errors/CN1502.md): Canoa declares a function with `fn`: `fn double(...) { ... }`.

The keyword is `fn`. The types stay where they are.

`canoa fix` corrects this one.

```canoa
export fn double(n: int): int {
  return n * 2
}
```

### CN1531: three equals signs

<!-- test: error CN1531 -->
```canoa
export fn isAdmin(role: string): bool {
  return role === "admin"
}
```

> [CN1531](../errors/CN1531.md): Canoa has one equality, and it compares by content: write `==`.

There is one equality, `==`, and it is strict: both sides must have the same type. On records and
arrays it compares the content, where TypeScript compares the object.

`canoa fix` corrects this one.

```canoa
export fn isAdmin(role: string): bool {
  return role == "admin"
}
```

### CN1539: a lambda without parentheses

<!-- test: error CN1539 -->
```canoa
export fn doubled(xs: int[]): int[] {
  return xs.map(x => x * 2)
}
```

> [CN1539](../errors/CN1539.md): The parameters of a lambda take parentheses: `(x) => ...`.

The parameters of a lambda always stand in parentheses, also a single one.

`canoa fix` corrects this one.

```canoa
export fn doubled(xs: int[]): int[] {
  return xs.map((x) => x * 2)
}
```

### CN1518: a body without braces

<!-- test: error CN1518 -->
```canoa
export fn sign(n: int): int {
  if (n < 0) return -1
  return 1
}
```

> [CN1518](../errors/CN1518.md): The body of `if` is a block: `{ ... }`.

The body of `if`, `else`, `for` and `while` is always a block. For a short choice between two
values there is `n < 0 ? -1 : 1`.

`canoa fix` corrects this one.

```canoa
export fn sign(n: int): int {
  if (n < 0) {
    return -1
  }
  return 1
}
```

### CN1519: the loop with three parts

<!-- test: error CN1519 -->
```canoa
export fn sum(xs: int[]): int {
  let total = 0
  for (let i = 0; i < xs.length; i++) {
    total += xs[i]
  }
  return total
}
```

> [CN1519](../errors/CN1519.md): Canoa has no `for` with three parts. Loop over a range: `for (const i of 0..<n) { ... }`, or write a `while`.

Loop over the values. When you need the position, use a range, `for (const i of 0..<xs.length)`,
or `for (const [i, x] of xs.entries())`. A range also counts in steps and backwards
([chapter 5](05-control-flow.md)).

```canoa
export fn sum(xs: int[]): int {
  let total = 0
  for (const x of xs) {
    total += x
  }
  return total
}
```

### CN1540: a lambda that returns a record

<!-- test: error CN1540 -->
```canoa
export type User = { name: string, active: bool }

export fn activate(users: User[]): User[] {
  return users.map((user) => { ...user, active: true })
}
```

> [CN1540](../errors/CN1540.md): `{` after `=>` starts a block. A record result takes parentheses: `=> ({ ... })`.

The trap of TypeScript, now with a message: `{` after `=>` starts a block. Put the record in
parentheses.

`canoa fix` corrects this one.

```canoa
export type User = { name: string, active: bool }

export fn activate(users: User[]): User[] {
  return users.map((user) => ({ ...user, active: true }))
}
```

### CN1506: a class

<!-- test: error CN1506 -->
```canoa
export class Counter {
  count = 0
  increment() {
    this.count += 1
  }
}
```

> [CN1506](../errors/CN1506.md): Canoa has no classes. Data is a record type, `type Counter = { ... }`, and its functions go in `impl Counter { fn m(self) { ... } }`.

Data and functions are two declarations: a `type` for the fields and an `impl` for the methods.
There is no inheritance and no `new`; a record literal makes a value
([chapter 12](12-methods.md)).

```canoa
export type Counter = { count: int = 0 }

impl Counter {
  fn increment(&self) {
    self.count += 1
  }
}
```

### CN1523: switch

<!-- test: error CN1523 -->
```canoa
export fn price(size: string): int {
  switch (size) {
    case "S": return 5
    default: return 8
  }
}
```

> [CN1523](../errors/CN1523.md): Canoa has no `switch`. Write `match (size) { pattern => { ... } }`; an arm never falls through to the next.

`match` takes its place. It is an expression, an arm never falls into the next one, and the
compiler checks that no case is missing.

```canoa
export fn price(size: string): int {
  return match (size) {
    "S" => 5,
    _ => 8,
  }
}
```

### CN1524: throw

<!-- test: error CN1524 -->
```canoa
export fn firstWord(text: string): string {
  if (text.isEmpty) {
    throw Error("no text")
  }
  return text.split(" ")[0]
}
```

> [CN1524](../errors/CN1524.md): Canoa has no exceptions. A failure is a value: `return .Err(Error("no text"))`. For a bug that must stop the program: `trap("no text")`.

A failure that the caller should expect is a value: the function returns a `Result`. For a
mistake in the program itself there is `trap("text")`, which nobody can catch
([chapter 13](13-errors.md)). In the same way, `try { } catch { }` is the error
[CN1525](../errors/CN1525.md), and `match` replaces it.

```canoa
export fn firstWord(text: string): Result<string, Error> {
  if (text.isEmpty) {
    return .Err(Error("no text"))
  }
  return .Ok(text.split(" ")[0])
}
```

## Names and types

The next group is about types. `Expected ... found ...` always means: the place wants the first
type, and your value has the second.

### CN2121: the wrong type

<!-- test: error CN2121 -->
```canoa
fn double(n: int): int {
  return n * 2
}

export fn main() {
  print(double("21"))
}
```

> [CN2121](../errors/CN2121.md): Expected `int`, found `string`.

An `int` is accepted where a `float` is expected. No other number and no text converts by itself.
Text becomes a number with `int.parse`, which gives `null` for bad text. A number becomes text with a
template or `string(n)`, and a `float` becomes an `int` with `Math.round`, `Math.floor` or
`Math.trunc`.

<!-- test: run -->
```canoa
fn double(n: int): int {
  return n * 2
}

export fn main() {
  print(double(int.parse("21") ?? 0))
}
```

```text
42
```

### CN2122: a division that should be whole

<!-- test: error CN2122 -->
```canoa
export fn middle(xs: int[]): int {
  return xs.length / 2
}
```

> [CN2122](../errors/CN2122.md): `/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down).

`/` always gives a `float`, as in TypeScript, and here the types show it. `a.div(b)` divides
whole numbers and drops the rest. `Math.round(a / b)` rounds ([chapter 3](03-numbers.md)).

```canoa
export fn middle(xs: int[]): int {
  return xs.length.div(2)
}
```

### CN2315: text plus a number

<!-- test: error CN2315 -->
```canoa
export fn label(count: int): string {
  return "items: " + count
}
```

> [CN2315](../errors/CN2315.md): `+` never converts a number to text. Write a template `` `${n}` `` or `string(n)`.

`+` joins two texts or adds two numbers. A template takes any value that can be printed.

`canoa fix` corrects this one.

```canoa
export fn label(count: int): string {
  return `items: ${count}`
}
```

### CN2325: a condition that is not a bool

<!-- test: error CN2325 -->
```canoa
export fn describe(names: string[]): string {
  if (names.length) {
    return names.join(", ")
  }
  return "nobody"
}
```

> [CN2325](../errors/CN2325.md): `names.length` is an `int`, not a `bool`. Write `names.length != 0`.

There is no "truthy". Say what you mean: `!= 0`, `!text.isEmpty`, `!= null`. It is longer, and the
bug with a `0` that counts as "not there" cannot happen.

`canoa fix` corrects this one.

```canoa
export fn describe(names: string[]): string {
  if (names.length != 0) {
    return names.join(", ")
  }
  return "nobody"
}
```

### CN2007: a member that does not exist

<!-- test: error CN2007 -->
```canoa
export fn isShort(name: string): bool {
  return name.length < 5
}
```

> [CN2007](../errors/CN2007.md): A `string` has no `length`, because a count reads the whole text: test with `name.isEmpty`, or count with `name.count()`.

The most frequent case is `length` of a text. Counting characters means reading the whole text, so
it is a function call, `count()`. An array has `length`. For other names look into the tables of
[chapter 17](17-standard-library.md#the-prelude-on-one-page).

```canoa
export fn isShort(name: string): bool {
  return name.count() < 5
}
```

### CN2003: a name that nobody declared

<!-- test: error CN2003 -->
```canoa
export fn main() {
  console.log("hello")
}
```

> [CN2003](../errors/CN2003.md): `print(x)` prints one line of text.

A spelling mistake, a missing `import`, or a global object of JavaScript. `console`, `document` and
`fetch` belong to one target, so they are not there by themselves. `print` works everywhere. For
the globals of a browser see [chapter 25](25-typescript-libraries.md).

`canoa fix` corrects this one.

```canoa
export fn main() {
  print("hello")
}
```

### CN2607: a function without a result type

<!-- test: error CN2607 -->
```canoa
export fn area(width: int, height: int) {
  return width * height
}
```

> [CN2607](../errors/CN2607.md): `area` returns a value. Write its result type: `fn area(...): int`.

A function that returns a value says its type. No type means "returns nothing". Parameters need
their types too ([CN2601](../errors/CN2601.md)). Lambdas do not: they take the types from the
place where they stand.

```canoa
export fn area(width: int, height: int): int {
  return width * height
}
```

### CN2611: a path without return

<!-- test: error CN2611 -->
```canoa
export fn grade(points: int): string {
  if (points >= 90) {
    return "A"
  }
  if (points < 90) {
    return "B"
  }
}
```

> [CN2611](../errors/CN2611.md): `grade` must return a `string` on every path, and the end of the body is reached.

The compiler does not calculate whether your conditions cover everything. End with a plain
`return` or an `else`.

```canoa
export fn grade(points: int): string {
  if (points >= 90) {
    return "A"
  }
  return "B"
}
```

### CN2334: a missing field

<!-- test: error CN2334 -->
```canoa
export type User = { name: string, email: string, admin: bool }

export fn guest(): User {
  return { name: "guest", email: "" }
}
```

> [CN2334](../errors/CN2334.md): Field `admin` is missing.

Give the field a value here, or a default in the type. An optional field is `email?: string`; it is
`null` when nobody sets it. The opposite, a field that the type does not have, is
[CN2330](../errors/CN2330.md), and most often a spelling mistake.

```canoa
export type User = { name: string, email: string, admin: bool = false }

export fn guest(): User {
  return { name: "guest", email: "" }
}
```

### CN2115: an empty array without a type

<!-- test: error CN2115 -->
```canoa
export fn squares(n: int): int[] {
  let result = []
  for (const i of 0..<n) {
    result.push(i * i)
  }
  return result
}
```

> [CN2115](../errors/CN2115.md): Cannot tell the type of `[]`. Write the type: `const xs: int[] = []`.

The compiler does not look at later lines to find the type of an element. Write it at the name.
The same holds for `Map()`, `Set()` and `null`.

```canoa
export fn squares(n: int): int[] {
  let result: int[] = []
  for (const i of 0..<n) {
    result.push(i * i)
  }
  return result
}
```

### CN2119: a union type

<!-- test: error CN2119 -->
```canoa
export type Status = "open" | "closed"
```

> [CN2119](../errors/CN2119.md): A set of strings is an enum with raw values: `enum Status: string { ... }`.

A choice is an `enum`. With `: string`, each variant has a text, which JSON uses
([chapter 8](08-enums-and-match.md)). The one union that you write every day, `T | null`, is `T?`.

```canoa
export enum Status: string { Open = "open", Closed = "closed" }
```

### CN2318: bit operators on an int

<!-- test: error CN2318 -->
```canoa
export fn isOdd(n: int): bool {
  return (n & 1) == 1
}
```

> [CN2318](../errors/CN2318.md): Bit operators take a whole-number type of fixed width, `i8` to `u64`, and `int` is not one: `i32(n) & 1`.

Bits need a width. In TypeScript, `&` cuts the number to 32 bits without a word; in Canoa you
choose a type such as `u32` ([chapter 22](22-bits-and-bytes.md)). For odd and even, `%` is enough.

```canoa
export fn isOdd(n: int): bool {
  return n % 2 != 0
}
```

### CN2124: two kinds of whole numbers

<!-- test: error CN2124 -->
```canoa
export fn checksum(bytes: u8[]): int {
  return bytes.reduce((sum, byte) => sum + byte, 0)
}
```

> [CN2124](../errors/CN2124.md): `int` and `u8` are different number types. Convert one: `int(x)`.

`u8` and `int` are different types, and the difference matters: `u8` wraps at 256, and `int` does
not. `int(byte)` converts and always fits. In the other direction, `u8(n)` traps when `n` does not
fit, and `u8.wrap(n)` cuts it.

```canoa
export fn checksum(bytes: u8[]): int {
  return bytes.reduce((sum, byte) => sum + int(byte), 0)
}
```

### CN2113: brackets on a Map

<!-- test: error CN2113 -->
```canoa
export fn stock(items: Map<string, int>, name: string): int {
  return items[name]
}
```

> [CN2113](../errors/CN2113.md): A `Map` has no `[]`. Write `m.get(k)` or `m.set(k, v)`.

The key may be absent, and `get` says so in its type: it gives `int?`. Write with `set`.

```canoa
export fn stock(items: Map<string, int>, name: string): int {
  return items.get(name) ?? 0
}
```

### CN2501: a type that cannot do this

<!-- test: error CN2501 -->
```canoa
export type Point = { x: int, y: int }

export fn visited(): Set<Point> {
  return Set()
}
```

> [CN2501](../errors/CN2501.md): `Set` needs a `Hashable` key type argument.

The message names the missing ability. The usual case is this one: keys of a `Map` and values of a
`Set` are `bool`, whole numbers, `char`, `string` or enums without payload. Make a key from the
record ([chapter 11](11-maps-and-sets.md)).

```canoa
export type Point = { x: int, y: int }

export fn key(point: Point): string {
  return `${point.x},${point.y}`
}

export fn visited(): Set<string> {
  return Set([key({ x: 0, y: 0 })])
}
```

## Values that may be null

`T?` is a value or `null`. Every use must say what happens with `null`
([chapter 9](09-optionals.md)).

### CN2401: a member of an optional

<!-- test: error CN2401 -->
```canoa
export type User = { name: string, email?: string }

export fn domain(user: User): string {
  return user.email.after("@") ?? ""
}
```

> [CN2401](../errors/CN2401.md): `user.email` can be `null`. Test for `null` before reading `after`.

As in strict TypeScript. `?.` stops at `null`, `??` gives a value in its place, and inside
`if (x != null)` the compiler knows that the value is there.

```canoa
export type User = { name: string, email?: string }

export fn domain(user: User): string {
  return user.email?.after("@") ?? ""
}
```

### CN2316: calculating with an optional

<!-- test: error CN2316 -->
```canoa
export fn next(text: string): int {
  return int.parse(text) + 1
}
```

> [CN2316](../errors/CN2316.md): This expression can be `null`. Test for `null` first.

Decide what `null` means here. `?? 0` takes another value, and `?? return null` leaves the
function. `!` says "I know that it is there", and traps when you are wrong.

```canoa
export fn next(text: string): int? {
  const n = int.parse(text) ?? return null
  return n + 1
}
```

### CN2704: indexOf and -1

<!-- test: error CN2704 -->
```canoa
export fn isKnown(names: string[], name: string): bool {
  return names.indexOf(name) != -1
}
```

> [CN2704](../errors/CN2704.md): `indexOf` gives `null` when nothing is found: write `names.indexOf(name) == null`, or `names.includes(name)`.

"Not found" is `null`, not a number that looks like a position. When you do not need the position,
use `includes`.

`canoa fix` corrects this one.

```canoa
export fn isKnown(names: string[], name: string): bool {
  return names.includes(name)
}
```

## Enums and match

### CN2407: a case that is missing

<!-- test: error CN2407 -->
```canoa
export enum Light { Red, Yellow, Green }

export fn canGo(light: Light): bool {
  return match (light) {
    .Red => false,
    .Green => true,
  }
}
```

> [CN2407](../errors/CN2407.md): This match does not handle .Yellow.

The error that you want to see: after you add a variant, it lists every place that must know it.
Use `_ => ...` only when all other cases, also the future ones, really mean the same.

```canoa
export enum Light { Red, Yellow, Green }

export fn canGo(light: Light): bool {
  return match (light) {
    .Red | .Yellow => false,
    .Green => true,
  }
}
```

### CN2013: a text in place of a variant

<!-- test: error CN2013 -->
```canoa
export enum Mode: string { Light = "light", Dark = "dark" }

export fn isDark(mode: Mode): bool {
  return mode == "dark"
}
```

> [CN2013](../errors/CN2013.md): `Mode` is an enum: write `.Dark`. For text from outside: `Mode.from(text)`.

The text is only the form in JSON. In the program you use the name, with a dot in front where the
type is known.

`canoa fix` corrects this one.

```canoa
export enum Mode: string { Light = "light", Dark = "dark" }

export fn isDark(mode: Mode): bool {
  return mode == .Dark
}
```

### CN2402: a payload before the test

<!-- test: error CN2402 -->
```canoa
export enum Shape { Circle(radius: float), Square(side: float) }

export fn width(shape: Shape): float {
  return shape.radius * 2
}
```

> [CN2402](../errors/CN2402.md): `radius` is a field of `.Circle`, and `shape` can be another variant. Test it first: `if (shape is .Circle) { ... }`, or use `match`.

Only a circle has a radius. Test first, with `if (shape is .Circle)`, or take the value out in a
`match`.

```canoa
export enum Shape { Circle(radius: float), Square(side: float) }

export fn width(shape: Shape): float {
  return match (shape) {
    .Circle(radius) => radius * 2,
    .Square(side) => side,
  }
}
```

## Changes and copies

Records, arrays and maps are values, as numbers are. This is the largest difference from
TypeScript, and these errors stop the old habits ([chapter 2](02-values-and-variables.md)).

### CN3006: changing a const or a parameter

<!-- test: error CN3006 -->
```canoa
export fn withTotal(prices: int[]): int[] {
  prices.push(prices.reduce((sum, price) => sum + price, 0))
  return prices
}
```

> [CN3006](../errors/CN3006.md): `prices` is a parameter, and parameters are read-only. Write `&prices` to change the caller's value, or copy it: `let t = prices`.

A `const` is constant with everything in it, and so is a parameter. Return a new value, copy into a
`let`, or ask the caller for its variable with `&prices: int[]`.

```canoa
export fn withTotal(prices: int[]): int[] {
  return [...prices, prices.reduce((sum, price) => sum + price, 0)]
}
```

### CN3009: changing the variable of a loop

<!-- test: error CN3009 -->
```canoa
export type Todo = { title: string, done: bool }

export fn finish(&todos: Todo[]) {
  for (const todo of todos) {
    todo.done = true
  }
}
```

> [CN3009](../errors/CN3009.md): `todo` is a copy of the element. Write `for (&todo of todos)` to change the elements.

The name of a loop stands for a copy of the element, and it is read-only. `&todo` is the element
itself.
An assignment to a `const`, such as `n = 5`, has the same code.

`canoa fix` corrects this one.

```canoa
export type Todo = { title: string, done: bool }

export fn finish(&todos: Todo[]) {
  for (&todo of todos) {
    todo.done = true
  }
}
```

### CN2304: a missing &

<!-- test: error CN2304 -->
```canoa
fn addTax(&prices: int[]) {
  for (&price of prices) {
    price += price.div(10)
  }
}

export fn main() {
  let prices = [100, 250]
  addTax(prices)
  print(prices)
}
```

> [CN2304](../errors/CN2304.md): `prices` is an `&` parameter. Write `&prices`.

The function changes a variable of the caller. The `&` at the call shows this to everybody who
reads the line.

`canoa fix` corrects this one.

<!-- test: run -->
```canoa
fn addTax(&prices: int[]) {
  for (&price of prices) {
    price += price.div(10)
  }
}

export fn main() {
  let prices = [100, 250]
  addTax(&prices)
  print(prices)
}
```

```text
[110, 275]
```

### CN3007: a change that is lost

<!-- test: error CN3007 -->
```canoa
type Todo = { title: string, done: bool }

export fn main() {
  const todos: Todo[] = [{ title: "row", done: false }]
  let first = todos[0]
  first.done = true
  print(todos)
}
```

> [CN3007](../errors/CN3007.md): This changes a copy of `todos[0]`, and the copy is not used afterwards.

In TypeScript, `first` is the object in the list. Here it is a copy, and the change of a copy that
nobody reads is a mistake. Change the place itself, or loop with `for (&todo of todos)`.

<!-- test: run -->
```canoa
type Todo = { title: string, done: bool }

export fn main() {
  let todos: Todo[] = [{ title: "row", done: false }]
  todos[0].done = true
  print(todos)
}
```

```text
[{ title: "row", done: true }]
```

## Results and async

### CN2615: a Result that nobody looks at

<!-- test: error CN2615 -->
```canoa
fn save(name: string): Result<int, string> {
  return name.isEmpty ? .Err("no name") : .Ok(1)
}

export fn main() {
  save("")
  print("saved")
}
```

> [CN2615](../errors/CN2615.md): `save("")` can fail and its result is dropped. Write `try save("")`, handle it with `match`, or drop it on purpose: `_ = save("")`.

Without this error, the program would say "saved". Use `match`, pass the error on with `try`, or
write `_ = save("")` when it truly does not matter.

<!-- test: run -->
```canoa
fn save(name: string): Result<int, string> {
  return name.isEmpty ? .Err("no name") : .Ok(1)
}

export fn main() {
  match (save("")) {
    .Ok(_) => print("saved"),
    .Err(reason) => print(reason),
  }
}
```

```text
no name
```

### CN2614: a value that nobody uses

<!-- test: error CN2614 -->
```canoa
export fn withTax(price: int, tax: int): int {
  const sum = price
    + tax
  return sum
}
```

> [CN2614](../errors/CN2614.md): This line computes a value and drops it. To continue the line above, end that line with the operator.

A statement ends at the end of its line, when it is complete there. So the second line stands alone:
it computes `+ tax` and throws it away. End a line with the operator when the expression goes on.
The formatter does it in this way too.

```canoa
export fn withTax(price: int, tax: int): int {
  const sum = price + tax
  return sum
}
```

### CN2619: try in a function without Result

<!-- test: error CN2619 -->
```canoa
fn parse(text: string): Result<int, string> {
  return .Ok(int.parse(text) ?? return .Err(`"${text}" is not a number`))
}

export fn sum(a: string, b: string): int {
  return try parse(a) + try parse(b)
}
```

> [CN2619](../errors/CN2619.md): `try` returns the error from this function, so the function must return `Result`. Or handle the failure here with `match`.

`try` returns the error to the caller, so the function must have a `Result` as its type. If it
should not, handle the error here with `match`.

```canoa
fn parse(text: string): Result<int, string> {
  return .Ok(int.parse(text) ?? return .Err(`"${text}" is not a number`))
}

export fn sum(a: string, b: string): Result<int, string> {
  return .Ok(try parse(a) + try parse(b))
}
```

### CN2621: two error types

<!-- test: error CN2621 -->
```canoa
export enum LoadError { Missing, Invalid(text: string) }

fn parse(text: string): Result<int, string> {
  return .Ok(int.parse(text) ?? return .Err(text))
}

export fn load(text: string): Result<int, LoadError> {
  return .Ok(try parse(text))
}
```

> [CN2621](../errors/CN2621.md): `parse` fails with `string`, and this function fails with `LoadError`. Convert: `try parse(text).mapErr((e) => ...)`.

`try` passes the error on as it is. Convert it with `mapErr` first. Only the prelude type `Error`
takes other errors by itself ([chapter 13](13-errors.md#convert-between-error-types)).

```canoa
export enum LoadError { Missing, Invalid(text: string) }

fn parse(text: string): Result<int, string> {
  return .Ok(int.parse(text) ?? return .Err(text))
}

export fn load(text: string): Result<int, LoadError> {
  return .Ok(try parse(text).mapErr((text) => LoadError.Invalid(text)))
}
```

### CN2701: a missing await

<!-- test: error CN2701 -->
```canoa
async fn load(id: int): string {
  return `user ${id}`
}

export async fn main() {
  const name = load(7)
  print(name)
}
```

> [CN2701](../errors/CN2701.md): An async call needs `await`, or `spawn` to run it with no wait.

In TypeScript you would get a promise, often without noticing. Here a call of an `async` function
has either `await`, or `spawn` to run it next to the other work ([chapter 18](18-async.md)).

<!-- test: run -->
```canoa
async fn load(id: int): string {
  return `user ${id}`
}

export async fn main() {
  const name = await load(7)
  print(name)
}
```

```text
user 7
```

## Modules

The programs of this group import from this module:

<!-- test: file price.cn -->
```canoa
fn rounded(cents: int): int {
  return cents.div(5) * 5
}

export fn total(prices: int[]): int {
  return rounded(prices.reduce((sum, price) => sum + price, 0))
}
```

### CN2211: code outside a function

<!-- test: error CN2211 -->
```canoa
const name = "Canoa"
print(`Hello, ${name}`)
```

> [CN2211](../errors/CN2211.md): A module holds declarations. Put this code in `export fn main()`.

A module holds declarations only, so importing it never runs anything. The program starts in `main`
([chapter 14](14-modules.md)).

<!-- test: run -->
```canoa
const name = "Canoa"

export fn main() {
  print(`Hello, ${name}`)
}
```

```text
Hello, Canoa
```

### CN2201: a module that is not there

<!-- test: error CN2201 -->
```canoa
import { total } from "./price.js"

export fn main() {
  print(total([5]))
}
```

> [CN2201](../errors/CN2201.md): An import names the module by its path, without `.js`: `"./price"`.

The path is relative to the file, starts with `./` or `../`, and has no ending. A folder has no
`index` file: name the module in it. A package from npm has the prefix `ts:`
([chapter 25](25-typescript-libraries.md)).

`canoa fix` corrects this one.

<!-- test: run -->
```canoa
import { total } from "./price"

export fn main() {
  print(total([5]))
}
```

```text
5
```

### CN2203: a name that is not exported

<!-- test: error CN2203 -->
```canoa
import { rounded } from "./price"

export fn main() {
  print(rounded(5))
}
```

> [CN2203](../errors/CN2203.md): `./price` does not export `rounded`.

The module has the function, and it is private. Write `export` in front of it, if other files
should use it, or use what the module offers.

<!-- test: run -->
```canoa
import { total } from "./price"

export fn main() {
  print(total([2, 3]))
}
```

```text
5
```

### CN2207: a private type in an exported function

<!-- test: error CN2207 -->
```canoa
type User = { name: string }

export fn rename(user: User, name: string): User {
  return { ...user, name }
}
```

> [CN2207](../errors/CN2207.md): `User` is private and cannot stand in the signature of exported `rename`.

Another module could call the function, but it could not write the type of the parameter. Export
both. TypeScript allows this, and the reader of the other file pays for it.

```canoa
export type User = { name: string }

export fn rename(user: User, name: string): User {
  return { ...user, name }
}
```

### CN4705: the same exported name in two modules

<!-- test: error CN4705 -->
```canoa
export fn total(names: string[]): int {
  return names.length
}
```

> [CN4705](../errors/CN4705.md): `total` and `total` share the Swift name `total` in one build unit.

`price.cn` already exports a `total`. All modules of a package become one Swift module, and Swift
would see two functions with one name. The error comes only in a project with the target `swift`.
Rename one of them. Two names that are both private may be the same.

```canoa
export fn count(names: string[]): int {
  return names.length
}
```

## Other TypeScript forms

These need no program. The message always names the Canoa form, and `fix` means that `canoa fix`
writes it.

| You write | Code | Canoa |
| --- | --- | --- |
| `var x = 1` | [CN1504](../errors/CN1504.md), fix | `let x = 1` or `const x = 1` |
| `let a = 1, b = 2` | [CN1505](../errors/CN1505.md), fix | one line for each name |
| `interface User { ... }` | [CN1507](../errors/CN1507.md), fix | `type User = { ... }` |
| `number`, `any` | [CN2004](../errors/CN2004.md) | `int` or `float`; the type itself, or `json.Value` |
| `boolean` | [CN2004](../errors/CN2004.md), fix | `bool` |
| `undefined` | [CN2003](../errors/CN2003.md), fix | `null` |
| `A & B` between types | [CN1513](../errors/CN1513.md) | one type with the fields of both |
| `x as float` | [CN4303](../errors/CN4303.md) | `float(x)`, `int(x)`, `string(x)` |
| `x as const` | [CN1536](../errors/CN1536.md) | nothing: a `const` is constant as a whole |
| `new Map()` | [CN4304](../errors/CN4304.md), fix | `Map()` |
| `this.name` | [CN2015](../errors/CN2015.md), fix | `self.name` |
| `typeof x` | [CN1532](../errors/CN1532.md) | nothing: the type is known. For an enum, `match` |
| `for (const k in o)` | [CN1520](../errors/CN1520.md) | `for (const k of m.keys())` |
| `do { ... } while (c)` | [CN1522](../errors/CN1522.md), fix | `while (true) { ... if (!c) { break } }` |
| `try { ... } catch (e) { ... }` | [CN1525](../errors/CN1525.md) | `match (f()) { .Ok(x) => ..., .Err(e) => ... }` |
| `++x`, `y = x++` | [CN1528](../errors/CN1528.md) | `x++` on a line of its own |
| `a = b = 0` | [CN1529](../errors/CN1529.md), fix | two lines |
| `k in o` | [CN1534](../errors/CN1534.md) | `m.has(k)`, `xs.includes(x)` |
| `delete o.k` | [CN1535](../errors/CN1535.md) | `m.delete(k)` on a `Map` |
| `/a+/` | [CN1546](../errors/CN1546.md) | the methods of `string` |
| `const [a, ...rest] = xs` | [CN1516](../errors/CN1516.md) | `xs[0]` and `xs.slice(1)` |
| `const [a, b] = xs` on an array | [CN2403](../errors/CN2403.md) | `xs[0]` and `xs[1]`: only a tuple has a pattern |
| `fn` inside a function | [CN2341](../errors/CN2341.md) | a lambda in a `const`, or a private function |
| `name \|\| "x"` | [CN2325](../errors/CN2325.md) | `name ?? "x"` |
| `a ?? b \|\| c` | [CN1138](../errors/CN1138.md) | `(a ?? b) \|\| c` |
| `1 < x < 3` | [CN2322](../errors/CN2322.md) | `1 < x && x < 3` |
| `x >>> 1` | [CN2319](../errors/CN2319.md) | `x >> 1` on a `u32` |
| `text[0]` | [CN2327](../errors/CN2327.md) | `text.at(0)`, a `char?`, or `text.slice(0, 1)` |
| `text.split("")` | [CN2707](../errors/CN2707.md) | `text.chars()` |
| `xs.length()` | [CN2503](../errors/CN2503.md), fix | `xs.length` |
| `["rope", 12]` for a `string[]` | [CN2337](../errors/CN2337.md), [CN2121](../errors/CN2121.md) | `["rope", string(12)]`: different types make a tuple |
| `await` in a normal function | [CN2702](../errors/CN2702.md) | `async` in front of `fn` |
| `load().then(f)` | [CN2703](../errors/CN2703.md) | `const x = await load()` |
| `JSON.stringify(v)`, `setTimeout(f, 10)` | [CN2003](../errors/CN2003.md) | `json.encode(v)`; `await time.sleep(10)` |
| `Math.random()` | [CN2007](../errors/CN2007.md) | none in 0.1: [a generator](29-cookbook.md#a-repeatable-random-generator) |
| `export default` | [CN1509](../errors/CN1509.md), fix | `export` with a name |
| `import { now } from "std:time"` | [CN2204](../errors/CN2204.md) | `import * as time from "std:time"` |
| `import price from "./price"` | [CN2705](../errors/CN2705.md) | `import { price } from "./price"` |

[Coming from TypeScript](../coming-from-typescript.md) lists all 200 forms that the compiler
knows, with their fixes.

## Warnings

A warning does not stop the build. It marks what is probably left over:

<!-- test: warning CN9002 CN9003 CN9004 CN9005 CN9006 -->
```canoa
import * as time from "std:time"

fn helper(): int {
  return 1
}

export fn main() {
  const unused = 1
  let steady = 2
  print(steady!)
}
```

| Code | Meaning |
| --- | --- |
| [CN9002](../errors/CN9002.md) | a `let` that never changes: write `const` |
| [CN9003](../errors/CN9003.md) | a test for `null` on a value that is never `null` |
| [CN9004](../errors/CN9004.md) | a local name that nobody reads. To keep it on purpose, write `_` |
| [CN9005](../errors/CN9005.md) | an import that nobody uses |
| [CN9006](../errors/CN9006.md) | a private declaration that nobody uses |
| [CN2131](../errors/CN2131.md) | an operation that always traps, such as `1 % 0` |

An unused name next to an error is often its shadow. Correct the error first, and the warning goes
away.

## Errors of the project

These have a place in `canoa.json` or in no file at all ([chapter 28](28-toolchain.md)):

| Code | Meaning | Do this |
| --- | --- | --- |
| [CN5001](../errors/CN5001.md) | `canoa.json` is no valid JSON | look for a comma after the last entry |
| [CN5003](../errors/CN5003.md) | a key that does not exist | the message lists the keys |
| [CN5005](../errors/CN5005.md) | a required key is missing, such as `platform` | add it |
| [CN5102](../errors/CN5102.md) | the file of `main` is not there | the path is relative to `src` |
| [CN4402](../errors/CN4402.md) | a declaration is missing on one target | add a branch of `#if`, or a body to the `extern fn` |
| [CN4502](../errors/CN4502.md), warning | the native API was never recorded | `canoa sync`, and commit `.canoa/api` |
| [CN5202](../errors/CN5202.md), warning | no `typescript` package, so `tsc` did not look at the code | install it, if you use values of TypeScript |
| [CN4601](../errors/CN4601.md) | an error of `tsc`, `rustc`, `swiftc` or `kotlinc` | the note names the tool; correct the native text |

## Traps

A trap is a bug that shows itself at run time. The program writes one line to standard error and
ends with the status 70. The output that came before is complete. The texts are the same on all
targets, and nothing in the program can catch a trap ([chapter 13](13-errors.md#traps)).

The line names the kind and not the place. To find the place, write a small
[test](15-testing.md) around the suspect, or print a line before and after it.

### An index out of range

<!-- test: run 70 -->
```canoa
export fn main() {
  const args = ["build"]
  print(args[0])
  print(args[1])
}
```

```text
build
```

```txt
canoa: trap: index out of range
```

TypeScript gives `undefined` and goes on with it. `xs.at(i)` gives `null` in place of the trap, so
use it when the position may be wrong, and `xs[i]` when a wrong position is a bug. `at(-1)` is the
last element; `xs[-1]` always traps.

<!-- test: run -->
```canoa
export fn main() {
  const args = ["build"]
  print(args[0])
  print(args.at(1) ?? "no target")
}
```

```text
build
no target
```

### An exclamation mark on null

<!-- test: run 70 -->
```canoa
export fn main() {
  const ages = Map([["Ana", 31]])
  print(ages.get("Ana")!)
  print(ages.get("Bo")!)
}
```

```text
31
```

```txt
canoa: trap: null value
```

In TypeScript, `!` only silences the checker. Here it is a test at run time. Use it when the line
above proves that the value is there, and `??` or `if` in all other cases.

<!-- test: run -->
```canoa
export fn main() {
  const ages = Map([["Ana", 31]])
  for (const name of ["Ana", "Bo"]) {
    const age = ages.get(name)
    print(age != null ? `${name} is ${age}` : `${name} is unknown`)
  }
}
```

```text
Ana is 31
Bo is unknown
```

### A number that is too large

<!-- test: run 70 -->
```canoa
export fn main() {
  let n = 1
  for (const i of 1..=20) {
    n *= i
    if (i % 6 == 0) {
      print(n)
    }
  }
}
```

```text
720
479001600
6402373705728000
```

```txt
canoa: trap: integer overflow
```

An `int` goes to 9007199254740991, the last whole number that a `number` of TypeScript holds
exactly. TypeScript goes on with a rounded result. Take a `float` when an approximate result is
enough, or `i64` and `u64` when you need more digits. These two do not trap: they wrap
([chapter 3](03-numbers.md)).

<!-- test: run -->
```canoa
export fn main() {
  let n: u64 = 1
  for (const i of 1..=20) {
    n *= u64(i)
  }
  print(n)
}
```

```text
2432902008176640000
```

### A division by zero

<!-- test: run 70 -->
```canoa
fn average(xs: int[]): int {
  return xs.reduce((sum, x) => sum + x, 0).div(xs.length)
}

export fn main() {
  print(average([2, 4]))
  print(average([]))
}
```

```text
3
```

```txt
canoa: trap: division by zero
```

`div` and `%` on whole numbers have no result for 0. The operator `/` gives a `float` and does not
trap: `1 / 0` is `Infinity`. Say in the type what an empty list means.

<!-- test: run -->
```canoa
fn average(xs: int[]): int? {
  return xs.length == 0 ? null : xs.reduce((sum, x) => sum + x, 0).div(xs.length)
}

export fn main() {
  print(average([2, 4]))
  print(average([]))
}
```

```text
3
null
```

### A number that does not fit

<!-- test: run 70 -->
```canoa
export fn main() {
  for (const level of [200, 300]) {
    print(u8(level))
  }
}
```

```text
200
```

```txt
canoa: trap: conversion out of range
```

A conversion keeps the value or traps. `wrap` cuts the upper bits, as TypeScript does with
`& 255`. `Math.min` and `Math.max` limit the value. `Math.round` of `NaN` or `Infinity` gives the
same trap, which often comes from a division by zero some lines earlier.

<!-- test: run -->
```canoa
export fn main() {
  for (const level of [200, 300]) {
    print([u8.wrap(level), u8(Math.min(level, 255))])
  }
}
```

```text
[200, 200]
[44, 255]
```

### An argument without meaning

<!-- test: run 70 -->
```canoa
fn bar(percent: int): string {
  return "#".repeat(percent.div(10))
}

export fn main() {
  for (const percent of [30, -20]) {
    print(bar(percent))
  }
}
```

```text
###
```

```txt
canoa: trap: invalid argument
```

Some functions cannot do anything with some values: `repeat` and `Array.filled` with a negative
number, `step(0)`, `split` with an empty text, `toFixed(200)`. Limit the value before the call.

<!-- test: run -->
```canoa
fn bar(percent: int): string {
  return "#".repeat(Math.max(0, percent).div(10))
}

export fn main() {
  for (const percent of [30, -20]) {
    print(`[${bar(percent)}]`)
  }
}
```

```text
[###]
[]
```

### An assertion of your own

<!-- test: run 70 -->
```canoa
fn withdraw(balance: int, cents: int): int {
  assert(cents > 0, "cents must be positive")
  return balance - cents
}

export fn main() {
  print(withdraw(500, 200))
  print(withdraw(500, -200))
}
```

```text
300
```

```txt
canoa: trap: assertion failed
```

The line of the trap does not hold your text; `trap("cents must be positive")` writes it. An
`assert` is for a bug of the caller. For wrong input of a user, return a `Result`.

<!-- test: run -->
```canoa
fn withdraw(balance: int, cents: int): Result<int, string> {
  if (cents <= 0) {
    return .Err("the amount must be positive")
  }
  return .Ok(balance - cents)
}

export fn main() {
  print(withdraw(500, 200))
  print(withdraw(500, -200))
}
```

```text
Ok(300)
Err("the amount must be positive")
```

### An exception of native code

<!-- test: run 70 -->
```canoa
extern fn readNumber(text: string): int {
  ts`Number(BigInt(text))`
  rust`text.parse::<i64>().unwrap()`
  swift`Int(text)!`
  kotlin`text.toLong()`
}

export fn main() {
  print(readNumber("12"))
  print(readNumber("twelve"))
}
```

```text
12
```

```txt
canoa: trap: foreign exception
```

The line does not say which exception it was, because nobody expected one. Swift has none of this
kind: a failed `!` writes the line of the Swift runtime, `Fatal error: ...`, with the same status.

An `extern fn` that can fail has the result `Result<T, Error>`. Then the exception becomes an `.Err`
with its message ([chapter 24](24-calling-native-code.md)):

<!-- test: run -->
```canoa
extern fn readNumber(text: string): Result<int, Error> {
  ts`Number(BigInt(text))`
  rust`text.parse::<i64>()`
  swift`try { guard let n = Int(text) else { throw CancellationError() }; return n }()`
  kotlin`text.toLong()`
}

export fn main() {
  for (const text of ["12", "twelve"]) {
    match (readNumber(text)) {
      .Ok(n) => print(n),
      .Err(_) => print(`"${text}" is not a number`),
    }
  }
}
```

```text
12
"twelve" is not a number
```

### The other kinds

| Line | From |
| --- | --- |
| `canoa: trap: negative exponent` | `2 ** n` with `n < 0` on `int`. With a `float` it is a fraction |
| `canoa: trap: invalid char` | `char(code)` with a number that is no Unicode character |
| `canoa: trap: wrong thread` | native code called Canoa from another thread, in a debug build of Rust or Kotlin |
| `canoa: trap: x is used while it is being initialized` | two top-level values that need each other |
| `canoa: trap: initializer of x failed` | a second use of a top-level value whose first use trapped |
| `canoa: trap: your text` | `trap("your text")` |

An endless recursion and a full memory are not traps. Each target ends such a program in its own
way, with its own message and status.

## No message, and still wrong

Three things compile, run, and surprise people who come from TypeScript.

**A call may always stand alone**, because it may do something. So nothing reports a result that
is lost:

<!-- test: run -->
```canoa
export fn main() {
  const scores = [3, 1, 2]
  scores.toSorted()
  print(scores)
}
```

```text
[3, 1, 2]
```

The names help: `toSorted` and `toReversed` give a new array, and `sort` and `reverse` change the
old one. A `Result` is the exception; it must be used.

**An assignment makes a second value**, and not a second name for one object:

<!-- test: run -->
```canoa
export fn main() {
  const mine = ["rope"]
  let yours = mine
  yours.push("oil")
  print(mine)
  print(yours)
}
```

```text
["rope"]
["rope", "oil"]
```

When `mine` is a `let` that changes too, the compiler guesses that you meant one list, and gives the
hint [CN3103](../errors/CN3103.md).

When two places must see one value, keep it in one of them and pass it with `&`, or let functions
share it ([chapter 21](21-state-and-closures.md)).

**A name in a match arm keeps the full type.** After the arm `null`, the subject is known to be
there, and a new name for it is not:

<!-- test: error CN2121 -->
```canoa
export fn orZero(n: int?): int {
  return match (n) {
    null => 0,
    value => value,
  }
}
```

This one has a message, but it is easy to misread: "Expected `int`, found `int?`". Use the subject
itself:

```canoa
export fn orZero(n: int?): int {
  return match (n) {
    null => 0,
    _ => n,
  }
}
```

For a single value, `n ?? 0` is all that you need.

[The guide](../guide/typescript-differences.md#the-same-text-another-meaning) lists the other forms
that look the same and mean something else.

## Reference

The errors of this page by code:

| Code | You see it for |
| --- | --- |
| [CN1501](#cn1501-text-in-single-quotes) | text in single quotes |
| [CN1502](#cn1502-the-word-function) | the word function |
| [CN1506](#cn1506-a-class) | a class |
| [CN1518](#cn1518-a-body-without-braces) | a body without braces |
| [CN1519](#cn1519-the-loop-with-three-parts) | the loop with three parts |
| [CN1523](#cn1523-switch) | switch |
| [CN1524](#cn1524-throw) | throw |
| [CN1531](#cn1531-three-equals-signs) | three equals signs |
| [CN1539](#cn1539-a-lambda-without-parentheses) | a lambda without parentheses |
| [CN1540](#cn1540-a-lambda-that-returns-a-record) | a lambda that returns a record |
| [CN2003](#cn2003-a-name-that-nobody-declared) | a name that nobody declared |
| [CN2007](#cn2007-a-member-that-does-not-exist) | a member that does not exist |
| [CN2013](#cn2013-a-text-in-place-of-a-variant) | a text in place of a variant |
| [CN2113](#cn2113-brackets-on-a-map) | brackets on a Map |
| [CN2115](#cn2115-an-empty-array-without-a-type) | an empty array without a type |
| [CN2119](#cn2119-a-union-type) | a union type |
| [CN2121](#cn2121-the-wrong-type) | the wrong type |
| [CN2122](#cn2122-a-division-that-should-be-whole) | a division that should be whole |
| [CN2124](#cn2124-two-kinds-of-whole-numbers) | two kinds of whole numbers |
| [CN2201](#cn2201-a-module-that-is-not-there) | a module that is not there |
| [CN2203](#cn2203-a-name-that-is-not-exported) | a name that is not exported |
| [CN2207](#cn2207-a-private-type-in-an-exported-function) | a private type in an exported function |
| [CN2211](#cn2211-code-outside-a-function) | code outside a function |
| [CN2304](#cn2304-a-missing-) | a missing & |
| [CN2315](#cn2315-text-plus-a-number) | text plus a number |
| [CN2316](#cn2316-calculating-with-an-optional) | calculating with an optional |
| [CN2318](#cn2318-bit-operators-on-an-int) | bit operators on an int |
| [CN2325](#cn2325-a-condition-that-is-not-a-bool) | a condition that is not a bool |
| [CN2334](#cn2334-a-missing-field) | a missing field |
| [CN2401](#cn2401-a-member-of-an-optional) | a member of an optional |
| [CN2402](#cn2402-a-payload-before-the-test) | a payload before the test |
| [CN2407](#cn2407-a-case-that-is-missing) | a case that is missing |
| [CN2501](#cn2501-a-type-that-cannot-do-this) | a type that cannot do this |
| [CN2607](#cn2607-a-function-without-a-result-type) | a function without a result type |
| [CN2611](#cn2611-a-path-without-return) | a path without return |
| [CN2614](#cn2614-a-value-that-nobody-uses) | a value that nobody uses |
| [CN2615](#cn2615-a-result-that-nobody-looks-at) | a Result that nobody looks at |
| [CN2619](#cn2619-try-in-a-function-without-result) | try in a function without Result |
| [CN2621](#cn2621-two-error-types) | two error types |
| [CN2701](#cn2701-a-missing-await) | a missing await |
| [CN2704](#cn2704-indexof-and--1) | indexOf and -1 |
| [CN3006](#cn3006-changing-a-const-or-a-parameter) | changing a const or a parameter |
| [CN3007](#cn3007-a-change-that-is-lost) | a change that is lost |
| [CN3009](#cn3009-changing-the-variable-of-a-loop) | changing the variable of a loop |
| [CN4705](#cn4705-the-same-exported-name-in-two-modules) | the same exported name in two modules |

| First digits | Area |
| --- | --- |
| `CN10`, `CN11`, `CN12` | the form of the code |
| `CN15` | a form of TypeScript, with its Canoa form in the message |
| `CN20` to `CN27` | names, types, `null`, `match`, functions, async |
| `CN30`, `CN31` | changes, copies and tasks |
| `CN40` to `CN47` | native code and targets |
| `CN50` to `CN52` | `canoa.json`, packages and tools |
| `CN90` | warnings for code that is left over |

## Exercises

1. This program has four errors. Find them before you look at the answer.

<!-- test: error CN1501 CN1531 CN2007 CN3006 -->
```canoa
export fn main() {
  const names = ["Ana", "Bo"]
  names.push('Eva')
  for (const name of names) {
    if (name.length === 3) {
      print(name)
    }
  }
}
```

2. Which of these lines trap, and with which text? `[1, 2].at(5)`, `[1, 2][5]`, `7 / 0`, `7 % 0`,
   `int.parse("x")!`, `u8(-1)`.
3. A function gives `Expected int, found int?`. Name three ways to correct it, and say when each one
   is right.

<details>
<summary>Answers</summary>

1. Single quotes, `===`, `length` on a text, and a change of a `const`. `canoa fix` corrects three
   of them; `name.count()` is yours.

<!-- test: run -->
```canoa
export fn main() {
  let names = ["Ana", "Bo"]
  names.push("Eva")
  for (const name of names) {
    if (name.count() == 3) {
      print(name)
    }
  }
}
```

```text
Ana
Eva
```

2. `[1, 2][5]`: `index out of range`. `7 % 0`: `division by zero`. `int.parse("x")!`: `null value`.
   `u8(-1)`: `conversion out of range`. The other two do not trap:

<!-- test: run -->
```canoa
export fn main() {
  print([1, 2].at(5))
  print(7 / 0)
}
```

```text
null
Infinity
```

3. `x ?? 0`, when a default makes sense. `x ?? return null` or an `if`, when the function has
   nothing to do without the value. `x!`, only when you can say why it is never `null` here; a
   wrong answer is a trap.

</details>

---

[Previous: Cheat sheet](33-cheat-sheet.md) · [Contents](README.md)
