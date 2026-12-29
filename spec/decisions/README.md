# Canoa design decisions

Final for the first implementation (2026-12-06). Under review by the owner.

## How to read

- Each file of this folder holds the decisions of one area. Each decision is one section. Its heading has the ID, a short title and the stage tag.
- Stage tags: **[0.1]** is in the first implementation; **[next]** comes right after it; **[later]** has a fixed direction but no scheduled work; **[no]** is rejected on purpose. A heading with no tag is [0.1]. A heading with two or more tags has parts at different stages, and the section names the stage of each part.
- **[Owner]** marks a decision of the project owner: ID1, ID2 and VAL1. The design lead took every other decision under the owner's instruction "take every decision, we review afterwards".
- IDs are stable. A new decision gets a new ID in its area. A rule that was dropped stays as a section marked [no].
- The final review settled 62 points with a recommendation. The design lead confirmed all of them (rulings, Part 5), and the text holds the confirmed rule.
- "C-n", "A1" to "A6", "issue n" and "R1-n" to "R5-n" name items of the design lead rulings (see Evidence; the R1 to R4 keys are in Part 6, and the R5 keys are in Part 7). "NS n" names decision n of the proof of concept (POC).
- The chapters of `canoa/spec/` hold the rules in full (A5). Each chapter cites the IDs of the decisions whose rules it makes exact, so a search for an ID finds the chapters that hold its rule; most decisions name no chapter (changed in the chapter review). When a chapter and this folder disagree, this folder wins until the chapter is fixed.
- `README.draft2.md` is the earlier text in one file. It is kept as a record and holds no decision.

Chapters (paths from `canoa/spec/`):

| Content | Chapter |
| --- | --- |
| the language by example, the one-page surface | `language/tour.md` |
| lexical rules, grammar, precedence, the end of a statement, raw text | `language/grammar.md` |
| names, types, inference, narrowing, generics, capabilities | `language/types-and-checking.md` |
| places, views, stores, the ownership pass as an algorithm, the facts and their solver | `language/values-and-ownership.md` |
| the interval proof, the operator mapping tables, float text, parsing, the string functions, the text of a value | `language/numbers-and-text.md` |
| traps, tasks, module state, the start and the end of a program, tests | `language/execution.md` |
| `extern`, raw text, foreign imports, foreign values, `#if`, the boundary, the thread rule | `language/interop.md` |
| every prelude and `std` name with its signature, the table of TypeScript names, the JSON wire format | `language/prelude-and-std.md` |
| the table of TypeScript forms of SYN14 | `language/typescript-forms.md` |
| the code table of diagnostics | `language/diagnostics.md` |
| one chapter for each target: mapping of every construct, names, files, the runtime, settings | `targets/typescript.md`, `targets/rust.md`, `targets/swift.md`, `targets/kotlin.md` |
| the pipeline, the crates, the data types of each step, diagnostics, span maps, determinism | `toolchain/architecture.md` |
| the IR, the intrinsics, the capability table, `legalize` | `toolchain/ir.md` |
| the CLI, `canoa.json`, packages, folders and build hooks, templates, generated files | `toolchain/cli-and-projects.md` |
| the language server, the VS Code and Zed extensions, the grammars | `toolchain/editors-and-lsp.md` |
| the npm packages, the Vite plugin and its protocol, the declaration mirror | `toolchain/npm-and-vite.md` |
| the conformance suite and its runner, the port of the POC corpus, benchmarks, CI | `toolchain/testing.md` |

## Area files

