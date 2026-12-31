# The Canoa specification

Canoa is a new statically typed programming language. Its compiler, written in Rust, turns one Canoa program into TypeScript, Rust, Swift or Kotlin source that gives the same observable result on each target. This folder holds the specification of the language and its tools: the design decisions, and the chapters that make the decisions exact enough to build the compiler from them.

**Status.** Specification for the first implementation (0.1). Written in December 2026. Under review by the owner.

## Contents

1. [Where to start](#1-where-to-start)
2. [The chapters](#2-the-chapters)
3. [The rule of authority](#3-the-rule-of-authority)
4. [Conventions](#4-conventions)
5. [Chapter decisions](#5-chapter-decisions)
6. [Evidence](#6-evidence)

## 1. Where to start

**The owner, who reviews the design.** Read in this order:

1. [language/tour.md](language/tour.md): the language of 0.1 by example. Section 18 is the surface on one page, which O4 asks the owner to review.
2. [decisions/README.md](decisions/README.md): the index of the 157 decisions, by area, with the rulings of the critique round.
3. [decisions/O-open-questions.md](decisions/O-open-questions.md): the questions that only the owner can answer, each with a proposal or an answer of the design lead.
4. [decisions/ns-decisions-map.md](decisions/ns-decisions-map.md): each of the 163 NucloScript decisions, and what Canoa does with it.

**An engineer who builds the compiler.** Read in this order:

1. [toolchain/architecture.md](toolchain/architecture.md): the pipeline of seven steps, the crates, the data type of each step and the order of building (section 20).
2. [language/grammar.md](language/grammar.md): the lexer, the parser and the syntax tree. They are the first code to write.
3. Then follow the steps M0 to M7 of [decisions/ROAD-scope-and-order.md](decisions/ROAD-scope-and-order.md#road--order-of-work). Each step names the decisions and the chapters that it builds. [toolchain/testing.md](toolchain/testing.md), section 15, gives the gate that ends each step.

## 2. The chapters

A chapter makes a set of decisions exact: two engineers who read only the specification build the same behaviour. The column "Decision areas" names the areas, and the main decisions, whose rules the chapter makes exact. [decisions/README.md](decisions/README.md) explains the area codes. The **foundation chapters** are marked "F" (section 3).

### 2.1 The language

| Chapter | What it holds | Decision areas |
| --- | --- | --- |
| [language/tour.md](language/tour.md) | The language of 0.1 through small programs, with the surface on one page and three complete programs. Informative: it states no rule. | All areas by example; none made exact |
| [language/grammar.md](language/grammar.md) (F) | The source text, the tokens, the end of a statement, the complete grammar, precedence, ambiguities, the lossless syntax tree, error recovery and the canonical format. | SYN; TOOL6, TOOL8; ID2 |
| [language/types-and-checking.md](language/types-and-checking.md) (F) | Name lookup, the types, implicit conversions, inference, narrowing, `match` and patterns, generics and capabilities, functions, declarations, the summary of a module and the control-flow graph of step 3. | TYP; SYN; MOD1, MOD2, MOD6; VAL2 |
| [language/values-and-ownership.md](language/values-and-ownership.md) (F) | Values and copies, places, views and stores, the order of evaluation, module state, the facts and their solver, the errors of ownership and the ownership pass. | VAL; MOD7; TEST7 |
| [language/numbers-and-text.md](language/numbers-and-text.md) (F) | `int` and its interval proof, `float`, fixed-width numbers, the operator tables of the four emitters, the text of a number and parsing, `string` and `char`, positions, the string functions, templates and builders, `Bytes`, and the text of a value. | NUM; STR |
| [language/execution.md](language/execution.md) (F) | The start and the end of a program, module state at run time, traps, `Result` and `try` at run time, tasks, and how the tests of a package run. | ERR; ASY; MOD3, MOD4; VAL8; G9, G10 |
| [language/interop.md](language/interop.md) (F) | `extern`, raw target text, foreign imports, foreign TypeScript values, `#if`, attributes, the boundary, native code that calls Canoa, the thread rule and `canoa check --compile`. | FFI; SYN13; TYP12; MOD2, MOD5 |
| [language/prelude-and-std.md](language/prelude-and-std.md) (F) | Every prelude and `std` name with its signature, meaning, traps, cost and ownership summary, the table of TypeScript names, the JSON wire format and the declaration files. | STD; STR; NUM6; VAL4; TYP7 |
| [language/typescript-forms.md](language/typescript-forms.md) | The table of SYN14: each TypeScript form that Canoa does not have or reads in another way, with its key, finder, message, fix and sample. | SYN14, SYN15; STD1; TOOL5 |
| [language/diagnostics.md](language/diagnostics.md) | The diagnostic value, the rule of one diagnostic for one mistake, fixes and `canoa fix`, the style of messages, the ranges of codes and the code table. | TOOL5; ID3; VAL13; the codes of every area |

### 2.2 The targets

| Chapter | What it holds | Decision areas |
| --- | --- | --- |
| [targets/typescript.md](targets/typescript.md) | The exact text of the TypeScript printer and the TypeScript runtime: settings, files, names, type mapping, every construct, async, the intrinsic table, foreign values, the JavaScript flavour, the mirror and the platforms. | TGT1, TGT2, TGT6, TGT7; FFI5, FFI8, FFI9; MOD5; TEST3 |
| [targets/rust.md](targets/rust.md) | The exact text of the Rust printer and the Rust runtime: settings, files and modules, names, type mapping, every construct, ownership marks, async, the intrinsic table and costs. | TGT3, TGT6, TGT7; MOD5; ASY3; TEST3 |
| [targets/swift.md](targets/swift.md) | The exact text of the Swift printer and the Swift runtime: settings, isolation, names, type mapping, every construct, async, the intrinsic table and costs. | TGT4, TGT6, TGT7; ASY3; MOD5; FFI10 |
| [targets/kotlin.md](targets/kotlin.md) | The exact text of the Kotlin printer and the Kotlin runtime: settings, packages, names, type mapping, every construct, async, the intrinsic table, costs and the rules that only Kotlin has. | TGT5, TGT6, TGT7; FFI9; MOD5; TEST3 |

### 2.3 The toolchain

| Chapter | What it holds | Decision areas |
| --- | --- | --- |
| [toolchain/architecture.md](toolchain/architecture.md) (F) | The pipeline of seven steps, the crates and their borders, the data type of each step, the workspace, the host layer, span maps, determinism, internal errors, budgets, the repository and the order of building. | TOOL1 to TOOL4, TOOL11, TOOL12; MOD6, MOD7; TEST4 |
| [toolchain/ir.md](toolchain/ir.md) (F) | The IR and its text form, marks, intrinsics, derived functions, temporaries, the lowering of each form, the capability table, `legalize`, the contract of the printers and the validator. | TGT7; TOOL2; VAL4 to VAL8, VAL12; STD2, STD3; TYP13 |
| [toolchain/cli-and-projects.md](toolchain/cli-and-projects.md) | The command line `canoa` and its commands, `canoa.json`, packages and dependencies, folders, the files that the compiler writes, build hooks, scratch hosts, templates and `canoa init`. | PRJ; TOOL5; MOD3, MOD4, MOD5; TGT6; ID3 |
| [toolchain/editors-and-lsp.md](toolchain/editors-and-lsp.md) | The language server `canoa lsp` and the algorithm of each feature, the TypeScript engine of step M7, the VS Code and Zed extensions, and the tree-sitter grammar. | TOOL7, TOOL8; PRJ5; FFI5 |
| [toolchain/npm-and-vite.md](toolchain/npm-and-vite.md) | The npm packages and the launcher, the release of the binaries, the build service, the Vite plugin, the Bun loader, the declaration mirror and `canoa sync`. | TOOL9, TOOL10; ID4; PRJ2, PRJ3, PRJ5; FFI8 |
| [toolchain/testing.md](toolchain/testing.md) | The kinds of test, `check` cases, the conformance suite and its runner, the settings of TEST3, the tests of the ownership pass, the output of `canoa test`, the port of the POC corpus, benchmarks, CI and the gate of each step. | TEST; STD2; G10 |

### 2.4 The decisions

| Chapter | What it holds | Decision areas |
| --- | --- | --- |
| [decisions/README.md](decisions/README.md) | The index of the decisions: one file for each area, with every decision ID, title and stage. | All areas |
| [decisions/ns-decisions-map.md](decisions/ns-decisions-map.md) (F) | Each of the 163 decisions of NucloScript, the POC, with what Canoa does with it: kept, changed, dropped or later. It holds no rule of its own. | All areas (a map, not a rule) |

### 2.5 The brand

| Chapter | What it holds | Decision areas |
| --- | --- | --- |
| [brand.md](brand.md) | The logo, the icons, the colors and the style "Nocturnal Charting & Precision" of the Canoa pages and tools. | None |

## 3. The rule of authority

1. **The decisions win.** The files in [decisions/](decisions/README.md) win over every chapter.
2. **Then the foundation chapters.** The chapters marked "F" in section 2 come next: `language/grammar.md`, `language/types-and-checking.md`, `language/values-and-ownership.md`, `language/numbers-and-text.md`, `language/execution.md`, `language/interop.md`, `language/prelude-and-std.md`, `toolchain/architecture.md`, `toolchain/ir.md` and `decisions/ns-decisions-map.md`.
3. **Then the other chapters.** A chapter cites the rules of the texts above it and does not repeat them. `language/tour.md` is informative and never wins over a normative chapter.
4. **A chapter decision closes a gap.** A sentence marked "(CD-<key>-<n>)" is a rule that no decision and no foundation chapter fixes. The chapter chose the simplest rule that fits the goals G1 to G11. It is a rule, like any other rule of its chapter. Section 5 lists every chapter decision. When a later decision covers the point, the decision replaces the chapter decision, and the row keeps its ID with the word "Ratified", "Now", "Replaced" or "Follows from".
5. **A disagreement is a bug of the chapter.** When a chapter and a decision disagree, the decision holds and the chapter has a bug. The same is true when a chapter disagrees with a foundation chapter. The bug is fixed in the chapter.

## 4. Conventions

- **Stages.** **[0.1]** is in the first implementation; **[next]** comes in the first releases after it; **[later]** has a direction but no scheduled work; **[no]** is rejected on purpose (ROAD). A part with no tag is [0.1].
- **Decision IDs.** A rule cites its decision in parentheses, for example (SYN6). "C-n", "A1" to "A6" and "R1-n" to "R4-n" name rulings of the design lead (section 6). "NS n" names decision n of the POC.
- **Source files.** A Canoa file ends in `.cn` or `.canoa` (ID2). The samples use `.cn`.
- **Samples.** A Canoa sample in a chapter shows a form and may use any layout: it need not be in the canonical format of `language/grammar.md`, section 10. Three kinds of Canoa text are in that format:
  - the code blocks with the tag `canoa` in `language/tour.md`;
  - the bodies of the snippets of `toolchain/editors-and-lsp.md`, section 6.7, with their placeholders filled;
  - the output of `canoa fmt` in `language/grammar.md`, section 10.5.
- **Diagnostics.** A chapter names a diagnostic by its name, for example `unknown-name`. `language/diagnostics.md` gives each name its code `CNxxxx`.

## 5. Chapter decisions

This section lists every "(CD-...)" mark of the chapters, grouped by chapter. Each row gives the ID, the section of the chapter that holds the rule, and the rule in a few words. The chapter text is the rule; a row here is only a pointer. A row marked "Removed" or "Withdrawn" keeps its ID so that no ID is used two times. A row marked "Ratified", "Now", "Replaced" or "Follows from" names the decision that now holds the point.

| Chapter | Key | Chapter decisions |
| --- | --- | --- |
| [language/tour.md](language/tour.md#21-chapter-decisions) | `CD-tour-n` | 4 |
| [language/grammar.md](language/grammar.md#13-chapter-decisions) | `CD-grammar-n` | 53 |
| [language/types-and-checking.md](language/types-and-checking.md#18-chapter-decisions) | `CD-types-n` | 88 |
| [language/values-and-ownership.md](language/values-and-ownership.md#16-chapter-decisions) | `CD-ownership-n` | 49 |
| [language/numbers-and-text.md](language/numbers-and-text.md#15-chapter-decisions) | `CD-numtext-n` | 39 |
| [language/execution.md](language/execution.md#11-chapter-decisions) | `CD-execution-n` | 64 |
| [language/interop.md](language/interop.md#15-chapter-decisions) | `CD-interop-n` | 52 |
| [language/prelude-and-std.md](language/prelude-and-std.md#21-index-of-the-chapter-decisions) | `CD-prelude-n` | 49 |
| [language/typescript-forms.md](language/typescript-forms.md#22-chapter-decisions) | `CD-tsforms-n` | 29 |
| [language/diagnostics.md](language/diagnostics.md#12-chapter-decisions) | `CD-diagnostics-n` | 36 |
| [targets/typescript.md](targets/typescript.md#20-index-of-the-chapter-decisions) | `CD-ts-n` | 61 |
| [targets/rust.md](targets/rust.md#17-chapter-decisions) | `CD-rust-n` | 46 |
| [targets/swift.md](targets/swift.md#17-chapter-decisions) | `CD-swift-n` | 47 |
| [targets/kotlin.md](targets/kotlin.md#17-index-of-the-chapter-decisions) | `CD-kotlin-n` | 44 |
| [toolchain/architecture.md](toolchain/architecture.md#21-index-of-the-chapter-decisions) | `CD-architecture-n` | 69 |
| [toolchain/ir.md](toolchain/ir.md#15-index-of-the-chapter-decisions) | `CD-ir-n` | 56 |
| [toolchain/cli-and-projects.md](toolchain/cli-and-projects.md#17-chapter-decisions) | `CD-cli-n` | 54 |
| [toolchain/editors-and-lsp.md](toolchain/editors-and-lsp.md#12-chapter-decisions-and-problems) | `CD-editors-n` | 98 |
| [toolchain/npm-and-vite.md](toolchain/npm-and-vite.md#14-chapter-decisions) | `CD-npm-n` | 48 |
| [toolchain/testing.md](toolchain/testing.md#16-chapter-decisions) | `CD-testing-n` | 58 |
| Total | | 1044 |

### language/tour.md

4 chapter decisions, `CD-tour-n`. Full rules: [language/tour.md, "21. Chapter decisions"](language/tour.md#21-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-tour-1 | How to read the samples | A comment after a `print` call shows the line that the call writes ... |
| CD-tour-2 | How to read the samples | A comment `// error: ...` gives the diagnostic code or a short form of the message ... |
| CD-tour-3 | How to read the samples | A sample is a complete module unless its first line is `// fragment` ... |
| CD-tour-4 | 17 | Withdrawn: TGT3 and PRJ2 put the include in `src/lib.rs`, and a program adds `src/main.rs` (`execution.md`, section 3.5; `../toolchain/cli-and-projects.md`, section 10.3) |

### language/grammar.md

54 chapter decisions, `CD-grammar-n`. Full rules: [language/grammar.md, "13. Chapter decisions"](language/grammar.md#13-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-grammar-1 | 2.1 | A file that is not UTF-8 gives one error `invalid-utf8` ... |
| CD-grammar-2 | 2.2 | A line end is LF or CR LF |
| CD-grammar-3 | 2.3 | A control character is an error everywhere except in raw text and attribute text ... |
| CD-grammar-4 | 2.4 | A doc comment starts with `/**` that is not followed by `/` |
| CD-grammar-5 | 3.3 | Follows from SYN4. Identifiers are ASCII |
| CD-grammar-6 | 3.4 | The keywords have four classes ... |
| CD-grammar-7 | 3.4 | Follows from SYN4, and leaves out `_`. Any Word except `_` stands after `.` and `?.`, after a leading dot ... |
| CD-grammar-8 | 3.5 | Numbers are read in six steps (prefix, whole part, fraction, exponent, suffix, checks) |
| CD-grammar-9 | 3.6 | A single-quoted text whose value is not one scalar is a `STRING_LIT` with the row `ts-single-quote`. An unterminated single-quoted text is a `STRING_LIT` with the one error `unterminated-string` |
| CD-grammar-10 | 3.7 | A CR LF in the text of a template is LF in its value |
| CD-grammar-11 | 3.8 | Follows from TOOL8. A raw text with a line end has a canonical shape ... |
| CD-grammar-12 | 3.9 | An unterminated attribute ends at the end of its first line |
| CD-grammar-13 | 3.10, 3.11 | `>` is always a token of one character |
| CD-grammar-14 | 3.11 | Type arguments at a call are found with the table of type-argument matches ... |
| CD-grammar-15 | 3.11, 4.2 | `#else` at the start of a line continues the `#if` above it |
| CD-grammar-16 | 3.11 | Follows from SYN8. A prefix `+` is in the grammar |
| CD-grammar-17 | 4.2 | A `{` on the line after a complete `fn` signature is its body |
| CD-grammar-18 | 4.2 | A token on the line of a complete statement that cannot continue it is `statement-end` |
| CD-grammar-19 | 4.4 | Inside the body of an expression arm, a `.` that starts a line starts the next ... |
| CD-grammar-20 | 4.4 | A comma after a block arm is legal, and `canoa fmt` removes it |
| CD-grammar-21 | 5.4 | The words before `fn` stand in the order: attributes and marks, visibility, `extern`, `async` ... |
| CD-grammar-22 | 5.4 | A `fn` without a body and a binding without `=` are legal syntax for the declaration files. In a user file step 1 reports `missing-body`, and the checker `binding-without-value`; a form with `@intrinsic` gets ... |
| CD-grammar-23 | 5.4 | `fn f(): R => expr` is the parser error `fn-expression-body`, not a row of SYN14 ... |
| CD-grammar-24 | 5.4 | An `extern type` without a body is `extern-type-body` |
| CD-grammar-25 | 5.5 | A `(` in a type starts a function type when its matching `)` is followed by ... |
| CD-grammar-26 | 5.5 | A literal type stands only as a member of a union; anywhere else it is `literal-type` |
| CD-grammar-27 | 5.5 | The fields of a record type are separated by commas ... |
| CD-grammar-28 | 5.4 | `as` in a re-export is `reexport-rename` |
| CD-grammar-29 | 5.8, 11.4 | Follows from SYN1. A `(` starts a lambda when its matching `)` is followed by `=>` |
| CD-grammar-30 | 5.8, 6 | The ranges `..<` and `..=` have a level of their own ... |
| CD-grammar-31 | 5.4 | `export *` and `export * as m` are in the grammar ... |
| CD-grammar-32 | 7.3 | After `=>`, a `{` that is followed by `...`, by a Word and `:` ... |
| CD-grammar-33 | 8.1 | In Rust a token kind is written in UpperCamelCase, a node kind as here ... |
| CD-grammar-34 | 8.4 | The tree-sitter grammar, the TextMate grammar ... |
| CD-grammar-35 | 9.1 | The parser reports at most one error at one offset |
| CD-grammar-36 | 9.1, 9.4, 11.4 | A parser row of SYN14 builds a mapped node, a grammar node or an opaque `TsForm`. The checker gives a `TsForm` and an `ErrorNode` the error type, declares a name of a `TsForm` with ... |
| CD-grammar-37 | 9.3 | A closing bracket of an outer place ... |
| CD-grammar-38 | 9.5 | The level of a node counts its ancestors; no node but an `ErrorNode` passes 256 |
| CD-grammar-39 | 9.6 | The table of matching brackets matches a closing token only with the top of the stack ... |
| CD-grammar-40 | 10.1 | The values of the format ... |
| CD-grammar-41 | 10.3 | A last argument that is a lambda with a block, a record, an array ... |
| CD-grammar-42 | 10.4 | Comments keep their text and their line; a trailing comment keeps the white space before it ... |
| CD-grammar-43 | 5.3 | `#else` followed by `#if` is the error `else-if-directive` ... |
| CD-grammar-44 | 4.1 | The line-sensitive places are the top level, blocks, the body of an `impl` ... |
| CD-grammar-45 | 5.8 | After `as` the parser reads a type, except that a `?` or `??` at the depth ... |
| CD-grammar-46 | 3.8 | A target tag followed by spaces or tabs ... |
| CD-grammar-47 | 9.2 | A missing token is reported with an empty span after the token before it ... |
| CD-grammar-48 | 10.2 | The document has the parts `text`, `verbatim`, `line`, `softline`, `hardline`, `indent`, `group` and `ifBroken` ... |
| CD-grammar-49 | 10.3 | The layout of section 10.3, and the spaces between two tokens on one line ... |
| CD-grammar-50 | 5.4, 9.4 | `type Name` followed on its line by `{` is the parser error `type-without-eq` ... |
| CD-grammar-51 | 3.6 | An identifier `r` or `b` followed at once by `"` is one `STRING_LIT` ... |
| CD-grammar-52 | 5.4, 5.7 | The Name `where` after a `fn` signature on its line is the parser error `where-clause`, and `where` after the expression that follows `of` in the head of a `for` is the parser error `for-where`; ... |
| CD-grammar-53 | 3.4, 5.4, 5.8 | `from` directly before the name of a variant is the mark of CD-types-87; the checker judges the quoted name of a field in a record literal |
| CD-grammar-54 | 3.4, 5.4 | `from` and a `STRING_LIT` after a `fn` signature are the node `ExternFile` of the file form ... |

### language/types-and-checking.md

88 chapter decisions, `CD-types-n`. Full rules: [language/types-and-checking.md, "18. Chapter decisions"](language/types-and-checking.md#18-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-types-1 | 2.1 | Step 2 records its errors with the signatures ... |
| CD-types-2 | 2.4 | Withdrawn: the configurations are those of `interop.md`, section 7.2 (CD-interop-28) |
| CD-types-3 | 2.4 | Two declarations of one name in `#if` branches with disjoint sets (CD-interop-31) have equal signatures for every kind of declaration: the same kind, visibility, type parameters and constraints, parameter types, modes and default marks, ... |
| CD-types-4 | 3.1 | A name has at most one declaration in one scope, across the type space and the value space |
| CD-types-5 | 3.2 | Ratified: now SYN3 (scopes) |
| CD-types-6 | 3.2 | An expression searches the value spaces first, then the type spaces ... |
| CD-types-7 | 3.2 | A `ts:` name in a type expression is the error `foreign-name-as-type` ... |
| CD-types-8 | 3.3 | Ratified: now SYN3 (one declaration of a name in a scope) |
| CD-types-9 | 3.4 | The scope of a local binding is its whole block ... |
| CD-types-10 | 3.5 | An importer of the re-exporting module can import a re-exported name as if that module declared ... |
| CD-types-11 | 3.6 | A `public` declaration is also exported |
| CD-types-12 | 3.6 | The signature of an `export` declaration names only types that an importer can name ... |
| CD-types-13 | 3.6 | A function of an `impl` takes no visibility word |
| CD-types-14 | 3.7 | All member names of a type are unique ... |
| CD-types-15 | 3.7 | A static function without a call is a function value |
| CD-types-16 | 3.7 | A read of a payload field needs exactly one variant ... |
| CD-types-17 | 3.10 | A label stands only on `for` and `while` |
| CD-types-18 | 4.2 | A type expression never infers a type argument |
| CD-types-19 | 4.3 | The names of parameters do not count for the identity of function types |
| CD-types-20 | 4.4, 4.9 | `type X = { ... }` declares a named record ... |
| CD-types-21 | 4.4 | Ratified: now SYN11 (records) |
| CD-types-22 | 4.4 | An inline record type may have optional fields and has no defaults |
| CD-types-23 | 4.5 | An enum has at least one variant; payload fields have no `?` and no default ... |
| CD-types-24 | 4.7 | Replaced: now TYP5. A tuple is read with a pattern or with an `int` literal index in range |
| CD-types-25 | 4.8 | Ratified: now TYP6 for the function type (no `&`, default or rest parameter). A function with an `&` parameter is not a value (`amp-function-value`) ... |
| CD-types-26 | 4.8 | An `async` function type is met only by an `async` function, and the reverse |
| CD-types-27 | 4.10 | Withdrawn: an `extern type` has no type parameters by CD-interop-10 |
| CD-types-28 | 4.10 | `{foreign}` is never a part of another type ... |
| CD-types-29 | 4.11 | `void` stands only as a result type, in `Task<void>` and in `Result<void, E>` ... |
| CD-types-30 | 4.11 | `never` fits every type; code after `return`, `break` ... |
| CD-types-31 | 5.1 | Ratified: now TYP8 (the implicit conversions) |
| CD-types-32 | 5.2 | `null` with no expected type is the error `null-no-type` |
| CD-types-33 | 5.2, 6.7 | An array literal builds only an array or a tuple ... |
| CD-types-34 | 5.3 | One join rule types the elements of an array literal, the branches of `? :` ... |
| CD-types-35 | 6.4 | A spread argument stands only for a rest parameter, at any place among its arguments |
| CD-types-36 | 6.4 | Generic inference is the algorithm of section 6.4: tight and loose candidates ... |
| CD-types-37 | 6.5 | A lambda whose expected result type is `void` has a body that is legal as a ... |
| CD-types-38 | 6.6 | An operand `null` of `==` or `!=` makes a test of `null`; the other operand must be optional, foreign or `{error}`, else it is the error `never-null`, or `optional-of-type-parameter` on a type parameter that ... |
| CD-types-39 | 6.6 | An optional chain ends at the first `null` and has the type `opt(X)` ... |
| CD-types-40 | 6.6 | An index of a fixed-width type is the error `fixed-width-mismatch`, with the fix `int(i)` |
| CD-types-41 | 6.6 | `v is .V` also takes an optional enum; it is `false` for `null` |
| CD-types-42 | 6.7 | Ratified: now TYP2 (record, array and tuple literals) |
| CD-types-43 | 6.8 | A name bound by a `let` pattern is a `let` binding |
| CD-types-44 | 6.8 | `for (let x of e)` and `for (var x of e)` are the error `for-let` |
| CD-types-45 | 7.1 | Ratified: now VAL4 (places) |
| CD-types-46 | 8.1 | Ratified: now TYP9 (paths and possible sets) |
| CD-types-47 | 8.3 | `p?.f != null` narrows both `p` and `p.f` on its true edge |
| CD-types-48 | 8.3 | A `match` arm narrows its subject to its cases minus the cases of the earlier total ... |
| CD-types-49 | 8.3 | Ratified: now TYP9 (where a fact starts) |
| CD-types-50 | 8.4 | Ratified: now TYP9 (where a fact ends) |
| CD-types-51 | 8.4 | The read of a `@property` member is not a call |
| CD-types-52 | 9.1 | Ratified: now SYN6 (patterns and the types of their bindings) |
| CD-types-53 | 9.2 | A refutable pattern in a binding, a parameter or a `for` head is an error |
| CD-types-54 | 9.4 | Only `bool`, enums, optionals, tuples and records have a finite set of constructors |
| CD-types-55 | 9.4 | The exhaustiveness of a `match` on a tracked path uses its possible set: `cons` of the subject column holds only the cases in the set, and `E?` lists the variants of `E` and `null` ... |
| CD-types-56 | 9.4 | The witnesses of `non-exhaustive` come from the algorithm `W`; the message names at most three ... |
| CD-types-57 | 9.5 | Ratified: now TEST2 (unreachable arms) |
| CD-types-58 | 9.6 | In a `match` that is a statement, each expression arm is legal as a statement |
| CD-types-59 | 10.1 | An `impl` writes the type parameters of its type with the names ... |
| CD-types-60 | 10.1 | Ratified: now TYP7 (generic declarations) |
| CD-types-61 | 10.2 | A type that holds itself has the greatest solution |
| CD-types-62 | 10.4 | Ratified: now TYP4 (type parameters written `T?`) |
| CD-types-63 | 10.6 | A generic function used as a value takes its type arguments from the expected function type ... |
| CD-types-64 | 11.1 | A rest parameter is the last, has an array type ... |
| CD-types-65 | 11.1 | A default value sees the type parameters of its function |
| CD-types-66 | 11.4 | `while (true)` is the one constant condition of reachability |
| CD-types-67 | 11.4 | Ratified: now TEST2 (every path returns, and reachable code) |
| CD-types-68 | 12.3 | An `impl` stands in the module of its record or enum and never names an alias ... |
| CD-types-69 | 12.6 | An exported binding without a written type has a number literal (also with `-`) ... |
| CD-types-70 | 13.1 | The content of the summary is the list of section 13.1, and nothing else ... |
| CD-types-71 | 13.2 | A field is indirect when its type holds, by value ... |
| CD-types-72 | 15 | The warnings `redundant-null-check`, `unused-binding`, `unused-import` and `unused-declaration` ... |
| CD-types-73 | 6.6 | In a binary operator, a number literal with `.` or an exponent whose other operand is an `int` takes `float`, and the `int` converts |
| CD-types-74 | 8.4 | A write through `p!` does not end the narrowing facts of `p` |
| CD-types-75 | 8.2, 8.4, 13.1 | Ratified: now TYP9, point 4, with the hidden calls of VAL8 |
| CD-types-76 | 4.11, 11.4, 14.2 | The control-flow graph reads no type ... |
| CD-types-77 | 3.5 | Ratified: now MOD1 (imports and re-exports) |
| CD-types-78 | 8.5 | Ratified: now TYP9 (narrowing facts inside a lambda) |
| CD-types-79 | 11.1 | `self` and `&self` stand only as the first parameter of a function of an `impl` ... |
| CD-types-80 | 4.4, 10.1 | A generic type or function that comes back to itself with larger type arguments each time is the error `growing-type-arguments` ... |
| CD-types-81 | 4.10, 6.4 | A foreign argument whose parameter type holds a type parameter takes the type that the expected type of the call gives to the parameter ... |
| CD-types-82 | 1.1, 5.2, 5.3 | `Map()` and `Set()` without type arguments are context forms, as `[]` is ... |
| CD-types-83 | 10.2 | `never` has every capability except `Json`: a `never[]` compares, sorts and prints as an empty array ... |
| CD-types-84 | 5.1 | The conversion to a function type with more parameters reads the types, not the form of the expression; `F?` does not fit a longer `G?` |
| CD-types-85 | 6.4 | The function type of a prelude callback flows into a generic call that stands there, also while its result is open ... |
| CD-types-86 | 7.2, 8.2, 8.8 | A payload field changes only when the fact of its variant holds where the access starts: after the value, the indexes and the other arguments ... |
| CD-types-87 | 4.5, 5.1, 5.4 | A variant with the mark `from` takes a value of its kind without its name; no two marked variants of an enum take one kind ... |
| CD-types-88 | 5.5, 6.7 | A record literal where `E[]` is expected, and `E` is an enum, lists the variants that its entries name; an open list takes quoted names ... |

### language/values-and-ownership.md

49 chapter decisions, `CD-ownership-n`. Full rules: [language/values-and-ownership.md, "16. Chapter decisions"](language/values-and-ownership.md#16-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-ownership-1 | 3.1 | Now VAL3. A function value, a `Task<T>` ... |
| CD-ownership-2 | 3.1 | A store of a plain value gets no mark |
| CD-ownership-3 | 3.1 | A store of a handle that is not a move is a `share` ... |
| CD-ownership-4 | 4.6 | The start of the range of a view is a copy site ... |
| CD-ownership-5 | 5.2 | Now TGT7. The rows of `op=`, of the checks of the place of `a[i] = v` ... |
| CD-ownership-6 | 6.3 | Now VAL8. A use of a top-level `let` whose initializer is not constant is a hidden call ... |
| CD-ownership-7 | 6.5 | Lowering marks a statement that reads and writes one shared variable with `split` ... |
| CD-ownership-8 | 7.1 | The conservative value of each fact |
| CD-ownership-9 | 7.2 | The source of a store is the whole parameter only ... |
| CD-ownership-10 | 7.2 | "Every path" is computed on the graph without back edges ... |
| CD-ownership-11 | 7.2 | `copy(T)` comes from the copy sites of a type that holds `T` whose source is not ... |
| CD-ownership-12 | 7.3 | A function of another build unit without recorded facts gets the conservative facts |
| CD-ownership-13 | 7.4 | The members of a component are ordered by their position in the source |
| CD-ownership-14 | 7.4, 10.1 | The solver records one witness for each top-level `let` in `reads` or `writes`; inside a component a witness call goes to a member at a lower level of a breadth-first walk, so each chain ... |
| CD-ownership-15 | 7.7 | The callback of `reduce` gets its accumulator as an owner |
| CD-ownership-16 | 8.6 | Now VAL13. X5 covers `&self` and the variable of `for (&x of ...)` |
| CD-ownership-17 | 9.6 | Now VAL4. An assignment to a place below `p` writes into the storage of `p` ... |
| CD-ownership-18 | 9.6 | Now VAL4. A use inside a loop of a variable declared outside the loop is a last use ... |
| CD-ownership-19 | 9.8 | `for (const x of v)` consumes an owner local `v` that is not live after the ... |
| CD-ownership-20 | 9.9 | The mark `consumed` on a `match` ... |
| CD-ownership-21 | 9.10 | Replaced by VAL9. A copy from a source that cannot move has the reason `cannot-move` |
| CD-ownership-22 | 9.13 | Now VAL4 and VAL7. An owner local that is dead after the lambda node moves into the capture |
| CD-ownership-23 | 10 | The lint of step 5 is named `filter-length`. The names W1, W2 and W3 come from VAL13 |
| CD-ownership-24 | 10.1 | Now VAL6 and VAL13. W1 fires only when the compiler sees a use by name ... |
| CD-ownership-25 | 10.2 | Now VAL9. W2 covers a copy in the body of a loop ... |
| CD-ownership-26 | 10.3 | W3 fires at the first change of a `let` made from a place ... |
| CD-ownership-27 | 11.1 | The output of `canoa check --copies`: one entry for each copy mark, its fields, its order, the summary line, and the JSON form as `copy` and `summary` messages of TOOL5 |
| CD-ownership-28 | 11.2 | The codes of the ten reasons of VAL9 |
| CD-ownership-29 | 11.3 | The take-over fix inserts `const d = p` ... |
| CD-ownership-30 | 11.4 | The golden file `copies.txt` holds the first line of each entry and the summary line |
| CD-ownership-31 | 13.3 | Now TEST7, point 3. Lowering writes the alias probe after the pass ... |
| CD-ownership-32 | 13.3 | Random programs run from a fixed list of seeds in CI ... |
| CD-ownership-33 | 13.5 | Now TEST7, point 7. The cases are the eight programs and the 32 counter-examples ... |
| CD-ownership-34 | 14 | The pass lands in the stages S0 to S7, the plain form first |
| CD-ownership-35 | 4.1 | A pattern binding has the path `s(b)` inside its matched value ... |
| CD-ownership-36 | 4.5, 9.14 | Now VAL4. `await` of a task value and `Task.all` store the result of the task ... |
| CD-ownership-37 | 9.11 | Now VAL4 and VAL7. A read-only argument, a read-only receiver or the callee of a function value of a handle ... |
| CD-ownership-38 | 7.7 | A prelude call or chain node that is not consuming stores the receiver parts that it ... |
| CD-ownership-39 | 9.13 | Now VAL9. A copied capture whose root is a read-only parameter has the reason `param-stored` ... |
| CD-ownership-40 | 8.1 | The dead-change error and the no-cycle error have the names `dead-change` and `shared-variable-type` in the code table |
| CD-ownership-41 | 4.8, 9.7, 9.10, 9.13 | A place set never moves |
| CD-ownership-42 | 6.5, 9.8 | The range of a `const` alias of a top-level `let` runs to the end of the statement that holds its last use |
| CD-ownership-43 | 10.3 | An assignment to the whole variable (`x = e`, `x += 1`, `x++`) gives no W3, because it means the same in TypeScript |
| CD-ownership-44 | 9.8 | A loop over a map or a set that nothing can change before the loop ends reads the entries in place |
| CD-ownership-45 | 10 | W2 and `filter-length` are given for the files of the root package only |
| CD-ownership-46 | 9.14 | A view of a text or a list that goes to a read-only parameter of a type parameter, and a value that becomes a new optional there, is a copy with the reason `boundary` on Rust only |
| CD-ownership-47 | 6.3 | A use of a lazy cell, or an access that may trap, stays where a temporary was when the program can see that the pass moves it ... |
| CD-ownership-48 | 9.12 | Copy in, copy out of a place below a payload field takes the whole enum value ... |
| CD-ownership-49 | 9.8 | A view and a write of two parts below one `!`, in one payload or behind one view copy nothing ... |

### language/numbers-and-text.md

39 chapter decisions, `CD-numtext-n`. Full rules: [language/numbers-and-text.md, "15. Chapter decisions"](language/numbers-and-text.md#15-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-numtext-1 | 2.2 | Removed: NUM4 fixes this point (ruling R1-075); section 2.2 cites it |
| CD-numtext-2 | 2.2 | Removed: The types of literal operands are the rules of `types-and-checking.md`, section 6.6; section 2.2 cites them |
| CD-numtext-3 | 2.3 | The `-` in front of a literal belongs to the literal for the type ... |
| CD-numtext-4 | 2.4 | Every emitter prints a literal from its value in decimal, with the spellings of each target; an `f32` literal prints the text `D` of its binary32 value as a `float` (section 7.2), `0.10000000149011612` for ... |
| CD-numtext-5 | 3.2 | Removed: `Math.abs`, `Math.sign`, `Math.min` and `Math.max` take every number type by `prelude-and-std.md` (CD-prelude-12); section 3.2 cites it |
| CD-numtext-6 | 3.2 | Removed: The places of the implicit conversion from `int` to `float` are those of `types-and-checking.md`, section 5.1 ... |
| CD-numtext-7 | 3.3 | The interval analysis runs once, after the ownership pass and before `legalize`; it is intraprocedural ... |
| CD-numtext-8 | 3.3.3 | Removed: NUM1 fixes this point (ruling R1-047); section 3.3 cites it |
| CD-numtext-9 | 3.3.6 | The trip bound of each kind of loop |
| CD-numtext-10 | 3.3.6 | The body of a range loop refines a bound variable that the body does not assign |
| CD-numtext-11 | 3.3.7 | Removed: NUM1 fixes this point (ruling R1-044); section 3.3.7 cites it |
| CD-numtext-12 | 3.3.7 | No bounds check is ever removed by the analysis |
| CD-numtext-13 | 3.4, 6.3 | The bits `zeroTest` and `nonNegative` ... |
| CD-numtext-14 | 3.4 | Kotlin declares a `Counter32` counter as an `Int` ... |
| CD-numtext-15 | 4.1 | The payload of a NaN is not observable |
| CD-numtext-16 | 4.3 | Ratified: now ERR2 (ruling R1-006) (conversions and rounding) |
| CD-numtext-17 | 4.4 | Removed: The member list of `Math` is CD-prelude-12 of `prelude-and-std.md` ... |
| CD-numtext-18 | 6.6 | Ratified: now TGT3 (ruling R1-052) (the checks of an element access) |
| CD-numtext-19 | 7.3 | Swift `toFixed` formats with the C `vsnprintf`, with the format `"%.*f"` and the tie step of Rust. It calls `vsnprintf` through the private wrapper `cnCFormatFixed`, which names the module, inside `Swift.withVaList` |
| CD-numtext-20 | 8.3 | An escape of a surrogate or of a value above `10FFFF` in a literal is a ... |
| CD-numtext-21 | 9.2, 12 | `s.slice()` is `s`; an end of type `int?` is printed as `b ?? MAX` ... |
| CD-numtext-22 | 9.1, 10.1 | Ratified: now STR3 (ruling R5-014) |
| CD-numtext-23 | 9.3 | The lint `text-index-loop` is a warning |
| CD-numtext-24 | 10.1 | White space is the fixed list of 10.1, not a Unicode property |
| CD-numtext-25 | 10.5 | Ratified: now STR2 (ruling R1-048) (`lines`) |
| CD-numtext-26 | 10.12 | The Unicode version is 15.0, with the floors of TGT2 to TGT5 |
| CD-numtext-27 | 11.1 | `+` on strings is a template; a chain of `+` is one template |
| CD-numtext-28 | 11.1 | Lowering derives one text item for each `Display` array, tuple, optional, set, map, record and enum type: `cn_show_<T>` for a named type, otherwise `cn_show_<n>`, numbered per file in the order of the first need ... |
| CD-numtext-29 | 11.2 | The five conditions of a builder ... |
| CD-numtext-30 | 11.3 | The body of an append form ... |
| CD-numtext-31 | 11.6 | Removed: STR4 fixes this point (ruling R1-051); section 11.6 cites it |
| CD-numtext-32 | 13.1 | Ratified: now STR7 (ruling R1-055) (the text of a value) |
| CD-numtext-33 | 1.1, 8.6 | Each occurrence of a form gets its own temporaries |
| CD-numtext-34 | 9.2 | Swift prints `String(e)`, or `e.map(String.init)` for an optional, around a runtime call that returns a `Substring`, except in append position; a runtime function whose result is a tuple or an array builds `String` values |
| CD-numtext-35 | 12 | Swift `string.fromUtf8` uses `String(validating:as:)` where the system has it, and a strict `Unicode.UTF8` decode loop otherwise |
| CD-numtext-36 | 11.2, 11.3, 13.2 | A template in append position holds no part that leaves, and the argument of `print` holds no part that leaves or waits. Lowering first moves out of it each `?? return`, `?? break`, `?? continue`, ... |
| CD-numtext-37 | 11.2 | On Rust and Swift an append to a string that is no builder grows it in place |
| CD-numtext-38 | 3.4, 6.1 | The mark `In53` on `%` says that the dividend is a product beyond 32 bits; TypeScript then prints a form with no `fmod` |
| CD-numtext-39 | 7.2, 7.3 | On Rust a decimal of at most 15 digits, such as a price, is written with one division, and `toFixed(0)` to `toFixed(6)` is exact arithmetic in 128 bits |

### language/execution.md

64 chapter decisions, `CD-execution-n`. Full rules: [language/execution.md, "11. Chapter decisions"](language/execution.md#11-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-execution-1 | 2.1 | Ratified (G9; ERR3, point 1). In a browser, `print` uses `console.log` and a trap line `console.error`; there is no exit status ... |
| CD-execution-2 | 2.2, 8.6 | Removed: G10 now holds the rule (the result of each target, and the points of G10) |
| CD-execution-3 | 3.1 | Ratified (MOD3, PRJ1). Without the key `"main"`, `main.cn` or `main.canoa` is the entry module only when it declares a ... |
| CD-execution-4 | 3.1 | A dependency package is always compiled as a library; its `main` is an ordinary function |
| CD-execution-5 | 3.2 | `main` has exactly eight forms; every other form is an error |
| CD-execution-6 | 3.3 | The arguments are the native list without the program path; each invalid sequence becomes U+FFFD |
| CD-execution-7 | 3.3 | `process.args()` returns the same list as the parameter of `main` |
| CD-execution-8 | 3.5 | The Rust signature of the start function, in the generated module of the entry module: `pub fn cn_main(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32`. The Swift and Kotlin parts are now in MOD3 |
| CD-execution-9 | 3.6 | Ratified (ERR3, point 5). The Swift signal handlers flush and end with 70; they write no trap line |
| CD-execution-10 | 3.6 | Ratified (G9; ERR3, point 1). After a trap in the main task the start function calls the native exit with 70 ... |
| CD-execution-11 | 3.7 | Without the start function, in a browser, and on a thread that is not the thread of the isolate, `print` keeps no buffer and writes through to the native standard output; the trap function ... |
| CD-execution-12 | 3.8, 8.4 | A program whose tasks wait forever never ends, on every target (ASY6). On a TypeScript server platform, under the start function the runtime keeps one timer (`setInterval` with an empty callback and the delay ... |
| CD-execution-13 | 3.9 | `process.exit` in a spawned task ends the program, in a test ends the test program ... |
| CD-execution-14 | 4.1 | A template with no hole counts as a string literal in a constant initializer |
| CD-execution-15 | 4.1 | A constant initializer whose compile-time evaluation traps is not constant; the binding is a lazy cell |
| CD-execution-16 | 4.1 | Ratified (VAL8). In 0.1 no emitter builds a binding before `main` ... |
| CD-execution-17 | 4.2 | `<name>` in the two lines of VAL8 is the declared name, with no module path ... |
| CD-execution-18 | 4.3 | An assignment uses the binding first, before the index expressions of the place and the value |
| CD-execution-19 | 4.5 | Ratified (VAL8). The error for `spawn` in an initializer covers the text of the initializer only ... |
| CD-execution-20 | 4.5 | Ratified (VAL8). The three conditions of the warning for an initializer ... |
| CD-execution-21 | 4.7 | What each target uses to store a plain binding and a lazy cell; on Swift a plain `const` whose type is not `Sendable` is `nonisolated(unsafe) let`, and a lazy cell is one `@MainActor var` ... |
| CD-execution-22 | 4.8 | The thread check covers top-level `let`s and lazy cells, not plain `const`s |
| CD-execution-23 | 4.8 | Ratified (FFI10). Kotlin: the start function sets the thread of the isolate to its own thread ... |
| CD-execution-24 | 5.2 | Ratified (ERR2). The rounding functions trap with `conversion out of range` (the same rule as CD-numtext-16) |
| CD-execution-25 | 5.2 | Ratified (ERR2). A comparator that the target finds inconsistent traps with `invalid argument` (the same rule as CD-prelude-16) |
| CD-execution-26 | 5.3 | The message of `trap(message)` is written as it is ... |
| CD-execution-27 | 5.5 | The three steps of the Rust panic hook |
| CD-execution-28 | 5.6 | Ratified (ERR3, point 7; ERR5). The native entry of a `public` function turns a foreign exception into the trap `foreign exception` ... |
| CD-execution-29 | 5.10 | `canoa check` scans the lines of the manifest from which Cargo takes profiles (the root manifest of the workspace, else the crate's `Cargo.toml`) and warns on `panic = "abort"`, except in the profiles `test` ... |
| CD-execution-30 | 6.1 | `try` cannot stand in a `test` block or a top-level initializer |
| CD-execution-31 | 6.1 | The `name` of a converted `Error` is the declared type name ... |
| CD-execution-32 | 6.5 | Removed: the rule for the `name` and the `message` of a foreign failure is CD-interop-7 of `language/interop.md` ... |
| CD-execution-33 | 7.1 | Ratified (ASY1, MOD4). `await` may stand in an `async fn`, an `async` lambda and a `test` block |
| CD-execution-34 | 7.1 | The operand of `await` is an async call, a `Task` or a foreign value |
| CD-execution-35 | 7.3 | The operand of `spawn` is a call of an async function; else an error (also for a call on a foreign value) |
| CD-execution-36 | 7.4 | `Task.all([])` is `[]`; a task twice gives its value twice |
| CD-execution-37 | 7.5 | Ratified (ERR3, point 2). A trap is unobserved when no wait of the task has started at the moment it ... |
| CD-execution-38 | 7.8 | The names of the functions of the supervisor |
| CD-execution-39 | 7.8 | The form of the supervisor on each target, with the rules for libraries ... |
| CD-execution-40 | 7.10 | Each request of `http.serve` runs in its own task of the isolate ... |
| CD-execution-41 | 7.10 | A trap in a request handler flushes ... |
| CD-execution-42 | 7.10 | A trap in a request handler does not change the exit status |
| CD-execution-43 | 8.1 | A `test` body may hold `return`, `await` and `spawn` |
| CD-execution-44 | 8.1 | A test name is a plain, non-empty, unique string literal with no control character |
| CD-execution-45 | 8.2 | A call stands directly in a `test` block when its nearest enclosing function ... |
| CD-execution-46 | 8.2 | A failure directly in a `test` block ends the body of that test |
| CD-execution-47 | 8.2 | Removed: the messages of a failed `assert` and `assertEqual` are in MOD4 and in CD-prelude-9 of `language/prelude-and-std.md` |
| CD-execution-48 | 8.3 | The tests of dependency packages are not part of the test program |
| CD-execution-49 | 8.3 | Modules are ordered by the UTF-8 bytes of their module path, without the extension |
| CD-execution-50 | 8.3 | The test program has its own start function, `cn_test_main` (`cnTestMain` on Swift and Kotlin) in the project file `cn_test`, and never calls `main`. Now in PRJ7 and MOD4 (R5-103) |
| CD-execution-51 | 8.3 | The argument of the test program; an unknown name ends with 2; `process.args()` is `[]` |
| CD-execution-52 | 8.4 | After the body of a test the runner waits for every spawned task before the protocol ... |
| CD-execution-53 | 8.4 | The message of a trap in a protocol line, and the escape of a line feed |
| CD-execution-54 | 8.4 | `<file>` and `<line>` of a protocol line |
| CD-execution-55 | 8.5 | An unobserved trap of a task while a test runs is a trap in the test |
| CD-execution-56 | 8.6 | The steps of `canoa test`, its output and its exit codes ... |
| CD-execution-57 | 8.7 | Ratified (MOD4) with one change. Cause 3 is any `ts:` import when the `ts` platform is not `node` |
| CD-execution-58 | 3.1 | Ratified (PRJ1, MOD3). The path of `"main"` is relative to the source folder |
| CD-execution-59 | 3.6 | When a program and a test program use async; ratified in ASY6 |
| CD-execution-60 | 3.7 | The hook of each target that empties the buffer of `print` before the isolate waits |
| CD-execution-61 | 3.7 | The native writes of standard output and of a trap line on each target ... |
| CD-execution-62 | 4.1, 4.7 | A top-level binding with a pattern is one cell, `cn_state_<first>`. Over a plain cell each name is a plain binding with its part; over a lazy cell a name holds no value of its ... |
| CD-execution-63 | 5.6 | Ratified (ERR3, point 3). A limit is never stopped ... |
| CD-execution-64 | 7.8 | A wait that native code drops leaves `waiters` ... |

### language/interop.md

54 chapter decisions, `CD-interop-n`. Full rules: [language/interop.md, "15. Chapter decisions"](language/interop.md#15-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-interop-1 | 3.1 | Inline entries: the tag is followed at once by the fence ... |
| CD-interop-2 | 3.2 | TypeScript reaches `<src>/host.ts` by the relative path from the generated module; Kotlin imports each host function by `import <package>.<name>` |
| CD-interop-3 | 3.3, 3.4 | Ratified in FFI2 (R1-023). The entry conversion of an inline result runs inside the generated function ... |
| CD-interop-4 | 3.4 | On Rust the check of an async, `Result` or generic extern, and on Kotlin the check of a generic extern, is a private function `cn_check_<name>` that is never called. On Swift every check is ... |
| CD-interop-5 | 3.4 | Kotlin check constants are named `cn_check_<name>`; a `suspend` host function is checked with a `suspend` type |
| CD-interop-6 | 3.7 | The catch of a host-form `Result<T, Error>` extern stands in a wrapper `cn_x_<name>` with the visibility of the `extern fn` |
| CD-interop-7 | 3.7 | The runtime functions that make `Error` from a native failure are `cn_error`, `cn_rt::error_in`, `CnError` and `cnError`; each takes the `name` from the native type name (ERR5) and the `message` from the text of the ... |
| CD-interop-8 | 3.8 | An extern parameter default is always passed at the call; an extern has no rest parameter and no pattern parameter. The pattern part, `_` included, is ratified in SYN1 (R5-012) |
| CD-interop-9 | 3.10 | An `extern type` prints a native alias on each target |
| CD-interop-10 | 3.10 | An `extern type` has no type parameters in 0.1 |
| CD-interop-11 | 4.1 | Raw text is printed byte for byte; no white space is removed |
| CD-interop-12 | 4.2 | Where a top-level raw block lands on each target |
| CD-interop-13 | 5.1 | Foreign imports may rename with `as`; every other combination of form and prefix is an error |
| CD-interop-14 | 5.1 | A relative `ts:` specifier is relative to the Canoa file ... |
| CD-interop-15 | 5.3 | Ratified in FFI4 (R1-022, R2-043). `legalize` decides the imported names and, on TypeScript ... |
| CD-interop-16 | 6.1 | A foreign `let` takes only foreign values ... |
| CD-interop-17 | 6.2 | The operand of `as` is a `ts:` import name, looked up outside the Canoa type expressions ... |
| CD-interop-18 | 6.2 | Ratified in FFI5a, point 1 (R1-018). `f!` on a foreign value prints `(f ?? cn_trapNull())` ... |
| CD-interop-19 | 6.2 | Ratified in FFI5a, point 1 (R1-018). A foreign condition prints `(f === true)`; `!f` prints `(f !== true)` |
| CD-interop-20 | 6.2 | Ratified in FFI5a, points 1 and 5 (R1-018). Foreign argument positions, a branch of `? :` included ... |
| CD-interop-21 | 6.2 | Only `=` assigns to a foreign place |
| CD-interop-22 | 6.4 | A conversion position is a position with an expected type ... |
| CD-interop-23 | 6.4 | The printed conversion: `cn_known(e)`, or a generic `cn_fromN` with the loose type ... |
| CD-interop-24 | 6.5 | A Canoa function value given to foreign code is wrapped when a parameter type needs work at a conversion of section 6.4, or when its result needs this wrapper. Lowering writes the wrapper, whose ... |
| CD-interop-25 | 6.6 | A typed lambda parameter in a foreign argument position is converted at the start of the ... |
| CD-interop-26 | 6.11 | The runtime parts of TypeScript that this chapter needs |
| CD-interop-27 | 7.1 | SYN13 now holds this rule (R2-001): no `#else #if` (a chain nests) ... |
| CD-interop-28 | 7.2 | The configurations of each target, `serverPlatform` included, and the system "other" on Swift and Rust |
| CD-interop-29 | 7.2 | TGT3 now holds this rule (R1-027): a Rust module with a `native_if` allows `unused_mut` and `unused_imports` on its `mod`; `unused_assignments` is off at the root |
| CD-interop-30 | 7.2, 7.3 | The facts of a function are the union over all its `#if` branches |
| CD-interop-31 | 7.3 | Configuration sets; two declarations of one name in disjoint branches with the signatures of CD-types-3 ... |
| CD-interop-32 | 8 | The text, the place and the printing of attributes |
| CD-interop-33 | 9.2 | Ratified in FFI9 (R1-024). Hidden parameters of generic boundary functions ... |
| CD-interop-34 | 9.2 | Ratified in PRJ7 (R1-030). An inline record type in an `extern fn` signature is the generated type of PRJ7 ... |
| CD-interop-35 | 9.4 | Ratified in FFI9, rule 5 (R1-019). The entry conversion: where it runs and what it checks, at every depth |
| CD-interop-36 | 9.2 | Ratified in FFI9 (R1-024). The native name of the prelude `Error` is `CnError` on every target |
| CD-interop-37 | 10.1 | A `public` function is a native entry (conversion, catch) around a body that Canoa code calls |
| CD-interop-38 | 10.2 | The format of `.canoa/api/<target>.txt`: the order of entries (equal names in source order), the `[if]` condition ... |
| CD-interop-39 | 11 | `cn_isolate()` on a second thread traps in a debug build |
| CD-interop-40 | 12.1 | The commands, folders and error forms of `canoa check --compile`; which sources it writes first ... |
| CD-interop-41 | 12.2 | Ratified in FFI11 and ID3 (R1-021, R5-035): `.canoa/check/ts/` holds the generated files, the runtime file, copies of the hand-written TypeScript files, and its own `tsconfig.json`. Its `files` names every file that the compiler wrote ... |
| CD-interop-42 | 4.1 | A tag followed at once by a backtick is always a raw text token ... |
| CD-interop-43 | 4.2 | A `rust` raw block under a condition that leaves a native condition for Rust is an ... |
| CD-interop-44 | 6.4 | The conversion of a foreign function to a Canoa function type copies each argument whose type is not shared; `canoa check --copies` lists such a conversion as one entry with the reason `boundary` |
| CD-interop-45 | 10.1 | A TypeScript file that calls an `export` function that is not `public` calls the internal form ... |
| CD-interop-46 | 12.3 | Ratified in FFI11 and TOOL11 (R1-020). Check lines, host function names in generated imports ... |
| CD-interop-47 | 10.1 | A `public` native entry declares every parameter with no native default; a rest parameter is an array parameter; a pattern parameter is an error. The pattern part, `_` and the functions of the `impl` ... |
| CD-interop-48 | 10.1 | An `&` parameter of function type in a `public` function or an `extern fn` is the error `boundary-amp-function` (owner, conflict C16) |
| CD-interop-49 | 10.1 | A `Json` constraint of a `public` function or an `extern fn` is the error `boundary-json-constraint` in 0.1; the JSON items of a `public` type for native callers are [next] (owner, conflict C17) |
| CD-interop-50 | 3.8 | An `extern fn` in an `impl` is the error `extern-in-impl` (the proposal of O16) |
| CD-interop-51 | 7.2, 7.3 | Two imports of one name, or an import and a declaration, in `#if` branches with disjoint sets are legal: functions and bindings with equal signatures, types with one declaration, foreign names always ... |
| CD-interop-52 | 6.5, 9.5 | Native code never changes the content of a `Bytes` that it gave to Canoa or got from Canoa: the type is shared |
| CD-interop-53 | 5.1 | A relative `rust:`, `swift:` or `kotlin:` specifier names a hand-written file of the package ... |
| CD-interop-54 | 3.11 | An `extern fn` can name its hand-written file with `from` and a path with no extension ... |
| CD-interop-55 | 12.1 | On macOS, `canoa check --compile` builds a Swift package that lists iOS a second time, for the simulator of iOS ... |

### language/prelude-and-std.md

49 chapter decisions, `CD-prelude-n`. Full rules: [language/prelude-and-std.md, "21. Index of the chapter decisions"](language/prelude-and-std.md#21-index-of-the-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-prelude-1 | 2.1 | The declaration files are the ten files of section 2.1 under `crates/canoa_check/prelude/`, embedded with `include_str!` ... |
| CD-prelude-2 | 2.2 | The eight additions of the prelude dialect are legal only in a declaration file (SYN12), which step 1 knows by `FileId::is_declaration`. In a user file each addition gives one diagnostic: the error of the ... |
| CD-prelude-3 | 2.2 | The constraints `AnyNumber`, `AnyWhole` and `Joinable` exist only in declaration files |
| CD-prelude-4 | 2.3 | A key has the form `<owner>.<name>[.<variant>]` ... |
| CD-prelude-5 | 2.4 | A name that a module declares or imports hides the prelude name; methods are never hidden |
| CD-prelude-6 | 2.5 | Of the intrinsics, only `string(x)`, `toFixed`, `join` and `html.escape` have a native append form |
| CD-prelude-7 | 3.1 | Ratified: now STR7. `print` ignores an error of the native write, also at a flush, and never traps |
| CD-prelude-8 | 3.2 | A call stands directly in a `test` block when its nearest enclosing function ... |
| CD-prelude-9 | 3.2 | Ratified: now MOD4. `assert` has an optional `message` |
| CD-prelude-10 | 3.3 | `trap` writes its message as it is ... |
| CD-prelude-11 | 4.2, 4.3 | `int.MIN`, `int.MAX`, `float.MAX`, `float.EPSILON` and `isFinite` exist |
| CD-prelude-12 | 4.5 | `Math` has exactly the eight constants, `abs`, `sign`, `min` and `max` on every number type, `floor` ... |
| CD-prelude-13 | 6 | `string.fromUtf8` keeps a byte order mark |
| CD-prelude-14 | 6, 15.2 | Removed: STR3 makes `replaceAll` read the `$` patterns as TypeScript does ... |
| CD-prelude-15 | 8.1 | Removed: VAL4 already makes `findLast` a new value, because 0.1 has only the projections that VAL4 lists |
| CD-prelude-16 | 8.2 | Ratified: now ERR2. A comparator that a target finds inconsistent traps only with `invalid argument` |
| CD-prelude-17 | 8.2 | Ratified: now TYP4. The one-`null` rule of TYP4 holds for every member of `Array` ... |
| CD-prelude-18 | 8.2 | `join` exists for the element types of `Joinable` |
| CD-prelude-19 | 11.2 | Range bounds are `int`, and `Range` is a type name of user code ... |
| CD-prelude-20 | 12.1 | `Result` has `map`, `mapErr`, `ok` and `err` |
| CD-prelude-21 | 13 | Removed: VAL1 already says that a copy of a `Task` refers to the same task ... |
| CD-prelude-22 | 14 | `TextWriter` has exactly `TextWriter()`, `write` and `toString` in 0.1; other members are not in 0.1 |
| CD-prelude-23 | 17.3 | A variant without payload of an enum with payload is `{"kind":"Empty"}` ... |
| CD-prelude-24 | 17.3 | The escapes that `encode` writes in a JSON string |
| CD-prelude-25 | 17.4, 17.8 | Removed: STD3 rule 8 gives the order of the errors (ruling R1-059) |
| CD-prelude-26 | 17.5 | Removed: STD3 rules 5 and 6 now apply to the values that the walk reads (ruling R1-058) |
| CD-prelude-27 | 17.5 | `f32` decodes by rounding to `float`, then to `f32` |
| CD-prelude-28 | 17.5 | Base64 decoding is strict |
| CD-prelude-29 | 17.5 | Enum decoding accepts only what `encode` writes; a raw `int` value uses the whole-number rule |
| CD-prelude-30 | 17.6 | The path syntax and the messages of `JsonError` |
| CD-prelude-31 | 2.2, 17.7 | `json.Value` has the key `json.Value` and its own codec in the runtime: decode accepts any JSON, encode writes the JSON that it holds |
| CD-prelude-32 | 18.1 | `time.sleep` waits on the clock of `monotonic` ... |
| CD-prelude-33 | 18.2 | `env.get` gives `null` for a variable that is not set and for an invalid name; a value that is not valid text has U+FFFD in place of each invalid sequence (on Deno `null`); a ... |
| CD-prelude-34 | 18.3 | `process.args()` reads the list that `cn_main` keeps ... |
| CD-prelude-35 | 18.4 | The five entities of `html.escape` |
| CD-prelude-36 | 19.1 | The option records are the named types `FetchOptions` and `ServeOptions` |
| CD-prelude-37 | 19.1 | How `serve` fills a `Request` ... |
| CD-prelude-38 | 19.2 | `Headers` names compare with ASCII case folding; `Headers` equality ignores order and spelling ... |
| CD-prelude-39 | 19.3 | The `content-type` texts of the `Response` helpers ... |
| CD-prelude-40 | 19.4 | The steps of `fetch`: URL check, timeout, request ... |
| CD-prelude-41 | 19.5 | The default host is `"0.0.0.0"`, bound as Rust `TcpListener::bind`; HTTP/1.0 and HTTP/1.1 only |
| CD-prelude-42 | 19.5 | A handler trap or a response that cannot be written ... |
| CD-prelude-43 | 8.1 | `xs.clear()` removes every element of an array |
| CD-prelude-44 | 8.1 | `min()` and `max()` give the first of the elements that `compare` finds equal |
| CD-prelude-45 | 8.1, 8.2 | `sortBy(key)` calls `key` one time for each element, in index order, before it compares |
| CD-prelude-46 | 12.2 | Ratified: now ERR5. `Error` is an opaque type with the properties `name` and `message` ... |
| CD-prelude-47 | 17.3 | Ratified: now STD3. A payload field whose value is `null` is left out of the JSON ... |
| CD-prelude-48 | 2.2 | The declaration files have no form for a message |
| CD-prelude-49 | 19.5 | The limits of `serve`: `maxBodyBytes` and 30 seconds for each part |

### language/typescript-forms.md

29 chapter decisions, `CD-tsforms-n`. Full rules: [language/typescript-forms.md, "22. Chapter decisions"](language/typescript-forms.md#22-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-tsforms-1 | 2.3 | The primary span of a parser row covers the tokens that are not Canoa ... |
| CD-tsforms-2 | 2.3 | The fix of a parser row is computed from the tree ... |
| CD-tsforms-3 | 2.4 | A checker row with a finder refines that finder: the finder tests the shapes of its rows in table order and reports its own name and code with the message and fixes of the ... |
| CD-tsforms-4 | 2.4 | The diagnostic of a row of a TypeScript name covers the whole call or member access, and the tokens inside give no second diagnostic |
| CD-tsforms-5 | 2.5 | The holes of a message follow `diagnostics.md`, section 5.2 ... |
| CD-tsforms-6 | 2.6 | Every fix adds parentheses where a moved or replaced expression needs them and around a function ... |
| CD-tsforms-7 | 2.6 | A fix is safe when it passes five tests: one form, same reading, same result (except the differences of VAL1, VAL10 and TYP4 that the message names), nothing lost, idempotent |
| CD-tsforms-8 | 2.7 | `canoa fix` runs rounds of check and apply on the named files or the root package: safe fixes only, sorted by their smallest start offset and then the order of their diagnostics, a fix ... |
| CD-tsforms-9 | 2.7 | The language server offers each fix as a quick fix, prefers the safe fix, and offers `source.fixAll.canoa`; the VS Code extension sets it on save as `"explicit"` for `canoa` |
| CD-tsforms-10 | 2.8 | Each row has check case folders `tests/check/syntax-<key>/` or `syntax-<key>-<n>/`, one for each line, shape, further message and kind of a fix that is safe for some forms only, built from the text without the marks ... |
| CD-tsforms-11 | 2.9 | The keys of the evidence stay, except `ts-string-old`, which is split into `ts-string-substring`, `ts-string-replace`, `ts-string-split-empty` and `ts-string-charcodeat`; no key ends with a digit |
| CD-tsforms-12 | 2.9 | The table is the statics `TS_LINES` and `TS_SAMPLES` (types `TsLine` and `TsSample`) of `canoa_base::ts_forms` ... |
| CD-tsforms-13 | 4.1 | The fix of `ts-union` and `ts-literal-union` exists only for the whole right side of a `type` ... |
| CD-tsforms-14 | 4.2 | The fix of `ts-intersection` joins the fields of record operands of the same file, in order ... |
| CD-tsforms-15 | 5.1 | The fix of `ts-for-c` covers four head shapes ... |
| CD-tsforms-16 | 5.2 | The fix of `ts-do-while` replaces `do` with `while (true)` ... |
| CD-tsforms-17 | 5.3 | The fix of `ts-switch` writes a `match` with block arms in a fixed layout ... |
| CD-tsforms-18 | 6.1 | For an expression statement `c && e`, the checker reports `ts-and-guard` before it checks the operands against `bool`, so the form gives one diagnostic |
| CD-tsforms-19 | 6.1 | `<T>` before an operand is the shape `<T>x` of `ts-as`, and the checker reports no `as-on-canoa-value` on it. A `<` that passes the test of `grammar.md`, section 9.4, is the row `ts-generic-lambda` (ruling R5-003) |
| CD-tsforms-20 | 8.1 | The fix of `ts-class` converts a class with no heritage, no constructor ... |
| CD-tsforms-21 | 11 | The fix of `ts-try-error` inserts `.mapErr((e) => e)`, so the text parses, and the checker names the type of the conversion when no implicit conversion (TYP8) applies. Ratified in ERR1 (R5-025) |
| CD-tsforms-22 | 15.1 | The fix of `ts-console` with several arguments builds one template ... |
| CD-tsforms-23 | 16 | The names of `ts-dom-global` are a closed list in 0.1 |
| CD-tsforms-24 | 2.4 | The own checker rows are `ts-floating-call`, `ts-await-sync`, `ts-then`, `ts-index-of`, `ts-import-default`, `ts-export-star` and `ts-string-split-empty` |
| CD-tsforms-25 | 20 | The page "Coming from TypeScript" is printed by a pure function from the statics of `canoa_base::ts_forms` ... |
| CD-tsforms-26 | 3 | A `fn` without a body gives no `missing-body` when the same list of items holds another `fn` of its name (the form is `ts-overload`, one diagnostic at the second declaration), or when `declare` stands ... |
| CD-tsforms-27 | 7 | The fix of `ts-plus-text` writes one template for the left chain of `+` that holds the ... |
| CD-tsforms-28 | 13 | For a lambda as the second argument of `replaceAll` on a `string`, the checker reports `ts-string-replace-function` before it types the lambda, and types the lambda with the expected type `{error}`, so the form gives ... |
| CD-tsforms-29 | 2.7 | `canoa fix` changes no top-level item and no import in which the parser missed a token (`expected-token` and the other codes of the list) or found a `return` inside an expression: its fixes wait for the repair. |

### language/diagnostics.md

36 chapter decisions, `CD-diagnostics-n`. Full rules: [language/diagnostics.md, "12. Chapter decisions"](language/diagnostics.md#12-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-diagnostics-1 | 2.2 | The severity of a diagnostic is the severity of the row of its code; one code has one severity; no flag changes it in 0.1. Target compiler text is split into `target-text-error` and `target-text-warning` ... |
| CD-diagnostics-2 | 2.3 | Where the defining chapter gives no primary span, the six default span rules hold in their ... |
| CD-diagnostics-3 | 4.1 | A fix has at least one edit ... |
| CD-diagnostics-4 | 2.5 | The mark "unnecessary" is set on exactly six codes ... |
| CD-diagnostics-5 | 3, rule 8 | A checker row of SYN14 with a finder reports with the code of its finder ... |
| CD-diagnostics-6 | 3, rules 7, 9, 10 | No rule of step 3 reports at a node of type `{error}` |
| CD-diagnostics-7 | 2.4, 5.1 | The ten rules for message templates, and the five rules for notes |
| CD-diagnostics-8 | 6.2, 6.4 | Each range is cut into blocks of 100 codes by topic, except the two blocks of ... |
| CD-diagnostics-9 | 6.3 | A name is ASCII lower-case letters, digits and `-`, starts with a letter ... |
| CD-diagnostics-10 | 6.6 | A TEST2 mark names a code or the one name of its row; a name is compared byte for byte; the runner compares codes |
| CD-diagnostics-11 | 6.5 | Lexer and parser rows of SYN14 take codes CN1501 to CN1799, own checker rows CN2701 to CN2999, the first ones in the order of `typescript-forms.md`, and a row added later the next free code ... |
| CD-diagnostics-12 | 6.1 | The range of a code follows the subject of its rule, not the step that finds it or the chapter that defines it (TOOL5) |
| CD-diagnostics-13 | 7.1 | `s.split("")` has only the code of the own row `ts-string-split-empty` (CN2707) |
| CD-diagnostics-14 | 7.2 | `always-traps` is a warning of step 3 for a closed list of forms that trap on ... |
| CD-diagnostics-15 | 7.3 | `property-call`: a call with parentheses of a member marked `@property` is an error of step 3 ... |
| CD-diagnostics-16 | 7.4 | `prelude-only-form`: a form of the prelude dialect in a user file that no user rule covers, and a mark with the form of a TypeScript decorator in any file, is an error of step ... |
| CD-diagnostics-17 | 7.5 | `reexport-cycle`: one error of step 2 for each cycle of re-exports ... |
| CD-diagnostics-18 | 7.6 | `foreign-reexport`: a re-export of a name of a foreign import is an error of step 1 |
| CD-diagnostics-19 | 7.7, 7.8 | The unnamed rows of `interop.md`, section 13 and the rows of `execution.md` ... |
| CD-diagnostics-20 | 7.9 | The templates of the internal errors CN0001 to CN0003 ... |
| CD-diagnostics-21 | 7.10 | A target compiler diagnostic has the message "\<native code>: \<native message>", with no code span, or the native message alone when the tool gives no code. Its first note names the tool; a child ... |
| CD-diagnostics-22 | 7.11 | `api-changed` and `api-file-missing` are warnings of stage A, not in the editor, with the messages of `interop.md`, section 10.2. This chapter adds the templates of a new and of a gone entry, the spans, ... |
| CD-diagnostics-23 | 7.8 | `rust-panic-abort` is a warning of step `H` of `canoa check` for the target `rust`, one for each profile, at the key `rust` in `"targets"` of the root `canoa.json`, with a note that names the ... |
| CD-diagnostics-24 | 7.12 | The diagnostics of the project model are about `canoa.json` files and have the step `P` ... |
| CD-diagnostics-25 | 7.12 | A dependency key that differs from the `"name"` of its package is the error `dependency-name-mismatch`; its fix renames the key and is not safe |
| CD-diagnostics-26 | 7.12 | A package of the build unit that does not list a target of the root package gets `dependency-target-missing`, once for each missing target, at the first entry that names it |
| CD-diagnostics-27 | 7.12 | Two packages of one build unit with one `"name"` are the error `package-name-collision`; so are two names that are equal after `-` becomes `_`, and a top-level module or folder with the name of ... |
| CD-diagnostics-28 | 7.12 | A source folder that does not exist is the error `source-folder-missing` of the project model; the client passes the missing folders, and a source file under such a folder ends the error |
| CD-diagnostics-29 | 7.12 | `typescript-not-checked` and `typescript-version-unsupported` are warnings, since the value has no severity "note"; under `--compile` the cause is the error `target-not-checked` (FFI11) |
| CD-diagnostics-30 | 8.8 | `filter-length` is a warning, as every other lint |
| CD-diagnostics-31 | 8.8 | `text-index-loop` is reported by step 3 |
| CD-diagnostics-32 | 8.1 | A diagnostic of the step `P` comes with tier 1. A diagnostic of the step `H` has its primary span in the root `canoa.json` |
| CD-diagnostics-33 | 7.7 | An attribute outside the places of SYN13 is `misplaced-attribute`; `attribute-host-form` is only for an `extern fn` with a body that has no entry for the target |
| CD-diagnostics-34 | 1, 5.3 | A template stands in double quotes, `\"` in it is `"`, and it is printed as written, backticks included; in the Markdown text of this chapter a hole outside backticks has a backslash before ... |
| CD-diagnostics-35 | 8.1, 7.12 | Step `P` is the project model of `Workspace::snapshot`: the checks of the `canoa.json` files, their paths, the source folders, the dependencies and the entry module, `entry-without-main` included, before step 2; `Snapshot::build` returns its diagnostics ... |
| CD-diagnostics-36 | 5.2 | The default fills of holes: names as written; types in the notation of `types-and-checking.md`, section 1.2; source text with white space runs made one space; `<line>` from 1, filled by `sig_diagnostic` for step 2; ... |

### targets/typescript.md

61 chapter decisions, `CD-ts-n`. Full rules: [targets/typescript.md, "20. Index of the chapter decisions"](targets/typescript.md#20-index-of-the-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-ts-1 | 2.3, 12.2 | `lib` is `es2025` alone; the runtime reaches the host only through `cn_g` ... |
| CD-ts-2 | 2.4 | The closed table of forms that the printer and the runtime never write |
| CD-ts-3 | 3.1 | A dependency module is `cn_deps/<name>/<path in the package>.ts` below the root of every layout |
| CD-ts-4 | 3.2 | The relative specifier algorithm: drop the common folders, `../` for each folder left, `./` when none; no final `.ts` of a generated module file in the Vite and Bun layouts, and the mirror file ... |
| CD-ts-5 | 3.2 | A `ts:./x` specifier is the relative path from the generated file to the same file ... |
| CD-ts-6 | 3.4 | A method `m` of `T` is the function `T_m` ... |
| CD-ts-7 | 3.4 | A made name is its canonical spelling of `../toolchain/ir.md`, section 12.5, with its number |
| CD-ts-8 | 3.4 | A name of the name table is `cn_<name>` ... |
| CD-ts-9 | 3.5 | One value import line and one `import type` line for each specifier ... |
| CD-ts-10 | 3.6 | A made item takes the line of the start of its `Origin::Made` span for its position comment: the type for a derived item of a named type, the node that first needed it for ... |
| CD-ts-11 | 3.6, 4 | Two-space indent, `;`, double quotes ... |
| CD-ts-12 | 4 | A prelude or `std` type that is not a TypeScript built-in type is a runtime type ... |
| CD-ts-13 | 4, 5.10, 15.5 | Inside the project, arrays, maps and sets are mutable types ... |
| CD-ts-14 | 5.2 | A narrowed payload read is `s.radius` ... |
| CD-ts-15 | 5.5 | The names `cn_p<i>_<kind>` and the TypeScript types of the hidden parameters of TYP13 |
| CD-ts-16 | 5.5 | A type argument with no derived item passes a runtime function ... |
| CD-ts-17 | 5.9 | A test is the exported function `cn_test_<index>`, the made name `Test { index }` of `../toolchain/ir.md`, section 12.5, `async` when it awaits |
| CD-ts-18 | 6.1, 7.9, 13 | A template with no text and one hole prints as the expression of the hole when that expression is a `string` (a `string`, a `char` through `String.fromCodePoint`, the optional of a `string` or a ... |
| CD-ts-19 | 6.4 | `json.decode` prints `cn_jsonDecode(text, cn_jsonr_T, deep)`, with `deep` true for a type that holds itself or `json.Value` |
| CD-ts-20 | 6.4 | Each JSON operation is a call of a `cn_j*` runtime function ... |
| CD-ts-21 | 7.1, 7.6, 7.7 | Every local and every lambda parameter and result carries its type ... |
| CD-ts-22 | 7.4 | A `for (&x of xs)` over a `StoreBack` element type is an index loop that reads ... |
| CD-ts-23 | 7.5 | A `match` statement is an `if` chain, never a `switch`; a subject that is not simple is `const cn_v: T = <subject>;` at the start of a block around the chain, and the bindings ... |
| CD-ts-24 | 7.7, 13 | A rest parameter is one array parameter, also inside the project ... |
| CD-ts-25 | 7.8 | A part of an optional chain that is not simple is a temporary of the chain ... |
| CD-ts-26 | 7.12 | The size limit `2^31 - 1` is tested on the path that grows a value |
| CD-ts-27 | 8, 16 | An index read of a type-parameter element is `xs[i] as T` after the length test |
| CD-ts-28 | 9.2 | Copied captures, except a frozen capture, are made by an arrow called in place ... |
| CD-ts-29 | 10 | Lowering hoists the stored parts of a `Spawn` into temporaries (ir.md 9.5) |
| CD-ts-30 | 11.1 | The texts of `cn_main` for the eight forms of `main` |
| CD-ts-31 | 11.1 | `cn_start(true)` arms the timer at once; `cn_start(false)` lets `cn_spawn` arm it (ASY6) |
| CD-ts-32 | 11.1 | The terminal test is `isatty(1)` of `node:tty` |
| CD-ts-33 | 11.3 | `RtOp::Flush` is `if (cn_outSize !== 0) cn_flush();`, with `cn_outSize` an exported live binding |
| CD-ts-34 | 11.4 | A lazy cell keeps its value in a private `let` with the user name ... |
| CD-ts-35 | 11.4 | Reads and writes of module state across modules go through `cn_get_<x>` and `cn_set_<x>` |
| CD-ts-36 | 11.5 | A host imports `cn_isTrap` and `CnTrap` from the runtime specifier of its layout |
| CD-ts-37 | 11.6 | `cn_error(e)` gives `{ name: e.name, message: e.message }` for an `Error` ... |
| CD-ts-38 | 11.7 | The test entry `cn_test.ts` imports the modules as `cn_m1`, `cn_m2`, ... and lists each test with its name, file and line |
| CD-ts-39 | 12.1, 17.1 | The runtime text depends only on the platform, through the line `const cn_server: boolean = true;` |
| CD-ts-40 | 12.1, 19.3 | A build on disk writes the runtime items that the build unit uses; a loader and the conformance build write every item |
| CD-ts-41 | 12.10 | The strict Base64 decoder, with no `atob` |
| CD-ts-42 | 7.12, 12.13, 13 | `cn_pushAll`, `cn_spliceAll` and `cn_concatAll` for spread parts of `push`, `unshift`, `splice` and `concat` |
| CD-ts-43 | 14.2 | A record conversion reads each field that it reads two times into a typed local `cn_f<n>` ... |
| CD-ts-44 | 15.1 | The list of the type ranges that the JavaScript flavour blanks; it is the list of `../toolchain/architecture.md`, section 14.2, rule 3 |
| CD-ts-45 | 3.6, 14.1 | A form that is the whole condition of `if` or `while` has no outer parentheses of ... |
| CD-ts-46 | 15.5 | The head of each kind of entry in `.canoa/api/ts.txt` |
| CD-ts-47 | 13 | `includes`, `indexOf` and `lastIndexOf` take the native member, and `float` and `f32` elements take `indexOf` |
| CD-ts-48 | 7.5 | The test of an optional match subject starts with `v !== undefined && ` |
| CD-ts-49 | 5.7 | A host-form call whose result needs the entry conversion is an arrow called in place: `((cn_v: T'): T => conv(T, cn_v))(c)`; a `T?` with no other work is `(c ?? undefined)` |
| CD-ts-50 | 5.7 | The ERR5 forms: the caught value `cn_e`; the wrapper `cn_x_<name>` at the place of the `extern fn` with its visibility; the `Ok` and `Err` literals; `await` inside the `try` for `extern async fn` |
| CD-ts-51 | 5.10 | Below the top of a value the entry conversion only checks and writes nothing: `-0`, an `f32` value and a `null` stay, and a nested native function value gets no wrapper; the test of ... |
| CD-ts-52 | 5.10 | The native entry of a `public` function: the checks and the call inside one `try` ... |
| CD-ts-53 | 5.10 | The body `cn_b_<name>` is `export`; every Canoa call and value use of a `public` function names it; a method body is `cn_b_T_m` |
| CD-ts-54 | 3.6, 8 | Parentheses stand exactly where the text without them parses as another expression or not at all ... |
| CD-ts-55 | 3.5, 5.7, 15.4, 15.5 | A module that calls a host-form `extern fn` of another module imports the host function from the host file; an exported host-form `extern fn` without `Result` is also re-exported by its module, in the ... |
| CD-ts-56 | 7.3 | `Drop(e)` prints `e;`, and `(e);` ... |
| CD-ts-57 | 7.5 | A `match` with a guard in an arm whose pattern binds a name reaches the printer as the labeled block of `../toolchain/ir.md`, section 11.4 (row 24): the bindings of the arm, then the guard ... |
| CD-ts-58 | 3.6 | The order of a generated file: the header line, the imports, the re-exports, the raw blocks, the items, `cn_check`, the export lines of the name table and of the ERR5 wrappers (`export { cn_x_<name> as <name> };`) ... |
| CD-ts-59 | 5.7 | An import alias of another module's host-form extern keeps the native export name on the left and the local alias on the right; a Result wrapper is imported from the declaring module |
| CD-ts-60 | 11.1, 11.3 | On Bun `print` writes with `console.log`, and the terminal test is `isTTY(1)` of `process.binding("tty_wrap")` |
| CD-ts-61 | 5.5, 12.1 | The runtime on disk holds `cn_id`, `cn_eqPlain` and the other hidden functions of the plain types when the build unit has a generic `public` function ... |

### targets/rust.md

46 chapter decisions, `CD-rust-n`. Full rules: [targets/rust.md, "17. Chapter decisions"](targets/rust.md#17-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-rust-1 | 4.1, 5.1 | A plain enum derives `Copy`, and a plain type is passed by value |
| CD-rust-2 | 3.5 | The name and the parameters of an `extern fn` are `snake_case` in both forms; two names of one scope that are equal after a conversion are an error |
| CD-rust-3 | 3.6 | A top-level `const` or `let` is `UPPER_SNAKE`; a module never imports a `const` or `static` of another module; a local with the Rust name of a top-level binding of its module is an error |
| CD-rust-4 | 3.5 | A local, a parameter or a pattern name `self`, `super`, `crate`, `Self`, `None`, `Some` ... |
| CD-rust-5 | 3.5 | A use of a Rust prelude item or of a primitive type in a module that declares that name, or whose `use` lines bring it in, is written with its full path; a path ... |
| CD-rust-6 | 3.7, 7.5 | The cell rules of section 7.5 ... |
| CD-rust-7 | 12.2 | `wrap_div` and `wrap_rem` are generic over the runtime trait `CnFixed` |
| CD-rust-8 | 5.4 | An `impl` `const` that is not a Rust `const` is an associated function ... |
| CD-rust-9 | 3.7, 5.10 | A test is `cn_test_<index>`, the made name `Test { index }` of `../toolchain/ir.md`, section 12.5; the test program is `<out>/cn_test.rs` with `pub fn cn_test_main` and `cn_rt::cn_test_run` |
| CD-rust-10 | 6.4 | A type argument for a `Json` constraint that is or holds `i64` or `Bytes` is the error `json-type-argument` with the Rust target (TYP7). It holds one as an element, a key or a value, ... |
| CD-rust-11 | 10.1 | The printer of the entry module reads `EmitOptions::uses_async` (ASY6) |
| CD-rust-12 | 10.3 | Withdrawn: the form is the closure with a written type of O18, because a nested `fn` cannot hold a capture |
| CD-rust-13 | 10.2, 11.2 | In a test build, `finish` calls `cn_test_trap` for an unobserved trap, and the panic hook under `panic = "abort"` calls it for a trap; a program never holds these lines |
| CD-rust-14 | 3.1 | A module file and a folder with the same name share one `mod`; a name of the type name space named like a child module is an error; a child module named like a ... |
| CD-rust-15 | 5.7 | A lazy `const` holds `T` in `CnLazy<T>`, with no `Cell` or `RefCell` |
| CD-rust-16 | 5.7 | A plain `const` without a Rust constant form is a leaked `&'static T` in a `thread_local!` ... |
| CD-rust-17 | 4.1, 10.3 | The type of an `async` function value is `Rc<dyn for<'a> Fn(A'a) -> cn_rt::CnFuture<'a, R'>>`, with `'a` on every reference of the parameter forms; with no reference it is `Rc<dyn Fn(A') -> cn_rt::CnFuture<'static, R'>>` |
| CD-rust-18 | 4.1, 7.4, 9 | The read-only form of `TextWriter` is `&String` ... |
| CD-rust-19 | 7.1 | A loop over a map or a set binds views where the IR marks it `View`; a `Consume` loop walks a list of copies |
| CD-rust-20 | 4.1, 7.2, 10.3 | An only-called parameter of a recursive function is `&mut dyn FnMut`; every other only-called parameter is `impl FnMut`; an `await` of a call of a recursive `async` function boxes the future |
| CD-rust-21 | 10.1 | Withdrawn (R5-028): a Rust library follows TGT6 by names |
| CD-rust-22 | 13 | In an intrinsic row, a lambda argument is printed in parentheses and called inside the printed ... |
| CD-rust-23 | 7.2, 8, 13 | The outer parentheses of a printed form stand only where it is an operand ... |
| CD-rust-24 | 3.5, 7, 9 | A copy of a value whose type has `TypeDecl::clone_method` is printed `Clone::clone(r)`, not `<e>.clone()` |
| CD-rust-25 | 3.7, 7.5, 9 | A `const` alias of a part of a top-level `let` borrows from a guard `cn_g<n>` that a `drop` ends after its last use |
| CD-rust-26 | 4.4, 13 | A `split` whose list is only iterated, indexed and measured keeps `&str` parts (`cn_rt::Parts` or the iterator); a part that escapes becomes a `String` (owner, conflict C19) |
| CD-rust-27 | 5.1, 5.2 | A phantom type parameter gets the field `cn_marker: PhantomData<fn() -> T>` (in an enum, in the first variant), and the derive list becomes impls with no bound on it (owner, conflict C13) |
| CD-rust-28 | 4.1 | A list, a map, a tuple, an optional or an unnamed record of functions over a type parameter is built again where it enters or leaves a generic declaration; an `&` place and a named generic type with such a function are the error `rust-generic-function` |
| CD-rust-29 | 5.7 | A top-level `let` that is a list of plain elements, whose every use is one access, stands in its thread-local as a `cn_rt::CnList` ... |
| CD-rust-30 | 5.4, 5.7 | A lazy `const`, of the module or of an `impl`, is read through its static reference in every place that takes a view |
| CD-rust-31 | 6.4 | `json.decode` reads a text in one pass; for everything unusual, and for a type that holds itself inside of 32 arrays and objects, the reader with the list of nodes decides from the start |
| CD-rust-32 | 7.2 | A function without captures that goes to a generic function is made one time in a thread and kept |
| CD-rust-33 | 9 | A capture of an async lambda whose copy allocates stands in an `Rc`, and each call clones the handle |
| CD-rust-34 | 7.5 | A copy of a part of a cell clones the part alone, inside a block that ends the borrow |
| CD-rust-35 | 7.5 | An argument that a declared function only reads borrows its cell until the call ends |
| CD-rust-36 | 12.2 | A lookup in a map or a set borrows its key, and a map of 8 entries or fewer has no table |
| CD-rust-37 | 6.4, 7.4 | The JSON text of a type goes into one buffer of the size of its last text, and the quotes join the constant text next to them |
| CD-rust-38 | 6.4 | The one-pass reader of a type also reads the query of a URL, for a package that asks for it |
| CD-rust-39 | 6.4 | A default that calls a function runs in the one-pass reader when its object is the whole text |
| CD-rust-40 | 10.3 | An `async` lambda that only awaits a call of one of its parameters returns the future of that call |
| CD-rust-41 | 10.3 | The box of an `async` function value without captures holds the future of the call alone |
| CD-rust-42 | 10.4 | A host asks `cn_main_is_woken()` whether the main task waits for its turn |
| CD-rust-43 | 5.5 | A short list and the digits of an `int` for one read-only argument stand on the stack, and a function that only forwards is inline |
| CD-rust-44 | 7.4 | The text and the inner text of an enum without payload and without raw values are a `&'static str` |
| CD-rust-45 | 7.4 | A chain of `replaceAll` calls that each replace one ASCII character is one pass over the text |
| CD-rust-46 | 7.4 | A host can give a faster form of `replace_signs_to` in `CN_REPLACE_SIGNS` |
| CD-rust-47 | 7.1 | A loop that only adds one number of each element tests one sum for each 256 elements, and each sum only near the limit of `int` |
| CD-rust-48 | 13 | The list of a `split` in the view form holds up to eight parts with no allocation |

### targets/swift.md

47 chapter decisions, `CD-swift-n`. Full rules: [targets/swift.md, "17. Chapter decisions"](targets/swift.md#17-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-swift-1 | 2.2 | The output compiles with and without `-default-isolation MainActor`; every declaration whose isolation would otherwise come from the default isolation has its isolation word (a top-level declaration and each member of an `extension`); a field, ... |
| CD-swift-2 | 2.4 | Only the runtime imports the C library ... |
| CD-swift-3 | 3.4 | A variant name starts with a small letter in every enum ... |
| CD-swift-4 | 3.5 | In a build unit with the Swift target, two `export` or `public` top-level names with one ... |
| CD-swift-5 | 3.4 | A user name in the list L1 is written `cn_<name>` in every scope ... |
| CD-swift-6 | 5.2 | A `string` raw enum has a written `init?(rawValue:)` that compares with `cnStrEq`; an `int` raw enum keeps the native one |
| CD-swift-7 | 5.4, 6.1 | The items right after a named type ... |
| CD-swift-8 | 5.2 | An enum with payload has the accessors `cnIs_V` and `cnGet_V_f`; a legalized variant test and a narrowed payload read use them |
| CD-swift-9 | 5.5 | A parameter prints `= <d>` exactly when `ParamDefault::native` holds. `legalize` sets it false for a `@MainActor` default function on a function that is not `@MainActor`, and it resolves every left-out argument by rule 5 ... |
| CD-swift-10 | 7.1 | Every binding writes its type, except a writer whose initializer names its type ... |
| CD-swift-11 | 7.1 | A compound assignment prints `p = <op form>`, `+=` on `string` the native append ... |
| CD-swift-12 | 11.2 | Every growth of an array or a map tests the length against 2^31 - 1 and ... |
| CD-swift-13 | 4.2, 13 | Non-generic code flattens the result of `at`, `first`, `last`, `find`, `findLast`, `pop` ... |
| CD-swift-14 | 5.6, 12.2 | Each TYP13 constraint is a runtime protocol: `CnEq`, `CnKey`, `CnCompare`, `CnShow` (also for `Joinable`), `CnJson`; `Copy` has none |
| CD-swift-15 | 12.1, 12.2 | The runtime is written item by item when used; `core` and `CnWriter` always; `CnMap` has an index into insertion-ordered slots; `CnSet` wraps `CnMap<T, CnVoid>` |
| CD-swift-16 | 12.2 | `CnResult` is an enum with `ok` and `err`; `CnError(error)` takes the type name and `String(describing: error)` |
| CD-swift-17 | 2.2, 12.2 | `CnWriter` keeps a raw UTF-8 buffer in a final class, copied on write ... |
| CD-swift-18 | 11.3 | Each `print` writes its line into a local writer and appends it to the 64 KiB buffer; terminal, flush hook and before-host flush as in section 11.3. The local writer is ratified as STR7 ... |
| CD-swift-19 | 11.2 | Under the start function `cnTrap` writes the `FAILED` line in a test program, flushes standard output ... |
| CD-swift-20 | 11.1 | The text of `cnMain` and its call line for each form of `main` |
| CD-swift-21 | 4.1, 12.2 | A std type is a runtime type with the prefix `Cn`; the JSON codecs use `CnJsonWriter` and `CnJsonReader` with the listed API |
| CD-swift-22 | 2.3, 7.3, 8.2 | `Math.abs`, `Math.min`, `Math.max` print `Swift.abs`, `Swift.min`, `Swift.max`; a range loop prints `Swift.stride`; the C math functions print the runtime wrappers `cnSin` to `cnHypot` |
| CD-swift-23 | 5.7 | A lazy cell is one `@MainActor var cn_cell_x: CnCell<T>` with `state` and `value`, and the access function `cn_get_x`; a write runs `cn_get_x()` first |
| CD-swift-24 | 5.11 | A test is the internal function `cn_test_<index>_<m>`; the test program `cn_test.swift` lists `CnTestCase` values |
| CD-swift-25 | 7.2, 12.2 | A tuple is `CnTuple2` to `CnTuple6` with the fields `p0` to `p5` and an unlabeled `init` |
| CD-swift-26 | 3.4 | In a written `init`, a field whose name is a keyword takes the internal name `cn_f<i>` |
| CD-swift-27 | 10.2 | A task is a `@MainActor` final class with the value and the handle ... |
| CD-swift-28 | 7.4 | A tuple or record pattern matches on a native tuple of the parts in the head ... |
| CD-swift-29 | 7.6 | `m.set(k, f(m.get(k) ?? d))` prints `m.cnSetWith(k) { ... }` with one hash lookup |
| CD-swift-30 | 3.3, 5.2 | A member that satisfies a protocol requirement (`==`, `cnCmp`, `cnShow`, `cnJsonW`, `cnJsonR`) in a `public` type is `public`, because Swift requires it. It is printed for a derived item and stays outside the native ... |
| CD-swift-31 | 3.2 | A position comment stands also before each `extension` |
| CD-swift-32 | 10.1 | The printer prints `Func::isolation`: `@MainActor` by the causes of ASY3 in section 10.1, else `nonisolated` ... |
| CD-swift-33 | 9.3 | A payload changes in place by `if case` with `var cn_f<i>`, empty, change, store back |
| CD-swift-34 | 7.3 | `for (&x of xs)` prints a loop over `xs.indices` with `xs[cn_i1]` for `x` |
| CD-swift-35 | 9.1 | A capture with a copy mark is in the capture list `[x]` |
| CD-swift-36 | 12.2, 13 | A callback with `(value, index)` uses the runtime form with the suffix `I` |
| CD-swift-37 | 7.2, 7.4 | A variant writes its type where the expected type is an optional of its enum ... |
| CD-swift-38 | 11.4 | The entry conversion loops over a collection with `cn_e` (and `cn_k` for a key) ... |
| CD-swift-39 | 7.7 | `cnPrint` with one part stands on one line ... |
| CD-swift-40 | 7.6, 12.2 | An `&` argument or a `&self` receiver whose place has an `Index`, an `Entry` or an `Unwrap` step that is not proved prints that step through a runtime accessor: `[cnPlace: i]` of `Array`, `[cnPlace: k]` ... |
| CD-swift-41 | 6.4 | The JSON item of a structural type that holds `Bytes`, and of a named type whose type arguments hold `Bytes` at a generic place (`Box<Bytes>`, `Result<Bytes, string>`), is not native: the printer writes private ... |
| CD-swift-42 | 7.7 | A template value whose holes are all `string` and `int` values ... is a string literal with interpolation (owner, conflict C22) |
| CD-swift-43 | 5.7 | A small function that uses module state, and the one call of a function with an `&` parameter, print `@inline(__always)` ... |
| CD-swift-44 | 9 | A read-only parameter of a function with one call, whose argument is a new value, is `consuming` when a `match` takes it over |
| CD-swift-45 | 7.8 | A `split` whose parts are only read, or become a `String` at most one time each, keeps byte ranges of one copy of the text |
| CD-swift-46 | 7.2 | A body with an array literal of more than 192 values, or with more than 192 locals of literal data, holds no literal data in locals ... |
| CD-swift-47 | 3.6 | A function type as a type argument of a call stands in parentheses before `.self` |

### targets/kotlin.md

44 chapter decisions, `CD-kotlin-n`. Full rules: [targets/kotlin.md, "17. Index of the chapter decisions"](targets/kotlin.md#17-index-of-the-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-kotlin-1 | 2.1 | The JVM bytecode target is `-jvm-target 21`, the JVM floor |
| CD-kotlin-2 | 3.1 | The module path under the source folder of its package ... |
| CD-kotlin-3 | 3.2 | Every module file has `@file:JvmName("CnFile")` |
| CD-kotlin-4 | 3.2 | A module file imports the runtime with `import <base>.*` |
| CD-kotlin-5 | 3.3 | `Private` is `private`; `Export` and `Public` have no modifier |
| CD-kotlin-6 | 3.5 | A user name that is equal to a fixed Kotlin name of section 3.5 is written `cn_<name>`, also a field, a method, a static function, a variant and a type parameter; this covers `Result` ... |
| CD-kotlin-7 | 3.6, 5.11, 11.5 | A test is the `internal` function `cn_test_<index>`, and the start function of a test program is `cnTestMain` |
| CD-kotlin-8 | 5.1 | Only the class of a record or variant whose type is `Equatable` and has no type ... |
| CD-kotlin-9 | 4 | Inside Canoa code every array, map and set has the mutable Kotlin type ... |
| CD-kotlin-10 | 5.2 | A generic enum gives its type parameters to every variant class, with no variance ... |
| CD-kotlin-11 | 5.4 | A function with `self` or `&self` is a member function ... |
| CD-kotlin-12 | 5.4 | A method that assigns a store-back `self` starts with `var self = this` ... |
| CD-kotlin-13 | 5.2, 5.4 | A method or a static function named `equals`, `hashCode` or `toString`, or a variant named `name`, `ordinal`, `entries` or `Companion`, is written `cn_<name>`; on a `public` type it is the error `kotlin-reserved-name` |
| CD-kotlin-14 | 5.7 | The access to a lazy top-level name `x` is the top-level function `cn_get_x()`, which gives the cell after its first use ... |
| CD-kotlin-15 | 5.7 | In a `--debug` build every plain `let` gets accessors that test the thread, and each lazy ... |
| CD-kotlin-16 | 5.8, 11.4 | `cnError(e)` throws `e` again when it is a `CnTrap` or a `CancellationException` ... |
| CD-kotlin-17 | 5.10 | The native entry of a `public` function converts read-only collections (`cnListIn`, `cnMapIn`, `cnSetIn`), checks each parameter ... |
| CD-kotlin-18 | 6.5 | A JSON reader reports a missing field and a `kind` that names no variant with `failMember`, which gives the path of the member; `findKind()` keeps every other error of `kind` |
| CD-kotlin-19 | 7.5 | A guard on an arm whose pattern binds no name is a Kotlin 2.2 guard condition, printed as it stands; a guard on an arm whose pattern binds a name reaches the printer as ... |
| CD-kotlin-20 | 7.3, 7.12 | An assignment `p = v` to a native `&` binding ... |
| CD-kotlin-21 | 7.1 | `Labeled` is `run cn_l<n>@{ ... }`, and a `Break` of its label is `return@cn_l<n>` |
| CD-kotlin-22 | 10 | Lowering hoists the stored parts of a `Spawn` into temporaries (ir.md 9.5) |
| CD-kotlin-23 | 7.4 | A loop `for (&x of xs)` over a row 7 element type copies the element into ... |
| CD-kotlin-24 | 7.4 | The index of an `entries()` loop is the `Int` index of `withIndex()` ... |
| CD-kotlin-25 | 7.6 | A lambda whose body is not one `return` has the label `cn_f<d>` ... |
| CD-kotlin-26 | 7.6 | A `Keeping` lambda with a capture of the mode `Store(Copy(...))` other than `Store(Copy(FrozenCapture))` is printed inside ... |
| CD-kotlin-27 | 7.4 | A `Counter32` header converts each bound and the step with `.toInt()` ... |
| CD-kotlin-28 | 6.5 | A JSON item of a named type of another module has the span of the node of this file that first needs it |
| CD-kotlin-29 | 6.7, 12.3, 12.4 | The record and enum types of `std` are runtime classes `Cn<Name>`, with all their derived functions in the runtime, the JSON writer and reader included |
| CD-kotlin-30 | 12.4, 13 | The native append forms are `cnHtmlEscapeInto`, `cnAppendFixed` ... |
| CD-kotlin-31 | 12.4, 13 | `cnArrSlice` takes both ends as `Long` ... |
| CD-kotlin-32 | 15.4 | The speed forms of the list classes are those of the table of section 15.4, a list class only at the top of a place ... |
| CD-kotlin-33 | 5.5, 15.6 | In an `inline fun`, each inline parameter of `ir.md` 4.5, rule 6, is `crossinline`, and every other function-typed parameter is `noinline` ... |
| CD-kotlin-34 | 5.7 | A plain `const` is a `const val` only when its type is `int`, `float`, `bool` or `string` and its initializer is one `Lit`, or `-` before a number `Lit`; every other plain `const` is ... |
| CD-kotlin-35 | 5.2 | A module that declares a type with a member named like a type that the module declares or imports names that type `cn_t_<Name>` |
| CD-kotlin-36 | 5.1 | A property whose accessor has the JVM name of another accessor or of a member function of its class is a `@JvmField var` |
| CD-kotlin-37 | 7.9 | A template as a value whose parts are texts and variables builds its text in the buffer of `cnText` ... |
| CD-kotlin-38 | 15.4 | A temporary whose first value has a list class has that class. |
| CD-kotlin-39 | 3.4 | A module calls an imported name that is a hard keyword of Kotlin `cn_u_<name>`, by an import with `as` |
| CD-kotlin-40 | 5.7 | An append to a string of module state writes into a buffer of its cell, and the next read stores the text |
| CD-kotlin-41 | 5.6, 12.1 | The runtime on disk holds the hidden functions of the plain types when the build unit has a generic `public` function |
| CD-kotlin-42 | 7.10 | An array literal of 1 to 8 elements fills a list with exact room, one `add` for each element |
| CD-kotlin-43 | 5.5 | A body over the limit of a JVM method is printed in parts, in functions of private objects |
| CD-kotlin-44 | 7.7 | An unwrap of a variable that Kotlin knows to be `null` names the type of the value |

### toolchain/architecture.md

69 chapter decisions, `CD-architecture-n`. Full rules: [toolchain/architecture.md, "21. Index of the chapter decisions"](toolchain/architecture.md#21-index-of-the-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-architecture-1 | 1 | A workspace path is relative to the folder of the root `canoa.json`, with `/`, and `..` for a dependency outside that folder. It is never absolute |
| CD-architecture-2 | 3.1 | Step 2 also takes the import targets of each file, the entry module ... |
| CD-architecture-3 | 3.2 | Now in TOOL2 and FFI11 (R1-021). Stage B takes the TypeScript runtime file from step 7 |
| CD-architecture-4 | 3.3 | The order of the exit codes is that of TOOL5 (R1-031). The codes map to its kinds: CN0001, CN0003 and the failure `internal` give the first 3; CN5xxx, a target that `canoa check --compile` ... |
| CD-architecture-5 | 4.1 | `canoa_conformance` runs both the `run` cases and the `check` cases |
| CD-architecture-6 | 4.3 | `canoa_project::json` replaces every byte of each comment of `canoa.json` outside a string with a space, except `\n` and `\r`, before `serde_json` parses it; an unterminated `/*` is a project error at the `/*` |
| CD-architecture-7 | 4.3 | `Cargo.lock` is committed, and `deps.txt` lists every third-party package of it ... |
| CD-architecture-8 | 4.4 | `canoa_lsp` holds both loops; its module `service` holds the Vite service and shares the transport |
| CD-architecture-9 | 5.1 | The declaration files have the ids 0 to 9 and the paths `canoa:<name>` ... |
| CD-architecture-10 | 5.4 | `Configs::list` is sorted by target (`ts`, `rust`, `swift`, `kotlin`), then by `Platform` ... |
| CD-architecture-11 | 5.5 | Diagnostics are ordered by workspace path, start, end, code and message |
| CD-architecture-12 | 5.6 | The internal codes are CN0001 `internal-panic`, CN0002 `internal-target-error` and CN0003 `internal-declaration-file` |
| CD-architecture-13 | 5.8 | The thread count is the available parallelism ... |
| CD-architecture-14 | 5.8 | Every thread that runs a step has a stack of 8 MB |
| CD-architecture-15 | 6.1 | `KEYWORDS` and `OPERATORS` are the one table ... |
| CD-architecture-16 | 6.2 | The tree is one vector of 16-byte nodes in postorder ... |
| CD-architecture-17 | 6.3 | Now in TOOL6 (R2-038). `MAX_DEPTH` is 256 levels, and each link of a chain of binary operators ... |
| CD-architecture-18 | 7.1 | Spans live in `SourceIndex`, beside the HIR; a HIR value holds no position |
| CD-architecture-19 | 7.3 | The summary lists every top-level declaration, the private ones included ... |
| CD-architecture-20 | 8 | `Signatures` holds types as `Ty` trees ... |
| CD-architecture-21 | 10 | `Facts::get` gives the conservative facts for a key with no entry |
| CD-architecture-22 | 11.1 | Step 5 runs one time for each different lowering key ... |
| CD-architecture-23 | 11.4 | `project_files` reads the module records sorted by module path and writes the runtime, the Rust module tree, the declarations of inline record types (sorted by name, in the file of PRJ7), on Rust and ... |
| CD-architecture-24 | 11.4 | The Rust root file declares `pub mod canoa` with one inline `mod` for each module ... |
| CD-architecture-25 | 11.5 | Stage A compares the text that `lower_api`, `legalize` and `print_api` make with `.canoa/api/<target>.txt`, which `canoa build` and `canoa sync` write |
| CD-architecture-26 | 11.6 | The JavaScript flavour keeps the span map of the TypeScript text ... |
| CD-architecture-27 | 12.1 | A `MemoSet` keeps up to 8 values, and a new key replaces the oldest |
| CD-architecture-28 | 12.2 | Step 2 runs in `Workspace::snapshot`, before any request |
| CD-architecture-29 | 12.2 | Project files and source files share one space of ids and paths ... |
| CD-architecture-30 | 12.3 | The keys of the memo cells are those of the table of section 12.3 |
| CD-architecture-31 | 12.4 | `Goal::Copies` lowers each file for each configured target of the root `canoa.json` ... |
| CD-architecture-32 | 12.4 | A file with an error of steps 1 to 3 gets no IR; a client writes outputs, and stage B runs, only when the build has no error |
| CD-architecture-33 | 12.4 | A command that runs several builds shows the union of their diagnostics, sorted, each one time |
| CD-architecture-34 | 12.6 | Cells are locked in the order output, IR, facts, check |
| CD-architecture-35 | 12.7 | The manifest holds the owner (the path of the root `canoa.json` relative to the folder), the compiler version, and each output path with the FNV-1a hash of its bytes, sorted by path; when the ... |
| CD-architecture-36 | 13 | A `HostError` is no diagnostic: the CLI prints it and exits with 2 ... |
| CD-architecture-37 | 13.1 | `find_sources` skips `node_modules` and `.canoa`, follows no symbolic link below a folder of `dirs`, and reports a missing folder in `Sources::missing` |
| CD-architecture-38 | 13.1 | `apply` writes the manifest last, and a folder that becomes empty stays |
| CD-architecture-39 | 13.2 | `Child` of `canoa_host` knows only frames; the protocol of the TypeScript engine is in `canoa_lsp` |
| CD-architecture-40 | 13.3 | `watch` watches each folder alone, skips `node_modules` and `.canoa`, adds a watch for a new folder ... |
| CD-architecture-41 | 13.4 | Every event of the language server reaches its loop through one channel |
| CD-architecture-42 | 13.4 | A tier-2 job starts after 100 ms with no event |
| CD-architecture-43 | 13.5 | Now in TOOL10 (R5-114): after an `update`, the service builds all files for each platform and mode in use and compares each build with the base of that pair, the last build of all ... |
| CD-architecture-44 | 14.1 | Every source range of a span map is in the one source file of its output file; code from another file is `Made`, with the span of the first node of this file that ... |
| CD-architecture-45 | 14.2 | Every printer writes a position comment `// <path>:<line>` before the attributes of each top-level item, made items included, and of each function or method inside a type; fields, variants, imports and statements get none |
| CD-architecture-46 | 14.4 | The map file of Rust ... |
| CD-architecture-47 | 15 | No output depends on the numbers of `FileId` or on another number of a run |
| CD-architecture-48 | 15 | Generated text uses `\n` on every host; raw target text keeps its bytes |
| CD-architecture-49 | 16 | CN0001 has an empty span at the start of the file of the step ... |
| CD-architecture-50 | 17 | The benchmark is `crates/canoa_project/benches/compiler.rs`; it reads the peak memory from `VmHWM` ... |
| CD-architecture-51 | 18.2 | `rust-version` is 1.98; CI also builds with the current stable; there is no `rust-toolchain.toml` |
| CD-architecture-52 | 18.3 | A crate embeds only files inside its own folder |
| CD-architecture-53 | 18.3 | The root folders `runtimes/` and `std/` of the skeleton are removed |
| CD-architecture-54 | 19 | Now in TOOL3 (R1-106). No crate except `canoa_host` (and the benchmark) uses the types and functions of `std::fs`, `std::env`, `std::net` ... |
| CD-architecture-55 | 19 | No step turns a list of the source into a chain of nodes |
| CD-architecture-56 | 20.1 | The work inside M1 follows the order of section 20.1 |
| CD-architecture-57 | 20.2 | Stage A comes with M4 |
| CD-architecture-58 | 7.2, 7.3, 8 | A top-level `const` or `let` with a pattern gives one item ... |
| CD-architecture-59 | 8 | Step 2 records its errors as `SigError`s with places, not spans ... |
| CD-architecture-60 | 10 | The witnesses of W1 live in `Facts::witnesses`, outside `FnFacts` ... |
| CD-architecture-61 | 11.4 | The TypeScript printer fills `ModuleMeta::mirror`; `canoa_emit_ts::mirror` makes, as tool files, the files of the mirror of FFI8 (R5-034): one mirror file for each module of the build unit (`types/<p>.d.<e>.ts` for the root package, `types/cn_deps/<name>/<q>.d.<e>.ts` ... |
| CD-architecture-62 | 12.2 | `Workspace::set_not_utf8` keeps the valid prefix as the text, an empty module ... |
| CD-architecture-63 | 9 | Step 3 writes the facts that a declaration fixes into the local facts ... |
| CD-architecture-64 | 8 | The input order of step 2 is the ten declaration files by id ... |
| CD-architecture-65 | 9, 10 | The local facts of a top-level initializer that is a constant initializer have `constant: true` and are empty otherwise. `Facts::constants` holds the bindings of these initializers, outside `FnFacts`; the solver keeps only the other ... |
| CD-architecture-66 | 12.2 | `Workspace::fork` makes a copy that shares the slots, the facts cell and the counter of `summary_gen` with its workspace; a client changes only the texts of source files in a copy |
| CD-architecture-67 | 8 | `canoa_project` sets `twin` on a `.cn` file whose module also has a `.canoa` file; step 2 reports `same-module-name` one time for each such file, at offset 0 of the `.cn` file (`SigPlace::File`) with a ... |
| CD-architecture-68 | 12.2, 8 | `Workspace::snapshot` makes `main-file-missing` and `entry-without-main` in every new snapshot, after project-model point 2 and before signature step 2, unless project-model point 2 reported an error at `"main"` or `source-folder-missing` for the root package; a ... |
| CD-architecture-69 | 11.5 | `Snapshot::native_head` runs the path of section 11.5 on one declaration (`ApiDecls::One`) and gives its entry without `<kind> <name>: `; the language server reaches `lower_api`, `legalize` and `print_api` only through it |

### toolchain/ir.md

56 chapter decisions, `CD-ir-n`. Full rules: [toolchain/ir.md, "15. Index of the chapter decisions"](toolchain/ir.md#15-index-of-the-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-ir-1 | 2, 4.1, 8.2, 12.5 | A printer derives no name ... |
| CD-ir-2 | 3.3 | `FileIr::options` records the switches of step 5 ... |
| CD-ir-3 | 4.3 | A top-level binding with a constant initializer is a plain binding ... |
| CD-ir-4 | 5 | `canoa_ir::dump` writes the text form for the snapshot tests of TEST2 and for samples ... |
| CD-ir-5 | 6.2 | The copy reason `Unproved` exists only with `--ownership=off` |
| CD-ir-6 | 7.2 | The variant name of a key ... |
| CD-ir-7 | 7.3 | `info` is written by hand and tested against the prelude text ... |
| CD-ir-8 | 7.4 | The closed enum `RtOp` holds the operations that only the compiler writes |
| CD-ir-9 | 8.1, 8.2 | A structural derived item is made only when a node needs it. Lowering numbers the items from 1 in the order of the first need, by the walk and the queue of section 8.2, ... |
| CD-ir-10 | 8.1 | The copy of a `TextWriter` is the runtime operation `RtOp::Builtin(DerivedKind::Copy)` |
| CD-ir-11 | 8.2 | `FileIr::copy_fns` gives the copy function of each owned type that a copy copies ... |
| CD-ir-12 | 8.3.4 | `JsonWriter` and `JsonReader` are opaque types of the runtime |
| CD-ir-13 | 8.6 | A derived item gets its marks when it is made and adds no `CopySite` |
| CD-ir-14 | 9.4 | Temporaries and labels are numbered again at the end of step 5 and of `legalize` ... |
| CD-ir-15 | 9.4 | Only `legalize` makes scratch locals, for the forms of its target ... |
| CD-ir-16 | 10.1 | Step 5 runs five sub-steps in a fixed order |
| CD-ir-17 | 10.2.1 | `==` and the order operators on a type that is not a number, `bool`, `char` ... |
| CD-ir-18 | 10.2.6 | Every parameter default has a hidden function, also when every target prints a native default |
| CD-ir-19 | 10.2.6, 10.2.7 | A hidden default function has the visibility of its function or of its type ... |
| CD-ir-20 | 10.2.6, 11.4 | On every target `legalize` drops an `Arg::Default` only inside a trailing run of left-out arguments whose native defaults the row prints. On TypeScript a hidden argument ends the run |
| CD-ir-21 | 10.2.7 | The fields of a record literal are in the order of evaluation ... |
| CD-ir-22 | 4.8, 10.2.8 | Lowering wraps a function value that is not a lambda at a `@called` prelude parameter ... |
| CD-ir-23 | 10.2.9 | In the copy of an append form, each `Exit` with `return` is first split into an ... |
| CD-ir-24 | 10.2.9 | The append form of a method is a method; it is `Export` when its function is `Export` or `Public`, and `Private` otherwise |
| CD-ir-25 | 10.2.10 | Lowering makes a chain node only where the two orders of the printers give the same ... |
| CD-ir-26 | 10.3 | The IR carries the warning-free forms of TEST2: lowering writes redundant tests as plain forms, and `legalize` computes `changed`, `unused`, the unused private items and the imports at its end |
| CD-ir-27 | 11.1 | The capability table has the rows 16 to 25 in addition to the rows of TGT7 ... |
| CD-ir-28 | 11.3 | `legalize` runs its rewrites in the order of section 11.3 and ends with the clean-up step |
| CD-ir-29 | 11.4, 14.3 | The split of `a ?? <exit>` with a simple `a` tests `a` itself ... |
| CD-ir-30 | 11.4 | Rows 3, 9 and 24 rewrite the whole `match` into a labeled block of `if` statements ... |
| CD-ir-31 | 11.4 | The holder of row 7 has the type parameters of its function ... |
| CD-ir-32 | 12.5 | The canonical spellings of made names, with `cn_p<i>_<kind>` for the hidden parameters of TYP13 |
| CD-ir-33 | 12.7 | `print_api` prints the IR of `lower_api` after `legalize` for its target |
| CD-ir-34 | 13 | The validator runs at the end of step 5 ... |
| CD-ir-35 | 4.3, 10.2.11 | A top-level binding with a pattern is one private cell `cn_state_<first>` ... |
| CD-ir-36 | 2, 4.2, 11.3 | `FileIr::others` holds the heads of the items of other modules that the nodes name ... |
| CD-ir-37 | 3.3, 7.4, 10.1 | With `options.probe` on, lowering inserts the alias probe after the ownership pass: one `$Probe` call after each statement that completes, for each live local whose type has a text; the liveness is computed also ... |
| CD-ir-38 | 8.3.3, 10.2.9, 12.5 | Sub-step 3 gives each derived text item an append form, spelled `<the spelling of the item>_into` |
| CD-ir-39 | 8.1 | A derived item of a named type, and its append form ... |
| CD-ir-40 | 9.2 | The hoist algorithm moves only the parts before `p` that conflict with `p`, simple or not ... |
| CD-ir-41 | 11.4 | On Rust and Swift, `return e` with `e` of type `never` becomes `e`, the statements after a statement that does not complete are removed, the parts before an operand of type `never` that are ... |
| CD-ir-42 | 9.5, 10.2.9 | A template in append position holds no `Exit` ... |
| CD-ir-43 | 6.6, 7.4, 9.5, 10.2.1, 10.2.6, 10.2.8 | Before each call of an `extern fn`, lowering hoists the parts that run before the call and are not quiet, and then inserts the statement `$Flush()` (`RtOp::Flush`) right before the statement of the call. ... |
| CD-ir-44 | 8.1, 8.4, 11.1, 11.3 | One IR serves both rules of TOOL2 for JSON codecs: lowering makes the writer and the reader of each named `Json` type of the file, used or not, and the items of the other ... |
| CD-ir-45 | 8.3.4 | The reader of a record keeps the flag `ki` "the key was read" also for an ... |
| CD-ir-46 | 8.1, 12.3 | On Rust and Swift a shape needs a JSON codec when the legalized IR of a ... |
| CD-ir-47 | 11.1, 11.4 | On Swift, row 18 hoists only a template value with a hole that is not a `string` or an `int` ... (owner, conflict C22) |
| CD-ir-48 | 9.4 | `legalize` gives a made name to an inner local whose scope still names an outer local with the same user name; that scope is the whole block on TypeScript, and the statements below the declaration on the other targets |
| CD-ir-49 | 11.3 | On Rust and Swift, `legalize` puts the statements of a block with 100 or more `Let` statements in scopes, each with every use of the locals it declares |
| CD-ir-50 | 11.3 | On TypeScript, `legalize` reads the element of `xs[i].f op= v` one time |
| CD-ir-51 | 11.4 | On TypeScript, the last arm of a labeled `match` has no test when the arms name every variant |
| CD-ir-52 | 10.2.8 | The wrap of a computed function value is a made function `cn_adapt<n>` that the wraps of one function type share; the value is read into a temporary |
| CD-ir-53 | 10.2 | `for (const [i, x] of xs.entries())` over an array is a loop over `xs` with a counter |
| CD-ir-54 | 11.4 | On TypeScript and Kotlin the value of `p.f = v` goes into a temporary when `v` may change the variable of `p` |
| CD-ir-55 | 11.4 | On TypeScript and Kotlin a value that the ownership pass puts back into a store goes into a temporary when the program can see that it runs after the object or the checks of the place ... |
| CD-ir-56 | 11.4 | On Swift one of two `&` places of a call goes in and out through a variable when both are below one `!`, in one payload, below one `indirect` field or in one element ... |

### toolchain/cli-and-projects.md

54 chapter decisions, `CD-cli-n`. Full rules: [toolchain/cli-and-projects.md, "17. Chapter decisions"](toolchain/cli-and-projects.md#17-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-cli-1 | 3.2 | Long flags only, `--flag value` or `--flag=value`, each once; `--` ends the flags ... |
| CD-cli-2 | 3.3 | The project is the first `canoa.json` from the current folder upwards; no `--project` flag; no stop at `.git` |
| CD-cli-3 | 3.4 | `--ownership on\|off` and `--facts normal\|conservative` are taken by `check --copies`, `build`, `watch`, `run` and `test` ... |
| CD-cli-4 | 3.5 | The human form of messages goes to standard error ... |
| CD-cli-6 | 3.7, 3.8 | The JSON form: one object per line, keys in schema order, no spaces, only `"` ... |
| CD-cli-7 | 3.7 | The phases of `--timings` |
| CD-cli-8 | 3.8 | A line of `check --copies` is a `copy` message with the fields of CD-ownership-27, from `type` to `configs`, and its `file` is a workspace path; the counts of the reasons are the field `summary` ... |
| CD-cli-9 | 3.10 | Only `CANOA_BINARY` and `NO_COLOR` are read from the environment ... |
| CD-cli-10 | 3.11 | In a build with several targets, a target whose build has an error writes nothing, and ... |
| CD-cli-11 | 4.1 | The API comparison of stage A runs only when steps 1 to 3 gave no error; else `Goal::Facts` runs with no recorded text, so step 4 and `fact_warnings` still run, and the warnings that ... |
| CD-cli-12 | 4.2 | An entry of `check --copies` that only some configurations have ends with the line `only in: …`, after the explanation and the `fix:` line |
| CD-cli-13 | 4.4 | `canoa build` prints `input` messages first ... |
| CD-cli-15 | 4.5 | `canoa watch` never runs a native build tool ... |
| CD-cli-16 | 4.6 | `canoa sync` removes the recorded API of a target that is no longer configured, when its first line is `canoa-api 1 <t>` |
| CD-cli-17 | 4.8 | A missing toolchain of one target is a failure for that target ... |
| CD-cli-18 | 4.8 | The test program runs in the package folder with an empty standard input |
| CD-cli-19 | 4.8 | The standard error of a test run is printed ... |
| CD-cli-20 | 4.9 | `canoa fmt --check` writes nothing and exits with 1 when a file would change |
| CD-cli-21 | 4.10 | Withdrawn: `canoa fix` follows typescript-forms 2.7 (CD-tsforms-8), with one limit of 16 rounds |
| CD-cli-22 | 4.13 | `canoa new` takes one folder and `--template`, asks nothing, needs an empty or new folder, converts the name to a package name, embeds the Gradle wrapper, runs no tool and uses no network |
| CD-cli-23 | 4.14 | `canoa init` finds the ecosystem by the first file of a fixed list |
| CD-cli-24 | 5.1 | Two equal keys in one object are `project-value` ... |
| CD-cli-25 | 5.3 | Paths in `canoa.json` are relative, with `/`; `src` stays inside the package folder and outside `.canoa/` and `node_modules`; `out` stays outside `.canoa/` |
| CD-cli-26 | 5.4 | The rule of a package name and of a dependency key ... |
| CD-cli-27 | 5.4 | The default of `src` by the files of the package folder |
| CD-cli-28 | 5.4 | `swift.module` is required; `kotlin.package` is required ... |
| CD-cli-29 | 5.4 | The native names, platforms and `out` of a dependency are checked and not used ... |
| CD-cli-30 | 5.10 | The project model has `Package::main` (the key and its span), `Package::deps` and `TargetConfig::native` (`architecture.md`, section 12.2); section 5.10 fills them |
| CD-cli-31 | 6.1 | A package imports only the packages that its own `canoa.json` lists |
| CD-cli-32 | 6.2 | The identity of a package is the workspace path of its folder, with `.` and `..` resolved by text; no symbolic link is followed; the build unit is loaded breadth-first in the order of ... |
| CD-cli-33 | 6.3 | A top-level module or folder whose name, with `-` written `_`, is the name of a package that its package depends on, directly or not, is `package-name-collision` |
| CD-cli-34 | 8.1 | The default output folder of each target |
| CD-cli-35 | 8.2 | The names of the project files: `cn_root.rs`, `cn_rt.*`, `cn_rec.*`, `cn_test.*` with `cn_test_main` (`cnTestMain`) in the package `<base>` on Kotlin. Now in PRJ7 (R5-103) |
| CD-cli-36 | 8.5 | An old manifest with another owner, or any other manifest below the source root of the native module (`Sources/<X>/` outside hidden folders; `src/<S>/kotlin/` and `src/<S>/java/`), is `two-output-roots`, and the folder is not touched |
| CD-cli-37 | 8.5 | The compiler never overwrites a file that is not in the old manifest and has no header |
| CD-cli-38 | 8.5 | In the tool folder a path of the old manifest is removed without the header test |
| CD-cli-40 | 10.1 | Stage B writes `.canoa/tsconfig.json` when its bytes differ, before it runs `tsc` |
| CD-cli-41 | 10.3 | `build.rs` passes `--release` when `PROFILE` is `release`, else `--debug` |
| CD-cli-42 | 10.5 | The Xcode Run Script compares the files of the generated folder, the manifest included, before and after `canoa build`, and fails with "Build again" when one was written or removed (PRJ2) |
| CD-cli-43 | 10.6, 10.7 | The Gradle task takes the mode from `-PcanoaRelease=true` on the JVM ... |
| CD-cli-44 | 10.8 | The scripts use the POSIX form `./gradlew`; on Windows the user sets `script-shell` or runs `gradlew.bat` |
| CD-cli-45 | 11.1 | The scratch platform: `node` for `ts`, `jvm` for `kotlin`, the machine for `swift` and `rust` |
| CD-cli-46 | 11.1 | The tool of each scratch host, with Gradle from the `gradlew` of the host project first |
| CD-cli-47 | 11.1 | The scratch hosts emit only their modules, through `Files::Some(list)`: steps 1 to 4 on every file, steps 5 to 7 on the list |
| CD-cli-48 | 11.3 | The Rust scratch host has an empty `[workspace]` and its own `--target-dir` |
| CD-cli-49 | 12.1 | The Swift module `AppCore` and the Kotlin base package `dev.example.<n>` of the templates |
| CD-cli-50 | 12.4 | `swift --ios` writes the SwiftUI files and the Run Script, and prints the steps that make the Xcode project in `App/<Name>/`; no `project.pbxproj` |
| CD-cli-51 | 12.8 | `canoa init` writes a hook file only when it does not exist, and prints the lines for the files that exist |
| CD-cli-52 | 13 | The examples install `canoa` from `file:../npm/canoa`, and CI sets `CANOA_BINARY` to the executable of the job |
| CD-cli-53 | 14.1 | `native-dependency-missing` is a warning found by a text test of the manifest; on Rust the test also reads the features of the line of each crate, and `"full"` counts as all of them |
| CD-cli-54 | 13 | `hosts/swiftpm` commits its generated folder, and CI checks that `canoa build` changes nothing in it |
| CD-cli-55 | 5.10 | The client gives the workspace the source folders that `find_sources` did not find (`Workspace::set_missing_folders`). The list starts empty, so a client that reads no folder gets no `source-folder-missing` |
| CD-cli-56 | 3.5 | A command whose standard output fails, for a reason other than a closed pipe, says so on standard error and exits with 2 |
| CD-cli-57 | 4.8 | `canoa test <file>[:<line>]...` runs the tests of files or the test at a line, and builds only the modules that they need |
| CD-cli-58 | 4.16 | `canoa install` works in the first folder upwards with a `canoa.json` or a `package.json`, and refuses workspaces and their members |
| CD-cli-59 | 4.16 | The project keeps its one lockfile, of npm, bun or pnpm; two are a failure; without one it gets `package-lock.json` |
| CD-cli-60 | 4.16 | A version of the lockfile stays while it is right, and `node_modules` has the flat layout for every lockfile |
| CD-cli-61 | 3.10, 4.16 | `canoa install` reads the settings of `.npmrc` and the variables of npm for the registry and the proxy; no other command reads them |
| CD-cli-62 | 4.16 | Every archive is checked and unpacked in `node_modules/.canoa` before the first package changes; no script of a package runs |
| CD-cli-63 | 4.16 | `canoa add` writes the line of a Canoa package into `canoa.json`, and `canoa remove` takes it out |
| CD-cli-64 | 4.16 | A peer dependency of a direct package that cannot fit is a failure in a project of npm and a note in one of bun or pnpm |

### toolchain/editors-and-lsp.md

98 chapter decisions, `CD-editors-n`. Full rules: [toolchain/editors-and-lsp.md, "12. Chapter decisions and problems"](toolchain/editors-and-lsp.md#12-chapter-decisions-and-problems).

| ID | Section | In short |
| --- | --- | --- |
| CD-editors-1 | 2.1 | `canoa lsp` takes no argument except `--stdio`, which it ignores ... |
| CD-editors-2 | 2.2 | The server holds one workspace for each root package: the owner of a file is the nearest `canoa.json` above it; a text goes to every workspace whose build unit holds it; a request is ... |
| CD-editors-3 | 2.2 | A loose file (no owner, outside the build unit of its owner, or a URI scheme ... |
| CD-editors-4 | 2.2 | Only the URI scheme `file` names a source file; the path is the decoded URI, with no link followed |
| CD-editors-5 | 2.6 | Diagnostics are pulled only; a client without pull gets one message; pushed diagnostics are [next] |
| CD-editors-6 | 2.6 | `resultId` is a counter of the file; an equal list with an equal id answers `unchanged` |
| CD-editors-7 | 2.6 | A tier-2 job covers the open files of one workspace ... |
| CD-editors-8 | 2.6 | The diagnostics of a `canoa.json` are pulled when it is open ... |
| CD-editors-9 | 2.6 | A label in a declaration file is dropped from `relatedInformation` |
| CD-editors-10 | 2.7 | The server takes UTF-8 when the client offers it, else UTF-16 |
| CD-editors-11 | 2.8 | The capabilities of the table of section 2.8 and no others |
| CD-editors-12 | 3.1 | Hover and completion write a type with the one function that writes types in messages |
| CD-editors-13 | 3.1 | The head of a declaration is its source text up to the end of its signature ... |
| CD-editors-14 | 3.3 | The eleven contexts of completion, from the tree, with their offers and their order ... |
| CD-editors-15 | 3.3 | The expected type of completion is the one that the checker gives to the place, from `expected_types` ... |
| CD-editors-16 | 3.3 | Resolve runs completion again on the same version and adds the doc comment |
| CD-editors-17 | 3.4 | The contents of a hover ... |
| CD-editors-18 | 3.4 | The native line of each target is the text of `Snapshot::native_head`, marks included, in one fence; a non-`public` `extern` declaration gets it from the same path as the recorded API (`../language/interop.md`, section 10.2, rule ... |
| CD-editors-19 | 3.4 | With an error in the build unit, the hover shows one line in place of the native signatures |
| CD-editors-20 | 3.5 | Go to definition answers `null` for a target in a declaration file |
| CD-editors-21 | 3.6 | Signature help: one signature, the active parameter by commas, `...` stays active |
| CD-editors-22 | 3.7 | The kinds, ranges, selection ranges and children of document symbols |
| CD-editors-23 | 3.8 | Formatting answers one minimal edit, `null` on a syntax error, and ignores the options |
| CD-editors-24 | 3.9 | `source.fixAll.canoa` is offered when its kind passes the `only` filter by the prefix rule of LSP 3.17, and runs the rounds of `canoa fix` on a copy of the workspace; a fix with an ... |
| CD-editors-25 | 4.2, 4.8 | The messages when the engine is off ... |
| CD-editors-26 | 4.2 | The engine starts after the first stage-B job of its root package ... |
| CD-editors-27 | 4.3 | A question to the engine has a time limit of 2 seconds |
| CD-editors-28 | 4.4 | Before a question, the server writes the generated file of the current text into the check folder with a `WritePlan` of that one file that it makes itself, never with `plan_writes`; a completion after ... |
| CD-editors-29 | 4.6, 4.7 | Signature help on both wires comes from `typeToString` of the callee type ... |
| CD-editors-30 | 5.1 | Scenes call `serve(connection, ServeOptions { idle: Idle::Manual })` with a connection in memory ... |
| CD-editors-31 | 6.2 | The VS Code extension has no setting for the path of the binary |
| CD-editors-32 | 6.2 | The VS Code extension does not turn on format on save |
| CD-editors-33 | 6.3 | In Restricted Mode the VS Code extension starts no server |
| CD-editors-34 | 6.3 | In VS Code, the manifest folder of PRJ5 is the folder of the `canoa.json` that owns the first open Canoa document with the scheme `file`; a `node_modules/canoa` without the platform package stops the lookup ... |
| CD-editors-35 | 6.3 | The VS Code extension holds no binary; it is one VSIX for all platforms |
| CD-editors-36 | 6.5 | The TextMate patterns of the contextual keywords, with the word as group 1 ... |
| CD-editors-37 | 6.5 | The three TextMate rules of raw text for each tag ... |
| CD-editors-38 | 6.7 | The snippets |
| CD-editors-39 | 6.8 | `schemas/canoa.schema.json` is the copy of the JSON Schema of `cli-and-projects.md`, section 5.5 ... |
| CD-editors-40 | 6.10 | The extensions take the version of the release of `canoa` ... |
| CD-editors-41 | 7.2 | The Zed extension declares one capability, `process:exec` of any command with the one argument `--exe-path`, and downloads no file; when the run is refused, it starts the file on `PATH` as it is |
| CD-editors-42 | 7.3 | The lookup of the binary in Zed: `CANOA_BINARY`; the platform package at four places under the root of the worktree, with the message of `cli-and-projects.md`, section 9 and the words "or set CANOA_BINARY" when ... |
| CD-editors-43 | 7.5 | The injections of Zed take the tag of the raw text as the name of the language; `overrides.scm`, `textobjects.scm`, `runnables.scm` and `tasks.json` are in 0.1. |
| CD-editors-44 | 8.1 | The tree-sitter folder has no bindings in 0.1 |
| CD-editors-45 | 8.2 | The rules of `grammar.js`: names, children, fields (with the Words that carry `name`), statement ends, words as names, precedence, `>`, the one conflict, no rule for errors |
| CD-editors-46 | 8.3 | The algorithm of the external scanner |
| CD-editors-47 | 9.2 | The generated parts of the three editor files, the lists they hold and their order ... |
| CD-editors-48 | 9.3 | A `MISSING` node fails the check of the examples, as an `ERROR` node does |
| CD-editors-49 | 2.6 | Now in TOOL5 (R5-112): `codeDescription.href` is `https://canoalang.org/errors/<code>`; a code CN0xxx has none |
| CD-editors-50 | 2.6 | One stage-B queue for all workspaces and one stage-B job at a time; a root package whose `tsc` cannot run gets the one warning `typescript-not-checked` on its root `canoa.json` |
| CD-editors-51 | 2.4, 2.6 | One edit counter for each workspace ... |
| CD-editors-52 | 2.2 | A new text of a `canoa.json` runs the discovery of section 2.2 again for its workspace |
| CD-editors-53 | 4.5 | From Canoa to the engine, the entry that holds or ends at the offset, the shortest one; from the engine to Canoa, a span maps only inside one `Raw` entry or one entry whose ... |
| CD-editors-54 | 3.1 | In the content of a raw text, the word at an offset is the run of ... |
| CD-editors-55 | 5.2, 10 | The time of the gate of M4 is the row of the compiler benchmark of `testing.md` ... |
| CD-editors-56 | 3.10 | What one name is: `#if` twins, the type parameters of an `impl`, the fields of equal inline record types, an alias and its export, the two names of a shorthand |
| CD-editors-57 | 3.10 | A rename writes `{ a: b }` or `{ b: a }` for a shorthand, changes an alias only in its file, and never changes target text: it stops when that text holds the old or the new name |
| CD-editors-58 | 3.10 | A rename is answered only when a build of a copy of the workspace proves that no name changes its meaning; a refusal is `RequestFailed` (-32803) with the reason; it runs in every open root package that holds the file |
| CD-editors-59 | 3.11 | Semantic tokens for names only, with a legend of ten types and three modifiers of LSP 3.17 |
| CD-editors-60 | 3.12 | Which types, parameter names and copies an inlay hint shows |
| CD-editors-61 | 2.6 | The end of a tier-2 job refreshes the inlay hints and the semantic tokens |
| CD-editors-62 | 3.3 | Completion offers the fields that a record literal or pattern does not write yet ... |
| CD-editors-63 | 3.3 | Completion at a place with no name yet reads a copy of the text with a temporary name there |
| CD-editors-64 | 3.3 | The items whose value fits the expected type come first; no name that the file has is left out for its type |
| CD-editors-65 | 3.3 | Completion offers the names that other modules export, and the `std` name spaces, and adds their import ... |
| CD-editors-66 | 2.2 | The packages inside a workspace folder have a workspace from the first question about a whole project; at most 32, the nearest first. |
| CD-editors-67 | 3.2 | `workspace/diagnostic` reports every file with a diagnostic, also one that is not open, from the workspace of its owner. |
| CD-editors-68 | 3.9 | A name that does not exist has the quick fixes of its import, else of at most three near names; none is a safe fix. |
| CD-editors-69 | 3.14 | Go to type definition gives the declarations inside optionals, collections and results. |
| CD-editors-70 | 3.15 | Folding and selection read the tree only. |
| CD-editors-71 | 3.16 | Symbols of the project match the letters of the query in their order; at most 1,000 for each root package. |
| CD-editors-72 | 3.17 | A file or a folder that moves keeps every import, in every root package. |
| CD-editors-73 | 6.11 | The VS Code extension has commands, tasks, a code lens on `main`, a Test Explorer that reads `canoa test --message-format json`, and a status item; a `canoa.json` in the workspace activates it. |
| CD-editors-74 | 7.5 | The tasks of Zed run in `$ZED_DIRNAME` with `canoa` from `PATH`; `.zed/tasks.json` with the same tag replaces them. |
| CD-editors-75 | 8 | A structural grammar ships before the full one and uses its names where it has the same node. |
| CD-editors-76 | 3.18 | Completion gives the modules, the names and the members of other languages: `canoa_ide` names the question, and `canoa_host` answers from the packages on the disk, with no tool of the target. |
| CD-editors-77 | 3.18 | `:` and `/` are trigger characters too, and answer the empty list outside a specifier and a raw text. |
| CD-editors-78 | 2.6, 4.4 | The engine starts when a file opens, and answers a question about names on a text of its own at the path of the generated file. |
| CD-editors-79 | 4.4 | For a question to the engine, functions with an error elsewhere get an empty body, a member that fits no place stands alone, and private functions that nothing uses are printed. |
| CD-editors-80 | 3.18, 4.7 | Hover and definition work on the names of other languages: `canoa_host` gives the head, the comment and the source place of a declaration of Rust and Swift, and the engine those of TypeScript. |
| CD-editors-81 | 3.18 | The names of Kotlin have a definition and documentation from the source archives of the JDK, the Android SDK and Gradle, by a copy of the file in the cache folder; the `kotlin.Metadata` decides which functions are public and their names, and a hover shows each overload. |
| CD-editors-82 | 3.18 | In a raw text of Kotlin, the members of a value have the extensions that every file has for its type; the types that no class file holds, as `String` and `List`, come from the `.kotlin_builtins` files of the standard library, so a `string` and an array have members; and the names of every file include `java.lang` and all the packages that Kotlin imports by default. |
| CD-editors-83 | 3.18 | In a raw text of Kotlin, a head is the declaration as the `kotlin.Metadata` has it; the members include the extensions that the file imports, by their local names; and an extension of a type with type arguments, as `Iterable<Int>`, is left out where the item is another type that the compiler knows. |
| CD-editors-84 | 3.18 | A constant of Kotlin and a type alias have the head of the metadata, and `PI` is a name of `kotlin.math`; an item of a type argument is compared with `?`, `*`, a type with type arguments and the bound of a type parameter; and a class with no source on the disk has its definition in a file with its declarations. |
| CD-editors-85 | 3.18 | A value of a raw text of Rust, Swift or Kotlin has members when the declarations tell its type: a local with a written type or a value, a name in a pattern, the variable of a loop, the parameter of a function or of a lambda, and the result of a call, an index or a field; each step takes the type that the head of the declaration writes, with the type arguments of the value in place of its parameters. A step that no declaration tells, functions with one name that give different types, and a declaration in an unknown form give no names. A static getter of Java is a function in Kotlin, `Locale.getDefault()`, and no property. |
| CD-editors-86 | 3.18 | A value of a raw text of Rust, Swift or Kotlin that operators or branches make has members too: `a + b` of numbers and of texts, a comparison, a cast with `as`, `if`, `match`, `when`, `switch` and `a ? b : c`, when both sides or all the branches have one type; types with operators of their own have none. A part of a pattern takes its part of `(a, b)`. A function of Rust with a function type in its type parameters, as `bool::then`, is a member, and a call of Kotlin takes each function of a module with its name, as `mutableListOf(1)`. |
| CD-editors-87 | 3.18 | A name in the braces of a pattern of Rust, as `Point { x, y }`, hides the older ones in every place that takes a pattern: a `let`, also with its type, an `if let`, an arm, a loop and the parameters of a closure. It has no names, since the text does not tell the types of the fields. A character of Rust or Kotlin that is a mark, as `'{'` or `'"'`, is a character and opens nothing. |
| CD-editors-88 | 3.18 | A name in the braces of a pattern of Rust hides the older ones in the parameters of a function too, and the parameters of a closure can stand on lines of their own. |
| CD-editors-89 | 3.18 | The parameters of a closure of Rust hide the older names at any length. A name in a list of more than 2,000 characters has no suggestions. |
| CD-editors-90 | 3.18 | A closure of Rust ends at the comma after its value, too: `f(|x| x, …` and the next arm of a `match` see the older names. A closure whose parameters have no last bar takes none of the next closure. |
| CD-editors-91 | 3.18 | A name in the condition of an arm of a `match` in Rust is a use, `A if x => x`, and its pattern and its condition can stand on lines of their own. The names of `if let` in the condition last until the arm ends. |
| CD-editors-92 | 3.18 | An `if` in the value of an arm of a `match` in Rust is not the condition of the next arm, also after `match`, a label or `..`: `A => match if a { b } else { c } { _ => 1 }, B(x) => x`. |
| CD-editors-93 | 3.18 | In an arm of a `match` in Rust, a block in the condition can go on with any sign, `A if { a } \| x => x`, and a pattern can end in types, `A::<u8> if x`, or in a comma, `Some(x,)`. A `|` before the first pattern starts no closure. |
| CD-editors-94 | 3.18 | A closure in Rust can be the value of a field, `Point { x: \|a\| b }`. |
| CD-editors-95 | 3.18 | A name in a pattern with a type has its part of the type, in a closure, a function and a `let`, also over lines: `\|(a, b): (u8, f64)\| b`. A part `[String: [Int]]` of a tuple in Swift is a dictionary, and a type with a raw pointer in Rust gives the pattern no names. A type of more than 2,000 characters or of more than 100 different words has none. |
| CD-editors-96 | 3.18 | In raw Rust, a closure on the line after the block of a statement, or after an attribute, has its own parameters: `if a { }`, and then `\|b\| b`. A field of a pattern that starts with a bar starts no closure: `Foo { a: \| A(v), b: \| B \| C }`. |
| CD-editors-97 | 3.18 | The places of a raw text that declare a type are found once for each question, so a type with many words stays fast, and a type that the text declares has no names of a package, however far its declaration is. |
| CD-editors-98 | 3.18 | In raw Rust, the names that a `use` takes come from its path, also with braces, with `as` and over lines: after `use std::path::{Path, PathBuf};`, `PathBuf` is that of `std::path`. They are nearer than an import of the file, and one of a module that is not known has no names. A `use` is for the whole block that has it, and not for a value from outside that block. |
| CD-editors-99 | 3.18 | The files that a module imports by a relative path, `rust:./file.rs`, `swift:./file.swift`, `kotlin:./file.kt` and `ts:./file.ts`, have suggestions like a package, with no tool and no package of the target: the files in a specifier, the names in the braces and in raw text, the members, hover and definition. The server reads the file on the disk. |
| CD-editors-100 | 3.18 | In `extern fn … from "./file"`, the path has suggestions: the files of every target next to the module, with no extension, and the folders. The definition at the name of the function or at the path gives the function in the file of each target that uses it, or the start of a file that does not declare it. |

### toolchain/npm-and-vite.md

48 chapter decisions, `CD-npm-n`. Full rules: [toolchain/npm-and-vite.md, "14. Chapter decisions"](toolchain/npm-and-vite.md#14-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-npm-1 | - | The mirror is printed from a build of the mirror configuration ... |
| CD-npm-2 | - | Paths in service messages are absolute real paths with `/` (protocol paths); the service converts them to workspace paths by the package folder that holds them |
| CD-npm-3 | - | `engines.node` is `>=24` for `canoa` and `create-canoa` |
| CD-npm-4 | - | The `typescript` peer range is `>=<oldest minor of the table>`, today `>=6.0.0` |
| CD-npm-5 | - | The table of supported `tsc` versions is `canoa_host::SUPPORTED_TSC` |
| CD-npm-6 | - | On a terminal, `create-canoa` asks for the missing folder, template and extension, then runs `canoa new` ... |
| CD-npm-7 | - | `npm/canoa` is TypeScript in `src/`, compiled by `tsc` to `lib/`; the launcher is JavaScript |
| CD-npm-8 | - | The Vite plugin stops when the executable version differs from the package version ... |
| CD-npm-9 | - | The release builds with Rust 1.98, the `rust-version` of the workspace |
| CD-npm-10 | - | Windows builds link the C runtime statically (`+crt-static`) |
| CD-npm-11 | - | The glibc fallback targets glibc 2.28 with `cargo zigbuild` |
| CD-npm-12 | - | With the glibc fallback, the lookup takes `cli-<s>-<p>` and then `cli-<s>-<p>-musl`; no tool detects the C library |
| CD-npm-13 | - | Each platform package of the stage has a smoke job on a machine of its system and processor, and a red smoke job stops the release; `optionalDependencies` list exactly the platform packages of the ... |
| CD-npm-14 | - | `canoa/vite`, `canoa/bun`, the service and the template `web` come at M5 |
| CD-npm-15 | - | Now in TOOL10 (R5-114): The service exits with 2 when the current folder has no `canoa.json`; it does not search upward |
| CD-npm-16 | - | The service ignores every notification and sends none |
| CD-npm-17 | - | The diagnostic of a message has byte offsets, lines from 1 and UTF-16 columns from 0 ... |
| CD-npm-18 | - | The fields and the clients of the five methods of TOOL10 |
| CD-npm-19 | - | `transform` answers the diagnostics of its file and the CN0001 of a project step; a file without error gets code although another file has an error |
| CD-npm-20 | - | `runtime` gives the runtime of the last build of the pair in which step 7 ran, else -32001 |
| CD-npm-21 | - | Now in TOOL10 (R5-114): After an update, `changed` holds the modules whose JavaScript differs or that one of the two builds lacks, each file with an error, and `virtual:canoa/runtime` when step 7 gave another ... |
| CD-npm-22 | - | `optimize` is computed at each `project` from the summaries ... |
| CD-npm-23 | - | Now in TOOL10 (R5-114): The service writes the mirror also at the start |
| CD-npm-24 | - | An unreadable frame header ends the service with 3 |
| CD-npm-25 | - | The source map names the source by its file name only, with `sourcesContent` |
| CD-npm-26 | - | `canoa()` has no options in 0.1 |
| CD-npm-27 | - | An id with a query is not handled by the plugin |
| CD-npm-28 | - | The `client` environment always uses `browser`, whatever the `platform` of `canoa.json` |
| CD-npm-29 | - | A worker entry is a TypeScript file; the worker build shares the service |
| CD-npm-30 | - | Modules in memory, the check folder and the mirror share one layout: `src/x.cn.ts`, `cn_deps/<p>/…`, `cn_rt.ts` |
| CD-npm-31 | - | Under `EmitOptions::vite`, an import of a module of another package is the relative path between the workspace paths of the two files |
| CD-npm-32 | - | The Bun loader uses the platform `bun` and the mode from `NODE_ENV` |
| CD-npm-33 | - | The mirror covers the modules of dependency packages under `cn_deps/` and the runtime declarations |
| CD-npm-34 | - | The runtime declarations are a fixed file next to the runtime source, with the header line, tested against `tsc --declaration` on the text after that line |
| CD-npm-35 | - | Mirror specifiers: `.cn` for Canoa modules, `.js` for the runtime ... |
| CD-npm-36 | - | The mirror is written only when the build has no error and the project has a `ts` target |
| CD-npm-37 | - | `.canoa/tsconfig.json` starts with the header line of PRJ6 |
| CD-npm-38 | - | `canoa new` runs no package manager and prints the next steps of `cli-and-projects.md`, section 4.13 |
| CD-npm-39 | - | The template pins `typescript` to `~<newest minor of the table>` and `vite` with `^` |
| CD-npm-40 | - | The template `tsconfig.json` sets `allowImportingTsExtensions` |
| CD-npm-41 | - | The template holds `.canoa/api/ts.txt` with the line `canoa-api 1 ts` |
| CD-npm-42 | - | The TypeScript stage of `canoa check` writes `.canoa/tsconfig.json` first when its bytes differ |
| CD-npm-43 | - | The plugin ignores `.canoa/**` in the watcher and adds every package source folder and `canoa.json` |
| CD-npm-44 | - | One process has one service for each project folder, shared by `acquire` and `release` |
| CD-npm-45 | - | The tests of section 11 are added to CI |
| CD-npm-46 | - | Before 0.1 the releases of M4 and M5 have the versions `0.0.<n>` and go to `latest` ... |
| CD-npm-47 | - | Each `project` answers from the current workspace; with a CN5xxx error, `packages` and `optimize` are empty and `serverPlatform` is `node` |
| CD-npm-48 | - | At the start, `vite build` stops for every error of `project`, and the dev server only ... |

### toolchain/testing.md

58 chapter decisions, `CD-testing-n`. Full rules: [toolchain/testing.md, "16. Chapter decisions"](toolchain/testing.md#16-chapter-decisions).

| ID | Section | In short |
| --- | --- | --- |
| CD-testing-1 | 1, 6.2 | A run case has the case id `c` and its 1-based index, with at least four digits, in the sorted list of the run cases of the run |
| CD-testing-2 | 3.2 | A new speed form adds its row to the table of speed forms in the change ... |
| CD-testing-3 | 3.4 | The mutation test uses seed 1, SplitMix64, 20 mutants for each file, four kinds of edit ... |
| CD-testing-4 | 3.5 | A formatter case is `tests/format/<name>/` with `input.cn` and `output.cn` ... |
| CD-testing-5 | 4.1 | A check case name starts with its area and `-`; a corpus check case is `corpus-<name>` |
| CD-testing-6 | 4.1 | A check case with no `canoa.json` gets the text of section 4.1: `"src": "."` and the four targets, with the platforms `node` and `jvm`, the Swift module `CheckCase` and the Kotlin package `checkcase`; an ... |
| CD-testing-7 | 4.3 | A check case passes when the multiset of ... |
| CD-testing-8 | 5.3 | `engines.txt` names the TypeScript engines of a case ... |
| CD-testing-9 | 4.1, 5.3 | A file of a run case folder that section 5.3 does not name, or of a check case folder that section 4.1 does not name, is an error of the case |
| CD-testing-10 | 5.4 | The areas are a closed list of 18 names |
| CD-testing-11 | 5.5 | A test of the runner counts the cases in `.canoa` ... |
| CD-testing-12 | 5.6 | The JSON schema of `skip.json`: `case` (`^conformance/run/[a-z]+/[A-Za-z0-9_-]+$`), `target`, `kind`, `decision` or `issue`, `reason` ... |
| CD-testing-13 | 5.7 | The modes `ownership-off` and `facts-conservative` run from M2; the gate of M1 runs `normal` only |
| CD-testing-14 | 5.3, 5.8 | `--bless` writes `expected.txt`, `expected.end` and `copies.txt` only ... |
| CD-testing-15 | 5.9 | A case of the area `tests` has no `main.cn` ... |
| CD-testing-16 | 5.11 | The equivalence test of a key is the run case `run/prelude/<key>/` or `run/std/<key>/` with `reference.cn` ... |
| CD-testing-17 | 5.12 | The tables of the number lab become six run cases; `float-text-1000` uses ten functions of 100 print calls without arrays in M1, and the other tables use array literals of at most 500 elements |
| CD-testing-18 | 6.1 | The arguments of `canoa_conformance` |
| CD-testing-19 | 6.2 | The ten steps of the runner, with the `EmitOptions` and `BuildOptions` of each build; a native build error that maps to a case removes that case and builds again; an error that maps to ... |
| CD-testing-20 | 6.3 | A shared native project namespaces each case and holds the whole test-build runtime outside every name space; Rust, Swift and Kotlin cases with host files, benchmarks and tool checks use a project of one ... |
| CD-testing-21 | 6.4 | The build and run commands of each target and variant |
| CD-testing-22 | 6.4 | `npm ci` runs once in `tests/conformance/`; each TypeScript project links its `node_modules` there |
| CD-testing-23 | 6.4 | The modes other than `normal` build one variant of each target |
| CD-testing-24 | 6.5 | A run has a time limit of 10 s; the result `timeout` fails the case |
| CD-testing-25 | 6.6 | The comparison of a run case ... |
| CD-testing-26 | 6.7 | The report: one line for each case in path order, check cases first ... |
| CD-testing-27 | 6.4, 7 | The files of TEST3: `tsconfig.json`, the `package.json` of each TypeScript project with `"type": "module"` ... |
| CD-testing-28 | 8.3 | The random program generator: SplitMix64, the forms (a map changes through `set`) ... |
| CD-testing-29 | 9 | The layout of the output of `canoa test` ... |
| CD-testing-30 | 10.1 | The five classes of a corpus program ... |
| CD-testing-31 | 10.1 | Corpus run cases are `run/corpus/<source>-<name>/`; corpus check cases are `check/corpus-<name>` |
| CD-testing-32 | 10.2 | The respelling guide S1 to S28; S14 turns `toInt` of a `float` into `Math.trunc`, S27 renames reserved words and S28 writes assignment lambda bodies as blocks |
| CD-testing-33 | 10.4 | Nine programs move to "rewritten" because of TYP5 and SYN1; the gates keep their counts (TEST1; R5-127) |
| CD-testing-34 | 10.5 | The list and the paths of the new cases |
| CD-testing-35 | 10.5 | A check case with a mark `target-text-error` or `target-text-warning` configures one target; its error-free `Goal::Copies` build is followed by emission, a native tool check without warning-as-error flags and `map_tool_errors`, and all diagnostics are compared ... |
| CD-testing-36 | 11 | The 12 run cases and 5 check cases of the gate of M1, the gate list `tests/gates/m1.txt`, and how the 60 s of the suite are measured |
| CD-testing-37 | 11 | M1 declares `int.div`, `string.count`, `int.MAX`, `float.NaN` and `float.Infinity`; its checker accepts the methods and constants, and the port of `e01` drops `toInt` |
| CD-testing-38 | 12.1 | `workload.toml` holds `size` and `step`; each benchmark program takes `n` and prints one digest line ... |
| CD-testing-39 | 12.1 | `derived-list` and `tree-leaves` are gates of M2; `numeric-loop-i32` and `numeric-loop-i64` are gates of M3 (TEST4; R5-130) |
| CD-testing-40 | 12.2 | The harness: release builds under `target/bench/` with the release flags of TGT6, an output check ... |
| CD-testing-41 | 12.3 | `budgets.toml` uses a subset of TOML that the runner reads itself (sections, `key = number`, comments) ... |
| CD-testing-42 | 12.3 | `matmul` takes the budgets of the numeric loop with `int` on TypeScript, Rust and Swift, and 4.0 on Kotlin (TEST4) |
| CD-testing-43 | 12.4 | The benchmark machines, the comparison by CPU model ... |
| CD-testing-44 | 12.6 | The generated project of exactly 100,000 lines ... |
| CD-testing-45 | 12.7 | The linear-time test, ratified by R5-129: best of five, sizes in significant tokens, `T(s2) / T(s1) <= (s2 / s1) × 1.10`, and the generators and sizes of the four hard inputs |
| CD-testing-46 | 13 | The CI commands of each example, the contract test, and the load test in the job `bench`: the answers are checked first, each kind of request runs alone, eleven pairs of runs with the ... |
| CD-testing-47 | 14.1, 14.2 | The runner images of the hosts (`ubuntu-24.04`, `xcode-27`, `windows-2025`) and five workflow files ... |
| CD-testing-48 | 14.2 | A gate job blocks pull requests from the change that adds its step to `tests/gates/met.txt`; before that `ci/gate.sh` ends with 0 |
| CD-testing-49 | 15 | A gate is a checklist with a gate list `tests/gates/<step>.txt` ... |
| CD-testing-50 | 5.3, 6.3 | A case with `main.ts` has no Canoa entry module and configures `ts` only ... |
| CD-testing-51 | 5.3 | A foreign-value case holds a `package.json` whose dependencies stand, with the same versions, in `tests/conformance/package.json` |
| CD-testing-52 | 5.3 | A case name matches `[A-Za-z0-9_-]+` ... |
| CD-testing-53 | 6.3 | The `canoa.json` of a run case uses Swift module `Conformance`, Kotlin package `conformance` and the platforms `node` and `jvm`; with no file the runner gives the text of section 6.3 |
| CD-testing-54 | 11 | The mark of `same-module-name` in `check/modules-same-name/` stands on line 1 of `util.cn` ... |
| CD-testing-55 | 14.3 | The versions of section 14.3 are the versions that CI installs |
| CD-testing-56 | 4.5 | A row case of SYN14 is a check case `syntax-<key>` or `syntax-<key>-<n>` of a key of `TS_LINES`, and it is the only check case with files `expected.*`. The runner builds it from the plain ... |
| CD-testing-57 | 6.7 | The runner JSON report is an array of case records and their runs, with the draft 2020-12 schema of section 6.7; the CLI test command keeps its JSON-lines messages |
| CD-testing-58 | 4.6 | A client check case uses `command.txt` and native fixtures; the runner executes the matching CLI binary in a scratch copy and compares its JSON diagnostics with TEST2 marks |

## 6. Evidence

The evidence explains the decisions. It is not normative.

- [canoa-specs/survey/](../../survey/README.md): the survey of NucloScript, the proof of concept (POC) that Canoa replaces, the research on the four targets and the tools, the eight critiques of the first draft, and the rulings of the design lead (`design-lead-rulings.md`, with the full text of the Part 6 rulings in `rulings-foundation-chapters.json`).
- [canoa/labs/](../labs/README.md): code that was compiled, run and measured on the four targets: `ownership-model` and `number-tower`, each with a README that gives its result.
- The labs confirm or change the decisions that they name; the survey and the critiques record why each decision was taken.
