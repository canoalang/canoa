# Implementation status

## Candidate for 0.1 (2026-12-27)

**Canoa is pre-alpha.** It is at an early stage of development, and not ready for testing yet.

`cargo install --path crates/canoa_cli --locked` installs the compiler from this repository, and
[the course](website/learn/README.md) teaches the language in 34 chapters. This section is no sign-off and no
release. `tests/gates/met.txt` stays empty, because every gate of M2 to M6 has an open item. The sections below this
one are older, and this one replaces what they say about the same item.

**What was checked.** Host: Linux x64, Rust stable, Node 26.14, Swift 6.4.2, Java 25, Kotlin 2.4.21 (Gradle 9.9.1). Each script takes
the path of a release build of `canoa`.

| Item | Command | Result |
| --- | --- | --- |
| Unit and property tests | `cargo test --workspace --no-fail-fast` | 1,453 passed, 23 ignored. One of them checks for `target` as an ordinary folder and ran again with one, and one measures time and ran again alone. One test of `canoa_host` had no free file watch on this computer (below) |
| Lints and format | `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| Check cases | `canoa_conformance --case check` | 727 passed |
| Run cases on four targets | `canoa_conformance --case conformance/run --mode <mode>`, for `normal`, `ownership-off`, `facts-conservative`, `probe` and `probe-off` | 847 passed in each mode (the two probe modes run on TypeScript and Kotlin only), 0 failed, 3 skipped on Swift (two with names that Swift cannot hold, MOD5, and one that reads the state after a trap, ERR3) |
| Diagnostic codes | `ci/diagnostic-coverage.py --results <json>`, `ci/test_error_examples.py` | no code of 0.1 lacks a case or a page; 402 examples in 201 pages |
| The course and the guides | `ci/test_guides.py --target ts --target rust --target swift --target kotlin` | 686 blocks checked, 494 programs run on four targets, 142 shell sessions |
| Command line, services, editor | the scripts of the Linux CI job | all pass (see the file watches below); the seven tests of `editors/tests` pass too, with VS Code, Zed, tree-sitter 0.27.2 and the TextMate module. No CI job runs these seven |
| Example projects | `ci/examples.sh` | 11 of 11; the TypeScript, Swift and Kotlin clients each give 27 replies equal to `examples/shared/contract.txt` |
| `canoa install`, `add` and `remove` (TOOL14) | `ci/test_install.py` | 17 cases with a registry on this computer. By hand, with the public registry: npm 12, bun 1.5 and pnpm 11.24 accept the lockfiles of four projects (small, Vite, React, Nest) after `canoa` added and removed packages |
| npm packages, six platforms | `.github/workflows/packages.yml` ([run 51044588271](https://github.com/canoalang/canoa/actions/runs/51044588271)) | on Linux, macOS and Windows, x64 and arm64, npm chooses the package of the machine from a local registry; `npm create canoa` and `canoa check` pass; a missing package and a wrong version stop with status 2 |
| The four targets on Linux, macOS and Windows, and WebAssembly | `.github/workflows/ci.yml` ([run 52100595770](https://github.com/canoalang/canoa/actions/runs/52100595770), commit `f702225`) | all jobs pass |
| The Swift example and an app on macOS | `.github/workflows/xcode.yml` ([run 51516833464](https://github.com/canoalang/canoa/actions/runs/51516833464), commit `1fda50d`) | Xcode 27.2 builds the app of `canoa new --ios`, also after a change of a body, of a signature and of the package |
| Speed and memory | the five commands of [RESULTS.md](benchmarks/RESULTS.md) | 84 of 85 ratios inside their limits on the Linux computer (2026-12-26) and 78 of 85 on a Mac (2026-12-31), every limit of the compiler, L3 inside 1.2, the load test up to 1.26; no gate evidence |

**The file watches.** Another program held all file watches of the computer during the last run. So one test of `canoa_host`
and the scripts `test_watch.py`, `test_packages.py` and `test_typescript_cli.py` could not finish here on the last commit. They
passed in the CI of `f702225`. The changes after it do not touch the watch code.

**What is not done, and who can do it.** The numbers are the task cards of
[TASKS.md](docs/implementation/TASKS.md); 60 of 67 are closed.

| Open item | Cards | Needs |
| --- | --- | --- |
| `render` on Kotlin takes 1.27 times the time and 1.33 times the memory of the reference on the Linux computer of 2026-12-26, and 0.87 and 1.04 times on a Mac; the limit is 1.1 ([RESULTS.md](benchmarks/RESULTS.md)) | M5-11 | the owner: accept, or work on the runtime |
| 6 or 7 of the 35 series of the linear-time contract miss 1.10, the highest with 1.25 | M2-16, and M6-06 for the gate of M2 | the owner (O25). The 1.25 is the allocator, not the compiler (testing 12.7) |
| On a Mac, `derived-list` on Rust takes 1.67 times the time of the reference (limit 1.5), and `state-machine` on Kotlin 1.35 times (limit 1.1) ([RESULTS.md](benchmarks/RESULTS.md)) | M5-11 | work on the generated code |
| The load test, which pins no cores, gives up to 1.26 against 1.2 | M5-11 | a run on a machine that the gate accepts |
| `numeric-loop-int`, `matmul`, the `i32` and `i64` loops and L3 are inside their limits here, on a host that the gate does not accept | M2-17, M3-01, M5-01 | a quiet run with the governor `performance` (testing 12.4) |
| The Swift form of `text-scan` | M5-11 | the owner (C19) |
| The npm names, signing and the publication ([the runbook](docs/release.md)) | M6-07 | the owner (O1) |
| The gates and the release | M6-06, M6-07 | every row above, then the owner. The tests of a public install need a publication |

**Rollback.** Nothing is published, so a rollback is a checkout of an earlier commit and `cargo install` again. The
output of an older compiler is replaced by its next `canoa build`. After a publication, the repair of a
version is a new version with the exact pins of `spec/toolchain/npm-and-vite.md`, section 3.3.

**Known limits.** They follow the specification or cost only time, with one exception, which can give a
wrong result: the lambda in a record literal argument, below:

- `canoa install` knows no workspaces and no dependencies from a folder, from git or from an address. With `overrides`,
  `resolutions` or a catalog it installs what the lockfile says and refuses a change (TOOL14). When packages need each
  other in a circle with several versions, npm writes a link into `package-lock.json`, which the command refuses, and in
  a project of pnpm a peer dependency in such a circle can get another version than pnpm gives it.
- A rename in the editor changes the Canoa files only (editors-and-lsp 3.10). It refuses a name that target text holds
  and a name of a dependency package, and it does not change hand-written TypeScript, Rust, Swift or Kotlin files that
  use the name.
- The compiler has no "not supported yet" report: CN2699 is gone, and an ordinary code refuses each form outside 0.1.
  These forms have the stage [next] in the decisions:

  | Form | Code | Decision |
  |---|---|---|
  | a `fn` inside a function | CN2341 | SYN19 |
  | `defer` | CN1101 | SYN18 |
  | `interface`; `impl Interface for Type` | CN1507; CN1123 | TYP7 |
  | `class` | CN1506 | FFI7 |
  | `readonly` | CN1508 | VAL11 |
  | a record, tuple, array, optional or enum with payload as a key of a `Map` or an element of a `Set` | CN2501 | TYP5 |
  | `Task.race` | CN2007 | ASY4 |
  | `Math.sinh` and the seven functions listed with it | CN2007 | NUM2 |
  | `s.scanner()` | CN2007 | STR2 |
  | `Math.random`; a regular expression literal | CN2007; CN1546 | STD1, STD4 |
  | `std:fs`, `std:regex`, `std:random`, `std:bytes`, `std:crypto`, `std:async`, `std:io` | CN2201 | STD4 |
  | `http.fetch` outside TypeScript, `http.serve` outside Rust | CN4402 | STD4 |
  | a `Json` constraint on a `public` function or an `extern fn` | CN4015 | CD-interop-49 |

- On Kotlin, a local `string` that a loop appends to and the code reads before the last append is built again at each
  append, as in hand-written Kotlin, so such a loop takes time in proportion to the square of the text. A string that is
  only appended to and then read has a builder; a `TextWriter` is linear in each case (numbers-and-text 11.2,
  CD-numtext-37).
- `canoa check` accepts a function that calls itself on every path, such as `fn v(): int { return 1 + v() }`. rustc and
  swiftc warn about it at the Canoa source (CN4602), and a native project that makes warnings errors does not build it
  (diagnostics 7.10).
- A function over a type parameter has two uses that Rust cannot convert. They are the error CN2505 in code that exists
  for Rust (rust.md 4.1, CD-rust-28).
- The JVM has a limit of 64 KB for one method. The compiler splits large bodies on Kotlin, and refuses the forms that it
  cannot split with CN4601.
- A lambda gives no type to a type parameter that is the whole type of its parameter, by the rule of types 6.4: `id(() => k)`
  with `fn id<T>(value: T): T` needs the type argument or an expected type (CN2308).
- After a test of a variable, `canoa check` can take time that grows with the square of the depth of generic calls
  nested through lambdas, such as `use(k, (v) => use(k, (w) => k))` with `fn use<T>(x: T, f: (v: T) => T): T`:
  20 functions of depth 20 take 0.1 s.
- The check that finds arms that are never reached compares each arm of a `match` with the arms before it, so its time
  grows with the square of the number of arms: 0.15 s for 4,000 arms with a number each, 2.2 s for 16,000.
- A lambda in a record literal that is an argument of a generic call gets the type that the call found, for its whole body:
  with `type Rule<T> = { f: () => T }` and `fn apply<T>(rule: Rule<T>): T`, `apply({ f: () => m ?? 0.5 })` with `m: int?`
  is `type-mismatch`. **A sum of `int` values beside a `float` is a sum of `float` values there: a sum that overflows
  `int` gives a number that is not exact, and no trap.** Types 6.4 does not say how such a record gives its type
  arguments, so the text comes first.
- Swift 6.2 is the oldest version that the documents name, and no job runs it: CI and this check use a newer one.

## Local M2 work (2026-12-20)

Uncommitted local work on top of `6a82859`; nothing here is a sign-off, and `tests/gates/met.txt` stays empty.

- **Ownership.** The ownership pass of values-and-ownership section 9 runs in every build. Every run case
  outside the area `tests` has a blessed `copies.txt` (592 cases), and the runner requires it. The eight lab
  programs of section 12 give the copies of their tables: program 8 gives five since conflict C12 adopted (a), a
  Rust guard for an alias of a top-level `let` that ends after the statement of its last use (rust.md 7.5, rule 6).
- **Probes and random programs.** The modes `probe` and `probe-off` pass on TypeScript and Kotlin for every run
  case, an ordinary build holds no probe, and `--self-test` shows that an illegal alias changes the probe lines.
  The 200 seeds of `tests/random/seeds.txt` pass in two modes.
- **Lambdas and chains.** A lambda bound to a name is a lambda value (VAL7). Chain nodes (STD1) fuse `filter`,
  `map` and `flatMap` into the loop of `length`, `count`, `some`, `every`, `find`, `reduce` or a collecting
  step; the ends `join`, `includes` and a `for` over a chain keep one loop per step.
- **Rust reference counts.** The generated Rust of every run case in three modes holds an `Rc` only in the forms
  of TGT3 and no `Arc`.
- **Payload moves.** A store from a pattern binding moves when the subject is a temporary or an owner local
  that nothing reads afterwards (values-and-ownership 4.8 and 9.9). Program 7 with the take-over line
  (`run/ownership/07-state-machine-take`) has the nine copies of section 12.7, and the benchmark `state-machine`
  starts `step` with the take-over line that lab L6 chose.
- **Smaller gaps closed.** A new `Map` or `Set` entry tests the size limit 2^31 - 1 on TypeScript, Rust and
  Swift (TYP5; typescript.md 7.12). `spawn` in the body of a direct lambda of a top-level initializer is
  CN3010, and in the body of a lambda value it is not (VAL8; `check/initializer-spawn-lambda.cn`).
- **Rust state reads.** A part of a top-level `let` held in a cell is read through the borrow of the cell in a
  statement that runs no user code, no function value and no wait (rust.md 7.5, rule 2): `store.items.length`
  no longer copies the whole `store` (`canoa_project` test `state_borrow`). A statement that calls user code
  keeps the copy of rule 1.
- **Extern results.** The `Result<T, Error>` of an `extern fn` may hold a function value: the `Ok` gets the
  wrapper of interop 9.4, so a result out of range in that function traps (`run/ffi/extern-function-result`).
- **C-12 and C-13** are measured in [labs/decided-forms](labs/decided-forms/README.md); both forms stay.
- **Conflict C15 adopted ((c)).** A Kotlin list class stands only at the top of a place (kotlin.md 15.4, TGT5);
  `primitive_lists` is on, with the eleven list classes for locals, parameters, fields, top-level names, results and
  the generic list factory (`run/types/arrays-primitive-types`).
- **Conflict C14.** derived-list misses its budget on every runtime because ir 10.2.10 refuses a chain node
  when two lambdas may trap, and every `int` operation counts as one that may; the note proposes treating
  lambdas that can only overflow as one. It waits for the language lead.
- **Conflict C13 adopted ((a)).** A generic record or enum with an unused (phantom) type parameter compiles on
  four targets: Rust gives it the field `cn_marker: PhantomData<fn() -> T>` and writes its impls without that
  bound (rust.md 5.1 points 5 and 6, 5.2, CD-rust-27); Swift, TypeScript and Kotlin say it in the type head.
- **Checks.** The run area passes on four targets in five modes (604 passed, 2 skipped, 0 failed; in one full run
  `async/extern-host` gave a null probe note on Kotlin under load and passed in two runs after it), the check
  area (675 passed; 346 diagnostic codes verified by passing check cases, none missing), the workspace unit
  tests (1,133 passed, 22 ignored), clippy with `-D warnings`, `cargo fmt --check`, `ci/test_lsp.py` and
  `ci/test_packages.py` pass (2026-12-21). The hosted workflow M1 passes on Linux, macOS, Windows and `core-wasm`
  at `e89d5d1`, and the nightly random programs pass in all five shards. On this host the file-watch tests (`canoa_host` watch, the watch part of
  `ci/test_packages.py`) pass only when the user's inotify watches are free: another program held about 1.03 million
  of the 1,048,576 allowed, and `Watch::new` then fails with "OS file watch limit reached".
- **Local benchmarks (not gate evidence; [RESULTS.md](benchmarks/RESULTS.md) holds the last run).** On this 20-core `powersave` machine the ten M2 workloads ran once
  through `canoa_conformance --bench`. With the payload moves, `state-machine` went from 3.9/25.4/536.6/135.3/8.9
  times the hand-written time (Node/Bun/Rust/Swift/Kotlin) to 0.83/1.32/0.93/2.0/0.91. Still above budget here,
  with the cause found so far:
  - `reducer-immutable` on Rust (2.7 times): `map` collected into a new `Vec` by `push`. Rust now prints the
    consuming form of rust.md section 9 (`xs.into_iter().map(...).collect()`), which reuses the buffer; at
    n = 5000 the generated program takes 0.09 s, the reference 0.11 s, the old form 0.31 s (not rerun
    through `--bench`).
  - `derived-list` now fuses its `filter` and `reduce` into one loop (conflict C14 adopted (a)): 0.75 to 1.13
    times the reference here, against 1.7 to 2.8 before.
  - Every user `xs.push(v)` used to build a one-element list in a temporary and append it, on all four
    targets. Lowering now passes the values as a list literal, as `@array.push(&xs, v)` of ir.md 10.2, and
    the printers write one push (`cn_rt::push`, `cnPush`, `.add`, `.push`). `tree-leaves` at n = 1,000,000
    on Swift went from 0.32 s to 0.22 s against 0.15 s for the reference (scratch timing, not `--bench`).
  - `state-machine` on Swift (1.52 times after C22, budget 1.1): the payload is read through accessors after
    `if` tests.
  - smaller misses on `reducer-in-place` (Swift 1.23 after C22; Node 1.15 against 1.1, the specified range
    tests of `int`) and `tree-leaves` (Kotlin 1.57 against 1.5, not studied).
- **Conflict C19 adopted ((a)) on Rust.** A `split` whose list is only iterated, indexed and measured gives
  `&str` parts (rust.md row 131, CD-rust-26): text-scan on Rust 1.39 here (budget 1.5). On Swift the `Substring`
  parts of (a) measured slower (13.0 against 11.0), so Swift keeps the `[String]`, now built by one scan
  (`cnSplitParts`): 8.54 here, still over the budget; the Swift form is a question to the owner. `render` (the
  builder): Bun 2.23 and Kotlin 1.25 times, over budget here; Node, Rust and Swift inside.
- **Incremental work is counted.** Each memo counts the values it makes and the kept values it gives
  (`Snapshot::memo_counts`, `Snapshot::facts_counts`); the `recompute` test checks the rows of architecture 12.5,
  a dependency edit included. A second build of a root and its shared package writes nothing
  (`ci/test_packages.py`). `ci/test_packages.py` and `ci/test_lsp.py` now run in the Linux CI job.
- **A map listing copies what it keeps.** `rows.values()`, `keys()`, `entries()` and set `values()` with the
  receiver used later now copy each owned part on TypeScript and Kotlin as on Rust and Swift (rule **Stores**,
  values-and-ownership 7.7); a loop or `forEach` over a map records no copy (M2-12).
- **One lookup for a map update.** `m.set(k, E[m.get(k)])` with one key now finds the key once on Rust
  (`m.entry(&k)`, rust.md row 193) and Swift (`m.cnSetWith(k) { ... }`, swift.md 7.6, CD-swift-29), as TGT3
  asks; an update whose value reads the map again keeps the read and the write apart. map-cache on Swift went
  from 2.21 to 1.99 times the reference here; the rest is mostly the writer of the key templates (M2-12).
- **Conflict C22 adopted ((a) and (d)).** A Swift template value whose holes are all `string` and `int` is
  string interpolation (row 18, CD-ir-47; swift.md 7.7), and `cnStrEq` answers `true` at once for two values with
  the same representation. Swift here: map-cache 1.22 (budget 1.5), reducer-in-place 1.23 and state-machine 1.52
  (budget 1.1). tree-leaves passes on Node, Bun, Rust and Swift here, Kotlin 1.57 against 1.5.
- **Conflict C21 adopted (b).** numeric-loop-float bounds `n` with a branch that ends in `trap` and counts with
  a range loop, so Kotlin gets the `Int` counter of CD-numtext-14: 0.99 times the reference here, against 2.17
  with the `while` counter. Recount on Kotlin is inside its budget here (1.45 against 1.5).
- **Conflict C20 adopted ((a) with (b)).** The Vite plugin holds the service for each dev server from
  `configResolved` to `closeServer` (Vite 8.3 or later) and releases it before `config` throws, so inline plugins
  keep one service across a restart and a failed restart still sends `shutdown` on close (npm-and-vite 5.7, 6.2).
- **Editor features follow editors-and-lsp 3.** Completion rows 1 to 11 with their groups, order by the expected
  type, item fields and resolve; hover of `impl` methods and type parameters; definition as a list of locations; signature help with no
  `)`; symbol ranges from the doc comment; heads from the source text. 49 in-memory scenes and the stdio test pin
  them. The hover of a non-public `extern fn` or `extern type` shows its native lines (inline head, host head
  or alias, interop 10.2 rule 6). Recorded entries under `#if` carry the mark `[if <condition>]` on the four targets (M4-04).
