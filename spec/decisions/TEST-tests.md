# TEST. Tests and speed

The chapter `../toolchain/testing.md` holds the details of this area: the conformance suite and its runner, the port of the POC corpus, the benchmarks, and CI.

C-n, A1 to A6, "issue n" and R1-n to R4-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`; the R keys are in Part 6).

## TEST1 — Conformance cases

Conformance cases live in `tests/conformance/`. `run/<area>/<name>/` holds:

- `main.cn` or `main.canoa` and its helper modules;
- `expected.txt` (standard output, byte for byte);
- when needed, `expected.end` (`exit: <code>`, or `trap: <the first line of ERR2 after the prefix>`; the default is `exit: 0`) and `args.txt`.

A case that needs more holds it in the same folder:

- a `canoa.json` for the configured targets of the case or for a dependency;
- the host files of a host-form `extern` and the modules of `ts:./` imports, under `host/<target>/`;
- a hand-written TypeScript file that imports a Canoa module (FFI8);
- a `package.json` that names the npm packages of the foreign-value cases; the runner installs them one time for the suite.

TypeScript cases run on Node; a case may also name Bun. The first argument, which chooses the entry of the case, is not part of `process.args()`, so a case gets the same arguments on every target (G10, point 11). Cases are built with the default `--debug` (TOOL5) and the debug profile of each native tool.

A program that must not compile is a `check` case. It lives in `tests/check/` (TEST2), not in `tests/conformance/`.

**A `run` case passes** when every configured target gives the same standard output and the same end: the exit status, and for a trap status 70 and the same first line on standard error (G9).

**One runner** (`canoa_conformance`):

- calls the one `build` function of the compiler inside its own process;
- writes **one native project for each target that holds all cases** (each case in its own name space; the entry is chosen by the first argument);
- builds each target one time;
- runs each case as one process with a timeout.

So every emitter can print a program inside a given name space with an entry name that the compiler chooses.

**The name space of a case.** Rust uses a module, Kotlin a package, TypeScript a folder. In Swift the name space of a case is a prefix (`c0042_`) that the conformance build puts on every top-level name, also on `public` names, and on the file names. Lab L5 measures this form (ROAD).

**One file** `tests/conformance/skip.json` is the only way to turn a case off: case, target, kind (`unsupported`, with the decision that allows it, or `xfail`, with a reason and an issue), reason. An `xfail` that passes fails the run. A missing toolchain fails the run. Nothing else skips.

**Differential modes:** every case is built two more times, with `--ownership=off` (a copy at every store, VAL3) and with `--facts=conservative` (MOD7); the three outputs must be equal (G11).

`--bless` writes `expected.txt` only when all targets agree.

One case in ten uses the extension `.canoa`; one case mixes both extensions; one `check` case is CN2200.

**First cases:** the 175 programs of the POC corpus that have expected output.

- 89 keep their golden file (21 unchanged, 68 with mechanical respelling).
- 51 are rewritten by hand.
- 13 become `check` cases.
- 22 are parked with the name of the feature they wait for.

The chapter `../toolchain/testing.md` lists the group of each program.

The corpus has no case for a trap ending, a `test` block, an `extern`, raw text, `Task.all` or the failure of a task; these are written new (ROAD, steps M1, M3 and M5).

No case depends on a point of G10; a case that needs a caught trap in a task is `unsupported` on Swift (ERR3, point 5).

**Why.** One Kotlin compiler start for each program: about 760 s for 280 programs; one start for all: about 19 s. MOD5 maps every module to the one Swift module, and a Swift module has no name space inside. Without the prefix, two cases with the same `public` name collide. One Swift module for each case gives one runtime copy for each case (TGT6) and many compiler starts (issue 23). Programs that must not compile had two homes: `check/` under `tests/conformance/`, with a file `expected.diag`, and `tests/check/`, with `//~` marks. One home stays (TEST2, issue 38). No decision of 0.1 gives a function that reads standard input, so a case has no `stdin.txt` (issue 40). The corpus has 175 programs with expected output, not "about 280" as draft 1 said (evidence for the count and the groups: `canoa-specs/survey/critique-scope-roadmap.md`, the finding on TEST1 and section 4.1).

