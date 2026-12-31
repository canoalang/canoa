# TEST. Tests and speed

The chapter `../toolchain/testing.md` holds the details of this area: the conformance suite and its runner, the port of the POC corpus, the benchmarks, and CI.

C-n, A1 to A6, "issue n" and R1-n to R5-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`; the R keys are in Part 6 and the parts after it).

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
- writes **one native project for each target that holds all cases** (each case in its own name space; the entry is chosen by the first argument), except that a case with host files has a native project of its own on Rust, Swift and Kotlin, with no name space;
- builds each native project one time, and again without the cases whose native build fails;
- runs each case as one process with a timeout.

So every emitter can print a program inside a given name space with an entry name that the compiler chooses.

**The name space of a case.** Rust uses a module, Kotlin a package, TypeScript a folder. In Swift the name space of a case is a prefix (`c0042_`) that the conformance build puts on every top-level name, also on `public` names, and on the file names. Lab L5 measures this form (ROAD).

**The runtime and a failed build.** The runner builds each case with `build` and the name space of the case (`EmitOptions::namespace`). Then every file of the case stands inside the name space, and the runtime stands outside every name space. In such a build the runtime holds every part of the target, also each part with a native dependency, with the text of a test build. So each runtime file has the same bytes for every case, and the native project lists every native dependency of the runtime. A program case never sets the flag `testing`, so the text of a test build changes nothing in its run. The runner writes each runtime file one time. When two cases give two texts for one runtime file, a printer is wrong, and the run ends with exit code 2. A case's own `canoa.json` keeps what the runtime text depends on: the platforms `node` of `ts` and `jvm` of `kotlin`, and the Swift module and the Kotlin package of the root `canoa.json`. Generated code reaches a host function by a fixed name on Rust, Swift and Kotlin (FFI2). So a case with host files builds these targets in a project of its own, with no name space; on TypeScript its host files stand in the folder of the case. The runner maps each error of a native build to a case by the name space of its file. When every error maps to a case, these cases fail, and the runner builds the target again without them. An error that maps to no case, in the runtime or in the entry file, fails every case of that target.

**One file** `tests/conformance/skip.json` is the only way to turn a case off: case, target, kind (`unsupported`, with the decision that allows it, or `xfail`, with a reason and an issue), reason. An `xfail` that passes fails the run. A missing toolchain fails the run. Nothing else skips.

**Differential modes:** every case is built two more times, with `--ownership=off` (a copy at every store, VAL3) and with `--facts=conservative` (MOD7); the three outputs must be equal (G11).

`--bless` writes `expected.txt` only when all targets agree.

One case in ten uses the extension `.canoa`; one case mixes both extensions; one `check` case is CN2200.

**First cases:** the 175 programs of the POC corpus that have expected output.

- 80 keep their golden file and get no edit by hand: 18 unchanged and 62 respelled.
- 60 are rewritten by hand.
- 13 become `check` cases.
- 22 are parked with the name of the feature they wait for.

The survey found no edit in an unchanged program. Its port still applies each row of the respelling guide whose form it holds, because some rules of 0.1 came after the survey. A respelled program gets the edits of that guide only. A rewritten program gets edits by hand, because a rule of 0.1 changes the meaning of a form or removes it. It keeps its golden file, unless that rule changes its output. The chapter `../toolchain/testing.md` lists the class, the step and the rows of the guide of each program.

The corpus has no case for a trap ending, a `test` block, an `extern`, raw text, `Task.all` or the failure of a task; these are written new (ROAD, steps M1, M3 and M5).

No case depends on a point of G10; a case that needs a caught trap in a task is `unsupported` on Swift (ERR3, point 5).

**Why.** One Kotlin compiler start for each program: about 760 s for 280 programs; one start for all: about 19 s. MOD5 maps every module to the one Swift module, and a Swift module has no name space inside. Without the prefix, two cases with the same `public` name collide. One Swift module for each case gives one runtime copy for each case (TGT6) and many compiler starts (issue 23). Programs that must not compile had two homes: `check/` under `tests/conformance/`, with a file `expected.diag`, and `tests/check/`, with `//~` marks. One home stays (TEST2, issue 38). No decision of 0.1 gives a function that reads standard input, so a case has no `stdin.txt` (issue 40). The corpus has 175 programs with expected output, not "about 280" as draft 1 said (evidence for the count and the classes: `canoa-specs/survey/critique-scope-roadmap.md`, the finding on TEST1 and section 4.1). The survey sorted the programs under draft 1: 21 unchanged, 68 respelled and 51 rewritten. Two later rules remove forms that nine of them use, so these nine are rewritten. TYP5 makes a record or tuple key [next]: `e08`, `l30`, `generic-record`, `recursive-record2`, `tuples-generic` and `value-aliasing`. SYN1 gives an array no pattern and no rest: `destructure-deep`, `guards-destructure` and `destructure-rest`. All nine stay in the gate of M2, so the counts of ROAD do not change (R5-127). The runner gets the one runtime from `build` itself (R5-131). A runtime of only the parts that one case uses would differ from case to case, and a native project holds one runtime copy (TGT6). The parts without a native dependency are not enough: Rust keeps `task` and `http` in its one runtime file, Kotlin keeps `async` and `asynctest` in one file, and a test build changes the text of some parts. The whole runtime with the text of a test build does not depend on the case. The runner never calls `project_files` or another step function (TOOL2). Every build without a name space still tests the choice of the parts: the examples (TEST5), the hosts of M4 and the projects of one case. A host function has a fixed name on Rust, Swift and Kotlin (FFI2), so two cases with host files would collide in one native project. Few cases have host files, so their own projects cost little.

