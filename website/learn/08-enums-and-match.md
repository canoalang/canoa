# 8. Enums and match

An enum is a type with a fixed list of variants. A value is exactly one of them. `match`
looks at a value and picks the code for its case, and the compiler checks that no case is
missing.

Where TypeScript uses a union, `"open" | "done"` or `{ kind: "circle", ... } | ...`, Canoa
uses an enum.

## Contents

- [A list of names](#a-list-of-names)
- [match](#match)
- [Every case, checked](#every-case-checked)
- [Variants that carry data](#variants-that-carry-data)
- [Test one variant with is](#test-one-variant-with-is)
- [Arms with blocks](#arms-with-blocks)
- [Other patterns](#other-patterns)
- [Guards](#guards)
- [Match on two values](#match-on-two-values)
- [Raw values](#raw-values)
- [Enums that contain themselves](#enums-that-contain-themselves)
- [Generic enums](#generic-enums)
- [Values that become a variant](#values-that-become-a-variant)
- [A record literal that lists variants](#a-record-literal-that-lists-variants)
- [State machines](#state-machines)
- [Make wrong states impossible](#make-wrong-states-impossible)
- [Exercises](#exercises)

## A list of names

<!-- test: run -->
```canoa
enum Level { Low, Medium, High }

type Alert = { text: string, level: Level = .Low }

export fn main() {
  const alert: Alert = { text: "strong current", level: .High }
  print(alert)
  print(alert.level == .High)
  print(alert.level > .Medium)
  const levels: Level[] = [.High, .Low]
  print(levels.toSorted())
}
```

```text
{ text: "strong current", level: High }
true
true
[Low, High]
```

- `.High` is short for `Level.High`. The short form works wherever the type is known.
- Variants have the order of the declaration, so `.High > .Medium`, and `sort` works.

Where nothing gives the type, write the full name:

<!-- test: run -->
```canoa
enum Level { Low, Medium, High }

export fn main() {
  const level = Level.Medium
  print(level)
}
```

```text
Medium
```

## match

`match` is an expression: each arm gives a value.

<!-- test: run -->
```canoa
enum Level { Low, Medium, High }

fn color(level: Level): string {
  return match (level) {
    .Low => "green",
    .Medium => "yellow",
    .High => "red",
  }
}

export fn main() {
  print(color(.Medium))
}
```

```text
yellow
```

It is also a statement, when each arm does something:

<!-- test: run -->
```canoa
enum Command { Start, Stop, Status }

fn run(command: Command) {
  match (command) {
    .Start => print("starting"),
    .Stop => print("stopping"),
    .Status => {
      print("status:")
      print("  all good")
    }
  }
}

export fn main() {
  run(.Start)
  run(.Status)
}
```

```text
starting
status:
  all good
```

An arm that is an expression ends with a comma. An arm that is a block has none. No arm
falls through into the next one.

## Every case, checked

Add a variant to an enum, and the compiler lists each `match` that does not handle it:

<!-- test: error CN2407 -->
```canoa
export enum Level { Low, Medium, High, Critical }

export fn color(level: Level): string {
  return match (level) {
    .Low => "green",
    .Medium => "yellow",
    .High => "red",
  }
}
```

`_` matches everything else. Use it when the other cases really are all the same, now and
after a change; without it, the compiler keeps helping you.

<!-- test: run -->
```canoa
enum Day { Mon, Tue, Wed, Thu, Fri, Sat, Sun }

fn isWeekend(day: Day): bool {
  return match (day) {
    .Sat | .Sun => true,
    _ => false,
  }
}

export fn main() {
  for (const day of [Day.Fri, .Sat, .Sun]) {
    print(`${day}: ${isWeekend(day)}`)
  }
}
```

```text
Fri: false
Sat: true
Sun: true
```

`.Sat | .Sun` lists alternatives.

## Variants that carry data

A variant can have fields. Each variant has its own:

<!-- test: run -->
```canoa
enum Shape { Circle(radius: float), Rect(width: float, height: float), Point }

fn area(shape: Shape): float {
  return match (shape) {
    .Circle(radius) => Math.PI * radius ** 2,
    .Rect(width, height) => width * height,
    .Point => 0,
  }
}

export fn main() {
  const shapes: Shape[] = [.Circle(1), .Rect(2, 3.5), .Point]
  for (const shape of shapes) {
    print(`${shape} has area ${area(shape).toFixed(2)}`)
  }
}
```

```text
Circle(1) has area 3.14
Rect(2, 3.5) has area 7.00
Point has area 0.00
```

The names in a pattern are yours; their order is the order of the fields. `_` skips one:
`.Rect(width, _)`.

## Test one variant with is

`value is .Variant` gives a `bool`. After the test, the fields of the variant can be read by
name:

<!-- test: run -->
```canoa
enum Event { Click(x: int, y: int), Key(code: string), Close }

fn describe(event: Event): string {
  if (event is .Click) {
    return `click at ${event.x}, ${event.y}`
  }
  if (event is .Key && event.code == "Escape") {
    return "escape"
  }
  return "something else"
}

export fn main() {
  print(describe(.Click(3, 4)))
  print(describe(.Key("Escape")))
  print(describe(.Close))
  const events: Event[] = [.Close, .Key("a"), .Key("b")]
  print(events.count((event) => event is .Key))
}
```

```text
click at 3, 4
escape
something else
2
```

Use `is` for one case and `match` for several.

## Arms with blocks

In a `match` that gives a value, a block arm must leave: with `return`, `break`, `continue`
or a trap. This makes `match` a good guard at the start of a function:

<!-- test: run -->
```canoa
enum Payment { Card(last4: string), Cash, Free }

fn receipt(payment: Payment, cents: int): string {
  const method = match (payment) {
    .Card(last4) => `card ending in ${last4}`,
    .Cash => "cash",
    .Free => {
      return "nothing to pay"
    }
  }
  return `paid ${(cents / 100).toFixed(2)} by ${method}`
}

export fn main() {
  print(receipt(.Card("4242"), 1999))
  print(receipt(.Free, 0))
}
```

```text
paid 19.99 by card ending in 4242
nothing to pay
```

## Other patterns

`match` works on any value. Patterns can be literals, tuples, records, `null` and names.

<!-- test: run -->
```canoa
type Request = { method: string, path: string }

fn route(request: Request): string {
  return match (request) {
    { method: "GET", path: "/" } => "home",
    { method: "GET", path } => `page ${path}`,
    { method: "POST", path: "/todos" } => "create a todo",
    { method } => `${method} is not allowed here`,
  }
}

fn plural(n: int): string {
  return match (n) {
    0 => "no boats",
    1 => "one boat",
    n => `${n} boats`,
  }
}

fn greet(name: string?): string {
  return match (name) {
    null => "Hello, stranger",
    "Ana" => "Welcome back, Ana",
    _ => `Hello, ${name}`,
  }
}

export fn main() {
  print(route({ method: "GET", path: "/" }))
  print(route({ method: "GET", path: "/about" }))
  print(route({ method: "DELETE", path: "/" }))
  print(plural(0))
  print(plural(7))
  print(greet(null))
  print(greet("Bia"))
}
```

```text
home
page /about
DELETE is not allowed here
no boats
7 boats
Hello, stranger
Hello, Bia
```

A `match` over numbers or texts needs an arm that takes the rest, because no list of
literals is complete. In `greet`, the arms below `null` know that `name` is not `null`.

## Guards

`pattern if (condition)` matches when both hold:

<!-- test: run -->
```canoa
fn temperature(celsius: float): string {
  return match (celsius) {
    t if (t < 0) => "freezing",
    t if (t < 18) => "cold",
    t if (t < 28) => "pleasant",
    _ => "hot",
  }
}

export fn main() {
  for (const t of [-5.0, 10.0, 21.5, 35.0]) {
    print(`${t}: ${temperature(t)}`)
  }
}
```

```text
-5: freezing
10: cold
21.5: pleasant
35: hot
```

The arms are tried from top to bottom. An arm with a guard does not count as handling its
case, so the last arm has none.

## Match on two values

Put the values in a tuple:

<!-- test: run -->
```canoa
enum Hand { Rock, Paper, Scissors }

enum Outcome { Win, Lose, Draw }

fn play(mine: Hand, theirs: Hand): Outcome {
  return match ([mine, theirs]) {
    [.Rock, .Scissors] | [.Paper, .Rock] | [.Scissors, .Paper] => .Win,
    [a, b] if (a == b) => .Draw,
    _ => .Lose,
  }
}

export fn main() {
  print(play(.Rock, .Scissors))
  print(play(.Rock, .Paper))
  print(play(.Paper, .Paper))
}
```

```text
Win
Lose
Draw
```

## Raw values

An enum can map each variant to a string or a number. Use this for values that come from
outside, such as a config file or a database.

<!-- test: run -->
```canoa
enum Theme: string { Light = "light", Dark = "dark", System = "system" }

enum Status: int { Ok = 200, NotFound = 404, Failed = 500 }

export fn main() {
  const theme: Theme = .Dark
  print(theme.raw)
  print(Theme.from("light"))
  print(Theme.from("blue"))
  const chosen = Theme.from("blue") ?? .System
  print(chosen)
  print(Status.from(404) ?? .Failed)
  print(Theme.all.map((t) => t.raw).join(", "))
}
```

```text
dark
light
null
system
404
light, dark, system
```

- `from` gives an optional, because the outside value may be anything.
- `raw` gives the string or the number of a variant.
- `all` is an array of every variant. It exists on an enum with raw values.
- The text of such a value is its raw value, so `print(chosen)` prints `system`.

## Enums that contain themselves

A variant can hold values of its own enum. This is the shape of every tree with different
kinds of nodes: expressions, documents, file systems.

<!-- test: run -->
```canoa
enum Expr {
  Number(value: float),
  Add(left: Expr, right: Expr),
  Multiply(left: Expr, right: Expr),
  Negate(inner: Expr),
}

fn evaluate(expr: Expr): float {
  return match (expr) {
    .Number(value) => value,
    .Add(left, right) => evaluate(left) + evaluate(right),
    .Multiply(left, right) => evaluate(left) * evaluate(right),
    .Negate(inner) => -evaluate(inner),
  }
}

fn show(expr: Expr): string {
  return match (expr) {
    .Number(value) => string(value),
    .Add(left, right) => `(${show(left)} + ${show(right)})`,
    .Multiply(left, right) => `${show(left)} * ${show(right)}`,
    .Negate(inner) => `-${show(inner)}`,
  }
}

export fn main() {
  const expr: Expr = .Multiply(.Add(.Number(1), .Number(2)), .Negate(.Number(4)))
  print(`${show(expr)} = ${evaluate(expr)}`)
}
```

```text
(1 + 2) * -4 = -12
```

[Chapter 30](30-project-calculator.md) grows this into a small language with a parser.

## Generic enums

`Result<T, E>` of the standard library is a normal enum: `Ok(value: T)` or `Err(error: E)`.
You can write your own:

<!-- test: run -->
```canoa
enum Remote<T> { Loading, Loaded(value: T), Failed(reason: string) }

fn view<T extends Display>(state: Remote<T>): string {
  return match (state) {
    .Loading => "loading...",
    .Loaded(value) => `loaded ${value}`,
    .Failed(reason) => `failed: ${reason}`,
  }
}

export fn main() {
  const states: Remote<int[]>[] = [.Loading, .Loaded([1, 2]), .Failed("offline")]
  for (const state of states) {
    print(view(state))
  }
}
```

```text
loading...
loaded [1, 2]
failed: offline
```

## Values that become a variant

Some functions take many arguments of different kinds, as the parts of a page or of a log line.
Write `from` before a variant, and a value of its kind becomes that variant without the name:

<!-- test: run -->
```canoa
enum Part {
  from Words(text: string),
  from Number(value: float),
  from Late(read: () => string),
  Secret(text: string),
}

fn text(part: Part): string {
  return match (part) {
    .Words(text) => text,
    .Number(value) => `${value}`,
    .Late(read) => read(),
    .Secret(_) => "***",
  }
}

fn log(...parts: Part[]) {
  print(parts.map((part) => text(part)).join(" "))
}

export fn main() {
  const name = "Ada"
  log("user", name, 3, () => name.toUpperCase(), .Secret("key"))
}
```

```text
user Ada 3 ADA ***
```

`"user"` is `.Words("user")`, and the lambda is `.Late(...)`. `Secret` has no mark, so its name is
always written. The kind of the value gives the variant, so two marked variants of an enum cannot
take the same kind: a second `from Tag(name: string)` is an error at the enum. An operator converts nothing:
write `part == .Words("user")`, because `part == "user"` is an error.

A value that can be `null` works too when a variant takes `null`, as `from Words(text: string?)` does.
Then `on ? name : null` gives the name or nothing. `on && name` does not: `&&` gives a `bool`.

A list needs `...` in front of it, and each element becomes a variant: with `const names = ["a", "b"]`,
`log(...names)` is `log("a", "b")`. Where a list of the enum is expected, write `[...names]`.

## A record literal that lists variants

When a list of an enum is expected, a record literal gives the list. Each entry names a variant:

<!-- test: run -->
```canoa
enum Option { retries(count: int), timeout(ms: int), from Header(name: string, value: string) }

fn connect(options: Option[]) {
  for (const option of options) {
    print(option)
  }
}

export fn main() {
  connect({ timeout: 500, "x-key": "abc" })
  connect([.timeout(500), .Header("x-key", "abc")])
}
```

```text
timeout(500)
Header("x-key", "abc")
timeout(500)
Header("x-key", "abc")
```

Only the options that you write exist, in the order in which you write them. A quoted name goes to
the variant with the mark `from` that takes a name and a value.

A spread puts another list of the same type in front, between or behind the entries:
`{ ...defaults, timeout: 900 }`. The list then holds both, and the function that reads it decides which one counts.

## State machines

A state is an enum, an event is an enum, and the machine is one function. A pair that is
not listed keeps the state:

<!-- test: run -->
```canoa
enum Door { Open, Closed, Locked(code: int) }

enum Action { Push, Pull, Lock(code: int), Unlock(code: int) }

fn next(door: Door, action: Action): Door {
  return match ([door, action]) {
    [.Open, .Push] => .Closed,
    [.Closed, .Pull] => .Open,
    [.Closed, .Lock(code)] => .Locked(code),
    [.Locked(code), .Unlock(tried)] if (code == tried) => .Closed,
    _ => door,
  }
}

export fn main() {
  let door: Door = .Open
  const actions: Action[] = [.Push, .Lock(7), .Pull, .Unlock(1), .Unlock(7), .Pull]
  for (const action of actions) {
    door = next(door, action)
    print(`${action} -> ${door}`)
  }
}
```

```text
Push -> Closed
Lock(7) -> Locked(7)
Pull -> Locked(7)
Unlock(1) -> Locked(7)
Unlock(7) -> Closed
Pull -> Open
```

## Make wrong states impossible

Look at this record: nothing stops a value with `loading: true` and an error at the same
time.


```canoa
export type Search = { loading: bool, results: string[], error?: string }
```

An enum says exactly which combinations exist. Each reader then handles real cases only:

<!-- test: run -->
```canoa
enum Search { Idle, Loading(query: string), Found(results: string[]), Failed(error: string) }

fn line(search: Search): string {
  return match (search) {
    .Idle => "Type to search",
    .Loading(query) => `Searching "${query}"...`,
    .Found(results) if (results.length == 0) => "No results",
    .Found(results) => results.join(", "),
    .Failed(error) => `Error: ${error}`,
  }
}

export fn main() {
  print(line(.Idle))
  print(line(.Loading("canoa")))
  print(line(.Found([])))
  print(line(.Found(["a", "b"])))
}
```

```text
Type to search
Searching "canoa"...
No results
a, b
```

When two booleans or two optionals of a record depend on each other, an enum is usually the
better model.

## Exercises

1. Model a traffic light with an enum, and write `next(light: Light): Light`.
2. Add `Subtract` and `Divide` to `Expr`, where a division by zero gives `null`: write
   `evaluate(expr: Expr): float?`.
3. Model a `Json` value and write `depth(value: Json): int`.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
enum Light { Red, Green, Yellow }

enum Expr {
  Number(value: float),
  Subtract(left: Expr, right: Expr),
  Divide(left: Expr, right: Expr),
}

enum Json { Null, Text(value: string), List(items: Json[]) }

fn next(light: Light): Light {
  return match (light) {
    .Red => .Green,
    .Green => .Yellow,
    .Yellow => .Red,
  }
}

fn evaluate(expr: Expr): float? {
  match (expr) {
    .Number(value) => {
      return value
    }
    .Subtract(left, right) => {
      const a = evaluate(left) ?? return null
      const b = evaluate(right) ?? return null
      return a - b
    }
    .Divide(left, right) => {
      const a = evaluate(left) ?? return null
      const b = evaluate(right) ?? return null
      return b == 0 ? null : a / b
    }
  }
}

fn depth(value: Json): int {
  return match (value) {
    .Null | .Text(_) => 1,
    .List(items) => 1 + (items.map((item) => depth(item)).max() ?? 0),
  }
}

export fn main() {
  print(next(.Yellow))
  print(evaluate(.Divide(.Number(1), .Subtract(.Number(2), .Number(2)))))
  print(evaluate(.Divide(.Number(1), .Number(4))))
  print(depth(.List([.Null, .List([.Text("a")])])))
}
```

```text
Red
null
0.25
3
```

</details>

---

[Previous: Records and tuples](07-records-and-tuples.md) · [Contents](README.md) · [Next: Optionals](09-optionals.md)
