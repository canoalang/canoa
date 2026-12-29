# The architecture of the compiler and the tools

This chapter says how the compiler and the tools of Canoa are built. It gives the pipeline of seven steps, the data type of each step, the crates and their borders, the shared base, the workspace that makes outputs again after an edit, the host layer, span maps, determinism, internal errors, the budgets, the repository and the rules for compiler code. It is written for the people who write the compiler.

The chapter is about **[0.1]**. A part marked **[next]** comes in the first releases after 0.1; a part marked **[later]** comes after them.

The decisions in `../decisions/` win. A decision is cited by its id in parentheses, for example (TOOL2). A sentence marked "(CD-architecture-n)" is a chapter decision: the decisions do not fix the point, and this chapter fixes it with the simplest rule that fits the goals G1 to G11 and the decisions around it. Section 21 lists all chapter decisions and the problems that this chapter found in the decisions.

Other chapters hold the details of some parts:

- `../language/types-and-checking.md`: the rules of steps 2 and 3.
- `../language/values-and-ownership.md`: the events of the control-flow graph, the local facts, the solver of step 4 and the ownership pass.
- `../language/interop.md`: configurations and `#if`, check lines, the check folder of TypeScript and the mapping of target errors.
- `../language/prelude-and-std.md`: the declaration files of the prelude and `std`.
- `ir.md`: the IR, the intrinsics, the capability table, `legalize` and the printers.
- `cli-and-projects.md`, `editors-and-lsp.md`, `npm-and-vite.md`, `testing.md`: the commands, the editors, the npm packages and the test suites.

The Rust code in this chapter compiles. The interface blocks of sections 4 to 14 were built together as one crate, for the host and for `wasm32-unknown-unknown`, with rustc 1.100.1, with small stand-ins for `FileIr` and `LowerOptions`, which `ir.md` defines, and for `Connection` of the crate `lsp-server`. The `main` of section 4.4 and the root file of section 11.4 were built alone. The listing in section 3.1 repeats the signatures of the step functions without their bodies, so it is a list, not a module. A body written `todo!()` is not fixed by this chapter.

## Contents