## TEST2 — The compiler tests and the checker gate [0.1]

Unit tests per crate with inline snapshots (`expect-test`): tokens, trees, diagnostic values, IR, and generated code for one construct at a time (never whole programs). A speed form that the two differential modes of TEST1 do not cover has a unit test against its plain form (ROAD, rule 4): a snapshot of the generated code of both forms. That the two forms give the same output is shown by the conformance suite, which runs with the fast form.

`tests/check/` holds programs that must not compile: a mark at the end of a line (`//~ CN2001`), and no other line may get a diagnostic. It is the one home of such programs (the `check` cases).

The forms of a `check` case:

- A case is one file, or a folder with several files (CN2200 needs `util.cn` next to `util.canoa`). Marks can stand in every file of the folder.
- A mark names the code and the line; the column is not compared.
- A mark can name a warning or a hint (`//~ W3`, a CN9xxx code). A case whose marks are all warnings or hints compiles.
- A mark can name an error or a warning of a target compiler (`target-text-error`, `target-text-warning`; FFI11). Such a case configures one target in the `canoa.json` of its folder, and it runs only when that target is selected. When its build has no error, the runner also checks it as `canoa check --compile` does, with the tool of that target in the suite (TEST1). The tool has the settings of TEST3 without the flags that make a warning an error, so that a mark can name a warning. The marks are compared with the diagnostics of the build and of the tool together, so a warning that no mark names still fails the case.
- A case with no mark must compile with no diagnostic. Such a case shows that a rule gives no error (VAL13; TYP9, point 6).
- A project code (CN5xxx) is marked in the `canoa.json` of the case folder, which takes comments (PRJ1). A diagnostic with no line in any file is marked on the first line of `canoa.json`.
- A CN0xxx code has no case (TOOL5).
- A row of SYN14 has one case for each of its lines, one for each of the two shapes of `ts-record-type`, and one for each further message that a line can print, such as a second template or a note for some forms. A line whose fix is safe for some forms, and not safe or absent for others, has a case for a form of each kind. Each of these cases is a folder `syntax-<key>` or `syntax-<key>-<n>`. Besides its marks, it holds the message of the diagnostic of the row with its notes, the text after each fix of that diagnostic, and the number of its safe fix (SYN14, rules 3 and 4). The runner builds it without its marks, because a fix never deletes a comment. `../language/typescript-forms.md`, section 2.8, gives the files and the steps of the runner.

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
- a test asserts that the IR after `legalize` has no form outside the row of its target (TGT7);
- a rename test applies the edits of a rename and checks again: there is no new error, and each name has the meaning that it had (TOOL7).

