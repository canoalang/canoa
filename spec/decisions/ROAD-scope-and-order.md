# SCOPE and ROAD. What the first implementation contains, and the order of work

C-n, A1 to A6, "issue n" and R1-n to R5-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`; the R keys are in Part 6 and the parts after it).

## SCOPE — What the first implementation contains

### [0.1]

On all four targets. Where a decision exists on fewer targets, the decision names them (FFI5a: only for `ts:` imports; STD4: the targets of each `std` module).

- SYN1 to SYN14, SYN16, SYN17 (SYN15 is [no]).
- TYP1 to TYP13.
- NUM1 to NUM6.
- STR1 to STR7.
- VAL1 to VAL10, VAL12, VAL13. VAL9 is in 0.1 as `canoa check --copies`, the lints, the hint W3 and the dead-change error.
- ERR1 to ERR5.
- ASY1 to ASY3 with one isolate, ASY5, ASY6.
- MOD1 to MOD8. MOD4 is in 0.1 with Canoa's own test runner (decided, C-7).
- FFI1 to FFI4 without target variant files.
- FFI5a, foreign TypeScript values (decided, C-5; A2), in two parts:
  - the language part, in step M5, with `as Name` and `new Name(...)` on foreign values (FFI7);
  - the editor part, in step M7. M7 is the last step and is not a gate of the release. If lab L4 shows that the API of `tsc` cannot be used, this part moves to [next], and 0.1 ships with the check alone.
- FFI8 to FFI11.
- STD1 to STD3 and the [0.1] modules of STD4: `std:json`, `std:time`, `std:env`, `std:process`, `std:html`, `std:http`. `std:http` has its types on four targets, `serve` in the Rust runtime and `fetch` on TypeScript (decided, C-6). `std:fs` is [next].
- TGT1 to TGT7.
- TOOL1 to TOOL12 (TOOL13 is [no]). The suggestions on foreign values and in raw `ts` text (TOOL7, TOOL8) are step M7.
- PRJ1 to PRJ7 with the [0.1] hooks of PRJ2.
- TEST1 to TEST7.

The order of work and the gate of each step are in ROAD.

### [next]

In this order:

1. FFI5b: foreign types in signatures without `extern type`, the virtual file layers, the content mapper. The editor part of FFI5a joins this item if lab L4 fails (step M7).
2. Immutable record types (VAL11; decided, C-10). The rule is specified now, and the word `readonly` is reserved now (SYN4; A4). The types are built right after 0.1; their exact form is decided with the owner then (O6).
3. `interface` and dynamic dispatch (TYP7).
4. Cancellation, `Task.race`, channels and timeouts (ASY4).
5. Workers and a server on several isolates (ASY4).
6. `std:http`: first `serve` on TypeScript (Node, Bun, Deno) (C-6); then `serve` on Swift and Kotlin, and `fetch` on the native targets.
7. `std:fs`, `std:regex`, `std:bytes`, `std:crypto` (with `randomUUID()`), `std:async`, `std:random`, `std:io` (STD4).
8. Typed target forms (FFI7): the `class` form, `is`, and `match` on foreign enums.
9. Target variant files (FFI4).
10. `defer` and local `fn` (SYN18, SYN19).
11. Done, and in 0.1 now: the second set of features of the language server (TOOL7), with its rename test (TEST2).
12. Canoa tests written into the native test tools (MOD4; C-7).
13. Build plugins: the crate `canoa-build`, a SwiftPM plugin, a Gradle plugin, a Node loader (PRJ2).
14. Keys of record type in `Map` and `Set` (TYP5), with a derived hash.
15. The wider views of VAL11 (results of user functions and selection views, C-9) and the owning entry point of VAL11 (VAL5).
16. A string scanner (STR2; C-3).
17. `struct CnState` in Rust (TGT3), behind the module-state workload (C-8).
18. `#sourceLocation` lines in Swift (TOOL11).
19. The `Math` functions `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `expm1` and `log1p` (NUM2), each with a form that is measured on the four targets.
20. An optional of a type parameter that can be bound to an optional type, and a test of `null` on a value of such a type parameter, in a generic body, with a flatten and a test in Swift and Rust (TYP4).
21. A JSON wire form of `void` (`Ok()` as `{"kind":"Ok"}`, STD3).
22. Native access to module state (MOD2): a `public let`, and a `public const` with a pattern, another type or another initializer. The native form runs the entry conversion on a native write, tests the thread (FFI10) and has a name without the reserved prefix.
23. The entry check of a part whose type is a type parameter (FFI9, rule 5). Each type parameter gets a hidden check function: `cn_p<i>_in` in TypeScript and Kotlin, and a runtime bound in Rust and Swift. The function also passes through the generic functions that receive such a value. It changes the native signature of every generic `public` function and generic `extern fn`, and the recorded API reports the change.
24. A store that copies a Canoa value given to TypeScript code and wraps each Canoa function value inside it, also an argument that the conversion of a TypeScript function passes on (FFI5a, point 6). The error `foreign-unwrapped-function` then holds only for a function value whose parameter type holds a type parameter.
25. The file form of `extern fn` (FFI2): `from "./file"` after the signature.

### [later]

- Untagged unions (TYP10).
- Generators.
- Unicode names (SYN4).
- Importers of Swift, Kotlin and Rust types (FFI6).
- The rest of VAL11.
- Raw expressions and holes (FFI3).
- A wasm build of the compiler for a playground.
- A package registry (PRJ4).
- A published runtime package (TGT6).
- The compiler as a library in `build.rs` (PRJ2).
- `std:collections`, `std:bigint` and `std:decimal` (STD4).
- A weak reference to a value of an `extern type` (TYP12).

**Why.**

- FFI5a is in 0.1 because the owner asked for TypeScript libraries with types and suggestions, and the owner's own libraries are called with lambdas and object literals. The language part needs no engine: the project's `tsc` already checks generated files (FFI11). Only the editor part needs `tsc --api`, and it cannot block the release (C-5; the owner can reverse it, O5).
- `std:fs` was [0.1] in draft 1 and is [next] now (issue 40). `Math.random` is absent in 0.1, and the row of SYN14 names `std:random` (issue 35).
- The word `readonly` is reserved now because the syntax is frozen after M3 (issue 40; A4).
- The rename test moves with rename (issue 40). Both were [next], and they are in 0.1 now.
- A derived hash comes with the keys of record type (issue 14).

## ROAD — Order of work

### Rules

Four rules.

1. A feature lands on the four targets with its conformance cases in the same change, or it does not land. No emitter runs ahead. The only exceptions are the `unsupported` entries of `skip.json` (TEST1).
2. The gate of a step is a CI job on the hosts of TEST6. The item of the gate of M6 for every published platform runs in the release job, on the machines of the smoke jobs of TEST6 (R5-124). A gate stays green from then on.
3. A lab is code outside the compiler, in `canoa/labs/`. It ends with a written result that confirms or changes the decisions it names. A lab that is not done runs inside the step that needs it, as the first task of that step (A3).
4. **The plain form first.** A rule of this specification that exists only for speed has a plain form that is always correct:
   - a copy in place of a move or an alias;
   - conservative facts;
   - the check in place of a proof;
   - a plain string in place of a builder or an append form;
   - a call in place of a chain node;
   - a boxed list in place of a primitive list;
   - a plain function in place of `inline`.

   A step lands the plain form first, with its conformance cases. The fast form lands after it, in the same step or a later one, behind its benchmark (TEST4), and every conformance case must give the same output with it.

   G11 already says this for the facts and the ownership pass; rule 4 extends it to every speed form (A1). It adds no new test mode: `--ownership=off` and `--facts=conservative` stay the two differential modes, and every other speed form has a unit test against its plain form.

   The list above names kinds of plain form and is not closed. A decision that has a rule that exists only for speed says so and names its plain form (NUM1, STR4, STD1, TYP13, TGT5). The chapter `../toolchain/testing.md` lists every speed form with its unit test and its benchmark (TEST4).

### Steps

In the gates, a `run` case is a case of the conformance suite (TEST1). A `check` case is a program that must not compile; it lives in `tests/check/` with `//~` marks (TEST2).

