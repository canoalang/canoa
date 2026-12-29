# Running a program: start, traps, errors, tasks, module state, tests

Status: chapter of the Canoa specification, stage [0.1]. Normative.

This chapter says what happens when a Canoa program runs: how it starts and ends, how module state is initialized, what a trap is and how it travels, how an expected failure travels as a value, how tasks run, and how the tests of a package run. It makes the decisions ERR1 to ERR5, ASY1, ASY2, ASY5, ASY6, MOD3, MOD4 and VAL8 exact, with the parts of G9, G10, FFI10, STD4, STR7 and TEST1 that they need.

A sentence marked "(CD-execution-n)" is a chapter decision: the decisions do not fix the point, and this chapter fixes it with the simplest rule that fits the goals. The list of all chapter decisions is in section 11.

## Contents

1. [Terms](#1-terms)
2. [The observable result and what may differ](#2-the-observable-result-and-what-may-differ)
3. [The start and the end of a program](#3-the-start-and-the-end-of-a-program)
4. [Module state](#4-module-state)
5. [Traps](#5-traps)
6. [Expected failures: `Result` and `try`](#6-expected-failures-result-and-try)
7. [Tasks](#7-tasks)
8. [Tests](#8-tests)
9. [Event by event: three programs](#9-event-by-event-three-programs)
10. [Diagnostics of this chapter](#10-diagnostics-of-this-chapter)
11. [Chapter decisions](#11-chapter-decisions)

## 1. Terms

These terms have one meaning in this chapter and in the chapters that cite it.

- **Build unit.** The set of Canoa modules that one native build compiles together for one target: one Cargo crate, one Swift module, one Gradle module, or one TypeScript output tree. A build unit has exactly one runtime copy (TGT6).
- **Entry module.** The module that `"main"` of `canoa.json` names; without the key, `main.cn` or `main.canoa` in the source folder when that file declares a top-level function `main` (MOD3). Section 3.1 has the exact rule.
- **Program.** A build unit that has an entry module. **Library.** A build unit without an entry module (MOD3). Section 3.1 has the exact rule.
- **Start function.** The generated function `cn_main` of a program (MOD3). Its native spelling is in section 3.5.
- **Entry file.** The hand-written native file of the host project that calls the start function (MOD3). Canoa never writes an entry file, except in the scratch host of `canoa test` and `canoa run` (MOD4).
- **Native entry.** The generated function that native code calls for a `public` function (`language/interop.md`, section 10.1). It converts the arguments and then calls the function. It is not a boundary: section 5.8 says what the native caller gets when the call traps.
- **Runtime.** The runtime library of the target, written by the compiler into the build unit (TGT6). "The runtime does X" means a function of that library does X.
- **Isolate.** The one thread of Canoa code of a process and its module state (ASY3). In 0.1 a process has one isolate.
- **Task.** A sequence of Canoa code that runs on the isolate and that can stop at an `await`. The **main task** is the task that runs `main` under the start function. A **spawned task** is a task that `spawn` starts (ASY1). In a test program the task that runs a test is the main task.
- **Supervisor.** The part of the runtime that starts spawned tasks, keeps their results, counts the live tasks and records an unobserved trap (section 7.8).
- **Trap.** The end of the current task because of a bug (ERR2). A trap has a kind from a closed list (section 5.2).
- **Trap line.** The first line that a trap writes to standard error: `canoa: trap: ` followed by the text of the kind (ERR2).
- **Boundary.** A place in the runtime that stops a trap: the start function, a spawned task, the request handler of `http.serve`, and the test runner (ERR3, point 3).
- **Native failure.** A failure that the native platform raises by itself (a JavaScript `TypeError`, a Rust panic of the standard library, a JVM exception, a Swift runtime stop).
- **Limit.** Stack exhaustion, out of memory, a collection above 2^31 - 1 elements, or a size that a runtime cannot hold (section 2.2, point 8; G10, point 8). A limit is not a trap; section 5.6 says how each target meets it.
- **Foreign code.** Code that is not generated from Canoa: host files, raw target text, foreign values, native libraries (FFI1).
- **Flush.** The act of writing every byte that the runtime holds for standard output to the native standard output, so that the bytes are in the file, pipe or terminal of file descriptor 1 when the flush ends.
- **Native exit.** The native function that ends the process at once with a status: `process.exit` (TypeScript on a server platform), `std::process::exit` (Rust), `exit` (Swift), `exitProcess` (Kotlin).
- **Cell.** The storage of one top-level `const` or `let` (VAL8). Section 4.1 splits the cells into plain bindings, which have no state, and lazy cells, which have a state.
- **Server platform.** The TypeScript platforms `node`, `bun` and `deno` (STD4).

## 2. The observable result and what may differ

### 2.1 The observable result (G9)

The **observable result** of a run of a program is exactly:

1. the bytes that the program writes to standard output;
2. the bytes that it writes to files; in 0.1 no portable code writes a file, because `std:fs` is [next] (STD4);
3. the bytes that it sends over the network;
4. its exit status;
5. when a trap stops the process, the first line on standard error, which is the trap line (ERR2).

Nothing else is observable. The time of a write, the text on standard error after its first line, the order of lines between standard output and standard error, and the memory use are not part of the result.

The tests compare the observable result: the conformance suite compares points 1, 4 and 5 (TEST1); the contract test of TEST5 compares point 3.

Sample for points 1 and 4. The program writes `ready\n` and ends with status 3 on every target.

```canoa
export fn main(): int {
  print("ready")
  return 3
}
```

Sample for points 1, 4 and 5. The program writes `a\n` to standard output, writes `canoa: trap: index out of range` as the first line of standard error, and ends with status 70 on every target.

```canoa
export fn main() {
  const xs = [1, 2]
  print("a")
  print(xs[2])
}
```

Sample for point 3: the bytes of the answer of a server. The status line, the header `content-type` and the body `hello` are the same on every target that runs `http.serve` (in 0.1, Rust; STD4). The header `date` holds the clock (G10, point 11).

```canoa
import * as http from "std:http"

async fn hello(request: http.Request): http.Response {
  return http.Response.text(200, "hello")
}

export async fn main(): int {
  match (await http.serve({ port: 8080 }, hello)) {
    .Ok(_) => { return 0 }
    .Err(error) => {
      print(`cannot listen: ${error.message}`)
      return 1
    }
  }
}
```

`serve` returns `Result<void, HttpError>` (STD4; `language/prelude-and-std.md`, section 19.5), so the program handles the result (section 6.4).

**A browser.** A program with the TypeScript platform `browser` has no standard output, no standard error and no exit status. There `print` writes to the console with `console.log`, and a trap line is written with `console.error` (ERR3, point 1). A trap does not end the page. The conformance suite runs TypeScript on Node (TEST1), so the observable result of a program is defined by its run on a server platform (G9).

### 2.2 What may differ (G10)

The list below is closed. When the output of a program depends on one of its points, the program has more than one correct result. The conformance suite holds no such program (TEST1). Each point has a sample whose result may differ.

**Point 1. Time and memory use.** The count depends on the speed of the machine and of the target (and on the clock, point 11).

```canoa
import * as time from "std:time"

export fn main() {
  const start = time.monotonic()
  let n = 0
  while (time.monotonic() - start < 10.0) {
    n += 1
  }
  print(n)
}
```

**Point 2. Which ready task runs next (ASY2).** Both tasks are ready after their sleeps; the order of the two lines is not fixed.

```canoa
import * as time from "std:time"

async fn say(text: string) {
  await time.sleep(1)
  print(text)
}

export async fn main() {
  const a = spawn say("a")
  const b = spawn say("b")
  await a
  await b
}
```

**Point 3. The last bit of the `Math` functions that are not exact** (`sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `exp`, `log`, `log2`, `log10`, `cbrt`, `hypot`, and `**` with a `float` operand and a result that is not exact).

```canoa
export fn main() {
  print(Math.exp(1.2345))
}
```

**Point 4. `toUpperCase` and `toLowerCase` of a character that is newer than the oldest Unicode version of the supported runtimes.** U+1C89 is a letter of Unicode 16.0. The Unicode version of this specification is 15.0, the oldest version of the supported runtimes (`language/numbers-and-text.md`, section 10.12; CD-numtext-26).

```canoa
export fn main() {
  print("\u{1C89}".toLowerCase() == "\u{1C8A}")
}
```

**Point 5. The content of a place whose change was in progress when a trap unwound (ERR3, point 4).** The spawned task traps while it changes `totals` through `&`. Nobody awaits the task, so `main` goes on. `main` prints `[6, 0, 0]` when the variable itself was passed and `[0, 0, 0]` when it was passed by copy in, copy out (VAL6); both are correct. The status is 70 (section 7.5). On Swift the trap stops the process first (point 6).

```canoa
import * as time from "std:time"

let totals = [0, 0, 0]

fn addAll(&xs: int[], k: int) {
  for (&x of xs) {
    x += k
    if (x > 5) {
      trap("too big")
    }
  }
}

async fn addTotals() {
  addAll(&totals, 6)
}

export async fn main() {
  spawn addTotals()
  await time.sleep(10)
  print(totals)
}
```

**Point 6. On Swift, and on Rust with `panic = "abort"`, a trap always stops the process (ERR3, points 5 and 6).** TypeScript, Kotlin and Rust with unwinding print `still here` and end with 70; Swift prints nothing to standard output and ends with 70.

```canoa
import * as time from "std:time"

async fn broken() {
  trap("lost")
}

export async fn main() {
  spawn broken()
  await time.sleep(10)
  print("still here")
}
```

**Point 7. The calls of the comparator of `sort(cmp)` and `toSorted(cmp)`: which pairs it gets, how many calls happen, and in which order.** The sort that a target uses chooses them, also between two JavaScript engines. So the effects of the comparator (a `print`, a change of a variable) and a trap inside it can differ. When `cmp` is not a consistent order, the order of the result can differ too, and the sort may trap.

```canoa
export fn main() {
  let xs = [5, 3, 1, 4, 2]
  xs.sort((a, b) => {
    print(`${a} ${b}`)
    return a - b
  })
  print(xs)
}
```

The last line is `[1, 2, 3, 4, 5]` on every target. The lines before it are the calls of the comparator. One run used the native sorts (Node 26.14, Bun 1.4.5, Rust 1.100, Swift 6.4, and the TimSort of JDK 25 on Kotlin). Node and Bun print the same 8 lines, and Rust and Swift print the same 9 lines. Kotlin prints 8 lines of its own: it prints `4 1`, which no other target prints, and not `1 5`, which every other target prints. Only Rust and Swift call the comparator with `2 5`, so a comparator that traps on that pair traps on those two targets only.

The order of the result: `(a, b) => 1` is not a consistent order, so the printed order may differ, and the sort may trap.

```canoa
export fn main() {
  let xs = [3, 1, 2, 5, 4]
  xs.sort((a, b) => 1)
  print(xs)
}
```

**Point 8. Limits.** The depth of recursion, memory, the size of a collection above 2^31 - 1 elements, and a size of a string, an array, a `Map` or a `Set` that a runtime cannot hold, also below 2^31 - 1. The sizes measured on Node 26.14, Deno 2.9.8, Bun 1.4.5 and Java 25 are these: on Node and Deno (V8) an array stops at 2^27 elements, a `Map` or a `Set` at 2^24 entries, and a string at 2^29 - 24 UTF-16 code units; on Bun (JavaScriptCore) a string stops above 2^31 - 1 UTF-16 code units; on the JVM a string that is not Latin-1 stops near 2^30 UTF-16 code units. Reaching a limit is not a trap. The process stops; it never goes on, also when the limit is reached in a spawned task, a request handler or a test (section 5.6). In a library and in a browser, a limit that TypeScript or Kotlin raises as an exception goes to the host instead (ERR3, point 3). Its status and its text are not fixed.

```canoa
fn depth(n: int): int {
  return depth(n + 1) + 1
}

export fn main() {
  print(depth(0))
}
```

**Point 9. The text of a trap after its first line.** The optional second line `  at file:line` and any native text after it may differ.

```canoa
export fn main() {
  trap("stop")
}
```

**Point 10. A string that comes from foreign TypeScript or Kotlin code and holds half of a surrogate pair** (C-16). It is not checked in 0.1. Rust and Swift cannot hold such a string; there the host form of `half` returns another string.

```canoa
extern fn half(): string { ts`"\uD800"` kotlin`"\uD800"` }

export fn main() {
  print(half().bytes().length)
}
```

**Point 11. Values that enter from outside:** clocks, the environment, the arguments, the network, what an `extern fn` returns and how it fails, and what foreign code does after it stops a trap (section 5.6), also `Error.name` (ERR5). A signal that ends the process from outside, such as `SIGINT` or `SIGTERM`, also comes from outside: the exit status and the bytes that the buffer of `print` still holds are then not fixed (section 3.8). When standard output is not a terminal, the order between the bytes of `print` and the bytes that foreign code writes to the same stream is not fixed, except across a call of an `extern fn` (section 3.7).

```canoa
import * as time from "std:time"
import * as env from "std:env"

export fn main(args: string[]) {
  print(time.now())
  print(env.get("HOME") ?? "none")
  print(args.length)
}
```

**When results differ.** When `canoa test` finds that a test gives different results on two targets, it prints the result of each target and the points of G10 (section 8.6). The tool cannot know which point caused a difference (G10). In portable code, a difference that no point of G10 explains is a bug of Canoa (G1). The tool prints this sentence after the points.

## 3. The start and the end of a program

### 3.1 Programs and libraries

The compiler finds the entry module of a package in this order (MOD3):

1. When `canoa.json` has the key `"main"`, the entry module is the file that the key names. The path is relative to the source folder and cannot leave it (PRJ1, MOD3). A missing file, and a path that leaves the source folder, are configuration errors (exit code 2, TOOL5).
2. Else, when the source folder holds `main.cn` or `main.canoa` and that file declares a top-level function named `main`, that file is the entry module. Both files next to each other are the error CN2200 (ID2).
3. Else the package has no entry module. A file `main.cn` with no function `main` is an ordinary module: a build unit without `main` is a library (MOD3).

A package with an entry module is a **program**; every build unit that builds it is a program. A package without an entry module is a **library**.

- The entry module of a program must declare `export fn main` in one of the forms of section 3.2. A function `main` of the entry module in another form is the error of section 3.2. A module that the key `"main"` names and that declares no function `main` is an error, because the key is only for a program (PRJ1): "The entry module `<file>` has no `export fn main()`. Add one, or remove `\"main\"` from `canoa.json` to build a library." (MOD3)
- A function named `main` in any other module is an ordinary function. A module that is imported never runs `main` (MOD3).
- A dependency package (PRJ4) is always compiled as a library into the build unit that uses it, also when it has an entry module of its own: its `main` is an ordinary function, and no start function is made for it. (CD-execution-4)
- A module holds declarations only. A statement at the top level of a module is an error: "A module holds declarations. Put this code in `export fn main()`." The fix moves the statements into `main` when the module has none (MOD3).

A **library** has no start function. Native code calls its `public` declarations (MOD2, FFI8). Status 70, the flush of section 3.7, the panic hook, the process handlers and the signal handlers belong to the start functions only: `cn_main`, and the test start function of section 8.3 (MOD3; ERR3, point 7). So does the Swift setting of `SIGPIPE` (ERR3, point 5). Section 5.8 says what native code sees when a `public` function traps.

A SwiftUI `App` and an Android Activity never call the start function; they call `public` functions (MOD3). For the rules of this chapter, a build unit whose start function is never called behaves as a library (ERR3, point 5).

### 3.2 The forms of `main`

`main` has one of eight forms: with or without `async`, with or without the parameter `args: string[]`, and with the result `void` (no result type written) or `int`.

| Form | Arguments | Exit status of a normal end |
| --- | --- | --- |
| `export fn main()` | none | 0 |
| `export fn main(args: string[])` | the arguments of section 3.3 | 0 |
| `export fn main(): int` | none | the result |
| `export fn main(args: string[]): int` | the arguments of section 3.3 | the result |
| `export async fn main()` | none | 0 |
| `export async fn main(args: string[])` | the arguments of section 3.3 | 0 |
| `export async fn main(): int` | none | the result |
| `export async fn main(args: string[]): int` | the arguments of section 3.3 | the result |

The parameter can have any name; its type is exactly `string[]`.

Every other form of `main` in the entry module is an error that shows the eight forms: a `main` without `export`, a `public` `main`, a type parameter, another parameter list, a default value, a rest parameter, an `&` parameter, and another result type. (CD-execution-5)

```canoa
export async fn main(args: string[]): int {
  if (args.length == 0) {
    print("usage: greet <name>")
    return 2
  }
  print(`hello ${args[0]}`)
  return 0
}
```

### 3.3 The arguments

The arguments of a program are the command-line arguments without the path of the program. Each target takes them from its native list (CD-execution-6):

| Target | Native list | Arguments of the program |
| --- | --- | --- |
| TypeScript, server platform | `process.argv` | `process.argv.slice(2)`, each element with `toWellFormed()` |
| TypeScript, `browser` | none | `[]` |
| Rust | `std::env::args_os()` | every element after the first, each converted with `to_string_lossy` (a byte sequence that is not UTF-8 becomes U+FFFD) |
| Swift | `CommandLine.arguments` | every element after the first |
| Kotlin | the `args` of `fun main` | all elements, each through `cnWellFormed` (`targets/kotlin.md`, section 12.4) |

`process.args()` of `std:process` (STD4) returns the same list as the parameter of `main`. (CD-execution-7) In a library it follows `language/prelude-and-std.md`, section 18.3 (CD-prelude-34); in a test program it returns `[]` (section 8.3).

Each invalid sequence of an argument becomes U+FFFD, so each argument is well formed (STR1), as for `env.get` (STD4). On Linux, Rust, Swift, Node, Bun and Deno replace each maximal invalid part of the bytes with one U+FFFD (measured with rustc 1.100.1, Swift 6.4.2, Node 26.14.0, Bun 1.4.5 and Deno 2.9.9). The JVM decodes the arguments when it starts, with the charset of the locale. Under a UTF-8 locale an encoded surrogate (`ED A0 80`) gives one U+FFFD, where the other targets give three. Under the locale `C` or `POSIX` each byte above 0x7F becomes U+FFFD, also in valid text. `toWellFormed()` and `cnWellFormed` change nothing on Linux and macOS; they repair an unpaired surrogate that a host on Windows may pass. The arguments are values that enter from outside (G10, point 11). The conformance runner chooses a case with an argument of its own entry file, and that argument is not part of the list (TEST1).

### 3.4 The exit status

The exit status of a program is decided by the first of these rules that applies:

1. `process.exit(code)` ends the program with `code` (section 3.9).
2. A trap in the main task ends the program with 70 (ERR3, point 1).
3. When the supervisor recorded an unobserved trap of a spawned task (section 7.5), the status is 70 (ASY6).
4. When `main` has the result `int`, the status is that result. A result outside 0 to 255 is the trap `conversion out of range` in the main task when `main` returns, so rule 2 gives 70 (MOD3).
5. Else the status is 0.

Status 70 is the status of a trap. `main` should not return 70 (MOD3); the compiler gives no diagnostic for it, and the documentation says so. When the process stops at a limit (G10, point 8), or a signal ends it from outside (section 3.8; G10, point 11), the status is not fixed.

### 3.5 The start function on each target

The start function is declared in the generated module of the entry module, under the name below. Canoa writes the start function; the entry file is a hand-written file of the project template (MOD3).

| Target | Start function | Entry file (hand-written, from the template) |
| --- | --- | --- |
| TypeScript | `export function cn_main(): void` | `src/entry.ts`: `import { cn_main } from "./main.cn"; cn_main()`. With files on disk the import names `./main.cn.ts` (FFI8). `index.html` and the `node` and `bun` scripts name `src/entry.ts`. |
| Rust | `pub fn cn_main(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32` in the module `canoa::<entry path>` | `src/main.rs`: `fn main() { std::process::exit(app::canoa::main::cn_main(std::env::args_os())) }`, where `app` is the name of the library crate that includes the generated tree (TGT3). |
| Swift | `@MainActor public func cnMain(_ args: [String]) async -> Int32` | `main.swift`: `import Foundation`, then `exit(await cnMain(CommandLine.arguments))` (MOD3). Or an `@main` type with `static func main() async { exit(await cnMain(CommandLine.arguments)) }`. When the generated code is in another Swift module, the entry file also imports that module, so `cnMain` is `public` (MOD3). |
| Kotlin | `fun cnMain(args: Array<String>): Int` in the package `<base>.<entry path>` | `fun main(args: Array<String>) { exitProcess(cnMain(args)) }`, with `import kotlin.system.exitProcess` and the import of `cnMain`. |

The Swift, Kotlin and TypeScript signatures are the ones of MOD3. The Rust signature and its module are a chapter decision (CD-execution-8): Rust takes the native list itself, so the conversion of section 3.3 happens inside the start function. Kotlin uses the camel-case form of the reserved prefix, as Swift does (MOD3).

The start function of a test program (section 8.3) stands in the project file `cn_test` of the build unit, not in a module (PRJ7). It has the signature of the start function above. The entry file of the scratch host calls it (`toolchain/cli-and-projects.md`, section 11):

| Target | Test start function | Entry file of the scratch host |
| --- | --- | --- |
| TypeScript | `export function cn_test_main(): void` in `cn_test.ts` | `import { cn_test_main } from "./out/cn_test.ts"; cn_test_main();` |
| Rust | `pub fn cn_test_main(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32` in the module `canoa::cn_test` (`cn_test.rs`) | `fn main() { std::process::exit(canoa::cn_test::cn_test_main(std::env::args_os())) }`, after the line `include!("canoa/cn_root.rs");` |
| Swift | `@MainActor public func cnTestMain(_ args: [String]) async -> Int32` in `cn_test.swift` | `exit(await cnTestMain(CommandLine.arguments))` |
| Kotlin | `fun cnTestMain(args: Array<String>): Int` in the package `<base>` (`cn_test.kt`) | `exitProcess(<base>.cnTestMain(args))` |

A conformance build puts these names in the name space of its case (TEST1; `toolchain/testing.md`, section 6.3).

Notes for implementers:

- In TypeScript the start function returns nothing: the status goes to `process.exitCode` (section 3.6, step 12). The statement `cn_main()` of the entry file is legal under the settings of TEST3.
- In Swift, `exit` needs an import of `Foundation` (or `Glibc` or `Darwin`) in `main.swift`; the template imports `Foundation` (MOD3). A Swift file named `main.swift` is top-level code, and a variable there cannot be `@MainActor`; generated files are named `<path>.cn.swift` (MOD5), so no generated declaration stands in `main.swift`.
- The scratch host of `canoa run` and `canoa test` writes its own entry file of the same form (MOD3, MOD4).

### 3.6 What the start function does

The start function runs these steps. The steps hold on every target unless a step names targets.

1. **Mark.** It records that the process runs under the start function. Swift: the flag that the trap function reads (ERR3, point 5). Rust, Kotlin and TypeScript: the same flag, which chooses the rule of section 5.8 for a trap in a spawned task. Outside a browser it also tests one time whether standard output is a terminal, for flush point 5 of section 3.7 (STR7).
2. **Handlers.** It installs the handlers of the target (ERR3, points 1 and 5), and no handler for `SIGINT` or `SIGTERM` (section 3.8):
   - TypeScript on a server platform: a handler of the `exit` event of `process` that flushes standard output; handlers of `uncaughtException` and `unhandledRejection` that run step 7 with the trap line of the error (section 5.6). They test `cn_isLimit(e)` first and write no trap line for a limit (section 5.6).
   - TypeScript in a browser: handlers of the `error` and `unhandledrejection` events of `window` that flush and write the trap line with `console.error`. They test `cn_isLimit(e)` first and write no trap line for a limit (section 5.6).
   - Rust: the panic hook of section 5.5.
   - Swift: handlers for `SIGILL`, `SIGTRAP` and `SIGABRT` that flush standard output and end the process with `_exit(70)`; they write no trap line, because the Swift runtime has written its own text before the signal. It also calls `signal(SIGPIPE, SIG_IGN)` (ERR3, point 5): a write to a closed pipe is then an error that `print` ignores (STR7), not the end of the process with the signal. The runtimes of the other targets ignore `SIGPIPE` already.
   - Kotlin: none.
3. **Isolate.** Rust: it calls `crate::canoa::cn_isolate()` on the current thread (FFI10; `language/interop.md`, section 11). Kotlin: it sets the thread of the isolate to the current thread (section 4.8). Swift: it runs on the main actor (ASY3). TypeScript: the realm is the isolate.
4. **Arguments.** It computes the arguments of section 3.3.
5. **Async runtime.** When the program uses async (ASY6): Rust creates a `tokio::runtime::LocalRuntime` with the park hook of section 3.7 and runs steps 6 to 10 inside its `block_on` (ASY3); Kotlin runs steps 6 to 10 inside `runBlocking` and creates the supervisor scope of section 7.8 there. TypeScript on a server platform arms the timer of section 3.8 here when `main` is `async`, and in a test program (section 8.4); for any other `main`, `cn_spawn` arms it when a task becomes live (section 7.8, `cn_spawn`, step 2). Before that spawn only synchronous code of `main` runs, so the program behaves the same, and TypeScript does not read whether the program uses async. Swift and TypeScript in a browser start nothing. ASY6 says when a program and a test program use async: `main` is `async`, a test holds an `await`, or the code that the build compiles for the target holds a `spawn` (every module that the build prints; a `test` block only in a test build; of an `#if` only the branches that the target keeps). The printer of the entry module gets the fact as `EmitOptions::uses_async` (`toolchain/architecture.md`, sections 11.3 and 12.4).
6. **Main task.** It calls `main` inside the boundary of the main task; with `async`, it awaits it.
7. **Trap in the main task.** When `main`, or code that runs for the main task, traps: the runtime flushes standard output, writes the trap line to standard error (to the console in a browser), and calls the native exit with 70. The start function never returns in this case, and the live tasks are abandoned (ERR3, point 1; ASY6). In a browser there is no native exit: the runtime writes the line and nothing else happens (G9; ERR3, point 1).
8. **Result.** When `main` returns, its status is its result, or 0. A result outside 0 to 255 is a trap of the main task (`conversion out of range`), and step 7 runs.
9. **Wait.** It waits until every spawned task has ended (ASY6, section 3.8). On a TypeScript server platform the timer of section 3.8 keeps the process alive until then.
10. **Status.** The status is 70 when the supervisor recorded an unobserved trap (section 7.5); else the status of step 8.
11. **Flush.** It flushes standard output.
12. **Return.** Rust, Swift and Kotlin: it returns the status, and the entry file passes it to the native exit. TypeScript on a server platform: when `main` returns, it sets `process.exitCode` to 70 when `unobserved` is set, else to the status of step 8. It clears the timer of section 3.8 when the supervisor counts no live task; else `finish` clears it when `live` becomes 0 (section 7.8). When the supervisor records an unobserved trap, `finish` sets `process.exitCode` to 70 (section 7.8). So a status 70 is never replaced. Steps 9 to 11 are native there: the process ends when the event loop is empty (section 3.8). TypeScript in a browser: nothing.

### 3.7 Standard output and the flush

`print(x)` writes the text of `x` (STR7) and one line feed (U+000A) to standard output as UTF-8. `language/numbers-and-text.md`, section 13.2 fixes the bytes; this section fixes when and how they are written.

Under the start function the runtime may hold the bytes of `print` in a buffer of its own. The runtime must flush at each **flush point** (STR7):

1. before it writes a trap line (sections 5.4 and 5.5);
2. in `process.exit` (section 3.9);
3. at the end of the program (section 3.6, step 11; on TypeScript in the handler of the `exit` event);
4. in a test program, at its end (section 8.4);
5. when standard output is a terminal, at the end of each `print`;
6. before each call of an `extern fn`, when the buffer holds bytes.

Between two flush points the time of a write is not observable (G9; G10, point 1). The runtime writes the lines in the order in which the calls of `print` pass them on. A call passes its line on only when the whole text of its argument is built (STR7). So the line of a `print` that runs while the argument of another `print` is evaluated comes first, and a flush point never writes part of a line.

**A terminal and a host function** (STR7).

- Flush point 5. A person reads a terminal, so each line appears there at once, as C, Rust and Python do on a terminal. The start function tests one time, when it starts, whether standard output is a terminal (section 3.6, step 1). Each target chapter gives its native test.
- Flush point 6. A host function can write to standard output itself, and this flush puts the bytes of earlier `print`s before the bytes that it writes. A free `public` function calls no `extern fn` (FFI10), so this flush always runs on the thread of the isolate.
- Foreign code can also write to standard output by its own means, for example with `console.log`: in a host function, in an operation on a foreign value (FFI5a), or in a callback that a host library runs. When standard output is not a terminal, the order between those bytes and the bytes of `print` is not fixed, except across a call of an `extern fn` (G10, point 11).

**The bounds of the buffer.** A program can run for a long time (a server), so a buffer has two bounds (STR7):

- It never holds more than 65536 bytes. When the bytes of a `print` would make it larger, the runtime flushes first; when the bytes of one `print` are more than 65536, it writes them at once after that flush.
- It is empty whenever the isolate waits for an event (a timer, I/O, a native async call, another task): the runtime flushes before the isolate waits.

Each target empties the buffer before a wait with this hook (CD-execution-60):

| Target | The flush before a wait |
| --- | --- |
| TypeScript, server platform | When `print` puts bytes into an empty buffer, it queues the flush with `queueMicrotask`. |
| Rust | The `LocalRuntime` of section 3.6, step 5 is built with `on_thread_park(cn_flush)`. A program that does not use async never waits. |
| Swift | When `print` puts bytes into an empty buffer, it starts `Task { @MainActor in cnFlush() }`. |
| Kotlin | When `print` puts bytes into an empty buffer inside `runBlocking`, it queues the flush with `launch` in the scope of `runBlocking`. A program that does not use async never waits. |

A queued flush is not a task: the supervisor does not count it (section 7.8). A native call that blocks the thread is not a wait of the isolate. Before a call of an `extern fn` the runtime flushes (flush point 6), but before an operation on a foreign value (FFI5a) it does not. So while such an operation blocks the thread (`fs.readFileSync(path)`, where `fs` comes from `ts:node:fs`), bytes of earlier `print`s may stay in the buffer when standard output is not a terminal.

**Without the start function** (a library, or a build unit whose start function is never called), the runtime keeps no buffer: each call of `print` writes its bytes to the native standard output before it returns. There is no end of the program at which a buffer could be flushed. A browser has no buffer either. Under the start function the buffer belongs to the thread of the isolate: a `print` on another thread (in a free `public` function that native code calls there, FFI10) writes through in the same way, and the trap function flushes the buffer only when it runs on the thread of the isolate. (CD-execution-11)

**The native writes.** Every write of the runtime uses the native call of this table. An error of a native write is ignored (STR7). A full pipe is not an error: the write waits; on TypeScript the runtime waits after `EAGAIN` (CD-execution-61).

| Target | Standard output | A trap line |
| --- | --- | --- |
| TypeScript, server platform | `fs.writeSync(1, bytes)` of `node:fs`, again until every byte is written; on `EAGAIN` (a full pipe in non-blocking mode) it waits 1 ms with `Atomics.wait` and writes the rest | `fs.writeSync(2, bytes)` |
| TypeScript, server platform on Bun | `console.log(text)` with the lines of the buffer and no last line feed: Bun writes the text and one line feed before the call returns, and waits for a full pipe (`../targets/typescript.md`, section 11.3, rule 8) | `fs.writeSync(2, bytes)` |
| TypeScript, `browser` | `console.log(text)`, with the text and no line feed | `console.error(line)` |
| Rust | `write_all`, then `flush`, on `std::io::stdout().lock()` | `write_all` on `std::io::stderr().lock()` |
| Swift | `write(1, ...)` of the C library, again until every byte is written, and again after `EINTR` | `write(2, ...)` |
| Kotlin | `System.out.write(bytes, 0, n)`, then `System.out.flush()`, with the UTF-8 bytes that the runtime encoded; never `println` | `System.err.write(bytes, 0, n)`, then `System.err.flush()` |

A trap line goes to standard error with no buffer of the runtime: the runtime writes the line and its line feed in one native write.

### 3.8 The end of a program (ASY6)

A program ends when `main` has returned and every spawned task has ended (ASY6).

- Nothing can cancel a task in 0.1 ([next], ASY4).
- Inside the program, tasks are abandoned only by `process.exit`, by a trap that stops the process (ERR3, points 1, 3, 5 and 6) and by a limit (G10, point 8), as ASY6 says. "Abandoned" means: the process ends, and no more code of these tasks runs. A signal from outside can also end the process (below).
- The exit status follows section 3.4.

**A signal from outside.** A signal such as `SIGINT` or `SIGTERM` can end the process from outside the program (G10, point 11). In 0.1 the start function installs no handler for `SIGINT` or `SIGTERM` on any target, so the native default action applies. The exit status and the bytes that the buffer of `print` still holds (section 3.7) are then not fixed (G10, point 11). A native program written by hand has no such handler either (G2). `SIGPIPE` keeps the rule of ERR3, point 5 (section 3.6, step 2).

How each target waits (ASY6):

| Target | Wait after `main` returns |
| --- | --- |
| TypeScript, server platform | Native for timers and I/O: the process ends when the event loop is empty. Under the start function the runtime keeps one timer of its own: `setInterval` with an empty callback and the delay 2147483647 ms (the largest delay that Node accepts; a larger one becomes 1 ms). It arms the timer at step 5 of section 3.6 when `main` is `async` (CD-ts-31). It clears the timer when `main` has returned and the supervisor counts no live task; the process then ends when the event loop is empty. When `cn_spawn` makes `live` go from 0 to 1 while the timer is not armed (the first `spawn`, when step 5 did not arm the timer, or a task that a foreign callback spawns after the timer was cleared at the end of `main`), it arms the timer. A library keeps no timer: the host owns its event loop. (CD-execution-12) |
| Rust | The start function awaits the end of every task that the supervisor counts as live (section 7.8), inside `block_on` (ASY6). |
| Swift | `cnMain` awaits every task that the supervisor keeps as live, then returns. |
| Kotlin | The supervisor job is a child of the job of `runBlocking`; the start function completes the supervisor job and joins it. |

A task that waits for an event that never comes (two tasks that await each other through module state) never ends. The program then never ends, on every target (ASY6).

### 3.9 `process.exit`

`process.exit(code: int): never` of `std:process` (STD4) exists on Rust, Swift, Kotlin and on a TypeScript server platform.

1. When `code` is outside 0 to 255, it is the trap `conversion out of range` in the current task (STD4).
2. Else the runtime flushes standard output and calls the native exit with `code`. The program ends at once; live tasks are abandoned (ASY6).

`process.exit` in a spawned task ends the whole program. In a test program it ends the test program (section 8.5). In a library it ends the host process. (CD-execution-13)

```canoa
import * as process from "std:process"

export fn main() {
  print("bye")
  process.exit(4)
  print("never")
}
```

Output on every target: `bye\n`, status 4.

## 4. Module state

**Module state** is the set of top-level `const` and `let` bindings of a build unit (VAL8). A top-level `let` is a shared variable (VAL1). No code of a module runs at import (MOD8): a binding gets its value at its first use, one time for each isolate (VAL8).

### 4.1 Constant initializers and lazy cells

A **constant initializer** is an expression made only of (VAL8):

- literals: number, string, `char`, `bool`, `null`, and a template with no hole; (CD-execution-14)
- the operators of SYN8 applied to such expressions;
- record, array, tuple and enum literals whose parts are such expressions (`Shape.Circle(2.0)`, `.Left` with an expected type).

A record literal that leaves out a field with a default is not a constant initializer: the default runs at the literal (VAL8; VAL12, point 5). A constant initializer names no binding and calls no function. The compiler evaluates it at compile time with the rules of the language. When that evaluation traps (`const big = 9007199254740991 + 1`), the expression is not a constant initializer, and the binding is a lazy cell, so the trap happens at the first use, as for every other initializer. (CD-execution-15)

Each top-level binding has one of two forms:

- A binding whose initializer is a constant initializer is a **plain binding**: a native constant for a `const`, and a native variable that starts with the value for a `let`. It has no state and no guard, because nothing can observe when it is built (VAL8).
- Every other binding is a **lazy cell**: storage for the value and a state field (section 4.2).

Whether an initializer is a constant initializer is a local fact of its file (`language/types-and-checking.md`, section 16, point 4), not a part of the summary. Section 4.7 says how another module learns the form.

A top-level `const` or `let` with a pattern (`const [low, high] = bounds()`, SYN1) is one binding for this section: one initializer, one form and, for a lazy cell, one state. The first use of any of its names runs the initializer and binds every name. (CD-execution-62) Section 4.7 gives the form of the cell and of each name.

VAL8 also allows an emitter to build a binding whose initializer has no effect and cannot trap before `main`. "No effect" means that the initializer, also through its calls and hidden calls, does no I/O, calls no `extern fn`, holds no operation on a foreign value that can run TypeScript code (FFI5a, point 11), starts no task, and reads and writes no top-level `let`. No fact shows I/O inside a called function, so in 0.1 no emitter uses this freedom: every binding that is not plain is a lazy cell (VAL8).

### 4.2 The four states of a lazy cell

A lazy cell has four states (VAL8): **not initialized**, **running**, **done** and **failed**. It starts in "not initialized". A **use** is a read or a write of the binding, or of a part of it (section 4.3). Each use runs one row of this table:

| State at the use | What the runtime does | State after |
| --- | --- | --- |
| not initialized | Sets the state to "running" and runs the initializer in the current task. When the initializer ends normally, it stores the value, sets "done", and the use goes on with the value. | done |
| not initialized | As above, but the initializer traps. The runtime sets "failed", and the same trap goes on unwinding the current task. | failed |
| running | Traps with `canoa: trap: <name> is used while it is being initialized`. | running, then failed when the trap unwinds the running initializer (row 2) |
| done | Reads or writes the stored value. | done |
| failed | Traps with `canoa: trap: initializer of <name> failed`. | failed |

`<name>` is the name of the binding as it is written in its declaration, with no module path; for a binding with a pattern, the name whose use found the state. The optional second line of the trap (section 5.3) gives the file. (CD-execution-17)

An initializer is synchronous code: it is not inside an `async fn`, so it holds no `await`. A task that it starts through a call does not start before the current task reaches its next `await` or ends (ASY5). So no other task runs while an initializer runs (ASY2), and only the task that started an initializer can find its cell in the state "running".

The state "failed" can be seen only after a trap that something stopped: the boundary of a spawned task (section 7.5) or of a request of `http.serve` (section 7.10), or, in a library, the native caller that caught the trap of a `public` function and calls Canoa again (section 5.8). After a trap in the main task the program has ended, and after a trap in a test the test program starts again (section 8.5). On Swift every trap stops the process, so the state "failed" is never seen there (section 5.9).

### 4.3 The order of events

The first use of a binding is the first use in the order of evaluation of VAL12. A call of a function that names a binding does not use the binding; the evaluation of the name does.

- A read uses the binding when VAL12 evaluates the name.
- An assignment `x = v`, `x.f[i] = v` or `x op= v` uses the binding first, before the index expressions of the place and before `v` (the place comes first in VAL12, point 2). (CD-execution-18)
- An `&x` argument and `for (&e of x)` use the binding when the argument or the collection is evaluated.
- A write to a binding in the state "not initialized" first runs its initializer and then stores (VAL8). So an initializer with an effect runs even when the first use is a write.

Sample. `b` is used before `a`, so `note("b")` runs first.

```canoa
const a = note("a")
const b = note("b")

fn note(text: string): string {
  print(text)
  return text
}

export fn main() {
  print("start")
  print(`${b}${a}`)
}
```

Output on every target: `start\nb\na\nba\n`, status 0. The `print` inside `note` gets no warning, because it stands in a called function (section 4.5).

### 4.4 The two traps of module state

A cycle between initializers is found at run time by the state "running" (MOD8). Sample (the program of the experiment E4 of the architecture critique):

```canoa
const a: int = b + 1
const b: int = a + 1

export fn main() {
  print(a)
}
```

Events: `main` uses `a`; `a` becomes "running"; its initializer uses `b`; `b` becomes "running"; its initializer uses `a`, which is "running": the trap `a is used while it is being initialized`. The trap unwinds the initializer of `b` (`b` becomes "failed") and then the one of `a` (`a` becomes "failed"), and then the main task. Result on every target: no output, first line of standard error `canoa: trap: a is used while it is being initialized`, status 70. The native lazy forms gave six different results for this program; the cell gives one.

A failed cell, seen after a trap in a spawned task:

```canoa
import * as time from "std:time"

const table: int[] = load()

fn load(): int[] {
  const xs = [1]
  return [xs[3]]
}

async fn warm() {
  print(table.length)
}

export async fn main() {
  spawn warm()
  await time.sleep(10)
  print(table.length)
}
```

Events on TypeScript, Rust and Kotlin: `warm` uses `table`; `load` traps with `index out of range`; `table` becomes "failed"; the task ends with an unobserved trap, so the runtime writes `canoa: trap: index out of range` (section 7.5). Then `main` uses `table` and traps with `initializer of table failed`; the runtime writes that line and ends with 70. On Swift the first trap stops the process with 70. On every target: no output, first line of standard error `canoa: trap: index out of range`, status 70.

### 4.5 Rules for initializers

**No `spawn`.** `spawn` written in the text of a top-level initializer, also inside the body of a direct lambda written there, but not inside the body of a lambda value, and not inside a direct lambda that stands in such a body (VAL7), is an error (VAL8): "A top-level initializer cannot start a task. Start it in `main`." A `spawn` that the initializer reaches through a call cannot be an error, because an error never comes from an inferred fact (G11; VAL8). At run time such a `spawn` starts a task as in any other function, in the task that made the first use. Its body does not start before that task reaches its next `await` or ends (ASY5).

A `spawn` in the body of a lambda value is not an error. Both initializers below are legal, and a task starts only when something calls the lambda:

```canoa
const onSave = () => { spawn save() }
const h = () => { xs.forEach((x) => { spawn save(x) }) }
```

**The warning for an effect.** The compiler warns on a top-level initializer that has an effect or reads a top-level `let` (VAL8): "this runs at the first use of `<name>`, not at import; do it in `main`". "Its text" below is the text of the initializer as the `spawn` rule above defines it. The compiler warns when one of these holds (VAL8):

1. its text calls `print`, `time.now`, `time.monotonic`, `env.get`, `process.args` or `process.exit`, or an `extern fn`, or it holds an operation on a foreign value that can run TypeScript code (FFI5a, point 11);
2. its text reads or writes a top-level `let`;
3. its text calls a function whose facts (MOD7) say that it may read or write a top-level `let`, that it `spawns`, or that it is `unknown`; a hidden call (VAL8) counts as a call.

Point 3 reads facts, so the warning comes after step 4 (TOOL2) and is never an error (G6, G11). The warning is not given for an initializer that reaches an error: one with an error of its own, or one that calls a body that reaches an error, a hidden call included (MOD7). Two effects are not reported, because no fact shows them: I/O inside a called function (MOD7 has no fact for I/O), and an effect in the body of a lambda value that a callee only calls (the fact "only called" chooses the representation and nothing else, VAL7). VAL8 accepts both limits.

```canoa
import * as time from "std:time"

const started = time.now()   // warning: this runs at the first use of `started`, not at import; do it in `main`

export fn main() {
  print(started > 0)
}
```

A read of a top-level `let` gets the same warning. `start` gets the value of `count` at its first use, but a TypeScript reader expects the value at import (G3):

```canoa
let count = 0
const start = count   // warning: this runs at the first use of `start`, not at import; do it in `main`

export fn main() {
  count = 5
  print(start)
}
```

Output on every target: `5\n`, status 0.

### 4.6 Effects and tasks

- A hidden call (VAL8) is a call of its initializer or default: the first use of a top-level `const` or `let` runs its initializer, and a left-out default runs at its call or literal. The function that holds a hidden call has the effects of that code.
- For narrowing (TYP9) and for module state (VAL8), an `await` counts as a call that reads and writes every shared variable (ASY2). A view of a shared variable never lives across such a point; the compiler copies (VAL8). `language/values-and-ownership.md` has the rules.

### 4.7 How each target stores module state

| Target | Plain `const` | Plain `let` | Lazy cell |
| --- | --- | --- | --- |
| TypeScript | A module-level `const` with the literal. | A module-level `let` with the literal. | A module-level `let` for the state (a number 0 to 3) and a module-level `let` for the value; every use goes through a generated function of the module that runs the table of section 4.2. The state is its own field: `x ??= init()` is wrong for an optional type (VAL8). No top-level expression names an import (MOD8). |
| Rust | A `const` item when the Rust type has a constant form (numbers, `bool`, `char`, `&'static str`); else a `thread_local!` with the native lazy initializer, which nobody can observe because the initializer names no binding and cannot trap. | A `thread_local!` that holds a leaked `&'static RefCell<T>`, or `Cell<T>` for a plain type (TGT3; C-8). | A `thread_local!` that holds a leaked `&'static` cell of the runtime with a `Cell<u8>` state and a `OnceCell`: of `T` for a `const`, of the `RefCell<T>` or `Cell<T>` for a `let`, and, for a binding with a pattern, of a tuple with one element for each name (the value for a `const`, its `RefCell` or `Cell` for a `let`). Every read of a `RefCell` or a `Cell` ends before a write of the same cell starts, and no borrow is held across a call that may write the cell or across an `await` (TGT3). |
| Swift | `nonisolated let`. A constant initializer holds no function value, and a function type in a record is `@MainActor` (ASY3), which Swift counts as `Sendable`. When the type is still not `Sendable` (an optional `extern type` whose native type is not `Sendable`; a constant initializer can only give it `nil`), `nonisolated(unsafe) let`: the value cannot change. | `@MainActor var` with the literal (ASY3, TGT4). | One `@MainActor var` that holds a runtime `CnCell<T>` with the state and the value; it is the one storage `cn_cell_<x>` of `toolchain/ir.md`, section 12.5 (CD-swift-23). Every use calls the generated `@MainActor` function `cn_get_<x>`, which runs the table of section 4.2, at the time that section 4.3 gives; a read takes its result, and a write or a change in place then works on `cn_cell_<x>.value!`. The run-time exclusivity check stays on (C-18). |
| Kotlin | `const val` for a plain `const` of `int`, `float`, `bool` or `string` whose initializer is one literal (a `Lit` of `toolchain/ir.md`, section 4.8, or `-` before a number `Lit`), with at most 21845 UTF-16 code units for a `string`; a top-level `val` for every other plain `const`. The Kotlin form of an operator of SYN8 can call the runtime (`2 ** 10` is `cnIntPow(2L, 10L)`), and kotlinc rejects such a call in a `const val`. A JVM class file holds a constant string in at most 65535 bytes, and one UTF-16 code unit takes at most 3 of them (CD-kotlin-34). | A top-level `var`. | A private top-level `val` that holds a cell object of the runtime with a state field and a value field; every use goes through it. |

The target chapters give the exact text. The table fixes what each form must hold. (CD-execution-21)

The compiler of 0.1 gives the form of the column "Plain `let`" to a private `let` with one name whose initializer is one literal or an array of literals. Every other `let` with a constant initializer keeps a lazy cell. No program can observe the difference; it costs one state test for each use.

**A binding with a pattern.** Its cell (section 4.1) is one private binding of the table, named `cn_state_<first>` after the first name of the pattern (`toolchain/ir.md`, section 12.5). The cell is plain when its initializer is a constant initializer; else it is a lazy cell. Each name of the pattern has the visibility of the binding and the form of its cell (`toolchain/ir.md`, CD-ir-35). Over a plain cell, each name is a plain binding of the table, and its value at the start is its part of the value of the cell. Over a lazy cell, a name holds no value of its own: a read or a write of the name runs the table of section 4.2 on the cell, then reads or writes its part of the value of the cell. So the first use of any name runs the one initializer. (CD-execution-62)

**A use from another module.** A module uses a binding of another module in the form that the declaring module gives it: a plain binding through its native constant or variable, and a lazy cell `x` through the generated function `cn_get_<x>` of the declaring module (`toolchain/ir.md`, section 12.5). Each exported name `x` of a pattern over a lazy cell has its own generated function `cn_get_<x>` in the declaring module. This function runs the table of section 4.2 on the cell, then reaches the part of `x` in the value of the cell. So another module reaches such a name as it reaches a lazy cell (lead decision L12). The using module takes the form from the facts of step 4, never from the summary (section 4.1): lowering copies the fact "constant initializer" of the declaring file into the entry of the binding (`toolchain/ir.md`, section 4.2, rule 6). Of the form of an initializer, the summary holds only a narrower fact, whether the initializer runs no code, and only narrowing reads it (TYP9, point 4; `language/types-and-checking.md`, sections 8.2 and 13.1). On TypeScript a module cannot assign a binding that it imports. So a write to a top-level `let` of another module, plain or lazy, goes through a function or an object of the declaring module; the TypeScript target chapter gives its text. (CD-execution-21)

### 4.8 The thread check

Native code calls Canoa on the thread of the isolate (FFI10). In a debug build of Rust (`cfg(debug_assertions)`) and of Kotlin (build mode `--debug`, TOOL5), every use of a top-level `let` and of a lazy cell first tests that the current thread is the thread of the isolate; on another thread it traps with `canoa: trap: wrong thread` (FFI10, ERR2). A plain `const` is not tested: it cannot change. (CD-execution-22)

- Rust: the thread of the isolate is the thread on which `crate::canoa::cn_isolate()` was called (FFI10). In a debug build a second call of `cn_isolate()` on another thread traps with `wrong thread` (`language/interop.md`, section 11; CD-interop-39).
- Kotlin: the runtime keeps the thread of the isolate in one atomic reference (CD-interop-39). The start function sets it to its own thread (section 3.6, step 3); when no start function runs (FFI10), the first use of a top-level `let` or of a lazy cell sets it. The Kotlin printer writes the test in step 6 of the pipeline, in a `--debug` build only (TOOL2, TOOL5).
- In a release build there is no test. Each thread of Rust then has its own copy of the module state, because the cells are `thread_local!`; this is a bug of the host (FFI10).

## 5. Traps

### 5.1 What a trap is

A **trap** is a bug of the program. A trap ends the current task (ERR3):

- No user code runs while a trap unwinds. There is no `finally`, and a `defer` block ([next], SYN18) does not run after a trap.
- Portable code cannot catch a trap. In Canoa code only the boundaries of `std` stop it (section 5.4, step 3); foreign code can also stop it (section 5.6).
- An expected failure is not a trap; it is a `Result` value (section 6).

`trap(message: string): never` of the prelude raises a trap on purpose:

```canoa
fn checkedRatio(a: int, b: int): float {
  if (b == 0) {
    trap("ratio with b = 0")
  }
  return a / b
}
```

`checkedRatio(1, 0)` writes `canoa: trap: ratio with b = 0`.

### 5.2 The closed list of traps

The kinds of trap are a closed list (ERR2). The table gives the first line of each kind and the operations that raise it. A prelude or `std` function that is not in the table never traps, unless `language/prelude-and-std.md` names one of these kinds for it.

| Kind | First line | Raised by |
| --- | --- | --- |
| index | `canoa: trap: index out of range` | `xs[i]` and `bytes[i]` with `i < 0` or `i >= length`, tested on the `int` value (ERR4); the same index in a place: `xs[i] = v`, `xs[i] op= v`, `xs[i]++`, `xs[i]--`, `&xs[i]`; `xs.swap(i, j)` with `i` or `j` out of range (VAL6); a `+` or a `*` on `int` in index position whose result leaves -(2^53 - 1) to 2^53 - 1 (NUM1). |
| null | `canoa: trap: null value` | `x!` when `x` is `null` (ERR2); `m.get(k)!` used as a place when `k` is absent (TYP5). |
| overflow | `canoa: trap: integer overflow` | `+` and `*` on `int` outside index position, and `-` and `**` on `int`, when the result leaves -(2^53 - 1) to 2^53 - 1 (NUM1); the same for `+=`, `-=`, `*=`, `++` and `--` on an `int` place. Unary `-` never traps. The fixed-width types wrap and never raise it (NUM3). |
| division | `canoa: trap: division by zero` | `a.div(b)`, `a % b` and `a %= b` with `b == 0`, on `int` and on the whole-number types `i8` to `u64` (NUM2, NUM3). `/` never traps. `%` on `float` never traps. |
| conversion | `canoa: trap: conversion out of range` | `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round` when the result is NaN, infinite or outside the range of `int` (NUM2); `int(x)` of a fixed-width whole number outside the range of `int` (NUM6); `T(x)` for a whole-number type `T` when the value does not fit (NUM6); an `int` that comes from native code and is not a whole number in the range of `int` (FFI9, rule 5); a result of `main` outside 0 to 255 (MOD3); `process.exit(code)` with `code` outside 0 to 255 (STD4); in `http.serve`, a `port` outside 0 to 65535 and a response status outside 100 to 599 (`language/prelude-and-std.md`, section 19.5). The rounding functions use this kind (ERR2). |
| exponent | `canoa: trap: negative exponent` | `a ** b` on two `int` with `b < 0` (NUM2). |
| char | `canoa: trap: invalid char` | `char(code)` when `code` is not a Unicode scalar value: below 0, from 0xD800 to 0xDFFF, or above 0x10FFFF (NUM6). |
| argument | `canoa: trap: invalid argument` | `s.repeat(n)` with `n < 0`; `r.step(n)` with `n <= 0` (SYN7); `Array.filled(n, x)` with `n < 0`; a response header of `http.serve` whose name is not a token of RFC 9110 or whose value holds U+000D, U+000A or U+0000 (`language/prelude-and-std.md`, section 19.5); `s.split(sep)` when `sep` is empty at run time (a literal `""` is a compile error, STR3); `x.toFixed(d)` with `d` outside 0 to 100 (NUM6) (ERR2). Also `sort(cmp)` and `toSorted(cmp)` when the target finds that `cmp` is not a consistent order (G10, point 7; ERR2). |
| assertion | `canoa: trap: assertion failed` | `assert(condition, message)` with `condition` false, and `assertEqual(actual, expected)` with `actual != expected`, except where the call stands directly in a `test` block (section 8.2). |
| foreign | `canoa: trap: foreign exception` | A foreign exception (ERR5): an exception or a panic that is not a trap, not a native failure that generated code relies on, not a limit and, in Kotlin, not a `CancellationException`, when it reaches a boundary or the native entry of a `public` function (section 5.6). |
| thread | `canoa: trap: wrong thread` | A use of module state on another thread, in a debug build of Rust and Kotlin (section 4.8; FFI10); a second call of `cn_isolate()` on another thread, in a debug build of Rust (CD-interop-39). |
| cycle | `canoa: trap: <name> is used while it is being initialized` | A use of a lazy cell in the state "running" (section 4.2; VAL8). |
| failed | `canoa: trap: initializer of <name> failed` | A use of a lazy cell in the state "failed" (section 4.2; VAL8). |
| message | `canoa: trap: <message>` | `trap(message)`. |

These are not traps (ERR2; G10, point 8): stack exhaustion, out of memory, a collection above 2^31 - 1 elements, and a size that a runtime cannot hold. The measured sizes are these: on Node and Deno (V8) an array stops at 2^27 elements, a `Map` or a `Set` at 2^24 entries, and a string at 2^29 - 24 UTF-16 code units; on Bun (JavaScriptCore) a string stops above 2^31 - 1 UTF-16 code units; on the JVM a string that is not Latin-1 stops near 2^30 UTF-16 code units (section 2.2, point 8). At such a limit the process stops and never goes on (section 5.6); its status and its text are not fixed. In a library and in a browser, a limit that TypeScript or Kotlin raises as an exception goes to the host (ERR3, point 3).

`await task` and `Task.all` on a task that trapped raise the trap of that task again, with the same first line (section 7.4). This is not a new kind.

### 5.3 The text that a trap writes

- The first line is `canoa: trap: ` followed by the text of the kind, then one line feed, in UTF-8 (ERR2).
- For `trap(message)` the message is written as it is. When the message holds a line feed, the first line ends at the first line feed, and only that part is compared (G9). (CD-execution-26)
- A second line `  at <file>:<line>` (two spaces first) is optional and is not compared (ERR2). Native text that follows (the report of the Swift runtime, a stack of Node) is not compared either (G10, point 9).
- The runtime flushes standard output before it writes a trap line (STR7).
- Under the start function the runtime writes the trap line. In a library the native caller decides what to write (section 5.8); only the line of an unobserved trap is written by the runtime there (ERR3, point 7).

### 5.4 How a trap travels

1. **Raise.** Generated code calls the trap function of the runtime with the text of the kind; or a native failure happens that the generated code relies on (section 5.6).
2. **Unwind.** The trap leaves every frame of the current task up to the nearest boundary. No Canoa code runs on the way. The runtime itself may run on the way: the function of a lazy cell whose initializer the trap leaves sets the cell to "failed" (section 4.2), with `try ... finally` in TypeScript and Kotlin and with a value whose `Drop` sets the state in Rust.
3. **Stop.** The trap stops at the first boundary that it reaches (ERR3, point 3). Foreign code that catches the trap on its way stops it first (section 5.6). The boundaries are:
   - the boundary of the main task, in the start function: section 3.6, step 7;
   - the boundary of a spawned task: the task ends with the trap (section 7.5);
   - the boundary of a request of `http.serve`: the answer 500 (section 7.10);
   - the boundary of a test, in the test runner: the `FAILED` line (section 8.5).
4. **Again.** `await task` and `Task.all` raise the kept trap again in the awaiting task (section 7.4), which goes back to step 2 there.

The native entry of a `public` function (section 5.8) is not a boundary: it passes the trap on to the native caller.

On Swift a trap does not travel: the trap function acts at once (section 5.9).

### 5.5 The protocol on each target

| | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| Raise | `throw` of an `Error` whose `message` is the trap line and that carries the property `Symbol.for("canoa.trap")` with the value `true` (TGT2). | `std::panic::panic_any(CnTrap { line })`, with `pub struct CnTrap { pub line: String }` in the runtime. | A call of the runtime function `nonisolated func cnTrap(_ text: String) -> Never`; it is `nonisolated`, so a `nonisolated` function can call it (ASY3). Generated code tests every condition itself (ERR2). | `throw CnTrap(line)`, with `class CnTrap(val line: String) : RuntimeException(line)` in the runtime. |
| Travel | A JavaScript exception through the frames; the rejection of the promise of an `async` function. | An unwinding panic. | None: the trap function ends the process. | A JVM exception; through a coroutine it completes the task with the exception. |
| Boundary | `try`/`catch` and promise rejection handlers in the start function, the supervisor and the test runner. | `std::panic::catch_unwind` with `AssertUnwindSafe`; for an `async` body, a runtime future that polls the body inside `catch_unwind`. | None. | `try`/`catch` of `Throwable` in the start function, the supervisor and the test runner. A `CancellationException` passes on and is never taken as a trap; a `VirtualMachineError` is a limit (section 5.6); every other `Throwable` is a trap. |
| Line | `e.message` when `cn_isTrap(e)`; else the rule of section 5.6. | `CnTrap.line`; else the rule of section 5.6. | The text given to `cnTrap`. | `CnTrap.line`; else the rule of section 5.6. |
| In the main task | Flush, the line to file descriptor 2, `process.exit(70)`. In a browser, the line with `console.error`. | Flush, the line to standard error, `std::process::exit(70)`. | Under the start function: flush, the line to file descriptor 2, `exit(70)`. Without it: `fatalError(line)`. | Flush, the line to `System.err`, `exitProcess(70)`. |
| Extra | The handlers of section 3.6, step 2. | The panic hook (below). | The signal handlers of section 3.6, step 2. | None. |

The trap helpers of the TypeScript runtime (`cn_overflowTrap`, `cn_divTrap`, `cn_convTrap`, `cn_charTrap`, `cn_argTrap` and `cn_indexTrap`, `language/numbers-and-text.md`, section 14.1) call `cn_trap` (section 7.8) with the text of their kind. So they throw the marked `Error` of the row "Raise", and every boundary and `cn_isTrap` see a trap.

The Rust panic hook (ERR3, point 1). The start function installs it with `std::panic::set_hook`. On each panic it runs these steps. (CD-execution-27)

1. When the current thread is not the thread of the isolate, it calls the hook that was installed before it (by default the hook of the standard library), and does nothing more.
2. When the build uses `panic = "abort"` (`cfg!(panic = "abort")`), it computes the trap line from the payload (section 5.6), flushes standard output, writes the line (in a test program the `FAILED` line first, section 8.5), and calls `std::process::exit(70)`. So the process stops as on Swift (ERR3, point 6).
3. Else it writes nothing. The boundary that stops the panic writes what the protocol asks.

### 5.6 Native failures and foreign exceptions

**Native failures that generated code relies on.** An emitter may rely on a native failure of the target only where the runtime turns it into the same line (ERR2). Each target chapter lists the native failures that its generated code relies on, with the kind of each. At a boundary, and in the native entry of a `public` function, the runtime maps exactly these failures to their lines. Swift relies on none.

**Every other failure is a foreign exception.** An exception or a panic that is not a trap, not one of the failures of the list above, not a limit (below) and, in Kotlin, not a `CancellationException` is a foreign exception (ERR5). It is the trap `foreign exception` when it reaches a boundary or the native entry of a `public` function. This covers an exception of foreign code, a panic of a host function in Rust, and a native failure that the generated code does not rely on (that is a bug of the compiler).

**A limit is never stopped** (G10, point 8; ERR3, point 3). At a limit the process stops, also in a spawned task, a request handler or a test: no boundary lets the program go on after it. In a library and in a browser, the host gets a limit that is an exception (below).

- Rust and Swift: a stack overflow and an allocation failure end the process natively; the size test of TYP5 ends it from the runtime.
- TypeScript: the runtime tests a limit with `cn_isLimit(e)`. It is true for a `RangeError` whose `message` starts with `Maximum call stack size exceeded` (the text of V8; JavaScriptCore adds a period), or is one of `Invalid string length`, `Invalid array length`, `Map maximum size exceeded`, `Set maximum size exceeded`, `Array buffer allocation failed` (V8: a buffer that memory cannot hold) and `Out of memory` (JavaScriptCore: a string, a buffer or a `join` that is too large). It is also true for the `InternalError` "too much recursion" of SpiderMonkey in a browser, and for the error that the size test of TYP5 throws. The runtime tests a negative count itself before it makes an array (`invalid argument`), so `Invalid array length` comes from a size limit only. A full heap ends Node and Bun natively; a buffer or a string that memory cannot hold is a `RangeError` (above).
- Kotlin: a `VirtualMachineError` (`StackOverflowError`, `OutOfMemoryError`) is a limit.
- When a boundary meets a limit of TypeScript or Kotlin, it does not turn it into a trap. The handlers of section 3.6, step 2 (the process handlers, and the handlers of `window` in a browser) test `cn_isLimit(e)` first: a limit there follows this rule, and they write no trap line. Under the start function, outside a browser, the runtime flushes standard output, writes the native text of the failure to standard error, and calls the native exit with 70. G10, point 8 does not fix the status of a limit, so 70 is allowed. Without the start function, and in a browser, the boundary of a task throws the limit again outside the task (`queueMicrotask` on TypeScript; the uncaught-exception handler of the thread on Kotlin), and the host decides (ERR3, point 3). The native entry of a `public` function throws a limit to its native caller unchanged (ERR3, point 7).

**Traps that cross foreign frames stay traps** (ERR5). The catch of an `extern fn` that returns `Result<T, Error>` passes a trap on (section 6.5).

**Foreign code that catches.** Foreign code can catch the exception of a trap that passes through it: a TypeScript library that catches the errors of a callback, or a rejection handler of a promise that ignores the error. The trap then ends there (ERR5). No line is written, and the exit status does not change. The state follows section 5.7 (ERR3, point 4). What the foreign code does next comes from outside the program (G10, point 11).

A trap that foreign code does not stop goes on to the next boundary (ERR5). On TypeScript a trap that reaches the event loop, also as a rejection that foreign code drops, reaches the handlers of section 3.6, step 2, and step 7 runs; in a library it reaches the host. On Swift and with `panic = "abort"` the trap stops the process first (sections 5.9 and 5.10).

**Where an exception leaves Canoa code.** The native entry of a `public` function (section 5.8) also turns a foreign exception (section 5.2) into the trap `foreign exception` before it passes it to the native caller (ERR3, point 7; ERR5). A lambda given to foreign code and an `export` function that a TypeScript file calls have no catch, so a foreign exception crosses them unchanged. On TypeScript and Kotlin the catch of an outer `extern fn` with `Result` can then make it an `Err` (ERR5; G10, point 11). On Rust the panic stays a trap (section 6.5).

### 5.7 The state after a trap

A boundary that stops a trap lets other code go on: other tasks, the awaiting task, the next request. That code sees this state (ERR3, point 4):

1. Every statement that finished before the trap keeps its effect: stores, output, the values of cells. A `print` whose argument the trap left wrote no byte (STR7).
2. A place whose change was in progress holds its old value or a partly changed value. Both are valid values of its type (G10, point 5). Such places are: an `&` argument of a call that trapped, the target of a compound assignment, a collection inside `sort` (it holds its old content or a permutation of it: `language/prelude-and-std.md`, section 8.2, rule 7), a shared variable passed with `&` (VAL6).
3. A lazy cell whose initializer the trap left is "failed" (section 4.2).
4. Module state is not reset. Only a new start of a test program gives fresh module state (section 8.5).

The sample of point 5 in section 2.2 shows rule 2.

### 5.8 A trap in a library

A library has no start function. When native code calls a `public` function and the call traps, the native caller gets (ERR3, point 7; FFI9, rule 9):

| Target | What the native caller gets |
| --- | --- |
| TypeScript | The `CnTrap` exception: the `Error` marked with `Symbol.for("canoa.trap")`. The runtime exports `cn_isTrap(e: unknown): boolean` to test it. |
| Rust | The panic unwinds to the caller with the payload `CnTrap` (`canoa::cn_rt::CnTrap`). |
| Kotlin | The exception `CnTrap`. |
| Swift | `fatalError` with the trap line; the process stops. |

- Where native code calls a `public` function, the native entry (`language/interop.md`, section 10.1; CD-interop-37) turns a native failure into `CnTrap` (`catch_unwind` in Rust, a `catch` in TypeScript and Kotlin; ERR3, point 7), and also a foreign exception (section 5.6).
- Status 70, the flush, the panic hook, the process handlers and the signal handlers belong to the start functions only: `cn_main`, and the test start function of section 8.3 (MOD3). The host decides what to do (ERR3, point 7).
- An unobserved trap of a spawned task writes its line to standard error when the task ends, and nothing else happens; there is no exit status to set (ERR3, point 7).

Sample. The library has:

```canoa
public fn average(xs: float[]): float {
  if (xs.length == 0) {
    trap("average of no values")
  }
  return xs.reduce((s, x) => s + x, 0.0) / xs.length
}
```

A Rust host:

```rust
let r = std::panic::catch_unwind(|| app::canoa::stats::average(&[]));
if let Err(payload) = r {
    if let Some(t) = payload.downcast_ref::<app::canoa::cn_rt::CnTrap>() {
        eprintln!("{}", t.line); // canoa: trap: average of no values
    }
}
```

A TypeScript host:

```ts
import { average } from "./stats.cn.ts";
import { cn_isTrap } from "./cn_rt.ts";

try {
  average([]);
} catch (e) {
  if (cn_isTrap(e)) console.error((e as Error).message);
  else throw e;
}
```

The import path of the runtime module is fixed by `targets/typescript.md`.

### 5.9 The limits of Swift

Swift cannot unwind a trap (ERR3, point 5). In 0.1 (O8):

1. Every trap stops the process: in the main task, in a spawned task, in a request handler and in a test.
2. Under the start function the trap function flushes standard output, writes the trap line and calls `exit(70)`. Without the start function it calls `fatalError` with the trap line. The trap function reads the flag that the start function sets (section 3.6, step 1), so the choice is made at run time.
3. Generated Swift tests every condition of section 5.2 itself and calls the trap function; it relies on no native failure (ERR2).
4. Under the start function the runtime installs handlers for `SIGILL`, `SIGTRAP` and `SIGABRT` that flush standard output and end with status 70. They catch a native failure that generated code did not test, for example the run-time exclusivity check (C-18). Under the start function the runtime also ignores `SIGPIPE`, so a write to a closed pipe never stops the process (ERR3, point 5).
5. A trap in a test program writes the `FAILED` line before it ends, so the protocol of section 8.4 is the same as on the other targets.
6. A conformance case that needs a trap stopped in a task is `unsupported` on Swift (TEST1). G10, point 6 lists the difference.

### 5.10 The panic strategy of Rust

1. Generated Rust needs `panic = "unwind"`, the default of Cargo (ERR3, point 6). Canoa never sets the panic strategy of the user's crate (G7).
2. With `panic = "abort"`, the panic hook of the start function stops the process with status 70 at every trap (section 5.5, step 2); a Rust program then behaves as a Swift program (G10, point 6). In a library with `panic = "abort"`, the host's panic hook runs and the process aborts.
3. `canoa check` reads the profiles that Cargo uses for the crate (it never edits a manifest, G7). The crate manifest is the nearest `Cargo.toml` at or above the package folder. The root manifest is the first `Cargo.toml` at or above the folder of the crate manifest, the crate manifest included, that has a table named `workspace` or `workspace.<x>` (by the table names of point 2 below). With none, it is the crate manifest. Cargo reads profiles only from the root manifest. An override table `[profile.<p>.package.<name>]` cannot set `panic`, and Cargo ignores `panic` in the profiles `test` and `bench`. The check tests lines and parses no TOML (TOOL4).
   1. Each line is taken without its leading and trailing white space. A line that starts with `#` is skipped.
   2. A line that starts with `[` ends the current profile. When it starts with `[` and not with `[[`, it starts a table. The name of the table is the text between the `[` and the first `]`, with every space, tab, double quote and single quote removed. A name `profile.<p>` in which `<p>` has no `.` and is neither `test` nor `bench` starts the profile `<p>`.
   3. Inside a profile, a line whose text without white space starts with `panic="abort"` or `panic='abort'` gives one warning for that profile, in the order of the file: "Profile `<profile>` sets `panic = \"abort\"`: a trap in a task or a request handler will stop the process (ERR3)."

   The check does not read `members`, `exclude`, `package.workspace`, a dotted key (`profile.release.panic`), an inline table, `.cargo/config.toml` or an environment variable. Such a form gives a wrong warning or none, and the panic hook still stops such a process with 70 (section 5.5, step 2). A `Cargo.toml` that does not exist, or that `canoa_host::read_text` cannot read, gives no warning and no failure. `canoa test` builds its scratch host with a manifest of its own (`toolchain/cli-and-projects.md`, section 11.3), so a profile of the user's manifest never applies to a test. (CD-execution-29)
4. Generated Rust holds a `RefCell` borrow across a call only when the call cannot write the cell, and the unwinding of a trap ends the borrow (ERR3, point 6; TGT3), so no trap leaves a cell borrowed for the code that goes on.
5. A program must not depend on containment: on Swift and with `panic = "abort"` no boundary stops a trap (ERR3, point 6).

## 6. Expected failures: `Result` and `try`

There are no exceptions in portable code (ERR1). An expected failure is a value of the prelude enum `Result<T, E>` with the variants `Ok` and `Err`; `language/prelude-and-std.md` has its text. `Result` is an ordinary enum on every target (ERR1, C-12): a union on `kind` in TypeScript, an enum in Rust and Swift, a sealed interface in Kotlin. A `Result` is handled with `match`, `is`, its methods, or `try`.

```canoa
import * as json from "std:json"

type Config = { port: int }

export fn main() {
  match (json.decode<Config>("{\"port\": 8080}")) {
    .Ok(config) => print(config.port),
    .Err(e) => print(e.message),
  }
}
```

### 6.1 The rule of `try`

`try expr` unwraps `.Ok` or returns the `.Err` from the nearest enclosing function or lambda (ERR1).

**Checks.** The compiler checks `try expr` in these steps:

1. `try` is a prefix operator with the precedence of `await`. With both, the form is `try await f()` (ERR1).
2. Let `F` be the nearest enclosing `fn` or lambda. The result type of `F` must be `Result<U, E>`; for an `async fn` this is its written (awaited) result type. Else it is an error: "`try` returns the error from this function, so the function must return `Result`." This is the error `try-outside-result` (CN2619). A `test` block and a top-level initializer are not functions that return `Result`. (CD-execution-30)
3. `expr` gets the expected type `Result<_, E>` (ERR1; TYP8), so `.Ok(...)` and `.Err(...)` written there are inferred. The type of the value is the `join` of the values that a choice in `expr` gives (`language/types-and-checking.md`, section 5.3). A record literal, `[]` and `null` in `.Ok(...)` take the type of the other values. The values are of these kinds: (a) without a record literal; (b) with a literal inside a call or a `try` in the argument, as `.Ok(id({ v: 1.5 }))`; (c) with a literal as the argument of a named function, as `ok({ v: 1.5 })`; (d) with a literal in `.Ok(...)` itself. In (b), a named function comes before `.Ok`. In (a), an `.Ok(...)` whose type does not convert to the type of the named functions takes that type, so `try (c ? ok(u) : .Ok(1))` with `u: u8` is a `u8`; without a named function there, `.Ok(u)` and `.Ok(1)` have no `join`. A record literal takes the type of the values of an earlier kind. Without one it has its own type, and a literal that has none, as `{ w: [] }`, takes the type of the others. Two literals of one kind with two types of their own have no `join`, so `try (c ? .Ok({ v: 1.5 }) : .Ok({ v: 1 }))` is `branch-types`, as without `try`. The order of the values decides nothing.
4. When the type of `expr` is an optional `T?`, it is an error that names the form `?? return` (ERR1; section 6.3). This is the error `try-on-optional` (CN2620); `language/diagnostics.md`, section 7.8, gives its message.
5. The type of `expr` must be `Result<T, E2>`. When `E2` is `E`, the step ends. When `E` is the prelude `Error` and `E2` is `Display` (TYP7), `try` converts (below). Every other pair is the error `try-error-type` (CN2621). Its fix inserts `.mapErr((e) => e)` after the operand, with parentheses by rule 1 of `language/typescript-forms.md`, section 2.6: `try (await f()).mapErr((e) => e)`, but `try f().mapErr((e) => e)`. The fix is not safe. When `E2` converts to `E` by an implicit conversion (`language/types-and-checking.md`, section 5.1), for example `int` to `float`, the fixed text has no error. Otherwise, by check 3 the lambda must return `E`, so the checker reports `type-mismatch` at the body `e`, and the author writes the conversion there (ERR1).
6. A converting `try` needs a known error type (ERR1). When `E2` is a type parameter, or a type with no declared name that holds a type parameter at any depth (`T[]`, `[T, string]`, `Box<T>?`), the type name of the conversion below belongs to the type argument of the caller and is known only at run time. This is the error `try-generic-error` (CN2625); `language/diagnostics.md`, section 7.8, gives its message. A named type keeps its name with any type arguments, so `Box<T>` converts. Its fix inserts ``.mapErr((e) => Error(`${e}`))`` after the operand, with parentheses as in check 5. The fix is not safe: the `Error` that it makes has the name `Error`.
7. The type of `try expr` is `T`.

**Run.** At run time:

1. `expr` is evaluated.
2. When its value is `.Ok(v)`, the value of `try expr` is `v`.
3. When its value is `.Err(e)`, `F` returns `.Err(e)` at once, or `.Err(c(e))` with the conversion `c`. The rest of `F` does not run. When `F` is a lambda, only the lambda returns.

**The conversion to `Error`.** `c(e)` is the `Error` whose `name` is the Canoa type name of `E2` and whose `message` is `string(e)`, the text of `e` by STR7 (ERR1). The type name is the name of the type as its declaration writes it, with no module path and no type arguments: `JsonError`, `HttpError`, `Box` for `Box<int>`. An alias is replaced by its target first (TYP11), so two names of one type give one name. A primitive type gives its keyword: `string`, `int`. A type with no declared name gives its written form, with one space after each `,` and `:`: `int[]`, `[int, string]`, `string?`. (CD-execution-31) The result is the same on every target (ERR1).

`Error(text)` makes an `Error` with the `name` `Error` and the `message` `text` (ERR1, ERR5). Its text (STR7) is `<name>: <message>`, or the name alone when the message is empty.

```canoa
import * as json from "std:json"

type Config = { port: int }

fn loadConfig(text: string): Result<Config, Error> {
  const config = try json.decode<Config>(text)
  if (config.port <= 0) {
    return .Err(Error("port must be positive"))
  }
  return .Ok(config)
}

export fn main() {
  match (loadConfig("{\"port\": 0}")) {
    .Ok(c) => print(c.port),
    .Err(e) => print(e),
  }
  match (loadConfig("{")) {
    .Ok(c) => print(c.port),
    .Err(e) => print(e.name),
  }
}
```

Output on every target: `Error: port must be positive\nJsonError\n`, status 0.

**Mapping.** `try` is a high-level form of the IR (TGT7). The capability table gives Rust a native pass of an error (`?`); for the other targets `legalize` writes a test, the conversion and a `return`. `toolchain/ir.md` has the forms.

### 6.2 `main` and `try`

`main` returns nothing or an `int`, so `try` cannot stand directly in `main` (section 6.1, check 2). A program handles the `Result` with `match`, or turns a bug into a trap with `?? trap(...)` on an optional.

### 6.3 Optionals: `?? return`, `?? break`, `?? continue`

`try` on a `T?` is an error that names `?? return` (ERR1). These forms are legal (ERR1):

- `opt ?? return x` leaves the nearest enclosing function or lambda as `return x` there would, when `opt` is `null`; else its value is the non-null value of `opt`.
- `opt ?? break` and `opt ?? continue` leave or continue the nearest loop.
- `opt ?? trap(message)` is an ordinary `??` whose right side has the type `never`.

```canoa
fn firstWord(text: string): string {
  const first = text.split(" ").at(0) ?? return ""
  return first
}
```

### 6.4 No dropped `Result`

A call, `await` or `try` statement whose value is a `Result` is an error, and so is a `spawn` statement whose task gives a `Result` (SYN16, ERR1): "`json.decode` can fail and its result is dropped. Write `try json.decode(...)`, handle it with `match`, or drop it on purpose: `_ = json.decode(...)`." The fixes are `try`, `match` and `_ = ...`. For a `spawn` statement the fix is `_ = spawn f(x)`; to handle the failure, keep the task and `await` it (section 7.3).

```canoa
import * as http from "std:http"

export async fn main() {
  _ = await http.fetch({ url: "https://example.com/ping" })
}
```

`http.fetch` exists on TypeScript only in 0.1 (STD4), so this program builds for TypeScript.

### 6.5 Foreign failures

A foreign function that can fail is an `extern fn` whose declared result type is exactly `Result<T, Error>` (ERR5). Only for such a function the emitter writes a catch around the foreign call. `language/interop.md`, section 3.7 gives the exact text on each target; in short:

| Target | Generated catch (ERR5) |
| --- | --- |
| TypeScript | `try { ... } catch (cn_e) { if (cn_isTrap(cn_e) \|\| cn_isLimit(cn_e)) throw cn_e; return Err(cn_error(cn_e)) }`; for `extern async fn` the call is awaited inside the `try`. |
| Rust | The host function returns `Result<T, E>` with `E: Display`; the generated function maps it with `map_err(cn_rt::error_in)`. A panic is a trap, not an `Err`. |
| Swift | `do { ... try ... } catch { ... CnError(error) }`, with `try await` for an `async` host function; the host function is declared `throws`. |
| Kotlin | `catch (cn_e: Exception) { if (cn_e is CancellationException \|\| cn_e is CnTrap) throw cn_e; ... cnError(cn_e) }`. |

The runtime functions `cn_error`, `cn_rt::error_in`, `CnError` and `cnError` make the `Error` by the rule of `language/interop.md`, section 3.7, rule 5 (CD-interop-7): the `name` is the native type name of the failure (ERR5), and the `message` is the text of the failure. The exact rule of each target belongs to the runtime of its target chapter. Both values come from outside the program and differ between targets (G10, point 11).

Every other `extern fn` has no catch. An exception that it throws is the trap `foreign exception` at the next boundary or native entry of a `public` function (section 5.6). On TypeScript and Kotlin the catch of an outer `extern fn` with `Result`, whose foreign code called back into Canoa, can take it first (section 5.6; ERR5). A trap that crosses foreign frames stays a trap: the catch above passes it on (ERR5). The catch passes a limit on too (ERR3, point 3).

```canoa
extern fn readSetting(key: string): Result<string, Error>

export fn main() {
  match (readSetting("theme")) {
    .Ok(value) => print(value),
    .Err(e) => print(`failed: ${e.message}`),
  }
}
```

The TypeScript host function `export function readSetting(key: string): string` throws `new Error("no such key")`. The program prints `failed: no such key`.

## 7. Tasks

### 7.1 `async` functions and `await`

Canoa uses the native async of each target (ASY1): `async function` in TypeScript, `async fn` in Rust, `async` functions in Swift, `suspend fun` in Kotlin.

- `async fn load(id: int): User` writes the awaited type (ASY1).
- A call of an `async` function needs `await` or `spawn` (ASY1). A call with neither is the row `ts-floating-call` (CN2701). `.then`, `.catch` or `.finally` on such a call is the row `ts-then` (CN2703) (`language/typescript-forms.md`, section 10; `language/types-and-checking.md`, section 11.5).
- `await` stands only in an `async fn`, in an `async` lambda, or in a `test` block (section 8.1; ASY1, MOD4). Elsewhere it is the row `ts-await-sync` (CN2702). The nearest enclosing function, lambda or `test` block counts.
- The operand of `await` is a call of an `async` function, method or function value, a value of type `Task<T>`, or a foreign value (FFI5a; `language/interop.md`, section 6.2), whose awaited result is a foreign value. Parentheses around the operand change nothing: `await (f())` is `await f()`. Any other operand is an error: "`await` waits for an async call or a `Task`." (CD-execution-34)
- `await f(x)` runs `f` in the current task. It is not a point where another task must run (ASY1).
- `Promise<T>`, `.then(...)` and `Promise.all` are the rows `ts-promise`, `ts-then` and `ts-promise-all` of SYN14 (ASY1).

The runtime parts for async (tokio in Rust, kotlinx.coroutines in Kotlin) are written only when generated code names one of their items (TGT6, ASY3, TGT5). The start function of a program that uses async names one (ASY6), and so can the code of a library.

### 7.2 A task runs alone between two `await`s

Between two `await`s a task runs alone (ASY2). An `await` is a point where the other tasks of the isolate can run. Which ready task runs next is not specified (G10, point 2). So straight-line code between two `await`s is never interleaved with another task, and a change of module state there is never seen half done by another task.

```canoa
let balance = 100

async fn pay(amount: int) {
  if (balance >= amount) {
    balance -= amount
  }
}
```

No other task runs between the test and the change, because there is no `await` between them.

### 7.3 `spawn`

`spawn call` starts a new task (ASY1, ASY5).

1. The operand is a call of an `async` function, method or function value. Parentheses around the operand change nothing: `spawn (f())` is `spawn f()`. A `spawn` of any other expression, also of a call of a function that is not `async` and of a call on a foreign value, is an error: "`spawn` starts an async call; `<name>` is not async." (CD-execution-35) A spawn of a lambda is the call of a function value: `const job = async () => { ... }`, then `spawn job()`.
2. At the `spawn` the current task evaluates the callee, the receiver, the arguments and the default value of each parameter that the call leaves out, in the order of VAL12 (ASY1, ASY5). It stores in the task the callee when the callee is a function value, the receiver and every argument, a default value included (ASY1; VAL4; `language/values-and-ownership.md`, section 6.4). Each is a store of VAL4: the ownership pass moves, copies or shares it (a handle, VAL3) by the rules there, never aliases it. So the body sees no later change of a local variable of the caller, except a shared variable (VAL1) that a stored function value captures: a lambda captures variables, not values (VAL7). An `&` argument in a `spawn`, and `spawn x.m()` where `m` takes `&self`, are the error X4 (VAL13).
3. The body of the call does not start before the current task reaches its next `await` or ends (ASY5).
4. The value of `spawn f(x)` is a `Task<T>`, where `T` is the awaited result type of `f`. As a statement, `spawn f(x)` runs the task and nobody waits for it (ASY1; SYN16). When `T` is a `Result`, the statement is the error `dropped-result` (SYN16); `_ = spawn f(x)` runs the task and drops its result on purpose.
5. The task runs on the isolate (section 7.7). The supervisor counts it as live until it ends (section 7.8).

`spawn` may stand in any function, also in one that is not `async`, except in the text of a top-level initializer (section 4.5).

```canoa
let log: string[] = []

async fn child() {
  log.push("child")
}

export async fn main() {
  const t = spawn child()
  log.push("main")
  await t
  print(log.join(" "))
}
```

Output on every target: `main child\n` (ASY5). A native call of an `async` function in TypeScript would print `child main`.

A `Task<T>` value is a handle (VAL3): a second binding refers to the same task (VAL1: "what a `Task` refers to" is shared state). A `Task` has no text and no JSON codec (STR7, STD3).

### 7.4 `await task` and `Task.all`

`await task` (ASY1):

1. When the task has ended with the value `v`, the result is `v`. Each `await` gives its own value (VAL1). The result that the task holds never moves: the ownership pass shares a handle and copies every other value that is not plain, a `string` included (VAL4; reason `cannot-move`, VAL9; `language/values-and-ownership.md`, section 9.14). `Task.all` stores each result in the same way.
2. When the task has ended with a trap, the same trap is raised in the awaiting task, with the same first line.
3. When the task runs, the awaiting task waits until it ends, then step 1 or 2.

A second `await` of the same task gives the same result or the same trap (ASY1).

`Task.all(tasks: Task<T>[]): T[]` is `async` (ASY1):

1. It waits until every task of the argument has ended, also after one of them trapped.
2. When at least one task trapped, it raises the trap of the first such task in argument order.
3. Else its result holds the value of each task in argument order. An empty argument gives `[]`. A task that stands twice in the argument gives its value twice. (CD-execution-36)

For tasks of different types: `spawn` each, then `await` each (ASY1). `Task.race` is [next] (ASY4): nothing can cancel a task in 0.1.

```canoa
import * as time from "std:time"

async fn square(n: int): int {
  await time.sleep(10 - n)
  return n * n
}

export async fn main() {
  const tasks = [spawn square(1), spawn square(2), spawn square(3)]
  print(await Task.all(tasks))
}
```

Output on every target: `[1, 4, 9]\n`, in argument order, although the tasks end in the other order.

### 7.5 A task that traps

A trap in a spawned task ends that task, and the task keeps the trap (ERR3, point 2). A task is **awaited** when an `await` of it, or a `Task.all` that holds it, has started and waits for it (ERR3, point 2). Nothing in Canoa can stop such a wait in 0.1, so a wait that has started lasts until the task ends; native code can drop one (section 7.8, CD-execution-64).

When a spawned task ends with a trap, the supervisor runs these steps at that moment (C-14; ERR3, point 2).

1. It keeps the trap in the task.
2. When the task is awaited, it writes nothing; each waiter raises the trap (section 7.4).
3. When the task is not awaited, the trap is **unobserved** (ERR3, point 2): the runtime flushes standard output, writes the trap line to standard error, and records the unobserved trap. The program goes on. Under the start function the exit status will be 70 (section 3.4). Without the start function nothing else happens (ERR3, point 7). In a test program section 8.5 holds.
4. A later `await` of the task raises the trap again (step 2 of section 7.4). Then the trap line can stand twice on standard error; only the first line of standard error is compared (G9).

On Swift the trap stops the process at once (section 5.9).

Whether a waiter has started when the task ends can depend on which ready task runs first (G10, point 2). When the waiter is the main task, both orders end with status 70: an awaited trap reaches the main task (section 3.6, step 7), and an unobserved trap sets the status (section 3.4, rule 3) before the later `await` raises it in the main task.

```canoa
import * as time from "std:time"

async fn fails(): int {
  trap("bad input")
}

export async fn main(): int {
  spawn fails()
  await time.sleep(10)
  print("main goes on")
  return 0
}
```

On TypeScript, Rust and Kotlin: `fails` ends with the trap before anybody awaits it; the runtime writes `canoa: trap: bad input`; `main` prints `main goes on` and returns 0; the status is 70. On Swift: no output, `canoa: trap: bad input`, status 70.

### 7.6 The end of a program

Section 3.8 holds the end of a program (ASY6), and section 3.9 holds `process.exit`. In short: the program ends when `main` has returned and every spawned task has ended; `process.exit`, a trap that stops the process and a limit abandon the live tasks.

### 7.7 The isolate

An isolate runs one thread of Canoa code and owns its module state (ASY3). In 0.1 a program has one isolate, also a server; more isolates are [next] (ASY4). Every task of a program runs on that one isolate.

| Target | The thread of the isolate |
| --- | --- |
| TypeScript | The realm. |
| Rust | The thread on which `cn_isolate()` was called; the start function calls it (FFI10). Async code runs on one `tokio::runtime::LocalRuntime` there (ASY3). |
| Swift | The main actor: every function with module state, `spawn`, an `extern fn` call or an unknown call is `@MainActor`; every other function runs where its caller runs (ASY3). |
| Kotlin | Under the start function, the thread of `cnMain`, which also runs `runBlocking`; when no start function runs (FFI10), the first thread that uses module state (section 4.8). A generated `suspend` function never changes the dispatcher (FFI10). |

### 7.8 The supervisor: a contract

Every target needs a supervisor in its runtime (ERR3, point 2). This section gives its contract: its data and its functions. The names are written in the snake-case form; each target chapter gives the native spelling (`cn_spawn` in TypeScript and Rust, `cnSpawn` in Swift and Kotlin). (CD-execution-38)

**Data.** For the isolate: `live`, the number of spawned tasks that have not ended; `unobserved`, a flag that is true after an unobserved trap; `under_main`, the flag of section 3.6, step 1; `testing`, true in a test program. For each task: `outcome`, one of "running", "value `v`" and "trap with the line `l`"; `waiters`, the number of waits that have started.

**A dropped wait.** Nothing in Canoa ends a wait before its task ends (ASY4), but native code can: on Rust, `tokio::time::timeout` drops the future of a wait that is late, and on Kotlin, `withTimeoutOrNull` or the end of a scope of the host cancels its coroutine. A dropped wait leaves `waiters`. When no wait is left, a trap of the task is unobserved: step 3 of `finish` writes it when the task traps later. When the task had trapped before the drop (`Task.all` still waited for another task), the drop does that step. The trap of a task is written one time. A promise of TypeScript cannot be dropped, so its wait goes on and counts. (CD-execution-64)

**`cn_spawn(start) -> Task<T>`**

1. Make a task with the outcome "running" and 0 waiters.
2. Add 1 to `live`. Under the start function on TypeScript, when `live` goes from 0 to 1 while the timer of section 3.8 is not armed (step 5 of section 3.6 did not arm it, or it was cleared), arm the timer.
3. Schedule `start` on the isolate so that it starts after the current task reaches its next `await` or ends (ASY5).
4. When `start` runs, run it inside the boundary of a spawned task. When it ends, call `finish` with its value or its trap.
5. Return the task.

**`finish(task, outcome)`** (inside the runtime)

1. Store the outcome.
2. Subtract 1 from `live`.
3. When the outcome is a trap and `waiters` is 0: when `testing`, run section 8.5; else flush standard output, write the trap line to standard error, and set `unobserved`. Under the start function on TypeScript, also set `process.exitCode` to 70.
4. Wake every waiter of the task.
5. When `live` is 0, wake the wait of `cn_wait_all`. Under the start function on TypeScript, when `main` has returned, also clear the timer of section 3.8.

**`cn_await(task) -> T`** (async)

1. Add 1 to `waiters`.
2. While the outcome is "running", wait.
3. Outcome "value `v`": return `v` (with the one copy or share that the ownership pass marks at the `await` node, section 7.4; no other code copies it again). Outcome "trap": raise the trap with the same line in the current task.

**`cn_all(tasks) -> T[]`** (async)

1. Add 1 to `waiters` of each task of the list.
2. Wait until no task of the list is "running".
3. When a task of the list has the outcome "trap", raise the trap of the first such task in list order.
4. Else return the values in list order. The rule of `cn_await`, step 3 holds, with one copy mark for the call (`language/values-and-ownership.md`, section 9.14); no other code copies the values again.

**`cn_wait_all()`** (async; used by the start function and by the test runner): wait until `live` is 0.

**`cn_trap(text) -> never`**, **`cn_flush()`** and **`cn_exit(code) -> never`** (for `process.exit`) follow sections 5.5, 3.7 and 3.9.

What each target needs to meet the contract (CD-execution-39):

| Target | Form |
| --- | --- |
| TypeScript | A task is a record of the promise and `waiters`. `cn_spawn` makes the promise with `Promise.resolve().then(start)`, so the body starts in a microtask (ASY5), and attaches its rejection handler at once, which runs `finish`, so the platform never reports the rejection as unhandled (ASY5). `cn_await` adds the waiter before it awaits the promise; the handler that `cn_spawn` attached runs before the continuation of any waiter, so step 3 of `finish` sees every waiter. A limit that rejects the promise is never stopped: under the start function on a server platform it ends the process; without the start function, and in a browser, the handler throws it again outside the task with `queueMicrotask` (section 5.6). The timer of section 3.8 keeps the process alive while an `async` `main` runs or a task is live (ASY6). |
| Rust | `cn_spawn` calls `tokio::task::spawn_local` with a future of the runtime that polls the body inside `catch_unwind` and then runs `finish`. A task is an `Rc` of the outcome (a `RefCell`), `waiters` (a `Cell`) and a `tokio::sync::Notify`. A wait holds a value whose `Drop` takes it out of `waiters` (CD-execution-64). Under the start function the tasks run on its `LocalRuntime`. In a library the host must run Canoa async functions that spawn inside a `LocalRuntime` or a `LocalSet` on the thread of the isolate; outside one, `spawn_local` panics, and that panic is a foreign exception. |
| Swift | `cnSpawn` makes `Task { @MainActor in ... }` (ASY5) and keeps it in the set of live tasks of the runtime, which `cnMain` awaits (ASY6). The value of a task is kept in a `@MainActor` field of the runtime task object, so `T` need not be `Sendable`. A trap never reaches `finish`: it stops the process. |
| Kotlin | `cnSpawn` calls `async` with `CoroutineStart.DEFAULT` in the supervisor scope (ASY5). Under the start function the scope is `CoroutineScope(coroutineContext + SupervisorJob(parent))` inside `runBlocking`, whose event loop always queues the body. In a library the scope has a `SupervisorJob` with no parent and the dispatcher of the caller; when that dispatcher is a `MainCoroutineDispatcher`, the runtime uses `Dispatchers.Main`, which queues, and never `Dispatchers.Main.immediate`, which would run the body in place. The body is wrapped in a `try`/`catch` of `Throwable` that passes a `CancellationException` on, handles a `VirtualMachineError` as a limit (section 5.6), and else runs `finish` with the trap. A wait catches its `CancellationException`, leaves `waiters` and throws it again (CD-execution-64). |

A prototype of this contract was built and run on the four targets (TypeScript on Bun 1.x, Rust with tokio 1.54.1 `LocalRuntime`, Swift 6 on Linux, Kotlin on the JVM with kotlinx.coroutines); its results are the results of section 9.

### 7.9 What each target prints

The forms below are the shape of the generated code; the target chapters give the exact text. `a0` stands for a temporary that lowering makes (`toolchain/ir.md`, section 9.5), with a numbered name (TGT7). A literal argument and the name of a declared function stay in the call: `cn_spawn(() => load(7))`.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `const t = spawn load(id)` | `const a0 = id; const t = cn_spawn(() => load(a0));` | `let a0 = id; let t = cn_rt::cn_spawn(async move { load(a0).await });` (the future owns `a0`, because `spawn_local` needs a `'static` future; a view parameter gets `&a0`) | `let a0 = id; let t = cnSpawn { await load(a0) }` | `val a0 = id; val t = cnSpawn { load(a0) }` |
| `spawn tick()` | `cn_spawn(() => tick());` | `cn_rt::cn_spawn(tick());` | `_ = cnSpawn { await tick() }` | `cnSpawn { tick() }` |
| `await t` | `await cn_await(t)` | `cn_rt::cn_await(&t).await` | `await cnAwait(t)` | `cnAwait(t)` |
| `await Task.all(ts)` | `await cn_all(ts)` | `cn_rt::cn_all(&ts).await` | `await cnAll(ts)` | `cnAll(ts)` |
| `await load(id)` | `await load(id)` | `load(id).await` | `await load(id)` | `load(id)` |

`a0` holds the stored argument of section 7.3, step 2: a move, a copy or a share.

### 7.10 The request handler of `http.serve`

`http.serve(options, handler)` exists on Rust only in 0.1 (STD4). `language/prelude-and-std.md`, section 19.5 gives its steps (CD-prelude-41, CD-prelude-42). Its request handler is a boundary (ERR3, point 3):

1. Each request runs the handler in its own task of the isolate, which the runtime starts with `tokio::task::spawn_local` and runs inside the boundary of a request. `cn_spawn` does not make this task: the supervisor does not count it in `live`, and its trap is never unobserved. (CD-execution-40)
2. When the handler returns, the runtime writes its `Response`. When the handler traps, or its `Response` cannot be written (`language/prelude-and-std.md`, section 19.5, step 6), the runtime flushes standard output, writes the trap line to standard error, and answers with status 500, the body `internal error` and the header `content-type: text/plain; charset=utf-8` (CD-prelude-42). (CD-execution-41)
3. The server goes on with the next request (STD4). This trap does not change the exit status. (CD-execution-42)
4. A task that the handler spawns is an ordinary spawned task (section 7.5).
5. The state after the trap follows section 5.7.

On Swift a trap stops the process (section 5.9); `serve` on Swift, Kotlin and TypeScript is [next] (STD4).

## 8. Tests

Stage: in 0.1 Canoa has its own test runner (MOD4, C-7). Canoa tests written into the native test tools (`#[test]`, Swift Testing, `kotlin.test`, `node:test` or Vitest) are [next].

### 8.1 The `test` block

`test "name" { ... }` declares a test in any module (MOD4). It is a top-level declaration.

- The body is a block, as the body of a function with no parameter and no result. `return` with no value ends the test. The body may hold `await` (MOD4, ASY1) and `spawn`; with an `await` the test runs as an `async` function, and the test program awaits it (MOD4). (CD-execution-43)
- `try` cannot stand directly in the body, because the body does not return `Result` (section 6.1).
- The body sees every declaration of its module, also the private ones (MOD2).
- Tests are left out of normal builds (MOD4): `canoa build`, `canoa run` and the Vite plugin emit no code of a `test` block.

The name of a test is a string literal with no hole. It is not empty, it holds no control character (U+0000 to U+001F and U+007F), and no other test of the same package has the same name. Each of these is an error: "A test name is a plain, unique string literal." (CD-execution-44) The name is the key of the protocol of section 8.4.

```canoa
fn add(a: int, b: int): int {
  return a + b
}

test "add counts up" {
  assertEqual(add(1, 2), 3)
  assert(add(-1, 1) == 0)
}
```

### 8.2 `assert` and `assertEqual`

`assert(condition: bool, message?: string)` and `assertEqual<T extends Equatable & Display>(actual: T, expected: T)` are prelude functions (MOD4; `language/prelude-and-std.md`, section 3.2).

A call **stands directly in a `test` block** when its nearest enclosing function, lambda or `test` block is that `test` block: it stands in the body, also inside `if`, `else`, a loop or an arm of `match`, and not inside a lambda. A call in a function that the test calls, or in a lambda, does not stand directly in the block. This is the rule of CD-prelude-8, said by nesting. (CD-execution-45)

- **Directly in a `test` block**, a failed `assert` or `assertEqual` fails the test, and the run goes on (MOD4). It is compiled as the failure of the test, not as a trap, on every target. The rest of the body does not run. (CD-execution-46)
- **Anywhere else**, a failed `assert` or `assertEqual` is the trap `assertion failed` (ERR2). The message of `assert` is not part of the trap line (`language/prelude-and-std.md`, section 3.2).

The message of a failure directly in a `test` block is the one of MOD4:

- `assert(condition, message)`: the text of `message`; with no message, `assertion failed`;
- `assertEqual(actual, expected)`: `expected <E>, got <A>`, where `<E>` is the text of `expected` and `<A>` the text of `actual`, each by STR7 in its form inside another value (a string in double quotes with escapes).

### 8.3 The test program

`canoa test` builds one test program for each configured target in a scratch host under `.canoa/test/<target>/`: a Cargo package, a Swift package, a Gradle project, and a Node entry file (MOD4). The tool writes and owns these folders (MOD3).

1. **Content.** The test program holds every module of the package that does not need the host project on that target (section 8.7), with its `test` blocks, and the modules of the dependency packages that these modules import, directly or through other imports. The tests of dependency packages are not part of it. (CD-execution-48)
2. **Order.** The modules are ordered by their module path: the path relative to the source folder without the extension, with `/` between the parts (`api/user` for `src/api/user.cn`), compared as UTF-8 bytes. The tests of one module are in source order (MOD4). (CD-execution-49)
3. **Start.** The test program has its own start function and its own entry file in the scratch host. The start function is `cn_test_main` on TypeScript and Rust and `cnTestMain` on Swift and Kotlin, with the signature of the table of the test start function in section 3.5, in the project file `cn_test` of the build unit (`toolchain/cli-and-projects.md`, section 8.2). It runs steps 1 to 5 of section 3.6 with the flag `testing` set, then the steps of section 8.4. It never calls `main`. (CD-execution-50)
4. **Arguments.** The test program takes no argument or one: the name of the test to start at. A name that is not a test of the program makes it write `canoa: unknown test <name>` to standard error and end with status 2. Inside a test program `process.args()` returns `[]`. (CD-execution-51)
5. **Build mode.** The test program is built with the build mode of `canoa test`, `--debug` by default (TOOL5).

### 8.4 The protocol of the test program

The test program runs these steps:

1. It starts at the test that its argument names, or at the first test.
2. For each test from there, in order:
   1. It runs the body as the main task, inside the boundary of a test; with `await`, it awaits the body.
   2. When the body ends, normally or by a failure directly in the block (section 8.2), it waits until every spawned task has ended (`cn_wait_all`). (CD-execution-52)
   3. It writes one **protocol line** to standard output, through the same buffer as `print`: `ok <name>` when the test did not fail, or the `FAILED` line of its first failure.
3. After the last test it flushes standard output and ends with status 0.

On TypeScript the test program keeps the timer of section 3.8 from its start (section 3.6, step 5) until the wait of the last test (`cn_wait_all`) has returned (ASY6).

The protocol lines are (MOD4):

```text
ok <name>
FAILED <name>: <message> at <file>:<line>
```

- `<message>` is the message of section 8.2 for a failure directly in the block. For a trap it is the trap line without the prefix `canoa: `, for example `trap: index out of range`. A line feed inside the message is written as the two characters `\n`, so the protocol line stays one line. (CD-execution-53)
- `<file>` is the path of the module file relative to the source folder of the package, with `/`. `<line>` counts from 1. For a failure directly in the block it is the line where the call of `assert` or `assertEqual` starts; for a trap it is the line of the keyword `test` of the test. (CD-execution-54)

The bytes that a test prints with `print` stand before its protocol line, in the order of the calls.

### 8.5 A trap in a test

A trap in a test fails the test (ERR3, point 3; MOD4). A trap in a test is a trap in the body of the test, or an unobserved trap of a task that runs while the test runs (section 7.5). (CD-execution-55) Then:

1. The runtime writes the `FAILED` line of the test to standard output, flushes standard output, writes the trap line to standard error, and ends the test program with status 70, on every target (MOD4). On Swift the trap function does this (section 5.9); on Rust with `panic = "abort"` the panic hook does it (section 5.5).
2. When the test is not the last one, the tool starts the test program again with the name of the next test as its first argument (MOD4). That test starts with fresh module state on every target (VAL8, MOD4).
3. Module state is kept between the tests of one run of the test program otherwise, and the documentation says so (MOD4).

`process.exit` in a test ends the test program with its code (section 3.9); the tool then handles the test as in section 8.6, step 4.

Sample, the module `counter.cn` at the top of the source folder:

```canoa
let count = 0

fn next(): int {
  count += 1
  return count
}

test "first" {
  assertEqual(next(), 1)
}

test "second" {
  assertEqual(next(), 3)
}

test "traps" {
  const xs: int[] = []
  print(xs[0])
}

test "fresh" {
  assertEqual(next(), 1)
}
```

First run, with no argument, on every target:

```text
ok first
FAILED second: expected 3, got 2 at counter.cn:13
FAILED traps: trap: index out of range at counter.cn:16
```

The first line of standard error is `canoa: trap: index out of range`, and the status is 70. The test "second" fails directly in its block, so the run goes on. "traps" traps, so the program ends. The tool starts it again with the argument `fresh`. Second run:

```text
ok fresh
```

Status 0. `count` is 0 again at the start of "fresh", so `next()` gives 1 on every target.

### 8.6 `canoa test`: the runs and the comparison

For each configured target the tool runs these steps (CD-execution-56):

1. Build the test program and take its list of tests `T1` to `Tn` in the order of section 8.3.
2. Run the test program: the first time with no argument, later with the argument that step 4 names.
3. Read its standard output. The protocol line of each test is the next line, in the order of the list, that is `ok <name>` or starts with `FAILED <name>: ` for the next test of the list. The bytes after the protocol line of the test before (or from the start of the run) up to this line are the output of the test.
4. When the program ends:
   - with status 0 and a protocol line for every test from the test where it started to `Tn`: the target is done;
   - with status 70, when the last protocol line of the run is the `FAILED` line of a test `Tj`: when `j < n`, go to step 2 with the argument `Tj+1`; else the target is done;
   - in every other way (another status, an end by a signal, status 70 without such a line, status 0 with tests missing): the first test of the run without a protocol line, `Tj`, gets the result `FAILED <name>: the test program stopped with status <status>`, where `<status>` is the exit status in decimal, or `signal <n>` when the signal `n` ended the program; when `j < n`, go to step 2 with the argument `Tj+1`; else the target is done.
5. The **result** of a test on a target is its protocol line and its output.

Then it compares across the targets (MOD4):

6. A test **passes** when its protocol line is `ok` on every target that ran it and its output is the same bytes on every such target.
7. Every other test **fails**: also a test with the same `FAILED` line on every target. When the protocol line or the output of a test differs between two targets, the tool prints the result of each target. When at least one test of the run differs in this way, the tool prints the points of G10 one time, after the last test, with the sentence on a bug of section 2.2 (G10).
8. `canoa test --target <name>` runs one target; a test then passes when its protocol line is `ok` (MOD4).

A test that prints a line equal to its own protocol line confuses step 3; the documentation says so. A test that never ends makes the run never end; there is no timeout in 0.1.

`canoa test` writes one line or block for each test, in the order of section 8.3, point 2, over every module of the root package, also a module that needs the host project on some targets: `ok <name>` when the test passes (step 6); its `FAILED` line `FAILED <name>: <rest>`, which is the protocol line of section 8.4 or `FAILED <name>: the test program stopped with status <status>` of step 4, when it fails with the same protocol line and the same output on every target that ran it; `FAILED <name>` followed by one line for each target that ran it, with the result of that target, when the protocol lines or the outputs differ; and `needs the host project: <name> (<targets>)` when it needs the host project on some targets. When results differ between targets, the points of G10 follow the last test (step 7). It ends with the first code that applies in the order of TOOL5: 3 for a bug of the compiler (CN0001, CN0003 or the failure `internal`), 2 for a configuration error such as a missing toolchain, 1 when a test fails or the program has an error, 3 when the only errors are CN0002 (a target compiler rejected code that the compiler made, TOOL11), else 0 (`toolchain/cli-and-projects.md`, section 4.8). The exact layout, with the outputs of a difference and a sample, is in `toolchain/testing.md`, section 9. The summary on standard error is in `toolchain/cli-and-projects.md`, section 4.8, step 11, and the JSON form in its section 3.8 (R5-029).

### 8.7 Tests that need the host project, and `canoa run`

A test cannot run in the scratch host when its module needs hand-written host files (MOD4). A module **needs the host project** on a target when the module, or a module that it imports directly or through other imports, holds one of these for that target (MOD4):

1. an `extern fn` that exists on the target (FFI2, `#if`) and has no inline text for it, so that the target uses the host form;
2. any `ts:` import, when the `ts` platform of the package is not `node` (PRJ1), because the TypeScript scratch host runs on Node. The DOM case, a `ts:global` import in a package whose `ts` platform is `browser`, is one case of it;
3. a foreign import of a native package that the scratch host does not hold: on Rust a crate other than `std`, `core` and `alloc`; on Swift a module other than `Swift`, `Foundation` and `Dispatch`; on Kotlin a package outside `kotlin.*` and `java.*`.

A foreign import with a relative specifier names a file of the package (`interop.md`, section 5.1, rules 4 and 7), so point 3 does not hold for it. An `extern fn` with a file (`interop.md`, section 3.11) counts as such an import on each target that uses the file: point 1 does not hold for it, and on TypeScript point 2 does.

When the `ts` platform is `node`, an npm package, a `node:` module and `ts:global` need nothing: the scratch host stands inside the folder of the package, so Node finds the `node_modules` of the package.

The rule reads declarations and foreign imports. It never reads native text: raw text and the entries of an `extern type` (FFI2, FFI3). Such text can name a package by its path with no foreign import (`uuid::Uuid` in Rust, `android.view.View` in Kotlin). The rule does not see that package. Then the build of the test program of that target fails at the text, with an error of the target compiler (FFI11). The fix is a foreign import of the package, which the rule sees (MOD4, FFI4).

- A test whose module needs the host project on a target is not in the test program of that target. `canoa test` lists it as "needs the host project". When it can run on other targets, it runs there, and section 8.6 compares the targets that ran it.
- Such code is tested from the native test tool of the host project through `public` declarations (MOD4).

`canoa run [--target t]` builds the scratch host of the target in `.canoa/test/<target>/` and runs the start function there (MOD4, TOOL5). The scratch host holds the entry module and the modules that it imports, directly or through other imports (MOD4). Its exit code is the exit status of the program. A program whose entry module needs the host project cannot run there: `canoa run` says so, names the host project, and ends with exit code 2 (MOD4).

## 9. Event by event: three programs

Each table gives the events of one run in order, with what each target does. "Flush" is a flush of standard output (section 3.7). In these runs standard output is not a terminal, so flush point 5 of section 3.7 does not apply. The flushes before a wait of section 3.7 are left out: they write bytes earlier and change no result. The last row gives the observable result (G9). Programs A and B were also run as hand-written prototypes of the generated code and the runtime on the four targets (TypeScript on Bun), and gave these results.

### 9.1 Program A: a trap in `main`

```canoa
export fn main() {
  const xs = [1, 2, 3]
  print("start")
  print(xs[5])
  print("never")
}
```

| Step | Event | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| 1 | The entry file calls the start function. | `cn_main()` sets the flag and installs the `exit`, `uncaughtException` and `unhandledRejection` handlers. | `cn_main(std::env::args_os())` sets the flag, installs the panic hook and calls `cn_isolate()`. The program has no async, so no tokio runtime. | `exit(await cnMain(CommandLine.arguments))`; `cnMain` sets the flag and installs the signal handlers. | `exitProcess(cnMain(args))`; no `runBlocking`, because the program has no async. |
| 2 | `print("start")` | `start\n` goes into the buffer of the runtime. | Same. | Same. | Same. |
| 3 | `xs[5]`: the bounds check fails (ERR4). | `xs[5] ?? cn_indexTrap()` throws the marked `Error`. | The generated test calls `cn_trap`, which panics with `CnTrap`; the hook writes nothing; the panic unwinds to `catch_unwind` in `cn_main`. | The generated test calls `cnTrap("index out of range")`. | The test on the `Long` index throws `CnTrap`; the `catch` in `cnMain` takes it. |
| 4 | Boundary of the main task. | Flush; the line to file descriptor 2; `process.exit(70)`. | Flush; the line to standard error; `std::process::exit(70)`. | Flush; the line to file descriptor 2; `exit(70)`. | Flush; the line to `System.err`; `exitProcess(70)`. |
| Result | | stdout `start\n`; first line of stderr `canoa: trap: index out of range`; status 70 | the same | the same | the same |

### 9.2 Program B: two tasks and an unobserved trap

```canoa
import * as time from "std:time"

async fn work(name: string, ms: int): string {
  await time.sleep(ms)
  return `${name} done`
}

async fn fail(): int {
  await time.sleep(5)
  trap("lost task")
}

export async fn main(): int {
  const a = spawn work("a", 20)
  const b = spawn work("b", 10)
  spawn fail()
  const results = await Task.all([a, b])
  print(results.join(", "))
  return 3
}
```

| Step | Event | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| 1 | Start. | `cn_main()` arms the timer of section 3.8; `main` runs in a promise chain. | `cn_main` makes a `LocalRuntime` and runs `main` in `block_on`. | `cnMain` runs `main` on the main actor. | `cnMain` enters `runBlocking` and makes the supervisor scope. |
| 2 | Three `spawn`s; `live` is 3. No body starts yet (ASY5). | Three `cn_spawn`; each body waits in a microtask. | Three `spawn_local`; the bodies wait for the current task to yield. | Three `Task { @MainActor in ... }`, kept as live. | Three `async` in the supervisor scope, queued on the event loop. |
| 3 | `Task.all([a, b])`: `a` and `b` get one waiter each; `main` waits, so the bodies start. | `cn_all` | `cn_all` | `cnAll` | `cnAll` |
| 4 | After 5 ms `fail` traps. It has no waiter: an unobserved trap (section 7.5). | Flush (empty); the line `canoa: trap: lost task`; `unobserved` is set; `process.exitCode = 70`. | Flush (empty); the line; `unobserved` is set. | `cnTrap` stops the process: flush (empty), the line, `exit(70)`. The run ends here. | Flush (empty); the line; `unobserved` is set. |
| 5 | After 10 ms `b` ends with `"b done"`; after 20 ms `a` ends with `"a done"`. | Both promises resolve. | Both outcomes are stored; the waiters wake. | (stopped) | Both `Deferred` complete. |
| 6 | `Task.all` returns `["a done", "b done"]`; `print` writes `a done, b done\n` into the buffer. | Same. | Same. | (stopped) | Same. |
| 7 | `main` returns 3, which is in 0 to 255. | `process.exitCode` stays 70. No task is live, so the runtime clears the timer. | | (stopped) | |
| 8 | Wait until `live` is 0 (it is 0 already); status 70 because of step 4; flush. | Native end of the event loop; the `exit` handler flushes. | `cn_main` returns 70; the entry file calls `std::process::exit(70)`. | (stopped) | `cnMain` returns 70; the entry file calls `exitProcess(70)`. |
| Result | | stdout `a done, b done\n`; first line of stderr `canoa: trap: lost task`; status 70 | the same | stdout empty; first line of stderr `canoa: trap: lost task`; status 70 | the same as TypeScript |

The standard output differs on Swift: this is point 6 of G10. The conformance suite holds no such program (TEST1).

### 9.3 Program C: module state

```canoa
let hits = 0
const limit = 10
const table = buildTable()   // warning: this runs at the first use of `table`, not at import; do it in `main`

fn buildTable(): int[] {
  hits += 1
  return [limit, limit * 2]
}

export fn main() {
  print(hits)
  print(table[1])
  print(hits)
  print(table[0])
  print(hits)
}
```

`hits` and `limit` have constant initializers, so they are plain bindings. `table` is a lazy cell. The warning comes from rule 3 of section 4.5: the facts of `buildTable` say that it writes the top-level `let` `hits`.

| Step | Event | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| 1 | Start; no code of the module has run. | `hits` is a module-level `let` with 0; `limit` a module-level `const`. | `hits` is a `thread_local!` cell with 0; `limit` a `const` item. | `hits` is a `@MainActor var` with 0; `limit` a `nonisolated let`. | `hits` a top-level `var`; `limit` a `const val`. |
| 2 | `print(hits)` reads the plain binding: `0\n`. | Same. | Same. | Same. | Same. |
| 3 | `table[1]` is the first use of `table`: "not initialized" becomes "running". | The function of the cell sets its state field. | The cell of the runtime sets its `Cell<u8>` state. | The `@MainActor` function of the cell sets the state in its `CnCell`. | The cell object sets its state field. |
| 4 | The initializer runs `buildTable()`: `hits` becomes 1; it reads `limit`; it returns `[10, 20]`. The cell is "done". | Same. | Same. | Same. | Same. |
| 5 | `table[1]` is 20: `20\n`. | Same. | Same. | Same. | Same. |
| 6 | `print(hits)`: `1\n`. `table[0]` finds "done" and runs nothing: `10\n`. `print(hits)`: `1\n`. | Same. | Same. | Same. | Same. |
| 7 | `main` returns; no task is live; status 0; flush. | Same. | Same. | Same. | Same. |
| Result | | stdout `0\n20\n1\n10\n1\n`; status 0 | the same | the same | the same |

## 10. Diagnostics of this chapter

The codes of these diagnostics are in `language/diagnostics.md`. The messages are the ones of the sections named.

| Diagnostic | Severity | Section | Source |
| --- | --- | --- | --- |
| A statement at the top level of a module: "A module holds declarations. Put this code in `export fn main()`." | error | 3.1 | MOD3 |
| The module that `"main"` of `canoa.json` names declares no function `main`. | error | 3.1 | PRJ1, MOD3 |
| `main` in the entry module has a form outside the eight of section 3.2. | error | 3.2 | CD-execution-5 |
| `spawn` in the text of a top-level initializer. | error | 4.5 | VAL8 |
| A top-level initializer with an effect or a read of a top-level `let`: "this runs at the first use of `<name>`, not at import; do it in `main`". | warning | 4.5 | VAL8 |
| `try` in a function or lambda that does not return `Result` (`try-outside-result`). | error | 6.1 | ERR1, CD-execution-30 |
| `try` on an optional (`try-on-optional`); the message names `?? return`. | error | 6.1, 6.3 | ERR1 |
| `try` with two error types and no conversion (`try-error-type`); the fix inserts `.mapErr((e) => e)`. | error | 6.1 | ERR1 |
| A converting `try` whose error type is a type parameter or a type with no declared name that holds one (`try-generic-error`); the fix inserts ``.mapErr((e) => Error(`${e}`))``. | error | 6.1 | ERR1 |
| A call, `await` or `try` statement whose value is a `Result`, and a `spawn` statement whose task gives a `Result` (`dropped-result`). | error | 6.4, 7.3 | ERR1, SYN16 |
| A call of an `async` function with neither `await` nor `spawn` (`ts-floating-call`); `.then`, `.catch` or `.finally` on such a call (`ts-then`); `await` outside an `async fn`, an `async` lambda and a `test` block (`ts-await-sync`). | error (own rows of SYN14, `language/typescript-forms.md`, section 10) | 7.1 | ASY1 |
| An `await` whose operand is not an async call, a `Task` or a foreign value. | error | 7.1 | CD-execution-34 |
| A `spawn` whose operand is not a call of an async function. | error | 7.3 | CD-execution-35 |
| An `&` argument in a `spawn`, and `spawn x.m()` where `m` takes `&self` (X4). | error | 7.3 | VAL13 |
| A test name that is not a plain, unique string literal. | error | 8.1 | CD-execution-44 |
| A Cargo profile with `panic = "abort"` in the manifest that Cargo reads for profiles. | warning of `canoa check` | 5.10 | ERR3, CD-execution-29 |

## 11. Chapter decisions

These rules are chapter decisions: the decisions do not fix them, and this chapter fixes them with the simplest rule that fits the goals and the decisions around them. The design lead ratifies or changes each one. A row marked "Ratified" names the decision that now holds its rule, and the sections cite that decision in place of the mark. A row marked "Removed" is no longer a rule of this chapter; it keeps its ID for the reports that cite it.

| ID | Rule | Section |
| --- | --- | --- |
| CD-execution-1 | Ratified (G9; ERR3, point 1): in a browser, `print` uses `console.log` and a trap line `console.error`; there is no exit status; the observable result is defined by a run on a server platform. | 2.1 |
| CD-execution-2 | Removed: G10 now holds the rule (the result of each target, and the points of G10). | 2.2, 8.6 |
| CD-execution-3 | Ratified (MOD3, PRJ1): without the key `"main"`, `main.cn` or `main.canoa` is the entry module only when it declares a function `main`; a module that the key names and that has no function `main` is an error. | 3.1 |
| CD-execution-4 | A dependency package is always compiled as a library; its `main` is an ordinary function. | 3.1 |
| CD-execution-5 | `main` has exactly eight forms; every other form is an error. | 3.2 |
| CD-execution-6 | The arguments are the native list without the program path; each invalid sequence becomes U+FFFD (Rust `to_string_lossy`, TypeScript `toWellFormed()`, Kotlin `cnWellFormed`). | 3.3 |
| CD-execution-7 | `process.args()` returns the same list as the parameter of `main`. | 3.3 |
| CD-execution-8 | The Rust signature of the start function, in the generated module of the entry module: `pub fn cn_main(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32`. The Swift and Kotlin parts are now in MOD3. | 3.5 |
| CD-execution-9 | Ratified (ERR3, point 5): the Swift signal handlers flush and end with 70; they write no trap line. The Swift start function ignores `SIGPIPE`. | 3.6 |
| CD-execution-10 | Ratified (G9; ERR3, point 1): after a trap in the main task the start function calls the native exit with 70 itself and never returns; in a browser it only writes the line. | 3.6 |
| CD-execution-11 | Without the start function, in a browser, and on a thread that is not the thread of the isolate, `print` keeps no buffer and writes through to the native standard output; the trap function flushes only on the thread of the isolate. | 3.7 |
| CD-execution-12 | A program whose tasks wait forever never ends, on every target (ASY6). On a TypeScript server platform, under the start function the runtime keeps one timer (`setInterval` with an empty callback and the delay 2147483647 ms) while an `async` `main` runs or a task is live; the start function arms it before an `async` `main` (CD-ts-31); `cn_spawn` arms it when a task starts while it is not armed; the test program keeps it until the wait of the last test; a library keeps no timer. | 3.8, 8.4 |
| CD-execution-13 | `process.exit` in a spawned task ends the program, in a test ends the test program, in a library ends the host process. | 3.9 |
| CD-execution-14 | A template with no hole counts as a string literal in a constant initializer. | 4.1 |
| CD-execution-15 | A constant initializer whose compile-time evaluation traps is not constant; the binding is a lazy cell. | 4.1 |
| CD-execution-16 | Ratified (VAL8): in 0.1 no emitter builds a binding before `main`; every binding that is not plain is a lazy cell. | 4.1 |
| CD-execution-17 | `<name>` in the two lines of VAL8 is the declared name, with no module path; for a binding with a pattern, the name whose use found the state. | 4.2 |
| CD-execution-18 | An assignment uses the binding first, before the index expressions of the place and the value. | 4.3 |
| CD-execution-19 | Ratified (VAL8): the error for `spawn` in an initializer covers the text of the initializer only, with the bodies of the direct lambdas outside the bodies of lambda values; a `spawn` reached through a call starts a task at run time. | 4.5 |
| CD-execution-20 | Ratified (VAL8): the three conditions of the warning for an initializer with an effect or a read of a top-level `let`; reported after step 4, never as an error. | 4.5 |
| CD-execution-21 | What each target uses to store a plain binding and a lazy cell; on Swift a plain `const` whose type is not `Sendable` is `nonisolated(unsafe) let`, and a lazy cell is one `@MainActor var` that holds a `CnCell<T>` (CD-swift-23); on Kotlin a plain `const` is a `const val` only when its initializer is one literal (CD-kotlin-34). Another module uses a binding in the form of its declaring module and takes that form from the facts, not from the summary; on TypeScript a write to a `let` of another module goes through the declaring module. | 4.7 |
| CD-execution-22 | The thread check covers top-level `let`s and lazy cells, not plain `const`s. | 4.8 |
| CD-execution-23 | Ratified (FFI10): Kotlin: the start function sets the thread of the isolate to its own thread; when no start function runs, the first use of module state sets it (with CD-interop-39). | 4.8 |
| CD-execution-24 | Ratified (ERR2): the rounding functions trap with `conversion out of range` (the same rule as CD-numtext-16). | 5.2 |
| CD-execution-25 | Ratified (ERR2): a comparator that the target finds inconsistent traps with `invalid argument` (the same rule as CD-prelude-16). | 5.2 |
| CD-execution-26 | The message of `trap(message)` is written as it is; the first line ends at its first line feed (the same rule as CD-prelude-10). | 5.3 |
| CD-execution-27 | The three steps of the Rust panic hook. | 5.5 |
| CD-execution-28 | Ratified (ERR3, point 7; ERR5): the native entry of a `public` function turns a foreign exception into the trap `foreign exception`; a function value that foreign code calls and an `export` function have no catch. | 5.6 |
| CD-execution-29 | `canoa check` scans the lines of the manifest from which Cargo takes profiles (the root manifest of the workspace, else the crate's `Cargo.toml`) and warns on `panic = "abort"`, except in the profiles `test` and `bench`. | 5.10 |
| CD-execution-30 | `try` cannot stand in a `test` block or a top-level initializer. | 6.1 |
| CD-execution-31 | The `name` of a converted `Error` is the declared type name, with no module path and no type arguments; an alias gives the name of its target, a primitive its keyword, a type with no declared name its written form. | 6.1 |
| CD-execution-32 | Removed: the rule for the `name` and the `message` of a foreign failure is CD-interop-7 of `language/interop.md`, section 3.7, rule 5; the exact rule of each target belongs to its target chapter. | 6.5 |
| CD-execution-33 | Ratified (ASY1, MOD4): `await` may stand in an `async fn`, an `async` lambda and a `test` block. | 7.1 |
| CD-execution-34 | The operand of `await` is an async call, a `Task` or a foreign value. | 7.1 |
| CD-execution-35 | The operand of `spawn` is a call of an async function; else an error (also for a call on a foreign value). | 7.3 |
| CD-execution-36 | `Task.all([])` is `[]`; a task twice gives its value twice. | 7.4 |
| CD-execution-37 | Ratified (ERR3, point 2): a trap is unobserved when no wait of the task has started at the moment it ends; a later `await` raises it again. | 7.5 |
| CD-execution-38 | The names of the functions of the supervisor. | 7.8 |
| CD-execution-39 | The form of the supervisor on each target, with the rules for libraries; on Kotlin the wrapper of a task catches `Throwable` and handles a `VirtualMachineError` as a limit. | 7.8 |
| CD-execution-40 | Each request of `http.serve` runs in its own task of the isolate (`spawn_local`), which the supervisor does not count and whose trap is never unobserved. | 7.10 |
| CD-execution-41 | A trap in a request handler flushes, writes the trap line and answers with the 500 of CD-prelude-42 (body `internal error`, header `content-type: text/plain; charset=utf-8`). | 7.10 |
| CD-execution-42 | A trap in a request handler does not change the exit status. | 7.10 |
| CD-execution-43 | A `test` body may hold `return`, `await` and `spawn`. The `await` part is ratified (MOD4, ASY1). | 8.1 |
| CD-execution-44 | A test name is a plain, non-empty, unique string literal with no control character. | 8.1 |
| CD-execution-45 | A call stands directly in a `test` block when its nearest enclosing function, lambda or `test` block is that block (the rule of CD-prelude-8). | 8.2 |
| CD-execution-46 | A failure directly in a `test` block ends the body of that test. | 8.2 |
| CD-execution-47 | Removed: the messages of a failed `assert` and `assertEqual` are in MOD4 and in CD-prelude-9 of `language/prelude-and-std.md`. | 8.2 |
| CD-execution-48 | The tests of dependency packages are not part of the test program. | 8.3 |
| CD-execution-49 | Modules are ordered by the UTF-8 bytes of their module path, without the extension. | 8.3 |
| CD-execution-50 | The test program has its own start function, `cn_test_main` (`cnTestMain` on Swift and Kotlin) in the project file `cn_test`, and never calls `main`. Now in PRJ7 and MOD4 (R5-103). | 8.3 |
| CD-execution-51 | The argument of the test program; an unknown name ends with 2; `process.args()` is `[]`. | 8.3 |
| CD-execution-52 | After the body of a test the runner waits for every spawned task before the protocol line. | 8.4 |
| CD-execution-53 | The message of a trap in a protocol line, and the escape of a line feed. | 8.4 |
| CD-execution-54 | `<file>` and `<line>` of a protocol line. | 8.4 |
| CD-execution-55 | An unobserved trap of a task while a test runs is a trap in the test. | 8.5 |
| CD-execution-56 | The steps of `canoa test`, its output and its exit codes; a test that fails the same way on every target fails; no timeout in 0.1. | 8.6 |
| CD-execution-57 | Ratified (MOD4) with one change: cause 3 is any `ts:` import when the `ts` platform is not `node`. The four causes that make a module need the host project on a target; the scratch host of `canoa run` holds the entry module and its imports. | 8.7 |
| CD-execution-58 | Ratified (PRJ1, MOD3): the path of `"main"` is relative to the source folder. | 3.1 |
| CD-execution-59 | Ratified (ASY6; R5-028): when a program and a test program use async. | 3.6 |
| CD-execution-60 | The hook of each target that empties the buffer of `print` before the isolate waits. The two bounds of the buffer are now STR7. | 3.7 |
| CD-execution-61 | The native writes of standard output and of a trap line on each target; `EAGAIN` on TypeScript. | 3.7 |
| CD-execution-62 | A top-level binding with a pattern is one cell, `cn_state_<first>`. Over a plain cell each name is a plain binding with its part; over a lazy cell a name holds no value of its own, and each use runs the table of the cell. | 4.1, 4.7 |
| CD-execution-63 | Ratified (ERR3, point 3): a limit is never stopped: the limits of TypeScript (`cn_isLimit`) and Kotlin, and what a boundary does with them. | 5.6 |
| CD-execution-64 | A wait that native code drops (a future of Rust, a cancelled coroutine of Kotlin) leaves `waiters`; when no wait is left, a trap of the task is unobserved, also one from before the drop. | 7.8 |

**Points for the design lead.** None is open. The design lead has ruled on every point that this list held, and the sections above follow the rulings.