**Why.** Programs that must not compile had a second home in TEST1 (`check/` with `expected.diag`). One home stays: `tests/check/`, which TOOL5 also names (issue 38). The rename test comes with rename (TOOL7; issue 40). The rule "the plain form first" (ROAD, rule 4, A1) adds no test mode: the two differential modes of TEST1 stay, and a unit test covers every other speed form. The compiler does not know the type of a foreign value; only `tsc` checks its use (FFI5a, FFI11, A2). Warnings of the targets: Rust 1.100 and Swift 6.4.2 warn about unreachable code, and Kotlin 2.4.10 warns about a `when` branch that an earlier branch covers; `tsc` 7.0.2 reports neither. TypeScript makes unreachable code an error under `allowUnreachableCode: false` (TS7027), so the error is no surprise (G3) (R1-072). The gate of M3 asked for one `check` case for each row of SYN14, and a mark tests only a code and a line. A row with several lines, two shapes or several messages needs one case for each. SYN14 also tests the message, the notes, each fix and its mark "safe". The editor and `canoa fix` apply a safe fix with no question, so a line whose fix is safe for some forms only has a case for a form of each kind (R5-121). A mark names no target. So a case that a target tool checks has one target: each mark then belongs to one tool, and a host without that tool leaves the case out (R5-132).

## TEST3 — The strictest settings of each ecosystem

Every conformance case and every example is compiled with these settings (TGT1). A warning fails the run.

**TypeScript:** `strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `erasableSyntaxOnly`, `verbatimModuleSyntax`, `isolatedDeclarations`, `noImplicitOverride`, `noPropertyAccessFromIndexSignature`, `noImplicitReturns`, `noFallthroughCasesInSwitch`, `noUnusedLocals`, `noUnusedParameters`; with the oldest and the newest supported `tsc`. These are the first and the last row of the table of TOOL9 (its proposal until lab L4 ends) that have a stable release. A stable release is a version with no pre-release part (`-beta`, `-rc`, `-dev`). The suite pins each of the two to one exact stable release. The chapter `../toolchain/testing.md` names the pins, and a change of a pin is a change of that chapter. A row with no stable release is not run.

**Rust:** `#![forbid(unsafe_code)]` and `-D warnings`; with the `rust-version` of TGT3 and with current stable.

**Swift:** `-swift-version 6 -warnings-as-errors`, built two times, with and without `-default-isolation MainActor`; on Linux and on macOS.

**Kotlin:** `-language-version 2.2 -api-version 2.2 -Werror`; not `-progressive` (the compiler warns when the language version is below its own, and the warning is then an error).

**Why.** TEST3 holds from M1, and lab L4 fixes the table of TOOL9 at M5 (ROAD). So the suite needs `tsc` versions before the table is fixed. A project does not install a pre-release by default, and a pre-release can change before its stable release. On 2026-12-13 npm had the stable releases 6.0.3 and 7.0.2, and 7.1 only as `7.1.0-beta` and `7.1.1-rc`; its tag `latest` was 7.0.2 (R5-133).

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
- the matrix product of `../language/numbers-and-text.md`, section 3.3.7 (160 × 160 `float` values with `int` indices): 2.0 on Rust, Swift and TypeScript and 4.0 on Kotlin (from the number lab, with the index rule of NUM1 against hand-written code with the native index type: 0.91 on Rust, 1.0 on Swift and Node, 1.35 on Bun and 3.7 on Kotlin; lab L8 can change them);
- a map cache (get, set, word count): 1.5;
- a text scan (a 50 kB text cut into fields): 1.5;
- module state (a counter and a list read by three functions): 1.2 on TypeScript and Kotlin and 1.5 on Rust and Swift (C-8, TGT3; C-18, TGT4);
- a derived list (`filter`, then a reducer): 1.5;
- a tree walk that stores only leaves: 1.5 (the guard of VAL5).

A lab (ROAD) can change a start value one time, in writing. After that a miss fails CI.

**Measured and recorded, with no budget in 0.1:** a reducer with a history (it needs the immutable record types of VAL11, C-10); a cache hit that returns a part of state, and a view model built from parts of state (they need the wider views of VAL11, C-9).

**Gates:** the reducer forms, `recount`, the state machine, the numeric loop with `int` and with `float`, the matrix product, the map cache, the derived list and the tree walk at M2; the numeric loop with `i32` and with `i64` at M3, where the fixed-width types land; rendering, JSON, the text scan and module state at M5.

