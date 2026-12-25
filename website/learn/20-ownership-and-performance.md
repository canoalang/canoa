# 20. Ownership and performance

In Canoa each variable has its own value. That rule makes programs easy to reason about, and it
sounds slow: does `const b = a` copy a thousand records? Nearly always it does not. The compiler
starts from a copy at every store, proves which copies nobody could notice, and removes them.

This chapter shows the rules that decide, the command that lists the copies that stay, and the
few changes in your code that remove them. You write no lifetimes and no `move`. A program with
every copy in place gives the same result as one without: ownership is about speed only.

## Contents

- [What is free](#what-is-free)
- [What copies](#what-copies)
- [See the copies](#see-the-copies)
- [The reasons](#the-reasons)
- [Take a parameter over](#take-a-parameter-over)
- [Use a position, not an element](#use-a-position-not-an-element)
- [Read module state in place](#read-module-state-in-place)
- [Change in place](#change-in-place)
- [Copies in a loop](#copies-in-a-loop)
- [Changing a copy by mistake](#changing-a-copy-by-mistake)
- [A write that is lost](#a-write-that-is-lost)
- [Building text](#building-text)
- [Chains of array methods](#chains-of-array-methods)
- [Numbers](#numbers)
- [Other costs](#other-costs)
- [Measure first](#measure-first)
- [What comes out](#what-comes-out)
- [Reference](#reference)
- [Exercises](#exercises)

## What is free

Three things never copy:

1. **Reading.** `doc.pages[3].title.isEmpty` walks to the place and looks.
2. **Passing an argument.** A parameter is a view of the caller's value. A function that reads
   an array of a million elements gets no copy of it.
3. **The last use.** A value that nobody uses afterwards moves to its new place.

A `const` that names a part of another value is a second name, an *alias*, as long as the part
does not change while the name is used:

<!-- test: run -->
```canoa
type Page = { title: string, lines: string[] }

type Doc = { name: string, pages: Page[] }

fn longestPage(doc: Doc): int {
  let longest = 0
  for (const page of doc.pages) {
    const lines = page.lines
    if (lines.length > longest) {
      longest = lines.length
    }
  }
  return longest
}

fn load(): Doc {
  const cover: Page = { title: "Cover", lines: [] }
  const text: Page = { title: "Text", lines: ["one", "two"] }
  return { name: "book", pages: [cover, text] }
}

export fn main() {
  const doc = load()
  const same = doc
  print(longestPage(same))
}
```

```text
2
```

This program copies nothing at all. `cover` and `text` move into the array, the array moves into
the record, and the record moves out of `load`. `page` and `lines` are aliases. `same` is another
name for `doc`.

## What copies

A copy is needed when two names live at the same time and one of the values changes:

<!-- test: run -->
```canoa
export fn main() {
  let scores = [3, 1, 2]
  const before = scores
  scores.sort()
  print(before)
  print(scores)
}
```

```text
[3, 1, 2]
[1, 2, 3]
```

`before` must keep the old order, so the numbers are copied at `const before = scores`. Take the
line `print(before)` away and there is no copy.

Some values can never need one. A copy of these is as cheap as a copy of an `int`:

| Type | A copy costs |
| --- | --- |
| `bool`, `int`, `float`, `char`, fixed-width numbers, enums without payload | nothing |
| `string` | nothing on TypeScript, Swift and Kotlin; the bytes on Rust |
| records, tuples, arrays, maps, sets, enums with payload | each part, at every depth |

The rest of the chapter is about the last row.

## See the copies

`canoa check --copies` lists every copy that stays in a program. Here is a project to try it on:

<!-- test: shell -->
```sh
mkdir -p copies/src && cd copies
```

<!-- test: write canoa.json -->
```json
{
  "name": "copies",
  "src": "src",
  "main": "main.cn",
  "targets": { "ts": { "platform": "node" }, "rust": {} }
}
```

<!-- test: write src/main.cn -->
```canoa
type Draft = { title: string, lines: string[] }

fn orEmpty(draft: Draft): Draft {
  if (draft.lines.length == 0) {
    return { title: "empty", lines: ["(nothing)"] }
  }
  return draft
}

fn longest(texts: string[][]): string[] {
  let best = texts[0]
  for (const text of texts) {
    if (text.length > best.length) {
      best = text
    }
  }
  return best
}

export fn main() {
  const draft = orEmpty({ title: "a", lines: ["x"] })
  print(draft.title)
  print(longest([["a"], ["b", "c"]]))
}
```

<!-- test: shell -->
```sh
canoa check --copies 2>/dev/null
```

<!-- test: stdout -->
```text
src/main.cn:7:10  copy  param-stored  one Draft  draft
    `draft` is a read-only parameter, and only some paths of `orEmpty` store it
    fix: add `const d = draft` as the first line of `orEmpty`, and write `d` for `draft` in the body

src/main.cn:11:14  copy  param-stored  a list of string  texts[0]
    `texts` is a read-only parameter

src/main.cn:14:14  copy  param-stored  a list of string  text
    `texts` is a read-only parameter

3 copies: param-stored 3
```

Each entry has two or three lines. The first says where the copied value is, that it is a copy,
the reason, what is copied, and the source text. The second explains the reason in the words of
your program. Sometimes a third line has a fix. The last line of the output counts the reasons.

In an editor the same copies are the inlay hints `copy` ([chapter 28](28-toolchain.md#editors)).

A copy is no error, and most of them are right: the program asked for two values. Look for the
ones in a loop and the ones of large values, and leave the rest.

## The reasons

The list of reasons is closed. These are all of them:

| Reason | It means | The usual way out |
| --- | --- | --- |
| `used-later` | the source is used again after the store | use the old value first, or build the new one from it |
| `cannot-move` | an element, a map entry, module state or a `&` parameter keeps its value | read it in place |
| `changes-while-viewed` | the source changes while the new name lives | read what you need before the change |
| `param-stored` | a parameter, or a part of it, is stored | take it over, or store a position |
| `shared-across-call` | a call or an `await` may change the shared variable | read it after the call |
| `copy-in-out` | a value passed with `&` may also be used by its name | do not use both |
| `capture` | a lambda keeps its own value | capture only the part that it needs |
| `frozen-capture` | a lambda keeps a value that nobody changes any more; only Rust copies | nothing, or the same |
| `swift-payload` | the payload of a `public` enum changes in place, on Swift | nothing |
| `boundary` | a value crosses to or from native code; with `[rust]`, a generic function takes a view of a text or a list, or a value that becomes a new optional | [chapter 26](26-canoa-in-native-apps.md); on Rust, a function with the type `string` takes the value as it is |

The next sections remove the frequent ones.

## Take a parameter over

A parameter is read-only, and the caller may keep the value. So a function that stores its
parameter has to know whether the caller still needs it. The compiler reads the body: when
**every** path stores the whole parameter, the function *takes it over*. The caller then moves
the value in when it is done with it, and copies only when it is not.

`orEmpty` above stores `draft` on one path only, so it does not take it over, and it copies. The
`fix:` line says what to do: store the parameter first.

<!-- test: write src/main.cn -->
```canoa
type Draft = { title: string, lines: string[] }

fn orEmpty(draft: Draft): Draft {
  const d = draft
  if (d.lines.length == 0) {
    return { title: "empty", lines: ["(nothing)"] }
  }
  return d
}

fn withLine(draft: Draft, line: string): Draft {
  let next = draft
  next.lines.push(line)
  return next
}

fn renamed(draft: Draft, title: string): Draft {
  return { ...draft, title }
}

export fn main() {
  let draft = orEmpty({ title: "a", lines: ["x"] })
  draft = withLine(draft, "y")
  draft = renamed(draft, "b")
  print(draft)
}
```

<!-- test: shell -->
```sh
canoa check --copies && canoa run 2>/dev/null
```

<!-- test: stdout -->
```text
0 copies
{ title: "b", lines: ["x", "y"] }
```

`withLine` and `renamed` take their parameter over too: `let next = draft` and `{ ...draft }`
store it on every path. That is the useful pattern of this chapter: **a function that takes a
value and returns the next one costs nothing** when you write `draft = withLine(draft, "y")`.
You get the clear style of immutable updates at the price of a change in place.

The call `withLine(draft, "y")` with the old `draft` still in use later copies once, at the call,
because then you really want two drafts.

## Use a position, not an element

`longest` keeps the best element so far in a variable, and each time it finds a better one it
copies a whole list. The parameter `texts` keeps its elements, so they cannot move. Keep the
position:

<!-- test: write src/main.cn -->
```canoa
fn longest(texts: string[][]): int {
  let best = 0
  for (const i of 0..<texts.length) {
    if (texts[i].length > texts[best].length) {
      best = i
    }
  }
  return best
}

export fn main() {
  const texts = [["a"], ["b", "c"], ["d"]]
  const best = texts[longest(texts)]
  print(best)
}
```

<!-- test: shell -->
```sh
canoa check --copies && canoa run 2>/dev/null
```

<!-- test: stdout -->
```text
0 copies
["b", "c"]
```

`const best = texts[...]` is an alias in `main`, so even that line copies nothing.
`findIndex` does the same job for a condition: `find` gives you the element, which is a copy when
you store it, and `findIndex` gives you its place.

## Read module state in place

A top-level `let` lives as long as the program, so nothing can move out of it. A function that
returns a part of it has to copy that part:

<!-- test: write src/main.cn -->
```canoa
type Page = { title: string, rows: string[] }

let cache: Page = { title: "home", rows: ["a", "b"] }

fn page(): Page {
  return cache
}

fn rowCount(): int {
  return cache.rows.length
}

fn eachRow(f: (row: string) => void) {
  for (const row of cache.rows) {
    f(row)
  }
}

export fn main() {
  print(page().rows.length)
  print(rowCount())
  eachRow((row) => print(row))
}
```

<!-- test: shell -->
```sh
canoa check --copies
```

<!-- test: stdout -->
```text
src/main.cn:6:10  copy  cannot-move  one Page  cache
    `cache` is module state

src/main.cn:14:21  copy  shared-across-call  a list of string  cache.rows
    `f()` at line 15 may change `cache`

2 copies: cannot-move 1, shared-across-call 1
```

`page().rows.length` copies the whole page to count its rows. `rowCount` reads the same state in
place. When a caller wants to work with the content, pass the work in, as `eachRow` does.

The entry in `eachRow` is there because `f` could be any function, also one that changes `cache`
while the loop runs. The loop therefore walks over a list of its own. A `for` loop with the work
written in its body, and no call of an unknown function, needs none.

## Change in place

A parameter with `&` changes the caller's variable, and a method with `&self` changes its
receiver ([chapter 12](12-methods.md)). Nothing is copied, at any depth:

<!-- test: run -->
```canoa
type Player = { name: string, scores: int[] }

type Game = { players: Player[], round: int = 0 }

impl Game {
  fn play(&self, scores: int[]) {
    self.round += 1
    for (const i of 0..<scores.length) {
      self.players[i].scores.push(scores[i])
    }
  }
}

fn double(&scores: int[]) {
  for (&score of scores) {
    score *= 2
  }
}

export fn main() {
  let game: Game = { players: [{ name: "Ana", scores: [] }, { name: "Bob", scores: [] }] }
  game.play([3, 5])
  game.play([4, 1])
  double(&game.players[0].scores)
  for (&player of game.players) {
    player.name = player.name.toUpperCase()
  }
  print(game)
}
```

```text
{ players: [{ name: "ANA", scores: [6, 8] }, { name: "BOB", scores: [5, 1] }], round: 2 }
```

`for (&x of xs)` is the loop that changes each element where it is. Use it in place of
`xs = xs.map(...)` when the array is large and only a small part of each element changes.

Two `&` arguments of one call must not touch the same place, and the body of a `for (&x of xs)`
loop must not use `xs`. The compiler checks both
([CN3001](../errors/CN3001.md), [CN3003](../errors/CN3003.md)).

## Copies in a loop

One copy is rarely a problem. One copy in each round of a loop often is, so `canoa build` and
your editor warn about it without being asked. (Plain `canoa check` looks for errors only, and is
faster.)

<!-- test: write src/main.cn -->
```canoa
type State = { items: int[], version: int }

fn next(state: State): State {
  return { ...state, version: state.version + 1 }
}

export fn main() {
  let history: State[] = []
  let current: State = { items: [1, 2, 3], version: 0 }
  for (const _ of 0..<3) {
    history.push(current)
    current = next(current)
  }
  print(history.length)
}
```

<!-- test: shell -->
```sh
canoa check --copies 2>&1 >/dev/null | head -7
```

<!-- test: stdout -->
```text
warning[CN3102]: this copies a `State` in every round of the loop
  --> src/main.cn:11:18
   |
11 |     history.push(current)
   |                  ^^^^^^^
   |
   = note: `current` is used later at line 12
```

Here the copy is the point of the program: an undo history keeps old states. You can still make
it smaller. Keep what changed and not the whole state, for example a list of the changes and the
first state:

<!-- test: run -->
```canoa
enum Change { Add(item: int), RemoveLast }

fn apply(&items: int[], change: Change) {
  match (change) {
    .Add(item) => {
      items.push(item)
    }
    .RemoveLast => {
      const _ = items.pop()
    }
  }
}

fn replay(changes: Change[], count: int): int[] {
  let items: int[] = []
  for (const change of changes.slice(0, count)) {
    apply(&items, change)
  }
  return items
}

export fn main() {
  const changes: Change[] = [.Add(1), .Add(2), .RemoveLast, .Add(3)]
  for (const count of 0..=changes.length) {
    print(replay(changes, count))
  }
}
```

```text
[]
[1]
[1, 2]
[1]
[1, 3]
```

The warning is only about types with parts. A `string` that is copied in a loop gives none.

## Changing a copy by mistake

`let` with a part of another value gives you a new value, not a reference. TypeScript developers
expect the other thing, so the editor and `canoa build` say so with a hint:

<!-- test: hint CN3103 -->
```canoa
type User = { name: string, active: bool = false }

export fn main() {
  let users: User[] = [{ name: "Ana" }]
  users.push({ name: "Bob" })
  let user = users[0]
  user.active = true
  print(user)
  print(users[0].active)
}
```

When nothing reads the changed copy, the change has no effect at all, and that is an error:

<!-- test: error CN3007 -->
```canoa
type User = { name: string, active: bool = false }

export fn main() {
  let users: User[] = [{ name: "Ana" }]
  users.push({ name: "Bob" })
  let user = users[0]
  user.active = true
  print(users[0].active)
}
```

Write what you mean. To change the element, name it: `users[0].active = true`. To change all of
them, use `for (&user of users)`. To get a changed copy, say that you want one:
`let user = { ...users[0], active: true }`.

## A write that is lost

`&` gives a function the variable itself. When the same function also uses that variable by its
name, the two would disagree. Canoa then passes a temporary value and stores it back after the
call, on every target, and warns that the write by name is lost:

<!-- test: write src/main.cn -->
```canoa
let counter = 0

fn bumpTwice(&n: int) {
  n += 1
  counter += 10
}

export fn main() {
  bumpTwice(&counter)
  print(counter)
}
```

<!-- test: shell -->
```sh
canoa run 2>&1 | grep -v "^$"
```

<!-- test: stdout -->
```text
warning[CN3101]: `counter` is passed with `&`, and `bumpTwice` also uses `counter` by name: it sees the old value, and its write is lost
 --> src/main.cn:9:14
  |
5 |   counter += 10
  |   ------- `bumpTwice` writes `counter`
...
9 |   bumpTwice(&counter)
  |              ^^^^^^^
  |
  = note: Pass the value and return the new value, or remove the use of `counter` by name from `bumpTwice`.
0 errors, 1 warning
1
```

It can only happen with shared variables: module state, and a `let` that a
lambda changes. Use the parameter or the name, not both.

## Building text

A loop that adds to a string is fast on every target:

<!-- test: run -->
```canoa
fn csv(rows: [string, int][]): string {
  let out = "name,count\n"
  for (const [name, count] of rows) {
    out += `${name},${count}\n`
  }
  return out
}

export fn main() {
  print(csv([["pens", 12], ["cups", 3]]).trim())
}
```

```text
name,count
pens,12
cups,3
```

The text grows where it is. On Rust `out` is a `String` that each round pushes into, on Swift and
Kotlin it is a buffer until the `return`, and JavaScript engines do the same by themselves.

Do not read the text inside the loop. Kotlin strings cannot grow, so the buffer needs that
nothing looks at the text before the last `+=`. A loop with `if (out != "") { out += ", " }`
builds the text anew in each round there. Collect the parts and `join` them:

<!-- test: run -->
```canoa
fn list(names: string[]): string {
  return names.map((name) => `<${name}>`).join(", ")
}

export fn main() {
  print(list(["a", "b", "c"]))
}
```

```text
<a>, <b>, <c>
```

Two more details matter for a very long text:

- Write `out += a + b`, not `out = out + a + b`. The second form makes the text `out + a` first,
  and then another one.
- Between functions, pass a `TextWriter`. A helper with `&out: TextWriter` writes into the buffer
  of its caller, and no function returns a piece that is copied once more
  ([chapter 17](17-standard-library.md)).

To read a string, use `for (const c of text)`. It decodes one character after the other. No
target can jump to character number `i`, so a loop that searches from the start for each `i` is
slow. `text.chars()` gives an array when you need positions.

## Chains of array methods

`filter`, `map`, `flatMap` and the methods that end a chain, such as `reduce`, `some`, `count`
and `join`, become **one loop**. There is no list between the steps:

<!-- test: run -->
```canoa
type Item = { name: string, price: int, count: int }

fn total(items: Item[]): int {
  return items
    .filter((i) => i.count > 0)
    .map((i) => i.price * i.count)
    .reduce((sum, n) => sum + n, 0)
}

export fn main() {
  const items: Item[] = [
    { name: "pen", price: 2, count: 10 },
    { name: "cup", price: 7, count: 0 },
    { name: "bag", price: 30, count: 1 },
  ]
  print(total(items))
  print(items.count((i) => i.count == 0))
}
```

```text
50
1
```

So write the clear version. One habit is worth changing: `xs.filter(f).length` says "make a list
and count it", and `xs.count(f)` says "count". The compiler suggests it:

<!-- test: warning CN9007 -->
```canoa
export fn main() {
  const numbers = [1, 2, 3, 4]
  print(numbers.filter((n) => n % 2 == 0).length)
}
```

A chain that you store in a `const` ends there: `const cheap = items.filter(f)` builds a list,
and it copies the elements that it keeps.

Choose the collection by what you ask of it. `xs.includes(x)` walks the array, so asking it once
for each element of another array takes the product of the two lengths. A `Set` answers at once:

<!-- test: run -->
```canoa
fn shared(a: string[], b: string[]): string[] {
  const seen = Set(b)
  return a.filter((x) => seen.has(x))
}

export fn main() {
  print(shared(["a", "b", "c"], ["c", "a", "x"]))
}
```

```text
["a", "c"]
```

## Numbers

`int` traps when a result does not fit. The check costs something in a loop that does nothing
but arithmetic: 1.3 to 2 times the time on the native targets. The fixed-width types wrap and
have no check. Use them for hashes, checksums, pixels and random generators, where wrapping is
what you want anyway:

<!-- test: run -->
```canoa
fn fnv(text: string): u32 {
  let hash = u32(2166136261)
  for (const c of text) {
    hash = (hash ^ u32(c.code)) * u32(16777619)
  }
  return hash
}

export fn main() {
  print(fnv("canoa"))
  print(fnv("Canoa"))
}
```

```text
300834061
3122935725
```

Do not use `i64` and `u64` without a reason. JavaScript has no fast 64-bit integer, so they are
`bigint` there, up to 65 times slower than `number`. `int` is exact to ±2^53 and fast everywhere.

## Other costs

- **A call of a function value** costs about 3 times a direct call on Rust. In the hottest loop,
  call a named `fn`. A lambda that you write directly in `map` or `filter` costs nothing extra.
- **`Map` and `Set` keep the order of insertion**, which costs about 1.25 times on Rust. The
  order is part of the result on each target.
- **`==` on short equal strings** costs a few nanoseconds more on Swift, because Swift compares
  by meaning and Canoa by characters. As a key in hot code, an enum or an `int` is faster.
- **A value from native code is checked** when it comes in. [Chapter
  26](26-canoa-in-native-apps.md) says which types need no check.

The guide [Performance costs](../guide/performance.md) has the full list with the measurements.

## Measure first

A guess about speed is wrong more often than not. Measure with the clock that never goes back:

<!-- test: run -->
```canoa
import * as time from "std:time"

fn work(n: int): int {
  let sum = 0
  for (const i of 0..<n) {
    sum = (sum + i * i) % 1000003
  }
  return sum
}

export fn main() {
  const start = time.monotonic()
  const result = work(200_000)
  const elapsed = time.monotonic() - start
  print(result)
  print(elapsed < 5000.0)
}
```

```text
784002
true
```

Print the result of the work, as here: a compiler may remove work whose result nobody uses. Use
`canoa run --release` for a measurement, run it several times, and take the smallest time.

To see how much the ownership pass does for a program, run it with `--ownership off`. Every store
copies then, and the output is the same:

<!-- test: shell -->
```sh
canoa run --ownership on 2>/dev/null > on.txt
canoa run --ownership off 2>/dev/null > off.txt
cmp on.txt off.txt && echo same
```

<!-- test: stdout -->
```text
same
```

## What comes out

The code that Canoa writes is readable, and it shows what is a view and what moves. Build a small
module for Rust:

<!-- test: write src/main.cn -->
```canoa
type Page = { title: string, lines: string[] }

fn count(page: Page): int {
  return page.lines.length
}

fn titled(page: Page, title: string): Page {
  return { ...page, title }
}

fn add(&page: Page, line: string) {
  page.lines.push(line)
}

export fn main() {
  let page = titled({ title: "", lines: [] }, "home")
  add(&page, "one")
  print(count(page))
}
```

<!-- test: shell -->
```sh
canoa build --target rust --out-dir out 2>/dev/null
grep -E "^fn (count|titled|add)" out/main.cn.rs
```

<!-- test: stdout -->
```text
fn count(page: &Page) -> i64 {
fn titled(page: Page, title: String) -> Page {
fn add(page: &mut Page, line: String) {
```

- `count` only reads, so it borrows: `&Page`.
- `titled` stores the page on every path, so it takes it over: `Page`.
- `add` changes it: `&mut Page`.
- A text that is stored is a `String`, whole. One that is only read would be a `&str`.

These are the signatures that a Rust programmer would write. You wrote none of the signs: the
compiler reads them from the body, and `&` is the only one that a caller has to see.

## Reference

| Question | Answer |
| --- | --- |
| list the copies | `canoa check --copies` |
| one file only | `canoa check --copies src/main.cn` |
| for a script | `canoa check --copies --message-format json` |
| compare without the pass | `canoa run --ownership off` |
| a function that stores its parameter | store it on every path: `const d = draft` first |
| the next version of a value | `value = next(value)` |
| the best element | keep its index |
| change all elements | `for (&x of xs)` |
| a part of module state | read it where it is, or pass a function in |
| text in a loop | `out += ...`, no read of `out` before the end |
| text from many functions | `&out: TextWriter` |
| count | `xs.count(f)` |
| look up many times | `Set` or `Map` |
| arithmetic that may wrap | `u32`, `i32` and the others |

| Code | Says |
| --- | --- |
| [CN3007](../errors/CN3007.md) | a changed copy is never read: the change does nothing |
| [CN3101](../errors/CN3101.md) | a write by name is lost, because the variable is also passed with `&` |
| [CN3102](../errors/CN3102.md) | a copy in every round of a loop |
| [CN3103](../errors/CN3103.md) | the program changes a copy, and the original keeps its value |
| [CN9007](../errors/CN9007.md) | `filter(f).length` can be `count(f)` |

## Exercises

**1.** Which lines copy something, and why?

```canoa
type Team = { name: string, members: string[] }

export fn main() {
  let team: Team = { name: "a", members: ["Ana"] }
  const members = team.members
  print(members.length)
  const old = team
  team.members.push("Bob")
  print(old.members.length)
  const last = team
  print(last)
}
```

<details><summary>Answer</summary>

Only `const old = team`. The next line changes `team` while `old` is still used
(`changes-while-viewed`). `members` is an alias, because nothing changes `team` while it lives:
its last use comes before the `push`. `last` is an alias too.

</details>

**2.** `best` copies a record in the loop. Write it so that `canoa check --copies` prints
`0 copies` for the function, and return the name of the winner.

```canoa
type Player = { name: string, scores: int[] }

fn sum(scores: int[]): int {
  return scores.reduce((total, n) => total + n, 0)
}

fn best(players: Player[]): string {
  let winner = players[0]
  for (const player of players) {
    if (sum(player.scores) > sum(winner.scores)) {
      winner = player
    }
  }
  return winner.name
}

export fn main() {
  print(best([{ name: "Ana", scores: [1, 2] }, { name: "Bob", scores: [9] }]))
}
```

<details><summary>Answer</summary>

Keep the index and the best sum. The second variable also saves the repeated work:

<!-- test: run -->
```canoa
type Player = { name: string, scores: int[] }

fn sum(scores: int[]): int {
  return scores.reduce((total, n) => total + n, 0)
}

fn best(players: Player[]): int {
  let winner = 0
  let most = sum(players[0].scores)
  for (const i of 1..<players.length) {
    const total = sum(players[i].scores)
    if (total > most) {
      winner = i
      most = total
    }
  }
  return winner
}

export fn main() {
  const players: Player[] = [{ name: "Ana", scores: [1, 2] }, { name: "Bob", scores: [9] }]
  print(players[best(players)].name)
}
```

```text
Bob
```

A function that returns `players[winner].name` would copy one string on Rust. Returning the
index copies nothing.

</details>

**3.** A reducer gets a state and an action and returns the next state. Write it so that a program
that calls `state = reduce(state, action)` copies nothing.

<details><summary>Answer</summary>

Take the state over in the first line, change your own value, and return it:

<!-- test: run -->
```canoa
type Todo = { title: string, done: bool = false }

type State = { todos: Todo[], saved: int = 0 }

enum Action { Add(title: string), Toggle(index: int), Save }

fn reduce(state: State, action: Action): State {
  let next = state
  match (action) {
    .Add(title) => {
      next.todos.push({ title })
    }
    .Toggle(index) => {
      next.todos[index].done = !next.todos[index].done
    }
    .Save => {
      next.saved = next.todos.count((todo) => todo.done)
    }
  }
  return next
}

export fn main() {
  let state: State = { todos: [] }
  const actions: Action[] = [.Add("write"), .Add("test"), .Toggle(0), .Save]
  for (const action of actions) {
    state = reduce(state, action)
  }
  print(state)
}
```

```text
{ todos: [{ title: "write", done: true }, { title: "test", done: false }], saved: 1 }
```

`let next = state` stores the whole parameter on every path, so `reduce` takes it over. The only
copy on Rust is the title of the action, because `actions` is still walked.

</details>

**4.** Change the function so that it has no read of `out` in the loop, and keep its result.

```canoa
fn path(parts: string[]): string {
  let out = ""
  for (const part of parts) {
    if (out.isEmpty) {
      out += part
    } else {
      out += `/${part}`
    }
  }
  return out
}

export fn main() {
  print(path(["usr", "local", "bin"]))
}
```

<details><summary>Answer</summary>

`join` is the answer in a real program. With a loop, a flag remembers whether something was
written:

<!-- test: run -->
```canoa
fn path(parts: string[]): string {
  let out = ""
  let first = true
  for (const part of parts) {
    if (!first) {
      out += "/"
    }
    first = false
    out += part
  }
  return out
}

export fn main() {
  print(path(["usr", "local", "bin"]))
  print(["usr", "local", "bin"].join("/"))
}
```

```text
usr/local/bin
usr/local/bin
```

</details>

---

[Previous: Generics and capabilities](19-generics.md) · [Contents](README.md) · [Next: State and closures](21-state-and-closures.md)
