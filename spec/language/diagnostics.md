# The table of diagnostics

This chapter fixes the diagnostic value of Canoa, the rules that every diagnostic follows, the style of the messages, the ranges of the codes, and the code table: one row for each code. A compiler that follows this chapter and the chapters that define the diagnostics gives the same code, severity and place for each mistake.

The chapter is about **[0.1]**. A part marked **[next]** comes in the first releases after 0.1; a part marked **[later]** comes after them.

The decisions in `../decisions/` win, then the foundation chapters. A decision is cited by its id in parentheses, for example (TOOL5). A sentence marked "(CD-diagnostics-n)" is a chapter decision: the decisions and the foundation chapters do not fix the point, and this chapter fixes it with the simplest rule that fits the goals G1 to G11. Section 12 lists all chapter decisions.

The code table follows ruling R1-067: each row holds the code, the name, the severity, the step that reports it and the section that defines it. A row holds no message and no fix. The chapter that defines a diagnostic keeps its message, its notes and its fix. This chapter is the defining chapter only for the diagnostics of section 7.

Other chapters hold the details of some parts:

- `grammar.md`, section 11: the errors of the lexer and the parser, and the style warning `raw-text-shape`.
- `types-and-checking.md`, section 17: the errors and warnings of the checker.
- `values-and-ownership.md`, sections 8 and 10: X1 to X6, `dead-change`, `shared-variable-type`, W1 to W3 and `filter-length`.
- `numbers-and-text.md`, `execution.md`, `interop.md`, `prelude-and-std.md`: the diagnostics of their areas.
- `typescript-forms.md`: the table of SYN14, with the message, the fix and the test of each row.
- `../targets/rust.md`, sections 3.1, 3.5, 3.6 and 6.4, `../targets/swift.md`, sections 3.4, 3.5 and 6.4, and `../targets/kotlin.md`, sections 3.5 and 5.4: the names that a target cannot hold (MOD5), and the `Json` type arguments that a target cannot hold (TYP7).
- `../toolchain/architecture.md`, sections 3.4, 5.5, 5.6 and 16: the producers of diagnostics, the Rust type `Diagnostic`, the static table `CODES` and the internal errors.
- `../toolchain/cli-and-projects.md`: the keys of `canoa.json`, the cases of the project diagnostics (section 5.6 of that chapter; its section 14.1 also defines `project-path`, `two-output-roots` and `native-dependency-missing`), and the printed forms of a diagnostic on the command line and in JSON.
- `../toolchain/editors-and-lsp.md`: the diagnostics in the language server.

## Contents

