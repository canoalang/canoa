# 10. Arrays

An array holds any number of values of one type, in order. `int[]` is an array of whole
numbers, `string[][]` an array of arrays of strings.

## Contents

- [Make an array](#make-an-array)
- [Read elements](#read-elements)
- [Loop](#loop)
- [Add and remove](#add-and-remove)
- [Change elements](#change-elements)
- [Transform: map, filter, flatMap](#transform-map-filter-flatmap)
- [Combine: reduce, min, max, join](#combine-reduce-min-max-join)
- [Search](#search)
- [Sort](#sort)
- [Slice, join and reverse](#slice-join-and-reverse)
- [Grids](#grids)
- [Arrays are values](#arrays-are-values)
- [Loops or methods?](#loops-or-methods)
- [Reference](#reference)
- [Exercises](#exercises)

## Make an array

<!-- test: run -->
```canoa
export fn main() {
  const primes = [2, 3, 5, 7]
  const empty: string[] = []
  const zeros = Array.filled(3, 0)
  const mixed = [1, 2.5]
  const more = [...primes, 11, ...zeros]
  print(primes)
  print(empty)
  print(mixed)
  print(more)
  print(more.length)
}
```

```text
[2, 3, 5, 7]
[]
[1, 2.5]
[2, 3, 5, 7, 11, 0, 0, 0]
8
```

- All elements have one type. `[1, 2.5]` is a `float[]`, because an `int` fits a `float`.
- `[]` alone says nothing about its elements, so write the type.
- With one element on each line, the commas are optional. `canoa fmt` writes them.
- A literal with different types, `["Ana", 31]`, is a [tuple](07-records-and-tuples.md#tuples).

To build an array from numbers, push in a loop or map over a filled array:

<!-- test: run -->
```canoa
export fn main() {
  const squares = Array.filled(5, 0).map((_, i) => i * i)
  print(squares)
  let evens: int[] = []
  for (const i of (0..<10).step(2)) {
    evens.push(i)
  }
  print(evens)
}
```

```text
[0, 1, 4, 9, 16]
[0, 2, 4, 6, 8]
```

## Read elements

`xs[i]` is for a position that must exist. A wrong position is a bug, so it traps. `xs.at(i)`
gives an optional.

<!-- test: run -->
```canoa
export fn main() {
  const xs = ["a", "b", "c"]
  print(xs[0])
  print(xs.at(9))
  print(xs.at(9) ?? "none")
  print(xs.at(-1))
  print(xs.first())
  print(xs.last())
  print(xs.length)
  print(xs[xs.length - 1])
}
```

```text
a
null
none
c
a
c
3
c
```

<!-- test: run 70 -->
```canoa
export fn main() {
  const xs = ["a", "b", "c"]
  print(xs.length)
  print(xs[3])
}
```

```text
3
```

The program stops with `canoa: trap: index out of range`.

A negative position is out of range too: `xs[-1]` always traps. In `xs.at(i)` it counts from the
end, so `xs.at(-1)` is the last element, as `xs.last()` is.

## Loop

<!-- test: run -->
```canoa
export fn main() {
  const names = ["Ana", "Bob", "Eva"]
  for (const name of names) {
    print(name)
  }
  for (const [i, name] of names.entries()) {
    print(`${i + 1}. ${name}`)
  }
  for (const i of (0..<names.length).reversed()) {
    print(names[i])
  }
}
```

```text
Ana
Bob
Eva
1. Ana
2. Bob
3. Eva
Eva
Bob
Ana
```

The loop goes over the array as it was at the start. Changing the array inside the loop does
not change the rounds:

<!-- test: run -->
```canoa
export fn main() {
  let queue = [1, 2]
  for (const n of queue) {
    queue.push(n * 10)
  }
  print(queue)
}
```

```text
[1, 2, 10, 20]
```

To work until a queue is empty, use `while`:

<!-- test: run -->
```canoa
export fn main() {
  let queue = [3]
  let done: int[] = []
  while (true) {
    const n = queue.shift() ?? break
    done.push(n)
    if (n > 0) {
      queue.push(n - 1)
    }
  }
  print(done)
}
```

```text
[3, 2, 1, 0]
```

## Add and remove

<!-- test: run -->
```canoa
export fn main() {
  let xs = [1, 2, 3]
  xs.push(4)
  xs.push(5, 6)
  xs.unshift(0)
  print(xs)
  print(xs.pop())
  print(xs.shift())
  print(xs)
  const removed = xs.splice(1, 2)
  print(removed)
  print(xs)
  _ = xs.splice(1, 0, 20, 30)
  print(xs)
  xs.clear()
  print(xs)
}
```

```text
[0, 1, 2, 3, 4, 5, 6]
6
0
[1, 2, 3, 4, 5]
[2, 3]
[1, 4, 5]
[1, 20, 30, 4, 5]
[]
```

- `pop` and `shift` give `null` for an empty array.
- `splice(start, count, ...items)` removes `count` elements at `start`, puts `items` there,
  and gives the removed ones. Drop a result that you do not need with `_ =`.
- `push` and `pop` work at the end and cost the same for any length. `unshift` and `shift`
  move every element.

To remove by value, filter, or find the position first:

<!-- test: run -->
```canoa
fn remove(&xs: string[], value: string): bool {
  const i = xs.indexOf(value) ?? return false
  _ = xs.splice(i, 1)
  return true
}

export fn main() {
  let tags = ["web", "api", "web"]
  print(remove(&tags, "web"))
  print(tags)
  tags = tags.filter((tag) => tag != "api")
  print(tags)
}
```

```text
true
["api", "web"]
["web"]
```

## Change elements

An element of a `let` array is a place. You can assign to it, to its fields, and call
methods that change it:

<!-- test: run -->
```canoa
type Item = { name: string, count: int = 0 }

export fn main() {
  let items: Item[] = [{ name: "rope" }, { name: "paddle", count: 2 }]
  items[0].count += 5
  items[1] = { name: "map", count: 1 }
  print(items)
  for (&item of items) {
    item.count *= 10
  }
  print(items)
  items.swap(0, 1)
  print(items.map((item) => item.name))
}
```

```text
[{ name: "rope", count: 5 }, { name: "map", count: 1 }]
[{ name: "rope", count: 50 }, { name: "map", count: 10 }]
["map", "rope"]
```

`for (&item of items)` gives each element itself. Without the `&`, `item` is a read-only
name for the element. Copying an element to a variable and changing the copy leaves the
array as it was; the compiler warns about it ([CN3103](../errors/CN3103.md)).

## Transform: map, filter, flatMap

These give a new array and leave the old one alone.

<!-- test: run -->
```canoa
type Todo = { title: string, done: bool, tags: string[] = [] }

export fn main() {
  const todos: Todo[] = [
    { title: "plan", done: true, tags: ["home"] },
    { title: "pack", done: false, tags: ["home", "trip"] },
    { title: "go", done: false },
  ]
  print(todos.filter((todo) => !todo.done).map((todo) => todo.title))
  print(todos.map((todo, i) => `${i + 1}. ${todo.title}`))
  print(todos.flatMap((todo) => todo.tags))
}
```

```text
["pack", "go"]
["1. plan", "2. pack", "3. go"]
["home", "home", "trip"]
```

- `map` gives one result for each element.
- `filter` keeps the elements whose test is true.
- `flatMap` gives any number of results for each element, joined in one array.
- Each function may take a second parameter, the index.

## Combine: reduce, min, max, join

<!-- test: run -->
```canoa
export fn main() {
  const xs = [4, 8, 15, 16]
  print(xs.reduce((sum, x) => sum + x, 0))
  print(xs.min())
  print(xs.max() ?? 0)
  print(xs.count((x) => x > 5))
  print(xs.some((x) => x > 15))
  print(xs.every((x) => x > 15))
  print(xs.join(" + "))
  const average = float(xs.reduce((sum, x) => sum + x, 0)) / float(xs.length)
  print(average)
}
```

```text
43
4
16
3
true
false
4 + 8 + 15 + 16
10.75
```

`reduce` always takes the start value, and that value decides the type of the result. It can
build anything, but a loop is easier to read when the result is a collection:

<!-- test: run -->
```canoa
fn running(xs: int[]): int[] {
  let out: int[] = []
  let sum = 0
  for (const x of xs) {
    sum += x
    out.push(sum)
  }
  return out
}

export fn main() {
  print(running([1, 2, 3, 4]))
}
```

```text
[1, 3, 6, 10]
```

## Search

<!-- test: run -->
```canoa
type User = { id: int, name: string }

export fn main() {
  const users: User[] = [{ id: 7, name: "Ana" }, { id: 9, name: "Bob" }, { id: 12, name: "Ana" }]
  print(users.find((user) => user.id == 9)?.name)
  print(users.findIndex((user) => user.name == "Ana"))
  print(users.findLastIndex((user) => user.name == "Ana"))
  print(users.find((user) => user.id == 1))
  const letters = ["x", "y", "x"]
  print(letters.includes("y"))
  print(letters.indexOf("x"))
  print(letters.lastIndexOf("x"))
  print(letters.indexOf("z"))
}
```

```text
Bob
0
2
null
true
0
2
null
```

A search gives `null` when nothing matches, never `-1`. So test the result with `?? return`
or `!= null`, or ask the direct question with `includes` and `some`.

Each search reads the array from the start. For many lookups by a key, build a
[map](11-maps-and-sets.md) once.

## Sort

<!-- test: run -->
```canoa
type User = { name: string, age: int }

export fn main() {
  let xs = [10, 9, 1]
  xs.sort()
  print(xs)
  xs.sort((a, b) => b - a)
  print(xs)
  let users: User[] = [{ name: "Bob", age: 40 }, { name: "Ana", age: 31 }, { name: "Eva", age: 31 }]
  users.sortBy((user) => user.age)
  print(users.map((user) => user.name))
  const byName = users.toSorted((a, b) => compare(a.name, b.name))
  print(byName.map((user) => user.name))
  print(["b", "B", "a"].toSorted())
}
```

```text
[1, 9, 10]
[10, 9, 1]
["Ana", "Eva", "Bob"]
["Ana", "Bob", "Eva"]
["B", "a", "b"]
```

- `sort` changes the array; `toSorted` gives a new one.
- With no argument the order is ascending, by value. Numbers sort as numbers.
- `sortBy(key)` sorts by a number, a string or another value with an order.
- A comparator returns a negative number when `a` comes first, a positive one when `b` does,
  and zero for a tie. `compare(a, b)` does that for any value with an order.
- The sort is stable: elements that tie keep their order.

To sort by two keys, compare the second when the first ties:

<!-- test: run -->
```canoa
type User = { name: string, age: int }

fn order(a: User, b: User): int {
  const byAge = compare(b.age, a.age)
  return byAge != 0 ? byAge : compare(a.name, b.name)
}

export fn main() {
  let users: User[] = [{ name: "Eva", age: 31 }, { name: "Bob", age: 40 }, { name: "Ana", age: 31 }]
  users.sort(order)
  for (const user of users) {
    print(`${user.age} ${user.name}`)
  }
}
```

```text
40 Bob
31 Ana
31 Eva
```

## Slice, join and reverse

<!-- test: run -->
```canoa
export fn main() {
  const xs = [1, 2, 3, 4, 5]
  print(xs.slice(1, 3))
  print(xs.slice(3))
  print(xs.slice(0, 100))
  print(xs.toReversed())
  print(xs.concat([6], [7, 8]))
  print([...xs.slice(0, 2), 99, ...xs.slice(2)])
}
```

```text
[2, 3]
[4, 5]
[1, 2, 3, 4, 5]
[5, 4, 3, 2, 1]
[1, 2, 3, 4, 5, 6, 7, 8]
[1, 2, 99, 3, 4, 5]
```

`slice(start, end)` leaves out `end`, and never traps. A small helper cuts an array in
pieces:

<!-- test: run -->
```canoa
fn chunks<T>(xs: T[], size: int): T[][] {
  let out: T[][] = []
  for (const start of (0..<xs.length).step(size)) {
    out.push(xs.slice(start, start + size))
  }
  return out
}

export fn main() {
  print(chunks([1, 2, 3, 4, 5], 2))
}
```

```text
[[1, 2], [3, 4], [5]]
```

## Grids

An array of arrays is a grid. Rows first, then columns:

<!-- test: run -->
```canoa
fn show(grid: string[][]) {
  for (const row of grid) {
    print(row.join(" "))
  }
}

fn transpose(grid: int[][]): int[][] {
  const width = grid.first()?.length ?? 0
  return Array.filled(width, 0).map((_, x) => grid.map((row) => row[x]))
}

export fn main() {
  let board = Array.filled(3, Array.filled(3, "."))
  board[1][1] = "X"
  board[0][2] = "O"
  show(board)
  print(transpose([[1, 2, 3], [4, 5, 6]]))
}
```

```text
. . O
. X .
. . .
[[1, 4], [2, 5], [3, 6]]
```

`Array.filled(3, row)` gives three separate rows. Changing one does not change the others,
which is a well-known trap in JavaScript with `Array(3).fill([])`.

For a large grid, one flat array is faster: the cell at column `x` and row `y` is
`cells[y * width + x]`.

<!-- test: run -->
```canoa
type Grid = { width: int, height: int, cells: int[] }

impl Grid {
  fn create(width: int, height: int): Grid {
    return { width, height, cells: Array.filled(width * height, 0) }
  }

  fn get(self, x: int, y: int): int {
    return self.cells[y * self.width + x]
  }

  fn set(&self, x: int, y: int, value: int) {
    self.cells[y * self.width + x] = value
  }
}

export fn main() {
  let grid = Grid.create(4, 2)
  grid.set(3, 1, 7)
  print(grid.get(3, 1))
  print(grid.cells)
}
```

```text
7
[0, 0, 0, 0, 0, 0, 0, 7]
```

## Arrays are values

An array behaves like a number: a new variable is a new array.

<!-- test: run -->
```canoa
fn addZero(xs: int[]): int[] {
  return [...xs, 0]
}

fn addZeroTo(&xs: int[]) {
  xs.push(0)
}

export fn main() {
  let a = [1, 2]
  const b = a
  a.push(3)
  print(a)
  print(b)
  print(addZero(a))
  print(a)
  addZeroTo(&a)
  print(a)
  print([1, 2] == [1, 2])
}
```

```text
[1, 2, 3]
[1, 2]
[1, 2, 3, 0]
[1, 2, 3]
[1, 2, 3, 0]
true
```

The compiler removes the copies that nobody can see, so passing a large array to a function
costs nothing ([chapter 20](20-ownership-and-performance.md)). `==` compares the elements.

## Loops or methods?

Both are fast. Choose the one that reads better:

- `map`, `filter`, `some`, `find` say what they do. Use them for one step or two.
- A loop is better when there are several results, an early exit, or a `await` in the body.
- `return` in a lambda leaves the lambda only. To leave the function, use a loop.

## Reference

| Call | Result | Notes |
| --- | --- | --- |
| `xs.length` | `int` | no parentheses |
| `xs[i]` | `T` | traps out of range |
| `xs.at(i)`, `xs.first()`, `xs.last()` | `T?` | a negative `i` counts from the end |
| `xs.push(...v)`, `xs.unshift(...v)` | | at the end, at the start |
| `xs.pop()`, `xs.shift()` | `T?` | from the end, from the start |
| `xs.splice(start, count, ...v)` | `T[]` | the removed elements |
| `xs.clear()`, `xs.swap(i, j)`, `xs.reverse()` | | |
| `xs.map(f)`, `xs.flatMap(f)`, `xs.filter(f)` | a new array | `f(value, index)` |
| `xs.reduce(f, start)` | the type of `start` | `f(acc, value, index)` |
| `xs.forEach(f)` | | |
| `xs.some(f)`, `xs.every(f)`, `xs.count(f)` | `bool`, `bool`, `int` | |
| `xs.find(f)`, `xs.findLast(f)` | `T?` | |
| `xs.findIndex(f)`, `xs.findLastIndex(f)` | `int?` | |
| `xs.includes(v)`, `xs.indexOf(v)`, `xs.lastIndexOf(v)` | `bool`, `int?`, `int?` | by `==` |
| `xs.sort()`, `xs.sort(f)`, `xs.sortBy(key)` | | changes `xs` |
| `xs.toSorted()`, `xs.toSorted(f)`, `xs.toReversed()` | a new array | |
| `xs.slice(start, end)`, `xs.concat(...ys)` | a new array | |
| `xs.min()`, `xs.max()` | `T?` | |
| `xs.join(separator)` | `string` | `","` when left out |
| `xs.entries()` | `[int, T][]` | |
| `Array.filled(n, v)` | `T[]` | |

## Exercises

1. Write `unique(xs: int[]): int[]` that keeps the first of each value.
2. Write `zip(names: string[], ages: int[]): [string, int][]` that stops at the shorter one.
3. Write `binarySearch(xs: int[], wanted: int): int?` for a sorted array.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn unique(xs: int[]): int[] {
  return xs.filter((x, i) => xs.indexOf(x) == i)
}

fn zip(names: string[], ages: int[]): [string, int][] {
  let out: [string, int][] = []
  for (const i of 0..<Math.min(names.length, ages.length)) {
    out.push([names[i], ages[i]])
  }
  return out
}

fn binarySearch(xs: int[], wanted: int): int? {
  let low = 0
  let high = xs.length
  while (low < high) {
    const middle = (low + high).div(2)
    if (xs[middle] == wanted) {
      return middle
    }
    if (xs[middle] < wanted) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return null
}

export fn main() {
  print(unique([3, 1, 3, 2, 1]))
  print(zip(["Ana", "Bob", "Eva"], [31, 40]))
  print(binarySearch([1, 4, 9, 16, 25], 16))
  print(binarySearch([1, 4, 9, 16, 25], 5))
}
```

```text
[3, 1, 2]
[["Ana", 31], ["Bob", 40]]
3
null
```

`unique` reads the array again for each element. The set of
[chapter 11](11-maps-and-sets.md) does it in one pass.

</details>

---

[Previous: Optionals](09-optionals.md) · [Contents](README.md) · [Next: Maps and sets](11-maps-and-sets.md)