- **M3 audit.** Eight of the nine M3 gate items hold here with 0 xfail; the budget item needs `canoa-bench`. No
  syntax freeze is claimed while the open items of `survey/audit-m3-core.md` (in canoa-specs) remain.
- **Lab L9 on the Android floor (M6-01).** On Android 14 (API 34) every table of NUM5, NUM6 and STR3 is the table
  of the JVM, byte for byte, through the runtime written for the platform `android`. The `Double.toString` of
  Android 14 does not give the shortest digits, so `CN_ANDROID` makes a build for Android take the exact routine
  (kotlin.md 12.6); the start test for the JVM can no longer be folded by kotlinc (`labs/android-text`).
- **Editors and guides (M6-04).** Both grammars read a target attribute as opaque text; the VS Code extension host
  and a recorded Zed session pass (.cn and .canoa, diagnostics, completion in VS Code, formatting). `website/guide`
  holds the quick start, the language, the TypeScript differences, the costs and the native boundary, checked by
  `ci/test_guides.py` on the four targets.
- **Still open for the M2 gate.** The benchmarks, with `numeric-loop-int` for L8 (O21), and the facts step, which
  count only on the fixed machine `canoa-bench`.
- **Boundary errors (conflicts C16 and C17 adopted).** A `Json` constraint of a `public` function or an
  `extern fn` is the error CN4015 `boundary-json-constraint` in 0.1 (the JSON items of a `public` type for native
  callers are [next]), and an `&` parameter of function type there is CN4014 `boundary-amp-function` (interop
  10.1, rules 12 and 13). A converting `try` whose error type is a type parameter is CN2625 `try-generic-error`,
  with a fix that inserts `.mapErr` (ERR1; conflict C18). An `extern fn` in an `impl` is CN4016 `extern-in-impl` (O16), and a
  generic type or function that grows inside itself is CN2132 `growing-type-arguments` (O15). A non-public `extern type` of another
  module now crosses a `public` signature: Swift prints its native text there with the Swift imports of its
  module (`run/ffi/public-extern-other-module`).

