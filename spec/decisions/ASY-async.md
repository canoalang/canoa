# ASY. Async and isolates

The chapter `../language/execution.md` holds the rules for tasks and for the start and the end of a program in full. The target chapters (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`) hold the mapping of async code and the runtime of each target. `../language/prelude-and-std.md` lists `Task` and its functions with their signatures.

## ASY1 — Native async, `await`, `spawn` and `Task`

Native async on every target: `async function`, `async` Swift functions, `suspend fun`, `async fn`.

`async fn load(id: int): User` writes the awaited type. A call of an async function needs `await` or `spawn`.

- `spawn f(x)` evaluates and stores now the callee when it is a function value, the receiver and the arguments (VAL4). A parameter that the call leaves out gets its default value now too (VAL12, point 5). `spawn f(x)` returns a `Task<T>`; as a statement it runs the task with no wait.
- `await f(x)` runs `f` in the current task and is not a point where another task must run.
- `await task` gives the result; a second `await` of the same task gives the same result or the same trap. So each `await` stores its own value of the result, and the result that the task holds never moves (VAL4).
- `Task.all(tasks: Task<T>[])` is async and gives `T[]` in the order of the argument; it waits for all tasks and, if some trapped, raises the trap of the first of them in argument order. For tasks of different types: `spawn` each, then `await` each.
- `Task.race` is **[next]** (ASY4): nothing can cancel a task in 0.1.

Rows of SYN14: `Promise<T>`, `Promise.all`, a call of an async function with neither `await` nor `spawn`, `.then(...)`, `.catch(...)` or `.finally(...)` on such a call, and `await` outside an `async fn`, an `async` lambda or a `test` block (MOD4).

**Why.** The POC compiled TypeScript async to generators to keep an ordering rule (NS 23) and had three ways to start a task (NS 14, 98, 111). The list said "a call with no `await`", but `spawn f()` is a legal call with no `await` (R5-024). A native default and a default call inside the task ran when the task started, after the code that follows the `spawn` (Node 26.14.0), so the default is evaluated at the `spawn` too (R5-027).

## ASY2 — A task runs alone between two `await`s

Between two `await`s a task runs alone. An `await` is a point where other tasks of the isolate can run. Which ready task runs next is not specified (G10, point 2).

For TYP9 and VAL8 an `await` counts as a call that reads and writes every shared variable.

**Why.** The only rule that native async gives on four targets.

## ASY3 — Isolates, the Rust runtime and Swift isolation

An **isolate** runs one thread of Canoa code and owns its module state. There are no data races in Canoa code.

**In 0.1 a program has one isolate**, also a server; more isolates are [next] (ASY4). Native code calls Canoa by the thread rule (FFI10).

**Rust:** a current-thread tokio runtime (`tokio::runtime::LocalRuntime`). The start function starts it only when the program uses async (ASY6). tokio is needed only when a written part of the runtime uses it (TGT6). A generated future is not `Send`. Data that holds no handle (VAL3) is `Send` (TGT3).

**Swift** (decided, C-11):

- Module state is `@MainActor`.
- A generated function or method is `@MainActor` when it, or a function that it calls (least fixpoint, MOD7), does one of these things:
  - it reads or writes module state (the effect facts of MOD7);
  - it contains `spawn` (the fact `spawns` of MOD7);
  - it calls an `extern fn` of either form (the host form or the inline form, FFI2);
  - it calls a function value that is not one of its own only-called parameters (the call class of the fact `unknown`, MOD7);
  - it passes a function value whose type is written `@MainActor (...) -> T` (below), a named function that is `@MainActor`, or an `extern fn`, to a parameter that is only called and whose type is not `async`. swiftc converts such a value to the plain type of the parameter only on the main actor.
- Module state here is every top-level `let` and every top-level `const` that is not a native constant (VAL8): each is a cell, and TGT4 prints it as `@MainActor var`.
- The body of a lambda counts for the function around it when the lambda has a plain function type: a direct lambda, or a lambda value that borrows its captures (VAL7). The body of any other lambda value does not count: its type is `@MainActor (...) -> T`, so the lambda is isolated by its type.
- A `public` function with a parameter of function type is `@MainActor`.
- The function around inline Swift text (FFI2) is `@MainActor`.
- The start function `cn_main` is `@MainActor` and `async` (MOD3).
- Every other function is `nonisolated`, and `nonisolated(nonsending)` when it is `async`: it runs where its caller runs, with no hop.
- A parameter of function type that is only called is a plain function type and does not make a function `@MainActor`.
- A `public` function, an `extern fn` and a function value always take a parameter of function type as kept, also when the body only calls it (VAL7, MOD2).
- A parameter of function type that is kept, and a function type that is stored in a record, returned or bound to a name, are written `@MainActor (...) -> T`.
- Types are `nonisolated`, and `Sendable` when they hold no function value.

So on Swift all stateful Canoa code of a process runs on the main actor in 0.1.

The isolation of a `public` function is part of its native API and is recorded (MOD2).

**Why.** The mental model of a TypeScript developer, with no `Send` analysis. Stateless code pays nothing: a function with no effect has no isolation. With every function on the main actor (draft 1), a hop cost 4,552 ns and a render loop made 11,167 pages in a second against 84,084 (evidence: `canoa-specs/survey/critique-performance.md`, E9), and a pure public function could not be called from plain Swift code. "One isolate for each core" of draft 1 gave 20 copies of the module state with no word in the source (evidence: `canoa-specs/survey/critique-interop-project-integration.md`, E6) and is false on Swift, which has one main actor. The Swift rule follows the calls, because Swift rejects a synchronous call from a `nonisolated` function into `@MainActor` code. An earlier form of the rule left three kinds of function `nonisolated` that make such a call: a function that calls a function with `spawn` or with a call of an `extern fn`; a function that calls a stored function value (its type is `@MainActor (...) -> T`); a `public` function that calls a parameter of function type (the parameter is always kept, MOD2, so its type is `@escaping @MainActor (...) -> T`). Inline Swift text can call UIKit, which needs the main actor. The rule names each cause and does not say "effect facts": a wide reading of those words (unknown calls, `await`) would make every `async` function `@MainActor` (evidence: `canoa-specs/survey/design-lead-rulings.md`, C-11 and issue 3). A `nonisolated` function that passed a stored function value, or a named `@MainActor` function, to a parameter that is only called did not compile (swiftc 6.4.2: "converting function value of type '@MainActor @Sendable (Int) -> Void' to '(Int) -> Void' loses global actor 'MainActor'"). From a `nonisolated` function swiftc accepts the same value at a kept parameter, and every `@MainActor` value, a named function included, at an only-called parameter of an `async` type. An `extern fn` counts, because its host function may be `@MainActor` (FFI2). A lambda written at the call, an own only-called parameter and a named `nonisolated` function add nothing. Known cost: a function that binds a lambda to a name and passes it to `map` is `@MainActor`; the same lambda written at the call keeps the function `nonisolated`.

## ASY4 — Cancellation, `Task.race`, channels, timeouts, workers [next]

- Cancellation, `Task.race`, channels, timeouts.
- Workers: more isolates, messages are copies; every isolate has its own top-level `let`s (a cache is filled one time for each isolate), and the documentation says so.
- A server on several isolates is an option of `http.serve` (`isolates: n`).
- On Swift an isolate becomes an `actor` value.
- Native primitives behind one specified API, never polling.

**Why.** NS 119 polled with `sleep(0)`.

## ASY5 — The start of a task

`spawn f(x)` evaluates the arguments at the spawn. The body of `f` does not start before the current task reaches its next `await` or ends. So straight-line code is never interleaved with another task.

Mapping:

- TypeScript: a runtime function that starts the call in a microtask and attaches a rejection handler at once, so that the platform never reports the failure of the task as an unhandled rejection.
- Rust: `spawn_local`.
- Swift: `Task { @MainActor in ... }`.
- Kotlin: `async` in a supervisor scope on the dispatcher of the isolate.

A conformance program with several tasks prints from one task only, or prints values that it got with `await`.

**Why.** A native call in TypeScript runs the body up to its first `await` inside the `spawn` expression: the same program printed `child main` on Node and Bun and `main child` on Swift and Kotlin.

## ASY6 — The end of a program

A program ends when `main` has returned and every spawned task has ended.

Nothing can cancel a task in 0.1. Tasks are abandoned only by `process.exit`, by a trap that stops the process (ERR3, points 1, 3, 5 and 6) and by a limit (G10, point 8), and, from outside, by a signal (G10, point 11).

The exit status is the result of `main`, or 70 after an unobserved trap (ERR3, point 2).

`process.exit(code)` ends the program at once.

**Uses async.** A program uses async when its `main` is `async`, or when the code that the build compiles for the target holds a `spawn`. A test program uses async when the body of one of its tests holds an `await` (MOD4), or when the code that the build compiles for the target holds a `spawn`. That code is every module that the build prints: a `test` block only in a test build, and of an `#if` only the branches that the target keeps. On Rust and Swift a branch that stays a native condition is kept. The start function reads this fact (MOD3, MOD6), and so does the test program. A library has no start function and no such fact: its runtime parts and their native dependencies follow TGT6.

Mapping:

- Kotlin: native.
- TypeScript on a server platform: native for timers and I/O. Under `cn_main` and in the test program (MOD4), the runtime also keeps one timer of its own while an `async` `main` runs, while the test program runs, and while a spawned task is live. So the event loop does not end before the program does. The start function arms the timer before an `async` `main`. `cn_spawn` arms it whenever a task becomes live and the timer is not armed: at the first `spawn` under any other `main`, and for a task that starts after the timer was cleared. Before the first `spawn` under a `main` that is not `async`, only synchronous code runs, so the result is the same, and TypeScript does not read whether the program uses async. A library keeps no timer: the host owns its event loop.
- TypeScript in a browser: nothing waits, because a page has no end (ERR3, point 1).
- Rust: after `main`, the start function awaits the end of every task that the supervisor counts as live (ERR3, point 2), inside `block_on` of its `LocalRuntime` (ASY3, MOD3).
- Swift: the runtime keeps the live tasks and awaits them, inside the `async` start function (MOD3).

**Why.** Not specified in draft 1, and the four runtimes differ: Kotlin waits, Swift and tokio drop the tasks that are left. A trap that stops the process, a limit, `process.exit` and a signal from outside end the program while tasks are live, so the rule names these cases. On Swift a synchronous function on the main thread cannot wait for main-actor tasks (it deadlocks), so the start function is `async` there (evidence: `canoa-specs/survey/design-lead-rulings.md`, issues 11 and 27). The Rust row named a local task set and the entry. A tokio `LocalRuntime` (ASY3) runs `spawn_local` tasks with no local task set, and MOD3 puts the end of the program in the start function, not in the hand-written entry (R1-002). Node, Bun and Deno end a process when its event loop is empty, also while tasks wait for an event that never comes (two tasks that await each other). The other three targets then wait forever. The timer of the runtime makes TypeScript wait too (R1-003). Whether a program uses async is syntax of the compiled code (R1-099), not the fact `spawns` of MOD7: that fact does not follow a function value. A `spawn` only in a test, or only in an `#if` branch that the target drops, starts no runtime. A module that a build does not print runs no code, so `canoa build`, which prints every module, and `canoa run`, which prints the entry module and its imports, give one result. Only the start function needs the fact, and it is printed with the entry module, so MOD6 names it as an input of that module (R5-028).