| Step | Name | Labs that run first | Who can use the result |
| --- | --- | --- | --- |
| **M0** | Labs | L1 and L2, both done | The design. |
| **M1** | Walking skeleton | L5 | The team: every later step has a place for its tests. |
| **M2** | Values and ownership | L6, L7, L8 | Reviewers: the language can be judged with real programs (O3, O4). |
| **M3** | The whole core language | none | A developer with a terminal: a library with tests on four targets. |
| **M4** | The first usable tool (can run beside M3, after M2) | none | First outside users: shared logic inside existing projects of the four ecosystems. |
| **M5** | Async, target code, `std`, the web app, the API | L3, L4 | Web developers: a web app and an API in Canoa. |
| **M6** | Swift, Kotlin, release | L9 | Everybody: 0.1. |
| **M7** | The TypeScript engine in the editor (not a gate of 0.1) | none | Web developers: suggestions from TypeScript libraries in the editor. |

#### M0 — Labs

**Content.** The labs L1 and L2, no compiler code. M0 holds only these two labs, and both are done (A3).

**Gate.** Each lab meets its gate, or the named decision is changed in the decisions.

#### M1 — Walking skeleton

**First task.** Lab L5 (cost of the suite).

**Content.**

- Every step of TOOL2 as a pure function, for a small language: `fn`, `const`, `let`, `int`, `float`, `bool`, `string` and their operators, templates, `if`, `while`, `for` over a range, calls, `export` and named imports between the modules of one package, `print`, `assert`, `trap`, and five members of the prelude: `a.div(b)` (NUM2), `s.count()` (STR2), `int.MAX` (NUM1), `float.NaN` and `float.Infinity` (NUM6).
- Four emitters.
- Four runtimes: `print`, the number text of NUM5, the checked arithmetic of `int` with `a.div(b)` (NUM1, NUM2), the scalar count and the comparison of strings (STR2, STR5), the trap protocol (ERR2, ERR3), the program entry (MOD3).
- `canoa check`, `canoa build`.
- Diagnostics with codes and spans.
- The runner of TEST1, the settings of TEST3, the hosts of TEST6.

