# Tests, the conformance suite, benchmarks and CI

This chapter is normative. It holds the details of TEST1 to TEST7: the kinds of test, the `check` cases, the conformance suite and its runner `canoa_conformance`, the settings of TEST3, the tests of the ownership pass, the output of `canoa test`, the port of the POC corpus, the benchmarks, CI, and the gate of each step of ROAD. It is about stage [0.1]. A part of a later stage is marked [next].

The decisions win over this chapter (`../README.md`). The foundation chapters win over it where they define a rule; this chapter cites them and does not repeat them. A rule that no decision and no foundation chapter gives is a chapter decision of this chapter, marked "(CD-testing-n)". Section 16 lists them.

C-n, A1 to A6, "issue n" and R1-n to R4-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`).

## Contents

- [1. Terms](#1-terms)
- [2. The kinds of test](#2-the-kinds-of-test)
- [3. Unit tests and the fixed tests of the tools](#3-unit-tests-and-the-fixed-tests-of-the-tools)
- [4. `check` cases](#4-check-cases)
- [5. The conformance suite](#5-the-conformance-suite)
- [6. The runner `canoa_conformance`](#6-the-runner-canoa_conformance)
- [7. The settings of TEST3 as command lines](#7-the-settings-of-test3-as-command-lines)
- [8. The tests of the ownership pass](#8-the-tests-of-the-ownership-pass)
- [9. The output of `canoa test`](#9-the-output-of-canoa-test)
- [10. The port of the POC corpus](#10-the-port-of-the-poc-corpus)
- [11. The cases of the gate of M1](#11-the-cases-of-the-gate-of-m1)
- [12. Benchmarks](#12-benchmarks)
- [13. The examples](#13-the-examples)
- [14. CI](#14-ci)
- [15. The gate of each step](#15-the-gate-of-each-step)
- [16. Chapter decisions](#16-chapter-decisions)

## 1. Terms

- **Target.** One of `ts`, `rust`, `swift`, `kotlin` (TGT1).
- **Case.** One program of the suite with its expected result. A **run case** is a program that must compile and run; it lives in `tests/conformance/run/` (TEST1). A **check case** is a program that must not compile, or that must compile with exactly the diagnostics that its marks name; it lives in `tests/check/` (TEST2). A **row case** is a check case of a row of SYN14 (section 4.5).
- **Case path.** The path of a case relative to `tests/`, with `/`, without a trailing `/`: `conformance/run/numbers/index-rule-sum`, `check/ownership-c09b.cn`.
- **Area.** The second part of the path of a run case: `numbers` in `run/numbers/index-rule-sum/`. Section 5.4 lists the areas.
- **Golden file.** A file of a case that holds the expected result: `expected.txt`, `expected.end`, `copies.txt`.
- **Mode.** A way to build every case: `normal`, `ownership-off` (`--ownership=off`), `facts-conservative` (`--facts=conservative`), and the two probe modes `probe` and `probe-off` of TEST7, point 3 (section 8.2).
- **Variant.** One build of one target under one setting of TEST3: for example Rust with `rust-version` 1.98 and Rust with current stable (section 7).
- **Run.** One process that runs one case on one variant of one target in one mode.
- **End of a run.** The exit status, and for a trap the first line of standard error. It is written `exit: <code>` or `trap: <text>`, where `<text>` is the first line of standard error after the prefix `canoa: trap: ` (TEST1; `../language/execution.md`, section 5.2).
- **Result of a run.** Its standard output as bytes, and its end. A run that the runner stops at the time limit has the result `timeout`.
- **Case id.** The name of a run case inside the native projects: `c` and the 1-based index of the case in the sorted list of the run cases of the run, with at least four digits (`c0042`). (CD-testing-1)
- **Native project.** The one project of one target that holds every selected run case of one mode, each in its own name space (TEST1).
- **Speed form, plain form.** A rule that exists only for speed is a speed form; its plain form is always correct and lands first (ROAD, rule 4). `ir.md`, section 3.3 lists the switches.
- **Level.** The number of ancestors of a node of the syntax tree: the `Root` has the level 0 (`../language/grammar.md`, section 9.5; TOOL6).
- **Workload.** One benchmark program: a Canoa program and one hand-written program for each target (TEST4).
- **Ratio.** For one workload and one target, the time of the generated program divided by the time of the hand-written program; the same for peak memory (TEST4).
- **Host.** A machine of CI: Linux x64, macOS arm64 or Windows x64 (TEST6).
- **Gate list.** The file `tests/gates/<step>.txt` that names the cases of the gate of one step (section 15).

## 2. The kinds of test

| Kind | Where | What it proves | Runs on | From step |
| --- | --- | --- | --- | --- |
| unit tests with snapshots | next to the code of each crate (`expect-test`) | one step of the compiler gives the expected tokens, tree, diagnostic, IR or generated code for one construct; a speed form prints its fast form, and its plain form prints the plain form (TEST2) | `cargo test` on the three hosts | M1 |
| fixed tests of the tools | `crates/*/tests/`; the tests of the code table and of the rows of SYN14 are in `canoa_conformance` | the properties of TEST2: lossless tree, idempotent formatter, no panic on broken text, determinism across threads, scenes of the language server, the rows of `legalize`, the code table, the row cases of SYN14 | `cargo test` on the three hosts; the tests of the code table and of the rows of SYN14 run with the check cases of `canoa_conformance` (section 3.4) | M1, M3, M4 |
| formatter cases | `tests/format/` | the formatter prints each row of `../language/grammar.md`, section 10 as specified | `cargo test -p canoa_fmt` | M3 |
| `check` cases | `tests/check/` | the checker reports exactly the marked diagnostics, and nothing on other lines (TEST2) | `canoa_conformance` | M1 |
| run cases | `tests/conformance/run/` | every configured target gives the same standard output and the same end, equal to the golden files, in every mode (TEST1, G9, G11) | `canoa_conformance` | M1 |
| equivalence tables | `tests/conformance/run/prelude/` and `run/std/` | each intrinsic gives on four targets the result of its portable reference in Canoa (STD2) | `canoa_conformance` | M2 |
| tests of the ownership pass | run cases in the modes of section 8, and random programs | the marks of the pass change no output; Rust and Swift accept and run the output (TEST7) | `canoa_conformance` | M2 |
| examples | `examples/` | the four ecosystems build, run and test Canoa code in real projects (TEST5) | the build tools of the ecosystems | M4 to M6 |
| benchmarks | `benchmarks/`, `crates/canoa_project/benches/compiler.rs` | the generated code and the compiler stay inside their budgets, and the compiler keeps the linear-time contract (TEST4) | the benchmark machine | M2 |

Nothing else tests a program. There is no interpreter of the IR (TEST7) and no test harness of a target (TOOL13).

## 3. Unit tests and the fixed tests of the tools

### 3.1 The form of a unit test

A unit test is a `#[test]` function in the crate that it tests. It gives one input, runs one step, and compares the printed result with an inline snapshot of `expect-test` (TEST2). The input is one construct, never a whole program. A changed snapshot is updated with `UPDATE_EXPECT=1 cargo test -p <crate>` and is reviewed as a change of the code.

A test of a printer gives one IR item and compares the text of `emit` for one target. A test of a speed form gives the same source two times, with the switch on and off (`LowerOptions`, `ir.md`, section 3.3), and holds two snapshots. That the two forms give the same output is shown by the run cases, which run with the fast form (TEST2).

### 3.2 The speed forms

ROAD, rule 4 asks this chapter to list every speed form with its unit test and its benchmark. A speed form whose plain form is a mode of TEST1 is covered by that mode in every run case; the others are covered by their unit test and by the run cases in the fast form.

| Speed form (switch of `LowerOptions`) | Plain form | Unit test (crate, test name) | Mode of TEST1 | Benchmark (section 12.5) |
| --- | --- | --- | --- | --- |
| the marks of the ownership pass (`ownership`) | a copy at every copy site (VAL3) | `canoa_lower`: one test for each row of the tables of `../language/values-and-ownership.md`, section 13.4 | `ownership-off` | reducer forms, `recount`, state machine |
| the inferred facts (`conservative_facts` off) | the conservative facts (MOD7) | `canoa_check::facts`: one test for each form of condition and each declared fact (`../language/values-and-ownership.md`, section 13.4) | `facts-conservative` | none; the facts step has the compiler budget of 10 ms |
| the interval proof and the index rule (`interval_proof`) | every operation `Checked` (NUM1) | `canoa_lower::interval_proof_marks`: the samples of `../language/numbers-and-text.md`, section 3.3.7, with both snapshots (section 3.3) | none | numeric loop, `matmul` |
| chain nodes (`chain_nodes`) | one call for each method (STD1) | `canoa_lower::chain_node`: `todos.filter(..).map(..).length` on four targets | none | derived list |
| builders (`builders`) | a plain string (STR4) | `canoa_lower::builder`: a `let s = ""` with `+=` in a loop | none | rendering |
| append forms (`append_forms`) | a call, and its result is appended (STR4) | `canoa_lower::append_form`: `string(x)`, `x.toFixed(d)`, `xs.join(sep)`, `html.escape(t)` in a template hole | none | rendering |
| Kotlin primitive lists (`primitive_lists`) | `MutableList<T>` (TGT5) | the `canoa_project` test `primitive_lists`: an `int[]` and a `float[]` local, both forms | none | numeric loop and map cache on Kotlin |
| Kotlin `inline fun` (`kotlin_inline`) | a plain function (TGT5) | `canoa_emit_kotlin::inline_fun`: a private function with an inline parameter (TGT5), and the functions that stay plain: an `export` function, a method with `self` of an enum with a payload, two functions that call each other, a function whose only-called parameter has a default, and a function that writes `_ = k` for its only-called parameter `k` | none | derived list on Kotlin |
| a `frozen` capture (part of `ownership`) | a copied capture (`../language/values-and-ownership.md`, section 13.4) | `canoa_lower::frozen_capture` | `ownership-off` | none |
| a `toString` that moves (part of `ownership`) | a copy (STR4) | `canoa_lower::to_string_move` | `ownership-off` | rendering |
| the consuming form of a prelude call (part of `ownership`) | the plain call (STD1) | `canoa_lower::consuming_form` | `ownership-off` | derived list |

`tests` and `probe` of `LowerOptions` are not speed forms (`ir.md`, section 3.3). A new speed form adds its row to this table in the change that adds it (ROAD, rule 1). (CD-testing-2)

### 3.3 The unit test of the index rule

The unit test `interval_proof_marks` (crate `canoa_lower`) takes the module of the three samples of `../language/numbers-and-text.md`, section 3.3.7 (`sum`, `scaled`, `put`) and `matmul`. For each target it holds two snapshots of the generated code: with `interval_proof` on and off (R1-044). The snapshot of the fast form shows:

- the `+` of `sum` with the mark `Index`, so no range test;
- the `+` of `scaled` with the mark `Checked`, so a call of `idx_checked_add` (Rust), `cnIdxCheckedAdd` (Swift, Kotlin) or the inline test of TypeScript;
- the `*` of `put` with the mark `Checked`, because `f()` runs before the bounds check;
- in `matmul`, each `int` `+` and `*` of the indices `i * n + k`, `i * n + j` and `k * n + j` with the mark `Index`; the `float` `*` and the compound store `+=` on a `float` element have no mark of the proof (NUM1).

The three run cases of section 5.10 show that both forms give the same output.

### 3.4 The fixed tests of the tools

Each test below is a `#[test]` in the named crate, except tests 8 and 9, which the runner `canoa_conformance` runs. Each one runs on the three hosts.

1. **The tokens tile the text** (`canoa_syntax`, M1). For every `.cn` and `.canoa` file under `tests/` and `examples/`, the tokens of the lexer cover the text with no gap and no overlap, in order.
2. **The tree prints the text back** (`canoa_syntax`, M1). For the same files, the text of the tree is the input, byte for byte.
3. **The formatter is idempotent** (`canoa_fmt`, M3). For the same files and for each `output.cn` of `tests/format/`, `format(format(x)) == format(x)`. The formatter also keeps every golden file: the format of a case file gives a program with the same tokens apart from trivia.
4. **The mutation test** (`canoa_project`, M1). It runs with the fixed seed 1, with SplitMix64 as the random generator. For each file of item 1 it makes 20 mutants. A mutant applies one edit at a random byte offset: delete a byte, insert one of the bytes `{`, `}`, `(`, `)`, `[`, `]`, `"`, `/`, `*` or a line feed, swap two adjacent tokens, or cut the file there. Each mutant goes through `Snapshot::build` with `Goal::Check`. The test fails when a step panics, when a CN0xxx diagnostic appears, or when the build of one mutant takes more than 2 seconds. (CD-testing-3)
5. **Determinism** (`canoa_project`, M1). The build of every case of `tests/conformance/` with 1 thread and with all threads gives the same bytes in every output and the same diagnostics in the same order (TOOL12). A second run gives `set_text` the files in the reverse order and must give the same bytes (`architecture.md`, section 15).
6. **Scenes of the language server** (`canoa_lsp`, M4). Each scene is a list of messages through `Connection::memory()` and the expected answers: diagnostics, completion, hover, definition and formatting, in a `.cn` file and in a `.canoa` file.
7. **The rows of `legalize`** (`canoa_lower`, M1). For every case of the suite and every target, the IR after `legalize` holds no form outside the row of the target (TGT7).
8. **The code table** (run by `canoa_conformance` with the check cases, M1; `architecture.md`, section 5.6). The rows of `CODES` are sorted and unique; each code except a CN0xxx code has a page `website/errors/<code>.md` and at least one `check` case that marks it (`../language/diagnostics.md`, section 6.4).
9. **The cases of the rows of SYN14** (run by `canoa_conformance` with the check cases, M3; `../language/typescript-forms.md`, section 2.9). Each row case names a key of `TS_LINES`, and each key has its row cases (section 4.5, items 1 and 4).
10. **The rename test** (`canoa_ide`, after M4). For every third run case that has no error, it renames one name to a new name, applies the edits and checks again: there is no new error, and each name has the meaning that it had (TEST2, TOOL7; `editors-and-lsp.md`, section 3.10, rule 8). Other tests rename each kind of name with a fixed result, and ask for renames that must be refused.

### 3.5 The formatter cases

`tests/format/<name>/` holds `input.cn` and `output.cn`. The test of `canoa_fmt` formats `input.cn` and compares the result with `output.cn` byte for byte, and checks that `output.cn` formats to itself (TEST2). (CD-testing-4)

The cases (M3):

- one case for each row of the two tables of `../language/grammar.md`, section 10.3 ("Statements and items" and "Expressions"), four cases for lists (a flat list, a broken list with its added trailing comma, a flat list in braces with the space inside, an empty list), and one case for each of the space rules 1 to 9 there. The names are `row-s<n>` for the row `n` of the table of statements and items and `row-e<n>` for the row `n` of the table of expressions, counted from 1 (`row-e1` is the row of binary operators); `list-flat`, `list-broken`, `list-braces` and `list-empty`; `space-1` to `space-9`;
- the hugging of CD-grammar-41: one case for each kind of last argument (`hug-lambda`, `hug-record`, `hug-array`, `hug-match`, `hug-template`); `hug-two-kinds`, where two arguments are of these kinds, so the list is not huggable and breaks as a list; `hug-flat`, where the whole list fits flat (layout 1); `hug-no-fit`, where the first line of the last argument does not fit, so the list breaks (layout 3);
- comments (`../language/grammar.md`, section 10.4): one case for each of the rules 1 to 6, named `comment-1` to `comment-6`, and in a broken group: `comment-trailing` (a line comment after an element), `comment-own-line` (a line comment on its own line between elements), `comment-block-first` (a block comment before the first element) and `comment-doc` (a doc comment before a declaration inside a block).

Every `input.cn` and `output.cn` parses with no error, and `output.cn` passes test 3 of section 3.4. A sample: the case `tests/format/hug-lambda/`. Its call has one huggable argument, the lambda: `xs` is a name, not an array literal.

`input.cn`:

```canoa
fn each(xs: int[], f: (x: int) => void) {
  for (const x of xs) { f(x) }
}

export fn main() {
  const xs = [1, 2, 3]
  let total = 0
  each(xs, (x) => { total += x
  print(total) })
}
```

`output.cn`:

```canoa
fn each(xs: int[], f: (x: int) => void) {
  for (const x of xs) {
    f(x)
  }
}

export fn main() {
  const xs = [1, 2, 3]
  let total = 0
  each(xs, (x) => {
    total += x
    print(total)
  })
}
```

## 4. `check` cases

### 4.1 Layout

`tests/check/` holds the check cases (TEST2). A case is one file `<name>.cn` or `<name>.canoa`, or one folder `<name>/` with several files and an optional `canoa.json`. A case folder can also hold `host/<target>/` with the host files of that target and a `package.json` of npm packages, as a run case does (section 5.3). A case with a mark `target-text-error` or `target-text-warning` has its own `canoa.json`, which configures one target (section 10.5). A case folder holds `.cn` and `.canoa` files and folders of modules. It may also hold `canoa.json`, folders `host/<target>/` and a `package.json` as section 5.3 describes them, and, in a row case of SYN14, the files of section 4.5. The client cases of section 4.6 may also hold the fixtures that section names. Any other file is an error of the case (CD-testing-9). The name starts with the area of section 5.4 and a `-`: `ownership-c09b.cn`, `modules-same-name/`. A corpus case is `corpus-<name>` (section 10). (CD-testing-5)

The runner gives every case a root `canoa.json` when the case has none (CD-architecture-29). That text is a package with the four targets, no dependency, and the case folder as its source folder (PRJ1; `cli-and-projects.md`, section 5.2):

```json
{
  "src": ".",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "CheckCase" },
    "kotlin": { "package": "checkcase", "platform": "jvm" }
  }
}
```

The package is a program when its folder holds a `main.cn` or `main.canoa` that declares `main`, and a library otherwise (MOD3). A one-file case is the only source file of its package. A case folder with its own `canoa.json` uses that file, and that file sets `"src": "."`. The one exception is the case of `source-folder-missing`: its `src` names a folder that the case does not hold, and the case folder holds only its `canoa.json`, with the mark on the line of `src` (TEST2). For a case folder with its own `canoa.json`, the runner calls `canoa_host::find_sources` on the source folder of each package and passes the `Package::source` of each folder of `Sources::missing` to `set_missing_folders`. A one-file case and a folder without a `canoa.json` pass nothing. (CD-testing-6)

### 4.2 The marks

A **mark** is a comment at the end of a line: `//~` and one or more names of diagnostics, separated by one space.

```text
mark      = "//~" ( " " diag )+
diag      = code | name
code      = "CN" digit digit digit digit
name      = the name of a row of the code table
```

- A mark names the code and the line of a diagnostic. The line is the line of the start of the primary span. The column is not compared (TEST2).
- A name is turned into its code through the code table (`../language/diagnostics.md`, section 6.6). An unknown name or code is an error of the case: the runner reports it, and the run ends with exit code 2. X1 to X6 and W1 to W3 are names of rows of the code table, not aliases: each code has one name (`../language/diagnostics.md`, section 6.3). The runner compares a name byte for byte, so `//~ x1` names no row and is an error of the case.
- Two diagnostics with one code on one line are written as two names: `//~ X1 X1`.
- A mark can stand in every file of a case folder. A CN5xxx diagnostic is marked in the `canoa.json` of the case, which takes comments (PRJ1). A diagnostic with no place in any file has the empty span at offset 0 of the root `canoa.json` (`../language/diagnostics.md`, section 2.3, rule 4), so it is marked on the first line of `canoa.json` (TEST2); a case that expects one has its own `canoa.json`.
- A mark can name a warning or a hint (`//~ W3`, a CN9xxx code). A case whose marks are all warnings or hints must compile.
- A case with no mark must compile with no diagnostic.
- A CN0xxx code has no case (TOOL5).

### 4.3 The comparison

The runner builds the case with `Goal::Copies` for the targets of its root `canoa.json` (`architecture.md`, section 12.4), so the diagnostics of steps 1 to 5 are there, also the warnings and hints of the ownership pass (TEST2). A case with a mark `target-text-error` or `target-text-warning` is also checked by the tool of its target, and `A` also holds the mapped diagnostics of the tool (section 10.5). Then (CD-testing-7):

1. Let `E` be the multiset of the pairs (file, line, code) that the marks give.
2. Let `A` be the multiset of the pairs (file, line, code) of the diagnostics of the build. The file is the path of the file of the primary span relative to the case folder, with `/` (the file name alone for a one-file case), and the line is the line of the start of the primary span. Every diagnostic has a primary span in a file (`../language/diagnostics.md`, section 2.3). For a diagnostic of `ToolPlace::Native` (stage B of a case of CD-testing-35), the file is the path of the place relative to the case folder, and the line comes from the text of the place. A mark in that file of the case names it (TEST2: a mark can stand in every file of a case folder).
3. The case passes when `A == E`. No other line may get a diagnostic (TEST2).
4. Else the report lists each pair of `E` that is missing from `A` as `missing`, and each pair of `A` that is not in `E` as `unexpected`, with the message of the diagnostic.

A sample, `tests/check/values-const-push.cn`:

```canoa
export fn main() {
  const xs = [1, 2, 3]
  xs.push(4)                       //~ assign-to-read-only
  print(xs)
}
```

`E` is {(`values-const-push.cn`, 3, the code of `assign-to-read-only`)}. When the checker also reported a diagnostic on line 4, the case would fail with an `unexpected` pair for line 4.

### 4.4 The check cases that the suite must hold

- one case for each code of the code table except CN0xxx (section 3.4, test 8);
- the case `tests/check/modules-same-name/` with `util.cn` and `util.canoa` and the mark `//~ CN2200` on line 1 of `util.cn` (TEST1; section 11);
- the case `tests/check/modules-entry-statement/`: its `canoa.json` has `"main": "main.cn"`, and `main.cn` holds only the statement `print("hi")`. The one mark is `top-level-statement` (CN2211) on that line: the project model gives no `entry-without-main` (CN5104) for a file with an error of step 1 (`architecture.md`, section 12.2, the checks of the key `"main"`);
- the case `tests/check/modules-missing-import.cn`: `import { Todo, load } from "./nowhere"`, a function with a parameter of type `Todo`, and a call `load()` in its body. The one mark is `module-not-found` (CN2201) on the line of the import; the uses give nothing (`../language/types-and-checking.md`, section 3.5, rule 10);
- the row cases of every key of SYN14 (section 4.5), and one case for each row of SYN15 and for each error of VAL13, by the gate of M3 (ROAD);
- the cases of TEST2 that show that a rule gives no error: a case with no mark for each such rule that `../language/values-and-ownership.md` and `../language/types-and-checking.md` name (VAL13; TYP9, point 6);
- the 13 corpus check cases and the check twin of `destructure-rest` (section 10);
- the three check cases of the ownership lab (section 10.5);
- the check cases of M5 (section 15).

### 4.5 The cases of the rows of SYN14

A **row case** is a check case of a row of SYN14 (TEST2). `../language/typescript-forms.md`, section 2.8 (CD-tsforms-10), gives its files, its plain text, the cases of each row and the six steps of its test. This section says how the runner fits them in (CD-testing-56).

1. **The name.** A check case is a row case when its name is `syntax-<key>` or `syntax-<key>-<n>`, where `<key>` starts with `ts-` or is `lambda-parameter` or `lambda-result-type`, and `<n>` is a number from 1 with no leading zero. A key never ends with a digit, so the name gives its key. A row case whose key is not a key of `TS_LINES` is an error of the suite.
2. **The files.** A row case is a folder. It holds `case.cn` and `expected.message`. It holds `expected.fixed` when the diagnostic of the row has a fix, and `expected.fixed2` when it has two. It holds `expected.safe`, one line and a line feed (`1` or `2`), when one of these fixes is safe. It also holds the other modules of rule 4 of that section. Of the check cases, only a row case holds files whose names start with `expected.`.
3. **The steps.** Step 4 of section 6.2 builds a row case with the plain text of its `case.cn` in place of that file, and compares the diagnostics with the marks of the case by section 4.3. A mark ends its line, so the lines are those of `case.cn`. That comparison is step 1 of the test. Then the runner runs steps 2 to 6 of the test on the same build. Step 4 of the test builds the folder once more for the safe fix, with `Goal::Copies` and with the fixed text in place of `case.cn`. The case passes when every step passes.
4. **The set of row cases.** For each key of `TS_LINES`, let `n` be the largest of the number of its lines, the number of its samples in `TS_SAMPLES`, and 2 for `ts-record-type`. When `n` is 1, the key has the one folder `syntax-<key>`, or the folders `syntax-<key>-1` to `syntax-<key>-<m>` with `m` at least 2. When `n` is 2 or more, it has the folders `syntax-<key>-1` to `syntax-<key>-<m>` with `m` at least `n`. The numbers have no gap, and a key never has both forms. Step 1 of section 6.2 checks this (section 3.4, test 9), and a key that breaks it is an error of the suite. The runner cannot count the further cases of rule 2 of that section, which make `m` larger than `n`; the review of the row checks them. Until `tests/gates/met.txt` names `m3` (section 14.2), a key with no row case is skipped.
5. **The report.** After the pairs of section 4.3, a failed row case lists each failed step of the test on its own line, indented by two spaces:
   - `code: no diagnostic in case.cn` or `code: <name> is not a code of the row` (step 2);
   - `message: expected "<text>", got "<text>"`, with each line feed of a text written as the two characters `\` and `n` (step 2);
   - `fix <k>: line <n>: expected "<line>", got "<line>"` for the first line that differs from `expected.fixed` (`k` is 1) or `expected.fixed2` (`k` is 2), with `none` without quotes for a missing line; `fix <k>: missing` when the diagnostic has no fix `k`; `fix <k>: unexpected` when it has a fix `k` and the case has no file for it (step 3);
   - `safe fix: expected <k>, got <j>`, where `<k>` is the number in `expected.safe` and `<j>` the numbers of the fixes with the mark "safe", separated by one space; each is `none` when there is no such fix (step 3);
   - `safe <k>: the row is reported again at case.cn:<line>` (step 4);
   - `node: no <kind> node holds the primary span` (step 5);
   - `sample: <file> does not hold the code of the sample` (step 6).
6. **`--bless`** never writes a file of a row case (section 5.8).

### 4.6 Cases of client diagnostics

A diagnostic whose producer is `H`, `A`, `B` or `C` in the code table needs a client operation, not only `Goal::Copies` (`../language/diagnostics.md`, section 8.1; TEST2). Its check case is a folder with its own `canoa.json` and `command.txt`. The one line of `command.txt` is `check`, `check --compile` or `build`, followed by a line feed. It selects the CLI command and no other arguments. The runner adds `--message-format json`. The case can hold the native manifests, host files, `tsconfig.json`, recorded API files and output manifests that its operation reads, at their real project paths. These files are fixtures, not source modules. These are the only additional files of a client case. (CD-testing-58)

Step 4 of section 6.2 copies the case to a fresh folder under `target/conformance/check/<case>/` and runs the binary `canoa` of the same workspace build there with `canoa_host::run`, with no time limit. CI builds `canoa_cli` in the same profile as the runner before it starts the suite. The runner finds that binary beside itself. It parses the JSON `diagnostic` messages of `cli-and-projects.md`, section 3.8, and compares their file, line and code with the marks by section 4.3. It does not also run `Goal::Copies` or the separate tool check of section 10.5: the command already performs those steps. Diagnostic paths are resolved from the scratch root and then made relative to the case folder. The command never changes the fixture in the repository. A failure message, malformed JSON or an unexpected diagnostic fails the case. The command's exit status follows TOOL5 from its reported diagnostics; a different status fails the case. A case of `target-not-checked` uses a target whose required native project file is absent (`../language/interop.md`, section 12.1, rule 2), so it does not depend on a missing tool in CI.

The suite holds these client cases:

| Producer | Command and fixtures | Marks |
| --- | --- | --- |
| `H` | `check` with Cargo profiles, or a native manifest missing one required dependency | `rust-panic-abort` or `native-dependency-missing` at the configured target in `canoa.json` |
| `H` | `build` with an output manifest owned by another root, or another manifest below a Swift or Kotlin source root | `two-output-roots` at the target key |
| `A` | `check` with a missing `.canoa/api/<target>.txt`, or a recorded API whose entry differs | `api-file-missing` or `api-changed` at the place specified by the code table |
| `B` | `check` with TypeScript target text or an unavailable or unsupported TypeScript installation | `target-text-error`, `target-text-warning`, `typescript-not-checked` or `typescript-version-unsupported` |
| `C` | `check --compile` for one target, with host files or without its required native project file | `target-text-error`, `target-text-warning` or `target-not-checked` |

A mark can stand in a native file as section 4.2 permits; a warning about a project or a missing tool is marked in `canoa.json`. Test 8 of section 3.4 counts these marks too. A client case with a one-target command is selected only when that target is selected. All three hosts run the cases for their supported targets (TEST6).

## 5. The conformance suite

### 5.1 Layout

```text
tests/
  conformance/
    skip.json                     the only way to turn a case off (section 5.6)
    package.json                  the npm packages of the suite: tsc versions, foreign-value cases
    package-lock.json
    run/
      <area>/
        <name>/
          main.cn | main.canoa    the entry module
          *.cn, *.canoa, */       helper modules
          expected.txt            standard output, byte for byte
          expected.end            when the end is not exit: 0
          args.txt                when the case takes arguments
          engines.txt             when the case also runs on Bun
          copies.txt              the output of canoa check --copies (from M2)
          canoa.json              when the case configures targets or a dependency
          host/<target>/          host files of a host-form extern, modules of ts:./ imports
          main.ts                 a hand-written TypeScript entry that imports a Canoa module (FFI8)
          package.json            the npm packages of a foreign-value case
  check/                          the check cases (section 4)
  format/                         the formatter cases (section 3.5)
  random/
    seeds.txt                     the seeds of the random programs (section 8.3)
  gates/
    m1.txt ... m6.txt             the gate lists (section 15)
    met.txt                       the steps whose gate is met (section 14.2)