| File | What it holds | Decisions |
| --- | --- | --- |
| [G-goals.md](G-goals.md) | The goals in priority order: one result on four targets, native output, the observable result, what may differ, inferred facts. | 11 |
| [ID-identity.md](ID-identity.md) | The name, the file extensions, the tool names, the reserved prefix, the `.canoa/` folder, the npm names. | 4 |
| [SYN-syntax.md](SYN-syntax.md) | The surface syntax: statements, declarations, enums, `match`, loops, operators, literals, parameters, methods, target-level forms, the table of TypeScript forms. | 19 |
| [TYP-types.md](TYP-types.md) | The types: primitives, records, enums, optional, collections, function types, generics and capabilities, inference, narrowing, aliases, foreign types. | 13 |
| [NUM-numbers.md](NUM-numbers.md) | `int`, `float`, fixed-width numbers, number literals, the text of a number, conversions. | 6 |
| [STR-text.md](STR-text.md) | `string` and `char`, positions, templates and builders, equality and order, `Bytes`, the text of a value. | 7 |
| [VAL-values.md](VAL-values.md) | Mutable value semantics, ownership, views, parameter modes, closures, module state, copies, equality, order of evaluation. | 13 |
| [ERR-errors.md](ERR-errors.md) | `Result` and `try`, the closed list of traps, the bounds check, foreign failures. | 5 |
| [ASY-async.md](ASY-async.md) | Native async, tasks, isolates, the start of a task, the end of a program. | 6 |
| [MOD-modules.md](MOD-modules.md) | Modules and imports, visibility, programs, tests, names in generated code, facts, import cycles. | 8 |
| [FFI-interop.md](FFI-interop.md) | `extern`, raw target text, foreign imports, `#if`, foreign TypeScript values, how native code calls Canoa, the boundary, the thread rule. | 11 |
| [STD-library.md](STD-library.md) | The prelude, its native implementation, JSON codecs and the wire format, the `std` modules. | 4 |
| [TGT-targets.md](TGT-targets.md) | One decision for each target, the runtime libraries, the emitters. | 7 |
| [TOOL-toolchain.md](TOOL-toolchain.md) | The compiler program, the pipeline, the crates, the CLI and diagnostics, the language server, editors, npm packages, the Vite plugin, span maps, determinism. | 13 |
| [PRJ-projects.md](PRJ-projects.md) | `canoa.json`, build hooks, templates, packages, how a hook finds the compiler, generated files. | 7 |
| [TEST-tests.md](TEST-tests.md) | Conformance cases, compiler tests, strict settings, budgets with numbers, the examples, CI hosts. | 7 |
| [ROAD-scope-and-order.md](ROAD-scope-and-order.md) | What the first implementation contains (SCOPE) and the order of work, steps M0 to M7 (ROAD). | 2 |
| [O-open-questions.md](O-open-questions.md) | The questions that only the owner can answer, each with a proposal or an answer of the design lead. | 14 |
| | Total | 157 |

## Decisions by area

### G. Goals, in priority order