**Gate.**

- 12 `run` cases and 5 `check` cases pass on four targets, on Linux and macOS:
  - the number forms and the string program of the corpus;
  - the text of numbers, booleans and strings in `print`;
  - four trap cases (a result out of range, a division by zero, `assert`, `trap`);
  - one case in `.canoa`, one with both extensions.
- A table of 1,000 `float` values prints the same text on four targets.
- The whole suite runs in under 60 seconds.

#### M2 — Values and ownership

**First tasks.** Labs L6 (parameter modes), L7 (strings on Swift) and L8 (interval proof).

**Content.**

- Records, enums, `match`, optionals and narrowing, arrays, maps, sets, tuples, generics with the built-in capabilities, `impl`, `&` parameters, closures, module state, the derived functions, the text of `Display`.
- The size limit of a collection (TYP5; G10, point 8).
- The facts step and the ownership pass, with TEST7.
- `int.parse` (NUM5). Every benchmark of TEST4 reads its size with it.

**Gate.**

- 99 corpus cases pass on four targets under TEST3.
- Two more trap cases: an index out of range and `x!` on `null`.
- Every case gives the same output with `--ownership=off` and with `--facts=conservative`.
- Every case has a reviewed golden file of `canoa check --copies`.
- The generated Rust, its runtime included, holds an `Rc` only in the forms that TGT3 lists under "Reference counts", and it holds no `Arc` but the waker of the main task (CD-rust-42).
- The reducer forms, `recount`, the state machine, the numeric loop with `int` and with `float`, the matrix product, the map cache, the derived list and the tree walk are inside their budgets (TEST4).
- The four hard inputs keep the linear-time contract (TEST4).
- C-12 and C-13 are measured. Both are decided: `Result` is an ordinary enum on every target, and the step measures the bare form (C-12); derived functions are emitted with the type, used or not, and the step measures that form (C-13).

#### M3 — The whole core language

**Content.** Fixed-width numbers and conversions, strings by scalars, `Bytes`, the remaining forms of SYN, the error table of SYN14, `test` blocks and `canoa test`, the formatter, `canoa fix`, source maps.

**Gate.**

- The 25 rewritten corpus programs whose step is M3 in the table of `../toolchain/testing.md`, section 10.3.
- The 13 `check` cases.
- The `check` cases of every row of SYN14 (TEST2; R5-121), and one `check` case for each row of SYN15 and for each error of VAL13. One row of SYN14 is new: `-2 ** 2` and `-x ** 2` are errors, and the fix adds parentheses (NUM4; issue 31).
- A table test for numbers: each fixed-width type, each operator, 200 random pairs, the same result on four targets.
- The numeric loop with `i32` and with `i64` is inside its budget (TEST4).
- Six new `test` cases: pass, fail with a message, a trap in a test, compare across targets, module state, a `.canoa` file.
- The formatter gives the same text when it runs two times and keeps every golden file.
- **After this gate the syntax is frozen.**