```

### 5.2 A sample case

`tests/conformance/run/traps/index-in-loop/main.cn`:

```canoa
export fn main() {
  const xs = [10, 20, 30]
  let total = 0
  let i = 0
  while (i <= xs.length) {
    total += xs[i]
    print(total)
    i += 1
  }
}
```

`expected.txt` (each line ends with a line feed):

```text
10
30
60
```

`expected.end`:

```text
trap: index out of range
```

`copies.txt` (from M2; the program has no copy):

```text
0 copies
```

### 5.3 The files of a case

| File | Format | Required |
| --- | --- | --- |
| `main.cn` or `main.canoa` | the entry module; it holds `export fn main` (MOD3). Not both | yes, except in a case of the area `tests` (section 5.9) and in a case with `main.ts` |
| helper modules | `.cn` or `.canoa` files and folders of modules beside `main` | no |
| native files | `.rs`, `.swift` and `.kt` files outside `host/`, which a module imports by a relative path (`../language/interop.md`, section 5.1, rule 7). On these targets the case uses the project of one case (section 6.3) | no |
| `expected.txt` | the bytes of standard output. An empty output is an empty file | yes |
| `expected.end` | one line and a line feed: `exit: <code>` with the code in decimal, or `trap: <text>` (section 1). With no file the end is `exit: 0`. A file that holds `exit: 0` is an error of the case (CD-testing-14) | no |
| `args.txt` | the arguments, one argument for each line, UTF-8, each line ended by a line feed. An empty line is an empty argument. With no file there is no argument | no |
| `engines.txt` | one engine for each line: `node`, `bun`. With no file the case runs on `node` only (TEST1). (CD-testing-8) | no |
| `copies.txt` | the first line of each entry of `canoa check --copies` and its summary line, in its order (`../language/values-and-ownership.md`, section 11.4, CD-ownership-30). Required from M2 | from M2 |
| `canoa.json` | the root `canoa.json` of the case (PRJ1), with `"src": "."`. With no file the runner gives the text of section 6.3 | no |
| `host/<target>/` | the host files of a host-form `extern` on that target and the modules of `ts:./` imports (TEST1); a Rust, Swift or Kotlin case uses the project of one case (section 6.3) | no |
| `main.ts` | a hand-written TypeScript file that imports Canoa modules of the case by their output names (`./todos.cn.ts`; FFI8). It is the entry of the case: the entry file of section 6.3 imports it, and its top-level code runs. A case with `main.ts` has no `main.cn` or `main.canoa`, and its `canoa.json` configures the target `ts` only. (CD-testing-50) | no |
| `package.json` | the npm packages of a foreign-value case (TEST1): `{ "private": true, "type": "module", "dependencies": { ... } }` with exact versions. Each of its dependencies stands with the same version in the `devDependencies` of `tests/conformance/package.json`, which the runner installs one time for the suite (section 6.4); step 1 of section 6.2 checks this, and a difference is an error of the case. (CD-testing-51) | no |

A file of another name in a run case folder is an error of the case; section 4.1 gives the files of a check case. (CD-testing-9)

The name of a case, the last part of its case path without the extension of a one-file check case, matches `[A-Za-z0-9_-]+`, so the key of an equivalence table keeps its capital letters (section 5.11). Two names of one area never differ only in the case of their letters, because the file systems of macOS and Windows do not tell them apart. Step 1 of section 6.2 checks both rules. (CD-testing-52)

There is no `stdin.txt`: no function of 0.1 reads standard input (TEST1). There is no `expected.stderr`: the runner compares only the first line of standard error, for a trap (TEST1). A case whose output depends on a point of G10 is not allowed (TEST1); its reviewer rejects it.

### 5.4 The areas

The area of a case is the subject that it tests. The list is closed; a new area is a change of this chapter. (CD-testing-10)

| Area | Subject |
| --- | --- |
| `syntax` | lexical rules, statements, expressions, `.canoa` and both extensions (SYN, grammar) |
| `numbers` | `int`, `float`, the fixed-width types, the operator tables, the index rule, the number text (NUM) |
| `text` | strings, `char`, `Bytes`, templates, the text of a value (STR) |
| `values` | records, arrays, maps, sets, tuples, value semantics, `&` (VAL) |
| `types` | enums, `match`, optionals, narrowing, generics, capabilities (TYP) |
| `functions` | functions, lambdas, `impl`, function values |
| `modules` | imports, exports, visibility, module state (MOD, VAL8) |
| `order` | the order of evaluation (VAL12, point 6) |
| `errors` | `Result`, `try`, `Error` (ERR1, ERR5) |
| `traps` | each trap kind and the end of the program (ERR2, ERR3) |
| `async` | `async`, `await`, `spawn`, `Task.all`, the failure of a task (ASY) |
| `tests` | `test` blocks and the output of `canoa test` (MOD4; section 5.9) |
| `ownership` | the cases of the ownership lab and of the newer rules (TEST7) |
| `ffi` | `extern`, raw text, `#if`, the boundary (FFI1 to FFI4, FFI8 to FFI11) |
| `foreign` | foreign TypeScript values (FFI5a, FFI7) |
| `prelude` | the equivalence tables of the prelude keys (STD2) |
| `std` | the `std` modules of 0.1 and their equivalence tables (STD2 to STD4) |
| `corpus` | the programs of the POC corpus (section 10) |

### 5.5 The rules of the suite

1. At least one run case in ten has its entry in `main.canoa`. At least one run case has modules with both extensions (TEST1). A test of `canoa_conformance` counts this on the whole suite. (CD-testing-11)
2. A case that needs a caught trap in a task is `unsupported` on Swift by ERR3, point 5 (TEST1).
3. Every case runs on the four targets unless `skip.json` or its `canoa.json` says otherwise. A case whose `canoa.json` configures fewer targets runs on those targets; it needs no entry in `skip.json`.
4. A case never prints a value that comes from outside (G10, point 11): no clock, no environment value, no network.
5. No Canoa file of a run case holds `Rc<` or `Arc<` at the start of a line or after a character that is not a letter, a digit or `_`. This holds in a name, a string, a comment and raw text. So the `Rc` check of the gate of M2 (section 15) meets only text that a printer or the runtime writes. A host file may hold them, and that check does not read host files. A case that needs a native type such as `Rc<T>` for an `extern type` (TYP12) names a type of a host file in the entry. Step 1 of section 6.2 checks this rule, and a file that breaks it is an error of the case (TGT3, ROAD).

### 5.6 `skip.json`

`tests/conformance/skip.json` is the only way to turn a case off on a target (TEST1). Its schema (CD-testing-12):

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "array",
  "items": {
    "type": "object",
    "additionalProperties": false,
    "required": ["case", "target", "kind", "reason"],
    "properties": {
      "case": { "type": "string", "pattern": "^conformance/run/[a-z]+/[A-Za-z0-9_-]+$" },
      "target": { "enum": ["ts", "rust", "swift", "kotlin"] },
      "kind": { "enum": ["unsupported", "xfail"] },
      "decision": { "type": "string", "pattern": "^[A-Z]+[0-9]+[a-z]?(, point [0-9]+)?$" },
      "issue": { "type": "string", "pattern": "^https://" },
      "reason": { "type": "string", "minLength": 1 }
    },
    "allOf": [
      { "if": { "properties": { "kind": { "const": "unsupported" } } }, "then": { "required": ["decision"], "not": { "required": ["issue"] } } },
      { "if": { "properties": { "kind": { "const": "xfail" } } }, "then": { "required": ["issue"], "not": { "required": ["decision"] } } }
    ]
  }
}
```

- The entries are sorted by `case` as UTF-8 bytes, then by `target` in the order `ts`, `rust`, `swift`, `kotlin`. A pair (`case`, `target`) stands at most one time.
- An entry whose case does not exist is an error. A file that breaks the schema or the order is an error. Each error ends the run with exit code 2.
- `unsupported`: the case cannot run on the target, and the decision says why. The runner does not build the case for that target.
- `xfail`: the case is expected to fail on the target, because of a bug with an open issue. The runner builds and runs it. An `xfail` that passes fails the run (TEST1).
- A missing toolchain fails the run (TEST1). Nothing else skips.

A sample:

```json
[
  {
    "case": "conformance/run/ownership/c15",
    "target": "swift",
    "kind": "unsupported",
    "decision": "ERR3, point 5",
    "reason": "A trap in a task always stops the process on Swift; the case catches it."
  }
]
```

### 5.7 The modes

Every run case is built and run in three modes (TEST1, G11):

| Mode | `BuildOptions` | What it checks |
| --- | --- | --- |
| `normal` | `debug: true`, `ownership: true`, `facts: FactsMode::Inferred`, `probe: false` | the program |
| `ownership-off` | as `normal`, with `ownership: false` | the marks of the ownership pass (TEST7, point 1) |
| `facts-conservative` | as `normal`, with `facts: FactsMode::Conservative` | that no fact changes a meaning (MOD7) |

`debug: true` is the default build mode `--debug` of TEST1 (TOOL5).

The three results must be equal, and equal to the golden files. The probe modes of TEST7, point 3 are in section 8.2. Before M2 the three modes give the same code, because the pass and the facts have only their plain forms (`architecture.md`, section 20.1); the runner still runs them from M2 on, and the gate of M1 runs `normal` only (section 11). (CD-testing-13)

### 5.8 `--bless`

`canoa_conformance --bless` writes golden files (TEST1). For each selected run case (CD-testing-14):

1. Run the case on every variant and engine of every configured target, in every selected mode. A target where `skip.json` marks the case `unsupported` or `xfail` takes no part: an `xfail` target is expected to give another result.
2. A case of the area `tests` follows section 5.9. For every other case, when every run of step 1 gives the same standard output and the same end:
   - write `expected.txt` with that output;
   - write `expected.end` with that end, or remove `expected.end` when the end is `exit: 0`;
   - from M2, write `copies.txt` with the copies text of section 6.6, item 4.
3. Else write nothing for that case, and report each target with its result.

`--bless` never writes a file of a `check` case and never writes `skip.json`. A blessed golden file is reviewed as code. A copy in, copy out is listed only for a place whose type is neither plain nor a handle (`../language/values-and-ownership.md`, section 11.1; lead decision L15). Case C09c (`bumpTwice(&counter)` with an `int`) has the mark and W1 but no copy entry. For the cases of the ownership lab the reviewer compares `copies.txt` with the tables of `../language/values-and-ownership.md`, section 12 (section 13.5 there).

### 5.9 The case of `canoa test`

A case of the area `tests` holds modules with `test` blocks and no `main.cn` or `main.canoa`, so its package is a library (MOD3). The runner builds the test program of the case on each target with `EmitOptions::tests` on; its start function is `cn_test_main` of the test entry of the case (section 6.3; `../language/execution.md`, section 8.3). For each variant, engine and mode, the runner runs the test program by the steps 1 to 5 of section 8.6 there: the first run gets the case id as its only argument, and a later run gets the case id and the name of the test to start at. That gives the result of each test on that run of the target. Then (CD-testing-15):

1. All variants, engines and modes of one target must give the same results. Else the case fails, and the report names the runs that differ.
2. From the results of each target, the runner makes the text of `canoa test` by steps 6 and 7 of section 8.6 there and by section 9 of this chapter. The case passes when that text is `expected.txt` byte for byte, and its exit code, 0 or 1, gives the end `exit: <code>`, which must be the expected end.
3. `--bless` writes that text to `expected.txt` and that end to `expected.end` (none for `exit: 0`) when item 1 holds, and `copies.txt` as for every run case. The end of a `tests` case is never `trap:`: a trap inside a test is a `FAILED` line (`../language/execution.md`, section 8.5).

So the output of `canoa test` itself, with the comparison across targets, is part of the suite. The six cases of the gate of M3 and the case of M5 are of this kind (section 15).

### 5.10 The cases of the index rule

Three run cases show that the fast form of the index rule gives the output of its plain form (R1-044). Each holds the functions of `../language/numbers-and-text.md`, section 3.3.7 and one call:

| Case | Call in `main` | `expected.txt` | `expected.end` |
| --- | --- | --- | --- |
| `run/numbers/index-rule-sum/` | `print(sum([1, 2, 3], int.MAX, int.MAX))` | empty | `trap: index out of range` |
| `run/numbers/index-rule-scaled/` | `print(scaled([1, 2, 3], int.MAX, int.MAX, 0))` | empty | `trap: index out of range` |
| `run/numbers/index-rule-put/` | `let ys = [1, 2, 3]`, then `put(&ys, 1073741824, 1073741824)` and `print(ys)` | empty: no line of `f` | `trap: index out of range` |

The case `index-rule-put/main.cn`:

```canoa
fn f(): int {
  print("f ran")
  return 1
}

fn put(&ys: int[], p: int, q: int) {
  if (p < 0 || q < 0) { return }
  ys[p * q] = f()
}

