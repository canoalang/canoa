# ERR. Errors and traps

The chapter `../language/execution.md` holds the rules of traps in full. `../language/prelude-and-std.md` lists `Result` and `Error` with their signatures.

## ERR1 — No exceptions: `Result` and `try`

No exceptions in portable code. An expected failure is a value: `Result<T, E>`.

**`try`.** `try expr` unwraps `.Ok` or returns the `.Err` from the nearest enclosing function or lambda, which must return a `Result`. `try` binds like `await`; with both, write `try await f()`.

**Error types.** The error type of `expr` must be the error type of that function, with one built-in conversion: when the function fails with the prelude `Error`, any error value that is `Display` converts, and its text is the message. Any other pair is an error. Its fix inserts `.mapErr((e) => e)` after the operand, so the text parses. The fix is not safe. When the error type of `expr` converts to the error type of the function by an implicit conversion (TYP8), the fixed text has no error. Otherwise the checker reports the body `e` with the type that it must have, and the author writes the conversion there. `try` gives its operand the expected type `Result<_, E>`. `Error(text)` makes an `Error`. The `Error` that the conversion makes has the Canoa type name of the error value as its `name` (`JsonError`), the same on every target. So a converting `try` needs a known error type: when the error type of `expr` is a type parameter, or a type with no declared name that holds one (`E[]`), the name is known only at run time, and the `try` is an error with its own code. Its fix inserts ``.mapErr((e) => Error(`${e}`))`` after the operand. The fix is not safe.

**Optionals.** `try` on a `T?` is an error that names `?? return`. `opt ?? return x`, `?? break`, `?? continue` are legal.

**No dropped `Result`.** A `Result` cannot be dropped (SYN16): a call, `await` or `try` statement whose value is a `Result` is an error, and so is a `spawn` statement whose task gives a `Result`.

**Representation.** `Result` is an ordinary enum on every target: in TypeScript a union on `kind` (decided, C-12). The other option, the bare form (`T | CnErr<E>` in TypeScript, one `Ok` class for each primitive payload type in Kotlin), is measured at step M2 (ROAD).

**Why.** `await http.fetch(...)` is an `await` statement, not a call statement. With a rule for call statements only, its `Result` is dropped with no error, and async I/O is the most frequent case. The measurements of the two forms of `Result` are the evidence of C-12 (`canoa-specs/survey/critique-synthesis.md`, C-12; `canoa-specs/survey/critique-performance.md`, E12). The fix wrote `.mapErr((e) => ...)`, which does not parse, and a fix is a list of text edits (TOOL5). With the body `e` the text parses, and the checker names the type that the conversion must give (R5-025). In a generic function the type name of an error belongs to the type argument of the caller, and no hidden parameter of TYP13 carries a name. A new hidden parameter would widen every generic native signature (FFI9) for a rare form, and a fixed name would give one value two names. The owner chose the error on 2026-12-21 (conflict C18 of `canoa/tests/diagnostics/conflicts/README.md`).

## ERR2 — The closed list of traps

A **trap** is a bug. The kinds of trap are a closed list, and each has a fixed first line on standard error:

- `canoa: trap: index out of range`
- `canoa: trap: null value`, for `x!`
- `canoa: trap: integer overflow`
- `canoa: trap: division by zero`, for `.div` and `%`
- `canoa: trap: conversion out of range`, for `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round` (NUM2), `int(x)` and `T(x)` (NUM6), an `int` that comes from native code (FFI9), a result of `main` and a code of `process.exit` outside 0 to 255 (MOD3, STD4), and a `port` or a response status that `http.serve` cannot use (`../language/prelude-and-std.md`, section 19.5)
- `canoa: trap: negative exponent`
- `canoa: trap: invalid char`
- `canoa: trap: invalid argument`, for `repeat(-1)`, `.step(n)` with `n <= 0` (SYN7), `Array.filled(-1, x)`, `split` with a separator that is empty at run time (a literal `""` is a compile error, STR3), `toFixed(d)` with a `d` outside 0 to 100 (NUM6), `sort(cmp)` and `toSorted(cmp)` when the target finds that `cmp` is not a consistent order (G10, point 7), and a response header that `http.serve` cannot write (`../language/prelude-and-std.md`, section 19.5)
- `canoa: trap: assertion failed`
- `canoa: trap: foreign exception`
- `canoa: trap: wrong thread`, for a use of module state on another thread in a debug build (Rust and Kotlin, FFI10)
- the two lines of VAL8
- `canoa: trap: ` followed by the message, for `trap(message)`