## Current local tooling audit (2026-12-17)

The sections below preserve historical milestone evidence. The current local
[production audit](docs/implementation/production-audit.md) supersedes their
old feature and test counts. The current compiler includes records, arrays, optionals, raw/payload enums,
generic functions, records and enums, generic Display, distinct character values,
typed pure local lambdas, private scalar module variables
and scalar public native functions. Recorded APIs and `sync`
share native signature generation with editor hovers. `canoa run` now builds and
executes a native scratch host on each target, with program arguments and status.
Synchronous `canoa test` runs private test blocks with assertion continuation,
trap restarts, shared state within a process, exact cross-target comparisons and
JSON results. `canoa new` generates all six canonical templates offline; Swift,
Kotlin and library starters pass their native tests. Swift/Kotlin host build,
test, release entries and Unicode arguments pass in both source extensions.
Web/API template language gates, async tests and the wider release work remain.

Canonical Result supports synchronous same-error propagation, void success, and `Result.ok()`/`Result.err()` across all four targets in all three checking modes.
Opaque Error construction, read-only properties, equality/display, and closed
primitive or aggregate error conversion pass strict native probes on all four
targets. Generic error conversion, `Result.map`/`mapErr`, callbacks and native/JSON boundaries remain gated.
Rust borrowed-string argument and escaping getter materialization retain documented linear costs, and full production qualification remains open
in the audit. Also added the C11 `import-alias-shadow` regression (passing TS/Rust/Kotlin, Swift skipped under `MOD5`), fixed Kotlin single-overload linear indexing (`cnIdx`), and fixed Rust `generic_argument` plain tuple/shape view borrowing (`enum-values` passing all 3 modes).
Upstream `kotlinc 2.4.10` exhibits exponential `O(2^depth)` K2 `AbstractTypeChecker` type-check time on nested mutable containers. `conformance/run/types/generic-display-depth` therefore nests `16` layers, which runs on all four targets; a unit test of `canoa_lower` keeps the check of `32` layers in Canoa itself.