export fn main() {
  let ys = [1, 2, 3]
  put(&ys, 1073741824, 1073741824)
  print(ys)
}
```

`1073741824` is 2^30, so `p * q` is 2^60: above the range of `int`, inside the 64-bit word. The unit test of section 3.3 shows the marks; these cases show the output.

### 5.11 The equivalence tables

Each key of the prelude and of `std` has an equivalence test (STD2; `../language/prelude-and-std.md`, section 2.5). It is a run case (CD-testing-16):

- path: `run/prelude/<key>/` for a prelude key and `run/std/<key>/` for a `std` key, where `<key>` is the key with `.` replaced by `-` (`run/prelude/string-split/`);
- `reference.cn`: the portable implementation of the key in Canoa. It is never shipped (STD2);
- `main.cn`: a table of inputs as an array literal. For each row it calls the intrinsic and the reference, prints the text of the result of the intrinsic on one line, and calls ``assertEqual(`${actual}`, `${expected}`)`` with the result of the reference as `expected`. The texts are compared, not the values, so a `NaN` result equals a `NaN` result (`NaN == NaN` is false);
- `expected.txt`: the lines of the results.

So one run checks the intrinsic against the reference on each target (the `assertEqual` traps on a difference), and the golden file checks the four targets against each other.

The rows of the table:

1. the edge values of the parameter types: for `int` 0, 1, -1, `int.MAX`, `-int.MAX`; for `float` 0, -0, `NaN`, `Infinity`, `-Infinity`, the smallest subnormal; for `string` the empty text, an ASCII text, a text with a scalar above U+FFFF, a text with a combining mark;
2. the inputs where the key traps, each in a row of its own case `run/prelude/<key>-traps/` (one call for each case, because a trap ends the program): `Math.floor(NaN)`, `split` with an empty separator, `toFixed` and `repeat` out of range (R1-045);
3. for a key with the state "same name, listed difference" of STD1, every input that the table of `../language/prelude-and-std.md`, section 15 prints for that key;
4. for a key with a callback, a row whose callback records its calls into a `let` array, printed after the call, except the comparator of `sort(cmp)` and `toSorted(cmp)` (G10, point 7).

An intrinsic whose result is a `float` from a function that G10, point 3 names prints `toFixed(10)` of the result and compares the `toFixed(10)` texts, so the last bit is not printed and not compared.

### 5.12 The tables of numbers and text

These run cases come from the number lab (`canoa/labs/number-tower/cases/`):

| Case | Content | Step |
| --- | --- | --- |
| `run/numbers/float-text-1000/` | the text of 1,000 `float` values: the 285 float texts of the lab and 715 values from SplitMix64 with seed 1 over all bit patterns that are finite (ROAD, gate of M1) | M1 |
| `run/numbers/edges/` | the 2,945 edge cases of `edges.in` with the results of `edges.expected` | M2 |
| `run/numbers/int-parse/` | the 109 texts of `parse.in` through `int.parse` | M2 |
| `run/numbers/float-parse/` | the 109 texts of `parse.in` through `float.parse` | M3 |
| `run/numbers/fixed-width-table/` | each fixed-width type, each operator, 200 pairs from SplitMix64 with seed 1 for each pair of type and operator (ROAD, gate of M3) | M3 |
| `run/numbers/random-26273/` | the 26,273 random cases of the lab | M3 |

Each case holds its inputs as array literals in helper modules made by `canoa/labs/number-tower/gen.ts`, and its `expected.txt` is the lab output, checked against the lab results of five runtimes. An array literal has at most 500 elements and is the result of a function of its own (for example `fn part12(): int[] { return [3, 7, 11] }`), so no generated function passes the 64 KB limit of a JVM method. A row of the NUM tables that the lab never ran lands with a case of its own (R1-053). (CD-testing-17)

The case `float-text-1000/` is the exception: the language of M1 has no array (ROAD), so the case holds no array literal. Its `main.cn` has ten functions `part0` to `part9` of 100 `print` calls each, one value for each call. A value is a `float` literal with 17 significant digits, `-0.0`, `float.NaN`, `float.Infinity` or `-float.Infinity`. `main` calls the ten functions in order.

### 5.13 Other cases that the suite must hold

- the order of evaluation: one run case for each row of the table of `../language/values-and-ownership.md`, section 5.2, in `run/order/` (VAL12, point 6);
- the traps: one run case for each first line of `../language/execution.md`, section 5.2, in `run/traps/`; the trap cases of the gates of M1 and M2 are among them (section 15);
- the new cases of section 10.5 and the cases of the gates of section 15.

## 6. The runner `canoa_conformance`

### 6.1 The command line

CI runs the runner as `cargo run --release -p canoa_conformance -- <arguments>` (`architecture.md`, section 4.4). The arguments (CD-testing-18):

| Argument | Meaning | Default |
| --- | --- | --- |
| `<filter>...` | case paths or prefixes of case paths (section 1): `conformance/run/numbers`, `check/ownership-c09b.cn`. A filter that selects no case is an error | every case |
| `--target <t>` | a target; it can repeat | the four targets |
| `--mode <m>` | a mode of section 5.7 or 8.2; it can repeat | every mode |
| `--list <file>` | select the cases that a gate list names (section 15) | none |
| `--bless` | write golden files (section 5.8) | off |
| `--random <file>` | run the random programs of the seeds in the file (section 8.3) | none |
| `--random-search <first> <count>` | run the random programs of `count` seeds from `first`, and print each seed that finds a difference | none |
| `--bench [<workload>...]` | run the benchmarks of section 12 instead of the cases | none |
| `--jobs <n>` | the number of builds and runs at one time | the thread count of `canoa_host` |
| `--json <path>` | where to write the JSON report | `target/conformance/report.json` |

The runner reads the repository from the working folder, which must be the root of the repository.

### 6.2 The steps

The runner runs these steps (CD-testing-19):

1. **Read the suite.** Read `tests/conformance/skip.json`, `tests/conformance/package.json`, every run case folder and every check case. Check each run case by section 5.3 (its files, its name and its `package.json`) and its Canoa files by section 5.5, rule 5, each check case by section 4.1 (its files) and by section 5.3 (its name and its `package.json`), the row cases of SYN14 by section 4.5, the `canoa.json` of each case by section 6.3, `skip.json` by section 5.6, and each mark by section 4.2. Any error ends the run with exit code 2. The check of section 6.3 includes the platforms `node` and `jvm`; another platform is an error of the case. A check case with a mark `target-text-error` or `target-text-warning` configures exactly one target; another number is an error of the case (exit code 2).
2. **Select.** Take the cases that the filters and `--list` select. Sort the run cases by case path, as UTF-8 bytes, and give each its case id (section 1). A check case with a mark `target-text-error` or `target-text-warning` is selected only when its target is selected.
3. **Find the tools.** For each selected target, find the tools of section 6.4 with `canoa_host` (`architecture.md`, section 13.2). A missing tool ends the run with exit code 2 and names the tool (TEST1, TEST6).
4. **Check cases.** For a client case, run section 4.6. For every other selected check case, in parallel: make one workspace, give it the files of the case and its root `canoa.json` (section 4.1), call `set_missing_folders` as section 4.1 says, build with `Goal::Copies`, for a case of section 10.5 whose build has no error, run the tool check of that section, and compare by section 4.3. A row case of SYN14 gets the plain text of its `case.cn` in place of that file, and then runs the steps of section 4.5, item 3.
5. **Compile the run cases.** For each selected run case and each selected mode, in parallel: make one workspace for the case (`architecture.md`, section 12.8), give it the files of the case and its root `canoa.json`, and build with `Goal::Emit` for each configured target where the case is not `unsupported`. `EmitOptions::namespace` is the case id (`Some("c0042")`), except for a case with host files on Rust, Swift or Kotlin, where it is `None` (section 6.3), and each printer turns it into the name space of section 6.3. `EmitOptions::tests` is on for a case of the area `tests` (section 5.9). `BuildOptions` come from the mode (sections 5.7 and 8.2). When the Kotlin variant `android` runs (section 6.4), Kotlin is built one more time with the platform `android` in place of the platform of the root `canoa.json`. From M2, in the mode `normal`, the runner also builds with `Goal::Copies`. A case whose build has an error fails with its diagnostics and is left out of the native projects of that mode. A warning or a hint does not fail a run case: the marks of check cases test them (section 4).
6. **Write the native projects.** For each pair of mode and target, write one native project under `target/conformance/<mode>/<target>/`, and for the Kotlin variant `android` under `target/conformance/<mode>/kotlin-android/`, by section 6.3: the files of every case of step 5 that has that target, each in its name space, one copy of the runtime, the entry file, and the files of section 7. The files are written with `canoa_host::apply`, so an unchanged file keeps its time and the native tool does not build it again (`architecture.md`, section 13.1). A case with host files on Rust, Swift or Kotlin is left out of the shared project and gets the project of one case (section 6.3), built by step 7.
7. **Build.** Build every variant of every native project (section 6.4), up to `--jobs` at one time. When a build fails:
   1. Map each error of the native tool to a case by its file path: the folder or the prefix of the name space (section 6.3).
   2. When every error maps to a case, mark each such case failed with the first five lines of its errors, remove it from the project, and build again.
   3. When an error maps to no case (an error in the runtime or in the entry file), every case of that project fails with that error.
8. **Run.** For each case, mode, target, variant and engine, start one run: the program of the variant, with the case id as the first argument and the lines of `args.txt` after it (for a case of the area `tests`, the arguments of section 5.9), in the folder of the native project, with empty standard input and the time limit of section 6.5 (`canoa_host::run`). Up to `--jobs` runs at one time. A case in the project of one case runs its program in that project with the lines of `args.txt` and no case id (section 6.3).
9. **Compare** each case by section 6.6.
10. **Report** by section 6.7, and end with the exit code of section 6.7.

### 6.3 The native project of a target

One native project holds every case of one mode for one target (TEST1). Each case is in its own name space; one entry file chooses the case by the first argument; the runtime of the target is in the project one time (TGT6). (CD-testing-20)

The root `canoa.json` that the runner gives a run case with no `canoa.json` (CD-architecture-29):

```json
{
  "src": ".",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "Conformance" },
    "kotlin": { "package": "conformance", "platform": "jvm" }
  }
}
```

The case folder is the source folder. When it holds a `main.cn` or `main.canoa` that declares `main`, the package is a program with that entry module; otherwise it is a library (MOD3). `Conformance` is the Swift module of the native project, and `conformance` is the Kotlin base package of every case. A case with its own `canoa.json` uses these two values and the platforms `node` of `ts` and `jvm` of `kotlin` for the targets that it configures, because the runtime text depends on them (CD-ts-39; `../targets/kotlin.md`, section 12.1, rule 4); step 1 of section 6.2 checks them. (CD-testing-53)

**The name space.** `EmitOptions::namespace` is the case id. With it set, each printer prints every module of the case inside the name space of the table below, and step 7 writes the project files of the case inside it too: `cn_rec`, the test entry `cn_test` (with `EmitOptions::tests`) and, on Rust, the module tree of the case. The runtime stays outside every name space. Step 7 then writes the whole runtime of the target: every part, also each part with a native dependency, with the text of a test build (TEST1; TGT6, the exception of the runner). So each runtime file has the same bytes for every case, and the native project lists the native dependencies of the runtime (section 7). The runner writes each runtime file one time. When two cases give two texts for one runtime file, the run ends with exit code 2, because a printer is wrong. (CD-testing-20)

**The project of one case.** Three builds use a native project that holds one case and no name space: a run case with host files on `rust`, `swift` and `kotlin`; a workload of the benchmark harness (section 12.2); and the tool check of a check case (section 10.5). FFI2 reaches a host function by a fixed name on these three targets (`crate::host`, a top-level name of the one Swift module, the Kotlin package of `canoa.json`), so two cases with host files cannot share a project. The build sets no `EmitOptions::namespace`, so step 7 writes the files of a user build, with the runtime parts that the case uses (TGT6). The project holds the files of section 7, the outputs, the host files at the places of `../language/interop.md`, section 3.2 (on Rust `src/host.rs`, and `mod host;` in the crate root), and an entry file that calls the start function or the test start function of the case with every argument and no case id. The tool check of section 10.5 writes no entry file and uses the library forms of that section. The project of a run case is `target/conformance/<mode>/<target>-<id>/`. It is built by section 6.4, and its program runs with the lines of `args.txt` and no case id. On `ts` a case with host files stays in the shared project: its host files and the modules of its `ts:./` imports stand in `cases/<id>/`, beside its module files. (R5-131)

For the case `c0042`:

| Target | Files and names of the case | Runtime and entry file | Start function | Test start function |
| --- | --- | --- | --- | --- |
| `ts` | the folder `cases/c0042/`: `main.cn.ts` and the other module files, `cn_test.ts`, and the `main.ts` of the case | `cn_rt.ts` and `entry.ts` at the root of the project | `cn_main` of `cases/c0042/main.cn.ts` | `cn_test_main` of `cases/c0042/cn_test.ts` |
| `rust` | the folder `src/canoa/c0042/`: the module files, `cn_rec.rs`, `cn_test.rs`, and `cn_root.rs` with the inline modules of the case; the module `canoa::c0042` | `src/canoa/cn_root.rs`, `src/canoa/cn_rt.rs` and `src/main.rs` | `canoa::c0042::main::cn_main` | `canoa::c0042::cn_test::cn_test_main` |
| `swift` | the prefix `c0042_` on every top-level name, also on `public` names, and on every file name (TEST1, issue 23): `Sources/Conformance/c0042_main.cn.swift`, `c0042_cn_rec.swift`, `c0042_cn_test.swift` | `Sources/Conformance/cn_rt.swift` and `Sources/Conformance/main.swift` | `c0042_cnMain` | `c0042_cnTestMain` |
| `kotlin` | the package `conformance.c0042` before the package of each module, in the folder `src/conformance/c0042/`: `main.kt` in the package `conformance.c0042.main`; `cn_rec.kt` and `cn_test.kt` in the package `conformance.c0042` | `src/conformance/cn_rt.kt` in the package `conformance`, and `src/conformance/Entry.kt` | `conformance.c0042.main.cnMain` | `conformance.c0042.cnTestMain` |

The start functions have the signatures of `../language/execution.md`, section 3.5, and the test start functions have the same signatures (`cli-and-projects.md`, section 8.2). A case of the area `tests` has a test start function and no start function. A case with `main.ts` has neither: the entry file imports its `main.ts`. The folder or the prefix of the case id maps an error of a native tool to its case (section 6.2, step 7).

The entry file of each target, for three cases: `c0001` with `main.cn`, `c0002` of the area `tests`, and, on TypeScript only, `c0003` with `main.ts`.

TypeScript, `entry.ts`:

```ts
const id: string = process.argv[2] ?? "";
process.argv.splice(2, 1);
switch (id) {
  case "c0001": (await import("./cases/c0001/main.cn.ts")).cn_main(); break;
  case "c0002": (await import("./cases/c0002/cn_test.ts")).cn_test_main(); break;
  case "c0003": await import("./cases/c0003/main.ts"); break;
  default: process.stderr.write(`canoa-conformance: unknown case ${id}\n`); process.exitCode = 2;
}
```

`process.argv.splice(2, 1)` removes the case id, so `process.args()` of the case is the same on every target (TEST1; G10, point 11).

Rust, `src/main.rs`. It includes the root file at the root of the crate, so the tree is `crate::canoa`, as the generated code expects (`../language/interop.md`, section 11):

```rust
#![forbid(unsafe_code)]
include!("canoa/cn_root.rs");

fn main() -> std::process::ExitCode {
    let mut all = std::env::args_os();
    let program = all.next().unwrap_or_default();
    let id = all.next().unwrap_or_default();
    let args = std::iter::once(program).chain(all);
    let status = match id.to_str().unwrap_or("") {
        "c0001" => canoa::c0001::main::cn_main(args),
        "c0002" => canoa::c0002::cn_test::cn_test_main(args),
        other => { eprintln!("canoa-conformance: unknown case {other}"); 2 }
    };
    std::process::ExitCode::from(status as u8)
}
```

The runner writes `src/canoa/cn_root.rs` in the form of `architecture.md`, section 11.4: the attributes of TGT3; `pub mod canoa {`; the items that the Rust root file of step 7 holds besides the modules of the build unit, one time (the module `cn_rt`, and the root function `cn_isolate` in the form of `../targets/rust.md`); one line for each case, in the order of the case ids; and `}`. Without the attributes, `-D warnings` rejects the generated code; with a second `pub mod canoa` around the file, the paths `crate::canoa::...` of the generated code fail. A sample:

```rust
#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]
#[forbid(unsafe_code)]
pub mod canoa {
    pub mod cn_rt { include!("cn_rt.rs"); }
    // the other root items of the Rust tree, such as `cn_isolate` (../targets/rust.md)
    pub mod c0001 { include!("c0001/cn_root.rs"); }
    pub mod c0002 { include!("c0002/cn_root.rs"); }
}
```

The `cn_root.rs` of a case holds its inline modules, with paths relative to the folder of the case. For `c0002`, whose module is `todo.cn`:

```rust
pub mod cn_rec { include!("cn_rec.rs"); }
pub mod cn_test { include!("cn_test.rs"); }
pub mod todo { include!("todo.cn.rs"); }
```

Swift, `Sources/Conformance/main.swift`:

```swift
import Foundation
let all = CommandLine.arguments
let id = all.count > 1 ? all[1] : ""
let args = Array(all.prefix(1)) + all.dropFirst(2)
let status: Int32
switch id {
case "c0001": status = await c0001_cnMain(args)
case "c0002": status = await c0002_cnTestMain(args)
default:
  FileHandle.standardError.write("canoa-conformance: unknown case \(id)\n".data(using: .utf8)!)
  status = 2
}
exit(status)
```

Kotlin, `src/conformance/Entry.kt`:

```kotlin
package conformance

import kotlin.system.exitProcess

fun main(args: Array<String>) {
    val rest = args.copyOfRange(minOf(1, args.size), args.size)
    val status = when (args.getOrNull(0)) {
        "c0001" -> conformance.c0001.main.cnMain(rest)
        "c0002" -> conformance.c0002.cnTestMain(rest)
        else -> { System.err.println("canoa-conformance: unknown case ${args.getOrNull(0)}"); 2 }
    }
    exitProcess(status)
}
```

An unknown case id writes `canoa-conformance: unknown case <id>` to standard error and ends with status 2. The arguments after the case id go to the start function, or to the test start function, which takes the name of a test as its one argument (`../language/execution.md`, section 8.3).

### 6.4 The commands of each target

The runner runs these commands in the folder of each native project. CI installs the versions of section 14.3; that section also says which versions were run on the machine where this chapter was written. (CD-testing-21)

| Target | Variant | Build or check | Run |
| --- | --- | --- | --- |
| `ts` | oldest | `node <suite>/node_modules/tsc-oldest/bin/tsc -p tsconfig.json` | none: `tsc` only checks (`noEmit`) |
| `ts` | newest | `node <suite>/node_modules/tsc-newest/bin/tsc -p tsconfig.json` | `node entry.ts <id> <args>`; with `bun` in `engines.txt` also `bun entry.ts <id> <args>` |
| `rust` | 1.98 | `cargo +1.98 build --target-dir target-1.98` with `RUSTFLAGS="-D warnings"` | `target-1.98/debug/canoa-conformance <id> <args>` |
| `rust` | stable | `cargo +stable build --target-dir target-stable` with `RUSTFLAGS="-D warnings"` | `target-stable/debug/canoa-conformance <id> <args>` |
| `swift` | default | `swift build --no-color-diagnostics -c debug -Xswiftc -warnings-as-errors` | `.build/debug/Conformance <id> <args>` |
| `swift` | mainactor | `swift build --no-color-diagnostics -c debug -Xswiftc -warnings-as-errors -Xswiftc -default-isolation -Xswiftc MainActor --build-path .build-mainactor` | `.build-mainactor/debug/Conformance <id> <args>` |
| `kotlin` | jvm | `kotlinc -language-version 2.2 -api-version 2.2 -Werror -jvm-target 21 -cp <coroutines> -d build/classes <files>` | `java -cp build/classes:<stdlib>:<coroutines> conformance.EntryKt <id> <args>` |
| `kotlin` | android | the same, for a project lowered with the platform `android`, in `target/conformance/<mode>/kotlin-android/` | the same; only when the Kotlin runtime has a routine that only the platform `android` uses (TEST6, NUM5; `../targets/kotlin.md` lists these routines) |

- `<suite>` is the absolute path of `tests/conformance`. The runner runs `npm ci` there one time for the suite, and links `node_modules` of each TypeScript project to `<suite>/node_modules` (a junction on Windows). (CD-testing-22)
- `<coroutines>` is the jar of `kotlinx-coroutines-core-jvm` and `<stdlib>` the jar of `kotlin-stdlib`, of the versions of section 14.3.
- On Windows, which runs `ts` and `rust` only (TEST6), the Rust program is `canoa-conformance.exe`.
- In the modes other than `normal`, each target builds and runs one variant only: the newest `tsc` with Node, Rust stable, Swift default, Kotlin JVM. The variants differ in the native compiler, not in the code that Canoa writes. (CD-testing-23)
- The probe modes exist on `ts` and `kotlin` only (TEST7, point 3).

The settings of each variant are in section 7.

### 6.5 The time limit

Each run has a time limit of 10 seconds of wall-clock time (TEST1; `canoa_host::run` with `limit`). A run that passes it is stopped and has the result `timeout`, which fails the case. The builds of step 7 have no time limit. (CD-testing-24)

### 6.6 The comparison

For one run case (CD-testing-25):

1. **Expected result.** The expected output is `expected.txt`. The expected end is the line of `expected.end`, or `exit: 0`. A case with no `expected.txt` fails with "no expected.txt; run --bless".
2. **End of a run.** When the status is 70 and standard error has a first line that starts with `canoa: trap: `, the end is `trap: <rest of that line>`. Else the end is `exit: <status>`; a run that a signal ended has the end `signal: <n>`. In a probe mode, the lines of standard error that start with `canoa: probe: ` are left out before the first line is taken.
3. **Each run.** A run is right when its output is `expected.txt` byte for byte and its end is the expected end.
4. **Copies.** From M2, the copies text must be `copies.txt` byte for byte (TEST7, point 6). The copies text is the text of `../language/values-and-ownership.md`, section 11.4, made from the build with `Goal::Copies` in the mode `normal` (lead decision L13); with `--ownership=off`, `FileIr::copies` holds only the boundary and Swift payload copies that lowering writes (`ir.md`, section 6.2, point 3). The normal-build text is: the first line of each entry of `canoa check --copies`, in the order of the list, with `<path>` relative to the case folder, then the summary line; each line ends with a line feed.
5. **Probe.** For each target with probe modes, the lines of standard error that start with `canoa: probe: ` of the run in `probe` and of the run in `probe-off` must be equal, line for line (section 8.2).
6. The case **passes** when every run on a target without an entry in `skip.json` is right and items 4 and 5 hold. So every configured target gives the same output and the same end in every mode (TEST1, G9, G11). A case of the area `tests` is compared by section 5.9 in place of items 1 to 3.
7. An `xfail` case on a target passes when at least one run of that target is not right, and fails with "xfail passed" when every run of that target is right (TEST1).

A difference in the output is reported at its first line: the line number, the expected line and the line of the run, each in double quotes with the escapes of STR7. The outputs are cut after each line feed, so a line keeps its line feed (`\n` in the report), and a line that one output does not have is written as `none`.

### 6.7 The report and the exit code

The runner writes one line for each case to standard output, in the order of the case paths, check cases first (CD-testing-26):

```text
ok check/ownership-c09b.cn
FAILED check/values-let-never-changes.cn
  missing values-let-never-changes.cn:3 let-never-changes
ok conformance/run/numbers/index-rule-put
skip conformance/run/ownership/c15 swift: unsupported (ERR3, point 5)
xfail conformance/run/text/split-limits kotlin: <the URL of the issue>
FAILED conformance/run/traps/index-in-loop
  swift/default normal: end "trap: integer overflow", expected "trap: index out of range"
  kotlin/jvm ownership-off: line 2: expected "30\n", got "20\n"
conformance: 2 passed, 2 failed, 1 skipped, 1 xfail; 4 targets, 5 modes; 38.2 s
```

- The first word of a case line is its result. `FAILED`: the case fails (section 4.3 or 6.6). Else `xfail` when `skip.json` has an `xfail` entry of the case for a selected target, then `skip` when it has an `unsupported` entry; the line names each such entry as `<target>: unsupported (<decision>)` or `<target>: <issue>`, joined by `; `. Else `ok`.
- A failed check case lists each pair of section 4.3, item 4 on its own line: `missing <file>:<line> <name>` or `unexpected <file>:<line> <name>: <message>`, where `<name>` is the name of the row of the code in the code table. A failed row case of SYN14 also lists the lines of section 4.5, item 5.
- The last line counts the selected cases, check and run, by the first word of their lines (`ok` is `passed`), then gives the number of selected targets, the number of modes that ran and the wall-clock time in seconds with one decimal.
- A run is named `<target>/<variant> <mode>`, and `node` or `bun` follows on TypeScript. The variants are `oldest` and `newest` (`ts`), `1.98` and `stable` (`rust`), `default` and `mainactor` (`swift`), `jvm` and `android` (`kotlin`).
- A failed run case lists each failure on its own line, indented by two spaces: a run that is not right as `<run>: line <n>: expected "<line>", got "<line>"` (section 6.6; `none` stands without quotes) or `<run>: end "<end>", expected "<end>"`; a run that passed the time limit as `<run>: timeout`; the failures of items 4 and 5 of section 6.6; the diagnostics or the first five lines of the native errors of a build that failed (section 6.2, steps 5 and 7); the runs of a `tests` case that differ (section 5.9).
- When exactly one run case is selected, the report also prints, for each run, its command line and its whole standard error.
- The JSON report at `--json` holds the same facts: for each case its path, its result and each run with target, variant, mode, engine, end, time in milliseconds and the reason of a failure.

The file written by the runner's `--json <path>` follows this schema (CD-testing-57). It is an array in report order. `runs` is empty for a check case. `reason` is present for a failed, skipped or expected-failure case when that case has an explanation; `failure` is present only for a failed run, and `engine` only for a TypeScript run. The `end` text uses section 6.6, or `timeout`. The schema describes the runner report. `canoa test` uses `--message-format json`, not `--json`; its newline-delimited `test` and `summary` messages keep the fields of `cli-and-projects.md`, section 3.8.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://canoalang.org/schemas/conformance-report.schema.json",
  "type": "array",
  "items": {
    "type": "object",
    "additionalProperties": false,
    "required": [
      "path",
      "result",
      "runs"
    ],
    "properties": {
      "path": {
        "type": "string",
        "minLength": 1
      },
      "result": {
        "enum": [
          "ok",
          "FAILED",
          "skip",
          "xfail"
        ]
      },
      "reason": {
        "type": "string"
      },
      "runs": {
        "type": "array",
        "items": {
          "type": "object",
          "additionalProperties": false,
          "required": [
            "target",
            "variant",
            "mode",
            "end",
            "time_ms"
          ],
          "properties": {
            "target": {
              "enum": [
                "ts",
                "rust",
                "swift",
                "kotlin"
              ]
            },
            "variant": {
              "enum": [
                "oldest",
                "newest",
                "1.98",
                "stable",
                "default",
                "mainactor",
                "jvm",
                "android"
              ]
            },
            "mode": {
              "enum": [
                "normal",
                "ownership-off",
                "facts-conservative",
                "probe",
                "probe-off"
              ]
            },
            "engine": {
              "enum": [
                "node",
                "bun"
              ]
            },
            "end": {
              "type": "string"
            },
            "time_ms": {
              "type": "number",
              "minimum": 0
            },
            "failure": {
              "type": "string"
            }
          }
        }
      }
    }
  }
}
```


Exit codes:

| Code | When |
| --- | --- |
| 0 | no selected case failed: each line is `ok`, `skip` or `xfail` |
| 1 | a case failed, or an `xfail` passed |
| 2 | an error of the suite: a bad case, a bad mark, a row case whose key is not in `TS_LINES`, a key of SYN14 whose row cases break section 4.5, item 4, a bad `skip.json`, a filter that selects nothing, an `xfail` entry of a case of a `--list` file (section 15), a missing toolchain, two texts of one runtime file (section 6.3) |

### 6.8 Running one case

```sh
cargo run --release -p canoa_conformance -- conformance/run/traps/index-in-loop --target rust --mode normal
```

This builds the native projects with that case alone, runs it, and prints the command lines and the standard error of each run (section 6.7). The native project stays in `target/conformance/normal/rust/`, so the run can be repeated by hand:

```sh
target/conformance/normal/rust/target-stable/debug/canoa-conformance c0001
```

## 7. The settings of TEST3 as command lines