#### M4 — The first usable tool

M4 can run beside M3, after M2.

**Content.**

- `canoa.json`, packages and dependencies (PRJ4), `canoa new`, `canoa init`, `canoa watch`.
- Files on disk in four ecosystems (PRJ5 to PRJ7).
- The npm packages for `linux-x64` and `darwin-arm64`.
- The first set of features of the language server, the VS Code extension.

**Gate.**

- Four small host projects under `examples/hosts/` (Vite, Cargo, SwiftPM, Gradle), each with a `canoa.json` that lists `shared` as a dependency, build from a fresh clone. The steps are `npm install`, then `npm run build` in the Vite host (`canoa build`, then `vite build`, with files on disk, FFI8; the Vite plugin comes in M5), `cargo build`, `swift build` and `./gradlew build` (changed in the chapter review).
- `canoa test` in the example `shared/` gives one list of results for four targets.
- A scripted session over stdio gets diagnostics, completion, hover, definition and formatting in a `.cn` file and in a `.canoa` file.
- From an edit to the diagnostics, the time is inside the budget of TEST4 (50 ms).

#### M5 — Async, target code, `std`, the web app, the API

**First tasks.** Labs L3 (Rust server) and L4 (TypeScript check and engine).

**Content.**

- ASY1 to ASY3, ASY5, ASY6.
- FFI1 to FFI4, FFI8 to FFI11.
- FFI5a, the language part: foreign TypeScript values, with `as Name` and `new Name(...)` on them (FFI7). The project's own `tsc` checks the generated file (FFI11).
- `std:json` with the wire table.
- `std:time`, `std:env`, `std:process`, `std:html`, `std:http` (types, `serve` on Rust, `fetch` on TypeScript).
- The Vite plugin.

**Gate.**

- 16 corpus cases (async, foreign forms, `std` rewrites).
- New cases:
  - 8 for async: the start of a task, a failure at the `await`, an unobserved trap, the end of the program, `Task.all`, module state across an `await`, a spawn of a lambda, a trap inside `Task.all`;
  - one `test` case: a `test` block that awaits an `async` function (MOD4);
  - 9 for target code: a host-form `extern fn`, an inline `extern fn`, `extern async fn`, `extern type`, a use outside the configurations of an extern as a `check` case, a foreign failure as `Result`, a foreign exception as a trap, a top-level raw block, a fence of three backticks;
  - 8 for foreign TypeScript values (A2): a member call, `new`, a lambda as a callback, a conversion at a typed binding, `any` rejected, a wrong argument reported at the Canoa position, a getter that calls a Canoa lambda while a view of a top-level `let` is live (FFI5a, point 11), and, as a `check` case, a narrowing fact of a top-level `let` that ends at the read of a foreign member (TYP9, point 4). The case "`any` rejected" is dropped if lab L4 drops that rule (FFI5a);
  - one that runs on Node: a TypeScript file on disk imports the generated file `./todos.cn.ts` (FFI8; issue 12);
  - one for each row of the JSON wire table and each decode rule.
- `web/` and `api/` build and run in CI.
- The contract test passes from the TypeScript client.
- A wrong host function is an error at the `extern` line (FFI11).
- Rendering, JSON, the text scan and module state are inside their budgets.
- The load test of lab L3 runs against `api/` and against the hand-written handler of lab L3, by the measure of the gate of L3: for each kind of request, the throughput of the handler divided by the throughput of `api/` is at most 1.2. `api/` answers the requests of the lab with the status and the body of the handler (TEST5). When lab L3 has moved the server into the template ("If not"), `api/` runs on that template, and the test is the same.
- The Swift render loop has no actor hop (C-11).

#### M6 — Swift, Kotlin, release

**First task.** Lab L9 (text on Android).

**Content.**

- The examples `swift/` and `kotlin/`.
- The other templates with their build hooks.
- The order of the Xcode Run Script phase of PRJ2, the first Xcode build of a fresh clone, and a build after a change that the package does not compile with the old generated files, measured once on macOS.
- The tree-sitter grammar and the Zed extension.
- The other four npm platforms.
- The documentation: the language guide, the false-friend table (SYN14), the costs that stay (O13).

