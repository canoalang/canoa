# TypeScript forms that Canoa does not have (the table of SYN14)

Status: chapter of the Canoa specification, stage [0.1]. Normative.

This chapter holds the table of SYN14: the TypeScript forms that Canoa does not have or reads in another way. For each form it gives a row: a stable key, the place where the compiler finds the form, the message, the fix, the mark "safe" and a sample. It also gives the rules that every row follows, the work of `canoa fix` and of the editor with these fixes, the test of a row, the forms that need no row, and how the page "Coming from TypeScript" is printed from the table.

Other chapters hold rules that this chapter uses and does not repeat:

- `grammar.md`: the tokens, the grammar, the node kinds, error recovery, and the parser rows of section 9.4 with their nodes.
- `types-and-checking.md`: names, types, the checker, and the errors of section 17 through which most checker rows are reported.
- `values-and-ownership.md`: the errors X1 to X6 and `dead-change`.
- `execution.md`: `try`, tasks, `main` and tests.
- `prelude-and-std.md`: the prelude, the `std` modules, and the table of TypeScript names of section 15.
- `interop.md`: foreign imports and foreign values, on which no row applies.
- `diagnostics.md`: the code of each diagnostic.
- `../toolchain/cli-and-projects.md` and `../toolchain/editors-and-lsp.md`: the command line of `canoa fix` and the protocol of the language server.

A sentence marked "(CD-tsforms-n)" is a chapter decision: the decisions and the foundation chapters do not fix the point, and this chapter fixes it with the simplest rule that fits the goals. Section 22 lists all chapter decisions. A form marked **[next]** comes in the first releases after 0.1, **[later]** after them (ROAD). Everything else is [0.1].

## Contents