- [G1](G-goals.md#g1--same-program-same-result) — Same program, same result — [0.1]
- [G2](G-goals.md#g2--native-output) — Native output — [0.1]
- [G3](G-goals.md#g3--typescript-spelling-where-the-meaning-is-the-same) — TypeScript spelling where the meaning is the same — [0.1]
- [G4](G-goals.md#g4--one-way) — One way — [0.1]
- [G5](G-goals.md#g5--everything-is-reachable) — Everything is reachable — [0.1]
- [G6](G-goals.md#g6--a-small-pure-compiler) — A small, pure compiler — [0.1]
- [G7](G-goals.md#g7--inside-the-ecosystems-project) — Inside the ecosystem's project — [0.1]
- [G8](G-goals.md#g8--tests-define-done) — Tests define done — [0.1]
- [G9](G-goals.md#g9--observable-result) — Observable result — [0.1]
- [G10](G-goals.md#g10--what-may-differ) — What may differ — [0.1]
- [G11](G-goals.md#g11--inferred-facts-no-error-no-changed-result) — Inferred facts: no error, no changed result — [0.1]

### ID. Identity

- [ID1](ID-identity.md#id1--name-repository-and-site-owner) — Name, repository and site — [0.1] [Owner]
- [ID2](ID-identity.md#id2--source-files-end-in-cn-or-canoa-owner) — Source files end in `.cn` or `.canoa` — [0.1] [Owner]
- [ID3](ID-identity.md#id3--tool-names-the-reserved-prefix-the-canoa-folder) — Tool names, the reserved prefix, the `.canoa/` folder — [0.1]
- [ID4](ID-identity.md#id4--npm-package-names) — npm package names — [0.1]

### SYN. Surface syntax

- [SYN1](SYN-syntax.md#syn1--typescript-flavoured-surface) — TypeScript-flavoured surface — [0.1]
- [SYN2](SYN-syntax.md#syn2--the-end-of-a-statement) — The end of a statement — [0.1]
- [SYN3](SYN-syntax.md#syn3--control-flow-assignment-and-bindings) — Control flow, assignment and bindings — [0.1]
- [SYN4](SYN-syntax.md#syn4--declarations-and-reserved-words-01-next-and-later) — Declarations and reserved words — [0.1], [next] and [later]
- [SYN5](SYN-syntax.md#syn5--enums-the-leading-dot-raw-values) — Enums, the leading dot, raw values — [0.1]
- [SYN6](SYN-syntax.md#syn6--match-patterns-and-is) — `match`, patterns and `is` — [0.1]
- [SYN7](SYN-syntax.md#syn7--loops-and-ranges) — Loops and ranges — [0.1]
- [SYN8](SYN-syntax.md#syn8--operators-and-precedence) — Operators and precedence — [0.1]
- [SYN9](SYN-syntax.md#syn9--the-conditional-expression) — The conditional expression — [0.1]
- [SYN10](SYN-syntax.md#syn10--string-and-char-literals) — String and `char` literals — [0.1]
- [SYN11](SYN-syntax.md#syn11--parameters-defaults-rest-no-named-arguments) — Parameters: defaults, rest, no named arguments — [0.1]
- [SYN12](SYN-syntax.md#syn12--methods-impl-and-self) — Methods: `impl` and `self` — [0.1]
- [SYN13](SYN-syntax.md#syn13--target-level-forms-attributes-and-if) — Target-level forms: attributes and `#if` — [0.1]
- [SYN14](SYN-syntax.md#syn14--the-table-of-typescript-forms) — The table of TypeScript forms — [0.1]
- [SYN15](SYN-syntax.md#syn15--forms-rejected-on-purpose-no) — Forms rejected on purpose — [no]
- [SYN16](SYN-syntax.md#syn16--statements) — Statements — [0.1]
- [SYN17](SYN-syntax.md#syn17--a-condition-is-a-bool) — A condition is a `bool` — [0.1]
- [SYN18](SYN-syntax.md#syn18--the-defer-block-next) — The `defer` block — [next]
- [SYN19](SYN-syntax.md#syn19--a-local-fn-next) — A local `fn` — [next]

### TYP. Types

- [TYP1](TYP-types.md#typ1--primitive-and-prelude-types) — Primitive and prelude types — [0.1]
- [TYP2](TYP-types.md#typ2--records) — Records — [0.1]
- [TYP3](TYP-types.md#typ3--enums) — Enums — [0.1]
- [TYP4](TYP-types.md#typ4--optional-01-and-next) — Optional — [0.1] and [next]
- [TYP5](TYP-types.md#typ5--collections-01-and-next) — Collections — [0.1] and [next]
- [TYP6](TYP-types.md#typ6--function-types) — Function types — [0.1]
- [TYP7](TYP-types.md#typ7--generics-and-capabilities-01-and-next) — Generics and capabilities — [0.1] and [next]
- [TYP8](TYP-types.md#typ8--inference) — Inference — [0.1]
- [TYP9](TYP-types.md#typ9--narrowing) — Narrowing — [0.1]
- [TYP10](TYP-types.md#typ10--no-general-union-type-01-and-later) — No general union type — [0.1] and [later]
- [TYP11](TYP-types.md#typ11--type-aliases) — Type aliases — [0.1]
- [TYP12](TYP-types.md#typ12--foreign-types-01-and-later) — Foreign types — [0.1] and [later]
- [TYP13](TYP-types.md#typ13--generic-code-on-four-targets) — Generic code on four targets — [0.1]

### NUM. Numbers

- [NUM1](NUM-numbers.md#num1--int-the-default-whole-number) — `int`, the default whole number — [0.1]
- [NUM2](NUM-numbers.md#num2--float-rounding-division-and-power-01-and-next) — `float`, rounding, division and power — [0.1] and [next]
- [NUM3](NUM-numbers.md#num3--fixed-width-numbers) — Fixed-width numbers — [0.1]
- [NUM4](NUM-numbers.md#num4--number-literals) — Number literals — [0.1]
- [NUM5](NUM-numbers.md#num5--text-of-a-number-and-parsing) — Text of a number, and parsing — [0.1]
- [NUM6](NUM-numbers.md#num6--conversions-are-calls) — Conversions are calls — [0.1]

### STR. Text

- [STR1](STR-text.md#str1--string-and-char) — `string` and `char` — [0.1]
- [STR2](STR-text.md#str2--scalars-positions-and-cut-functions-01-and-next) — Scalars, positions and cut functions — [0.1] and [next]
- [STR3](STR-text.md#str3--functions-that-take-no-position) — Functions that take no position — [0.1]
- [STR4](STR-text.md#str4--templates-builders-and-append-forms) — Templates, builders and append forms — [0.1]
- [STR5](STR-text.md#str5--equality-order-and-keys) — Equality, order and keys — [0.1]
- [STR6](STR-text.md#str6--bytes-the-type-of-binary-data-01-and-next) — `Bytes`, the type of binary data — [0.1] and [next]
- [STR7](STR-text.md#str7--the-text-of-a-value-display) — The text of a value (`Display`) — [0.1]

### VAL. Values and memory

- [VAL1](VAL-values.md#val1--mutable-value-semantics-owner) — Mutable value semantics — [0.1] [Owner]
- [VAL2](VAL-values.md#val2--const-and-let) — `const` and `let` — [0.1]
- [VAL3](VAL-values.md#val3--ownership-is-static) — Ownership is static — [0.1]
- [VAL4](VAL-values.md#val4--views) — Views — [0.1]
- [VAL5](VAL-values.md#val5--parameter-modes-01-and-next) — Parameter modes — [0.1] and [next]
- [VAL6](VAL-values.md#val6---parameters) — `&` parameters — [0.1]
- [VAL7](VAL-values.md#val7--closures) — Closures — [0.1]
- [VAL8](VAL-values.md#val8--module-state) — Module state — [0.1]
- [VAL9](VAL-values.md#val9--copies-are-visible-01-and-next) — Copies are visible — [0.1] and [next]
- [VAL10](VAL-values.md#val10--equality-and-order) — Equality and order — [0.1]
- [VAL11](VAL-values.md#val11--options-that-change-no-result-next-and-later) — Options that change no result — [next] and [later]
- [VAL12](VAL-values.md#val12--order-of-evaluation) — Order of evaluation — [0.1]
- [VAL13](VAL-values.md#val13--errors-and-warnings-of-ownership) — Errors and warnings of ownership — [0.1]

### ERR. Errors and traps

- [ERR1](ERR-errors.md#err1--no-exceptions-result-and-try) — No exceptions: `Result` and `try` — [0.1]
- [ERR2](ERR-errors.md#err2--the-closed-list-of-traps) — The closed list of traps — [0.1]
- [ERR3](ERR-errors.md#err3--a-trap-ends-the-current-task) — A trap ends the current task — [0.1]
- [ERR4](ERR-errors.md#err4--indexing-and-the-bounds-check) — Indexing and the bounds check — [0.1]
- [ERR5](ERR-errors.md#err5--foreign-failures-and-the-type-error) — Foreign failures and the type `Error` — [0.1]

### ASY. Async and isolates

- [ASY1](ASY-async.md#asy1--native-async-await-spawn-and-task) — Native async, `await`, `spawn` and `Task` — [0.1]
- [ASY2](ASY-async.md#asy2--a-task-runs-alone-between-two-awaits) — A task runs alone between two `await`s — [0.1]
- [ASY3](ASY-async.md#asy3--isolates-the-rust-runtime-and-swift-isolation) — Isolates, the Rust runtime and Swift isolation — [0.1]
- [ASY4](ASY-async.md#asy4--cancellation-taskrace-channels-timeouts-workers-next) — Cancellation, `Task.race`, channels, timeouts, workers — [next]
- [ASY5](ASY-async.md#asy5--the-start-of-a-task) — The start of a task — [0.1]
- [ASY6](ASY-async.md#asy6--the-end-of-a-program) — The end of a program — [0.1]

### MOD. Modules, visibility, programs, tests

- [MOD1](MOD-modules.md#mod1--modules-and-imports) — Modules and imports — [0.1]
- [MOD2](MOD-modules.md#mod2--visibility-private-export-public-01-and-next) — Visibility: private, `export`, `public` — [0.1] and [next]
- [MOD3](MOD-modules.md#mod3--programs-main-and-the-start-function) — Programs, `main` and the start function — [0.1]
- [MOD4](MOD-modules.md#mod4--tests-and-the-test-runner-01-and-next) — Tests and the test runner — [0.1] and [next]
- [MOD5](MOD-modules.md#mod5--names-in-generated-code) — Names in generated code — [0.1]
- [MOD6](MOD-modules.md#mod6--what-the-output-of-a-module-depends-on) — What the output of a module depends on — [0.1]
- [MOD7](MOD-modules.md#mod7--facts) — Facts — [0.1]
- [MOD8](MOD-modules.md#mod8--import-cycles-are-legal) — Import cycles are legal — [0.1]

### FFI. Reaching the targets

- [FFI1](FFI-interop.md#ffi1--three-levels-marked-by-their-spelling) — Three levels, marked by their spelling — [0.1]
- [FFI2](FFI-interop.md#ffi2--extern-fn-and-extern-type) — `extern fn` and `extern type` — [0.1]; the file form [next]
- [FFI3](FFI-interop.md#ffi3--raw-target-text-01-and-later) — Raw target text — [0.1] and [later]
- [FFI4](FFI-interop.md#ffi4--foreign-imports-and-if-01-and-next) — Foreign imports and `#if` — [0.1] and [next]
- [FFI5](FFI-interop.md#ffi5--typescript-types-without-declarations-by-hand-01-and-next) — TypeScript types without declarations by hand — [0.1] and [next]
- [FFI6](FFI-interop.md#ffi6--importers-of-swift-kotlin-and-rust-types-later) — Importers of Swift, Kotlin and Rust types — [later]
- [FFI7](FFI-interop.md#ffi7--typed-target-forms-01-and-next) — Typed target forms — [0.1] and [next]
- [FFI8](FFI-interop.md#ffi8--how-native-code-calls-canoa-01-and-next) — How native code calls Canoa — [0.1] and [next]
- [FFI9](FFI-interop.md#ffi9--the-boundary-01-and-next) — The boundary — [0.1] and [next]
- [FFI10](FFI-interop.md#ffi10--the-thread-rule) — The thread rule — [0.1]
- [FFI11](FFI-interop.md#ffi11--canoa-check---compile) — `canoa check --compile` — [0.1]

### STD. Prelude and standard library

- [STD1](STD-library.md#std1--the-prelude-and-the-table-of-typescript-names) — The prelude and the table of TypeScript names — [0.1]
- [STD2](STD-library.md#std2--native-implementation-proved-by-an-equivalence-test) — Native implementation, proved by an equivalence test — [0.1]
- [STD3](STD-library.md#std3--json-codecs-and-the-wire-format-01-and-next) — JSON codecs and the wire format — [0.1] and [next]
- [STD4](STD-library.md#std4--the-std-modules-and-their-targets-01-next-later-and-no) — The `std` modules and their targets — [0.1], [next], [later] and [no]

### TGT. Targets

- [TGT1](TGT-targets.md#tgt1--generated-code-never-relies-on-the-projects-settings) — Generated code never relies on the project's settings — [0.1]
- [TGT2](TGT-targets.md#tgt2--typescript) — TypeScript — [0.1]
- [TGT3](TGT-targets.md#tgt3--rust-01-and-next) — Rust — [0.1] and [next]
- [TGT4](TGT-targets.md#tgt4--swift) — Swift — [0.1]
- [TGT5](TGT-targets.md#tgt5--kotlin) — Kotlin — [0.1]
- [TGT6](TGT-targets.md#tgt6--runtime-libraries-hold-what-a-target-lacks-01-and-later) — Runtime libraries hold what a target lacks — [0.1] and [later]
- [TGT7](TGT-targets.md#tgt7--the-emitters-are-printers) — The emitters are printers — [0.1]

### TOOL. Toolchain

- [TOOL1](TOOL-toolchain.md#tool1--one-rust-program-one-slot-per-file) — One Rust program, one slot per file — [0.1]
- [TOOL2](TOOL-toolchain.md#tool2--pipeline-seven-steps) — Pipeline: seven steps — [0.1]
- [TOOL3](TOOL-toolchain.md#tool3--crates-and-their-borders) — Crates and their borders — [0.1]
- [TOOL4](TOOL-toolchain.md#tool4--dependencies-of-the-compiler) — Dependencies of the compiler — [0.1]
- [TOOL5](TOOL-toolchain.md#tool5--the-cli-diagnostics-and-the-code-table) — The CLI, diagnostics and the code table — [0.1]
- [TOOL6](TOOL-toolchain.md#tool6--the-parser-and-the-formatter) — The parser and the formatter — [0.1]
- [TOOL7](TOOL-toolchain.md#tool7--language-server-01) — Language server — [0.1]
- [TOOL8](TOOL-toolchain.md#tool8--editors-and-grammars) — Editors and grammars — [0.1]
- [TOOL9](TOOL-toolchain.md#tool9--npm-packages) — npm packages — [0.1]
- [TOOL10](TOOL-toolchain.md#tool10--the-vite-plugin-and-the-service) — The Vite plugin and the service — [0.1]
- [TOOL11](TOOL-toolchain.md#tool11--span-maps-01-and-next) — Span maps — [0.1] and [next]
- [TOOL12](TOOL-toolchain.md#tool12--determinism-and-internal-errors) — Determinism and internal errors — [0.1]
- [TOOL13](TOOL-toolchain.md#tool13--poc-techniques-that-are-not-ported-no) — POC techniques that are not ported — [no]
- [TOOL14](TOOL-toolchain.md#tool14--canoa-install-and-the-npm-registry-01) — `canoa install` and the npm registry — [0.1]

### PRJ. Projects

- [PRJ1](PRJ-projects.md#prj1--the-project-file-canoajson) — The project file `canoa.json` — [0.1]
- [PRJ2](PRJ-projects.md#prj2--build-hooks-01-next-and-later) — Build hooks — [0.1], [next] and [later]
- [PRJ3](PRJ-projects.md#prj3--project-templates-and-canoa-init) — Project templates and `canoa init` — [0.1]
- [PRJ4](PRJ-projects.md#prj4--packages-and-dependencies-01-and-later) — Packages and dependencies — [0.1] and [later]
- [PRJ5](PRJ-projects.md#prj5--how-a-build-hook-finds-the-compiler) — How a build hook finds the compiler — [0.1]
- [PRJ6](PRJ-projects.md#prj6--files-that-the-compiler-writes) — Files that the compiler writes — [0.1]
- [PRJ7](PRJ-projects.md#prj7--project-files) — Project files — [0.1]

### TEST. Tests and speed

- [TEST1](TEST-tests.md#test1--conformance-cases) — Conformance cases — [0.1]
- [TEST2](TEST-tests.md#test2--the-compiler-tests-and-the-checker-gate-01) — The compiler tests and the checker gate — [0.1]
- [TEST3](TEST-tests.md#test3--the-strictest-settings-of-each-ecosystem) — The strictest settings of each ecosystem — [0.1]
- [TEST4](TEST-tests.md#test4--budgets-with-numbers) — Budgets with numbers — [0.1]
- [TEST5](TEST-tests.md#test5--the-examples) — The examples — [0.1]
- [TEST6](TEST-tests.md#test6--the-hosts-of-ci) — The hosts of CI — [0.1]
- [TEST7](TEST-tests.md#test7--tests-of-the-ownership-pass) — Tests of the ownership pass — [0.1]

### SCOPE and ROAD. What the first implementation contains, and the order of work

- [SCOPE](ROAD-scope-and-order.md#scope--what-the-first-implementation-contains) — What the first implementation contains — [0.1]
- [ROAD](ROAD-scope-and-order.md#road--order-of-work) — Order of work — [0.1]

### O. Open, for the owner

- [O1](O-open-questions.md#o1--free-npm-names) — Free npm names — proposal
- [O2](O-open-questions.md#o2--license-of-the-repository) — License of the repository — answered by the owner
- [O3](O-open-questions.md#o3--the-53-bit-int-against-the-poc-rule) — The 53-bit `int` against the POC rule — proposal
- [O4](O-open-questions.md#o4--the-leading-dot-and-impl-with-self) — The leading dot and `impl` with `self` — proposal
- [O5](O-open-questions.md#o5--typescript-libraries-with-types-in-01) — TypeScript libraries with types in 0.1 — answered by the design lead
- [O6](O-open-questions.md#o6--immutable-record-types) — Immutable record types — answered by the design lead
- [O7](O-open-questions.md#o7--npm-install-as-the-one-install-path) — `npm install` as the one install path — proposal
- [O8](O-open-questions.md#o8--two-limits-on-swift-in-01) — Two limits on Swift in 0.1 — proposal
- [O9](O-open-questions.md#o9--the-shape-of-the-examples) — The shape of the examples — proposal
- [O10](O-open-questions.md#o10--ci-hosts) — CI hosts — proposal
- [O11](O-open-questions.md#o11--the-first-user-in-the-order-of-work) — The first user in the order of work — proposal
- [O12](O-open-questions.md#o12--where-the-http-server-lives-in-01) — Where the HTTP server lives in 0.1 — answered by the design lead
- [O13](O-open-questions.md#o13--costs-that-stay-in-01) — Costs that stay in 0.1 — proposal
- [O14](O-open-questions.md#o14--runtime-floors) — Runtime floors — proposal
- [O15](O-open-questions.md#o15--a-generic-type-that-grows-inside-itself) — A generic type that grows inside itself — proposal
- [O16](O-open-questions.md#o16--an-extern-fn-inside-an-impl) — An `extern fn` inside an `impl` — proposal
- [O17](O-open-questions.md#o17--the-main-thread-of-swift-on-linux) — The main thread of Swift on Linux — proposal
- [O18](O-open-questions.md#o18--the-rust-form-of-an-async-function-value-with-captures) — The Rust form of an `async` function value with captures — proposal
- [O19](O-open-questions.md#o19--the-budget-of-the-typescript-stage-on-typescript-60) — The budget of the TypeScript stage on TypeScript 6.0 — answered by the owner
- [O20](O-open-questions.md#o20--a-spread-argument-of-a-typescript-call) — A spread argument of a TypeScript call — proposal
- [O21](O-open-questions.md#o21--the-measure-of-the-int-loop) — The measure of the `int` loop — answered by the owner
- [O22](O-open-questions.md#o22--the-runtime-files-in-the-project-of-a-user) — The runtime files in the project of a user — proposal
- [O23](O-open-questions.md#o23--the-exclusivity-check-of-module-state-on-swift) — The exclusivity check of module state on Swift — proposal
- [O24](O-open-questions.md#o24--the-limits-of-httpserve) — The limits of `http.serve` — proposal
- [O25](O-open-questions.md#o25--the-measure-of-the-linear-time-contract) — The measure of the linear-time contract — proposal

## Decided in the critique round

The design lead ruled on the contested points of the critiques (C-1 to C-18) and added six items (A1 to A6). The decisions hold these rulings.

- **C-1.** Is a parameter owned when the body stores it on some paths only? Owned only when every path stores it. Lab L6 can change the rule one time, at M2. ([VAL5](VAL-values.md#val5--parameter-modes-01-and-next))
- **C-2.** May a body change the native signature of a `public` function? No. Data parameters are read-only and results are owned. Only the Swift isolation follows the facts; it is recorded, and `canoa check` warns when a body edit changes it. ([MOD2](MOD-modules.md#mod2--visibility-private-export-public-01-and-next), [VAL5](VAL-values.md#val5--parameter-modes-01-and-next), [FFI9](FFI-interop.md#ffi9--the-boundary-01-and-next), [TGT4](TGT-targets.md#tgt4--swift))
- **C-3.** Does a string keep whole-number positions? Yes, counted in scalars, with the cut functions and a lint. A scanner type is [next]. ([STR2](STR-text.md#str2--scalars-positions-and-cut-functions-01-and-next))
- **C-4.** In which order do strings compare? By Unicode scalar. ([STR5](STR-text.md#str5--equality-order-and-keys))
- **C-5.** Is typed access to TypeScript libraries in 0.1? Yes, in two parts (A2). ([FFI5](FFI-interop.md#ffi5--typescript-types-without-declarations-by-hand-01-and-next), [O5](O-open-questions.md#o5--typescript-libraries-with-types-in-01))
- **C-6.** Where does `std:http` live in 0.1? The types on four targets, `serve` in the Rust runtime, `fetch` on TypeScript. ([STD4](STD-library.md#std4--the-std-modules-and-their-targets-01-next-later-and-no), [O12](O-open-questions.md#o12--where-the-http-server-lives-in-01))
- **C-7.** Which test runner does 0.1 have? Canoa's own runner. Tests inside the native test tools are [next]. ([MOD4](MOD-modules.md#mod4--tests-and-the-test-runner-01-and-next))
- **C-8.** How is module state stored in Rust? In `thread_local!` with a leaked cell. `struct CnState` is [next]. ([TGT3](TGT-targets.md#tgt3--rust-01-and-next))
- **C-9.** Which results are views? Element projections, consuming forms and chain nodes in 0.1. Results of user functions and selection views are [next]. ([VAL4](VAL-values.md#val4--views), [VAL11](VAL-values.md#val11--options-that-change-no-result-next-and-later))
- **C-10.** When do immutable record types arrive? Specified and reserved now, built first after 0.1. ([VAL11](VAL-values.md#val11--options-that-change-no-result-next-and-later), [SYN4](SYN-syntax.md#syn4--declarations-and-reserved-words-01-next-and-later), [O6](O-open-questions.md#o6--immutable-record-types))
- **C-11.** Which generated Swift functions are `@MainActor`? The narrow set, found by the least fixpoint over calls. ([ASY3](ASY-async.md#asy3--isolates-the-rust-runtime-and-swift-isolation))
- **C-12.** How is `Result` represented? As an ordinary enum on every target. The bare form is measured at M2. ([ERR1](ERR-errors.md#err1--no-exceptions-result-and-try))
- **C-13.** Where are derived functions emitted? With the type, used or not; on TypeScript, `legalize` removes a private one that its module does not use (TOOL2). Measured at M2. ([TGT3](TGT-targets.md#tgt3--rust-01-and-next), [TOOL2](TOOL-toolchain.md#tool2--pipeline-seven-steps))
- **C-14.** What happens when a task that nobody awaits traps? When no wait of the task has started as it ends (an unobserved trap), the line is written at that moment, the program continues, and the exit status at the end is 70. ([ERR3](ERR-errors.md#err3--a-trap-ends-the-current-task))
- **C-15.** What does a negative position in `at` and `slice` of a string do? It counts from the end, as for arrays. ([STR2](STR-text.md#str2--scalars-positions-and-cut-functions-01-and-next))
- **C-16.** Is a foreign string with half of a surrogate pair checked? Not in 0.1 (G10). Lab L7 measures the check. ([STR1](STR-text.md#str1--string-and-char), [G10](G-goals.md#g10--what-may-differ))
- **C-17.** How do a `Map` and a `Set` print? `Map { "a": 1 }` and `Set [1, 2]`. ([STR7](STR-text.md#str7--the-text-of-a-value-display))
- **C-18.** Does the run-time exclusivity check of Swift stay on for module state? Yes. ([TGT4](TGT-targets.md#tgt4--swift), [VAL8](VAL-values.md#val8--module-state))

- **A1.** The plain form first. A speed form lands after its plain form, behind its benchmark, and gives the same output. ([ROAD](ROAD-scope-and-order.md#road--order-of-work), [G11](G-goals.md#g11--inferred-facts-no-error-no-changed-result))
- **A2.** Foreign TypeScript values are in 0.1. The language part of FFI5a is step M5, the editor part is step M7, and FFI5b is [next]. ([FFI5](FFI-interop.md#ffi5--typescript-types-without-declarations-by-hand-01-and-next), [SCOPE](ROAD-scope-and-order.md#scope--what-the-first-implementation-contains), [ROAD](ROAD-scope-and-order.md#road--order-of-work), [O5](O-open-questions.md#o5--typescript-libraries-with-types-in-01))
- **A3.** Labs run inside the steps. A lab that is not done runs as the first task of the step that needs it. ([ROAD](ROAD-scope-and-order.md#road--order-of-work))
- **A4.** `readonly` is reserved. The word is kept for the immutable record types. ([SYN4](SYN-syntax.md#syn4--declarations-and-reserved-words-01-next-and-later), [O6](O-open-questions.md#o6--immutable-record-types))
- **A5.** One file for each area. This folder holds one file for each area and this index; the chapters of `canoa/spec/` hold the rules in full. (this index, the table of chapters)
- **A6.** A new last step, M7. The TypeScript engine in the editor. It is not a gate of the release. ([ROAD](ROAD-scope-and-order.md#road--order-of-work))

The rulings also accept the 40 issues of the consistency review, each with one fix. Part 4 of the rulings lists the issues that touch each area.

## Evidence

The evidence explains the decisions. It is not normative.

- [`canoa-specs/survey/`](../../../survey/): the survey of the NucloScript proof of concept (POC) and of the four targets (start at `README.md` there); the eight critiques (`critique-*.md`); their synthesis (`critique-synthesis.md`); the rulings of the design lead (`design-lead-rulings.md`).
- [`canoa/labs/`](../../labs/): labs with code that runs, `ownership-model` and `number-tower`. A lab ends with a written result that confirms or changes the decisions it names.

## Open for the owner

[O-open-questions.md](O-open-questions.md) holds the questions that only the owner can answer. Each question has a proposal, or an answer of the design lead (O5, O6, O12). The decisions hold the proposal or the answer until the owner answers.