## TEST2 — The compiler tests and the checker gate [0.1] and [next]

Unit tests per crate with inline snapshots (`expect-test`): tokens, trees, diagnostic values, IR, and generated code for one construct at a time (never whole programs). A speed form that the two differential modes of TEST1 do not cover has a unit test against its plain form (ROAD, rule 4): a snapshot of the generated code of both forms. That the two forms give the same output is shown by the conformance suite, which runs with the fast form.

`tests/check/` holds programs that must not compile: a mark at the end of a line (`//~ CN2001`), and no other line may get a diagnostic. It is the one home of such programs (the `check` cases).

The forms of a `check` case:

- A case is one file, or a folder with several files (CN2200 needs `util.cn` next to `util.canoa`). Marks can stand in every file of the folder.
- A mark names the code and the line; the column is not compared.
- A mark can name a warning or a hint (`//~ W3`, a CN9xxx code). A case whose marks are all warnings or hints compiles.
- A case with no mark must compile with no diagnostic. Such a case shows that a rule gives no error (VAL13; TYP9, point 6).
- A project code (CN5xxx) is marked in the `canoa.json` of the case folder, which takes comments (PRJ1). A diagnostic with no line in any file is marked on the first line of `canoa.json`.
- A CN0xxx code has no case (TOOL5).

**The checker is the only gate for portable code:** a program with no raw block, no `extern` and no foreign import that passes `canoa check` compiles on every configured target with no warning; the conformance suite and a random program generator test that. Code with target text or with a foreign value (FFI5a) is complete only when `canoa check --compile` passes for its target (FFI11); `canoa check` says which targets were not compiled.

**Warnings of the targets.** A form that the compiler of a target warns about under the settings of TEST3 takes one of three ways:

- It is an error of `canoa check` with a safe fix: code that the control-flow graph of step 3 does not reach, and a `match` arm that earlier arms cover.
- Lowering or `legalize` (TOOL2, steps 5 and 6) writes it in a form that the target does not warn about. Examples: a redundant `?.`, `??` or `!`; a `let` that never changes; an unused local or import; code after a method call or a call of a function value of type `never`; code after a branch of `#if` that does not complete.
- The generated file turns that one warning off, with the attributes of TGT3 or the `@Suppress` list of TGT5. Example: a first value that no path reads, on Rust (`unused_assignments`).

**Fixed tests of the tools:**

- the tokens tile the text and the tree prints the text back, for every file of the corpus;
- `format(format(x)) == format(x)`;
- a mutation test with a fixed seed shows that no phase panics or hangs on broken text;
- a build with 1 thread and a build with all threads give the same bytes (TOOL12);
- scenes of the language server run through a connection in memory;
- a test asserts that the IR after `legalize` has no form outside the row of its target (TGT7).

**[next]:** a rename test applies the edit and checks again. It comes with rename, in the second set of features of the language server (TOOL7).

**Why.** Programs that must not compile had a second home in TEST1 (`check/` with `expected.diag`). One home stays: `tests/check/`, which TOOL5 also names (issue 38). Rename is in the second set of features of the language server, which is [next] (TOOL7), so the rename test is [next] too (issue 40). The rule "the plain form first" (ROAD, rule 4, A1) adds no test mode: the two differential modes of TEST1 stay, and a unit test covers every other speed form. The compiler does not know the type of a foreign value; only `tsc` checks its use (FFI5a, FFI11, A2). Warnings of the targets: Rust 1.100 and Swift 6.4.2 warn about unreachable code, and Kotlin 2.4.10 warns about a `when` branch that an earlier branch covers; `tsc` 7.0.2 reports neither. TypeScript makes unreachable code an error under `allowUnreachableCode: false` (TS7027), so the error is no surprise (G3) (R1-072).

## TEST3 — The strictest settings of each ecosystem

