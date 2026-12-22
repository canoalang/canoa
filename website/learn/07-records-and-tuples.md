# 7. Records and tuples

A record groups named values. A tuple groups a few values by position. With
[enums](08-enums-and-match.md), they model almost everything in a program.

## Contents

- [A record type](#a-record-type)
- [Defaults and optional fields](#defaults-and-optional-fields)
- [Read and change fields](#read-and-change-fields)
- [Copy with changes](#copy-with-changes)
- [Records inside records](#records-inside-records)
- [Two types with the same fields are different](#two-types-with-the-same-fields-are-different)
- [Inline records](#inline-records)
- [Take a record apart](#take-a-record-apart)
- [Compare records](#compare-records)
- [Generic records](#generic-records)
- [Records that contain themselves](#records-that-contain-themselves)
- [Tuples](#tuples)
- [Type names for other types](#type-names-for-other-types)
- [Exercises](#exercises)

## A record type

<!-- test: run -->
```canoa
type Boat = { name: string, length: float, seats: int }

export fn main() {
  const boat: Boat = { name: "Iara", length: 4.8, seats: 2 }
  print(boat.name)
  print(boat)
}
```

```text
Iara
{ name: "Iara", length: 4.8, seats: 2 }
```

- Fields are separated by commas.
- A literal gives every field that has no default. A field that the type does not have, or a
  missing one, is an error at compile time.
- The order of the fields in a literal does not matter. The text of a record follows the
  order of the type.

<!-- test: error CN2334 -->
```canoa
type Boat = { name: string, length: float, seats: int }

export fn main() {
  const boat: Boat = { name: "Iara", seats: 2 }
  print(boat)
}
```

When a variable already has the name of the field, write it once:

<!-- test: run -->
```canoa
type Boat = { name: string, seats: int }

fn build(name: string, seats: int): Boat {
  return { name, seats }
}

export fn main() {
  print(build("Iara", 3))
}
```

```text
{ name: "Iara", seats: 3 }
```

## Defaults and optional fields

A field can have a default value. `field?: T` is short for "a `T?` whose default is `null`".

<!-- test: run -->
```canoa
type Settings = {
  title: string,
  width: int = 800,
  height: int = 600,
  tags: string[] = [],
  author?: string,
}

export fn main() {
  const small: Settings = { title: "Small", width: 320 }
  print(small)
  const signed: Settings = { title: "Signed", author: "Ana", tags: ["demo"] }
  print(signed.author ?? "unknown")
  print(small.author ?? "unknown")
}
```

```text
{ title: "Small", width: 320, height: 600, tags: [], author: null }
Ana
unknown
```

When every field has a default, `{}` is a complete value. This is what makes
[options records](06-functions-and-lambdas.md#options-records) short.

A default is a constant expression of literals. It is made again for each value, so two
records never share a default array.

## Read and change fields

A field of a `let` record can change. `+=`, `++` and methods that change a value work on a
field too.

<!-- test: run -->
```canoa
type Player = { name: string, score: int = 0, items: string[] = [] }

export fn main() {
  let player: Player = { name: "Bia" }
  player.score += 10
  player.score++
  player.items.push("rope")
  player.items[0] = "long rope"
  print(player)
}
```

```text
{ name: "Bia", score: 11, items: ["long rope"] }
```

## Copy with changes

A spread copies the fields of one record, and the fields after it replace some of them:

<!-- test: run -->
```canoa
type Todo = { id: int, title: string, done: bool = false }

fn finish(todos: Todo[], id: int): Todo[] {
  return todos.map((todo) => todo.id == id ? { ...todo, done: true } : todo)
}

export fn main() {
  const todos: Todo[] = [{ id: 1, title: "plan" }, { id: 2, title: "pack" }]
  const after = finish(todos, 2)
  print(todos)
  print(after)
}
```

```text
[{ id: 1, title: "plan", done: false }, { id: 2, title: "pack", done: false }]
[{ id: 1, title: "plan", done: false }, { id: 2, title: "pack", done: true }]
```

The spread comes first. `{ done: true, ...todo }` is an error, because the spread would
write `done` again and your value would be lost:

<!-- test: error CN2207 CN2333 -->
```canoa
type Todo = { id: int, title: string, done: bool = false }

export fn finish(todo: Todo): Todo {
  return { done: true, ...todo }
}
```

Several spreads of the same type also work; the last one wins.

## Records inside records

<!-- test: run -->
```canoa
type Address = { street: string, city: string }

type Customer = { name: string, address: Address, previous: Address[] = [] }

fn move(&customer: Customer, to: Address) {
  customer.previous.push(customer.address)
  customer.address = to
}

export fn main() {
  let customer: Customer = { name: "Ana", address: { street: "Rua A, 1", city: "Natal" } }
  move(&customer, { street: "Rua B, 2", city: "Recife" })
  customer.address.street = "Rua B, 3"
  print(customer.address)
  print(customer.previous)
  const renamed = { ...customer, address: { ...customer.address, city: "Olinda" } }
  print(renamed.address.city)
  print(customer.address.city)
}
```

```text
{ street: "Rua B, 3", city: "Recife" }
[{ street: "Rua A, 1", city: "Natal" }]
Olinda
Recife
```

## Two types with the same fields are different

A record type is known by its name, not by its fields. This stops you from mixing up two
things that happen to look alike:

<!-- test: error CN2121 -->
```canoa
type Meters = { value: float }

type Feet = { value: float }

fn climb(height: Meters): string {
  return `${height.value} m`
}

export fn main() {
  const height: Feet = { value: 30 }
  print(climb(height))
}
```

Write the conversion, and give it a name:

<!-- test: run -->
```canoa
type Meters = { value: float }

type Feet = { value: float }

fn toMeters(feet: Feet): Meters {
  return { value: feet.value * 0.3048 }
}

export fn main() {
  const height: Feet = { value: 30 }
  print(toMeters(height).value.toFixed(3))
}
```

```text
9.144
```

The same trick gives an ID its own type, so that a user ID never goes where an order ID
belongs:

<!-- test: run -->
```canoa
type UserId = { value: int }

type OrderId = { value: int }

type Order = { id: OrderId, buyer: UserId }

fn ordersOf(orders: Order[], user: UserId): Order[] {
  return orders.filter((order) => order.buyer == user)
}

export fn main() {
  const ana: UserId = { value: 1 }
  const orders: Order[] = [
    { id: { value: 10 }, buyer: ana },
    { id: { value: 11 }, buyer: { value: 2 } },
  ]
  print(ordersOf(orders, ana).length)
}
```

```text
1
```

## Inline records

A record type does not need a name. Inside a module, `{ x: int, y: int }` is a type, and a
literal with no expected type has such an inline type.

<!-- test: run -->
```canoa
fn bounds(xs: int[]): { low: int, high: int }? {
  const low = xs.min() ?? return null
  const high = xs.max() ?? return null
  return { low, high }
}

export fn main() {
  const point = { x: 1, y: 2 }
  print(point.x + point.y)
  print(bounds([4, 8, 1]))
}
```

```text
3
{ low: 1, high: 8 }
```

Two inline records with the same fields have the same type. Give the type a name as soon as
a second function uses it.

## Take a record apart

A pattern in braces reads several fields at once. Rename one with `field: name`.

<!-- test: run -->
```canoa
type Boat = { name: string, seats: int, color: string }

fn describe({ name, seats }: Boat): string {
  return `${name} has ${seats} seats`
}

export fn main() {
  const boat: Boat = { name: "Iara", seats: 2, color: "green" }
  const { name, color: paint } = boat
  print(`${name} is ${paint}`)
  print(describe(boat))
  const fleet: Boat[] = [boat, { ...boat, name: "Boto" }]
  for (const { name } of fleet) {
    print(name)
  }
}
```

```text
Iara is green
Iara has 2 seats
Iara
Boto
```

## Compare records

`==` compares every field, at every depth. For an order, sort by a key:

<!-- test: run -->
```canoa
type Version = { major: int, minor: int, tag: string = "" }

fn newer(a: Version, b: Version): bool {
  if (a.major != b.major) {
    return a.major > b.major
  }
  return a.minor > b.minor
}

export fn main() {
  const a: Version = { major: 1, minor: 2 }
  const b: Version = { major: 1, minor: 10 }
  const same: Version = { minor: 2, major: 1 }
  print(a == same)
  print(newer(b, a))
  let all: Version[] = [b, a, { major: 0, minor: 9, tag: "beta" }]
  all.sortBy((v) => v.major * 1000 + v.minor)
  print(all.map((v) => `${v.major}.${v.minor}`))
}
```

```text
true
true
["0.9", "1.2", "1.10"]
```

A record with a function in a field has no `==`, because two functions cannot be compared.

## Generic records

A type parameter stands for a type that the user of the record chooses.
[Chapter 19](19-generics.md) has more.

<!-- test: run -->
```canoa
type Page<T> = { items: T[], next?: int }

fn page<T>(all: T[], start: int, size: int): Page<T> {
  const end = start + size
  return { items: all.slice(start, end), next: end < all.length ? end : null }
}

export fn main() {
  const letters = ["a", "b", "c", "d", "e"]
  let start: int? = 0
  while (start != null) {
    const current = page(letters, start, 2)
    print(current)
    start = current.next
  }
}
```

```text
{ items: ["a", "b"], next: 2 }
{ items: ["c", "d"], next: 4 }
{ items: ["e"], next: null }
```

## Records that contain themselves

A record may hold itself through an array, a map or an optional. This makes trees and
linked data:

<!-- test: run -->
```canoa
type Folder = { name: string, files: string[] = [], folders: Folder[] = [] }

fn count(folder: Folder): int {
  return folder.folders.reduce((sum, f) => sum + count(f), folder.files.length)
}

fn show(folder: Folder, depth: int = 0) {
  print(`${"  ".repeat(depth)}${folder.name}/`)
  for (const file of folder.files) {
    print(`${"  ".repeat(depth + 1)}${file}`)
  }
  for (const inner of folder.folders) {
    show(inner, depth + 1)
  }
}

export fn main() {
  const root: Folder = {
    name: "app",
    files: ["canoa.json"],
    folders: [{ name: "src", files: ["main.cn", "todo.cn"] }, { name: "docs" }],
  }
  show(root)
  print(`${count(root)} files`)
}
```

```text
app/
  canoa.json
  src/
    main.cn
    todo.cn
  docs/
3 files
```

There are no cycles: a value cannot contain itself, because putting it anywhere makes a
copy. To model a graph, keep the nodes in one array and let each node name others by their
index or ID. The [cookbook](29-cookbook.md#shortest-path) has an example.

## Tuples

A tuple holds from 2 to 6 values by position. It is good for pairs that live for a line or
two.

<!-- test: run -->
```canoa
fn minMax(xs: int[]): [int, int] {
  let low = xs[0]
  let high = xs[0]
  for (const x of xs) {
    low = Math.min(low, x)
    high = Math.max(high, x)
  }
  return [low, high]
}

export fn main() {
  const [low, high] = minMax([5, 3, 9])
  print(`${low} to ${high}`)
  const pair: [string, int] = ["Ana", 31]
  print(pair[0])
  print(pair)
  const [_, age] = pair
  print(age)
}
```

```text
3 to 9
Ana
["Ana", 31]
31
```

- An element is read with a literal index, `pair[0]`, and has its own type.
- A tuple is replaced as a whole: assign a new tuple to change it.
- When the reader has to ask "what is `[1]` here?", use a record.

## Type names for other types

`type` also gives a short name to a type that exists. This is an alias: the two names mean
the same type.

<!-- test: run -->
```canoa
type Grid = int[][]

type Point = [int, int]

fn at(grid: Grid, point: Point): int? {
  const [x, y] = point
  const row = grid.at(y) ?? return null
  return row.at(x)
}

export fn main() {
  const grid: Grid = [[1, 2], [3, 4]]
  print(at(grid, [1, 0]))
  print(at(grid, [5, 5]))
}
```

```text
2
null
```

## Exercises

1. Model a `Song` with a title, an artist, a length in seconds and optional lyrics. Write
   `playlistLength(songs: Song[]): string` that gives the total as `m:ss`.
2. Write `merge(base: Theme, custom: Theme): Theme` where a field of `custom` that is `null`
   falls back to `base`.
3. Using the `Folder` type, write `find(folder: Folder, file: string): string?` that gives
   the path of the first file with that name.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
type Song = { title: string, artist: string, seconds: int, lyrics?: string }

type Theme = { color?: string, font?: string }

type Folder = { name: string, files: string[] = [], folders: Folder[] = [] }

fn playlistLength(songs: Song[]): string {
  const total = songs.reduce((sum, song) => sum + song.seconds, 0)
  return `${total.div(60)}:${string(total % 60).padStart(2, "0")}`
}

fn merge(base: Theme, custom: Theme): Theme {
  return { color: custom.color ?? base.color, font: custom.font ?? base.font }
}

fn find(folder: Folder, file: string): string? {
  if (folder.files.includes(file)) {
    return `${folder.name}/${file}`
  }
  for (const inner of folder.folders) {
    const path = find(inner, file) ?? continue
    return `${folder.name}/${path}`
  }
  return null
}

export fn main() {
  print(
    playlistLength([
      { title: "A", artist: "X", seconds: 185 },
      { title: "B", artist: "Y", seconds: 241 },
    ]),
  )
  print(merge({ color: "blue", font: "Inter" }, { color: "red" }))
  const root: Folder = { name: "app", folders: [{ name: "src", files: ["main.cn"] }] }
  print(find(root, "main.cn"))
}
```

```text
7:06
{ color: "red", font: "Inter" }
app/src/main.cn
```

</details>

---

[Previous: Functions and lambdas](06-functions-and-lambdas.md) · [Contents](README.md) · [Next: Enums and match](08-enums-and-match.md)
