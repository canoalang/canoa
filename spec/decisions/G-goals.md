# G. Goals, in priority order

C-n, A1 to A6, "issue n" and R1-n to R4-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`; the R keys are in Part 6).

## G1 — Same program, same result

A Canoa program has one meaning. The four targets give the same observable result (G9), except for the closed list of G10, and a conformance suite proves it.

## G2 — Native output

Generated code is ordinary source of the target: native types, native control flow, native async, direct calls. No run-time marks, no wrapper value types, no container.

The budget is "close to hand-written code", measured by benchmarks with numbers (TEST4).

## G3 — TypeScript spelling where the meaning is the same

Where the meaning is the meaning of TypeScript, the spelling is TypeScript's.

Where the meaning differs, one of three things holds:

- the spelling differs;
- the TypeScript form is a compile error that names the Canoa form;
- the name stays, and the table of STD1 lists the difference (the state "same name, listed difference"): the result differs from TypeScript only on the inputs that the table prints.

No silent false friend where one can be avoided.

Where Canoa traps on an input and TypeScript gives a result, the program stops with the message of the trap (ERR2), so the difference is not silent and needs none of the three cases. The name keeps its TypeScript spelling. The table of STD1 gives it the state "same" and prints that input.

Canoa is not TypeScript and does not accept TypeScript files.

**Why.** Some names keep the TypeScript name and give another result on some inputs, with no error, for example `sort()` on numbers (`[10, 9, 1].sort()`), `includes(NaN)` (`true` in TypeScript) and `slice` on text with a scalar above U+FFFF. STD1 lists them in four groups. The first two cases of the list above did not allow them. The third case makes each difference a printed row of STD1, so it is not silent (issue 17). A trap stops the program with its message, so it needs none of the three cases (R1-045).

## G4 — One way

One spelling for each concept. Sugar is admitted only when a TypeScript developer looks for it.

## G5 — Everything is reachable

Three levels:

- portable code;
- typed target code (`extern`, foreign imports, `#if`);
- raw target code.

What a target can do, a Canoa project can do at one of the three levels.

## G6 — A small, pure compiler

Each step is a pure function with one output type.

Every error of a program comes from steps 1 to 3 of the pipeline (TOOL2). The one exception is an error of target text: only the compiler of the target can find it (FFI11). An error of `tsc` on a foreign value (FFI5a) is an error of target text: only `tsc` knows the types of foreign values.

Plain `canoa check` runs steps 1 to 3. After them it runs two named stages that give warnings and errors of target text only (TOOL2):

- step 4, with the comparison of the recorded API (MOD2);
- for a TypeScript target, steps 5 to 7 into `.canoa/check/ts/` (ID3), and then the project's `tsc`; of step 7 only the runtime file is written. When that `tsc` cannot run, this stage gives one warning and nothing else.

No step that only a build runs can report an error of the program.

The editor, the CLI, the Vite service and the test runner reach the steps through one function.

**Why.** `canoa check` was "steps 1 to 3", and two other rules made it run later steps: the comparison of the recorded API needs the facts (step 4), and the `tsc` check needs generated TypeScript and the runtime file that it imports (steps 5 to 7). The two stages have names now, and they give no other error. The errors of ownership (VAL13, X1 to X6), the no-cycle rule (VAL7) and the dead-change error (VAL9) are decided in step 3, so they stay errors of steps 1 to 3 (issue 7).

## G7 — Inside the ecosystem's project

A Vite, Cargo, SwiftPM or Gradle project keeps its standard structure. Canoa writes source files into it and never owns or edits its manifest. One command is the exception, because its job is this edit: `canoa install <package>` writes the line of the package into `package.json`, as npm does (TOOL14).

## G8 — Tests define done

A feature lands on the four targets with its conformance cases in the same change, or it does not land (ROAD).

Speed has a budget with a number, and a miss fails CI.

## G9 — Observable result

The observable result of a program is:

- the bytes it writes to standard output and to files;
- the bytes it sends;
- its exit status;
- when a trap stops the process, the first line on standard error (ERR2).

The tests compare these and nothing else:

