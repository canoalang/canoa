# 19. Generics

A generic function or type works for many types and keeps them exact: the list that you put
in as `User[]` comes out as `User[]`.

## Contents

- [Generic functions](#generic-functions)
- [Capabilities](#capabilities)
- [What has which capability](#what-has-which-capability)
- [Generic records](#generic-records)
- [Generic enums](#generic-enums)
- [Methods on generic types](#methods-on-generic-types)
- [Where the types come from](#where-the-types-come-from)
- [Functions as the open part](#functions-as-the-open-part)
- [Recursive types](#recursive-types)
- [Types that carry a unit](#types-that-carry-a-unit)
- [When not to use generics](#when-not-to-use-generics)
- [A complete example](#a-complete-example)
- [Reference](#reference)
- [Exercises](#exercises)

## Generic functions

Type parameters stand in `<...>` after the name:

<!-- test: run -->
```canoa
fn lastOr<T>(xs: T[], fallback: T): T {
  return xs.length == 0 ? fallback : xs[xs.length - 1]
}

fn pairUp<A, B>(a: A, b: B): [A, B] {
  return [a, b]
}

export fn main() {
  print(lastOr([1, 2, 3], 0))
  print(lastOr<string>([], "none"))
  print(pairUp("Ana", 31))
}
```

```text
3
none
["Ana", 31]
```

The compiler finds the types from the arguments. `lastOr<string>([], "none")` writes the type,
which is allowed but not needed here: `"none"` already says it.

`xs.last() ?? fallback` would be shorter, and the compiler refuses it in this function: `T`
could itself be an optional type such as `int?`, and then a stored `null` and "no element"
would look the same. Return `T?` and the question goes away:

<!-- test: run -->
```canoa
fn lastWhere<T>(xs: T[], test: (value: T) => bool): T? {
  return xs.filter(test).last()
}

export fn main() {
  print(lastWhere([5, 8, 3], (n) => n > 4))
  print(lastWhere(["a"], (s) => s == "b"))
}
```

```text
8
null
```

## Capabilities

Inside a generic function, a `T` can be stored, passed on and returned, and nothing else. To
compare or print it, ask for the **capability**:

<!-- test: error CN2323 -->
```canoa
export fn indexIn<T>(xs: T[], wanted: T): int? {
  for (const [i, x] of xs.entries()) {
    if (x == wanted) {
      return i
    }
  }
  return null
}
```

<!-- test: run -->
```canoa
fn indexIn<T extends Equatable>(xs: T[], wanted: T): int? {
  for (const [i, x] of xs.entries()) {
    if (x == wanted) {
      return i
    }
  }
  return null
}

fn largest<T extends Comparable>(xs: T[]): T? {
  let best = xs.first() ?? return null
  for (const x of xs) {
    if (x > best) {
      best = x
    }
  }
  return best
}

fn ranking<T extends Comparable & Display>(xs: T[]): string {
  return xs.toSorted((a, b) => compare(b, a)).map((x) => string(x)).join(" > ")
}

export fn main() {
  print(indexIn(["a", "b"], "b"))
  print(largest([3, 9, 4]))
  print(largest(["pear", "apple"]))
  print(ranking([2.5, 10.0, 7.25]))
}
```

```text
1
9
pear
10 > 7.25 > 2.5
```

| Capability | Allows |
| --- | --- |
| `Equatable` | `==`, `!=`, `includes`, `indexOf`, `assertEqual` |
| `Hashable` | a key of a `Map`, an element of a `Set` |
| `Comparable` | `<`, `<=`, `>`, `>=`, `compare`, `sort()`, `min()`, `max()` |
| `Display` | `print`, `string(x)`, a template |
| `Json` | `json.encode`, `json.decode` |

`Hashable` and `Comparable` include `Equatable`. There are only these five, and a program
cannot declare more. You also never write "this type implements `Comparable`": the compiler
derives it from the parts of the type.

## What has which capability

| Type | Equatable | Hashable | Comparable | Display | Json |
| --- | --- | --- | --- | --- | --- |
| `bool`, `int`, `u8` ... `i64`, `char`, `string` | yes | yes | yes | yes | yes |
| `float`, `f32` | yes | no | yes | yes | yes |
| an enum with no payload | yes | yes | yes, in the written order | yes | yes |
| a record, a tuple, an enum with a payload | if its parts | no | if its parts, first to last | if its parts | if its parts |
| `T[]` | if `T` | no | if `T` | if `T` | if `T` |
| `T?`, `Map`, `Set` | if its parts | no | no | if its parts | if its parts |
| a function, a `Task` | no | no | no | no | no |

"If its parts" means: when every part has it. So one function in a record takes `==` and
`print` away from the whole record.

A record has an order, field by field:

<!-- test: run -->
```canoa
type Version = { major: int, minor: int, patch: int }

export fn main() {
  const versions: Version[] = [
    { major: 2, minor: 0, patch: 1 },
    { major: 1, minor: 12, patch: 0 },
    { major: 1, minor: 9, patch: 7 },
  ]
  print(versions.toSorted().map((v) => `${v.major}.${v.minor}.${v.patch}`))
  print(versions[0] > versions[1])
}
```

```text
["1.9.7", "1.12.0", "2.0.1"]
true
```

A record is never a key:

<!-- test: error CN2501 -->
```canoa
type Cell = { x: int, y: int }

export fn main() {
  let seen = Set<Cell>()
  seen.add({ x: 1, y: 2 })
  print(seen.size)
}
```

Make a key of your own from it: a string such as `` `${cell.x},${cell.y}` ``, or a number such
as `cell.y * width + cell.x`.

## Generic records

<!-- test: run -->
```canoa
type Page<T> = { items: T[], next?: int }

type Versioned<T> = { value: T, version: int = 1 }

type User = { name: string }

fn mapPage<T, U>(page: Page<T>, f: (item: T) => U): Page<U> {
  return { items: page.items.map(f), next: page.next }
}

fn update<T>(old: Versioned<T>, value: T): Versioned<T> {
  return { value, version: old.version + 1 }
}

export fn main() {
  const users: Page<User> = { items: [{ name: "Ana" }, { name: "Bob" }], next: 2 }
  print(mapPage(users, (user) => user.name))
  const first: Versioned<string> = { value: "draft" }
  print(update(update(first, "review"), "final"))
}
```

```text
{ items: ["Ana", "Bob"], next: 2 }
{ value: "final", version: 3 }
```

A generic record has the capabilities of its parts: `Page<User>` prints, because `User`
does.

## Generic enums

`Result<T, E>` is an ordinary generic enum. You can write your own:

<!-- test: run -->
```canoa
enum Loading<T> { Waiting, Ready(value: T), Failed(reason: string, attempts: int) }

impl Loading<T> {
  fn map<U>(self, f: (value: T) => U): Loading<U> {
    return match (self) {
      .Waiting => .Waiting,
      .Ready(value) => .Ready(f(value)),
      .Failed(reason, attempts) => .Failed(reason, attempts),
    }
  }

  fn valueOr(self, fallback: T): T {
    return match (self) {
      .Ready(value) => value,
      _ => fallback,
    }
  }
}

export fn main() {
  const states: Loading<int>[] = [.Waiting, .Ready(21), .Failed("offline", 3)]
  for (const state of states) {
    print(state.map((n) => n * 2))
  }
  print(states.map((state) => state.valueOr(0)))
}
```

```text
Waiting
Ready(42)
Failed("offline", 3)
[0, 21, 0]
```

## Methods on generic types

The `impl` repeats the names of the parameters and nothing else: `impl Loading<T>`. A method
may add its own, as `map<U>` above. When every use of a type needs a constraint, write it on
the type; the `impl` then has it too, without repeating it:

<!-- test: run -->
```canoa
type Counter<K extends Hashable> = { counts: Map<K, int> }

impl Counter<K> {
  fn add(&self, key: K, times: int = 1): int {
    const next = (self.counts.get(key) ?? 0) + times
    self.counts.set(key, next)
    return next
  }

  fn top(self, count: int): [K, int][] {
    return self.counts.entries().toSorted((a, b) => b[1] - a[1]).slice(0, count)
  }
}

fn counter<K extends Hashable>(keys: K[]): Counter<K> {
  let counter: Counter<K> = { counts: Map() }
  for (const key of keys) {
    counter.add(key)
  }
  return counter
}

export fn main() {
  let words = counter("a rose is a rose is a rose".split(" "))
  print(words.add("is", 5))
  print(words.top(2))
}
```

```text
7
[["is", 7], ["a", 3]]
```

When only one function needs more from the type, put the constraint on that function and
keep the type open:

<!-- test: run -->
```canoa
type Tree<T> = { value: T, children: Tree<T>[] = [] }

impl Tree<T> {
  fn size(self): int {
    return self.children.reduce((sum, child) => sum + child.size(), 1)
  }

  fn values(self): T[] {
    return [self.value, ...self.children.flatMap((child) => child.values())]
  }
}

fn contains<T extends Equatable>(tree: Tree<T>, wanted: T): bool {
  return tree.value == wanted || tree.children.some((child) => contains(child, wanted))
}

fn draw<T extends Display>(tree: Tree<T>, depth: int = 0): string {
  const line = `${"  ".repeat(depth)}${tree.value}`
  return [line, ...tree.children.map((child) => draw(child, depth + 1))].join("\n")
}

export fn main() {
  const tree: Tree<string> = {
    value: "src",
    children: [{ value: "ui", children: [{ value: "list.cn" }] }, { value: "main.cn" }],
  }
  print(tree.size())
  print(tree.values())
  print(contains(tree, "list.cn"))
  print(draw(tree))
}
```

```text
4
["src", "ui", "list.cn", "main.cn"]
true
src
  ui
    list.cn
  main.cn
```

## Where the types come from

The compiler looks at the arguments first and then at the expected type:

<!-- test: run -->
```canoa
fn emptyList<T>(): T[] {
  return []
}

fn repeated<T>(value: T, times: int): T[] {
  return Array.filled(times, value)
}

export fn main() {
  const names: string[] = emptyList()
  const scores = emptyList<int>()
  const wide: int?[] = repeated(null, 2)
  print([names.length, scores.length])
  print(wide)
}
```

```text
[0, 0]
[null, null]
```

With neither, it asks you to write the type:

<!-- test: error CN2308 -->
```canoa
fn emptyList<T>(): T[] {
  return []
}

export fn main() {
  const xs = emptyList()
  print(xs.length)
}
```

## Functions as the open part

A constraint cannot say "has a field `id`". Pass a function that gets it. This is more
flexible than an interface: one type can be used in two ways, and the type does not need to
know.

<!-- test: run -->
```canoa
type User = { id: int, name: string }

type Order = { number: string, total: int }

fn indexBy<T, K extends Hashable>(items: T[], key: (item: T) => K): Map<K, T> {
  return Map(items.map((item) => [key(item), item]))
}

fn maxBy<T>(items: T[], score: (item: T) => int): T? {
  let best = items.first() ?? return null
  for (const item of items) {
    if (score(item) > score(best)) {
      best = item
    }
  }
  return best
}

export fn main() {
  const users: User[] = [{ id: 7, name: "Ana" }, { id: 9, name: "Bo" }]
  const orders: Order[] = [{ number: "A1", total: 30 }, { number: "A2", total: 50 }]
  print(indexBy(users, (u) => u.id).get(9))
  print(indexBy(users, (u) => u.name).get("Ana"))
  print(maxBy(orders, (o) => o.total))
}
```

```text
{ id: 9, name: "Bo" }
{ id: 7, name: "Ana" }
{ number: "A2", total: 50 }
```

When there are several operations, put them in a record of functions:

<!-- test: run -->
```canoa
type Codec<T> = { write: (value: T) => string, read: (text: string) => T? }

const ints: Codec<int> = { write: (n) => string(n), read: (text) => int.parse(text) }

fn listOf<T>(codec: Codec<T>): Codec<T[]> {
  return {
    write: (values) => values.map(codec.write).join(";"),
    read: (text) => {
      let values: T[] = []
      for (const part of text.split(";")) {
        values.push(codec.read(part) ?? return null)
      }
      return values
    },
  }
}

export fn main() {
  const lists = listOf(ints)
  print(lists.write([1, 2, 3]))
  print(lists.read("4;5"))
  print(lists.read("4;x"))
}
```

```text
1;2;3
[4, 5]
null
```

## Recursive types

A type may contain itself through an array, an optional, a map or an enum payload:

<!-- test: run -->
```canoa
enum Expr<T> { Value(value: T), Combine(name: string, left: Expr<T>, right: Expr<T>) }

fn evaluate<T>(expr: Expr<T>, combine: (name: string, a: T, b: T) => T): T {
  return match (expr) {
    .Value(value) => value,
    .Combine(name, left, right) => combine(name, evaluate(left, combine), evaluate(right, combine)),
  }
}

export fn main() {
  const sum: Expr<int> = .Combine("+", .Value(2), .Combine("*", .Value(3), .Value(4)))
  print(evaluate(sum, (name, a, b) => name == "+" ? a + b : a * b))
}
```

```text
14
```

## Types that carry a unit

A type parameter that no field uses still keeps two types apart. This catches a mix-up at
compile time and costs nothing at run time:

<!-- test: run -->
```canoa
enum Meter { Unit }

enum Second { Unit }

type Quantity<U> = { amount: float }

fn add<U>(a: Quantity<U>, b: Quantity<U>): Quantity<U> {
  return { amount: a.amount + b.amount }
}

fn meters(amount: float): Quantity<Meter> {
  return { amount }
}

fn seconds(amount: float): Quantity<Second> {
  return { amount }
}

export fn main() {
  print(add(meters(1.5), meters(2)).amount)
  print(seconds(3).amount)
}
```

```text
3.5
3
```

<!-- test: error CN2306 -->
```canoa
enum Meter { Unit }

enum Second { Unit }

type Quantity<U> = { amount: float }

fn add<U>(a: Quantity<U>, b: Quantity<U>): Quantity<U> {
  return { amount: a.amount + b.amount }
}

export fn main() {
  const length: Quantity<Meter> = { amount: 1 }
  const wait: Quantity<Second> = { amount: 2 }
  print(add(length, wait).amount)
}
```

## When not to use generics

- One type is enough today: write it for that type. Making it generic later is a small
  change.
- The function treats some types in a special way: that is an enum and a `match`.
- A `Display` constraint only to build a message: take a `string`.

## A complete example

A cache with a maximum size that forgets what was not used for the longest time. The key and
the value can be anything that fits:

<!-- test: run -->
```canoa
type Cache<K extends Hashable, V> = { limit: int, stored: Map<K, V>, hits: int = 0 }

impl Cache<K, V> {
  fn get(&self, key: K): V? {
    const value = self.stored.get(key) ?? return null
    // The order of the map is the order of use: the newest is at the end.
    self.stored.delete(key)
    self.stored.set(key, value)
    self.hits += 1
    return value
  }

  fn set(&self, key: K, value: V) {
    self.stored.delete(key)
    self.stored.set(key, value)
    if (self.stored.size > self.limit) {
      const oldest = self.stored.keys().first() ?? return
      self.stored.delete(oldest)
    }
  }
}

fn cache<K extends Hashable, V>(limit: int): Cache<K, V> {
  return { limit, stored: Map() }
}

export fn main() {
  let squares = cache<int, int>(2)
  let made = 0
  for (const n of [1, 2, 1, 3, 1, 2]) {
    let square = squares.get(n)
    if (square == null) {
      made++
      square = n * n
      squares.set(n, square)
    }
    print(`${n} -> ${square}, made ${made}`)
  }
  print(squares.stored)
  print(squares.hits)
}
```

```text
1 -> 1, made 1
2 -> 4, made 2
1 -> 1, made 2
3 -> 9, made 3
1 -> 1, made 3
2 -> 4, made 4
Map { 1: 1, 2: 4 }
2
```

## Reference

| Form | Meaning |
| --- | --- |
| `fn f<T>(x: T): T` | a generic function |
| `f<int>(x)` | the type, written |
| `<T extends Hashable>` | a constraint |
| `<T extends Comparable & Display>` | several |
| `type Page<T> = { ... }` | a generic record |
| `enum Loading<T> { ... }` | a generic enum |
| `impl Page<T> { ... }` | its methods |
| `fn map<U>(self, ...)` | a method with a parameter of its own |

## Exercises

1. Write `fn partition<T>(xs: T[], test: (value: T) => bool): [T[], T[]]`.
2. Write a type `Grid<T>` with a width and cells, with methods `get(x, y): T?`,
   `set(&self, x, y, value)` and `map`.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn partition<T>(xs: T[], test: (value: T) => bool): [T[], T[]] {
  let yes: T[] = []
  let no: T[] = []
  for (const x of xs) {
    if (test(x)) {
      yes.push(x)
    } else {
      no.push(x)
    }
  }
  return [yes, no]
}

type Grid<T> = { width: int, cells: T[] }

impl Grid<T> {
  fn get(self, x: int, y: int): T? {
    return x >= 0 && x < self.width ? self.cells.at(y * self.width + x) : null
  }

  fn set(&self, x: int, y: int, value: T) {
    self.cells[y * self.width + x] = value
  }

  fn map<U>(self, f: (value: T) => U): Grid<U> {
    return { width: self.width, cells: self.cells.map((cell) => f(cell)) }
  }
}

fn grid<T>(width: int, height: int, value: T): Grid<T> {
  return { width, cells: Array.filled(width * height, value) }
}

export fn main() {
  print(partition([1, 2, 3, 4], (n) => n % 2 == 0))
  let board = grid(2, 2, 0)
  board.set(1, 0, 5)
  print(board.get(1, 0))
  print(board.get(2, 0))
  print(board.map((n) => n > 0))
}
```

```text
[[2, 4], [1, 3]]
5
null
{ width: 2, cells: [false, true, false, false] }
```

</details>

---

[Previous: Async](18-async.md) · [Contents](README.md) · [Next: Ownership and performance](20-ownership-and-performance.md)
