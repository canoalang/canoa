# 11. Maps and sets

A `Map<K, V>` finds a value by its key. A `Set<T>` knows whether a value is in it. Both find
their answer in one step, however large they are, and both keep the order in which you added
things.

## Contents

- [Make a map](#make-a-map)
- [Read a map](#read-a-map)
- [Change a map](#change-a-map)
- [Change a value in place](#change-a-value-in-place)
- [Count](#count)
- [Group](#group)
- [Index records by ID](#index-records-by-id)
- [Loop over a map](#loop-over-a-map)
- [Sort a map](#sort-a-map)
- [Sets](#sets)
- [Union, intersection, difference](#union-intersection-difference)
- [Which types can be keys](#which-types-can-be-keys)
- [Keys made of several parts](#keys-made-of-several-parts)
- [Cache results](#cache-results)
- [Map, record or array?](#map-record-or-array)
- [Reference](#reference)
- [Exercises](#exercises)

## Make a map

<!-- test: run -->
```canoa
export fn main() {
  let ages = Map<string, int>()
  ages.set("Ana", 31)
  ages.set("Bob", 27)
  const prices = Map([["rope", 12.5], ["paddle", 40.0]])
  const none: Map<string, int> = Map()
  print(ages)
  print(prices)
  print(none)
  print(ages.size)
}
```

```text
Map { "Ana": 31, "Bob": 27 }
Map { "rope": 12.5, "paddle": 40 }
Map {}
2
```

An empty map needs its types, either in the call, `Map<string, int>()`, or on the variable.
There is no `new`.

## Read a map

<!-- test: run -->
```canoa
export fn main() {
  const ages = Map([["Ana", 31], ["Bob", 27]])
  print(ages.get("Ana"))
  print(ages.get("Eva"))
  print(ages.get("Eva") ?? 0)
  print(ages.has("Bob"))
  const age = ages.get("Ana")
  if (age != null) {
    print(age + 1)
  }
}
```

```text
31
null
0
true
32
```

`get` gives an optional, because the key may be absent. `ages["Ana"]` is an error that shows
the form with `get`:

<!-- test: error CN2113 -->
```canoa
export fn main() {
  const ages = Map([["Ana", 31]])
  print(ages["Ana"])
}
```

## Change a map

<!-- test: run -->
```canoa
export fn main() {
  let stock = Map([["rope", 2], ["paddle", 4]])
  stock.set("rope", 5)
  stock.set("map", 1)
  print(stock)
  print(stock.delete("paddle"))
  print(stock.delete("anchor"))
  print(stock)
  stock.clear()
  print(stock.size)
}
```

```text
Map { "rope": 5, "paddle": 4, "map": 1 }
true
false
Map { "rope": 5, "map": 1 }
0
```

`set` keeps the position of a key that exists. `delete` says whether the key was there.

## Change a value in place

On a `let` map, `m.get(key)!` is a place: you can assign to it and call methods that change
it. The `!` says that the key exists.

<!-- test: run -->
```canoa
type Player = { score: int = 0, items: string[] = [] }

export fn main() {
  let players = Map<string, Player>()
  players.set("Ana", {})
  players.get("Ana")!.score += 10
  players.get("Ana")!.items.push("rope")
  print(players)
}
```

```text
Map { "Ana": { score: 10, items: ["rope"] } }
```

A copy in a variable is a copy, here as everywhere. `let ana = players.get("Ana")!` followed
by `ana.score += 10` changes `ana` and not the map.

## Count

Read, add one, write:

<!-- test: run -->
```canoa
fn count(words: string[]): Map<string, int> {
  let counts = Map<string, int>()
  for (const word of words) {
    counts.set(word, (counts.get(word) ?? 0) + 1)
  }
  return counts
}

export fn main() {
  const counts = count("the cat and the dog and the bird".split(" "))
  print(counts)
  print(counts.get("the") ?? 0)
}
```

```text
Map { "the": 3, "cat": 1, "and": 2, "dog": 1, "bird": 1 }
3
```

## Group

Make the empty list the first time a key appears, then push:

<!-- test: run -->
```canoa
type Todo = { title: string, day: int }

fn byDay(todos: Todo[]): Map<int, Todo[]> {
  let groups = Map<int, Todo[]>()
  for (const todo of todos) {
    if (!groups.has(todo.day)) {
      groups.set(todo.day, [])
    }
    groups.get(todo.day)!.push(todo)
  }
  return groups
}

export fn main() {
  const todos: Todo[] = [
    { title: "plan", day: 1 },
    { title: "pack", day: 2 },
    { title: "buy rope", day: 1 },
  ]
  for (const [day, list] of byDay(todos)) {
    print(`${day}: ${list.map((todo) => todo.title).join(", ")}`)
  }
}
```

```text
1: plan, buy rope
2: pack
```

The same function for any element and any key is a [generic function](19-generics.md):

<!-- test: run -->
```canoa
fn groupBy<T, K extends Hashable>(xs: T[], key: (x: T) => K): Map<K, T[]> {
  let groups = Map<K, T[]>()
  for (const x of xs) {
    const k = key(x)
    if (!groups.has(k)) {
      groups.set(k, [])
    }
    groups.get(k)!.push(x)
  }
  return groups
}

export fn main() {
  print(groupBy([1, 2, 3, 4, 5], (n) => n % 2 == 0))
  print(groupBy(["ant", "bee", "cat", "apple"], (word) => word.slice(0, 1)))
}
```

```text
Map { false: [1, 3, 5], true: [2, 4] }
Map { "a": ["ant", "apple"], "b": ["bee"], "c": ["cat"] }
```

## Index records by ID

When a program looks records up many times, build a map once instead of calling `find` each
time:

<!-- test: run -->
```canoa
type User = { id: int, name: string }

type Order = { userId: int, total: float }

fn report(users: User[], orders: Order[]): string[] {
  const byId = Map(users.map((user) => [user.id, user]))
  return orders.map((order) => {
    const name = byId.get(order.userId)?.name ?? "unknown"
    return `${name}: ${order.total.toFixed(2)}`
  })
}

export fn main() {
  const users: User[] = [{ id: 1, name: "Ana" }, { id: 2, name: "Bob" }]
  const orders: Order[] = [{ userId: 2, total: 9.5 }, { userId: 3, total: 1 }]
  print(report(users, orders))
}
```

```text
["Bob: 9.50", "unknown: 1.00"]
```

`Map(pairs)` takes an array of `[key, value]` pairs. When a key appears twice, the last pair
wins.

## Loop over a map

<!-- test: run -->
```canoa
export fn main() {
  const ages = Map([["Ana", 31], ["Bob", 27], ["Eva", 45]])
  for (const [name, age] of ages) {
    print(`${name} is ${age}`)
  }
  print(ages.keys())
  print(ages.values())
  print(ages.entries().filter(([_, age]) => age > 30).map(([name, _]) => name))
  print(ages.values().reduce((sum, age) => sum + age, 0))
}
```

```text
Ana is 31
Bob is 27
Eva is 45
["Ana", "Bob", "Eva"]
[31, 27, 45]
["Ana", "Eva"]
103
```

`keys`, `values` and `entries` give arrays, so every method of
[arrays](10-arrays.md) works on them. To turn the result back into a map, use `Map(...)`:

<!-- test: run -->
```canoa
export fn main() {
  const prices = Map([["rope", 10.0], ["paddle", 40.0]])
  const reduced = Map(prices.entries().map(([name, price]) => [name, price * 0.9]))
  print(reduced)
  const swapped = Map(prices.entries().map(([name, price]) => [price.toFixed(0), name]))
  print(swapped.get("40"))
}
```

```text
Map { "rope": 9, "paddle": 36 }
paddle
```

## Sort a map

A map has insertion order. For another order, sort its entries:

<!-- test: run -->
```canoa
export fn main() {
  const counts = Map([["the", 3], ["cat", 1], ["and", 2], ["dog", 1]])
  let entries = counts.entries()
  entries.sort(([wordA, a], [wordB, b]) => a != b ? b - a : compare(wordA, wordB))
  for (const [word, n] of entries.slice(0, 3)) {
    print(`${n} ${word}`)
  }
}
```

```text
3 the
2 and
1 cat
```

## Sets

<!-- test: run -->
```canoa
export fn main() {
  let tags = Set(["web", "api"])
  tags.add("web")
  tags.add("cli")
  print(tags)
  print(tags.size)
  print(tags.has("api"))
  print(tags.delete("api"))
  print(tags.values())
  let seen: Set<int> = Set()
  for (const n of [3, 1, 3, 2, 1]) {
    if (seen.has(n)) {
      print(`${n} again`)
    }
    seen.add(n)
  }
}
```

```text
Set ["web", "api", "cli"]
3
true
true
["web", "cli"]
3 again
1 again
```

`Set(xs).values()` removes the duplicates of an array and keeps the first of each:

<!-- test: run -->
```canoa
export fn main() {
  const words = "a rose is a rose".split(" ")
  print(Set(words).values())
  print(Set(words).size == words.length)
}
```

```text
["a", "rose", "is"]
false
```

## Union, intersection, difference

These are one line each:

<!-- test: run -->
```canoa
fn union(a: Set<string>, b: Set<string>): Set<string> {
  return Set([...a.values(), ...b.values()])
}

fn intersection(a: Set<string>, b: Set<string>): Set<string> {
  return Set(a.values().filter((x) => b.has(x)))
}

fn difference(a: Set<string>, b: Set<string>): Set<string> {
  return Set(a.values().filter((x) => !b.has(x)))
}

export fn main() {
  const mine = Set(["read", "write"])
  const yours = Set(["read", "admin"])
  print(union(mine, yours))
  print(intersection(mine, yours))
  print(difference(mine, yours))
}
```

```text
Set ["read", "write", "admin"]
Set ["read"]
Set ["write"]
```

## Which types can be keys

A key, and an element of a set, has a type with the capability `Hashable`: `bool`, `int`,
the other whole-number types, `char`, `string`, and an enum whose variants carry no data.

<!-- test: run -->
```canoa
enum Suit { Clubs, Diamonds, Hearts, Spades }

export fn main() {
  let count = Map<Suit, int>()
  const cards: Suit[] = [.Hearts, .Clubs, .Hearts]
  for (const card of cards) {
    count.set(card, (count.get(card) ?? 0) + 1)
  }
  print(count)
  print(count.get(.Hearts))
}
```

```text
Map { Hearts: 2, Clubs: 1 }
2
```

A `float` is no key, because `0.1 + 0.2` is not `0.3` and a lookup would surprise you. A
record or a tuple is no key in 0.1:

<!-- test: error CN2501 -->
```canoa
export fn main() {
  const visited = Map<[int, int], bool>()
  print(visited)
}
```

## Keys made of several parts

Turn the parts into one `string` or one `int`:

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

fn key(point: Point): string {
  return `${point.x},${point.y}`
}

fn neighbors({ x, y }: Point): Point[] {
  return [{ x: x + 1, y }, { x: x - 1, y }, { x, y: y + 1 }, { x, y: y - 1 }]
}

fn reachable(steps: int): int {
  const start: Point = { x: 0, y: 0 }
  let seen = Set([key(start)])
  let edge = [start]
  for (const _ of 0..<steps) {
    let next: Point[] = []
    for (const point of edge) {
      for (const other of neighbors(point)) {
        if (!seen.has(key(other))) {
          seen.add(key(other))
          next.push(other)
        }
      }
    }
    edge = next
  }
  return seen.size
}

export fn main() {
  print([0, 1, 2, 3].map(reachable))
}
```

```text
[1, 5, 13, 25]
```

In a hot loop on a grid, an `int` key such as `y * width + x` is faster than a string.

## Cache results

A map remembers what a slow function already computed:

<!-- test: run -->
```canoa
fn paths(x: int, y: int, &cache: Map<string, int>): int {
  if (x == 0 || y == 0) {
    return 1
  }
  const key = `${x},${y}`
  const known = cache.get(key)
  if (known != null) {
    return known
  }
  const result = paths(x - 1, y, &cache) + paths(x, y - 1, &cache)
  cache.set(key, result)
  return result
}

export fn main() {
  let cache = Map<string, int>()
  print(paths(16, 16, &cache))
  print(cache.size)
}
```

```text
601080390
256
```

Without the cache, this call would compute the same results hundreds of millions of times.

## Map, record or array?

| You have | Use |
| --- | --- |
| a fixed list of names known when you write the code | a [record](07-records-and-tuples.md) |
| keys that come from data | a `Map` |
| positions 0, 1, 2, ... | an [array](10-arrays.md) |
| only the question "is it there?" | a `Set` |
| a few variants, each with a fixed value | a `match` on an [enum](08-enums-and-match.md) |

## Reference

| Map | Result |
| --- | --- |
| `Map<K, V>()`, `Map(pairs)` | a map |
| `m.size` | `int` |
| `m.get(k)` | `V?`; `m.get(k)!` is a place on a `let` map |
| `m.has(k)` | `bool` |
| `m.set(k, v)`, `m.clear()` | |
| `m.delete(k)` | `bool` |
| `m.keys()`, `m.values()`, `m.entries()` | `K[]`, `V[]`, `[K, V][]` |
| `m.forEach((value, key) => ...)` | |

| Set | Result |
| --- | --- |
| `Set<T>()`, `Set(values)` | a set |
| `s.size` | `int` |
| `s.has(x)` | `bool` |
| `s.add(x)`, `s.clear()` | |
| `s.delete(x)` | `bool` |
| `s.values()` | `T[]` |
| `s.forEach((value) => ...)` | |

Two maps are equal when they have the same keys with equal values; the order does not count.

## Exercises

1. Write `firstRepeat(text: string): char?` that gives the first character that appears a
   second time.
2. Write `isAnagram(a: string, b: string): bool`.
3. Given `Map<string, string[]>` from a course to its required courses, write
   `order(courses): string[]?` that lists each course after the ones it needs, or `null` when
   two courses need each other.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn firstRepeat(text: string): char? {
  let seen = Set<char>()
  for (const c of text) {
    if (seen.has(c)) {
      return c
    }
    seen.add(c)
  }
  return null
}

fn letters(text: string): Map<char, int> {
  let counts = Map<char, int>()
  for (const c of text) {
    counts.set(c, (counts.get(c) ?? 0) + 1)
  }
  return counts
}

fn isAnagram(a: string, b: string): bool {
  return letters(a) == letters(b)
}

fn order(courses: Map<string, string[]>): string[]? {
  let done: Set<string> = Set()
  while (done.size < courses.size) {
    const ready = courses
      .entries()
      .filter(([course, needs]) => {
        return !done.has(course) && needs.every((need) => done.has(need))
      })
    if (ready.length == 0) {
      return null
    }
    for (const [course, _] of ready) {
      done.add(course)
    }
  }
  return done.values()
}

export fn main() {
  print([firstRepeat("canoa"), firstRepeat("abc")])
  print([isAnagram("listen", "silent"), isAnagram("aab", "abb")])
  let courses = Map<string, string[]>()
  courses.set("rust", ["basics"])
  courses.set("compilers", ["rust", "logic"])
  courses.set("basics", [])
  courses.set("logic", ["basics"])
  print(order(courses))
  courses.set("basics", ["compilers"])
  print(order(courses))
}
```

```text
["a", null]
[true, false]
["basics", "rust", "logic", "compilers"]
null
```

</details>

---

[Previous: Arrays](10-arrays.md) · [Contents](README.md) · [Next: Methods](12-methods.md)