- the conformance suite compares the standard output, the exit status and the first line of a trap (TEST1);
- in 0.1 no portable code writes a file: `std:fs` is [next] (STD4);
- the bytes that a program sends are compared by the contract test of TEST5: `api/` answers each client target, and the outputs are equal byte for byte.

A browser has no standard output, no standard error and no exit status. There `print` writes with `console.log`, the line of a trap goes to `console.error`, and a trap does not end the page (ERR3, point 1). So a run in a browser has no observable result of its own: the observable result of a TypeScript program is the one of its run on a server platform, where the conformance suite runs it (TEST1).

**Why.** `std:fs` was [0.1] in draft 1 and is [next] now. This goal named files and did not say so (issue 40). The cases of TEST1 have no form that captures sent bytes, so the contract test of TEST5 compares them. A browser has no standard output and no exit, and G9 did not say what a run there gives (R1-007).

## G10 — What may differ

This list is closed. A program whose output depends on one of its points has more than one correct result. The conformance suite has no such program. When a test gives different results on two targets, `canoa test` prints the result of each target and the points of this list (MOD4).

1. Time and memory use.
2. Which ready task runs next (ASY2).
3. The last bit of the `Math` functions that are not exact: `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `exp`, `log`, `log2`, `log10`, `cbrt`, `hypot`, and `**` with a `float` operand and a result that is not exact; this holds also between two JavaScript engines.
4. `toUpperCase` and `toLowerCase` of a character that is newer than the oldest Unicode version of the supported runtimes (the floors of TGT2 to TGT5); the specification names that version.
5. The content of a place whose change was in progress when a trap unwound (ERR3).
6. On Swift, and on Rust with `panic = "abort"`, a trap always stops the process (ERR3).
7. The calls of the comparator of `sort(cmp)` and `toSorted(cmp)`: which pairs it gets, how many calls happen, and in which order. The sort that a target uses chooses them; this holds also between two JavaScript engines. So the effects of the comparator (a `print`, a change of a variable) can differ, and so can a trap inside it. When `cmp` is not a consistent order, the order of the result can differ too, and the sort may trap.
8. Limits: the depth of recursion, memory, the size of a collection above 2^31 - 1 elements, and a size of a string, an array, a `Map` or a `Set` that a runtime cannot hold, also below 2^31 - 1 (the specification lists the sizes measured on V8, JavaScriptCore and the JVM). Reaching a limit is not a trap. When a limit is reached the process stops; it never goes on, because no boundary stops a limit (ERR3, point 3). In a library and in a browser, a limit that TypeScript or Kotlin raises as an exception goes to the host instead (ERR3, point 3). Only the status and the text are not fixed. The derived functions of a recursive type recurse and have the same limit. TYP5 says where the runtimes test the size of a collection.
9. The text of a trap after the first line.
10. A string that comes from foreign TypeScript or Kotlin code and holds half of a surrogate pair. Such a string is not checked in 0.1 (decided, C-16). Lab L7 measures the check (ROAD).
11. Values that enter from outside: clocks, the environment, arguments, the network, what an `extern fn` returns and how it fails, and what foreign code does after it stops a trap (also `Error.name`, ERR5). A signal that ends the process from outside, such as SIGINT or SIGTERM, also comes from outside: the native default action applies, and the exit status and the bytes that `print` still holds are not fixed. In 0.1 `cn_main` installs no handler for these signals. When standard output is not a terminal, the order between the bytes of `print` and the bytes that foreign code writes to the same stream is not fixed, except across a call of an `extern fn` (STR7).

**Why.**

- Point 7: the native sorts call a comparator in different ways, and ECMAScript leaves the sequence of calls to the engine. For one array of 40 numbers and `(a, b) => a - b`, Node 26 and Bun 1.4 made 162 calls, Rust 1.100 made 237, Swift 6.4 made 450, and Kotlin on JDK 25 made 160. For 100 numbers, Node made 528 calls and Bun 537. A sort with fixed calls would replace the native sort with a comparator on every target (G2, STD2), for a result that TypeScript itself leaves open. An effect in a comparator cannot be an error: an error rule cannot read the effects of a called function (G11), and any call can trap (R1-064).
- Point 8: NUM1 omits an overflow check when the interval of an array length (0 to 2^31 - 1) or of an index (0 to 2^31 - 2) proves the result. Rust, Swift and JavaScript arrays can pass 2^31 - 1 elements. If the process went on after that, the proof would be false, and arithmetic with no check would give a wrong value in silence (issue 9).
- Point 8, the runtime limits: TypeScript and Kotlin raise a stack overflow as an exception, which a boundary would stop; a Kotlin task that kept a `StackOverflowError` let the program end with status 0. Node 26.14 and Deno 2.9.8 stopped an array at 2^27 elements and a `Map` and a `Set` at 2^24 entries, and Node stopped a string at 2^29 - 24 code units, each with a `RangeError`; Bun 1.4.5 went past all three. A memory failure can be an exception too: Node raised `RangeError: Array buffer allocation failed` for a buffer that memory could not hold, and Bun raised `RangeError: Out of memory` for it and for a string above 2^31 - 1 code units. Java 25 stopped a string of text that is not Latin-1 near 2^30 code units with an `OutOfMemoryError`. Without these words such runs were a difference that G10 did not list (R1-012).
- Point 10: Rust and Swift cannot hold such a string. The cost of a check on every string that enters from TypeScript or Kotlin is not measured yet; lab L7 measures it (C-16; evidence: `canoa-specs/survey/critique-synthesis.md`, C-16).
- Point 11: the list is closed, and it had no point for values that come from outside the program. Point 1 speaks of cost, not of clock values. A foreign `Error.name` is the native type name, and it differs for each target (issue 35). Foreign code is written for each target, so how an `extern fn` fails and what foreign code does with a trap that it stops differ between targets too (R1-009). A hand-written native program has no handler for these signals either (G2), and no conformance case needs one. Every program that ends by itself keeps one result (G1, G9).
- `canoa test`: this goal said that the tool names the point when results differ. A tool sees two results, not their cause: most points (time, the order of tasks, the last bit of `Math`, values from outside) leave no mark in the output. So the tool prints the whole list (R1-004).

## G11 — Inferred facts: no error, no changed result

An inferred fact never gives an error and never changes a result.

Errors come from the text of one function and from declared things: types, `const`, `&`, `async`, `public`, and the prelude text, which declares the parameters that a prelude function only calls.

What the compiler infers from bodies (parameter modes, effects, "only called") only removes copies and chooses representations.

The class of a lambda is syntax wherever an error rule or a narrowing rule uses it (VAL7, VAL13, TYP9). A lambda is direct only when it is written as an argument of a prelude function whose parameter the prelude text declares "only called". Every other lambda is a lambda value. The inferred fact "only called" chooses the representation and nothing else.

The conservative value of every fact gives a correct program with more copies. Two test modes prove it on every conformance case (TEST1): `--ownership=off` and `--facts=conservative`.

Rule 4 of ROAD extends this goal to every rule that exists only for speed: each has a plain form that is always correct. Rule 4 adds no test mode. The two modes above stay the two differential modes, and every other speed form has a unit test against its plain form.

**Why.** A "direct lambda" was defined by the inferred fact "only called", and four rules that give errors used that class: X4, X5, the no-cycle rule of VAL7, and the end of a narrowing fact in TYP9. So an edit inside a callee, which now stores its callback, created an error in the caller, and `--facts=conservative` gave errors in cases that compile. With a class that is syntax, the inferred fact only chooses the representation (issue 1). The plain form first is A1.

Evidence for G9 to G11: the natives disagree on one expression in dozens of places (`canoa-specs/survey/critique-semantics-soundness.md`, E1 to E5). Draft 1 by the letter gave 12 alias bugs in TypeScript, 13 programs that rustc rejects and 4 that panic at run time (the ownership lab, `canoa/labs/ownership-model/README.md`). With every rule of these decisions, five runtimes agree on 29,612 number and text cases (the number lab, `canoa/labs/number-tower/README.md`).
