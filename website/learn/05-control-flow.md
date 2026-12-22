# 5. Control flow

Canoa has `if`, `while`, `for ... of` and `match`. This chapter covers the first three;
`match` has [a chapter with enums](08-enums-and-match.md).

## Contents

- [if and else](#if-and-else)
- [Conditions are bool](#conditions-are-bool)
- [The conditional expression](#the-conditional-expression)
- [while](#while)
- [for over a list](#for-over-a-list)
- [for over a range](#for-over-a-range)
- [for with an index](#for-with-an-index)
- [Changing elements in a loop](#changing-elements-in-a-loop)
- [break, continue and labels](#break-continue-and-labels)
- [Early return](#early-return)
- [Loops and copies](#loops-and-copies)
- [Exercises](#exercises)

## if and else

<!-- test: run -->
```canoa
fn grade(score: int): string {
  if (score >= 90) {
    return "A"
  } else if (score >= 75) {
    return "B"
  } else {
    return "C"
  }
}

export fn main() {
  print(grade(95))
  print(grade(80))
  print(grade(10))
}
```

```text
A
B
C
```

The parentheses and the braces are always written. `if (x) return` on one line is an error
with a fix that adds the braces.

## Conditions are bool

A condition is a `bool`. A number, a text or an optional is not true or false on its own,
so you write the question that you mean:

| TypeScript habit | Canoa |
| --- | --- |
| `if (user)` | `if (user != null)` |
| `if (name)` | `if (!name.isEmpty)` |
| `if (items.length)` | `if (items.length > 0)` |
| `if (!count)` | `if (count == 0)` |

<!-- test: error CN2325 -->
```canoa
export fn main() {
  const items = [1, 2]
  if (items.length) {
    print("some")
  }
}
```

`&&` and `||` take two `bool`s and give a `bool`. They stop as soon as the answer is
known, so the right side of `&&` may rely on the left side:

<!-- test: run -->
```canoa
fn startsWithZero(xs: int[]): bool {
  return xs.length > 0 && xs[0] == 0
}

export fn main() {
  print(startsWithZero([0, 1]))
  print(startsWithZero([]))
}
```

```text
true
false
```

For a default value use `??`, not `||`: `name ?? "guest"`
([chapter 9](09-optionals.md)).

## The conditional expression

<!-- test: run -->
```canoa
export fn main() {
  for (const n of [0, 1, 2]) {
    const word = n == 1 ? "file" : "files"
    print(`${n} ${word}`)
  }
}
```

```text
0 files
1 file
2 files
```

For more than two cases, `match` reads better than nested `? :`.

## while

<!-- test: run -->
```canoa
fn collatz(start: int): int {
  let n = start
  let steps = 0
  while (n != 1) {
    n = n % 2 == 0 ? n.div(2) : 3 * n + 1
    steps++
  }
  return steps
}

export fn main() {
  print(collatz(27))
}
```

```text
111
```

There is no `do ... while`. Use `while (true)` with a `break`:

<!-- test: run -->
```canoa
export fn main() {
  let n = 1
  while (true) {
    n *= 3
    if (n > 100) {
      break
    }
  }
  print(n)
}
```

```text
243
```

## for over a list

`for (const x of xs)` visits each element of an array, each character of a string, each
value of a set, or each pair of a map.

<!-- test: run -->
```canoa
export fn main() {
  for (const name of ["Ana", "Bia"]) {
    print(name)
  }
  for (const c of "hi") {
    print(c)
  }
  for (const [country, code] of Map([["Brazil", 55], ["Portugal", 351]])) {
    print(`${country}: +${code}`)
  }
  for (const tag of Set(["a", "b", "a"])) {
    print(tag)
  }
}
```

```text
Ana
Bia
h
i
Brazil: +55
Portugal: +351
a
b
```

The head can take the element apart, with a tuple pattern or a record pattern:

<!-- test: run -->
```canoa
type User = { name: string, admin: bool = false }

export fn main() {
  const users: User[] = [{ name: "Ana", admin: true }, { name: "Bia" }]
  for (const { name, admin } of users) {
    print(admin ? `${name} (admin)` : name)
  }
}
```

```text
Ana (admin)
Bia
```

## for over a range

There is no `for (let i = 0; i < n; i++)`. A range says the same thing, and the counter
cannot be changed by accident.

<!-- test: run -->
```canoa
export fn main() {
  for (const i of 0..<3) {
    print(i)
  }
  for (const i of 1..=3) {
    print(i * i)
  }
  for (const i of (0..=10).step(5)) {
    print(i)
  }
  for (const i of (0..<3).reversed()) {
    print(i)
  }
}
```

```text
0
1
2
1
4
9
0
5
10
2
1
0
```

- `a..<b` stops before `b`. `a..=b` includes `b`.
- A range whose start is after its end is empty: the loop runs no time.
- `step(n)` needs a positive `n`. Use `reversed()` to count down.

A multiplication table, with one loop inside another:

<!-- test: run -->
```canoa
export fn main() {
  for (const row of 1..=4) {
    let line = ""
    for (const column of 1..=4) {
      line += string(row * column).padStart(4)
    }
    print(line)
  }
}
```

```text
   1   2   3   4
   2   4   6   8
   3   6   9  12
   4   8  12  16
```

## for with an index

`entries()` gives pairs of index and element:

<!-- test: run -->
```canoa
export fn main() {
  const steps = ["push off", "paddle", "land"]
  for (const [i, step] of steps.entries()) {
    print(`${i + 1}. ${step}`)
  }
}
```

```text
1. push off
2. paddle
3. land
```

This costs no list of pairs: the compiler prints a counting loop.

## Changing elements in a loop

In `for (const x of xs)`, `x` is a read-only view of the element. To change the elements,
mark the name with `&`:

<!-- test: run -->
```canoa
type Product = { name: string, cents: int }

export fn main() {
  let products: Product[] = [{ name: "rope", cents: 900 }, { name: "vest", cents: 11900 }]
  for (&product of products) {
    product.cents = (product.cents * 9).div(10)
  }
  print(products)
}
```

```text
[{ name: "rope", cents: 810 }, { name: "vest", cents: 10710 }]
```

## break, continue and labels

`break` leaves the loop. `continue` goes to the next turn. A label says which loop you
mean:

<!-- test: run -->
```canoa
fn find(grid: int[][], wanted: int): [int, int]? {
  let found: [int, int]? = null
  rows: for (const [y, row] of grid.entries()) {
    for (const [x, cell] of row.entries()) {
      if (cell < 0) {
        continue rows
      }
      if (cell == wanted) {
        found = [x, y]
        break rows
      }
    }
  }
  return found
}

export fn main() {
  const grid = [[1, 2, 3], [-1, 5, 6], [7, 5, 9]]
  print(find(grid, 5))
  print(find(grid, 6))
}
```

```text
[1, 2]
null
```

The second search gives `null`: the row that starts with `-1` is skipped, and no other row
has a 6. In real code, `return [x, y]` inside the loop is simpler than a label.

## Early return

Handle the unusual cases first and leave. The main path then stays at one level:

<!-- test: run -->
```canoa
type Order = { items: string[], coupon?: string }

fn discount(order: Order): int {
  if (order.items.length == 0) {
    return 0
  }
  const coupon = order.coupon ?? return 0
  if (!coupon.startsWith("CANOA")) {
    return 0
  }
  return int.parse(coupon.slice(5)) ?? 0
}

export fn main() {
  print(discount({ items: ["rope"], coupon: "CANOA15" }))
  print(discount({ items: ["rope"], coupon: "OTHER15" }))
  print(discount({ items: ["rope"] }))
}
```

```text
15
0
0
```

`?? return 0` is the short form for "leave when there is no value".

## Loops and copies

A loop reads the list as it was when the loop started. Adding to the list inside the loop
does not make the loop longer:

<!-- test: run -->
```canoa
export fn main() {
  let queue = [1, 2, 3]
  for (const n of queue) {
    if (n < 3) {
      queue.push(n * 10)
    }
  }
  print(queue)
}
```

```text
[1, 2, 3, 10, 20]
```

When the loop should follow a list that grows, such as a work queue, use `while`:

<!-- test: run -->
```canoa
export fn main() {
  let queue = [8]
  let seen: int[] = []
  while (queue.length > 0) {
    const n = queue.pop() ?? break
    seen.push(n)
    if (n > 1) {
      queue.push(n.div(2))
    }
  }
  print(seen)
}
```

```text
[8, 4, 2, 1]
```

## Exercises

1. FizzBuzz: print the numbers from 1 to 15, with `Fizz` for multiples of 3, `Buzz` for
   multiples of 5 and `FizzBuzz` for both.
2. Print a triangle of `*` with 4 rows, the widest at the bottom, centered.
3. Write `firstRepeated(xs: int[]): int?`, the first number that appears a second time.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn fizz(n: int): string {
  return match ([n % 3, n % 5]) {
    [0, 0] => "FizzBuzz",
    [0, _] => "Fizz",
    [_, 0] => "Buzz",
    _ => string(n),
  }
}

fn firstRepeated(xs: int[]): int? {
  let seen: Set<int> = Set()
  for (const x of xs) {
    if (seen.has(x)) {
      return x
    }
    seen.add(x)
  }
  return null
}

export fn main() {
  let line: string[] = []
  for (const n of 1..=15) {
    line.push(fizz(n))
  }
  print(line.join(" "))
  for (const row of 0..<4) {
    print(" ".repeat(3 - row) + "*".repeat(2 * row + 1))
  }
  print(firstRepeated([3, 1, 4, 1, 5]))
}
```

```text
1 2 Fizz 4 Buzz Fizz 7 8 Fizz Buzz 11 Fizz 13 14 FizzBuzz
   *
  ***
 *****
*******
1
```

</details>

---

[Previous: Text](04-text.md) · [Contents](README.md) · [Next: Functions and lambdas](06-functions-and-lambdas.md)