Every conformance case and every example is compiled with these settings (TGT1). A warning fails the run.

**TypeScript:** `strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `erasableSyntaxOnly`, `verbatimModuleSyntax`, `isolatedDeclarations`, `noImplicitOverride`, `noPropertyAccessFromIndexSignature`, `noImplicitReturns`, `noFallthroughCasesInSwitch`, `noUnusedLocals`, `noUnusedParameters`; with the oldest and the newest supported `tsc`.

**Rust:** `#![forbid(unsafe_code)]` and `-D warnings`; with the `rust-version` of TGT3 and with current stable.

**Swift:** `-swift-version 6 -warnings-as-errors`, built two times, with and without `-default-isolation MainActor`; on Linux and on macOS.

**Kotlin:** `-language-version 2.2 -api-version 2.2 -Werror`; not `-progressive` (the compiler warns when the language version is below its own, and the warning is then an error).

## TEST4 — Budgets with numbers

`benchmarks/<workload>/` holds the Canoa program and one hand-written program for each target, idiomatic for its ecosystem and reviewed:

- borrows, `&mut` and `serde_json` in Rust;
- structs and a direct writer in Swift (`Codable` is not the speed reference);
- `StringBuilder`, primitive arrays and kotlinx.serialization in Kotlin;
- `JSON.stringify`, spread and `map` in TypeScript.

`benchmarks/budgets.toml` holds one number for each workload and target: generated time divided by hand-written time must not be above it, and the same number bounds peak memory.

Engines: Node and Bun; the JVM (Android when a device job exists); Swift on Linux and macOS; Rust with the flags of the template. CI runs the benchmarks on one fixed class of machine and fails on a miss. Raw results are stored in the repository.

**Start values** (the ownership lab, `canoa/labs/ownership-model`, and the number lab, `canoa/labs/number-tower`, measured the ones marked "lab"):

- a reducer over 10,000 records, change in place: 1.1 (lab 1.0);
- the same reducer in the immutable style, against hand-written code in the same style: 1.2 (lab 1.0 to 1.07);
- `recount` (a loop over one field, a change of another): 1.5 (lab 1.04 to 1.49);
- a state machine with a large payload: 1.1 (lab 1.0);
- a page rendered from components with `html.escape`, against hand-written code with the same escape algorithm: 1.2 on Rust (lab 1.11; 1.53 against a hand-written one-pass escape, which `html.escape` now is), 1.1 on Kotlin (lab 0.90), 1.4 on Swift and TypeScript (lab 1.30 and 1.25 to 1.32);
- JSON, against the usual library of the target: encode 1.3 and decode 1.5;
- a numeric loop: 1.1 with `i32`, `i64` or `float`, and with `int` 2.0 on Rust, Swift and TypeScript and 2.2 on Kotlin (lab: 1.78, 1.62, 1.31 and 2.05 against wrapping 32-bit code; lab L8 can lower them);
- a map cache (get, set, word count): 1.5;
- a text scan (a 50 kB text cut into fields): 1.5;
- module state (a counter and a list read by three functions): 1.2 on TypeScript and Kotlin and 1.5 on Rust and Swift (C-8, TGT3; C-18, TGT4);
- a derived list (`filter`, then a reducer): 1.5;
- a tree walk that stores only leaves: 1.5 (the guard of VAL5).

A lab (ROAD) can change a start value one time, in writing. After that a miss fails CI.

**Measured and recorded, with no budget in 0.1:** a reducer with a history (it needs the immutable record types of VAL11, C-10); a cache hit that returns a part of state, and a view model built from parts of state (they need the wider views of VAL11, C-9).

**Gates:** the reducer forms, `recount`, the state machine, the numeric loop and the map cache at M2; rendering, JSON, the text scan and module state at M5.

Benchmarks are built with `--release` and the release flags of TGT6.

