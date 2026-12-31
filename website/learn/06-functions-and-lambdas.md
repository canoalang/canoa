# 6. Functions and lambdas

A function has a name, parameters with types and a result type. A lambda is a function
without a name that you can pass around as a value.

## Contents

- [Functions](#functions)
- [Defaults and optional parameters](#defaults-and-optional-parameters)
- [Options records](#options-records)
- [Rest parameters](#rest-parameters)
- [Parameters that change the caller](#parameters-that-change-the-caller)
- [More than one result](#more-than-one-result)
- [Recursion](#recursion)
- [Lambdas](#lambdas)
- [Functions that take functions](#functions-that-take-functions)
- [Functions that return functions](#functions-that-return-functions)
- [Closures](#closures)
- [Functions in records, arrays and maps](#functions-in-records-arrays-and-maps)
- [Exercises](#exercises)

## Functions

<!-- test: run -->
```canoa
fn area(width: float, height: float): float {
  return width * height
}

fn greet(name: string) {
  print(`Hello, ${name}`)
}

export fn main() {
  print(area(3, 4.5))
  greet("Ana")
}
```

```text
13.5
Hello, Ana
```

- Every parameter has a type. A function that gives a value writes its result type.
- A function without a result type gives nothing (`void`).
- The body is always a block. `fn double(x: int): int => x * 2` is an error; that short form
  belongs to lambdas.
- With one parameter or one argument on each line, the commas are optional. A line that starts
  with `-`, `(` or `[` is then the next argument. `canoa fmt` writes the commas.
- The order of functions in a file does not matter.

A result type is checked on every path:

<!-- test: error CN2611 -->
```canoa
export fn sign(n: int): string {
  if (n > 0) {
    return "plus"
  } else if (n < 0) {
    return "minus"
  }
}
```

## Defaults and optional parameters

A parameter with a default can be left out. `name?: T` means "a `T?` that is `null` when it
is left out".

<!-- test: run -->
```canoa
fn badge(name: string, role: string = "member", note?: string): string {
  const text = `${name} (${role})`
  return note == null ? text : `${text}: ${note}`
}

export fn main() {
  print(badge("Ana"))
  print(badge("Bia", "admin"))
  print(badge("Caio", "admin", "on call"))
}
```

```text
Ana (member)
Bia (admin)
Caio (admin): on call
```

Defaults stand after the parameters without one. There are no named arguments and no
overloads.

## Options records

When a function has several choices, take one record with defaults. The call then names each
choice, and a new option later breaks no call.

<!-- test: run -->
```canoa
type FormatOptions = { width: int = 0, fill: string = " ", right: bool = false }

fn format(text: string, options: FormatOptions = {}): string {
  return options.right
    ? text.padStart(options.width, options.fill)
    : text.padEnd(options.width, options.fill)
}

export fn main() {
  print(`[${format("a")}]`)
  print(`[${format("a", { width: 4 })}]`)
  print(`[${format("7", { width: 3, fill: "0", right: true })}]`)
}
```

```text
[a]
[a   ]
[007]
```

## Rest parameters

The last parameter can collect any number of arguments in an array. Spread an array to pass
its elements, alone or between other arguments: `longest("bow", ...parts, "keel")`.

<!-- test: run -->
```canoa
fn longest(...words: string[]): string {
  let best = ""
  for (const word of words) {
    if (word.count() > best.count()) {
      best = word
    }
  }
  return best
}

export fn main() {
  print(longest("bow", "stern", "keel"))
  const parts = ["gunwale", "yoke"]
  print(longest(...parts))
  print(longest("thwart", ...parts))
}
```

```text
stern
gunwale
gunwale
```

Arguments run from left to right, and each one is finished before the next one starts. That holds
for the arguments that the array collects too:

<!-- test: run -->
```canoa
fn tag(name: string, ...children: string[]): string {
  print(`${name}: ${children.length}`)
  return `<${name}>${children.join("")}</${name}>`
}

export fn main() {
  print(tag("tr", tag("td", "a"), tag("td", tag("b", "c"))))
}
```

```text
td: 1
b: 1
td: 1
tr: 2
<tr><td>a</td><td><b>c</b></td></tr>
```

## Parameters that change the caller

A parameter marked `&` changes the variable of the caller, and the call marks it too.
[Chapter 2](02-values-and-variables.md#changing-a-value-of-the-caller) shows the rule.

<!-- test: run -->
```canoa
type Stats = { count: int = 0, sum: float = 0 }

fn record(&stats: Stats, value: float) {
  stats.count++
  stats.sum += value
}

export fn main() {
  let stats: Stats = {}
  for (const value of [2.0, 4.5, 1.5]) {
    record(&stats, value)
  }
  print(stats)
  print((stats.sum / stats.count).toFixed(3))
}
```

```text
{ count: 3, sum: 8 }
2.667
```

Prefer a function that returns a value. Use `&` when the change is the point of the
function, or when the value is large and is updated many times.

## More than one result

Return a tuple for two or three values that belong together for a moment. Return a record
when the parts need names.

<!-- test: run -->
```canoa
type Summary = { min: int, max: int, mean: float }

fn divide(a: int, b: int): [int, int] {
  return [a.div(b), a % b]
}

fn summarize(xs: int[]): Summary? {
  const min = xs.min() ?? return null
  const max = xs.max() ?? return null
  const sum = xs.reduce((total, x) => total + x, 0)
  return { min, max, mean: sum / xs.length }
}

export fn main() {
  const [quotient, rest] = divide(17, 5)
  print(`${quotient} rest ${rest}`)
  print(summarize([4, 9, 2]))
  print(summarize([]))
}
```

```text
3 rest 2
{ min: 2, max: 9, mean: 5 }
null
```

## Recursion

A function can call itself, and two functions can call each other.

<!-- test: run -->
```canoa
fn factorial(n: int): int {
  return n <= 1 ? 1 : n * factorial(n - 1)
}

fn permutations(items: string[]): string[][] {
  if (items.length <= 1) {
    return [items]
  }
  let all: string[][] = []
  for (const [i, item] of items.entries()) {
    const rest = items.filter((_, j) => j != i)
    for (const tail of permutations(rest)) {
      all.push([item, ...tail])
    }
  }
  return all
}

export fn main() {
  print(factorial(10))
  for (const p of permutations(["a", "b", "c"])) {
    print(p.join(""))
  }
}
```

```text
3628800
abc
acb
bac
bca
cab
cba
```

The depth is limited by the stack of the target. Use a loop with your own list for data that
may be thousands of levels deep.

## Lambdas

A lambda is `(x) => expression` or `(x) => { statements }`. The parentheses are always
written.

<!-- test: run -->
```canoa
export fn main() {
  const xs = [1, 2, 3, 4]
  print(xs.map((x) => x * x))
  print(xs.filter((x) => x % 2 == 0))
  print(
    xs.map((x) => {
      const half = x / 2
      return `${x}/2 = ${half}`
    }),
  )
  const isBig = (n: int) => n > 2
  print(xs.filter(isBig))
  print(xs.map((x, i) => x * i))
}
```

```text
[1, 4, 9, 16]
[2, 4]
["1/2 = 0.5", "2/2 = 1", "3/2 = 1.5", "4/2 = 2"]
[3, 4]
[0, 2, 6, 12]
```

- A lambda takes its parameter types from the place where it stands. When nothing gives
  them, as for `isBig`, write them.
- The function you pass may take fewer arguments than it gets: `map` gives the element and
  its index, and most lambdas ignore the index.
- To return a record, put it in parentheses: `(name) => ({ name })`. Without them, `{` starts
  a block.

<!-- test: run -->
```canoa
type User = { name: string, id: int }

export fn main() {
  const users: User[] = ["Ana", "Bia"].map((name, i) => ({ name, id: i + 1 }))
  print(users)
  print(users.map((user) => ({ ...user, id: user.id * 100 })))
}
```

```text
[{ name: "Ana", id: 1 }, { name: "Bia", id: 2 }]
[{ name: "Ana", id: 100 }, { name: "Bia", id: 200 }]
```

A named function is a value too:

<!-- test: run -->
```canoa
fn shout(text: string): string {
  return `${text.toUpperCase()}!`
}

export fn main() {
  print(["hey", "stop"].map(shout))
  print([2.4, 2.6].map(Math.round))
  print(["1", "x"].map(int.parse))
}
```

```text
["HEY!", "STOP!"]
[2, 3]
[1, null]
```

## Functions that take functions

The type of a function is `(name: Type) => Result`. The names are documentation.

<!-- test: run -->
```canoa
fn repeat(times: int, action: (turn: int) => void) {
  for (const turn of 0..<times) {
    action(turn)
  }
}

fn compose(f: (x: int) => int, g: (x: int) => int): (x: int) => int {
  return (x) => g(f(x))
}

export fn main() {
  repeat(3, (turn) => print(`turn ${turn}`))
  const addThenDouble = compose((x) => x + 1, (x) => x * 2)
  print(addThenDouble(5))
}
```

```text
turn 0
turn 1
turn 2
12
```

A function type gets a name with `type`:

<!-- test: run -->
```canoa
type Rule = (value: int) => string?

fn validate(value: int, rules: Rule[]): string[] {
  let problems: string[] = []
  for (const rule of rules) {
    problems.push(rule(value) ?? continue)
  }
  return problems
}

fn atLeast(min: int): Rule {
  return (value) => value < min ? `${value} is less than ${min}` : null
}

fn even(value: int): string? {
  return value % 2 == 0 ? null : `${value} is odd`
}

export fn main() {
  print(validate(7, [atLeast(10), even]))
  print(validate(12, [atLeast(10), even]))
}
```

```text
["7 is less than 10", "7 is odd"]
[]
```

## Functions that return functions

<!-- test: run -->
```canoa
fn multiplier(factor: float): (x: float) => float {
  return (x) => x * factor
}

export fn main() {
  const toMiles = multiplier(0.621371)
  const toKilos = multiplier(0.453592)
  print(toMiles(42).toFixed(2))
  print(toKilos(150).toFixed(2))
}
```

```text
26.10
68.04
```

## Closures

A lambda uses the variables around it. When it changes a `let`, the lambda and the code
around it share that variable. This is one of the two places in Canoa with shared state;
the other is a `let` at the top of a module. [Chapter 21](21-state-and-closures.md) is about
both.

<!-- test: run -->
```canoa
fn counter(start: int): () => int {
  let n = start
  return () => {
    n++
    return n
  }
}

export fn main() {
  const next = counter(10)
  const other = counter(0)
  print(next())
  print(next())
  print(other())

  let total = 0
  const add = (n: int) => {
    total += n
  }
  add(5)
  add(7)
  print(total)
}
```

```text
11
12
1
12
```

Each call of `counter` makes a new `n`, so the two counters are independent.

## Functions in records, arrays and maps

A function value goes wherever another value goes.

<!-- test: run -->
```canoa
type Command = { name: string, help: string, run: (args: string[]) => string }

fn dispatch(commands: Command[], line: string): string {
  const words = line.split(" ")
  const command = commands.find((c) => c.name == words[0]) ?? return `unknown command: ${words[0]}`
  return command.run(words.slice(1))
}

export fn main() {
  const commands: Command[] = [
    { name: "echo", help: "print the arguments", run: (args) => args.join(" ") },
    { name: "count", help: "count the arguments", run: (args) => string(args.length) },
  ]
  print(dispatch(commands, "echo a b"))
  print(dispatch(commands, "count a b c"))
  print(dispatch(commands, "fly"))
}
```

```text
a b
3
unknown command: fly
```

## Exercises

1. Write `pipeline(value: int, steps: ((x: int) => int)[]): int`, which applies each step in
   order.
2. Write `memoFib(): (n: int) => int`: a function that returns a Fibonacci function which
   remembers its results in a `Map`.
3. Write `debounceCount(limit: int): () => bool`: a function whose result is true only on
   every `limit`-th call.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn pipeline(value: int, steps: ((x: int) => int)[]): int {
  return steps.reduce((current, step) => step(current), value)
}

fn memoFib(): (n: int) => int {
  let known = Map<int, int>()
  return (n) => {
    let a = 0
    let b = 1
    for (const i of 0..<n) {
      const next = known.get(i) ?? a + b
      known.set(i, next)
      a = b
      b = next
    }
    return a
  }
}

fn debounceCount(limit: int): () => bool {
  let calls = 0
  return () => {
    calls++
    return calls % limit == 0
  }
}

export fn main() {
  print(pipeline(3, [(x) => x + 1, (x) => x * 10]))
  const fib = memoFib()
  print(fib(50))
  const third = debounceCount(3)
  print([third(), third(), third(), third()])
}
```

```text
40
12586269025
[false, false, true, false]
```

</details>

---

[Previous: Control flow](05-control-flow.md) · [Contents](README.md) · [Next: Records and tuples](07-records-and-tuples.md)
