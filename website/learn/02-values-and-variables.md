# 2. Values and variables

Everything in Canoa is a value. A variable holds a value of its own, and nothing else in
the program can change it from the outside. This one rule explains most of the language,
so this chapter comes before the types.

## Contents

- [Bindings: const and let](#bindings-const-and-let)
- [Types are inferred](#types-are-inferred)
- [The basic types](#the-basic-types)
- [Assignment copies](#assignment-copies)
- [const is deep](#const-is-deep)
- [Changing a value of the caller](#changing-a-value-of-the-caller)
- [Scope and shadowing](#scope-and-shadowing)
- [A change that nobody sees](#a-change-that-nobody-sees)
- [Equality](#equality)
- [Comments](#comments)
- [Exercises](#exercises)

## Bindings: const and let

`const` gives a name to a value that never changes. `let` gives a name to a value that
can change.

<!-- test: run -->
```canoa
export fn main() {
  const city = "Recife"
  let visitors = 10
  visitors = visitors + 1
  visitors += 5
  visitors++
  print(city)
  print(visitors)
}
```

```text
Recife
17
```

- One `const` or `let` declares one name. There is no `let a = 1, b = 2`.
- A binding always has a first value. There is no `let total: int` alone.
- `visitors++` and `visitors--` are statements. They have no value, so
  `const n = visitors++` is an error.

Assigning to a `const` is an error, and the message says what to do:

<!-- test: error CN3009 -->
```canoa
export fn main() {
  const limit = 10
  limit = 20
  print(limit)
}
```

Prefer `const`. Use `let` only for a value that really changes: the reader then knows
where to look.

## Types are inferred

You can write the type after a `:`. Most of the time the compiler finds it.

<!-- test: run -->
```canoa
export fn main() {
  const count = 3
  const price = 9.5
  const name: string = "tea"
  const ratio: float = 3
  print(count)
  print(price)
  print(name)
  print(ratio / 2)
}
```

```text
3
9.5
tea
1.5
```

Write the type when it is not in the value: an empty array, a value that starts as `null`,
a `float` written without a fraction, or a record.

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

export fn main() {
  let names: string[] = []
  names.push("Ana")
  let winner: string? = null
  print(winner)
  winner = names[0]
  print(winner)
  const origin: Point = { x: 0, y: 0 }
  print(origin)
}
```

```text
null
Ana
{ x: 0, y: 0 }
```

## The basic types

| Type | Holds | Literals |
| --- | --- | --- |
| `bool` | true or false | `true`, `false` |
| `int` | a whole number, up to ±(2^53 - 1) | `42`, `1_000_000`, `0xFF` |
| `float` | a 64-bit floating-point number | `3.14`, `1e3`, `2.0` |
| `char` | one Unicode character | `'a'`, `'é'`, `'\n'` |
| `string` | text | `"hello"`, `` `1 + 1 = ${1 + 1}` `` |

Built from them:

| Type | Holds | Chapter |
| --- | --- | --- |
| `T?` | a `T` or `null` | [9](09-optionals.md) |
| `T[]` | a list of `T` | [10](10-arrays.md) |
| `[A, B]` | a tuple: exactly one `A` and one `B` | [7](07-records-and-tuples.md) |
| a record type | named fields | [7](07-records-and-tuples.md) |
| an enum | one of several variants | [8](08-enums-and-match.md) |
| `Map<K, V>`, `Set<T>` | a table, a set of unique values | [11](11-maps-and-sets.md) |
| `(x: A) => B` | a function | [6](06-functions-and-lambdas.md) |

There is no `any`, no `undefined` and no union type such as `string | int`.

## Assignment copies

`const b = a` gives `b` its own value. A later change of one never shows in the other. This
holds for a number, and also for a record, an array, a map or anything inside them.

<!-- test: run -->
```canoa
type Address = { city: string }

type User = { name: string, address: Address, tags: string[] }

export fn main() {
  let ana: User = { name: "Ana", address: { city: "Natal" }, tags: ["admin"] }
  const before = ana
  ana.address.city = "Olinda"
  ana.tags.push("editor")
  print(before)
  print(ana)
}
```

```text
{ name: "Ana", address: { city: "Natal" }, tags: ["admin"] }
{ name: "Ana", address: { city: "Olinda" }, tags: ["admin", "editor"] }
```

`before` still has the city Natal and one tag, although the change was two levels deep.
The same rule holds when a value goes into a list, into a field, or into a function:

<!-- test: run -->
```canoa
export fn main() {
  let row = [0, 0]
  let grid: int[][] = []
  grid.push(row)
  grid.push(row)
  row[0] = 9
  grid[0][1] = 7
  print(row)
  print(grid)
}
```

```text
[9, 0]
[[0, 7], [0, 0]]
```

Does this make programs slow? The compiler removes each copy that the program could never
notice. Most code copies nothing. [Chapter 20](20-ownership-and-performance.md) shows how
to see the copies that stay.

## const is deep

A `const` value cannot change in any part: not a field, not an element, not a method that
changes it.

<!-- test: error CN3006 -->
```canoa
export fn main() {
  const xs = [1, 2, 3]
  xs.push(4)
}
```

<!-- test: error CN3009 -->
```canoa
type Point = { x: int, y: int }

export fn main() {
  const p: Point = { x: 1, y: 2 }
  p.x = 10
}
```

To get a changed version of a `const`, make a new value. A record spread copies the fields
and replaces some of them:

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

export fn main() {
  const p: Point = { x: 1, y: 2 }
  const moved = { ...p, x: 10 }
  print(p)
  print(moved)
}
```

```text
{ x: 1, y: 2 }
{ x: 10, y: 2 }
```

## Changing a value of the caller

A parameter is read-only. A function that should change the variable of its caller says so
with `&`, and the call writes `&` too. You can see at the call which values may change.

<!-- test: run -->
```canoa
type Account = { owner: string, cents: int }

fn deposit(&account: Account, cents: int) {
  account.cents += cents
}

fn report(account: Account): string {
  return `${account.owner}: ${account.cents}`
}

export fn main() {
  let ana: Account = { owner: "Ana", cents: 100 }
  deposit(&ana, 50)
  print(report(ana))
}
```

```text
Ana: 150
```

The argument after `&` is a **place**: a variable, a field or an element that can change.

<!-- test: run -->
```canoa
type Player = { name: string, scores: int[] }

fn double(&n: int) {
  n = n * 2
}

fn add(&scores: int[], score: int) {
  scores.push(score)
}

export fn main() {
  let players: Player[] = [{ name: "Bia", scores: [1, 2] }]
  double(&players[0].scores[1])
  add(&players[0].scores, 30)
  print(players)
}
```

```text
[{ name: "Bia", scores: [1, 4, 30] }]
```

Two `&` arguments of one call must not overlap, because then the result would depend on
the order of the changes:

<!-- test: error CN3001 -->
```canoa
fn exchange(&a: int, &b: int) {
  const t = a
  a = b
  b = t
}

export fn main() {
  let xs = [1, 2]
  exchange(&xs[0], &xs[1])
  print(xs)
}
```

For this case the answer is `xs.swap(0, 1)`.

`for (&x of xs)` uses the same mark. It changes each element in place:

<!-- test: run -->
```canoa
export fn main() {
  let prices = [10.0, 20.0, 30.0]
  for (&price of prices) {
    price *= 1.1
  }
  for (const price of prices) {
    print(price.toFixed(2))
  }
}
```

```text
11.00
22.00
33.00
```

## Scope and shadowing

A name lives in the block where it is declared. An inner block may declare the same name
again. The outer variable does not change.

<!-- test: run -->
```canoa
export fn main() {
  const label = "outer"
  if (label.count() > 3) {
    const label = "inner"
    print(label)
  }
  print(label)
}
```

```text
inner
outer
```

Two declarations of one name in the same block are an error:

<!-- test: error CN2001 -->
```canoa
export fn main() {
  const a = 1
  print(a)
  const a = 2
  print(a)
}
```

## A change that nobody sees

A copy that you change and then never read is almost always a mistake. Canoa makes it an
error instead of letting the program silently do nothing:

<!-- test: error CN3007 -->
```canoa
type Task = { title: string, done: bool = false }

export fn main() {
  const tasks: Task[] = [{ title: "write" }]
  let first = tasks[0]
  first.done = true
  print(tasks)
}
```

`first` is a copy of the element. To change the element, name its place:

<!-- test: run -->
```canoa
type Task = { title: string, done: bool = false }

export fn main() {
  let tasks: Task[] = [{ title: "write" }, { title: "test" }]
  tasks[0].done = true
  for (&task of tasks) {
    task.title = task.title.toUpperCase()
  }
  print(tasks)
}
```

```text
[{ title: "WRITE", done: true }, { title: "TEST", done: false }]
```

## Equality

`==` compares contents, at every depth. There is no `===`, because there is no identity to
compare: two equal values are equal.

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

export fn main() {
  const a: Point = { x: 1, y: 2 }
  const b: Point = { x: 1, y: 2 }
  print(a == b)
  print([1, 2, 3] == [1, 2, 3])
  print([[1], [2]] != [[1], [3]])
  print("tea" == "tea")
}
```

```text
true
true
true
true
```

Both sides must have the same type. `1 == "1"` is an error, not `false`.

## Comments

<!-- test: run -->
```canoa
/// Doc comments start with three slashes. Editors show them on hover.
fn half(n: int): float {
  // A line comment.
  return n / 2 /* a block comment */
}

export fn main() {
  print(half(5))
}
```

```text
2.5
```

`/** ... */` also works as a doc comment.

## Exercises

1. Write a function `reset(&counters: int[])` that sets every element to 0. Call it and
   print the array.
2. Predict the output, then run it: `let a = [1]`, `let b = [a, a]`, `a.push(2)`,
   `b[0].push(3)`, then print `a` and `b`.
3. Take the program of [A change that nobody sees](#a-change-that-nobody-sees) and fix it
   without `tasks[0]`: use `findIndex` from [chapter 10](10-arrays.md).

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
type Task = { title: string, done: bool = false }

fn reset(&counters: int[]) {
  for (&c of counters) {
    c = 0
  }
}

export fn main() {
  let counters = [3, 4]
  reset(&counters)
  print(counters)

  let a = [1]
  let b = [a, a]
  a.push(2)
  b[0].push(3)
  print(a)
  print(b)

  let tasks: Task[] = [{ title: "write" }]
  const i = tasks.findIndex((t) => t.title == "write") ?? return
  tasks[i].done = true
  print(tasks)
}
```

```text
[0, 0]
[1, 2]
[[1, 3], [1]]
[{ title: "write", done: true }]
```

</details>

---

[Previous: Getting started](01-getting-started.md) · [Contents](README.md) · [Next: Numbers](03-numbers.md)
