# 21. State and closures

Values in Canoa are copied, so two names never see one object by accident. A program still
needs some state that several functions see: a cache, a list of listeners, the current user.
There are three ways to share such a value, and each one is visible in the source: a `let` at
the top of a module, a closure, and an `&` parameter.

This chapter shows when state starts, who can change it, and how to keep it small and
testable.

## Contents

- [Three ways to share](#three-ways-to-share)
- [Module state](#module-state)
- [When a binding gets its value](#when-a-binding-gets-its-value)
- [Cycles between initializers](#cycles-between-initializers)
- [Effects do not belong in an initializer](#effects-do-not-belong-in-an-initializer)
- [Reading state gives a copy](#reading-state-gives-a-copy)
- [Closures share variables](#closures-share-variables)
- [Freeze a value](#freeze-a-value)
- [Closures in loops](#closures-in-loops)
- [Objects made of closures](#objects-made-of-closures)
- [Subscriptions](#subscriptions)
- [What a closure cannot hold](#what-a-closure-cannot-hold)
- [A change that is lost](#a-change-that-is-lost)
- [Pure step, small state](#pure-step-small-state)
- [Tests of code with state](#tests-of-code-with-state)
- [Tasks, isolates and native objects](#tasks-isolates-and-native-objects)
- [Reference](#reference)
- [Exercises](#exercises)

## Three ways to share

In TypeScript every object is shared: `const b = a` gives a second name for one object, and a
change through `b` shows in `a`. In Canoa `b` is its own value. You choose sharing by the
form that you write:

| Form | Who sees the changes | Lives |
| --- | --- | --- |
| `fn add(&cart: Cart)` | the caller, during the call | as long as the call |
| a closure over a local `let` | the lambdas and the function that made them | as long as a lambda lives |
| a `let` at the top of a module | every function of the module | as long as the program |

Take the first one that works. A function that takes a value and returns a new one needs none
of them.

<!-- test: run -->
```canoa
type Cart = { items: string[] = [] }

let saved: Cart = {}

fn add(&cart: Cart, item: string) {
  cart.items.push(item)
}

fn save(cart: Cart) {
  saved = cart
}

export fn main() {
  let cart: Cart = {}
  const undo = () => {
    cart.items.pop()
  }
  add(&cart, "paddle")
  add(&cart, "rope")
  save(cart)
  undo()
  print(cart)
  print(saved)
}
```

```text
{ items: ["paddle"] }
{ items: ["paddle", "rope"] }
```

`add` changes the variable of its caller. `undo` changes the same variable, because it
captures it. `saved` has its own value: `undo` does not reach it.

[Chapter 2](02-values-and-variables.md#changing-a-value-of-the-caller) explains `&`. The rest
of this chapter is about the other two.

## Module state

A `let` at the top level is state of the module. Its functions read and change it, and other
modules go through those functions:

<!-- test: file session.cn -->
```canoa
export type User = { id: int, name: string }

let user: User? = null

let visits = 0

export fn login(name: string) {
  visits += 1
  user = { id: visits, name }
}

export fn logout() {
  user = null
}

export fn currentUser(): User? {
  return user
}

export fn visitCount(): int {
  return visits
}
```

<!-- test: run -->
```canoa
import { currentUser, login, logout, visitCount } from "./session"

export fn main() {
  login("Ana")
  print(currentUser()?.name)
  logout()
  login("Bia")
  print(currentUser()?.name)
  print(visitCount())
}
```

```text
Ana
Bia
2
```

There is one copy of this state in the program, however many modules import it.

You can write `export let`, and then every module can read the variable and also assign to it.
This is different from TypeScript, where an import is read-only:

<!-- test: file clock.cn -->
```canoa
export let ticks = 0

export fn tick() {
  ticks += 1
}
```

<!-- test: run -->
```canoa
import { tick, ticks } from "./clock"

export fn main() {
  tick()
  ticks = 10
  tick()
  print(ticks)
}
```

```text
11
```

So a `let` is better private, with functions around it: they decide which changes exist. With
`tick` alone, the number could only grow by one.

Module state is right when the program really has one of the thing: one cache, one
configuration, one list of routes. When there can be two, such as two carts or two games,
make a type and give the value to the functions. The code is then also easier to test.

## When a binding gets its value

An import runs nothing. A top-level `const` or `let` gets its value at its **first use**, and
only once:

<!-- test: run -->
```canoa
const LIMIT = 3

const squares: int[] = build()

fn build(): int[] {
  print("building the table")
  return [0, 1, 2, 3].map((n) => n * n)
}

export fn main() {
  print(`limit ${LIMIT}`)
  print(squares[2])
  print(squares[3])
}
```

```text
limit 3
building the table
4
9
```

- `LIMIT` is a literal. It is a native constant: no work happens at any time.
- `squares` calls a function, so it is **lazy**. The first use runs `build`, and the later
  ones read the stored value.
- When nothing uses `squares`, `build` never runs. An expensive table costs nothing in a
  program that does not need it.

The order of the declarations and of the imports does not matter. What counts is the first
use while the program runs. The rule is the same on the four targets, although Rust, Swift,
Kotlin and JavaScript modules each start in another way.

## Cycles between initializers

Two initializers can need each other. No order works then, and the program traps with the
name:

<!-- test: run 70 -->
```canoa
const width: int = height * 2

const height: int = width.div(2)

export fn main() {
  print("start")
  print(width)
}
```

```text
start
```

Standard error has the line `canoa: trap: width is used while it is being initialized`, and
the exit status is 70. In JavaScript the same mistake is a `ReferenceError` in ES modules and
often a silent `undefined` in CommonJS, depending on which file loads first.

An initializer that traps, for example with an index out of range, fails the binding for good.
A program that is still running after that, such as a server that lost one request, gets
`initializer of <name> failed` at each later use. So an initializer should do work that cannot
fail. Work that can fail belongs in a function that returns a `Result`
([chapter 13](13-errors.md)).

## Effects do not belong in an initializer

A reader expects the time below to be the start of the program. It is the time of the first
use, so the compiler warns:

<!-- test: warning CN3104 -->
```canoa
import * as time from "std:time"

const started = time.monotonic()

export fn main() {
  const ms = time.monotonic() - started
  print(ms < 1000)
}
```

`started` gets its value in the middle of the subtraction, after the clock was read for the
left side. The difference is never positive. Give the variable an empty start, and do the work
in `main`:

<!-- test: run -->
```canoa
import * as time from "std:time"

let started = 0.0

fn uptime(): float {
  return time.monotonic() - started
}

export async fn main() {
  started = time.monotonic()
  await time.sleep(20)
  print(uptime() >= 19)
}
```

```text
true
```

The warning CN3104 comes for a call of `print`, of the clock, of the environment or of native
code in the initializer, and when the initializer reads or changes a top-level `let`. A
`spawn` there is the error [CN3010](../errors/CN3010.md): a task starts in `main`, or in a
function that `main` calls.

## Reading state gives a copy

A function that returns module state gives the value of that moment:

<!-- test: run -->
```canoa
type Todo = { id: int, title: string, done: bool = false }

let todos: Todo[] = []

fn add(title: string): int {
  const id = todos.length + 1
  todos.push({ id, title })
  return id
}

fn finish(id: int): bool {
  const i = todos.findIndex((todo) => todo.id == id) ?? return false
  todos[i].done = true
  return true
}

fn all(): Todo[] {
  return todos
}

fn openCount(): int {
  return todos.count((todo) => !todo.done)
}

export fn main() {
  const id = add("buy rope")
  add("fix the seat")
  const before = all()
  print(finish(id))
  print(finish(99))
  print(before.map((todo) => todo.done))
  print(all().map((todo) => todo.done))
  print(openCount())
}
```

```text
true
false
[false, false]
[true, false]
1
```

`before` is a snapshot: nobody can change it later, and nobody can change `todos` through it.
In TypeScript you would write `structuredClone` or a `readonly` type for this, and hope that
each caller respects it.

The copy has a cost when the state is large. `openCount` reads the state where it is and
copies nothing, so for one number out of a large list write a function like it.
[Chapter 20](20-ownership-and-performance.md) shows how to list the copies of a program.

## Closures share variables

A lambda captures **variables**, not values. When one of them is a `let`, the lambda and the
code around it see each change of the other:

<!-- test: run -->
```canoa
export fn main() {
  let count = 1
  const show = () => print(`count is ${count}`)
  const double = () => {
    count *= 2
  }
  show()
  count = 10
  show()
  double()
  print(count)
}
```

```text
count is 1
count is 10
20
```

The variable lives as long as a lambda that uses it, also after the function has returned.
Each call of the function makes a new one:

<!-- test: run -->
```canoa
fn idMaker(prefix: string): () => string {
  let last = 0
  return () => {
    last += 1
    return `${prefix}-${last}`
  }
}

export fn main() {
  const order = idMaker("order")
  const invoice = idMaker("invoice")
  const alsoOrder = order
  print([order(), order(), invoice(), alsoOrder()])
}
```

```text
["order-1", "order-2", "invoice-1", "order-3"]
```

`order` and `invoice` have separate counters. `alsoOrder` is a copy of the function value, and
a function value stands for its variables: a copy of it shares them. In portable code, only a
function value and a `Task` behave like this. A copy of every other value is independent.

## Freeze a value

A `const` cannot change, so a lambda that captures a `const` always sees the same value. Make
one to keep the value of now:

<!-- test: run -->
```canoa
type Page = { title: string, tags: string[] }

fn describe(page: Page): () => string {
  return () => `${page.title} ${page.tags}`
}

export fn main() {
  let page: Page = { title: "Home", tags: ["a"] }
  const now = page
  const live = () => page.title
  const frozen = () => now.title
  const described = describe(page)
  page.title = "Start"
  page.tags.push("b")
  print(live())
  print(frozen())
  print(described())
}
```

```text
Start
Home
Home ["a"]
```

- `live` captures the `let` and sees the change.
- `frozen` captures `now`, which has the value of the moment when it was made.
- `described` captures a parameter. A parameter is a value of its own, so the caller cannot
  change it from outside.

In TypeScript `now` would be a second name for one object, and all three would print the new
title. Here the depth does not matter: `page.tags.push("b")` does not reach `now` either.

The compiler copies only when it must. When nothing can change the source after the capture,
TypeScript, Swift and Kotlin share it and only Rust makes a copy.

## Closures in loops

The variable of a `for` loop is new in each round, so each lambda has its own. A `let` outside
of the loop is one variable:

<!-- test: run -->
```canoa
export fn main() {
  let perRound: (() => int)[] = []
  for (const i of 0..<3) {
    perRound.push(() => i * 10)
  }
  print(perRound.map((f) => f()))

  let shared: (() => int)[] = []
  let n = 0
  while (n < 3) {
    shared.push(() => n * 10)
    n += 1
  }
  print(shared.map((f) => f()))
}
```

```text
[0, 10, 20]
[30, 30, 30]
```

In the `while` loop write `const current = n` in the body and capture `current`.

## Objects made of closures

Several lambdas over the same variables make an object with private state. Return them in a
record:

<!-- test: run -->
```canoa
type Store<T> = { get: () => T, set: (value: T) => void }

fn store<T extends Equatable>(initial: T, onChange: (value: T) => void): Store<T> {
  let value = initial
  return {
    get: () => value,
    set: (next) => {
      if (next != value) {
        value = next
        onChange(next)
      }
    },
  }
}

export fn main() {
  const size = store(12, (value) => print(`size is now ${value}`))
  size.set(12)
  size.set(14)
  print(size.get())

  const names = store<string[]>([], (value) => print(value))
  const alsoNames = names
  alsoNames.set(["Ana"])
  print(names.get())
}
```

```text
size is now 14
14
["Ana"]
["Ana"]
```

Nothing outside of `store` can reach `value` except through the two functions. And because a
function value shares its variables, `names` and `alsoNames` are one store. Such a record is
the Canoa form of an object with identity: pass it to as many places as you like, and all of
them see one state.

A record with `impl` is the other way to write an object. Compare them:

| | a record with `impl` | a record of closures |
| --- | --- | --- |
| a copy | is independent | shares the state |
| `==`, `print`, JSON | work | do not: a function has none of them |
| who can change it | the owner of a `let`, or a function with `&` | everyone who has the record |
| cost of a call | a direct call | a call through a function value, which is slower |

Use `impl` ([chapter 12](12-methods.md)) by default. Use closures when several parts of the
program must hold the same thing, or when the caller chooses the behaviour:

<!-- test: run -->
```canoa
type Logger = { info: (text: string) => void, lines: () => string[] }

fn silent(): Logger {
  return { info: (_) => {}, lines: () => [] }
}

fn memory(limit: int): Logger {
  let kept: string[] = []
  return {
    info: (text) => {
      kept.push(text)
      if (kept.length > limit) {
        kept.shift()
      }
    },
    lines: () => kept,
  }
}

fn work(log: Logger) {
  for (const step of ["load", "check", "save"]) {
    log.info(step)
  }
}

export fn main() {
  const log = memory(2)
  work(log)
  work(silent())
  print(log.lines())
}
```

```text
["check", "save"]
```

`work` does not know which logger it has. TypeScript would use an `interface` here; Canoa 0.1
has none, and a record of functions does the same work.

## Subscriptions

A list of listeners is state that holds functions. Keep it at the top of a module, and give
back a function that removes the listener:

<!-- test: run -->
```canoa
type Listener = (topic: string) => void

let listeners: Map<int, Listener> = Map()

let nextId = 0

fn subscribe(listener: Listener): () => void {
  nextId += 1
  const id = nextId
  listeners.set(id, listener)
  return () => {
    listeners.delete(id)
  }
}

fn emit(topic: string) {
  for (const listener of listeners.values()) {
    listener(topic)
  }
}

export fn main() {
  let seen: string[] = []
  const stop = subscribe((topic) => {
    seen.push(topic)
  })
  subscribe((topic) => print(`got ${topic}`))
  emit("open")
  stop()
  emit("close")
  print(seen)
  print(listeners.size)
}
```

```text
got open
got close
["open"]
1
```

- Two functions cannot be compared with `==`, so `unsubscribe(listener)` is not possible. An
  id does that work.
- `listeners.values()` is an array of its own. A listener may stop itself or subscribe another
  one while `emit` runs, and the loop is not disturbed.
- `const id = nextId` freezes the number. A lambda that used `nextId` would delete the newest
  listener.

When a program needs several independent sources, put the listeners in a record with `&self`
methods:

<!-- test: run -->
```canoa
type Signal<T> = { listeners: ((value: T) => void)[] = [] }

impl Signal<T> {
  fn listen(&self, listener: (value: T) => void) {
    self.listeners.push(listener)
  }

  fn send(self, value: T) {
    self.listeners.forEach((listener) => listener(value))
  }
}

type Boat = { moved: Signal<int>, position: int = 0 }

impl Boat {
  fn paddle(&self, meters: int) {
    self.position += meters
    self.moved.send(self.position)
  }
}

export fn main() {
  let boat: Boat = { moved: {} }
  let best = 0
  boat.moved.listen((position) => print(`at ${position} m`))
  boat.moved.listen((position) => {
    best = Math.max(best, position)
  })
  boat.paddle(5)
  boat.paddle(-2)
  print(`best ${best}, now ${boat.position}`)
}
```

```text
at 5 m
at 3 m
best 5, now 3
```

## What a closure cannot hold

Two rules keep closures safe on targets without a garbage collector.

**A shared local variable holds no functions.** A lambda that sits in a variable that the
lambda itself captures would keep itself alive for ever in Rust. The compiler refuses the type
of such a variable:

<!-- test: error CN3008 -->
```canoa
export fn main() {
  let handlers: (() => void)[] = []
  const add = (text: string) => {
    handlers.push(() => print(text))
  }
  add("one")
  for (const handler of handlers) {
    handler()
  }
}
```

Two ways out: a top-level `let`, as in `listeners` above, or no lambda around the variable, as
in `Signal`. A generic closure such as `store` asks for `T extends Equatable`; a function has
no equality, so this constraint also keeps functions out of `value`.

**A lambda does not keep an `&` place.** The place belongs to the caller, and the lambda may
live longer than the call:

<!-- test: error CN3005 -->
```canoa
fn adder(&total: int): (n: int) => void {
  return (n) => {
    total += n
  }
}

export fn main() {
  let total = 0
  const add = adder(&total)
  add(5)
  print(total)
}
```

Make the lambda where the variable is, or return the new value from a function. A lambda that
is only called on the spot, as in `items.forEach((item) => { total += item })`, may change an
`&` parameter.

## A change that is lost

A copy that you change and do not read again is an error, because the program does less than
it says. It happens most often with state that comes from a function or from a `const`-like
view:

<!-- test: error CN3007 -->
```canoa
type Settings = { theme: string, size: int }

let settings: Settings = { theme: "light", size: 12 }

fn enlarge() {
  let mine = settings
  mine.size += 2
}

export fn main() {
  enlarge()
  print(settings)
}
```

Write `settings.size += 2`. The message says so.

The other case is a call that changes the same variable in two ways. `&total` lends the
variable to `addAll`, and `note` changes it by its name at the same time:

<!-- test: run -->
```canoa
let total = 0

fn note() {
  total += 100
}

fn addAll(&sum: int, xs: int[]) {
  for (const x of xs) {
    sum += x
    note()
  }
}

export fn main() {
  addAll(&total, [1, 2])
  print(total)
}
```

```text
3
```

The call works on a temporary, which is stored back at the end, so the 200 of `note` are lost.
`canoa run`, `canoa build` and `canoa check --copies` give the warning
[CN3101](../errors/CN3101.md) for it; a plain `canoa check` does not look for it. Use module
state by its name or pass it with `&`, not both.

## Pure step, small state

The best state is one variable and one function that computes its next value. The function is
pure: from an old state and an action to a new state. The variable is changed in one place.

<!-- test: run -->
```canoa
type Editor = { text: string = "", undo: string[] = [], redo: string[] = [] }

enum Action { Type(text: string), Undo, Redo }

fn step(old: Editor, action: Action): Editor {
  match (action) {
    .Type(text) => {
      return { text: `${old.text}${text}`, undo: [...old.undo, old.text] }
    }
    .Undo => {
      const text = old.undo.last() ?? return old
      return { text, undo: old.undo.slice(0, -1), redo: [...old.redo, old.text] }
    }
    .Redo => {
      const text = old.redo.last() ?? return old
      return { text, undo: [...old.undo, old.text], redo: old.redo.slice(0, -1) }
    }
  }
}

let editor: Editor = {}

fn dispatch(action: Action) {
  editor = step(editor, action)
  print(`${action}: "${editor.text}"`)
}

export fn main() {
  const actions: Action[] = [.Type("can"), .Type("oa"), .Undo, .Undo, .Undo, .Redo, .Type("t")]
  for (const action of actions) {
    dispatch(action)
  }
  print(editor)
}
```

```text
Type("can"): "can"
Type("oa"): "canoa"
Undo: "can"
Undo: ""
Undo: ""
Redo: "can"
Type("t"): "cant"
{ text: "cant", undo: ["", "can"], redo: [] }
```

Old states cannot change, so undo is only a list of them. `step` has no state, and a test of
it is one line.

## Tests of code with state

All tests of a run see the same module state, in the order of the file. Two habits keep them
independent.

**Pass in what changes.** A function type for the clock, the random numbers or the storage
costs one parameter, and a test gives its own. This limiter allows a number of calls in each
window of time:

<!-- test: test -->
```canoa
fn limiter(max: int, windowMs: int, now: () => int): () => bool {
  let start = now()
  let used = 0
  return () => {
    if (now() - start >= windowMs) {
      start = now()
      used = 0
    }
    if (used >= max) {
      return false
    }
    used += 1
    return true
  }
}

test "two calls in each second" {
  let clock = 5000
  const allow = limiter(2, 1000, () => clock)
  assertEqual([allow(), allow(), allow()], [true, true, false])
  clock += 999
  assert(!allow())
  clock += 1
  assert(allow())
}

test "each limiter has its own state" {
  const first = limiter(1, 1000, () => 0)
  const second = limiter(1, 1000, () => 0)
  assert(first())
  assert(second())
  assert(!first())
}
```

```text
ok two calls in each second
ok each limiter has its own state
```

The real program passes `time.now`.

**Reset module state.** When the state must be in the module, write a private function that
sets every variable to its start, and call it first in each test:

<!-- test: test -->
```canoa
let scores: Map<string, int> = Map()

let best: string? = null

fn reset() {
  scores.clear()
  best = null
}

fn score(name: string, points: int) {
  const sum = (scores.get(name) ?? 0) + points
  scores.set(name, sum)
  const leader = best
  if (leader == null || sum > (scores.get(leader) ?? 0)) {
    best = name
  }
}

test "the first score is the best" {
  reset()
  score("Ana", 1)
  assertEqual(best, "Ana")
}

test "scores add up" {
  reset()
  score("Bia", 3)
  score("Caio", 2)
  score("Caio", 2)
  assertEqual(best, "Caio")
  assertEqual(scores.size, 2)
}
```

```text
ok the first score is the best
ok scores add up
```

Without `reset`, `scores.size` in the second test would be 3.

## Tasks, isolates and native objects

**Tasks.** All tasks of a program see the same module state. Only one of them runs at a time,
and it changes only at an `await`, so there are no locks. What you read before an `await` can
be old after it. [Chapter 18](18-async.md#shared-state) has the rules and examples.

**Isolates.** An isolate is one thread of Canoa code with its own module state. In 0.1 a
program has one isolate, also when it is a server, so module state is state of the whole
process. On TypeScript each page and each worker of a browser loads the program again and has
its own. A program with several isolates is planned for later.

**Native objects.** A value of an `extern type`, such as a file handle or a view, is a
reference to an object of the target. It is shared when you copy it, as in the native
language. [Chapter 24](24-calling-native-code.md) is about them.

## Reference

| Form | Meaning |
| --- | --- |
| `let x = 0` at the top | state of the module |
| `export let x = 0` | every module reads and changes it |
| `const t = build()` at the top | built at the first use, one time |
| `() => x` over a `let` | shares the variable |
| `() => x` over a `const` or a parameter | has a value that cannot change |
| `const now = x`, then `() => now` | freezes the value |
| `fn f(): () => int { let n = 0 ... }` | private state, new for each call of `f` |

| Diagnostic | Says |
| --- | --- |
| [CN3005](../errors/CN3005.md), error | a lambda keeps an `&` place |
| [CN3006](../errors/CN3006.md), error | a method that changes its value is called on a `const` or a temporary |
| [CN3007](../errors/CN3007.md), error | nothing reads the variable after this change |
| [CN3008](../errors/CN3008.md), error | a shared local variable could hold a function |
| [CN3009](../errors/CN3009.md), error | an assignment to a `const` or to a read-only parameter |
| [CN3010](../errors/CN3010.md), error | an initializer starts a task |
| [CN3101](../errors/CN3101.md), warning | a call takes a variable with `&` and also uses its name |
| [CN3103](../errors/CN3103.md), hint | a change goes to a copy while the original is still used |
| [CN3104](../errors/CN3104.md), warning | an initializer has an effect, so its moment is visible |

## Exercises

1. Write `fn toggle(first: string, second: string): () => string`, which gives the two texts
   in turn.
2. Write `fn memo<K extends Hashable>(compute: (key: K) => int): (key: K) => int`, which calls
   `compute` one time for each key. How can a test show that it works?
3. Write `fn history(start: string): History` for the pages of a browser, with the functions
   `push`, `undo` and `current`, where `undo` gives `false` at the first page.
4. The program below prints `[3, 3, 3]`. Why, and what is the smallest change that makes it
   print `[1, 2, 3]`?

   ```canoa
   export fn main() {
     let last = 0
     let steps: (() => int)[] = []
     for (const n of 1..=3) {
       last = n
       steps.push(() => last)
     }
     print(steps.map((step) => step()))
   }
   ```

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn toggle(first: string, second: string): () => string {
  let next = first
  return () => {
    const current = next
    next = current == first ? second : first
    return current
  }
}

fn memo<K extends Hashable>(compute: (key: K) => int): (key: K) => int {
  let known: Map<K, int> = Map()
  return (key) => {
    const old = known.get(key)
    if (old != null) {
      return old
    }
    const value = compute(key)
    known.set(key, value)
    return value
  }
}

type History = { push: (page: string) => void, undo: () => bool, current: () => string }

fn history(start: string): History {
  let past: string[] = []
  let now = start
  return {
    push: (page) => {
      past.push(now)
      now = page
    },
    undo: () => {
      now = past.pop() ?? return false
      return true
    },
    current: () => now,
  }
}

export fn main() {
  const turn = toggle("tick", "tock")
  print([turn(), turn(), turn()])

  let calls = 0
  const square = memo((n: int) => {
    calls += 1
    return n * n
  })
  print([square(4), square(4), square(5)])
  print(`computed ${calls} times`)

  const pages = history("home")
  pages.push("search")
  pages.push("result")
  print([pages.undo(), pages.undo(), pages.undo()])
  print(pages.current())
}
```

```text
["tick", "tock", "tick"]
[16, 16, 25]
computed 2 times
[true, true, false]
home
```

A counter in the `compute` of the test shows that `memo` works: a closure over a `let` is also
a good spy.

In exercise 4 the three lambdas share the one variable `last`, which is 3 at the end. Capture
`n`, which is new in each round: `steps.push(() => n)`. Then nothing needs `last`.

</details>

---

[Previous: Ownership and performance](20-ownership-and-performance.md) · [Contents](README.md) · [Next: Bits and bytes](22-bits-and-bytes.md)
