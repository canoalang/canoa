# 31. Project: an inventory

This chapter builds a program of the everyday kind: it keeps the stock of a shop for outdoor
equipment. It reads a JSON document, checks it, takes commands such as `ship rope 3`,
applies the rules of the business, prints tables, and can undo each change.

Nothing in it is difficult alone. The subject is how the parts fit: which module knows what,
where a rule stands, and how a failure finds its way to the user. At the end, the same
program runs on every target. You need [methods](12-methods.md), [errors](13-errors.md),
[modules](14-modules.md) and [JSON](16-json.md).

## Contents

- [The plan](#the-plan)
- [Step 1: the model](#step-1-the-model)
- [Step 2: the store and its events](#step-2-the-store-and-its-events)
- [Step 3: JSON in and out](#step-3-json-in-and-out)
- [Step 4: reports](#step-4-reports)
- [Step 5: commands](#step-5-commands)
- [Step 6: the program](#step-6-the-program)
- [Step 7: the same program on each target](#step-7-the-same-program-on-each-target)
- [What you built](#what-you-built)
- [Go further](#go-further)

## The plan

| Module | Knows |
| --- | --- |
| `model.cn` | what an article is, what can go wrong, how money is written |
| `store.cn` | the rules, the changes, the log and undo |
| `document.cn` | the JSON form |
| `report.cn` | the tables |
| `commands.cn` | the words that a user types |
| `main.cn` | the arguments and the exit status |

Each module uses only modules above it in this table. The first five have no input and no
output: they take values and return values, so each has its tests in the same file.

The standard library of Canoa 0.1 has no files. The program gets the document as an argument
and prints the new one, and the shell does the rest:

```txt
canoa run -- show "$(cat stock.json)" "ship rope 3" stock
canoa run -- save "$(cat stock.json)" "ship rope 3" > new.json
```

## Step 1: the model

**Goal:** the types of the problem, with the rules that need nothing but one article.

<!-- test: shell -->
```sh
mkdir -p stock/src && cd stock
```

<!-- test: write canoa.json -->
```json
{
  "name": "stock",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Stock" },
    "kotlin": { "package": "stock", "platform": "jvm" }
  }
}
```

The module `src/model.cn`:

<!-- test: write src/model.cn -->
```canoa
export type Item = { sku: string, name: string, cents: int, count: int = 0, reorderAt: int = 0 }

impl Item {
  fn value(self): int {
    return self.cents * self.count
  }

  fn isLow(self): bool {
    return self.count <= self.reorderAt
  }

  // Everything that is wrong with this item. An empty list means that it is fine.
  fn problems(self): string[] {
    let found: string[] = []
    if (self.sku.isEmpty || self.sku.includes(" ")) {
      found.push(`"${self.sku}" is not an article number`)
    }
    if (self.name.trim().isEmpty) {
      found.push("the name is empty")
    }
    if (self.cents < 0) {
      found.push(`the price ${money(self.cents)} is negative`)
    }
    if (self.count < 0) {
      found.push(`the count ${self.count} is negative`)
    }
    return found
  }

  fn check(self): Result<void, StockError> {
    const problems = self.problems()
    return problems.length == 0 ? .Ok() : .Err(.Invalid(problems.join("; ")))
  }
}

export enum StockError {
  Unknown(sku: string),
  Exists(sku: string),
  Invalid(problem: string),
  NotEnough(sku: string, wanted: int, available: int),
  StillInStock(sku: string, count: int),
  NothingToUndo,
  NothingToRedo,
}

impl StockError {
  fn message(self): string {
    return match (self) {
      .Unknown(sku) => `there is no article ${sku}`,
      .Exists(sku) => `the article ${sku} exists already`,
      .Invalid(problem) => problem,
      .NotEnough(sku, wanted, available) => `${wanted} of ${sku} wanted, ${available} available`,
      .StillInStock(sku, count) => `${count} of ${sku} are still in stock`,
      .NothingToUndo => "there is nothing to undo",
      .NothingToRedo => "there is nothing to redo",
    }
  }
}

export fn money(cents: int): string {
  return (cents / 100).toFixed(2)
}

// "12.5" and "12.50" are 1250, and "12.505" is no amount.
export fn parseMoney(text: string): int? {
  const whole = text.before(".") ?? text
  const part = (text.after(".") ?? "").padEnd(2, "0")
  const digits = whole + part
  return !whole.isEmpty && part.count() == 2 && digits.chars().every(isDigit)
    ? int.parse(digits)
    : null
}

fn isDigit(c: char): bool {
  return c >= '0' && c <= '9'
}

test "money is read and written exactly" {
  const cases: [string, int?][] = [
    ["12.50", 1250],
    ["12.5", 1250],
    ["12", 1200],
    ["0.07", 7],
    ["12.505", null],
    ["-3", null],
    ["x", null],
    ["", null],
  ]
  for (const [text, cents] of cases) {
    assertEqual(parseMoney(text), cents)
  }
  assertEqual(money(1999), "19.99")
}

test "an item lists all of its problems" {
  const item: Item = { sku: "rope 1", name: " ", cents: -5 }
  assertEqual(item.problems(), [
    "\"rope 1\" is not an article number",
    "the name is empty",
    "the price -0.05 is negative",
  ])
}
```

- **Money is an `int` of cents.** A sum of `float` prices collects small errors; a sum of
  cents is exact. Only `money` makes a text with a point, and only `parseMoney` reads one.
- `problems` returns every problem and not only the first. `check` turns the list into a
  `Result`, for the callers that stop at once.
- `StockError` has one variant for each reason, with the values that belong to it. The text
  for a person is made in one place, `message`. Tests compare variants, so a better text
  does not break them.
- `{ ...rope, cents: -1 }.problems()` in the program below checks a changed copy. The value
  `rope` stays as it is.

A first `src/main.cn`, to see something:

<!-- test: write src/main.cn -->
```canoa
import { Item, money } from "./model"

export fn main() {
  const rope: Item = { sku: "rope", name: "Climbing rope", cents: 1250, count: 20 }
  print(`${rope.name}: ${money(rope.value())}`)
  print({ ...rope, cents: -1 }.problems())
}
```

<!-- test: shell -->
```sh
canoa run
canoa test --target ts
```

<!-- test: stdout -->
```text
Climbing rope: 250.00
["the price -0.01 is negative"]
ok money is read and written exactly
ok an item lists all of its problems
```

## Step 2: the store and its events

**Goal:** a store that changes only in allowed ways, remembers what happened, and can go
back.

The idea of this step: describe a change as a value *before* it is made. `ship("rope", 3)`
becomes the event `.Shipped("rope", 3)`. One function decides if an event is allowed, and
one function applies it. Undo is then no special code: it applies the inverse event. The
module `src/store.cn`:

<!-- test: write src/store.cn -->
```canoa
import { Item, StockError } from "./model"

// What happened to the stock. Each event can be done and undone.
export enum Event {
  Added(item: Item),
  Removed(item: Item),
  Received(sku: string, count: int),
  Shipped(sku: string, count: int),
  Priced(sku: string, before: int, after: int),
}

impl Event {
  fn inverse(self): Event {
    return match (self) {
      .Added(item) => .Removed(item),
      .Removed(item) => .Added(item),
      .Received(sku, count) => .Shipped(sku, count),
      .Shipped(sku, count) => .Received(sku, count),
      .Priced(sku, before, after) => .Priced(sku, after, before),
    }
  }
}

export type Store = { items: Map<string, Item> = Map(), log: Event[] = [], undone: Event[] = [] }

impl Store {
  fn find(self, sku: string): Result<Item, StockError> {
    return .Ok(self.items.get(sku) ?? return .Err(.Unknown(sku)))
  }

  // The items in the order of their article numbers.
  fn sorted(self): Item[] {
    return self.items.values().toSorted((a, b) => compare(a.sku, b.sku))
  }

  fn add(&self, item: Item): Result<Event, StockError> {
    return self.record(.Added(item))
  }

  fn remove(&self, sku: string): Result<Event, StockError> {
    return self.record(.Removed(try self.find(sku)))
  }

  fn receive(&self, sku: string, count: int): Result<Event, StockError> {
    return self.record(.Received(sku, count))
  }

  fn ship(&self, sku: string, count: int): Result<Event, StockError> {
    return self.record(.Shipped(sku, count))
  }

  fn setPrice(&self, sku: string, cents: int): Result<Event, StockError> {
    return self.record(.Priced(sku, (try self.find(sku)).cents, cents))
  }

  fn undo(&self): Result<Event, StockError> {
    const event = self.log.last() ?? return .Err(.NothingToUndo)
    self.apply(try self.check(event.inverse()))
    self.log.pop()
    self.undone.push(event)
    return .Ok(event)
  }

  fn redo(&self): Result<Event, StockError> {
    const event = self.undone.last() ?? return .Err(.NothingToRedo)
    self.apply(try self.check(event))
    self.undone.pop()
    self.log.push(event)
    return .Ok(event)
  }

  fn record(&self, event: Event): Result<Event, StockError> {
    self.apply(try self.check(event))
    self.log.push(event)
    self.undone.clear()
    return .Ok(event)
  }

  // Every rule stands here. Nothing changes.
  fn check(self, event: Event): Result<Event, StockError> {
    match (event) {
      .Added(item) => {
        try item.check()
        if (self.items.has(item.sku)) {
          return .Err(.Exists(item.sku))
        }
      }
      .Removed({ sku }) => {
        const { count } = try self.find(sku)
        if (count > 0) {
          return .Err(.StillInStock(sku, count))
        }
      }
      .Received(sku, count) => {
        _ = try self.find(sku)
        try positive(count)
      }
      .Shipped(sku, count) => {
        const available = (try self.find(sku)).count
        try positive(count)
        if (count > available) {
          return .Err(.NotEnough(sku, count, available))
        }
      }
      .Priced(sku, _, after) => {
        const changed = { ...try self.find(sku), cents: after }
        try changed.check()
      }
    }
    return .Ok(event)
  }

  // Every change stands here. The event passed `check`, so nothing can fail.
  fn apply(&self, event: Event) {
    match (event) {
      .Added(item) => self.items.set(item.sku, item),
      .Removed(item) => {
        self.items.delete(item.sku)
      }
      .Received(sku, count) => {
        self.items.get(sku)!.count += count
      }
      .Shipped(sku, count) => {
        self.items.get(sku)!.count -= count
      }
      .Priced(sku, _, after) => {
        self.items.get(sku)!.cents = after
      }
    }
  }
}

fn positive(count: int): Result<void, StockError> {
  return count > 0 ? .Ok() : .Err(.Invalid(`the count ${count} is not positive`))
}

fn example(): Store {
  let store: Store = {}
  _ = store.add({ sku: "tent", name: "Tent", cents: 18900 })
  _ = store.receive("tent", 4)
  return store
}

test "a change that breaks a rule changes nothing" {
  let store = example()
  const before = store
  assertEqual(store.ship("tent", 5), .Err(.NotEnough("tent", 5, 4)))
  assertEqual(store.ship("rope", 1), .Err(.Unknown("rope")))
  assertEqual(store.receive("tent", 0), .Err(.Invalid("the count 0 is not positive")))
  assertEqual(store.remove("tent"), .Err(.StillInStock("tent", 4)))
  assertEqual(store.setPrice("tent", -1), .Err(.Invalid("the price -0.01 is negative")))
  assertEqual(store, before)
}

test "undo walks back to the start, and redo returns" {
  let store = example()
  _ = store.setPrice("tent", 17500)
  _ = store.ship("tent", 4)
  _ = store.remove("tent")
  const end = store
  while (store.undo() is .Ok) {}
  assertEqual(store.items.size, 0)
  assertEqual(store.undone.length, 5)
  while (store.redo() is .Ok) {}
  assertEqual(store, end)
}

test "a new change forgets what was undone" {
  let store = example()
  assertEqual(store.undo(), .Ok(.Received("tent", 4)))
  assertEqual(store.receive("tent", 9), .Ok(.Received("tent", 9)))
  assertEqual(store.redo(), .Err(.NothingToRedo))
  assertEqual(store.log.length, 2)
}
```

- `check` takes `self` and `apply` takes `&self`. The compiler guarantees that asking
  changes nothing.
- `self.apply(try self.check(event))` reads from the inside: check, leave with the error if
  there is one, else apply. The store is never half changed.
- `undo` asks `check` as well. The log can come from a file that somebody edited, and even
  then the count never gets negative.
- `self.items.get(sku)!.count += count` changes the article inside the map. A copy in a
  `let` would change only the copy; see [chapter 11](11-maps-and-sets.md).
- `_ = store.add(...)` in the tests says that the result is not needed there. The compiler
  asks for this: a `Result` cannot be forgotten by accident.

The tests need no mock and no cleaning up. `const before = store` is a complete copy, and
`assertEqual(store, before)` compares every article and every event.

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok money is read and written exactly
ok an item lists all of its problems
ok a change that breaks a rule changes nothing
ok undo walks back to the start, and redo returns
ok a new change forgets what was undone
```

## Step 3: JSON in and out

**Goal:** a text from outside becomes a `Store` that keeps every rule, or a list of
problems.

There are two kinds of mistakes in a document. A wrong *type*, such as a price in quotes, is
found by `json.decode`. A wrong *value*, such as a negative count, is found by the methods
of the model. The module `src/document.cn`:

<!-- test: write src/document.cn -->
```canoa
import * as json from "std:json"
import { Item } from "./model"
import { Event, Store } from "./store"

type Document = { version: int = 1, items: Item[], log: Event[] = [] }

export fn save({ items, log }: Store): string {
  return json.encode<Document>({ items: items.values(), log })
}

// All problems of the text, or a store that keeps every rule.
export fn load(text: string): Result<Store, string[]> {
  const document = match (json.decode<Document>(text)) {
    .Ok(document) => document,
    .Err({ path, message }) => {
      return .Err([`${path}: ${message}`])
    }
  }
  if (document.version != 1) {
    return .Err([`version ${document.version} is not known`])
  }
  let items = Map<string, Item>()
  let problems: string[] = []
  for (const [i, item] of document.items.entries()) {
    for (const problem of item.problems()) {
      problems.push(`$.items[${i}]: ${problem}`)
    }
    if (items.has(item.sku)) {
      problems.push(`$.items[${i}]: ${item.sku} is there twice`)
    }
    items.set(item.sku, item)
  }
  return problems.length == 0 ? .Ok({ items, log: document.log }) : .Err(problems)
}

test "a store survives the trip through JSON" {
  let store: Store = {}
  _ = store.add({ sku: "tent", name: "Tent \"Duo\"", cents: 18900 })
  _ = store.receive("tent", 2)
  assertEqual(load(save(store)), .Ok(store))
}

test "a wrong type stops the reading, wrong values are collected" {
  const wrongType = `{"items": [{"sku": "a", "name": "A", "cents": "1"}]}`
  assertEqual(load(wrongType), .Err(["$.items[0].cents: expected a number, found a string"]))
  const wrongValues = `{"items": [
    {"sku": "a", "name": "A", "cents": 1},
    {"sku": "b", "name": "", "cents": 1, "count": -2},
    {"sku": "a", "name": "A", "cents": 1}
  ]}`
  assertEqual(
    load(wrongValues),
    .Err([
      "$.items[1]: the name is empty",
      "$.items[1]: the count -2 is negative",
      "$.items[2]: a is there twice",
    ]),
  )
  assertEqual(load(`{"version": 2, "items": []}`), .Err(["version 2 is not known"]))
}
```

- `Document` is the form of the file, and `Store` is the form of the program. They are two
  types on purpose. The file has a version and a list; the program has a map, and a list of
  undone events that nobody wants to save.
- `version: int = 1` accepts files without a version. A later program can read the number
  first and convert, as [chapter 16](16-json.md#change-a-format-without-breaking-it) shows.
- The whole log is saved, so undo also works tomorrow. An event is written as
  `{"kind":"Shipped","sku":"rope","count":3}`, with no code of yours.
- The rules of an article exist once, in `Item.problems`. A command and a file go through
  the same ones.

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok a store survives the trip through JSON
ok a wrong type stops the reading, wrong values are collected
ok money is read and written exactly
ok an item lists all of its problems
ok a change that breaks a rule changes nothing
ok undo walks back to the start, and redo returns
ok a new change forgets what was undone
```

## Step 4: reports

**Goal:** aligned tables as text. The module `src/report.cn`:

<!-- test: write src/report.cn -->
```canoa
import { Item, money } from "./model"
import { Event } from "./store"

type Column = { title: string, right: bool = false }

// Columns as wide as their widest cell. The last row stands below a line.
fn table(columns: Column[], rows: string[][], total: string[]): string {
  const lines = [columns.map((column) => column.title), ...rows, total]
  const widths = columns.map((_, i) => lines.map((line) => line[i].count()).max() ?? 0)
  const rule = widths.map((width) => "-".repeat(width)).join("  ")
  const texts = lines.map(
    (line) =>
      line
        .map((cell, i) => columns[i].right ? cell.padStart(widths[i]) : cell.padEnd(widths[i]))
        .join("  ")
        .trimEnd(),
  )
  return [texts[0], rule, ...texts.slice(1, -1), rule, texts[texts.length - 1]].join("\n")
}

export fn stockTable(items: Item[]): string {
  const columns: Column[] = [
    { title: "article" },
    { title: "name" },
    { title: "price", right: true },
    { title: "count", right: true },
    { title: "value", right: true },
  ]
  const rows = items.map(
    (item) =>
      [
        item.sku,
        item.isLow() ? `${item.name} (low)` : item.name,
        money(item.cents),
        string(item.count),
        money(item.value()),
      ],
  )
  const count = items.reduce((sum, item) => sum + item.count, 0)
  const value = items.reduce((sum, item) => sum + item.value(), 0)
  return table(columns, rows, ["total", "", "", string(count), money(value)])
}

export fn describe(event: Event): string {
  return match (event) {
    .Added(item) => `added ${item.sku}`,
    .Removed(item) => `removed ${item.sku}`,
    .Received(sku, count) => `received ${count} of ${sku}`,
    .Shipped(sku, count) => `shipped ${count} of ${sku}`,
    .Priced(sku, before, after) => `price of ${sku} from ${money(before)} to ${money(after)}`,
  }
}

export fn history(log: Event[]): string {
  return log.length == 0
    ? "nothing happened yet"
    : log.map((event, i) => `${string(i + 1).padStart(3)}. ${describe(event)}`).join("\n")
}

test "a table is as wide as its cells" {
  const items: Item[] = [
    { sku: "rope", name: "Rope", cents: 1250, count: 20, reorderAt: 5 },
    { sku: "tent", name: "Tent", cents: 18900, count: 1, reorderAt: 2 },
  ]
  assertEqual(stockTable(items).lines(), [
    "article  name         price  count   value",
    "-------  ----------  ------  -----  ------",
    "rope     Rope         12.50     20  250.00",
    "tent     Tent (low)  189.00      1  189.00",
    "-------  ----------  ------  -----  ------",
    "total                           21  439.00",
  ])
}
```

`table` knows nothing about articles, and `stockTable` knows nothing about widths. First
every cell becomes a text, then `table` measures the texts. That order matters: the width of
`1055.95` is known only after it is written.

The functions return the text. `print` stands only in `main.cn`, so the test can compare the
table line by line, and the expected table in the test is easy to read.

## Step 5: commands

**Goal:** a typed value for each thing that a user can ask. The module `src/commands.cn`:

<!-- test: write src/commands.cn -->
```canoa
import { Item, parseMoney, StockError } from "./model"
import { describe, history, stockTable } from "./report"
import { Store } from "./store"

export enum Command {
  Add(item: Item),
  Remove(sku: string),
  Receive(sku: string, count: int),
  Ship(sku: string, count: int),
  Price(sku: string, cents: int),
  Undo,
  Redo,
  Stock,
  Low,
  Log,
}

const usages = Map([
  ["add", "add <article> <price> <name>"],
  ["remove", "remove <article>"],
  ["receive", "receive <article> <count>"],
  ["ship", "ship <article> <count>"],
  ["price", "price <article> <price>"],
  ["undo", "undo"],
  ["redo", "redo"],
  ["stock", "stock"],
  ["low", "low"],
  ["log", "log"],
])

export fn parse(line: string): Result<Command, string> {
  const words = line.split(" ").filter((word) => !word.isEmpty)
  const name = words.first() ?? return .Err("the command is empty")
  const usage =
    usages.get(name) ?? return .Err(`unknown command "${name}", use ${usages.keys().join(", ")}`)
  return .Ok(read(name, words.slice(1)) ?? return .Err(`usage: ${usage}`))
}

fn read(name: string, args: string[]): Command? {
  const sku = args.at(0) ?? ""
  const second = args.at(1) ?? ""
  return match ([name, args.length]) {
    ["add", n] if (n >= 3) =>
      .Add({ sku, cents: parseMoney(second) ?? return null, name: args.slice(2).join(" ") }),
    ["remove", 1] => .Remove(sku),
    ["receive", 2] => .Receive(sku, int.parse(second) ?? return null),
    ["ship", 2] => .Ship(sku, int.parse(second) ?? return null),
    ["price", 2] => .Price(sku, parseMoney(second) ?? return null),
    ["undo", 0] => .Undo,
    ["redo", 0] => .Redo,
    ["stock", 0] => .Stock,
    ["low", 0] => .Low,
    ["log", 0] => .Log,
    _ => null,
  }
}

// Do the command, and give the text to show.
export fn run(&store: Store, command: Command): Result<string, StockError> {
  return match (command) {
    .Add(item) => store.add(item).map(describe),
    .Remove(sku) => store.remove(sku).map(describe),
    .Receive(sku, count) => store.receive(sku, count).map(describe),
    .Ship(sku, count) => store.ship(sku, count).map(describe),
    .Price(sku, cents) => store.setPrice(sku, cents).map(describe),
    .Undo => store.undo().map((event) => `undone: ${describe(event)}`),
    .Redo => store.redo().map((event) => `redone: ${describe(event)}`),
    .Stock => .Ok(stockTable(store.sorted())),
    .Low => .Ok(stockTable(store.sorted().filter((item) => item.isLow()))),
    .Log => .Ok(history(store.log)),
  }
}

test "a line becomes a command" {
  const cases: [string, Command][] = [
    ["add rope 12.5 Climbing rope", .Add({ sku: "rope", name: "Climbing rope", cents: 1250 })],
    ["  ship  rope  3 ", .Ship("rope", 3)],
    ["undo", .Undo],
  ]
  for (const [line, command] of cases) {
    assertEqual(parse(line), .Ok(command))
  }
}

test "a wrong line says what is expected" {
  assertEqual(parse("ship rope"), .Err("usage: ship <article> <count>"))
  assertEqual(parse("ship rope many"), .Err("usage: ship <article> <count>"))
  assertEqual(parse("undo 3"), .Err("usage: undo"))
  assert(parse("sell rope") is .Err)
}

test "every command has a reader" {
  const samples = usages
    .values()
    .map(
      (usage) =>
        usage
          .replaceAll("<article>", "rope")
          .replaceAll("<price>", "1")
          .replaceAll("<count>", "1")
          .replaceAll("<name>", "Rope"),
    )
  for (const sample of samples) {
    assert(parse(sample) is .Ok, sample)
  }
}
```

There are two steps with a clear border. `parse` knows words and numbers, and never sees a
store. `run` knows the store, and never sees a word. A web page or a test can make a
`Command` directly and skip the first one.

- `read` matches on the name *and* on the number of arguments. Each wrong form falls through
  to `_ => null`, and `parse` answers with the usage of that command.
- `?? return null` inside an arm leaves `read` when a number is not a number.
- `run` has no `_` arm. Add a variant to `Command`, and the compiler shows this `match`.
- `.map(describe)` turns the event of a success into a text, and lets an error pass.

The table of usages and the `match` in `read` could drift apart. The last test keeps them
together: it builds a sample line from each usage and parses it.

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok a line becomes a command
ok a wrong line says what is expected
ok every command has a reader
ok a store survives the trip through JSON
ok a wrong type stops the reading, wrong values are collected
ok money is read and written exactly
ok an item lists all of its problems
ok a table is as wide as its cells
ok a change that breaks a rule changes nothing
ok undo walks back to the start, and redo returns
ok a new change forgets what was undone
```

## Step 6: the program

**Goal:** connect the parts. `src/main.cn` becomes:

<!-- test: write src/main.cn -->
```canoa
import { parse, run } from "./commands"
import { load, save } from "./document"
import { Store } from "./store"

type Session = { store: Store, out: string[] = [] }

fn play(document: string, lines: string[]): Result<Session, string> {
  let session: Session = { store: try load(document).mapErr((found) => found.join("\n")) }
  for (const line of lines) {
    const text = run(&session.store, try parse(line))
    session.out.push(try text.mapErr((error) => `${line}: ${error.message()}`))
  }
  return .Ok(session)
}

export fn main(args: string[]): int {
  const mode = args.first()
  if (args.length < 2 || mode != "show" && mode != "save") {
    print("usage: stock show|save <document> <command>...")
    return 2
  }
  match (play(args[1], args.slice(2))) {
    .Ok({ store, out }) => {
      print(mode == "save" ? save(store) : out.join("\n"))
      return 0
    }
    .Err(problem) => {
      print(problem)
      return 1
    }
  }
}
```

`play` is a chain of steps that can fail, and `try` keeps it short. Three error types meet
here: the `string[]` of `load`, the `string` of `parse` and the `StockError` of `run`.
`mapErr` turns the first and the last into a `string`, because from here on only a person
will read them.

A document to start with, `stock.json`:

<!-- test: write stock.json -->
```json
{
  "items": [
    { "sku": "tent", "name": "Tent for two", "cents": 18900, "count": 4, "reorderAt": 2 },
    { "sku": "rope", "name": "Climbing rope", "cents": 1250, "count": 20, "reorderAt": 5 },
    { "sku": "stove", "name": "Gas stove", "cents": 4995, "count": 1, "reorderAt": 1 }
  ]
}
```

<!-- test: shell -->
```sh
canoa run -- show "$(cat stock.json)" "ship rope 3" "price tent 175" stock
echo
canoa run -- show "$(cat stock.json)" "ship stove 2" || echo "exit status $?"
canoa run -- show "$(cat stock.json)" "ship stove" || echo "exit status $?"
```

<!-- test: stdout -->
```text
shipped 3 of rope
price of tent from 189.00 to 175.00
article  name              price  count   value
-------  ---------------  ------  -----  ------
rope     Climbing rope     12.50     17  212.50
stove    Gas stove (low)   49.95      1   49.95
tent     Tent for two     175.00      4  700.00
-------  ---------------  ------  -----  ------
total                                22  962.45

ship stove 2: 2 of stove wanted, 1 available
exit status 1
usage: ship <article> <count>
exit status 1
```

`version` and `log` are not in the file, because the type has defaults for them. A session
that saves writes a new file first and then replaces the old one. When a command fails, the
exit status is 1, `&&` stops, and `stock.json` stays as it was:

<!-- test: shell -->
```sh
canoa run -- save "$(cat stock.json)" "ship rope 3" > new.json && mv new.json stock.json
canoa run -- save "$(cat stock.json)" "receive tent 2" > new.json && mv new.json stock.json
canoa run -- show "$(cat stock.json)" log undo undo stock
```

<!-- test: stdout -->
```text
  1. shipped 3 of rope
  2. received 2 of tent
undone: received 2 of tent
undone: shipped 3 of rope
article  name              price  count    value
-------  ---------------  ------  -----  -------
rope     Climbing rope     12.50     20   250.00
stove    Gas stove (low)   49.95      1    49.95
tent     Tent for two     189.00      4   756.00
-------  ---------------  ------  -----  -------
total                                25  1055.95
```

These are three separate runs. The third one can undo what the first two did, because the
log travels in the document.

## Step 7: the same program on each target

**Goal:** show that the target makes no difference. Run the same session on two targets and
compare the bytes:

<!-- test: shell -->
```sh
for target in ts rust; do
  canoa run --target $target -- show "$(cat stock.json)" "ship rope 3" stock log > $target.txt
  canoa run --target $target -- save "$(cat stock.json)" "ship rope 3" >> $target.txt
done
cmp ts.txt rust.txt && echo "the outputs are equal"
```

<!-- test: stdout -->
```text
the outputs are equal
```

Tables, sums, JSON and error texts are the same. With the tools of Swift and Kotlin
installed, write `for target in ts rust swift kotlin` and compare each file with `ts.txt`.
For the tests, `canoa test` with no `--target` does this by itself: it runs them on all
targets of `canoa.json` and compares the results.

A program made only of functions from values to values moves to a phone or a server without
a change. What differs there is the edge: where the document comes from, and who shows the
text.

## What you built

- **One place for each rule.** `Item.problems` for one article, `Store.check` for the stock.
  A command, a file and undo all go through them.
- **Changes as values.** An event can be checked, applied, reversed, logged, saved and
  compared, because it is only data.
- **Errors as an enum** inside, and as text at the edge.
- **Copies as snapshots.** `const before = store` is all that a test or a transaction needs.

## Go further

1. **Deliveries.** Read a delivery note `[{"sku": "rope", "count": 5}, ...]` and receive all
   of it or nothing. Solved below.
2. **Movements.** From the log, calculate how much of each article came and went. Solved
   below.
3. **Search.** Add the command `find <text>`, which shows the articles whose name contains
   the text. Ignore upper and lower case.
4. **Order proposal.** Print what to order so that each low article reaches twice its
   `reorderAt`, with the cost.
5. **Names for groups.** Give an article an optional `group`, and print a table with one
   subtotal for each group. Old documents must still load.
6. **A shorter log.** Add `compact`, which empties the log. What can no longer be undone,
   and which event could say so in the history?
7. **CSV.** Write the stock as CSV. A name may contain a comma or a quote.
8. **A service.** Put the store behind HTTP, with the approach of
   [chapter 32](32-project-web.md). Which status fits each variant of `StockError`?

<details>
<summary>Answer to 1: deliveries</summary>

The module `src/delivery.cn`:

<!-- test: write src/delivery.cn -->
```canoa
import * as json from "std:json"
import { Store } from "./store"

type Line = { sku: string, count: int }

// Receive every line of a delivery note, or none. Gives the number of lines.
export fn receiveAll(&store: Store, note: string): Result<int, string[]> {
  const lines = match (json.decode<Line[]>(note)) {
    .Ok(lines) => lines,
    .Err({ path, message }) => {
      return .Err([`${path}: ${message}`])
    }
  }
  let next = store
  let problems: string[] = []
  for (const [i, { sku, count }] of lines.entries()) {
    match (next.receive(sku, count)) {
      .Ok(_) => {}
      .Err(error) => problems.push(`$[${i}]: ${error.message()}`),
    }
  }
  if (problems.length > 0) {
    return .Err(problems)
  }
  store = next
  return .Ok(lines.length)
}

test "a delivery arrives as a whole or not at all" {
  let store: Store = {}
  _ = store.add({ sku: "rope", name: "Rope", cents: 1250 })
  const before = store
  const wrong = `[{"sku": "rope", "count": 5}, {"sku": "tent", "count": 1}, {"sku": "rope", "count": 0}]`
  assertEqual(
    receiveAll(&store, wrong),
    .Err(["$[1]: there is no article tent", "$[2]: the count 0 is not positive"]),
  )
  assertEqual(store, before)
  assertEqual(receiveAll(&store, `[{"sku": "rope", "count": 5}]`), .Ok(1))
  assertEqual(store.find("rope").map((item) => item.count), .Ok(5))
}
```

`let next = store` is a copy, and all lines go to the copy. If one of them fails, the copy
is dropped. If all succeed, `store = next` replaces the original in one step. This is a
transaction, and it needs no code to roll back.

</details>

<details>
<summary>Answer to 2: movements</summary>

The module `src/movement.cn`:

<!-- test: write src/movement.cn -->
```canoa
import { Event } from "./store"

export type Movements = { received: Map<string, int> = Map(), shipped: Map<string, int> = Map() }

// How much of each article came and went.
export fn movements(log: Event[]): Movements {
  let found: Movements = {}
  for (const event of log) {
    match (event) {
      .Received(sku, count) => add(&found.received, sku, count),
      .Shipped(sku, count) => add(&found.shipped, sku, count),
      .Added(_) | .Removed(_) | .Priced(_, _, _) => {}
    }
  }
  return found
}

fn add(&totals: Map<string, int>, sku: string, count: int) {
  totals.set(sku, (totals.get(sku) ?? 0) + count)
}

test "movements add up" {
  const log: Event[] = [
    .Received("rope", 5),
    .Shipped("rope", 2),
    .Shipped("rope", 1),
    .Received("tent", 1),
  ]
  assertEqual(movements(log), {
    received: Map([["rope", 5], ["tent", 1]]),
    shipped: Map([["rope", 3]]),
  })
}
```

The last arm names the events that do not count, in place of `_`. A new kind of event, such
as `Lost`, then has to be considered here.

<!-- test: shell -->
```sh
canoa test --target ts | grep -E "delivery|movements"
canoa fmt --check
```

<!-- test: stdout -->
```text
ok a delivery arrives as a whole or not at all
ok movements add up
```

</details>

---

[Previous: Project: a calculator language](30-project-calculator.md) · [Contents](README.md) · [Next: Project: a web page and its service](32-project-web.md)