Semantic editor tooling is now implemented in `canoa_ide` and `canoa_lsp`, exposed
through `canoa lsp` and `canoa lsp --stdio`. VS Code and Zed packages now launch
the server; suggestions use compiler types and unsaved buffers. See
[the editor guide](editors/README.md) for installation and verification details.
Full LSP/editor milestone acceptance remains open.

Twelve [runnable example projects](examples/README.md) execute across all four native targets. The [local npm launcher](npm/README.md) passes offline tarball
installation and failure-path checks. It provides Vite/Bun clients for the build
service and remains private; six-platform release distribution is outstanding.

One hundred eighteen diagnostic pages include 236 executable bad/corrected examples,
checked by `python3 -B ci/test_error_examples.py target/release/canoa`.
Documented codes now total 243 pages, and 241 of 346 required codes have passing diagnostic cases;
105 cases and 103 pages remain open for unimplemented M2–M5 features.
No new Canoa milestone is marked met (`M2-09` stays met in `canoa`; `CRM-01` pre-migration capture is now complete in `canoa-crm`).

M1 baseline audited at revision `4c36a1d17007f0713644e14d495a44f356f9f057`.

## R5 specification

Complete: all 47 chapter batches and 27 index items are applied. The index matches
920 chapter decisions in 20 chapter tables. The link check has only the two known
false positives. The 113 issues without rulings remain undecided.