**Gate.**

- `swift build` and `swift test` on Linux and macOS.
- `./gradlew build test` and the build of the Android module.
- The contract test passes from Swift and from Kotlin.
- Zed opens both extensions with diagnostics and completion.
- `npm install canoa`, `canoa new` and `canoa check` pass on every published platform.

This gate is the gate of the release 0.1.

#### M7 — The TypeScript engine in the editor

**Content.** Hover, completion and signature help on foreign values and inside raw `ts` text (FFI5a, editor part).

**Gate.** A scripted session over stdio gets a completion after `document.` and a hover on a member of an npm type, at Canoa positions, on the oldest and the newest supported `tsc`. The supported versions are the table of TOOL9; for this gate the oldest is the oldest from 7.0.

**Not a gate of 0.1.** If lab L4 fails, the step moves to [next] (A6).

### Labs

M0 holds only L1 and L2, and both are done. Every other lab is the first task of the step that needs it (rule 3). A lab meets its gate, or the decision that it names is changed in writing.

#### L1 — Ownership

- **Runs.** M0. **Done:** `canoa/labs/ownership-model`.
- **Decisions.** VAL3 to VAL8, TYP3.
- **Work.** Eight programs by hand on four targets, 32 counter-examples (26 in part 1, 6 in part 2), measurements.
- **Result.** The model holds; the rules were rewritten (VAL3 to VAL8, VAL12, VAL13). The history workload is not solved in 0.1: it needs the immutable record types of VAL11, which are built right after 0.1 (decided, C-10; [next], item 2).

#### L2 — Numbers and text

- **Runs.** M0. **Done:** `canoa/labs/number-tower`.
- **Decisions.** NUM1 to NUM5, STR1 to STR4.
- **Work.** Three designs of `int`, eight kernels, 29,612 edge cases on five runtimes, float text, parsers, strings.
- **Result.** NUM1 is kept (O3). The rules of NUM and STR were made exact.

#### L3 — Rust server

- **Runs.** First task of M5.
- **Decisions.** STD4, TGT3, ERR3, C-6.
- **Work.** One rendered page and one JSON endpoint behind hyper on one current-thread runtime, with a load test. The Canoa side is the handler in the form that the Rust emitter prints, behind `serve` of the runtime part `http`. The reference is a hand-written hyper handler that does the same work, idiomatic and reviewed like the hand-written programs of TEST4. The written result names the load tool and its version, the kinds of request, the number of connections and the length of a run. The handler stays in the folder of the lab, and the load test of M5 uses it.
- **Gate.** Within 1.2 of a hand-written hyper handler on the same runtime, by this measure:
  - Each kind of request runs alone. The throughput of a server is the number of requests that get the expected status, divided by the seconds of a timed run.
  - For each kind, the median throughput of the hand-written handler divided by the median throughput of the Canoa server is at most 1.2. The medians come from runs of the two servers in turn. This is the time ratio of TEST4 for a server: a slower Canoa server gives a ratio above 1, and a faster one passes.
  - Before the timed runs, one request of each kind gets the same status and the same body from both servers. A request with no answer or with another status fails the test.
  - Both servers are release builds with the flags of TGT6, with the same versions of tokio and hyper, each on a current-thread runtime (ASY3), on the fixed machine of the benchmarks (TEST4).
  - The measure bounds throughput only. Peak memory has no bound here: TEST4 bounds it for its own workloads, and no lab measured a start value for a server.
  - A trap answers 500 and the next request works. The contract of `http.serve` is frozen.
- **If not.** The server moves to the template, as hand-written host code behind the contract `async (request: Request) => Response` (option b of C-6). The host code reaches the handler through a `public` function with `public` types (STD4; FFI9, rule 6).

#### L4 — TypeScript check and engine

- **Runs.** First task of M5.
- **Decisions.** FFI11, FFI5a, C-5.
- **Work.**
  - `tsc --noEmit` over generated files, with a span map.
  - One hover inside raw `ts` text through `tsc --api`, on 7.0 and on 7.1.
  - The conversion of a foreign value where a Canoa type is written, in a form that `tsc` rejects for `any`, on the supported `tsc` versions (FFI5a).