1. [Terms and notation](#1-terms-and-notation)
2. [The rules of the table](#2-the-rules-of-the-table)
3. [Declarations](#3-declarations)
4. [Types](#4-types)
5. [Statements](#5-statements)
6. [Expressions](#6-expressions)
7. [Operators](#7-operators)
8. [Classes and objects](#8-classes-and-objects)
9. [Modules](#9-modules)
10. [Async](#10-async)
11. [Errors](#11-errors)
12. [Numbers](#12-numbers)
13. [Strings](#13-strings)
14. [Arrays and collections](#14-arrays-and-collections)
15. [JSON and console](#15-json-and-console)
16. [Tooling habits](#16-tooling-habits)
17. [Forms that are not errors](#17-forms-that-are-not-errors)
18. [Legal forms with another meaning](#18-legal-forms-with-another-meaning)
19. [Errors that are not rows](#19-errors-that-are-not-rows)
20. [The page "Coming from TypeScript"](#20-the-page-coming-from-typescript)
21. [Stage notes](#21-stage-notes)
22. [Chapter decisions](#22-chapter-decisions)

## 1. Terms and notation

### 1.1 Terms

These terms have one meaning in this chapter.

- **TS form.** A form of TypeScript that the table lists (`grammar.md`, section 1.1).
- **Row.** One entry of the table. A row describes one TS form, or a few TS forms that share one message.
- **Line.** One line of a table of sections 3 to 16. A row has one line, or one line for each shape or word that has its own finder, message or fix (`ts-as`, `ts-modifier`). One cell may still give a template for each of several forms (section 1.2); those forms share the line, and each has a case of its own (section 2.8, rule 2). The lines of one row stand next to each other in one table.
- **Key.** The stable name of a row, such as `ts-function`.
- **Shape.** The exact test that tells whether a piece of a program is the form of a row.
- **Lexer row.** A row that the lexer finds. There are two: `ts-single-quote` (`grammar.md`, section 3.6) and `ts-regex` (`grammar.md`, section 3.10).
- **Parser row.** A row that the parser finds. The parser rows are the keys of the table of `grammar.md`, section 9.4.
- **Checker row.** Every other row. Steps 1 to 3 of the checker find it (`types-and-checking.md`, section 2.1).
- **Finder.** For a checker row, the diagnostic of another chapter whose condition finds the form. Most finders are errors of `types-and-checking.md`, section 17.1. A checker row with no finder is its own diagnostic, and this chapter gives its condition.
- **Mapped, grammar node, opaque.** The three kinds of node that a parser row builds (`grammar.md`, section 9.4).
- **Fix.** A text edit attached to a diagnostic, with a title and the mark "safe" (TOOL5).
- **Safe fix.** A fix that the editor and `canoa fix` apply without a question (SYN14, rule 3). Section 2.6 gives the test.
- **Sample.** For each row, one TypeScript text and the Canoa text after the fix.
- **Case.** One test of a row: a folder in `tests/check/` (section 2.8). A row has one case or more.
- **TypeScript name.** A name of the TypeScript library that `prelude-and-std.md`, section 15, marks "renamed" or "absent".

### 1.2 Notation

- A **cell as written** is the Markdown text of a table cell between its two `|`, without the spaces at its ends, with each `\|` read as `|`.
- In the column "Message", each text in double quotes is a **template** (`diagnostics.md`, section 1): the diagnostic prints it with its holes filled (section 2.5). Inside a template, `\"` stands for `"`. The text outside the quotes says when a template applies. A template that the words "a note" introduce is a note of the diagnostic (TOOL5), not its message. Where a cell gives a template for each of several forms, the diagnostic prints the template of its form; where it adds a second sentence "also" or "with the form", the diagnostic prints the first template, one space and the second.
- In a message, `<x>` marks a hole that the compiler fills in. Section 2.5 says with what.
- In the column "Found by", `P` marks a parser row and `L` a lexer row. `C` marks a checker row and names its finder, or "own" for a row that is its own diagnostic.
- In the column "Fix", "two fixes: A; B" names two fixes of one diagnostic, in this order. "none" means that the row has no fix.
- In the column "Safe", "yes" means that the fix is safe, "no" that it is not, and "-" that the row has no fix. "yes when ..." means that the fix is safe only under that condition, and not safe otherwise. With two fixes, the cell says which one is safe.
- In the tables "Samples", the column "TypeScript" holds the form and the column "Canoa after the fix" the text after the fix. "by hand:" marks the Canoa text of a row with no fix: the form that the message names, written by the author. A sample of several lines is a pair of fenced blocks; the first line of the TypeScript block is the comment `// <key>`.
- Section numbers of other chapters are written as "`grammar.md`, section 9.4".

## 2. The rules of the table

### 2.1 The fields of a row

Each row has these fields (SYN14):

| Field | Content |
| --- | --- |
| Key | The stable name. Section 2.9 gives its form. |
| Group | The section of this chapter that holds the row: declarations, types, statements, expressions, operators, classes and objects, modules, async, errors, numbers, strings, arrays and collections, JSON and console, tooling habits. |
| TypeScript form | The TS forms of the row, in TypeScript syntax. |
| Found by | The finder and the shape: for a parser row the node kind of `grammar.md`, section 9.4; for a checker row the finder and the condition on the types or the names. |
| Message | One short sentence that says what Canoa has, then the Canoa form (SYN14, rule 1). |
| Fix | The exact edit, or "none". A row can have two fixes; then the column names both, and at most one of them is safe. |
| Safe | Whether the fix is safe (section 2.6). |
| Sample | One TypeScript text and the Canoa text after the fix. |

The table is complete: a TS form that has no row here gets the ordinary diagnostic of the chapter that finds it. A new row needs all fields, a sample, its cases (section 2.8) and an entry on the page of section 20.

### 2.2 Parser rows and checker rows

Which step finds a row is a fact of the foundation chapters, not of the evidence (SYN14; ruling R1-083):

1. The lexer rows are `ts-single-quote` (`grammar.md`, section 3.6, CD-grammar-9) and `ts-regex` (`grammar.md`, section 3.10).
2. The parser rows are exactly the keys of the table of `grammar.md`, section 9.4, that are TS forms: `ts-function`, `ts-function-value`, `ts-var`, `ts-multi-binding`, `ts-class`, `ts-interface`, `ts-modifier`, `ts-export-default`, `ts-import-type`, `ts-type-template`, `ts-record-type` (the shape `{ [key: K]: V }`), `ts-intersection`, `ts-type-param-default`, `ts-pattern-default`, `ts-pattern-rest`, `ts-no-parens`, `ts-no-braces`, `ts-for-c`, `ts-for-in`, `ts-for-await`, `ts-do-while`, `ts-switch`, `ts-throw`, `ts-try-catch`, `ts-finally`, `ts-bare-block`, `ts-pre-increment`, `ts-assign-value`, `ts-compound-assign`, `ts-strict-equal`, `ts-typeof`, `ts-instanceof`, `ts-in`, `ts-delete`, `ts-as`, `ts-generic-lambda`, `ts-unary-power`, `ts-unary-plus`, `ts-lambda-parens`, `ts-lambda-record`, `lambda-parameter`, `lambda-result-type`, `ts-tagged-template`, `ts-ternary-dot`, `ts-arm-comma` and `ts-for-assign`.
3. Every other row is a checker row. Some forms that the evidence marks as parser forms are checker rows, because the grammar takes them as wider forms (`grammar.md`, section 9.4, the paragraph "Wider forms that the checker reports"): `ts-let-empty`, `ts-param-type`, `ts-import-default`, `ts-top-level`, `ts-test-call`, `ts-for-let`, `ts-new`, `ts-this`, `ts-export-star`, `ts-union`, `ts-literal-union`, `ts-nullable` and `ts-unsigned-shift`.
4. Two rows have shapes of both kinds. `ts-record-type`: the parser finds `{ [key: K]: V }` in a type, and the checker finds `Record<K, V>` (`grammar.md`, section 11.4); both shapes have one message. `ts-as`: the parser finds `<T>x` and `x as const`, and the checker finds `x as T` on a Canoa value through `as-on-canoa-value` (`types-and-checking.md`, section 4.10); each line has its own message. A parser shape has the code of the row, and a checker shape the code of its finder (`diagnostics.md`, section 6.5, rules 1, 3 and 4). Each shape has its own case (section 2.8).

The place of a key in these lists does not change its code (`diagnostics.md`, section 6.5, rule 6).

The table of `grammar.md`, section 9.4, also holds `reserved-later` for `defer`, `loop-statement`, `fn-expression-body` and `type-without-eq`. These are not TS forms. They are errors of `grammar.md`, section 11.2, and not rows of this table (section 19).

### 2.3 How a parser row becomes a node

A parser row never stops the parse (SYN14, rule 2; TOOL6). `grammar.md`, section 9.4, gives the node of each parser row. This section adds what the table needs.

1. **The node.** The parser builds the node that `grammar.md`, section 9.4, names for the row: a mapped node, a grammar node, or an opaque `TsForm`. The checker checks a mapped node and a grammar node as Canoa. It gives a `TsForm` the error type and checks no node inside it; a name that a `TsForm` declares has the error type (`grammar.md`, section 9.1, rule 4; CD-grammar-36).
2. **The diagnostic.** The parser reports one diagnostic for the row. Its name is the key, and its code is the code of the key in `diagnostics.md` (section 2.9). The message and the fixes are those of the row.
3. **The primary span.** The span covers the tokens of the form that are not Canoa. For a row whose form is one word or one operator (`function`, `var`, `===`, `typeof`, `in`, `**=`), the span is that token. For an opaque form with a block (`ts-class`, `ts-switch`, `ts-for-c`, `ts-try-catch`), the span runs from the first token of the form to the last token before its first `{`; for `ts-bare-block`, whose first token is `{`, the span is that `{`. For any other row, the span covers the part that the fix changes: the head without parentheses for `ts-no-parens`, the statement without braces for `ts-no-braces`, `= value` for `ts-pattern-default`. For such a row without a fix, it covers the tokens that the parser puts into the `TsForm` or the `ErrorNode` of the row, or else the whole form. (CD-tsforms-1)
4. **One form, one diagnostic for each row.** A form gives one diagnostic for each row whose shape it holds. `export default function f() {}` gives `ts-export-default` and `ts-function`, because each word is one mistake with its own fix. The attributes, the marks and the words `export`, `abstract` and `declare` before the first word of an opaque item belong to its `TsForm`, in any order, and give no row (`grammar.md`, section 9.4). So `@Component({ selector: "app" }) export class AppComponent { }` and `export @Component({ selector: "app" }) class AppComponent { }` give only `ts-class`. The tokens inside a `TsForm` give no other diagnostic.
5. **The fix uses the tree only.** The fix of a parser row is computed from the tree of the file and its text, never from a type or a summary, because the parser computes it. A fix that would need the declaration of a name searches the tree of the same file for it. When the name is not declared in the file, the row has no fix. (CD-tsforms-2)

### 2.4 How a checker row is reported

1. **The finder reports the row.** A checker row with a finder is a refinement of that finder. When the finder finds an error, it tests the shapes of the checker rows that name it, in the order of the tables of this chapter. When a shape holds, the finder reports one diagnostic with its own name and code, and with the message and the fixes of the row in place of its general message and fixes. When no shape holds, it reports its general message. (SYN14, rule 6; CD-tsforms-3)
2. **The finder messages.** `types-and-checking.md`, section 17.1, already says this for `unknown-name`, `unknown-type`, `unknown-member`, `as-on-canoa-value` and `new-on-canoa-value` ("the message of the row of SYN14"). Where the Message cell of a row is the general message of its finder (`this-keyword`, `for-let`, `top-level-statement` in `ts-top-level`, `union-type` in `ts-union`, `exported-lambda`, `missing-result-type`, `missing-parameter-type` in `ts-param-type`, `division-gives-float`, `start-as-float`, `string-index`, `map-index`), the row repeats that message and adds nothing. Where it differs, the message of the row replaces the general message by point 1. This holds for every finder: `binding-without-value` (`ts-let-empty` adds the form without a written type), `not-a-place` (`ts-pattern-assign`, `ts-length-zero`), `duplicate-name` and `duplicate-member` (`ts-overload`), `prelude-only-form` (`ts-decorator`), `bit-operator-types` (`ts-bit-int`, `ts-bit-trunc`), `type-mismatch` (`ts-sort-float`, `ts-string-replace-function`), `module-not-found` (`ts-import-folder`, `ts-import-extension`), `argument-count` (`ts-console` for `print(a, b)`, `ts-string-position-argument`, `ts-string-split-limit`), `try-error-type` (`ts-try-error`) and the others.
3. **Own rows.** A checker row whose "Found by" says "own" is a diagnostic of its own. Its name is the key, its code is a CN2xxx code of `diagnostics.md`, and this chapter gives its condition. The own rows are `ts-floating-call`, `ts-await-sync`, `ts-then`, `ts-index-of`, `ts-import-default`, `ts-export-star` and `ts-string-split-empty`. The step that finds an own row is step 3, except `ts-import-default` and `ts-export-star`, which step 2 finds, because they need the summaries of other modules (CD-grammar-31). Each own row exists because no finder of another chapter reports its form: `ts-index-of` and `ts-string-split-empty` are legal or unnamed forms with a known wrong result, and no finder of another chapter reports the async forms; `types-and-checking.md`, section 11.5, and `execution.md`, section 7.1, cite these rows. (CD-tsforms-24) A comparison `xs.indexOf(x) >= 0`, `> -1` or `< 0` is not an own row: its left operand is an `int?`, so `optional-compare` finds it (`types-and-checking.md`, section 6.6), and the row is `ts-index-of-compare`. (SYN14, rule 6)
4. **Names of the user win.** A row of a TypeScript name applies only where the lookup fails. A module that declares or imports `parseInt`, `console` or `Partial` uses its own declaration, and no row applies (`types-and-checking.md`, section 3.3: a declaration hides a prelude name, and a TypeScript name is no name of Canoa).
5. **Foreign values.** No row applies to a member of a foreign value, to a name from a `ts:` import, or to `new` and `as` on a foreign value (FFI5a, FFI7; `prelude-and-std.md`, section 15). `console.error(x)` with `import { console } from "ts:global"` is a foreign call.
6. **The span of a name row.** When a row has the form `N.m(args)`, `N.m` or `N(args)` with a name `N` that the lookup does not find (`JSON.parse(s)`, `Number.isNaN(x)`, `parseInt(s)`), the diagnostic covers the whole call or member access, so that the fix can replace it. The tokens inside give no second diagnostic. (CD-tsforms-4)
7. **One mistake, one diagnostic.** A checker row gives its expression the error type (`types-and-checking.md`, section 2.2), so a use of the result gives no second diagnostic.

### 2.5 Messages

1. A message is one short sentence that says what Canoa has, then the Canoa form, after a colon or in a second short sentence (SYN14, rule 1). It ends with a period. No message says "unexpected token".
2. Where a row repeats the message of a finder of another chapter, that text is the message, as that chapter writes it.
3. The holes follow `diagnostics.md`, section 5.2: a name hole holds the name, a type hole (`<T>`, `<E>`, `<A>`, `<type>`, `<enum>`) the type, and a source hole (`<x>`, `<s>`, `<call>`, `<head>`) the source text of that part, with each run of white space and line ends replaced by one space. A word hole (`<word>`, `<op>`, `<binop>`, `<member>`) holds the word or operator as the form writes it, or as the row says (`<binop>` is `**`, `&&` or `||`). When a source text is longer than 40 scalars, the message writes the bare name of the hole in its place (`x`, `xs`, `s`, `call`). When the program holds no text for a hole, the message also writes its bare name: `<Name>` of `ts-union` is the declared name only when the union is the whole right side of a `type`, and is `Name` elsewhere. (CD-tsforms-5)
4. A row may add a note (TOOL5). The Message cell gives it after the words "a note" (section 1.2). A note holds what the message has no room for: a stage ("`std:random` comes in a later release"), or a difference of meaning.
5. A message never names a form that does not exist in 0.1 as if it existed. A form of a later stage is named with its stage.

### 2.6 Fixes and the mark "safe"

**The parts of a fix.** A fix is a title, a list of text edits and the mark "safe" (TOOL5; `../toolchain/architecture.md`, section 5.5). The title is "Write `<new text>`" for an edit that writes one short form, and a short imperative sentence otherwise ("Move the statements into `main`"), with no full stop (`diagnostics.md`, section 4.1, rule 4). No two edits of one fix conflict (TOOL5; section 2.7, step 4), and the edits stay in the file of the diagnostic.

**Rules for every fix** (CD-tsforms-6):

1. **Parentheses.** When a fix writes an expression in the place of another, and the old expression was an operand of an operator, a receiver of a postfix, or the operand of `as`, `is`, `await`, `try` or `spawn`, the fix writes the new expression in parentheses unless it is a primary or postfix expression (`grammar.md`, section 6, level 1), or a prefix expression in the place of the operand of `await`, `try` or `spawn` (level 2 is right-associative: `try await f()` is `try (await f())`). When a fix moves an expression into an operand position (`Math.pow(a, b)` becomes `a ** b`), it writes that expression in parentheses unless it is a primary or postfix expression. When a fix writes a type `T` before `?` or `[]`, it writes `T` in parentheses when `T` is a function type, a union or an intersection. `canoa fmt` keeps parentheses as written (`grammar.md`, CD-grammar-40).
2. **Imports.** When a fix writes a name of a `std` module that the file does not import, the fix also inserts `import * as <m> from "std:<m>"` as a new line after the last `import` of the file, or before the first item when the file has no import (MOD1). When the import line would start where another edit of the same fix starts, the fix joins the two into one edit, with the import line first. When the file already has a name `<m>` that is not that module, the row has no fix.
3. **Text.** A fix copies each part that it keeps byte for byte, comments included. It never deletes a comment: when an edit would delete one, the row has no fix. It writes new text with single spaces, as `canoa fmt` would write it on one line. When a fix deletes a word that stands before the rest of its form (`readonly`, `default`, `type`, `new`), it also deletes the spaces and tabs after the word. When it deletes a part that ends a form (`= 10` in a pattern, `= int` in a type parameter, `as const`, `as T`), it also deletes the spaces and tabs before the part.
4. **Strings.** When a fix writes a string literal from a single-quoted TypeScript string, it writes it in double quotes, as the fix of `ts-single-quote` does.
5. **No fix.** A row has no fix when the right Canoa form needs a choice that the text does not show, or a name or a value that the text does not hold. The message then names the form.
6. **New names.** A fix that declares a new name (the loop variable of `ts-array-fill`, the parameter of `ts-sort-float`) takes the first of `<n>`, `<n>2`, `<n>3`, ... that is not a name in scope at the edit and not an identifier of the replaced text, where `<n>` is the name that the row gives.

**The test of "safe".** A fix is safe when all of these hold (CD-tsforms-7):

1. **One form.** Canoa has exactly one form for what the TypeScript text says, and the fix writes it. No choice of the author is needed.
2. **Same reading.** For a mapped row, the text after the fix parses to the tree that the parser built for the row, so the checker reads the fixed text as it read the form. For a checker row, the fixed part has the type that the checker would have given the form if the form were legal, and no type of an expression outside the edited span changes.
3. **Same result.** For every input on which the TypeScript text, run as TypeScript, and the fixed text, run as Canoa, both end without an exception or a trap, they give the same result. The one exception is a difference that the language has for every program and that the message or a note of the row names: equality by content (VAL10), the copy of a value (VAL1), one absent value `null` (TYP4).
4. **Nothing lost.** The fix deletes no expression, no type and no comment that the author wrote. It deletes only TypeScript words, names, operators and punctuation that Canoa does not have, and a type that only repeats the type that the checker gives its expression (`as T` on a value of type `T`, section 6.1, rule 2).
5. **Idempotent.** After the fix, the same row does not apply at the same place, and a second run of `canoa fix` changes nothing there.

A fix that does not meet all five is not safe. It is still offered in the editor, and `canoa fix` does not apply it. The Safe cell of a line gives the result of the test. Where a checker row replaces the fixes of its finder (section 2.4, point 1), the mark of the row holds, also where `types-and-checking.md`, section 17, does not mark the general fix of the finder safe. Examples: the fix of `lambda-result-type` removes a written type, so it is not safe (`grammar.md`, section 11.4); the fix of `ts-strict-equal` is safe, and its message names equality by content.

### 2.7 `canoa fix` and the editor

`canoa fix [files]` applies every safe fix (TOOL5). `../toolchain/cli-and-projects.md`, section 4.10, gives its command line. Its work is this algorithm (CD-tsforms-8):

1. **The files.** The files that the command names, or every source file of the root package when it names none. Only fixes in these files are taken.
2. **Check.** Run steps 1 to 3 on the project, as `canoa check` does without its named stages (TOOL2).
3. **Collect.** For each file of step 1, collect the safe fixes of the diagnostics of that file; a diagnostic has at most one (`diagnostics.md`, section 4.1, rule 6). Leave out every fix that edits a top-level item, or an import, with one of these errors: `unterminated-string`, `unterminated-template`, `unterminated-comment`, `statement-end`, `expected-token`, `expected-expression`, `expected-type`, `expected-pattern`, `exit-place`. There the parser had to guess what the author meant, so a fix could delete code that the repair needs. The other items of the file are fixed. (CD-tsforms-29) Sort them by the smallest start offset of their edits, then by the order of their diagnostics: path, position, code (TOOL12).
4. **Take.** Walk the sorted list. Take a fix when none of its edits conflicts with an edit of a fix taken before in this round; skip it otherwise. Two edits conflict as TOOL5 says (`TextEdit::conflicts`, `../toolchain/architecture.md`, section 5.5): they are in one file, and they start at one offset, or one starts at a byte that the other replaces. So two edits whose spans share a byte conflict, and so does an empty edit at the start of a replaced range or inside it. An empty edit at the end of a replaced range does not conflict, and edits of two files never do. A fix inside a `TsForm` and a fix that replaces that `TsForm` therefore never meet in one round.
5. **Apply.** In each file, apply the taken edits in the order of their start offsets, from the largest to the smallest, each at its offset in the text of this round, and write each changed file.
6. **Repeat.** When this round took no fix, stop. When 16 rounds took fixes, run step 2 once more and stop. Otherwise go to step 2. A fix that was skipped, or that a fix of this round makes possible, is taken in a later round, so nested forms (`ts-multi-binding` inside `ts-var`) converge.
7. **Report.** Print the diagnostics of the last check and the number of applied fixes, as `../toolchain/cli-and-projects.md`, section 4.10, step 7, writes them. The exit code is the code of TOOL5 for those diagnostics.

`canoa fix` applies a fix also in a file that has a syntax error, because a parser row is a syntax error and its fix is the point of the command. It does not run `canoa fmt`; a user runs it after. It never applies a fix that is not safe.

**The editor** (TOOL7). The language server offers each fix of a diagnostic as a quick-fix code action, with the title of the fix. A safe fix is the preferred action of its diagnostic. The server also offers the source action `source.fixAll.canoa`, which runs steps 2 to 6 above on the one file, in memory, and returns the edits. The VS Code extension sets `"editor.codeActionsOnSave": { "source.fixAll.canoa": "explicit" }` as the default for the language `canoa`, so a save after a paste converts the pasted TypeScript in one step (SYN14, rule 3). `../toolchain/editors-and-lsp.md` gives the protocol. (CD-tsforms-9)

### 2.8 The test of a row

Each row has a test:" to the end of the paragraph "The first case of each row holds its sample. ...", with the text below. Rule 1 and step 1 keep their text. The first three sentences of rule 3 and the first sentence of rule 4 keep their text. Rule 5 is new and holds the content of the old last paragraph, which is deleted.

Each row has a test: the TypeScript text, the message, the text after each fix and the mark "safe" (SYN14, rules 3 and 4). The test is a set of `check` cases of TEST2, each a folder of its own (CD-tsforms-10):

```text
tests/check/syntax-<key>/
  case.cn            the TypeScript text in a Canoa module, with a mark //~ on each line where a diagnostic starts
  expected.message   the message of the diagnostic of the row, then each of its notes on a line of its own
  expected.fixed     the plain text of case.cn after the first fix of that diagnostic; absent when it has no fix
  expected.fixed2    the plain text of case.cn after its second fix; present only when it has two fixes
  expected.safe      one line, 1 or 2: the number of its safe fix; absent when no fix of it is safe
```

1. **The name.** A check case name starts with its area and `-` (`../toolchain/testing.md`, section 4.1, CD-testing-5). Every case of a row has the area `syntax`, the area of the SYN decisions (`../toolchain/testing.md`, section 5.4), so a key gives the folder `syntax-<key>`.
2. **The cases of a row.** A row has one case for each of its lines. A line has further cases of these kinds:
   1. **The second shape.** `ts-record-type` has one case for each of its two shapes: case 1 holds `Record<K, V>`, and case 2 holds `{ [key: K]: V }`.
   2. **The texts of a cell.** A Message cell can give a text for some forms only: a template for each of several forms, a sentence "also" or "with the form", or a note (section 1.2). Each such text has a case. The case of the line holds the form that its sample shows, or the first form of the cell when the line has no sample. A further case holds each other form, in the order of the cell. A note that the cell gives for every form needs no case of its own.
   3. **The mark "safe".** When the cells Fix and Safe of a line give a safe fix for some forms, and a fix that is not safe or no fix for other forms, the cases of the line hold a form of each kind. When the cases above hold forms of one kind only, a further case holds a form of the other kind.

   A row with one case has the folder `syntax-<key>`. A row with more cases has the folders `syntax-<key>-1`, `syntax-<key>-2`, ..., with no gap. First comes the case of each line, in the order of the table. Then come the further cases, in the order of the lines, and for one line in the order of this list. A key never ends with a digit (section 2.9), so these names never meet the name of another key.
3. **The marks.** A mark names the code or the name of each diagnostic of the case (`../toolchain/testing.md`, section 4.2). A checker row with a finder is marked with the name of its finder, because its diagnostic has the code of the finder. The case holds the declarations that the form needs (a `fn` around a statement, the type `Todo`), so that the diagnostics of the build are exactly those of the marks (`../toolchain/testing.md`, section 4.3). The **plain text** of `case.cn` is its text with each mark, and the spaces and tabs before the mark, removed. The runner builds the case from the plain text and reads the marks from `case.cn`. A mark ends its line, so every diagnostic keeps its line. A fix never deletes a comment (section 2.6, the rules for every fix, rule 3), and the mark of a form such as `ts-switch` or `ts-class` stands inside the text that its fix replaces. In the plain text, the fix exists.
4. **Other files.** A row that needs another module (`ts-import-default`, `ts-export-star`, `ts-import-folder`, `ts-import-extension`) holds it as another `.cn` file of the folder, or in a subfolder for `ts-import-folder`. The files `expected.message`, `expected.fixed`, `expected.fixed2` and `expected.safe` have no extension `.cn` or `.canoa`, so they are not modules of the case. A case with `expected.fixed2` and no `expected.fixed` is an error of the case. So is an `expected.safe` whose text is not `1` or `2` and a line feed, or that names a fix that has no file.
5. **The samples.** Sample i of a row, in the order of `TS_SAMPLES`, stands in case i. So the samples of a row follow its lines: a line with a sample never follows a line without one, and a sample after the samples of the lines shows a further case (the second sample of `ts-tagged-template` shows the tag `String.raw`). The code of a cell is the text of its first code span, inside its backticks, without the spaces at its two ends. A cell with no code span, such as "the line is removed", has no code. The code of a block is the block without its line `// <key>`. The code of the TypeScript sample stands in the plain text of `case.cn`. The code of the Canoa sample stands in `expected.fixed`, which also holds an import that the fix inserts. Each line of a block starts a line of the file, so a case that puts a block in a `fn` does not indent it. A TypeScript sample holds its form once, so that the first fix gives the whole Canoa sample. A sample leaves out the declarations around the form that the case needs. A sample marked "by hand:" belongs to a line with no fix; its Canoa text is not a file of the case.

The runner `canoa_conformance` runs each case in these steps (`../toolchain/testing.md`, section 4.5). It builds the case with the plain text of `case.cn` in place of that file (rule 3). In steps 2 to 6, the text of `case.cn` is its plain text.

1. Check the folder as TEST2 says (`../toolchain/testing.md`, sections 4.2 and 4.3).
2. Find the diagnostic of the row: the first diagnostic of `case.cn`, in the order of TOOL12. Its code must be the code of the key (`diagnostics.md`, section 6.5), or the code of a finder that the cell Found by of a line of the row names. That cell names a finder as a name of the code table in a code span, other than a key, or as X1 to X6 written as a word. The text of the diagnostic is its message as the compiler prints it (`diagnostics.md`, section 5.3), then, for each of its notes in order, a line feed and the note. Compare that text with `expected.message`, byte for byte, without the line end at the end of the file.
3. When `expected.fixed` exists, apply the first fix of that diagnostic to `case.cn`, and compare the result with `expected.fixed`, byte for byte. When `expected.fixed2` exists, apply the second fix to `case.cn`, and compare the result with `expected.fixed2` in the same way. The diagnostic has as many fixes as the case has of these two files. When `expected.safe` exists, the fix that it names must have the mark "safe", and no other fix may have it. When it does not exist, no fix may have the mark.
4. When a fix of step 3 is safe, check the folder with its fixed text in place of `case.cn`. No diagnostic with the code of step 2 may start in the fixed text between the start of the first edit and the end of the last edit of the fix (section 2.6, the test of "safe", point 5).
5. When the code of step 2 is the code of the key, and the row is a parser row (section 2.2, point 2), the tree of `case.cn` must hold a node of a kind that `grammar.md`, section 9.4, names for the row, whose span holds the primary span of the diagnostic.
6. When the case holds a sample (rule 5), the plain text of `case.cn` must hold the code of the TypeScript sample as a run of bytes. `expected.fixed` must hold the code of the Canoa sample in the same way, unless the Canoa cell is marked "by hand:" or has no code.

### 2.9 Keys, codes and the table in the compiler

1. **Keys.** A key is lower-case ASCII letters, digits and `-`, and does not end with a digit. It starts with `ts-`, except `lambda-parameter` and `lambda-result-type`, which `grammar.md` names (section 11.4). A key never changes after a release, and a removed key is never used again. The keys of the evidence (`canoa-specs/survey/critique-ts-developer-experience.md`, section 4.5) stay, with one exception: its row `ts-string-old` is split into `ts-string-substring`, `ts-string-replace`, `ts-string-split-empty` and `ts-string-charcodeat`, because each has its own fix. (CD-tsforms-11)
2. **Codes.** Each lexer row, parser row and own checker row has one code in `diagnostics.md`: CN1501 to CN1799 for the lexer and the parser, CN2701 to CN2999 for the own checker rows (`diagnostics.md`, section 6.5). A checker row with a finder has the code of its finder. So the code names the diagnostic, and the message names the row.
3. **The table in the compiler.** The table is a set of statics in `canoa_base`, the module `ts_forms` (CD-tsforms-12). One entry of `TS_LINES` is one line of a table of sections 3 to 16, and each of its text fields is the cell as written (section 1.2). One entry of `TS_SAMPLES` is one line of a table "Samples", or one pair of fenced blocks. The structs are named `TsLine` and `TsSample`, so that no name meets the node kind `TsForm` of the grammar:

```rust
// crates/canoa_base/src/ts_forms.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TsGroup {
    Declarations, Types, Statements, Expressions, Operators, ClassesAndObjects, Modules,
    Async, Errors, Numbers, Strings, ArraysAndCollections, JsonAndConsole, ToolingHabits,
}

/// One line of a table of sections 3 to 16; each text is the cell as written.
pub struct TsLine {
    pub key: &'static str,      // the cell "Key" without its backticks
    pub group: TsGroup,         // the section of the table
    pub form: &'static str,     // "TypeScript form"
    pub found_by: &'static str, // "Found by"
    pub message: &'static str,  // "Message": the templates in double quotes, and when each applies
    pub fix: &'static str,      // "Fix", or "none"
    pub safe: &'static str,     // "Safe": "yes", "no", "-" or "yes when ..."
}

/// One sample of a row.
pub struct TsSample {
    pub key: &'static str,        // the key of the row
    pub label: &'static str,      // the text in parentheses after the key in the cell "Key", or ""
    pub typescript: &'static str, // the cell "TypeScript", or the block without its line `// <key>`
    pub canoa: &'static str,      // the cell "Canoa after the fix", or the block
    pub block: bool,              // true for a pair of fenced blocks
}

/// In the order of the tables of `spec/language/typescript-forms.md`.
pub static TS_LINES: &[TsLine] = &[];
/// In the order of the samples of `spec/language/typescript-forms.md`.
pub static TS_SAMPLES: &[TsSample] = &[];
/// The rows of section 17: the cells "TypeScript form", "Canoa" and "Decision".
pub static SAME_FORMS: &[[&str; 3]] = &[];
/// The rows of section 18: the cells "Form", "TypeScript", "Canoa" and "Decision".
pub static OTHER_MEANING: &[[&str; 4]] = &[];
```

`canoa_syntax` and `canoa_check` take the templates of a line from `TS_LINES`, so a message has one source: the templates of a line are the texts in double quotes of its `message` cell, in order, with `\"` read as `"`. The code that finds the row picks the template of its form by the text of the cell. The fix is code in the crate that finds the row. A unit test of `canoa_base` checks that each key is well formed (point 1), that the lines of one key stand next to each other in one group, that each key has a sample and each sample the key of a line, that the double quotes of each `message` cell pair up, and that no hole `<x>` of a cell stands outside a code span. The runner `canoa_conformance` checks that each key has its case folders (section 2.8; `../toolchain/testing.md`, section 4.5, item 4), because only the host layer reads files. The page of section 20 is printed from these statics.

## 3. Declarations

Functions, bindings and patterns (SYN1, SYN3, SYN4, SYN11, TYP8).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-function` | `function name(...) { ... }` as an item or a statement, also after `export` and `async` | P: mapped, a `FnDecl` that starts with `function` | "Canoa declares a function with `fn`: `fn <name>(...) { ... }`." | replace `function` with `fn` | yes |
| `ts-function-value` | `function (...) { ... }` or `function name(...) { ... }` where an operand starts, also after `async` | P: mapped, a `LambdaExpr` that starts with `function` | "A function value is a lambda: `(<params>) => { ... }`." | when the form has no type parameters: delete the text from `function` to the `(` of the parameters (the word, the name and the white space), and replace the text between the `)` of the parameters and the `{` of the block (white space, and `:` with the result type) with ` => ` | yes when the form has no result type and its name, if any, is not used in its body |
| `ts-var` | `var x = ...` | P: mapped, a `LetDecl` that starts with `var` | "Canoa declares a variable with `let`, or with `const` when it never changes: `let <name> = ...`." | replace `var` with `let` | yes |
| `ts-multi-binding` | `let a = 1, b = 2`, `const a = 1, b = 2` (SYN3) | P: mapped, one `ConstDecl` or `LetDecl` for each binding | "One `const` or `let` declares one name: write `<word> <name> = ...` on a line of its own." | replace each `,` between two bindings, with the white space after it, by a line end, the indentation of the declaration, and the attributes, the visibility and the word of the first binding | yes |
| `ts-let-empty` | `let x: T` and `let x` with no value (SYN3) | C: `binding-without-value` | "`<name>` needs a value: `let <name>: <T> = ...`." With no written type: "`<name>` needs a value: `let <name> = ...`." | none | - |
| `ts-param-type` | `fn f(a, b)`: a parameter of a `fn` with no type | C: `missing-parameter-type` | "A parameter of a `fn` writes its type: `<name>: T`." | none | - |
| `ts-no-result-type` | a `fn` that returns a value and writes no result type (TYP8) | C: `missing-result-type` | "`<name>` returns a value. Write its result type: `fn <name>(...): <T>`." | insert `: <T>` after the parameter list, `<T>` the type of the returned value | no |
| `ts-exported-lambda` | `export const f = (x) => ...`, also with a written function type (SYN4) | C: `exported-lambda` (step 1) | "An exported function is written with `fn`: `export fn <name>(...) { ... }`." | replace the binding with `fn <name>(<params>)`; an expression body `e` becomes `{ return e }`; when the `const` writes a function type, write its result type after the parameters, and its parameter types on the parameters that write none | no |
| `ts-param-assign` | `text = text.trim()` where `text` is a parameter | C: `assign-to-read-only`, the root of the place is a read-only parameter | "`<name>` is a parameter, and parameters are read-only. Write `&<name>` to change the caller's value, or copy it: `let t = <name>`." | insert `&` before the parameter in the signature | no |
| `ts-pattern-default` | `{ size = 10 }`, `[a = 0]` in a pattern (SYN1) | P: mapped, the pattern without the default; the `=` and the value are an `ErrorNode` in it | "A pattern has no default; Canoa puts it on the field of the record type, `<field>: T = <value>`, or reads the field with `?? <value>`." | delete the `=` and the value | no |
| `ts-pattern-rest` | `[first, ...rest]`, `{ a, ...others }` in a pattern (SYN1) | P: opaque, in the place of the entry; the `TsForm` declares the name | "A pattern has no rest: read the fields by name, and for an array write `xs[0]` and `xs.slice(1)`." | none | - |
| `ts-pattern-assign` | `[a, b] = [b, a]`: a tuple literal on the left of `=` (SYN1) | C: `not-a-place`, the left side is an `ArrayExpr` | "The left side of `=` is one place: swap two elements with `xs.swap(i, j)`, or keep the old value in a `const`: `const old = <a>`." | none | - |
| `ts-overload` | two or more declarations of one function, all but one without a body (SYN15) | C: `duplicate-name`, or `duplicate-member` for the functions of one type; each declaration of the name in the scope is a `fn` (also one read from `ts-function`), and at most one has a body; one diagnostic, at the second declaration in source order, and none at the later ones | "Canoa has no overloads: write one `fn` with an options record, or one `fn` for each form with a name of its own." | when exactly one declaration has a body: delete each declaration without a body, with the white space and the line end after it | no |

Notes on the rows:

- `ts-function`: `async function` becomes `async fn`, and `export function` becomes `export fn`. A `function` inside a block becomes a local `fn`, which the checker reports as `local-fn` until SYN19 comes (**[next]**). A `function` without a body gives `ts-function` and no `missing-body` (`grammar.md`, section 5.4, rule 4). After the fix it is a `fn` without a body, for which step 1 reports `missing-body`, with two more exceptions, so that one mistake gives one diagnostic: when the same list of items holds another `fn` of the same name, the form is `ts-overload`; when `declare` stands before the `fn`, the form is the `declare` line of `ts-modifier`, whose fix writes `extern` (section 8). A list of items is the top level outside `#if`, the items directly in one branch of an `#if`, or the body of one `impl` outside `#if`. (CD-tsforms-26)
- `ts-var`: a `let` belongs to its block, and a TypeScript `var` belongs to its function. A use of the name outside the block is then the error `unknown-name`, never a silent change, so the fix is safe. In the head of a `for`, `var` is the row `ts-for-let`, not this row (`grammar.md`, section 5.7, rule 2).
- `ts-multi-binding`: in `let a, b = 2` each binding keeps what it has, so the fix writes `let a` and `let b = 2`, and the checker then reports `binding-without-value` for `a`.
- `ts-param-assign`: the fix writes the first form of the message. The callers in other files then need `&`, so the fix is not safe. To keep the caller's value, copy the parameter into a `let` with another name by hand.
- `ts-overload`: a `fn` without a body and a `fn` of the same name in two lists of items, such as two branches of an `#if`, are no `ts-overload` for step 1. The bodyless one gets `missing-body`. The duplicate error comes too only when their configuration sets overlap.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-function` | `function add(a: int, b: int): int { return a + b }` | `fn add(a: int, b: int): int { return a + b }` |
| `ts-function-value` | `xs.forEach(function (x) { print(x) })` | `xs.forEach((x) => { print(x) })` |
| `ts-var` | `var count = 0` | `let count = 0` |
| `ts-let-empty` | `let total: int` | by hand: `let total: int = 0` |
| `ts-param-type` | `fn show(n) { print(n) }` | by hand: `fn show(n: int) { print(n) }` |
| `ts-no-result-type` | `fn twice(n: int) { return n * 2 }` | `fn twice(n: int): int { return n * 2 }` |
| `ts-exported-lambda` | `export const twice: (n: int) => int = (n) => n * 2` | `export fn twice(n: int): int { return n * 2 }` |
| `ts-param-assign` | `fn clean(text: string): string { text = text.trim(); return text }` | `fn clean(&text: string): string { text = text.trim(); return text }` |
| `ts-pattern-default` | `const { size = 10 } = options` | `const { size } = options` |
| `ts-pattern-rest` | `const [first, ...rest] = xs` | by hand: `const first = xs[0]; const rest = xs.slice(1)` |
| `ts-pattern-assign` | `[a, b] = [b, a]` | by hand: `const old = a; a = b; b = old` |

```typescript
// ts-multi-binding
let low = 0, high = 10
```

```canoa
let low = 0
let high = 10
```

```typescript
// ts-overload
fn label(n: int): string
fn label(n: int, unit: string): string
fn label(n: int, unit: string = ""): string { return `${n}${unit}` }
```

```canoa
fn label(n: int, unit: string = ""): string { return `${n}${unit}` }
```

The diagnostic stands at the second line. The fix deletes the first two lines; it is not safe, so the author applies it in the editor. With `function` in place of `fn`, each line also gives `ts-function`, whose safe fix `canoa fix` applies.

These check cases (section 2.8, `tests/check/`) test `ts-overload` and the exceptions of CD-tsforms-26:

- three `fn label` lines, two without a body, give only `ts-overload`;
- the same lines with `function` give `ts-function` on each line and `ts-overload`;
- `#if (ts) { fn f(): int } #else { fn f(): int { return 1 } }` gives only `missing-body`;
- `impl Shape { #if (ts) { fn area(self): float } #else { fn area(self): float { return 0.0 } } }` gives only `missing-body`;
- `declare fn f(): int` and `declare const x: int` give only `ts-modifier`;
- `abstract fn f(): int` gives `ts-modifier` and `missing-body`;
- two bodyless `fn area(self): float` lines and one with a body in one `impl` give only `ts-overload`, with the code of `duplicate-member`;
- two bodyless `fn f(): int` lines directly in a branch whose set is empty give only `ts-overload`.

## 4. Types

Type spellings, unions, records and generics (SYN15, TYP1, TYP2, TYP4, TYP5, TYP6, TYP7, TYP10).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-interface` | `interface Name<T> extends ... { a: T; b: U }` | P: mapped, a `TypeDecl` with a `RecordType`; the `extends` list is an `ErrorNode` | "A record type is written with `type`: `type <Name> = { ... }`." With an `extends` list, a note: "A record type has no `extends`: write the fields of `<base>` in it." | when every member is a field and there is no `extends` list: replace `interface` with `type`; insert ` =` after the name, or after the type parameters when there are some; replace each `;` after a field that another field follows with `,`, and delete a `;` after the last field; insert `,` after the last token of a field that ends its line when another field follows; else none | yes |
| `ts-union` | `type X = A \| B` with type members | C: `union-type`, the members are not all literals and are not one type with `null` or `undefined` | "Canoa has no union type. Write an enum: `enum <Name> { ... }`." | the enum of section 4.1 | no |
| `ts-literal-union` | `type Mode = "light" \| "dark"`, `type Bit = 0 \| 1` | C: `union-type`, every member is a string literal type, or every member an `int` literal type | "A set of strings is an enum with raw values: `enum <Name>: string { ... }`." For `int` literals: "A set of numbers is an enum with raw values: `enum <Name>: int { ... }`." | the raw-value enum of section 4.1 | no |
| `ts-nullable` | `T \| null`, `T \| undefined`, `T \| null \| undefined` (TYP4) | C: `union-type`, the members are one type `T` that is not a literal type, and `null`, `undefined` or both | "Canoa has one absent value, `null`, and an optional type is written `T?`: `<T>?`." | replace the union with `<T>?`, with parentheses by rule 1 of section 2.6 | yes |
| `ts-intersection` | `A & B` in a type outside a constraint (SYN15; ruling R1-042) | P: grammar node, an `IntersectionType` | "Canoa has no intersection type; `&` joins capabilities only in a constraint: `<T extends Equatable & Display>`." For two record types, a note: "Declare one record type with the fields of both." | the record of section 4.2 | no |
| `ts-number` | the type `number` | C: `unknown-type` | "Canoa has two number types, `int` for whole numbers and `float` for numbers with a fraction: write `int` or `float`." | two fixes: `int`; `float` | no |
| `ts-boolean` | the type `boolean` | C: `unknown-type` | "The type of `true` and `false` is `bool`." | `bool` | yes |
| `ts-any` | the types `any`, `unknown`, `object` | C: `unknown-type` | "Canoa has no `<name>`: write the type, and for JSON of unknown shape write `json.Value`." | none | - |
| `ts-bigint` | the type `bigint` | C: `unknown-type` | "Canoa has the 64-bit whole-number type `i64`, and `int` holds 53 bits: write `i64`." | `i64` | no |
| `ts-symbol` | the type `symbol`, the value `Symbol(...)` | C: `unknown-type`; `unknown-name` | "Canoa has no symbols: a set of unique values is an enum, `enum <Name> { A, B }`." | none | - |
| `ts-function-type` | the type `Function` | C: `unknown-type` | "A function type writes its parameters and its result: `(x: int) => int`." | none | - |
| `ts-array-type` | `Array<T>` in a type (`prelude-and-std.md`, section 2.2, point 5) | C: `unknown-type`, the name `Array` with type arguments | "An array type is written `T[]`: `<T>[]`." | write `<T>[]`, with parentheses by rule 1 of section 2.6 | yes |
| `ts-readonly-type` | `Readonly<T>`, `ReadonlyArray<T>`, `ReadonlyMap<K, V>`, `ReadonlySet<T>` | C: `unknown-type` | "A `const` binding is read-only as a whole, so a type has no read-only form: write `<plain>`." | write `<T>`, `<T>[]`, `Map<K, V>` or `Set<T>`, with parentheses by rule 1 of section 2.6 | yes |
| `ts-record-type` | `Record<K, V>`; `{ [key: K]: V }` in a type | C: `unknown-type`, the name `Record`; P: opaque, in the place of the type | "A table with keys known at run time is a `Map`: `Map<<K>, <V>>`." | write `Map<<K>, <V>>` | no |
| `ts-type-template` | in a type: `keyof T`, `typeof x`, `T["k"]`, `T[K]`, a template type | P: opaque, in the place of the type | "Canoa has no computed types: write the type by its name, such as `string` or a declared `type`." | none | - |
| `ts-utility-type` | `Partial<T>`, `Required<T>`, `Pick<T, K>`, `Omit<T, K>`, `NonNullable<T>`, `ReturnType<F>`, `Parameters<F>`, `Awaited<T>`, `Exclude<T, U>`, `Extract<T, U>`, `InstanceType<C>` | C: `unknown-type` | "Canoa has no type functions: declare the record type that you need, such as `type TodoPatch = { title?: string, done?: bool }`." | none | - |
| `ts-type-param-default` | `<T = int>` (SYN15) | P: mapped, the `TypeParam` without the default; the `=` and the type are an `ErrorNode` in it | "A type parameter has no default: write `<T>`, and write the type argument where inference cannot find it." | delete the `=` and the type | no |
| `ts-enum-raw` | `enum E { A = "a", B = "b" }` without a raw type (SYN5) | C: `raw-value-enum`, the enum writes no `: string` or `: int`, has no type parameter and no payload, and its variants all have different string literal values or all different `int` literal values | "An enum with raw values names their type: `enum <Name>: string { ... }`." For `int` values: "An enum with raw values names their type: `enum <Name>: int { ... }`." | insert `: string` or `: int` after the name | yes |

The row `ts-undefined` covers the type `undefined` as well as the value (section 6), and `ts-promise` covers `Promise<T>` (section 10).

### 4.1 The enum of `ts-union` and `ts-literal-union`

The fix exists only when the `UnionType` is the whole right side of a `type <Name>` declaration without type parameters. The fix replaces the declaration and keeps its attributes and its visibility. (CD-tsforms-13)

1. **`ts-union`.** Each member is a `PathType` or a primitive type name. The variant of a member is the last Word of its path with its first letter in upper case: `string` gives `String`, `ui.Button` gives `Button`. Its payload is `(value: <member>)`. The fix writes `enum <Name> { <V1>(value: <T1>), <V2>(value: <T2>), ... }` in the order of the members.
2. **`ts-literal-union` with string literals.** The variant name of a literal is its value cut at each scalar that is not an ASCII letter or digit, with the first letter of each part in upper case, and the parts joined. A name that would start with a digit gets the prefix `V`. The raw value is the literal in double quotes. The fix writes `enum <Name>: string { <V1> = "<a>", ... }`.
3. **`ts-literal-union` with `int` literals.** A literal type has no sign (`grammar.md`, section 5.5), so each value is 0 or more. The variant name of a literal is `Value` followed by its value in decimal digits: `7` gives `Value7`, `0x1F` gives `Value31`. The raw value is the literal as written. The fix writes `enum <Name>: int { Value0 = 0, ... }`.
4. **No fix** when a member has another form (a record type, a function type, a mix of literals and types), when two variants get one name, or when a variant name is empty.

The uses of the type then give the errors of an enum: `"light"` where `Mode` is expected is `literal-for-enum`, whose fix writes `.Light`. So the fix is not safe: it changes the meaning of every use.

### 4.2 The record of `ts-intersection`

The fix exists when the `IntersectionType` is the whole right side of a `type <Name>` declaration, and each operand is a `RecordType` or the name of a `type` declaration of the same file whose right side is a `RecordType` without type parameters. The fix replaces the right side with one `RecordType` that holds the `FieldDecl`s of the operands, in the order of the operands, each copied as written, defaults included. When two operands have a field of one name, there is no fix. The record is nominal (TYP2), so a value of an operand type is not a value of the new type, and the fix is not safe. (CD-tsforms-14)

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-interface` | `interface Point { x: float; y: float }` | `type Point = { x: float, y: float }` |
| `ts-union` | `type Id = UserId \| OrderId` | `enum Id { UserId(value: UserId), OrderId(value: OrderId) }` |
| `ts-literal-union` | `type Mode = "light" \| "dark"` | `enum Mode: string { Light = "light", Dark = "dark" }` |
| `ts-nullable` | `let name: string \| null = null` | `let name: string? = null` |
| `ts-number` | `const count: number = 0` | `const count: int = 0` |
| `ts-boolean` | `let done: boolean = false` | `let done: bool = false` |
| `ts-any` | `let data: any = null` | by hand: `let data: json.Value? = null` |
| `ts-bigint` | `let total: bigint = 0` | `let total: i64 = 0` |
| `ts-symbol` | `const id = Symbol("id")` | by hand: `enum Tag { Id }` |
| `ts-function-type` | `let onDone: Function` | by hand: `let onDone: () => void = () => {}` |
| `ts-array-type` | `let names: Array<string> = []` | `let names: string[] = []` |
| `ts-readonly-type` | `fn sum(xs: ReadonlyArray<int>): int { return xs.length }` | `fn sum(xs: int[]): int { return xs.length }` |
| `ts-record-type` | `fn oldest(ages: Record<string, int>): int { return 0 }` | `fn oldest(ages: Map<string, int>): int { return 0 }` |
| `ts-type-template` | `type Field = keyof Todo` | by hand: `enum Field { Title, Done }` |
| `ts-utility-type` | `fn patch(todo: Todo, change: Partial<Todo>): Todo { return todo }` | by hand: `type TodoPatch = { title?: string, done?: bool }` and `change: TodoPatch` |
| `ts-type-param-default` | `type Box<T = int> = { value: T }` | `type Box<T> = { value: T }` |
| `ts-enum-raw` | `enum Align { Left = "left", Right = "right" }` | `enum Align: string { Left = "left", Right = "right" }` |

```typescript
// ts-intersection
type Named = { name: string }
type Aged = { age: int }
type Person = Named & Aged
```

```canoa
type Named = { name: string }
type Aged = { age: int }
type Person = { name: string, age: int }
```

The second shape of `ts-record-type` has the same sample with `{ [name: string]: int }` in place of `Record<string, int>`.
## 5. Statements

Heads, bodies, loops and assignments (SYN3, SYN6, SYN7, VAL6, ERR1).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-no-parens` | `if c { }`, `while c { }`, `for const x of xs { }`, `match x { }` | P: mapped, the statement with that head | "The head of `<word>` takes parentheses: `<word> (<head>)`." | insert `(` before the head and `)` after it | yes |
| `ts-no-braces` | `if (c) f()`, `else f()`, `while (c) f()`, `for (...) f()` | P: mapped, the statement with that body | "The body of `<word>` is a block: `{ ... }`." | insert `{ ` before the body statement and ` }` after it | yes |
| `ts-bare-block` | `{ ... }` at the start of a statement | P: opaque, with the `Block` | "A block stands after `if`, `else`, `while`, `for`, `=>` or a declaration. Remove the braces." | none | - |
| `ts-for-c` | `for (let i = 0; i < n; i++) { ... }` | P: opaque, with the `Block` | "Canoa has no `for` with three parts. Loop over a range: `for (const i of 0..<n) { ... }`, or write a `while`." | the range loop of section 5.1 | no |
| `ts-for-let` | `for (let x of xs)`, `for (var x of xs)` | C: `for-let` | "A loop variable is a copy of the element and cannot be `<word>`." | two fixes: replace `<word>` with `const`; replace `<word>` with `&`, only when the pattern is a name | no |
| `ts-for-assign` | `for (x of xs)` | P: mapped, a `ForStmt` with no word | "A `for` declares its own variable: `for (const <x> of ...)`." With a note: "In TypeScript this loop assigns a variable that is declared before it." | insert `const ` before the pattern | no |
| `ts-for-in` | `for (const k in o) { ... }` | P: opaque, with the expression and the `Block` | "Canoa has no `for ... in`. Loop over the keys of a map, `for (const k of m.keys())`, or over the indexes of an array, `for (const i of 0..<xs.length)`." | none | - |
| `ts-do-while` | `do { ... } while (c)` | P: opaque, with the `Block` and the condition | "Canoa has no `do ... while`. Write `while (true) { ... if (!(<c>)) { break } }`." | the loop of section 5.2 | yes when the body holds no `continue` that targets this loop |
| `ts-switch` | `switch (x) { case a: ... }` | P: opaque | "Canoa has no `switch`. Write `match (<x>) { <pattern> => { ... } }`; an arm never falls through to the next." | the `match` of section 5.3 | no |
| `ts-pre-increment` | `++x` or `--x` as a statement | P: mapped, an `IncrementStmt` | "`++` and `--` stand after the place: `<x>++`." | write `<x>++` or `<x>--` | yes |
| `ts-pre-increment` | `++` or `--` inside an expression: `y = x++`, `f(++i)` | P: opaque, with the operand | "`++` and `--` are statements, and give no value. Write `<x>++` on a line of its own, then use `<x>`." | none | - |
| `ts-assign-value` | `=` inside an expression: `a = b = 0`, `if (x = f())` | P: opaque, with both sides | "An assignment is a statement, and gives no value. Write each assignment on a line of its own." | for an expression statement `a = b = ... = e` whose targets are all names: one assignment for each target, from the last to the first, each on its own line (`b = e`, then `a = b`) | yes when every target is a name |
| `ts-dropped-value` | `a + b` alone on a line; a line that starts with `+`, `-`, `(` or `[` | C: `dropped-value` | "This line computes a value and drops it." For a line that starts with `+`, `-`, `(` or `[`, also: "To continue the line above, end that line with the operator." | for a line that starts with `+` or `-`, when the line above ends a statement: move the operator to the end of the line above | no |
| `ts-dropped-result` | `save(todo)` as a statement, when `save` gives a `Result` | C: `dropped-result` | "`<call>` can fail and its result is dropped. Write `try <call>`, handle it with `match`, or drop it on purpose: `_ = <call>`." | two fixes: insert `try `; insert `_ = ` | no |
| `ts-dropped-result` | `1 => await save(todo)`, an arm of a `match` statement that drops a `Result` | C: `dropped-result` | "`<call>` can fail and its result is dropped. Write `try <call>`, handle it with `match`, or drop it on purpose in a block: `{ _ = <call> }`." | two fixes: insert `try `; write `{ _ = ` before the arm and ` }` after it | no |

Notes on the rows:

- `ts-no-parens`: `<head>` is the condition of `if` and `while`, the head of `for` and the scrutinee of `match`. The parser reads the head with the rules of `grammar.md`, section 5.7, up to the `{` of the body. The fix adds only the parentheses. A `for` head that those rules reject gives its own diagnostic after the fix, because that diagnostic starts at the offset of this row (`grammar.md`, section 9.1, rule 4): `x of xs` gives `ts-for-assign`.
- `ts-no-braces`: the fix puts the body on the line of the head. `canoa fmt` then breaks the block. An `else` that follows the body stays after the new `}`.
- `ts-for-let`: the first fix is the right one when the body does not change the variable; the second when the body changes the elements (VAL6). The author chooses, so neither is safe. `<word>` is `let` or `var`. With a pattern that is not a name, only the first fix is offered, because `&` takes a name (`grammar.md`, section 5.7, rule 2).
- `ts-for-assign`: the span is the pattern, and `<x>` is the pattern as written. The fix is not safe. The TypeScript loop assigns a variable declared before it, which keeps the last element after the loop. The `const` of the fix declares a new variable.
- `ts-pre-increment` covers also the body of an expression arm, `.B => count++` (`types-and-checking.md`, CD-types-58).
- `ts-dropped-value`: the fix moves a `+` or `-` that starts a line to the end of the line above, so the two lines read as one expression (SYN2). It is not safe, because the line could be a mistake of another kind. A line that starts with `(` or `[` has no fix: the right form depends on what the author meant.
- `ts-dropped-result`: the first fix is legal only in a function that returns a `Result`; the row `ts-try-no-result` reports it otherwise. A `match` needs the handling that the author wants, so it has no fix. Neither fix is safe, because each one changes what a failure does. `_ = e` is a statement, so an arm needs the block. Each fix writes before the parentheses around the call, `1 => { _ = (await save(todo)) }`. A `spawn` statement is no form of this row: `try` takes no task, so it keeps the message and the one fix of `types-and-checking.md`, section 11.6.

### 5.1 The range loop of `ts-for-c`

The fix exists when the three parts of the head have one of these shapes, `i` a Name, `A`, `B` and `S` expressions, and the head writes no type for `i` (CD-tsforms-15):

| Init | Condition | Update | Canoa head |
| --- | --- | --- | --- |
| `let i = A` | `i < B` | `i++`, `++i`, `i += 1` or `i = i + 1` | `for (const i of A..<B)` |
| `let i = A` | `i <= B` | the same | `for (const i of A..=B)` |
| `let i = A` | `i < B` | `i += S`, `S` an `int` literal of 2 or more | `for (const i of (A..<B).step(S))` |
| `let i = A` | `i >= B` | `i--`, `--i`, `i -= 1` or `i = i - 1` | `for (const i of (B..=A).reversed())` |

The init may also start with `const` or `var`. The body must not assign `i`, pass it as `&i`, or apply `++` or `--` to it. Each of `A`, `B` and `S` is written in parentheses when rule 1 of section 2.6 asks for it. The fix replaces the head and keeps the `Block` as written.

The fix is not safe: Canoa reads `B` once, before the first step (SYN7), and TypeScript reads it before each step. When the body changes `B` (for example `xs.length` after a `push`), the two loops differ.

### 5.2 The loop of `ts-do-while`

`do <block> while (<c>)` becomes `while (true) <block>`, with the test at the end of the block (CD-tsforms-16):

1. The fix replaces `do` with `while (true)` and keeps the block. A label before `do` stays before `while`.
2. It deletes `while (<c>)` after the block, with the white space before `while`.
3. After the last statement of the block it inserts a line end, the indentation of the line of that statement, and `if (!<c>) { break }`. In a block with no statement it inserts ` if (!<c>) { break }` after the `{`.
4. `<c>` is written in parentheses unless it is a primary or postfix expression (rule 1 of section 2.6).

The fix is safe when the block holds no `continue` that targets this loop: such a `continue` runs the test in TypeScript and skips it after the fix. With such a `continue`, the fix is offered and is not safe.

### 5.3 The `match` of `ts-switch`

The fix exists when the `switch` has this shape (CD-tsforms-17):

1. Each `case` label is a literal (`1`, `-1`, `"a"`, `'c'`, `true`), a `.V`, or a path of names `E.V`.
2. A run of `case` labels whose clauses are empty except the last is one group; the group becomes one arm with the alternatives `p | q`.
3. Each group except the last ends with `break`, `return`, `continue` or `throw` at its own level; the last group may end without one. No group holds another `break` that targets the `switch`.
4. `default` stands last, alone in its group.
5. No comment stands between the clauses (rule 3 of section 2.6).

The fix replaces the `switch` statement with a `match`. Let `I` be the indentation of the line of `switch`. The fix writes `match (<x>) {`; then for each group a line with `I`, two spaces and `<p> | <q> => {`, then each statement of the group on a line of its own, with `I`, four spaces and the statement as written, then a line with `I`, two spaces and `}`; then a line with `I` and `}`. A final `break` of a group is not written. A clause whose statements are one block `{ ... }` gives the statements of that block. `default` becomes the arm `_ => {`. Without `default`, the fix adds the last arm `_ => {}` on a line with `I` and two spaces. Any other shape (a fall-through from a clause with statements, a label of another form, `default` before a `case`) has no fix.

The fix is not safe. A `case` compares with `===` and an arm compares by content (VAL10), the declarations of the clauses share one scope in TypeScript and have one scope for each arm in Canoa, and the arm `_ => {}` can be unreachable when the labels cover every variant (`types-and-checking.md`, section 9.5).

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-no-parens` | `if done { print("ok") }` | `if (done) { print("ok") }` |
| `ts-no-braces` | `if (xs.length == 0) return 0` | `if (xs.length == 0) { return 0 }` |
| `ts-bare-block` | `{ const t = 1; print(t) }` | by hand: `const t = 1; print(t)` |
| `ts-for-let` | `for (let t of todos) { print(t.title) }` | `for (const t of todos) { print(t.title) }` |
| `ts-for-let` (`var`) | `for (var t of todos) { print(t.title) }` | `for (const t of todos) { print(t.title) }` |
| `ts-for-assign` | `for (t of todos) { print(t.title) }` | `for (const t of todos) { print(t.title) }` |
| `ts-for-in` | `for (const k in ages) { print(k) }` | by hand: `for (const k of ages.keys()) { print(k) }` |
| `ts-pre-increment` (statement) | `++count` | `count++` |
| `ts-pre-increment` (expression) | `const next = ++count` | by hand: `count++` then `const next = count` |
| `ts-dropped-result` (statement) | `save(todo)` | `try save(todo)` |
| `ts-dropped-result` (arm) | `1 => await save(todo)` | `1 => try await save(todo)` |

```typescript
// ts-for-c
for (let i = 0; i < names.length; i++) {
  print(names[i])
}
```

```canoa
for (const i of 0..<names.length) {
  print(names[i])
}
```

```typescript
// ts-do-while
do {
  line = next()
} while (line != "")
```

```canoa
while (true) {
  line = next()
  if (!(line != "")) { break }
}
```

```typescript
// ts-switch
switch (code) {
  case 200:
  case 204:
    print("ok")
    break
  case 404:
    print("missing")
    break
  default:
    print("error")
}
```

```canoa
match (code) {
  200 | 204 => {
    print("ok")
  }
  404 => {
    print("missing")
  }
  _ => {
    print("error")
  }
}
```

The last group, `default`, needs no `break` (shape 3).

```typescript
// ts-assign-value
low = high = 0
```

```canoa
high = 0
low = high
```

```typescript
// ts-dropped-value
const total = price
  + tax
```

```canoa
const total = price +
  tax
```

## 6. Expressions

Lambdas, conditions, casts, `undefined` and enums (SYN1, SYN5, SYN6, SYN17, TYP3, TYP4, TYP9).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-lambda-parens` | `x => e`, `async x => e` | P: mapped, a `LambdaExpr` with a `Param` | "The parameters of a lambda take parentheses: `(<x>) => ...`." | insert `(` before the parameter and `)` after it | yes |
| `ts-lambda-record` | `(t) => { ...t, done: true }` | P: mapped, a `LambdaExpr` or `MatchArm` with a `RecordExpr` | "`{` after `=>` starts a block. A record result takes parentheses: `=> ({ ... })`." | put the record in parentheses | yes |
| `lambda-parameter` | `(x = 0) => x`; `&`, `...` or `?` on a lambda parameter | P: grammar node, a `LambdaExpr` whose `Param` holds that part | "A lambda parameter is a name or a pattern, with an optional type." | none | - |
| `lambda-result-type` | `(x): int => x + 1` | P: grammar node, a `LambdaExpr` with `:` and the type | "A lambda takes its result type from its use. Remove `: T`." | delete `:` and the type | no |
| `ts-tagged-template` | ``html`<p>${x}</p>` `` with a name that is not a target tag; ``String.raw`C:\dir` `` and ``styled.div`color: red` `` with a member access | P: opaque, with the `NameExpr` or the `MemberExpr` and the `TemplateExpr` | "Canoa has no tagged template. Call a function with the values." With the tag `String.raw` (the Name `String`, `.` and the Word `raw`): "Canoa 0.1 has no raw strings. Write the escapes." | none | - |
| `ts-ternary-dot` | `c ?.A : .B` | P: mapped, a `CondExpr` | "`?.` is the optional access. Put a space between `?` and `.`: `<c> ? .<A> : ...`." | insert a space after the last `?` of the `?.` | yes |
| `ts-arm-comma` | an expression arm of a `match` with no comma before the next line | P: grammar node, `MatchArm` | "The arm above needs a comma." | insert `,` at the end of the arm | yes |
| `ts-as` | `<T>x` where an operand starts | P: mapped, an `AsExpr` | "A type assertion is written `<x> as <T>`, and is for TypeScript values only." | write `<x> as <T>` | no |
| `ts-as` | `x as const` | P: opaque, with the operand | "Canoa has no `as const`: a `const` binding is read-only as a whole, and a literal keeps its own type." | delete `as const` | no |
| `ts-as` | `x as T` on a Canoa value | C: `as-on-canoa-value` | "`as` does not convert a Canoa value. Convert with a call: `int(x)`, `float(x)`, `string(x)`; from `float` to `int` write `Math.floor`, `Math.ceil`, `Math.round` or `Math.trunc`." | when the type of `x` is `T`: delete `as T` | yes |
| `ts-generic-lambda` | `<T>(x: T) => x`, `<K, V>(k: K, v: V) => v`, `<T = int>(x: T) => x`, `<const T>(x: T) => x`, also after `async` | P: opaque, with the type parameters and the lambda | "Canoa has no generic lambda. Write a generic `fn`: `fn <name><<tparams>>(<params>) { ... }`." | none | - |
| `ts-typeof` | `typeof x` where an operand starts | P: opaque, with the operand | "Every type is known when compiling, so Canoa has no `typeof`. For an enum write `<x> is .Variant`, or `match`." | none | - |
| `ts-instanceof` | `x instanceof T` | P: opaque, with both operands | "Every type is known when compiling, so Canoa has no `instanceof`. For an enum write `<x> is .Variant`, or `match`." | none | - |
| `ts-undefined` | the value `undefined` | C: `unknown-name` | "Canoa has one absent value: `null`." | write `null` | yes |
| `ts-undefined` | the type `undefined` alone, outside a union | C: `unknown-type` | "Canoa has one absent value, `null`, and an optional type is written `T?`." | none | - |
| `ts-truthy` | `if (x)`, `while (x)`, `!x`, `!!x`, `c ? a : b`, when `x` is not a `bool` | C: `not-bool` | "`<x>` is a `<type>`, not a `bool`." with the form of its type: "Write `<x> != null`." (optional), "Write `<x> != 0`." (number), "Write `!<x>.isEmpty`." (string), "Write `<x>.length > 0`." (array) | write the form of the message; for `!x` its opposite (`x == null`, `x == 0`, `x.isEmpty`, `x.length == 0`); for `!!x` the form for `x` | yes when the type is `int`, a whole-number type `i8` to `u64`, or `string` |
| `ts-or-default` | `a \|\| b` when `a` is not a `bool` | C: `not-bool`, on the left operand of `\|\|` (SYN17) | "`\|\|` takes `bool` values. For a default when `<a>` is `null`, write `<a> ?? <b>`." | when `a` is optional: write `??` in place of `\|\|` | no |
| `ts-and-guard` | `a && a.b` when `a` is optional | C: `not-bool`, on the left operand of `&&` (SYN17) | "`&&` takes `bool` values. Read through an optional with `?.`: `<a>?.<b>`." | when the right operand starts with the path `a` and a member: write that operand with `?.` after `a` | no |
| `ts-and-guard` | `ok && run()` as a statement | C: `dropped-value`, the statement is `c && e` (section 6.1, rule 4) | "`&&` is not a statement. Write `if (<c>) { <e> }`." | write `if (<c>) { <e> }` | yes when `c` is a `bool` |
| `ts-method-value` | `xs.map(s.trim)`, `const f = todo.toggle` | C: `method-without-call` | "`<name>` is a method. Call it, or write a lambda: `(x) => x.<name>()`." | write the lambda | no |
| `ts-kind` | `shape.kind == "circle"`, `match (shape.kind)` | C: `unknown-member`, the type is an enum and the member is `kind` | "An enum has no `kind` field. Test with `<q> is .Variant`, or use `match (<q>)`." | for `<q>.kind == "<s>"` or `!=`, when exactly one variant has the name `<s>` or `<s>` with its first letter in upper case: write `<q> is .<V>` or `!(<q> is .<V>)` | no |
| `ts-enum-text` | `filter == "all"`, `let f: Filter = "all"` | C: `literal-for-enum` | "`<enum>` is an enum: write `.<V>`. For text from outside: `<enum>.from(text)`." | write `.<V>`, the variant whose raw value is the literal | yes |
| `ts-bare-variant` | `Circle(2.0)`, `Active` | C: `unknown-name`, with the hint "the variant" (`types-and-checking.md`, section 3.2) | "`<V>` is a variant of `<enum>`: write `.<V>`." | insert `.` before the name when the place expects `<enum>`; else insert `<enum>.` | yes when exactly one enum in scope has the variant |
| `ts-variant-no-type` | `const s = .Circle(2.0)` | C: `variant-no-type` | "Cannot tell which enum `.<V>` belongs to. Write `<enum>.<V>`." | insert `<enum>` before the `.` | yes when exactly one enum in scope has the variant |
| `ts-narrow-lost` | a test of a top-level `let`, then a call, then a use | C: `optional-member`, `optional-operand`, `optional-compare` or `payload-needs-narrowing`, with the note of a call node on a shared root (`types-and-checking.md`, section 8.8) | "`<q>` can change in the call to `<f>`. Take a `const` first: `const <name> = <q> ?? return`." | none | - |

The holes of `ts-generic-lambda` follow section 2.5, rule 3. `<name>` is the name of the `const` or `let` whose whole initializer is the form, else the bare name `name`. `<tparams>` is the source text of each type parameter from its name to the end of its `extends` part, without a `const` before it and without a default after it, joined by `, `, so the message shows a Canoa form. `<params>` is the source text between the parentheses of the parameter list of the lambda. After `async` the message writes `async fn` in place of `fn`. For `const id = <T>(x: T) => x` the message ends with `fn id<T>(x: T) { ... }`.

### 6.1 Rules of the expression rows

1. **`ts-as`, shape `<T>x`.** The fix writes the `AsExpr` that the parser built. It is not safe, because the operand may be a Canoa value, on which `as` is then the third shape. The checker never reports `as-on-canoa-value` on an `AsExpr` of this shape, so the form gives one diagnostic. A `<` that passes the test of `grammar.md`, section 9.4, is the row `ts-generic-lambda`. (CD-tsforms-19)
2. **`ts-as`, shape `x as T`.** The checker reports `as-on-canoa-value` with this message (`types-and-checking.md`, section 4.10). The fix deletes ` as T` only when the type of `x` is exactly `T`; the deletion keeps every type, so it is safe. A cast between two number types has no fix, because `int(x)` of a `float` is itself an error that names the four rounding functions (`numbers-and-text.md`).
3. **`ts-truthy`.** The safe types are those where the fixed test gives the result of TypeScript's truthiness for every value: an `int` is falsy only at 0, and a `string` only when empty. An optional type, a `float` (a NaN is falsy) and an array (always truthy in TypeScript) give a fix that is not safe.
4. **`ts-and-guard` as a statement.** For an expression statement whose expression is a `BinaryExpr` with `&&`, the checker reports this shape before it checks the operands against `bool`. The form gives this one diagnostic: no `not-bool`, `type-mismatch` or `void-value` on either operand, so `ok && run()` with a `void` call and `user && save(user)` with an optional `user` give one diagnostic each. The checker still checks each operand as an expression, with its own errors. (CD-tsforms-18)
5. **`ts-kind`.** The JSON form and the TypeScript form of an enum keep the variant in a field `kind` (`types-and-checking.md`, section 4.5), so `kind` is the name that a TypeScript author reaches for. The fix is not safe, because the match of the text to a variant name is a guess.
6. **`ts-enum-text`.** The finder `literal-for-enum` applies only where a raw-value enum is expected (`types-and-checking.md`, section 3.8), also at an operand of `==` or `!=` (section 6.6 there). The row applies to a string literal that a variant has as its raw value, at `!=` as well as at `==`. Its fix writes exactly that variant, so it is safe. Two cases get the messages and the fix of `literal-for-enum` (`types-and-checking.md`, section 17.1): a string literal that no variant has as its raw value, and an `int` literal. A string literal where an enum without raw values is expected is `type-mismatch`; as an operand of `==` or `!=` it is `operator-types`; no row applies (R5-009).

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-lambda-parens` | `xs.map(x => x * 2)` | `xs.map((x) => x * 2)` |
| `ts-lambda-record` | `todos.map((t) => { ...t, done: true })` | `todos.map((t) => ({ ...t, done: true }))` |
| `lambda-parameter` | `const inc = (x = 0) => x + 1` | by hand: `const inc = (x: int) => x + 1` |
| `lambda-result-type` | `xs.map((x): int => x + 1)` | `xs.map((x) => x + 1)` |
| `ts-tagged-template` | ``const q = sql`select ${id}` `` | by hand: `const q = sql("select ?", id)` |
| `ts-tagged-template` (`String.raw`) | ``const path = String.raw`C:\dir` `` | by hand: `const path = "C:\\dir"` |
| `ts-ternary-dot` | `const mode = dark ?.Dark : .Light` | `const mode = dark ? .Dark : .Light` |
| `ts-arm-comma` | `.Circle(r) => r` with the next arm on the next line | `.Circle(r) => r,` |
| `ts-as` (`<T>x`) | `const el = <Element>node` | `const el = node as Element` |
| `ts-as` (`as const`) | `const sizes = [1, 2, 3] as const` | `const sizes = [1, 2, 3]` |
| `ts-as` (Canoa value) | `const n = count as int` | `const n = count` |
| `ts-generic-lambda` | `const id = <T>(x: T) => x` | by hand: `fn id<T>(x: T): T { return x }` |
| `ts-typeof` | `if (typeof x == "string") { }` | by hand: `if (x is .Text) { }` |
| `ts-instanceof` | `if (shape instanceof Circle) { }` | by hand: `if (shape is .Circle) { }` |
| `ts-undefined` | `let name: string? = undefined` | `let name: string? = null` |
| `ts-truthy` | `if (count) { print(count) }` | `if (count != 0) { print(count) }` |
| `ts-or-default` | `const label = name \|\| "anonymous"` | `const label = name ?? "anonymous"` |
| `ts-and-guard` (path) | `const city = user && user.address` | `const city = user?.address` |
| `ts-and-guard` (statement) | `ready && start()` | `if (ready) { start() }` |
| `ts-method-value` | `const clean = names.map(trimmed.trim)` | `const clean = names.map((x) => x.trim())` |
| `ts-kind` | `if (shape.kind == "circle") { }` | `if (shape is .Circle) { }` |
| `ts-enum-text` | `let mode: Mode = "light"` | `let mode: Mode = .Light` |
| `ts-bare-variant` | `const s: Shape = Circle(2.0)` | `const s: Shape = .Circle(2.0)` |
| `ts-variant-no-type` | `const s = .Circle(2.0)` | `const s = Shape.Circle(2.0)` |
| `ts-narrow-lost` | `if (current != null) { log("hi"); print(current.name) }` | by hand: `const user = current ?? return; log("hi"); print(user.name)` |

The fix of `ts-method-value` calls the method on the parameter of the lambda, not on the receiver that the text names (`trimmed`). That is the form that the author of the sample meant, and it is why the fix is not safe.

## 7. Operators

Equality, compound assignment, prefix operators, `in`, text, comparisons and bits (SYN3, SYN8, NUM3, NUM4, VAL10).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-strict-equal` | `===`, `!==` | P: mapped, a `BinaryExpr` read as `==` or `!=` | "Canoa has one equality, and it compares by content: write `<op>`." (`<op>` is `==` or `!=`) | replace the operator | yes |
| `ts-compound-assign` | `x **= y`, `x &&= y`, `x \|\|= y` | P: mapped, an `AssignStmt` | "Canoa has no `<op>`. Write `<x> = <x> <binop> <y>`." | write `<x> = <x> <binop> <y>`, with parentheses by rule 1 of section 2.6 | yes when the left side is a name or a path of names |
| `ts-unary-plus` | `+x`, `+s` where it does not start an expression statement | P: opaque, with the operand | "Canoa has no prefix `+`. Remove it. To read a number from text write `int.parse(s)` or `float.parse(s)`." | delete the `+` | no |
| `ts-unary-power` | `-2 ** 2`, `-x ** 2`, `await a ** b` | P: grammar node, a `BinaryExpr` | "A prefix operator before `**` needs parentheses: `(-x) ** 2` or `-(x ** 2)`." | two fixes: `(<prefix expr>) ** <b>`; `<op>(<operand> ** <b>)` | no |
| `ts-in` | `k in o` | P: opaque, with both operands | "Canoa has no `in`. Test a key with `m.has(k)`, and an element with `xs.includes(x)`." | none | - |
| `ts-plus-text` | `"n = " + n`, `"" + x` | C: `string-plus` | "`+` never converts a number to text. Write a template `` `${n}` `` or `string(n)`." | write one template for the chain of `+` (below) | yes when every part that is not a `string` is an `int` or a `float` |
| `ts-chain-compare` | `a < b < c` | C: `chained-comparison` | "`a < b < c` compares a `bool`. Write `a < b && b < c`." | write `<a> < <b> && <b> < <c>`, with the operators as written | no |
| `ts-bit-int` | `x & 1`, `x >> 1`, `1 << n`, `~x` on an `int` | C: `bit-operator-types`, the type found is `int` | "Bit operators take a whole-number type of fixed width, `i8` to `u64`, and `int` is not one: `i32(<x>) & 1`." | none | - |
| `ts-bit-trunc` | `x \| 0`, `~~x` on a `float` | C: `bit-operator-types`, the type found is `float` and the form is `x \| 0` or `~~x` | "To drop the fraction write `Math.trunc(<x>)`." | write `Math.trunc(<x>)` | no |
| `ts-unsigned-shift` | `x >>> n`, `x >>>= n`, `x >>> 0` | C: `unsigned-shift` | "Canoa has no `<op>`. On an unsigned type, `u8` to `u64`, `>>` shifts in zeros: `u32(x) >> n`." For `x >>> 0` on a `float`, the message of `ts-bit-trunc`. | none | - |

Notes on the rows:

- `ts-strict-equal`: the fix is safe by the exception of rule 3 of section 2.6: Canoa compares by content (VAL10) for every program, and the message says so. `==` is the only equality, so a second run finds nothing.
- `ts-compound-assign`: `&&=` and `||=` give `x = x && y` and `x = x || y`. On a `bool` this is the TypeScript result, because the second operand is not read when the first decides. `??=` is Canoa and needs no row (section 17). The left side is read two times after the fix, so a left side with an index or a call has a fix that is not safe.
- `ts-unary-plus`: the parser does not know the type of the operand, so the fix is never safe. On a number the deletion is exact. On a `string`, the checker then reports the use of the `string`, and the message has already named `int.parse(s)` (ruling R1-084). `+s` belongs to this row only; `ts-parse-number` keeps `parseInt`, `parseFloat` and `Number(s)` (section 12).
- `ts-unary-power`: TypeScript rejects the form too. The parser writes the fixes from the tree (`grammar.md`, section 5.8, rule 24).
- `ts-plus-text`: the fix replaces one expression `E` with one template (CD-tsforms-27). `E` is the reported `+`, extended upwards while it is the left operand of another `+`. Read `E` as the list `e1 + e2 + ... + en`, going down the left operands that are `+` expressions without parentheses. Let `ej` be the first item whose type is `string`. TypeScript adds the items before `ej` as numbers, so when `j > 2` the first part is `e1 + ... + e(j-1)` as one part, and the next parts are `ej` to `en`; when `j <= 2` the parts are `e1` to `en`. A part that is a string literal adds the text between its quotes as written, with a `\` inserted before each `` ` `` and before each `$` that a `{` follows, unless that scalar is the second scalar of an escape. Every other part adds `${<part>}` with its source text. A number has the same text in a template as in TypeScript (NUM5, `prelude-and-std.md`, section 15.6, `x.toString()`), so the fix is safe for `int` and `float` parts: `1 + 2 + "x"` gives `` `${1 + 2}x` ``, which is `"3x"` in both languages.
- `ts-chain-compare`: in TypeScript `1 < 3 < 2` is `true < 2`, which is `true`. The fix gives `false`, the meaning that the author wanted, so it is not safe.
- `ts-bit-int`: TypeScript computes bit operators on 32-bit values, so the message names `i32`. The cast needs a choice of width, so there is no fix.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-strict-equal` | `if (a === b) { }` | `if (a == b) { }` |
| `ts-compound-assign` | `total **= 2` | `total = total ** 2` |
| `ts-unary-plus` | `const n = +count` | `const n = count` |
| `ts-unary-power` | `const y = -x ** 2` | `const y = (-x) ** 2` |
| `ts-in` | `if ("id" in ages) { }` | by hand: `if (ages.has("id")) { }` |
| `ts-plus-text` | `const line = "n = " + n` | ``const line = `n = ${n}` `` |
| `ts-chain-compare` | `if (0 < i < n) { }` | `if (0 < i && i < n) { }` |
| `ts-bit-int` | `const odd = n & 1` | by hand: `const odd = i32(n) & 1` |
| `ts-bit-trunc` | `const whole = price \| 0` | `const whole = Math.trunc(price)` |
| `ts-unsigned-shift` | `const half = hash >>> 1` | by hand: `const half = u32(hash) >> 1` |

## 8. Classes and objects

Classes, modifiers, `this`, `new`, methods, copies, and the `Object` functions (SYN5, SYN12, TYP2, VAL1, VAL2, VAL6, VAL9, VAL13; `prelude-and-std.md`, section 15.7).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-class` | `class Name ... { ... }`, with `export`, `abstract`, `extends` and `implements` | P: opaque | "Canoa has no classes. Data is a record type, `type <Name> = { ... }`, and its functions go in `impl <Name> { fn <m>(self) { ... } }`." | the record and `impl` of section 8.1 | no |
| `ts-modifier` | `readonly` before a field, a parameter or a type | P: mapped, the node without the word | "A `const` binding is read-only as a whole, so Canoa has no `readonly`. Remove it." | delete the word | yes |
| `ts-modifier` | `private` | P: mapped | "A declaration without `export` is private to its module, so Canoa has no `private`. Remove it." | delete the word | yes |
| `ts-modifier` | `protected` | P: mapped | "Canoa has no subclasses, so it has no `protected`. Remove it." | delete the word | yes |
| `ts-modifier` | `static` | P: mapped | "A function of an `impl` without `self` is static, so Canoa has no `static`. Remove it." | delete the word | yes |
| `ts-modifier` | `abstract` | P: mapped | "Canoa has no abstract types or functions: a function has a body, and a type is a record or an enum. Remove `abstract`." | delete the word | yes |
| `ts-modifier` | `declare` | P: mapped | "A TypeScript name is declared with `extern`, `extern fn <name>(...): T`, or imported from `ts:global`." | before a `fn` or `function` without a body: replace `declare` with `extern`, and `function` with `fn`; otherwise none | no |
| `ts-modifier` | `namespace Name { ... }`, `module Name { ... }` | P: opaque | "A file is a module, so Canoa has no `<word>`. Put the declarations in a file of their own and import it." | none | - |
| `ts-decorator` | a mark with the form of a TypeScript decorator (`grammar.md`, section 5.3, rule 5) before a declaration or a parameter, in a user file: `@memoize`, `@Injectable()`, `@a.b(x)` | C: `prelude-only-form` (step 1) | "Canoa has no decorators. Call the function on the value: `<call>(value)`." | none | - |
| `ts-this` | `this` | C: `this-keyword` | "Canoa has no `this`. Write `self`." | write `self` | yes in the body of a function of an `impl` whose first parameter is `self` or `&self`; no elsewhere |
| `ts-new` | `new X(...)` on a Canoa type other than `Array` | C: `new-on-canoa-value` | "`new` is for TypeScript values. A Canoa value is built without it: `<X>(...)`, and a record with a literal `{ ... }`." | for `Map`, `Set` and `Error`: delete `new` | yes |
| `ts-no-self` | `todo.toggle()` when `toggle` has no `self` | C: `static-called-as-method` | "`<name>` has no `self` parameter, so it is called as `<T>.<name>(...)`. To make it a method, write `self` or `&self` first." | write `<T>.<name>(<q>, ...)` when the first parameter has the type of `<q>`, else `<T>.<name>(...)` | no |
| `ts-self-change` | `self.done = true` in a function with `self` | C: `assign-to-read-only`, the root is `self` | "Write `&self` to change `self`." | replace `self` with `&self` in the signature | no |
| `ts-const-change` | `const o = { ... }; o.n = 1`; `const xs = [...]; xs.push(1)` | C: `assign-to-read-only`, the root is a `const`; X6, a `&self` method on a `const` | "`<name>` is a `const`. Declare it with `let` to change it." | replace `const` with `let` in the declaration | yes when the `const` is local and code after each of its changes reads it; else no, because `dead-change` (`values-and-ownership.md`, section 8.8) then reports a change |
| `ts-param-change` | `fn add(xs: T[]) { xs.push(x) }`; `p.x = 1` for a parameter `p` | C: `assign-to-read-only`, the root is a parameter and the place is a part of it; X6, a `&self` method on a read-only parameter | "`<name>` is a parameter, and parameters are read-only. Write `&<name>` to change the caller's value, or copy it: `let t = <name>`." | insert `&` before the parameter, and before the argument of each call of the function in the same file | no |
| `ts-missing-amp` | `add(xs)` for an `&` parameter | C: `amp-missing` | "`<parameter>` is an `&` parameter. Write `&<expr>`." | insert `&` before the argument | yes when the argument is a place whose root can change |
| `ts-loop-copy` | `for (const t of todos) { t.done = true }` | C: `assign-to-read-only`, the root is a loop variable | "`<t>` is a copy of the element. Write `for (&<t> of <xs>)` to change the elements." | replace `const` with `&` in the head | yes when `<xs>` is a place whose root can change |
| `ts-loop-copy` | `todos.forEach((t) => { t.done = true })` | C: `assign-to-read-only`, the root is the parameter of a lambda that is the argument of `forEach` on an array | "`<t>` is a copy of the element. Write `for (&<t> of <xs>)` to change the elements." | write `for (&<t> of <xs>) <block>` when the body of the lambda is a block with no `return` | no |
| `ts-copy-change` | `let t = todos[0]; t.done = true`, and `t` is not read again | C: `dead-change` (`values-and-ownership.md`, section 8.8) | "This changes a copy of `<place>`, and the copy is not used afterwards. To change the element write `<place>.<field> = <value>`." | the fix of `dead-change`: replace the target with the place | yes when the `let` has no other use |
| `ts-record-no-type` | `const todo = { ... }; todos.push(todo)` | C: `inline-to-named`; `record-no-type` | "Write the type where it is made: `const <name>: <T> = { ... }`." | insert `: <T>` after the name | no |
| `ts-delete` | `delete o.k` | P: opaque, with the operand | "A record has fixed fields, so Canoa has no `delete`. Keep the keys in a `Map` and write `m.delete(k)`." | none | - |
| `ts-object-keys` | `Object.keys(o)`, `Object.values(o)`, `Object.entries(o)`; `o[key]` on a record | C: `unknown-name`; `not-indexable` on a record type | "A record has fixed fields: read them by name, `o.title`. For keys known at run time use a `Map`." | none | - |
| `ts-object-assign` | `Object.assign(a, b)` | C: `unknown-name` | "Canoa builds a new record with a spread: `{ ...a, ...b }`." | for `Object.assign({}, a, ...)` whose first argument is `{}`: write `{ ...a, ... }` | no |
| `ts-object-freeze` | `Object.freeze(o)` | C: `unknown-name` | "A `const` binding protects the whole value, so Canoa has no `freeze`: `const o = ...`." | write `<o>` | no |
| `ts-object-fromentries` | `Object.fromEntries(entries)` | C: `unknown-name` | "A table built from pairs is a `Map`: `Map(<entries>)`." | write `Map(<entries>)` | no |
| `ts-object-is` | `Object.is(a, b)` | C: `unknown-name` | "Canoa compares by content: `a == b`." | write `<a> == <b>` | no |
| `ts-object-groupby` | `Object.groupBy(xs, f)`, `Map.groupBy(xs, f)` | C: `unknown-name`; `unknown-member` on `Map` | "Canoa 0.1 has no `groupBy`. Fill a `Map` in a loop: `m.get(k)!.push(x)`." | none | - |
| `ts-object-proto` | `Object.create`, `Object.defineProperty`, `Object.getPrototypeOf`, `Object.setPrototypeOf`, `Object.getOwnPropertyNames`, `Object.hasOwn`, `o.hasOwnProperty(k)` | C: `unknown-name`; `unknown-member` | "Canoa has no prototypes, and a record has fixed fields. For keys known at run time use a `Map` and `m.has(k)`." | none | - |
| `ts-structured-clone` | `structuredClone(x)` | C: `unknown-name` | "A binding has its own value, so a copy is a binding: `const b = a`." | write `<x>` | yes |

Notes on the rows:

- `ts-modifier`: each word has its own message and its own case (section 2.8). `public` needs no entry: it is a Canoa visibility word, and inside an `impl` the error `visibility-in-impl` removes it with a safe fix (`types-and-checking.md`, section 3.6). `override` needs no entry: TypeScript allows it only in a class body, which `ts-class` keeps in its `TsForm` (section 19). The deletion of `readonly`, `private`, `protected` and `static` loses nothing: Canoa has one meaning for the declaration without the word. A function without a body after `abstract` also gives `missing-body`, which names the body: the missing body is a second mistake, and the deletion of `abstract` does not fix it. `declare` before a binding without `=` (`declare const x: int`) gives this row and no `binding-without-value` (`grammar.md`, section 5.4, rule 11).
- `ts-decorator`: a decorator before `class` belongs to the `TsForm` of `ts-class` and gives no row (section 2.3, point 4). In TypeScript a decorator stands only on a class, on a member of a class and on a parameter of its methods; tsc 7.0.2 gives TS1206 "Decorators are not valid here" on a function. So pasted code meets only `ts-class`, and this row finds a decorator written by hand before a Canoa declaration. `<call>` is the source text of the mark after `@`.
- `ts-this`: the fix is right only in the body of a function of an `impl` whose first parameter is `self` or `&self`. There it passes the five tests of section 2.6. The parser already reads `this` as `self` (`grammar.md`, section 5.8, rule 4), so the fixed text has the same tree and the same types. Elsewhere `self` gives another error (`self-in-static`, or `self` outside an `impl`), so the fix fails test 2 and is not safe.
- `ts-new`: `Map()`, `Set()` and `Error(m)` are the same values that TypeScript builds with `new` (`prelude-and-std.md`, sections 15.3 and 12). For any other Canoa type the right form is a literal or a function that the text does not name. `new` on a foreign value is legal (FFI7).
- `ts-param-change` and `ts-param-assign` have one finder and one message. `ts-param-assign` covers an assignment to the whole parameter (section 3); this row covers a change of a part and a call of an `&self` method.
- `ts-missing-amp`: TypeScript passes an object by reference, so the change is visible to the caller in both languages; the fix gives the same result when the argument can change.
- `ts-loop-copy`: with `&` in the head the loop changes the elements in place, as the TypeScript loop does on objects. The `forEach` shape rewrites the call to a loop; it is not safe, because a `return` in the lambda has another meaning in a loop.
- `ts-record-no-type`: the type is the record type that the use expects (`types-and-checking.md`, section 4.3). Another use can expect another type, so the fix fails test 1 of section 2.6 and is not safe, as `types-and-checking.md` also has it.
- `ts-object-freeze`: the fix keeps the value and drops the call. It is not safe, because a `let` binding of the value can then change.
- `ts-object-fromentries`: the result is a `Map`, not a record, so the uses change. `ts-object-is`: `Object.is(NaN, NaN)` is `true` and `NaN == NaN` is `false` (VAL10).
- `ts-structured-clone`: a binding already holds its own value (VAL1), and the message names this difference, so the fix is safe by the exception of rule 3 of section 2.6.

### 8.1 The record and `impl` of `ts-class`

The fix exists when the class has this shape (CD-tsforms-20):

1. No `extends`, no `implements` and no `abstract`. Type parameters are allowed.
2. Each member is a field or a method. A field is `name: T` or `name: T = value`, with or without `readonly`, `private`, `protected` or `public`. A method is `name(params): R { ... }` or `name(params) { ... }`, with or without `async`, `private` or `public`; each parameter has a type.
3. No constructor, no `static` member, no `get` or `set` accessor, no index signature, and no field without a type.

The fix replaces the class with two items:

- `type <Name><params> = { <fields> }`, with the fields in the order of the class, separated by `, `, each without its modifier and with its default;
- when the class has methods, `impl <Name><params> { <methods> }`, each method written `fn <name>(self, <params>): R { <body> }`, without `, ` when the method has no parameter, without `: R` when it writes no result type, and with `async` before `fn` when the method has it. The first parameter is `&self` when the body assigns to `this.<field>` or a part of it, or calls a method of `this` that the fix writes with `&self`; else `self`. Each `this` in the body becomes `self`.

The `type` stands on the first line of the class. The `impl` starts on the next line; each method stands on a line of its own, with the indentation of the class line and two spaces, and its body as written; the `}` of the `impl` ends a line with the indentation of the class line. `export` before the class goes before the `type`; the `impl` has the visibility of its type (`types-and-checking.md`, section 3.6). The fix is not safe: the uses of the class (`new Name()`, a `class` field read through `this` in a lambda) need other changes, and a value of a record is copied on assignment (VAL1), where an object of a class is shared.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-modifier` (`readonly`) | `type Point = { readonly x: float, readonly y: float }` | `type Point = { x: float, y: float }` |
| `ts-modifier` (`private`) | `private fn helper(): int { return 1 }` | `fn helper(): int { return 1 }` |
| `ts-modifier` (`protected`) | `protected fn helper(): int { return 1 }` | `fn helper(): int { return 1 }` |
| `ts-modifier` (`static`) | `impl Todo { static fn empty(): Todo { return { title: "", done: false } } }` | `impl Todo { fn empty(): Todo { return { title: "", done: false } } }` |
| `ts-modifier` (`abstract`) | `abstract fn area(): float { return 0.0 }` | `fn area(): float { return 0.0 }` |
| `ts-modifier` (`declare`) | `declare function fetchJson(url: string): string` | `extern fn fetchJson(url: string): string` |
| `ts-modifier` (`namespace`) | `namespace geometry { export fn area(): float { return 0.0 } }` | by hand: the file `geometry.cn` with `export fn area(): float { return 0.0 }` |
| `ts-decorator` | `@memoize fn fib(n: int): int { ... }` | by hand: `fn fib(n: int): int { ... }`, and `memoize(fib)` where the value is used |
| `ts-this` | `fn done(self): bool { return this.done }` | `fn done(self): bool { return self.done }` |
| `ts-new` | `const seen = new Set<string>()` | `const seen = Set<string>()` |
| `ts-no-self` | `todo.toggle()` | `Todo.toggle(todo)` |
| `ts-self-change` | `fn finish(self) { self.done = true }` | `fn finish(&self) { self.done = true }` |
| `ts-const-change` | `const xs: int[] = []; xs.push(1); print(xs)` | `let xs: int[] = []; xs.push(1); print(xs)` |
| `ts-param-change` | `fn add(xs: int[], x: int) { xs.push(x) }` | `fn add(&xs: int[], x: int) { xs.push(x) }` |
| `ts-missing-amp` | `add(names, "Ann")` | `add(&names, "Ann")` |
| `ts-loop-copy` | `for (const t of todos) { t.done = true }` | `for (&t of todos) { t.done = true }` |
| `ts-copy-change` | `let first = todos[0]; first.done = true` | `let first = todos[0]; todos[0].done = true` |
| `ts-record-no-type` | `const todo = { title: "a", done: false }; todos.push(todo)` | `const todo: Todo = { title: "a", done: false }; todos.push(todo)` |
| `ts-delete` | `delete config.debug` | by hand: `options.delete("debug")`, with `options` a `Map<string, bool>` |
| `ts-object-keys` | `for (const k of Object.keys(todo)) { }` | by hand: `print(todo.title)` |
| `ts-object-assign` | `const next = Object.assign({}, todo, change)` | `const next = { ...todo, ...change }` |
| `ts-object-freeze` | `const limits = Object.freeze(defaults)` | `const limits = defaults` |
| `ts-object-fromentries` | `const ages = Object.fromEntries(pairs)` | `const ages = Map(pairs)` |
| `ts-object-is` | `if (Object.is(a, b)) { }` | `if (a == b) { }` |
| `ts-object-groupby` | `const byDay = Object.groupBy(events, (e) => e.day)` | by hand: a `let byDay: Map<string, Event[]> = Map()`, then a loop |
| `ts-object-proto` | `if (o.hasOwnProperty("id")) { }` | by hand: `if (fields.has("id")) { }`, with `fields` a `Map` |
| `ts-structured-clone` | `const copy = structuredClone(todo)` | `const copy = todo` |

The form `declare function` also gives `ts-function` (section 2.3, point 4). `canoa fix` applies the safe fix of `ts-function` and not the fix of `declare`, which is not safe. In the editor the fix of `declare` replaces `declare` with `extern`, and also `function` with `fn` when the word is still there; the sample shows it on the TypeScript text. The `fn` without a body after `declare` gives no `missing-body` (CD-tsforms-26).

```typescript
// ts-class
export class Counter {
  count: int = 0
  label: string = "clicks"
  increment(): void { this.count = this.count + 1 }
  text(): string { return `${this.label}: ${this.count}` }
}
```

```canoa
export type Counter = { count: int = 0, label: string = "clicks" }
impl Counter {
  fn increment(&self): void { self.count = self.count + 1 }
  fn text(self): string { return `${self.label}: ${self.count}` }
}
```

## 9. Modules

Imports and exports (MOD1, FFI4; `types-and-checking.md`, section 3.5).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-export-default` | `export default` before an item | P: mapped, the item with `export default` as its visibility | "Canoa has no default export. Export the item by its name: `export <item>`." | delete `default` | yes |
| `ts-export-default` | `export default` before an expression | P: opaque, with the expression | "Canoa has no default export. Give the value a name and export it: `export const <name>: <T> = ...`." | none | - |
| `ts-import-default` | `import x from "./m"`, `import x, { y } from "./m"` from a Canoa module | C: own, step 2 | "Canoa has no default import. Import the names: `import { <x> } from \"<m>\"`." | when `<m>` exports a name `<x>`: write `{ <x> }` in place of `<x>` (joined with the named imports when there are some) | no |
| `ts-import-type` | `import type { T } from "./m"`, `import type * as m from "./m"`, `export type { T } from "./m"` | P: mapped, an `ImportDecl` or an `ExportFromDecl` with the `type` token | "A type is imported like a value: `import { <T> } from \"<m>\"`." | delete `type` | yes |
| `ts-export-star` | `export * from "./m"`, `export * as m from "./m"` | C: own, step 2 | "Canoa has no `export *`. List the names: `export { <names> } from \"<m>\"`." For `export * as <m>`: "Canoa has no `export * as <m>`. List the names, `export { <names> } from \"<m>\"`, or import the module where it is used: `import * as <m> from \"<m>\"`." | for `export *`: write `{ <names> }`, the names that `<m>` exports, in the order of its summary | no |
| `ts-import-folder` | `import { a } from "./models"` where `models` is a folder | C: `module-not-found`, the specifier names a folder of the source folder | "An import names a file, not a folder: `\"<specifier>/<file>\"`." | when the folder holds `index.cn` or `index.canoa`: append `/index` | yes |
| `ts-import-extension` | `import { a } from "./todo.js"`, `"./todo.ts"` | C: `module-not-found`, the specifier ends in `.js`, `.ts`, `.mjs` or `.mts` and names a module without that ending | "An import names the module by its path, without `.js`: `\"<path>\"`." | delete the ending | yes |
| `ts-require` | `require("./m")`, `const x = require("./m")` | C: `unknown-name`, the name `require` | "Canoa has no `require`. Write `import { <name> } from \"<m>\"` at the top of the file." | none | - |

Notes on the rows:

- `ts-export-default`: `export default function f() {}` also gives `ts-function` (section 2.3, point 4). An importer that wrote `import f from` gets `ts-import-default`.
- `ts-import-default`: only the checker knows the names of the other module, so step 2 finds the row (`grammar.md`, section 5.4, rule 13). A default import from a `ts:` module is legal (FFI4) and gets no row. The fix is not safe: a TypeScript default export can have another name than the binding.
- `ts-export-star` is one checker row for both forms (ruling R1-083; CD-grammar-31). The fix is not safe: it freezes the list, and a name that `<m>` exports later is then not re-exported.
- `ts-import-folder` and `ts-import-extension`: the file exists, so the fixed specifier names exactly the module that TypeScript would load.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-export-default` | `export default fn main() { print("hi") }` | `export fn main() { print("hi") }` |
| `ts-import-default` | `import Todo from "./todo"` | `import { Todo } from "./todo"` |
| `ts-import-type` | `import type { Todo } from "./todo"` | `import { Todo } from "./todo"` |
| `ts-export-star` | `export * from "./todo"` | `export { Todo, newTodo } from "./todo"` |
| `ts-import-folder` | `import { Todo } from "./models"` | `import { Todo } from "./models/index"` |
| `ts-import-extension` | `import { Todo } from "./todo.js"` | `import { Todo } from "./todo"` |
| `ts-require` | `const fs = require("./files")` | by hand: `import { readText } from "./files"` |

## 10. Async

Promises, `await` and loops over tasks (ASY1, ASY2, ASY4; `types-and-checking.md`, section 11.5; `execution.md`, section 7).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-promise` | `Promise<T>` in a type | C: `unknown-type`, the name `Promise` | "An `async fn` writes the awaited type, `: <T>`, and a running call is a `Task<<T>>`." | in the result type of an `async fn`: write `<T>`; elsewhere: write `Task<<T>>` | yes in the result type of an `async fn`; no elsewhere |
| `ts-floating-call` | `load()` when `load` is `async`, with neither `await` nor `spawn` | C: own | "An async call needs `await`, or `spawn` to run it with no wait." In a top-level initializer outside every lambda, also: "A top-level initializer cannot wait for a task or start one. Do it in `main`." | two fixes: insert `await `; insert `spawn `; the note says where each is offered | no |
| `ts-await-sync` | `await` outside an `async fn`, an `async` lambda and a `test` block | C: own | "`await` stands only in an `async fn`, an `async` lambda or a `test` block." | insert `async ` before the `fn` or the lambda that holds the `await` | no |
| `ts-then` | `load().then(...)`, `.catch(...)`, `.finally(...)` on an async call | C: own | "Canoa has no `.then`. Wait for the result: `const r = await <call>`." | none | - |
| `ts-promise-all` | `Promise.all([a(), b()])` | C: `unknown-name`, the name `Promise` | "Wait for several tasks with `await Task.all([spawn a(), spawn b()])`; for tasks of different types, `spawn` each, then `await` each." | when the argument is an array literal of async calls: write `Task.all([spawn a(), spawn b()])` | no |
| `ts-promise-value` | `new Promise(...)`, `Promise.resolve(x)`, `Promise.reject(e)`, `Promise.race(...)`, `Promise.allSettled(...)`, `Promise.any(...)` | C: `unknown-name`, the name `Promise` | "Canoa has no `Promise` values. An `async fn` returns its value, and `spawn` makes a running `Task<T>`." With a note for `race`: "`Task.race` comes in a later release." | none | - |
| `ts-for-await` | `for await (const x of xs) { ... }` | P: opaque, with the `Block` | "Canoa 0.1 has no async loop. Await each task in a plain `for`: `for (const t of tasks) { const x = await t }`." | none | - |

Notes on the rows:

- `ts-floating-call` is reported where an async call stands outside the operand of `await` and `spawn` (ASY1). When a `.then`, `.catch` or `.finally` follows the call, the checker reports `ts-then` in its place, so the form gives one diagnostic. `await` waits for the result; `spawn` runs the call as a task. The author chooses, so neither fix is safe. A `spawn` statement whose task can fail then gets `dropped-result` (section 5). Parentheses around the call do not count. A call that is the operand of `try` without `await` gets this row, and the fix `await ` gives `try await f()` (section 2.6, rule 1). The row offers no fix whose keyword is an error at that place in every program. It does not offer `await ` in a default value of a parameter or a field (`default-await`), or in a top-level initializer outside every lambda (`ts-await-sync` has no fix there). It offers `spawn ` only where a `Task` value is used whole: an expression statement, the initializer of a binding, the value of an assignment, an argument, an element of an array or tuple literal, a value of a map literal, a field value of a record literal, the value of a `return`, the expression body of a lambda, or a default value. It never offers it in the text of a top-level initializer (`initializer-spawn`, `execution.md`, section 4.5). So it offers no `spawn ` for the operand of `try`, which needs a `Result`, or for a receiver, because a `Task` has no member (`prelude-and-std.md`, section 13). A call in a top-level initializer outside every lambda gets neither fix, and the message adds: "A top-level initializer cannot wait for a task or start one. Do it in `main`." (rule 5 of section 2.6).
- `ts-await-sync`: the three places are those of ASY1 (ruling R1-011). The nearest enclosing function, lambda or `test` block counts. An `await` in a lambda that is not `async` gets the row also inside an `async fn`, and the fix inserts `async ` before that lambda. An `await` in a default value is `default-await` (`types-and-checking.md`, section 11.1, point 4) and gets no row. At the top level there is no function to mark, so the row has no fix there. The fix changes the type of the function and every call of it, so it is not safe.
- `ts-promise`: in the result type of an `async fn` Canoa writes the awaited type (ASY1), so `Promise<T>` becomes `T` with no change of meaning.
- `ts-promise-all`: the fix starts each call as a task and waits for all of them, as `Promise.all` does. It is not safe, because a trap of one task differs from a rejection of one promise (`prelude-and-std.md`, `Task.all`).

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-promise` | `async fn load(id: int): Promise<string> { return "" }` | `async fn load(id: int): string { return "" }` |
| `ts-floating-call` | `save(todo)` | `await save(todo)` |
| `ts-await-sync` | `fn main() { await save(todo) }` | `async fn main() { await save(todo) }` |
| `ts-then` | `load(1).then((page) => print(page))` | by hand: `const page = await load(1); print(page)` |
| `ts-promise-all` | `const pages = await Promise.all([load(1), load(2)])` | `const pages = await Task.all([spawn load(1), spawn load(2)])` |
| `ts-promise-value` | `return Promise.resolve(0)` | by hand: `return 0` in an `async fn` |
| `ts-for-await` | `for await (const page of pages) { print(page) }` | by hand: `for (const task of tasks) { print(await task) }` |

## 11. Errors

Exceptions, `try` and the `Error` type (ERR1, ERR2, ERR5; `execution.md`, section 6.1).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-throw` | `throw expr` | P: opaque, with the expression | "Canoa has no exceptions. A failure is a value: `return .Err(Error(<m>))`. For a bug that must stop the program: `trap(<m>)`." | when the expression is `new Error(<m>)` or `Error(<m>)`, and the enclosing `fn` writes the result type `Result<<T>, Error>`: write `return .Err(Error(<m>))` | no |
| `ts-try-catch` | `try { ... } catch (e) { ... }`, with or without `finally` | P: opaque, with the blocks | "Canoa has no `try ... catch`. `try f()` passes a failure to the caller; to handle it here write `match (f()) { .Ok(x) => ..., .Err(e) => ... }`." | none | - |
| `ts-finally` | `try { ... } finally { ... }` | P: opaque, with the blocks | "Canoa 0.1 has no `finally`. Write the code after the block, and before each `return` in it." With a note: "`defer` comes in a later release." | none | - |
| `ts-try-error` | `try f()` when `f` fails with another error type | C: `try-error-type` (`execution.md`, section 6.1, point 5) | "`<f>` fails with `<E2>`, and this function fails with `<E>`. Convert: `try <call>.mapErr((e) => ...)`." | insert `.mapErr((e) => e)` after the operand of `try`, with parentheses by rule 1 of section 2.6 | no |
| `ts-try-no-result` | `try f()` in a function that returns no `Result`, in a `test` block, or in a top-level initializer | C: `try-outside-result` (`execution.md`, section 6.1, point 2) | "`try` returns the error from this function, so the function must return `Result`. Or handle the failure here with `match`." | none | - |
| `ts-error-stack` | `e.stack`, `e.cause` on an `Error` | C: `unknown-member`, the type is `Error` | "An `Error` has a `name` and a `message`, and no `<member>`." | none | - |

Notes on the rows:

- `ts-throw`: the fix is not safe, because callers that ignored the exception must now handle a `Result`. `throw` of any other value, or in a function without that result type, has no fix: the author chooses between a `Result` and `trap` (ERR2).
- `ts-try-catch` and `ts-finally` keep the blocks in their `TsForm`, so a name declared inside has the error type and gives no second diagnostic.
- `ts-try-error`: `<call>` in the message is the operand of `try` with the parentheses that the fix writes (rule 1 of section 2.6), so for `try await f()` the message shows `try (await f()).mapErr((e) => ...)`. The message keeps `(e) => ...` as written: the `...` marks the part that the author writes, and only the text that the fix inserts must parse. The fix writes the body `e`, as ERR1 and `execution.md`, section 6.1, give it, so the text parses. When `<E2>` converts to `<E>` by an implicit conversion (TYP8), the fixed text has no error. Otherwise the checker reports `type-mismatch` on `e` with the type that the body must have, and the author writes the conversion there. (CD-tsforms-21) When `<E>` is the prelude `Error` and `<E2>` is `Display`, `try` converts with no row (ERR1).
- `new Error(m)` is the row `ts-new` (section 8), and its fix writes `Error(m)` (`prelude-and-std.md`, section 15).

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-throw` | `throw new Error("port must be above 0")` | `return .Err(Error("port must be above 0"))` |
| `ts-try-catch` | `try { save(todo) } catch (e) { print(e) }` | by hand: `match (save(todo)) { .Ok(_) => {} .Err(e) => { print(e) } }` |
| `ts-finally` | `try { work() } finally { close() }` | by hand: `work()` then `close()` |
| `ts-try-error` | `const config = try json.decode<Config>(text)` in a `fn` that fails with `ApiError` | `const config = try json.decode<Config>(text).mapErr((e) => e)`, then by hand: `.mapErr((e) => ApiError.BadJson(string(e)))` |
| `ts-try-no-result` | `fn main() { const c = try load() }` | by hand: `fn main() { match (load()) { .Ok(c) => { print(c) } .Err(e) => { print(e) } } }` |
| `ts-error-stack` | `print(e.stack)` | by hand: `print(e.message)` |

## 12. Numbers

`int` and `float`, parsing, conversion to text, `Number` and `Math` (NUM1 to NUM6; `prelude-and-std.md`, sections 15.4 and 15.6).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-int-division` | `xs[n / 2]`, `const half: int = n / 2` | C: `division-gives-float` | "`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down)." | two fixes: `<a>.div(<b>)`; `Math.floor(<a> / <b>)` | no |
| `ts-int-then-float` | `let total = 0`, then `total += 1.5` | C: `start-as-float` | "`<name>` is an `int` because it starts as `<literal>`. Start it as `0.0`." | write the literal of the declaration with `.0` | no |
| `ts-parse-number` | `parseInt(s)`, `Number.parseInt(s)`, `parseFloat(s)`, `Number.parseFloat(s)`, `Number(x)` | C: `unknown-name`, the names `parseInt`, `parseFloat`, `Number` | "`int.parse(s)` and `float.parse(s)` read the whole text, and give `null` when it is not a number." For `Number(x)` on a number: "A number converts with a call of its type: `float(<x>)`." | `parseInt(<s>)` and `parseInt(<s>, 10)`: write `int.parse(<s>)`; `parseFloat(<s>)` and `Number(<s>)` on a `string`: write `float.parse(<s>)`; `Number(<x>)` on a number: write `float(<x>)` | no |
| `ts-to-string` | `String(x)`; `x.toString()` on a type that is not an array and not `string` | C: `unknown-name`, the name `String`; `unknown-member`, the member `toString` with no argument on a type that is not an array and not `string` | "The text of a value is `string(<x>)`, or a template: `` `${<x>}` ``." | write `string(<x>)` | yes when the type of `x` is `int`, `float`, `bool` or `string` |
| `ts-number-isnan` | `isNaN(x)`, `Number.isNaN(x)` | C: `unknown-name` | "A NaN test is a method: `<x>.isNaN()`." | write `<x>.isNaN()`, with parentheses by rule 1 of section 2.6 | yes when the type of `x` is `int` or `float` |
| `ts-number-isfinite` | `isFinite(x)`, `Number.isFinite(x)` | C: `unknown-name` | "A finite test is a method: `<x>.isFinite()`." | write `<x>.isFinite()`, with parentheses by rule 1 of section 2.6 | yes when the type of `x` is `int` or `float` |
| `ts-number-isinteger` | `Number.isInteger(x)` | C: `unknown-name` | "An `int` is always whole. For a `float` write `x.isFinite() && x % 1 == 0`." | on a `float`: write `<x>.isFinite() && <x> % 1 == 0`, in parentheses by rule 1 of section 2.6 | no |
| `ts-number-issafeinteger` | `Number.isSafeInteger(x)` | C: `unknown-name` | "Every `int` is safe: it holds 53 bits and traps on overflow." | none | - |
| `ts-number-safe-limits` | `Number.MAX_SAFE_INTEGER`, `Number.MIN_SAFE_INTEGER` | C: `unknown-name` | "The limits of `int` are `int.MAX` and `int.MIN`." | write `int.MAX` or `int.MIN` | yes |
| `ts-number-epsilon` | `Number.EPSILON`, `Number.MAX_VALUE` | C: `unknown-name` | "The constants of `float` are `float.EPSILON` and `float.MAX`." | write `float.EPSILON` or `float.MAX` | yes |
| `ts-number-min-value` | `Number.MIN_VALUE` | C: `unknown-name` | "Canoa 0.1 has no constant for the smallest positive `float`. Write the literal `5e-324`." | none | - |
| `ts-nan` | `NaN`, `Number.NaN` | C: `unknown-name` | "A NaN is `float.NaN`." | write `float.NaN` | yes |
| `ts-infinity` | `Infinity`, `Number.POSITIVE_INFINITY`, `Number.NEGATIVE_INFINITY` | C: `unknown-name` | "Infinity is `float.Infinity`, and `-float.Infinity` below zero." | write `float.Infinity` or `-float.Infinity` | yes |
| `ts-number-radix` | `x.toString(radix)` on a number | C: `unknown-member`, the member `toString` with one argument on `int`, `float` or a whole-number type `i8` to `u64` | "Canoa 0.1 has no text in another radix." | none | - |
| `ts-number-format` | `x.toPrecision(p)`, `x.toExponential(d)`, `x.toLocaleString()` | C: `unknown-member` | "Canoa 0.1 formats a number with `x.toFixed(d)` only, and has no locale." | none | - |
| `ts-math-pow` | `Math.pow(a, b)` | C: `unknown-member`, the member `pow` of `Math` | "A power is the operator `**`: `a ** b`." | write `<a> ** <b>` | no |
| `ts-math-fround` | `Math.fround(x)` | C: `unknown-member` | "A conversion is a call of the type: `f32(<x>)`." | write `f32(<x>)` | no |
| `ts-math-imul` | `Math.imul(a, b)`, `Math.clz32(x)` | C: `unknown-member` | "Multiply in a fixed-width type: `i32(a) * i32(b)`. Canoa 0.1 has no bit count." | none | - |
| `ts-math-random` | `Math.random()` | C: `unknown-member` | "Canoa 0.1 has no random numbers." With a note: "`std:random` comes in a later release." | none | - |
| `ts-math-hyperbolic` | `Math.sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `expm1`, `log1p` | C: `unknown-member` | "Canoa 0.1 has no `Math.<name>`." With a note: "It comes in a later release." | none | - |
| `ts-math-f16round` | `Math.f16round(x)`, `Math.sumPrecise(xs)` | C: `unknown-member` | "Canoa 0.1 has no `f16` type and no `Math.<name>`." | none | - |
| `ts-math-max-spread` | `Math.max(...xs)`, `Math.min(...xs)` | C: `argument-count` or `spread-argument` on a call of `Math.max` or `Math.min` whose one argument is a spread | "The largest element of an array is `xs.max()`, and the smallest `xs.min()`; both give `null` for an empty array." | write `<xs>.max()` or `<xs>.min()` | no |

Notes on the rows:

- `ts-int-division`: `n.div(2)` rounds toward zero and `Math.floor(n / 2)` rounds down; they differ on negative values, so the author chooses.
- `ts-int-then-float`: the fix changes the type of the binding, and with it every use, so it is not safe.
- `ts-parse-number`: the parsers give `T?`, read the whole text and accept no leading white space (NUM5), so the fix changes the type and the result on some inputs. `parseInt(s, r)` with another radix has no fix. `+s` is the row `ts-unary-plus` (ruling R1-083).
- `ts-to-string`: for these types `string(x)` gives the text that TypeScript gives (NUM5, STR7). For `xs.toString()` on an array the row is `ts-array-tostring` (section 14), and for `s.toString()` on a `string` the row is `ts-string-tostring` (section 13). `String(xs)` stays in this row, and `string(xs)` gives `[1, 2]` where TypeScript gives `1,2` (STR7), so for an array and for every other type the fix is not safe.
- `ts-number-isnan` and `ts-number-isfinite`: the global functions of TypeScript convert their argument first. On a number the result is the same, so the fix is safe there. A `float` has both methods, and an `int` has them through the implicit conversion to `float`; another number type needs `float(x)` first (`prelude-and-std.md`, section 4).
- `ts-number-safe-limits`, `ts-number-epsilon`, `ts-nan` and `ts-infinity`: the Canoa constants have the values of the TypeScript constants (`int.MAX` is `2^53 - 1`; NUM1, NUM2).
- `ts-math-pow`: `**` on two `int` values gives an `int` (NUM4), where `Math.pow` gives a number with a fraction, so the fix is not safe.
- `ts-math-max-spread`: `xs.max()` gives `T?`, and `Math.max()` of an empty array gives `-Infinity`, so the fix is not safe.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-int-division` | `const mid = xs[xs.length / 2]` | `const mid = xs[xs.length.div(2)]` |
| `ts-int-then-float` | `let total = 0; total += 1.5` | `let total = 0.0; total += 1.5` |
| `ts-parse-number` | `const port = parseInt(text)` | `const port = int.parse(text)` |
| `ts-to-string` | `const label = count.toString()` | `const label = string(count)` |
| `ts-number-isnan` | `if (Number.isNaN(ratio)) { }` | `if (ratio.isNaN()) { }` |
| `ts-number-isfinite` | `if (isFinite(ratio)) { }` | `if (ratio.isFinite()) { }` |
| `ts-number-isinteger` | `if (Number.isInteger(ratio)) { }` | `if (ratio.isFinite() && ratio % 1 == 0) { }` |
| `ts-number-issafeinteger` | `if (Number.isSafeInteger(n)) { }` | by hand: remove the test |
| `ts-number-safe-limits` | `let low = Number.MAX_SAFE_INTEGER` | `let low = int.MAX` |
| `ts-number-epsilon` | `if (Math.abs(a - b) < Number.EPSILON) { }` | `if (Math.abs(a - b) < float.EPSILON) { }` |
| `ts-number-min-value` | `const tiny = Number.MIN_VALUE` | by hand: `const tiny = 5e-324` |
| `ts-nan` | `let best = NaN` | `let best = float.NaN` |
| `ts-infinity` | `let low = Infinity` | `let low = float.Infinity` |
| `ts-number-radix` | `const hex = n.toString(16)` | by hand: a loop over the digits |
| `ts-number-format` | `const text = price.toPrecision(3)` | by hand: `const text = price.toFixed(2)` |
| `ts-math-pow` | `const area = Math.pow(side, 2)` | `const area = side ** 2` |
| `ts-math-fround` | `const f = Math.fround(x)` | `const f = f32(x)` |
| `ts-math-imul` | `const h = Math.imul(a, 31)` | by hand: `const h = i32(a) * i32(31)` |
| `ts-math-random` | `const r = Math.random()` | by hand: none in 0.1 |
| `ts-math-hyperbolic` | `const y = Math.tanh(x)` | by hand: `const y = (Math.exp(2.0 * x) - 1.0) / (Math.exp(2.0 * x) + 1.0)` |
| `ts-math-f16round` | `const h = Math.f16round(x)` | by hand: none in 0.1 |
| `ts-math-max-spread` | `const top = Math.max(...scores)` | `const top = scores.max()` |

## 13. Strings

Quotes, regular expressions, `char`, length, index, and the `string` names of TypeScript (SYN10, STR1 to STR7, STD4; `prelude-and-std.md`, section 15.2).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-single-quote` | `'text'` with no scalar or two or more | L: a `STRING_LIT` from single quotes | "A string takes double quotes. `'c'` is one `char`." | write the text in double quotes, with each `"` escaped and each `\'` written `'` | yes |
| `ts-regex` | `/ab+c/g` where an operand starts | L: a `TS_REGEX` token (`grammar.md`, section 3.10) | "Canoa 0.1 has no regular expressions: search with the methods of `string`, such as `includes`, `split` and `replaceAll`." With a note: "`std:regex` comes in a later release." | none | - |
| `ts-char-string` | `xs.join(',')`, `c == "a"` | C: `char-string` | "`<expr>` is a `<A>`, and a `<B>` is expected." with the form: "Write `\"<c>\"`." or "Write `'<c>'`." | write the other literal form | yes |
| `ts-string-length` | `s.length` | C: `unknown-member`, the type is `string` and the member `length` | "A `string` has no `length`, because a count reads the whole text: test with `<s>.isEmpty`, or count with `<s>.count()`." | `<s>.length == 0` becomes `<s>.isEmpty`; `<s>.length > 0` and `<s>.length != 0` become `!<s>.isEmpty`; any other use becomes `<s>.count()` | yes for the two tests; no for `count()` |
| `ts-string-index` | `s[i]` | C: `string-index` | "A `string` has no `[]`. Write `s.at(i)`, or `for (const c of s)`." | none | - |
| `ts-string-charat` | `s.charAt(i)` | C: `unknown-member` | "A scalar of a string is `<s>.at(i)`, which gives `char?`." | write `<s>.at(<i>)` | no |
| `ts-string-charcodeat` | `s.charCodeAt(i)` | C: `unknown-member` | "Canoa has scalars, not UTF-16 units. The code of a scalar is `<s>.at(i)?.code`." | write `<s>.at(<i>)?.code` | no |
| `ts-string-codepointat` | `s.codePointAt(i)` | C: `unknown-member` | "The code of a scalar is `<s>.at(i)?.code`; the position counts scalars." | write `<s>.at(<i>)?.code` | no |
| `ts-string-concat` | `s.concat(t, ...)` | C: `unknown-member` | "Strings join with `+` or a template: `<s> + <t>`." | write `<s> + <t> + ...` | yes when every argument is a `string` |
| `ts-string-localecompare` | `s.localeCompare(t)` | C: `unknown-member` | "Canoa orders strings by scalar, with no locale: `compare(<s>, <t>)`." | write `compare(<s>, <t>)` | no |
| `ts-string-regex` | `s.match(r)`, `s.matchAll(r)`, `s.search(r)` | C: `unknown-member` | "Canoa 0.1 has no regular expressions: search with the methods of `string`, such as `includes`, `split` and `replaceAll`." With a note: "`std:regex` comes in a later release." | none | - |
| `ts-string-normalize` | `s.normalize()` | C: `unknown-member` | "Canoa never normalizes a string, and 0.1 has no `normalize`." | none | - |
| `ts-string-replace` | `s.replace(a, b)` | C: `unknown-member` | "`replace` changes the first match only. Write `<s>.replaceAll(a, b)` for every match, or `<s>.splitOnce(a)` for the first." | none | - |
| `ts-string-substring` | `s.substring(a, b)`, `s.substr(a, n)` | C: `unknown-member` | "A part of a string is `<s>.slice(a, b)`." | for `substring(<a>, <b>)`: write `slice(<a>, <b>)`; for `substr`: none | no |
| `ts-string-locale-case` | `s.toLocaleLowerCase()`, `s.toLocaleUpperCase()` | C: `unknown-member` | "Canoa has no locale: write `<s>.toLowerCase()` or `<s>.toUpperCase()`." | write `toLowerCase()` or `toUpperCase()` | no |
| `ts-string-tostring` | `s.toString()`, `s.valueOf()` on a `string` | C: `unknown-member` | "`<s>` is already a `string`." | write `<s>` | yes |
| `ts-string-trimleft` | `s.trimLeft()`, `s.trimRight()` | C: `unknown-member` | "Write `<s>.trimStart()` or `<s>.trimEnd()`." | write `trimStart()` or `trimEnd()` | yes |
| `ts-string-wellformed` | `s.isWellFormed()`, `s.toWellFormed()` | C: `unknown-member` | "A Canoa string is always well formed: `isWellFormed()` would be `true`, and `toWellFormed()` the string itself." | none | - |
| `ts-string-split-empty` | `s.split("")` with the literal `""` and one argument | C: own | "`split(\"\")` is not the list of scalars in Canoa: write `<s>.chars()`." | write `<s>.chars()` | no |
| `ts-string-position-argument` | `s.includes(t, p)`, `s.startsWith(t, p)`, `s.endsWith(t, p)` | C: `argument-count`, a call of one of these three members on a `string` with two arguments | For `includes`: "`includes` takes one argument in Canoa: write `<s>.slice(<p>).includes(<t>)`." For `startsWith`: "`startsWith` takes one argument in Canoa: write `<s>.slice(<p>).startsWith(<t>)`." For `endsWith`: "`endsWith` takes one argument in Canoa: write `<s>.slice(0, <p>).endsWith(<t>)`." | for `includes`: write `<s>.slice(<p>).includes(<t>)`; for `startsWith`: write `<s>.slice(<p>).startsWith(<t>)`; for `endsWith`: write `<s>.slice(0, <p>).endsWith(<t>)` | no |
| `ts-string-position-argument` | `s.indexOf(t, p)`, `s.lastIndexOf(t, p)` | C: `argument-count`, a call of one of these two members on a `string` with two arguments | For `indexOf`: "`indexOf` takes one argument in Canoa: write `<s>.slice(<p>).indexOf(<t>)`, whose result counts from `<p>`." For `lastIndexOf`: "`lastIndexOf` takes one argument in Canoa: write `<s>.slice(0, <p> + <t>.count()).lastIndexOf(<t>)`." | none | - |
| `ts-string-split-limit` | `s.split(t, n)` | C: `argument-count`, a call of `split` on a `string` with two arguments | "`split` takes one argument in Canoa: write `<s>.split(<t>).slice(0, <n>)`." | write `<s>.split(<t>).slice(0, <n>)` | no |
| `ts-string-replace-function` | `s.replaceAll(t, f)` with a function `f` | C: `type-mismatch`, the second argument of `replaceAll` on a `string` is a lambda or has a function type | "`replaceAll` takes the replacement as a `string` in Canoa: write `<s>.split(<t>).join(r)`, where `r` is the replacement text." | none | - |
| `ts-string-fromcharcode` | `String.fromCharCode(n)` | C: `unknown-name`, the name `String` | "Canoa has scalars, not UTF-16 units: `string(char(<n>))`." | write `string(char(<n>))` | no |
| `ts-string-fromcodepoint` | `String.fromCodePoint(n)` | C: `unknown-name`, the name `String` | "A string of one scalar is `string(char(<n>))`." | write `string(char(<n>))` | yes |

Notes on the rows:

- `ts-single-quote`: `'c'` with one scalar is a legal `char` and gives no row (`grammar.md`, section 3.6).
- `ts-regex`: a call whose argument is a `ts-regex` form gives no `unknown-member` for the member that it calls (`types-and-checking.md`, section 3.7). So `s.match(/a+/)`, `s.search(/a/)` and `s.replace(/a/g, "b")` give only `ts-regex`. `s.split(/,\s*/)` gives only `ts-regex` too, because its argument has the error type.
- `ts-char-string`: `','` and `","` have the same text in TypeScript, so the fix keeps the result.
- `ts-string-length`: `isEmpty` gives the result of `length == 0` on every string. `count()` counts scalars and `length` counts UTF-16 units, so that fix is not safe (STR2).
- `ts-string-charat`, `ts-string-charcodeat` and `ts-string-codepointat`: positions count scalars, and the result is optional, so the fixes are not safe.
- `ts-string-concat`: on strings `+` is the join of `concat`, so the fix is safe there.
- `ts-string-substring`: `substring` swaps its arguments when `a > b`, and `slice` does not, so the fix is not safe. `substr` takes a length, and a fix would need `a` twice.
- `ts-string-split-empty`: `split` with an empty literal is a compile error of STR3; a separator that is empty at run time traps (`prelude-and-std.md`, section 15.2). The row names that error. `chars()` gives `char[]`, not `string[]`, so the fix is not safe.
- `ts-string-position-argument`: positions count scalars (STR2), and a negative position counts from the end in `slice` while TypeScript reads it as 0, so no fix is safe. The form of `indexOf` gives a position from `p`, and the form of `lastIndexOf` writes `t` two times. So these two have no fix, as `substr` of `ts-string-substring` has none.
- `ts-string-split-limit`: TypeScript reads the limit with ToUint32, so a negative limit keeps every part there, and the fix is not safe. `ts-string-split-empty` holds for a call of `split` with one argument. `s.split("", n)` gets this row, and its fix gives `s.split("").slice(0, n)`, which then gets `ts-string-split-empty`.
- `ts-string-replace-function`: for a lambda argument the checker tests this shape before it types the lambda. It reports the row with the code of `type-mismatch` and types the lambda with the expected type `{error}` (`types-and-checking.md`, section 6.5, point 1). So the form gives one diagnostic and no `lambda-parameter-type`, as `ts-and-guard` does (CD-tsforms-18). `split(t).join(r)` reads no `$` in `r`, as TypeScript reads no `$` in the result of a replacer function, while `replaceAll(t, r)` reads `$$`, `$&`, `` $` `` and `$'` (STR3). (CD-tsforms-28)
- `ts-string-fromcodepoint`: `char(n)` traps where TypeScript throws, and gives the same text on every other input, so the fix is safe (rule 3 of section 2.6). `fromCharCode` takes a UTF-16 unit, so its fix is not safe.
- `String.raw` before a template is the row `ts-tagged-template` (section 6). The parser reads the form into an opaque `TsForm`, so the checker never looks up the name `String` in it.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-single-quote` | `const label = 'done'` | `const label = "done"` |
| `ts-regex` | `const words = line.split(/\s+/)` | by hand: `const words = line.split(" ")` |
| `ts-char-string` | `const line = names.join(',')` | `const line = names.join(",")` |
| `ts-string-length` | `if (name.length == 0) { }` | `if (name.isEmpty) { }` |
| `ts-string-index` | `const first = name[0]` | by hand: `const first = name.at(0)` |
| `ts-string-charat` | `const first = name.charAt(0)` | `const first = name.at(0)` |
| `ts-string-charcodeat` | `const code = name.charCodeAt(0)` | `const code = name.at(0)?.code` |
| `ts-string-codepointat` | `const code = name.codePointAt(0)` | `const code = name.at(0)?.code` |
| `ts-string-concat` | `const full = first.concat(" ", last)` | `const full = first + " " + last` |
| `ts-string-localecompare` | `names.sort((a, b) => a.localeCompare(b))` | `names.sort((a, b) => compare(a, b))` |
| `ts-string-regex` | `const m = text.match(pattern)` | by hand: none in 0.1 |
| `ts-string-normalize` | `const key = name.normalize()` | by hand: `const key = name` |
| `ts-string-replace` | `const out = text.replace("a", "b")` | by hand: `const out = text.replaceAll("a", "b")` |
| `ts-string-substring` | `const head = text.substring(0, 3)` | `const head = text.slice(0, 3)` |
| `ts-string-locale-case` | `const key = name.toLocaleLowerCase()` | `const key = name.toLowerCase()` |
| `ts-string-tostring` | `const copy = name.toString()` | `const copy = name` |
| `ts-string-trimleft` | `const rest = line.trimLeft()` | `const rest = line.trimStart()` |
| `ts-string-wellformed` | `if (name.isWellFormed()) { }` | by hand: remove the test |
| `ts-string-split-empty` | `const letters = word.split("")` | `const letters = word.chars()` |
| `ts-string-position-argument` | `if (line.startsWith("#", 1)) { }` | `if (line.slice(1).startsWith("#")) { }` |
| `ts-string-position-argument` (`indexOf`) | `const i = text.indexOf("a", 2)` | by hand: `const i = text.slice(2).indexOf("a")`, whose result counts from 2 |
| `ts-string-split-limit` | `const head = csv.split(",", 2)` | `const head = csv.split(",").slice(0, 2)` |
| `ts-string-replace-function` | `const out = text.replaceAll("x", (m) => m.toUpperCase())` | by hand: `const out = text.split("x").join("X")` |
| `ts-string-fromcharcode` | `const a = String.fromCharCode(65)` | `const a = string(char(65))` |
| `ts-string-fromcodepoint` | `const smile = String.fromCodePoint(0x1F600)` | `const smile = string(char(0x1F600))` |

## 14. Arrays and collections

Arrays, `Map` and `Set` (TYP5, STD1, VAL10; `prelude-and-std.md`, sections 15.1 and 15.3).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-array-copywithin` | `xs.copyWithin(...)` | C: `unknown-member` | "Canoa 0.1 has no `copyWithin`. Assign the elements, or exchange two with `xs.swap(i, j)`." | none | - |
| `ts-array-fill` | `xs.fill(v)` | C: `unknown-member` | "Canoa has no `fill`. Make a new array with `Array.filled(n, v)`, or set each element: `for (&x of xs) { x = v }`." | for a statement `<xs>.fill(<v>)` with one argument, `<v>` a literal or a name: write `for (&<e> of <xs>) { <e> = <v> }`, with `<e>` the new name of `x` by rule 6 of section 2.6 | yes when `<xs>` is a place whose root can change |
| `ts-array-flat` | `xs.flat()` | C: `unknown-member` | "Canoa has no `flat`. Join one level with `xs.flatMap((x) => x)`." | for `flat()` with no argument: write `flatMap((x) => x)` | yes |
| `ts-array-keys` | `xs.keys()` on an array | C: `unknown-member` | "The indexes of an array are a range: `0..<<xs>.length`." | write `0..<<xs>.length` | yes in the head of a `for`; no elsewhere |
| `ts-array-reduceright` | `xs.reduceRight(f, init)` | C: `unknown-member` | "Canoa has no `reduceRight`. Write `<xs>.toReversed().reduce(f, init)`; the index of the callback then counts in the reversed array." | write `toReversed().reduce(<f>, <init>)` | no |
| `ts-array-tolocalestring` | `xs.toLocaleString()` | C: `unknown-member` | "Canoa 0.1 has no locale. Join the elements: `<xs>.join(\", \")`." | write `join(", ")` | no |
| `ts-array-tospliced` | `xs.toSpliced(...)` | C: `unknown-member` | "Canoa has no `toSpliced`. Copy, then change the copy: `let ys = xs.slice()`, then `ys.splice(...)`." | none | - |
| `ts-array-tostring` | `xs.toString()` on an array | C: `unknown-member` | "The text of an array with commas is `<xs>.join(\",\")`; `string(<xs>)` gives `[1, 2]`." | write `join(",")` | yes when the element type is `int`, `float`, `bool` or `string` |
| `ts-array-values` | `xs.values()` on an array | C: `unknown-member` | "An array is iterable itself: write `<xs>`." | write `<xs>` | yes |
| `ts-array-with` | `xs.with(i, v)` | C: `unknown-member` | "Canoa has no `with`. Copy, then change the copy: `let ys = xs.slice()`, then `ys[i] = v`." | none | - |
| `ts-array-from` | `Array.from(x)` | C: `unknown-member`, the member `from` of `Array` | "Each source has its own form: `s.chars()`, `m.keys()`, `set.values()`, `Array.filled(n, v)`." | none | - |
| `ts-array-isarray` | `Array.isArray(x)` | C: `unknown-member` | "Every type is known when compiling, so Canoa has no `isArray`." | none | - |
| `ts-array-of` | `Array.of(a, b)` | C: `unknown-member` | "An array is a literal: `[<a>, <b>]`." | write `[<a>, <b>, ...]` | yes when the arguments have one type |
| `ts-array-new` | `Array(n).fill(v)`, `new Array(n).fill(v)` | C: `type-as-value` on `Array(n)`; `new-on-canoa-value` on `new Array(n)` | "An array of `n` copies of a value is `Array.filled(<n>, <v>)`." | write `Array.filled(<n>, <v>)` | yes |
| `ts-array-new` | `new Array(n)`, `Array(n)` with no `fill` | C: the same | "Canoa has no array with empty slots. Write `Array.filled(<n>, v)` with a first value." | none | - |
| `ts-length-zero` | `xs.length = 0` | C: `not-a-place`, the place is `length` of an array | "The length of an array is read-only. Write `<xs>.clear()`." | write `<xs>.clear()` | yes |
| `ts-index-of` | `xs.indexOf(x) == -1`, `!= -1` | C: own | "`indexOf` gives `null` when nothing is found: write `<call> == null`, or `<xs>.includes(<x>)`." | two fixes: `== -1` becomes `== null`, `!= -1` becomes `!= null`; `!<xs>.includes(<x>)` or `<xs>.includes(<x>)` | yes for the first fix; no for the second |
| `ts-index-of-compare` | `xs.indexOf(x) >= 0`, `> -1`, `< 0` | C: `optional-compare`, the left operand is a call of `indexOf` or `lastIndexOf` on an array or a string, and the operator and the right operand are `>= 0`, `> -1` or `< 0` | "`indexOf` gives `null` when nothing is found: write `<call> == null`, or `<xs>.includes(<x>)`." | two fixes: `>= 0` and `> -1` become `!= null`, `< 0` becomes `== null`; `<xs>.includes(<x>)` or `!<xs>.includes(<x>)` | yes for the first fix; no for the second |
| `ts-sort-float` | `xs.sort((a, b) => a.price - b.price)` with a `float` key | C: `type-mismatch`, the result of a comparator is a `float` | "A comparator gives an `int`. Sort by a key: `<xs>.sortBy((p) => p.<key>)`." | when the comparator is `(a, b) => a.<path> - b.<path>`: write `sortBy((<p>) => <p>.<path>)`, with `<p>` the new name of `p` by rule 6 of section 2.6 | no |
| `ts-empty-array` | `const xs = []` | C: `empty-array-no-type` | "Cannot tell the type of `[]`. Write the type: `const xs: int[] = []`." | none | - |
| `ts-mixed-array` | `const xs = [1, "two"]`, then a use as an array | C: `mixed-array`; `array-is-tuple` | "The elements of this array give `<A>` and `<B>`." For a literal that became a tuple: "This literal is the tuple `[<A>, <B>]`, because its elements have different types." | none | - |
| `ts-map-index` | `m[k]`, `m[k] = v` on a `Map` | C: `map-index` | "A `Map` has no `[]`. Write `m.get(k)` or `m.set(k, v)`." | a read `<m>[<k>]`: write `<m>.get(<k>)`; a statement `<m>[<k>] = <v>`: write `<m>.set(<k>, <v>)` | no |
| `ts-set-keys` | `set.keys()`, `set.entries()` on a `Set` | C: `unknown-member` | "The elements of a set are `<s>.values()`." | for `keys()`: write `values()` | yes |
| `ts-set-operations` | `s.union(t)`, `s.intersection(t)`, `s.difference(t)`, `s.symmetricDifference(t)`, `s.isSubsetOf(t)`, `s.isSupersetOf(t)`, `s.isDisjointFrom(t)` | C: `unknown-member` | "Canoa 0.1 has no set operations. Write a loop with `has` and `add`." | none | - |

Notes on the rows:

- `ts-array-fill`: `fill` changes the array in place, and so does the loop with `&`. `xs.fill(v, start, end)` has no fix.
- `ts-array-keys`: in a `for` head the range gives the indexes that the iterator gives. Elsewhere a range is not an array, so the uses change.
- `ts-array-tostring`: for these element types `join(",")` gives the text of TypeScript (NUM5).
- `ts-array-new`: `Array` is a name space with no `construct` in user code (`prelude-and-std.md`, section 2.2, point 5), so `Array(n)` is the error `type-as-value` (`types-and-checking.md`, section 3.2, lookup point 3). `new Array(n)` has no `ts-new` row, because this row names the Canoa form (section 8).
- `ts-length-zero`: `length` is a `@property` and not a place, so the checker reports `not-a-place`.
- `ts-index-of` is an own row: `indexOf` gives `int?`, and `xs.indexOf(x) == -1` is legal Canoa that is always `false`. The checker reports this shape where the left operand is a call of `indexOf` or `lastIndexOf` on an array or a string, the operator is `==` or `!=`, and the right operand is the literal `-1` (STD1 rule 1; `prelude-and-std.md`, section 15.1). The first fix gives the result that TypeScript gives, so it is safe.
- `ts-index-of-compare`: a comparison with an `int?` operand is the error `optional-compare` (`types-and-checking.md`, section 6.6), so this row has that finder and no code of its own. `types-and-checking.md`, section 17.1, gives `optional-compare` no fix; this row adds two (CD-tsforms-3). The first fix gives the result that TypeScript gives, so it is safe.
- `ts-sort-float`: `sortBy` orders by `compare` (VAL10), and the comparator of TypeScript orders a NaN in another place, so the fix is not safe.
- `ts-map-index`: `m.get(k)` gives `V?`, so the uses of a read change. `types-and-checking.md`, section 17.1, gives `map-index` no fix; this row adds the fix and keeps it not safe (CD-tsforms-3).
- `Map.groupBy` is the row `ts-object-groupby` (section 8).

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-array-copywithin` | `xs.copyWithin(0, 3)` | by hand: `xs[0] = xs[3]` and the next elements |
| `ts-array-fill` | `scores.fill(0)` | `for (&x of scores) { x = 0 }` |
| `ts-array-flat` | `const all = groups.flat()` | `const all = groups.flatMap((x) => x)` |
| `ts-array-keys` | `for (const i of names.keys()) { print(i) }` | `for (const i of 0..<names.length) { print(i) }` |
| `ts-array-reduceright` | `const s = xs.reduceRight((acc, x) => acc + x, 0)` | `const s = xs.toReversed().reduce((acc, x) => acc + x, 0)` |
| `ts-array-tolocalestring` | `const text = prices.toLocaleString()` | `const text = prices.join(", ")` |
| `ts-array-tospliced` | `const ys = xs.toSpliced(1, 1)` | by hand: `let ys = xs.slice(); ys.splice(1, 1)` |
| `ts-array-tostring` | `const text = ids.toString()` | `const text = ids.join(",")` |
| `ts-array-values` | `for (const x of xs.values()) { print(x) }` | `for (const x of xs) { print(x) }` |
| `ts-array-with` | `const ys = xs.with(0, 9)` | by hand: `let ys = xs.slice(); ys[0] = 9` |
| `ts-array-from` | `const letters = Array.from(word)` | by hand: `const letters = word.chars()` |
| `ts-array-isarray` | `if (Array.isArray(x)) { }` | by hand: remove the test |
| `ts-array-of` | `const xs = Array.of(1, 2, 3)` | `const xs = [1, 2, 3]` |
| `ts-array-new` | `const grid = Array(9).fill(0)` | `const grid = Array.filled(9, 0)` |
| `ts-length-zero` | `todos.length = 0` | `todos.clear()` |
| `ts-index-of` | `if (names.indexOf(name) == -1) { }` | `if (names.indexOf(name) == null) { }` |
| `ts-index-of-compare` | `if (names.indexOf(name) >= 0) { }` | `if (names.indexOf(name) != null) { }` |
| `ts-sort-float` | `items.sort((a, b) => a.price - b.price)` | `items.sortBy((p) => p.price)` |
| `ts-empty-array` | `const ids = []` | by hand: `const ids: int[] = []` |
| `ts-mixed-array` | `const row = [1, "two"]; row.map((x) => x)` | by hand: `const row: string[] = ["1", "two"]` |
| `ts-map-index` | `const age = ages[name]` | `const age = ages.get(name)` |
| `ts-set-keys` | `for (const k of seen.keys()) { print(k) }` | `for (const k of seen.values()) { print(k) }` |
| `ts-set-operations` | `const both = a.intersection(b)` | by hand: a loop over `a.values()` with `b.has(x)` and `both.add(x)` |

## 15. JSON and console

`JSON` and `console` (STD1, STD3, STR7; `prelude-and-std.md`, sections 3.1 and 15.5).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-json` | `JSON.parse(s)`, `JSON.stringify(v)` with one argument | C: `unknown-name`, the name `JSON` | "`json.decode<T>(s)` names the type and gives a `Result`; `json.encode(v)` writes the value. Both are in `std:json`." | for `JSON.stringify(<v>)`: write `json.encode(<v>)`, with the import of rule 2 of section 2.6; for `JSON.parse`: none | no |
| `ts-json-indent` | `JSON.stringify(v, null, n)`, `JSON.stringify(v, f)` | C: `unknown-name`, the name `JSON` | "Canoa 0.1 writes JSON without indentation and without a replacer: `json.encode(v)`." | none | - |
| `ts-console` | `console.log(...)`, `console.info(...)`, `console.debug(...)` | C: `unknown-name`, the name `console` | "`print(x)` prints one line of text." | one argument: `print(<x>)`; no argument: `print("")`; two or more: `print(<template>)` (section 15.1) | yes when every argument is a `string`, an `int`, a `float` or a `bool`, except by rule 4 of section 15.1 |
| `ts-console` | `print(a, b)` | C: `argument-count` on a call of the prelude `print` | "`print` takes one value. Join the values in a template: `` print(`${a} ${b}`) ``." | `print(<template>)` (section 15.1) | yes when every argument is a `string`, an `int`, a `float` or a `bool` |
| `ts-console-assert` | `console.assert(c, m)` | C: `unknown-name`, the name `console` | "Canoa tests a condition with `assert(c, m)`, which traps, or fails the test, when `c` is `false`." | write `assert(<c>, <m>)` | no |
| `ts-console-error` | `console.error`, `console.warn`, `console.trace`, `console.table`, `console.dir`, `console.time`, `console.timeEnd`, `console.count`, `console.group` | C: `unknown-name`, the name `console` | "Canoa 0.1 has no portable writer for standard error: write `print(x)`. On a TypeScript target, `import { console } from \"ts:global\"` gives the TypeScript `console`." | for `error` and `warn` with one argument: write `print(<x>)` | no |

### 15.1 The template of `ts-console`

The fix of `ts-console` with two or more arguments writes one template, as `console.log` joins its arguments with one space (CD-tsforms-22):

1. The template starts and ends with `` ` ``. The parts follow in the order of the arguments, with one space between two parts.
2. A string literal argument adds its text as a string literal part of `ts-plus-text` does (section 7). Every other argument adds a hole `${<arg>}` with its source text.
3. The template is the one argument of `print`.
4. With two or more arguments, `console.log` reads a first argument that is a `string` as a format (`%s`, `%d`, `%%`). So the fix of `console.log`, `console.info` and `console.debug` does not exist when that argument is a string literal that holds `%`, and it is not safe when that argument is a `string` that is not a literal. The shape `print(a, b)` has no format, and this rule does not apply to it.

On a `string`, an `int`, a `float` and a `bool`, a hole gives the text that `console.log` prints (NUM5, STR7), so the fix is safe for those types. On a record, an array or an enum the text differs, and the fix is not safe.

Notes on the rows:

- `ts-json`: `json.decode<T>` needs a type that the text does not name, and gives a `Result`, so `JSON.parse` has no fix. `json.encode` writes the wire format of STD3, which differs from `JSON.stringify` for a `Map`, an `i64` and a NaN, so its fix is not safe.
- `ts-console`, second shape: `print` takes one argument (`prelude-and-std.md`, section 3.1), and the call `print(a, b)` comes from the habit of `console.log`, so `argument-count` gives this row (CD-tsforms-3).
- `ts-console-assert`: `console.assert` only writes; `assert` stops the program or fails the test, so the fix is not safe.
- `ts-console-error`: `print` writes to standard output, not standard error, so the fix is not safe.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-json` | `const text = JSON.stringify(todo)` | `const text = json.encode(todo)`, and `import * as json from "std:json"` |
| `ts-json-indent` | `const text = JSON.stringify(todo, null, 2)` | by hand: `const text = json.encode(todo)` |
| `ts-console` | `console.log("total", total)` | ``print(`total ${total}`)`` |
| `ts-console` (`print`) | `print("total", total)` | ``print(`total ${total}`)`` |
| `ts-console-assert` | `console.assert(n > 0, "n must be positive")` | `assert(n > 0, "n must be positive")` |
| `ts-console-error` | `console.error("no file")` | `print("no file")` |

## 16. Tooling habits

Module bodies, tests, `"use strict"`, the process, timers, `fetch`, dates and browser globals (MOD3, MOD4, STD4, FFI4).

| Key | TypeScript form | Found by | Message | Fix | Safe |
| --- | --- | --- | --- | --- | --- |
| `ts-top-level` | a statement at the top level of a module | C: `top-level-statement` (step 1) | "A module holds declarations. Put this code in `export fn main()`." | when the module has no `main`: move the statements, in order, into `export fn main() { ... }` at the place of the first one | no |
| `ts-test-call` | `test("name", () => { ... })`, `it("name", ...)` at the top level | C: `top-level-statement` (step 1), the statement is a call of `test` or `it` with two arguments: a string literal and a lambda with no parameter whose body is a block | "A test is written `test \"<name>\" { ... }`." | write `test "<name>" <block>`, with the block of the lambda | yes |
| `ts-test-call` | `describe(...)`, `beforeEach(...)`, `afterEach(...)`, `beforeAll(...)`, `afterAll(...)` at the top level | C: `top-level-statement` (step 1) | "Canoa has no `<name>`: write each test as `test \"name\" { ... }` at the top level, and call the set-up code in it." | none | - |
| `ts-expect` | `expect(a).toBe(b)`, `expect(a).toEqual(b)`, `expect(c).toBeTruthy()` | C: `unknown-name`, the name `expect` | "Canoa checks a value with `assertEqual(<a>, <b>)` or `assert(<c>)`." | `toBe` and `toEqual`: write `assertEqual(<a>, <b>)`; `toBeTruthy`: write `assert(<c>)`; any other matcher: none | no |
| `ts-use-strict` | `"use strict"` as a statement | C: `top-level-statement` or `dropped-value`, the statement is the string literal `"use strict"` or `'use strict'` | "A Canoa module is always strict. Remove `\"use strict\"`." | delete the statement and its line | yes |
| `ts-process` | `process.env.X`, `process.env["X"]`, `process.argv` | C: `unknown-name`, the name `process` with the member `env` or `argv`; `unknown-member` on the module `process` | "Read the environment with `env.get(\"<X>\")` from `std:env`, and the arguments with `process.args()` from `std:process`." | `process.env.<X>` and `process.env["<X>"]`: write `env.get("<X>")`, with the import; `process.argv`: write `process.args()`, with the import | yes for `env`; no for `argv` |
| `ts-timers` | `setTimeout(f, ms)`, `setInterval(f, ms)`, `clearTimeout(t)`, `clearInterval(t)` | C: `unknown-name` | "Wait with `await time.sleep(ms)` from `std:time`, and run work beside the caller with `spawn`." | none | - |
| `ts-fetch` | `fetch(url)`, `fetch(url, options)` | C: `unknown-name`, the name `fetch` | "A request is `await http.fetch({ url: <url> })` from `std:http`, and gives a `Result`." | for one argument: write `http.fetch({ url: <url> })`, with the import | no |
| `ts-date` | `Date.now()`; `new Date(...)`, `Date.parse(s)` | C: `unknown-name`, the name `Date` | "The clock is `time.now()` from `std:time`, in milliseconds. Canoa 0.1 has no dates." | for `Date.now()`: write `time.now()`, with the import | yes for `Date.now()` |
| `ts-dom-global` | `document`, `window`, `navigator`, `location`, `localStorage`, `sessionStorage`, `globalThis`, `alert`, `requestAnimationFrame`, `performance` | C: `unknown-name` | "`<name>` is a TypeScript global. Import it on a TypeScript target: `import { <name> } from \"ts:global\"`." | insert `import { <name> } from "ts:global"` with the imports | no |

Notes on the rows:

- `ts-top-level`: the fix moves only statements; declarations stay where they are. When the module already has `main`, the author chooses where the code goes. A program needs `main` only in its entry module (MOD3), so the fix is not safe.
- `ts-test-call`: the body of a `test` may hold `await` (MOD4), so an `async` lambda gives the same block. The name of a test is a string literal (`execution.md`, section 8.1). With `describe`, the inner `it` calls stand inside the lambda of `describe`, so only `describe` is reported.
- `ts-expect`: `toBe` compares by identity in TypeScript, and `assertEqual` compares by content (VAL10), so the fix is not safe.
- `ts-process`: `env.get` gives `string?`, as `process.env.X` gives `string | undefined`. `process.argv` holds the path of the runtime and of the script before the arguments, and `process.args()` does not, so its fix is not safe. `process.exit(n)` is Canoa after `import * as process from "std:process"`; without the import, `unknown-name` names it (MOD1).
- `ts-timers`: a callback that runs later has no Canoa form in 0.1 other than a task that sleeps; the author writes it.
- `ts-date`: `Date.now()` and `time.now()` give the same whole milliseconds (`prelude-and-std.md`, section 18.1).
- `ts-dom-global`: the list of names is closed in 0.1. A global that is not in the list gets `unknown-name`. (CD-tsforms-23) The import is legal only on a TypeScript target, so the fix is not safe.

Samples:

| Key | TypeScript | Canoa after the fix |
| --- | --- | --- |
| `ts-expect` | `expect(sum(1, 2)).toBe(3)` | `assertEqual(sum(1, 2), 3)` |
| `ts-use-strict` | `"use strict"` | the line is removed |
| `ts-process` | `const port = process.env.PORT ?? "8080"` | `const port = env.get("PORT") ?? "8080"`, and `import * as env from "std:env"` |
| `ts-timers` | `setTimeout(() => print("late"), 100)` | by hand: `spawn later()`, with `async fn later() { await time.sleep(100); print("late") }` |
| `ts-fetch` | `const res = await fetch("/api/users")` | `const res = await http.fetch({ url: "/api/users" })`, and `import * as http from "std:http"` |
| `ts-date` | `const start = Date.now()` | `const start = time.now()`, and `import * as time from "std:time"` |
| `ts-dom-global` | `document.title = "Todos"` | `document.title = "Todos"`, and `import { document } from "ts:global"` |

```typescript
// ts-top-level
const names = ["Ann", "Bo"]
for (const n of names) {
  print(n)
}
```

```canoa
const names = ["Ann", "Bo"]
export fn main() {
  for (const n of names) {
    print(n)
  }
}
```

The `const` is a declaration and stays at the top level; only the `for` statement moves.

```typescript
// ts-test-call
test("adds two numbers", () => {
  assertEqual(1 + 2, 3)
})
```

```canoa
test "adds two numbers" {
  assertEqual(1 + 2, 3)
}
```

## 17. Forms that are not errors

These TypeScript forms are Canoa with the same meaning. They get no row and no diagnostic. The page of section 20 prints this list under "The same in Canoa". Each item names the decision that gives the form.

| TypeScript form | Canoa | Decision |
| --- | --- | --- |
| `const x = 1`, `let x = 1`, with or without a type | the same; one name for each `const` or `let` | SYN3 |
| `// line` and `/* block */` comments | the same | SYN1 |
| a line end or `;` at the end of a statement | the same | SYN2 |
| `fn` declarations with typed parameters and a result type; default values; a rest parameter `...xs: T[]` | the same | SYN11 |
| optional parameters and fields `x?: T` | the same; the type is `T?` | SYN11, TYP4 |
| arrow lambdas `(x) => x + 1`, `(x: int) => { ... }`, `async (x) => ...` | the same | SYN1 |
| template strings `` `a ${b}` `` | the same | SYN10 |
| `"text"` with the escapes of TypeScript | the same | SYN10 |
| `x?.y`, `x ?? y`, `x ??= y`, `x!` | the same; `x!` traps on `null` | SYN5, TYP4 |
| `c ? a : b` | the same | SYN9 |
| `+=`, `-=`, `*=`, `/=`, `%=`, `<<=`, `>>=`, `&=`, `\|=`, `^=`, `??=` | the same | SYN3 |
| `x++` and `x--` as statements | the same | SYN3 |
| `if (...) { } else if (...) { } else { }`, `while (...) { }` | the same | SYN3 |
| `for (const x of xs) { }` over an array, and `for (const c of s)` over a string | the same; a string gives its scalars | SYN7, STR2 |
| `break`, `continue`, labels on loops `outer: for (...)` | the same | SYN7 |
| `return`, `return x` | the same | SYN3 |
| `const { a, b } = r`, `const [x, y] = pair` | the same; a pattern reads a record or a tuple | SYN1 |
| spread `[...xs, y]`, `{ ...r, done: true }`, `f(...xs)` for a rest parameter | the same | SYN1, TYP6 |
| record literals `{ title, done: false }` with a named type | the same | TYP2 |
| `type Name = { a: T, b?: U }` | the same; the type is nominal | TYP2 |
| `type Alias = OtherType` | the same | TYP11 |
| `T[]`, `[A, B]` tuple types, `(x: int) => int` function types | the same | TYP1, TYP5 |
| `pair[0]`, `pair[1]` on a tuple with a literal index | the same | TYP5 |
| `xs[i]` on an array | the same; out of range traps | TYP5, ERR2 |
| generic functions and types `fn f<T>(x: T): T`, `type Box<T> = { value: T }`, calls `f<int>(x)` | the same | TYP7 |
| `<T extends A & B>` | the same; `&` joins capabilities only in a constraint | TYP7, SYN15 |
| `enum Color { Red, Green }`; `enum Mode: string { Light = "light" }` | the same; a variant is written `.Red` where the type is known | SYN5 |
| `async fn f(): T`, `await f()` in an `async fn`, an `async` lambda or a `test` block | the same; the result type is the awaited type | ASY1 |
| `import { a, b as c } from "./m"`, `import * as m from "./m"` | the same | MOD1 |
| `export` before a declaration; `export { a } from "./m"` | the same | MOD1, MOD2 |
| `void` as a result type; `never` | the same | TYP1 |
| `null` | the same; the one absent value | TYP4 |
| `==` and `!=` | the same spelling; see section 18 for the meaning | VAL10 |
| `+`, `-`, `*`, `%`, `**`, `<`, `<=`, `>`, `>=`, `&&`, `\|\|`, `!` | the same on numbers and `bool` | SYN8, NUM4 |
| number literals `1_000`, `0xff`, `0b1010`, `1.5e3` | the same | NUM4 |
| the names that `prelude-and-std.md`, section 15, marks "same" or "listed difference" (`xs.map`, `xs.filter`, `s.trim()`, `m.get(k)`, `Math.floor`, ...) | the same name; a listed difference is printed in section 18 | STD1 |
| `new X(...)`, `x as T`, member access and calls on a foreign value from a `ts:` import | the same; Canoa checks none of it | FFI4, FFI5a, FFI7 |

## 18. Legal forms with another meaning

These forms are legal Canoa and give no diagnostic, but their meaning is not the meaning of TypeScript. They get no row, because nothing is wrong with the text. The page of section 20 prints this list under "The same text, another meaning", so that a TypeScript author reads them once.

| Form | TypeScript | Canoa | Decision |
| --- | --- | --- | --- |
| `const b = a` for a record or an array | `b` and `a` are one object | `b` has its own value, a copy of `a` | VAL1 |
| `f(a)` where `f` changes its parameter | the caller sees the change | the parameter is read-only; a change needs `&a` | VAL2, VAL6 |
| `a == b` on records, arrays, enums | compares identity | compares content | VAL10 |
| `xs[i]` out of range | `undefined` | a trap | TYP5, ERR2 |
| `x!` on `null` | no check | a trap | TYP4, ERR2 |
| `[1, "a"]` | an array of `number \| string` | a tuple `[int, string]` | TYP5 |
| `${e}` of an enum without raw values | the number of the member (`0`, `1`) | the name of the variant (`Red`) | STR7, SYN5 |
| `int` arithmetic | 64-bit floating point | 53-bit whole numbers that trap on overflow | NUM1, ERR2 |
| `xs.sort()` | by the text of each element | by value, with `compare` | VAL10, STD1 |
| `s.at(i)` and the positions of `string` functions | UTF-16 units | scalars | STR2 |
| `xs.includes(x)`, `xs.indexOf(x)` on records | by identity | by content; `indexOf` gives `int?` | STD1 |
| `xs.push(x)`, `m.set(k, v)`, `s.add(v)` | give the length, the map, the set | give `void` | STD1 |
| a top-level `let` or `const` | runs when the module loads | runs at its first use | MOD3, VAL8 |
| `Math.floor(x)`, `Math.round(x)` | a number | an `int`; out of range traps | NUM2 |
| `json.encode` of a `Map` and of an `i64` | (no such type) | an object or pairs; a string | STD3 |

## 19. Errors that are not rows

These forms get an ordinary diagnostic of another chapter, not a row of this table. They are not TypeScript habits, or they are TypeScript words with no Canoa form (ruling R1-038).

| Form | Diagnostic | Chapter |
| --- | --- | --- |
| `r"\d+"`, `b"abc"` | `string-prefix` | `grammar.md`, section 3.6 |
| `fn f<T>(x: T) where T: Display` | `where-clause` | `grammar.md`, section 5.4 |
| `for (const x of xs where x > 0)` | `for-where` | `grammar.md`, section 5.7 |
| `nameof(x)` | `unknown-name`, with the hint "Canoa has no `nameof`. Write the name as a string: `\"<x>\"`." | `types-and-checking.md`, section 3.2 |
| `xs[1..<3]` | `type-mismatch`, with the message that names `xs.slice(1, 3)` | `types-and-checking.md`, section 17.1 |
| `loop { }` | `loop-statement` | `grammar.md`, section 11.2 |
| `fn f(): R => expr` | `fn-expression-body` | `grammar.md`, section 5.4 |
| `type Name { ... }` | `type-without-eq` | `grammar.md`, section 5.4 |
| `defer { }` | `reserved-later` (**[next]**, SYN18) | `grammar.md`, section 9.4 |
| `0..n` | `two-dot-range` | `grammar.md`, section 3.10 |
| `super`, `yield`, `debugger`, `with`, `package`, `implements` alone | `typescript-word` | `grammar.md`, section 3.4 |
| `10n`, `1.5f` | `number-suffix` | `grammar.md`, section 3.5 |
| a name with `$`, such as `$el` | `invalid-character` for the `$` (SYN4) | `grammar.md`, section 3.3, rule 4 |
| a name with a letter outside ASCII, such as `größe` | `non-ascii-identifier`: "A name uses the ASCII letters, the digits and `_`." (SYN4) | `grammar.md`, section 3.3, rule 3 |

`public` needs no row: it is a Canoa word (MOD2), and inside an `impl` the error `visibility-in-impl` removes it with a safe fix. `override` needs no row: it stands only in a class body, which `ts-class` holds in its `TsForm`.

## 20. The page "Coming from TypeScript"

The page is printed from the table, so that the page and the compiler say the same thing (SYN14). (CD-tsforms-25)

1. **The file.** The page is `website/coming-from-typescript.md`. It is committed. The pure function `canoa_base::ts_forms::coming_from_typescript() -> String` prints it from the statics of section 2.9: `TS_LINES`, `TS_SAMPLES`, `SAME_FORMS` (the rows of section 17) and `OTHER_MEANING` (the rows of section 18). The function reads no file.
2. **The check.** A unit test of `canoa_base` compares the output of the function with the committed file through `expect_file!`; it fails when they differ, and `UPDATE_EXPECT=1` writes the file, as for the generated lists of `../toolchain/architecture.md`, CD-architecture-15 (`../toolchain/testing.md`, section 3). A change of a row without a change of the page fails the suite.
3. **The order.** The page has these parts, in order. Two parts are separated by one empty line, and the file ends with one line feed.
   1. The title `# Coming from TypeScript` and one paragraph: "Canoa reads like TypeScript. This page lists what is the same, what reads the same and means something else, and each TypeScript form that Canoa does not have, with the Canoa form. `canoa fix` applies the fixes marked safe."
   2. `## Names`, with the paragraph of point 4.
   3. `## The same in Canoa`: a table with the columns "TypeScript" and "Canoa", and one line for each entry of `SAME_FORMS` with its first two cells.
   4. `## The same text, another meaning`: a table with the columns "Form", "TypeScript" and "Canoa", and one line for each entry of `OTHER_MEANING` with its first three cells.
   5. One section for each group, in the order of the sections 3 to 16 of this chapter, with the title of that section (`## Declarations`, ...). It holds one entry for each key of the group, in the order of the first line of each key in `TS_LINES`.
4. **The names paragraph** (ruling R1-081): "A Canoa name holds the ASCII letters, the digits and `_`, and does not start with a digit. `$` and letters outside ASCII are not part of a name. A foreign name that holds `$`, such as `$` of a TypeScript library, is used only in raw text, for example in the body of an `extern fn`: ``extern fn appText(): string { ts`$("#app").text()` }``."
5. **An entry.** An entry is these parts, in order:
   1. The heading `` ### `<key>` ``.
   2. For each line of the key, in order, one list item on one line: `-`, a space, the form cell, `:`, a space and the message cell; then, when the fix cell is not `none`, a space, `Fix:`, a space, the fix cell, `.`, a space, `Safe:`, a space, the safe cell and `.`.
   3. For each sample of the key, in order. A sample of a table gives two paragraphs: `TypeScript:`, a space and its TypeScript cell; then `Canoa:`, a space and its Canoa cell. When the sample has a label, `TypeScript` is followed by a space and the label in parentheses. A pair of blocks gives a fenced block with the tag `typescript` and a fenced block with the tag `canoa`, each holding its text.

   Every text is printed as written in its cell or block. The heading gives the entry the anchor `#<key>`, so the error page of a code under `website/errors/` links to the entry of a row as `coming-from-typescript.md#<key>` (TOOL5).
6. **Holes.** Each `<x>` of a cell stands inside a code span (the unit test of section 2.9 checks it), so the page shows the form of the message as written.

## 21. Stage notes

- **[0.1]**: every row of sections 3 to 16, the work of `canoa fix` and of the editor of section 2.7, the cases of section 2.8 and the page of section 20.
- **[next]**: the rows whose Canoa form comes in a later release keep their key and change their message and fix when the form comes. `ts-finally` names `defer` (SYN18); `ts-math-random` names `std:random`; `ts-regex`, `ts-string-regex` and the regular-expression part of `ts-string-replace` name `std:regex`; `ts-promise-value` names `Task.race` (ASY4); `ts-math-hyperbolic` names the functions of NUM2; `ts-function` inside a block names the local `fn` of SYN19; `ts-for-await` can name an async loop when ASY adds one.
- **[later]**: Unicode names (SYN4) end the row `non-ascii-identifier` of section 19.
- A row is never removed after a release; when Canoa gets the form, the row turns into a line of section 17, and its key is not used again (section 2.9).

## 22. Chapter decisions

| ID | Decision | Section |
| --- | --- | --- |
| CD-tsforms-1 | The primary span of a parser row covers the tokens that are not Canoa: the one word or operator; for an opaque form with a block, from its first token to the last token before its first `{` (for `ts-bare-block`, that `{`); otherwise the part that the fix changes, and without a fix the tokens of its `TsForm` or `ErrorNode`, or else the whole form. | 2.3 |
| CD-tsforms-2 | The fix of a parser row is computed from the tree and the text of the file only; a fix that needs a declaration searches the same file, and has no fix when the name is declared elsewhere. | 2.3 |
| CD-tsforms-3 | A checker row with a finder refines that finder: the finder tests the shapes of its rows in table order and reports its own name and code with the message and fixes of the first row whose shape holds. This holds for every finder, also those whose general message `types-and-checking.md` fixes (`not-a-place`, `duplicate-name`, `bit-operator-types`, `type-mismatch`, `module-not-found`, `argument-count`, `map-index`) (now SYN14, rule 6). | 2.4 |
| CD-tsforms-4 | The diagnostic of a row of a TypeScript name covers the whole call or member access, and the tokens inside give no second diagnostic. | 2.4 |
| CD-tsforms-5 | The holes of a message follow `diagnostics.md`, section 5.2; a source text above 40 scalars, and a hole for which the program holds no text, is written as the bare name of the hole. | 2.5 |
| CD-tsforms-6 | Every fix adds parentheses where a moved or replaced expression needs them and around a function type, a union or an intersection before `?` or `[]`; adds the `std` import it needs (or has no fix when the name is taken); copies kept text byte for byte and has no fix when it would delete a comment; deletes the spaces after a deleted leading word and before a deleted trailing part; writes double-quoted strings; takes new names `<n>`, `<n>2`, ... that are free; and is absent when the text does not show the choice. | 2.6 |
| CD-tsforms-7 | A fix is safe when it passes five tests: one form, same reading, same result (except the differences of VAL1, VAL10 and TYP4 that the message names), nothing lost, idempotent. | 2.6 |
| CD-tsforms-8 | `canoa fix` runs rounds of check and apply on the named files or the root package: safe fixes only, sorted by their smallest start offset and then the order of their diagnostics, a fix skipped when one of its edits conflicts with a taken edit, at most 16 rounds and then a last check; it works in files with syntax errors, does not format, and exits with the code of TOOL5 for the diagnostics left. | 2.7 |
| CD-tsforms-9 | The language server offers each fix as a quick fix, prefers the safe fix, and offers `source.fixAll.canoa`; the VS Code extension sets it on save as `"explicit"` for `canoa`. | 2.7 |
| CD-tsforms-10 | Each row has check case folders `tests/check/syntax-<key>/` or `syntax-<key>-<n>/`, one for each line, shape, further message and kind of a fix that is safe for some forms only, built from the text without the marks. The runner checks the marks, the message, the fix, that a safe fix does not leave the row in its text, and the parser node. | 2.8 |
| CD-tsforms-11 | The keys of the evidence stay, except `ts-string-old`, which is split into `ts-string-substring`, `ts-string-replace`, `ts-string-split-empty` and `ts-string-charcodeat`; no key ends with a digit. | 2.9 |
| CD-tsforms-12 | The table is the statics `TS_LINES` and `TS_SAMPLES` (types `TsLine` and `TsSample`) of `canoa_base::ts_forms`, one entry per table line and per sample, with the cells as written; the templates of a line are the double-quoted texts of its Message cell, so messages have one source; the conformance runner checks that each key has its case folders. | 2.9 |
| CD-tsforms-13 | The fix of `ts-union` and `ts-literal-union` exists only for the whole right side of a `type` without type parameters, and names the variants by the last path word, by the cut and capitalized string literal (prefix `V` before a digit), or by `Value` and the decimal value of an `int` literal. | 4.1 |
| CD-tsforms-14 | The fix of `ts-intersection` joins the fields of record operands of the same file, in order, and has no fix for a repeated field. | 4.2 |
| CD-tsforms-15 | The fix of `ts-for-c` covers four head shapes (`<`, `<=`, a literal step, a down count with `>=`) when the body does not change the counter and the head writes no type. | 5.1 |
| CD-tsforms-16 | The fix of `ts-do-while` replaces `do` with `while (true)`, moves the test to a new last line `if (!<c>) { break }` of the block, and is safe without a `continue` to the loop. | 5.2 |
| CD-tsforms-17 | The fix of `ts-switch` writes a `match` with block arms in a fixed layout when the labels are literals or variants, each group but the last ends with a jump, `default` is last and no comment stands between the clauses; it adds `_ => {}` without `default`. | 5.3 |
| CD-tsforms-18 | For an expression statement `c && e`, the checker reports `ts-and-guard` before it checks the operands against `bool`, so the form gives one diagnostic. | 6.1 |
| CD-tsforms-19 | `<T>` before an operand is the shape `<T>x` of `ts-as`, and the checker reports no `as-on-canoa-value` on it. A `<` that passes the test of `grammar.md`, section 9.4, is the row `ts-generic-lambda` (ruling R5-003). | 6.1 |
| CD-tsforms-20 | The fix of `ts-class` converts a class with no heritage, no constructor, no static member and no accessor into a record type and an `impl`, with `&self` for methods that change `this`. | 8.1 |
| CD-tsforms-21 | The fix of `ts-try-error` inserts `.mapErr((e) => e)`, so the text parses, and the checker names the type of the conversion when no implicit conversion (TYP8) applies. Ratified in ERR1 (R5-025). | 11 |
| CD-tsforms-22 | The fix of `ts-console` with several arguments builds one template with the arguments joined by one space; it does not exist for a first string literal argument that holds `%`, and is not safe for a first `string` argument that is not a literal. | 15.1 |
| CD-tsforms-23 | The names of `ts-dom-global` are a closed list in 0.1. | 16 |
| CD-tsforms-24 | The own checker rows are `ts-floating-call`, `ts-await-sync`, `ts-then`, `ts-index-of`, `ts-import-default`, `ts-export-star` and `ts-string-split-empty`. | 2.4 |
| CD-tsforms-25 | The page "Coming from TypeScript" is printed by a pure function from the statics of `canoa_base::ts_forms`, checked byte for byte by a unit test with `expect_file!`, in a fixed order with one anchored entry for each key. | 20 |
| CD-tsforms-26 | A `fn` without a body gives no `missing-body` when the same list of items holds another `fn` of its name (the form is `ts-overload`, one diagnostic at the second declaration), or when `declare` stands before it (the form is `ts-modifier`). A binding after `declare` gives no `binding-without-value`. (SYN12) | 3 |
| CD-tsforms-27 | The fix of `ts-plus-text` writes one template for the left chain of `+` that holds the form; the items before the first `string` stay one sum, string literals add their text, and the other items become holes. | 7 |
| CD-tsforms-28 | For a lambda as the second argument of `replaceAll` on a `string`, the checker reports `ts-string-replace-function` before it types the lambda, and types the lambda with the expected type `{error}`, so the form gives one diagnostic. | 13 |
| CD-tsforms-29 | `canoa fix` changes no top-level item and no import in which the parser missed a token (`expected-token` and the other codes of the list) or found a `return` inside an expression: its fixes wait for the repair. | 2.7 |