Every run case and every example is compiled with these settings (TEST3, TGT1). A warning fails the build. The runner writes these files into each native project. (CD-testing-27)

**TypeScript**, `tsconfig.json`:

```json
{
  "compilerOptions": {
    "target": "es2025",
    "lib": ["es2025"],
    "module": "nodenext",
    "moduleResolution": "nodenext",
    "types": ["node"],
    "noEmit": true,
    "declaration": true,
    "allowImportingTsExtensions": true,
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true,
    "isolatedDeclarations": true,
    "noImplicitOverride": true,
    "noPropertyAccessFromIndexSignature": true,
    "noImplicitReturns": true,
    "noFallthroughCasesInSwitch": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true
  },
  "include": ["entry.ts", "cn_rt.ts", "cases/**/*.ts"]
}
```

`declaration` is on because `isolatedDeclarations` needs it (`tsc` reports TS5069 without it); with `noEmit` nothing is written. The runner also writes `package.json` with the text `{ "private": true, "type": "module" }` into each TypeScript project: under `nodenext` a `.ts` file is an ES module only when the nearest `package.json` says so, and the generated modules, `entry.ts` and its top-level `await` need that. The check runs with the oldest and the newest `tsc` of the table of TOOL9: `npx tsc` is not used, so each version is named by its package alias in `tests/conformance/package.json`:

```json
{
  "private": true,
  "type": "module",
  "devDependencies": {
    "@types/node": "26.2.0",
    "tsc-oldest": "npm:typescript@6.0.3",
    "tsc-newest": "npm:typescript@7.0.2"
  }
}
```

The two aliases follow TEST3. `tsc-oldest` is the first row of the table of TOOL9 that has a stable release, and `tsc-newest` is the last such row. Each is pinned to one exact stable version, never a `-beta`, `-rc` or `-dev` version. Until lab L4 the table is the proposal 6.0, 7.0 and 7.1 (TOOL9). 7.1 has no stable release yet (npm on 2026-12-13: `latest` 7.0.2, `rc` 7.1.1-rc), so `tsc-newest` is 7.0.2. When 7.1 has a stable release, a change of this chapter moves `tsc-newest` to it without waiting for lab L4, and the same change updates the row `tsc` of section 14.3. When lab L4 or a later release of Canoa changes the first or the last row, the aliases follow in the same change. A newer patch release of a pinned minor version comes in by a change of this chapter (section 14.3).

**Rust**, `Cargo.toml` of the native project:

```toml
[package]
name = "canoa-conformance"
version = "0.0.0"
edition = "2024"
rust-version = "1.98"
publish = false
```

`.cargo/config.toml` sets `RUST_MIN_STACK` to 64 MiB for `rustc`: the cases are one crate, and its debug information overflows the default stack of the compiler.

`src/main.rs` starts with `#![forbid(unsafe_code)]` (section 6.3). Both variants build with `RUSTFLAGS="-D warnings"`: `cargo +1.98 build` and `cargo +stable build` (TEST3, TGT3). The runtime of the project holds every part (section 6.3). So from M5, when the parts `task` and `http` exist, the runner writes the `[dependencies]` table of `../targets/rust.md`, section 2.4, with its four lines and the feature `net` of tokio [M5]. The project of one case has the same table.

**Swift**, `Package.swift` of the native project:

```swift
// swift-tools-version: 6.2
import PackageDescription

let package = Package(
  name: "Conformance",
  targets: [
    .executableTarget(name: "Conformance", path: "Sources/Conformance")
  ],
  swiftLanguageModes: [.v6]
)
```

`swiftLanguageModes: [.v6]` is `-swift-version 6`. The two builds are:

```sh
swift build --no-color-diagnostics -c debug -Xswiftc -warnings-as-errors
swift build --no-color-diagnostics -c debug -Xswiftc -warnings-as-errors -Xswiftc -default-isolation -Xswiftc MainActor --build-path .build-mainactor
```

on Linux and on macOS (TEST3, TEST6). Measured with Swift 6.4.2: without `--no-color-diagnostics`, `swift build` writes color codes into the captured output, and step 7.1 of section 6.2 and the report read that output.

**Kotlin**:

```sh
kotlinc -language-version 2.2 -api-version 2.2 -Werror -jvm-target 21 \
  -cp kotlinx-coroutines-core-jvm.jar -d build/classes $(find src -name '*.kt')
```

`-progressive` is not set (TEST3). `-jvm-target 21` is the floor of TGT5 (JDK 21). An example built by Gradle sets the same flags in `kotlin { compilerOptions { ... } }`: `languageVersion = KotlinVersion.KOTLIN_2_2`, `apiVersion = KotlinVersion.KOTLIN_2_2`, `allWarningsAsErrors = true`, `jvmTarget = JvmTarget.JVM_21`.

## 8. The tests of the ownership pass

### 8.1 The seven points of TEST7

| Point | Where it is tested |
| --- | --- |
| 1. `--ownership=off` is the oracle | the mode `ownership-off` of every run case (section 5.7) |
| 2. `rustc` accepts the Rust output | the Rust variants of every run case: `-D warnings` and `#![forbid(unsafe_code)]` (section 7) |
| 3. the alias probe | the modes `probe` and `probe-off` (section 8.2) |
| 4. a Rust "already borrowed" panic or a Swift exclusivity failure is a bug | every run case runs on Rust and Swift; such a stop gives another end and fails the case |
| 5. random programs | section 8.3 |
| 6. golden copy counts | `copies.txt` of every run case (section 6.6, item 4) |
| 7. the cases of the lab | section 10.5 |

### 8.2 The probe builds

The runner builds each run case on TypeScript and Kotlin in two more modes (TEST7, point 3; R2-047):

| Mode | `BuildOptions` |
| --- | --- |
| `probe` | as `normal`, with `probe: true` |
| `probe-off` | as `normal`, with `ownership: false` and `probe: true` |

Lowering writes the probe lines `canoa: probe: <func>:<line> <name> = <text>` to standard error (`ir.md`, CD-ir-37). A point names no binding that an inner binding hides there, because Kotlin has no name for it. Only the runner sets `BuildOptions::probe`. The case passes when, on each of the two targets:

- the probe lines of the two modes are equal, line for line (section 6.6, item 5);
- the standard output and the end of each mode are the golden files.

A move or an alias that is wrong changes a probe line (TEST7, point 3). The probe modes run from M2.

### 8.3 Random programs

The random program generator is the module `random` of `canoa_conformance` (TEST7, point 5; CD-ownership-32). (CD-testing-28)

**The generator.** It takes a seed, a 64-bit unsigned number, and uses SplitMix64. It writes one module `main.cn` that `canoa check` accepts with no diagnostic. The program uses the forms of `../language/values-and-ownership.md`, sections 4 to 9:

- 1 to 4 record types, with fields of `int`, `string`, an array of `int`, and another record type of the program;
- 1 to 2 enum types with payloads;
- 0 to 2 top-level `let` bindings (module state, VAL8);
- 3 to 8 functions. Each takes 0 to 3 parameters; a parameter is plain or `&`. A function changes `&` parameters and module state, and returns a value or nothing;
- in bodies: `const` and `let` of records, arrays, `Map<string, int>` and `Set<int>`; assignment to a field and to an element; `m.set(k, v)` on a map, and the read `m.get(k) ?? 0` (TYP5: `m[k]` is an error); `push`, and `s.add(x)` on a set; `for (const x of xs)`, `for (&x of xs)` and `while` with a counter; `if`; `match` on an enum with payloads; lambdas that are only called and lambdas that are kept in a `let`; calls with `&` arguments that do not overlap;
- 0 to 2 `async fn` that `main` starts with `spawn` and awaits at once, in the order of the spawns.

The generator never writes a trap or a point of G10:

- an `int` expression has at most three operators of `+`, `-` and `*`, each operand of them is in -999 to 999, and the result is reduced with `% 1000` before it is stored, passed or printed; so no value leaves the range (999^4 is below 2^53). The only division is `% 1000`, and `/` and `div` are not written;
- every index is `k % xs.length`, where `k` is a loop counter or a literal from 0 to 999, on an array that never becomes empty: the generator writes no call that removes an element;
- every loop has a counter with a bound of at most 20 turns; no function calls itself;
- the work has a bound: a module where a loop over elements is inside another one, and whose functions add more than 80 elements to its arrays, is written again with the next numbers, as a module of a wrong length is;
- no `float`, no `sort` with a comparator, no value from outside;
- a spawned task writes no module state and prints nothing, so the order of tasks shows in no output (G10, point 2).

A program has 50 to 300 lines. `main` ends with one `print` of the text of each of its bindings that has a text (STR7), in the order of declaration (CD-ownership-32).

**The run.** For each seed of `tests/random/seeds.txt` (one decimal seed for each line), the runner writes the program to `target/conformance/random/<seed>/main.cn` and handles it as a run case with no golden file: section 6.2, steps 5 to 9, in the modes `normal` and `ownership-off`, with the one variant of each target of the modes other than `normal` (section 6.4), in the native projects `target/conformance/random-<mode>/<target>/`. The program passes when the eight runs give the same output and the end `exit: 0`. A program that does not pass `canoa check` fails with "the generator wrote a program with an error", with the seed. There is no golden file: the eight runs are compared with each other.

**The seeds.** `tests/random/seeds.txt` starts with the seeds 1 to 200. CI runs this list on every change on Linux. A nightly job runs `--random-search <first> 10000`, where `<first>` is 1,000,000 times the number of the run of the nightly workflow. A seed that finds a difference joins `seeds.txt` in the change that fixes the bug (CD-ownership-32).

## 9. The output of `canoa test`

`canoa test` writes its results to standard output, one line or block for each test of the root package, in the order of `../language/execution.md`, section 8.3, point 2 (module path, then source order) over every module of the root package, also a module that needs the host project on some targets. So the order is the same whatever the targets that ran a test. The layout (R1-004; CD-testing-29):

| Case | Lines |
| --- | --- |
| the test passes on every target that ran it | `ok <name>` |
| the test failed with the same protocol line and the same output on every target that ran it | its `FAILED` line, `FAILED <name>: <rest>`: the protocol line of `../language/execution.md`, section 8.4, or the result of section 8.6, step 4 there (`the test program stopped with status <status>`) |
| the protocol line or the output differs between two targets | `FAILED <name>`, then one line for each target that ran the test, in the order `ts`, `rust`, `swift`, `kotlin`: `  <target>: ok`, or `  <target>: FAILED: <rest>` with the `<rest>` of the `FAILED` line of that target |
| the test needs the host project on some targets | after the line of the test, or alone when no target ran it: `needs the host project: <name> (<targets>)`, with the targets in the order above, separated by `, ` |

When the outputs differ, each target line is followed by the output of that target: each line with the prefix `    | `, and the line `    (no output)` for an empty output, and `    (no line feed at the end)` after an output whose last byte is not a line feed.

When at least one test of the run differs between targets, these lines follow the last test, one time (G10; `../language/execution.md`, sections 2.2 and 8.6, step 7):

```text

Results differ between targets. These are the differences that G10 allows:
  1. time and memory use
  2. which ready task runs next
  3. the last bit of a Math function that is not exact
  4. the case mapping of a character newer than the oldest supported Unicode version
  5. the content of a place whose change was in progress when a trap unwound
  6. on Swift, and on Rust with panic = "abort", a trap always stops the process
  7. the calls of the comparator of sort and toSorted
  8. limits: recursion depth, memory, the size of a collection
  9. the text of a trap after the first line
  10. a string from foreign code that holds half of a surrogate pair
  11. values from outside: clocks, the environment, arguments, the network, foreign code
A test whose output depends on one of these points has more than one correct result.
In portable code, a difference that no point explains is a bug of Canoa (G1).
```

A test that fails the same way on every target gets no list. With `--target <name>` only one target runs, so no test differs and no list is printed.

A sample: the module `src/todo.cn` holds three tests. The second one fails the same way on every target. The third one fails on Swift only. The module `src/ui/device.cn` holds the test `the device has a name`. It calls an `extern fn` of its module that has inline text for `ts` and `rust` only, so the module needs the host project on Swift and Kotlin (`../language/execution.md`, section 8.7, point 1); `todo.cn` does not import it. The host need is decided for each module, so these tests stand in two modules, and `todo` comes before `ui/device` in the byte order of module paths.

```text
ok a new todo is open
FAILED a done todo shows a mark: expected "[ ] b", got "[x] b" at todo.cn:19
FAILED the count of open todos
  ts: ok
  rust: ok
  swift: FAILED: expected 1, got 2 at todo.cn:31
  kotlin: ok
ok the device has a name
needs the host project: the device has a name (swift, kotlin)

Results differ between targets. These are the differences that G10 allows:
  1. time and memory use
```

The list goes on with points 2 to 11 and the two sentences, as above. The outputs are not printed, because they are equal on the four targets. The exit code is the first that applies in the order of TOOL5: 3 for CN0001 or CN0003; 2 for a configuration error or a target that could not run; 1 for an error of the program or a failed test; 3 when the only errors are CN0002; else 0 (`../language/execution.md`, section 8.6; `cli-and-projects.md`, section 4.8, step 12). The sample ends with 1, and its summary on standard error is `2 passed, 2 failed, 1 need the host project` (`cli-and-projects.md`, section 4.8, step 11).

## 10. The port of the POC corpus

### 10.1 The classes

The first cases of the suite are the 175 programs of the POC corpus that have expected output (TEST1): 69 programs of `nuclo-specs/nns-poc/examples/legacy/`, 81 of `vscode-extension/test/ts/`, 3 of `vscode-extension/test/rs/` and 22 of `vscode-extension/test/std/`. A program of `test/ts/` that imports a `-dep` file takes that file as a helper module. Each program gets one class:

| Class | Meaning | Golden file |
| --- | --- | --- |
| unchanged | the survey found no edit for the program (`canoa-specs/survey/critique-scope-roadmap.md`, section 4.1, band V). Its port applies each row of the guide of section 10.2 whose form it holds, because rules of 0.1 came after the survey; the note names these rows. It gets no edit by hand (TEST1; R5-127) | kept |
| respelled | mechanical edits by the guide of section 10.2 (band M) | kept |
| rewritten | edits by hand, because a rule of 0.1 changes the meaning or removes a form (band R) | kept, unless the note says "the golden file is new" (TEST1; R5-127) |
| check | the program shows a form that Canoa rejects; it becomes a `check` case whose marks name the errors (band N) | none: the marks |
| parked | the program waits for a feature that is not in 0.1; it is not a case, and the note names the feature (band X) | none |

A respelled or rewritten program keeps its lines where it can, so a reviewer can compare it with the POC program line by line. A golden file is kept only when `--bless` gives the same bytes on four targets (section 5.8). (CD-testing-30)

The run cases of the corpus live in `tests/conformance/run/corpus/<source>-<name>/`, where `<source>` is `legacy`, `ts`, `rs` or `std` and `<name>` the name of the POC program. The check cases are `tests/check/corpus-<name>.cn`, or a folder when the program has a helper module. The name keeps the origin of the case visible, and the area `corpus` keeps the POC programs apart from the cases written for one rule. (CD-testing-31)

### 10.2 The respelling guide

Each row turns one form of NucloScript into its Canoa form. The decisions and `../decisions/ns-decisions-map.md`, sections 4 and 5 give the reasons. (CD-testing-32)

| Row | NucloScript | Canoa | Decision |
| --- | --- | --- | --- |
| S1 | `a..b` (includes `b`); `0..n - 1` | `a..=b`; `0..<n` | SYN7 |
| S2 | `type Shape = Circle(float) \| Rect(float, float) \| Empty`; a variant by its bare name | `enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }`; `.Circle(r)` where the type is known, else `Shape.Circle(r)` | SYN5, TYP3 |
| S3 | `fn toggle(todo: &Todo)` | `fn toggle(&todo: Todo)`; the call stays `toggle(&todos[0])` | VAL6 |
| S4 | `Ok(v)`, `Err(e)` | `.Ok(v)`, `.Err(e)` where the expected type is a `Result`; elsewhere give the binding or the function its `Result` type first | ERR1, SYN5 |
| S5 | `fn double(n: int) => n * 2`; a `fn` with no result type | `fn double(n: int): int { return n * 2 }` | SYN15, TYP8 |
| S6 | `s.length` of a string | `s.count()` | STR2 |
| S7 | `todo.toggle()` where `toggle` is a plain function | `impl Todo { fn toggle(&self) { ... } }`, or the plain call `toggle(&todo)` | SYN12, VAL6 |
| S8 | `xs.sort((a, b) => a.n < b.n)` | `xs.sortBy((x) => x.n)`, or a comparator that returns an `int`: `xs.sort((a, b) => a.n - b.n)` | STD1 |
| S9 | `const m: Map<string, int> = { "a": 1 }` | `const m = Map([["a", 1]])`; an empty map: `const m: Map<string, int> = Map()`; `m[k]` becomes `m.get(k)` and `m[k] = v` becomes `m.set(k, v)` | SYN10, STD1, TYP5 |
| S10 | `xs.insert(i, x)`; `xs.removeAt(i)` | `xs.splice(i, 0, x)`; `xs.splice(i, 1)[0]`, which keeps the trap `index out of range` | STD1 |
| S11 | `xs.get(i)` | `xs.at(i)` | STD1 |
| S12 | `long` | `int`; `i64` where the program wants a wrap | NUM1, NUM3 |
| S13 | `a / b` on two `int` values | `a.div(b)`; `/` stays where the program wants a `float` | NUM2 |
| S14 | `toInt(x)`, `x as int`; `toFloat(x)` | of a `float`: `Math.trunc(x)`, which truncates as the POC did (`int(x)` of a `float` is an error); of a fixed-width whole number: `int(x)`; of an `int`: no call. `toFloat(x)`: no call where the conversion is implicit, else `float(x)` | NUM2, NUM6 |
| S15 | `byte`; `b"..."` | `u8`; `"...".bytes()` | NUM3, STR6 |
| S16 | statements at the top level of a file | the same statements inside `export fn main()` | MOD3 |
| S17 | `spawn(() => f(x))`, `task.join()` | `spawn f(x)`, `await task` | ASY1 |
| S18 | a named argument `button("Save", bold: true)` | an options record: `button("Save", { bold: true })`. A named argument that only skips parameters with defaults becomes the arguments in order, with the default of each skipped parameter written out: `make(id: 10)` becomes `make(label(), 10)`. | SYN11; R5-127 |
| S19 | `@rust(inline)` | `@rust(#[inline])`: the text is the whole native attribute | FFI3 |
| S20 | `#if ts { ... }` | `#if (ts) { ... }` | SYN13 |
| S21 | `'text'` | `"text"`; single quotes hold one `char` | SYN10 |
| S22 | `type Name { a: int; b: string }` | `type Name = { a: int, b: string }` | SYN4, TYP7 |
| S23 | `a >>> n` | `a >> n` on an unsigned type | NUM3 |
| S24 | `NAN`, `INFINITY` | `float.NaN`, `float.Infinity` | NUM6 |
| S25 | `for (let i = 0; i < n; i++)`, `do { } while (c)`, `loop { }` | `for (const i of 0..<n)`, `while (true) { ... if (!c) { break } }`, `while (true) { }` | SYN7 |
| S26 | `nameof(x)`; `Partial<T>`, `Pick`, `Omit`, `Record` | the text `"x"`; a declared record type | SYN15 |
| S27 | a word reserved for later (`class`, `defer`, `interface`, `readonly`, `worker`) or a TypeScript word of `../language/grammar.md`, section 3.4 (`with`, `case`, `default`, ...) as a declared name: `const class = ...`, `fn with(...)` | the name with `_` appended, at the declaration and at each use: the fix of `reserved-later` and of `typescript-word` | SYN4; grammar 3.4 |
| S28 | a lambda whose body is an assignment, `x++` or `x--`: `() => count += 2`, `() => count--`, `(to: int) => count = to` | the same statement in a block body: `() => { count += 2 }`, `() => { count-- }`, `(to: int) => { count = to }` | SYN3 |

### 10.3 The table of the 175 programs

The column "POC path" is relative to `nuclo-specs/nns-poc/` (`test/` is `vscode-extension/test/`). The column "New case" is relative to `tests/`. The column "Note" names the rows of section 10.2 that a scan of the POC text finds; the port applies every row whose form the program holds. "Step" is the step of ROAD whose gate needs the case.