1. [Terms](#1-terms)
2. [The shape in one page](#2-the-shape-in-one-page)
3. [The pipeline](#3-the-pipeline)
4. [The crates](#4-the-crates)
5. [The shared base: `canoa_base`](#5-the-shared-base-canoa_base)
6. [The syntax layer: `canoa_syntax`](#6-the-syntax-layer-canoa_syntax)
7. [Step 1: the HIR and the summary](#7-step-1-the-hir-and-the-summary)
8. [Step 2: the signatures](#8-step-2-the-signatures)
9. [Step 3: the check](#9-step-3-the-check)
10. [Step 4: the facts](#10-step-4-the-facts)
11. [Steps 5 to 7: lowering, printing and project files](#11-steps-5-to-7-lowering-printing-and-project-files)
12. [The workspace](#12-the-workspace)
13. [The host layer](#13-the-host-layer)
14. [Span maps](#14-span-maps)
15. [Determinism](#15-determinism)
16. [Internal errors](#16-internal-errors)
17. [Budgets and the linear-time contract](#17-budgets-and-the-linear-time-contract)
18. [The repository](#18-the-repository)
19. [Rules for compiler code](#19-rules-for-compiler-code)
20. [The order of building](#20-the-order-of-building)
21. [Index of the chapter decisions](#21-index-of-the-chapter-decisions)

## 1. Terms

- **Build unit.** A package and its dependencies, compiled as source into one module tree with one runtime copy (PRJ4).
- **File.** A source file of the build unit: a `.cn` or `.canoa` file (ID2), or one of the ten declaration files of the prelude and `std`. One file is one module (MOD1).
- **Workspace path.** The path of a file relative to the folder of the root `canoa.json`, with `/` between the parts, and `..` for a dependency outside that folder. No workspace path is absolute. Every file of the build unit has one, because every path of `canoa.json` is relative and resolved as text, with no symbolic link followed (PRJ4; `cli-and-projects.md`, sections 5.3 and 6.2). (CD-architecture-1)
- **Step.** One of the seven pure functions of TOOL2. A **file step** (1, 3, 5, 6) runs on one file; a **project step** (2, 4, 7) runs on the build unit.
- **Stage.** One of the two named parts of plain `canoa check` that run after steps 1 to 3: the API comparison and the TypeScript check (TOOL2).
- **Summary.** The part of a file that other files can see: its imports and the signatures of its top-level declarations, as written (MOD6, TYP8). Section 7.3.
- **Signatures.** The output of step 2: every declaration of the build unit with resolved types, configuration sets, capabilities and indirect fields. Section 8.
- **Local facts** and **facts.** What step 3 records about each body (a function, a `test` block, a top-level initializer, a default value of a parameter or a field), and what step 4 solves from them (MOD7). Sections 9 and 10.
- **Configuration.** One build that an `#if` condition can test: a target, a platform and the value of `debug` (`../language/interop.md`, section 7.2). A **lowering configuration** holds what lowering resolves: the target, and on TypeScript and Kotlin also the platform and `debug` (TOOL2).
- **Lowering key.** The key of the IR of one file, the value `IrKey` of section 12.3: the check key of the file, its branch list, `LowerOptions` and the facts that the file reads. Step 5 makes one IR for each different lowering key.
- **Slot.** The record of one file in the workspace: its text, its tree, its HIR, and its memo cells (TOOL1).
- **Memo cell.** One cached output of a step, kept with its **key**: the value of the inputs it was made from (TOOL1).
- **Workspace.** The mutable set of slots, owned by one thread. **Snapshot.** An immutable view of the workspace that answers every request (TOOL1).
- **Request.** The argument of `Snapshot::build`: which files, which goal, which options. **Built.** Its result.
- **Printer.** The function `emit` of an emitter crate: it turns legalized IR into text and a span map (TGT7).
- **Project files.** The files of a target that depend on all modules: the runtime, the module tree of Rust, the declarations of inline record types, the declaration mirror, the test entry, the recorded API (PRJ7).
- **Output folder.** The folder where a build writes the files of one target. **Tool folder.** The folder `.canoa/` of a project (ID3).
- **Host layer.** The crate `canoa_host`: the only code that touches files and processes (TOOL3). **Host project.** The native project of the ecosystem (Vite, Cargo, SwiftPM, Gradle) around the generated code (G7).
- **Project model.** The value `Project` that `canoa_project` makes from the `canoa.json` files: the packages, the targets, the configurations and the thread count (section 12.2).
- **Client.** A program that calls `Snapshot::build`: the CLI, the language server, the Vite service, the test runner.
- **Tier.** **Tier 1** and **tier 2** are the two sets of diagnostics that the editor pulls (TOOL7): tier 1 holds the diagnostics of the project model and of steps 1 to 3, and comes on every edit; tier 2 holds the warnings that read facts (after step 4), the diagnostics of step 5 and the diagnostics of stage B, and comes when the editor is idle or after a save. The API comparison of stage A, `canoa check --compile` and the host checks never reach the editor (TOOL7). The word names nothing else. The two sets of features of the language server are **the first set of features** ([0.1]) and **the second set of features** ([next]) of TOOL7.

## 2. The shape in one page

1. **One program.** The compiler, the formatter, the watcher, the language server and the build service are one Rust binary, `canoa`, in edition 2024 (TOOL1, TOOL5).
2. **Pure steps.** Each of the seven steps is a pure function with one output type (G6, TOOL2). A step reads its arguments and nothing else: no file, no clock, no environment, no global variable. Only the host layer touches files and processes (TOOL3).
3. **Immutable data.** A step never changes its input. A later step builds new values. No tree is changed in place (TOOL13).
4. **One slot for each file.** A slot keeps the output of each file step with its key. An output is made on demand, and made again only when its key changed. Keys are compared with `==`, never with a hash (TOOL1). This is the whole incremental engine.
5. **No query engine.** There is no dependency graph of queries, no async runtime, no C code and no cache on disk in 0.1 (TOOL1). The keys of section 12.3 say what each output depends on, as MOD6 states it.
6. **One entry.** Every client reaches the steps through one function, `Snapshot::build` (TOOL2).
7. **Errors early.** Every error of a program comes from steps 1 to 3; the one exception is an error of target text (G6, FFI11). Steps 4 to 7 give warnings and hints only.
8. **Files meet through summaries.** Step 3 of a file reads its own HIR and the signatures. It never reads another body and never reads a fact. So step 3 runs on all files in parallel, and no file's check waits for another file's check (TOOL1, G11).
9. **One IR, four printers.** Step 5 lowers a file one time for all targets; step 6 legalizes the IR for one target and prints it. A printer cannot fail (TGT7).
10. **Positions travel.** Every output file has a span map, written while it is printed (TOOL11).
11. **Same input, same bytes.** Outputs do not depend on the thread count, the host or the time (TOOL12).

```text
                 file steps run in parallel; project steps run alone

 text ──1──> tokens, tree, HIR, summary ──┐
 text ──1──> tokens, tree, HIR, summary ──┼──2──> signatures
 text ──1──> tokens, tree, HIR, summary ──┘            │
                                                       ▼
 HIR + signatures ──3──> types, CFGs, diagnostics, local facts (each file)
                                                       │
                              all local facts ──4──> facts
                                                       │
 HIR + types + CFGs + facts ──5──> IR with ownership (each file, each lowering key)
                                                       │
 IR ──6──> legalize ──> print ──> text + span map + module record (each file, each target)
                                                       │
                        module records ──7──> project files (each target)
```

## 3. The pipeline

### 3.1 The seven steps

| Step | Runs on | Input | Output | Function | Crate |
| --- | --- | --- | --- | --- | --- |
| 1 | one file, in parallel | the text of the file | `Parse` (tokens, lossless tree, syntax errors), then `FileHir` (HIR, summary, source index, errors) | `canoa_syntax::parse`, `canoa_check::lower_hir` | `canoa_syntax`, `canoa_check` |
| 2 | the build unit, alone | every summary with the path of its file, the import targets of each file, the entry module, the twins of ID2, the configurations | `Signatures` | `canoa_check::resolve` | `canoa_check` |
| 3 | one file, in parallel | the HIR of the file, the signatures, the configurations | `FileTypes` (types, resolution, control-flow graphs, diagnostics, local facts) | `canoa_check::check` | `canoa_check` |
| 4 | the build unit, alone | the local facts of every file | `Facts` | `canoa_check::solve_facts` | `canoa_check` |
| 5 | one file, in parallel, one time for each lowering key | the HIR, the types, the control-flow graphs, the facts that the file reads, the branch list | `FileIr` with ownership | `canoa_lower::lower` | `canoa_lower` |
| 6 | one file and one target, in parallel | `FileIr` | `Output`: text, span map, module record | `canoa_lower::legalize`, then `emit` of the target | `canoa_lower`, `canoa_emit_*` |
| 7 | one target, alone | the module records of all modules | the project files | `project_files` of the target | `canoa_emit_*` |

Step 2 also takes the import target of each import of each file, which `canoa_project` finds from module paths and packages, the entry module and the twins of ID2 (section 8), and the list of configurations of the build unit. These are small values of the project model, not outputs of a step. (CD-architecture-2)

The only caller of every step function is `Snapshot::build` and the private functions of `canoa_project` that it calls (section 12.4). A client never calls a step function directly. The one exception is the formatter: `canoa fmt` and the format request of the editor call `canoa_syntax::parse` and `canoa_fmt::format`, which are no step of TOOL2.

The signatures of the step functions:

```rust
// Step 1
pub fn parse(text: &str) -> Parse;                                                  // canoa_syntax
pub fn lower_hir(file: FileId, text: &str, parse: &Parse) -> FileHir;              // canoa_check
// Step 2
pub fn resolve(files: &[ResolveInput<'_>], configs: &Configs) -> Signatures;        // canoa_check
// Step 3
pub fn check(file: FileId, hir: &FileHir, signatures: &Signatures, configs: &Configs) -> FileTypes;
// Step 4
pub fn solve_facts(files: &[(FileId, &LocalFacts)], mode: FactsMode) -> Facts;
// Step 5
pub fn lower(file: FileId, module: &str, hir: &FileHir, types: &FileTypes, signatures: &Signatures,
    facts: &FactsView, branches: &[Branch], options: &LowerOptions) -> FileIr;     // canoa_lower
// Step 6
pub fn legalize(ir: &FileIr, caps: &Caps) -> FileIr;                                // canoa_lower
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output;                          // canoa_emit_*
// Step 7
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile>; // canoa_emit_*
```

Sections 5 to 14 define every type in these signatures.

### 3.2 The two named stages of `canoa check`

Plain `canoa check` runs steps 1 to 3. After them it runs two named stages (TOOL2, G6). A stage gives warnings, hints and errors of target text only.

**Stage A, the API comparison.**

1. Run step 4 over the local facts of all files.
2. Run `canoa_check::fact_warnings` on each file, in parallel. It gives the warning of VAL8 for a top-level initializer with an effect or a read of a top-level `let` (`../language/execution.md`, section 4.5). For each call in the text of an initializer, hidden calls included, it reads facts of the callee (section 10).
3. For each configured target, build the API text (section 11.5) and compare it with `.canoa/api/<target>.txt` (MOD2). Each file is compared on its own by `../language/interop.md`, section 10.2: one warning for each entry that changed, is new or is gone. A change that comes from a body names the function whose body caused it when the function is not free now. A missing file gives one warning that says how to write it (`canoa sync`). Point 3 runs only when steps 1 to 3 gave no error (MOD2). Points 1 and 2 always run, and point 2 gives no warning for an initializer that reaches an error (MOD7).

**Stage B, the TypeScript check.** It runs when the build unit has the target `ts` and steps 1 to 3 gave no error (section 12.4). It first finds the `tsc` of the project (`../language/interop.md`, section 12.1, rule 1). When that `tsc` can run:

1. Run steps 5 and 6 for the TypeScript target, with `--debug` (TOOL5), the platform of `canoa.json`, the import form of files on disk (TGT2) and `EmitOptions::check_layout` (TOOL2, FFI11).
2. Take the runtime file of TypeScript from step 7. The generated files import it, so `tsc` cannot check them without it. Of step 7 the stage takes only this file, and step 7 gives no diagnostic (TOOL2, FFI11).
3. Write the files of the check folder `.canoa/check/ts/` (`../language/interop.md`, section 12.2). Then write `.canoa/tsconfig.json` (section 11.4) when its bytes differ, because under Vite and Bun the project's `tsconfig.json` extends it (TOOL2, FFI8; `cli-and-projects.md`, section 10.1, CD-cli-40). The stage writes no file of `.canoa/types/`. The language server writes these files too, and no other file (TOOL7).
4. Run the `tsc` of the project on the check folder.
5. Map each error with `map_tool_errors` (sections 12.7 and 14.3).

When the project has no `typescript` package, no platform package for it or no runtime for it, that `tsc` cannot run. Then stage B runs no step and writes no file. It gives only the warning `typescript-not-checked` (CN5202; `../language/diagnostics.md`, section 7.12) on the key `ts` of `targets` in the root `canoa.json` (FFI11): "TypeScript target code was not checked: <reason>." A `typescript` of version 7.0 or later needs its platform package `@typescript/typescript-<platform>-<arch>`, and an older one needs `node` or `bun` on `PATH` (`../language/interop.md`, section 12.1, rules 1 and 2). The reason names what is missing (`../language/interop.md`, section 12.2, rule 3).

Two results of a run of `tsc` give the same warning (FFI11). An error of `tsc` that names no file (a broken configuration, such as TS18003) gives the reason "`tsc` gave <code>: <message>". Each further such error is a note, and the errors that name a file are still mapped. A run that ends with a status other than 0 and prints no error line gives the reason "`tsc` failed before it checked", with the last 20 lines of its output as notes.

The cold-check budget of 0.5 s counts steps 1 to 3 only (TEST4). The stages are outside it.

### 3.3 What each command runs

| Command | Steps and stages | Writes |
| --- | --- | --- |
| `canoa check` | 1 to 3; stage A; stage B when it runs (section 3.2); the checks of native manifests, step `H` (`cli-and-projects.md`, section 4.1, step 5) | `.canoa/check/ts/` and `.canoa/tsconfig.json` when stage B runs |
| `canoa check --compile` | as `canoa check`; then 5 to 7 for Swift and for Rust with `out`, as `canoa build --debug` does; then the build tool of each configured target in check mode (FFI11, `../language/interop.md`, section 12.1) | `.canoa/check/ts/` and `.canoa/tsconfig.json`; the output folders of Swift and of Rust with `out`, and their span map files; nothing for a target whose hook of PRJ2 writes its sources |
| `canoa check --copies` | 1 to 5 (VAL9) | nothing |
| `canoa build` | 1 to 7 for each target, or for `--target t`; then the check of native dependencies, step `H` (`cli-and-projects.md`, section 4.4, step 8) | the output folders, `.canoa/maps/`, `.canoa/api/` |
| `canoa watch` | as `canoa build`, then again after each change; stage B under the condition of section 3.2 (FFI11) | as `canoa build`; `.canoa/types/` and `.canoa/tsconfig.json` (FFI8); `.canoa/check/ts/` when stage B runs |
| `canoa run` | 1 to 7 without the tests, for the scratch host of one target: `--target t`, or else the first target of `canoa.json` (TOOL5, MOD4) | `.canoa/test/<target>/` |
| `canoa test` | 1 to 7 with the tests, for the scratch host of each configured target, or of `--target t` (MOD4) | `.canoa/test/<target>/` |
| `canoa sync` | 1 to 7 for each target | `.canoa/types/`, `.canoa/tsconfig.json`, `.canoa/api/`; it removes `.canoa/api/<t>.txt` of a target that `canoa.json` does not list (PRJ6) |
| `canoa fmt` | the parser and the formatter only | the formatted files |
| `canoa fix` | 1 to 3, then the safe fixes (TOOL5) | the fixed files |
| `canoa lsp` | tier 1: the project model for an open `canoa.json`, 1 to 3 for an open source file; tier 2: 4 and 5 for an open file, with the warnings that read facts; stage B on save (TOOL7) | `.canoa/check/ts/` and `.canoa/tsconfig.json` (TOOL7) |
| `canoa service --stdio` | 1 to 4 for all files at the start, then 1 to 7 for all files for the `platform` of the `ts` target with `--debug` (the mirror configuration of `npm-and-vite.md`, section 1) when steps 1 to 4 gave no error; 1 to 6 for the file of each `transform`; 1 to 7 for all files at the first `transform` or `runtime` of a platform and mode (the base of the pair and the runtime of `virtual:canoa/runtime`); after an `update` that runs its builds, 1 to 7 for all files for each platform and mode in use, and for the mirror configuration when no platform and mode in use is that configuration (section 13.5, TOOL10) | `.canoa/types/` and `.canoa/tsconfig.json` (FFI8) |
| `canoa new`, `canoa init` | no step | the files of the template (PRJ3) |

**Exit codes** (TOOL5). A run of a command can meet several kinds of failure. The exit code is the first that applies, in the order of TOOL5. This chapter maps the codes to the kinds of that order (CD-architecture-4):

1. 3, for a bug of the compiler: a diagnostic has the code CN0001 or CN0003, so a step panicked (TOOL12) or a declaration file is broken (TOOL3), or the command printed the failure `internal`, so it panicked outside the steps (section 16, rule 4);
2. 2, for a configuration error: an error has a CN5xxx code, `canoa check --compile` could not check a configured target (`../language/interop.md`, section 12.1, rule 2), or the host layer failed (section 13.1);
3. 1, for an error of the program: an error has any other code except CN0002;
4. 3, for an error of a target compiler inside code that the compiler made (TOOL11): the only errors have the code CN0002. Such an error often follows from an error of the program, so 1 wins (TOOL5);
5. 0.

Plain `canoa check` without a `typescript` package, or without a platform package or a runtime for it, gives the warning CN5202 of section 3.2 and does not exit with 2 for it (`../language/interop.md`, section 12.2, rule 3). `canoa run` uses this order for its build, and it returns the exit status of the program only when the build has no error (TOOL5).

### 3.4 Which step gives which diagnostic

| Producer | Errors of the program | Warnings and hints | Tier in the editor (TOOL7) |
| --- | --- | --- | --- |
| step 1 | syntax errors (CN1xxx), errors of the HIR | style warnings of the parser | 1 |
| the project model (step P), in `Workspace::snapshot` before step 2 | the errors of the `canoa.json` files (CN5001 to CN5110) | none | 1 |
| step 2 | errors in signatures, stored in `Signatures::errors` without spans (section 8) | | 1 |
| step 3 | name, type, ownership and value errors (VAL13, VAL7, VAL9) | warnings that need no fact | 1 |
| `fact_warnings`, after step 4 | none | the initializer warning | 2 |
| the API comparison of stage A | none | one warning for each entry of the recorded API that changed, is new or is gone (MOD2) | not in the editor |
| step 5 | none | W1, W2 of VAL13; the lints and hints of VAL9 | 2 |
| stage B | errors of target text (FFI11): `target-text-error` (CN4601), and `internal-target-error` (CN0002) in code that the compiler made | `target-text-warning` (CN4602), `typescript-not-checked` (CN5202), `typescript-version-unsupported` (CN5203) | 2 |
| `--compile` | CN4601, CN0002; `target-not-checked` (CN5201) | CN4602, CN5203 | not in the editor |
| the host checks (step H) | `two-output-roots` (CN5111) | `native-dependency-missing` (CN5112), `rust-panic-abort` (CN4603) | not in the editor |
| steps 6 and 7 | none | none | |

A test asserts that no diagnostic of `fact_warnings`, step 5, stage A, step 6, step 7 or the checks of native manifests has the severity "error" (G6, G11). Step 4 gives no diagnostic.

The diagnostics of one file are the union of the diagnostics of step 1 for the file, the errors of step 2 whose place is in this file, with the spans that `sig_diagnostic` gives them (CD-architecture-59), and the diagnostics of step 3 for the file (CD-types-1 of `../language/types-and-checking.md`).

## 4. The crates

### 4.1 Jobs and borders

All crates live under `crates/` (TOOL3). Cargo enforces the borders: a crate can use only the crates that its manifest lists, and a manifest lists only the crates of the column "may depend on". Every crate depends on `canoa_base`.

| Crate | Job | May depend on | Must never |
| --- | --- | --- | --- |
| `canoa_base` | file ids, spans, typed ids, the interner, targets and configurations, the `Diagnostic` value, the code table, the line index, `par_map` | `rustc-hash` | depend on another Canoa crate |
| `canoa_syntax` | the lexer, the parser, the lossless tree, the typed views, the tables of keywords and operators | `unicode-ident` | read a summary or a type; rewrite sugar (TOOL13) |
| `canoa_fmt` | the formatter | `canoa_syntax` | depend on `canoa_check`; change a text with a syntax error (TOOL6) |
| `canoa_check` | the HIR and the summary (step 1), steps 2, 3 and 4, the warnings that read facts; the ten declaration files as embedded text | `canoa_syntax` | give an error from a fact (G11); read the body of another file in step 3; depend on `canoa_ir` |
| `canoa_ir` | the IR types, the intrinsics, the code writer, span maps, module records | none | depend on `canoa_syntax` or `canoa_check` |
| `canoa_lower` | step 5, the ownership pass, the derived functions, the capability table, `legalize`, the API declarations | `canoa_check`, `canoa_ir` | give an error (G6) |
| `canoa_emit_ts`, `canoa_emit_rust`, `canoa_emit_swift`, `canoa_emit_kotlin` | the printer of step 6, step 7 and the API text of one target; the runtime source of that target | `canoa_ir` | see another emitter, `canoa_check` or `canoa_lower` (TOOL3); rewrite the IR; fail (TGT7) |
| `canoa_project` | the project model, the module graph and the import targets, the workspace and its slots, `Snapshot::build`, write plans, the mapping of target errors, the templates, the tests of the native manifests (step `H`) | `canoa_syntax`, `canoa_check`, `canoa_ir`, `canoa_lower`, the four emitters, `serde`, `serde_json` | touch a file, a process, a clock or the environment |
| `canoa_ide` | the editor features of TOOL7 as pure functions of a snapshot | `canoa_syntax`, `canoa_fmt`, `canoa_check`, `canoa_ir`, `canoa_project` | touch a file; know the protocol types |
| `canoa_npm` | the packages of `canoa install` (TOOL14): versions and ranges, `.npmrc`, the documents of a registry, the tree of `node_modules`, the lockfiles of npm, bun and pnpm, the files of an archive | `serde_json`, `ring` | touch a file or the network; depend on another Canoa crate |
| `canoa_host` | files, folders, processes, file events, environment variables, the thread count, the npm registry and `node_modules`; the names in the packages of the targets, for the editor (`editors-and-lsp.md`, section 3.18) | `canoa_project`, `canoa_npm`, `notify`, `miniz_oxide`, `ureq`, `rustls`, `ring`, `flate2` | decide anything about a program |
| `canoa_lsp` | the loop of the language server, the loop of the Vite service, the protocol conversion, the client of the TypeScript engine | `canoa_project`, `canoa_ide`, `canoa_host`, `lsp-server`, `gen-lsp-types`, `serde`, `serde_json` | write a file outside `.canoa/check/ts/`, `.canoa/types/` and `.canoa/tsconfig.json` (TOOL7, TOOL10); wait for a child process on the loop thread (TOOL13) |
| `canoa_cli` | the binary `canoa`: arguments, commands, messages | every crate above, `lexopt`, `annotate-snippets` | hold work that another client also needs; that work goes into `canoa_project` |
| `canoa_conformance` | the runner of `tests/conformance/` (TEST1) and of `tests/check/` (TEST2) | `canoa_project`, `canoa_host`, `serde_json` | ship: it is outside the shipped graph (TOOL3) |

`canoa-build` (**[next]**, PRJ2) is the crate for `build.rs` of Cargo users. It finds the binary by PRJ5 and depends on no Canoa crate.

`canoa_conformance` runs both kinds of case, `run` and `check`, so the project has one test runner for programs (TOOL13 rejects four harnesses). (CD-architecture-5)

CI builds `canoa_project` and every crate below it for `wasm32-unknown-unknown`, so that the core stays portable to a wasm build of the compiler (TOOL3). The Clippy lints of section 19, rule 2, check that the core touches no file and no process (TOOL3).

### 4.2 The dependency graph

An arrow goes from a crate to a crate that it uses. The arrows to `canoa_base` are left out, except where they are the only arrow.

```mermaid
graph TD
  cli[canoa_cli] --> lsp[canoa_lsp]
  cli --> ide[canoa_ide]
  cli --> host[canoa_host]
  cli --> fmt[canoa_fmt]
  cli --> project[canoa_project]
  cli --> npm[canoa_npm]
  lsp --> ide
  lsp --> host
  lsp --> project
  ide --> fmt
  ide --> project
  host --> project
  host --> npm
  conformance[canoa_conformance] --> host
  conformance --> project
  project --> emit["canoa_emit_ts, canoa_emit_rust, canoa_emit_swift, canoa_emit_kotlin"]
  project --> lower[canoa_lower]
  lower --> check[canoa_check]
  lower --> ir[canoa_ir]
  emit --> ir
  check --> syntax[canoa_syntax]
  fmt --> syntax
  syntax --> base[canoa_base]
  ir --> base
```

The lines that Cargo keeps closed:

- No emitter reaches another emitter, `canoa_check`, `canoa_syntax` or `canoa_lower`. A printer sees only the IR.
- `canoa_fmt` reaches only `canoa_syntax`.
- No crate below `canoa_host` reaches `notify`, `lsp-server` or `std::fs` (a lint, section 19).

### 4.3 Third-party crates

The dependencies are the list of TOOL4. Inside each crate that uses a dependency, one module imports it, so a change of the dependency touches one module of that crate (TOOL4).

| Dependency | Version | The module that imports it | Use |
| --- | --- | --- | --- |
| `rustc-hash` | 2.1.4 | `canoa_base` (lib root) | `FxHashMap` and `FxHashSet`; every other crate takes them from `canoa_base` |
| `unicode-ident` | 1.0.27 | `canoa_syntax::lexer` | the characters of an identifier |
| `serde`, `serde_json` | 1.0.230, 1.0.154 | `canoa_project::json`, `canoa_lsp::protocol`, `canoa_npm::json`, `canoa_conformance::json` | `canoa.json`, the manifest, span map files, the JSON output of Cargo; protocol messages; `package.json`, the lockfiles and the documents of a registry; `skip.json` |
| `lexopt` | 0.3.2 | `canoa_cli::args` | the arguments |
| `annotate-snippets` | 0.12.18 | `canoa_cli::render` | the human form of a diagnostic |
| `notify` | 9.0.0 | `canoa_host::watch` | file events |
| `miniz_oxide` | 0.9.1 | `canoa_host::packages::java` | the packed entries of `.jar` and `.aar` files, for the completion of Kotlin names (`editors-and-lsp.md`, section 3.18) |
| `ureq` | 3.6.1 | `canoa_host::registry` | HTTP for the npm registry (TOOL14): redirects, proxies, a pool of connections |
| `rustls`, `ring` | 0.23.49, 0.17.14 | `canoa_host::registry`; `ring` also `canoa_npm::pnpm` | TLS, and the hashes of the archives and of the long names in `pnpm-lock.yaml` (TOOL14) |
| `flate2` | 1.2.0 | `canoa_host::registry` | gzip of the archives, with `miniz_oxide` (TOOL14) |
| `lsp-server` | 0.10.0 | `canoa_lsp::transport` | the connection, the frames, the initialize handshake |
| `gen-lsp-types` | 0.11.0 | `canoa_lsp::protocol` | the protocol types |
| `expect-test` | 1.5.1 | the tests of every crate | snapshot tests |

The JSON form of `--message-format json` comes from `canoa_project::json`, so `canoa_cli` does not import `serde_json`.

`canoa.json` is JSON with comments (PRJ1), and `serde_json` reads no comment. So `canoa_project::json` first scans the text and tracks strings with their `\"` escapes. In each `//` comment (up to the line end) and each `/* */` comment outside a string, it replaces every byte with a space, except the bytes `\n` and `\r`. A `/*` with no `*/` after it is a project error (CN5xxx) at the `/*`. Then `serde_json` parses the text. Every byte keeps its offset and every line its number, so the line and the column of a parse error are those of the file. (CD-architecture-6)

A native manifest gets no parser, so no TOML crate is in the list (TOOL4). The completion of section 3.18 of `editors-and-lsp.md` scans the lines of the dependencies. `canoa_project::native_manifest` holds three pure functions. The first gives the dependency lines that a target needs for the uses of a build unit, from the tables of the target chapters, with or without the uses of the tests. `native-dependency-missing` takes the lines without the tests (`cli-and-projects.md`, section 14.1). The scratch hosts (`cli-and-projects.md`, section 11.1, rule 5) and the conformance runner (`testing.md`) take the lines of their own build, with the tests when the build holds them. The second tests whether a manifest lists a dependency (`cli-and-projects.md`, section 14.1, rule 3). The third scans the Cargo profiles (`../language/execution.md`, section 5.10, rule 3). `canoa_host::read_text` reads the files. `canoa_cli` calls the functions, and `canoa_conformance` calls the first.

`Cargo.lock` is committed. The file `deps.txt` at the root lists every package of `Cargo.lock` that is not a Canoa crate. CI fails when the two lists differ. A change that adds a package changes `deps.txt` and names the measurement or the feature that asks for it (TOOL4). (CD-architecture-7)

### 4.4 The small crates

**`canoa_fmt`.** One function. The formatter is a pretty printer over the lossless tree: it builds a document of groups, line breaks and indentation from the tree, and prints the document (TOOL6). The layout rules are part of the grammar chapter.

```rust
// crates/canoa_fmt/src/lib.rs (the public API)
use canoa_syntax::Parse;

/// `None` when the parse has a syntax error, a row of SYN14 among them; a style warning does not count.
/// The formatter never guesses (TOOL6; `language/grammar.md`, section 10.6, rule 1).
pub fn format(text: &str, parse: &Parse) -> Option<String> { todo!() }
```

**`canoa_ide`.** The features of TOOL7, each a pure function of a snapshot. Positions are byte offsets in UTF-8; `canoa_lsp` converts them (TOOL5). Each function calls `Snapshot::build` with `Files::One(file)` and the goal `Check`, or `Copies` for tier 2, and reads `Built::files` and `Built::signatures` (section 12.4). For a `canoa.json`, `diagnostics` calls no `Snapshot::build`. It returns the diagnostics that `snapshot()` put on the file id of that `canoa.json` (section 12.2), because `Snapshot::build` returns them only with `Files::All` (section 12.4, point 3).

```rust
// crates/canoa_ide/src/lib.rs (the public API: the features of TOOL7)
use canoa_base::{Diagnostic, FileId, Fix, Span, TextEdit};
use canoa_project::Snapshot;

pub struct Hover { pub span: Span, pub markdown: String }
/// `filter`: the text that the editor matches against the typed word, when it differs from `label`
/// (`toolchain/editors-and-lsp.md`, section 3.3). `ty`: the type of the value of the item.
pub struct Completion { pub label: String, pub kind: CompletionKind, pub detail: String, pub edit: TextEdit, pub filter: Option<String>, pub ty: Option<String> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompletionKind { Local, Function, Type, Field, Variant, Module, Keyword }
pub struct SignatureHelp { pub label: String, pub params: Vec<Span>, pub active: u32 }
/// `span`: the item with its doc comment and attributes; `name_span`: its name (`toolchain/editors-and-lsp.md`, section 3.7).
pub struct DocSymbol { pub name: String, pub kind: SymbolKind, pub span: Span, pub name_span: Span, pub children: Vec<DocSymbol> }
/// The kinds of the table of `toolchain/editors-and-lsp.md`, section 3.7.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SymbolKind { Function, Method, Struct, Field, TypeParameter, Class, Enum, EnumMember, Constant, Variable }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier { One, Two }

/// Tier 1: steps 1 to 3 of a source file, or the diagnostics of the project model on a `canoa.json`
/// (`toolchain/editors-and-lsp.md`, section 2.6, rule 1). Tier 2: also the warnings that read facts and the warnings
/// and hints of step 5. Stage-B diagnostics come from the stage-B job, not this function (section 13.4).
pub fn diagnostics(s: &Snapshot, file: FileId, tier: Tier) -> Vec<Diagnostic> { todo!() }
pub fn hover(s: &Snapshot, file: FileId, offset: u32) -> Option<Hover> { todo!() }
pub fn definition(s: &Snapshot, file: FileId, offset: u32) -> Vec<(FileId, Span)> { todo!() }
pub fn completions(s: &Snapshot, file: FileId, offset: u32) -> Vec<Completion> { todo!() }
/// The detail of one completion, made only when the editor asks.
pub fn resolve_completion(s: &Snapshot, file: FileId, completion: &Completion) -> Option<String> { todo!() }
pub fn signature_help(s: &Snapshot, file: FileId, offset: u32) -> Option<SignatureHelp> { todo!() }
pub fn symbols(s: &Snapshot, file: FileId) -> Vec<DocSymbol> { todo!() }
/// `None` when the file has a syntax error (TOOL6).
pub fn format(s: &Snapshot, file: FileId) -> Option<Vec<TextEdit>> { todo!() }
/// The fixes of the diagnostics whose primary span meets `span`.
pub fn code_actions(s: &Snapshot, file: FileId, span: Span) -> Vec<Fix> { todo!() }

pub struct Reference { pub file: FileId, pub span: Span, pub declaration: bool }
/// `kind` and `modifiers` read `TOKEN_TYPES` and `TOKEN_MODIFIERS` (`toolchain/editors-and-lsp.md`, section 3.11).
pub struct Token { pub span: Span, pub kind: u32, pub modifiers: u32 }
pub struct Hint { pub at: u32, pub label: String, pub parameter: bool }

/// The name at `offset` in every file of the build unit.
pub fn references(s: &Snapshot, built: &Built, file: &FileResult, offset: u32) -> Vec<Reference> { todo!() }
/// The error is the reason why the name cannot be renamed (`toolchain/editors-and-lsp.md`, section 3.10).
pub fn prepare_rename(s: &Snapshot, built: &Built, file: &FileResult, offset: u32) -> Result<Option<(Span, String)>, String> { todo!() }
/// `dependencies`: the edits can change files of the packages that this one uses.
pub fn rename(s: &Snapshot, built: &Built, file: &FileResult, offset: u32, new: &str, dependencies: bool) -> Result<Vec<TextEdit>, String> { todo!() }
/// The caller applies the edits to a fork and builds it; this compares the two builds.
pub fn same_meaning(before: (&Snapshot, &Built), after: (&Snapshot, &Built)) -> Result<(), String> { todo!() }
pub fn semantic_tokens(s: &Snapshot, built: &Built, file: &FileResult) -> Vec<Token> { todo!() }
/// The types and the parameter names; the copies come from the tier-2 job.
pub fn hints(s: &Snapshot, built: &Built, file: &FileResult, range: Span) -> Vec<Hint> { todo!() }
```

References, rename, semantic tokens and inlay hints are the second set of features (TOOL7). They read one build, which the caller makes. Rename and references read the roles of `SourceIndex::occurrences` (section 7.2), never the text.

**`canoa_lsp`.** Two loops behind two functions; section 13 gives the loops. The loop of the language server runs in `serve`, on any connection, so the scenes of TEST2 run it in memory. The module `service` holds the loop of the Vite service and shares the transport code (TOOL10). (CD-architecture-8)

```rust
// crates/canoa_lsp/src/lib.rs (the public API)

/// `canoa lsp`: the language server on standard input and output. Returns the exit code.
pub fn run_lsp() -> i32 { todo!() }

pub struct ServeOptions { pub idle: Idle }

/// `Timer`: the idle wait and the time limit of the TypeScript engine run on the clock. `Manual`: a scene of TEST2
/// drives them (`toolchain/editors-and-lsp.md`, section 5.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Idle { Timer, Manual }

/// Runs the loop of section 13.4 on the connection until `exit`; returns the exit code. `run_lsp` calls it
/// with the connection of standard input and output and `Idle::Timer` (`toolchain/editors-and-lsp.md`, CD-editors-30).
pub fn serve(connection: lsp_server::Connection, options: ServeOptions) -> i32 { todo!() }

/// `canoa service --stdio`: the service of the Vite plugin and the Bun loader (TOOL10). Returns the exit code.
pub fn run_service() -> i32 { todo!() }
```

**`canoa_cli`.** The binary. `main` reads the arguments with `lexopt`, finds the project with `canoa_host`, fills a workspace, calls `Snapshot::build`, prints the diagnostics, and returns the exit code of section 3.3. The commands are in `cli-and-projects.md`.

```rust
// crates/canoa_cli/src/main.rs
fn main() -> std::process::ExitCode { todo!() }
```

**`canoa_conformance`.** A binary that CI runs with `cargo run --release -p canoa_conformance`. It calls `Snapshot::build` in its own process, writes one native project for each target with all cases, builds each target one time, and runs each case as one process with a time limit (TEST1). For a `check` case it compares the diagnostics with the `//~` marks (TEST2). Its arguments are in `testing.md`.

## 5. The shared base: `canoa_base`

`canoa_base` holds the types that every crate shares. It has no Canoa dependency and one third-party crate, `rustc-hash`.

### 5.1 Files and spans

```rust
pub use rustc_hash::{FxHashMap, FxHashSet};

/// A source file of the workspace. Ids 0 to 9 are the embedded declaration files.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct FileId(pub u32);

impl FileId {
    /// The prelude and `std` declaration files have the ids 0 to 9.
    pub const DECLARATION_FILES: u32 = 10;
    pub fn is_declaration(self) -> bool { self.0 < FileId::DECLARATION_FILES }
}

/// A range of UTF-8 bytes in the text of one file: `start..end`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Span { pub start: u32, pub end: u32 }

impl Span {
    pub fn new(start: u32, end: u32) -> Span {
        assert!(start <= end, "a span ends before it starts");
        Span { start, end }
    }
    pub fn len(self) -> u32 { self.end - self.start }
    pub fn is_empty(self) -> bool { self.start == self.end }
    pub fn contains(self, offset: u32) -> bool { self.start <= offset && offset < self.end }
    pub fn cover(self, other: Span) -> Span {
        Span { start: self.start.min(other.start), end: self.end.max(other.end) }
    }
}
```

Rules:

1. A span is a pair of UTF-8 byte offsets in the text of one file (TOOL5). Lines and columns are computed only at the border: the CLI, the language server, the service (section 5.7).
2. A span never says which file it is in. The file comes from the value that holds it: the slot, the `Diagnostic` of a file, a `Label`, or the `ToolPlace` of a diagnostic of a target tool (section 12.7).
3. A text is at most `u32::MAX` bytes. The host layer refuses a larger file with `HostError::TooLarge` (section 13).
4. The ten declaration files of `../language/prelude-and-std.md`, section 2.1, have the ids 0 to 9, in the order of that table. Their paths are the names of that table after `canoa:`, for example `canoa:prelude/core.canoa`; these paths are only shown, and no path of a project finds them. Every other path gets the next free id when the workspace first sees it, and keeps it for the life of the workspace. A removed path keeps its id, and its slot becomes empty. A `canoa.json` gets an id like a source file, so a diagnostic of the project file has a file (TEST2). (CD-architecture-9)

### 5.2 Typed ids and their vectors

An id is a `u32` index into one vector, wrapped in its own type, so that an `ExprId` cannot index the locals. The macro `ids!` declares them.

```rust
/// A typed index. `ids!` declares one.
pub trait Idx: Copy + Ord {
    fn new(index: usize) -> Self;
    fn index(self) -> usize;
}

/// Declares typed ids: `ids!(ExprId, LocalId);`.
#[macro_export]
macro_rules! ids {
    ($($name:ident),* $(,)?) => {$(
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        pub struct $name(pub u32);
        impl $crate::Idx for $name {
            fn new(index: usize) -> Self { $name(u32::try_from(index).expect("more than u32::MAX items")) }
            fn index(self) -> usize { self.0 as usize }
        }
    )*};
}

/// A vector indexed by a typed id. `push` returns the id of the new item.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IdVec<I, T> { items: Vec<T>, id: PhantomData<fn(I) -> I> }

impl<I: Idx, T> IdVec<I, T> {
    pub fn new() -> Self { IdVec { items: Vec::new(), id: PhantomData } }
    pub fn push(&mut self, item: T) -> I {
        let id = I::new(self.items.len());
        self.items.push(item);
        id
    }
    pub fn len(&self) -> usize { self.items.len() }
    pub fn is_empty(&self) -> bool { self.items.is_empty() }
    pub fn iter(&self) -> impl Iterator<Item = (I, &T)> {
        self.items.iter().enumerate().map(|(index, item)| (I::new(index), item))
    }
}

impl<I: Idx, T> Default for IdVec<I, T> {
    fn default() -> Self { IdVec::new() }
}

impl<I: Idx, T> std::ops::Index<I> for IdVec<I, T> {
    type Output = T;
    fn index(&self, id: I) -> &T { &self.items[id.index()] }
}

impl<I: Idx, T> std::ops::IndexMut<I> for IdVec<I, T> {
    fn index_mut(&mut self, id: I) -> &mut T { &mut self.items[id.index()] }
}
```

Rules for ids:

1. An id is valid only for the vector that made it. The ids of a body (`ExprId`, `LocalId`, `PatId`, `StmtId`) are local to that body.
2. An id never crosses a file border, except `FileId` and `DefId` (section 7.3). Data that two files share holds names as `Box<str>` (TOOL13 rejects names made from byte offsets).
3. A side table of a vector is another `IdVec` with the same id type and the same length (for example the spans of section 7.2). No table is keyed by the address of a node (TOOL13).

### 5.3 Names and the interner

```rust
/// A name, interned in the `Interner` of one file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Symbol(pub u32);

/// One for each file. Data that crosses a file border holds `Box<str>`, never a `Symbol`.
#[derive(Clone, Default, Debug)]
pub struct Interner { map: FxHashMap<Box<str>, Symbol>, names: Vec<Box<str>> }

impl Interner {
    pub fn intern(&mut self, name: &str) -> Symbol {
        if let Some(&symbol) = self.map.get(name) {
            return symbol;
        }
        let symbol = Symbol(u32::try_from(self.names.len()).expect("more than u32::MAX names"));
        self.names.push(name.into());
        self.map.insert(name.into(), symbol);
        symbol
    }
    pub fn lookup(&self, name: &str) -> Option<Symbol> { self.map.get(name).copied() }
    pub fn name(&self, symbol: Symbol) -> &str { &self.names[symbol.0 as usize] }
}
```

`lower_hir` makes the interner of a file and keeps it in `FileHir::names`. A `Symbol` gets its number in the order of first use in the file, so the numbers are the same in every run (TOOL12). There is no global interner and no lock (section 19).

### 5.4 Targets and configurations

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Target { Ts, Rust, Swift, Kotlin }

impl Target {
    pub const ALL: [Target; 4] = [Target::Ts, Target::Rust, Target::Swift, Target::Kotlin];
    pub fn index(self) -> usize { self as usize }
}

/// The platform names of SYN13. On Swift and Rust the platform is the system.
/// `OtherSystem` is the system "other" of Swift and Rust: no name of an `#if` stands for it (CD-interop-28).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Platform { Browser, Node, Bun, Deno, Android, Jvm, Ios, Macos, Linux, Windows, OtherSystem }

/// One name of an `#if` condition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum CfgName { Target(Target), Platform(Platform), Debug }

/// An `#if` condition as written: names, not configurations.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum CfgExpr {
    True,
    False,
    Name(CfgName),
    Not(Box<CfgExpr>),
    And(Box<CfgExpr>, Box<CfgExpr>),
    Or(Box<CfgExpr>, Box<CfgExpr>),
}

/// One build configuration (`language/interop.md`, section 7.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Configuration { pub target: Target, pub platform: Platform, pub debug: bool }

impl Configuration {
    pub fn holds(&self, name: CfgName) -> bool {
        match name {
            CfgName::Target(target) => target == self.target,
            CfgName::Platform(platform) => platform == self.platform,
            CfgName::Debug => self.debug,
        }
    }
    pub fn eval(&self, cond: &CfgExpr) -> bool {
        match cond {
            CfgExpr::True => true,
            CfgExpr::False => false,
            CfgExpr::Name(name) => self.holds(*name),
            CfgExpr::Not(a) => !self.eval(a),
            CfgExpr::And(a, b) => self.eval(a) && self.eval(b),
            CfgExpr::Or(a, b) => self.eval(a) || self.eval(b),
        }
    }
}

/// The configurations of a build unit, in a fixed order. A build unit has at most 26.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Configs { pub list: Vec<Configuration> }

/// A set of configurations: bit `i` stands for `Configs::list[i]`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct CfgSet(pub u64);

impl CfgSet {
    pub fn is_subset(self, of: CfgSet) -> bool { self.0 & !of.0 == 0 }
}

impl Configs {
    pub fn all(&self) -> CfgSet { CfgSet((1u64 << self.list.len()) - 1) }
    pub fn eval(&self, cond: &CfgExpr) -> CfgSet {
        let mut set = 0u64;
        for (i, config) in self.list.iter().enumerate() {
            if config.eval(cond) {
                set |= 1 << i;
            }
        }
        CfgSet(set)
    }
}
```

Rules:

1. A build unit has at most 26 configurations: 4 on TypeScript (two platforms, two values of `debug`), 2 on Kotlin, 10 on Swift and 10 on Rust (four systems and the system "other", two values of `debug`) (`../language/interop.md`, section 7.2). So one `u64` holds a configuration set.
2. `Configs::list` is sorted by target in the order `ts`, `rust`, `swift`, `kotlin`, then by platform in the order of `Platform`, then `debug = false` before `debug = true`. (CD-architecture-10)
3. `canoa_project` makes `Configs` from the targets and platforms of `canoa.json`. `Configs` is part of the project model, so a change of it changes `project_gen` (section 12.3).

### 5.5 The `Diagnostic` value

```rust
/// `CN####`. The table `CODES` lists every code.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Code(pub u16);

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Severity { Error, Warning, Hint }

/// Always about the file whose step made it. Labels and edits can point into other files.
#[derive(Clone, PartialEq, Debug)]
pub struct Diagnostic {
    pub code: Code,
    pub severity: Severity,
    pub span: Span,
    pub message: String,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
    pub fixes: Vec<Fix>,
    pub unnecessary: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Label { pub file: FileId, pub span: Span, pub message: String }

#[derive(Clone, PartialEq, Debug)]
pub struct Fix { pub title: String, pub edits: Vec<TextEdit>, pub safe: bool }

#[derive(Clone, PartialEq, Debug)]
pub struct TextEdit { pub file: FileId, pub span: Span, pub text: String }

impl TextEdit {
    /// TOOL5: one file, and one start, or a start inside the bytes that the other replaces.
    /// `Span::contains` is false for an empty span, so an empty edit at the end of a range does not conflict.
    pub fn conflicts(&self, other: &TextEdit) -> bool {
        self.file == other.file
            && (self.span.start == other.span.start
                || self.span.contains(other.span.start)
                || other.span.contains(self.span.start))
    }
}

impl Diagnostic {
    pub fn new(code: Code, span: Span, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            code,
            severity: code_info(code).severity,
            span,
            message: message.into(),
            labels: Vec::new(),
            notes: Vec::new(),
            fixes: Vec::new(),
            unnecessary: false,
        }
    }
    /// `canoa`, or for CN4601, CN4602 and CN0002 the tool that the first note names: `tsc`, `rustc`, `swiftc`
    /// or `kotlinc` (`language/diagnostics.md`, section 7.10, rule 3).
    pub fn source(&self) -> &'static str { todo!() }
}
```

Rules (TOOL5):

1. A diagnostic is a value. A step returns its diagnostics in its output. No step returns `Err` for a mistake in the program, and no step prints.
2. A diagnostic has one primary span, in the file of the step output that holds it. Labels can name other files. A diagnostic of a target tool has its primary span in the file of its `ToolPlace` (section 12.7).
3. A fix with the mark `safe` is applied by the editor and by `canoa fix` without a question (SYN14). No two edits of one fix conflict (TOOL5; `../language/typescript-forms.md`, section 2.7, step 4). `TextEdit::conflicts` gives the relation: two edits of one file conflict when they start at one offset, or when one starts at a byte that the other replaces. Edits of two files never conflict. So the edits of a fix in one file apply from the largest start to the smallest, with one result. `canoa fix` (step 4 of `../language/typescript-forms.md`, section 2.7) and the fix-all action of the language server (`editors-and-lsp.md`, section 3.9) call `TextEdit::conflicts`, and no other code compares two edits.
4. One mistake gives one diagnostic. The checker gives the type `{error}` to the expression of a mistake, and a use of `{error}` reports nothing (`../language/types-and-checking.md`, section 2.2).
5. `unnecessary` marks code that the editor shows faded, for example a value that is never read.
6. `Diagnostic::source` is the only code that reads a note. The CLI (the JSON field `source`) and the language server (the LSP field `source`) call it.

The total order of diagnostics, for every list that a client shows or prints, is: the workspace path of the file, by bytes; then the start of the primary span; then its end; then the code; then the message, by bytes (TOOL12). (CD-architecture-11)

### 5.6 The code table

```rust
/// One row of the code table.
pub struct CodeInfo { pub code: Code, pub name: &'static str, pub severity: Severity }

/// Sorted by code. The rows of CN1xxx to CN9xxx come from the code table chapter.
pub static CODES: &[CodeInfo] = &[
    CodeInfo { code: Code(1), name: "internal-panic", severity: Severity::Error },
    CodeInfo { code: Code(2), name: "internal-target-error", severity: Severity::Error },
    CodeInfo { code: Code(3), name: "internal-declaration-file", severity: Severity::Error },
];

pub fn code_info(code: Code) -> &'static CodeInfo {
    let index = CODES.binary_search_by_key(&code, |row| row.code).expect("a code that is not in the table");
    &CODES[index]
}
```

The code table is one static table in `canoa_base` (TOOL3). The ranges are those of TOOL5: CN0xxx internal, CN1xxx syntax, CN2xxx names and types, CN3xxx values and ownership, CN4xxx targets and foreign code, CN5xxx project, CN9xxx style. The rows of CN1xxx to CN9xxx, with their names and severities, come from the chapter of the code table, `../language/diagnostics.md` (TOOL5).

This chapter fixes the three internal codes (CD-architecture-12):

| Code | Name | When |
| --- | --- | --- |
| CN0001 | `internal-panic` | a step panicked (TOOL12, section 16) |
| CN0002 | `internal-target-error` | a target compiler reported an error inside code made by the compiler, or at an offset that no span map entry covers (TOOL11, section 14.3) |
| CN0003 | `internal-declaration-file` | a declaration file of the prelude or `std` has a diagnostic (`../language/prelude-and-std.md`, section 2.1) |

Tests of the table (TOOL5): the rows are sorted and unique; every code except a CN0xxx code has a page under `website/errors/` and at least one case in `tests/check/`. The runner `canoa_conformance` runs these tests.

### 5.7 The line index

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding { Utf8, Utf16 }

/// A position at the border: line and column from 0. The human format prints both plus 1.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct LineCol { pub line: u32, pub col: u32 }

/// The start of each line of one text. Lines end at `\n`; a `\r` before it belongs to the line.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LineIndex { starts: Vec<u32> }

impl LineIndex {
    pub fn new(text: &str) -> LineIndex {
        let mut starts = vec![0];
        for (i, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(i as u32 + 1);
            }
        }
        LineIndex { starts }
    }
    /// The line of an offset, from 0.
    pub fn line(&self, offset: u32) -> u32 { (self.starts.partition_point(|&start| start <= offset) - 1) as u32 }
    pub fn line_col(&self, text: &str, offset: u32, encoding: Encoding) -> LineCol {
        let line = self.line(offset) as usize;
        let before = &text[self.starts[line] as usize..offset as usize];
        let col = match encoding {
            Encoding::Utf8 => before.len(),
            Encoding::Utf16 => before.encode_utf16().count(),
        };
        LineCol { line: line as u32, col: col as u32 }
    }
    /// A column past the end of its line gives the end of the line; a line past the end gives the end of the text.
    pub fn offset(&self, text: &str, at: LineCol, encoding: Encoding) -> u32 {
        let Some(&start) = self.starts.get(at.line as usize) else { return text.len() as u32 };
        let mut units = 0;
        for (i, c) in text[start as usize..].char_indices() {
            if c == '\n' || units >= at.col {
                return start + i as u32;
            }
            units += match encoding {
                Encoding::Utf8 => c.len_utf8() as u32,
                Encoding::Utf16 => c.len_utf16() as u32,
            };
        }
        text.len() as u32
    }
}
```

The line index is a pure function of the text. Step 1 makes `FileHir::lines` (section 7.2). A step uses it only to write a line number into text that it makes. The hole `<line>` of a message takes its line from it (`../language/diagnostics.md`, section 5.2, rule 4; `sig_diagnostic`, section 8). Step 5 takes from it the lines in the explanation of a copy and in the note of W2 (`../language/values-and-ownership.md`, sections 10.2 and 11.2), the line of an assertion call for `FailTest`, which gives the failure line `at <file>:<line>` of `canoa test` (`ir.md`, section 10.2.11; `../language/execution.md`, section 8.4), and the line of a statement for a probe of TEST7 (`ir.md`, section 10.1, CD-ir-37). Lowering also copies the line starts into `FileIr::source` (`ir.md`, section 4.2), where a printer finds the line of a position comment of TOOL11 (section 14.2, point 4). A span holds byte offsets, never a line or a column, and so do the spans of a diagnostic and the entries of a span map (TOOL5). The labels of W1 are spans too, and the client prints their lines (section 10). A client converts a span only at its border, with `LineIndex::new` on the text of the slot in its snapshot, for a source file and a `canoa.json` alike. So a slot of `set_not_utf8` (section 12.2) gives the line and the column of the bad byte. The language server uses UTF-16 columns unless the editor offers UTF-8 (TOOL7). The human output of the CLI counts columns in Unicode scalar values (Rust `char`s) of the line, from 1. The JSON output gives byte offsets, lines and UTF-16 columns. Target tools give lines and columns in their own unit; `../language/interop.md`, section 12.3, says which.

### 5.8 `par_map`

```rust
/// The stack of every thread that runs a step: `par_map` workers, and the work thread of each client.
pub const STACK_SIZE: usize = 8 << 20;

/// Runs `f` on every item with at most `threads` threads.
/// The results come back in the order of `items`, so no output depends on thread timing.
pub fn par_map<T: Sync, R: Send>(threads: usize, items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let workers = threads.min(items.len());
    if workers <= 1 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut results: Vec<Option<R>> = std::iter::repeat_with(|| None).take(items.len()).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let work = || {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= items.len() {
                            break done;
                        }
                        done.push((i, f(&items[i])));
                    }
                };
                std::thread::Builder::new().stack_size(STACK_SIZE).spawn_scoped(scope, work).expect("a thread starts")
            })
            .collect();
        for handle in handles {
            let done = handle.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            for (i, result) in done {
                results[i] = Some(result);
            }
        }
    });
    results.into_iter().map(|result| result.expect("every index ran")).collect()
}
```

Rules:

1. `par_map` is the only place that starts threads inside the core. It uses `std::thread::scope`: no thread pool, no global state. Each worker takes the next index from one atomic counter, so a slow file does not hold up a fixed share of the work.
2. The thread count is `Project::threads`. The host layer sets it to `std::thread::available_parallelism`. The test of TEST2 builds with 1 thread and with all threads and compares the bytes (TOOL12). There is no command-line flag for it. (CD-architecture-13)
3. With 1 thread `par_map` starts no thread. So the core runs on `wasm32-unknown-unknown`, where a thread cannot start.
4. `f` never panics: each step call inside it is wrapped by the catch of section 16. A panic that still reaches `par_map` is passed on with `resume_unwind`.
5. **The stack.** Every thread that runs a step has a stack of `STACK_SIZE` bytes: the workers of `par_map`, the threads of the jobs of `canoa_lsp`, and the thread on which a client works. That is the main thread on Linux and macOS, which has 8 MB there, and one work thread on Windows, where the main thread has 1 MB (`canoa_host::on_work_thread`). The walks of the compiler recurse over trees whose depth the parser bounds (section 6.3), and 8 MB holds that depth with room to spare. (CD-architecture-14)

## 6. The syntax layer: `canoa_syntax`

`canoa_syntax` turns a text into tokens and a lossless tree. It knows no name, no type and no other file. `../language/grammar.md` gives the lexical rules, the grammar and the end of a statement; this section gives the data and the contracts.

### 6.1 Tokens

```rust
// crates/canoa_syntax/src/lib.rs (the public API)
use canoa_base::{Diagnostic, Span};

/// Every token kind, then every node kind, in the order of `language/grammar.md`, sections 8.2 and 8.3,
/// with the names of its section 8.1, rule 9 (CD-grammar-33). That chapter gives the full list.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(u16)]
pub enum SyntaxKind {
    // Trivia: white space and comments are tokens, so the tokens tile the text.
    Whitespace, Newline, LineComment, BlockComment, DocComment,
    // Invalid text, names, literals, templates and target text.
    ErrorToken, Ident, Underscore, IntLit, FloatLit, StringLit, CharLit,
    Backtick, TemplateText, HoleStart, HoleEnd, RawText, AttributeText,
    // Words, then operators and punctuation: one kind each, from `KEYWORDS` and `OPERATORS`.
    AsKw, AsyncKw, /* ... */ FnKw, /* ... */ WhileKw, FromKw, OfKw, TypeKw, TestKw, /* ... */
    LParen, RParen, /* ... */ Arrow, /* ... */ Plus, /* ... */
    // Nodes: one kind for each node of the grammar, then the error node.
    Root, Mark, IfDirective, DirectiveBody, FnDecl, TypeParamList, TypeParam, ParamList, Param, /* ... */ Block, /* ... */ ErrorNode,
}

/// The class of a word (`language/grammar.md`, section 3.4).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WordClass { Reserved, Contextual, Later, TypeScript }

/// The one table of words, each with its kind and its class. The lexer reads the classes `Reserved`,
/// `Later` and `TypeScript`; the parser reads `Contextual`. The editor grammars are generated from it (TOOL8).
pub static KEYWORDS: &[(&str, SyntaxKind, WordClass)] =
    &[("as", SyntaxKind::AsKw, WordClass::Reserved), ("from", SyntaxKind::FromKw, WordClass::Contextual) /* ... */];
/// The one table of operators and punctuation, longest first.
pub static OPERATORS: &[(&str, SyntaxKind)] = &[("=>", SyntaxKind::Arrow), ("+", SyntaxKind::Plus) /* ... */];

/// Nesting deeper than this is a syntax error (TOOL6).
pub const MAX_DEPTH: u32 = 256;

/// Struct of arrays. `starts` has one more entry than `kinds`: the length of the text.
pub struct Tokens { pub kinds: Vec<SyntaxKind>, pub starts: Vec<u32> }

impl Tokens {
    pub fn len(&self) -> u32 { self.kinds.len() as u32 }
    pub fn kind(&self, token: u32) -> SyntaxKind { self.kinds[token as usize] }
    pub fn span(&self, token: u32) -> Span {
        Span::new(self.starts[token as usize], self.starts[token as usize + 1])
    }
}

/// Total and linear: tokens for any text. A maximal run of characters of one class that start no token is one
/// `ErrorToken`, with the one diagnostic of its class (`language/grammar.md`, section 2.3, rule 4).
pub fn lex(text: &str) -> (Tokens, Vec<Diagnostic>) { todo!() }
```

Rules:

1. **The tokens tile the text.** The first token starts at 0, each token starts where the one before it ends, and `starts` ends with the length of the text. White space, line ends and comments are tokens (trivia). So the tree can print the text back byte for byte (TEST2).
2. **A token stores no text.** The text of token `i` is `&text[span(i)]`. A token costs 6 bytes: 2 for the kind and 4 for the start.
3. **The lexer is total and linear.** Each turn of its loop consumes at least one byte. A maximal run of characters of one class that start no token is one `ErrorToken`, with the one diagnostic of its class, and the lexer goes on (`../language/grammar.md`, section 2.3, rule 4, CD-grammar-3).
4. **Two lexer modes keep it linear.** In a template the lexer keeps a stack of modes, so it knows which `}` ends a hole (SYN10). The stack is a vector, not a recursion, so no text can overflow it. Each template and each hole is a node of the tree, so the parser applies `MAX_DEPTH` to templates nested too deep, not the lexer (`../language/grammar.md`, section 3.2, rule 4, and section 9.5). After a target tag followed at once by a fence, it reads raw text up to the next run of exactly as many backticks (FFI3; `../language/interop.md`, section 4.1). A tag followed by spaces or tabs and then a fence, all on one line, is still one `RawText` token, from the tag to the closing fence, with the error `raw-tag-space` (`../language/grammar.md`, section 3.8, rule 6).
5. **One table.** `KEYWORDS` and `OPERATORS` are the only lists of keywords and operators. The TextMate grammar, `grammar.js` and `highlights.scm` hold lists generated from them (TOOL8). A test of `canoa_syntax` writes each generated list with `expect_file!`; it fails when a committed file differs, and `UPDATE_EXPECT=1` writes the new file. (CD-architecture-15)

A sample. The text

```canoa
fn add(a: int, b: int): int {
  return a + b
}
```

with a line end after the last `}` lexes to 32 tokens whose spans tile its 47 bytes: `fn`, a space, `add`, `(`, `a`, `:`, a space, `int`, and so on to the last `}` and the final line end. Thirteen of the 32 tokens are trivia: ten runs of spaces and three line ends.

### 6.2 The lossless tree

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct NodeId(pub u32);

/// A node covers the tokens `token_start..token_end`. `subtree_len` counts the node and all nodes below it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Node { pub kind: SyntaxKind, pub token_start: u32, pub token_end: u32, pub subtree_len: u32 }

const _: () = assert!(std::mem::size_of::<Node>() == 16);

/// Nodes in postorder: the children of a node stand before it, and the root is last.
pub struct Tree { pub nodes: Vec<Node> }

impl Tree {
    pub fn root(&self) -> NodeId { NodeId(self.nodes.len() as u32 - 1) }
    pub fn node(&self, id: NodeId) -> &Node { &self.nodes[id.0 as usize] }
    /// The children of `id`, from the last to the first.
    pub fn children_rev(&self, id: NodeId) -> ChildrenRev<'_> {
        let first = id.0 + 1 - self.node(id).subtree_len;
        ChildrenRev { tree: self, first, next: id.0 }
    }
}

pub struct ChildrenRev<'a> { tree: &'a Tree, first: u32, next: u32 }

impl Iterator for ChildrenRev<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        if self.next <= self.first {
            return None;
        }
        let child = self.next - 1;
        self.next = child + 1 - self.tree.nodes[child as usize].subtree_len;
        Some(NodeId(child))
    }
}

pub struct Parse { pub tokens: Tokens, pub tree: Tree, pub errors: Vec<Diagnostic> }

/// Total and linear: a tree for any text, with error nodes (TOOL6).
pub fn parse(text: &str) -> Parse { todo!() }
```

**The memory layout.** The tree is one vector of 16-byte nodes: the kind (2 bytes and 2 bytes of padding), the first token, the end token, and the size of the subtree. The nodes are in postorder: the subtree of node `i` is the range `i + 1 - subtree_len ..= i`, and its last child is node `i - 1`. The children of a node are found by walking back from that child with `subtree_len`. The root is the last node and covers every token. (CD-architecture-16)

Rules:

1. **Lossless.** Every token belongs to the root. A token inside a node and inside no child of that node belongs to that node directly. So a walk over the tree prints the text back.
2. **No text in the tree.** A node finds its text through its tokens.
3. **Postorder fits the parser.** The parser pushes a node when the node ends, after its children. To wrap a finished node in a new parent (`a` before `+` in `a + b`), the parser remembers the index where the subtree of the operand starts, and pushes the parent with the size `nodes.len() - start + 1` when the parent ends. Nothing is moved.
4. **Error nodes.** Tokens that fit no rule go into an `ErrorNode`. A node that misses a part has no node for it; the typed view returns `None`.

### 6.3 The contract of the parser

1. **Total** (TOOL6). `parse` returns a tree for every text. A syntax error is a diagnostic in `Parse::errors`. Not every syntax error has an error node in the tree. A missing token has no node. A token with an error of the lexer keeps its kind, and the parser reads it as the form that the text meant; only an `ErrorToken` goes into an error node. A mapped row of SYN14 builds the Canoa node that its fix writes (`../language/grammar.md`, sections 3.2, 9.2 and 9.4).
2. **Linear** (TOOL6). Every loop of the parser consumes a token or ends. A recovery skips tokens into an error node up to a token that the enclosing rule can take: a line end that ends a statement (SYN2), a `}`, a `)`, a `]`, or the keyword that starts a declaration.
3. **Bounded depth** (TOOL6). Nesting deeper than `MAX_DEPTH` levels is one syntax error at the token that passes the limit. The parser puts the rest of that construct into one error node and goes on at the same depth. A level is a level of the tree: each link of a chain that the parser reads in a loop counts one level, also a link of a chain of binary operators (`a + b + c`), of postfix operations (`a.b().c`) and of `else if` (TOOL6). So the parser never overflows the stack, and the later steps never meet a tree deeper than the limit.
4. **No rewriting** (TOOL13). Sugar stays as written: `{ title }`, `x?.y`, `x ?? y`, `.Circle`, `for (&x of xs)` are nodes of their own. Step 5 rewrites them.
5. **The TypeScript forms** (SYN14). A row of the table whose place is a parser shape becomes a node of its own with the diagnostic and the fix of the row, and the parse goes on (SYN14, rule 2).
6. **The end of a statement** (SYN2) is decided from the `Newline` tokens between two tokens, never from spaces.

### 6.4 Typed views

A typed view is a small copyable value over one node of one kind. Steps read the tree only through views.

```rust
/// A node together with its text: the input of every typed view.
#[derive(Clone, Copy)]
pub struct SyntaxRef<'a> { pub text: &'a str, pub parse: &'a Parse, pub id: NodeId }

impl<'a> SyntaxRef<'a> {
    pub fn kind(self) -> SyntaxKind { self.parse.tree.node(self.id).kind }
    pub fn span(self) -> Span {
        let node = self.parse.tree.node(self.id);
        Span::new(self.parse.tokens.starts[node.token_start as usize], self.parse.tokens.starts[node.token_end as usize])
    }
    /// The first child of kind `V::KIND`, in source order.
    pub fn child<V: View<'a>>(self) -> Option<V> {
        self.parse.tree.children_rev(self.id).filter_map(|id| V::cast(SyntaxRef { id, ..self })).last()
    }
    /// The text of the first token of kind `kind` that belongs to this node and to no child node.
    pub fn token_text(self, kind: SyntaxKind) -> Option<&'a str> { todo!() }
    /// The text of the Word (an `Ident` or a word of `KEYWORDS`) that follows the first token of kind `kind`
    /// with only trivia between them, when both belong to this node and to no child node.
    pub fn word_after(self, kind: SyntaxKind) -> Option<&'a str> { todo!() }
}

/// A typed view: a node of one kind, with methods that find its parts.
/// Every method returns `Option`, because a part can be missing from a broken text.
pub trait View<'a>: Copy {
    const KIND: SyntaxKind;
    fn wrap(node: SyntaxRef<'a>) -> Self;
    fn syntax(self) -> SyntaxRef<'a>;
    fn cast(node: SyntaxRef<'a>) -> Option<Self> {
        (node.kind() == Self::KIND).then(|| Self::wrap(node))
    }
}

#[derive(Clone, Copy)]
pub struct FnDecl<'a>(SyntaxRef<'a>);

impl<'a> View<'a> for FnDecl<'a> {
    const KIND: SyntaxKind = SyntaxKind::FnDecl;
    fn wrap(node: SyntaxRef<'a>) -> Self { FnDecl(node) }
    fn syntax(self) -> SyntaxRef<'a> { self.0 }
}

impl<'a> FnDecl<'a> {
    /// A Word: inside an `impl` the name can be a keyword, as in `fn delete` (`language/grammar.md`, section 8.1, rule 6).
    pub fn name(self) -> Option<&'a str> { self.0.word_after(SyntaxKind::FnKw) }
    pub fn params(self) -> Option<ParamList<'a>> { self.0.child() }
    pub fn body(self) -> Option<Block<'a>> { self.0.child() }
}

#[derive(Clone, Copy)]
pub struct ParamList<'a>(SyntaxRef<'a>);

impl<'a> View<'a> for ParamList<'a> {
    const KIND: SyntaxKind = SyntaxKind::ParamList;
    fn wrap(node: SyntaxRef<'a>) -> Self { ParamList(node) }
    fn syntax(self) -> SyntaxRef<'a> { self.0 }
}

#[derive(Clone, Copy)]
pub struct Block<'a>(SyntaxRef<'a>);

impl<'a> View<'a> for Block<'a> {
    const KIND: SyntaxKind = SyntaxKind::Block;
    fn wrap(node: SyntaxRef<'a>) -> Self { Block(node) }
    fn syntax(self) -> SyntaxRef<'a> { self.0 }
}
```

There is one view type for each node kind of the grammar. The views are written by hand; each is a few lines, and the trait gives `cast`. A view never allocates and never fails: a missing part is `None`.

## 7. Step 1: the HIR and the summary

### 7.1 What the HIR is

The HIR (high-level intermediate representation) of a file is the program of that file as the user wrote it, in a form that the checker and the editor can walk:

1. **One file, no other input.** `lower_hir` reads the text and the tree of one file. So step 1 of each file runs in parallel and only when its text changes (MOD6).
2. **The source forms, sugar included.** The editor reads the HIR for hover and definition, so it keeps what the user wrote. Step 5 rewrites sugar (TOOL2).
3. **Names, not meanings.** A name is a `Symbol` of the file's interner. Step 3 resolves it.
4. **Conditions as written.** Each item and each statement keeps its `#if` condition as a `CfgExpr`. So the HIR does not depend on `canoa.json`.
5. **Arenas and ids.** Bodies hold their expressions, statements, patterns and locals in vectors indexed by ids local to the body.
6. **Positions beside it.** Spans live in `SourceIndex`, in side vectors with the same ids. A HIR value holds no position. (CD-architecture-18)
7. **Its own errors.** `lower_hir` reports the errors that need only the tree of the file: a form of the prelude dialect in a user file (SYN12; `../language/prelude-and-std.md`, section 2.2), an `export` or `public` top-level `const` whose value is a lambda, also when the `const` writes a function type (`export const f = (...) => ...`, `export const f: (x: int) => int = (x) => x + 1`; SYN4), and a top-level statement (MOD3). Each has a code and a fix where the decision gives one. A form of the prelude dialect is legal only in a declaration file. In a user file it gives one diagnostic (SYN12, TOOL5): the error of the rule of user code that covers the form, else the message of CD-prelude-2 from step 1. The error of a user rule can come from a later step (`impl-foreign-type`, `duplicate-name`, `duplicate-member`); then step 1 reports nothing for the form.

### 7.2 The data model

```rust
// crates/canoa_check/src/lib.rs (the public API)
use canoa_base::{ids, FxHashMap, FxHashSet, CfgExpr, CfgSet, Configs, Diagnostic, FileId, IdVec, Interner, LineIndex, Span, Symbol, Target};
use canoa_syntax::Parse;
use std::sync::Arc;

ids!(ItemId, BodyId, ExprId, StmtId, PatId, LocalId, TypeExprId, DeclIndex, TypeId, BlockId, GateId);

/// A declaration of the build unit: its file and its index in the summary of that file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct DefId { pub file: FileId, pub decl: DeclIndex }

// ----- Step 1: the HIR of one file -----

pub struct FileHir {
    pub file: FileId,
    pub names: Interner,
    pub items: IdVec<ItemId, Item>,
    pub bodies: IdVec<BodyId, Body>,
    pub types: IdVec<TypeExprId, TypeExpr>,
    pub summary: Summary,
    pub index: SourceIndex,
    /// The line starts of the text, for the line numbers that the steps write into text (section 5.7).
    /// A client makes its own index from the slot text.
    pub lines: LineIndex,
    pub diagnostics: Vec<Diagnostic>,
    /// The primary span of each error of `Parse::errors`, in order; `lower_hir` fills the list. Step 3 reads them
    /// for `FnLocalFacts::conservative` (MOD7); the diagnostics stay in `Parse`.
    pub syntax_errors: Vec<Span>,
}

pub struct Item {
    pub name: Symbol,
    pub vis: Vis,
    /// The conjunction of the `#if` conditions around the item, as written.
    pub cfg: CfgExpr,
    /// The index of the item in the summary. `None` for a `test` block and a raw block.
    pub decl: Option<DeclIndex>,
    /// The `impl` that holds the item.
    pub parent: Option<ItemId>,
    /// `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)` (SYN13).
    pub attrs: Vec<RawText>,
    pub kind: ItemKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Vis { Private, Export, Public }

pub enum ItemKind {
    Fn { sig: FnSig, body: BodyId },
    Record { type_params: Vec<TypeParam>, fields: Vec<Field> },
    Enum { type_params: Vec<TypeParam>, raw: Option<TypeExprId>, variants: Vec<Variant> },
    Alias { type_params: Vec<TypeParam>, ty: TypeExprId },
    /// `impl Name<T> { ... }`: `Item::name` is the name that it writes. `members` are its functions and constants.
    Impl { type_params: Vec<TypeParam>, members: Vec<ItemId> },
    Const { ty: Option<TypeExprId>, init: BodyId },
    Let { ty: Option<TypeExprId>, init: BodyId },
    Test { name: Box<str>, body: BodyId },
    /// `inline` is empty for the host form (FFI2).
    ExternFn { sig: FnSig, inline: Vec<RawText> },
    ExternType { entries: Vec<RawText> },
    Raw(RawText),
}

/// Target text, byte for byte (FFI3).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct RawText { pub target: Target, pub text: Box<str>, pub span: Span }

pub struct FnSig {
    pub type_params: Vec<TypeParam>,
    /// `self` or `&self` (SYN12).
    pub receiver: Option<Written>,
    pub params: Vec<ParamDecl>,
    /// `None`: no result type is written.
    pub result: Option<TypeExprId>,
    pub is_async: bool,
}

pub struct TypeParam { pub name: Symbol, pub bounds: Vec<TypeExprId> }

pub struct ParamDecl {
    /// `None` when the parameter is a pattern; the pattern is in `Body::params`.
    pub name: Option<Symbol>,
    pub ty: TypeExprId,
    pub written: Written,
    pub default: Option<BodyId>,
    pub rest: bool,
}

/// What the source says about a parameter: nothing, or `&` (VAL6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Written { Plain, Mut }

pub struct Field { pub name: Symbol, pub ty: TypeExprId, pub optional: bool, pub default: Option<BodyId> }
pub struct Variant { pub name: Symbol, pub fields: Vec<Field>, pub raw: Option<Lit> }

/// A type as written. Names are not resolved yet.
pub enum TypeExpr {
    Missing,
    Named { path: Vec<Symbol>, args: Vec<TypeExprId> },
    Optional(TypeExprId),
    Array(TypeExprId),
    Tuple(Vec<TypeExprId>),
    Shape(Vec<Field>),
    Fn { params: Vec<TypeExprId>, result: TypeExprId, is_async: bool },
}

/// One body: a function, an initializer, a default value or a test. Ids are local to the body.
pub struct Body {
    pub params: Vec<PatId>,
    pub exprs: IdVec<ExprId, Expr>,
    pub stmts: IdVec<StmtId, Stmt>,
    pub pats: IdVec<PatId, Pat>,
    pub locals: IdVec<LocalId, Local>,
    pub root: ExprId,
}

pub struct Local { pub name: Symbol, pub kind: LocalKind }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalKind { Const, Let, Param(Written), LoopVar { in_place: bool }, Bind }

/// The source forms, sugar included. `language/grammar.md` gives the forms.
pub enum Expr {
    Missing,
    Lit(Lit),
    Name(Symbol),
    /// `.Circle`: the enum comes from the expected type (SYN5).
    Variant(Symbol),
    Template(Vec<TemplatePart>),
    Member { receiver: ExprId, name: Symbol, optional: bool },
    Index { receiver: ExprId, index: ExprId, optional: bool },
    Call { callee: ExprId, type_args: Vec<TypeExprId>, args: Vec<Arg>, optional: bool },
    Record(Vec<RecordPart>),
    /// An array or a tuple: the expected type decides (step 3).
    Array(Vec<ArrayPart>),
    Lambda { params: Vec<PatId>, result: Option<TypeExprId>, body: ExprId, is_async: bool },
    Unary(UnOp, ExprId),
    Binary(BinOp, ExprId, ExprId),
    Cond { cond: ExprId, then: ExprId, otherwise: ExprId },
    Is { value: ExprId, variant: Symbol },
    Match { on: ExprId, arms: Vec<Arm> },
    Range { from: ExprId, to: ExprId, closed: bool },
    Force(ExprId),
    Await(ExprId),
    Spawn(ExprId),
    Try(ExprId),
    /// `new C(args)` and `x as T`: legal only on a foreign value (SYN14).
    New { class: ExprId, args: Vec<Arg> },
    As { value: ExprId, ty: TypeExprId },
    Return(Option<ExprId>),
    Break(Option<Symbol>),
    Continue(Option<Symbol>),
    Block(Vec<StmtId>),
}

pub enum Arg { Value(ExprId), Mut(ExprId), Spread(ExprId) }
pub enum RecordPart { Field { name: Symbol, value: ExprId }, Shorthand(Symbol), Spread(ExprId) }
pub enum ArrayPart { Item(ExprId), Spread(ExprId) }
pub struct Arm { pub pat: PatId, pub guard: Option<ExprId>, pub body: ExprId }
pub enum TemplatePart { Text(Box<str>), Value(ExprId) }

/// A number keeps its text: its type comes from the expected type (NUM4).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Lit { Null, Bool(bool), Int(Box<str>), Float(Box<str>), Char(char), Str(Box<str>) }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum UnOp { Neg, Not, BitNot }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BinOp { Add, Sub, Mul, Div, Rem, Pow, Eq, Ne, Lt, Le, Gt, Ge, And, Or, Coalesce, BitAnd, BitOr, BitXor, Shl, Shr }

pub enum Stmt {
    Bind { pat: PatId, mutable: bool, ty: Option<TypeExprId>, init: ExprId },
    Assign { place: ExprId, op: Option<BinOp>, value: ExprId },
    /// `x++` and `x--`.
    Step { place: ExprId, up: bool },
    Expr(ExprId),
    /// `_ = expr` (SYN16).
    Drop(ExprId),
    If { cond: ExprId, then: Vec<StmtId>, otherwise: Option<Vec<StmtId>> },
    While { label: Option<Symbol>, cond: ExprId, body: Vec<StmtId> },
    For { label: Option<Symbol>, pat: PatId, in_place: bool, over: ExprId, body: Vec<StmtId> },
    CfgIf { cond: CfgExpr, then: Vec<StmtId>, otherwise: Vec<StmtId> },
}

pub enum Pat {
    Missing,
    Wild,
    Bind(LocalId),
    /// A literal pattern, `null` included.
    Lit(Lit),
    /// `.V` has `fields: None`; `.V(p, q)` has every payload field by position.
    Variant { name: Symbol, fields: Option<Vec<PatId>> },
    Tuple(Vec<PatId>),
    Record(Vec<(Symbol, PatId)>),
    Or(Vec<PatId>),
}

/// Spans live here, beside the HIR, so that HIR values hold no position.
pub struct SourceIndex {
    pub items: IdVec<ItemId, Span>,
    pub types: IdVec<TypeExprId, Span>,
    pub bodies: IdVec<BodyId, BodySpans>,
    /// Every occurrence of a name, sorted by span, with its role: rename and references are lookups.
    pub occurrences: Vec<Occurrence>,
}

pub struct BodySpans {
    pub exprs: IdVec<ExprId, Span>,
    pub stmts: IdVec<StmtId, Span>,
    pub pats: IdVec<PatId, Span>,
    pub locals: IdVec<LocalId, Span>,
}

pub struct Occurrence { pub span: Span, pub role: Role }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Decl, Ref, ImportName, ImportAlias, ShorthandField, Member }

/// Step 1, the last part: the HIR and the summary of one file, from its tree and nothing else.
pub fn lower_hir(file: FileId, text: &str, parse: &Parse) -> FileHir { todo!() }
```

Notes on the model:

- `else if` is an `If` whose `otherwise` holds one `If` statement. A `match` used as a statement is `Stmt::Expr` of an `Expr::Match`.
- `return`, `break` and `continue` are expressions of type `never`, so `x ?? return` needs no special form (`../language/execution.md`, section 6.3).
- A default value of a parameter or a field is a body of its own, because a caller in another file calls it through a hidden function of the callee's module (SYN11).
- A top-level `const` or `let` with a pattern (`const [low, high] = bounds()`) gives one item for each name that the pattern binds, in the order of the pattern. The items share one initializer body, and `Body::params` of that body holds the pattern. So each name has its own `DefId`, and the binding stays one cell (CD-execution-62 of `../language/execution.md`). The local facts of the initializer have the key of its first name. The summary entry of each name gives the index of the entry of the first name (`BindingText::first`, section 7.3), and step 2 copies it into the `DefSig` of the name (section 8). So step 3 and lowering of another file give the hidden call of a use of `high` the key of `low`, and lowering finds the mark `constant` of the binding under `low` (section 10). (CD-architecture-58)
- `lower_hir` of a declaration file (`FileId::is_declaration`) accepts the eight additions of the prelude dialect and records `@intrinsic` keys and the marks in the summary (SYN12; `../language/prelude-and-std.md`, section 2.2). In a user file each addition is an error with one diagnostic, as section 7.1, point 7, says. An `impl` of a declaration file can name a built-in type (`impl int`, `impl Array<T>`), a type of its own file, or a name that no type declares, which declares a name space (`impl Math`); its type parameters can have constraints (`impl Array<T extends Comparable>`).

### 7.3 The summary

```rust
// ----- The summary: syntax only, compared with `==` -----

/// Every top-level declaration of the file in source order, every import, and the name of each test.
/// No span, no body, no id of the HIR (CD-types-70 of `language/types-and-checking.md`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Summary { pub imports: Vec<ImportSig>, pub decls: Vec<DeclSig>, pub tests: Vec<Box<str>> }

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportSig { pub spec: Box<str>, pub names: ImportNames, pub cfg: CfgExpr }

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ImportNames {
    /// `import { a, b as c } from "m"`: (name, local name).
    Names(Vec<(Box<str>, Box<str>)>),
    /// `import * as m from "m"`.
    All(Box<str>),
    /// `import d from "m"`: legal only for a foreign module.
    Default(Box<str>),
    /// `import "swift:Foundation"`: no name.
    Bare,
    /// `export { a, b } from "m"`.
    ReExport(Vec<Box<str>>),
    /// `export * from "m"` and `export * as m from "m"`: step 2 reports the row of MOD1 (CD-grammar-31).
    ReExportAll(Option<Box<str>>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeclSig {
    pub name: Box<str>,
    pub vis: Vis,
    pub cfg: CfgExpr,
    /// The entry of the `impl` that holds a function or a constant.
    pub owner: Option<DeclIndex>,
    /// The key of `@intrinsic("key")`: only in a declaration file.
    pub intrinsic: Option<Box<str>>,
    pub kind: DeclKind,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DeclKind {
    Fn(FnSigText),
    Record { type_params: Vec<TypeParamText>, fields: Vec<FieldText> },
    Enum { type_params: Vec<TypeParamText>, raw: Option<TypeText>, variants: Vec<VariantText> },
    Alias { type_params: Vec<TypeParamText>, ty: TypeText },
    /// `impl Name<T>`: `DeclSig::name` is the name that it writes.
    Impl { type_params: Vec<TypeParamText> },
    Const(BindingText),
    Let(BindingText),
    ExternFn { sig: FnSigText, inline: Vec<Target> },
    /// The entry of each target, byte for byte (FFI3).
    ExternType { entries: Vec<(Target, Box<str>)> },
}

/// One name of a top-level `const` or `let`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BindingText {
    /// The written type of the binding; for a literal of TYP8 without one, the type of the literal; else `None`.
    pub ty: Option<TypeText>,
    /// An `export` or `public` binding whose initializer has the form of TYP9, point 4, which runs no code
    /// (TYP8; `language/types-and-checking.md`, section 13.1).
    pub literal: bool,
    /// The place of the name in the pattern of the binding: empty for a plain name.
    pub path: Vec<PatStep>,
    /// The index of the entry of the first name of the binding, whose key the one initializer has
    /// (CD-architecture-58): the index of this entry for a plain name and for the first name of a pattern.
    pub first: DeclIndex,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PatStep { Index(u32), Field(Box<str>) }

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TypeText {
    Missing,
    Named { path: Box<[Box<str>]>, args: Box<[TypeText]> },
    Optional(Box<TypeText>),
    Array(Box<TypeText>),
    Tuple(Box<[TypeText]>),
    Shape(Box<[FieldText]>),
    Fn { params: Box<[TypeText]>, result: Box<TypeText>, is_async: bool },
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FieldText { pub name: Box<str>, pub ty: TypeText, pub optional: bool, pub has_default: bool }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VariantText { pub name: Box<str>, pub fields: Vec<FieldText>, pub raw: Option<Lit> }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TypeParamText { pub name: Box<str>, pub bounds: Vec<TypeText> }
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FnSigText {
    pub type_params: Vec<TypeParamText>,
    pub receiver: Option<Written>,
    pub params: Vec<ParamText>,
    pub result: Option<TypeText>,
    pub is_async: bool,
    pub marks: Marks,
}
/// `name` is `None` for a pattern parameter.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParamText { pub name: Option<Box<str>>, pub ty: TypeText, pub written: Written, pub has_default: bool, pub rest: bool, pub marks: Marks }

/// The marks of the prelude dialect: `@called`, `@stored`, `@view`, `@consuming`, `@property`. One bit each.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Marks(pub u8);
```

Rules:

1. **Every top-level declaration.** The summary lists every top-level declaration of the file in source order, the private ones included: functions, records, enums, aliases, `impl`s, `const`s, `let`s, `extern fn`s and `extern type`s. An `impl` has an entry of the kind `Impl`, and each function and constant inside it follows that entry, with the index of the entry as `owner`. A top-level binding with a pattern has one entry for each name that it binds, and `first` of each entry gives the index of the entry of the first name (CD-architecture-58). A `test` block has no entry in `decls`: its name goes into `tests`, where step 2 checks that test names are unique (`../language/types-and-checking.md`, section 12.5). A raw block has no entry. (CD-architecture-19)
2. **The id of a declaration** is `DefId { file, decl }`, where `decl` is its index in the summary. An edit inside a body keeps every `DefId`. An edit that adds, removes or moves a top-level declaration changes the summary, so the files that can reach the file are checked again (MOD6).
3. **Syntax only** (MOD6, TYP8). A summary holds names and types as written. It holds no span, no id of the HIR, no default value and nothing from a body except the mark `literal` of rule 4. It is the same for every target: `#if` conditions stay as written.
4. **Types of bindings** (TYP8). An exported or `public` `const` or `let` has its written type, or the type of its number, string, `bool` or `char` literal; no other initializer gives it a type. It has the mark `literal` when its initializer has the form of TYP9, point 4: it is built only from literals (number, string, `char` and `bool` literals, a template with no hole, `null`), operators, array and tuple literals, and variants written with a leading dot (`../language/types-and-checking.md`, section 13.1, CD-types-70). Such an initializer runs no code, so a use of the binding in another file ends no narrowing fact there (TYP9, point 4). A private binding with no written type has `None`; step 3 infers it in its own file.
5. **Compared with `==`** (TOOL1). The workspace compares the new summary of a file with the old one. Equal summaries keep the summary generation of the file (section 12.3).

Private declarations are in the summary for two reasons. Their `DefId`s must stay the same under body edits, because the facts and the IR name functions by `DefId`. And a cycle of types held by value can pass through a private type of a file, and step 2 marks the indirect fields of every such cycle (VAL10, MOD8). The cost: a change of a private signature checks again the files that reach the file.

A sample with two files:

```canoa
// todo.cn
export type Todo = { title: string, done: bool }

export fn finish(&todo: Todo) {
  todo.done = true
}

fn label(todo: Todo): string {
  return todo.done ? "done" : "open"
}
```

```canoa
// app.cn
import { Todo, finish } from "./todo"

export fn main() {
  let todo: Todo = { title: "write the spec", done: false }
  finish(&todo)
  print(todo.done)
}
```

The summary of `todo.cn`, as its `Debug` form shortens it:

```text
imports: []
decls:
  0  Record  Todo    export   { title: string, done: bool }
  1  Fn      finish  export   (&todo: Todo)
  2  Fn      label   private  (todo: Todo): string
tests: []
```

An edit of the text `"open"` in `label` keeps this summary `==`, so `app.cn` is not checked again (MOD6). A change of the result type of `label` changes it, so `app.cn` is checked again, though `app.cn` cannot see `label`.

## 8. Step 2: the signatures

Step 2 reads all summaries at one time, so import cycles are legal (MOD8). It is small and runs alone: its input is the declarations of the build unit, never a body (TOOL2).

```rust
// ----- Step 2: the signatures of the build unit -----

/// Where each import of a file leads. `canoa_project` finds it from the module paths and packages
/// (`toolchain/cli-and-projects.md`, section 6.1). `LeavesSource`: a relative path that leaves the source folder of the package.
/// `Ambiguous`: a specifier without the extension that matches both files of one module (ID2).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ImportTarget { Module(FileId), Foreign { target: Target, spec: Box<str> }, Missing, LeavesSource, Ambiguous { cn: FileId, canoa: FileId } }

pub struct ResolveInput<'a> {
    pub file: FileId,
    /// The workspace path of the file. The messages of `same-module-name` and `bad-module-name` name it
    /// (`language/types-and-checking.md`, section 17.1).
    pub path: &'a str,
    pub summary: &'a Summary,
    /// One entry for each import of `summary`, in order.
    pub imports: &'a [ImportTarget],
    /// The candidate for the entry module of the root package (MOD3; section 12.2, point 3.1). Step 2 accepts it,
    /// and sets `Signatures::entry` to it, when it declares a top-level function `main`.
    pub entry: bool,
    /// On a `.cn` file: the `.canoa` file of the same module, when both exist (ID2).
    pub twin: Option<FileId>,
}

/// A type with every name resolved. A tree, so that no step-3 output holds an id into `Signatures`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    Error, Never, Void, Bool, Int, Float, Fixed(Fixed), Char, String,
    Optional(Box<Ty>), Array(Box<Ty>), Map(Box<Ty>, Box<Ty>), Set(Box<Ty>),
    Tuple(Box<[Ty]>), Shape(Box<[(Box<str>, Ty)]>),
    Named(DefId, Box<[Ty]>),
    Fn { params: Box<[Ty]>, result: Box<Ty>, is_async: bool },
    Param(u32),
    /// A value of a foreign module (FFI5a).
    Foreign,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fixed { I8, I16, I32, I64, U8, U16, U32, U64, F32 }

/// One bit for each capability of TYP7, then one bit for each prelude constraint
/// (`AnyNumber`, `AnyWhole`, `Joinable`: `language/prelude-and-std.md`, section 2.2, point 8).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Capabilities(pub u8);

pub struct Signatures {
    pub defs: FxHashMap<DefId, DefSig>,
    /// The top-level names that each file sees: its own declarations, its imports, the prelude.
    pub scopes: FxHashMap<FileId, FxHashMap<Box<str>, Vec<Binding>>>,
    /// The errors of step 2, in input order (CD-types-1 of `language/types-and-checking.md`).
    pub errors: Vec<SigError>,
    /// The entry module of the build unit, when step 2 accepted it (MOD3).
    pub entry: Option<FileId>,
}

/// An error of step 2. The summary holds no span, so the spans of `diagnostic` are empty and its files unset:
/// `at` names the place of the primary span, `label_at` the place of each label, and `edit_at` the place
/// of each edit of each fix, in order.
#[derive(Clone, PartialEq, Debug)]
pub struct SigError { pub diagnostic: Diagnostic, pub at: SigPlace, pub label_at: Vec<SigPlace>, pub edit_at: Vec<Vec<SigPlace>> }

/// A place that a summary can name: an import or a test of a file by its index, or a part of a declaration.
/// `File`: the empty span at offset 0 of a file, for a mistake of a whole file (`language/diagnostics.md`, section 2.3, rule 6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SigPlace { Import(FileId, u32), Test(FileId, u32), Decl(DefId, DeclPart), File(FileId) }

/// A part of a declaration by its position (`language/types-and-checking.md`, section 13.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeclPart { Whole, Name, TypeParam(u32), Param(u32), ParamType(u32), Result, Field(u32), Variant(u32), VariantField(u32, u32), Type }

/// The diagnostic of one error of step 2: each place gets its file and the span that the HIR of that file gives it.
/// For a code whose template holds `<line>` (in 0.1 only `duplicate-name`, CN2001), it also replaces the hole `<line>`,
/// which step 2 leaves in the message, with the line of the start of the span of the first label, from 1, by the line
/// index `FileHir::lines` of the file of that label (`language/diagnostics.md`, section 5.2, rule 4). A message without
/// the hole stays as it is. The code decides, not the text: another message can hold the text `<line>` inside a type,
/// such as `Box<line>` for a type parameter named `line`.
pub fn sig_diagnostic<'a>(error: &SigError, hir_of: impl Fn(FileId) -> &'a FileHir) -> Diagnostic { todo!() }

/// `Error`: a name that step 2 cannot follow to a declaration because its import or a re-export has an error,
/// and the alias of `import * as m` of a `Missing`, `LeavesSource` or `Ambiguous` import. It stands for a value
/// and for a type. A use has `{error}` (`Ty::Error` in a signature) and reports nothing
/// (`language/types-and-checking.md`, sections 2.2 and 3.5, rule 10).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Binding { Def(DefId), Module(FileId), Foreign { target: Target, spec: Box<str>, name: Box<str> }, Error }

/// `owner`: the `impl` that holds a function or a constant.
#[derive(Clone, PartialEq, Debug)]
pub struct DefSig { pub name: Box<str>, pub vis: Vis, pub cfg: CfgSet, pub caps: Capabilities, pub owner: Option<DefId>, pub kind: DefKind }

#[derive(Clone, PartialEq, Debug)]
pub enum DefKind {
    /// The type parameters of a member of an `impl` are those of the `impl`, then its own: `Ty::Param` counts them in that order.
    Fn { type_params: Vec<TypeParamTy>, receiver: Option<Written>, params: Vec<ParamTy>, result: Ty, is_async: bool, intrinsic: Option<Box<str>>, marks: Marks },
    Record { type_params: Vec<TypeParamTy>, fields: Vec<FieldTy> },
    Enum { type_params: Vec<TypeParamTy>, raw: Option<Ty>, variants: Vec<VariantTy> },
    Alias { type_params: Vec<TypeParamTy>, ty: Ty },
    /// `target`: the type whose members the `impl` declares, with its type parameters as `Ty::Param`;
    /// `None` for a name space (`language/prelude-and-std.md`, section 2.2, point 5).
    Impl { target: Option<Ty>, type_params: Vec<TypeParamTy> },
    /// `ty`: the type of the name. `None`: a private binding with no written type; step 3 infers it.
    /// `first`: the first name of the binding, from `BindingText::first`. A use of the name calls the initializer
    /// with the key of `first`, and `Facts::constants` names the binding by `first` (CD-architecture-58).
    Const { ty: Option<Ty>, first: DefId },
    Let { ty: Option<Ty>, first: DefId },
    ExternFn { params: Vec<ParamTy>, result: Ty, is_async: bool, inline: Vec<Target> },
    ExternType { entries: Vec<(Target, Box<str>)> },
}

/// `no_optional`: the parameter is in the set `Q` of its declaration, so it cannot be bound to an optional type
/// (TYP4; `language/types-and-checking.md`, section 10.4). A type parameter can be bound to an optional type
/// when `no_optional` is false and `bounds` holds neither `Hashable` nor `Comparable` (TYP4). Step 3 reads both
/// for the errors of `language/types-and-checking.md`, sections 4.6, 5.3, 6.6, 7.4, 9.1 and 10.4.
#[derive(Clone, PartialEq, Debug)]
pub struct TypeParamTy { pub name: Box<str>, pub bounds: Capabilities, pub no_optional: bool }
#[derive(Clone, PartialEq, Debug)]
pub struct ParamTy { pub name: Box<str>, pub ty: Ty, pub written: Written, pub has_default: bool, pub rest: bool, pub marks: Marks }
/// `indirect`: the field lies on a cycle of types held by value (VAL10, MOD8).
#[derive(Clone, PartialEq, Debug)]
pub struct FieldTy { pub name: Box<str>, pub ty: Ty, pub optional: bool, pub has_default: bool, pub indirect: bool }
#[derive(Clone, PartialEq, Debug)]
pub struct VariantTy { pub name: Box<str>, pub fields: Vec<FieldTy>, pub raw: Option<Lit> }

/// Step 2. Small and sequential: it sees all summaries at one time, so import cycles are legal (MOD8).
pub fn resolve(files: &[ResolveInput<'_>], configs: &Configs) -> Signatures { todo!() }
```

**Types as trees.** `Signatures` holds each type as a `Ty` tree that names declarations by `DefId`. Step 3 interns the types that it uses into the table of its own `FileTypes`. So no output of step 3 holds an index into `Signatures`, and a new run of step 2 leaves every check whose key is equal valid (section 12.3). (CD-architecture-20)

**The entry module** (MOD3). `Workspace::snapshot` sets `entry` on the candidate for the entry module of the root package: the file that `Package::main` names, else `main.cn`, else `main.canoa` of its source folder (section 12.2, point 3.1). Step 2 accepts that file, and sets `Signatures::entry` to it, when it declares a top-level function `main`: an entry of the kind `Fn` named `main` with no `owner`, of any visibility and under any condition. Without the key, a candidate with no `main` is an ordinary module, and the package is a library (MOD3). `lower` makes the item `Main` (`cn_main`) when `signatures.entry == Some(file)` (`ir.md`, section 10.2.11). A file that the key `"main"` names and that declares no `main` is the error `entry-without-main` (CN5104) of step P, which `Workspace::snapshot` reports (section 12.2, the checks of the key `"main"`), not of step 2: its primary span is the value of `"main"` in `canoa.json`, which no `SigPlace` can name (`../language/diagnostics.md`, section 7.12, rule 2). `Workspace::snapshot` makes that check in every new snapshot, before step 2 (section 12.2, the checks of the key `"main"`). Every client reads the entry module from `Signatures::entry` (`Snapshot::signatures`, `Built::signatures`), not from `Package::main`.

**Import targets** (`../language/types-and-checking.md`, section 3.5). Step 2 reports `module-not-found` (CN2201) for `Missing` and `import-leaves-source` (CN2202) for `LeavesSource`, at the import. An `Ambiguous` import gives no error at the import: two files that name one module are the error `same-module-name` (CN2200) whether an import names them or not (rule 9). Step 2 reports it one time for each file whose `twin` is set, at `SigPlace::File` of that `.cn` file, with a label at `SigPlace::File` of its twin. The path of the `.cn` file comes second in the byte order of the workspace paths (`.ca` before `.cn`), so the error stands where `../language/diagnostics.md`, section 2.3, rule 6 puts it. The names of a `Missing`, `LeavesSource` or `Ambiguous` import, and its alias, bind to `Binding::Error` (point 1 of the algorithm), so their uses report nothing. (CD-architecture-67)

**The algorithm.** `../language/types-and-checking.md` gives the rules; this is the order of work. `Workspace::snapshot` gives `files`: the ten declaration files in the order of their ids, then the source files sorted by workspace path (section 12.2). The declarations of each file stay in the order of `DeclIndex`. This order is the **input order**. (CD-architecture-64) No rule below uses the numbers of `FileId` as an order (section 15, rule 3).

1. **Scopes.** For each file, build the map of top-level names: its own declarations, then its imports through their `ImportTarget`s (`Module` gives the exported names of that file, `import * as m` gives a `Module` binding, `Foreign` gives `Foreign` bindings, and `Missing`, `LeavesSource` and `Ambiguous` give `Binding::Error` to each name and to the alias), then the declarations of the prelude files as the outermost scope. Follow re-exports; a cycle of re-exports is an error. A name that cannot be followed to a declaration binds to `Binding::Error`: its import or a re-export on the way meets `module-not-found`, `import-leaves-source`, `same-module-name`, `name-not-exported` or `reexport-cycle`. Only that import, that re-export or the file reports the mistake: an importer further on gets no `name-not-exported` for the name. A name with two declarations is legal only under the rule of one name in two branches (CD-types-3), or in a declaration file for two functions whose numbers of parameters differ (`../language/prelude-and-std.md`, section 2.2, point 7). An `impl` entry binds no name of its own: its name resolves to a record or an enum of its file (SYN12), and in a declaration file also to a built-in type or an opaque type; in a declaration file a name that no type declares makes the `impl` a name space, which the scope binds (`../language/prelude-and-std.md`, section 2.2, point 5).
2. **Configuration sets.** For each declaration, evaluate its condition with `Configs::eval` and apply the rules of `../language/types-and-checking.md`, section 2.4.
3. **Types.** Resolve every `TypeText` in the scope of its file. A name that is not found is the error `unknown-type`, and that part becomes `Ty::Error`. A name that binds to `Binding::Error`, and `m.T` whose alias `m` binds to it, become `Ty::Error` and report nothing. The type of a name of a binding with a pattern is the part of the written type at its `path`. Compute the set `Q` of each generic declaration and set `no_optional` (`../language/types-and-checking.md`, section 10.4).
4. **Aliases.** Expand each alias into its target, with the type arguments put in. Visit aliases in input order with three colours. A cycle of aliases is one error, on the alias of the cycle that comes first in input order, and every alias of the cycle becomes `Ty::Error` (MOD8).
5. **Indirect fields** (VAL10, MOD8). Build the graph "the type `A` holds the type `B` by value": an edge from a record or an enum to each named type in a field or a payload, through optionals, tuples and inline record types, but not through arrays, maps, sets, function types, `Task` and foreign types, which hold their parts by reference. A type argument of a generic record or enum is held by value when that declaration holds its type parameter by value (CD-types-71). Find the strongly connected components with an iterative Tarjan walk in input order. A field is indirect when its owner and the named type of the edge are in one component (a type that holds itself is a component). The mark depends on the graph only, not on the order of files.
6. **Capabilities** (TYP7). Start with every capability on every type. Remove a capability from a type when one of its parts lacks it, and repeat with a worklist until nothing changes. The result is the greatest fixpoint, so a recursive type keeps the capabilities that its parts allow.
7. **The checks of signatures.** Report the errors that need only declarations: names that collide (`../language/types-and-checking.md`, section 3.3), the export rule (section 3.6), the native names and the reserved prefix (MOD5, ID3), the boundary rules of `public` and `extern` signatures (FFI9), and the project rules: the unique names of host-form `extern fn`s and the unique names of tests, from `Summary::tests` (`../language/types-and-checking.md`, section 13.2, point 7). Each error goes into `Signatures::errors` with its places.

Points 1 to 7 are linear in the size of the summaries and the number of imports: Tarjan's walk is linear, and in point 6 each type loses each of its capabilities at most one time.

**The spans of the errors of step 2.** A summary has no span, so step 2 names the place of each error with a `SigPlace` (CD-types-1). When `Snapshot::build` reports a file, it turns each error whose place `at` is in that file into a diagnostic with `sig_diagnostic` and the current HIR of each file that a place names (section 12.4). An edit that shifts a declaration in its text, such as a new line above it, keeps the summary and `Signatures` equal, and the span still follows the declaration. The line that `sig_diagnostic` writes into the hole `<line>` follows it the same way. (CD-architecture-59)

## 9. Step 3: the check

```rust
// ----- Step 3: the check of one file -----

/// Interned in the table of one `FileTypes`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TypeData {
    Error, Never, Void, Bool, Int, Float, Fixed(Fixed), Char, String,
    Optional(TypeId), Array(TypeId), Map(TypeId, TypeId), Set(TypeId),
    Tuple(Box<[TypeId]>), Shape(Box<[(Box<str>, TypeId)]>),
    Named(DefId, Box<[TypeId]>),
    Fn { params: Box<[TypeId]>, result: TypeId, is_async: bool },
    Param(u32),
    Foreign,
}

/// Total: every expression, pattern and local has a type; `Error` when it has none.
pub struct FileTypes {
    pub types: IdVec<TypeId, TypeData>,
    pub items: IdVec<ItemId, TypeId>,
    pub bodies: IdVec<BodyId, BodyTypes>,
    pub local_facts: Arc<LocalFacts>,
    pub diagnostics: Vec<Diagnostic>,
}

pub struct BodyTypes {
    pub exprs: IdVec<ExprId, TypeId>,
    pub pats: IdVec<PatId, TypeId>,
    pub locals: IdVec<LocalId, TypeId>,
    /// What each name, member, variant and call resolves to.
    pub res: IdVec<ExprId, Option<Res>>,
    pub cfg: Cfg,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Res { Local(LocalId), Def(DefId), Field(DefId, u32), Variant(DefId, u32), Module(FileId), Foreign }

/// The control-flow graph of one body (TOOL2, step 3). `language/values-and-ownership.md` defines the events.
pub struct Cfg { pub blocks: IdVec<BlockId, CfgBlock>, pub entry: BlockId }
pub struct CfgBlock { pub events: Vec<Event>, pub succ: Vec<BlockId> }
pub struct Event { pub expr: ExprId, pub kind: EventKind }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventKind { Read, Write, Borrow, Call, Await, End(LocalId) }

/// Step 3. Reads the HIR of its own file and the signatures; never another body, never a fact (G11).
pub fn check(file: FileId, hir: &FileHir, signatures: &Signatures, configs: &Configs) -> FileTypes { todo!() }

/// The type that the place of each expression expects; `None` where it expects none. Only the editor asks for them
/// (`toolchain/editors-and-lsp.md`, section 3.3), so `check` does not return them.
/// `patterns` has the type that each pattern tests, and `present` the optional locals that are not `null` at `place`.
pub struct ExpectedTypes {
    pub types: IdVec<TypeId, TypeData>,
    pub bodies: IdVec<BodyId, IdVec<ExprId, Option<TypeId>>>,
    pub patterns: IdVec<BodyId, IdVec<PatId, TypeId>>,
    pub present: Vec<(BodyId, LocalId)>,
}
pub fn expected_types(file: FileId, hir: &FileHir, signatures: &Signatures, configs: &Configs, place: Span) -> ExpectedTypes { todo!() }

/// What one file says about each of its bodies before any other body is known (MOD7).
/// `language/values-and-ownership.md`, section 7.2, defines each part.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct LocalFacts { pub fns: Vec<FnLocalFacts> }

/// The body that facts describe: a declaration (a `fn`, a function of an `impl`, the initializer
/// of a top-level binding); the default value of parameter `i` (in `params`, from 0) of a function,
/// or of field `i` of a record; or the `test` block with this index among the tests of its file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum FnKey { Def(DefId), Default(DefId, u32), Test(FileId, u32) }

#[derive(Clone, PartialEq, Debug)]
pub struct FnLocalFacts {
    pub key: FnKey,
    /// The conditions of the body as one graph of gates, so that equal parts are shared.
    /// A gate names only gates before it.
    pub gates: IdVec<GateId, Gate>,
    /// One entry for each parameter, in order.
    pub params: Vec<ParamLocal>,
    /// Each top-level `let` that the body reads or writes by name, with the span of the first node that names it.
    pub reads: Vec<(DefId, Span)>,
    pub writes: Vec<(DefId, Span)>,
    pub const_reads: Vec<DefId>,
    /// The edges of the call graph, in source order, each with the span of its first call: each declared function
    /// that the body calls, and the body of each hidden call of VAL8: the initializer of each top-level binding that
    /// the body uses, and the default of each argument or field that a call or a record literal of the body leaves out.
    pub calls: Vec<(FnKey, Span)>,
    /// The pairs (function, top-level `let`) whose chain of witnesses W1 can print: for each `&` argument, `&self`
    /// receiver or `for (&x of P)` loop whose root is a top-level `let`, the functions of points 1 to 4 of
    /// `language/values-and-ownership.md`, section 10.1, each with that `let`. A hidden call counts as a call there,
    /// so the function is a `FnKey`: `FnKey::Def` for a declared function or the initializer of a top-level binding,
    /// and `FnKey::Default` for a default, which no `DefId` names.
    pub w1_pairs: Vec<(FnKey, DefId)>,
    /// The condition `unknownLocal`.
    pub unknown: GateId,
    pub spawns: bool,
    /// The condition `copy(T)` for each type parameter `T` (TYP13).
    pub copies: Vec<GateId>,
    /// The body is a top-level initializer that is a constant initializer (`language/execution.md`, section 4.1;
    /// `language/types-and-checking.md`, section 16, point 4). It runs no code (VAL8), so `unknown` is a `False`
    /// gate, `gates` holds only that gate, and every other list is empty (CD-architecture-65).
    pub constant: bool,
    /// The body is a `public fn`: its modes and function parameters are declared (C-2), so the solver keeps
    /// its `Owned` atoms false and its `Kept` atoms true, and its `NeedsCopy` atoms are true (TYP13).
    pub public: bool,
    /// The body has an error (MOD7): an error of steps 1 to 3 has its primary span inside its declaration, or an
    /// expression, a pattern or a local of it has the type `Error`. The solver gives it the conservative facts, and
    /// it reaches an error.
    pub conservative: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum ParamLocal {
    /// A data parameter that is not `&`: the conditions `every(i)` and `some(i)`.
    Data { every: GateId, some: GateId },
    /// A parameter of function type: the condition `kept(k)`, and whether the body calls it.
    Function { kept: GateId, called: bool },
    /// A `&` parameter: no condition (VAL6).
    Mut,
}

/// Monotone: there is no negation, so the least fixpoint exists (MOD7).
#[derive(Clone, PartialEq, Debug)]
pub enum Gate { False, True, Atom(Atom), All(Vec<GateId>), Any(Vec<GateId>) }

/// A fact of a declared function, which the solver reads. `Unknown` can also name the body of a hidden call.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Atom { Owned(DefId, u32), Kept(DefId, u32), Unknown(FnKey), NeedsCopy(DefId, u32) }
```

The outputs of step 3:

1. **Types.** A table of interned `TypeData`, local to the file, and for each expression, pattern, local and item its `TypeId`. A type of another file enters the table as `Named(DefId, args)`. The check is total: every expression has a type, `Error` when it has none (`../language/types-and-checking.md`, section 2.2).
2. **Name resolution.** For each name, member, variant and call, a `Res`. The editor finds definitions through it (TOOL7).
3. **Control-flow graphs.** One `Cfg` for each body: blocks of events, with their successors. Step 3 decides X1 to X6 (VAL13), the no-cycle rule (VAL7) and the dead-change error (VAL9) on the graph; step 5 reuses it (TOOL2). The events and the rules are in `../language/values-and-ownership.md`.
4. **Diagnostics.** Every error of the names, the types, the values and the ownership of the file, in the order of their primary spans (`../language/types-and-checking.md`, section 2.3).
5. **Local facts.** One `FnLocalFacts` for each `fn`, each function of an `impl`, each `test` block, each top-level initializer and each default value of a parameter or a field of the file, with the conditions that step 4 solves, as one graph of gates for each body (`../language/values-and-ownership.md`, section 7.2; `../language/types-and-checking.md`, section 16). A `test` block has no `DefId`, so its key is `FnKey::Test`. A default value has no `DefId` either: its key is `FnKey::Default`, with the `DefId` of its function or record and the position of its parameter or field. The three hidden calls of VAL8 are edges in `calls` too (MOD7): a use of a top-level binding calls its initializer, whose key is `FnKey::Def(first)` with `first` from the `DefSig` of the name (section 8; CD-architecture-58), and a call or a record literal that leaves out a default calls the body of that default. A constant initializer runs no code (VAL8): its entry has `constant: true` and is empty otherwise. So the edge of a use leads to empty facts, not to the conservative facts of a key with no entry (CD-architecture-21). A lambda has no entry of its own: the effects of a lambda written at a call are added to the body that holds it (MOD7). A body with an error has `conservative: true` (MOD7). Step 3 sets `conservative` by MOD7 from `FileHir::syntax_errors`, `FileHir::diagnostics`, the errors of `Signatures::errors` whose place `at` is a part of the declaration, its own errors, and the types of the body (point 1). The fallback of a panic of step 3 gives every body `conservative: true` (section 16). A call of an `extern fn` or of a prelude or `std` function gets the facts that its declaration fixes as constants in the conditions: step 3 reads the marks and the declarations in the signatures (`../language/values-and-ownership.md`, sections 7.3 and 7.7). So the declaration files have no local facts, and step 4 reads no signature. (CD-architecture-63)

Step 3 reads `hir`, `signatures` and `configs` only. It reads no other HIR, no `FileTypes` of another file and no fact (G11). The errors of step 2 for the file are not copied into `FileTypes`; the snapshot adds them when it reports the file (section 3.4, CD-architecture-59).

## 10. Step 4: the facts

```rust
// ----- Step 4: the facts of the build unit -----

/// The closed list of MOD7 for one function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FnFacts {
    pub params: Box<[ParamFacts]>,
    pub reads: StateSet,
    pub writes: StateSet,
    pub const_reads: StateSet,
    pub unknown: bool,
    pub spawns: bool,
    /// The body lies on a cycle of the call graph (MOD7).
    pub recursive: bool,
    /// Bit `i`: type parameter `i` needs the copy function.
    pub copies: u64,
}

/// `only_called` is the fact "only called" of a parameter of function type: the atom `Kept` is false (VAL7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParamFacts { pub stored: Stored, pub only_called: bool }

/// The mode of a parameter (VAL5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Stored { NoPath, SomePaths, EveryPath }

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StateSet { Some(Box<[DefId]>), All }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FactsMode { Inferred, Conservative }

/// `witnesses`, `constants` and `reach_error` are no facts of MOD7, so they stay outside `FnFacts`. W1 prints the
/// witnesses (CD-ownership-14). `constants` holds each top-level binding whose initializer has `constant: true`
/// (CD-architecture-65). `reach_error` holds each body that reaches an error (MOD7).
pub struct Facts {
    pub fns: FxHashMap<FnKey, FnFacts>,
    pub witnesses: FxHashMap<(FnKey, DefId), Witness>,
    pub constants: FxHashSet<DefId>,
    pub reach_error: FxHashSet<FnKey>,
}

/// Why a top-level `let` is in the reads or writes of a body: the body names it at `span`, or the body calls
/// `callee`, which has it, at `span` (a hidden call too). `span` is in `file`, the file of the body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Witness { pub file: FileId, pub span: Span, pub callee: Option<FnKey> }

/// The facts that one file reads: its own bodies and the bodies that they call, hidden calls included,
/// sorted by `FnKey`; the chain of witnesses of each pair (function as a `FnKey`, top-level `let`)
/// of its `w1_pairs`, sorted by the pair; the bindings of `Facts::constants` whose initializers
/// its bodies call, sorted (CD-architecture-65); and the keys of its own bodies that reach an error, sorted (MOD7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FactsView {
    pub fns: Vec<(FnKey, FnFacts)>,
    pub chains: Vec<((FnKey, DefId), Vec<Witness>)>,
    pub constants: Vec<DefId>,
    pub reach_error: Vec<FnKey>,
}

impl Facts {
    /// The facts of `key`; the conservative facts when `key` has no entry.
    pub fn get(&self, key: FnKey) -> FnFacts { todo!() }
    pub fn view(&self, local: &LocalFacts) -> FactsView { todo!() }
}

/// Step 4. Over the strongly connected components of the call graph, callees first, to the least fixpoint.
pub fn solve_facts(files: &[(FileId, &LocalFacts)], mode: FactsMode) -> Facts { todo!() }

/// The stage after step 4: the warnings of one file that read facts (`language/execution.md`, section 4.5).
pub fn fact_warnings(file: FileId, hir: &FileHir, types: &FileTypes, facts: &Facts) -> Vec<Diagnostic> { todo!() }

/// The ten declaration files of `language/prelude-and-std.md`, section 2.1: (path, text), in the order of their file ids.
pub fn declaration_files() -> &'static [(&'static str, &'static str); 10] { todo!() }
```

`FnFacts` holds the closed list of MOD7: the mode of each parameter (VAL5), "only called" for a parameter of function type (VAL7), the effects on top-level `let`s and the reads of `const`s that are not native constants (VAL8, ASY3), `unknown`, `spawns`, `recursive`, and the type parameters that need the copy function (TYP13). Nothing else is a fact.

**The algorithm of `solve_facts`.** `../language/values-and-ownership.md` gives the solver in full (MOD7). Its outline:

1. **The graph.** One node for each `FnLocalFacts` of the build unit, in input order: `files` as `Snapshot::build` gives them, sorted by workspace path (section 12.4), and the bodies of a file in source order. An edge from each body to each key in its `calls`: the declared functions that it calls, and the initializers and defaults of its hidden calls (VAL8; `../language/values-and-ownership.md`, section 7.4, step 1).
2. **Components.** Find the strongly connected components with an iterative Tarjan walk in input order. The walk gives the components callees first. Inside a component the members are ordered by their position in the source: module path, then offset (CD-ownership-13).
3. **Each component, in that order.** Solve the atoms of its members by propagation over the gates, then `unknown`, then the sets of effects (`../language/values-and-ownership.md`, section 7.4, step 3). An atom of an earlier component already has its value. The facts that a declaration fixes come in the local facts: `public` for a `public fn`, and constants in the conditions for a call of an `extern fn` or of a prelude or `std` function (section 9; `../language/values-and-ownership.md`, section 7.3).
4. **Conservative bodies.** A body with `conservative: true` takes the conservative facts (MOD7). Step 4 also fills `Facts::reach_error`, component by component in the order of point 2: a component reaches an error when a member has `conservative: true` or a callee outside it is in the set, and then every member is in it (MOD7). This does not depend on the facts mode.
5. **The test mode.** In the mode `FactsMode::Conservative` every body takes the conservative facts. This is the test mode `--facts=conservative` (TEST1, G11).

The least fixpoint does not depend on the input order; the order only makes the work the same in every run. The step is linear in the size of the local facts: Tarjan's walk is linear, and the propagation visits each gate and each input of a gate one time (`../language/values-and-ownership.md`, section 7.6). E7 measured 3.3 ms for 20,000 functions with 100,000 calls with the component order (MOD7). The budget is 10 ms (TEST4).

`Facts::get` gives the conservative facts for a key with no entry. (CD-architecture-21)

**The view of one file.** `Facts::view` takes the local facts of one file and returns the facts of its own bodies and of every body that they call, through a hidden call too, sorted by `FnKey`. This order is only for lookup; it reaches no output. Step 5 of the file reads facts only through this view. So the view is the input (c) of MOD6, and it is part of the key of the IR (section 12.3). The view also holds the keys of the file's own bodies that are in `Facts::reach_error`, sorted, and it holds no chain for a pair whose function is in that set: W1 and W2 are not given in a body that reaches an error, and W1 reads no facts of a function whose body reaches an error (MOD7).

**Witnesses.** Step 4 records one witness for each top-level `let` in the reads or writes of each body, by the rule of `../language/values-and-ownership.md`, section 7.4, step 3.4 (CD-ownership-14): the first node of the body that names it; else the first call, in source order, whose callee is outside the component of the body and has it in its sets; else the first call, in source order, to a member of the component at a lower level of the breadth-first walk of that rule. The view of a file also holds a chain for each pair `(h, x)` of its `w1_pairs` where `x` is in the reads or writes of `h` and `h` is not in `Facts::reach_error`. The chain starts at the witness of `x` in `h` and follows `callee` to the witness of `x` in that callee, up to a witness that names `x`. Each call that the chain follows goes out of the component or to a lower level inside it, so a chain holds no body twice and ends at a witness that names `x`. W1 of step 5 gives the chain as labels, one for each witness with its file and span, because step 5 knows the lines of its own file only; the client prints the line of each label (`../language/values-and-ownership.md`, section 10.1, shows the text). Only a chain that W1 can print enters the view, so an edit that moves a witness lowers again only the files that can print it. (CD-architecture-60)

**Constant initializers.** `Facts::constants` holds each top-level binding whose initializer is a constant initializer (`../language/execution.md`, section 4.1): the local facts of that initializer have `constant: true`. The set is no fact of MOD7, so it stays outside `FnFacts`, as `witnesses` does. When the solver makes the sets of a component, the Swift `const` reads keep only the `const`s that are not in the set (`../language/values-and-ownership.md`, section 7.4, step 3.3; ASY3). The view of a file holds the bindings of the set whose initializers its bodies call: each use of a top-level binding is a hidden call of its initializer (VAL8). Lowering reads them for the mark `constant` of a binding of another module (`ir.md`, section 4.2, rule 6). For a binding of its own file, lowering reads the mark in the local facts of `FileTypes`. A binding with a pattern has one initializer, with the key of its first name (CD-architecture-58). So the set, `const_reads` and the hidden call of a use name such a binding by its first name. Step 3 and lowering find that name in `first` of the `DefSig` of the used name, also for a binding of another file. So a use of `high` of `const [low, high] = bounds()` calls the initializer with the key of `low`, and lowering finds the mark `constant` of the binding under `low`. (CD-architecture-65)

**The warnings that read facts.** `fact_warnings` gives the warning of VAL8 for a top-level initializer with an effect or a read of a top-level `let` (`../language/execution.md`, section 4.5). It reads the text of the initializer, the same text as the `spawn` error of VAL8. For each call in that text, hidden calls included (VAL8), it reads these facts of the callee: the top-level `let`s that it may read and write, `spawns` and `unknown` (MOD7). It gives no warning for an initializer in `Facts::reach_error` (MOD7). It reads no fact "only called", and no body of a lambda value. It runs in stage A, in the language server at tier 2, and in `canoa build`. It gives no error (G11).

## 11. Steps 5 to 7: lowering, printing and project files

This section gives the contracts. `ir.md` gives the IR, the intrinsics, the capability table, `legalize` and the printers in full.

### 11.1 The lowering configuration and the branch list

```rust
// crates/canoa_lower/src/lib.rs (the contract)
use canoa_base::{CfgExpr, FileId, Platform, Target};
use canoa_check::{Facts, FactsView, FileHir, FileTypes, Signatures};
use canoa_ir::{FileIr, LowerOptions};

/// What lowering resolves (TOOL2, step 5): on Swift and Rust only the target.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LowerConfig { pub target: Target, pub platform: Option<Platform>, pub debug: Option<bool> }

/// The choice for one `#if` under one `LowerConfig`. `Native` holds what is left for the native build.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Branch { First, Second, Native(CfgExpr) }

/// One entry for each import, item and statement under `#if`, in source order (`language/interop.md`, section 7.2).
pub fn branches(hir: &FileHir, config: &LowerConfig) -> Vec<Branch> { todo!() }
```

1. `Goal::Emit` and the build mode give the lowering configuration: on TypeScript the target, the platform and `debug`; on Kotlin the target, the platform of `canoa.json` and `debug`; on Swift and Rust the target only (TOOL2, FFI4).
2. `branches` evaluates each condition in two parts (`../language/interop.md`, section 7.2): it replaces the names that Canoa resolves with `true` or `false` and simplifies. `true` gives `First`, `false` gives `Second`, and a condition that is left gives `Native` with what is left. `Native` occurs only on Swift and Rust.
3. **One IR for equal branch lists.** Step 5 runs one time for each different lowering key, and the lowering key holds the branch list (section 12.3). A file with no `#if` has an empty branch list, so all targets share one IR (TOOL2). (CD-architecture-22)

A sample:

```canoa
export fn greeting(): string {
  #if (swift && ios) {
    return "hello from iOS"
  } #else {
    return "hello"
  }
}
```

| Lowering configuration | Branch list | IR |
| --- | --- | --- |
| `ts`, `browser`, `debug` | `[Second]` | the first |
| `ts`, `node`, release | `[Second]` | the first |
| `kotlin`, `jvm`, `debug` | `[Second]` | the first |
| `rust` | `[Second]`: `swift` is false on Rust | the first |
| `swift` | `[Native(ios)]` | the second |

### 11.2 Step 5: `lower`

```rust
/// Step 5: HIR, types, control-flow graphs and facts to IR with ownership. Sugar is rewritten here.
/// The facts come only through `facts`, so the result depends on nothing outside its key.
pub fn lower(file: FileId, module: &str, hir: &FileHir, types: &FileTypes, signatures: &Signatures,
    facts: &FactsView, branches: &[Branch], options: &LowerOptions) -> FileIr { todo!() }

/// Which declarations `lower_api` takes.
pub enum ApiDecls {
    /// Every `public` declaration of the module: the recorded API (MOD2).
    Public,
    /// The one declaration with this index when it is `public` or `extern`, else none: the hover (section 11.5).
    One(DeclIndex),
}

/// The declarations of the recorded API with their native signatures, no body.
pub fn lower_api(file: FileId, module: &str, signatures: &Signatures, facts: &Facts, decls: ApiDecls) -> FileIr { todo!() }
```

`LowerOptions` (`toolchain/ir.md`, section 3.3) holds one switch for each rule that exists only for speed: on is the speed form, off is the plain form (ROAD, rule 4). `FileIr` (`toolchain/ir.md`, section 4.2) records the switches, so a printer follows them without an option of its own.

The contract of `lower`:

1. **Input.** The HIR and the types of one file, the signatures, the facts of the view, the branch list, the options. Nothing else.
2. **Sugar.** Every form of sugar becomes the core forms of the IR. The parser and the HIR keep sugar (TOOL2, TOOL13).
3. **Order of evaluation.** The IR states the order of VAL12 in its structure, so no printer decides an order (TGT7).
4. **`#if`.** The branch list picks the branches. A `Native` entry becomes one `native_if(cond, a, b)` node, and each branch is lowered alone (TOOL2, FFI4). In a block, a branch that declares a name in its own scope becomes one `Scope` statement, also inside a branch of `native_if` (FFI4, SYN13). A statement that no path reaches under the branch list is not lowered (`ir.md`, section 3.2).
5. **Derived functions.** Equality, order, text and copy of each type are IR items with bodies, emitted with the type in the module that declares it, used or not (TOOL2, C-13). On TypeScript and Kotlin a JSON codec is a private function of the module that uses it. On Rust and Swift the codec of a type is its impl of the runtime trait (Rust) or its conformance to the runtime protocol (Swift), which cannot be private to a module. So on these two targets the codec of a named `Json` type is emitted with the type in the module that declares it, used or not. There the runtime holds the codecs of optionals, arrays, maps, sets and tuples, and the project file of PRJ7 holds those of the shape types that need one (TOOL2; section 11.4). No derived hash in 0.1 (TYP5). On TypeScript, `legalize` removes a private derived function that its module does not use (TOOL2; `ir.md`, section 11.1, row 22).
6. **The ownership pass** runs after lowering proper, on the control-flow graphs of step 3. The derived items, the interval analysis and the final numbers of temporaries and labels follow it (`toolchain/ir.md`, section 10.1). Lowering writes `Copy` at each store; the pass replaces `Copy` by `Move` or `Alias` where the facts and the graph allow (VAL3). With `ownership: false` the pass does not run, and every store keeps its `Copy` with the reason `Unproved` (TEST1; `toolchain/ir.md`, section 3.3). `lower` returns only finished IR: with the pass, or in this plain form.
7. **Marks.** The IR gets every mark of TGT7: moves, aliases and copies with reasons, `consumed`, `frozen`, cells, views, chain nodes, the check bits of NUM1, the append positions of STR4, indirect fields, the Swift isolation of ASY3.
8. **Names.** Temporaries and labels are numbered per function, and made functions such as `cn_show_3` per file, in source order (TOOL12). A native name is a function of the module path, the Canoa name and the visibility (MOD5).
9. **No error.** `lower` gives no error (G6). It records W1 and W2 of VAL13 and the lints and hints of VAL9 in `FileIr::warnings`, and in `FileIr::copies` each copy with a reason other than `Unproved` (`toolchain/ir.md`, section 6.2, point 7). A test asserts that `FileIr::warnings` holds no error.

### 11.3 Step 6: `legalize` and the printers

```rust
/// One row of the capability table of TGT7: data, not code. `toolchain/ir.md`, section 11, gives the fields and the four rows.
pub struct Caps { /* one field for each line of the table */ }

/// The row of a target: a static value.
pub fn caps(target: Target) -> &'static Caps { todo!() }

/// Step 6, the first part: rewrites exactly the forms that the row cannot print. Temporaries are numbered per function.
pub fn legalize(ir: &FileIr, caps: &Caps) -> FileIr { todo!() }
```

```rust
// crates/canoa_ir/src/lib.rs (the contract; `toolchain/ir.md` gives `FileIr`, `LowerOptions` and the node types)
use canoa_base::Platform;

/// One bit for each part of the runtime that a module uses (TGT6). The printer sets the bits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RuntimeNeeds(pub u128);

/// The result of printing one module for one target. No diagnostics: a printer cannot fail.
pub struct Output { pub files: Vec<OutputFile>, pub meta: ModuleMeta }

/// What step 7 needs from one module.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModuleMeta {
    pub module: Box<str>,
    /// The workspace path of the source file.
    pub source: Box<str>,
    pub needs: RuntimeNeeds,
    /// The field names of each inline record type that the module uses, in the order written (PRJ7).
    pub shapes: Vec<Box<[Box<str>]>>,
    /// Rust and Swift only: the field names of each inline record type that needs a JSON codec
    /// (`toolchain/ir.md`, section 12.3); empty for the other targets.
    pub json_shapes: Vec<Box<[Box<str>]>>,
    pub has_main: bool,
    /// The tests in source order (MOD4).
    pub tests: Vec<TestMeta>,
    /// A copy of `FileIr::spawns`: the module holds a `spawn` in its code for the target (ASY6).
    pub spawns: bool,
    /// The module holds a `native_if`; Rust puts `#[allow(unused_mut, unused_imports)]` of TGT3 on its `mod`.
    pub native_if: bool,
    /// TypeScript only: the declaration form of the module for the mirror of FFI8; empty for the other targets.
    pub mirror: Box<str>,
    /// Kotlin only: `LowerOptions::primitive_lists` of the module (`targets/kotlin.md`, section 12.1, rule 6).
    pub primitive_lists: bool,
}

/// One test of a module, for the entry of the tests (MOD4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TestMeta {
    pub name: Box<str>,
    /// The line of the keyword `test`, from 1.
    pub line: u32,
    /// The body holds an `await` (MOD4).
    pub is_async: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct EmitOptions {
    /// The name space of a conformance case (TEST1): a module, a package, a folder or a prefix.
    /// Step 7 writes every runtime part outside this name space, including native dependencies,
    /// with the text of a test build (`testing.md`, section 6.3).
    pub namespace: Option<Box<str>>,
    pub tests: bool,
    /// With `tests`: the tests of the entry file, by module source and name; `None` gives all.
    pub chosen_tests: Option<ChosenTests>,
    /// TypeScript served from memory, by the Vite plugin or by the Bun loader `canoa/bun`: imports and
    /// re-exports keep the id `./util.cn`; else they name the file `./util.cn.ts` (TGT2).
    pub vite: bool,
    /// TypeScript in the check folder of stage B: the paths and the relative imports follow its layout
    /// (`language/interop.md`, section 12.2, rules 1 and 5).
    pub check_layout: bool,
    /// Prints also the private items that nothing uses (`editors-and-lsp.md`, section 4.4).
    pub unused_items: bool,
    /// The build mode. Only the Kotlin printer reads it, for the debug check of FFI10 (TOOL2).
    pub debug: bool,
    /// The platform of `Goal::Emit` on TypeScript and Kotlin; `None` on Swift and Rust. Step 7 reads it for
    /// `CN_ANDROID` of Kotlin (`targets/kotlin.md`, section 12.1, rule 4) and `cn_server` of TypeScript (CD-ts-39).
    pub platform: Option<Platform>,
    /// `TargetConfig::native`: the Swift module or the Kotlin base package; `None` for `ts` and `rust`.
    pub native: Option<Box<str>>,
    /// The emit of the entry module of a program on Rust, Swift and Kotlin: the program uses async (ASY6).
    /// False in every other emit.
    pub uses_async: bool,
}
```

`EmitOptions::debug` is the build mode. `build` sets it from `BuildOptions::debug` for the Kotlin target and to false for the other targets, so only Kotlin outputs split by build mode (TOOL2, TOOL5). The Kotlin printer reads it for the debug check of FFI10. The output key of section 12.3 holds it through `EmitOptions`. The lowering key does not hold the build mode: lowering reads the build mode only to choose branches, and the branch list is in the key (TOOL2). In the same way, `build` sets `platform` from `Goal::Emit` and `native` from the `TargetConfig` of the target. `platform` stays `None` on Swift and Rust, whose emitters do not read it, so their outputs do not split by platform (section 11.1, point 1). In the same way `build` sets `uses_async` (section 12.4, point 12). `build` sets the four fields itself, so a client leaves them at their default values.

`FileIr` and the node types are in `toolchain/ir.md`, section 4. The other crates read five fields of `FileIr`: `module`, the module path; `source`, the workspace path of the source file and the start of each of its lines, which the header line of PRJ6 and the position comments of TOOL11 use (section 14.2); `copies` (VAL9); `warnings` (step 5); and `legal_for`, the target that `legalize` prepared the IR for. `build` also reads `spawns`, and the `Main` item of the entry module (`MainFn::is_async`), for `EmitOptions::uses_async` (section 12.4, point 12). `emit` of a target takes only an IR whose `legal_for` is that target.

```rust
// crates/canoa_emit_rust/src/lib.rs; canoa_emit_ts, canoa_emit_swift and canoa_emit_kotlin have the same three functions
use canoa_ir::{EmitOptions, FileIr, ModuleMeta, Output, OutputFile};

/// Step 6, the second part: prints one legalized module. Cannot fail.
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output { todo!() }

/// Step 7: the project files of PRJ7 from the records of all modules. The runtime text is embedded with `include_str!`.
pub fn project_files(modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> { todo!() }

/// The lines of the recorded API (MOD2) for the declarations of `lower_api`, after `legalize` (section 11.5).
pub fn print_api(api: &FileIr) -> String { todo!() }
```

The contract of step 6:

1. **`legalize`** takes the IR and the row of the target, and rewrites exactly the forms that the row cannot print. Its temporaries are numbered per function. A test asserts that no form outside the row is left (TGT7, TEST2).
2. **A printer** takes legalized IR and returns text, a span map and a module record. It derives no type, no ownership, no order, no check and no name: lowering and `legalize` decide every made name and number the ones that carry a number (TGT7, TOOL12). It has no rewriting code and cannot fail (TGT7). It matches `Intrinsic` with no `_` arm (STD2).
3. **The code writer.** Every printer writes through `CodeWriter` (section 14), so every output file has a span map (TOOL11).
4. **The header.** Every output file starts with the header line of PRJ6, with the workspace path of `FileIr::source`.
5. **One module, one record.** A printer looks at one module only (PRJ7). What step 7 needs from it is in `ModuleMeta`.

### 11.4 Step 7: the project files

`project_files` of a target writes the files of PRJ7 from the module records of the modules that the build emits (every module, or the list of `Files::Some`, section 12.4), sorted by module path: the runtime with the parts that `needs` names (TGT6); with `EmitOptions::namespace` (TEST1), the runtime holds every part, also each part with a native dependency, with the text of a test build, outside the name space, and every other project file stands inside it, the module tree of Rust, the declarations of the inline record types of all `shapes`, on Rust and Swift the JSON codecs of the shape types that need one (TOOL2), and the entry of the tests (MOD4). It writes the declarations of all `shapes` into one file, `cn_rec.rs`, `cn_rec.swift` or `cn_rec.kt`, sorted by name (PRJ7). The recorded API is the one project file that comes from another input (section 11.5). A project file names `canoa.json` as its source path in the header line of PRJ6. (CD-architecture-23)

**The JSON codecs of the shape types** (TOOL2; lead decision L12). A shape type is an inline record type (PRJ7). On Rust and Swift the JSON codec of a type is its impl of the runtime trait (Rust) or its conformance to the runtime protocol (Swift). Such an impl cannot be private to a module (section 11.2, point 5). A shape type has no declaring module, so the project file of PRJ7 holds its codec, one time for the build unit. A shape type needs a codec when the legalized IR of a module holds a JSON writer or reader of it. On these two targets that writer or reader is `native`, so the printer does not print it (`ir.md`, section 8.4). The Rust and Swift printers list the field names of these shape types in `ModuleMeta::json_shapes` (`ir.md`, section 12.3, CD-ir-46). `project_files` writes one codec for each list of field names in the `json_shapes` of all modules. The codec is generic over the field types, as the declaration of the shape type is (TOOL2, PRJ7), so the field names alone give the codec. `project_files` writes it into `cn_rec.rs` or `cn_rec.swift`, right after the declaration of the shape type. On TypeScript and Kotlin a JSON codec is a private item of the module that uses it, so `json_shapes` is empty there. (CD-architecture-23)

**The Rust root file.** TGT3 asks for one root file that declares `pub mod canoa { ... }` with every module as an inline `mod`. Each inline `mod` holds one `include!` of the file of that module, which step 6 printed:

```rust
#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]
#[forbid(unsafe_code)]
pub mod canoa {
    pub mod cn_rt { include!("cn_rt.rs"); }
    pub mod cn_rec { include!("cn_rec.rs"); }
    pub mod todo { include!("todo.cn.rs"); }
    pub mod app { include!("app.cn.rs"); }
}
```

The root file carries the attributes of TGT3. An `include!` inside an included file finds its file relative to the file that holds the `include!`, so the tree works from `$OUT_DIR/canoa/` and from an output folder on disk (PRJ2). No `mod x;` line has to find a file (TGT3). rustc reports an error inside `todo.cn.rs` at its own line and column, so each module keeps its own span map. Step 7 needs only the module paths and the `native_if` marks: the inline `mod` of a module that holds a `native_if` carries `#[allow(unused_mut, unused_imports)]` (TGT3). The project files `cn_rt` and `cn_rec` stand beside the modules (TGT6, PRJ7), and the root file always holds both, so `cn_rec.rs` is written also when no module uses an inline record type. The form was built with rustc 1.100.1 for this chapter. (CD-architecture-24)

**The entry of the tests** (MOD4). It reads `ModuleMeta::tests` of each record: `TestMeta` gives the name, the line and `is_async` of each test. The test program uses async (ASY6) when a record of the list has `spawns` or a test with `is_async`.

**The declaration mirror of TypeScript** (FFI8). The TypeScript printer fills `ModuleMeta::mirror` with the declaration form of the module: every name that the module exports, with its explicit type, and no body (`../language/interop.md`, section 10.4). One more function of the TypeScript emitter makes the files:

```rust
// crates/canoa_emit_ts/src/lib.rs (the mirror of FFI8)

/// The mirror of the given modules, with paths relative to the tool folder `.canoa/`: one file for each module of the
/// build unit (`types/src/todos.d.cn.ts` for the module `src/todos.cn`, `types/cn_deps/shared/src/todo.d.cn.ts` for the
/// module `src/todo.cn` of the dependency `shared`), then `types/cn_rt.d.ts` and `tsconfig.json`.
pub fn mirror(modules: &[&canoa_ir::ModuleMeta]) -> Vec<canoa_ir::OutputFile> { todo!() }
```

1. `build` calls `mirror` with the records of all modules of the build unit, sorted by module path (`npm-and-vite.md`, section 8.3, CD-npm-33). A signature of a root module can name a type of a dependency module or of the runtime, and a root module can re-export a name of a dependency module (FFI8), so `tsc` needs their declarations too. A TypeScript file still imports only modules of its own package (`../language/interop.md`, section 10.4).
2. For a module of the root package whose workspace path is `<p>.<e>`, with the extension `e` (`cn` or `canoa`), the file is `types/<p>.d.<e>.ts`. For a module of the dependency package `<name>` whose path in that package is `<q>.<e>`, the file is `types/cn_deps/<name>/<q>.d.<e>.ts` (FFI8). The text of a module file is the header line of PRJ6 with the workspace path of the module, then `mirror`. `mirror` also returns `types/cn_rt.d.ts`, the declarations of the runtime (`npm-and-vite.md`, section 8.1). Each file has an empty span map.
3. `tsconfig.json` is the header line of PRJ6 with the source path `canoa.json`, then the fixed JSON text of `../language/interop.md`, section 10.4, point 3, which also sets `paths` for `virtual:canoa/runtime` (FFI8; `npm-and-vite.md`, section 8.4).
4. The files go to `Built::tool_files`. A client that keeps the mirror (section 3.3) writes the files under `types/` with a write plan for the folder `.canoa/types/` (section 12.7), so the mirror of a removed module goes away, and writes `tsconfig.json` only when its bytes differ. (CD-architecture-61)

### 11.5 The recorded API

The recorded API is the native signature of every `public` declaration of the build unit (MOD2). `../language/interop.md`, section 10.2, gives the format of the text and the rules of the comparison. One path makes the text, for stage A and for `canoa build` and `canoa sync`:

1. For each module that has a `public` declaration, in the byte order of the module path: `lower_api(file, module, signatures, facts, ApiDecls::Public)` gives IR declarations with signatures and no bodies. The facts that can change them are the Swift isolation of ASY3 (MOD2) and the mark `free` (FFI10).
2. `legalize(api, caps(target))` runs on the IR of `lower_api`, because the head of a function depends on marks that `legalize` sets (`ir.md`, section 12.7, CD-ir-33). Then `print_api` of the target prints the lines of the module, each head with the same function that prints the head in the module file. Only a printer knows the native syntax, so `print_api` is a function of each emitter (TOOL3, TGT7).
3. The text of the target is the first line of the format, then the lines of all modules, in that order.

Stage A compares the text that `lower_api`, `legalize` and `print_api` make with `.canoa/api/<target>.txt`. `canoa build` and `canoa sync` write it there. So stage A needs no lowering of bodies, and a recorded line is equal to the head in the generated file by construction. (CD-architecture-25)

**One declaration.** The hover of the language server shows the entry of one declaration (`../language/interop.md`, sections 9.3 and 10.2, rule 6; `editors-and-lsp.md`, section 3.4). `canoa_ide` does not depend on `canoa_lower` or the emitters (section 4.2), so `canoa_project` gives the path as a method of the snapshot:
```rust
impl Snapshot {
    /// The entry of `def` in the API of `target`, without `<kind> <name>: `: the native text, then its marks.
    /// `None` when `def` is neither `public` nor `extern`, is in a declaration file, has a false condition
    /// on `target`, is an `extern type` with no entry for `target`, or when the build unit has an error of steps 1 to 3.
    pub fn native_head(&self, def: DefId, target: Target) -> Option<String> { todo!() }
}
```

It runs step 4 as `build` does (section 12.4, point 5), with `FactsMode::Inferred`, the mode of `canoa build` and `canoa sync`. Then it runs `lower_api` with `ApiDecls::One(def.decl)`, `legalize(api, caps(target))` and `print_api` of the target, takes the entry line of the declaration, and drops its first `<kind> <name>: `. So the hover line of a `public` declaration is equal to the line that `canoa sync` writes for it. TOOL2 names this path next to `build`. (CD-architecture-69)

### 11.6 The JavaScript flavour

Vite and the Bun loader take JavaScript. TGT2 makes the JavaScript the TypeScript text with each byte of TypeScript-only syntax replaced by a space, except a line end, under the same source map. The TypeScript printer writes only erasable syntax (TGT2) and wraps every TypeScript-only range in `CodeWriter::type_text` (section 14.2). The TypeScript emitter has one more function:

```rust
// crates/canoa_emit_ts/src/lib.rs (the function that only the TypeScript emitter has)
use canoa_ir::OutputFile;

/// The JavaScript flavour (TGT2): the TypeScript text with each byte of TypeScript-only text replaced by a space,
/// except a line end. Line ends stay, so every byte keeps its offset and its line, and the span map of `ts` holds
/// for the result.
pub fn javascript(ts: &OutputFile) -> String {
    let mut bytes = ts.text.clone().into_bytes();
    for range in &ts.type_text {
        for byte in &mut bytes[range.start as usize..range.end as usize] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(bytes).expect("a type range holds whole characters")
}
```

So the span map of the TypeScript file is the span map of the JavaScript text. A column in UTF-16 code units can differ between the two texts when a type holds a character outside ASCII, so the Source Map v3 file of the JavaScript is computed from the JavaScript text and the span map. (CD-architecture-26)

## 12. The workspace

`canoa_project` holds the incremental engine: slots, memo cells, the workspace and its snapshots. It is pure: it receives texts and returns values. The host layer reads and writes the files.

### 12.1 Memo cells

```rust
// crates/canoa_project/src/lib.rs (the public API, and the private parts that this chapter fixes)
use canoa_base::{Configs, FxHashMap, Diagnostic, FileId, Platform, Target};
use canoa_check::{Facts, FactsMode, FactsView, FileHir, FileTypes, ImportTarget, LocalFacts, Signatures};
use canoa_ir::{EmitOptions, FileIr, LowerOptions, Output, OutputFile};
use canoa_lower::{Branch, LowerConfig};
use canoa_syntax::Parse;
use std::sync::{Arc, Mutex, PoisonError, atomic::AtomicU64};

/// One cached output of a step, with the value of the inputs that it was made from (TOOL1).
pub struct Memo<K, V> { cell: Mutex<Option<(K, Arc<V>)>> }

impl<K: PartialEq + Clone, V> Memo<K, V> {
    pub fn new() -> Self { Memo { cell: Mutex::new(None) } }
    /// Returns the cached value when its key equals `key`; else makes it, keeps it and returns it.
    /// The lock is held while `make` runs, so two threads never make the same value.
    pub fn get(&self, key: &K, make: impl FnOnce() -> V) -> Arc<V> {
        let mut cell = self.cell.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((cached, value)) = cell.as_ref() {
            if cached == key {
                return value.clone();
            }
        }
        let value = Arc::new(make());
        *cell = Some((key.clone(), value.clone()));
        value
    }
}

/// A `Memo` with up to `MEMO_SET_LEN` keys; a new key replaces the oldest.
pub struct MemoSet<K, V> { cells: Mutex<Vec<(K, Arc<V>)>> }

pub const MEMO_SET_LEN: usize = 8;

impl<K: PartialEq + Clone, V> MemoSet<K, V> {
    pub fn new() -> Self { MemoSet { cells: Mutex::new(Vec::new()) } }
    pub fn get(&self, key: &K, make: impl FnOnce() -> V) -> Arc<V> {
        let mut cells = self.cells.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, value)) = cells.iter().find(|(cached, _)| cached == key) {
            return value.clone();
        }
        let value = Arc::new(make());
        if cells.len() == MEMO_SET_LEN {
            cells.remove(0);
        }
        cells.push((key.clone(), value.clone()));
        value
    }
}
```

Rules:

1. A memo cell holds one value and the key it was made from. A read with an equal key returns the value; a read with another key makes the value again and replaces it. Keys are compared with `==`, never with a hash (TOOL1).
2. `make` runs while the cell is locked. A second thread that asks the same cell waits and then gets the value, so no value is made twice.
3. `make` never panics: it is a step call inside the catch of section 16. So no lock is ever poisoned; the code still takes a poisoned lock with `PoisonError::into_inner`.
4. A `MemoSet` keeps up to 8 values. A file has one IR for each different lowering key and one output for each target and key; 8 covers the four TypeScript configurations, the two Kotlin configurations, Swift and Rust. When a ninth key comes, the oldest value goes. The policy changes the time of a build, never its output. (CD-architecture-27)

### 12.2 Slots, the workspace and snapshots

```rust
/// The project model, from the `canoa.json` files (`toolchain/cli-and-projects.md`).
pub struct Project {
    /// The root package first, then each dependency (PRJ4).
    pub packages: Vec<Package>,
    pub targets: Vec<TargetConfig>,
    pub configs: Configs,
    /// The thread count of `par_map`.
    pub threads: usize,
}

pub struct Package {
    pub name: Box<str>,
    pub dir: Box<str>,
    pub source: Box<str>,
    /// The workspace path that the key `main` names, and the span of its value in the root `canoa.json`;
    /// the empty path when the value has an error of its own; `None` without the key and for every dependency.
    /// `snapshot` finds the entry candidate from it (point 3.1 below).
    pub main: Option<(Box<str>, Span)>,
    /// The packages that this package may import, by name; indexes into `Project::packages`.
    pub deps: Vec<(Box<str>, usize)>,
}

pub struct TargetConfig {
    pub target: Target,
    pub out: Option<Box<str>>,
    pub platforms: Vec<Platform>,
    /// `swift`: the module; `kotlin`: the base package; `None` for `ts` and `rust`.
    pub native: Option<Box<str>>,
}

/// One slot for each source file (TOOL1). `set_text` makes `parse` and `hir`; the rest is made on demand.
pub struct Slot {
    pub path: Box<str>,
    pub text: Arc<str>,
    pub parse: Arc<Parse>,
    pub hir: Arc<FileHir>,
    /// Grows when the new summary is not `==` to the summary of the slot that this one replaced.
    pub summary_gen: u64,
    types: Memo<CheckKey, FileTypes>,
    ir: MemoSet<IrKey, FileIr>,
    out: MemoSet<OutKey, Output>,
}

/// Mutable, owned by one thread.
pub struct Workspace {
    slots: Vec<Option<Arc<Slot>>>,
    ids: FxHashMap<Box<str>, FileId>,
    projects: FxHashMap<FileId, Arc<str>>,
    missing_folders: Vec<Box<str>>,
    project: Arc<Project>,
    project_gen: u64,
    /// The counter of `summary_gen`; a fork shares it (CD-architecture-66).
    next_gen: Arc<AtomicU64>,
    signatures: Arc<Signatures>,
    keys: Arc<[Option<CheckKey>]>,
    facts: Arc<Memo<FactsKey, Facts>>,
    changed: bool,
}

impl Workspace {
    /// Parses the ten declaration files and gives them the ids 0 to 9.
    pub fn new(threads: usize) -> Workspace { todo!() }
    /// Sets the text of a source file or of a `canoa.json`. For a source file it runs step 1 on that file only.
    pub fn set_text(&mut self, path: &str, text: Arc<str>) -> FileId { todo!() }
    /// A source file whose bytes are not UTF-8: `prefix` is the valid text before the first bad byte.
    pub fn set_not_utf8(&mut self, path: &str, prefix: Arc<str>) -> FileId { todo!() }
    /// The id stays reserved for the path; the slot becomes empty.
    pub fn remove(&mut self, path: &str) { todo!() }
    /// The `Package::source` of each source folder that `canoa_host::find_sources` reported missing. The workspace
    /// keeps them sorted by bytes, and the list starts empty. A list that differs from the last one marks the project
    /// model as changed (`toolchain/cli-and-projects.md`, section 5.10, CD-cli-55).
    pub fn set_missing_folders(&mut self, folders: Vec<Box<str>>) { todo!() }
    /// The texts of the files of `Snapshot::native_paths` that the host finds (FFI4).
    pub fn set_natives(&mut self, natives: BTreeMap<Box<str>, Arc<str>>) { todo!() }
    /// A shallow copy that shares the slots and the facts cell. Edits of the copy do not reach `self`
    /// (`toolchain/editors-and-lsp.md`, sections 3.9 and 4.4).
    pub fn fork(&self) -> Workspace { todo!() }
    /// Runs step 2 again when a summary, an import target or the project model changed, and makes the checks of the
    /// key `"main"` in every new snapshot. Cheap when nothing changed.
    pub fn snapshot(&mut self) -> Arc<Snapshot> { todo!() }
}

/// Immutable for its readers: every value it gives is a function of the inputs it was made from.
pub struct Snapshot {
    project: Arc<Project>,
    project_gen: u64,
    slots: Arc<[Option<Arc<Slot>>]>,
    paths: Arc<FxHashMap<Box<str>, FileId>>,
    signatures: Arc<Signatures>,
    keys: Arc<[Option<CheckKey>]>,
    facts: Arc<Memo<FactsKey, Facts>>,
}

impl Snapshot {
    pub fn project(&self) -> &Project { &self.project }
    pub fn file(&self, path: &str) -> Option<FileId> { self.paths.get(path).copied() }
    pub fn path(&self, file: FileId) -> &str { todo!() }
    pub fn text(&self, file: FileId) -> Arc<str> { todo!() }
    /// The signatures of step 2. `Signatures::entry` is the entry module of the root package (MOD3).
    pub fn signatures(&self) -> &Signatures { &self.signatures }
    /// The entry of one declaration for the hover (section 11.5; TOOL2).
    pub fn native_head(&self, def: DefId, target: Target) -> Option<String> { todo!() }
    /// Runs the steps from 3 to 7 that the request asks for (TOOL2).
    pub fn build(&self, request: &Request) -> Built { todo!() }
}
```

**`Workspace::new(threads)`** runs step 1 on the ten declaration files and gives them the ids 0 to 9 (section 5.1). The files are parsed one time for each workspace. A process has one workspace for each root package that it serves: the CLI and the service one, the language server one for each root package of `editors-and-lsp.md`, section 2.2, the conformance runner one for each case.

**`set_text(path, text)`**, the only way a Canoa text or a `canoa.json` enters:

1. A text equal to the text of the slot changes nothing.
2. A path whose last part is `canoa.json` is a project file. The workspace keeps its text, gives it a file id, and marks the project model as changed.
3. A path with the extension `.cn` or `.canoa` is a source file (ID2). A client passes no other path. For a source file, run step 1: `parse`, then `lower_hir`, each inside the catch of section 16. Make a new slot with empty memo cells.
4. When the old slot exists and its summary is `==` to the new summary, the new slot keeps the old `summary_gen`. Else it takes the next value of the workspace counter `next_gen`, and the workspace marks the summaries as changed.
5. The new slot replaces the old one. A snapshot that still holds the old slot is not changed.

**`set_not_utf8(path, prefix)`** is `set_text` for a source file that is not UTF-8 (`../language/grammar.md`, section 2.1, CD-grammar-1). The slot holds `prefix` as its text, the parse and the HIR of an empty text, and in `FileHir::diagnostics` one error `invalid-utf8` with the empty span at the end of `prefix`. So the file is an empty module, the other files are still checked, and the line index of the slot text gives the line and the column of the bad byte. Points 4 and 5 of `set_text` apply. (CD-architecture-62)

**`remove(path)`** empties the slot and marks the set of files as changed. The id stays reserved for the path.

**`set_missing_folders(folders)`** keeps the list, sorted by bytes. A list that differs from the last one marks the project model as changed. The project model reports `source-folder-missing` for a package whose source folder is in the list and holds no source file of the workspace. It reads the slots, as the check of `main-file-missing` does, so a snapshot checks it again when the project model, the list or the set of files changed. For that package it gives no `main-file-missing` and no `entry-without-main`. So a new source file under a folder of the list ends the error without a new list, and no client takes a folder out of the list. A folder removed after the last load of the build unit gives its error at the next load. The list starts empty, so a client that reads no folder (a benchmark, a unit test) gets no `source-folder-missing` (`cli-and-projects.md`, section 5.10, CD-cli-55).

**`set_natives(natives)`** replaces the texts of the hand-written native files (`../language/interop.md`, section 5.1, rule 7). A client reads the files of `Snapshot::native_paths` after it has set the sources, with `canoa_host::load_natives`, and again when an import or one of the files changes. An import of a file that is not in the list is `module-not-found`. `Goal::Emit` adds a copy of each file that the emitted modules import to `Built::outputs`, and `Built::native_sources` maps the copy back to its file.

**`fork()`** makes a copy that shares the slots, the facts cell and the counter `next_gen` with `self`. A client changes only the texts of source files in a copy, with `set_text`, `set_not_utf8` and `remove`, and then drops the copy (`editors-and-lsp.md`, sections 3.9 and 4.4). The copy takes each new `summary_gen` from the shared counter, so one value never stands for two different summaries in the memo cells that the copy and `self` share. With a counter of its own, a copy and `self` could give one value to two different summaries of one file, and the check cell of a shared slot would then return an output made from the other summary. The shared facts cell holds the last solve, of the copy or of `self`: an equal key reuses it, and another key solves again, so a copy changes the time of a build of `self`, never its output. (CD-architecture-66)

**`snapshot()`**:

1. When nothing changed since the last snapshot, return the last snapshot.
2. When the project model changed: parse every `canoa.json` (`canoa_project::json`), make `Project` with its `Configs`, and add 1 to `project_gen`. The diagnostics of the project files go to the file ids of the project files (section 5.1).
3. When the project model, a summary or the set of files changed:
   1. Find the import target of every import of every file: a module of a package of the build unit, a `std` module (ids 4 to 9), a foreign module (`ts:` and the other prefixes of FFI4), `Missing`, `LeavesSource` or `Ambiguous` (`cli-and-projects.md`, section 6.1). Set `entry` on the entry candidate of the root package (MOD3): the slot named by the path of `Package::main` when it is `Some`, else the slot `<source>/main.cn`, else the slot `<source>/main.canoa`, where `<source>` is `Package::source` of the root package. The empty path of a value with an error of its own gives no candidate and no other diagnostic. With no slot, no file gets `entry`. The checks of the key `"main"` below report the two project errors on every new snapshot, even when this point does not run. Set `twin` on each `.cn` file whose module also has a `.canoa` file (section 8).
   2. Compute the reach of every file and its check key (section 12.3).
   3. Run step 2, `resolve`, on the ten declaration files in the order of their ids and then the source files sorted by workspace path, inside the catch of section 16.
4. Make a new `Snapshot` that shares the slots, the signatures, the keys and the facts cell. The facts cell belongs to the workspace and is shared by all its snapshots, so a snapshot whose local facts are all equal to those of the last solve reuses its facts.

**The checks of the key `"main"`** (MOD3; `../language/diagnostics.md`, section 7.12). Two checks of the project model read a slot. `snapshot()` makes them in every new snapshot, after point 2 and before point 3, also when points 2 and 3 do not run. They run when `Package::main` of the root package is `Some((path, span))`, `path` is not empty, point 2 reported no error at the value of `"main"` (`project-value`, `project-path`, `main-path-outside`), and the root package has no `source-folder-missing`.
1. `main-file-missing` (CN5102): the slot of the path of `Package::main` does not exist, or `remove` emptied it.
2. `entry-without-main` (CN5104): the slot holds a text, step 1 gave no error in it (in its `Parse` or in `FileHir::diagnostics`), and its summary has no top-level function `main`: no entry of the kind `Fn` named `main` with no `owner`, of any visibility and under any condition. Step 2 judges the form of `main` (`main-form`, CN2212).
A syntax error can hide `main` from the summary, and `top-level-statement` (CN2211), whose fix writes `main`, is the same mistake as a missing `main`. So a file with an error of step 1 gets no `entry-without-main`: one mistake gives one diagnostic (TOOL5). An error of step 1 can come or go while the summary stays `==` (a fix inside a body, a top-level statement, which the summary does not list), and then points 2 and 3 do not run. So these checks run in every new snapshot. They read one slot. Their diagnostics stand at the span of the value of `main` in the root `canoa.json`, next to the diagnostics of step P in point 2, and `Snapshot::build` returns them with `Files::All` (section 12.4, point 3). (CD-architecture-68)

Step 2 runs in `snapshot()`, before any request, because every check needs it and it is small (TOOL2). (CD-architecture-28)

The project files and the source files share one name space of ids and paths, so a client gives `set_text` every file it reads: the sources and the `canoa.json` of each package. Every workspace has a root `canoa.json`: a client with none on disk, such as the conformance runner, gives `set_text` a text that it makes. So a diagnostic of a project step always has a file (section 16). (CD-architecture-29)

A snapshot is immutable for its readers: each memo cell gives the value that its key fixes, whoever asks first. A request never changes the workspace: a request that checks a text that the editor does not hold changes a fork of it (`fork`). So requests on one snapshot can run on several threads (TOOL1).

### 12.3 The keys

```rust
/// What step 3 of one file reads besides its own slot: the project model, where its imports lead,
/// and the summary generation of every file that its imports reach.
#[derive(Clone, PartialEq, Eq, Debug)]
struct CheckKey { project: u64, imports: Arc<[ImportTarget]>, reach: Arc<[(FileId, u64)]> }

#[derive(Clone, PartialEq, Debug)]
struct IrKey { check: CheckKey, entry: bool, branches: Vec<Branch>, options: LowerOptions, facts: FactsView }

#[derive(Clone, PartialEq, Debug)]
struct OutKey { ir: IrKey, target: Target, emit: EmitOptions }

#[derive(Clone, PartialEq, Debug)]
struct FactsKey { mode: FactsMode, locals: Vec<(FileId, Arc<LocalFacts>)> }
```

**Reach.** The reach of a file `F` is the set of files that its imports lead to, then the files that their imports lead to, and so on, together with the prelude files. It is computed over the import targets of every file. A file is in its own reach only through a cycle of imports.

**The keys** (CD-architecture-30):

| Cell | Key | The key says, as MOD6 states it |
| --- | --- | --- |
| step 3 of `F` (`Slot::types`) | `project_gen`, the import targets of `F`, and the pair (file, `summary_gen`) for each file in the reach of `F`, sorted by file | (b): the summaries that `F` can reach; and the configurations |
| step 4 (the facts cell of the workspace) | the facts mode and the local facts of every file, compared with `==` | (c): the facts of all functions |
| step 5 of `F` (`Slot::ir`) | the check key, the flag `entry` (`Signatures::entry == Some(F)`), the branch list, `LowerOptions`, and the view of the facts that `F` reads | (b), (c) and (d) |
| step 6 of `F` (`Slot::out`) | the lowering key, the target and `EmitOptions` | (d): the build options; for the entry module of a program on Rust, Swift and Kotlin also (e), through `EmitOptions::uses_async` |

The text of `F`, input (a) of MOD6, is in no key: a new text makes a new slot, whose cells are empty. `lower` makes `cn_main` from the flag `entry` (section 8). Without the key `main`, the entry candidate follows the set of files while check keys stay the same. When `main.cn` appears next to `main.canoa` and goes again, step 5 lowers `main.canoa` as an ordinary module in between. So the lowering key holds `entry`; step 3 does not read it.

The reach is wider than "the modules that the imports of `F` can reach through signatures" (MOD6): it follows every import, private ones too. A key that is too wide makes a check run again when it need not, and never gives a wrong output. The narrow reach is **[later]**.

### 12.4 `Snapshot::build`

```rust
#[derive(Clone, PartialEq, Debug)]
pub struct Request { pub files: Files, pub goal: Goal, pub options: BuildOptions }

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Files { All, One(FileId), Some(Arc<[FileId]>) }

#[derive(Clone, PartialEq, Debug)]
pub enum Goal {
    /// Steps 1 to 3.
    Check,
    /// Steps 1 to 4 and the warnings that read facts; with recorded texts, also the API comparison (stage A).
    Facts { recorded: Vec<(Target, Option<Arc<str>>)> },
    /// Steps 1 to 5: also the warnings and hints of step 5 and the copies (VAL9).
    Copies,
    /// Steps 1 to 7 for one target and platform; the recorded API text goes to `tool_files`.
    Emit { target: Target, platform: Option<Platform>, emit: EmitOptions },
}

/// `probe` sets `LowerOptions::probe`. It is off unless the runner of TEST7, point 3, sets it; no command has a flag for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BuildOptions { pub debug: bool, pub ownership: bool, pub facts: FactsMode, pub probe: bool }

pub struct Built {
    /// Sorted by path, start, end, code and message (TOOL12).
    pub diagnostics: Vec<(FileId, Diagnostic)>,
    /// The requested files with the outputs of steps 1 and 3: what the editor features read.
    pub files: Vec<FileResult>,
    pub signatures: Arc<Signatures>,
    /// For `Copies`: each different IR of each lowered file, with the lowering configurations that share it;
    /// `canoa check --copies` reads `FileIr::copies` (VAL9).
    pub irs: Vec<(FileId, Vec<LowerConfig>, Arc<FileIr>)>,
    /// For `Emit`: the module files and the project files, sorted by path, relative to the output folder.
    pub outputs: Vec<OutputFile>,
    /// For `Emit`: files of the tool folder `.canoa/`, relative to it (the recorded API, the span maps of Rust and Kotlin,
    /// the declaration mirror of TypeScript).
    pub tool_files: Vec<OutputFile>,
}

pub struct FileResult { pub file: FileId, pub parse: Arc<Parse>, pub hir: Arc<FileHir>, pub types: Arc<FileTypes> }
```

The goals are cumulative: each goal runs the work of the goals above it in the enum, and more. `build` runs steps 3 to 7. Steps 1 and 2 run in `set_text` and `snapshot` (section 12.2), and `native_head` runs the path of section 11.5 on one declaration (TOOL2). All three use the same step functions. Its algorithm:

1. **The files.** `Files::All` is every source file of the build unit, sorted by workspace path; the declaration files are not in the list. `Files::One(f)` is `f`. `Files::Some(list)`, sorted by workspace path, counts as `Files::All` for points 2 to 8 and as the list for points 10 to 13. The scratch hosts of MOD4 use it (`cli-and-projects.md`, section 11.1, rule 6).
2. **Step 3.** For each file of the list, in parallel with `par_map`: read the cell `Slot::types` with the check key of the file; on a miss, run `check` inside the catch of section 16.
3. **Diagnostics of steps 1 to 3.** For each file of the list: the errors of `Parse`, the diagnostics of `FileHir`, each error of `Signatures::errors` whose place `at` is in the file, made into a diagnostic with `sig_diagnostic` (section 8), and the diagnostics of `FileTypes`. With `Files::All`, also the diagnostics of the project files, and the diagnostics of steps 1 and 2 for the declaration files, each as CN0003 (section 16).
4. **`Goal::Check` ends here.** `Built::files` holds a `FileResult` for each file of the list.
5. **Step 4.** Run step 3 on every source file of the build unit, as in point 2: the facts need every body (TOOL10). Then read the facts cell with the facts key; on a miss, run `solve_facts` inside the catch. The facts key and `solve_facts` take the files sorted by workspace path.
6. **The warnings that read facts.** Run `fact_warnings` on each file of the list.
7. **The API comparison**, for `Goal::Facts` only. For each pair in `recorded`, make the API text of the target (section 11.5) and compare it with the recorded text by the rules of `../language/interop.md`, section 10.2. `None` is a missing file.
8. **`Goal::Facts` ends here.**
9. **The lowering configurations.** For `Goal::Emit` there is one: it comes from the goal and `BuildOptions::debug` (section 11.1). For `Goal::Copies` there is one for each configured target of the root `canoa.json` and, on TypeScript and Kotlin, for each of its platforms, all with `BuildOptions::debug`, in the order of `Configs` (section 5.4). A file without `#if` has one branch list for all of them, so it is lowered one time (section 11.1). `canoa check --copies` needs them all: it lists the copies of each configuration that differs (`../language/values-and-ownership.md`, section 11.1). (CD-architecture-31)
10. **Step 5.** For each file of the list that has no error of steps 1 to 3, in parallel, and for each lowering configuration: compute the branch list, take the view of the facts, read the cell `Slot::ir` with the lowering key; on a miss, run `lower` inside the catch. Add `FileIr::warnings` to the diagnostics; a diagnostic equal to one that is already there for the file is added one time. For `Goal::Copies`, add each different IR of the file to `Built::irs`, with the configurations that share its lowering key. The options of `lower` are `LowerOptions` with `ownership` from `BuildOptions::ownership`, `conservative_facts` on when `BuildOptions::facts` is `Conservative`, `tests` from `EmitOptions::tests` for a file of the root package and off for a file of a dependency package, so the entry of the tests names only the tests of the root package (MOD4, CD-execution-48), and off for `Goal::Copies`, `probe` from `BuildOptions::probe`, and every other switch on; a switch whose speed form is not built yet has no effect (`toolchain/ir.md`, section 3.3).
11. **`Goal::Copies` ends here.**
12. **Step 6.** For each file that step 5 lowered, in parallel: read the cell `Slot::out` with the output key; on a miss, run `legalize` with the row of the target and then `emit` of the target, inside the catch. `EmitOptions::debug` is `BuildOptions::debug` on Kotlin and false on the other targets; `EmitOptions::platform` is the platform of `Goal::Emit` on TypeScript and Kotlin and `None` on the other targets; `EmitOptions::native` is `TargetConfig::native` of the target (section 11.3). `EmitOptions::uses_async` is true in the emit of the entry module of a program on Rust, Swift and Kotlin when `MainFn::is_async` of its `Main` item holds or the IR for that target of a file that step 5 lowered has `FileIr::spawns`; it is false in every other emit. With `Files::All` and `Files::Some` these files are the modules that the build prints, as ASY6 counts them. `Files::One` is used with `Goal::Emit` only for TypeScript, where the field is false.
13. **Step 7.** With `Files::All` or `Files::Some`, and only when no diagnostic of the build is an error: run `project_files` of the target on the module records of the files of the list, sorted by module path. With `Files::All`, also make the API text of the target (section 11.5), for Rust and Kotlin the span map file of each output file (section 14.4), and for TypeScript the mirror: `canoa_emit_ts::mirror` on the same records, which are those of every module of the build unit (section 11.4). With `Files::Some`, step 7 makes the project files only, because a scratch host writes no tool file (`cli-and-projects.md`, section 8.6). The project files go to `outputs`; the API text, the span map files and the mirror go to `tool_files`.
14. **Sort** the diagnostics in the order of section 5.5 and the outputs by path. Return `Built`.

`build` never writes a file. The client gives `Built::outputs` to `plan_writes` and the plan to the host layer (section 12.7). It writes only the tool files that section 3.3 names for its command.

**Errors stop the output.** Step 5 needs a file without errors: it lowers types, and a type of a broken file can be `Error`. So a file with an error of steps 1 to 3 gets no IR and no output. A client writes the outputs of a build only when no diagnostic of the build is an error, and stage B runs only then. The facts still cover every file: a body with an error has conservative local facts (MOD7), so the editor gets tier 2 for the other files. A warning that reads facts is not given in a body that reaches an error, and none reads the facts of a function whose body reaches an error (MOD7), so the conservative facts give no warning. (CD-architecture-32)

**Several builds in one command.** `canoa build` with two targets calls `build` two times. Each result holds the diagnostics of steps 1 to 3 again. The client shows the union of the diagnostic lists, sorted in the order of section 5.5, and shows two equal diagnostics of one file one time. (CD-architecture-33)

### 12.5 What is made again after an edit

The keys give the rule of MOD6. For one edit:

| Edit | Step 1 | Step 2 | Step 3 | Step 4 | Step 5 | Steps 6 and 7 |
| --- | --- | --- | --- | --- | --- | --- |
| inside a body of `F`; the summary of `F` stays `==` | `F` | no | `F` | the solve runs; most facts stay equal | `F`, and each file whose view of the facts changed | the modules whose IR changed; step 7 of each target that is built |
| a change of the summary of `F` | `F` | yes | `F` and each file whose reach holds `F` | the files whose check key, view of the facts or flag `entry` changed | the files whose check key or view changed | the files whose check key, view of the facts or flag `entry` changed |
| a file added, removed or renamed | that file | yes | the files whose import targets or reach changed | the files whose check key, view of the facts or flag `entry` changed | the files whose check key, view of the facts or flag `entry` changed | the files whose check key, view of the facts or flag `entry` changed |
| a `canoa.json` | none | yes | every file | the files whose check key, view of the facts or flag `entry` changed | every file | every module |
| a build option (target, platform, `debug`, tests, the two test modes) | none | none | none | only for the facts mode | the files whose key changed | the modules whose output key changed, so on Kotlin every module when `debug` changes (section 11.3); step 7 of each target that is built |

The first row is the common edit. It costs step 1 and step 3 of one file, one solve, and the lowering and printing of the files whose inputs changed (TOOL10). The path from such an edit to the diagnostics of the file is steps 1 and 3 of that file, inside the budget of 50 ms (TEST4). An edit that changes the summary, the second row, also checks again the files that can reach the file (TOOL10, MOD6).

A change of `EmitOptions::uses_async` prints the entry module again, and no other module (MOD6).

### 12.6 The lock order

A step that runs inside a cell reads other cells. The cells are taken in one order (CD-architecture-34):

1. output cells (step 6),
2. IR cells (step 5),
3. the facts cell (step 4),
4. check cells (step 3).

A step inside a cell takes only cells later in the list. A check cell takes no cell: step 3 reads its slot and the signatures, which are plain values. So no cycle of waits exists, and the slots cannot deadlock (TOOL1).

### 12.7 Write plans and the manifest

```rust
/// `.canoa-manifest.json` of an output folder or of a folder inside the tool folder (PRJ6).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Manifest { pub owner: Box<str>, pub version: Box<str>, pub files: Vec<(Box<str>, u64)> }

/// What the host does with one folder: an output folder, or a folder inside the tool folder `.canoa/` of the project.
/// The host writes a file only when its bytes differ, and removes a file only when it also starts with the header
/// line of PRJ6, except when `tool_folder` is true.
pub struct WritePlan<'a> {
    pub write: Vec<&'a OutputFile>,
    pub remove: Vec<Box<str>>,
    /// The output paths that `before` does not list.
    pub fresh: Vec<Box<str>>,
    pub manifest: Manifest,
    /// True for a folder inside the tool folder `.canoa/`: no header test and no check of `fresh` (PRJ6).
    pub tool_folder: bool,
}

/// `Err` with the owner of `before` when another project owns the folder (point 3).
pub fn plan_writes<'a>(outputs: &'a [OutputFile], before: &Manifest, owner: &str, tool_folder: bool) -> Result<WritePlan<'a>, Box<str>> { todo!() }

/// FNV-1a, 64 bits: the hash of a file in the manifest.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
/// `Kotlinc` reads `<path>:<line>:<column>: error: <message>` or `warning:`, with UTF-16 columns
/// (kotlinc 2.4.10, measured). The conformance runner uses it (`testing.md`, section 10.5).
pub enum Tool { Tsc, Cargo, Swift, Gradle, Kotlinc }

/// A file that an error of a target tool names, as the client found it with `canoa_host`.
pub enum ToolFile {
    /// A generated file: the source path that its header line names (PRJ6).
    Generated(Box<str>),
    /// Any other file: its workspace path and its text. For a copy in `.canoa/check/ts/`, the path of the original
    /// and the text of the copy. The text is empty when `read_text` cannot give it: the file is missing,
    /// or `read_text` returns a `HostError`.
    Native(Box<str>, Arc<str>),
}

/// Where a diagnostic of a target tool stands.
pub enum ToolPlace {
    /// A source file or a `canoa.json` of the workspace.
    File(FileId),
    /// A file that Canoa did not write (FFI11): its workspace path and its text. The spans are in this text.
    Native(Box<str>, Arc<str>),
}

/// Maps the machine output of a target tool (`language/interop.md`, section 12.3). `file_of` takes a path as the
/// tool printed it; the client resolves it from the folder where the tool ran and reads the file with `canoa_host`.
pub fn map_tool_errors(tool: Tool, output: &str, snapshot: &Snapshot, built: &Built,
    file_of: impl Fn(&str) -> ToolFile) -> Vec<(ToolPlace, Diagnostic)> { todo!() }
```

The path of `ToolFile::Native` is a workspace path (section 1). On Windows a file on another drive has no relative path, and its place keeps the absolute path. A failed read of a native file is not a `HostError` of the command: the error of the tool stays the result. `map_tool_errors` reads only lines in the machine form of its tool; a line with no position is not a diagnostic. It keeps one of two equal native diagnostics of one run (the same file, line, column, severity and message).

`plan_writes` (PRJ6):

1. The new manifest has the owner, the version of the compiler, and for each output its path and the FNV-1a hash of its bytes, sorted by path. The owner names the project: the path of the root `canoa.json` relative to the folder of the manifest, with `/` (CD-architecture-1). (CD-architecture-35)
2. `write` is every output, in path order. `fresh` is the path of every output that `before` does not list, in path order; the host checks these paths before it writes (section 13.1, point 4).
3. `remove` is every path of `before` that is not an output. When `before` has an owner that is not empty and differs from `owner`, the result is `Err` with that owner: the client reports `two-output-roots` (CN5111) on the key of the target and touches nothing in the folder (TGT6; `cli-and-projects.md`, section 8.5, rule 2). The owners are compared as text. Before the plan, the client scans the source root of a Swift or Kotlin module for a second manifest (`cli-and-projects.md`, section 8.5, rule 2); `plan_writes` stays pure.

The host layer executes the plan (section 13.1).The clients pass `tool_folder` true for `.canoa/maps/<t>/`, `.canoa/types/`, `.canoa/check/ts/` and the generated folder of each scratch host, and false for an output folder. The plan copies this parameter into `WritePlan`.

 The plan is pure, so the same outputs and the same manifest give the same plan.

### 12.8 The clients

| Client | Owns | Calls |
| --- | --- | --- |
| `canoa_cli` | one workspace on the main thread, or on the work thread of Windows (section 5.8) | `set_text` for every file of the project; `snapshot`; `build` with the goals of section 3.3; `plan_writes` and `canoa_host::apply`; for `watch`, the loop of section 13.3 |
| `canoa_lsp`, the language server | one workspace for each root package (`editors-and-lsp.md`, section 2.2), all on the loop thread | `set_text` from the text sync of the editor and from watched-file events; `snapshot` before each request; the functions of `canoa_ide`, which call `build`, and `native_head` for the hover (section 11.5); `Goal::Copies` on a helper thread for tier 2 (section 13.4); `fork` for the texts that the editor does not hold (section 12.2) |
| `canoa_lsp`, the service of Vite and Bun | one workspace on the loop thread | at the start, `set_text` for every file of the project, `build` with `Files::All` and `Goal::Facts`, then the build of the mirror; `set_text` or `remove` from `update`; `build` with `Goal::Emit` and `EmitOptions::vite`: `Files::All` at the first `transform` or `runtime` of a platform and mode and after an `update`, `Files::One` for a `transform`; after an `update`, the build of the mirror when no pair in use is the mirror configuration (section 13.5; `npm-and-vite.md`, section 8.3)
| `canoa_conformance` | one workspace for each case | `build` with `Goal::Emit` and `EmitOptions::namespace` for each target of a `run` case, with no name space for a case with host files on `rust`, `swift` and `kotlin` and for a workload of the benchmark harness (`testing.md`, sections 6.3 and 12.2); `Goal::Copies` for a `check` case, whose marks can name the warnings and hints of step 5 (TEST2); for a `check` case with a mark `target-text-error` or `target-text-warning` and no error: `build` with `Goal::Emit` for its one target, with no name space (`EmitOptions::check_layout` for `ts`), `plan_writes`, `canoa_host::apply` and `run` for the check command, and `map_tool_errors` (`testing.md`, section 10.5)

A client calls `map_tool_errors` (section 12.7) after a target tool ran. The CLI prints a diagnostic of `ToolPlace::Native` with its path and the text of the place. The language server drops it (`editors-and-lsp.md`, section 2.6, rule 6).

A client never calls a step function itself. It converts positions at its border: UTF-8 or UTF-16 columns for the editor (section 13.4), lines and columns for the terminal (section 5.7).

## 13. The host layer

`canoa_host` is the only crate that touches files, folders, processes, file events, environment variables and the clock (TOOL3; section 19, rule 2). It decides nothing about a program: it moves bytes between the disk, the processes and `canoa_project`.

```rust
// crates/canoa_host/src/lib.rs (the public API)
use canoa_project::WritePlan;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The one error type of the host: what failed, and on which path or program.
#[derive(Debug)]
pub enum HostError {
    Io { path: PathBuf, error: std::io::Error },
    /// `valid_up_to`: the offset of the first byte that is not part of well-formed UTF-8.
    NotUtf8 { path: PathBuf, valid_up_to: u32 },
    /// Larger than `u32::MAX` bytes (section 5.1).
    TooLarge { path: PathBuf },
    Spawn { program: PathBuf, error: std::io::Error },
    /// A file at an output path that the old manifest does not list and that has no header line (PRJ6; section 13.1).
    NotOurs(PathBuf),
}

/// `None` when the file does not exist.
pub fn read_text(path: &Path) -> Result<Option<Arc<str>>, HostError> { todo!() }

/// What `find_sources` found.
pub struct Sources {
    /// Every `.cn` and `.canoa` file under the folders, sorted by path.
    pub files: Vec<PathBuf>,
    /// Each folder of `dirs` that does not exist or is not a folder, in the order of `dirs`.
    pub missing: Vec<PathBuf>,
}

/// Lists the sources of the folders. It skips `node_modules` and `.canoa`. A missing folder is no error.
pub fn find_sources(dirs: &[PathBuf]) -> Result<Sources, HostError> { todo!() }

/// Executes a plan in the folder `dir`; returns the paths that it wrote or removed.
pub fn apply(dir: &Path, plan: &WritePlan<'_>) -> Result<Vec<PathBuf>, HostError> { todo!() }

/// Writes one file that has no manifest, only when its bytes differ, through a temporary file and a rename.
/// `executable` sets the mode 755 on Unix. Returns whether it wrote.
pub fn write_file(path: &Path, bytes: &[u8], executable: bool) -> Result<bool, HostError> { todo!() }

/// Removes one file; `false` when it did not exist.
pub fn remove_file(path: &Path) -> Result<bool, HostError> { todo!() }

pub struct ToolRun { pub status: Option<i32>, pub stdout: String, pub stderr: String, pub timed_out: bool }

/// Runs a program to its end, with no input. `None` waits with no limit.
pub fn run(program: &Path, args: &[&str], dir: &Path, limit: Option<Duration>) -> Result<ToolRun, HostError> { todo!() }

/// Runs a program with the standard streams of `canoa` (`canoa run`). Returns its exit status, or `128 + n`
/// for the signal `n` (`toolchain/cli-and-projects.md`, section 4.7).
pub fn run_inherited(program: &Path, args: &[&str], dir: &Path) -> Result<i32, HostError> { todo!() }

/// An environment variable. `toolchain/cli-and-projects.md`, section 3.10 lists the variables and who reads them (CD-cli-9).
pub fn env_var(name: &str) -> Option<String> { todo!() }

/// The supported minor versions of `tsc` (TOOL9), oldest first. Lab L4 fixes the content (`toolchain/npm-and-vite.md`, section 3.7).
pub const SUPPORTED_TSC: &[(u16, u16)] = &[(6, 0), (7, 0), (7, 1)];

/// Watches the folders `deep` with the folders below them and the folders `flat` alone. After each quiet period of 30 ms
/// it calls `on_change` with the changed paths, sorted. Ends when `on_change` returns `false`.
pub fn watch(deep: &[PathBuf], flat: &[PathBuf], on_change: impl FnMut(Vec<PathBuf>) -> bool) -> Result<(), HostError> { todo!() }

/// A long-lived child process that speaks with `Content-Length` frames (the TypeScript engine of TOOL7).
pub struct Child { /* the process, the thread that writes its frames, and the thread that reads them */ }

impl Child {
    /// Each frame that the child writes goes to `on_event`, on the reader thread; `None` when the child has ended.
    pub fn start(program: &Path, args: &[&str], dir: &Path, on_event: impl FnMut(Option<Vec<u8>>) + Send + 'static) -> Result<Child, HostError> { todo!() }
    /// Gives the frame to the writer thread, so the caller never waits on a pipe.
    pub fn send(&mut self, frame: Vec<u8>) { todo!() }
    /// Closes the standard input of the child, waits at most `wait` for it to end, then kills it.
    pub fn stop(self, wait: Duration) { todo!() }
}

/// The thread count: `std::thread::available_parallelism`, or 1.
pub fn threads() -> usize { std::thread::available_parallelism().map_or(1, |n| n.get()) }
/// Runs the work of a client on a stack of `STACK_SIZE`: on Windows on a thread of its own (section 5.8).
pub fn on_work_thread<R: Send>(work: impl FnOnce() -> R + Send) -> R { todo!() }

/// The one clock of the clients: `--timings` (TOOL5) measures each phase with it.
pub struct Stopwatch(std::time::Instant);

impl Stopwatch {
    pub fn start() -> Stopwatch { Stopwatch(std::time::Instant::now()) }
    pub fn elapsed(&self) -> Duration { self.0.elapsed() }
}
```

A `HostError` is a failure of the machine, or the refusal to overwrite a file of the user (`NotOurs`), not a mistake in the program, so it is no diagnostic. The CLI prints it with its path and ends the command with exit code 2 (section 3.3); for `NotOurs` the message is "`<path>` exists and canoa did not write it. Move it, or choose another output folder." (`cli-and-projects.md`, section 8.5, rule 3). The language server and the service log it and go on. There are two exceptions. `NotUtf8` for a source file becomes the diagnostic `invalid-utf8` (section 12.2). An error of `read_text` on a native manifest gives no warning and no failure, because the checks of native manifests give warnings only (section 4.3). (CD-architecture-36)

### 13.1 Files

1. **Paths.** The host takes and gives absolute paths. A client turns a path into a workspace path (section 1) before `set_text`, and back before it reads or writes.
2. **Reading.** `read_text` reads the bytes of one file. A file that does not exist gives `None`. A file that is not UTF-8 gives `NotUtf8` with the offset of the first bad byte, and a file larger than `u32::MAX` bytes gives `TooLarge` (section 5.1). For a source file that is not UTF-8 the client calls `Workspace::set_not_utf8` and goes on (section 12.2); for a `canoa.json` the error ends the command. A step never reads a file: it gets its text through `set_text`.
3. **Finding sources.** `find_sources` returns every file with the extension `.cn` or `.canoa` under the folders, sorted by path. A folder of `dirs` that does not exist, or that is not a folder, gives no file and goes into `Sources::missing`; it is not a `HostError`. A folder of `dirs` that is a symbolic link to a folder is a folder; the walk follows no link below it. A folder that exists and cannot be read is `HostError::Io`. It does not enter a folder named `node_modules` or `.canoa`, and below a folder of `dirs` it does not follow a symbolic link to a folder, so a walk always ends. (CD-architecture-37)
4. **Writing** (PRJ6). `apply(dir, plan)`:
   1. When `plan.tool_folder` is false, before it writes anything: for each path of `plan.fresh` whose file exists and whose first line is not the header line of PRJ6, write nothing and return `NotOurs(path)`. The compiler never overwrites a file of the user (PRJ6; `cli-and-projects.md`, section 8.5, rule 3, CD-cli-37).
   2. For each output of `plan.write`, in path order: when the file exists and its bytes are equal to the text, skip it. Else create the missing folders, write the text to a temporary file in the same folder, and rename the temporary file to the path. So a reader never sees half a file, and an unchanged file keeps its time, so a native build tool does not build it again.
   3. For each path of `plan.remove`: remove the file when it exists and its first line is the header line of PRJ6, or when `plan.tool_folder` is true: only tools write there (ID3), and the span map files and the copies of the check folder have no header line (`cli-and-projects.md`, section 8.5, CD-cli-38). A folder that becomes empty stays.
   4. Write `.canoa-manifest.json` last, in the same way as an output.
   5. Return the paths that it wrote or removed, sorted.

   The manifest is written last, so a build that stops in the middle leaves the old manifest, and the next build removes only files that the old manifest lists. (CD-architecture-38)
5. **No `stat` for a request** (TOOL13). The host never compares file times to find a change. The language server learns of a change from the editor, and `canoa watch` from file events (section 13.3). A command of the CLI reads each file one time.

### 13.2 Processes

1. **Target tools** (FFI11). `run` starts the program in the folder `dir`, with the environment of `canoa` and no input. It reads standard output and standard error to their ends on two threads, so a full pipe never stops the tool. The text is UTF-8; an invalid byte becomes U+FFFD.
2. **The time limit.** With `limit`, `run` stops the process when the time is over and returns `timed_out: true` and `status: None`. The conformance runner gives each case a limit (TEST1). Stage B and `--compile` give none: a cold `cargo check` can take minutes.
3. **Finding the tools.** `canoa_host` finds the project's `tsc` and the folders of `Cargo.toml`, `Package.swift` and `gradlew` by the rules of `../language/interop.md`, section 12.1, rule 1 and the table above it. The other programs come from `PATH`. A tool that is not found makes its target "not checked" (FFI11).
4. **No tool on the loop thread** (TOOL13). The language server and the service run a target tool on a helper thread. The result comes back to the loop as an event.
5. **The TypeScript engine** (TOOL7, step M7). `Child` holds the long-lived `tsc --api` process of the project's `typescript` package. `send` gives a frame to the writer thread. The reader thread gives each frame to `on_event`, which puts it into the event channel of the loop. When the child ends, `on_event` gets `None`. Bytes that are not a frame come as one empty frame, which no protocol accepts, and the reader ends, because no later frame can be found. After either, the server says one time that the engine is off (TOOL7). The protocol of the engine lives in the module `engine` of `canoa_lsp`; `canoa_host` knows only frames. (CD-architecture-39)

### 13.3 Watching

`canoa watch` uses `canoa_host::watch`. The language server does not watch: it asks the editor for file events (section 13.4). The service does not watch: the Vite plugin sends `update` (TOOL10).

The contract of `watch` (CD-architecture-40):

1. **Folders, not files.** It watches each folder alone, without recursion: each folder of `flat`, and each folder of `deep` with every folder below it, except a folder named `node_modules` or `.canoa` and every folder below such a folder, and except a symbolic link to a folder. When an event names a new folder below a folder of `deep`, it adds a watch for that folder and for the folders below it by the same rule. An editor often saves a file by writing a new file and renaming it. That ends a watch on the old file, but not a watch on its folder. `canoa watch` gives the source folder of each package as `deep` and the folder of each `canoa.json` as `flat`. For a source folder of `Sources::missing` it gives the nearest folder above it that exists as `flat` (`cli-and-projects.md`, section 4.5).
2. **The quiet period.** After the first event, it collects events until 30 ms pass with no event. Then it calls `on_change` with the paths of the events, sorted, each one time.
3. **Events are hints.** An event says only that a path may have changed. The client reads each path again: a text that is equal to the text of its slot changes nothing (section 12.2), and a path that is gone is removed. The client drops every path that is not a source file or a `canoa.json`, so the files that `canoa watch` writes itself start no build. One more path is kept: a folder of the missing list, or a folder on the way to one. It loads the build unit again (`cli-and-projects.md`, section 4.5, point 3).
4. **Lost events.** When the system reports an error, or says that events were lost, `on_change` gets the watched folders themselves. The client then lists the sources again with `find_sources` and reads every file, and calls `set_missing_folders` again.

The loop of `canoa watch`:

1. Do the work of `canoa build`, and stage B under the condition of section 3.2 (FFI11). Apply the write plans and print the diagnostics.
2. Call `watch`. For each change: read the paths and call `set_text` or `remove`. When no text changed, wait for the next change. Else do the work of point 1 again.

### 13.4 The language server loop

`canoa_lsp::run_lsp` serves the editor (TOOL7) through `serve`. One thread, the loop thread, owns the workspaces and answers every message. The other threads only move bytes or run long jobs:

| Thread | Job |
| --- | --- |
| the loop thread | owns the workspaces; takes snapshots; answers requests |
| the reader and the writer of `lsp-server` | the frames of standard input and output |
| the forward thread | moves each message of the editor into the event channel |
| a tier-2 thread, one at a time | `build` with `Goal::Copies` for the open files |
| a stage-B thread, one at a time | stage B of section 3.2 |
| the two threads of `Child` | step M7: the frames of the TypeScript engine |

All events reach the loop through one `std::sync::mpsc` channel: a message of the editor, a frame of the engine, the end of a tier-2 job and the end of a stage-B job. So the loop waits in one place. (CD-architecture-41)

The algorithm:

1. **Start.** Do the initialize handshake of `lsp-server`. The server offers full text sync, the pull model of diagnostics (`textDocument/diagnostic`, as TOOL7 says "pulled"), and UTF-8 positions when the editor offers them, else UTF-16 (TOOL7). It registers `workspace/didChangeWatchedFiles` for `**/*.cn`, `**/*.canoa` and `**/canoa.json`. It makes the workspaces of `editors-and-lsp.md`, section 2.2, rule 3: for each workspace folder that holds a `canoa.json` directly, it reads the project files and the sources with `canoa_host`, calls `set_text` for each, and calls `set_missing_folders` with the `Package::source` of each folder of `Sources::missing` (section 12.2).
2. **Wait** for the next event. When no event comes for 100 ms and an open file has no tier-2 result for its current text, start a tier-2 job (point 6) and wait again. The 100 ms are the idle time of TOOL7. (CD-architecture-42)
3. **Take all.** Move every event that is already in the channel into a queue, without waiting.
4. **Handle each event of the queue, in order.** A text event goes to each workspace whose build unit holds the file, and a request is answered from the workspace of the owner of the file (`editors-and-lsp.md`, section 2.2, rules 6 and 7):
   - `didOpen`, `didChange`: `set_text` with the text of the editor. `didClose`: `set_text` with the text on disk, or `remove` when the file does not exist.
   - `didChangeWatchedFiles`: for each path that is not open in the editor, read it and call `set_text` or `remove`.
   - `didSave`: put into the stage-B queue each root package whose build unit holds the file or whose project model reads it (`editors-and-lsp.md`, section 2.6, rule 6). A stage-B job runs under the condition of section 3.2.
   - A request, by the rules of `editors-and-lsp.md`, section 2.5, in order: when a later event in the queue cancels it, answer the error `RequestCancelled` (-32800); after `shutdown`, the error `InvalidRequest` (-32600); for a method that the server does not offer, the error `MethodNotFound` (-32601); else take the snapshot of the workspace and answer with the function of `canoa_ide`, inside the catch of section 16. A later event in the queue that changes its document has no effect on the request: the events are handled in order, so the snapshot holds the state after the events before the request. The server never answers `ContentModified` (-32801) because of a change in its queue (TOOL7).
   - A pull of diagnostics: tier 1 of the current text, together with the tier-2 result and the stage-B result of the file when they were made for the current text.
   - A frame of the engine: answer the editor request that waits for it. Positions go through the span map of the check folder in both directions (section 14.3). The request keeps the snapshot that it took, the line index of its text and the generated file that its question used, and its answer is made and converted with them (`editors-and-lsp.md`, section 2.5, rule 6, and section 4.5).
   - The end of a tier-2 job or a stage-B job: keep its diagnostics with the texts that they were made for, and send `workspace/diagnostic/refresh`, so the editor pulls again.
5. **Shutdown.** `shutdown` is answered; then the loop waits for `exit`. `exit` ends the loop with exit code 0 after `shutdown`, else with 1. When the input ends before `exit`, the loop ends with exit code 1 (`editors-and-lsp.md`, section 2.1, rule 4). When the loop ends, the server stops its engines (`editors-and-lsp.md`, section 4.2, rule 7). A panic of section 16, rule 4 (c) or (d) ends the loop with exit code 3.
6. **Tier 2.** A tier-2 job takes the current snapshot of one workspace and the open files whose owner is its root package (`editors-and-lsp.md`, section 2.6, rule 4), and calls `build` with `Goal::Copies` and `Files::One` for each open file. It runs on its own thread, so the loop answers requests while it runs. The memo cells of the snapshot are shared with the workspace, so the work of the job also serves the later requests.

The loop converts every position at the border with the `LineIndex` of the text of the snapshot (section 5.7). Tier 1 of a source file is the diagnostics of steps 1 to 3 of that file. After an edit of one function body only steps 1 and 3 of the file run again, inside the 50 ms of TEST4 (TOOL7; section 12.5). Tier 1 of a `canoa.json` is the diagnostics of the project model on it. The scenes of the language server call `serve` with `Idle::Manual` on one end of `Connection::memory()` of `lsp-server` (TEST2; `editors-and-lsp.md`, section 5.1).

### 13.5 The service loop

`canoa_lsp::run_service` serves the Vite plugin and the Bun loader (TOOL10). It uses the transport of the language server: JSON-RPC with `Content-Length` frames on standard input and output, without the initialize handshake. One thread owns the workspace. `npm-and-vite.md` gives the fields of the messages.

1. **Start.** The project is the root `canoa.json` of the current folder, where the client started the service; with no `canoa.json` there, the service exits with 2 and does not search the folders above (TOOL10; `npm-and-vite.md`, section 5.1, CD-npm-15). Read the project files and the sources with `canoa_host`, call `set_text` for each, and call `set_missing_folders` with the `Package::source` of each folder of `Sources::missing` (section 12.2). Run `build` with `Files::All` and `Goal::Facts` with no recorded text: steps 1 to 4 for the whole project, because the facts need every body (TOOL10). When the root `canoa.json` has a `ts` target and that build has no error, run `build` with `Files::All` and `Goal::Emit` for TypeScript, the `platform` of the `ts` target and `--debug`, and write the declaration mirror of its `tool_files` with a write plan (`npm-and-vite.md`, section 5.5, CD-npm-23). A `Goal::Facts` build has no step 7, so it cannot give the mirror. A `project` request answers from the current workspace: the packages of the project model, the server platform, the list `optimize`, and the errors of the project model and of a `build` with `Files::All` and `Goal::Facts`, which for the first `project` is the build of the start (`npm-and-vite.md`, section 5.4.1).
2. **`transform`** of a file, with the platform and the mode that the plugin takes from Vite (TOOL10): run `build` with `Files::One(file)` and `Goal::Emit` for TypeScript, that platform, that mode and `EmitOptions::vite`. The answer holds the JavaScript (`canoa_emit_ts::javascript`), its Source Map v3 (section 11.6) and the diagnostics of the file. The first `transform` or `runtime` of a pair of platform and mode first runs `build` with `Files::All` for that pair, and the pair is then in use. The module outputs of that build are the base of the pair for point 3. When its step 7 ran, its runtime file is the runtime of the base, the module `virtual:canoa/runtime` (TGT6). A build with `Files::One` never changes the base. A `runtime` request answers the runtime file of the last build of the pair in which step 7 ran, which is the runtime of the base, or the error -32001 when no build of the pair ran it (`npm-and-vite.md`, section 5.4.3, CD-npm-20).
3. **`update`** of a file: `set_text`, or `remove` when the text is `null`; an `update` of a `canoa.json` loads the build unit again. `npm-and-vite.md`, section 5.4.4, steps 1 to 3 give these cases and the cases in which an `update` builds nothing and answers an empty `changed`. When those steps do not stop it, then for each pair in use: run `build` with `Files::All` and `Goal::Emit`, and compare it with the base of the pair. `changed` lists the modules whose JavaScript text (`canoa_emit_ts::javascript`) differs from the base or that only one of the two has, each file that has an error in the new build, and `virtual:canoa/runtime` when step 7 ran and gave a runtime that differs from the runtime of the base or the base has none; the paths are sorted by bytes, each one time (TOOL10). The module outputs of the new build become the base of the pair, also when the build has an error; the runtime of the base changes only when step 7 ran. Last, write the declaration mirror by `npm-and-vite.md`, section 8.3: a build with an error leaves it as it is. (CD-architecture-43; `npm-and-vite.md`, CD-npm-21)
4. **`shutdown`** ends the loop with exit code 0. The end of the input before `shutdown` ends it with exit code 1.

Each request is answered inside the catch of section 16. A panic inside a step is the diagnostic CN0001 in the answer, and a panic outside the steps gives the error answer `InternalError` (-32603). A panic outside the steps while `update` changes the workspace, or outside every request, ends the loop with exit code 3 (section 16, rule 4). After every other panic the service goes on (TOOL12).


## 14. Span maps

A span map ties ranges of an output file to ranges of its source (TOOL11). The printer writes it while it prints; nothing reads the output text to find positions.

### 14.1 The data

```rust
// crates/canoa_ir/src/lib.rs, continued: origins, the code writer and span maps
use canoa_base::Span;

/// Where a piece of IR comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// A construct of the source, at this span.
    Source(Span),
    /// Made by the compiler for the construct at this span.
    Made(Span),
    /// Raw target text or an entry of an `extern type`, printed byte for byte from this span (FFI3, FFI11).
    Raw(Span),
    /// A host reference (TOOL11): a check line or check function, the name of a host function in an import,
    /// the TypeScript specifier of `host.ts`, or a wrapper with the catch of ERR5.
    /// The span is the name of a host-form `extern fn` (FFI11; `language/interop.md`, section 12.3).
    Host(Span),
}

/// Every printer writes through this, so every output file of every target has a span map (TOOL11).
pub struct CodeWriter { text: String, entries: Vec<MapEntry>, type_text: Vec<Span>, unit: &'static str, depth: u32 }

impl CodeWriter {
    /// `unit` is the text of one level of indentation, a constant of each printer.
    pub fn new(unit: &'static str) -> CodeWriter {
        CodeWriter { text: String::new(), entries: Vec::new(), type_text: Vec::new(), unit, depth: 0 }
    }
    /// Text as it is. Raw target text goes through here byte for byte, line ends included.
    pub fn text(&mut self, s: &str) { self.text.push_str(s); }
    /// A line end, then the indentation of the current level.
    pub fn newline(&mut self) {
        self.text.push('\n');
        for _ in 0..self.depth {
            self.text.push_str(self.unit);
        }
    }
    pub fn indented(&mut self, f: impl FnOnce(&mut CodeWriter)) {
        self.depth += 1;
        f(self);
        self.depth -= 1;
    }
    /// Records one entry for the text that `f` writes. An entry is pushed before the entries
    /// inside it, so the map comes out sorted. An entry for no text is dropped.
    pub fn mapped(&mut self, origin: Origin, f: impl FnOnce(&mut CodeWriter)) {
        let (source, kind) = match origin {
            Origin::Source(span) => (span, MapKind::Source),
            Origin::Made(span) => (span, MapKind::Made),
            Origin::Raw(span) => (span, MapKind::Raw),
            Origin::Host(span) => (span, MapKind::Host),
        };
        let index = self.entries.len();
        let start = self.len();
        self.entries.push(MapEntry { out: Span { start, end: start }, source, kind });
        f(self);
        let end = self.len();
        if end == start {
            self.entries.truncate(index);
        } else {
            self.entries[index].out.end = end;
        }
    }
    /// TypeScript only: text that the JavaScript flavour replaces with spaces (TGT2).
    pub fn type_text(&mut self, f: impl FnOnce(&mut CodeWriter)) {
        let index = self.type_text.len();
        let start = self.len();
        self.type_text.push(Span { start, end: start });
        f(self);
        let end = self.len();
        if end == start {
            self.type_text.truncate(index);
        } else {
            self.type_text[index].end = end;
        }
    }
    pub fn finish(self, path: Box<str>) -> OutputFile {
        OutputFile { path, text: self.text, map: SpanMap { entries: self.entries }, type_text: self.type_text }
    }
    fn len(&self) -> u32 { u32::try_from(self.text.len()).expect("an output of more than u32::MAX bytes") }
}

#[derive(Clone, PartialEq, Debug)]
pub struct OutputFile {
    /// Relative to the output folder, with `/`.
    pub path: Box<str>,
    pub text: String,
    pub map: SpanMap,
    /// Sorted ranges of TypeScript-only text; empty for every target except TypeScript.
    pub type_text: Vec<Span>,
}

/// Sorted by `out.start`, then by `out.end` from the largest. Two ranges nest or are apart.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct SpanMap { pub entries: Vec<MapEntry> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MapEntry { pub out: Span, pub source: Span, pub kind: MapKind }

/// The four kinds of TOOL11: source, made by the compiler, raw text and host reference.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapKind { Source, Made, Raw, Host }

impl SpanMap {
    /// The innermost entry that contains the output offset (`language/interop.md`, section 12.3).
    /// Entries come in preorder, so the innermost one is the last that starts at or before the offset and contains it.
    pub fn find(&self, out_offset: u32) -> Option<&MapEntry> {
        let after = self.entries.partition_point(|entry| entry.out.start <= out_offset);
        self.entries[..after].iter().rev().find(|entry| entry.out.contains(out_offset))
    }
}
```

Rules (TOOL11):

1. **Every output file has a map:** each module file of step 6 and each project file of step 7. The runtime and the other text of a project file have no entry.
2. **An entry** is a range of the output, a range of the source, and a kind. The kinds are those of TOOL11: source (`Source`), made by the compiler (`Made`), raw text (`Raw`) and host reference (`Host`). FFI11 gives the place of an error of a target tool for each kind (section 14.3).
3. **One source file.** Every source range of a map is a range of the source file of its output file, the file that the header line names. Code that comes from another file, for example the JSON codec of a type of another module (TOOL2), is `Made` with the span of the first node of this file that needs it (`ir.md`, section 4.1, rule 6). (CD-architecture-44)
4. **Order.** Entries are sorted by the start of the output range, then by its end from the largest. Two output ranges nest or are apart, because `mapped` calls nest. So the order is the preorder of the nesting.

### 14.2 How a printer writes a map

1. `lower` gives each IR node an `Origin` (TOOL11, FFI11). `legalize` gives a node that it makes `Made`, with the span of the node that it replaces. The origins:
   - `Source` for a construct of the source, with its span. Code printed from a Canoa construct has the span of that construct: the conversion of a foreign value to a Canoa type (FFI5a, point 3), and the entry conversion of the result of a host-form `extern fn`, which has the span of the call (FFI9, rule 5). Every node of the generated function around inline text, outside the text, is `Source` with the span of the name of the `extern fn`, the entry conversion and the catch of ERR5 included.
   - `Made` for other code that the compiler adds (a temporary, a copy, a derived function, a check bit).
   - `Raw` for raw target text (FFI3) and for the entries of an `extern type`.
   - `Host` for the host references of TOOL11, with the span of the name of the `extern fn`: a check line or check function, the name of a host function in a generated import, and the whole wrapper `cn_x_<name>` with the catch of ERR5. The specifier of a generated import of `host.ts` is `Host` with the span of the name of the first host-form `extern fn` of the module.
2. A printer writes the text of each IR node that has an origin inside one `mapped` call. It writes every other byte with `text` and `newline`. It never computes an offset itself.
3. The TypeScript printer wraps in `type_text` (section 11.6) every range of text that only TypeScript has: each type annotation, from its `:` to the end of the type; each type parameter list and type argument list, with `<` and `>`; each type declaration, from its `export` (or from `type` when it is not exported) to the `;` that ends it; each `import type` and `export type` declaration, from `import` or `export` to its `;`; the `as` and the type of an assertion (`as HTMLInputElement`); the `satisfies` and the type of a check line (FFI2); the `!` of a non-null assertion; and the `?` of an optional parameter with its annotation. No name has the inline mark `type` inside braces (TGT2, FFI4), so the JavaScript flavour blanks no comma inside braces. Raw text (FFI3) is printed byte for byte and never read, so no range of it is marked. `../targets/typescript.md`, section 15.1 shows each range (CD-ts-44).
4. **Position comments** (TOOL11). A printer writes one comment line before each item that it writes at the top level of a file (a function, a type, a constant, a variable), made items included, and before each function or method that it writes inside a type. The line is `//`, a space, the workspace path of `FileIr::source`, `:`, and the line of the start of the origin of the item, from 1: `// src/todo.cn:12`. It stands before the attributes and the doc comment of the item. A field, a variant, an enum case, an import and a statement get no comment line. `lower` copies the line starts of `FileHir::lines` into `FileIr::source`, and the printer finds the line of the origin there. Native editors show this line next to "go to definition" (`../language/interop.md`, section 10.3). All four printers write it. (CD-architecture-45)

A sample. For this source:

```canoa
// src/greet.cn
export fn greet(name: string): string {
  return `hello ${name}`
}
```

the TypeScript printer writes this text, after the header line:

```ts
// src/greet.cn:2
export function greet(name: string): string {
  return `hello ${name}`;
}
```

The map holds, among others, a `Source` entry from the output range of the whole declaration to the source range of the whole declaration, a `Source` entry from `name` in the parameter list to `name` in the source, and a `Source` entry for the template. The `type_text` ranges cover `: string` twice. The comment line and the `;` have no entry of their own: they are inside the entry of their declaration or outside every entry.

### 14.3 From an output position to a Canoa position

`SpanMap::find` does a binary search for the last entry that starts at or before the offset, then walks back to the first entry that contains the offset. In preorder that entry is the innermost one: the smallest range that contains the offset (`../language/interop.md`, section 12.3, step 4). The kind of the entry gives the result:

| The entry | The Canoa position | The diagnostic |
| --- | --- | --- |
| `Source` | the source range of the entry | the error or the warning of the target tool (CN4601 or CN4602), with its native code and the first note that names the tool (`tsc`, `rustc`, `swiftc`, `kotlinc`; section 5.5) |
| `Raw` | the offset `source.start + (offset - out.start)`: raw text is printed byte for byte | the same, with a label that names the `extern` declaration, or the raw block, that holds the text (FFI11) |
| `Host` | the name of the `extern fn` | "The host function ... does not match `extern fn` ..." of `../language/interop.md`, section 12.3 |
| `Made` | the source range of the entry | CN0002, with a request to file a bug (TOOL11) |
| no entry | the start of the source file of the output file; for a project file, the start of the root `canoa.json` | CN0002 |

`map_tool_errors` (section 12.7) applies this table to each error of a target tool. It first asks `file_of` about the file of the error. For `ToolFile::Native` the error keeps its file. The line and the column become an offset of that text, with the units of the tool and the clamps of `../language/interop.md`, section 12.3, step 2, and the place is `ToolPlace::Native`. A native file has no map entry, so it never gives CN0002. For `ToolFile::Generated`, the output text that turns a line and a column into an offset is the text of `Built::outputs`: the same sources and options give the same bytes (TOOL12), so the text equals the file that a build hook wrote.

**The other direction** (TOOL7, step M7). The TypeScript engine needs the position in the check folder of a Canoa offset `o`. The lookup scans the map for the shortest `Source` or `Raw` entry whose source range holds `o` or ends at it (`source.start <= o <= source.end`); on a tie, the one that holds `o`; when entries still tie, the last of them in the order of the map: of two entries whose output ranges nest, that is the inner one (section 14.1; `editors-and-lsp.md`, section 4.5, CD-editors-53). So the end of a word, where a completion asks, still finds the entry of the word. For a `Raw` entry, and for an entry whose two ranges have the same length (a name printed as written), the output offset moves by the same distance. Else, when the output of the entry ends with the source text from the start of the word at `o` to the end of the entry, the offset counts from the end: `.append` of `page.append` is found in `cn_get_page().append`. Else it is the start of the output range when the word starts the entry, and there is no position when it does not. A scan is enough: the engine asks one position for each request.

### 14.4 The map files of Rust and Kotlin

Rust and Kotlin maps are files under `.canoa/maps/` (TOOL11). For an output file at the path `p` of the target `t`, the map is the file `.canoa/maps/<t>/<p>.json`:

```json
{"version":1,"source":"src/todo.cn","entries":[[0,412,0,388,0],[37,41,30,34,0],[120,131,96,101,1]]}
```

Each entry is `[out start, out end, source start, source end, kind]`, in the order of the map. The kind is 0 for `Source`, 1 for `Made`, 2 for `Raw` and 3 for `Host`. `canoa_project::json` writes the file. The folder `.canoa/maps/<t>/` has a manifest of its own (PRJ6), so the map of a removed module is removed. (CD-architecture-46)

`canoa build` writes the map files, and so does a build hook (`../language/interop.md`, section 12.3). The compiler itself reads the maps of `Built` in memory (section 14.3); the files serve the readers outside the process.

### 14.5 The readers

| Reader (TOOL11) | The map that it reads |
| --- | --- |
| the Source Map v3 of TypeScript and JavaScript | the map of the TypeScript output, with the JavaScript text (section 11.6) |
| stage B and `canoa check --compile` (FFI11) | the maps of `Built::outputs` of the build that wrote the checked files |
| the TypeScript engine in the editor (TOOL7, step M7) | the map of the check folder, in both directions |
| `#sourceLocation` lines in Swift **[next]** | the origins of the IR; the Swift printer writes the lines |

## 15. Determinism

The same sources and options give the same bytes, with any number of threads and on every host (TOOL12). "Bytes" means every output file, every tool file and every list of diagnostics. The rules:

1. **The inputs.** An output is a function of the texts given to `set_text` and of the request. The core reads no clock, no environment variable and no file (section 2).
2. **No hash order.** An `FxHashMap` or an `FxHashSet` finds values. Every list that reaches an output, a diagnostic or a key is in source order, in path order, or sorted by a key of its data. Code that walks a hash map sorts the result before it uses it.
3. **No order of ids.** The numbers of `FileId` depend on the order in which a client gives the files (section 5.1). So no output depends on them: an order that reaches an output uses workspace paths and positions. The same holds for every number that depends on a run: a summary generation, a thread. (CD-architecture-47)
4. **Names made by the compiler** carry numbers in source order: temporaries and labels for each function, made functions such as `cn_show_3` for each file (TOOL12, section 11.2). A name never holds a byte offset (TOOL13), a hash or a counter of the process.
5. **Paths.** No output holds an absolute path. Paths in outputs, in tool files and in the header line of PRJ6 are relative, with `/` (CD-architecture-1).
6. **Line ends.** Generated text uses `\n` on every host. Raw target text keeps its own bytes. (CD-architecture-48)
7. **Numbers.** A number literal keeps its text from the lexer to the printer (section 7.2). No output passes a number of the program through the floating-point formatting of the host.
8. **Parallel work.** `par_map` returns the results in the order of its input (section 5.8). A memo cell gives the value that its key fixes, whoever asks first (section 12.2).
9. **Diagnostics** are sorted in the order of section 5.5: path, start, end, code, message (TOOL12).
10. **The version.** The manifest names the version of the compiler (PRJ6); no generated file does. So a new compiler that prints the same code changes no generated file.

The tests:

- A build with 1 thread and a build with all threads give the same bytes (TEST2). The same test gives the files to `set_text` in the reverse order and compares the bytes again (rule 3).
- The snapshot tests of TEST2 run on the three hosts of TEST6, so a difference between hosts fails CI.

## 16. Internal errors

A panic inside a step is caught for each file and for each request, and becomes CN0001 on that file. A panic in a project step (2, 4 or 7) has no file, so it becomes CN0001 at the start of the root `canoa.json`. `canoa` then exits with 3 (TOOL5). The language server and the build service go on (TOOL12).

1. **The catch.** `canoa_project` calls each step function inside `std::panic::catch_unwind`, with `AssertUnwindSafe`. A step is pure and changes no input, so a panic leaves no value half changed.
2. **CN0001.** A caught panic gives one diagnostic with the code CN0001, with an empty span at the start of the file. Its message names the step and holds the text of the panic. A note asks the user to report the bug with the version of the compiler. The file is the file of the step; for a project step (2, 4 or 7), it is the root `canoa.json` (TOOL12).
3. **Fallback outputs.** The memo cell keeps a fallback output and the CN0001, like any output, so the same key does not panic again:

   | Step that panicked | Fallback | Why |
   | --- | --- | --- |
   | 1 (`parse`, `lower_hir`) | a `Parse` with one `ErrorToken` for the whole text inside one `ErrorNode`; a `FileHir` with no item and an empty summary | the other files are checked |
   | 2 (`resolve`) | none: `build` ends after the diagnostics of step 1 and the CN0001 | step 3 with no signatures would report every name |
   | 3 (`check`) | a `FileTypes` with the type `Error` everywhere, no diagnostic of its own, and conservative local facts | the facts of the other files stay right |
   | 4 (`solve_facts`) | `Facts` with no entry in `fns` and every key of the local facts in `reach_error`: every function gets the conservative facts (section 10), and no warning reads them (MOD7) | the facts are still correct (G11) |
   | 5 and 6 (`lower`, `legalize`, `emit`) | no IR and no output for the file | the build has an error, so it writes nothing |
   | 7 (`project_files`) | no project file | the same |

   CN0001 is an error, so a client writes no output of that build (section 12.4). (CD-architecture-49)
4. **Panics outside the steps.** A panic outside the steps is a bug of the compiler too (TOOL5). Its message is "The compiler failed outside the steps: <panic text>. This is a bug of Canoa. Report it with the version `<version>` of `canoa`.", where <panic text> and <version> are those of CN0001 (`../language/diagnostics.md`, section 7.9). The place of the panic decides what follows (TOOL12). (a) The loops of `canoa_lsp` answer each request inside a second catch. A panic there answers the error `InternalError` (-32603) with the message, and the loop goes on. (b) A tier-2 job and a stage-B job (section 13.4) run inside a catch too. A panic there ends the job with no diagnostics. The loop keeps that result for the texts of the job like any result, so it does not start the same job again for the same texts. (c) A panic while a loop changes its workspace (`set_text` outside step 1, `set_not_utf8`, `remove`, or a new load of the build unit) is caught too, also inside a request: the loop writes the message to standard error and ends with exit code 3, because the workspace may be half changed. This covers the start of both loops (section 13.4, point 1; section 13.5, point 1), the text events of the language server (section 13.4, point 4) and the change of the workspace in `update` (section 13.5, point 3). (d) Every thread that `canoa_lsp` starts runs its body inside a catch. A panic in a thread other than a job thread sends the message to the loop through the event channel, and the loop ends as in (c). A panic in a loop outside every request and every job ends it as in (c) too. (e) `canoa_cli::main` runs each command inside a catch, `lsp` and `service` included, and gives the exit code of a loop to the process. A panic that reaches it prints the failure `internal` with the message (`cli-and-projects.md`, section 14.2) and exits with 3. So no panic ends the process with the status 101 of Rust.
5. **The panic setting.** The release profile keeps `panic = "unwind"`, the default: `panic = "abort"` would end the process at the first panic (section 18.2). The default panic hook stays. It prints the place of the panic on standard error, which is the log of the language server.
6. **Stack overflow.** A stack overflow is not a panic, and no catch can stop it. The depth bound of the parser (section 6.3) and the stack size of section 5.8 keep every walk inside its stack.
7. **CN0003.** A diagnostic of a declaration file is a bug of the compiler (`../language/prelude-and-std.md`, section 2.1). `build` reports it with the code CN0003, at its own file and span, with the old code in front of the message. The tests of `canoa_check` check the ten files and expect no diagnostic.
8. **CN0002** comes from the mapping of target errors (section 14.3), not from a panic.
9. **The tests.** The mutation test of TEST2 changes the files of the corpus with a fixed seed and asserts that no step panics or hangs.

## 17. Budgets and the linear-time contract

TEST4 gives the budgets of the compiler, on a generated project of 100,000 lines in 500 modules, with 8 cores. The design gives each budget a reason to hold:

| Budget (TEST4) | Value | What the design does for it |
| --- | --- | --- |
| a cold `canoa check`, steps 1 to 3 | 0.5 s | steps 1 and 3 run in parallel (section 5.8); step 2 reads summaries only. The lexer of E5 runs at 461 MB/s, so 100,000 lines lex in about 10 ms |
| a cold `canoa build` of one target | 1 s | steps 5 and 6 run in parallel; a file without `#if` has one IR for all targets (section 11.1) |
| from an edit of one function body in a file of 2,000 lines to the diagnostics of that file | 50 ms | steps 1 and 3 of that file only: the summary stays `==`, so every other check stays valid (section 12.5) |
| the facts step | 10 ms | the components of MOD7, callees first: E7 measured 3.3 ms for 20,000 functions, against 48,953 ms for a plain worklist |
| peak memory | 500 MB | 6 bytes for each token and 16 for each node (section 6); one interner for each file; at most 8 IRs and 8 outputs for each file (section 12.1) |
| one `transform` of the service | set from the first measurement | steps 5 and 6 of one file, behind memo cells |

The stages of plain `canoa check` are outside the 0.5 s (TEST4).

**The benchmark.** `crates/canoa_project/benches/compiler.rs` is a Cargo bench with its own `main`. It makes the generated project in memory with a fixed seed, gives it to a workspace, and measures the budgets in one process: a cold check, a cold build, the edit (a `set_text` of one body, then `build` with `Files::One` and `Goal::Check`), `solve_facts` alone, and the peak memory. It reads the peak memory of the process from `VmHWM` in `/proc/self/status` on the Linux machine of TEST4. `--timings` of every command prints the time of each phase that the client runs (TOOL5); the client measures it with `canoa_host::Stopwatch` around its calls, so the core reads no clock. CI runs the benchmark on the fixed class of machine of TEST4 and fails on a loss of 10%. The same run compares the static musl build with a glibc build (TEST4). (CD-architecture-50)

**The linear-time contract** (TEST4). For each of the four hard inputs of `testing.md` (many reads of a `let` in a loop, deep nesting, nested calls, a long chain of operators), the time grows at most as the size, by the measure of TEST4 (`testing.md`, section 12.7). The POC broke it on each of them: 8,000 reads of a `let` in a loop took 33 s, because each read walked the whole loop body. The design keeps every step linear:

1. Each loop of the lexer and the parser consumes input (TOOL6).
2. No step does work for each pair of nodes. A question about a place, such as "is it changed between here and there", is answered from the control-flow graph of step 3 in one pass over the graph, never by a walk of the body for each read.
3. Each fixpoint runs over a lattice of fixed height with a worklist, so each node is visited a bounded number of times: the capabilities of step 2, the facts of step 4, the liveness of the ownership pass.
4. Step 3 checks each expression one time with its expected type. It never checks a subtree again to try another way: the POC did that for overloaded calls, and the time doubled with each level.
5. A walk recurses only over the depth of a tree, which the parser bounds (section 6.3). A list of the source stays a list in the HIR and the IR (section 19).
6. A step keeps its data small. When the data of a file leave a cache of the processor, each access costs more, and a step whose number of instructions is linear still breaks the measure. So an IR expression has at most 64 bytes and a statement at most 160; a large part, for example the arguments of a call, stands in a box. The list of the parts of a node allocates only from the fourth part on.

Deep nesting, nested calls and chains of operators stay at or below `MAX_DEPTH` levels, because each level and each link of a chain counts (TOOL6); a deeper input is a syntax error. So the inputs of these three kinds grow in depth up to `MAX_DEPTH`, and in number side by side (TEST4).

## 18. The repository

### 18.1 The folder tree

The product repository `canoa/` has this shape. A folder that exists in the skeleton today and is not in the tree goes away (rule 5 of section 18.3).

```text
canoa/
  Cargo.toml              the Cargo workspace (section 18.2)
  Cargo.lock              committed (TOOL4)
  clippy.toml             the lists of section 19, rule 2
  deps.txt                the third-party packages (section 4.3)
  crates/
    canoa_base/
    canoa_syntax/
    canoa_fmt/
    canoa_check/
      prelude/            the ten declaration files (CD-prelude-1)
    canoa_ir/
    canoa_lower/
    canoa_emit_ts/
      runtime/            the runtime source of TypeScript (TGT6)
    canoa_emit_rust/
      runtime/            the runtime source of Rust
    canoa_emit_swift/
      runtime/            the runtime source of Swift
    canoa_emit_kotlin/
      runtime/            the runtime source of Kotlin
    canoa_project/
      benches/compiler.rs the compiler benchmark (section 17)
      templates/          the files of `canoa new` and `canoa init` (PRJ3)
    canoa_ide/
    canoa_host/
    canoa_lsp/
    canoa_cli/
    canoa_conformance/
  tests/
    conformance/          the `run` cases and `skip.json` (TEST1)
    check/                the `check` cases (TEST2)
    format/               the formatter cases (TEST2; `testing.md`, section 3.5)
    random/               the seeds of the random programs (TEST7; `testing.md`, section 8.3)
    gates/                the gate lists (`testing.md`, section 15)
  benchmarks/
    budgets.toml          the budgets of the workloads (TEST4)
    <workload>/           one Canoa program and one hand-written program for each target (TEST4)
  examples/               the examples of TEST5
  editors/                vscode/ and zed/ (TOOL8)
  grammars/               tree-sitter-canoa/ (TOOL8)
  npm/                    the npm packages (TOOL9)
  website/                the documentation and the page of each code (TOOL5)
  labs/                   the labs (ROAD, rule 3)
  spec/                   this specification
```

Each crate has the usual Cargo shape: `Cargo.toml`, `src/lib.rs` (`src/main.rs` for `canoa_cli` and `canoa_conformance`), and its tests next to its code.

### 18.2 The Cargo workspace

```toml
[workspace]
resolver = "3"
members = ["crates/*"]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.98"

[workspace.dependencies]
rustc-hash = "2.1.4"
unicode-ident = "1.0.27"
serde = { version = "1.0.229", features = ["derive"] }
serde_json = "1.0.154"
lexopt = "0.3.2"
annotate-snippets = "0.12.18"
notify = "9.0.0"
lsp-server = "0.10.0"
gen-lsp-types = "0.11.0"
expect-test = "1.5.1"
canoa_base = { path = "crates/canoa_base" }
canoa_syntax = { path = "crates/canoa_syntax" }
canoa_fmt = { path = "crates/canoa_fmt" }
canoa_check = { path = "crates/canoa_check" }
canoa_ir = { path = "crates/canoa_ir" }
canoa_lower = { path = "crates/canoa_lower" }
canoa_emit_ts = { path = "crates/canoa_emit_ts" }
canoa_emit_rust = { path = "crates/canoa_emit_rust" }
canoa_emit_swift = { path = "crates/canoa_emit_swift" }
canoa_emit_kotlin = { path = "crates/canoa_emit_kotlin" }
canoa_project = { path = "crates/canoa_project" }
canoa_ide = { path = "crates/canoa_ide" }
canoa_host = { path = "crates/canoa_host" }
canoa_lsp = { path = "crates/canoa_lsp" }

[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
dbg_macro = "deny"
todo = "deny"
print_stdout = "deny"
print_stderr = "deny"
disallowed_methods = "deny"
disallowed_types = "deny"

[profile.release]
lto = "fat"
codegen-units = 1
strip = "symbols"
```

The manifest of a crate takes everything from the workspace and lists only the crates of its column in section 4.1:

```toml
[package]
name = "canoa_syntax"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[dependencies]
canoa_base.workspace = true
unicode-ident.workspace = true

[dev-dependencies]
expect-test.workspace = true

[lints]
workspace = true
```

Rules:

1. **The compiler version** is the `version` of the workspace. The manifest of PRJ6 takes it from `env!("CARGO_PKG_VERSION")`.
2. **The Rust version.** `rust-version` is 1.98, the version that TGT3 gives the generated Rust, so one Rust toolchain serves both. CI builds the compiler with 1.98 and with the current stable; there is no `rust-toolchain.toml`. (CD-architecture-51)
3. **The binary.** `canoa_cli` declares `[[bin]] name = "canoa"`. The linux packages are static musl builds (TOOL9).
4. **The release profile** gives one optimized unit for the whole program. It keeps `panic = "unwind"` (section 16).
5. **The lints** are those of section 19. `canoa_cli` and `canoa_conformance` allow `print_stdout` and `print_stderr` with an attribute at their crate root.
6. These manifests were checked with `cargo metadata` of cargo 1.100.1.

### 18.3 Embedded files

1. **A crate embeds only files inside its own folder.** It uses `include_str!`, or `include_bytes!` for a binary file (the `gradle-wrapper.jar` of the templates, `cli-and-projects.md`, section 4.13), with a path relative to the source file that embeds them. So each crate builds alone, and `cargo package` sees every file. (CD-architecture-52)
2. **The declaration files** live in `crates/canoa_check/prelude/`, with the names of the table of `../language/prelude-and-std.md`, section 2.1 (CD-prelude-1). `declaration_files()` (section 10) returns them in the order of their file ids.
3. **The runtimes** live in `crates/canoa_emit_<target>/runtime/` (TOOL3, TGT6). The target chapters list their content. `project_files` writes the parts that the module records need.
4. **The templates** of `canoa new` and `canoa init` live in `crates/canoa_project/templates/<template>/` (PRJ3). A list in `canoa_project` embeds each file. A test reads the folder and fails when the list misses a file or names a file that does not exist. The `Cargo.toml` of a template is stored as `Cargo.toml.in`, because `cargo package` leaves out a subfolder with a `Cargo.toml`.
5. **No root folders for `runtimes/` and `std/`.** The skeleton has them. The runtime sources live in the emitters (TOOL3), and the `std` declarations live in `canoa_check` (CD-prelude-1); `std` has no body in Canoa (`../language/prelude-and-std.md`, section 2.1). So the two folders are removed. (CD-architecture-53)
6. **Generated lists.** The keyword and operator lists of the editor grammars are committed under `editors/` and `grammars/`. The tests of `canoa_syntax` write them (section 6.1).

## 19. Rules for compiler code

1. **No `unsafe`.** Every crate has `unsafe_code = "forbid"`. The compiler calls no C code (TOOL1), so it needs no unsafe code.
2. **Only the host touches the machine.** No crate except `canoa_host` touches a file, a process, a clock, the environment or the network (TOOL3: the host layer is the only code that touches files and processes). The Clippy lints `disallowed-types` and `disallowed-methods` check this border, and CI runs Clippy with them as errors (TOOL3). The root `clippy.toml` lists under the two lints every type and function of `std::fs`, `std::env` and `std::net`, the process types `std::process::Command` and `std::process::Child`, and the clocks `std::time::Instant` and `std::time::SystemTime`. Only `canoa_host` allows the two lints, at its crate root; the benchmark of section 17, which is not shipped, allows them at its own root (TOOL3).
3. **No global state.** A `static` holds constant data only: a table or an embedded text. No `static` holds a lock, a cell or an atomic, and no crate uses `thread_local!`. There is no global interner and no registry (TOOL13). State lives in values that functions take and return: the workspace, a snapshot, the interner of a file.
4. **Errors.**
   - A mistake in the program is a `Diagnostic` in the output of a step (section 5.5). It is never `Err` and never a panic.
   - A failure of the machine is a `HostError` (section 13). Only `canoa_host` and the clients handle it.
   - A broken invariant of the compiler is a panic: `expect` with a message that states the invariant, or `unreachable!` with a reason. The catch of section 16 turns it into CN0001.
   - No crate adds an error library (TOOL4).
5. **Names.** The code uses the words of this specification: `Slot`, `Snapshot`, `Summary`, `Signatures`, `Facts`, `Origin`. A step function is a verb: `parse`, `lower_hir`, `resolve`, `check`, `solve_facts`, `lower`, `legalize`, `emit`, `project_files`. An id type ends in `Id` and is declared with `ids!` (section 5.2). Everything else follows the naming rules of the Rust API guidelines.
6. **Depth.** A walk can recurse over the depth of a tree, because the parser bounds it (section 6.3) and a thread has `STACK_SIZE` bytes (section 5.8). A step never turns a list into a chain of nodes: the items of a block, the arms of a `match`, the parts of a template and the fields of a record stay lists in the HIR and the IR. So no tree of the compiler is deeper than the tree of the source times a small constant. (CD-architecture-55)
7. **Snapshot tests** (TEST2). Each crate tests its own steps with `expect-test`: tokens, trees, diagnostic values, IR, and the generated code of one construct at a time, never a whole program. A test calls the pure function of the step and compares the `Debug` form or the printed text with an inline `expect![[...]]`. `UPDATE_EXPECT=1 cargo test` writes the new snapshots, and the review reads the difference. A generated file uses `expect_file!` (section 6.1).
8. **Format and lints.** CI runs `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` on every change.
9. **What a new feature adds.** A feature lands on the four targets with its conformance cases in one change, or it does not land (ROAD, rule 1). It adds its parts in the order of the steps of TOOL2, each part with its test:
   1. syntax: the token and node kinds, the parser, the typed view, the rule of the formatter; a snapshot of the tree;
   2. step 1: the HIR form, and for a declaration its form in the summary;
   3. step 2, when the feature changes signatures;
   4. step 3: the types, the events of the control-flow graph and the errors. Each new code gets its row in the code table, a page under `website/errors/` and a case in `tests/check/` (TOOL5);
   5. the local facts, when the feature calls a function, stores a value or changes state (MOD7);
   6. step 5: the IR form, or the lowering into existing forms, with its ownership marks; a snapshot of the IR;
   7. step 6: the rows of the capability table and the rules of `legalize` for a target that cannot print the form; then the four printers, each with a snapshot of the generated code; then the runtime parts (TGT6);
   8. the `run` cases on the four targets (TEST1); an entry of `skip.json` only as `unsupported` with the decision that allows it;
   9. the editor features that the feature needs: hover, definition, completion (TOOL7);
   10. for a speed form: the plain form first, with its cases; the fast form later, behind its benchmark, with a unit test against the plain form (ROAD, rule 4).

## 20. The order of building

### 20.1 M1, the walking skeleton

M1 makes every step of TOOL2 a pure function for a small language: `fn`, `const`, `let`, `int`, `float`, `bool`, `string` and their operators, templates, `if`, `while`, `for` over a range, calls, `export` and named imports between the modules of one package, `print`, `assert`, `trap`, and `int.div`, `string.count`, `int.MAX`, `float.NaN` and `float.Infinity` (ROAD). A program of that language:

```canoa
export fn main() {
  const limit = 5
  let total = 0
  for (const i of 0..<limit) {
    total += i
  }
  print(`total: ${total}`)
  assert(total == 10, "the sum of 0 to 4")
  if (total > 100) {
    trap("too large")
  }
}
```

The order of work inside M1 (CD-architecture-56):

1. **Lab L5**, the cost of the suite: the first task of M1 (ROAD, rule 3).
2. **The workspace of section 18** with every crate of section 4, empty, with its manifest, the lints, `deps.txt`, and CI on the hosts of TEST6, with the build of the core for `wasm32-unknown-unknown` (TOOL3). The borders exist before the code.
3. **`canoa_base`**, whole (section 5).
4. **`canoa_syntax`** for the forms of M1: the lexer, the parser, the tree, the views, `export` and named imports between modules of one package, and the test that the tree prints the text back (TEST2).
5. **`canoa_check`:** step 1, step 2, and step 3 for the language of M1, with the codes of its errors. The prelude text declares what M1 uses: `print`, `assert`, `trap`, the operators of the four types, and the five members `int.div`, `string.count`, `int.MAX`, `float.NaN` and `float.Infinity` (ROAD). Step 3 checks a call of a method on an `int` or a `string` value and the use of a constant of `int` or `float`. The local facts are empty, and `solve_facts` gives the conservative facts: the plain form of ROAD, rule 4.
6. **`canoa_ir` and `canoa_lower`:** step 5 for the forms of M1. The ownership pass is its plain form: a copy at every store (VAL3).
7. **The four emitters:** `CodeWriter`, span maps, the header line, and the runtimes of M1: `print`, the number text of NUM5, the checked arithmetic of `int` with `a.div(b)` (NUM1, NUM2), scalar count and string comparison (STR2, STR5), the trap protocol (ERR2, ERR3), the program entry (MOD3).
8. **`canoa_project`:** the workspace, slots, memo cells, `Snapshot::build` and write plans. The CLI uses the incremental engine from the first day, so every client has one path (TOOL2).
9. **`canoa_host`** (files and `run`) **and `canoa_cli`** with `canoa check` and `canoa build`, the human and JSON forms of the diagnostics, and the exit codes.
10. **`canoa_conformance`** with one native project for each target, the settings of TEST3, the 12 `run` cases and the 5 `check` cases of the gate.
11. **The gate of M1** (ROAD): the cases on four targets on Linux and macOS, the table of 1,000 `float` values, the whole suite under 60 seconds.

### 20.2 The later steps

| Step (ROAD) | The parts of this chapter that it adds |
| --- | --- |
| M2 | the solver of step 4 (section 10), the ownership pass, the test modes `--ownership=off` and `--facts=conservative` (TEST1), `canoa check --copies` |
| M3 | `canoa_fmt` (TOOL6), `canoa fix`, the Source Map v3 files |
| M4 | packages and `canoa.json` (PRJ4), files on disk with write plans and manifests (PRJ6), `canoa watch` (section 13.3), `canoa_ide` and the language server with tier 1 and tier 2 (section 13.4), the recorded API and stage A (section 11.5) |
| M5 | stage B and `canoa check --compile`, with `map_tool_errors` (section 14.3); the Vite service and the JavaScript flavour (sections 11.6 and 13.5) |
| M6 | no new part: the other templates, the grammars, the release |
| M7 | the TypeScript engine: `Child` (section 13.2) and the reverse lookup of section 14.3 |

The place of stage A in M4 is a choice of this chapter: M4 brings the first native callers, and a `public` signature matters from then on (MOD2). (CD-architecture-57)

## 21. Index of the chapter decisions

### 21.1 The chapter decisions

| Id | Rule | Section |
| --- | --- | --- |
| CD-architecture-1 | A workspace path is relative to the folder of the root `canoa.json`, with `/`, and `..` for a dependency outside that folder. It is never absolute. | 1 |
| CD-architecture-2 | Step 2 also takes the import targets of each file, the entry module, the twins of ID2 and the list of configurations, which `canoa_project` makes from the project model. | 3.1 |
| CD-architecture-3 | Now in TOOL2 and FFI11 (R1-021): stage B takes the TypeScript runtime file from step 7. | 3.2 |
| CD-architecture-4 | The order of the exit codes is that of TOOL5 (R1-031). The codes map to its kinds: CN0001, CN0003 and the failure `internal` give the first 3; CN5xxx, a target that `canoa check --compile` could not check, and a host failure give 2; any other error except CN0002 gives 1; CN0002 alone gives the last 3. Plain `canoa check` without a `typescript` package, or without a platform package or a runtime for it, does not exit with 2. | 3.3 |
| CD-architecture-5 | `canoa_conformance` runs both the `run` cases and the `check` cases. | 4.1 |
| CD-architecture-6 | `canoa_project::json` replaces every byte of each comment of `canoa.json` outside a string with a space, except `\n` and `\r`, before `serde_json` parses it; an unterminated `/*` is a project error at the `/*`. | 4.3 |
| CD-architecture-7 | `Cargo.lock` is committed, and `deps.txt` lists every third-party package of it; CI fails when the two differ. | 4.3 |
| CD-architecture-8 | `canoa_lsp` holds both loops; its module `service` holds the Vite service and shares the transport. | 4.4 |
| CD-architecture-9 | The declaration files have the ids 0 to 9 and the paths `canoa:<name>`; every other path, `canoa.json` included, gets the next free id at first sight and keeps it. | 5.1 |
| CD-architecture-10 | `Configs::list` is sorted by target (`ts`, `rust`, `swift`, `kotlin`), then by `Platform`, then `debug = false` first. | 5.4 |
| CD-architecture-11 | Diagnostics are ordered by workspace path, start, end, code and message. | 5.5 |
| CD-architecture-12 | The internal codes are CN0001 `internal-panic`, CN0002 `internal-target-error` and CN0003 `internal-declaration-file`. | 5.6 |
| CD-architecture-13 | The thread count is the available parallelism; the determinism test builds with 1 thread and with all threads; there is no flag. | 5.8 |
| CD-architecture-14 | Every thread that runs a step has a stack of 8 MB. | 5.8 |
| CD-architecture-15 | `KEYWORDS` and `OPERATORS` are the one table; a test of `canoa_syntax` writes the generated editor lists with `expect_file!`. | 6.1 |
| CD-architecture-16 | The tree is one vector of 16-byte nodes in postorder, each with its token range and the size of its subtree. | 6.2 |
| CD-architecture-17 | Now in TOOL6 (R2-038): `MAX_DEPTH` is 256 levels, and each link of a chain of binary operators, postfix operations or `else if` counts one level. | 6.3 |
| CD-architecture-18 | Spans live in `SourceIndex`, beside the HIR; a HIR value holds no position. | 7.1 |
| CD-architecture-19 | The summary lists every top-level declaration, the private ones included, and an entry of kind `Impl` before the members of each `impl`, which name it as `owner`; test names go into `tests`; a raw block has no entry. | 7.3 |
| CD-architecture-20 | `Signatures` holds types as `Ty` trees; step 3 interns them into the table of its own `FileTypes`. | 8 |
| CD-architecture-21 | `Facts::get` gives the conservative facts for a key with no entry. | 10 |
| CD-architecture-22 | Step 5 runs one time for each different lowering key; the key holds the branch list, so a file without `#if` has one IR for all targets. | 11.1 |
| CD-architecture-23 | `project_files` reads the module records sorted by module path and writes the runtime, the Rust module tree, the declarations of inline record types (sorted by name, in the file of PRJ7), on Rust and Swift one JSON codec for each list of field names in `ModuleMeta::json_shapes` (CD-ir-46), right after the declaration of its shape type, and the test entry; a project file names `canoa.json` in its header line. | 11.4 |
| CD-architecture-24 | The Rust root file declares `pub mod canoa` with one inline `mod` for each module and for `cn_rt` and `cn_rec`, each holding one `include!`; `cn_rec.rs` is written also when it holds no declaration. | 11.4 |
| CD-architecture-25 | Stage A compares the text that `lower_api`, `legalize` and `print_api` make with `.canoa/api/<target>.txt`, which `canoa build` and `canoa sync` write. | 11.5 |
| CD-architecture-26 | The JavaScript flavour keeps the span map of the TypeScript text; its Source Map v3 is computed from the JavaScript text. | 11.6 |
| CD-architecture-27 | A `MemoSet` keeps up to 8 values, and a new key replaces the oldest. | 12.1 |
| CD-architecture-28 | Step 2 runs in `Workspace::snapshot`, before any request. | 12.2 |
| CD-architecture-29 | Project files and source files share one space of ids and paths; a client gives `set_text` every file that it reads; every workspace has a root `canoa.json`, made by the client when there is none on disk. | 12.2 |
| CD-architecture-30 | The keys of the memo cells are those of the table of section 12.3. | 12.3 |
| CD-architecture-31 | `Goal::Copies` lowers each file for each configured target of the root `canoa.json` and each platform of TypeScript and Kotlin; `Built::irs` holds each different IR with the configurations that share it. | 12.4 |
| CD-architecture-32 | A file with an error of steps 1 to 3 gets no IR; a client writes outputs, and stage B runs, only when the build has no error. | 12.4 |
| CD-architecture-33 | A command that runs several builds shows the union of their diagnostics, sorted, each one time. | 12.4 |
| CD-architecture-34 | Cells are locked in the order output, IR, facts, check. | 12.6 |
| CD-architecture-35 | The manifest holds the owner (the path of the root `canoa.json` relative to the folder), the compiler version, and each output path with the FNV-1a hash of its bytes, sorted by path; when the old manifest has another owner, `plan_writes` gives `Err` with that owner, and the client touches nothing in the folder (`two-output-roots`). | 12.7 |
| CD-architecture-36 | A `HostError` is no diagnostic: the CLI prints it and exits with 2; the language server and the service log it; `NotUtf8` of a source file becomes `invalid-utf8`. | 13 |
| CD-architecture-37 | `find_sources` skips `node_modules` and `.canoa`, follows no symbolic link below a folder of `dirs`, and reports a missing folder in `Sources::missing`. | 13.1 |
| CD-architecture-38 | `apply` writes the manifest last, and a folder that becomes empty stays. | 13.1 |
| CD-architecture-39 | `Child` of `canoa_host` knows only frames; the protocol of the TypeScript engine is in `canoa_lsp`. | 13.2 |
| CD-architecture-40 | `watch` watches each folder alone, skips `node_modules` and `.canoa`, adds a watch for a new folder, waits for 30 ms with no event, treats events as hints, and rescans when events are lost. | 13.3 |
| CD-architecture-41 | Every event of the language server reaches its loop through one channel. | 13.4 |
| CD-architecture-42 | A tier-2 job starts after 100 ms with no event. | 13.4 |
| CD-architecture-43 | Now in TOOL10 (R5-114): after an `update`, the service builds all files for each platform and mode in use and compares each build with the base of that pair, the last build of all files of the pair, also when that build had an error; `changed` lists the modules whose JavaScript differs, appears or disappears, each file with an error, and `virtual:canoa/runtime` when step 7 gives another runtime. | 13.5 |
| CD-architecture-44 | Every source range of a span map is in the one source file of its output file; code from another file is `Made`, with the span of the first node of this file that needs it. | 14.1 |
| CD-architecture-45 | Every printer writes a position comment `// <path>:<line>` before the attributes of each top-level item, made items included, and of each function or method inside a type; fields, variants, imports and statements get none. | 14.2 |
| CD-architecture-46 | The map file of Rust and Kotlin is `.canoa/maps/<t>/<p>.json` with entries `[out start, out end, source start, source end, kind]`; each map folder has a manifest. | 14.4 |
| CD-architecture-47 | No output depends on the numbers of `FileId` or on another number of a run. | 15 |
| CD-architecture-48 | Generated text uses `\n` on every host; raw target text keeps its bytes. | 15 |
| CD-architecture-49 | CN0001 has an empty span at the start of the file of the step; for a project step that file is the root `canoa.json`, as TOOL12 now states (R1-105). Each step has a fixed fallback output. | 16 |
| CD-architecture-50 | The benchmark is `crates/canoa_project/benches/compiler.rs`; it reads the peak memory from `VmHWM`, and clients measure `--timings` with `canoa_host::Stopwatch`. | 17 |
| CD-architecture-51 | `rust-version` is 1.98; CI also builds with the current stable; there is no `rust-toolchain.toml`. | 18.2 |
| CD-architecture-52 | A crate embeds only files inside its own folder. | 18.3 |
| CD-architecture-53 | The root folders `runtimes/` and `std/` of the skeleton are removed. | 18.3 |
| CD-architecture-54 | Now in TOOL3 (R1-106): no crate except `canoa_host` (and the benchmark) uses the types and functions of `std::fs`, `std::env`, `std::net`, the process types and the clocks; `clippy.toml` lists them. | 19 |
| CD-architecture-55 | No step turns a list of the source into a chain of nodes. | 19 |
| CD-architecture-56 | The work inside M1 follows the order of section 20.1. | 20.1 |
| CD-architecture-57 | Stage A comes with M4. | 20.2 |
| CD-architecture-58 | A top-level `const` or `let` with a pattern gives one item and one summary entry for each name, which share one initializer body with the key of the first name. `BindingText::first` and the `DefSig` of each name give the first name, so step 3 and lowering of another file give the hidden call of a use of any name the key of the first name, and lowering finds the mark `constant` of the binding under it. | 7.2, 7.3, 8 |
| CD-architecture-59 | Step 2 records its errors as `SigError`s with places, not spans; `Snapshot::build` makes their diagnostics with `sig_diagnostic` and the current HIRs when it reports a file. | 8 |
| CD-architecture-60 | The witnesses of W1 live in `Facts::witnesses`, outside `FnFacts`; the view of a file holds only the chains of its `w1_pairs`; a chain holds no body twice, and each chain ends at a witness that names the `let` (CD-ownership-14). | 10 |
| CD-architecture-61 | The TypeScript printer fills `ModuleMeta::mirror`; `canoa_emit_ts::mirror` makes, as tool files, the files of the mirror of FFI8 (R5-034): one mirror file for each module of the build unit (`types/<p>.d.<e>.ts` for the root package, `types/cn_deps/<name>/<q>.d.<e>.ts` for a dependency), `types/cn_rt.d.ts`, and `tsconfig.json` with the header line of PRJ6; a client writes `.canoa/types/` with a write plan. | 11.4 |
| CD-architecture-62 | `Workspace::set_not_utf8` keeps the valid prefix as the text, an empty module, and one `invalid-utf8` at the end of the prefix. | 12.2 |
| CD-architecture-63 | Step 3 writes the facts that a declaration fixes into the local facts (`public`, and constants for calls of `extern fn`s and of prelude and `std` functions); the declaration files have no local facts. | 9 |
| CD-architecture-64 | The input order of step 2 is the ten declaration files by id, then the source files by workspace path. | 8 |
| CD-architecture-65 | The local facts of a top-level initializer that is a constant initializer have `constant: true` and are empty otherwise. `Facts::constants` holds the bindings of these initializers, outside `FnFacts`; the solver keeps only the other `const`s in the Swift `const` reads, the view of a file holds the ones whose initializers its bodies call, and lowering reads the view for the mark `constant` of a binding of another module. A binding with a pattern is named by its first name. | 9, 10 |
| CD-architecture-66 | `Workspace::fork` makes a copy that shares the slots, the facts cell and the counter of `summary_gen` with its workspace; a client changes only the texts of source files in a copy. | 12.2 |
| CD-architecture-67 | `canoa_project` sets `twin` on a `.cn` file whose module also has a `.canoa` file; step 2 reports `same-module-name` one time for each such file, at offset 0 of the `.cn` file (`SigPlace::File`) with a label at offset 0 of the `.canoa` file; an `Ambiguous` import gives no error at the import. | 8 |
| CD-architecture-68 | `Workspace::snapshot` makes `main-file-missing` and `entry-without-main` in every new snapshot, after project-model point 2 and before signature step 2, unless project-model point 2 reported an error at `"main"` or `source-folder-missing` for the root package; a file with an error of step 1 gets no `entry-without-main`; `Package::main` holds the path and value span of the key, and step 2 decides the entry module (`Signatures::entry`). | 12.2, 8 |
| CD-architecture-69 | `Snapshot::native_head` runs the path of section 11.5 on one declaration (`ApiDecls::One`) and gives its entry without `<kind> <name>: `; the language server reaches `lower_api`, `legalize` and `print_api` only through it. | 11.5 |

### 21.2 Problems in the decisions

The design lead ruled on each problem that this chapter reported: R1-020, R1-021, R1-067, R1-104 to R1-109, R2-038 and R2-044. The decisions and this chapter now follow those rulings, so no problem is open.
