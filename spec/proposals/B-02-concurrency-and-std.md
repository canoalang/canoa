# B-02 · Structured concurrency and the growth of `std`

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples. Every name of a function, a type or a module below is a sketch for review. None is an approved public name.

## Recommendation

1. **Build cancellation first, and build it alone.** A cancel is a request. The task sees it at an `await`, ends on its own turn, and passes the request to the tasks that it spawned.
2. **Then race, timeouts and channels, in this order.** Each is a small function over cancellation. None polls.
3. **Defer workers and a server on several isolates** until channels have shipped and two programs show that one isolate is their limit.
4. **Grow `std` in three groups:** HTTP parity first; then `std:bytes`, `std:fs`, `std:io`, `std:random` and `std:crypto`; `std:regex` last, after a lab that finds the subset that four engines share.
5. `std:decimal` and `std:bigint` stay [later], as [ROAD](../decisions/ROAD-scope-and-order.md) says.

**Where each item of the card is answered**

| Item of the card | Section |
| --- | --- |
| Cancellation propagation, race, timeouts, channels, before workers | [2](#2-cancellation), [3](#3-race-and-timeout), [4](#4-channels), [5](#5-isolates-and-ownership) |
| HTTP parity, filesystem, regex, bytes, crypto, async, random and IO against host capabilities | [7](#7-the-std-modules) |
| Decimal and bigint stay later | [7.1](#71-availability) |
| Deterministic timeout and cancellation test plan | [6](#6-the-test-plan) |
| Ownership across isolates | [5.1](#51-what-may-cross) |
| Availability table | [7.1](#71-availability) |
| No unapproved public API | [Status](#b-02--structured-concurrency-and-the-growth-of-std), [11](#11-open-questions-for-the-owner) |

## 1. The problem

A search box starts a request at each key. The answer of an old request must not replace the answer of a new one. In 0.1 nothing can stop a task (ASY4), so the program counts the requests and ignores the late answer:

<!-- sample: today run -->
```canoa
import * as time from "std:time"

let shown = ""
let latest = 0

async fn search(text: string, wait: int): string {
  await time.sleep(wait)
  return `results for ${text}`
}

async fn typed(text: string, wait: int) {
  latest += 1
  const mine = latest
  const found = await search(text, wait)
  if (mine == latest) {
    shown = found
  }
}

export async fn main() {
  const first = spawn typed("ca", 200)
  await time.sleep(20)
  await typed("canoa", 20)
  print(shown)
  await first
  print(shown)
}
```

```text
results for canoa
results for canoa
```

The result is right and the cost stays. The first search runs to its end, holds its connection, and keeps the program alive (ASY6). A timeout has the same shape: a program can stop waiting, but the work goes on. The code that a developer looks for does not exist:

<!-- sample: today error CN2007 -->
```canoa
import * as time from "std:time"

export async fn main() {
  const slow = spawn time.sleep(1000)
  slow.cancel()
}
```

## 2. Cancellation

### 2.1 The form

<!-- sample: proposed -->
```canoa-proposed
let current: Task<void>? = null

fn onKey(text: string) {
  current?.cancel()
  current = spawn show(text)
}

async fn show(text: string) {
  shown = await search(text)
}
```

The counter is gone, and the old search ends at its `await`.

### 2.2 The rules

The POC let each runtime choose the moment. Its report shows what followed: one program printed `done 2` before `after cancel` on TypeScript and after it on Rust, and a task that cancelled itself crashed the TypeScript runtime (`canoa-specs/survey/poc-spec-memory-async-modules.md`, section 3.8). So the moment is part of the language:

1. **A cancel is a request.** `task.cancel()` marks the task and returns. No code of the task runs inside the call.
2. **The task sees the request at an `await`.** This is the `await` where it waits, or the next one that it reaches. That `await` gives no value: the task ends there, also when the value was ready before the task ran again. A task that reaches no `await` ends normally and keeps its result.
3. **A task that has not started** never runs its body.
4. **`defer` blocks run on the turn of the task**, inner before outer. A `defer` has no `await` (SYN18), so this end cannot block. SYN18 is item 10 of the list [next]. Cancellation does not need it, but a program that holds a file does.
5. **A cancelled task has ended only when rule 4 is done.** An `await` of the task goes on after that.
6. **The request goes down.** It marks each live task that the cancelled task spawned, and their tasks, in the order of the spawns. No program of 0.1 changes, because nothing can cancel there.
7. **It does not go up or sideways.** The end of a parent by `return` cancels nothing: ASY6 still waits for each task.
8. **A task can cancel itself.** The request holds from its next `await`.
9. **A second cancel, and a cancel of a task that has ended,** do nothing.
10. **A trap wins.** A task that traps before it sees the request has the outcome of a trap (ERR3).
11. **A wait of the host ends at once for the task.** `time.sleep` drops its timer and `http.fetch` aborts its request. An `extern async fn` may not know how to stop: the task ends, and the host work goes on with its result dropped. G10 needs a point for that effect.

### 2.3 The outcome

`await task` gives a `T`. A cancelled task has none, so the wait needs a second form:

<!-- sample: proposed -->
```canoa-proposed
enum Outcome<T> { Done(value: T), Cancelled }

match (await task.outcome()) {
  .Done(value) => print(value),
  .Cancelled => print("cancelled"),
}
```

A plain `await task` or `Task.all` on a cancelled task is a bug of the program: the trap `task cancelled`. This is a new line in the closed list of ERR2, and on Swift it stops the process, so the documentation must name `outcome()` first.

### 2.4 The four targets

| | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| Native tool | none for a promise; `AbortSignal` for `fetch` | `JoinHandle::abort` of tokio | `Task.cancel()`, a flag | `Job.cancel()` |
| How the task leaves its `await` | the wait of the runtime throws a private value | the future is dropped, and its destructors run | the function throws; Swift has no unwinding | `CancellationException` |
| Main work | the wait must know its task | the supervisor passes the request to the children | an async function must be able to throw | `catch` code of the runtime must pass the exception on, as it does in 0.1 |

tokio already holds rules 1, 2, 5 and 9: an aborted task stops at an `.await`, and its destructors end before a waiter sees the end ([tokio, `task`](https://docs.rs/tokio/latest/tokio/task/index.html)). Two targets need a lab before the design is final:

- **TypeScript** has no task-local storage in a browser. Two candidates: a hidden parameter on each generated async function, or a "current task" variable of the runtime that is set again after each `await`. The second keeps the signature that native code sees.
- **Swift.** Each generated async function becomes `async throws`, and a caller writes `try await`. A `public async fn` would then change its native signature. The proposal: the native entry of a `public` function keeps its signature and does not forward a native cancel in the first version.

### 2.5 Alternatives

| Alternative | Why not |
| --- | --- |
| An `AbortSignal` that the program passes by hand, as in TypeScript | Each function on the path needs the parameter, and a forgotten one is silent. The request must cross `std` and user code on four targets. |
| Scopes only, as a task group: no task lives longer than its block | It is clean, but it changes what a statement `spawn f()` means in 0.1, and the search box needs a task that outlives the function that started it. |
| The cancel runs the cleanup inside the call | The POC did this on one target. It breaks ASY2: code of another task runs with no `await`. |

## 3. Race and timeout

<!-- sample: proposed -->
```canoa-proposed
import * as async from "std:async"

const page = await Task.race([spawn load(primary), spawn load(mirror)])

match (await async.timeout(2000, spawn load(primary))) {
  .Ok(page) => show(page),
  .Err(late) => print(`no answer in ${late.ms} ms`),
}
```

**`Task.race(tasks: Task<T>[]): T`**

1. It waits until one task of the list has ended. If several have ended when it looks, the first in list order wins.
2. It cancels every other task of the list and waits until each has ended. Then it gives the value of the winner, or raises its trap.
3. A cancelled task is not a winner. If every task was cancelled, the trap is `task cancelled`. An empty list is the trap `invalid argument`.

Rule 2 differs from `Promise.race`, which leaves the others running. After a race no hidden work is left, and the list of live tasks is the one that the source shows. The price: a loser that reaches no `await` delays the result.

**`timeout(ms: int, task: Task<T>): Result<T, Timeout>`**

1. When the task ends before `ms` milliseconds have passed, the result is `Ok`, or the trap of the task.
2. At the end of the time the task gets a cancel, the call waits until it has ended, and the result is `Err`.
3. When the task and the time are both ready, the task wins. So a task that ended before the call always gives `Ok`, also with `ms` of 0.
4. With `ms <= 0` a task that has not ended is cancelled at once.

A timeout is an expected failure, so it is a `Result` and not a trap (ERR1).

**Invalid example.**

<!-- sample: proposed -->
```canoa-proposed
export async fn main() {
  await async.timeout(2000, spawn save(order))
}
```

```text
error[CN2615]: This `Result` is dropped, so a failure would be silent.
  help: Handle it with `match`, or write `try`.
```

The code exists and needs no change; it is the reason why `timeout` returns a `Result`.

| Alternative | Why not |
| --- | --- |
| `T?` as the result of a timeout | A task with an optional result cannot tell "late" from `null`. |
| A field `timeoutMs` on each function that waits | `http.fetch` has one and keeps it. It does not cover a group of steps. |
| The POC's race, where the losers go on | It hides work, and the POC needed a second function `select` to cancel them. |

## 4. Channels

<!-- sample: proposed -->
```canoa-proposed
const lines = async.channel<string>(16)

spawn read(lines)
while (const line = await lines.receive()) {
  print(line)
}
```

1. A channel is a handle, as a `Task` is: a copy names the same channel.
2. The capacity is required and is 1 or more. `send(value)` waits while the channel is full. `send` is a store (VAL4): the value is moved or copied.
3. `receive()` gives the items in the order of the sends, and `null` when the channel is closed and empty. So an element type must not be optional (the rule of ROAD [next] item 20).
4. `close()` ends the sends. A `send` on a closed channel gives `false`.
5. **No item is lost.** A cancelled `receive` leaves its item in the channel, and a cancelled `send` has either delivered its item or not started.

Rule 5 needs care on Kotlin. A `receive` of kotlinx.coroutines that is cancelled after it took an element throws, and the element goes to a callback ([`Channel`](https://kotlinlang.org/api/kotlinx.coroutines/kotlinx-coroutines-core/kotlinx.coroutines.channels/-channel/)). The runtime must put it back at the front, or use its own queue.

**No polling.** The POC wrote channels as a loop over `sleep(0)`. A task that waited 2 s on an empty channel used 1.9 s of CPU time on Rust (`canoa-specs/survey/poc-impl-std.md`, section 4.13). Here a waiting task is in a queue of the runtime, and a send wakes it.

Mutexes, semaphores and wait groups of the POC are not proposed. A task runs alone between two `await`s (ASY2), and a channel with capacity 1 covers the rest.

## 5. Isolates and ownership

Recommendation: **defer.** 5 of the 175 programs of the corpus use workers, and the POC report advises to leave them out of a first version. The rules below exist so that sections 2 to 4 do not block them.

### 5.1 What may cross

A message is a copy (ASY4). "Move" means that the ownership pass proves that the sender does not use the value again; the result is the same.

| Value | Crosses | How |
| --- | --- | --- |
| `int`, `float`, `bool`, `char`, `string`, `Bytes` | yes | copy or move; TypeScript uses the structured clone of the platform |
| Records, enums, arrays, `Map`, `Set`, optionals of values that cross | yes | copy or move, each part by its own row |
| A record of a `readonly type` ([B-01](B-01-value-and-interop.md#b-immutable-records)) | yes | a deep copy on Rust, because an `Rc` is not `Send` |
| A function value | no | it holds variables of its isolate |
| `Task`, a channel of section 4, `TextWriter` | no | a handle to state of its isolate |
| A value of an `extern type`, a foreign value | no | Canoa cannot know if the host object may move |
| An error from the other side | yes | as `Err`; a trap ends the isolate and gives an `Err` to each waiter |

Each isolate has its own top-level `let`s, filled one time each (ASY4). A cache in module state then exists once for each isolate: a server on 20 isolates had 20 copies in the experiment E6 of `canoa-specs/survey/critique-interop-project-integration.md`.

**Invalid example.**

<!-- sample: proposed -->
```canoa-proposed
worker Resizer {
  async fn run(done: () => void) {}
}
```

```text
error[not-sendable]: A function value cannot go to another isolate: it holds variables of this one.
  help: Return a value from `run`, and call `done` after the `await`.
```

### 5.2 What each target needs

| | One more isolate |
| --- | --- |
| TypeScript, server | `worker_threads` or `Worker`, a second entry file, a structured clone for each message |
| TypeScript, browser | a `Worker` and a second bundle, which the Vite plugin must emit |
| Rust | a thread with its own current-thread runtime |
| Swift | an `actor` value; module state is `@MainActor` in 0.1 (ASY3), so it must move into the actor |
| Kotlin | a single-thread dispatcher; module state must become one set for each isolate |

Swift and Kotlin need a new form of module state. That is the main cost, and it touches each generated file that reads a top-level `let`.

## 6. The test plan

A test must not depend on the speed of the machine. The conformance suite has no program whose output depends on G10, so no case may let two ready tasks race for `print`.

**Method.**

1. **Cause, not time.** A case orders its steps with an `await` of a task or a channel. It never uses "10 ms is before 20 ms".
2. **Only two durations:** `0` (or less), and "never". "Never" is a `receive` on a channel that nobody closes.
3. **A cancel that fails shows as a hang.** The program would wait for ever, so the time limit of the runner fails the case.
4. **One task prints.** Other tasks write into a list, and `main` prints it at the end.
5. Each case runs in the two differential modes (TEST7), and 100 times in the nightly job on each target. Any difference between two runs is a failure.
6. The runtime part of each target gets a unit test with a clock that the test moves by hand, for `timeout` with a positive time. No portable program sees that clock.

`never()` below is `await async.channel<int>(1).receive()`. The output is the same on TypeScript, Rust, Swift and Kotlin, except where the table names Swift.

| # | Case | Output |
| --- | --- | --- |
| 1 | Spawn a task that logs `start`, then waits on `never()`. Wait for the log through a channel. Log `before`, cancel, log `after`, await `outcome()`, log `ended`. The task has a `defer` that logs `cleanup`. | `start`, `before`, `after`, `cleanup`, `ended` |
| 2 | Cancel a task before the first `await` of `main` after the `spawn`. The body logs `ran`. | the log is empty; `Cancelled` |
| 3 | A task with no `await` after the request returns 7. | `Done(7)` |
| 4 | A task cancels itself, logs `still here`, then awaits. | `still here`; `Cancelled` |
| 5 | A parent spawns two children on `never()`, each with a `defer`. Cancel the parent. | both cleanups; three times `Cancelled` |
| 6 | Cancel a task twice, then after its end. | one cleanup |
| 7 | `await` of a cancelled task. | trap `task cancelled`, status 70; on Swift the process stops with the same line |
| 8 | A task traps, and the cancel comes later. | the line of the trap, not `task cancelled` |
| 9 | `Task.race` of a finished task and `never()`. | the value, and the loser is `Cancelled` |
| 10 | `Task.race` of two finished tasks. | the first of the list |
| 11 | `timeout(0, never)`. | `Err` |
| 12 | `timeout(0, finished)`. | `Ok` |
| 13 | A sender fills a channel of 2 with 5 items; the receiver reads all. | the 5 items in order |
| 14 | Cancel a task in `receive`, then send one item, then receive in `main`. | the item |
| 15 | `check`: a dropped `timeout`, a channel of an optional type, a `spawn` operand of another type in `race`. | one error each |

Case 1 needs `defer`; before SYN18 lands it logs from the parent only.

## 7. The `std` modules

### 7.1 Availability

"Yes" means that the module exists there. A use in another place is the error CN4402 of 0.1. Every module lands on all its targets in one change (G8).

| Module | TS server (`node`, `bun`, `deno`) | TS browser | Rust | Swift | Kotlin (JVM, Android) | Host capability |
| --- | --- | --- | --- | --- | --- | --- |
| `std:http`, `fetch` | 0.1 | 0.1 | proposed | proposed | proposed | `fetch`; an HTTP client with TLS; `URLSession`; the client of the JVM or Android |
| `std:http`, `serve` | proposed, first | no | 0.1 | proposed | JVM only | a listening socket; none in a page |
| `std:async` | yes | yes | yes | yes | yes | timers and a queue of the runtime |
| `std:bytes` | yes | yes | yes | yes | yes | none: `Bytes` is in the prelude |
| `std:random` | yes | yes | yes | yes | yes | the secure source of the system |
| `std:crypto` | yes | yes, in a secure context | yes, a crate | yes, CryptoKit; Linux needs a package | yes | Web Crypto; `MessageDigest` |
| `std:fs` | yes | no | yes | yes | yes, inside the folders of the app on Android | a file system |
| `std:io` | yes | no | yes | yes | yes | standard input |
| `std:regex` | yes | yes | yes, a crate | yes | yes | the engine of the platform |
| `std:decimal`, `std:bigint` | [later] | [later] | [later] | [later] | [later] | not part of this proposal |

### 7.2 One paragraph for each group

**HTTP parity.** `serve` on TypeScript is first (C-6), then `serve` on Swift and Kotlin, then native `fetch`. The POC lists the traps: its Kotlin client had no `PATCH`, its Kotlin timeout meant connect plus read while the others meant the whole request, and its Rust request ran on after a cancel (`poc-impl-std.md`, section 4.9). So the contract of `fetch` in [prelude-and-std.md](../language/prelude-and-std.md) must hold on each target before the function exists there. On Rust, Swift on Linux and Kotlin the client is a native dependency, and the manifest warning CN5112 covers it (TGT6).

**Files, input, bytes.** Every function that reads or writes a file is `async`: in the POC each one blocked the event loop or the main thread of a phone. Reads and writes all return a `Result`; the POC used two conventions in one module. `std:io` reads lines and writes text with no line feed, and flushes the buffer of `print` first (STR7).

**Random values.** A seeded generator gives one sequence on four targets and goes into the conformance suite. The secure source gives values from outside (G10, point 11). The POC's Rust helper returned zeros on an unknown platform. Here an unknown platform is a build error.

**Crypto.** Hashes, HMAC and `randomUUID()` only. Hashes are `async` on each target because Web Crypto is. No algorithm is written in Canoa: a hand-written hash takes a time that depends on its data, and STD1 asks for the native one.

**Regular expressions.** The POC wrote an engine of 616 lines. It gave wrong results for `[^a]` without case, and 994 matches took 50.6 ms on Bun against 0.25 ms for the native engine (`poc-impl-std.md`, section 4.15). So the module uses the engine of each platform and accepts only a subset that means the same on all four. Nobody has written that subset down. The lab compares the four engines on classes, anchors, case, empty matches, Unicode and the order of alternatives. It must also settle time: a backtracking engine and an automaton differ on the same pattern.

**Invalid example.**

<!-- sample: proposed -->
```canoa-proposed
import * as regex from "std:regex"

const twice = regex.compile("(a)\\1")
```

```text
error[regex-subset]: `\1` is not in the common subset: the Rust engine has no backreferences.
```

### 7.3 Alternatives

| Alternative | Why not |
| --- | --- |
| Leave each module to `extern fn` | It is the answer of 0.1. Each project then writes four adapters, and their errors differ. |
| Port the modules of the POC | They are written in the language and poll, block or run slower than the host. STD1 forbids that where the target has one. |
| One large release of all modules | A module that is late on one target would hold back all the others (G8). |

## 8. Graduation criteria

| Feature | It may leave [next] when |
| --- | --- |
| Cancellation | cases 1 to 8 pass 100 times on four targets; no benchmark of 0.1 that awaits moves by more than 10% (TEST4); the POC's three cases of section 2.2 are in the suite |
| Race, timeout | cases 9 to 12; the runtime test with the moved clock; the search box of section 1 loses its counter |
| Channels | cases 13 and 14; a task that waits 2 s on an empty channel uses less than 20 ms of CPU time on each target (a proposed limit; to measure) |
| Workers | two programs that people use reach the limit of one isolate, with a profile of each; then a lab for the module state of Swift and Kotlin |
| Each `std` module | one program needs it now; its table of errors is equal on each target; its cost against the hand-written call is in a benchmark |

## 9. Cost and risk

- **Cancellation is the expensive item.** It touches each generated async function on TypeScript and Swift. The two labs of section 2.4 come first. If Swift cannot do it with a stable native signature, the feature waits for all four targets (G8).
- **ERR2 and G10 change:** one more trap line, one more point for host work that goes on. Both lists are closed, so the owner must decide.
- **A silent loss of work.** A user cancels a task that saves data. The request goes down to each child (rule 6), so the documentation needs an example of a save that must not stop.
- **Native dependencies.** `fetch` with TLS adds a crate on Rust and a package on Swift for Linux. A program that does not use the module pays nothing (TGT6).

## 10. Evidence and limits

| Claim | Source |
| --- | --- |
| The sample of section 1 | run on four targets, one output |
| Costs and faults of the POC | the survey reports named in the text |
| Rules of tokio and kotlinx.coroutines | their API documentation, read on 2026-12-22 |
| The Swift and TypeScript designs of 2.4, the common subset of 7.2 | **not tested**; each needs its lab |
| CPU time and overhead limits in section 8 | proposed, not measured |

## 11. Open questions for the owner

1. Is a plain `await` of a cancelled task a trap (section 2.3), or must `await` of a task that can be cancelled be a compile error?
2. Must a request go down to every spawned task? A shared load that two parts of a page await would stop when its first parent is cancelled.
3. `Task.race` differs from `Promise.race` on purpose. Is the name still right (G3), or is it `Task.first`?
4. Does `defer` move before cancellation in ROAD? Item 4 without item 10 leaves files open.
5. Do `std` modules that exist on fewer than four targets, as `std:fs`, keep the rule "all their targets in one change"?