| # | POC path | Class | New case | Step | Note |
| --- | --- | --- | --- | --- | --- |
| 1 | `examples/legacy/e01/main.ns` | rewritten | `conformance/run/corpus/legacy-e01/` | M1 | cause: NUM; `long` and the 32-bit trap; `int` has 53 bits (NUM1), so the golden file is new; also rows S12, S14; gate of M1; counted in the 99 of M2 |
| 2 | `examples/legacy/e02/main.ns` | unchanged | `conformance/run/corpus/legacy-e02/` | M1 | golden file kept; rows S6; gate of M1; counted in the 99 of M2 |
| 3 | `examples/legacy/e03/main.ns` | unchanged | `conformance/run/corpus/legacy-e03/` | M2 | golden file kept |
| 4 | `examples/legacy/e04/main.ns` | respelled | `conformance/run/corpus/legacy-e04/` | M2 | golden file kept; rows S3 |
| 5 | `examples/legacy/e05/main.ns` | rewritten | `conformance/run/corpus/legacy-e05/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S2, S4 |
| 6 | `examples/legacy/e06/main.ns` | rewritten | `conformance/run/corpus/legacy-e06/` | M2 | cause: SYN or TYP |
| 7 | `examples/legacy/e07/main.ns` | unchanged | `conformance/run/corpus/legacy-e07/` | golden file kept | golden file kept; rows S5 |
| 8 | `examples/legacy/e08/main.ns` | rewritten | `conformance/run/corpus/legacy-e08/` | M2 | moved from "respelled": a record type as a key of a `Set` (TYP5: [next]); the key becomes a `string` made from the fields; also rows S8, S9 |
| 9 | `examples/legacy/e09/main.ns` | rewritten | `conformance/run/corpus/legacy-e09/` | M2 | cause: SYN or TYP; `defer` ([next]): the work moves before each `return` |
| 10 | `examples/legacy/e10/main.ns` | parked | none | — | waits for task cancellation, `defer` and `extern async fn` with native files ([next]) |
| 11 | `examples/legacy/e11/main.ns` | rewritten | `conformance/run/corpus/legacy-e11/` | M2 | cause: SYN or TYP; also rows S2 |
| 12 | `examples/legacy/l01/main.ns` | respelled | `conformance/run/corpus/legacy-l01/` | M2 | golden file kept; rows S1 |
| 13 | `examples/legacy/l02/main.ns` | respelled | `conformance/run/corpus/legacy-l02/` | M2 | golden file kept; rows S2, S4 |
| 14 | `examples/legacy/l03/main.ns` | respelled | `conformance/run/corpus/legacy-l03/` | M2 | golden file kept; rows S1 |
| 15 | `examples/legacy/l04/main.ns` | respelled | `conformance/run/corpus/legacy-l04/` | M2 | golden file kept; rows S1 |
| 16 | `examples/legacy/l05/main.ns` | respelled | `conformance/run/corpus/legacy-l05/` | M2 | golden file kept; rows S1 |
| 17 | `examples/legacy/l06/main.ns` | rewritten | `conformance/run/corpus/legacy-l06/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S5 |
| 18 | `examples/legacy/l07/main.ns` | respelled | `conformance/run/corpus/legacy-l07/` | M2 | golden file kept; rows S1, S3, S5, S8 |
| 19 | `examples/legacy/l08/main.ns` | rewritten | `conformance/run/corpus/legacy-l08/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S1 |
| 20 | `examples/legacy/l09/main.ns` | unchanged | `conformance/run/corpus/legacy-l09/` | M2 | golden file kept; rows S9 |
| 21 | `examples/legacy/l10/main.ns` | respelled | `conformance/run/corpus/legacy-l10/` | M2 | golden file kept; rows S1, S5, S10 |
| 22 | `examples/legacy/l11/main.ns` | respelled | `conformance/run/corpus/legacy-l11/` | M2 | golden file kept; rows S3 |
| 23 | `examples/legacy/l12/main.ns` | rewritten | `conformance/run/corpus/legacy-l12/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S3 |
| 24 | `examples/legacy/l13/main.ns` | respelled | `conformance/run/corpus/legacy-l13/` | M2 | golden file kept; rows S8 |
| 25 | `examples/legacy/l14/main.ns` | unchanged | `conformance/run/corpus/legacy-l14/` | golden file kept; rows S6, S27 | golden file kept |
| 26 | `examples/legacy/l15/main.ns` | rewritten | `conformance/run/corpus/legacy-l15/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S1 |
| 27 | `examples/legacy/l16/main.ns` | respelled | `conformance/run/corpus/legacy-l16/` | M2 | golden file kept; rows S1 |
| 28 | `examples/legacy/l17/main.ns` | respelled | `conformance/run/corpus/legacy-l17/` | M2 | golden file kept; rows S1, S3 |
| 29 | `examples/legacy/l18/main.ns` | respelled | `conformance/run/corpus/legacy-l18/` | M2 | golden file kept; rows S3 |
| 30 | `examples/legacy/l19/main.ns` | respelled | `conformance/run/corpus/legacy-l19/` | M2 | golden file kept; rows S2, S3 |
| 31 | `examples/legacy/l20/main.ns` | respelled | `conformance/run/corpus/legacy-l20/` | M2 | golden file kept; rows S3, S10 |
| 32 | `examples/legacy/l21/main.ns` | respelled | `conformance/run/corpus/legacy-l21/` | M2 | golden file kept; rows S8, S9 |
| 33 | `examples/legacy/l22/main.ns` | unchanged | `conformance/run/corpus/legacy-l22/` | golden file kept; rows S9 | golden file kept; rows S5, S9 |
| 34 | `examples/legacy/l23/main.ns` | respelled | `conformance/run/corpus/legacy-l23/` | M2 | golden file kept; rows S1, S3 |
| 35 | `examples/legacy/l24/main.ns` | respelled | `conformance/run/corpus/legacy-l24/` | M2 | golden file kept; rows S1 |
| 36 | `examples/legacy/l25/main.ns` | unchanged | `conformance/run/corpus/legacy-l25/` | M2 | golden file kept |
| 37 | `examples/legacy/l26/main.ns` | respelled | `conformance/run/corpus/legacy-l26/` | M2 | golden file kept; rows S1, S9 |
| 38 | `examples/legacy/l27/main.ns` | respelled | `conformance/run/corpus/legacy-l27/` | M2 | golden file kept; rows S8, S9 |
| 39 | `examples/legacy/l28/main.ns` | respelled | `conformance/run/corpus/legacy-l28/` | M2 | golden file kept; rows S1, S3 |
| 40 | `examples/legacy/l29/main.ns` | respelled | `conformance/run/corpus/legacy-l29/` | M2 | golden file kept; rows S1, S9 |
| 41 | `examples/legacy/l30/main.ns` | rewritten | `conformance/run/corpus/legacy-l30/` | M2 | moved from "respelled": a record type as a key of a `Set` (TYP5: [next]); the key becomes a `string` made from the fields; also rows S1, S3 |
| 42 | `examples/legacy/l31/main.ns` | respelled | `conformance/run/corpus/legacy-l31/` | M2 | golden file kept; rows S1 |
| 43 | `examples/legacy/l32/main.ns` | respelled | `conformance/run/corpus/legacy-l32/` | M2 | golden file kept; rows S1 |
| 44 | `examples/legacy/l33/main.ns` | respelled | `conformance/run/corpus/legacy-l33/` | M2 | golden file kept; rows S1 |
| 45 | `examples/legacy/l34/main.ns` | respelled | `conformance/run/corpus/legacy-l34/` | M2 | golden file kept; rows S1 |
| 46 | `examples/legacy/l35/main.ns` | rewritten | `conformance/run/corpus/legacy-l35/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S1 |
| 47 | `examples/legacy/l36/main.ns` | rewritten | `conformance/run/corpus/legacy-l36/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S1 |
| 48 | `examples/legacy/l37/main.ns` | respelled | `conformance/run/corpus/legacy-l37/` | M2 | golden file kept; rows S1, S3 |
| 49 | `examples/legacy/l38/main.ns` | respelled | `conformance/run/corpus/legacy-l38/` | M2 | golden file kept; rows S1 |
| 50 | `examples/legacy/l39/main.ns` | respelled | `conformance/run/corpus/legacy-l39/` | M2 | golden file kept; rows S1, S3 |
| 51 | `examples/legacy/l40/main.ns` | respelled | `conformance/run/corpus/legacy-l40/` | M2 | golden file kept; rows S1, S14 |
| 52 | `examples/legacy/l41/main.ns` | respelled | `conformance/run/corpus/legacy-l41/` | M2 | golden file kept; rows S2, S4, S5 |
| 53 | `examples/legacy/l42/main.ns` | respelled | `conformance/run/corpus/legacy-l42/` | M2 | golden file kept; rows S1, S2, S4, S9 |
| 54 | `examples/legacy/l43/main.ns` | unchanged | `conformance/run/corpus/legacy-l43/` | golden file kept; rows S6 | golden file kept; rows S5 |
| 55 | `examples/legacy/l44/main.ns` | unchanged | `conformance/run/corpus/legacy-l44/` | M2 | golden file kept |
| 56 | `examples/legacy/l45/main.ns` | respelled | `conformance/run/corpus/legacy-l45/` | M2 | golden file kept; rows S2, S8 |
| 57 | `examples/legacy/l46/main.ns` | respelled | `conformance/run/corpus/legacy-l46/` | M2 | golden file kept; rows S1 |
| 58 | `examples/legacy/l47/main.ns` | rewritten | `conformance/run/corpus/legacy-l47/` | M2 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept |
| 59 | `examples/legacy/l48/main.ns` | respelled | `conformance/run/corpus/legacy-l48/` | M2 | golden file kept; rows S1, S5 |
| 60 | `examples/legacy/l49/main.ns` | respelled | `conformance/run/corpus/legacy-l49/` | M2 | golden file kept; rows S9 |
| 61 | `examples/legacy/l50/main.ns` | respelled | `conformance/run/corpus/legacy-l50/` | M2 | golden file kept; rows S2, S4 |
| 62 | `examples/legacy/r01/main.ns` | respelled | `conformance/run/corpus/legacy-r01/` | M2 | golden file kept |
| 63 | `examples/legacy/r02/main.ns` | rewritten | `conformance/run/corpus/legacy-r02/` | M2 | cause: SYN or TYP; also rows S2 |
| 64 | `examples/legacy/r03/main.ns` | rewritten | `conformance/run/corpus/legacy-r03/` | M2 | cause: SYN or TYP; also rows S2 |
| 65 | `examples/legacy/r04/main.ns` | respelled | `conformance/run/corpus/legacy-r04/` | M2 | golden file kept; rows S2, S5 |
| 66 | `examples/legacy/r05/main.ns` | respelled | `conformance/run/corpus/legacy-r05/` | M2 | golden file kept; rows S2, S5 |
| 67 | `examples/legacy/r06/main.ns` | check | `check/corpus-r06.cn` | M3 | marks: `ts-interface`, `ts-number`, `union-type`, `ts-single-quote` |
| 68 | `examples/legacy/r07/main.ns` | check | `check/corpus-r07.cn` | M3 | marks: `union-type` (an inline union) |
| 69 | `examples/legacy/r08/main.ns` | respelled | `conformance/run/corpus/legacy-r08/` | M2 | golden file kept; rows S5 |
| 70 | `test/ts/anon-shared.ns` | respelled | `conformance/run/corpus/ts-anon-shared/` | M2 | golden file kept; rows S5; 2 helper module(s) from `-dep` files |
| 71 | `test/ts/async-lambda.ns` | respelled | `conformance/run/corpus/ts-async-lambda/` | M5 | golden file kept; rows S5, S17; async (M5) |
| 72 | `test/ts/bit-ops.ns` | rewritten | `conformance/run/corpus/ts-bit-ops/` | M3 | cause: NUM; also rows S5, S12 |
| 73 | `test/ts/borrow-cond.ns` | unchanged | `conformance/run/corpus/ts-borrow-cond/` | M2 | golden file kept |
| 74 | `test/ts/bytes-bits.ns` | rewritten | `conformance/run/corpus/ts-bytes-bits/` | M3 | cause: NUM; also rows S5, S14, S15 |
| 75 | `test/ts/bytes-more.ns` | parked | none | — | waits for workers ([next]) |
| 76 | `test/ts/bytes.ns` | rewritten | `conformance/run/corpus/ts-bytes/` | M3 | cause: NUM; also rows S5, S9, S11, S14, S15 |
| 77 | `test/ts/default-consts.ns` | respelled | `conformance/run/corpus/ts-default-consts/` | M2 | golden file kept; rows S2, S5 |
| 78 | `test/ts/defaults-hex.ns` | rewritten | `conformance/run/corpus/ts-defaults-hex/` | M3 | cause: NUM, SYN; also rows S5, S12, S14 |
| 79 | `test/ts/destructure-deep.ns` | rewritten | `conformance/run/corpus/ts-destructure-deep/` | M2 | moved from "unchanged": an array pattern on an array of arrays (SYN1: an array has no pattern); the pattern becomes reads by index; also rows S5 |
| 80 | `test/ts/destructure-rest.ns` | rewritten | `conformance/run/corpus/ts-destructure-rest/` | M2 | moved from "respelled": a rest pattern (`ts-pattern-rest`); it becomes `xs.slice(1)` and `xs.at(i) ?? v`; the golden file stays; the rejected forms are the check case `check/corpus-destructure-rest.cn` |
| 81 | `test/ts/dot-conversions.ns` | rewritten | `conformance/run/corpus/ts-dot-conversions/` | M3 | cause: NUM; also rows S5, S12, S14 |
| 82 | `test/ts/gaps.ns` | rewritten | `conformance/run/corpus/ts-gaps/` | M5 | cause: NUM; async with `spawn(...)` and `join()` becomes `spawn f()` and `await`; also rows S2, S3, S5, S8, S9, S11, S12, S14 |
| 83 | `test/ts/gaps2.ns` | respelled | `conformance/run/corpus/ts-gaps2/` | M5 | golden file kept; rows S4, S5, S9, S12; async (M5) |
| 84 | `test/ts/generic-record.ns` | rewritten | `conformance/run/corpus/ts-generic-record/` | M2 | moved from "unchanged": a record type as a key of a `Set` (TYP5: [next]); the set becomes an array with `includes`; also rows S5 |
| 85 | `test/ts/guards-destructure.ns` | rewritten | `conformance/run/corpus/ts-guards-destructure/` | M2 | moved from "respelled": array patterns in `match` (SYN1); the arms test `length` and read by index; also rows S2, S5, S12 |
| 86 | `test/ts/import-forms.ns` | respelled | `conformance/run/corpus/ts-import-forms/` | M5 | golden file kept; rows S20; foreign forms (M5) |
| 87 | `test/ts/intersections.ns` | check | `check/corpus-intersections.cn` | M3 | marks: `ts-intersection` |
| 88 | `test/ts/lazy-import.ns` | respelled | `conformance/run/corpus/ts-lazy-import/` | M2 | golden file kept; rows S5; 1 helper module(s) from `-dep` files |
| 89 | `test/ts/lazy-let.ns` | respelled | `conformance/run/corpus/ts-lazy-let/` | M2 | golden file kept; rows S3 |
| 90 | `test/ts/list-lib.ns` | respelled | `conformance/run/corpus/ts-list-lib/` | M2 | golden file kept; rows S2 |
| 91 | `test/ts/list-methods.ns` | unchanged | `conformance/run/corpus/ts-list-methods/` | M2 | golden file kept; rows S10 |
| 92 | `test/ts/literal-types.ns` | check | `check/corpus-literal-types.cn` | M3 | marks: `ts-literal-union`, `ts-type-template` |
| 93 | `test/ts/literal-unions.ns` | check | `check/corpus-literal-unions.cn` | M3 | marks: `ts-literal-union` |
| 94 | `test/ts/local-fn-trap.ns` | parked | none | — | waits for a `fn` inside a function ([next], `local-fn`) |
| 95 | `test/ts/local-mutual.ns` | parked | none | — | waits for a `fn` inside a function ([next], `local-fn`) |
| 96 | `test/ts/local-rec.ns` | parked | none | — | waits for a `fn` inside a function ([next], `local-fn`) |
| 97 | `test/ts/match-arms.ns` | respelled | `conformance/run/corpus/ts-match-arms/` | M2 | golden file kept; rows S2 |
| 98 | `test/ts/match-optional.ns` | respelled | `conformance/run/corpus/ts-match-optional/` | M2 | golden file kept; rows S2, S5 |
| 99 | `test/ts/mod-names.ns` | respelled | `conformance/run/corpus/ts-mod-names/` | M2 | golden file kept; rows S2, S5, S12; 2 helper module(s) from `-dep` files |
| 100 | `test/ts/narrow-flow.ns` | unchanged | `conformance/run/corpus/ts-narrow-flow/` | M2 | golden file kept |
| 101 | `test/ts/narrow-let.ns` | unchanged | `conformance/run/corpus/ts-narrow-let/` | golden file kept; rows S6 | golden file kept |
| 102 | `test/ts/narrow-merge.ns` | rewritten | `conformance/run/corpus/ts-narrow-merge/` | M3 | cause: SYN or TYP |
| 103 | `test/ts/narrow-path.ns` | unchanged | `conformance/run/corpus/ts-narrow-path/` | golden file kept; rows S6, S28 | golden file kept |
| 104 | `test/ts/narrow-top.ns` | rewritten | `conformance/run/corpus/ts-narrow-top/` | M3 | cause: SYN or TYP; also rows S5 |
| 105 | `test/ts/never-nameof.ns` | rewritten | `conformance/run/corpus/ts-never-nameof/` | M3 | cause: SYN or TYP; `nameof` is gone: the text is written; also rows S5, S26 |
| 106 | `test/ts/optional-calls.ns` | respelled | `conformance/run/corpus/ts-optional-calls/` | M2 | golden file kept; rows S5, S11 |
| 107 | `test/ts/optional-chain.ns` | rewritten | `conformance/run/corpus/ts-optional-chain/` | M3 | cause: SYN or TYP; an assignment through `?.` is rewritten with `if (x != null)`; also rows S9 |
| 108 | `test/ts/range-ops.ns` | rewritten | `conformance/run/corpus/ts-range-ops/` | M3 | cause: NUM; also rows S1, S2, S5, S12 |
| 109 | `test/ts/record-order.ns` | unchanged | `conformance/run/corpus/ts-record-order/` | golden file kept; rows S5, S8 | golden file kept; rows S5 |
| 110 | `test/ts/recursive-record.ns` | respelled | `conformance/run/corpus/ts-recursive-record/` | M2 | golden file kept; rows S5 |
| 111 | `test/ts/recursive-record2.ns` | rewritten | `conformance/run/corpus/ts-recursive-record2/` | M2 | moved from "unchanged": a record type as a key of a `Set` (TYP5: [next]); the set becomes an array with `includes`; also rows S5 |
| 112 | `test/ts/recursive-union.ns` | respelled | `conformance/run/corpus/ts-recursive-union/` | M2 | golden file kept |
| 113 | `test/ts/recursive-worker.ns` | parked | none | — | waits for workers ([next]) |
| 114 | `test/ts/ref-shared.ns` | respelled | `conformance/run/corpus/ts-ref-shared/` | M2 | golden file kept; rows S3 |
| 115 | `test/ts/runtime-names.ns` | respelled | `conformance/run/corpus/ts-runtime-names/` | M2 | golden file kept; rows S5, S8, S9 |
| 116 | `test/ts/set-map.ns` | rewritten | `conformance/run/corpus/ts-set-map/` | M3 | cause: SYN or TYP; a `Map` literal becomes `Map([...])`; record keys become `string` keys; also rows S3, S9 |
| 117 | `test/ts/std-lib.ns` | rewritten | `conformance/run/corpus/ts-std-lib/` | M3 | cause: NUM, STR; also rows S5, S9, S12, S14 |
| 118 | `test/ts/std-lib2.ns` | rewritten | `conformance/run/corpus/ts-std-lib2/` | M3 | cause: NUM, STR; also rows S5, S9 |
| 119 | `test/ts/string-values.ns` | rewritten | `conformance/run/corpus/ts-string-values/` | M3 | cause: SYN or TYP; also rows S2, S5, S22 |
| 120 | `test/ts/sugar-alt-bind.ns` | respelled | `conformance/run/corpus/ts-sugar-alt-bind/` | M2 | golden file kept; rows S2, S5 |
| 121 | `test/ts/sugar-attrs.ns` | respelled | `conformance/run/corpus/ts-sugar-attrs/` | M5 | golden file kept; rows S2, S5, S19; foreign forms (M5) |
| 122 | `test/ts/sugar-bytes.ns` | rewritten | `conformance/run/corpus/ts-sugar-bytes/` | M3 | cause: STR |
| 123 | `test/ts/sugar-enums.ns` | rewritten | `conformance/run/corpus/ts-sugar-enums/` | M3 | cause: SYN or TYP; also rows S2 |
| 124 | `test/ts/sugar-is.ns` | rewritten | `conformance/run/corpus/ts-sugar-is/` | M3 | cause: SYN or TYP; also rows S1, S2, S5 |
| 125 | `test/ts/sugar-late-defaults.ns` | unchanged | `conformance/run/corpus/ts-sugar-late-defaults/` | golden file kept; rows S5, S18 | golden file kept; rows S5 |
| 126 | `test/ts/sugar-lib.ns` | rewritten | `conformance/run/corpus/ts-sugar-lib/` | M3 | cause: NUM, STR, SYN; also rows S4, S5, S9, S12 |
| 127 | `test/ts/sugar-literal-types.ns` | check | `check/corpus-sugar-literal-types.cn` | M3 | marks: `literal-type` |
| 128 | `test/ts/sugar-loops2.ns` | rewritten | `conformance/run/corpus/ts-sugar-loops2/` | M3 | cause: NUM, SYN; C-style `for` and `do while` become `while`; also rows S1, S12, S25 |
| 129 | `test/ts/sugar-more.ns` | rewritten | `conformance/run/corpus/ts-sugar-more/` | M5 | cause: NUM, SYN; async: `spawn f()` and `await`; also rows S5, S9 |
| 130 | `test/ts/sugar-ns.ns` | respelled | `conformance/run/corpus/ts-sugar-ns/` | M2 | golden file kept; rows S2, S5; 1 helper module(s) from `-dep` files |
| 131 | `test/ts/sugar-operators.ns` | rewritten | `conformance/run/corpus/ts-sugar-operators/` | M3 | cause: NUM, SYN; also rows S1, S12, S14 |
| 132 | `test/ts/sugar-opfns.ns` | check | `check/corpus-sugar-opfns.cn` | M3 | marks: the error of an operator function and of an index function (SYN15) |
| 133 | `test/ts/sugar-overloads.ns` | check | `check/corpus-sugar-overloads.cn` | M3 | marks: `ts-overload`; two methods with one name in two `impl` blocks (SYN15) |
| 134 | `test/ts/sugar-patterns.ns` | rewritten | `conformance/run/corpus/ts-sugar-patterns/` | M3 | cause: STR, SYN; `do while` becomes `while`; the rest pattern becomes `slice`; also rows S1, S2, S5, S25 |
| 135 | `test/ts/sugar-shadow.ns` | check | `check/corpus-sugar-shadow.cn` | M3 | marks: a second binding of one name in one block (SYN3) |
| 136 | `test/ts/sugar-spawn-stmt.ns` | rewritten | `conformance/run/corpus/ts-sugar-spawn-stmt/` | M5 | cause: ASY; `spawn(...)` and `join()` become `spawn f()` and `await task`; also rows S17 |
| 137 | `test/ts/sugar-spread.ns` | unchanged | `conformance/run/corpus/ts-sugar-spread/` | M2 | golden file kept; rows S5 |
| 138 | `test/ts/sugar-type-args.ns` | rewritten | `conformance/run/corpus/ts-sugar-type-args/` | M3 | cause: NUM; also rows S5, S12 |
| 139 | `test/ts/sugar-utility-types.ns` | check | `check/corpus-sugar-utility-types.cn` | M3 | marks: `ts-utility-type` |
| 140 | `test/ts/tag-field.ns` | respelled | `conformance/run/corpus/ts-tag-field/` | M2 | golden file kept; rows S2 |
| 141 | `test/ts/templates-import.ns` | check | `check/corpus-templates-import/` | M3 | marks: `ts-type-template`; a folder case with its helper module |
| 142 | `test/ts/templates.ns` | check | `check/corpus-templates.cn` | M3 | marks: `ts-type-template` |
| 143 | `test/ts/tuples-generic.ns` | rewritten | `conformance/run/corpus/ts-tuples-generic/` | M2 | moved from "respelled": a tuple as a key of a `Set` (TYP5: [next]); the key becomes a `string`; also rows S5, S9 |
| 144 | `test/ts/tuples.ns` | rewritten | `conformance/run/corpus/ts-tuples/` | M3 | cause: NUM; `/` on `int` becomes `a.div(b)` (S13); golden file kept; also rows S5, S9 |
| 145 | `test/ts/type-pattern.ns` | check | `check/corpus-type-pattern.cn` | M3 | marks: `union-type`; a type as a pattern |
| 146 | `test/ts/value-aliasing.ns` | rewritten | `conformance/run/corpus/ts-value-aliasing/` | M2 | moved from "respelled": records as keys of `Set` and `Map` (TYP5: [next]); the keys become `string` values, and the golden file is new; also rows S9, S11 |
| 147 | `test/ts/visibility.ns` | unchanged | `conformance/run/corpus/ts-visibility/` | M2 | golden file kept; rows S2, S5 |
| 148 | `test/ts/worker-foreign.ns` | parked | none | — | waits for workers ([next]) |
| 149 | `test/ts/worker-nested.ns` | parked | none | — | waits for workers ([next]) |
| 150 | `test/ts/worker.ns` | parked | none | — | waits for workers ([next]) |
| 151 | `test/rs/misc.ns` | rewritten | `conformance/run/corpus/rs-misc/` | M3 | cause: NUM; with `tokens.ns`; also rows S1, S2, S3, S8, S9, S12, S14 |
| 152 | `test/rs/modules.ns` | respelled | `conformance/run/corpus/rs-modules/` | M2 | golden file kept; rows S5; with `tokens.ns` as a helper module |
| 153 | `test/rs/warnings.ns` | rewritten | `conformance/run/corpus/rs-warnings/` | M3 | cause: NUM; with `tokens.ns` as a helper module; also rows S5 |
| 154 | `test/std/async.ns` | parked | none | — | waits for the module `std:async`, which is not in 0.1 (STD4) |
| 155 | `test/std/bigint.ns` | parked | none | — | waits for the module `std:bigint`, which is not in 0.1 (STD4) |
| 156 | `test/std/collections.ns` | parked | none | — | waits for the module `std:collections`, which is not in 0.1 (STD4) |
| 157 | `test/std/crypto.ns` | parked | none | — | waits for the module `std:crypto`, which is not in 0.1 (STD4) |
| 158 | `test/std/dates.ns` | rewritten | `conformance/run/corpus/std-dates/` | M5 | cause: STD; dates without a clock value (G10, point 11); also rows S1, S5, S12 |
| 159 | `test/std/decimal.ns` | parked | none | — | waits for the module `std:decimal`, which is not in 0.1 (STD4) |
| 160 | `test/std/derive-json.ns` | rewritten | `conformance/run/corpus/std-derive-json/` | M5 | cause: STD; the wire format of STD3; the golden file is new; also rows S2, S4, S12, S15 |
| 161 | `test/std/fs.ns` | parked | none | — | waits for the module `std:fs`, which is not in 0.1 (STD4) |
| 162 | `test/std/http.ns` | rewritten | `conformance/run/corpus/std-http/` | M5 | cause: STD; only the types of `std:http` (`Request`, `Response`, `Headers`), no network (G10, point 11); `fetch` and `serve` are covered by the contract test of TEST5; also rows S4, S17 |
| 163 | `test/std/io.ns` | parked | none | — | waits for the module `std:io`, which is not in 0.1 (STD4) |
| 164 | `test/std/json-errors.ns` | rewritten | `conformance/run/corpus/std-json-errors/` | M5 | cause: STD; the errors of STD3; the golden file is new; also rows S2, S4, S12, S15, S27 |
| 165 | `test/std/json-text.ns` | rewritten | `conformance/run/corpus/std-json-text/` | M5 | cause: STD; the wire format of STD3; the golden file is new; also rows S2, S9, S12, S15 |
| 166 | `test/std/json.ns` | rewritten | `conformance/run/corpus/std-json/` | M5 | cause: STD; the wire format of STD3; the golden file is new; also rows S4 |
| 167 | `test/std/log.ns` | parked | none | — | waits for the module `std:log`, which is not in 0.1 (STD4) |
| 168 | `test/std/math.ns` | rewritten | `conformance/run/corpus/std-math/` | M5 | cause: STD; the `Math` functions of the prelude; no inexact function is printed (G10, point 3); also rows S5 |
| 169 | `test/std/path.ns` | parked | none | — | waits for the module `std:path`, which is not in 0.1 (STD4) |
| 170 | `test/std/process.ns` | rewritten | `conformance/run/corpus/std-process/` | M5 | cause: STD; only `process.args()` and `process.exit`; no value from outside (G10, point 11) |
| 171 | `test/std/random.ns` | parked | none | — | waits for the module `std:random`, which is not in 0.1 (STD4) |
| 172 | `test/std/regex.ns` | parked | none | — | waits for the module `std:regex`, which is not in 0.1 (STD4) |
| 173 | `test/std/text.ns` | parked | none | — | waits for the module `std:text`, which is not in 0.1 (STD4) |
| 174 | `test/std/time.ns` | rewritten | `conformance/run/corpus/std-time/` | M5 | cause: STD; no value of `now` or `monotonic` is printed (G10, point 11): the case prints only comparisons such as `elapsed >= 20.0` after `await time.sleep(20)` (`../language/prelude-and-std.md`, section 18.1), and the order of two tasks whose sleeps differ by 100 ms or more; also rows S12, S17 |
| 175 | `test/std/uuid.ns` | parked | none | — | waits for the module `std:uuid`, which is not in 0.1 (STD4) |

### 10.4 The counts

| Class | Count | Steps |
| --- | --- | --- |
| unchanged | 18 | M1: 1 (e02); M2: 17 |
| respelled | 62 | M2: 58; M5: 4 (async-lambda, gaps2, import-forms, sugar-attrs) |
| rewritten | 60 | M1: 1 (e01); M2: 22; M3: 25; M5: 12 |
| check | 13 | M3: 13 |
| parked | 22 | none |
| total | 175 | |


The gates of ROAD hold: M2 needs 99 corpus cases (2 of M1, 17 + 58 + 22 of M2), M3 the 25 rewritten programs whose step is M3 (23 of `test/ts`, 2 of `test/rs`) and the 13 check cases, and M5 the 16 cases with async, foreign forms and `std` rewrites (4 respelled and 12 rewritten).

Nine programs move from "unchanged" or "respelled" to "rewritten". The survey sorted the corpus under draft 1; two later decisions remove forms that these programs use (TEST1; R5-127; CD-testing-33):

- TYP5 allows only `bool`, `int`, the fixed-width types, `char`, `string` and an enum without payload as the key of a `Map` or the element of a `Set` in 0.1; a record or tuple key is [next]. This moves `e08`, `l30`, `generic-record`, `recursive-record2`, `tuples-generic` and `value-aliasing`.
- SYN1 gives an array no pattern, and SYN14 rejects a rest pattern (`ts-pattern-rest`). This moves `destructure-deep`, `guards-destructure` and `destructure-rest`.

All nine stay in the gate of M2, so the counts of ROAD do not change.

### 10.5 The new cases

The corpus has no case for a trap ending, a `test` block, an `extern`, raw text, `Task.all` or the failure of a task (TEST1). These cases are written new. Each line gives the path relative to `tests/` and what the case shows. (CD-testing-34)

**Traps** (`run/traps/`; M1 and M2):

- `conformance/run/traps/integer-overflow/`: `int.MAX + n` with `n` read from a computation traps with `integer overflow` after one printed line.
- `conformance/run/traps/division-by-zero/`: `a % b` with `b` computed to 0 traps with `division by zero`.
- `conformance/run/traps/assert/`: `assert(total == 3, "sum")` with `total` 2 traps with `assertion failed`; the message is not part of the line.
- `conformance/run/traps/trap-message/`: `trap("stop here")` ends with `trap: stop here`.
- `conformance/run/traps/index-out-of-range/`: the read `xs[3]` of a three-element array traps after two printed lines (M2).
- `conformance/run/traps/null-value/`: `x!` on a `null` optional traps with `null value` (M2).
- `conformance/run/traps/index-in-loop/`: the sample of section 5.2 (M2).
- `conformance/run/traps/print-trap-in-part/`: one printed line, then ``print(`total: ${int.MAX + n}`)`` with `n` read from a computation traps with `integer overflow`; standard output holds only the first line, with no `total: ` (STR7) (M2).
- one case for each other first line of `../language/execution.md`, section 5.2, named by the line (the line `foreign exception` is the case `conformance/run/ffi/foreign-exception/`): `conversion-out-of-range`, `negative-exponent`, `invalid-char`, `invalid-argument`, `wrong-thread` (M5), `used-while-initialized`, `initializer-failed` (M2).

**Tests** (`run/tests/`; M3 and M5; section 5.9):

- `conformance/run/tests/pass/`: two tests that pass on four targets.
- `conformance/run/tests/fail-message/`: an `assert` with a message and an `assertEqual` fail; the run goes on.
- `conformance/run/tests/trap-in-test/`: a trap in the second of three tests; the third runs in a new process (`../language/execution.md`, section 8.5).
- `conformance/run/tests/compare-targets/`: a test whose body has `#if (swift) { assertEqual(1, 2) }`; the output lists each target and the points of G10 (section 9).
- `conformance/run/tests/module-state/`: the sample of `../language/execution.md`, section 8.5: module state is kept between tests and is fresh after a trap.
- `conformance/run/tests/canoa-extension/`: a test block in a `.canoa` module.
- `conformance/run/tests/await/`: a test that awaits an `async fn` (M5; MOD4).