A rule that adds a trap gives it one of these kinds. `../language/execution.md`, section 5.2, names the kind of each operation that traps. A second line `  at file:line` is optional and is not compared.

**Native failures.** An emitter may rely on a native failure of the target only where the runtime can turn it into the same line (an exception in TypeScript and Kotlin, a panic hook in Rust). Swift cannot, so generated Swift tests every condition itself and calls the runtime.

**Not traps.** Fewer operations trap than in the POC (no regex step limit, no trap on `await`). Stack exhaustion, out of memory and the other limits of G10, point 8 are not traps, and no boundary stops them (ERR3, point 3).

**Why.** The list is closed, so a trap of another decision needs its line here. FFI10 has a debug trap for module state on another thread, and the list had no line for it. A separator of `split` that is empty only at run time cannot be a compile error, and the list had no trap for it. The rounding functions of NUM2, the comparator of G10, point 7, a negative step and the checks of `http.serve` trapped with no kind, so their kinds are named here (R1-006).

## ERR3 — A trap ends the current task

A trap ends the current task. No user code runs while a trap unwinds: there is no `finally`, and a `defer` does not run. Portable code cannot catch a trap.

(1) **Main task.** The runtime flushes standard output, writes the line of ERR2, and exits with status 70. The program ends at once: tasks that are still live are abandoned (ASY6). On every target the start function `cn_main` (MOD3) wraps `main` for this (`catch_unwind` and a panic hook in Rust; a `try` and the process handlers in TypeScript; a `try` in Kotlin; `exit(70)` in the Swift trap function). A browser has no exit: there the runtime writes the line with `console.error`, and nothing else happens. The page, its live tasks and its callbacks go on.

(2) **Spawned task.** The trap is kept in the task. `await task` and `Task.all` raise the same trap in the awaiting task. A trap is **unobserved** when no wait of the task has started at the moment the task ends with it: no `await` of the task and no `Task.all` that holds it. A wait that native code dropped counts no more (`../language/execution.md`, section 7.8). For an unobserved trap (decided, C-14), the runtime writes its line to standard error when the task ends, the program continues, and the exit status of the program is 70 when it ends (ASY6). A later `await` of the task still raises the trap in the awaiting task. So the runtime spawns under a supervisor on every target.

(3) **Boundary.** In Canoa code only `std` stops a trap: `Task` (point 2), the request handler of `http.serve` (it answers 500 and the server continues), and the test runner. After a trap in a test, the test program prints the `FAILED` line and ends, and the tool starts the program again at the next test, on every target (MOD4). For native code that calls a `public` function, point 7 holds. Foreign code can also stop a trap that crosses it (ERR5). A boundary never stops a limit (G10, point 8). TypeScript and Kotlin raise some limits as exceptions. On TypeScript a limit is an error of the engine for the depth of the stack, for memory, or for the size of a string, an array, a `Map` or a `Set` (a `RangeError` on Node, Deno and Bun). The runtime tests it with `cn_isLimit(e)`, which also accepts the error of the size test of TYP5. On Kotlin a limit is a `VirtualMachineError`. A boundary that meets a limit does not make it a trap. Under `cn_main` the runtime flushes standard output, writes the native text to standard error and ends the process, with a status that is not fixed. Without `cn_main`, and in a browser, it gives the limit to the host as an uncaught exception. The catch of ERR5 and the native entry (`../language/interop.md`, section 10.1) of a `public` function pass a limit on (point 7).

(4) **State after a trap.** Every statement that finished keeps its effect. A place whose change was in progress (an `&` argument of the call that trapped, the target of a compound assignment, a collection inside `sort`) holds its old value or a partly changed value; both are valid values of its type (G10, point 5).

