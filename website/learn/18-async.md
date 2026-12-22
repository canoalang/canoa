# 18. Async

`await` waits for something without blocking the program. `spawn` lets something run beside
you. That is the whole model: no promises to chain, no locks, no callbacks.

## Contents

- [async and await](#async-and-await)
- [A call needs await or spawn](#a-call-needs-await-or-spawn)
- [Tasks](#tasks)
- [Wait for many](#wait-for-many)
- [When a task starts](#when-a-task-starts)
- [Errors in async code](#errors-in-async-code)
- [Traps in tasks](#traps-in-tasks)
- [Shared state](#shared-state)
- [Limit the work in progress](#limit-the-work-in-progress)
- [Retry with a pause](#retry-with-a-pause)
- [A deadline](#a-deadline)
- [A queue between tasks](#a-queue-between-tasks)
- [What each target gets](#what-each-target-gets)
- [Reference](#reference)
- [Exercises](#exercises)

## async and await

An `async fn` can wait. Its result type is the type of the value, not of a promise:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn load(id: int): string {
  await time.sleep(10)
  return `page ${id}`
}

export async fn main() {
  const first = await load(1)
  const second = await load(2)
  print([first, second])
}
```

```text
["page 1", "page 2"]
```

`await` stands only in an `async fn`, in an `async` lambda and in a `test`. Two `await` lines
one after the other run one after the other: this program takes at least 20 milliseconds.

## A call needs await or spawn

In TypeScript, a forgotten `await` is a bug that shows up later. In Canoa it does not
compile:

<!-- test: error CN2701 -->
```canoa
import * as time from "std:time"

async fn save(text: string) {
  await time.sleep(1)
  print(`saved ${text}`)
}

export async fn main() {
  save("a")
}
```

Write `await save("a")` to wait, or `spawn save("a")` to let it run.

## Tasks

`spawn f(x)` starts `f` and gives a `Task<T>`. `await task` waits for it and gives its value.

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn load(id: int): string {
  await time.sleep(20)
  return `page ${id}`
}

export async fn main() {
  const a = spawn load(1)
  const b = spawn load(2)
  print("both are on their way")
  print(await a)
  print(await b)
}
```

```text
both are on their way
page 1
page 2
```

The two waits overlap, so the total is about 20 milliseconds and not 40.

A task may also run for its effect only. Then the program goes on, and it ends when `main`
and all tasks have ended:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn log(text: string) {
  await time.sleep(5)
  print(text)
}

export async fn main() {
  spawn log("written by the task")
  print("main is done")
}
```

```text
main is done
written by the task
```

## Wait for many

`Task.all` waits for an array of tasks. The results are in the order of the tasks, whatever
finishes first:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn load(id: int): string {
  await time.sleep(150 - id * 50)
  print(`loaded ${id}`)
  return `page ${id}`
}

export async fn main() {
  const pages = await Task.all([0, 1, 2].map((id) => spawn load(id)))
  print(pages)
}
```

```text
loaded 2
loaded 1
loaded 0
["page 0", "page 1", "page 2"]
```

For tasks of different types, spawn first and await each one:

<!-- test: run -->
```canoa
import * as time from "std:time"

type User = { name: string }

async fn loadUser(): User {
  await time.sleep(10)
  return { name: "Ana" }
}

async fn loadScores(): int[] {
  await time.sleep(10)
  return [3, 5]
}

export async fn main() {
  const user = spawn loadUser()
  const scores = spawn loadScores()
  print(`${(await user).name} has ${await scores}`)
}
```

```text
Ana has [3, 5]
```

## When a task starts

A spawned task starts when the current task reaches its next `await`. Between two `await`s,
your code runs alone:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn child() {
  print("the task starts")
  await time.sleep(1)
  print("the task ends")
}

export async fn main() {
  const task = spawn child()
  print("main goes on")
  await task
  print("main ends")
}
```

```text
main goes on
the task starts
the task ends
main ends
```

This much is part of the language, on every target. What is *not* fixed is which one of
several ready tasks runs next. When the order matters, say it with an `await`.

## Errors in async code

An `async fn` returns a `Result` like every function. `try await` passes the error on:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn fetchPrice(item: string): Result<int, string> {
  await time.sleep(5)
  return item == "rope" ? .Ok(1250) : .Err(`no price for ${item}`)
}

async fn total(items: string[]): Result<int, string> {
  let sum = 0
  for (const item of items) {
    sum += try await fetchPrice(item)
  }
  return .Ok(sum)
}

async fn totalTogether(items: string[]): Result<int, string> {
  const prices = await Task.all(items.map((item) => spawn fetchPrice(item)))
  let sum = 0
  for (const price of prices) {
    sum += try price
  }
  return .Ok(sum)
}

export async fn main() {
  print(await total(["rope", "rope"]))
  print(await total(["rope", "boat"]))
  print(await totalTogether(["rope", "rope", "rope"]))
}
```

```text
Ok(2500)
Err("no price for boat")
Ok(3750)
```

`total` stops at the first error and never asks for the rest. `totalTogether` is faster, but
has asked for everything by then.

A task whose result is a `Result` cannot be dropped silently. Say it with `_ =`:

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn report(text: string): Result<void, string> {
  await time.sleep(1)
  print(`reported ${text}`)
  return .Ok()
}

export async fn main() {
  _ = spawn report("start")
  print("go on")
}
```

```text
go on
reported start
```

## Traps in tasks

On TypeScript, Rust and Kotlin a trap in a task stops that task, not the program. Who awaits
the task gets the trap. When nobody waits, the line goes to standard error, the other tasks go
on, and the program ends with the status 70:

<!-- test: run 70 ts rust kotlin -->
```canoa
import * as time from "std:time"

async fn broken(xs: int[]): int {
  await time.sleep(1)
  return xs[5]
}

async fn healthy() {
  await time.sleep(10)
  print("the other task is fine")
}

export async fn main() {
  spawn broken([1])
  await healthy()
  print("main is fine too")
}
```

```text
the other task is fine
main is fine too
```

So one bad request does not stop a server, and a bug still does not go unnoticed.

**Swift is different.** Swift cannot unwind a trap, so there every trap stops the process at
once, also one in a task. The program above prints nothing on Swift, and its status is 70 too.

## Shared state

Only one task runs at a time, and it changes only at an `await`. So no lock is needed, and
`count += 1` is always whole. What can change under you is a value that you read before an
`await`:

<!-- test: run -->
```canoa
import * as time from "std:time"

let balance = 100

async fn careless(amount: int) {
  const before = balance
  await time.sleep(1)
  balance = before - amount
}

async fn careful(amount: int) {
  await time.sleep(1)
  balance -= amount
}

export async fn main() {
  for (const task of [spawn careless(10), spawn careless(10)]) {
    await task
  }
  print(`careless: ${balance}`)
  balance = 100
  for (const task of [spawn careful(10), spawn careful(10)]) {
    await task
  }
  print(`careful: ${balance}`)
}
```

```text
careless: 90
careful: 80
```

The rule: read, decide and write without an `await` in between.

These tasks give no value, so there is nothing for `Task.all` to collect. A loop with `await`
waits for them; they still run together, because all of them have started.

A task gets its own values. Records and arrays that you pass are copies as far as anyone can
tell, so a task cannot change your variables, and `spawn f(&x)` is an error. Give the result
back instead:

<!-- test: error CN3004 -->
```canoa
import * as time from "std:time"

async fn fill(&xs: int[]) {
  await time.sleep(1)
  xs.push(1)
}

export async fn main() {
  let xs: int[] = []
  const task = spawn fill(&xs)
  await task
  print(xs)
}
```

## Limit the work in progress

A thousand tasks at once may be too much for the other side. A fixed number of runners takes
the next job when it is done with one:

<!-- test: run -->
```canoa
import * as time from "std:time"

type Pool = { next: int = 0, running: int = 0, most: int = 0, done: string[] = [] }

let pool: Pool = {}

async fn work(id: int): string {
  await time.sleep(3)
  return `job ${id}`
}

async fn runner(jobs: int[]) {
  while (pool.next < jobs.length) {
    const job = jobs[pool.next]
    pool.next += 1
    pool.running += 1
    pool.most = Math.max(pool.most, pool.running)
    const result = await work(job)
    pool.done.push(result)
    pool.running -= 1
  }
}

export async fn main() {
  const jobs = [1, 2, 3, 4, 5, 6, 7]
  const runners = [0, 1, 2].map((_) => spawn runner(jobs))
  for (const task of runners) {
    await task
  }
  print(`${pool.done.length} done, at most ${pool.most} at a time`)
}
```

```text
7 done, at most 3 at a time
```

Simpler, when the jobs take about the same time: work in groups.

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn work(id: int): int {
  await time.sleep(2)
  return id * id
}

async fn inGroups(ids: int[], size: int): int[] {
  let results: int[] = []
  for (const start of (0..<ids.length).step(size)) {
    const group = ids.slice(start, start + size)
    results.push(...await Task.all(group.map((id) => spawn work(id))))
  }
  return results
}

export async fn main() {
  print(await inGroups([1, 2, 3, 4, 5], 2))
}
```

```text
[1, 4, 9, 16, 25]
```

## Retry with a pause

A lambda can be `async`. Its type says so: `async (n: int) => string`.

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn retry<T>(times: int, action: async (attempt: int) => Result<T, string>): Result<
  T,
  string,
> {
  let pause = 1
  let last = "never tried"
  for (const attempt of 1..=times) {
    match (await action(attempt)) {
      .Ok(value) => {
        return .Ok(value)
      }
      .Err(error) => {
        last = error
      }
    }
    if (attempt < times) {
      await time.sleep(pause)
      pause *= 2
    }
  }
  return .Err(`gave up after ${times}: ${last}`)
}

async fn flaky(attempt: int): Result<string, string> {
  await time.sleep(1)
  return attempt < 3 ? .Err(`busy ${attempt}`) : .Ok("done")
}

export async fn main() {
  print(await retry(5, async (attempt) => await flaky(attempt)))
  print(await retry(2, async (attempt) => await flaky(attempt)))
}
```

```text
Ok("done")
Err("gave up after 2: busy 2")
```

## A deadline

Canoa 0.1 cannot stop a task from outside, and there is no `Task.race`. A loop that polls can
watch the clock itself:

<!-- test: run -->
```canoa
import * as time from "std:time"

let ready = false

async fn prepare() {
  await time.sleep(200)
  ready = true
}

async fn waitUntilReady(limit: float): bool {
  const start = time.monotonic()
  while (!ready) {
    if (time.monotonic() - start > limit) {
      return false
    }
    await time.sleep(2)
  }
  return true
}

export async fn main() {
  const work = spawn prepare()
  print(await waitUntilReady(3.0))
  print(await waitUntilReady(10000.0))
  await work
}
```

```text
false
true
```

For network calls, `http.fetch` takes a timeout of its own ([chapter 27](27-http.md)).

## A queue between tasks

One task makes values and another uses them. An array in module state is the queue:

<!-- test: run -->
```canoa
import * as time from "std:time"

type Queue = { items: string[] = [], closed: bool = false }

let queue: Queue = {}

async fn produce() {
  for (const n of 1..=4) {
    await time.sleep(2)
    queue.items.push(`message ${n}`)
  }
  queue.closed = true
}

async fn consume(): int {
  let seen = 0
  while (true) {
    const item = queue.items.shift()
    if (item != null) {
      print(item)
      seen += 1
    } else if (queue.closed) {
      return seen
    } else {
      await time.sleep(1)
    }
  }
}

export async fn main() {
  spawn produce()
  print(await consume())
}
```

```text
message 1
message 2
message 3
message 4
4
```

## What each target gets

| Target | `async fn` | Runs on |
| --- | --- | --- |
| TypeScript | `async function`, a `Promise` | the event loop |
| Rust | `async fn`, a future | one thread of the Canoa runtime |
| Swift | `async` function | the main actor |
| Kotlin | `suspend fun` | one dispatcher |

Tasks are for waiting, not for using several processor cores. A long calculation in one task
keeps the others waiting; `await time.sleep(0)` inside it gives them a turn.

## Reference

| Form | Meaning |
| --- | --- |
| `async fn f(): T` | a function that may wait and gives a `T` |
| `await f()` | run it and wait for the value |
| `spawn f()` | start it; gives a `Task<T>` |
| `await task` | wait for the task |
| `await Task.all(tasks)` | wait for all; an array of the values in the same order |
| `try await f()` | the value, or return the error |
| `_ = spawn f()` | drop a task that gives a `Result` |
| `async (x) => await f(x)` | an async lambda, of type `async (x: T) => U` |

## Exercises

1. Write `async fn loadAll(ids: int[]): Map<int, string>` that loads all pages together with
   the function `load` from the first example.
2. Give the queue of the last example a maximum of 2 items: `produce` waits while it is full.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
import * as time from "std:time"

async fn load(id: int): string {
  await time.sleep(5)
  return `page ${id}`
}

async fn loadAll(ids: int[]): Map<int, string> {
  const pages = await Task.all(ids.map((id) => spawn load(id)))
  return Map(ids.map((id, i) => [id, pages[i]]))
}

export async fn main() {
  print(await loadAll([3, 1]))
}
```

```text
Map { 3: "page 3", 1: "page 1" }
```

In `produce`, before the `push`:

```canoa
import * as time from "std:time"

let items: string[] = []

export async fn put(item: string) {
  while (items.length >= 2) {
    await time.sleep(1)
  }
  items.push(item)
}
```

</details>

---

[Previous: The standard library](17-standard-library.md) · [Contents](README.md) · [Next: Generics](19-generics.md)