**`extern` and raw text** (`run/ffi/`; M5):

- `conformance/run/ffi/extern-host/`: a host-form `extern fn` with its host files under `host/<target>/`.
- `conformance/run/ffi/extern-inline/`: an inline `extern fn` with one text for each target.
- `conformance/run/ffi/extern-async/`: an `extern async fn` awaited in `main`.
- `conformance/run/ffi/extern-type/`: an `extern type` passed through Canoa code.
- `check/ffi-extern-outside-configuration.cn`: the use of an `extern` outside its configurations.
- `check/ffi-wrong-host-function-ts/`, `check/ffi-wrong-host-function-rust/`, `check/ffi-wrong-host-function-swift/` and `check/ffi-wrong-host-function-kotlin/`: each configures one target, and its host file under `host/<target>/` has a function that does not match its `extern fn`; the mark `target-text-error` stands at the `extern` line (FFI11).
- `conformance/run/ffi/foreign-failure/`: a foreign failure that arrives as `.Err`.
- `conformance/run/ffi/foreign-exception/`: a foreign exception that ends with the trap `foreign exception`.
- `conformance/run/ffi/raw-block/`: a top-level raw block on each target.
- `conformance/run/ffi/raw-fence/`: raw text with a fence of three backticks.
- `conformance/run/ffi/ts-imports-canoa/`: the hand-written entry `main.ts` imports `./todos.cn.ts` and prints its results, on Node (FFI8; issue 12; section 5.3).

**Foreign TypeScript values** (`run/foreign/`; M5; `ts` only, by its `canoa.json`):

- `conformance/run/foreign/member-call/`: a call of a member of an npm value.
- `conformance/run/foreign/new/`: `new Name(...)` on a foreign class.
- `conformance/run/foreign/callback/`: a Canoa lambda as a callback of a library.
- `conformance/run/foreign/typed-binding/`: the conversion of a foreign value at a typed binding.
- `check/foreign-any-rejected/`: a foreign value of type `any` where a Canoa type is written (dropped if lab L4 drops the rule). It configures `ts` only, by its `canoa.json`.
- `check/foreign-wrong-argument/`: a wrong argument to a foreign function, reported at the Canoa position. It configures `ts` only, by its `canoa.json`.
- `conformance/run/foreign/getter-view/`: a library getter calls a Canoa lambda that changes a top-level `let` while a view of it is live (FFI5a, point 11).
- `check/foreign-narrowing-ends/`: a narrowing fact of a top-level `let` ends at the read of a foreign member (TYP9, point 4).

A check case with a mark `target-text-error` or `target-text-warning` (CN4601, CN4602) is also checked by the tool of its target (FFI11, TEST2). Such a case has its own `canoa.json`, which configures one target; step 1 of section 6.2 checks this. When its build with `Goal::Copies` has no error, the runner does four things. First, it builds the case with `Goal::Emit` for its target, with `BuildOptions::debug`, no name space and, for `ts`, `EmitOptions::check_layout`. Second, it writes the outputs, the runtime and the files of `host/<target>/` into the project of one case (section 6.3), `target/conformance/check/<case>/<target>/`, with `plan_writes` and `canoa_host::apply`. For `ts` this is the check folder of `../language/interop.md`, section 12.2, folder rules 1 to 3, for a package with no `tsconfig.json`; `rootDirs` is left out, because the folder holds every file. The host files stand in the source folder, beside the module files, and `node_modules` is linked to `<suite>/node_modules` (section 6.4). For `rust` it is a library crate: the `Cargo.toml` of section 7 with its `[dependencies]` table, and `src/lib.rs` with the line `#![forbid(unsafe_code)]`, the `include!` line of `../targets/rust.md`, section 3.2, for the output folder `src/canoa`, and `mod host;` when the case has host files; the host file is `src/host.rs`. For `swift` it is the `Package.swift` of section 7 with a library target (`.target`) in place of the executable target, because an executable target with no `main.swift` fails to link (Swift 6.4.2, measured). The target is named after the Swift module of the `canoa.json` of the case, and its path is `Sources/<module>`; the outputs, the runtime and the host files stand in that folder. For `kotlin` the outputs, the runtime and the host files stand under `src/`. Third, it runs one command in that folder with `canoa_host::run` and no time limit, with the settings of TEST3 but without the flags that make a warning an error: `node <suite>/node_modules/tsc-newest/bin/tsc --noEmit --pretty false -p tsconfig.json`; `cargo +stable check --message-format=json` with no `RUSTFLAGS`; `swift build -c debug --build-system native` with the environment variable `NO_COLOR=1`; or the `kotlinc` command of the variant `jvm` of section 6.4 without `-Werror`. With `-Werror`, kotlinc adds the line `error: warnings found and -Werror specified`, which has no position (kotlinc 2.4.10, measured). `swift build` writes color codes into its machine form unless `NO_COLOR=1` is set, and its default build system reports the errors of one failed file only, a different file from run to run; `--build-system native` reports every failed file (Swift 6.4.2, measured). Fourth, it maps the output with `canoa_project::map_tool_errors` (`Tool::Tsc`, `Tool::Cargo`, `Tool::Swift`, `Tool::Kotlinc`). Only a line in the machine form of the tool is a diagnostic; a line with no position (`error: Build failed`, a rustc message `failure-note`) is not. Two equal native diagnostics of one run (the same file, line, column, severity and message) count one time, because `swift build --build-system native` prints an error in a declaration two times (measured). The marks are compared by section 4.3 with the diagnostics of `Goal::Copies` and the mapped diagnostics together, so a warning that no mark names fails the case. A tool that cannot check the case gives `target-not-checked` (CN5201) on line 1 of `canoa.json`, an unexpected pair. A foreign-value check case holds the `package.json` of its npm packages, as a run case does (section 5.3, CD-testing-51). (CD-testing-35)

**Async** (`run/async/`; M5):

- `conformance/run/async/task-start/`: a task starts at its `spawn`, and its arguments are read there.
- `conformance/run/async/failure-at-await/`: a task that returns `.Err` gives it at the `await`.
- `conformance/run/async/unobserved-trap/`: a trap in a task that nothing awaits ends the program.
- `conformance/run/async/end-of-program/`: the program ends after `main` and every task.
- `conformance/run/async/task-all/`: `Task.all` of three tasks gives the results in the order of the tasks.
- `conformance/run/async/module-state-await/`: module state read across an `await`.
- `conformance/run/async/spawn-lambda/`: a spawn of a lambda value.
- `conformance/run/async/trap-in-task-all/`: a trap inside one task of `Task.all`.

**`std:json`** (`run/std/`; M5): one case `conformance/run/std/json-wire-<n>/` for each row `n` of the wire table, and one case `conformance/run/std/json-decode-<n>/` for each decode rule `n` of `../language/prelude-and-std.md`, section 17.

**Tables of numbers and text**: the cases of section 5.12, the equivalence tables of section 5.11, and the index-rule cases of section 5.10.

**`print`** (`run/text/`; M2 and M5):

- `conformance/run/text/print-nested/`: a hole of `print` calls a function that prints, and `print(f())` calls a function `f` that prints and returns a string; each inner line comes first, and each outer line is whole (STR7) (M2).
- `conformance/run/text/print-exit-in-part/`: after one printed line, a hole of `print` calls a function that calls `process.exit(3)`; standard output holds only the first line, and the status is 3 (STR7) (M5, because `std:process` lands at M5).

**Native conversions** (`run/numbers/`; M3):

- `conformance/run/numbers/conversions-same-native-type/`: `i64(n)`, `i64.wrap(n)` and `i64(i)` with `n: int` and `i` the counter of a loop over `0..<3` (a `Counter32` counter on Kotlin), `x << c` with `x: u32` and `c: u32`, a `float` hole and an `f32` hole print the same text on four targets and compile under the flags of TEST3 (`../language/numbers-and-text.md`, section 6, rule 8).

**The ownership lab** (TEST7, point 7; `../language/values-and-ownership.md`, section 13.5):

- the eight programs, in `conformance/run/ownership/<file>/` with the name of the lab file without its extension: `01-record-copy`, `02-todo-list`, `03-reducer`, `04-ssr-table`, `05-closures`, `06-nested-collections`, `07-state-machine`, `08-self-change`. Each has `expected.txt` and `copies.txt`; program 4 respells `html.length` and program 7 `t.length` to `count()` (STR2);
- the 30 counter-examples that run, in `conformance/run/ownership/<id>/` with the id in lower case: `c01`, `c02`, `c03`, `c04`, `c05a`, `c05b`, `c06`, `c07`, `c08`, `c09a`, `c09c`, `c10`, `c11a`, `c11c`, `c12`, `c13`, `c14a`, `c14b`, `c15` (`unsupported` on Swift, ERR3, point 5), `c16a`, `c18`, `c19`, `c20`, `c21`, `p2-c1` (without the call of `swap2`), `p2-c2`, `p2-c3`, `p2-c4`, `p2-c5`, `p2-c6`;
- the three check cases: `check/ownership-c09b.cn` (X1), `check/ownership-c16b.cn` (X4), `check/ownership-p2-c1.cn` (X1);
- the cases of the newer rules, in `conformance/run/ownership/<name>/`: `spawn-lambda`, `spawn-kept-param`, `await-twice`, `frozen-module-state`, `frozen-ref-loop`, `fn-value-view`, `fn-value-twice`, `fn-value-calls`, `pattern-paths`, `optional-chain`;
- `conformance/run/ownership/apply-reaches-variable/`: `apply(&total, (x) => { addToTotal(x) })` (VAL6);
- `conformance/run/ownership/sortby-self/`: the `&self` receiver of `sortBy` with a direct lambda (VAL6).

Of the 26 counter-examples of the first part, 2 are check cases (C09b, C16b) and 24 are run cases. The 6 of the second part are run cases, and P2-C1 also gives the check case of its call. So the 32 counter-examples give 30 run cases and 3 check cases (TEST7).

## 11. The cases of the gate of M1

The gate of M1 asks for 12 run cases and 5 check cases on four targets, on Linux and macOS, in the mode `normal` (ROAD). They are the gate list `tests/gates/m1.txt`. (CD-testing-36)

| # | Case (relative to `tests/`) | What ROAD asks |
| --- | --- | --- |
| 1 | `conformance/run/corpus/legacy-e01/` | the number forms of the corpus |
| 2 | `conformance/run/corpus/legacy-e02/` | the string program of the corpus |
| 3 | `conformance/run/numbers/print-numbers/` | the text of `int` and `float` in `print` |
| 4 | `conformance/run/text/print-bool-string/` | the text of `bool` and `string` in `print` |
| 5 | `conformance/run/traps/integer-overflow/` | a result out of range |
| 6 | `conformance/run/traps/division-by-zero/` | a division by zero |
| 7 | `conformance/run/traps/assert/` | `assert` |
| 8 | `conformance/run/traps/trap-message/` | `trap` |
| 9 | `conformance/run/syntax/canoa-extension/` | one case in `.canoa` |
| 10 | `conformance/run/syntax/both-extensions/` | one case with both extensions |
| 11 | `conformance/run/syntax/control-flow/` | `if`, `while`, `for` over a range, `const`, `let` |
| 12 | `conformance/run/text/templates-calls/` | templates and calls |
| 1 | `check/syntax-expected-expression.cn` | an error of the parser: `expected-expression` |
| 2 | `check/types-unknown-name.cn` | `unknown-name` |
| 3 | `check/types-type-mismatch.cn` | `type-mismatch` |
| 4 | `check/modules-same-name/` | `same-module-name`, CN2200 (TEST1); the mark stands on line 1 of `util.cn`, the second of the two files in the order of their paths as UTF-8 bytes (`../language/diagnostics.md`, section 2.3, rule 6; CD-testing-54) |
| 5 | `check/numbers-division-gives-float.cn` | `division-gives-float` (NUM2) |

The table of 1,000 `float` values is the case `conformance/run/numbers/float-text-1000/` (section 5.12). It is in the gate list too.

The case `legacy-e01` in Canoa:

```canoa
fn average(a: int, b: int): int {
  return (a + b).div(2)
}

export fn main() {
  print(`${average(7, 2)}`)
  print(`${(-7).div(2)} ${-7 % 2}`)
  const big = 3000000000
  print(`${big * 2}`)
  print(`${7 / 2} ${1.0} ${0.1 + 0.2} ${1e21}`)
  print(`${-7 / 2}`)
  print(`${average(2147483647, 1)}`)
}
```

Its new `expected.txt`: `int` has 53 bits, so the last line no longer traps (NUM1). `toFloat(7) / 2.0` becomes `7 / 2` (S13, S14). The line of `toInt` is dropped, because no conversion from `float` to `int` is in the language of M1; the line `-7 / 2` shows the `float` result of `/` in its place:

```text
4
-3 -1
6000000000
3.5 1 0.30000000000000004 1e+21
-3.5
1073741824
```

The case `legacy-e02` in Canoa; `expected.txt` is the POC file:

```canoa
export fn main() {
  const a = "é"
  const b = "e\u{301}"
  print(`${a.count()} ${b.count()} ${a == b}`)
  const face = "\u{1F600}"
  print(`${face.count()} ${"\u{FF5E}" < face}`)
  const name = "Ana"
  print(`Hi, ${name}! ` + name)
}
```

```text
1 2 false
1 true
Hi, Ana! Ana
```

The language of M1 holds five members of the prelude (ROAD). `int.div` (NUM2) and `string.count` (STR2) are called by these two cases. `int.MAX` (NUM1) is read by `traps/integer-overflow/`. `float.NaN` and `float.Infinity` (NUM6) are printed by `numbers/float-text-1000/`. The prelude text of M1 declares them, and step 3 of M1 checks a call of a method on an `int` or a `string` value and the use of a constant of `int` or `float`. No conversion is in the language of M1, so the port of `e01` drops the line of `toInt`. (CD-testing-37)

The check case `check/numbers-division-gives-float.cn`:

```canoa
fn half(n: int): int {
  return n / 2                     //~ division-gives-float
}

export fn main() {
  print(half(7))
}
```

The whole suite of M1, built and run on four targets, takes under 60 seconds on the CI machine (ROAD; lab L5). The time is the wall-clock time of `canoa_conformance --list tests/gates/m1.txt --mode normal` with warm native caches. (CD-testing-36)

## 12. Benchmarks

### 12.1 Layout

```text
benchmarks/
  budgets.toml                 the budgets (section 12.3)
  <workload>/
    workload.toml              the size and the step of the gate
    main.cn                    the Canoa program, with its helper modules
    input/                     input files, when the workload reads one
    ts/main.ts                 the hand-written TypeScript program
    rust/Cargo.toml, rust/src/main.rs
    swift/Package.swift, swift/Sources/Bench/main.swift
    kotlin/src/Main.kt
```

The hand-written programs are idiomatic for their ecosystem and reviewed (TEST4): borrows, `&mut` and `serde_json` in Rust; structs and a direct writer in Swift, not `Codable`; `StringBuilder`, primitive arrays and kotlinx.serialization in Kotlin; `JSON.stringify`, spread and `map` in TypeScript.

`workload.toml` (CD-testing-38):

```toml
size = 10000       # the argument of a timed run
step = "M2"        # the step whose gate holds the budget; "none" for a workload with no budget
```

Each program takes one argument, the size `n`, does the work for `n`, and prints one line: a digest of the result (a sum, a length, a hash of the text). The Canoa program reads the size with `int.parse(args[0])!` in `export fn main(args: string[])` (MOD3, NUM5; ROAD, content of M2). The generated program and the hand-written programs must print the same line. A program with `n = 0` does no work; its run measures the start of the process.

The workloads (TEST4):

| Workload | Work | Step |
| --- | --- | --- |
| `reducer-in-place` | a reducer over 10,000 records, change in place | M2 |
| `reducer-immutable` | the same reducer in the immutable style, against hand-written code in the same style | M2 |
| `recount` | a loop over one field, a change of another | M2 |
| `state-machine` | a state machine with a large payload | M2 |
| `numeric-loop-int`, `numeric-loop-float` | the numeric loop with `int` and with `float`: one fold, against plain 64-bit code with no checks (O21) | M2 |
| `numeric-loop-i32`, `numeric-loop-i64` | the numeric loop with `i32` and with `i64` | M3 |
| `matmul` | the matrix product of `../language/numbers-and-text.md`, section 3.3.7, 160 × 160, `float[]` with `int` indices: the benchmark of the index rule (R1-044) | M2 |
| `map-cache` | get, set, word count on a `Map<string, int>` | M2 |
| `render` | a page rendered from components with `html.escape`, against hand-written code with the same escape algorithm | M5 |
| `json-encode`, `json-decode` | JSON of a list of records, against the usual library of the target | M5 |
| `text-scan` | a text of 50 kB cut into fields | M5 |
| `module-state` | a counter and a list read by three functions | M5 |
| `derived-list` | `filter`, then a reducer | M2 |
| `tree-leaves` | a tree walk that stores only the leaves (the guard of VAL5) | M2 |
| `reducer-history` | a reducer with a history; measured, no budget (C-10) | none |
| `cache-hit-part` | a cache hit that returns a part of state; measured, no budget (C-9) | none |
| `view-model` | a view model built from parts of state; measured, no budget (C-9) | none |