(5) **Swift** cannot unwind a trap. On Swift every trap stops the process, also in a spawned task, in a request handler and in a test: with status 70 under `cn_main`, and with `fatalError` otherwise (point 7). The trap function chooses at run time: `cn_main` sets a flag when it starts. So a build unit with `main` whose `cn_main` is never called (a SwiftUI `App`, MOD3) behaves as a library. Under `cn_main` the Swift runtime also installs handlers for `SIGILL`, `SIGTRAP` and `SIGABRT` that flush standard output and exit with 70, for a native failure that generated code did not test. It also sets `SIGPIPE` to be ignored (`signal(SIGPIPE, SIG_IGN)`), so a write to a closed pipe is an error that `print` ignores (STR7), not the end of the process. Like the handlers, this setting belongs to `cn_main` only (point 7). The runtimes of Rust, TypeScript and Kotlin ignore `SIGPIPE` already.

(6) **Rust** needs `panic = "unwind"`, the default. With `panic = "abort"` in the user's profile a Rust program behaves as point 5, and `canoa check` warns. Canoa does not set the panic strategy of the user's crate. Generated Rust holds a `RefCell` borrow across a call only when the call cannot write the cell (TGT3), and the unwinding of a trap ends the borrow. A program must not depend on containment.

(7) **Library.** Status 70, the flush, the panic hook, the process handlers and the signal handlers belong to `cn_main` only. When native code calls a `public` function and it traps: Rust, the panic unwinds to the caller with the payload `CnTrap`; TypeScript and Kotlin, the caller gets the `CnTrap` exception; Swift, `fatalError` with the line of ERR2. The host decides what to do.

- In TypeScript `CnTrap` is the `Error` that the runtime marks with `Symbol.for("canoa.trap")` (TGT2); there is no class. A host tests it with `cn_isTrap(e)`, which the runtime exports.
- A native failure that generated code relies on (ERR2) reaches the caller as `CnTrap` too: where native code calls a `public` function, the native entry turns such a failure into `CnTrap` (`catch_unwind` in Rust, a `catch` in TypeScript and Kotlin). It turns a foreign exception (ERR5) into `CnTrap` in the same way, with the line `canoa: trap: foreign exception`. A limit (G10, point 8) and, in Kotlin, a `CancellationException` pass on unchanged.
- Without `cn_main`, an unobserved trap (point 2) writes its line to standard error when the task ends, and nothing else happens: there is no exit status to set.

**Why.** Point 1: a trap in the main task ends the program while other tasks can be live, so ASY6 names it among the ways to abandon a task. Point 2: the options of C-14 and their evidence are in `canoa-specs/survey/critique-synthesis.md`, C-14. When a task ends, the runtime cannot know whether an `await` will come later, so "unobserved" is decided at that moment (R1-005). Point 3: with a new start on Swift only, module state was fresh on Swift and kept on the other three targets. A later test that reads a top-level `let` then gave another result, and that difference is not a bug of the program. Point 5: with the default action of `SIGPIPE`, a Swift program that wrote to a closed pipe ended with status 141, and the same program on Rust, Node, Bun, Deno and the JVM went on (R1-014). Point 7: inside a host app the panic hook and the signal handlers would take over the crash reporting of the app, and `exit(70)` would hide the crash.

## ERR4 — Indexing and the bounds check

`xs[i]` traps out of range. `xs.at(i)` returns `T?`. `map.get(k)` returns `V?`.

An index is an `int`. `xs[i]` traps when `i < 0` or `i >= xs.length`, tested on the `int` value before any conversion to the native index type (Kotlin never calls `toInt()` first: `xs[(4294967296L + 1).toInt()]` reads element 1 with no error).

**TypeScript.** Where the element type holds no `null` (it is not optional and it is not a type parameter), the check is `xs[i] ?? cn_indexTrap()`, printed inline (free on Node; a comparison with `xs.length` costs 2.1 to 7.7 times there); a store reads first. Where the element type is optional or is a type parameter, the index is tested against the length.

**Why.** In a generic function the element type is `T`, and `T` can be `int?`. With `xs[i] ?? cn_indexTrap()` a stored `null` would trap as `index out of range`. So a type parameter gets the test against the length.