**The benchmark of each fast form** (ROAD, rule 4): the proof and the index rule of NUM1, the numeric loop; the builder and the append form of STR4, rendering; the chain node of STD1, the derived list; the primitive list of TGT5, the numeric loop and the map cache on Kotlin; `inline` of TGT5, the derived list on Kotlin; moves and aliases (VAL3), the reducer forms, `recount` and the state machine.

**The compiler has budgets too**, on a generated project of 100,000 lines in 500 modules, with 8 cores:

- a cold `canoa check`: 0.5 s, for steps 1 to 3 (TOOL2);
- a cold `canoa build` of one target: 1 s;
- from an edit of one function body in a file of 2,000 lines to the diagnostics of that file: 50 ms;
- the facts step: 10 ms;
- peak memory: 500 MB;
- one `transform` of the service: set from the first measurement.

The stages that plain `canoa check` runs after steps 1 to 3 (TOOL2) are not in the 0.5 s.

The 50 ms is the one number for the path from an edit to the diagnostics. TOOL7 and the gate of M4 (ROAD) cite it.

A **linear-time contract:** for each of the four hard inputs of `../toolchain/testing.md` (many reads of a `let` in a loop, deep nesting, nested calls, a long chain of operators), twice the size takes at most twice the time. The reads of a `let` grow in number. Each of the other three inputs grows in two ways: in depth (for a chain, in length), up to the bound of TOOL6 (256 levels), and in the number of such constructs side by side, so that a run is long enough to time. A deeper input is a syntax error (TOOL6).

CI fails on a loss of 10%. The same benchmark runs the static musl build against a glibc build with all cores; if musl loses more than 10%, the `linux-*` packages become glibc builds and two `linux-*-musl` packages are added.

**Why.** A run of `tsc` does not fit in 0.5 s, and plain `canoa check` runs two more stages after steps 1 to 3 (TOOL2). So the budget of the cold check counts steps 1 to 3 only (issue 7). The path from an edit to the diagnostics had three numbers: 20 ms in TOOL7, 50 ms here, and 100 ms in the gate of M4. One number stays (issue 37). The file of 2,000 lines is the condition that draft 2 gave in TOOL7; the generated project has 200 lines in a module on average, so the condition is written here. The labs that are not done run inside the step that needs them (ROAD, A3), so a start value can change when its lab ends, not only at M0. The four hard inputs come from the survey of the POC: its checker was quadratic or exponential on inputs of these kinds (evidence: `canoa-specs/survey/poc-impl-checker.md`, section 18.3). Growth in number alone cannot find work that grows with the square of the depth. The POC walked the whole call subtree for each call, and it checked the arguments of an overloaded call again at each level. So deep nesting, nested calls and the chain of operators also grow in depth, up to the bound of TOOL6 (R2-038).

## TEST5 — The examples

`examples/` is one workspace. CI builds, runs and tests it on every change.

- `shared/`: a library package for four targets (types, validation, JSON, the building of requests and the reading of responses), with Canoa tests.
- `web/`: a Vite app. It uses `shared` as a source dependency, and it uses `http.fetch`. It uses the DOM through `ts:global` and one npm library through foreign values (FFI5a); the project's `tsc` checks these uses (FFI11). One small `extern` module stays in it to show that form. One TypeScript file imports a Canoa module (FFI8).
- `api/`: a Cargo project; the endpoints and one server-rendered page are Canoa code on `http.serve`; `src/main.rs` is a hand-written entry of a few lines that calls `cn_main`.
- `swift/`: a Swift package with a library target, a command-line target and a test target; built on Linux and on macOS.
- `kotlin/`: a Gradle project with a JVM application and tests; an Android module with one Compose screen is built, not run.
- `hosts/`: four small host projects (Vite, Cargo, SwiftPM, Gradle). Each has a `canoa.json` that lists `shared` as a dependency (PRJ4). Each builds from a fresh clone with `npm install` and then the build tool of its ecosystem: `vite build`, `cargo build`, `swift build`, `./gradlew build`. This is in the gate of M4 (ROAD).

In `swift/` and `kotlin/` the user interface, the entry point and the HTTP call (a host-form `extern async fn`, FFI2) are hand-written native files; Canoa holds the model, the logic, the rendering of text and the tests.