`derived-list` and `tree-leaves` are gates of M2 (TEST4): the chain nodes of STD1 land in M2 (`../language/values-and-ownership.md`, stage S6), and the tree walk guards VAL5, which lab L6 settles at the start of M2. `numeric-loop-i32` and `numeric-loop-i64` are gates of M3, where the fixed-width types land (R5-130). (CD-testing-39)

### 12.2 The harness

`canoa_conformance --bench [<workload>...]` runs the harness (CD-testing-40). For each workload and target:

1. **Build.** The harness writes the Canoa program into the project of one case of section 6.3, `target/bench/<workload>/<target>/`, with no name space, so that its runtime holds only the parts that the workload uses, as in a user build (TGT6, G8), and builds it with `BuildOptions::debug` false (`--release`) and the release flags of TGT6. Rust: the profile `[profile.release]` with `opt-level = 3`, `lto = "fat"` and `codegen-units = 1`, and `cargo +stable build --release`. Swift: `swift build -c release`, which compiles the whole module with `-O`. Kotlin: the `kotlinc` line of section 7. TypeScript: no build. Each hand-written program is built with the same command in its folder; its Rust `Cargo.toml` has the same profile. A generated program and a hand-written program both run as `<program> <n>` (R5-131).
2. **Check** the output: run both programs with `n = size / 100`. The two lines must be equal; otherwise the workload fails with "the outputs differ".
3. **Time.** Run eleven pairs with `n = size`: the hand-written program, then the generated program. Drop the first pair. Then run eleven pairs with `n = 0` and drop the first pair. Each run is timed by the wall clock of the harness (`canoa_host::Stopwatch`), and its peak memory is the maximum resident set size that GNU time reports with `-f %M` (`/usr/bin/time` on Linux, `gtime` on macOS; section 14.3).
4. **Compute.** The time of a program is the median of its ten runs with `size` minus the median of its ten runs with 0. The time ratio is the time of the generated program divided by the time of the hand-written program. The memory ratio is the median peak memory of the generated program with `size` divided by that of the hand-written program. A time of 0 or less fails the workload with "the size is too small".
5. **Judge.** The workload passes on the target when both ratios are at most the budget of `budgets.toml` (G8, TEST4), and neither ratio grew by more than 10% against the last stored result of `main` on the same CPU model (section 12.4). A workload with no budget is measured and stored only.

TypeScript runs on Node and on Bun: the hand-written program runs on the same engine as the generated one, each engine has its own ratios, and each must pass the one `ts` budget. Kotlin runs on the JVM. Swift runs on Linux and on macOS (TEST4). Rust uses the flags of the template.

The harness measures the whole process, so a workload needs no clock in Canoa: `std:time` arrives at M5, after the gate of M2.

### 12.3 `budgets.toml`

One number for each workload and target: the ratio may not be above it, for time and for peak memory (TEST4). The file uses this subset of TOML, which the runner reads with its own reader (TOOL3 lists no TOML crate): comment lines with `#`, empty lines, a line `[<section>]`, and lines `<key> = <number>`, where a number is digits with an optional fraction. A section is a workload, and its keys are the four targets; the section `[compiler]` has the keys `check-cold-s`, `build-cold-s`, `edit-to-diagnostics-s`, `facts-s` and `peak-memory-mb`, the budgets of section 12.6 in seconds and megabytes. Every other line is an error that ends the run with exit code 2. (CD-testing-41)

The start values (TEST4):

```toml
# ratio = generated / hand-written; it bounds time and peak memory (TEST4)

[reducer-in-place]
ts = 1.1
rust = 1.1
swift = 1.1
kotlin = 1.1

[reducer-immutable]
ts = 1.2
rust = 1.2
swift = 1.2
kotlin = 1.2

[recount]
ts = 1.5
rust = 1.5
swift = 1.5
kotlin = 1.5

[state-machine]
ts = 1.1
rust = 1.1
swift = 1.1
kotlin = 1.1

[render]
ts = 1.4
rust = 1.2
swift = 1.4
kotlin = 1.1

[json-encode]
ts = 1.3
rust = 1.3
swift = 1.3
kotlin = 1.3

[json-decode]
ts = 1.5
rust = 1.5
swift = 1.5
kotlin = 1.5

[numeric-loop-i32]
ts = 1.1
rust = 1.1
swift = 1.1
kotlin = 1.1

[numeric-loop-i64]
ts = 1.1
rust = 1.1
swift = 1.1
kotlin = 1.1

[numeric-loop-float]
ts = 1.1
rust = 1.1
swift = 1.1
kotlin = 1.1

[numeric-loop-int]
ts = 2.0
rust = 2.0
swift = 2.0
kotlin = 2.2

[matmul]
ts = 2.0
rust = 2.0
swift = 2.0
kotlin = 4.0

[map-cache]
ts = 1.5
rust = 1.5
swift = 1.5
kotlin = 1.5

[text-scan]
ts = 1.5
rust = 1.5
swift = 1.5
kotlin = 1.5

[module-state]
ts = 1.2
rust = 1.5
swift = 1.5
kotlin = 1.2

[derived-list]
ts = 1.5
rust = 1.5
swift = 1.5
kotlin = 1.5

[tree-leaves]
ts = 1.5
rust = 1.5
swift = 1.5
kotlin = 1.5

[compiler]
check-cold-s = 0.5
build-cold-s = 1.0
edit-to-diagnostics-s = 0.05
facts-s = 0.01
peak-memory-mb = 500
```

`matmul` has the start values of TEST4: those of the numeric loop with `int` on TypeScript, Rust and Swift, and 4.0 on Kotlin, where 64-bit index arithmetic alone costs 2.2 times `Int` code and the index rule gains nothing (CD-testing-42).

### 12.4 The machine rule

The benchmarks run on one fixed class of machine (TEST4). (CD-testing-43)

- **Linux x64**, a self-hosted CI machine with the label `canoa-bench`: 8 cores or more, the CPU frequency governor `performance`, no other job at the same time. It runs every workload on every target and the compiler benchmark.
- **macOS arm64**, a self-hosted CI machine with the label `canoa-bench-mac`, under the same rules. It runs the Swift workloads only (TEST4: Swift on Linux and macOS).
- Each result file records the CPU model, the core count, the kernel, the version of each tool, and the release flags of each target (TGT6: the benchmark report names them). For each workload, target and engine it holds the two medians of each program (milliseconds and kilobytes) and the two ratios; the `[compiler]` values have their own entries. For each kind of request of the load test (section 13), it also holds the two median throughputs and their ratio (hand-written / `api/`). A result is compared only with results of the same CPU model; a new model starts a new base line.
- The raw results are stored in the repository (TEST4): the benchmark job on the branch `main` adds one JSON file for each run to the branch `bench-results`, as `<machine>/<date>-<commit>.json`, where `<machine>` is the label of the machine, `<date>` the UTC time of the run as `YYYYMMDDTHHMMSSZ`, and `<commit>` the first 12 hex digits of the commit. The last file is the one with the latest `<date>`. Other branches compare with the last file of `main` and store nothing.

### 12.5 The benchmark of each fast form

| Fast form (ROAD, rule 4) | Benchmark (TEST4) |
| --- | --- |
| the proof and the index rule of NUM1 | `numeric-loop-int`, `matmul` |
| the builder and the append forms of STR4 | `render` |
| the chain node of STD1 | `derived-list` |
| the primitive list of TGT5 | `numeric-loop-*` and `map-cache` on Kotlin |
| `inline` of TGT5 | `derived-list` on Kotlin |
| moves and aliases of VAL3 | `reducer-in-place`, `reducer-immutable`, `recount`, `state-machine` |

### 12.6 The compiler budgets and the generated project

`crates/canoa_project/benches/compiler.rs` measures the budgets of TEST4 on a generated project of 100,000 lines in 500 modules, with 8 threads (`architecture.md`, section 17):

| Budget | Value | How it is measured |
| --- | --- | --- |
| a cold `canoa check`, steps 1 to 3 | 0.5 s | a new workspace, `set_text` of every file, `build` with `Goal::Check`, stopped after step 3 |
| a cold `canoa build` of one target | 1 s | the same, with `Goal::Emit`, one time for each target; each of the four must pass |
| an edit to the diagnostics | 50 ms | after a cold check, `set_text` of the module of 2,000 lines with one function body changed, then `build` with `Files::One` and `Goal::Check` |
| the facts step | 10 ms | `solve_facts` alone, after a cold check |
| peak memory | 500 MB | `VmHWM` of `/proc/self/status` after all of the above (CD-architecture-50) |
| one `transform` of the service | the first measurement | `build` with `Files::One` and `Goal::Emit` for TypeScript and `EmitOptions::vite` (from M5, when the service comes; TOOL10) |

The benchmarks call no `set_missing_folders`, so the list of missing source folders stays empty (section 4.1).

CI fails when a value is above its budget, and when a value grew by more than 10% against the last stored result of `main` (G8, TEST4). The same benchmark runs the static musl build of `canoa` against a glibc build with all cores; when musl loses more than 10%, the `linux-*` packages become glibc builds and two `linux-*-musl` packages are added (TEST4).

**The generated project** (CD-testing-44). `compiler.rs` makes it in memory with SplitMix64 and the seed 1:

- 500 modules: `m000.cn` has 2,000 lines and is the file of the edit; `m001.cn` to `m499.cn` share the other 98,000 lines: each has 196 lines, and `m001.cn` to `m196.cn` end with one more line, the comment `// pad`, so the project has exactly 100,000 lines (499 × 196 = 97,804);
- module `m<i>` imports from at most three modules with a lower number, so the import graph has no cycle;
- each module other than `m000.cn` holds 4 types (2 records, 1 enum with payloads, 1 enum without payload), 1 top-level `let`, and 10 functions; each function has a parameter `&` or plain, a `for` over an array, a `match` on the enum, a call of a function of an imported module, a lambda, and a template;
- `m000.cn` holds the same kinds of declaration, 10 times as many;
- every module passes `canoa check` with no diagnostic, so the budgets measure correct code.

### 12.7 The linear-time contract and the four hard inputs

For each of the four hard inputs, the time grows at most as the size, by the measure of TEST4 that the steps below give. `compiler.rs` runs the contract with the argument `--linear` (R5-129; CD-testing-45):

1. For each input and each series, build the input at each size.
2. Time `Snapshot::build` from a new workspace, one time with `Goal::Check` and one time with `Goal::Emit` for each target. The time is the best of five runs.
3. For each pair of next sizes `s1 < s2` of a series, where the size of an input is the number of its significant tokens (the tokens that are not trivia, `../language/grammar.md`, section 1.1): `T(s2) / T(s1) <= (s2 / s1) × 1.10`. The factor 1.10 allows the noise of a timer. For a doubling the bound is 2.2; a step that is quadratic gives about 4 and fails.

The depth of an input is the highest level of a node of its tree (`../language/grammar.md`, section 9.5; TOOL6). The enclosing declarations count: a statement directly in the body of a function has the level 3 (`Root` 0, `FnDecl` 1, `Block` 2). Each link of a chain counts one level. A nested call counts two levels: `CallExpr` and `ArgList`. No input has a node above the level 256, because a deeper input is the syntax error `nesting-too-deep` (TOOL6, CD-grammar-38). So the three inputs that grow in depth also grow in count, side by side (TEST4, R2-038).

**Input 1: reads of a `let` in a loop.** It grows in number. One function:

```canoa
fn reads(): int {
  let x = 1
  let s = 0
  let i = 0
  while (i < 1) {
    s += x
    s += x
    i += 1
  }
  x = 2
  return s + x
}

export fn main() {
  print(reads())
}
```

The generator writes the line `s += x` `N` times, for `N` = 1,000, 2,000, 4,000, 8,000 and 16,000. The POC took 33 s for 8,000 reads (`architecture.md`, section 17).

**Input 2: deep nesting.** One function nests `k` levels of `if` and `while`, one inside the other, alternating, and declares one binding for the whole nest, none for each level (`../language/values-and-ownership.md`, section 9.16):

```canoa
fn nest0(c: bool): int {
  let n = 0
  if (c) {
    while (n < 1) {
      if (c) {
        while (n < 1) {
          n += 1
        }
      }
    }
  }
  return n
}
```

This sample has `k` = 4. Each level adds an `IfStmt` or a `WhileStmt` and its `Block`, so two levels. The deepest nodes are the operands of `n += 1`, at the level `4 + 2k`.

**Input 3: nested calls.** One function holds one call nested `d` times:

```canoa
fn id(x: int): int {
  return x
}

fn call0(a: int): int {
  const r = id(id(id(a)))
  return r
}
```

This sample has `d` = 3. The deepest node is the argument `a`, at the level `4 + 2d`.

**Input 4: a chain of operators.** One function holds one chain of `n` operands:

```canoa
fn chain0(a: int): int {
  const r = a + a + a + a
  return r
}
```

This sample has `n` = 4. The operator `+` is left-associative, so the first operand is the deepest node, at the level `n + 3`. The values of `a` keep every sum in range at run time, and the input is only compiled.

**The series.** Each of inputs 2 to 4 has two series. The **depth series** has 200 functions side by side and grows in depth. The **count series** has the depth 64 and grows in the number of functions:

| Input | Depth series: parameter (deepest level) | Count series: functions at the depth 64 |
| --- | --- | --- |
| 2: nesting | `k` = 14 (32), 30 (64), 62 (128), 126 (256) | 250, 500, 1,000, 2,000 with `k` = 30 |
| 3: nested calls | `d` = 14 (32), 30 (64), 62 (128), 126 (256) | 250, 500, 1,000, 2,000 with `d` = 30 |
| 4: chain | `n` = 29 (32), 61 (64), 125 (128), 253 (256) | 250, 500, 1,000, 2,000 with `n` = 61 |

In the depth series one more level adds a fixed number of tokens to each function, so the token count grows about as the depth; step 3 compares by tokens, so a series need not double exactly. The POC was quadratic in the depth of nested calls (200, 400 and 800 levels took 20, 56 and 228 ms; `canoa-specs/survey/poc-impl-checker.md`, section 18.3); the depth series finds such work, which the count series cannot find (TEST4).

**Measured note** (2026-12-24; not a rule). The bound of step 3 is unchanged. On the development computer with little beside it, three runs of one binary held 34, 32 and 33 of the 35 series; before the repairs of this day 19 held. Two more runs, later that day and with a load of 1.2 to 1.9, held 28 and 33: the misses are steps of 1.10 to 1.16, and input 1 for TypeScript is in both. This is what is known about the misses (O25):

- **Two steps were not linear, and are repaired.** The text of a fix looked at every name of the file for each edit, so an input with a `prefer-*` warning for each function was quadratic in the number of functions: `canoa check` of 2,000 chains took 199 ms and takes 107 ms. The Swift pass for `switch consume` walked the inside of each block again, so nesting was quadratic in the depth: `k` = 126 took 411 ms and takes 283 ms.
- **The rest is the size of the data.** The chain with 5 functions, whose data is small, costs the same for each token at each depth: the steps for Rust and Swift are 0.99 to 1.04 times those of the tokens. The same depths with 200 functions give 1.05 to 1.12. The memory of the process grows from 41 to 105 MB there, and the page faults cost 3 to 5% of the largest size.
- **The largest step left** is input 1 from 8,000 to 16,000 reads: 1.06 with the best of 20 runs, and 1.08 to 1.14 with the best of five.
- **The step of input 1 for `canoa check` at 8,000 reads is the allocator, not the compiler** (2026-12-26). Two quiet runs gave 2.50 and 2.49 from 4,000 to 8,000 reads, and then 1.83 and 1.79. The work of that program (commit `f5f036d`) doubles in that step: 28,664 and 56,688 allocations, 13.3 and 26.6 MB allocated, 4.5 and 8.9 MB in the blocks that had to grow, 7.47 and 14.90 million taken branches (1.995 times; 1.997 in the next step). What does not follow the size is the page faults. The allocator of the C library gives free memory back to the kernel, and the next build gets it again page by page, at about 0.9 µs for a page. Whether a run pays this depends on the state of the heap that the runs before it left. The same program was built again and started with the same arguments: the best of five at 4,000 and 16,000 reads is a run with 1 and 269 faults, but at 8,000 reads each of the five runs has 2,214 to 3,010. The other goals, which come later in the same process, have no such step (2.03 to 2.06).
- **The proof of that cause.** The program ran 40 times in each of three ways on a loaded computer; the steps are those of the best processor time from 2,000 reads on. With the arguments of the quiet runs: 2.01, 2.57 and 1.83. With only a shorter path of the program in its arguments, which moves the heap: 2.02, 2.26 and 2.19. With the first arguments, and an allocator that keeps its memory (`GLIBC_TUNABLES`, the thresholds of trim and mmap): 2.05, 2.23 and 2.14. Of 50 other forms of the arguments (25 lengths of the path, each with one argument more or less), some have no run without faults at 4,000 or at 16,000 reads instead. So a change of the compiler that moves one allocation can move this step to another size, or take it away. Commit `141753f` shows it: its work also doubles (8.01 and 16.04 million taken branches), and with the same arguments its step to 8,000 reads is 2.10.
- **The number of instructions was measured on 2026-12-23, before the repairs.** A build with a counter in each basic block, where each block has the weight of its machine instructions, ran each input one time with one worker thread. In the count series, a step of the instructions is at most 1.004 times the step of the tokens. In the depth series, one more level costs the same at each depth: the cost of a level changes by a factor from 0.990 to 1.009 between two steps, for each input and goal. The counter does not see the instructions inside the allocator, `memcpy` and the precompiled standard library.
- **The first step of a depth series is not free.** The tokens of a function outside its levels (15 to 20) cost less than the tokens of a level. So in the depth series of inputs 3 and 4 the instructions for each token grow by a factor up to 1.094 in the first step, 1.046 in the second and 1.024 in the third, although each level costs the same. That leaves less than 1% of the 10% for the noise of the timer in the first step.
- **The text of input 2 is not linear in its tokens.** Each line is indented by its level, so the bytes grow with the square of the depth. From `k` = 14 to 126 the tokens grow 7.6 times, the source 48 times (0.14 to 6.8 MB) and the Rust output 52 times (0.26 to 13.4 MB; Swift and Kotlin the same). The peak memory for each token grows by up to 1.35 in a step. The compiler copies these bytes in blocks, which the counter of instructions does not see; their part of the time was not measured.
- **The times of a loaded computer do not judge the code.** Three runs of the contract with one binary, at a load of 28 to 38 on 20 threads, missed 25, 25 and 27 of the 35 series. 14 series missed in all three runs, and 1 in none. The best of five of one input and goal differs between the three runs by a factor of 1.44 in the median and 3.8 at most, and the steps go from 0.60 to 2.05.
- **What is not known.** The computer gives no access to the counters of the processor (`perf_event_paranoid` is 4), so no cache miss was counted, and the part of the cache follows only from the comparison of 5 with 200 functions.

## 13. The examples

`examples/` is one workspace (TEST5). CI builds, runs and tests it on Linux on every change; macOS builds and tests `swift/` (TEST6). The commands of CI (CD-testing-46):

| Example | Commands | From step |
| --- | --- | --- |
| `shared/` | `canoa test` (four targets, one list of results) | M4 |
| `hosts/vite/` | `npm install`, `npm run build` (`canoa build`, then `vite build`) | M4 |
| `hosts/cargo/` | `cargo build` | M4 |
| `hosts/swiftpm/` | `swift build` | M4 |
| `hosts/gradle/` | `./gradlew build` | M4 |
| `web/` | `npm install`, `canoa test`, `npx vite build`, `npx tsc --noEmit` | M5 |
| `api/` | `canoa test`, `cargo build`, `cargo test`, then the contract test (the load test runs in the job `bench`) | M5 |
| `swift/` | `canoa test`, `swift build`, `swift test` on Linux and macOS | M6 |
| `kotlin/` | `canoa test`, `./gradlew build test`, and the build of the Android module | M6 |

Each host project is built from a fresh clone: CI runs it in a new checkout with no cache of the build tool (ROAD, gate of M4).

**The contract test** (TEST5). The job starts `api/` on a free local port and waits until it answers. Then each client target (TypeScript from M5; Swift and Kotlin from M6) runs the same list of requests of `shared/` and prints each response as text. The outputs of the clients must be equal byte for byte. The job stops `api/` at the end.

**The load test** (ROAD, the gates of L3 and M5). It runs in the job `bench` on `canoa-bench` (section 12.4), not in `ci/examples.sh`. Both servers are built with `cargo build --release` and the profile of TGT6: `api/` from its folder, and the hand-written hyper handler from the folder of lab L3 in `canoa/labs/`, with the tokio and hyper versions of the runtime part `http`. Each server starts on a free local port. Check: one request of each kind of the lab goes to both servers. The statuses and the bodies must be equal byte for byte; otherwise the test fails with "the answers differ". Time: each kind of request runs alone. The load tool of the lab, with its version, its number of connections and its run length from the written result of L3, runs eleven pairs of runs, first the hand-written handler and then `api/`, and the first pair is dropped. The throughput of a run is the number of requests with the expected status divided by the seconds of the run. A request with no answer or with another status fails the test. Judge: for each kind, the median throughput of the handler divided by the median throughput of `api/` is at most 1.2. Peak memory has no bound, and the 10% rule of section 12.2 does not apply. From the change that adds `m5` to `tests/gates/met.txt`, a miss fails the job `bench`; before that change, the step prints its result and passes (CD-testing-48).

## 14. CI

### 14.1 The hosts

Each host of TEST6 runs on the GitHub runner image of this table; the fixed machines are self-hosted runners with the labels of section 12.4. (CD-testing-47)

| Host | Runner | Jobs (TEST6) |
| --- | --- | --- |
| Linux x64 | `ubuntu-24.04` | compiler tests, the conformance suite on four targets in every mode, random programs, the examples, the Android module |
| macOS arm64 | `xcode-27` | compiler tests, the conformance suite on four targets with the Apple SDK, the Swift example |
| Windows x64 | `windows-2025` | compiler tests, the conformance suite for `ts` and `rust` |
| Linux x64, fixed | self-hosted `canoa-bench` | the benchmarks and the compiler budgets (section 12.4) |
| macOS arm64, fixed | self-hosted `canoa-bench-mac` | the Swift workloads |

The macOS image uses Xcode 27 with the pinned Swift 6.4.2 and Apple SDK of section 14.3. Xcode 27 requires macOS 26.6 or later, so the previous macos-15 image cannot provide this toolchain. The runner label changes; the compiler pin, target variants and time budgets do not.

A missing toolchain fails the job (TEST6). A release publishes nothing unless these jobs are green (TEST6, CD-npm-13): the jobs of the three hosts (`npm-and-vite.md`, section 4.4, step 3), the smoke job of each platform package of its stage (step 4 there) and the install test (step 6 there). A smoke job runs on its host for `linux-x64`, `darwin-arm64` and `win32-x64`. It runs on a Linux arm64 runner for `linux-arm64`, on a Windows arm64 runner for `win32-arm64`, and on the macOS arm64 runner through Rosetta 2 for `darwin-x64`. The install test also runs on these machines.

### 14.2 The workflows

Five workflow files. The outline (CD-testing-47):

`.github/workflows/ci.yml`, on every push and pull request:

```yaml
name: ci
on: [push, pull_request]
jobs:
  linux:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
      - run: ./ci/install.sh linux            # section 14.3
      - run: cargo test --workspace
      - run: cargo run --release -p canoa_conformance
      - run: cargo run --release -p canoa_conformance -- --random tests/random/seeds.txt
      - run: ./ci/examples.sh                 # section 13
  windows:
    runs-on: windows-2025
    steps:
      - uses: actions/checkout@v4
      - run: ./ci/install.ps1
      - run: cargo test --workspace
      - run: cargo run --release -p canoa_conformance -- --target ts --target rust
  bench:
    runs-on: [self-hosted, linux, x64, canoa-bench]
    steps:
      - uses: actions/checkout@v4
      - run: cargo bench -p canoa_project --bench compiler
      - run: cargo bench -p canoa_project --bench compiler -- --linear
      - run: cargo run --release -p canoa_conformance -- --bench
      - run: ./ci/load-test.sh                 # section 13
  bench-mac:
    runs-on: [self-hosted, macos, arm64, canoa-bench-mac]
    steps:
      - uses: actions/checkout@v4
      - run: cargo run --release -p canoa_conformance -- --bench --target swift
  gates:
    needs: linux
    runs-on: ubuntu-24.04
    strategy:
      matrix:
        step: [m1, m2, m3, m4, m5, m6]
    steps:
      - uses: actions/checkout@v4
      - run: ./ci/install.sh linux
      - run: ./ci/gate.sh ${{ matrix.step }}  # section 15
```