1. [Terms](#1-terms)
2. [The diagnostic value](#2-the-diagnostic-value)
3. [One mistake, one diagnostic](#3-one-mistake-one-diagnostic)
4. [Fixes and `canoa fix`](#4-fixes-and-canoa-fix)
5. [How messages are worded](#5-how-messages-are-worded)
6. [Codes](#6-codes)
7. [Diagnostics that this chapter defines](#7-diagnostics-that-this-chapter-defines)
8. [The code table](#8-the-code-table)
9. [The codes of the lists of other chapters](#9-the-codes-of-the-lists-of-other-chapters)
10. [What is not a diagnostic](#10-what-is-not-a-diagnostic)
11. [Stage notes and the count of rows](#11-stage-notes-and-the-count-of-rows)
12. [Chapter decisions](#12-chapter-decisions)

## 1. Terms

- **Mistake.** One place in the program or the project that breaks one rule of the specification, or one place where a rule gives a warning or a hint.
- **Diagnostic.** The value that reports one mistake (TOOL5). Section 2 gives its fields.
- **Code.** The number of a diagnostic, written `CN` and four digits: `CN2003` (ID3). The code table (section 8) gives each code one row.
- **Name.** The stable short name of a code, such as `unknown-name`. The chapters, the TEST2 marks and the documentation use it.
- **Severity.** One of `error`, `warning` and `hint` (TOOL5).
- **Error.** A diagnostic of the severity `error`. A build with an error writes no output (`../toolchain/architecture.md`, section 12.4).
- **Warning.** A diagnostic of the severity `warning`. It never stops a build and never changes the exit code (G6, G11).
- **Hint.** A diagnostic of the severity `hint`. It never stops a build and never changes the exit code. An editor shows it without the mark of a warning.
- **Lint.** A warning about code that is legal and does what it says, but has a simpler or a faster spelling, or does nothing. Its fix, when it has one, keeps the meaning of the program (`let-never-changes`, `filter-length`); `text-index-loop` has no fix.
- **Primary span.** The one range of bytes that a diagnostic is about, in the file of the diagnostic (TOOL5).
- **Label.** A second place with a short text (TOOL5).
- **Note.** A sentence that adds a reason, a chain of places or the text of a target compiler (TOOL5).
- **Fix.** A title and a list of text edits (TOOL5). A **safe** fix is applied without a question (SYN14, TOOL5).
- **Step.** One of the seven steps of TOOL2, or one of the other producers of section 8.1.
- **Defining chapter.** The chapter that gives the rule, the message and the fix of a diagnostic.
- **Row of SYN14.** A row of the table of TypeScript forms in `typescript-forms.md` (SYN14).
- **Template.** A message with named holes. A hole is written `<name>`; the compiler fills it in (section 5.2). A template stands in double quotes, and `\"` inside it stands for `"`. Everything else is printed as written, backticks included: "Cannot find `<name>`." prints "Cannot find `price`." A hole outside backticks has a backslash before it in the Markdown text of this chapter, so that a rendered page shows it: "`canoa.json` is not JSON: \<reason>." prints "`canoa.json` is not JSON: trailing comma."; the backslash is not printed. (CD-diagnostics-34)

## 2. The diagnostic value

### 2.1 The fields

A diagnostic is one value (TOOL5). Its Rust type is `Diagnostic` in `canoa_base` (`../toolchain/architecture.md`, section 5.5). It has these fields:

| Field | Content | Rule |
| --- | --- | --- |
| `code` | the code | one row of the code table (section 8) |
| `severity` | `error`, `warning` or `hint` | the severity of the row of the code (section 2.2) |
| `span` | the primary span | section 2.3 |
| `message` | one or two sentences | the template of the defining chapter, filled in; section 5 |
| `labels` | a list of labels: a file, a span and a short text | section 2.3 |
| `notes` | a list of sentences | section 2.4 |
| `fixes` | a list of fixes | section 4 |
| `unnecessary` | a mark | section 2.5 |

A step returns its diagnostics in its output. No step returns an error value for a mistake in the program, and no step prints (`../toolchain/architecture.md`, section 5.5, rule 1).

A diagnostic is always about the file of the step output that holds it. A project diagnostic (CN5xxx) is about a `canoa.json` file, which has a file id like a source file (`../toolchain/architecture.md`, section 5.1, rule 4).

### 2.2 Severity

1. The severity of a diagnostic is the severity of the row of its code. `Diagnostic::new` takes it from the table (`../toolchain/architecture.md`, section 5.5). One code has one severity. No option and no flag changes a severity in 0.1. (TOOL5, CD-diagnostics-1)
2. An error of a program comes only from steps 1 to 3, except an error of target text (G6, TOOL2, FFI11). A test asserts that no diagnostic of the step `4+`, of step 5, of stage A, of step 6 or of step 7 has the severity `error` (`../toolchain/architecture.md`, section 3.4).
3. A warning and a hint never change the exit code of a command (TOOL5; `../toolchain/architecture.md`, section 3.3).
4. The exit code of a command is the first that applies, in the order of TOOL5 (`../toolchain/architecture.md`, section 3.3, CD-architecture-4): 3 when a diagnostic has the code CN0001 or CN0003, or the command printed the failure `internal` (a panic outside the steps); 2 when an error has a CN5xxx code, or when the host layer failed; 1 when an error has any other code except CN0002; 3 when the only errors have the code CN0002; else 0.
5. A target compiler gives errors and warnings. Its diagnostic takes the code `target-text-error` or `target-text-warning` by the severity that the target compiler gives (`interop.md`, section 12.3, step 5). So rule 1 holds for them too. (TOOL5, CD-diagnostics-1)

### 2.3 Spans and labels

A span is a pair of UTF-8 byte offsets in the text of one file (TOOL5; `../toolchain/architecture.md`, section 5.1). Each client converts a span into its line and column at its border (TOOL5; `../toolchain/architecture.md`, section 5.7).

The defining chapter says where the primary span of each diagnostic stands. Where it does not say, these rules hold, in this order (CD-diagnostics-2):

1. A missing token has the empty span after the significant token before it (`grammar.md`, section 9.2, rule 1).
2. A mistake in an expression, a type, a pattern or a statement has the span of the smallest node that holds the whole mistake. For an operator that is the operator token; for a call with a wrong argument, the argument.
3. A mistake in a declaration has the span of the name of the declaration. A mistake in one part of a signature (a parameter, a field, a type argument) has the span of that part. Step 2 names the part with a `SigPlace`, and `sig_diagnostic` gives the span (`../toolchain/architecture.md`, section 8, CD-architecture-59).
4. A mistake in a `canoa.json` file has the span of the key, or of the value when the value is wrong. A mistake that has no place in any file (for example a missing recorded API, section 7.11) has the empty span at offset 0 of the root `canoa.json` (`../toolchain/architecture.md`, section 16; TEST2).
5. A panic has the empty span at offset 0 of the file of its step; a panic of a project step (2, 4 or 7) has it in the root `canoa.json` (CN0001; TOOL12; `../toolchain/architecture.md`, section 16).
6. A mistake of a whole source file (`same-module-name`, `bad-module-name`, and `rust-child-module-name` for a child module of `../targets/rust.md`, section 3.1) has the empty span at offset 0 of that file. When the mistake names two files, it stands in the file that comes second in the byte order of the workspace paths, and a label names offset 0 of the first.

Labels (CD-diagnostics-2):

1. A label names a second place that the reader needs to see: the first declaration of a duplicate name, the first `&` access of X1, the lambda that captures a variable. It can be in another file (`../toolchain/architecture.md`, section 5.5, rule 2).
2. The text of a label is a short phrase with no full stop: "first `&` access to `xs`", "captured here".
3. The labels of one diagnostic stand in the order that the defining chapter gives. Where the chapter gives none, they stand in the order of their file paths, then of their start offsets.
4. A label never repeats the primary span.

### 2.4 Notes

These rules hold for every note (CD-diagnostics-7):

1. A note is one or more full sentences. It gives a reason, a chain of places, or text that comes from outside the compiler.
2. A chain of places that the compiler found (the witnesses of W1, the fact that ended in TYP9) is one note. Each place of the chain that the reader needs to open is also a label (`values-and-ownership.md`, section 10.1).
3. The text of a target compiler that is not the message is a note, word for word (section 7.10; `interop.md`, section 12.3).
4. A note never repeats the message.
5. The notes stand in the order that the defining chapter gives; a note of this chapter (the tool of section 7.10, the bug note of section 7.9) stands where its section says.

### 2.5 The mark "unnecessary"

The mark "unnecessary" says that the primary span covers code that the program does not need. An editor shows that code faded (TOOL5). (CD-diagnostics-4)

1. The mark is set on every diagnostic of these codes, and on no other: `unused-binding`, `unused-import`, `unused-declaration`, `redundant-null-check` (`types-and-checking.md`, section 15), `unreachable-code` and `unreachable-arm` (`types-and-checking.md`, sections 9.5 and 11.4).
2. With the mark, the primary span covers exactly the code that the fix removes or changes, or that the reader can remove:
   - `unused-binding`: the name that the binding declares (the fix renames it to `_`);
   - `unused-import`: the entry of the name (`a`, `a as b`) or the module alias (`* as m`); each unused name gives one diagnostic;
   - `unused-declaration`: the whole declaration, from its first attribute or word to its last token;
   - `redundant-null-check`: the operator that the fix removes: the `?` of `?.`, the `!`, or `??` with its right operand;
   - `unreachable-code`: one run of unreached statements, from the first to the end of the last (`types-and-checking.md`, section 11.4, rule 4);
   - `unreachable-arm`: the arm, or the alternative of the arm that is not useful (`types-and-checking.md`, section 9.5).

## 3. One mistake, one diagnostic

One mistake gives one diagnostic (TOOL5). These rules make that exact. Rules 1 to 6 and rule 11 restate the rules of the foundation chapters; rules 7 to 10 close the gaps.

1. **The error type.** The checker gives the expression of a mistake the type `{error}`. An operation, a call, a member access or a test with an operand of type `{error}` reports nothing (`types-and-checking.md`, section 2.2).
2. **Declarations.** A declaration with an error in its signature keeps its other parts. A use sees `{error}` in place of each part with an error (`types-and-checking.md`, section 2.2, rule 5). A type parameter of a head that holds an `ErrorNode` has every capability (`types-and-checking.md`, section 10.2, rule 1).
3. **The lexer and the parser.** The parser does not report again an error of the lexer. It reports at most one error at one offset. The tokens of an `ErrorNode` give no error of their own (`grammar.md`, section 9.1, rule 4; CD-grammar-35).
4. **Broken parts.** The checker checks no node inside an `ErrorNode` or a `TsForm`, and a function whose body holds one gets no error of the flow of control (`grammar.md`, section 9.1, rule 4; CD-grammar-36). A broken `match` (the error `non-exhaustive`, or a pattern with an error) is a broken part for the flow and for the facts after it. The body whose control-flow graph holds it gets no `missing-return`, `unreachable-code`, `never-returns` or `dead-change`. It also gets no `never-null`, `redundant-null-check` or `unreachable-arm` at a node that a path from the end of one of its arms reaches (`types-and-checking.md`, section 11.4, point 5).
5. **A user rule first.** A form of the prelude dialect in a user file gives the error of the user rule that covers it, else `prelude-only-form` (`prelude-and-std.md`, section 2.2; CD-prelude-2).
6. **Warnings.** No warning names a binding or an expression of type `{error}` (`types-and-checking.md`, section 15). A file with an error of steps 1 to 3 is not lowered, so it gets no diagnostic of step 5 (`../toolchain/architecture.md`, section 12.4, point 10, CD-architecture-32). A warning that reads facts (W1, W2 and the warning of VAL8 for an initializer: CN3101, CN3102 and CN3104) is not given in a body that reaches an error, and none reads the facts of a function whose body reaches an error (MOD7).
7. **Every rule of step 3.** No rule of step 3 reports at a node whose type is `{error}`, or at a place whose root binding has the type `{error}`. This holds also for X1 to X6, `dead-change`, `shared-variable-type`, the narrowing errors and the flow errors. (CD-diagnostics-6) No rule of step 3 other than `unreachable-code` reports inside a statement that is reachable in no configuration (`types-and-checking.md`, section 11.4, point 4).
8. **A row of SYN14 and its finder.** A checker row of SYN14 is found by a rule of the checker, its finder, for example `unknown-name`, `unknown-type`, `unknown-member`, `this-keyword` or `argument-count`; `typescript-forms.md`, section 2.4, points 2 and 3 and the column "Found by" of its tables name the finder of each row. The finder reports one diagnostic with its own name, code and step, and with the message, the fixes and the marks "safe" of the row in place of its general message and fixes. The row can widen the span to the whole form that its fix replaces (`typescript-forms.md`, sections 2.4 and 2.9; SYN14, rule 6). The row has no code of its own. A lexer row, a parser row and an own checker row of SYN14 have their own codes (section 6.5). (CD-diagnostics-5)
9. **One place, two rules.** When two rules of one step would report at one primary span, the step reports only the first: in the order that the defining chapter gives (`types-and-checking.md`, section 3.6, rule 2: `inline-record-in-public`, then `boundary-type`, then `non-public-type-in-public`), else in the order of the code table. When an error of step 2 and a diagnostic of step 3 have one primary span, `Snapshot::build` keeps the error of step 2 when it joins them (`../toolchain/architecture.md`, section 12.4, point 3). (CD-diagnostics-6)
10. **Several configurations.** The checker checks each `#if` branch one time, with its configuration set (`types-and-checking.md`, section 2.4; `interop.md`, section 7.3). So a mistake of steps 1 to 3 gives one diagnostic, and a message that depends on the configurations names them (`missing-in-configuration`, `duplicate-name`). Step 5 runs once for each lowering configuration of a file; a diagnostic equal to one that the file already has is added one time, and a client shows two equal diagnostics of one file one time (`../toolchain/architecture.md`, section 12.4, points 9 and 10, CD-architecture-33). (CD-diagnostics-6)

11. **Broken imports.** A name that binds to no declaration, because its import or a re-export on the way meets `module-not-found`, `import-leaves-source`, `same-module-name`, `name-not-exported` or `reexport-cycle`, has the type `{error}` as a value and as a type. So has the alias of `import * as m` of an import whose module is missing, outside the source folder, or one of two files of one module. Its uses report nothing. Only that import, that re-export or the file reports the mistake, and an importer further on gets no `name-not-exported` (`types-and-checking.md`, section 3.5, rule 10; `../toolchain/architecture.md`, section 8).

```canoa
export fn main() {
  const total = price * 2   // error CN2003 unknown-name
  print(total + 1)          // nothing: `total` has the type {error}
}
```

## 4. Fixes and `canoa fix`

### 4.1 Fixes

A fix is a title, a list of text edits, and the mark "safe" (TOOL5). A text edit is a file, a span and a new text (`../toolchain/architecture.md`, section 5.5).

1. A fix has at least one edit. A diagnostic whose right change cannot be one fix (it needs a choice of the author, or a name or a value that the text does not hold) has no fix, and its message says what to write (`types-and-checking.md`, section 17; `typescript-forms.md`, section 2.6, rule 5). A suggestion that is not a text edit, such as "run `canoa sync`", is a note, not a fix. (CD-diagnostics-3)
2. No two edits of one fix conflict (TOOL5). Two edits of one file conflict when they start at one offset, or when one starts at a byte that the other replaces. Edits of two files never conflict. `canoa fix` uses the same relation between the edits of two fixes (`typescript-forms.md`, section 2.7, step 4; `TextEdit::conflicts`, `../toolchain/architecture.md`, section 5.5).
3. An edit may change another file: `name-not-exported` adds `export` in the module that declares the name. Such a fix is never safe (point 5).
4. The title is an imperative sentence with no full stop: "Write `const`", "Remove the `+`", "Add `export` to `Todo`".
5. The defining chapter marks a fix safe. A fix may be marked safe only when all of these hold (CD-diagnostics-3):
   1. the text after the fix has no error of the lexer or the parser at the edits;
   2. the fix removes the diagnostic;
   3. the fix gives the program the meaning that the message names, and no other reading of the mistake exists;
   4. the fix changes no other part of the program;
   5. every edit is in the file of the diagnostic (`typescript-forms.md`, section 2.6);
   6. the text after the fix gives no new error of steps 1 to 3. A new warning is allowed: the fix of `ts-var` writes a `let` that `let-never-changes` can then report.
6. A diagnostic has at most one safe fix. When a defining chapter gives a choice of fixes, none of them is safe, unless the chapter marks exactly one. (CD-diagnostics-3)
7. For a row of SYN14, `typescript-forms.md`, section 2.6 gives the exact test of "safe" (CD-tsforms-7). It meets point 5.
8. The language server offers every fix as a code action, safe or not (TOOL7).

### 4.2 `canoa fix`

`canoa fix [files]` applies every fix that is marked safe (TOOL5). It runs steps 1 to 3 and applies the safe fixes of their diagnostics (`../toolchain/architecture.md`, section 3.3), so the safe fix of a diagnostic of step 5, such as `filter-length`, is applied only in the editor (TOOL7). `../toolchain/cli-and-projects.md`, section 4.10 gives the command line, and with `typescript-forms.md`, section 2.7 (CD-tsforms-8), the rounds, the order of the fixes and the rule for two fixes whose edits conflict. The command takes the safe fixes of every diagnostic of steps 1 to 3, not only of the rows of SYN14. So a warning with a safe fix is fixed too, for example `unused-import`, and a fix can make a later fix possible: the fix of `ts-var` makes a `let`, and the next round can apply the fix of `let-never-changes`. A safe fix stays in the file of its diagnostic (section 4.1, point 5), so the fixes of two files never conflict.

## 5. How messages are worded

A message says what is wrong in the words of the reader, and then what to write (SYN14, rule 1). The defining chapter gives each template.

### 5.1 The ten rules

These ten rules hold for every template that this chapter writes, and they are the guide for the templates of the other chapters (CD-diagnostics-7):

1. One sentence says what is wrong. A second sentence, when there is one, says what to write.
2. A sentence starts with a capital letter or a code span and ends with a full stop.
3. A name, a type, a keyword or a piece of code stands in a code span, as the reader wrote it.
4. The message shows the Canoa form to write, in a code span, whenever one form exists.
5. A message never says only "unexpected token", "syntax error" or "invalid" (SYN14, rule 1).
6. For a habit of TypeScript the message says what Canoa has, not what is missing: "Canoa has no `X`. Write `Y`."
7. Present tense, active voice. No "you", no "please", no "sorry", no "illegal".
8. The message holds no code, no severity and no file name; the client prints them.
9. A reason or a chain of places is a note, not a third sentence.
10. One fact has one word in every message: "field", "variant", "parameter", "argument", "module", "package", "target", as the decisions use them.

| Bad | Good | Rule |
| --- | --- | --- |
| "Unexpected token `function`." | "Canoa writes a function with `fn`: `fn total(xs: int[]): int { ... }`." | 5, 6 |
| "Type error." | "Expected `string`, found `int`." | 1, 5 |
| "You cannot assign to a const!" | "`todos` is a `const`. Declare it with `let`." | 2, 7 |
| "error CN2003: cannot find price" | "Cannot find `price`." | 3, 8 |
| "Illegal truthiness check on an int value" | "`count` is an `int`, not a `bool`." | 6, 7, 10 |
| "Not exhaustive because the enum has the variants Circle and Square and the arm list covers only Circle." | "This `match` does not handle `.Square`." | 1, 9 |

### 5.2 Holes

The compiler fills each hole by these rules, unless the defining chapter gives another rule (CD-diagnostics-36):

1. **Names.** A hole for a name (`<name>`, `<module>`, `<key>`, `<file>`) holds the name as the program or `canoa.json` writes it. A member of a type is `<Type>.<name>`. A file is its workspace path.
2. **Types.** A hole for a type (`<T>`, `<E>`, `<A>`, `<U>`, `<type>`) holds the type in the notation of `types-and-checking.md`, section 1.2. No message holds `{error}` (section 3, rule 1).
3. **Source text.** A hole for a part of the program (`<expr>`, `<q>`, `<x>`, `<call>`, `<pattern>`) holds the text of that part, with each run of white space and line ends replaced by one space. A row of SYN14 also shortens a long part (`typescript-forms.md`, section 2.5, rule 3).
4. **Lines.** `<line>` is the line of the place, counted from 1, by the line index of its file (`FileHir::lines`; `../toolchain/architecture.md`, sections 5.7 and 7.2). A summary has no span, so step 2 leaves `<line>` in its message, and `sig_diagnostic` fills it with the line of the place of the first label (`../toolchain/architecture.md`, section 8).
5. **A suggested binding.** In `const <name>: <T> = <expr>` of `foreign-needs-type`, `<name>` is the last name of `<expr>` (the variable, or the member after the last `.`), else `value`, and `<T>` is the expected type when the context gives one, else `T`: "`input.value` is a TypeScript value with no Canoa type. Give it one first: `const value: string = input.value`." (`interop.md`, section 13)
6. **Targets.** `<target>`, `<platform>` and `<system>` hold the target, platform and system names as `canoa.json` and `#if` write them: `ts`, `browser`, `ios`. Each stands in a code span, as every name that the reader writes (section 5.1, rule 3): "does not exist on target `rust`". `<language>` holds the name of the language of a target, without a code span: TypeScript for `ts`, Rust for `rust`, Swift for `swift`, Kotlin for `kotlin`. The name of a language or of a product (Node, Gradle) is a word of the message, not a name that the reader writes, and stands without a code span: "`HashMap` is a Rust name".
7. **Lists.** A hole that holds a list joins its items with a comma and one space, in the order that the defining chapter gives, else in source order.
8. **Holes outside code spans.** A hole that holds prose, or a list whose items stand in code spans of their own, stands outside code spans. In section 7.12 these holes are `<reason>`, `<expected>`, `<found>`, `<values>`, `<keys>` and `<versions>`. Each name inside the prose stands in its own code span: "TypeScript target code was not checked: the project has no `typescript` package." (FFI11)


### 5.3 What the compiler prints

The templates of the defining chapters are the messages. The compiler prints a template as its defining chapter writes it, with its holes filled, and with two changes (CD-diagnostics-34):

1. when the message starts with a letter, that letter is upper case; a message that starts with a code span starts as written. So a chapter that quotes a message inside a sentence (`execution.md`, section 10; VAL8) may write it with a small first letter;
2. a full stop ends the message when its text does not end with `.`, `?` or `!`.

A template of a defining chapter that breaks another of the ten rules is still printed as that chapter writes it.

## 6. Codes

### 6.1 The ranges

The ranges are those of TOOL5. The range of a code follows the subject of its rule, not the step that finds it and not the chapter that defines it (TOOL5, CD-diagnostics-12):

| Range | Subject | What it holds |
| --- | --- | --- |
| CN0xxx | internal | a bug of the compiler: CN0001 to CN0003 (`../toolchain/architecture.md`, section 5.6, CD-architecture-12) |
| CN1xxx | syntax | the errors of the lexer, of the parser and of the HIR of step 1 that `grammar.md` and `prelude-and-std.md` define, and the rows of SYN14 that the lexer or the parser finds |
| CN2xxx | names and types | names, scopes, members, modules, visibility, types, literals, numbers, strings, inference, calls, operators, conditions, places, narrowing, `match`, generics, capabilities, functions, flow, dropped values, `try`, async, tests, and the rows of SYN14 that the checker finds |
| CN3xxx | values and ownership | the rules of VAL: X1 to X6, `dead-change`, `shared-variable-type`, `assign-to-read-only`, the rules of module state (VAL8), W1 to W3 |
| CN4xxx | targets and foreign code | `extern`, the boundary, `public` names, raw text, foreign imports, foreign values, `#if` and configurations, attributes, the recorded API, target text, the native build settings, the names that a target cannot hold |
| CN5xxx | project | `canoa.json` and its paths, packages, dependencies, the entry key, the output folders, the native dependencies of the runtime (TGT6), and a target that could not be checked |
| CN9xxx | style | every lint (section 1) and every warning about the layout of the text |

Four consequences:

1. A checker error that `types-and-checking.md` defines is in CN4xxx when its subject is foreign code or a target: `missing-in-configuration`, `foreign-name-as-type`, `foreign-name-use`, `global-rename`, `foreign-needs-type`, `as-on-canoa-value`, `new-on-canoa-value`, `boundary-type`, `extern-name-collision`, `inline-record-in-public`, `non-public-type-in-public`, `public-binding`, `public-name-collision`, `rust-reserved-public`, `allcases-variant`. So the rows of `interop.md`, section 13 that name them have CN4xxx codes, as that section says. `json-type-argument` is in CN2xxx: its subject is the capability `Json` of a type argument (TYP7), and only its condition names a target. So is `rust-generic-function`: its subject is a function type over a type parameter.
2. `assign-to-read-only` is in CN3xxx, because its rule is deep `const` (VAL2).
3. The lints `let-never-changes` (VAL2), `filter-length` (VAL9) and `text-index-loop` (STR2) are in CN9xxx with the other lints.
4. A CN5xxx error gives the exit code 2 (TOOL5). So an error whose fix is a change of the program is never in CN5xxx, with one exception: `entry-without-main`, whose primary span is the value of `"main"` in `canoa.json`, and whose fix is a change of either file (section 7.12).

### 6.2 Blocks

Each range is cut into blocks of 100 codes, one block for each topic. The two blocks of the rows of SYN14, CN1501 to CN1799 and CN2701 to CN2999, hold 300 codes each, because the table of SYN14 grows. Inside a block the codes follow one another with no gap. (CD-diagnostics-8)

| Block | Topic |
| --- | --- |
| CN0001 to CN0099 | internal errors |
| CN1001 to CN1099 | errors of the lexer (`grammar.md`, section 11.1) |
| CN1101 to CN1199 | errors of the parser (`grammar.md`, section 11.2) |
| CN1201 to CN1299 | errors of the HIR of step 1 (`grammar.md`, section 11.3; CD-prelude-2) |
| CN1501 to CN1799 | rows of SYN14 that the lexer or the parser finds (section 6.5) |
| CN2001 to CN2099 | names, scopes, members, variants, labels |
| CN2101 to CN2199 | types, literals, implicit conversions, numbers, strings |
| CN2200 to CN2299 | modules, files, imports, exports, visibility, the entry module |
| CN2301 to CN2399 | inference, calls, lambdas, operators, conditions, records, arrays, bindings, places |
| CN2401 to CN2499 | narrowing, patterns, `match` |
| CN2501 to CN2599 | generics, capabilities, forms of the prelude |
| CN2601 to CN2699 | functions, declarations, flow, dropped values, `try`, async, tests |
| CN2701 to CN2999 | own checker rows of SYN14 (section 6.5) |
| CN3001 to CN3099 | errors of ownership and of module state |
| CN3101 to CN3199 | warnings and hints of ownership and of module state |
| CN4001 to CN4099 | `extern`, the boundary, `public` |
| CN4101 to CN4199 | raw text |
| CN4201 to CN4299 | foreign imports |
| CN4301 to CN4399 | foreign values |
| CN4401 to CN4499 | `#if` and configurations |
| CN4501 to CN4599 | the recorded API |
| CN4601 to CN4699 | target text and native build settings |
| CN4701 to CN4799 | names that a target cannot hold (MOD5) |
| CN5001 to CN5099 | `canoa.json` |
| CN5101 to CN5199 | packages, dependencies, the entry key and the output folders |
| CN5201 to CN5299 | targets that could not be checked |
| CN9001 to CN9099 | lints and layout warnings |

The block CN2200 to CN2299 starts at CN2200, the code that ID2 fixes for `same-module-name`.

### 6.3 Names

1. A name is ASCII: lower-case letters, digits and `-`. It starts with a letter, has at most 32 characters, and is unique in the table. The nine names of rule 2 are the one exception. (CD-diagnostics-9)
2. The names X1 to X6 and W1 to W3 are the names that VAL13 gives; they keep their spelling, with the upper-case letter (`values-and-ownership.md`, CD-ownership-40, CD-ownership-23).
3. A name is stable. A diagnostic keeps its name and its code when its message or its fix changes.
4. The name of a row of SYN14 is its key in `typescript-forms.md`.

### 6.4 The rule for a new code

A new diagnostic gets its code in these steps (CD-diagnostics-8):

1. Choose the range by section 6.1 and the block by section 6.2.
2. Take the code after the highest code of the block. A code that was removed from the table is never given again; section 11.1 lists such codes.
3. Give the row its name (section 6.3), its severity, its step (section 8.1) and its defining section.
4. Write the rule, the template, the notes and the fix in the defining chapter.
5. Add the documentation page and at least one case in `tests/check/` (TOOL5, TEST2). The page is the file `website/errors/<code>.md`, named by the code: `website/errors/CN2003.md`.The site serves it at `https://canoalang.org/errors/CN2003` (TOOL5). A CN0xxx code has neither.
6. Add the row to `CODES` in `canoa_base`, in the order of the codes (`../toolchain/architecture.md`, section 5.6). The test of the table checks that the rows are sorted and unique, and that each code except a CN0xxx code has a page and a case.

A change of the severity of a code is a change of a decision. A diagnostic that is split into two keeps its code for the first part and takes a new code for the second. (CD-diagnostics-8)

### 6.5 The rows of SYN14

`typescript-forms.md` holds the rows of SYN14 and sorts them into lexer rows, parser rows and checker rows (section 2.2 of that chapter). A checker row is either reported by a finder, a rule of the checker with its own name, or it is an own row (section 2.4 of that chapter). The codes follow these rules (`typescript-forms.md`, section 2.9; CD-diagnostics-11):

1. A lexer row and a parser row have one code each in the block CN1501 to CN1799. Their step is `1`.
2. An own checker row has one code in the block CN2701 to CN2999. Its step is the step of `typescript-forms.md`, section 2.4, point 3.
3. A checker row with a finder has no code of its own. Its diagnostic has the code of its finder (section 3, rule 8).
4. The row `ts-record-type` has two shapes. The parser shape `{ [key: K]: V }` has the code of the row. The checker shape `Record<K, V>` has the code of its finder.
5. Every row of SYN14 has the severity `error` (SYN14; G3).
6. The codes CN1501 to CN1545 and CN2701 to CN2707 follow the order of the lists of `typescript-forms.md`, sections 2.2 and 2.4, as they stood before ruling R5-003. A row added after them takes the next free code of its block (section 6.4), wherever the lists put it: `ts-regex` is CN1546, `ts-generic-lambda` is CN1547, and `ts-for-assign` is CN1548. The order of the rows in the lists and in the tables of `typescript-forms.md` does not change a code.

### 6.6 TEST2 marks

A mark of a `check` case names a code or a name of the table: `//~ CN2003`, `//~ unknown-name`, `//~ X1`, `//~ W3` (TEST2; `values-and-ownership.md`, section 8.1). The runner finds the row of a name and compares codes. A code has one name and no alias, so `//~ CN3001` and `//~ X1` mark the same diagnostic, and there is no third spelling. A name is compared byte for byte: `//~ x1` names no row (`../toolchain/testing.md`, section 4.2). (CD-diagnostics-10)

## 7. Diagnostics that this chapter defines

This section is the defining chapter for the diagnostics that no other chapter names, and it gives a template where the defining chapter gives only a sample or a description. The rule of each diagnostic stays where the cited decision or chapter puts it.

### 7.1 `s.split("")`

`s.split("")` with the literal `""` is a compile error that names `s.chars()` (STR3; `numbers-and-text.md`, section 10.4). It is the own checker row `ts-string-split-empty` of SYN14 (CN2707), with the message and the fix of `typescript-forms.md`. It has no other code: one mistake gives one diagnostic. A separator that is empty only at run time is the trap `invalid argument` (ERR2), not a diagnostic. (CD-diagnostics-13)

### 7.2 `always-traps`

**Rule.** A warning of step 3 for an operation that traps on every run that reaches it. It needs no fact. The forms are a closed list (CD-diagnostics-14). In the list, a **literal** is a number literal, with a `-` in front when the literal takes the sign (NUM4; `numbers-and-text.md`, section 2.3); a name of a `const` is not a literal.

| Form | Trap kind (ERR2) |
| --- | --- |
| `a.div(0)`, `a % 0`, `a %= 0`, with the literal `0`, on `int` or a whole-number type | `division by zero` |
| `a ** b` on two `int`, with a literal `b` below 0 | `negative exponent` |
| `char(n)` with a literal `n` that is not a Unicode scalar value | `invalid char` |
| `T(n)` with a whole-number type `T` and a literal `n` outside the range of `T` | `conversion out of range` |
| `process.exit(n)` with a literal `n` outside 0 to 255 | `conversion out of range` |
| `s.repeat(n)` and `Array.filled(n, x)` with a literal `n` below 0 | `invalid argument` |
| `r.step(n)` with a literal `n` below 1 | `invalid argument` |
| `x.toFixed(d)` with a literal `d` outside 0 to 100 | `invalid argument` |
| a top-level `const` or `let` whose initializer has the form of a constant initializer, and whose evaluation at compile time traps (`execution.md`, section 4.1, CD-execution-15) | the kind of that trap |

The primary span is the operation: the operator, the call, or the initializer. A literal operand that is already an error (`literal-out-of-range`) gives no `always-traps` (section 3, rule 1).

**Message.** "This always traps with `<trap>`." `<trap>` is the text of the kind of the trap, the trap line without its prefix `canoa: trap:` and the space after it (`execution.md`, section 1): `division by zero`. For an initializer: "The first use of `<name>` traps with `<trap>`: its initializer traps."

**Fix.** None.

It is a warning, not an error: a program may reach the operation only in a test of the trap, and a constant initializer that traps is legal (CD-execution-15).

```canoa
export fn main() {
  const line = "-".repeat(-1)   // warning CN2131 always-traps
  print(line)
}
```

### 7.3 `property-call`

**Rule.** A call with parentheses of a member that the declaration files mark `@property` (`prelude-and-std.md`, section 2.2, point 2): `xs.length()`, `s.isEmpty()`. Step 3. It takes the place of `not-callable`, which the call of an `int` or a `bool` would give otherwise. The primary span runs from the `(` to its `)`. `<q>` is the receiver. (CD-diagnostics-15)

**Message.** "`<name>` is a property. Write `<q>.<name>` without `()`."

**Fix.** Remove the `(` and the `)` with what stands between them; safe when they hold no argument.

### 7.4 `prelude-only-form`

**Rule.** A form of the prelude dialect in a user file that no user rule covers (`prelude-and-std.md`, section 2.2; CD-prelude-2; `grammar.md`, section 11.3), and a mark with the form of a TypeScript decorator, in any file (`grammar.md`, section 3.9, rule 5, and section 5.3, rule 5). Such a mark has a Word that is not a mark of the prelude dialect, or another shape, such as `@property()`. In a user file, the row `ts-decorator` gives its message (`typescript-forms.md`, section 8). Before `class`, a decorator belongs to the `TsForm` of `ts-class` and gives no diagnostic (`grammar.md`, section 5.3, rule 1). In a declaration file the error is CN0003 (section 7.9). Step 1. The primary span is the mark (from `@` to the end of its argument), the name `construct` of point 4, or the constraint name (`AnyNumber`, `AnyWhole`, `Joinable`) of point 8. (CD-diagnostics-16)

**Message.** "Only the prelude text can use this form." (CD-prelude-2)

**Fix.** None.

### 7.5 `reexport-cycle`

**Rule.** A cycle of re-exports (`../toolchain/architecture.md`, section 8, step 1). Step 2. One error for each cycle, at the re-export of the cycle that comes first in input order: the file that comes first by workspace path, then the first re-export of the cycle in that file (`../toolchain/architecture.md`, section 8, CD-architecture-64). (CD-diagnostics-17)

**Message.** "The re-exports of `<name>` form a cycle: `<module>` -> `<module>` -> `<module>`." The list holds the module path of each file of the cycle, each in a code span and joined by `->` with one space on each side, in the order of the re-exports, from the file of the reported re-export back to that file: "`a` -> `b` -> `a`". `<name>` is the name that the reported re-export names.

**Fix.** None.

### 7.6 `foreign-reexport`

**Rule.** A re-export of a name of a foreign import: `export { z } from "ts:zod"` (`interop.md`, section 5.1, rule 6). Step 1. (CD-diagnostics-18)

**Message.** "A foreign name is not re-exported. Import it in each module that uses it: `import { <name> } from \"<specifier>\"`."

**Fix.** None.

### 7.7 Rows of `interop.md`, section 13 without a name

`interop.md`, section 13 gives these errors as samples with concrete names. This section names them and gives their templates. (CD-diagnostics-19)

| Name | Rule | Template | Fix |
| --- | --- | --- | --- |
| `extern-duplicate-entry` | 3.1, 3.10 | "`extern <kind>` `<name>` has two `<tag>` entries." `<kind>` is `fn` or `type`; the primary span is the second entry. | — |
| `extern-rest-parameter` | 3.8 | "An `extern fn` has no rest parameter; write `<p>: <T>[]`." `<p>` is the name of the parameter and `<T>` its element type. | write the array parameter; not safe, because each call that passes separate arguments must then pass an array |
| `extern-pattern-parameter` | 3.8 | "A parameter of an `extern fn` is a name, not a pattern." For `_`: "A parameter of an `extern fn` is a name, not `_`." | — |
| `extern-in-impl` | 3.8, rule 8 | "An `extern fn` cannot stand in an `impl`. Declare it at the top level, and call it from a function of the `impl`." The primary span is the declaration. | — |
| `extern-file-path` | 3.11, rule 1 | "The path of an `extern fn` starts with `./` or `../` and has no extension: `from \"./file\"`." The primary span is the string. | — |
| `rust-raw-block-condition` | 4.2 | "A Rust raw block cannot stand under a system or `debug` condition; write `#[cfg(...)]` on its items inside the text." | — |
| `foreign-import-form` | 5.1 | the template of the prefix, below | — |
| `foreign-let-assignment` | 6.1 | "`<name>` holds a TypeScript value; give the binding a Canoa type, or assign a TypeScript value." | — |
| `as-operand` | 6.2 | "`as` takes a TypeScript type name. To make a Canoa value, write `const <name>: <T> = ...`." `<T>` is the operand of `as` as written; `<name>` follows section 5.2, rule 5, with the left operand of `as`. | — |
| `foreign-task` | 6.4 | "A `Task` cannot be made from a TypeScript value." | — |
| `foreign-unwrapped-function` | 6.5, rule 6 | "TypeScript code would call a function of type `<F>` here without the conversion of its arguments." A note names the place: "It stands below the top of a value of type `<T>`.", "The conversion to `<T>` passes it to a TypeScript function as it is.", "It is a part of the operand of a spread." or "Its parameter type `<P>` holds a type parameter." After one of the first three notes comes "Give it at the top of a value given to TypeScript code, for example as a field of an object literal in the call." `<F>` is the first such function type in the order of the parts. | — |
| `unknown-condition` | 7.1 | "`<word>` is not a condition name. The names are `ts`, `rust`, `swift`, `kotlin`, `browser`, `node`, `bun`, `deno`, `android`, `jvm`, `ios`, `macos`, `linux`, `windows`, `debug`." | — |
| `branch-signature-mismatch` | 7.3 | "The two declarations of `<name>` in `#if` branches have different signatures." A note names the first part that differs, in the order of CD-types-3: "They differ first in \<part>." | — |
| `attribute-host-form` | 8 | "An attribute needs a generated declaration; `extern fn <name>` uses the host form on target `<target>`." | — |
| `public-pattern-parameter` | 10.1 | "A parameter of a `public` function is a name, not a pattern. Take it by name and destructure it in the body." For `_`: "A parameter of a `public` function is a name, not `_`." | for a record or tuple pattern: take the parameter by name and add `const <pattern> = <name>` as the first statement; not safe. When the written type of the parameter is a name, with or without type arguments, `<name>` is that name with a lower-case first letter (`Size` gives `size`, `Box<int>` gives `box`). Otherwise it is `value`. When that name is a word that `grammar.md`, section 3.4 reserves, or the parameters or the body already use it, the fix adds the smallest number from 2 that is free (`size2`). For `_`: none |
| `boundary-amp-function` | 10.1, rule 12 | "An `&` parameter of function type cannot cross the boundary: `<name>` is `public`. Take the function without `&`, and return the new one." For an `extern fn`, `public` or not, the first sentence ends "`<name>` is an `extern fn`." The primary span is the type of the parameter. | — |
| `boundary-json-constraint` | 10.1, rule 13 | "A `Json` constraint cannot cross the boundary: `<name>` is `public`. Pass the JSON text as a `string`." For an `extern fn`, `public` or not, the first sentence ends "`<name>` is an `extern fn`." The primary span is the constraint `Json`. | — |
| `api-changed` | 10.2 | section 7.11 | — |

The templates of `foreign-import-form` name the forms of the table of `interop.md`, section 5.1 for the prefix of the import (rule 2 there). `<path>` is the text after the prefix, as written; `<names>` is the list of the names that the import binds, or the word `name` when it binds none:

- `ts:`: "A `ts:` import binds names: `import { name } from \"ts:<path>\"`, `import name from \"ts:<path>\"` or `import * as name from \"ts:<path>\"`."
- `swift:`: "A `swift:` import names a module: `import \"swift:<path>\"`." (`interop.md`, section 13)
- `kotlin:`: "A `kotlin:` import names its classes and functions: `import { <names> } from \"kotlin:<path>\"`."
- `rust:`: "A `rust:` import names its items: `import { <names> } from \"rust:<path>\"`."

`branch-signature-mismatch` stands at the name of each declaration of the chain whose signature differs from the first declaration of the name in source order, and a label names that first declaration. `<part>` is one of: the kind, the visibility, the type parameters, the parameters, the result type, the fields, the variants, and for a type that two branches import the declaration. For two imports, or an import and a declaration, the error stands at the import, and at the later one of two. (CD-diagnostics-19)

An attribute before an item outside the places of SYN13 (an `import`, a re-export, an `impl`, a `test`, a raw block, a `#if`, an `extern fn` without a body) or before a statement is the parser error `misplaced-attribute` (`grammar.md`, sections 5.3 and 11.2). `attribute-host-form` is only for an `extern fn` with a body that has no entry for the target of the attribute. So one attribute gives at most one of the two errors (section 3). (CD-diagnostics-33)

### 7.8 Rows of `execution.md`, section 10

`execution.md` gives the message of most rows. This section names each row and gives the templates that the chapter leaves open. (CD-diagnostics-19)

| Name | Section | Template | Fix |
| --- | --- | --- | --- |
| `main-form` | 3.2 | "`main` of the entry module has one of eight forms: `export fn main()`, with `async` or not, with the parameter `args: string[]` or not, and with the result type `int` or none." | — |
| `try-outside-result` | 6.1 | "`try` returns the error from this function, so the function must return `Result`." (CD-execution-30) | — |
| `try-on-optional` | 6.1, 6.3 | "`try` takes a `Result`, and `<expr>` is an optional. Write `<expr> ?? return .Err(...)`." The checks of `execution.md`, section 6.1 stop at the first that fails, so the function returns a `Result` here. | — |
| `try-error-type` | 6.1 | "`try` returns the error from this function, and `<E2>` is not `<E>`. Convert it: `<expr>.mapErr((e) => ...)`." | insert `.mapErr((e) => e)` after the operand, with parentheses by rule 1 of `typescript-forms.md`, section 2.6; not safe (ERR1) |
| `try-generic-error` | 6.1 | "`try` cannot convert `<E2>` to `Error`: the type name of `<E2>` is known only at run time. Make the `Error` before `try`: `<expr>.mapErr((e) => Error(...))`." | insert ``.mapErr((e) => Error(`${e}`))`` after the operand, with parentheses by rule 1 of `typescript-forms.md`, section 2.6; not safe (ERR1) |
| `await-operand` | 7.1 | "`await` waits for an async call or a `Task`." (CD-execution-34) | — |
| `spawn-operand` | 7.3 | "`spawn` starts an async call; `<name>` is not async." (CD-execution-35) | — |
| `test-name` | 8.1 | "A test name is a plain, unique string literal." (CD-execution-44) | — |
| `initializer-spawn` | 4.5 | "A top-level initializer cannot start a task. Start it in `main`." | — |
| `initializer-effect` | 4.5 | "This runs at the first use of `<name>`, not at import; do it in `main`." (VAL8) | — |
| `rust-panic-abort` | 5.10 | "Profile `<profile>` sets `panic = \"abort\"`: a trap in a task or a request handler will stop the process (ERR3)." (CD-execution-29) | — |

`<expr>` in the templates of `try-error-type` and `try-generic-error` is the operand with the parentheses that the fix writes (`(await f())`); the `...` is a hole for the reader, not inserted text.

`rust-panic-abort` is a warning of `canoa check` only, plain and with `--compile`, when the build unit has the target `rust`. After steps 1 to 3, whatever they gave, `canoa_host::read_text` reads the Cargo manifests, and `canoa_project` tests their lines (`execution.md`, section 5.10, rule 3; TOOL4). The Cargo manifest is not a file of the workspace and has no file id (`../toolchain/architecture.md`, section 5.1, rule 4), so the primary span is the key `rust` in `"targets"` of the root `canoa.json`, and a note names the manifest: "Set in `<manifest>`.", with its workspace path. Each profile that sets `panic = "abort"` gives one warning. Its step is `H` (section 8.1). (CD-diagnostics-23)

The row "The module that `"main"` of `canoa.json` names declares no function `main`" is `entry-without-main` (section 7.12).

### 7.9 Internal errors

The three internal codes are fixed by `../toolchain/architecture.md`, section 5.6 (CD-architecture-12). Their templates (CD-diagnostics-20):

| Code | Template | Notes |
| --- | --- | --- |
| CN0001 `internal-panic` | "The compiler failed in step \<step>: \<panic text>" `<step>` is the number of the step of TOOL2 (1 to 7); `<panic text>` is the text of the panic when it is a string, else `no text`. | "This is a bug of Canoa. Report it with the version `<version>` of `canoa`." `<version>` is the version that `canoa --version` prints. |
| CN0002 `internal-target-error` | "The target compiler rejected code that Canoa made: \<native code>: \<native message>" Without a native code, the native code, its colon and its space are left out, as in section 7.10. | first the note that names the tool (section 7.10, rule 3), then the note of CN0001 |
| CN0003 `internal-declaration-file` | "\<old code>: \<old message>" The old code and message are those of the diagnostic of the declaration file, as printed (`../toolchain/architecture.md`, section 16, rule 7): "CN2003: Cannot find `x`." | the note of CN0001 |

CN0002 has two notes: the note "Reported by `<tool>`." of section 7.10, rule 3, and then the bug note. Its primary span is the one of the table of `../toolchain/architecture.md`, section 14.3: the source range of an entry that the compiler made, else the start of the source file of the output file, or of the root `canoa.json` for a project file. Section 5.3 holds for these messages too.

### 7.10 Target text

An error or a warning of a target compiler is a diagnostic of Canoa at a Canoa position (FFI11, TOOL11; `interop.md`, section 12.3). (CD-diagnostics-21)

1. An error of the target compiler is `target-text-error`; a warning is `target-text-warning`. The mapping of `interop.md`, section 12.3 and of `../toolchain/architecture.md`, section 14.3 gives the primary span and the labels. An error in a file that is not generated (a host file, a copied hand-written file) keeps its own file and position (`interop.md`, section 12.3, point 2); its place is `ToolPlace::Native` of `../toolchain/architecture.md`, section 12.7, with the text that the client read.
2. **Message.** "\<native code>: \<native message>", the text of the tool with no code span, for example "TS2345: Argument of type 'string' is not assignable to parameter of type 'number'." When the tool gives no native code (swiftc, kotlinc, a rustc message without a code), the message is the native message alone. Section 5.3 holds for this message. For a host reference the message is the one of `interop.md`, section 12.3, step 4: "The host function `<name>` in `<file>` does not match `extern fn <name>`." or "... does not exist ...", and the text of the target compiler is a note. kotlinc gives no position for a function over the limit of a JVM method, only the name of the method ("Method too large"). The error stands at the function or the binding with this name in the class that kotlinc names, and its message is "This code is too large for Kotlin: a JVM method holds at most 64 KB. Move a part of it into another function." (`../targets/kotlin.md`, section 5.5). It is `target-text-error` also when no Canoa source has the function: a large program is no bug of Canoa.
3. **Notes.** The first note names the tool: "Reported by `tsc`." (or `rustc`, `swiftc`, `kotlinc`). The value has no field for the tool (`../toolchain/architecture.md`, section 5.5), so the note carries it. `target-text-error`, `target-text-warning` and CN0002 have this note first, and `Diagnostic::source` (`../toolchain/architecture.md`, section 5.5) reads the tool from it, and it is the only code that reads a note; every other diagnostic has the source `canoa`. For a host reference the next note is the text of the target compiler. Each child of a rustc message (a `note` or a `help`) is one more note, in order.
4. An error in code that the compiler made is CN0002, not `target-text-error` (TOOL11). A warning of the target compiler is always `target-text-warning`, because CN0002 is an error: in code that the compiler made it stands at the place of the table of `../toolchain/architecture.md`, section 14.3, and it has the bug note of CN0001 as its last note, since made code must compile with no warning (TEST2).
5. **A function that always calls itself.** `fn v(): int { return 1 + v() }` has a meaning, the limit of `execution.md`, section 5.6, so the checker gives no diagnostic for it: `canoa check` is clean. rustc (`unconditional_recursion`) and swiftc ("function call causes an infinite recursion") warn when every path of a function reaches a call of the function itself, and the warning is `target-text-warning` at the Canoa source. tsc and kotlinc report nothing, and rustc and swiftc report nothing for a cycle of two functions (measured with rustc 1.100.1 and swiftc 6.4.2). Known limit of 0.1: so such a program compiles with a warning, against TEST2, and a native project that makes warnings errors does not build it.

### 7.11 The recorded API

Stage A compares the API text of each configured target with `.canoa/api/<target>.txt` by the rules of `interop.md`, section 10.2 (MOD2; `../toolchain/architecture.md`, sections 3.2 and 12.4, point 7). The messages of the first and the last row are those of `interop.md`, section 10.2. This section gives the templates and the spans that that section leaves open. (CD-diagnostics-22)

| Name | Case (`interop.md`, section 10.2) | Template | Span |
| --- | --- | --- | --- |
| `api-changed` | an entry that differs (point 4) | "The native API of `<name>` changed on target `<target>`: it was `<old>` and is now `<new>`." | the name of the `public` declaration |
| `api-changed` | an entry that is new (point 6) | "The native API of `<name>` is new on target `<target>`: `<new>`." | the name of the `public` declaration |
| `api-changed` | an entry that is gone (point 6) | "The native API of `<name>` is gone on target `<target>`: it was `<old>`." | the empty span at offset 0 of the file of the module of the entry, else of the root `canoa.json` |
| `api-file-missing` | the file `.canoa/api/<target>.txt` does not exist (point 7) | "No recorded API for target `<target>`. Run `canoa sync`." | the empty span at offset 0 of the root `canoa.json` |

Rules:

1. `<name>` is the Canoa name of the entry (`Todo.toText` for a function of an `impl`). `<old>` and `<new>` are the text of the entry line after the colon and the space that follow the name (the native text and the marks), in the file and in the new API text. The parts of a line are those of `interop.md`, section 10.2, point 2.
2. Entries match by `interop.md`, section 10.2, point 3.
3. A changed entry that comes from a body (`interop.md`, section 10.2, point 5) adds one sentence to its message. When the new line has no mark `[free]`, the sentence is "The change comes from the body of `<function>`.", where `<function>` is the last function of the call chain, and a note holds that chain as point 5 there writes it. When the new line has the mark `[free]`, the sentence is "The change comes from a body: `<name>` can now be called from any thread.", and there is no chain note.
4. The action of point 8 there is not a text edit, so it is a note (section 4.1, rule 1): each warning of `api-changed`, in each of its three cases, ends with the note "Run `canoa sync` to record the new API."
5. A file is read by `interop.md`, section 10.2, point 1: a file that is not UTF-8, or whose first line is not `canoa-api 1 <target>` with its own target, counts as missing, and a line that is not empty, not a `module` line and not an entry line is skipped.
6. Both codes are warnings. They are not in the editor (`../toolchain/architecture.md`, section 3.4).

**Worked samples.** These are the exact message and note texts, with no client-specific file, range or severity prefix (section 5.3). Each sample starts from a recorded `module counts` with `fn count: export function count(): number` on target `ts`:

| Current source or record change | Message | Notes, in order |
| --- | --- | --- |
| `public fn count(): float { return 1.0 }`, with the recorded head `export function count(): string` | "The native API of `count` changed on target `ts`: it was `export function count(): string` and is now `export function count(): number`." | "Run `canoa sync` to record the new API." |
| `public fn size(): int { return 1 }`, with no old `size` entry | "The native API of `size` is new on target `ts`: `export function size(): number`." | "Run `canoa sync` to record the new API." |
| The old `count` declaration is removed | "The native API of `count` is gone on target `ts`: it was `export function count(): number`." | "Run `canoa sync` to record the new API." |
| `public fn count(): int { return 1 }`, with no `.canoa/api/ts.txt` | "No recorded API for target `ts`. Run `canoa sync`." | none |

For a change from a body on Swift, start with `fn count: nonisolated public func count() -> Int [free]`. The new source `let total = 0; public fn count(): int { return total }` gives this exact message and its two notes:

```text
The native API of `count` changed on target `swift`: it was `nonisolated public func count() -> Int [free]` and is now `@MainActor public func count() -> Int`. The change comes from the body of `count`.
`count` reads the module state `total`.
Run `canoa sync` to record the new API.
```

Removing that read, so the source is `public fn count(): int { return 0 }` and the record holds the `@MainActor` head, gives:

```text
The native API of `count` changed on target `swift`: it was `@MainActor public func count() -> Int` and is now `nonisolated public func count() -> Int [free]`. The change comes from a body: `count` can now be called from any thread.
Run `canoa sync` to record the new API.
```

### 7.12 Project errors

`canoa.json` is JSON with comments, with a schema; an unknown key is an error (PRJ1). `../toolchain/cli-and-projects.md` gives the keys, their values and the schema. This section names the diagnostics of the project model and gives their templates. The project model is made from every `canoa.json` by `Workspace::snapshot`, before step 2 (`../toolchain/architecture.md`, section 12.2, CD-architecture-28); its diagnostics are about those files. (CD-diagnostics-24)

| Name | Rule | Template | Span |
| --- | --- | --- | --- |
| `project-json-syntax` | the text, with its comments blanked, is not JSON (CD-architecture-6); a trailing comma is not JSON (`../toolchain/cli-and-projects.md`, section 5.1) | "`canoa.json` is not JSON: \<reason>." `<reason>` is the text of the `serde_json` error, printed with `Display`, without its end " at line L column C". | the empty span at the start of line L plus C - 1 bytes; `serde_json` counts L and C from 1, and C in bytes; a column 0 is the start of the line |
| `project-comment-unterminated` | a `/*` with no `*/` after it (CD-architecture-6) | "This comment has no `*/`." | the `/*` |
| `project-unknown-key` | a key that the schema does not have at its place (PRJ1, TOOL10) | "`<object>` has no key `<key>`. Its keys are \<keys>." `<object>` is `canoa.json` for the top object, else the path of the object (`targets.rust`); `<keys>` lists its keys in the order of `../toolchain/cli-and-projects.md`, section 5.2, each in a code span. | the key |
| `project-value` | a value of the wrong JSON type, outside its closed list or outside its rule; a second equal key in one object (PRJ1; `../toolchain/cli-and-projects.md`, sections 5.1, 5.4 and 5.6) | "`<key>` takes \<expected>, and \<found> is given." Rule 8 gives the fills. For a second equal key: "`<object>` has the key `<key>` two times." | the value; the second key for a second equal key |
| `project-missing-key` | a required key is absent: `targets`; `platform` of `ts` and of `kotlin`; `module` of `swift`; `package` of `kotlin` (PRJ1; `../toolchain/cli-and-projects.md`, section 5.2) | "`<object>` needs the key `<key>`: \<values>." `<values>` is the type or the closed list of the key. | the key of the object that lacks it; for `targets`, the empty span at offset 0 |
| `main-path-outside` | the path of `"main"` leaves the source folder (PRJ1, MOD3; `execution.md`, section 3.1, rule 1) | "`main` names a file outside the source folder `<src>`." | the value of `"main"` |
| `main-file-missing` | the file that `"main"` names does not exist (`execution.md`, section 3.1, rule 1) | "`main` names `<path>`, and the source folder has no such file." | the value of `"main"` |
| `source-folder-missing` | the source folder of a package does not exist (PRJ1). The project model checks it, not the JSON Schema: the client passes the source folders that `find_sources` did not find, and the model reports the error when no source file of the workspace lies under such a folder (`../toolchain/architecture.md`, section 12.2, `set_missing_folders`; `../toolchain/cli-and-projects.md`, sections 5.10 and 6.5, rule 5) (CD-diagnostics-28) | "The source folder `<path>` does not exist." | the value of `"src"`, else the empty span at offset 0 of the `canoa.json` of the package |
| `entry-without-main` | the module that `"main"` names declares no function `main` (PRJ1, MOD3) | "The entry module `<file>` has no `export fn main()`. Add one, or remove `\"main\"` from `canoa.json` to build a library." (`execution.md`, section 3.1) | the value of `"main"`; a label at offset 0 of the module |
| `dependency-not-found` | a path of `"dependencies"` names a folder with no `canoa.json` (PRJ4) | "The dependency `<key>` names `<path>`, which holds no `canoa.json`." | the value |
| `dependency-cycle` | the dependencies form a cycle (PRJ4); one error for each cycle, by the search of `../toolchain/cli-and-projects.md`, section 6.4 | "The dependencies form a cycle: `<a>` -> `<b>` -> `<a>`." The list holds the package names of the cycle from the root side, as section 7.5 writes a list of modules. | the entry of the root package that starts the cycle, else the empty span at offset 0 of the root `canoa.json` |
| `dependency-without-name` | a package that is a dependency has no `"name"` (PRJ1, PRJ4) | "The package at `<path>` is a dependency, so its `canoa.json` needs `\"name\"`." | the value of the dependency entry |
| `dependency-name-mismatch` | the key of a dependency entry differs from the `"name"` of that package (CD-diagnostics-25) | "The dependency `<key>` names the package `<name>`. Write `\"<name>\": \"<path>\"`." | the key; the fix renames the key to `<name>` and is not safe (rule 3) |
| `package-name-collision` | two packages of one build unit have one `"name"`, or two names that are equal after `-` becomes `_` (PRJ4, MOD5); a top-level module or folder of a source folder has the name of a package that its package depends on, directly or through other packages, when `-` becomes `_` in both names (MOD5; CD-diagnostics-27; `../toolchain/cli-and-projects.md`, sections 6.2 and 6.3, rule 4) | "Two packages have the name `<name>`: `<path>` and `<path>`." For a module or a folder: "The package `<name>` and the module path `<path>` of this package are one module path." | the second dependency entry in the order of the workspace paths; for a module or a folder, the entry of the package's own `canoa.json` through which it reaches that package, the first in the order of its keys, with a label at offset 0 of the first module, in path order, whose first path part is that name |
| `dependency-target-missing` | a package of the build unit does not list a target of the root package (PRJ4) (CD-diagnostics-26) | "`<name>` does not list the target `<target>`, which the root package `<root>` builds." | the first entry that names the package in the load order of `../toolchain/cli-and-projects.md`, section 6.2 |
| `target-not-checked` | `canoa check --compile` could not check a configured target (FFI11; `interop.md`, section 12.1, rule 2) | "Target `<target>` was not checked: \<reason>." `<reason>` is one of the reasons of `interop.md`, section 12.1, rule 2. | the key of the target in `"targets"` |
| `typescript-not-checked` | plain `canoa check` could not run the project's `tsc`; it found no `tsconfig.json` that the check can extend; `tsc` gave an error that names no file; or `tsc` ended with an error status and printed no error line (FFI11; `interop.md`, section 12.2, rule 3) | "TypeScript target code was not checked: \<reason>." with the reasons of `interop.md`, section 12.2, rule 3 | the key `ts` in `"targets"` |
| `typescript-version-unsupported` | the project's `typescript` is outside the table of supported versions of TOOL9 (`interop.md`, section 12.1, rule 1) | "`typescript` `<version>` is not in the table of supported versions: \<versions>." `<versions>` lists the versions of the table of TOOL9, each in a code span (section 5.2, rules 7 and 8). | the key `ts` in `"targets"` |

Rules:

1. `typescript-not-checked` and `typescript-version-unsupported` are warnings. TOOL5 has no severity "note", and FFI11 calls the first one a warning. Plain `canoa check` does not exit with 2 for it (`interop.md`, section 12.2, rule 3). Under `--compile` the same cause is `target-not-checked`, an error with the exit code 2. (CD-diagnostics-29)
2. Every row of this section except the last three has the step `P` (section 8.1, CD-diagnostics-35). That holds for `entry-without-main` too: a `SigPlace` of step 2 cannot name a place in `canoa.json` (`../toolchain/architecture.md`, section 8), so `Workspace::snapshot` finds it from the summary of the entry module, which lists every top-level declaration (`../toolchain/architecture.md`, section 7.3). The check runs with `main-file-missing` in every new snapshot, before step 2 (`../toolchain/architecture.md`, section 12.2, the checks of the key `"main"`). Neither check runs when point 2 of `Workspace::snapshot` reported an error at the value of `"main"` (`project-value`, `project-path`, `main-path-outside`), or `source-folder-missing` for the root package. A module whose step 1 gave an error gets no `entry-without-main` (section 3): a syntax error can hide `main`, and `top-level-statement` is the same mistake.
3. A dependency key names the package: `import { Todo } from "shared/todo"` uses the key, and the key is the `"name"` of the package (PRJ1, PRJ4). So a key that differs from the name is an error, and the fix writes the name. The fix is not safe: an import that uses the old key no longer resolves, and the mistake can also be the `"name"` of the package (section 4.1, points 5.3 and 5.6). (CD-diagnostics-25)
4. A dependency is compiled into the build unit of each package that uses it, for the targets of the root package (PRJ4). So each package of the build unit lists every target of the root package. A package that lacks one gets one `dependency-target-missing` for each missing target, at the first entry that names it in the load order of `../toolchain/cli-and-projects.md`, section 6.2. A package that two packages list still gives one diagnostic for each missing target (TOOL5). (CD-diagnostics-26)
5. The packages of one build unit share one name space (PRJ4). So two packages with one name, or with two names that are equal after `-` becomes `_`, are an error. A top-level module or folder whose name equals the name of a package that its package depends on, directly or not, when `-` becomes `_` in both names, is the same error (MOD5). (CD-diagnostics-27)
6. A failure of the machine (a file that cannot be read, a process that cannot start) is a `HostError`, not a diagnostic (`../toolchain/architecture.md`, section 13, CD-architecture-36). A source file that is not UTF-8 is the exception: it is `invalid-utf8`.
7. `../toolchain/cli-and-projects.md`, sections 5.6 and 14.1 define three more project diagnostics with their cases, templates and spans: `project-path` (step `P`), `two-output-roots` and `native-dependency-missing` (step `H`; TGT6). Their codes are in section 8.7.
8. **The fills of `project-value`.** `<key>` is the key as written. By case (`../toolchain/cli-and-projects.md`, sections 5.2 and 5.4):
   - a value of the wrong JSON type: `<expected>` is the cell "Type" of the key with "a" or "an" before it ("a string", "a path string", "an object of string"), or the form of the next case when that cell is a closed list; `<found>` is "a string", "a number", "a boolean", "an object", "an array" or "`null`";
   - a value outside a closed list: `<expected>` is "one of" and the values of the list, each in a code span and joined as section 5.2, rule 7 says ("one of `browser`, `node`, `bun`, `deno`"), and `<found>` is the value in a code span;
   - an empty `targets`: `<expected>` is "at least one target", and `<found>` is "`{}`";
   - a value of the right JSON type that breaks the rule of its key: `<expected>` is "a package name" for `name`, "a Swift identifier" for `module`, "a Kotlin package name" for `package`, and "a file name that ends in `.cn` or `.canoa`" for `main`, and `<found>` is the value in a code span. One note gives the rule: "A package name matches `[A-Za-z_][A-Za-z0-9_-]*`, has at most 64 characters, and is not a reserved name or prefix.", "A Swift identifier matches `[A-Za-z_][A-Za-z0-9_]*`.", "A Kotlin package name is parts that match `[A-Za-z_][A-Za-z0-9_]*`, joined by `.`; no part is a hard keyword of Kotlin, and the first part is not `java` or `kotlin`." There is no note for `main`.
9. When the source folder of a package is missing, `source-folder-missing` is the one diagnostic of that mistake: the model gives no `main-file-missing` and no `entry-without-main` for that package (TOOL5).

**Worked samples.** Each source below is a `canoa.json` fragment; other required keys have valid values. Paths in messages are workspace paths. The last column is the exact rendered message (section 5.3), without the client-specific prefix. The samples of JSON syntax assume that the parser supplies the reason `trailing comma`; a different parser reason is printed as given by the rule above.

| Diagnostic | Source and setup | Message |
| --- | --- | --- |
| `project-json-syntax` | `{"targets": {"rust": {}},}` | "`canoa.json` is not JSON: trailing comma." |
| `project-comment-unterminated` | `/* unfinished` | "This comment has no `*/`." |
| `project-unknown-key` | `"targets": {"rust": {"speed": true}}` | "`targets.rust` has no key `speed`. Its keys are `out`." |
| `project-value`, wrong type | `"src": 3` | "`src` takes a path string, and a number is given." |
| `project-value`, closed list | `"targets": {"ts": {"platform": "web"}}` | "`platform` takes one of `browser`, `node`, `bun`, `deno`, and `web` is given." |
| `project-value`, empty targets | `"targets": {}` | "`targets` takes at least one target, and `{}` is given." |
| `project-value`, invalid name | `"name": "bad.name"` | "`name` takes a package name, and `bad.name` is given." The note is "A package name matches `[A-Za-z_][A-Za-z0-9_-]*`, has at most 64 characters, and is not a reserved name or prefix." |
| `project-value`, repeated key | `"src": "src", "src": "lib"` | "`canoa.json` has the key `src` two times." |
| `project-missing-key` | `"targets": {"ts": {}}` | "`targets.ts` needs the key `platform`: one of `browser`, `node`, `bun`, `deno`." |
| `main-path-outside` | `"src": "src", "main": "../main.cn"` | "`main` names a file outside the source folder `src`." |
| `main-file-missing` | `"main": "main.cn"`, with `src/` present and no `src/main.cn` | "`main` names `src/main.cn`, and the source folder has no such file." |
| `source-folder-missing` | `"src": "missing"`, with no such folder | "The source folder `missing` does not exist." |
| `entry-without-main` | `"main": "main.cn"`, with `src/main.cn` holding `export fn helper() {}` | "The entry module `src/main.cn` has no `export fn main()`. Add one, or remove `\"main\"` from `canoa.json` to build a library." |
| `dependency-not-found` | `"dependencies": {"shared": "../shared"}`, with no `../shared/canoa.json` | "The dependency `shared` names `../shared`, which holds no `canoa.json`." |
| `dependency-cycle` | Package `a` depends on `b`, which depends on `a` | "The dependencies form a cycle: `a` -> `b` -> `a`." |
| `dependency-without-name` | `"dependencies": {"shared": "../shared"}`, and that manifest has no `name` | "The package at `../shared` is a dependency, so its `canoa.json` needs `\"name\"`." |
| `dependency-name-mismatch` | `"dependencies": {"common": "../shared"}`, whose `name` is `shared` | "The dependency `common` names the package `shared`. Write `\"shared\": \"../shared\"`." |
| `package-name-collision`, packages | The packages at `../a` and `../b` both have `"name": "shared"` | "Two packages have the name `shared`: `../a` and `../b`." |
| `package-name-collision`, module path | `"dependencies": {"shared": "../shared"}`, with a module `src/shared.cn` | "The package `shared` and the module path `shared` of this package are one module path." |
| `dependency-target-missing` | Root `app` targets `rust`; dependency `shared` targets only `ts` | "`shared` does not list the target `rust`, which the root package `app` builds." |
| `target-not-checked` | `"targets": {"rust": {}}`, with `cargo` absent from `PATH`, under `--compile` | "Target `rust` was not checked: `cargo` is not on `PATH`." |
| `typescript-not-checked` | `"targets": {"ts": {"platform": "node"}}`, with no `typescript` package | "TypeScript target code was not checked: the project has no `typescript` package." |
| `typescript-version-unsupported` | Project version `8.0.0`, with the supported table `6.0`, `7.0`, `7.1` | "`typescript` `8.0.0` is not in the table of supported versions: `6.0`, `7.0`, `7.1`." |

## 8. The code table

### 8.1 The columns

Each row has the code, the name, the severity, the step and the defining section (R1-067).

**Severity:** `error`, `warning` or `hint`.

**Step** names the producer of the diagnostic (TOOL2; `../toolchain/architecture.md`, sections 3.2 to 3.4):

| Step | Producer | Tier in the editor (TOOL7) |
| --- | --- | --- |
| `1` | step 1: the lexer, the parser, or `lower_hir` | 1 |
| `2` | step 2: the signatures (`Signatures::errors`) | 1 |
| `3` | step 3: the check | 1 |
| `2, 3` | step 2 in a signature, step 3 in a body; one code | 1 |
| `4+` | `fact_warnings`, after step 4 | 2 |
| `5` | step 5: lowering and the ownership pass | 2 |
| `A` | stage A: the API comparison of `canoa check` | not in the editor |
| `B` | stage B: the TypeScript check of `canoa check`, `canoa watch` and the language server on save | 2 |
| `C` | `canoa check --compile` | not in the editor |
| `H` | a check that a client makes with the host layer, outside the steps, because it reads a file that the workspace does not hold: the Cargo profiles of `rust-panic-abort` in `canoa check`, the native manifest of `native-dependency-missing` in `canoa check` and `canoa build` (`../toolchain/cli-and-projects.md`, section 14.1), the manifest of an output folder, and the other manifests below the source root of its native module, for `two-output-roots` when a command writes (`../toolchain/cli-and-projects.md`, section 8.5, rule 2) | not in the editor |
| `P` | the project model, made by `Workspace::snapshot` before step 2 | 1 |
| `any` | any step | the tier of that step |

Step `P` covers the checks of the `canoa.json` files, their paths, the source folders, the dependencies, and the entry module: `main-file-missing` and `entry-without-main` read the slots and the summary of the file that `main` names, in point 3.1 of `Workspace::snapshot`, which runs again when a summary or the set of files changes (`../toolchain/architecture.md`, sections 7.3 and 12.2). Its diagnostics are about `canoa.json` files, and `Snapshot::build` returns them with `Files::All` (`../toolchain/architecture.md`, section 12.4, point 3). (CD-diagnostics-35)

A diagnostic of `P` comes with tier 1 on the `canoa.json` file, because the project model is made before every request (`../toolchain/architecture.md`, section 12.2). A diagnostic of `H` has its primary span in the root `canoa.json`, because the file that it reads has no file id. (CD-diagnostics-32)

**Defined in** names the defining chapter and section: "grammar 2.1" is `grammar.md`, section 2.1; "types" is `types-and-checking.md`; "values" is `values-and-ownership.md`; "numbers" is `numbers-and-text.md`; "execution", "interop" and "prelude" are `execution.md`, `interop.md` and `prelude-and-std.md`; "typescript-forms" is `typescript-forms.md`; "architecture" and "cli-and-projects" are `../toolchain/architecture.md` and `../toolchain/cli-and-projects.md`; "rust", "swift" and "kotlin" are `../targets/rust.md`, `../targets/swift.md` and `../targets/kotlin.md`; "here" is this chapter. The message and the fix of a row are in that section.

### 8.2 CN0xxx: internal

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN0001 | `internal-panic` | error | any | architecture 5.6, 16; here 7.9 |
| CN0002 | `internal-target-error` | error | B, C | architecture 5.6, 14.3; interop 12.3; here 7.9 |
| CN0003 | `internal-declaration-file` | error | 1, 2, 3 of a declaration file | architecture 5.6, 16; prelude 2.1; here 7.9 |

### 8.3 CN1xxx: syntax

The errors of the lexer (`grammar.md`, section 11.1):

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN1001 | `invalid-utf8` | error | 1 | grammar 2.1 |
| CN1002 | `lone-cr` | error | 1 | grammar 2.2 |
| CN1003 | `control-character` | error | 1 | grammar 2.3 |
| CN1004 | `direction-control` | error | 1 | grammar 2.3 |
| CN1005 | `invalid-character` | error | 1 | grammar 2.3 |
| CN1006 | `unterminated-comment` | error | 1 | grammar 2.4 |
| CN1007 | `non-ascii-identifier` | error | 1 | grammar 3.3 |
| CN1008 | `number-suffix` | error | 1 | grammar 3.5 |
| CN1009 | `number-prefix` | error | 1 | grammar 3.5 |
| CN1010 | `number-separator` | error | 1 | grammar 3.5 |
| CN1011 | `number-digits` | error | 1 | grammar 3.5 |
| CN1012 | `number-leading-zero` | error | 1 | grammar 3.5 |
| CN1013 | `octal-escape` | error | 1 | grammar 3.6 |
| CN1014 | `bad-escape` | error | 1 | grammar 3.6 |
| CN1015 | `surrogate-escape` | error | 1 | grammar 3.6 |
| CN1016 | `unterminated-string` | error | 1 | grammar 3.6 |
| CN1017 | `string-prefix` | error | 1 | grammar 3.6 |
| CN1018 | `unterminated-template` | error | 1 | grammar 3.7 |
| CN1019 | `unterminated-raw-text` | error | 1 | grammar 3.8; interop 4.1 |
| CN1020 | `raw-tag-space` | error | 1 | grammar 3.8; interop 3.1, 4.1 |
| CN1021 | `unterminated-attribute` | error | 1 | grammar 3.9 |
| CN1022 | `unknown-directive` | error | 1 | grammar 3.10 |

The errors of the parser (`grammar.md`, section 11.2):

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN1101 | `reserved-later` | error | 1 | grammar 3.4 |
| CN1102 | `typescript-word` | error | 1 | grammar 3.4 |
| CN1103 | `number-leading-dot` | error | 1 | grammar 3.5 |
| CN1104 | `empty-hole` | error | 1 | grammar 3.7 |
| CN1105 | `raw-text-place` | error | 1 | grammar 3.8; interop 4.1 |
| CN1106 | `attribute-space` | error | 1 | grammar 3.9 |
| CN1107 | `two-dot-range` | error | 1 | grammar 3.10 |
| CN1108 | `amp-place` | error | 1 | grammar 3.11 |
| CN1109 | `statement-end` | error | 1 | grammar 4.2 |
| CN1110 | `expected-token` | error | 1 | grammar 9.2 |
| CN1111 | `expected-expression` | error | 1 | grammar 9.2 |
| CN1112 | `expected-type` | error | 1 | grammar 9.2 |
| CN1113 | `expected-pattern` | error | 1 | grammar 5.6, 9.2 |
| CN1114 | `misplaced-attribute` | error | 1 | grammar 5.3; interop 8 |
| CN1115 | `misplaced-directive` | error | 1 | grammar 5.3 |
| CN1116 | `else-if-directive` | error | 1 | grammar 5.3; interop 7.1 |
| CN1117 | `condition-token` | error | 1 | grammar 5.3 |
| CN1118 | `modifier-order` | error | 1 | grammar 5.4 |
| CN1119 | `extern-body` | error | 1 | grammar 5.4 |
| CN1120 | `fn-expression-body` | error | 1 | grammar 5.4 |
| CN1121 | `where-clause` | error | 1 | grammar 5.4 |
| CN1122 | `self-type` | error | 1 | grammar 5.4 |
| CN1123 | `impl-for` | error | 1 | grammar 5.4 |
| CN1124 | `type-without-eq` | error | 1 | grammar 5.4, 9.4 |
| CN1125 | `extern-type-body` | error | 1 | grammar 5.4 |
| CN1126 | `reexport-rename` | error | 1 | grammar 5.4 |
| CN1127 | `function-type-parameter` | error | 1 | grammar 5.5 |
| CN1128 | `literal-type` | error | 1 | grammar 5.5 |
| CN1129 | `field-separator` | error | 1 | grammar 5.5 |
| CN1130 | `underscore-place` | error | 1 | grammar 3.4, 5.7 |
| CN1131 | `misplaced-declaration` | error | 1 | grammar 5.7 |
| CN1132 | `for-where` | error | 1 | grammar 5.7 |
| CN1133 | `paren-list` | error | 1 | grammar 5.8 |
| CN1134 | `quoted-field` | error | 1, 3 | grammar 5.8; types 5.5 |
| CN1135 | `computed-field` | error | 1 | grammar 5.8 |
| CN1136 | `lambda-place` | error | 1 | grammar 5.8 |
| CN1137 | `exit-place` | error | 1 | grammar 5.8 |
| CN1138 | `mixed-coalesce` | error | 1 | grammar 5.8 |
| CN1139 | `loop-statement` | error | 1 | grammar 9.4 |
| CN1140 | `nesting-too-deep` | error | 1 | grammar 9.5 |
| CN1141 | `for-binding` | error | 1 | grammar 5.7 |
| CN1142 | `extern-file-place` | error | 1 | grammar 5.4 (CD-grammar-54) |

The errors of the HIR of step 1:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN1201 | `missing-body` | error | 1 | grammar 5.4, 11.3 |
| CN1202 | `prelude-only-form` | error | 1 | prelude 2.2 (CD-prelude-2); here 7.4 |

The lexer rows and the parser rows of SYN14 (section 6.5). The six rows of `grammar.md`, section 11.4 have their message and fix in that section; every other row has them in `typescript-forms.md`:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN1501 | `ts-single-quote` | error | 1 | typescript-forms; grammar 3.6 (CD-grammar-9) |
| CN1502 | `ts-function` | error | 1 | typescript-forms; grammar 9.4 |
| CN1503 | `ts-function-value` | error | 1 | typescript-forms; grammar 9.4 |
| CN1504 | `ts-var` | error | 1 | typescript-forms; grammar 9.4 |
| CN1505 | `ts-multi-binding` | error | 1 | typescript-forms; grammar 9.4 |
| CN1506 | `ts-class` | error | 1 | typescript-forms; grammar 9.4 |
| CN1507 | `ts-interface` | error | 1 | typescript-forms; grammar 9.4 |
| CN1508 | `ts-modifier` | error | 1 | typescript-forms; grammar 9.4 |
| CN1509 | `ts-export-default` | error | 1 | typescript-forms; grammar 9.4 |
| CN1510 | `ts-import-type` | error | 1 | typescript-forms; grammar 9.4 |
| CN1511 | `ts-type-template` | error | 1 | typescript-forms; grammar 9.4 |
| CN1512 | `ts-record-type` | error | 1 | typescript-forms; grammar 9.4 |
| CN1513 | `ts-intersection` | error | 1 | typescript-forms; grammar 9.4 |
| CN1514 | `ts-type-param-default` | error | 1 | typescript-forms; grammar 9.4 |
| CN1515 | `ts-pattern-default` | error | 1 | typescript-forms; grammar 9.4 |
| CN1516 | `ts-pattern-rest` | error | 1 | typescript-forms; grammar 9.4 |
| CN1517 | `ts-no-parens` | error | 1 | typescript-forms; grammar 9.4 |
| CN1518 | `ts-no-braces` | error | 1 | typescript-forms; grammar 9.4 |
| CN1519 | `ts-for-c` | error | 1 | typescript-forms; grammar 9.4 |
| CN1520 | `ts-for-in` | error | 1 | typescript-forms; grammar 9.4 |
| CN1521 | `ts-for-await` | error | 1 | typescript-forms; grammar 9.4 |
| CN1522 | `ts-do-while` | error | 1 | typescript-forms; grammar 9.4 |
| CN1523 | `ts-switch` | error | 1 | typescript-forms; grammar 9.4 |
| CN1524 | `ts-throw` | error | 1 | typescript-forms; grammar 9.4 |
| CN1525 | `ts-try-catch` | error | 1 | typescript-forms; grammar 9.4 |
| CN1526 | `ts-finally` | error | 1 | typescript-forms; grammar 9.4 |
| CN1527 | `ts-bare-block` | error | 1 | grammar 9.4, 5.7, 11.4; typescript-forms |
| CN1528 | `ts-pre-increment` | error | 1 | typescript-forms; grammar 9.4 |
| CN1529 | `ts-assign-value` | error | 1 | typescript-forms; grammar 9.4 |
| CN1530 | `ts-compound-assign` | error | 1 | grammar 9.4, 5.7, 11.4; typescript-forms |
| CN1531 | `ts-strict-equal` | error | 1 | typescript-forms; grammar 9.4 |
| CN1532 | `ts-typeof` | error | 1 | typescript-forms; grammar 9.4 |
| CN1533 | `ts-instanceof` | error | 1 | typescript-forms; grammar 9.4 |
| CN1534 | `ts-in` | error | 1 | typescript-forms; grammar 9.4 |
| CN1535 | `ts-delete` | error | 1 | typescript-forms; grammar 9.4 |
| CN1536 | `ts-as` | error | 1 | typescript-forms; grammar 9.4 |
| CN1537 | `ts-unary-power` | error | 1 | typescript-forms; grammar 9.4 |
| CN1538 | `ts-unary-plus` | error | 1 | grammar 9.4, 3.11, 11.4; typescript-forms |
| CN1539 | `ts-lambda-parens` | error | 1 | typescript-forms; grammar 9.4 |
| CN1540 | `ts-lambda-record` | error | 1 | typescript-forms; grammar 9.4 |
| CN1541 | `lambda-parameter` | error | 1 | grammar 9.4, 5.8, 11.4; typescript-forms |
| CN1542 | `lambda-result-type` | error | 1 | grammar 9.4, 5.8, 11.4; typescript-forms |
| CN1543 | `ts-tagged-template` | error | 1 | grammar 9.4, 3.8, 11.4; typescript-forms |
| CN1544 | `ts-ternary-dot` | error | 1 | typescript-forms; grammar 9.4 |
| CN1545 | `ts-arm-comma` | error | 1 | typescript-forms; grammar 9.4 |
| CN1546 | `ts-regex` | error | 1 | typescript-forms; grammar 3.10 |
| CN1547 | `ts-generic-lambda` | error | 1 | typescript-forms; grammar 9.4 |
| CN1548 | `ts-for-assign` | error | 1 | typescript-forms; grammar 9.4 |

### 8.4 CN2xxx: names and types

Names, scopes, members, variants and labels:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2001 | `duplicate-name` | error | 2, 3 | types 2.4, 3.1, 3.3, 3.5, 3.10, 11.2; interop 7.3 |
| CN2002 | `type-as-value` | error | 3 | types 3.2 |
| CN2003 | `unknown-name` | error | 3 | types 3.2 |
| CN2004 | `unknown-type` | error | 2, 3 | types 3.2 |
| CN2005 | `use-before-declaration` | error | 3 | types 3.4 |
| CN2006 | `duplicate-member` | error | 2 | types 3.7, 4.4, 4.5, 12.3; interop 7.3 |
| CN2007 | `unknown-member` | error | 3 | types 3.7 |
| CN2008 | `method-without-call` | error | 3 | types 3.7 |
| CN2009 | `static-called-as-method` | error | 3 | types 3.7 |
| CN2010 | `function-called-as-method` | error | 3 | types 3.7 |
| CN2011 | `unknown-variant` | error | 3 | types 3.8 |
| CN2012 | `variant-no-type` | error | 3 | types 3.8, 5.3 |
| CN2013 | `literal-for-enum` | error | 3 | types 3.8 |
| CN2014 | `reserved-prefix` | error | 2, 3 | types 3.9 (ID3, MOD5) |
| CN2015 | `this-keyword` | error | 3 | types 3.9, 12.3 |
| CN2016 | `label-not-on-loop` | error | 3 | types 3.10 |
| CN2017 | `unknown-label` | error | 3 | types 3.10 |
| CN2018 | `break-outside-loop` | error | 3 | types 3.10 |

Types, literals, implicit conversions, numbers and strings:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2101 | `missing-type-arguments` | error | 2, 3 | types 4.2 |
| CN2102 | `type-argument-count` | error | 2, 3 | types 4.2, 6.4 |
| CN2103 | `nested-optional` | error | 2, 3 | types 4.2, 4.4, 4.6 |
| CN2104 | `tuple-size` | error | 2, 3 | types 4.2, 6.7 |
| CN2105 | `function-type-names` | error | 2, 3 | types 4.2 |
| CN2106 | `field-order` | error | 3 | types 4.3 |
| CN2107 | `inline-to-named` | error | 3 | types 4.3 |
| CN2108 | `raw-value-enum` | error | 2 | types 4.5 |
| CN2109 | `payload-field-kind` | error | 2 | types 4.5; prelude 17.3 |
| CN2110 | `variant-args` | error | 3 | types 4.5, 9.1 |
| CN2111 | `optional-type-argument` | error | 2, 3 | types 4.6, 10.4 |
| CN2112 | `optional-of-type-parameter` | error | 3 | types 4.6, 5.3, 6.6, 7.4, 9.1, 10.4; prelude 8.2 |
| CN2113 | `map-index` | error | 3 | types 4.7, 6.6 |
| CN2114 | `tuple-index` | error | 3 | types 4.7, 6.6 |
| CN2115 | `empty-array-no-type` | error | 3 | types 4.7, 5.2 |
| CN2116 | `amp-function-value` | error | 3 | types 4.8 |
| CN2117 | `async-mismatch` | error | 3 | types 4.8, 6.5 |
| CN2118 | `alias-cycle` | error | 2 | types 4.9 (MOD8) |
| CN2119 | `union-type` | error | 2, 3 | types 4.9 |
| CN2120 | `void-value` | error | 2, 3 | types 4.11, 6.8, 9.1 |
| CN2121 | `type-mismatch` | error | 3 | types 1.2, 5.1, 6.6 |
| CN2122 | `division-gives-float` | error | 3 | types 5.1, 7.4; numbers 3.2 |
| CN2123 | `start-as-float` | error | 3 | types 5.1, 7.4; numbers 3.2 |
| CN2124 | `fixed-width-mismatch` | error | 3 | types 5.1, 6.6; numbers 4.4 |
| CN2125 | `char-string` | error | 3 | types 5.1, 6.6 |
| CN2126 | `literal-out-of-range` | error | 3 | types 5.2; numbers 2.2, 2.3 |
| CN2127 | `not-display` | error | 3 | types 5.2, 10.3 |
| CN2128 | `null-no-type` | error | 3 | types 5.2, 5.3 |
| CN2129 | `array-for-collection` | error | 3 | types 5.2, 6.7 |
| CN2130 | `branch-types` | error | 3 | types 4.10, 5.3; interop 6.2, 6.6 |
| CN2131 | `always-traps` | warning | 3 | here 7.2 |
| CN2132 | `growing-type-arguments` | error | 2, 3 | types 4.4, 10.1 (CD-types-80) |
| CN2133 | `inline-record-default` | error | 1 | types 4.4 (CD-types-22) |
| CN2134 | `from-variant` | error | 2 | types 5.4, 5.5 (CD-types-87) |
| CN2135 | `variant-ambiguous` | error | 3 | types 5.4 (CD-types-87) |

Modules, files, imports, exports, visibility and the entry module:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2200 | `same-module-name` | error | 2 | types 3.5 (ID2); execution 3.1 |
| CN2201 | `module-not-found` | error | 2 | types 3.5 |
| CN2202 | `import-leaves-source` | error | 2 | types 3.5 |
| CN2203 | `name-not-exported` | error | 2 | types 3.5 |
| CN2204 | `std-named-import` | error | 2 | types 3.5; prelude 2.4 |
| CN2205 | `bad-module-name` | error | 2 | types 3.9 |
| CN2206 | `reexport-cycle` | error | 2 | architecture 8; here 7.5 |
| CN2207 | `private-type-in-export` | error | 2 | types 3.6 |
| CN2208 | `visibility-in-impl` | error | 2 | types 3.6 |
| CN2209 | `export-needs-type` | error | 2 | types 12.6 |
| CN2210 | `exported-lambda` | error | 1 | types 11.2, 12.6 |
| CN2211 | `top-level-statement` | error | 1 | types 12.1; execution 3.1 |
| CN2212 | `main-form` | error | 2 | execution 3.2; here 7.8 |

Inference, calls, lambdas, operators, conditions, records, arrays, bindings and places:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2301 | `not-callable` | error | 3 | types 6.4 |
| CN2302 | `spread-argument` | error | 3 | types 6.4 |
| CN2303 | `argument-count` | error | 3 | types 6.4; prelude 3.1 |
| CN2304 | `amp-missing` | error | 3 | types 6.4 |
| CN2305 | `amp-not-expected` | error | 3 | types 6.4 |
| CN2306 | `conflicting-type-arguments` | error | 3 | types 6.4; prelude 4.5 |
| CN2307 | `cannot-infer-lambda-parameter` | error | 3 | types 6.4 |
| CN2308 | `cannot-infer` | error | 3 | types 6.4; prelude 17.1 |
| CN2309 | `lambda-parameter-count` | error | 3 | types 6.5 |
| CN2310 | `lambda-parameter-type` | error | 3 | types 5.3, 6.5 |
| CN2311 | `generic-value-no-type` | error | 3 | types 6.9, 10.6 |
| CN2312 | `inference-cycle` | error | 3 | types 6.9, 12.6 |
| CN2313 | `whole-division` | error | 3 | types 6.6, 7.4 |
| CN2314 | `fixed-width-power` | error | 3 | types 6.6 |
| CN2315 | `string-plus` | error | 3 | types 6.6 |
| CN2316 | `optional-operand` | error | 3 | types 6.6, 8.8 |
| CN2317 | `operator-types` | error | 3 | types 6.6 |
| CN2318 | `bit-operator-types` | error | 3 | types 6.6, 7.4 |
| CN2319 | `unsigned-shift` | error | 3 | types 6.6 |
| CN2320 | `optional-compare` | error | 3 | types 6.6, 8.8 |
| CN2321 | `not-comparable` | error | 3 | types 6.6, 10.3 |
| CN2322 | `chained-comparison` | error | 3 | types 6.6 |
| CN2323 | `not-equatable` | error | 3 | types 6.6, 10.3 |
| CN2324 | `never-null` | error | 3 | types 6.6, 7.4 |
| CN2325 | `not-bool` | error | 3 | types 6.6, 11.7 (SYN17) |
| CN2326 | `assign-through-optional-chain` | error | 3 | types 6.6, 7.2 |
| CN2327 | `string-index` | error | 3 | types 6.6; numbers 9.2 (STR2) |
| CN2328 | `not-indexable` | error | 3 | types 6.6 |
| CN2329 | `is-payload-pattern` | error | 3 | types 6.6 |
| CN2330 | `unknown-field` | error | 3 | types 6.7, 9.1 |
| CN2331 | `duplicate-field` | error | 3 | types 6.7 |
| CN2332 | `spread-not-record` | error | 3 | types 6.7 |
| CN2333 | `field-overwritten` | error | 3 | types 6.7 |
| CN2334 | `missing-field` | error | 3 | types 6.7 |
| CN2335 | `record-no-type` | error | 3 | types 6.7 |
| CN2336 | `mixed-array` | error | 3 | types 6.7 |
| CN2337 | `array-is-tuple` | error | 3 | types 6.7 |
| CN2338 | `binding-without-value` | error | 3 | types 6.8; grammar 5.4 |
| CN2339 | `for-let` | error | 3 | types 6.8 |
| CN2340 | `not-iterable` | error | 3 | types 6.8 |
| CN2341 | `local-fn` | error | 3 | types 6.8 (SYN19) |
| CN2342 | `not-a-place` | error | 3 | types 7.2 |
| CN2343 | `tuple-part-assignment` | error | 3 | types 7.2 |

Narrowing, patterns and `match`:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2401 | `optional-member` | error | 3 | types 3.7, 6.6, 8.8 |
| CN2402 | `payload-needs-narrowing` | error | 3 | types 3.7, 7.2, 8.8 |
| CN2403 | `array-pattern` | error | 3 | types 9.1 |
| CN2404 | `alternative-bindings` | error | 3 | types 9.1 |
| CN2405 | `pattern-type` | error | 3 | types 9.1 |
| CN2406 | `refutable-pattern` | error | 1, 3 | types 9.2 |
| CN2407 | `non-exhaustive` | error | 3 | types 9.4 |
| CN2408 | `unreachable-arm` | error | 3 | types 9.5 (TEST2) |
| CN2409 | `arm-must-leave` | error | 3 | types 9.6 |

The narrowing errors are `optional-member`, `payload-needs-narrowing`, `optional-operand`, `optional-compare` and `type-mismatch`, with the notes of `types-and-checking.md`, section 8.8. `optional-operand` and `optional-compare` are operator errors, so their codes are in the block of the operators.

Generics, capabilities and forms of the prelude:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2501 | `constraint-not-met` | error | 2, 3 | types 4.2, 10.2, 10.3; prelude 2.2, 3.1, 8.2, 17.2 |
| CN2502 | `impl-type-parameters` | error | 2 | types 10.1 |
| CN2503 | `property-call` | error | 3 | prelude 2.2; here 7.3 |
| CN2504 | `json-type-argument` | error | 2, 3 | types 10.3; rust 6.4; swift 6.4 (TYP7, CD-rust-10) |
| CN2505 | `rust-generic-function` | error | 3 | types 10.5; rust 4.1 (CD-rust-28) |

`json.encode` and `json.decode` of a type that is not `Json`, a type with no finite value included, are `constraint-not-met` (lead decision L12; `types-and-checking.md`, section 10.2). There is no code `decode-no-finite-value` (section 11.1). `json-type-argument` is the error of TYP7 for a type argument of a constraint that holds `Json` when the type argument is or holds `i64` or `Bytes` in a build unit with the Rust target, or `Bytes` with the Swift target (`types-and-checking.md`, section 10.3, point 1). Those types are `Json`, so the type argument is not `constraint-not-met`.

Functions, declarations, flow, dropped values, `try`, async and tests:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2601 | `missing-parameter-type` | error | 2 | types 11.1 |
| CN2602 | `default-order` | error | 2 | types 11.1 |
| CN2603 | `rest-parameter` | error | 2 | types 11.1 |
| CN2604 | `default-await` | error | 3 | types 11.1 |
| CN2605 | `default-names-parameter` | error | 3 | types 11.1 |
| CN2606 | `self-position` | error | 2 | types 11.1 |
| CN2607 | `missing-result-type` | error | 3 | types 6.9, 11.2, 11.3 |
| CN2608 | `missing-return-value` | error | 3 | types 11.3 |
| CN2609 | `return-value-in-void` | error | 3 | types 11.3 |
| CN2610 | `return-in-never` | error | 3 | types 11.3 |
| CN2611 | `missing-return` | error | 3 | types 11.4 |
| CN2612 | `never-returns` | error | 3 | types 11.4 |
| CN2613 | `unreachable-code` | error | 3 | types 11.4 (TEST2) |
| CN2614 | `dropped-value` | error | 3 | types 6.5, 9.6, 11.6 (SYN16) |
| CN2615 | `dropped-result` | error | 3 | types 11.6; execution 6.4, 7.3 (ERR1, SYN16) |
| CN2616 | `impl-foreign-type` | error | 2 | types 12.3 |
| CN2617 | `impl-on-alias` | error | 2 | types 12.3 |
| CN2618 | `self-in-static` | error | 3 | types 12.3 |
| CN2619 | `try-outside-result` | error | 3 | execution 6.1 (CD-execution-30); here 7.8 |
| CN2620 | `try-on-optional` | error | 3 | execution 6.1, 6.3 (ERR1); here 7.8 |
| CN2621 | `try-error-type` | error | 3 | execution 6.1 (ERR1); here 7.8 |
| CN2622 | `await-operand` | error | 3 | execution 7.1 (CD-execution-34) |
| CN2623 | `spawn-operand` | error | 3 | execution 7.3 (CD-execution-35) |
| CN2624 | `test-name` | error | 2 | execution 8.1 (CD-execution-44) |
| CN2625 | `try-generic-error` | error | 3 | execution 6.1 (ERR1); here 7.8 |

The own checker rows of SYN14 (section 6.5). A checker row with a finder has the code of its finder and no row here:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN2701 | `ts-floating-call` | error | 3 | typescript-forms 2.4 |
| CN2702 | `ts-await-sync` | error | 3 | typescript-forms 2.4 |
| CN2703 | `ts-then` | error | 3 | typescript-forms 2.4 |
| CN2704 | `ts-index-of` | error | 3 | typescript-forms 2.4 |
| CN2705 | `ts-import-default` | error | 2 | typescript-forms 2.4 |
| CN2706 | `ts-export-star` | error | 2 | typescript-forms 2.4 |
| CN2707 | `ts-string-split-empty` | error | 3 | typescript-forms 2.4 |

### 8.5 CN3xxx: values and ownership

Errors (VAL13; step 3, on the control-flow graph of each body, TOOL2):

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN3001 | `X1` | error | 3 | values 8.2 (VAL13) |
| CN3002 | `X2` | error | 3 | values 8.3 (VAL13) |
| CN3003 | `X3` | error | 3 | values 8.4 (VAL13) |
| CN3004 | `X4` | error | 3 | values 8.5 (VAL13); execution 7.3 |
| CN3005 | `X5` | error | 3 | values 8.6 (VAL13) |
| CN3006 | `X6` | error | 3 | values 8.7 (VAL13); prelude 2.2 |
| CN3007 | `dead-change` | error | 3 | values 8.8 (VAL9, CD-ownership-40) |
| CN3008 | `shared-variable-type` | error | 3 | values 8.9 (VAL7, CD-ownership-40) |
| CN3009 | `assign-to-read-only` | error | 3 | types 7.2, 12.3 (VAL2) |
| CN3010 | `initializer-spawn` | error | 3 | execution 4.5 (VAL8); here 7.8 |

The meaning of the names X1 to X6: X1, two `&` accesses of one call overlap; X2, a lambda argument uses an `&` place of its call; X3, the body of an `&` loop uses its collection; X4, `&` across a task or an `await`; X5, a lambda value captures an `&` place; X6, `&` on a place that cannot change, or an assignment through `find`, `first`, `last` or `at` (VAL13).

Warnings and hints (VAL8, VAL9, VAL13):

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN3101 | `W1` | warning | 5 | values 10.1 (VAL13) |
| CN3102 | `W2` | warning | 5 | values 10.2 (VAL9, VAL13) |
| CN3103 | `W3` | hint | 5 | values 10.3 (VAL9, VAL13) |
| CN3104 | `initializer-effect` | warning | 4+ | execution 4.5 (VAL8); here 7.8 |

W1, a write by name is lost in a copy in, copy out; W2, a copy in every round of a loop; W3, a changed copy of a place.

### 8.6 CN4xxx: targets and foreign code

`extern`, the boundary and `public`:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4001 | `extern-duplicate-entry` | error | 1 | interop 3.1; here 7.7 |
| CN4002 | `extern-name-collision` | error | 2 | types 12.4; interop 3.2 |
| CN4003 | `extern-rest-parameter` | error | 2 | interop 3.8; here 7.7 |
| CN4004 | `extern-pattern-parameter` | error | 2 | interop 3.8; here 7.7 |
| CN4005 | `boundary-type` | error | 2 | types 3.6, 12.4; interop 9.2; prelude 2.2 (FFI9) |
| CN4006 | `inline-record-in-public` | error | 2 | types 3.6; interop 9.3 (FFI9) |
| CN4007 | `non-public-type-in-public` | error | 2 | types 3.6 |
| CN4008 | `public-name-collision` | error | 2 | types 3.9; interop 10.1 (MOD5) |
| CN4009 | `rust-reserved-public` | error | 2 | types 3.9 (MOD5) |
| CN4010 | `allcases-variant` | error | 2 | types 3.9 (MOD5) |
| CN4011 | `public-pattern-parameter` | error | 2 | interop 10.1 (CD-interop-47); here 7.7 |
| CN4012 | `attribute-host-form` | error | 1 | interop 8; here 7.7 |
| CN4013 | `public-binding` | error | 2 | types 3.6; interop 10.1 (MOD2) |
| CN4014 | `boundary-amp-function` | error | 2 | interop 10.1 (CD-interop-48); here 7.7 |
| CN4015 | `boundary-json-constraint` | error | 1 | interop 10.1 (CD-interop-49); here 7.7 |
| CN4016 | `extern-in-impl` | error | 1 | interop 3.8 (CD-interop-50); here 7.7 |
| CN4017 | `extern-file-path` | error | 1 | interop 3.11 (CD-interop-54); here 7.7 |

Raw text:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4101 | `rust-raw-block-condition` | error | 3 | interop 4.2 (CD-interop-43); here 7.7 |

Foreign imports:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4201 | `foreign-import-form` | error | 1 | interop 5.1 (CD-interop-13); here 7.7 |
| CN4202 | `foreign-reexport` | error | 1 | interop 5.1; here 7.6 |
| CN4203 | `global-rename` | error | 2 | types 3.5; interop 5.2 (FFI4, lead decision L7) |
| CN4204 | `foreign-name-use` | error | 2, 3 | types 3.5; interop 5.3 |
| CN4205 | `foreign-name-as-type` | error | 2, 3 | types 3.2; interop 6.2 |

Foreign values:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4301 | `foreign-needs-type` | error | 3 | types 4.10, 6.6, 6.8, 7.4, 9.3; interop 6.2, 6.3, 6.4 (FFI5a) |
| CN4302 | `foreign-let-assignment` | error | 3 | interop 6.1 (CD-interop-16); here 7.7 |
| CN4303 | `as-on-canoa-value` | error | 3 | types 4.10; interop 6.2 (SYN14) |
| CN4304 | `new-on-canoa-value` | error | 3 | types 4.10; interop 6.2 (SYN14) |
| CN4305 | `as-operand` | error | 3 | interop 6.2; here 7.7 |
| CN4306 | `foreign-task` | error | 3 | interop 6.4; here 7.7 |
| CN4307 | `foreign-unwrapped-function` | error | 3 | interop 6.5; here 7.7 |

`#if` and configurations:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4401 | `unknown-condition` | error | 1 | interop 7.1; here 7.7 |
| CN4402 | `missing-in-configuration` | error | 2, 3 | types 2.4; interop 3.9, 3.10, 5.3, 7.3 (FFI2, FFI4, STD4) |
| CN4403 | `branch-signature-mismatch` | error | 2 | interop 7.3 (CD-types-3); here 7.7 |

The recorded API:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4501 | `api-changed` | warning | A | interop 10.2 (MOD2); here 7.11 |
| CN4502 | `api-file-missing` | warning | A | architecture 3.2 (MOD2); here 7.11 |

Target text and native build settings:

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4601 | `target-text-error` | error | B, C | interop 12.3 (FFI11, TOOL11); here 7.10 |
| CN4602 | `target-text-warning` | warning | B, C | interop 12.3 (FFI11); here 7.10 |
| CN4603 | `rust-panic-abort` | warning | H | execution 5.10 (CD-execution-29); here 7.8 |

Names that a target cannot hold (MOD5):

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN4701 | `rust-name-collision` | error | 2 | rust 3.5 (MOD5, CD-rust-2) |
| CN4702 | `rust-local-name` | error | 2, 3 | rust 3.6 (MOD5, CD-rust-3) |
| CN4703 | `rust-child-module-name` | error | 2 | rust 3.1 (MOD5, CD-rust-14) |
| CN4704 | `swift-variant-collision` | error | 2 | swift 3.4 (MOD5, CD-swift-3) |
| CN4705 | `swift-name-collision` | error | 2 | swift 3.5 (MOD5, CD-swift-4) |
| CN4706 | `swift-reserved-name` | error | 2 | swift 3.4 (MOD5, CD-swift-5) |
| CN4707 | `kotlin-reserved-name` | error | 2 | kotlin 3.5, 5.4 (MOD5, CD-kotlin-6, CD-kotlin-13) |

### 8.7 CN5xxx: project

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN5001 | `project-json-syntax` | error | P | here 7.12 (PRJ1, CD-architecture-6) |
| CN5002 | `project-comment-unterminated` | error | P | architecture 4.3 (CD-architecture-6); here 7.12 |
| CN5003 | `project-unknown-key` | error | P | here 7.12 (PRJ1, TOOL10) |
| CN5004 | `project-value` | error | P | here 7.12 (PRJ1) |
| CN5005 | `project-missing-key` | error | P | here 7.12 (PRJ1) |
| CN5006 | `project-path` | error | P | cli-and-projects 5.3, 5.6, 14.1 (CD-cli-25) |
| CN5101 | `main-path-outside` | error | P | execution 3.1 (PRJ1, MOD3); here 7.12 |
| CN5102 | `main-file-missing` | error | P | execution 3.1 (MOD3); here 7.12 |
| CN5103 | `source-folder-missing` | error | P | here 7.12 |
| CN5104 | `entry-without-main` | error | P | execution 3.1 (PRJ1, MOD3); here 7.12 |
| CN5105 | `dependency-not-found` | error | P | here 7.12 (PRJ4) |
| CN5106 | `dependency-cycle` | error | P | here 7.12 (PRJ4) |
| CN5107 | `dependency-without-name` | error | P | here 7.12 (PRJ1, PRJ4) |
| CN5108 | `dependency-name-mismatch` | error | P | here 7.12 |
| CN5109 | `package-name-collision` | error | P | here 7.12 (PRJ4) |
| CN5110 | `dependency-target-missing` | error | P | here 7.12 (PRJ4) |
| CN5111 | `two-output-roots` | error | H | cli-and-projects 5.6, 8.5, 14.1 (TGT6, CD-cli-36) |
| CN5112 | `native-dependency-missing` | warning | H | cli-and-projects 5.6, 14.1 (TGT6, CD-cli-53) |
| CN5113 | `server-function-form` | error | P | proposal B-06, section 4 |
| CN5114 | `server-function-backend` | error | P | proposal B-06, section 2.3 |
| CN5115 | `backend-setup` | error | P | proposal B-06, sections 2.1 and 3 |
| CN5201 | `target-not-checked` | error | C | interop 12.1 (FFI11, TOOL5); here 7.12 |
| CN5202 | `typescript-not-checked` | warning | B | interop 12.2 (FFI11); here 7.12 |
| CN5203 | `typescript-version-unsupported` | warning | B, C | interop 12.1 (TOOL9); here 7.12 |

### 8.8 CN9xxx: style

| Code | Name | Severity | Step | Defined in |
| --- | --- | --- | --- | --- |
| CN9001 | `raw-text-shape` | warning | 1 | grammar 3.8, 11.5 (TOOL8, CD-grammar-11) |
| CN9002 | `let-never-changes` | warning | 3 | types 15 (VAL2) |
| CN9003 | `redundant-null-check` | warning | 3 | types 6.6, 7.1, 15 |
| CN9004 | `unused-binding` | warning | 3 | types 15 |
| CN9005 | `unused-import` | warning | 3 | types 15 |
| CN9006 | `unused-declaration` | warning | 3 | types 15 |
| CN9007 | `filter-length` | warning | 5 | values 10.4 (VAL9, CD-ownership-23) |
| CN9008 | `text-index-loop` | warning | 3 | numbers 9.3 (STR2, CD-numtext-23) |

`filter-length` is a lint (VAL9). VAL9 names no severity for it; it is a warning, as every other lint. (CD-diagnostics-30) `text-index-loop` needs no fact, so step 3 reports it, with the other warnings that need no fact (`../toolchain/architecture.md`, section 3.4). (CD-diagnostics-31)

## 9. The codes of the lists of other chapters

The lists of the defining chapters cite their diagnostics by name or by rule. These tables give the code of each entry, so that a list can cite it.

### 9.1 `interop.md`, section 13

| Rule | Name | Code |
| --- | --- | --- |
| 3.1 | `extern-duplicate-entry` | CN4001 |
| 3.2 | `extern-name-collision` | CN4002 |
| 3.8 | `extern-rest-parameter`, `extern-pattern-parameter` | CN4003, CN4004 |
| 3.8, rule 8 | `extern-in-impl` | CN4016 |
| 3.9, 7.3 | `missing-in-configuration` | CN4402 |
| 3.10 | `missing-in-configuration` | CN4402 |
| 3.11, rule 1 | `extern-file-path` | CN4017 |
| 3.11, rule 2 | `module-not-found` | CN2201 |
| 4.1 | `unterminated-raw-text` (`grammar.md`) | CN1019 |
| 3.1, 4.1 | `raw-tag-space` (`grammar.md`) | CN1020 |
| 4.1 | `raw-text-place` (`grammar.md`) | CN1105 |
| 4.2 | `rust-raw-block-condition` | CN4101 |
| 5.1 | `foreign-import-form` | CN4201 |
| 5.1, rule 6 | `foreign-reexport` | CN4202 |
| 5.2 | `global-rename` | CN4203 |
| 5.3 | `foreign-name-use` | CN4204 |
| 5.3 | `missing-in-configuration` | CN4402 |
| 6.1 | `foreign-let-assignment` | CN4302 |
| 6.2 | `as-on-canoa-value`, `new-on-canoa-value` | CN4303, CN4304 |
| 6.2 | `as-operand` | CN4305 |
| 6.2 | `foreign-name-as-type` | CN4205 |
| 6.2 | `branch-types` | CN2130 |
| 6.3, 6.4 | `foreign-needs-type` | CN4301 |
| 6.4 | `foreign-task` | CN4306 |
| 6.5 | `foreign-unwrapped-function` | CN4307 |
| 7.1 | `unknown-condition` | CN4401 |
| 7.1 | `else-if-directive` (`grammar.md`) | CN1116 |
| 7.3 | `duplicate-name` | CN2001 |
| 7.3 | `duplicate-member` | CN2006 |
| 7.3 | `branch-signature-mismatch` | CN4403 |
| 8 | `attribute-host-form`; anywhere outside the places of SYN13: `misplaced-attribute` (`grammar.md`) | CN4012; CN1114 |
| 9.2, note 8 | `boundary-type` | CN4005 |
| 9.3, rule 6 | `inline-record-in-public` | CN4006 |
| 10.1 | `public-name-collision` | CN4008 |
| 10.1, rule 10 | `public-pattern-parameter` | CN4011 |
| 10.1, rule 11 | `public-binding` | CN4013 |
| 10.1, rule 12 | `boundary-amp-function` | CN4014 |
| 10.1, rule 13 | `boundary-json-constraint` | CN4015 |
| 10.2 | `api-changed`; a missing file: `api-file-missing` | CN4501; CN4502 |
| 12 | `target-text-error`, `target-text-warning`; in code that the compiler made, `internal-target-error` | CN4601, CN4602; CN0002 |
| 12, note | `typescript-not-checked`; under `--compile`, `target-not-checked` | CN5202; CN5201 |

The rows marked (`grammar.md`) are errors of the lexer or the parser and keep their CN1xxx codes: one mistake has one code (TOOL5). The checker errors that the list names have CN4xxx codes by section 6.1, except `duplicate-name`, `duplicate-member` and `branch-types`, which are general rules of names and types. Three rows are not in the list of `interop.md`, section 13: the rows 5.1, rule 6 and 10.1, rule 11, and the row of `else-if-directive`. They give the codes of other rules of that chapter.

### 9.2 `execution.md`, section 10

| Diagnostic | Name | Code |
| --- | --- | --- |
| a statement at the top level of a module | `top-level-statement` | CN2211 |
| the module that `"main"` names declares no function `main` | `entry-without-main` | CN5104 |
| `main` in a form outside the eight | `main-form` | CN2212 |
| `spawn` in the text of a top-level initializer | `initializer-spawn` | CN3010 |
| a top-level initializer with an effect or a read of a top-level `let` | `initializer-effect` | CN3104 |
| `try` in a function or lambda that does not return `Result` | `try-outside-result` | CN2619 |
| `try` on an optional | `try-on-optional` | CN2620 |
| `try` with two error types and no conversion | `try-error-type` | CN2621 |
| a converting `try` whose error type is a type parameter or a type with no declared name that holds one | `try-generic-error` | CN2625 |
| a dropped `Result` | `dropped-result` | CN2615 |
| an `async` call with neither `await` nor `spawn`; `await` outside an `async fn`, an `async` lambda and a `test` block; `.then`, `.catch` or `.finally` on an async call | the own rows `ts-floating-call`, `ts-await-sync` and `ts-then` of SYN14 (`typescript-forms.md`, section 2.4, point 3) | CN2701; CN2702; CN2703 |
| an `await` whose operand is not an async call, a `Task` or a foreign value | `await-operand` | CN2622 |
| a `spawn` whose operand is not a call of an async function | `spawn-operand` | CN2623 |
| an `&` argument in a `spawn`, and `spawn x.m()` with `&self` | `X4` | CN3004 |
| a test name that is not a plain, unique string literal | `test-name` | CN2624 |
| a Cargo profile with `panic = "abort"` | `rust-panic-abort` | CN4603 |
| a missing file of `"main"`, a path of `"main"` that leaves the source folder (`execution.md`, section 3.1, rule 1) | `main-file-missing`, `main-path-outside` | CN5102, CN5101 |
| `main.cn` next to `main.canoa` (`execution.md`, section 3.1, rule 2) | `same-module-name` | CN2200 |

### 9.3 `types-and-checking.md`, section 17.3

| Chapter | Diagnostics | Codes |
| --- | --- | --- |
| `values-and-ownership.md` | X1 to X6, the no-cycle rule, the dead-change error | CN3001 to CN3006, CN3008, CN3007 |
| `execution.md` | the errors of `try`; the operands of `await` and `spawn`; `spawn` in a top-level initializer; the forms of `main` and the entry module; the names of tests | CN2619 to CN2621, CN2625; CN2622, CN2623; CN3010; CN2212, CN5104; CN2624 |
| `interop.md`, section 13 | section 9.1 | CN4xxx, and the codes of section 9.1 |
| `typescript-forms.md` | each row of SYN14 | CN1501 to CN1548, CN2701 to CN2707, or the code of the finder (section 6.5) |
| `numbers-and-text.md` | `int(x)` of a `float` or an `f32`, and `T(x)` or `T.wrap(x)` of a `float` or an `f32`: the constraint `AnyWhole` of the declaration, with the message that the declaration gives (`prelude-and-std.md`, section 2.2, point 8; NUM6) | CN2501 `constraint-not-met` |
| `numbers-and-text.md` | an `f32` argument for a `float` parameter (NUM3) | CN2124 `fixed-width-mismatch` |
| `numbers-and-text.md` | an absent member of `Math` (`Math.pow`, `Math.random`, ...) | its row of SYN14 |
| `numbers-and-text.md` | `s.length` | its row of SYN14 (section 3, rule 8); `s[i]` is CN2327 `string-index` |
| `numbers-and-text.md` | the escapes of string literals | CN1013 to CN1015 |
| `numbers-and-text.md` | `s.split("")` (STR3) | CN2707 `ts-string-split-empty` |
| `numbers-and-text.md` | an extra argument of a text function: the second argument of `indexOf` and `lastIndexOf`, the position of `includes`, `startsWith` and `endsWith`, the limit of `split`, and a function as the replacement of `replaceAll` (STR3) | CN2303 `argument-count`, with the message and the fixes of the rows `ts-string-position-argument` and `ts-string-split-limit` of SYN14 (`typescript-forms.md`, section 13); a function as the replacement of `replaceAll` is CN2121 `type-mismatch`, with the message of the row `ts-string-replace-function` |
| `prelude-and-std.md` | a form of the prelude dialect in a user file | the error of the user rule that covers it, else CN1202 `prelude-only-form` |
| `prelude-and-std.md` | a call with parentheses of a `@property` member | CN2503 `property-call` |
| `prelude-and-std.md` | a receiver whose type argument does not meet the constraint of a constrained `impl`; `join` on an element type outside `Joinable` (CD-prelude-18); `json.encode` or `json.decode` of a type that is not `Json`; `print` of a value that is not `Display` (`prelude-and-std.md`, section 3.1) | CN2501 `constraint-not-met` |
| `prelude-and-std.md` | `json.decode` with no type argument and no expected type | CN2308 `cannot-infer` |
| `prelude-and-std.md` | `print(a, b)` | CN2303 `argument-count`, with the message and the fix of the row `ts-console` of SYN14 (`typescript-forms.md`, section 15) |
| `grammar.md` | every error of the syntax; the forms of the prelude dialect in a user file (`grammar.md`, section 11.3) | CN1001 to CN1142, CN1201, CN1202, CN1501 to CN1548 |
| `grammar.md` | the style warning of `grammar.md`, section 11.5 | CN9001 `raw-text-shape` |

### 9.4 The areas of the decisions

A reader who starts from a decision finds its diagnostics here.

| Area | Codes |
| --- | --- |
| syntax errors and the nesting limit (SYN, TOOL6) | CN1001 to CN1142 (`nesting-too-deep` is CN1140) |
| names and types (TYP, MOD5) | CN2001 to CN2130, CN2133 to CN2135, CN2301 to CN2343 |
| narrowing (TYP9) | CN2401, CN2402, CN2316, CN2320, CN2121 |
| `match` (SYN6, TYP10) | CN2403 to CN2409 |
| generics and capabilities (TYP7, TYP13) | CN2101, CN2102, CN2111, CN2112, CN2132, CN2306, CN2308, CN2501, CN2502, CN2504, CN2505 |
| numbers (NUM) | CN1008 to CN1012, CN1103, CN2122 to CN2124, CN2126, CN2313, CN2314, CN2318, CN2319, CN2131 |
| strings (STR) | CN1013 to CN1017, CN1501, CN2125, CN2127, CN2315, CN2327, CN2707, CN9008 |
| conditions (SYN17) | CN2325 |
| dropped values (SYN16) | CN2614, CN2615 |
| ownership (VAL) | CN3001 to CN3010, CN3101 to CN3104, CN9002, CN9007 |
| modules and visibility (MOD) | CN2200 to CN2212, CN4007 to CN4010, CN4013, CN4701 to CN4707 |
| `try` and `Result` (ERR1) | CN2615, CN2619 to CN2621, CN2625 |
| async (ASY) | CN2117, CN2622, CN2623, CN3004, CN2701 to CN2703, and the other rows of SYN14 of ASY1 |
| traps that the compiler can see (ERR2) | CN2126, CN2131, CN2707 |
| `extern`, raw text, foreign imports and foreign values (FFI) | CN1019, CN1020, CN1105, CN1119, CN1125, CN4001 to CN4307 |
| `#if` (SYN13, FFI4) | CN1022, CN1115 to CN1117, CN4401 to CN4403 |
| the boundary and `public` (FFI9, MOD2) | CN4005 to CN4011, CN4013 to CN4015, CN4501, CN4502 |
| target text (FFI11) | CN0002, CN4601, CN4602, CN5201 to CN5203 |
| project and configuration (PRJ, ID2) | CN2200, CN5001 to CN5203 |
| the runtime copy and native dependencies (TGT6) | CN5111, CN5112 |
| style (TOOL8, VAL2, VAL9, STR2) | CN9001 to CN9008 |
| internal (TOOL12, TOOL3, TOOL11) | CN0001 to CN0003 |

## 10. What is not a diagnostic

### 10.1 The trap lines

A trap is a bug that the program meets at run time (ERR2). Its first line on standard error is fixed text, and it is **not a diagnostic**: it has no code, no severity, no span and no fix, and it is not in the code table. The compiler never makes it. The runtime of each target writes it (`execution.md`, sections 5.2 and 5.3). The conformance suite compares the first line (G9).

The closed list of the first lines (ERR2; `execution.md`, section 5.2):

| Kind | First line |
| --- | --- |
| index | `canoa: trap: index out of range` |
| null | `canoa: trap: null value` |
| overflow | `canoa: trap: integer overflow` |
| division | `canoa: trap: division by zero` |
| conversion | `canoa: trap: conversion out of range` |
| exponent | `canoa: trap: negative exponent` |
| char | `canoa: trap: invalid char` |
| argument | `canoa: trap: invalid argument` |
| assertion | `canoa: trap: assertion failed` |
| foreign | `canoa: trap: foreign exception` |
| thread | `canoa: trap: wrong thread` |
| cycle | `canoa: trap: <name> is used while it is being initialized` |
| failed | `canoa: trap: initializer of <name> failed` |
| message | `canoa: trap: <message>` |

The operations that raise each kind are in `execution.md`, section 5.2. A few of them can be seen at compile time; the compiler then gives a diagnostic and the trap still happens at run time when the program goes on:

- a literal that does not fit its type is `literal-out-of-range` (CN2126), an error, so the program never runs;
- `s.split("")` is the row `ts-string-split-empty` (CN2707), an error;
- the forms of section 7.2 are `always-traps` (CN2131), a warning: the program runs, and the trap happens.

### 10.2 Other outputs

These outputs are not diagnostics and have no code:

1. A `HostError`: a file that cannot be read or written, a process that cannot start (`../toolchain/architecture.md`, section 13, CD-architecture-36). The command line prints it and exits with 2. A source file that is not UTF-8 is the exception: `invalid-utf8`.
2. A usage error of the command line, such as an unknown flag or a `--target` that `canoa.json` does not list (`../toolchain/cli-and-projects.md`).
3. The message of a build hook that finds no compiler (PRJ5).
4. A failed test of `canoa test`, and the comparison of the runs of the four targets (`execution.md`, section 8).
5. The list of copies of `canoa check --copies` and its reasons (`values-and-ownership.md`, section 11). The warnings that the command prints with the list are diagnostics.
6. The message of the language server that its TypeScript engine is off (TOOL7).
7. The `InternalError` answer of the language server and of the build service, and the failure `internal` of the command line, for a panic outside the steps (`../toolchain/architecture.md`, section 16, rule 4).

## 11. Stage notes and the count of rows

### 11.1 Stages and removed codes

Every row of section 8 is **[0.1]**. Some diagnostics exist for a form that comes later:

- `impl-for` (CN1123) reports `impl Name for Type` until TYP7 brings it **[next]**.
- `local-fn` (CN2341) reports a local `fn` until SYN19 brings it **[next]**.
- `reserved-later` (CN1101) reports a reserved word of SYN4 where it declares a name outside the places of `grammar.md`, section 3.4, rule 5, and `defer { }` at the start of a statement. It does so until the form of the word comes **[next]**: `defer` (SYN18), `interface` (TYP7), `class` (FFI7), `worker` (ASY4) and `readonly` (VAL11). At the start of an item, `class`, `interface` and `readonly` give the rows `ts-class`, `ts-interface` and `ts-modifier` of SYN14 instead (`grammar.md`, section 3.4, rule 3).
- `raw-text-place` (CN1105) reports raw text outside an `extern` body and the top level until raw expressions and statements come **[later]** (FFI3).
- `non-ascii-identifier` (CN1007) reports a name outside ASCII until Unicode identifiers come **[later]** (SYN4).
- The TypeScript engine of the editor (TOOL7, step M7; the editor part of FFI5a) gives no diagnostic. When lab L4 moves it to **[next]**, no row changes; `target-not-checked` and `typescript-not-checked` belong to the check of FFI11, not to the engine.

A code that leaves the table is listed here, with its last name, and is never given again (section 6.4). No code has left the table. The name `decode-no-finite-value` of an earlier draft of `types-and-checking.md`, section 17.1 never had a code: lead decision L12 makes a type with no finite value a type that is not `Json`, and `constraint-not-met` reports it.

### 11.2 The count of rows

The table of section 8 has 361 rows with a code. A row of the form "CN... to CN..." is not counted.

| Range | Rows | Errors | Warnings | Hints | Blocks |
| --- | --- | --- | --- | --- | --- |
| CN0xxx | 3 | 3 | 0 | 0 | internal 3 |
| CN1xxx | 113 | 113 | 0 | 0 | lexer 22, parser 41, HIR 2, SYN14 lexer and parser rows 48 |
| CN2xxx | 155 | 154 | 1 | 0 | names 18, types 35, modules 13, inference and operators 43, narrowing and `match` 9, generics 5, functions and flow 25, SYN14 own checker rows 7 |
| CN3xxx | 14 | 10 | 3 | 1 | errors 10, warnings and hints 4 |
| CN4xxx | 44 | 40 | 4 | 0 | `extern` and boundary 16, raw text 1, foreign imports 5, foreign values 7, `#if` 3, recorded API 2, target text 3, target names 7 |
| CN5xxx | 24 | 21 | 3 | 0 | `canoa.json` 6, packages and output folders 12, server functions 3, targets 3 |
| CN9xxx | 8 | 0 | 8 | 0 | lints and layout 8 |
| **All** | **361** | **341** | **19** | **1** | |

The 19 warnings are CN2131, CN3101, CN3102, CN3104, CN4501, CN4502, CN4602, CN4603, CN5112, CN5202, CN5203 and CN9001 to CN9008. The hint is CN3103 (W3).

## 12. Chapter decisions

The decisions and the foundation chapters do not fix these points. This chapter fixes them with the simplest rule that fits the goals.

| ID | Rule | Section |
| --- | --- | --- |
| CD-diagnostics-1 | The severity of a diagnostic is the severity of the row of its code; one code has one severity; no flag changes it in 0.1. Target compiler text is split into `target-text-error` and `target-text-warning` so that the rule holds for it (TOOL5). | 2.2 |
| CD-diagnostics-2 | Where the defining chapter gives no primary span, the six default span rules hold in their order: missing token; smallest node; declaration name or signature part; `canoa.json` key or value, else offset 0 of the root `canoa.json`; offset 0 of the file of the step for a panic, of the root `canoa.json` for a project step; offset 0 of a source file for a mistake of the whole file, the second file by path when two files take part. A label names a second place, has a short text with no full stop, never repeats the primary span, and labels stand in the order of the defining chapter, else by path and start offset. | 2.3 |
| CD-diagnostics-3 | A fix has at least one edit; a suggestion that is not a text edit is a note. A fix is safe only under the six conditions of section 4.1, point 5: no syntax error at the edits, the diagnostic goes, one reading, nothing else changes, every edit in the file of the diagnostic, no new error of steps 1 to 3. A diagnostic has at most one safe fix. | 4.1 |
| CD-diagnostics-4 | The mark "unnecessary" is set on exactly six codes: the three `unused-*` codes, `redundant-null-check`, `unreachable-code` and `unreachable-arm`. Their primary span is the code that the fix removes or changes, as section 2.5 lists it for each code. | 2.5 |
| CD-diagnostics-5 | A checker row of SYN14 with a finder reports with the code of its finder and the message and fixes of the row; it has no code of its own. | 3, rule 8 |
| CD-diagnostics-6 | No rule of step 3 reports at a node of type `{error}`. When two rules of one step report at one span, only the first reports, in the order of the defining chapter, else of the code table; at one span an error of step 2 wins over a diagnostic of step 3 when `Snapshot::build` joins them. Each `#if` branch is checked one time, so a mistake of steps 1 to 3 gives one diagnostic; equal diagnostics of step 5 are kept one time (`../toolchain/architecture.md`, section 12.4). | 3, rules 7, 9, 10 |
| CD-diagnostics-7 | The ten rules for message templates, and the five rules for notes. | 2.4, 5.1 |
| CD-diagnostics-8 | Each range is cut into blocks of 100 codes by topic, except the two blocks of the rows of SYN14, which hold 300 codes each. Codes in a block have no gap; a new code takes the next free code of its block and a page `website/errors/<code>.md`; a code is never given again; a diagnostic that is split keeps its code for the first part; a change of a severity is a change of a decision. | 6.2, 6.4 |
| CD-diagnostics-9 | A name is ASCII lower-case letters, digits and `-`, starts with a letter, has at most 32 characters and is unique. The nine names X1 to X6 and W1 to W3 of VAL13 are the exception. | 6.3 |
| CD-diagnostics-10 | A TEST2 mark names a code or the one name of its row; a name is compared byte for byte; the runner compares codes. | 6.6 |
| CD-diagnostics-11 | Lexer and parser rows of SYN14 take codes CN1501 to CN1799, own checker rows CN2701 to CN2999, the first ones in the order of `typescript-forms.md`, and a row added later the next free code of its block; every row of SYN14 is an error. | 6.5 |
| CD-diagnostics-12 | The range of a code follows the subject of its rule, not the step that finds it or the chapter that defines it (TOOL5). | 6.1 |
| CD-diagnostics-13 | `s.split("")` has only the code of the own row `ts-string-split-empty` (CN2707). | 7.1 |
| CD-diagnostics-14 | `always-traps` is a warning of step 3 for a closed list of forms that trap on every run. | 7.2 |
| CD-diagnostics-15 | `property-call`: a call with parentheses of a member marked `@property` is an error of step 3, in the place of `not-callable`, at the span from the `(` to its `)`; its fix is safe when the parentheses hold no argument. | 7.3 |
| CD-diagnostics-16 | `prelude-only-form`: a form of the prelude dialect in a user file that no user rule covers, and a mark with the form of a TypeScript decorator in any file, is an error of step 1 at the mark, the name `construct` or the constraint name. | 7.4 |
| CD-diagnostics-17 | `reexport-cycle`: one error of step 2 for each cycle of re-exports, at its first re-export in input order; the message lists the module paths of the cycle from the reported file back to it. | 7.5 |
| CD-diagnostics-18 | `foreign-reexport`: a re-export of a name of a foreign import is an error of step 1. | 7.6 |
| CD-diagnostics-19 | The unnamed rows of `interop.md`, section 13 and the rows of `execution.md`, section 10 get names and the templates their chapters leave open, and keep every message that those chapters give. `extern-duplicate-entry` also covers `extern type`; the fix of `extern-rest-parameter` is not safe; `foreign-import-form` has one template for each prefix; `branch-signature-mismatch` stands at each declaration that differs from the first and names the first differing part in a note; `try-on-optional` writes `?? return .Err(...)`. | 7.7, 7.8 |
| CD-diagnostics-20 | The templates of the internal errors CN0001 to CN0003; the panic text, the native text and the old message stand with no code span; CN0002 has the note that names the tool and then the bug note. | 7.9 |
| CD-diagnostics-21 | A target compiler diagnostic has the message "\<native code>: \<native message>", with no code span, or the native message alone when the tool gives no code. Its first note names the tool; a child of a rustc message is one more note. A warning of a target compiler is always `target-text-warning`, with the bug note when it stands in code that the compiler made (FFI11). | 7.10 |
| CD-diagnostics-22 | `api-changed` and `api-file-missing` are warnings of stage A, not in the editor, with the messages of `interop.md`, section 10.2. This chapter adds the templates of a new and of a gone entry, the spans, the sentence of a change from a body and the note in the place of the fix. The matching, the test of a change from a body and the reading of a file are in `interop.md`, section 10.2 (R5-030). | 7.11 |
| CD-diagnostics-23 | `rust-panic-abort` is a warning of step `H` of `canoa check` for the target `rust`, one for each profile, at the key `rust` in `"targets"` of the root `canoa.json`, with a note that names the manifest. | 7.8 |
| CD-diagnostics-24 | The diagnostics of the project model are about `canoa.json` files and have the step `P`; they and the three diagnostics of a target that was not checked take the templates, the fills and the spans of section 7.12. | 7.12 |
| CD-diagnostics-25 | A dependency key that differs from the `"name"` of its package is the error `dependency-name-mismatch`; its fix renames the key and is not safe. | 7.12 |
| CD-diagnostics-26 | A package of the build unit that does not list a target of the root package gets `dependency-target-missing`, once for each missing target, at the first entry that names it. | 7.12 |
| CD-diagnostics-27 | Two packages of one build unit with one `"name"` are the error `package-name-collision`; so are two names that are equal after `-` becomes `_`, and a top-level module or folder with the name of a package that its package depends on, directly or not. | 7.12 |
| CD-diagnostics-28 | A source folder that does not exist is the error `source-folder-missing` of the project model; the client passes the missing folders, and a source file under such a folder ends the error. | 7.12 |
| CD-diagnostics-29 | `typescript-not-checked` and `typescript-version-unsupported` are warnings, since the value has no severity "note"; under `--compile` the cause is the error `target-not-checked` (FFI11). | 7.12 |
| CD-diagnostics-30 | `filter-length` is a warning, as every other lint. | 8.8 |
| CD-diagnostics-31 | `text-index-loop` is reported by step 3. | 8.8 |
| CD-diagnostics-32 | A diagnostic of the step `P` comes with tier 1. A diagnostic of the step `H` has its primary span in the root `canoa.json`. | 8.1 |
| CD-diagnostics-33 | An attribute outside the places of SYN13 is `misplaced-attribute`; `attribute-host-form` is only for an `extern fn` with a body that has no entry for the target of the attribute (SYN13). | 7.7 |
| CD-diagnostics-34 | A template stands in double quotes, `\"` in it is `"`, and it is printed as written, backticks included; in the Markdown text of this chapter a hole outside backticks has a backslash before it, which is not printed. The compiler prints the template of the defining chapter with an upper-case first letter when it starts with a letter, and with a full stop at its end when it ends with none of `.`, `?` and `!`. | 1, 5.3 |
| CD-diagnostics-35 | Step `P` is the project model of `Workspace::snapshot`: the checks of the `canoa.json` files, their paths, the source folders, the dependencies and the entry module, `entry-without-main` included, before step 2; `Snapshot::build` returns its diagnostics with `Files::All`. `main-file-missing` and `entry-without-main` run in every new snapshot, and a module with an error of step 1 gets no `entry-without-main`. | 8.1, 7.12 |
| CD-diagnostics-36 | The default fills of holes: names as written; types in the notation of `types-and-checking.md`, section 1.2; source text with white space runs made one space; `<line>` from 1, filled by `sig_diagnostic` for step 2; the suggested binding of `foreign-needs-type`; target names as written; lists joined by a comma and a space. Target, platform and system names stand in code spans, and a language name (`<language>`) does not; a hole that holds prose or a list of code spans stands outside code spans. | 5.2 |