Benchmarks are built with `--release` and the release flags of TGT6.

**The benchmark of each fast form** (ROAD, rule 4): the proof and the index rule of NUM1, the numeric loop and the matrix product; the builder and the append form of STR4, rendering; the chain node of STD1, the derived list; the primitive list of TGT5, the numeric loop and the map cache on Kotlin; `inline` of TGT5, the derived list on Kotlin; moves and aliases (VAL3), the reducer forms, `recount` and the state machine.

**The compiler has budgets too**, on a generated project of 100,000 lines in 500 modules, with 8 cores:

- a cold `canoa check`: 0.5 s, for steps 1 to 3 (TOOL2);
- a cold `canoa build` of one target: 1 s;
- from an edit of one function body in a file of 2,000 lines to the diagnostics of that file: 50 ms;
- the facts step: 10 ms;
- peak memory: 500 MB;
- one `transform` of the service: set from the first measurement, at M5, when the service comes (TOOL10).

The stages that plain `canoa check` runs after steps 1 to 3 (TOOL2) are not in the 0.5 s.

The 50 ms is the one number for the path from an edit to the diagnostics. TOOL7 and the gate of M4 (ROAD) cite it.

A **linear-time contract:** for each of the four hard inputs of `../toolchain/testing.md` (many reads of a `let` in a loop, deep nesting, nested calls, a long chain of operators), the time grows at most as the size. The size of an input is the number of its significant tokens (`../language/grammar.md`, section 1.1). The time `T(s)` of a build at the size `s` is the best of five runs of `Snapshot::build` from a new workspace, on the machine of the benchmarks. The contract holds for the build with `Goal::Check` and for the build with `Goal::Emit` of each target, each on its own. For two next sizes `s1 < s2` of a series, `T(s2) / T(s1)` is at most `(s2 / s1) × 1.10`. The factor 1.10 allows the noise of a timer. So twice the size may take at most 2.2 times the time, and a step whose work grows with the square of the size, about 4 times, fails. The reads of a `let` grow in number. Each of the other three inputs grows in two ways: in depth (for a chain, in length), up to the bound of TOOL6 (256 levels), and in the number of such constructs side by side, so that a run is long enough to time. A deeper input is a syntax error (TOOL6). The contract is a gate of M2 (ROAD).

CI fails on a loss of 10%. The same benchmark runs the static musl build against a glibc build with all cores; if musl loses more than 10%, the `linux-*` packages become glibc builds and two `linux-*-musl` packages are added.

**Why.** A run of `tsc` does not fit in 0.5 s, and plain `canoa check` runs two more stages after steps 1 to 3 (TOOL2). So the budget of the cold check counts steps 1 to 3 only (issue 7). The path from an edit to the diagnostics had three numbers: 20 ms in TOOL7, 50 ms here, and 100 ms in the gate of M4. One number stays (issue 37). The file of 2,000 lines is the condition that draft 2 gave in TOOL7; the generated project has 200 lines in a module on average, so the condition is written here. The labs that are not done run inside the step that needs them (ROAD, A3), so a start value can change when its lab ends, not only at M0. The four hard inputs come from the survey of the POC: its checker was quadratic or exponential on inputs of these kinds (evidence: `canoa-specs/survey/poc-impl-checker.md`, section 18.3). Growth in number alone cannot find work that grows with the square of the depth. The POC walked the whole call subtree for each call, and it checked the arguments of an overloaded call again at each level. So deep nesting, nested calls and the chain of operators also grow in depth, up to the bound of TOOL6 (R2-038). The contract had no unit of size, no measure of time and no room for noise (R5-129). Trivia cost almost nothing, so the size counts significant tokens. The factor 1.10 still finds the fault of the POC at each doubling: nested calls took 20, 56 and 228 ms for 200, 400 and 800 levels, ratios 2.8 and 4.1. The depth series also rejects a liveness solve in rounds, whose cost grows with the loop depth; VAL3 names the worklist that avoids it. The derived list and the tree walk had start values and no gate. Both are gates of M2. The chain nodes of STD1, whose benchmark is the derived list, land in M2 with the ownership pass. The tree walk guards VAL5, which lab L6 settles at the start of M2, while the rule can still change before the syntax is frozen. The matrix product is the benchmark of the index rule (R1-044) and had no start value. On the JVM the index rule gains nothing: 64-bit index arithmetic alone takes 2.2 times as long as 32-bit `Int` code (3,548 µs against 1,633 µs), and with the index rule the product takes 6,014 µs. So its start value is 4.0 on Kotlin, and 2.0 elsewhere, as for the numeric loop with `int`. The numeric loop with `i32` and `i64` is a gate of M3, because the fixed-width types land in M3. Each benchmark reads its size with `int.parse`, so `int.parse` lands in M2 (R5-130).