## ERR5 — Foreign failures and the type `Error`

A foreign function that can fail is an `extern fn` whose declared result type is exactly `Result<T, Error>`. Only then the emitter writes the catch:

- TypeScript: `try { ... } catch (cn_e) { if (cn_isTrap(cn_e) || cn_isLimit(cn_e)) throw cn_e; return Err(cn_error(cn_e)) }`.
- Swift: `do { ... try body ... } catch { ... CnError(error) }` (`try await` when async; a host function for it is declared `throws`).
- Kotlin: `catch (cn_e: Exception) { if (cn_e is CancellationException || cn_e is CnTrap) throw cn_e; ... }`.
- Rust: the body has the type `Result<T, E>` with `E: Display`, mapped with `map_err`; a panic is a trap.

The caught value is a name that the form adds in its own scope, so it carries the reserved prefix: `cn_e` (TGT7, ID3). The Swift form names no value: it reads the implicit `error` in a block that holds only the text of the form.

**`Error`** is the opaque prelude type of a failure. It has two read-only properties, `name` and `message`, and no field: no part of it can change, and a record literal is never an `Error`. So `Error` is a shared type (VAL3). Its capabilities are its own row of TYP7, not the row of a record. Canoa code makes the `name` in two ways: `Error(text)` gives `Error`, and the conversion of `try` gives the Canoa type name of the error value (ERR1). Every other `Error` takes its `name` from its source: a foreign failure gives the native type name; an `Error` that native code passes or returns (FFI9) and an `Error` made from a foreign value (FFI5a) give the `name` that the value holds; `json.decode<Error>` gives the `name` that the JSON text holds (STD3). Its text is in STR7, and its JSON form in STD3. A `name` that comes from native code or from a foreign value comes from outside the program and can differ between targets (G10, point 11).

**Traps.** A trap that crosses foreign frames stays a trap: the catch above passes it on. A **foreign exception** is an exception or a panic that is not a trap, not a native failure that generated code relies on (ERR2), not a limit (G10, point 8) and, in Kotlin, not a `CancellationException`. It becomes the trap `foreign exception` where it reaches `cn_main` or a boundary (ERR3, points 1 and 3), or where it leaves the native entry of a `public` function for its native caller (ERR3, point 7). A function value that foreign code calls, and an `export` function that a TypeScript file calls (FFI8), have no catch: an exception of foreign code crosses them unchanged. So the catch of an outer `extern fn` with `Result` can get such an exception: on TypeScript and Kotlin it is the failure of that function, and on Rust the panic stays a trap. How an `extern fn` fails comes from outside the program (G10, point 11).

**Foreign code that catches.** Foreign code can stop a trap that crosses it: a `catch` of TypeScript or Kotlin code, a rejection handler of a promise, `catch_unwind` of Rust code. The trap then ends there. No line is written, and the exit status does not change. The state follows ERR3, point 4. What the foreign code does next comes from outside the program (G10, point 11). A trap that foreign code does not stop goes on to the next boundary. On TypeScript a trap that reaches the event loop, also as the rejection of a promise that foreign code drops, reaches the process handlers of `cn_main` (ERR3, point 1): the program ends as after a trap in the main task. In a library it reaches the host. On Swift, and on Rust with `panic = "abort"`, a trap stops the process before foreign code can stop it (ERR3, points 5 and 6).

**Why.** `name` is the native type name, so one failure has another `name` on each target. G10 had no point for values that come from outside the program, so its point 11 lists `Error.name` with them. A catch around each function value that is given to foreign code would change its identity: `removeEventListener` needs the same function. A trap that foreign code stops cannot be found later: native async code of TypeScript carries no task context, so a rule that ends the task at the next boundary cannot be built. A rejection that foreign code drops is not a stop: with the `unhandledRejection` handler of `cn_main`, Node, Bun and Deno wrote the trap line and ended with 70 (R1-009). No rule said what kind of type `Error` is. Read as a record of two strings, it would be `Comparable` and would print as a record, against its own row of TYP7 and its text in STR7. The list of the sources of `name` also left out JSON text, native code and foreign values (R1-065).