- **Gate.**
  - A wrong `extern` is reported at the Canoa line and column.
  - The check takes under 1 second on the web example, with TypeScript 7.0 and later (O19).
  - The interface of the engine client is fixed, and the size of the client is known for both versions. The owner reviews the answer to O5 with this number.
  - The form of the conversion (FFI5a, point 4) rejects `any` on every supported `tsc` version, or the rule is dropped.
- **If not.**
  - If no form of the conversion works on the supported `tsc` versions, the rule "a foreign type `any` where a Canoa type is written is an error" is dropped, and the gap is documented.
  - If the API cannot be used, the editor part of FFI5a (step M7) moves to [next], and 0.1 ships with the check alone.

#### L5 — Cost of the suite

- **Runs.** First task of M1.
- **Decisions.** TEST1, ERR3, MOD4.
- **Work.** 20 corpus programs as one native build for each target. In Swift the name space of a case is the prefix of TEST1 (`c0042_`), and the lab measures this form (issue 23).
- **Gate.** Four targets in under 60 seconds on the CI machine. A trap case ends with 70 and with its output on four targets.

#### L6 — Parameter modes

- **Runs.** First task of M2.
- **Decisions.** VAL5, C-1.
- **Work.** Programs 3 and 7 of lab L1 and the tree and chain of `canoa-specs/survey/critique-compiler-architecture.md` (E9), under "every path", "some path" and two entries, on four targets.
- **Gate.** One rule passes all four programs within 1.5 of hand-written code with no line that the developer must add; or "every path" stays, with the take-over line.
- **State of the rule.** "Every path" is the rule of 0.1 (decided, C-1). The lab can change the rule one time, in writing.

#### L7 — Strings on Swift

- **Runs.** First task of M2.
- **Decisions.** STR1, STR2, STR5; G10, point 10 (C-16).
- **Work.** Equality and hashing by scalars inside a real map and a real record; a surrogate check at the boundary of TypeScript and Kotlin; an ASCII flag for `count()`.
- **Gate.** The map cache and the text scan are inside 1.5 on Swift; or the string of Swift gets a runtime wrapper, in writing, before the other work of M2.
- **Result for C-16.** The cost of the surrogate check is known. In 0.1 a foreign string is not checked (G10, point 10; decided, C-16).

#### L8 — Interval proof

- **Runs.** First task of M2.
- **Decisions.** NUM1; TYP5 for the size limit.
- **Work.** A real interval analysis on the eight kernels of L2, as the compiler would run it. The proof uses the interval of a length, 0 to 2^31 - 1, and of an index that passed its bounds check, 0 to 2^31 - 2. These intervals are true because the process stops when a collection reaches 2^31 elements (TYP5; G10, point 8; issue 9).
- **Gate.** The numeric loop with `int`, which is the workload `numeric-loop-int` (O21), is inside its start value on four targets; the list of proof classes in NUM1 is final.

#### L9 — Text on Android

- **Runs.** First task of M6.
- **Decisions.** NUM5, NUM6, STR3.
- **Work.** The Kotlin runtime on an emulator of the oldest Android version that 0.1 supports: the text of 1,000,000 `float` values, the tables of `int.parse`, `float.parse` and `toFixed`, and the tables of STR3.
- **Gate.** Every table gives the result of the JVM. If a function fails, it gets its own routine in the build for the platform `android` (NUM5), in writing, before the other work of M6. For the float text that routine is the exact routine for a JDK older than 19, so 0.1 needs no new algorithm.

### Why this order

M2 comes before everything wide because the ownership pass decides the shape of the IR; a late change there touches four emitters.

M4 comes before async and `std` because a library with tests in four ecosystems, with an editor, is already useful and gives users early.

The tree-sitter grammar and the Zed extension come after the syntax is frozen, so they are written one time.

M7 is the last step and is not a gate of the release, because only the editor part of FFI5a needs `tsc --api`, and it cannot block the release (C-5).

The language of M1 is what the cases of its gate use. The number forms call `a.div(b)`, because `/` of two `int` values gives a `float` (NUM2). The string program calls `s.count()`, because a string has no `length` (STR2). The trap of a result out of range reads `int.MAX`. The table of 1,000 `float` values prints NaN and both infinities, which only `float.NaN` and `float.Infinity` spell. The case with both extensions imports one module from the other (R5-128).