## TEST5 — The examples

`examples/` is one workspace. CI builds, runs and tests it on every change.

- `shared/`: a library package for four targets (types, validation, JSON, the building of requests and the reading of responses), with Canoa tests.
- `web/`: a Vite app. It uses `shared` as a source dependency, and it uses `http.fetch`. It uses the DOM through `ts:global` and one npm library through foreign values (FFI5a); the project's `tsc` checks these uses (FFI11). One small `extern` module stays in it to show that form. One TypeScript file imports a Canoa module (FFI8).
- `api/`: a Cargo project; the endpoints and one server-rendered page are Canoa code on `http.serve`; `src/main.rs` is a hand-written entry of a few lines that calls `cn_main`. Its server-rendered page and one of its JSON endpoints answer the requests of the load test of lab L3 with the status and the body of the hand-written handler of the lab, so that the load test of M5 compares the same work (ROAD).
- `swift/`: a Swift package with a library target, a command-line target and a test target; built on Linux and on macOS.
- `kotlin/`: a Gradle project with a JVM application and tests; an Android module with one Compose screen is built, not run.
- `hosts/`: four small host projects (Vite, Cargo, SwiftPM, Gradle). Each has a `canoa.json` that lists `shared` as a dependency (PRJ4). Each builds from a fresh clone with `npm install` and then the build of its ecosystem: `npm run build` in the Vite host, which runs `canoa build` and then `vite build`; `cargo build`; `swift build`; `./gradlew build`. This is in the gate of M4 (ROAD). The Vite host uses files on disk, also after M5 (FFI8): its `canoa.json` sets `"out": "."` in `targets.ts`, and its TypeScript file imports `./todo.cn.ts`. The Vite plugin comes in M5 (TOOL10), and `web/` uses it.

In `swift/` and `kotlin/` the user interface, the entry point and the HTTP call (a host-form `extern async fn`, FFI2) are hand-written native files; Canoa holds the model, the logic, the rendering of text and the tests.

Every example has Canoa tests and hand-written native tests. The host projects of `hosts/` are the exception: they only build. `canoa test` in `shared/` runs on four targets and compares. One contract test starts `api/` and calls it from each client target; the outputs are equal byte for byte.

The shape of the Swift and Kotlin examples is an owner question (O9).

**Why.** Foreign TypeScript values are in 0.1 (FFI5a; C-5, A2): the owner asked for TypeScript libraries with types and suggestions. So `web/` uses the DOM and the npm library in that way, and it keeps one `extern` module to show the other form. `shared/` is a library package with no native manifest (PRJ4), so a native build tool cannot build it alone. The host projects give the gate of M4 a project to build in each ecosystem (issue 37). The Vite plugin and the service come in M5, so the Vite host of the gate of M4 builds with files on disk. It keeps them after M5: the gate keeps its commands, and `web/` covers the plugin (R5-125).

## TEST6 — The hosts of CI

- Linux x64 runs everything: the compiler tests, the conformance suite on four targets, the examples, the benchmarks.
- macOS arm64 runs the compiler tests, the conformance suite on four targets with the Apple SDK, and the Swift example. The example runs on a change of `examples/` and by hand. The rest runs once a day, on a change of the Swift emitter, and by hand, but not on every push. When GitHub has no free machine, that run ends as cancelled with a warning; a run by hand fails.
- Windows x64 runs the compiler tests and the conformance suite for TypeScript and Rust.

A missing toolchain fails the job.