`.github/workflows/macos.yml`, once a day on `main`, on a change of `crates/canoa_emit_swift/`, and by hand (TEST6):

```yaml
name: macOS
on:
  schedule: [{ cron: '43 5 * * *' }]
  workflow_dispatch:
  push: { paths: ['crates/canoa_emit_swift/**'] }
jobs:
  macos:
    runs-on: xcode-27
    steps:
      - uses: actions/checkout@v4
      - run: ./ci/install.sh macos
      - run: cargo test --workspace
      - run: cargo run --release -p canoa_conformance
  no-machine:                                # cancels the run when `macos` got no machine and nothing failed
    needs: macos
    if: always() && github.event_name != 'workflow_dispatch'
    runs-on: ubuntu-24.04
```

`.github/workflows/xcode.yml`, on a change of `examples/` and by hand: the Swift example and the app of `canoa new --ios` on macOS.

`.github/workflows/nightly.yml`, every night on `main`: `--random-search` (section 8.3) and the measured workloads with no budget.

`.github/workflows/release.yml`, on a push of a tag `v*`: the release job of `npm-and-vite.md`, section 4.4. Its step 3 runs the jobs of this section on the three hosts with the executable of the release, and the release publishes nothing unless every job before the publish is green, the smoke job of each platform package of its stage included (TOOL9, TEST6).

`ci/gate.sh <step>` runs the checks of that step in section 15 that run on Linux, and the job `macos` of `macos.yml` covers the macOS part of each gate. The release job covers the item of M6 for every published platform (`npm-and-vite.md`, section 4.4, step 6; ROAD, rule 2). The file `tests/gates/met.txt` names the steps whose gate is met, one step for each line, written `m1` to `m6`. When the step is not in that file, `ci/gate.sh` prints its result and ends with status 0, so the job does not block. The change that first meets a gate adds its step to `met.txt`; from then on a failure of the gate fails the job and blocks the pull request. So a gate that was met stays met. (CD-testing-48)

### 14.3 The installs

| Tool | Version | Linux | macOS | Windows | Here |
| --- | --- | --- | --- | --- | --- |
| Rust | `1.98` and `stable` | `rustup toolchain install 1.98 stable` | the same | the same | stable 1.100.1; 1.98 not verified here |
| Node | 26.14.0 | `actions/setup-node` | the same | the same | 26.14.0 |
| Bun | 1.4 | `oven-sh/setup-bun` | the same | the same | 1.4 |
| `tsc` | 6.0.3 and 7.0.2 (section 7) | `npm ci` in `tests/conformance/` | the same | the same | 6.0.3 and 7.0.2 |
| Swift | 6.4.2 | `swiftly install 6.4.2` | the Xcode with Swift 6.4.2, `xcode-select -s` | none | 6.4.2 |
| JDK | 25 (the floor of TGT5 is 21) | `actions/setup-java` with Temurin | the same | none | 25 |
| Kotlin | 2.4.10, and `kotlinx-coroutines-core-jvm` 1.10.2, the version of the coroutines line of `../targets/kotlin.md`, section 3.8 | the `kotlinc` zip of the release, and that jar from Maven Central | the same | none | 2.4.10 and 1.10.2, through the jars of Gradle 9.8.1 |
| Android SDK | the platform 36 and the build tools 36.0.0: the `compileSdk` of the Android template (`cli-and-projects.md`, section 10.7) and the lowest and default build tools of AGP 9.5.1. `minSdk` 34 is the floor of TGT5 and needs no package | `android-actions/setup-android`, then `sdkmanager "platforms;android-36" "build-tools;36.0.0"` | none | none | AGP 9.5.1 sets 36.0.0 as its lowest and default build tools; the SDK here has no `platforms;android-34`, and the Android build of `cli-and-projects.md`, section 10.7 passed |
| GNU time | any | on the benchmark machine | `gtime` on `canoa-bench-mac` | none | |

The versions of this table are the ones that CI installs; a change of a version is a change of this chapter. `ci/install.sh` checks each version and fails when a tool is missing or has another version (TEST6). (CD-testing-55)

`ci/gate.sh m5` leaves the load test to the job `bench`; that job enforces the M5 load gate as section 13 says.

## 15. The gate of each step

Each gate is a checklist. A step is done when every item holds on the hosts that the item names (ROAD). The cases of a gate are listed in `tests/gates/<step>.txt`, one case path for each line; `canoa_conformance --list` runs them. A case of a gate list has no `xfail` entry: `--list` reports such an entry as an error of the suite, with exit code 2. (CD-testing-49)

M0 holds labs L1 and L2, and both are done (ROAD).

### M1 — Walking skeleton

- [ ] Lab L5: 20 corpus programs as one native build for each target, in under 60 s on the CI machine; a trap case ends with 70 on four targets.
- [ ] The 12 run cases and 5 check cases of section 11 pass on four targets, on Linux and on macOS, in the mode `normal`.
- [ ] `conformance/run/numbers/float-text-1000/` passes on four targets.
- [ ] The settings of section 7 hold for every case: both `tsc` versions, both Rust toolchains, both Swift builds, Kotlin with `-Werror`.
- [ ] The jobs `linux`, `macos` and `windows` of section 14.2 run.
- [ ] The suite of M1 runs in under 60 s (section 11).
- [ ] The fixed tests 1, 2, 4, 5, 7 and 8 of section 3.4 pass.

### M2 — Values and ownership

- [ ] Labs L6, L7 and L8 meet their gates.
- [ ] The 99 corpus cases of step M1 and M2 in section 10.3 pass on four targets under TEST3.
- [ ] `conformance/run/traps/index-out-of-range/` and `conformance/run/traps/null-value/` pass.
- [ ] Every run case passes in the modes `ownership-off` and `facts-conservative`, and in `probe` and `probe-off` on TypeScript and Kotlin.
- [ ] Every run case has a reviewed `copies.txt`.
- [ ] The random programs of `tests/random/seeds.txt` pass.
- [ ] The cases of the ownership lab (section 10.5) and the index-rule cases (section 5.10) pass.
- [ ] The generated Rust, its runtime included, holds an `Rc` only in the forms of TGT3 ("Reference counts") and holds no `Arc` but the waker of the main task (ROAD). `ci/gate.sh m2` reads every file that the runner writes under `src/canoa/` of the Rust project of each mode (`target/conformance/<mode>/rust/`, section 6.2, step 6), except the host files of a case. These are the files of each case (`cn_root.rs`, `cn_rec.rs`, `cn_test.rs` and the module files), the runtime files and the root `cn_root.rs`. Each `Rc<` and each `Arc<` at the start of a line or after a character that is not a letter, a digit or `_` is a hit. A hit of `Arc<` passes only as the waker of the main task: it stands in a runtime file, and the text after it is `CnMain>` or `Self>` (`../targets/rust.md`, section 10.4). A hit of `Rc<` passes in three cases, and in no other:
  1. A function value: the text after `Rc<` is `dyn `, then `for<'a> ` or nothing (`'aa` and so on for a function type that holds another one), then `Fn(`, `std::ops::Fn(` or `::std::ops::Fn(` (`../targets/rust.md`, sections 3.5 and 4.1).
  2. A cell: the hit is the whole written type of a `let`. On its line, the text right before `Rc<` is the word `let`, a space, `mut ` or nothing, a Rust name (with `r#` before a raw name such as `r#loop`, `../targets/rust.md`, section 3.5), and `: std::rc::` or `: ::std::rc::`. The text after `Rc<` is `std::cell::Cell<` or `std::cell::RefCell<`, with or without `::` before `std` (`../targets/rust.md`, sections 7.1, 7.5 and 9).
  3. The state of a `Task`: the hit stands in a runtime file, and the text after `Rc<` is `CnTaskData<` (`../targets/rust.md`, section 10.2).
  A hit that does not pass fails the gate and names its file and its line. The check reads the runtime, because the POC kept its `Rc` inside runtime types (TGT3, Why). It reads every mode, because `facts-conservative` prints the most function values and cells. A change that adds a form to the list of TGT3 adds its case to this check in the same change.
- [ ] `reducer-in-place`, `reducer-immutable`, `recount`, `state-machine`, `numeric-loop-int`, `numeric-loop-float`, `matmul`, `map-cache`, `derived-list` and `tree-leaves` are inside their budgets.
- [ ] The facts step is inside 10 ms, and the four hard inputs keep the linear-time contract.
- [ ] C-12 and C-13 are measured.

### M3 — The whole core language

- [ ] The 25 rewritten corpus cases of step M3 pass.
- [ ] The 13 corpus check cases pass.
- [ ] The row cases of every key of SYN14 pass (section 4.5; section 3.4, test 9). The case of `ts-unary-power` marks its sample `-x ** 2` on its first marked line, and `-2 ** 2` on a later line (NUM4; issue 31).
- [ ] One check case for each row of SYN15 and for each error of VAL13 passes.
- [ ] `conformance/run/numbers/fixed-width-table/` passes on four targets.
- [ ] `numeric-loop-i32` and `numeric-loop-i64` are inside their budgets.
- [ ] The six cases of `canoa test` (section 10.5: `pass`, `fail-message`, `trap-in-test`, `compare-targets`, `module-state`, `canoa-extension`) pass.
- [ ] The formatter cases pass, the formatter is idempotent, and it keeps every golden file (section 3.4, test 3).
- [ ] After this gate the syntax is frozen (ROAD).

### M4 — The first usable tool

- [ ] The four host projects of `examples/hosts/` build from a fresh clone (section 13).
- [ ] `canoa test` in `examples/shared/` gives one list of results for four targets.
- [ ] The scenes of the language server pass: diagnostics, completion, hover, definition and formatting in a `.cn` and in a `.canoa` file (section 3.4, test 6).
- [ ] The edit-to-diagnostics budget of 50 ms holds (section 12.6).

### M5 — Async, target code, `std`, the web app, the API

- [ ] Labs L3 and L4 meet their gates.
- [ ] The 16 corpus cases of step M5 pass.
- [ ] The new cases of section 10.5 for async (8), `test` with `await` (1), target code (9), foreign values (8), a TypeScript file that imports a Canoa module (1), and the JSON wire table and decode rules pass.
- [ ] `web/` and `api/` build and run in CI; the contract test passes from the TypeScript client.
- [ ] A wrong host function is an error at the `extern` line (FFI11): the four check cases `check/ffi-wrong-host-function-<target>/` pass.
- [ ] `render`, `json-encode`, `json-decode`, `text-scan` and `module-state` are inside their budgets.
- [ ] The load test of section 13 passes: for each kind of request of lab L3, the throughput of the hand-written handler divided by the throughput of `api/` is at most 1.2 (ROAD).
- [ ] The Swift render loop has no actor hop (C-11): the Swift output of `render` holds no `await` inside its loop.

### M6 — Swift, Kotlin, release

- [ ] Lab L9 meets its gate.
- [ ] `swift build` and `swift test` of `examples/swift/` pass on Linux and macOS.
- [ ] `./gradlew build test` of `examples/kotlin/` passes, and the Android module builds.
- [ ] The contract test passes from Swift and from Kotlin.
- [ ] Zed opens both extensions with diagnostics and completion.
- [ ] `npm install canoa`, `canoa new` and `canoa check` pass on every published platform: the install test of the release job of 0.1 (`npm-and-vite.md`, section 4.4, step 6).

This gate is the gate of the release 0.1 (ROAD).

### M7 — The TypeScript engine in the editor

- [ ] A scripted session over stdio gets a completion after `document.` and a hover on a member of an npm type, at Canoa positions, on the oldest and the newest supported `tsc` from 7.0.

M7 is not a gate of 0.1. If lab L4 fails, the step moves to [next] (ROAD).

## 16. Chapter decisions

| ID | Rule | Section |
| --- | --- | --- |
| CD-testing-1 | A run case has the case id `c` and its 1-based index, with at least four digits, in the sorted list of the run cases of the run. | 1, 6.2 |
| CD-testing-2 | A new speed form adds its row to the table of speed forms in the change that adds it. | 3.2 |
| CD-testing-3 | The mutation test uses seed 1, SplitMix64, 20 mutants for each file, four kinds of edit, and fails on a panic, a CN0xxx diagnostic or a build over 2 s. | 3.4 |
| CD-testing-4 | A formatter case is `tests/format/<name>/` with `input.cn` and `output.cn`: one case for each row of the two tables of grammar 10.3 (`row-s<n>`, `row-e<n>`), four list cases, nine space cases, eight hugging cases and ten comment cases. | 3.5 |
| CD-testing-5 | A check case name starts with its area and `-`; a corpus check case is `corpus-<name>`. | 4.1 |
| CD-testing-6 | A check case with no `canoa.json` gets the text of section 4.1: `"src": "."` and the four targets, with the platforms `node` and `jvm`, the Swift module `CheckCase` and the Kotlin package `checkcase`; an own `canoa.json` sets `"src": "."`, except in the case of `source-folder-missing`; for a case folder with its own `canoa.json`, the runner passes the missing source folders of `find_sources` to `set_missing_folders`. | 4.1 |
| CD-testing-7 | A check case passes when the multiset of (file, line, code) of the marks equals that of the diagnostics; the file is relative to the case folder, and the line is the line of the start of the primary span. | 4.3 |
| CD-testing-8 | `engines.txt` names the TypeScript engines of a case; with no file the case runs on Node only. | 5.3 |
| CD-testing-9 | A file of a run case folder that section 5.3 does not name, or of a check case folder that section 4.1 does not name, is an error of the case. | 4.1, 5.3 |
| CD-testing-10 | The areas are a closed list of 18 names. | 5.4 |
| CD-testing-11 | A test of the runner counts the cases in `.canoa` (one in ten) and the case with both extensions. | 5.5 |
| CD-testing-12 | The JSON schema of `skip.json`: `case` (`^conformance/run/[a-z]+/[A-Za-z0-9_-]+$`), `target`, `kind`, `decision` or `issue`, `reason`; sorted by case as UTF-8 bytes, then by target in the order `ts`, `rust`, `swift`, `kotlin`; an error ends the run with 2. | 5.6 |
| CD-testing-13 | The modes `ownership-off` and `facts-conservative` run from M2; the gate of M1 runs `normal` only. | 5.7 |
| CD-testing-14 | `--bless` writes `expected.txt`, `expected.end` and `copies.txt` only when every run agrees on every target without a `skip.json` entry, in every mode; it removes `expected.end` for `exit: 0`, and an `expected.end` that holds `exit: 0` is an error. | 5.3, 5.8 |
| CD-testing-15 | A case of the area `tests` has no `main.cn`; the runner runs its test program by execution 8.6 on every variant, engine and mode; all runs of one target must agree; `expected.txt` holds the text of `canoa test` (section 9), and `expected.end` its exit code. | 5.9 |
| CD-testing-16 | The equivalence test of a key is the run case `run/prelude/<key>/` or `run/std/<key>/` with `reference.cn`; each row prints the result of the intrinsic and compares its text with the text of the result of the reference with `assertEqual`; trapping inputs are in `<key>-traps` cases. | 5.11 |
| CD-testing-17 | The tables of the number lab become six run cases; `float-text-1000` uses ten functions of 100 print calls without arrays in M1, and the other tables use array literals of at most 500 elements. | 5.12 |
| CD-testing-18 | The arguments of `canoa_conformance`. | 6.1 |
| CD-testing-19 | The ten steps of the runner, with the `EmitOptions` and `BuildOptions` of each build; a native build error that maps to a case removes that case and builds again; an error that maps to no case fails every case of the project; a warning of Canoa does not fail a run case. | 6.2 |
| CD-testing-20 | A shared native project namespaces each case and holds the whole test-build runtime outside every name space; Rust, Swift and Kotlin cases with host files, benchmarks and tool checks use a project of one case without a name space (R5-131). | 6.3 |
| CD-testing-21 | The build and run commands of each target and variant. | 6.4 |
| CD-testing-22 | `npm ci` runs once in `tests/conformance/`; each TypeScript project links its `node_modules` there. | 6.4 |
| CD-testing-23 | The modes other than `normal` build one variant of each target. | 6.4 |
| CD-testing-24 | A run has a time limit of 10 s; the result `timeout` fails the case. | 6.5 |
| CD-testing-25 | The comparison of a run case: output and end against the golden files on every target without a `skip.json` entry, the copies text against `copies.txt`, the probe lines; the end of a run in a probe mode skips probe lines; a case of the area `tests` follows 5.9; a difference is reported at its first line, with the lines cut after each line feed. | 6.6 |
| CD-testing-26 | The report: one line for each case in path order, check cases first, whose first word is `FAILED`, `xfail`, `skip` or `ok` in that order of precedence; one indented line for each failure; a last line that counts check and run cases; the JSON report; the exit codes 0, 1, 2 of the runner; two texts of one runtime file give 2. | 6.7 |
| CD-testing-27 | The files of TEST3: `tsconfig.json`, the `package.json` of each TypeScript project with `"type": "module"`, the `tsc` aliases, `Cargo.toml` with the dependency lines of the runtime parts that need a native dependency, `Package.swift`, the `kotlinc` line. | 6.4, 7 |
| CD-testing-28 | The random program generator: SplitMix64, the forms (a map changes through `set`), the bounds that avoid traps and G10 (at most three operators on operands in -999 to 999, `% 1000`, indices from counters), seeds 1 to 200, the nightly search; each seed runs as a run case with no golden file. | 8.3 |
| CD-testing-29 | The layout of the output of `canoa test`: the order of execution 8.3, point 2, over every module of the root package; the `FAILED` lines with the `<rest>` of each target; the outputs; the G10 list. | 9 |
| CD-testing-30 | The five classes of a corpus program; a golden file is kept only when `--bless` agrees on four targets. | 10.1 |
| CD-testing-31 | Corpus run cases are `run/corpus/<source>-<name>/`; corpus check cases are `check/corpus-<name>`. | 10.1 |
| CD-testing-32 | The respelling guide S1 to S28; S14 turns `toInt` of a `float` into `Math.trunc`, S27 renames reserved words and S28 writes assignment lambda bodies as blocks. | 10.2 |
| CD-testing-33 | Nine programs move to "rewritten" because of TYP5 and SYN1; the gates keep their counts (TEST1; R5-127). | 10.4 |
| CD-testing-34 | The list and the paths of the new cases. | 10.5 |
| CD-testing-35 | A check case with a mark `target-text-error` or `target-text-warning` configures one target; its error-free `Goal::Copies` build is followed by emission, a native tool check without warning-as-error flags and `map_tool_errors`, and all diagnostics are compared with its marks. | 10.5 |
| CD-testing-36 | The 12 run cases and 5 check cases of the gate of M1, the gate list `tests/gates/m1.txt`, and how the 60 s of the suite are measured. | 11 |
| CD-testing-37 | M1 declares `int.div`, `string.count`, `int.MAX`, `float.NaN` and `float.Infinity`; its checker accepts the methods and constants, and the port of `e01` drops `toInt`. | 11 |
| CD-testing-38 | `workload.toml` holds `size` and `step`; each benchmark program takes `n` and prints one digest line; `n = 0` measures the start. | 12.1 |
| CD-testing-39 | `derived-list` and `tree-leaves` are gates of M2; `numeric-loop-i32` and `numeric-loop-i64` are gates of M3 (TEST4; R5-130). | 12.1 |
| CD-testing-40 | The harness: release builds under `target/bench/` with the release flags of TGT6, an output check, eleven pairs of runs with `size` and with 0, GNU time for peak memory, medians, ratios of time and peak memory, a failure for a time of 0 or less, and the comparison with the last result of `main` on the same CPU model. | 12.2 |
| CD-testing-41 | `budgets.toml` uses a subset of TOML that the runner reads itself (sections, `key = number`, comments): one section for each workload, and a `[compiler]` section. | 12.3 |
| CD-testing-42 | `matmul` takes the budgets of the numeric loop with `int` on TypeScript, Rust and Swift, and 4.0 on Kotlin (TEST4). | 12.3 |
| CD-testing-43 | The benchmark machines, the comparison by CPU model, the content and the name of a result file, and the branch `bench-results` for raw results. | 12.4 |
| CD-testing-44 | The generated project of exactly 100,000 lines: seed 1, one module of 2,000 lines, 499 modules of 196 lines of which 196 end with one more comment line, an import graph with no cycle. | 12.6 |
| CD-testing-45 | The linear-time test, ratified by R5-129: best of five, sizes in significant tokens, `T(s2) / T(s1) <= (s2 / s1) × 1.10`, and the generators and sizes of the four hard inputs. | 12.7 |
| CD-testing-46 | The CI commands of each example, the contract test, and the load test in the job `bench`: the answers are checked first, each kind of request runs alone, eleven pairs of runs with the first pair dropped, and the ratio of the median throughputs (hand-written / `api/`) is at most 1.2; ROAD, lab L3, holds the measure. | 13 |
| CD-testing-47 | The runner images of the hosts (`ubuntu-24.04`, `xcode-27`, `windows-2025`) and five workflow files: `ci.yml` with the jobs of Linux and Windows, the benchmark machines and the gates; `macos.yml`; `xcode.yml`; `nightly.yml`; `release.yml`, which is the release job of `npm-and-vite.md`, section 4.4. | 14.1, 14.2 |
| CD-testing-48 | A gate job blocks pull requests from the change that adds its step to `tests/gates/met.txt`; before that `ci/gate.sh` ends with 0. | 14.2 |
| CD-testing-49 | A gate is a checklist with a gate list `tests/gates/<step>.txt`; a case of a gate list has no `xfail` entry, and `--list` reports one with exit code 2. | 15 |
| CD-testing-50 | A case with `main.ts` has no Canoa entry module and configures `ts` only; the entry file imports its `main.ts`. | 5.3, 6.3 |
| CD-testing-51 | A foreign-value case holds a `package.json` whose dependencies stand, with the same versions, in `tests/conformance/package.json`. | 5.3 |
| CD-testing-52 | A case name matches `[A-Za-z0-9_-]+`, and two names of one area never differ only in the case of their letters. | 5.3 |
| CD-testing-53 | The `canoa.json` of a run case uses Swift module `Conformance`, Kotlin package `conformance` and the platforms `node` and `jvm`; with no file the runner gives the text of section 6.3. | 6.3 |
| CD-testing-54 | The mark of `same-module-name` in `check/modules-same-name/` stands on line 1 of `util.cn`, the second file in path order. | 11 |
| CD-testing-55 | The versions of section 14.3 are the versions that CI installs. | 14.3 |
| CD-testing-56 | A row case of SYN14 is a check case `syntax-<key>` or `syntax-<key>-<n>` of a key of `TS_LINES`, and it is the only check case with files `expected.*`. The runner builds it from the plain text of `case.cn`, runs the steps of `../language/typescript-forms.md`, section 2.8 after section 4.3, checks from the gate of M3 that each key has its row cases, and reports each failed step on its own line; `--bless` never writes these files. | 4.5 |

| CD-testing-57 | The runner JSON report is an array of case records and their runs, with the draft 2020-12 schema of section 6.7; the CLI test command keeps its JSON-lines messages. | 6.7 |
| CD-testing-58 | A client check case uses `command.txt` and native fixtures; the runner executes the matching CLI binary in a scratch copy and compares its JSON diagnostics with TEST2 marks. | 4.6 |