## M1 local implementation and validation

The scalar pipeline, four emitters/runtimes, check/build commands, project model,
JSON diagnostics and runner work together. Lowering retains arithmetic checks and
uses plain forms. The historical M1 gate is not marked met.

The [M1-01 baseline audit](tests/README.md#m1-01-baseline-audit) replaces the
historical counts with evidence for the audited revision:

- 450 workspace tests passed on Linux and macOS; Windows passed 449. Each host
  ignored the native self-test by default; its explicit local run passed 168
  native executions. Formatting, strict Clippy and the CLI build passed locally.
- The gate list has 13 run cases, including the 1,000-float table, and five check
  cases. All pass on four targets on Linux/macOS and on ts/rust on Windows.
- The full implemented suite has 22 run cases and 87 check cases: 135 native
  executions passed on Linux. This is the implemented corpus, not the full
  language corpus scheduled by ROAD.
- In a fresh native work folder the local gate took 9.83 seconds; the same folder
  reused took 6.39 seconds. CI warmed-gate times were 12 seconds on Linux and
  14 seconds on macOS. Global dependency caches were retained.
- Fixed checks 4, 5 and 7 passed: 4,400 mutants of 220 source files with seed 1;
  deterministic diagnostics/output across threads and installation order for all
  22 run cases; plain and legalized IR validation on every target.

The audit found missing evidence for corpus-wide fixed checks 1 and 2 and for
L5's 20 distinct corpus programs. The runner self-test repeats two handmade
programs into 20 namespaces. Its success establishes runner behavior. Fixed test
8 also remains incomplete: 260 codes lack cases and pages. met.txt remains empty.

## Shared records (M2-06)

Private and exported nongeneric records now compile across all four targets,
including inferred and written inline record types. Field identities survive
imports, nested projections and stores. Conservative copies isolate mutations;
spreads and defaults retain their evaluation order, including trapping values.
Recursive layouts and native field-name escaping have executable fixtures.

`tests/gates/records.txt` selects seven native programs and seven diagnostic
fixtures. CI runs the programs in all three available modes on Linux/macOS and
on the supported Windows targets. Diagnostics cover record fields, nominality,
field order and spreads; inferred-record fixes edit the original literal.

Optional fields, generic source declarations and native public APIs remain with
M2-07, M2-10 and M4-02. The existing scalar import-shadowing defect is recorded
in [C11](tests/diagnostics/conflicts/README.md#c11--imported-aliases-lose-their-binding-in-native-output)
for M4-02. These feature checks do not mark the full M2 milestone met.

## CI and portability

The historical [failed CI run](https://github.com/canoalang/canoa/actions/runs/49125672272)
was superseded by a [passing three-host run](https://github.com/canoalang/canoa/actions/runs/49452466555)
whose complete source tree equals this audit's revision. Linux/macOS exercised
all four native targets; Windows exercised the prescribed ts/rust subset. The
macOS run selected Apple Swift 6.4.2 and its SDK, and Windows path tests ran on
Windows. Installer, guarded-download, native-byte, watch and setup checks ran in
their configured jobs.

At the audited revision, the macOS workflow label was xcode-27 while testing
section 14.1 named macos-15. M1-06 addresses that image drift, corpus-wide fixed
checks, the distinct-program L5 lab, core Wasm validation and durable CI
artifacts; its evidence procedure is linked below. Executable
regressions are blocking. The gate script still exits 0 with an incomplete-result
message while m1 is absent from met.txt; a green workflow is not a met M1 gate.
Exact commands, exits, variants and timing evidence are in
[tests/m1-baseline.json](tests/m1-baseline.json) and the linked CI jobs.

## Developer tooling

`canoa fix [files...]` now applies safe fixes from steps 1 to 3, in memory between
checks, with the conflict ordering and 16-round limit of CD-tsforms-8. It supports
both source extensions, root-package selection, JSON diagnostics and timings.
Writes use a temporary file and rename, preserve permissions, and refuse stale
or nonregular source files. Parser edit and label file ids are bound when the
build publishes diagnostics, keeping cached syntax independent of file identity.

`canoa_fmt` and `canoa fmt [--check] [files...]` implement canonical formatting
from the lossless syntax tree: 100 scalar columns, two-space indentation,
width-sensitive groups, lists and argument hugging, binary/conditional/member
chains, comment attachment, semicolon removal, and preserved opaque target text.
Formatting uses cached syntax without type checking. Invalid UTF-8 and syntax
failures produce diagnostics and leave the affected file unchanged. Check mode
writes no files and exits with 1 for changes; JSON and timing output are supported.

The 52 golden cases required by testing section 3.5 are in `tests/format/`.
Additional checks cover the grammar chapter's canonical sample, long expressions,
Unicode widths, raw CRLF bytes, comments beside commas, syntax errors and CLI
read-only behavior. The corpus check covers syntactically valid source files in `tests/` and `examples/`,
keeping their significant tokens and tree shape and formatting idempotently.
Syntax-error and malformed-byte fixtures have separate diagnostic tests.

`canoa init [--ext cn|canoa]` detects Cargo, SwiftPM, Gradle JVM/Android, Vite
and Node by the fixed precedence of CD-cli-23. It creates missing setup files
without overwriting an existing path, uses explicit source folders, selects
Swift library targets and Kotlin package names, and prints integration snippets.
TypeScript solution configs are selected with include/files/exclude wildcard
rules; JSONC and trailing commas in host TypeScript configs are accepted. The
configuration is written after the source and hooks. JSON and timings work as
for the other commands, and setup starts no build or package manager.

Init now creates the canonical starter modules, including command-line array
arguments, a public native greeting and a test block. `ci/test_init.py` checks
untouched Node/Cargo sources in both extensions, runs their generated greeting
tests and native public functions, verifies default/Unicode arguments, and checks
byte preservation and repeated init. The Cargo hook also passes offline debug,
unchanged debug and release builds with warnings as errors and separate output
folders. Vite integration and the full new-project/template matrix remain part
of the M4 gate.

`canoa watch` now shares the one-shot build path and retains a mutable workspace
between rounds. The host registers nonrecursive watches on each selected folder,
adds new source subfolders, skips ignored and linked subfolders, deduplicates
paths and waits for 30 ms of quiet. Lost events trigger a complete source rescan.
Equal input bytes preserve slots and skip builds. Source and manifest changes,
deletions, moved directories, missing sources and changed source roots recover
without restarting the process. Output files do not trigger build loops. Human
rounds have local timestamps; JSON rounds end in a watch summary. Ctrl-C requests
a graceful stop after the active round and returns 130; compiler-internal errors
stop with 3. No native build tool runs.

`ci/test_watch.py` passed on Linux with actual filesystem events: atomic saves,
errors and repairs, source additions/removals, new and recreated folders, ignored
folders, source-root changes, JSON/timing output, human summaries and SIGINT.
Portable unit checks also cover lost/pathless events and directory selection.
The Linux workflow now runs both watch and Cargo-setup smoke scripts after the
workspace tests; both checks passed in the linked Linux CI run.
The API records, mirror and TypeScript stage are not yet part of the existing
build pipeline, so the full watch gate is still pending, with the other M4/M5 work.

Watch uses the prescribed notify 9.0.0. The host uses ctrlc 3.5.4 for safe
Ctrl-C handling and chrono 0.4.46 for local timestamps.
TOOL4 lists neither lifecycle dependency. Their addition is recorded here as a
specification gap pending a dependency-policy update.
`deps.txt` now includes every locked transitive package for this feature.

These are early M3/M4 tools, not a claim that their gates are complete. The commands
`test`, `run`/`sync`, `new`, native compiler diagnostic mapping,
npm distribution and semantic editor/LSP support remain pending. The editor extensions provide
syntax support only. The README documents the implemented setup, format, fix and watch commands.

The current audit passed 450 local workspace tests, with the native self-test
ignored by default and also run explicitly. Workspace Clippy passed with warnings denied.
The new checks cover nested rounds, repeat-run stability, selected files, JSON
output, unsafe suggestions, conflicting edits, UTF-8 boundaries and guarded writes.

## Diagnostic coverage and gate blockers

Fixed test 8 of testing section 3.4 requires a case and error page for every
noninternal code. The table has 349 codes, including three internal exemptions.
86 of the 346 required codes now have passing check cases and substantive pages
in website/errors/. The other 260 lack both. The deterministic coverage checker
reports this gap and fails its strict check; audit mode never claims a passed gate.

The complete diagnostic corpus and remaining fixed checks are still required.
Walking-skeleton tests do not claim later features implemented. Per-code task
ownership, 87 passing check results and scalar-batch
evidence are in [tests/diagnostics/](tests/diagnostics/README.md). The earlier
handoff diagnostic coverage report preserves the prior baseline.

## Specification conflicts and limits

The [M1-05 conflict audit](tests/diagnostics/conflicts/README.md) records exact
clauses, minimal examples, current behavior, alternatives, recommendations and
resolution owners at revision 36f1d84. Its collector reproduces equal summaries
with different CN2209 fixes, CN2699 on a valid later-feature array type, failed
untouched starters for both extensions, and the cumulative emit timing label.

CN2699 is gone since (C2). Open items are the CN2209 stage/fix contract, missing
source-length and imported-path contracts, ambiguous ecosystem-default discovery,
phase timing, host lifecycle dependency policy, native spelling exceptions,
starter compatibility and the all-code M1 gate. Recommendations remain proposals.
Project-model diagnostics before compiler stages are already permitted by TOOL2;
that earlier conflict classification was stale. The explicitly approved L5
selection and macOS host transition are implemented by M1-06, with regressions
linked in the audit. No other rule, dependency permission or gate is changed.

M2–M7 remain pending. Earlier handoff/*.json reports named here are not tracked
in this checkout; the conflict audit does not rely on them to close an item.
Current evidence is in tests/diagnostics/, tests/m1-baseline.json and linked CI
artifacts. Missing diagnostic coverage continues to be reported independently
from passing executable checks.

## M1-06 CI evidence

CI records command evidence, validates a distinct 20-program current-corpus L5
selection, runs corpus-wide parser properties and builds the core for Wasm with
minimum Rust. Local checks passed 451 workspace tests and both four-target native
batches; strict coverage remains incomplete at 86/346. See
[the evidence procedure](tests/README.md#m1-06-ci-evidence). The approved host transition
updates CD-testing-47 to xcode-27, retaining Swift 6.4.2 and the Apple SDK.
Each host uploads reports with the actual source SHA, variants and elapsed
time, including on failure. The
[implementation PR](https://github.com/canoalang/canoa/pull/15) links hosted runs.
No milestone is newly marked met.