The Kotlin suite runs on the JVM; the Android module of the example is built on Linux. When the Kotlin runtime has a routine that only a build for the platform `android` uses (NUM5), the Kotlin suite also runs on the JVM with that routine forced.

A release publishes nothing unless these jobs are green on its commit: the jobs of the three hosts (a cancelled macOS run is not green), a smoke job for each platform package of its stage (TOOL9), and the install test (`../toolchain/npm-and-vite.md`, section 4.4). A smoke job runs on a machine that runs the executable of its platform: `canoa --version`, `canoa new` with the template `library` and `canoa check` pass there. `linux-x64`, `darwin-arm64` and `win32-x64` have their smoke jobs on their hosts. The other three platforms have no host: `linux-arm64` has its smoke job on a Linux arm64 runner, `win32-arm64` on a Windows arm64 runner, and `darwin-x64` on the macOS arm64 runner through Rosetta 2. A `-musl` package of TEST4 has its smoke job in an Alpine Linux container. The install test installs `canoa` with npm and runs `canoa new` and `canoa check` on the machine of each platform package of the stage, as the gate of M6 asks. A red smoke job stops the whole release, so a release never leaves out a platform package of its stage.

**Why.** The POC never ran on macOS; the trap signal and the Foundation library differ between Linux and macOS. But Linux runs the Swift suite too. In 37 runs on `main` from 24 to 28 December 2026, macOS failed 5 times and never for a reason of macOS alone, and 18 runs got no machine at the first attempt. So a push does not wait for it. A routine of the runtime that only Android uses would otherwise run in no job: the JVM of CI never takes it, and no job runs Android (ruling R1-054). TOOL9 has six platform packages and the gate of M6 checks each published one, but only three platforms have a host. So each platform package has a smoke job and an install test on a machine that runs its executable. A red smoke job stops the whole release: a release without one of the packages would break `npm install canoa` on that platform, also for a project that the release before served (R5-124).

## TEST7 — Tests of the ownership pass

(1) The `--ownership=off` build is the oracle of the ownership pass (TEST1): it copies at every store, and every conformance case must give the same output with it and with the normal build. There is no interpreter of the IR.

(2) `rustc` must accept the Rust output with `-D warnings` and no `unsafe`: it checks every decision about local variables.

(3) An alias test mode writes, after every statement, a probe of every live binding whose type has a text (STR7). Lowering writes it in step 5 (TOOL2), after the ownership pass, because the probe needs the liveness of each binding and a printer derives nothing (TGT7). With `--ownership=off` the pass does not run, and lowering computes the liveness for the probe alone, so both builds probe the same bindings. A binding has no probe while a part of its value that the code stores has no later use: that part can belong to its new owner. The runner builds each case with the probe on TypeScript and Kotlin, one time with the ownership pass and one time with `--ownership=off`, and the two probe outputs must be equal. A move or an alias that is wrong changes the probe. In the ownership lab (`canoa/labs/ownership-model`), a check at each probe point that no two live bindings share a changeable object caught 12 of 12 planted alias bugs; each of the twelve also printed a wrong value, and `deno check` accepted all twelve.

(4) A run-time panic "already borrowed" in Rust output, and a Swift exclusivity failure, are bugs of the pass: every case about shared variables, lambdas and tasks must run, not only compile.

(5) Random programs compare the `--ownership=off` build with the normal build on four targets.

(6) Golden copy counts with reasons for each case (VAL9).

(7) The eight programs and the 32 counter-examples of the ownership lab are cases: the 26 counter-examples of its first part, and P2-C1 to P2-C6 of its second part. A program with an error of VAL13 is a `check` case in `tests/check/` (TEST2): C09b (X1), C16b (X4), and the call `swap2(&grid[0].count, &grid[1].total)` of P2-C1 (X1, because VAL4 cuts both places after their first index). The rest of P2-C1 and the other counter-examples are `run` cases in `tests/conformance/` (TEST1).

**Why.** An earlier form of this decision had a second oracle: a reference interpreter of the IR that copies at every store. The interpreter had no crate in TOOL3. It needed every intrinsic and every runtime rule a fifth time, and STD2 guards only four emitters. TOOL13 rejects "four test harnesses". The `--ownership=off` build of TEST1 is the same oracle on four targets, and it needs no code beside the four emitters (issue 38).