Every example has Canoa tests and hand-written native tests. The host projects of `hosts/` are the exception: they only build. `canoa test` in `shared/` runs on four targets and compares. One contract test starts `api/` and calls it from each client target; the outputs are equal byte for byte.

The shape of the Swift and Kotlin examples is an owner question (O9).

**Why.** Foreign TypeScript values are in 0.1 (FFI5a; C-5, A2): the owner asked for TypeScript libraries with types and suggestions. So `web/` uses the DOM and the npm library in that way, and it keeps one `extern` module to show the other form. `shared/` is a library package: it has no output folder and no native manifest (PRJ4), so a native build tool cannot build it alone. The host projects give the gate of M4 a project to build in each ecosystem (issue 37).

## TEST6 — The hosts of CI

- Linux x64 runs everything: the compiler tests, the conformance suite on four targets, the examples, the benchmarks.
- macOS arm64 runs the compiler tests, the conformance suite on four targets with the Apple SDK, and the Swift example.
- Windows x64 runs the compiler tests and the conformance suite for TypeScript and Rust.

A missing toolchain fails the job.

The Kotlin suite runs on the JVM; the Android module of the example is built on Linux. When the Kotlin runtime has a routine that only a build for the platform `android` uses (NUM5), the Kotlin suite also runs on the JVM with that routine forced.

A platform package of TOOL9 is published only for a host whose job is green.

**Why.** The POC never ran on macOS; the trap signal and the Foundation library differ between Linux and macOS. A routine of the runtime that only Android uses would otherwise run in no job: the JVM of CI never takes it, and no job runs Android (ruling R1-054).

## TEST7 — Tests of the ownership pass

(1) The `--ownership=off` build is the oracle of the ownership pass (TEST1): it copies at every store, and every conformance case must give the same output with it and with the normal build. There is no interpreter of the IR.

(2) `rustc` must accept the Rust output with `-D warnings` and no `unsafe`: it checks every decision about local variables.

(3) An alias test mode writes, after every statement, a probe of every live binding whose type has a text (STR7). Lowering writes it in step 5 (TOOL2), after the ownership pass, because the probe needs the liveness of each binding and a printer derives nothing (TGT7). With `--ownership=off` the pass does not run, and lowering computes the liveness for the probe alone, so both builds probe the same bindings. The runner builds each case with the probe on TypeScript and Kotlin, one time with the ownership pass and one time with `--ownership=off`, and the two probe outputs must be equal. A move or an alias that is wrong changes the probe. In the ownership lab (`canoa/labs/ownership-model`), a check at each probe point that no two live bindings share a changeable object caught 12 of 12 planted alias bugs; each of the twelve also printed a wrong value, and `deno check` accepted all twelve.

(4) A run-time panic "already borrowed" in Rust output, and a Swift exclusivity failure, are bugs of the pass: every case about shared variables, lambdas and tasks must run, not only compile.

(5) Random programs compare the `--ownership=off` build with the normal build on four targets.

(6) Golden copy counts with reasons for each case (VAL9).

(7) The eight programs and the 32 counter-examples of the ownership lab are cases: the 26 counter-examples of its first part, and P2-C1 to P2-C6 of its second part. A program with an error of VAL13 is a `check` case in `tests/check/` (TEST2): C09b (X1), C16b (X4), and the call `swap2(&grid[0].count, &grid[1].total)` of P2-C1 (X1, because VAL4 cuts both places after their first index). The rest of P2-C1 and the other counter-examples are `run` cases in `tests/conformance/` (TEST1).

**Why.** An earlier form of this decision had a second oracle: a reference interpreter of the IR that copies at every store. The interpreter had no crate in TOOL3. It needed every intrinsic and every runtime rule a fifth time, and STD2 guards only four emitters. TOOL13 rejects "four test harnesses". The `--ownership=off` build of TEST1 is the same oracle on four targets, and it needs no code beside the four emitters (issue 38).
