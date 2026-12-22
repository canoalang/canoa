# 12. Methods

An `impl` block gives a type its own functions. They stand next to the data they work on, and
you call them with a dot: `cart.total()`.

## Contents

- [A first impl](#a-first-impl)
- [self and &self](#self-and-self)
- [Static functions](#static-functions)
- [Check values when you build them](#check-values-when-you-build-them)
- [Methods on enums](#methods-on-enums)
- [Methods that call methods](#methods-that-call-methods)
- [Chains](#chains)
- [Methods on generic types](#methods-on-generic-types)
- [A method as a value](#a-method-as-a-value)
- [Visibility](#visibility)
- [Instead of inheritance](#instead-of-inheritance)
- [Method or function?](#method-or-function)
- [Exercises](#exercises)

## A first impl

<!-- test: run -->
```canoa
type Rect = { width: float, height: float }

impl Rect {
  fn area(self): float {
    return self.width * self.height
  }

  fn scaled(self, by: float): Rect {
    return { width: self.width * by, height: self.height * by }
  }
}

export fn main() {
  const rect: Rect = { width: 3, height: 2 }
  print(rect.area())
  print(rect.scaled(2).area())
}
```

```text
6
24
```

- `self` is the value before the dot. It is a parameter that you write, first and without a
  type.
- The data stays in the `type`; only functions stand in the `impl`.
- An `impl` stands in the same module as its type. One type may have several `impl` blocks.
- You cannot add methods to `string`, `int` or a type of another module. Write a function.

## self and &self

A method with `self` only reads. A method with `&self` changes the value, so it needs a value
that can change: a `let`, or an element or a field of one.

<!-- test: run -->
```canoa
type Counter = { count: int = 0, step: int = 1 }

impl Counter {
  fn peek(self): int {
    return self.count + self.step
  }

  fn advance(&self) {
    self.count += self.step
  }

  fn take(&self): int {
    self.advance()
    return self.count
  }
}

export fn main() {
  let counter: Counter = { step: 5 }
  counter.advance()
  print(counter.peek())
  print(counter.take())
  print(counter.count)
  let all: Counter[] = [{}, { step: 10 }]
  all[1].advance()
  for (&c of all) {
    c.advance()
  }
  print(all)
}
```

```text
10
10
10
[{ count: 1, step: 1 }, { count: 20, step: 10 }]
```

The caller sees which one it is from the declaration, and the compiler enforces it:

<!-- test: error CN3006 -->
```canoa
type Counter = { count: int = 0 }

impl Counter {
  fn advance(&self) {
    self.count += 1
  }
}

export fn main() {
  const counter: Counter = {}
  counter.advance()
}
```

A method that forgets the `&` cannot change its value by accident:

<!-- test: error CN3009 -->
```canoa
export type Counter = { count: int = 0 }

impl Counter {
  fn advance(self) {
    self.count += 1
  }
}
```

## Static functions

A function in an `impl` without `self` belongs to the type. Call it with the name of the
type. Its main use is to build values:

<!-- test: run -->
```canoa
type Color = { red: int, green: int, blue: int }

impl Color {
  fn gray(level: int): Color {
    return { red: level, green: level, blue: level }
  }

  fn black(): Color {
    return Color.gray(0)
  }

  fn hex(self): string {
    return `#${[self.red, self.green, self.blue].map(hexByte).join("")}`
  }
}

fn hexByte(n: int): string {
  const digits = "0123456789abcdef"
  const high = n.div(16)
  const low = n % 16
  return digits.slice(high, high + 1) + digits.slice(low, low + 1)
}

export fn main() {
  print(Color.gray(200).hex())
  print(Color.black().hex())
}
```

```text
#c8c8c8
#000000
```

There are no constructors. A record literal builds a value, and a static function gives a
name to a special way of building one.

## Check values when you build them

When not every combination of fields is valid, let one static function check them and return
a `Result` ([chapter 13](13-errors.md)):

<!-- test: run -->
```canoa
type Email = { user: string, host: string }

impl Email {
  fn parse(text: string): Result<Email, string> {
    const [user, host] = text.trim().splitOnce("@") ?? return .Err(`no @ in "${text}"`)
    if (user.isEmpty || !host.includes(".")) {
      return .Err(`"${text}" is not an address`)
    }
    return .Ok({ user, host: host.toLowerCase() })
  }

  fn text(self): string {
    return `${self.user}@${self.host}`
  }
}

export fn main() {
  for (const text of ["ana@Example.com", "ana", "@x"]) {
    match (Email.parse(text)) {
      .Ok(email) => print(email.text()),
      .Err(problem) => print(problem),
    }
  }
}
```

```text
ana@example.com
no @ in "ana"
"@x" is not an address
```

From then on, a parameter of type `Email` needs no check: the type says it was done.

## Methods on enums

<!-- test: run -->
```canoa
enum Direction { North, East, South, West }

impl Direction {
  fn right(self): Direction {
    return match (self) {
      .North => .East,
      .East => .South,
      .South => .West,
      .West => .North,
    }
  }

  fn back(self): Direction {
    return self.right().right()
  }

  fn step(self): [int, int] {
    return match (self) {
      .North => [0, -1],
      .East => [1, 0],
      .South => [0, 1],
      .West => [-1, 0],
    }
  }
}

export fn main() {
  const facing: Direction = .East
  print(facing.right())
  print(facing.back())
  print(facing.back().step())
}
```

```text
South
West
[-1, 0]
```

A method on an enum with `&self` can also replace the whole value, by assigning to `self`:

<!-- test: run -->
```canoa
enum Light { Red, Green, Yellow }

impl Light {
  fn next(&self) {
    self = match (self) {
      .Red => .Green,
      .Green => .Yellow,
      .Yellow => .Red,
    }
  }
}

export fn main() {
  let light: Light = .Red
  for (const _ of 0..<4) {
    light.next()
  }
  print(light)
}
```

```text
Green
```

## Methods that call methods

Inside a method, always write `self.`. A bare name is a variable or a function of the module,
never a field or a method:

<!-- test: run -->
```canoa
type Account = { owner: string, cents: int = 0, history: string[] = [] }

impl Account {
  fn deposit(&self, cents: int) {
    self.cents += cents
    self.note(`+${money(cents)}`)
  }

  fn withdraw(&self, cents: int): bool {
    if (cents > self.cents) {
      self.note(`refused ${money(cents)}`)
      return false
    }
    self.cents -= cents
    self.note(`-${money(cents)}`)
    return true
  }

  fn note(&self, text: string) {
    self.history.push(text)
  }
}

fn money(cents: int): string {
  return (cents / 100).toFixed(2)
}

export fn main() {
  let account: Account = { owner: "Ana" }
  account.deposit(5000)
  print(account.withdraw(1250))
  print(account.withdraw(9900))
  print(money(account.cents))
  print(account.history)
}
```

```text
true
false
37.50
["+50.00", "-12.50", "refused 99.00"]
```

## Chains

A method that reads and returns a new value can be chained. This is a good shape for
settings:

<!-- test: run -->
```canoa
type Query = { table: string, where: string[] = [], limit?: int }

impl Query {
  fn from(table: string): Query {
    return { table }
  }

  fn filter(self, condition: string): Query {
    return { ...self, where: [...self.where, condition] }
  }

  fn take(self, limit: int): Query {
    return { ...self, limit }
  }

  fn text(self): string {
    const where = self.where.length > 0 ? ` where ${self.where.join(" and ")}` : ""
    const limit = self.limit != null ? ` limit ${self.limit}` : ""
    return `select * from ${self.table}${where}${limit}`
  }
}

export fn main() {
  const open = Query.from("todos").filter("done = false")
  print(open.text())
  print(open.filter("day = 1").take(10).text())
  print(open.text())
}
```

```text
select * from todos where done = false
select * from todos where done = false and day = 1 limit 10
select * from todos where done = false
```

`open` stays as it was, because each call gives a new value.

## Methods on generic types

Write the type parameters after the name of the type:

<!-- test: run -->
```canoa
type Stack<T> = { items: T[] = [] }

impl Stack<T> {
  fn push(&self, item: T) {
    self.items.push(item)
  }

  fn pop(&self): T? {
    return self.items.pop()
  }

  fn size(self): int {
    return self.items.length
  }
}

fn show<T extends Display>(stack: Stack<T>): string {
  return stack.items.map((item) => string(item)).join(" | ")
}

export fn main() {
  let stack: Stack<int> = {}
  stack.push(1)
  stack.push(2)
  stack.push(3)
  print(stack.pop())
  print(stack.size())
  print(show(stack))
}
```

```text
3
2
1 | 2
```

The `impl` names the parameters exactly as the type does. A function that needs more from `T`,
here a text with `Display`, stands outside, so a stack of values with no text still has the
first three.

## A method as a value

`counter.peek` without a call is an error. Write the lambda, so that it is clear when the
method runs:

<!-- test: run -->
```canoa
type Rect = { width: float, height: float }

impl Rect {
  fn area(self): float {
    return self.width * self.height
  }
}

fn largest(rects: Rect[]): Rect? {
  return rects.toSorted((a, b) => compare(b.area(), a.area())).first()
}

export fn main() {
  const rects: Rect[] = [{ width: 1, height: 2 }, { width: 3, height: 4 }]
  print(rects.map((rect) => rect.area()))
  print(largest(rects))
}
```

```text
[2, 12]
{ width: 3, height: 4 }
```

## Visibility

A method has no word of its own for visibility: it is visible where its type is. A helper that
other modules must not call is a private function of the module instead, as `money` above.

A field and a method of one type cannot have the same name.

## Instead of inheritance

Canoa has no classes and no inheritance. Three tools cover what they are used for:

**One of several kinds**: an enum lists the kinds, and one `match` gives the behavior of each.

<!-- test: run -->
```canoa
enum Animal { Dog(name: string), Cat(name: string, lives: int), Fish }

impl Animal {
  fn sound(self): string {
    return match (self) {
      .Dog(_) => "woof",
      .Cat(_, _) => "meow",
      .Fish => "...",
    }
  }
}

export fn main() {
  const animals: Animal[] = [.Dog("Rex"), .Cat("Mia", 7), .Fish]
  print(animals.map((animal) => animal.sound()))
}
```

```text
["woof", "meow", "..."]
```

**Shared data**: a record holds another record.

<!-- test: run -->
```canoa
type Person = { name: string, email: string }

type Employee = { person: Person, salary: int }

fn greet(person: Person): string {
  return `Hello, ${person.name}`
}

export fn main() {
  const employee: Employee = { person: { name: "Ana", email: "ana@example.com" }, salary: 100 }
  print(greet(employee.person))
}
```

```text
Hello, Ana
```

**Behavior that the caller chooses**: a record with functions, or a function parameter.

<!-- test: run -->
```canoa
type Logger = { write: (line: string) => void }

fn work(logger: Logger) {
  logger.write("start")
  logger.write("end")
}

export fn main() {
  let lines: string[] = []
  work({
    write: (line) => {
      lines.push(line)
    },
  })
  print(lines)
  work({ write: (line) => print(`log: ${line}`) })
}
```

```text
["start", "end"]
log: start
log: end
```

`interface` with `impl Interface for Type` is planned for a later release.

## Method or function?

- A method, when the function is about one value of the type: `cart.total()`.
- A function, when it combines several values with equal rights, such as `distance(a, b)`, or
  works on a type that is not yours.
- A static function, to build a value.

## Exercises

1. Give `type Temperature = { celsius: float }` a static `fromFahrenheit` and a method
   `fahrenheit`.
2. Write a `Queue<T>` with `add`, `next` and `size`.
3. Write a `Cart` with `add(name, cents, count)`, which adds to the count when the name is
   already there, and `total()`.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
type Temperature = { celsius: float }

impl Temperature {
  fn fromFahrenheit(degrees: float): Temperature {
    return { celsius: (degrees - 32) / 1.8 }
  }

  fn fahrenheit(self): float {
    return self.celsius * 1.8 + 32
  }
}

type Queue<T> = { items: T[] = [] }

impl Queue<T> {
  fn add(&self, item: T) {
    self.items.push(item)
  }

  fn next(&self): T? {
    return self.items.shift()
  }

  fn size(self): int {
    return self.items.length
  }
}

type Line = { name: string, cents: int, count: int }

type Cart = { lines: Line[] = [] }

impl Cart {
  fn add(&self, name: string, cents: int, count: int = 1) {
    const i = self.lines.findIndex((line) => line.name == name)
    if (i != null) {
      self.lines[i].count += count
    } else {
      self.lines.push({ name, cents, count })
    }
  }

  fn total(self): int {
    return self.lines.reduce((sum, line) => sum + line.cents * line.count, 0)
  }
}

export fn main() {
  print(Temperature.fromFahrenheit(212).celsius)
  print(Temperature.fromFahrenheit(50).fahrenheit())
  let queue: Queue<string> = {}
  queue.add("a")
  queue.add("b")
  print(queue.next())
  print(queue.size())
  let cart: Cart = {}
  cart.add("rope", 1250)
  cart.add("map", 300, 2)
  cart.add("rope", 1250)
  print(cart.total())
}
```

```text
100
50
a
1
3100
```

</details>

---

[Previous: Maps and sets](11-maps-and-sets.md) · [Contents](README.md) · [Next: Errors](13-errors.md)
