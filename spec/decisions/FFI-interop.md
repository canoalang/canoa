# FFI. Reaching the targets

The chapter `../language/interop.md` holds the full rules of this area: `extern`, raw text, foreign imports, foreign values, `#if`, the boundary and the thread rule. The declaration mirror of FFI8 is in `../toolchain/npm-and-vite.md`.

## FFI1 — Three levels, marked by their spelling

Three levels (G5). Level 2 and 3 code is marked by its spelling (`extern`, a foreign import, a raw block, `#if`), so a reader sees where portability ends.

## FFI2 — `extern fn` and `extern type`

`extern fn` declares a function that is written in the target language. It has two forms.

**Host form**, no body: `extern fn deviceName(): string`. The function is written by hand in the host project, one time for each target that the build unit builds:

- TypeScript: `export function deviceName` in `<src>/host.ts`;
- Rust: `pub fn device_name` in `crate::host`;
- Swift: a top-level `func deviceName` in the same Swift module;
- Kotlin: a top-level `fun deviceName` in the Kotlin package of `canoa.json`.

Its name and native signature follow FFI9.

The compiler writes a direct call, and one check line for each declaration:

- TypeScript: `deviceName satisfies () => string`. The check lines of a module stand inside one function that is never called: `function cn_check() { deviceName satisfies () => string }`. The function is exported with a written result type (`export function cn_check(): void`), so `noUnusedLocals` and `isolatedDeclarations` of TEST3 accept it.
- Rust: `const _: fn() -> String = crate::host::device_name;`.
- Kotlin: a typed private constant.
- Swift: one private `@MainActor` function for each declaration, named `cn_check_` and the native name, that is never called. Its parameters have the native types of FFI9 and the names `cn_0`, `cn_1`, and so on, so that no parameter hides the host function. Its result type and its effects are those of FFI9: it is `async` for an `extern async fn`, and `throws` for the result `Result<T, Error>` (ERR5). A generic `extern fn` gives a generic check function. Its body is `return` and a call of the host function, written as a generated call writes it, with `await`, `try` and `&` where that call has them: `@MainActor private func cn_check_share(_ cn_0: String, _ cn_1: [String]) -> Bool { return share(cn_0, cn_1) }`. So a host function that a generated call cannot call is an error at the check function, and the `return` also checks the result type. A host function that is not `async`, or that does not throw, where the call writes `await` or `try`, gives a warning there, not an error; the generated call still works.

So a missing or different host function is an error of the target compiler at the `extern` line (FFI11). The generated calls of that function can fail as well, each at its Canoa call. In TypeScript a host function with fewer parameters passes `satisfies`, and only its calls fail (TS2554).

The name of a host-form extern is unique in a build unit. An extern of a dependency package is implemented by the host files of the build unit that compiles it.

**Inline form**, one native expression for each target that has one: ``extern fn nowMs(): int { ts`Date.now()` kotlin`System.currentTimeMillis()` }``.

- The compiler writes a real native function with the declared parameter names and the native types of FFI9.
- The text is one native expression. The emitter prints it verbatim (FFI3) and writes `return (text)` in TypeScript, `= text` in Kotlin, and `{ text }` in Swift and Rust.
- When the result type needs the entry conversion (FFI9, rule 5; TGT2, `null` rule 2), the generated function applies it to the value of the text, so the generated function is the border. It writes `const cn_v = (text); return <conversion of cn_v>;` in TypeScript, and, for an `int` result, `{ cn_rt::int_in({ text }) }` in Rust, `{ cnIntIn(text) }` in Swift, and `= cnIntIn(text)` in Kotlin. In an `extern async fn` the conversion applies to the awaited value, so TypeScript writes `const cn_v = await (text);`. The result of a host-form `extern fn` is converted at the call site.
- An error of the target compiler in the generated function, outside the text, is reported at the name of the `extern fn` (FFI11). `tsc` reports a text of the wrong type there: at `return`, or in the conversion.
- Statements go into a host function or a top-level raw block.
- The function around inline Swift text is `@MainActor` (ASY3).
- A target with no inline text uses the host form.

**Where it exists.** An extern that must not exist on a target is declared inside `#if`. Each declaration has the set of build configurations in which it exists; a use outside that set, on a configured target, is a normal error of `canoa check`. There is no other "unavailable" rule.

**Parameters and effects.**

- `extern async fn` is legal.
- A parameter is read-only or `&`. A parameter of function type is assumed to be kept (VAL7).
- For ownership an `extern fn` may read and write all shared state (MOD7).
- In Swift a function that calls an `extern fn` of either form, itself or through a function that it calls, is `@MainActor` (ASY3).

**`extern type`.** ``extern type Name { ts`HTMLElement` swift`UIView` }`` gives a Canoa name to a native type; a use on a configured target with no entry is an error in `canoa check`. A value of an `extern type` is a reference: it has no copy function, no derived equality and no `Json`.

**Why.** A check line at the top level of a TypeScript module is an expression that names an import. MOD8 and VAL8 forbid that, so that import cycles are safe. `host.ts` often imports Canoa modules (FFI8), so the cycle is the usual case; a host function written as `export const f = () => ...` then failed with "cannot access before initialization". The inline text is an expression because a body `Date.now()` returns nothing in TypeScript, and ERR5 needs an expression to wrap. The function around inline Swift text is `@MainActor` because UIKit calls need the main actor. A Swift function reference drops its argument labels. So the earlier Swift check line `let _: (String, [String]) -> Bool = share` accepted a host function with labels, which FFI9, rule 1 forbids. Each generated call then failed with "missing argument labels", and nothing failed when no code called the extern. A call in the form of a generated call is an error at the check function. The call stands after `return`: without it, a host function with a result passed the check of a `void` extern with a warning, or with no warning when it is `@discardableResult` (Swift 6.4.2).

## FFI3 — Raw target text [0.1] and [later]

Raw target text has two places:

- the native expression of an inline `extern fn` or the native type of an `extern type` entry (FFI2);
- a top-level raw block (a target tag and a fence) that holds native declarations for that one target.

A top-level raw block is emitted after the imports of the generated file, in source order; imports are written with FFI4, never in raw text.

Raw text starts with a fence of one or more backticks and ends at the next run of exactly as many backticks. Nothing inside is an escape or a hole; the parameters of the `extern fn` are native variables with their Canoa names.

The compiler does not read raw text. The formatter never changes raw text. Its only check in 0.1 is the target compiler (FFI11).

Raw expressions and raw statements inside Canoa functions, and holes `${expr}`, are **[later]**; they need a use case that an `extern fn` cannot serve.

## FFI4 — Foreign imports and `#if` [0.1] and [next]

A foreign import adds the native import to the generated file of its target, with the names that the file uses (below), and does nothing for the other targets. Forms:

- `import { z } from "ts:zod"`;
- `import z from "ts:zod"` (a default import, only for `ts:`);
- `import * as fs from "ts:node:fs"`;
- `import { Counter } from "ts:./host.ts"`;
- `import { document, window, console } from "ts:global"` (the DOM and the other global names);
- `import "swift:Foundation"`;
- `import { File } from "kotlin:java.io"`;
- `import { HashMap } from "rust:std::collections"`.

In 0.1 a name from a foreign import can be used in raw text, in the entries of an `extern type`, and, for a `ts:` import, as a foreign value (FFI5a).

**Which names are imported.** `legalize` (TGT7) decides which names of each foreign import a generated file imports. The printer prints that choice. A name is used when Canoa code of the file names it, or when raw text (FFI3) or an `extern type` entry of its target names it. A name that Canoa code writes after `as` (`f as Schema`, `f as ns.Schema`) is used as a type. Every other use in Canoa code is a use as a value. A name that the file does not use is not imported. An import with names is not written when the file uses none of them, on every target. An import with no names (`import "swift:Foundation"`) is always written. An import from `ts:global` is never written. A name imported from `ts:global` cannot be renamed: `as` in such an import is the error `global-rename`. A global whose name breaks a Canoa name rule is read as a member of `globalThis` (`import { globalThis } from "ts:global"`, then `globalThis.self`), because a member name can be any word (SYN4).

**TypeScript import kinds.** In TypeScript `legalize` also gives each imported name a kind:

- a value import, for a name that Canoa code uses as a value or that raw text other than an `extern type` entry names: `import { z } from "zod"`;
- a type-only import, for a name that only Canoa code after `as` and `extern type` entries use: `import type { Schema } from "zod"`.

The value names of one import stand in one `import` declaration, and its type-only names stand in one `import type` declaration (TGT2). The compiler does not read raw text, so a name that raw text other than an `extern type` entry names gets a value import. Raw text that needs a foreign name only as a type uses an `extern type` whose entry holds that name, or a type query such as `import("zod").ZodType`.

A name from a foreign import exists only for its target; a use is an error for every other configured target unless it is in an `#if` branch. A project with the one target `ts` needs no `#if` around its DOM code.

**`#if` in the pipeline.** The summary of a module is the same on every target. The checker checks every `#if` branch one time, with the set of configurations in which the branch exists. For the conditions that Canoa resolves (target, the TypeScript and Kotlin platform, `debug` on TypeScript and Kotlin) lowering takes one configuration. A system condition and `debug` on Swift and Rust stay in the IR as one node `native_if(cond, a, b)`; each branch is lowered alone; only the Swift and Rust printers print it. The capability table of TGT7 has the row for this node.

A condition that mixes the two kinds is evaluated in two parts. Lowering replaces each name that Canoa resolves with `true` or `false` for its configuration and simplifies the condition. A condition that is then `true` or `false` chooses its branch; what is left is the condition of `native_if`. For the Swift target `#if (swift && ios)` becomes `native_if(ios, a, b)`; for the Rust target `#if (rust || debug)` is `true`.

A branch in a block is a block scope on every target (SYN13). A branch declares a name in its own scope when a `const` or a `let` stands directly in it, not only in a block inside it. Such a branch is printed as a native block: `{ }` in TypeScript and Rust, `do { }` in Swift, and `when { else -> { } }` in Kotlin. This holds for the branch that lowering keeps and for each branch of a `native_if`. A branch that declares no name in its own scope needs no native block. A branch that holds a `defer` (SYN18 [next]) is a native block too.

**Target variant files** (`net.swift.cn` replaces `net.cn` when the target is Swift) are **[next]**: a variant exports the same names with the same signatures as the base module, checked for every configured target.

**Why.** For Swift and Rust the compiler writes a system condition and `debug` as the native condition (`#if os(iOS)`, `#[cfg(...)]`), so one package serves several systems (SYN13). A printer cannot write that condition from an IR that holds one configuration. A branch written into the block around it keeps its names after it. Then `tsc`, `swiftc` and `kotlinc` reject a name declared twice in one block. On Rust the name of the branch hides the outer name after the branch, so the result changes in silence. Swift's `#if` inside a function makes no scope. Kotlin has no plain block. `run { }` is a lambda, and a smart cast that a test inside it proves does not hold after it. `when { else -> { } }` keeps it. These forms were compiled and run with tsc 7.0.2, rustc 1.100.1, swiftc 6.4.2, and kotlinc 2.2.21 and 2.4.10, with the settings of TEST3 (R2-001). The imports: Canoa has no `import type` (MOD1), so the uses decide the kind. Under `verbatimModuleSyntax` (TEST3) a value import of a name that is only a type is the error TS1484. Under `noUnusedLocals` an unused import is the error TS6133 (`tsc` 5.9.3, 6.0.3 and 7.0.2). `rustc` with `-D warnings` rejects an unused `use` (1.100.1). The uses are final only after the rewrites of `legalize`, and a printer derives nothing (TGT7). `import { type Schema } from "zod"` with no value name loaded its module on Node 26.14.0 and not on Bun 1.4.5. Through `tsc` it loaded the module only under `verbatimModuleSyntax`. For a package that has only types, Node then stopped with `ERR_MODULE_NOT_FOUND`. `import type` loaded nothing on any of them, so the result does not depend on the tool or its settings (G1, TGT1). The JavaScript flavour of TGT2 turns a whole `import type` declaration into spaces. The inline form needs a blanked comma there, and with only type names it leaves `import {} from "zod"`, which loads the module. A value import of a class that only types use also loaded its module on Node and not on Bun. Canoa code never makes such an import, because each of its uses outside `as` is printed in an expression. Raw text can make one, so raw text uses an `extern type` for such a type. An import that the file does not use is not written, so removing it from the source never changes a program. A bare `import "zod";` in its place would load the module, and for a package that has only types it stopped the program on Node and on Bun. A module that is loaded only for its effects is imported by the host project (G7). No import from `ts:global` is written, so a renamed global printed its Canoa name, which `tsc` did not find; printing the native name instead can meet a name of the module (G4, TGT7).

## FFI5 — TypeScript types without declarations by hand [0.1] and [next]

(decided, C-5; A2) Typed access to TypeScript libraries is in 0.1, in two parts: the language part and the editor part of FFI5a. FFI5b is the first item after 0.1.

**FFI5a, the language part [0.1]** (step M5). A name from a `ts:` import is a **foreign value**, and so is every result of an operation on one, except these, which give a `bool`: `!x`, `x == null`, `x != null`, `x && y` and `x || y`.

(1) **Operations.** The compiler accepts on foreign values:

- member access (`.` and `?.`);
- calls;
- `new`;
- `await`;
- indexing;
- assignment to a member or an index;
- `as Name` (the TypeScript assertion);
- `x!`;
- a use as a condition, also as an operand of `!`, `&&` and `||`;
- a test against the literal `null` (`x == null`, `x != null`);
- object and array literals and lambdas in argument position;
- the literal `null`.

It prints them to TypeScript as written and does not know their types, with these exceptions:

- `x!` is printed `(x ?? cn_trapNull())`, so it traps on `null` and on `undefined` (ERR2). Inside an optional chain it tests only its own part: `a?.b!.c` is printed `(a == null ? undefined : (a.b ?? cn_trapNull()).c)`, and `a` is evaluated one time (VAL12). So the chain gives `null` when `a` is `null`, and it traps when `a.b` is `null`.
- A condition, and an operand of `&&` and `||`, is printed `(x === true)`. `!x` is printed `(x !== true)`. So only `true` is true (SYN17), `tsc` rejects a type that cannot be `true` (TS2367), and the narrowing of TypeScript stays.

The `null` rules for foreign values are in TGT2.

(2) **The check.** The project's own `tsc` checks the generated file (FFI11). This part does not use `tsc --api`. The span map turns the errors of `tsc` into Canoa diagnostics at Canoa positions.

(3) **From a foreign value to a Canoa value.** A foreign value becomes a Canoa value only where a Canoa type is written (a typed binding, an argument of a Canoa function, a `return`). The generated code carries that type, so `tsc` checks the conversion. At a `T?` position the emitter adds `?? undefined`. A record, array, map or set is copied one time there.

(4) **`any`.** A foreign type `any` where a Canoa type is written is an error. The generated code gives this error: the emitter writes the conversion as a call of a generic function whose parameter type is `V & CnKnown<V>`, and the runtime declares `type CnKnown<V> = 0 extends 1 & V ? never : unknown`. For `V = any` the parameter type is `never`, so `tsc` rejects the argument; for every other type it is `V`. This was measured on `tsc` 5.9.3, 6.0.3 and 7.0.2. Lab L4 confirms the form on every supported `tsc` version. If it fails on one, and no other form works there, the rule is dropped and the gap is documented. The supported `tsc` versions are the table of supported versions of TOOL9.

(5) **Operations that need a type.** Every other operation needs a Canoa type first, because its generated code depends on the type. Examples are `==` and `!=` except with the literal `null`, the comparisons, arithmetic, `??` with a foreign left operand, `for`, `match`, a template hole and a Canoa method. `../language/interop.md`, section 6.3, gives the full list.

(6) **From a Canoa value to foreign code.** A Canoa value that is given to a foreign operation is a **store** (VAL4). This holds for an argument, for a value assigned to a foreign member or index, and for an element of an object or array literal in a foreign argument position. The value is moved when it is dead afterwards, and copied otherwise. A value of a shared type (VAL3) is passed as it is. So foreign code can keep or change what it gets, and no Canoa binding sees it.

(7) **Lambdas.** A lambda in a foreign argument position is a lambda value (VAL7). Its parameters are foreign values unless a Canoa type is written.

(8) **Global names.** `import { document, window, console } from "ts:global"` gives the DOM and the other global names (FFI4).

(9) **Signatures.** A foreign value does not appear in the signature of an exported declaration; use `extern type`. No type expression names a foreign value, so a signature in which every type is written never holds one. Of the top-level declarations, only a private binding with no written type can hold a foreign value (`const schema = z.object({ ... })`). Canoa never evaluates a TypeScript type itself.

(10) **Only TypeScript.** Foreign values exist only for `ts:` imports. On the other targets native code is reached through `extern` (FFI2, FFI6).

(11) **Effects.** A call, `new`, a member access, indexing, an assignment to a member or an index, and a conversion to a Canoa value (point 3) can run TypeScript code: a getter, a setter, a `Proxy` trap, an iterator. That code can call a Canoa lambda that foreign code holds (point 7). So each of these operations may read and write all shared state (VAL8). A function that contains one is `unknown` (MOD7). Each one ends a narrowing fact of a shared variable, as a call does (TYP9, point 4). `as Name`, `x!`, a use as a condition and a test against `null` run no TypeScript code. An `await` of a foreign value is an `await` like any other (ASY2).

**FFI5a, the editor part [0.1]** (step M7, the last step; not a gate of the release). Hover, completion and signature help on foreign values and inside raw `ts` text come from `tsc --api` of the project's `typescript` package (7.0 or later), started as a child process with the project's `tsconfig.json`. The span map turns Canoa positions into positions of the generated file and back, so the editor answers are at Canoa positions. Lab L4 (first task of M5) fixes the interface and measures the size of the client. If the API cannot be used, this part moves to [next], and 0.1 ships with the check alone.

**FFI5b [next].** Foreign types in signatures without `extern type`, the virtual file layers of the 7.1 API, the content mapper.

**Declarations by hand.** In 0.1 the developer can also write `extern fn` and `extern type` declarations for a part of a library, and the project's own `tsc` checks them through the span map (FFI11).

**[no]:** an index of declaration files read in Rust with oxc (a second type importer; 27 to 38% of signatures need the real checker).

**Why.** The owner asked for TypeScript libraries with types and suggestions, and the owner's own libraries are called with lambdas and object literals. The language part needs no engine: the project's `tsc` already checks generated files (FFI11). Only the editor part needs `tsc --api`, and it cannot block the release. Draft 2 held the whole row at [next]. The design lead changed that against the recommendation of the critique round (C-5); the owner can reverse it (O5). The options of C-5 and their evidence are in `canoa-specs/survey/critique-synthesis.md`, C-5. A condition is printed `(x === true)` because that form keeps the narrowing of TypeScript: `if (x)` accepted a string by truthiness, and `x satisfies boolean` lost the narrowing (`tsc` 7.0.2). The form has one cost: a second test of a value that TypeScript has already narrowed to `false | undefined` is the error TS2367 (`tsc` 5.9.3, 6.0.3 and 7.0.2). That test is redundant, and the fix removes it. `x!` inside an optional chain is not printed in place: `(a?.b ?? cn_trapNull()).c` trapped when `a` was `null`, where the chain gives `null` (Node 26.14). `??` stays out of point 1, so one rule covers every `??`: without an expected type, a foreign left operand and a Canoa right operand have no common type. The fix is one typed binding. Point 11: a foreign getter that called a stored Canoa lambda changed a top-level `let` while a view of it was live. The normal build printed `true`, and the `--ownership=off` build printed `false` (Node 26.14).

## FFI6 — Importers of Swift, Kotlin and Rust types [later]

Importers of foreign types for Swift (symbol graphs), Kotlin and Java (class files and metadata) and Rust (rustdoc JSON). Until then native code on these targets is written in host files (FFI2), where the native editor gives full suggestions, and it is checked by `canoa check --compile` (FFI11).

## FFI7 — Typed target forms [0.1] and [next]

Typed forms for the most frequent raw needs:

- a `class` declaration that implements a foreign interface or extends a foreign class (target code only);
- a type test of a foreign value (`is`);
- `match` on a foreign enum.

These three forms stay [next]. In 0.1 a class is written in a host file or in a top-level raw block.

`as Name` and `new Name(...)` on foreign values are [0.1]: they come with FFI5a. `as` is only that: an unchecked assertion on a foreign type, with the TypeScript meaning. A conversion of a Canoa value is always a call (NUM6). On a Canoa value `as` and `new` are errors with a fix (SYN14).

## FFI8 — How native code calls Canoa

Native code calls Canoa through `public` declarations (MOD2), with the native signature of FFI9 and the thread rule of FFI10. A trap in such a call follows FFI9, rule 9.

Generated sources are files in a folder that the native editor indexes, so Xcode, Android Studio and rust-analyzer complete the Canoa API in hand-written code.

**TypeScript.** The generated TypeScript has explicit types on every export. A declaration mirror lets TypeScript files import Canoa modules: `x.d.cn.ts` for `x.cn` and `x.d.canoa.ts` for `x.canoa`, under `.canoa/types/` in the same folder tree. `.canoa/tsconfig.json` sets `allowArbitraryExtensions` and `rootDirs`; the project's `tsconfig.json` extends it. `canoa service`, `canoa watch` and `canoa sync` keep the mirror fresh.

In 0.1 a TypeScript file imports the Canoa modules of its own package by relative path, and it sees the `export` and `public` names. A re-exported name (`export { a } from "./m"`, MOD1) is an `export` name of the re-exporting module for this rule. The TypeScript output and its declaration mirror write `export { a } from` the specifier of the module that declares `a`, in the form of TGT2 (`./m.cn` under Vite, under the Bun loader and in the mirror, `./m.cn.ts` for a file on disk), with `export type { T }` for a name that is only a type (FFI4, the kinds of R2-043). A re-export has no `as` (MOD1; the error `reexport-rename`). Rust, Swift and Kotlin print nothing for it, and the native API does not change.

The import has two forms:

- **With Vite and Bun:** `import { addTodo } from "./todos.cn"`, with the mirror.
- **With files on disk (Node, Deno, `tsc`):** the TypeScript file imports the generated file, `./todos.cn.ts`. The generated file has explicit types, so no mirror is needed. The generated files import each other in the same form (`./util.cn.ts`, TGT2). The project's `tsconfig.json` allows a `.ts` specifier: `allowImportingTsExtensions` with `noEmit` when Node, Deno or Bun runs the `.ts` files, or `rewriteRelativeImportExtensions` when `tsc` writes JavaScript.

One conformance case runs on Node: a TypeScript file on disk imports `./todos.cn.ts` (ROAD, step M5).

**Why.** With files on disk the generated file is `todos.cn.ts`, the Node loader is [next], and `tsc` keeps the specifier. An import of `./todos.cn` passed the type check and then failed at run time (`ERR_UNKNOWN_FILE_EXTENSION`). A TypeScript file that imported a re-exported name from the re-exporting module failed `tsc`, because no target printed the re-export (G3, G7).

## FFI9 — The boundary

The native signature of an `extern fn` (a host function, or the generated function around inline text) and of a `public` function uses the types of the table below and no others.

(1) **Names** follow MOD5. A Swift function at the boundary has no argument labels.

(2) **A read-only parameter is a view.** The native function does not change it and does not keep it; to keep it, it copies it. The read-only native type lets the target compiler refuse a change (one level deep in TypeScript and Kotlin; fully in Rust; Swift copies by itself).

(3) **A result is owned by the caller.** A native function returns a value that nothing else holds. In Kotlin a list that comes from native code has the list type of the table, never a primitive list class. Generated code converts it with `CnLongList.of(list)` (no copy when it already is one) where it stores the list into a place whose type is a primitive list class (TGT5).

(4) **An `&` parameter** can be changed during the call only. A parameter of function type is kept. In Swift a `public` function with a parameter of function type is `@MainActor` (ASY3).

(5) **An `int` that comes from native code is checked,** at every depth of the value: a whole number in the range of NUM1, else a trap (`conversion out of range`). The check of a collection is one pass over its elements at each entry: a `public` function with a read-only `int[]` parameter checks every element at each native call (O13). `../language/interop.md`, section 9.4, gives the whole entry conversion, also for the fixed-width numbers and `char`. A `string` that comes from native code follows G10, point 10.

(6) **A `public` signature** names only `public` types, prelude types and `extern type`s. A type of a `std` module (`json.JsonError`, `http.Request`, `http.Headers`) is none of these. In 0.1 it has no row in the table below: the rows for records and enums are for the records and enums of the packages of the build. So a `std` type stands in no `public` signature and in no `extern fn` signature, at any depth. A program that gives such a value to native code declares a `public type` with the fields that native code needs, and converts. STD4 lists the `std` types at the boundary as [next].

- An inline record type in a `public` signature is an error; the fix declares a `public type`.
- No parameter mode appears in it (MOD2): a data parameter of a `public` function is read-only on every target, and the result is owned (decided, C-2).
- Only the Swift isolation follows the facts (ASY3). It is recorded in `.canoa/api/swift.txt`, and `canoa check` warns when a body edit changes it.
- A `public` generic function always takes the copy function of every type parameter, and so does a generic `extern fn` (TYP13).

(7) The language server shows, on hover, the native signature of a `public` or `extern` declaration for each configured target.

(8) In a `public` signature a `Result<T, E>` is the `Result` enum of the runtime on Swift (Swift's own `Result` needs an error type that conforms to `Error`), `Result<T, E>` on Rust, and the generated union or sealed interface on TypeScript and Kotlin.

(9) **A trap in a library.** When native code calls a `public` function and it traps, ERR3, point 7, says what the native caller gets:

- Rust: the panic unwinds to the caller with the payload `CnTrap`;
- TypeScript and Kotlin: the caller gets the `CnTrap` exception (in TypeScript the `Error` marked with `Symbol.for("canoa.trap")`, tested with `cn_isTrap(e)`);
- Swift: `fatalError` with the line of ERR2.

Status 70, the flush, the panic hook, the process handlers and the signal handlers belong to `cn_main` only. The host decides what to do.

Native types at the boundary:

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `bool`, `float` | `boolean`, `number` | `bool`, `f64` | `Bool`, `Double` | `Boolean`, `Double` |
| `int` | `number` | `i64` | `Int` | `Long` |
| fixed-width numbers | the NUM table | the NUM table | the NUM table | the NUM table |
| `char` | the NUM table | the NUM table | the NUM table | the NUM table |
| `string` | `string` | `&str`; `String` when returned | `String` | `String` |
| `void` | `void` | `()` | `Void` | `Unit` |
| `Bytes` | the byte buffer of STR6 | `&[u8]`; `Vec<u8>` when returned | the byte buffer of STR6 | the byte buffer of STR6 |
| `T?` | `T \| undefined` | `Option<T>` | `T?` | `T?` |
| `T[]`, read-only | `readonly T[]` | `&[T]` | `[T]` | `List<T>` |
| `T[]`, with `&`; returned | `T[]` | `&mut Vec<T>`; `Vec<T>` | `inout [T]`; `[T]` | `MutableList<T>` |
| `Map<K, V>` (`Set<T>` in the same way) | `ReadonlyMap<K, V>`; `Map<K, V>` | `&CnMap<K, V>`; `&mut CnMap<K, V>`; `CnMap<K, V>` | `CnMap<K, V>`; `inout CnMap<K, V>` | `Map<K, V>`; `MutableMap<K, V>` |
| tuple `[A, B]` | `readonly [A, B]` | `&(A, B)`; `(A, B)` when returned | `CnTuple2<A, B>` (TGT4) | `CnTuple2<A, B>`, a class of the runtime (TGT5) |
| record | the generated type; with `&` it is changed in place | `&T`; `&mut T` with `&`; `T` when returned | the generated type; `inout T` with `&` | the generated class; with `&` it is changed in place |
| enum, read-only or returned | the generated type | `&T`; `T` when returned | the generated type | the generated class or interface |
| `&` on a number, `bool`, `char`, `string`, an enum, an optional, a tuple or a value of a type parameter | the VAL6 form: the new value is returned, or the generated holder of VAL6 | `&mut T` | `inout T` | the VAL6 form; `&string` is a `StringBuilder` |
| `extern type`, read-only or returned | its native type | `&T`; `T` when returned | its native type | its native type |
| a function value | `(a: A) => R` | `Rc<dyn Fn(A) -> R>` | `@escaping @MainActor (A) -> R` | `(A) -> R` |
| `async` | returns `Promise<R>` | `async fn`; the future is not `Send` | `async` | `suspend` |
| `Result<T, Error>` on an `extern` (ERR5) | the function can throw | returns `Result<T, E>` with `E: Display` | `throws` | the function can throw |
| `Result<T, E>`, other than the result of an `extern` (rule 8) | the generated union | `&Result<T, E>`; `Result<T, E>` when returned | the `Result` enum of the runtime | the generated sealed interface |
| `Error` | `CnError`, the object type `{ name: string; message: string }` of the runtime | `&cn_rt::CnError`; `cn_rt::CnError` when returned | `CnError` | `CnError` |
| a type parameter `T` | `T`, and the hidden parameters of TYP13 | `&T`; `T` when returned; the bound `T: Clone` and the bound of each constraint | `T`, with the protocol of the runtime for each constraint | `T`, and the hidden parameters of TYP13 with the list factory |

The row of `&` gives the `&` position of each type that it names; the own row of the type gives its other positions.

In TypeScript and Kotlin the hidden parameters of TYP13 follow the declared parameters in three groups: the copy function of each type parameter; then the constraint functions, for each type parameter one function for each derived function that its constraints name, in the order in which the constraints are written; then, on Kotlin, the list factory of each type parameter. Each group takes the type parameters in their order. A generic `public` function and a generic `extern fn` always take all three groups. On Kotlin they take the list factory also in the plain form `MutableList<T>` of TGT5, where generated code does not use it.

**Why.** Rule 3: generic Kotlin code is erased and builds an `ArrayList`, and hand-written Kotlin passes a `List<Long>`; without the conversion such a list arrives where a `CnLongList` is expected. The primitive list is a speed form, and the plain form `MutableList<T>` lands first (ROAD, rule 4). Rule 4: a parameter of function type of a `public` function is always kept, so its Swift type is `@escaping @MainActor (A) -> R`, and swiftc rejects a `nonisolated` function that calls it. Rule 6: an inline record type would show a generated name (`CnRec_x_y<A, B>`) in the native API. Rule 9: inside a host app, the panic hook and the signal handlers of the runtime would take over the crash reporting of the app, and `exit(70)` would hide the crash. The tuple row: a Swift tuple cannot conform to a protocol, so a Canoa tuple is a struct of the runtime in Swift. The row of a type parameter: a native caller passes the hidden parameters by position, so their order and their number are part of the native API, and the speed form of TGT5 must not change them. Rule 5 checks at every depth: an `int` outside the range of NUM1 inside an array would otherwise enter, and the targets would give different results for it (G1). The check runs only where a value enters from native code, never on a call between Canoa functions. Rule 6, `std` types: a row for them needs stable native names for runtime types (`Request`, `Response` and `Headers` are also DOM globals in TypeScript) and a native API for `Headers`, and no program of 0.1 needs them: `serve` runs inside the Rust runtime, and `fetch` is internal to TypeScript.

## FFI10 — The thread rule

Native code calls Canoa on the thread of the isolate (ASY3).

- Swift: the main actor; the compiler checks it; functions that are `nonisolated` are free.
- Kotlin: the thread that runs the start function `cn_main` (MOD3). When no start function runs (a library, or an app whose Activity calls `public` functions), it is the thread of the first use of module state (the main thread on Android). A free function uses no module state, so it never sets the thread. A generated `suspend` function never changes the dispatcher.
- Rust: a thread becomes the isolate when the host calls the generated `cn_isolate()` on it; the start function `cn_main` does it; async Canoa code runs on a current-thread runtime.
- TypeScript: the realm.

**Free functions.** A `public` function that the rule of ASY3 does not put on the main actor can be called from any thread on every target; the recorded API (MOD2) marks it. Such a function has no parameter of function type. Neither it nor a function that it calls reads or writes module state, contains `spawn`, calls an `extern fn`, calls a function value that is not one of its own only-called parameters, or passes a function value of a type `@MainActor (...) -> T`, a named `@MainActor` function or an `extern fn` to a parameter that is only called and whose type is not `async` (ASY3).

**Debug check.** In a debug build of Rust and Kotlin, a use of module state on another thread traps with the line `canoa: trap: wrong thread` (ERR2).

**Why.** With thread-local state and no rule, four threads and 100 calls of one counting function gave the counters `[25, 25, 25, 25]`. The kinds of trap are a closed list (ERR2), so the debug check has its own line in that list. A free function may be the first call into Canoa, from any thread, so on Kotlin "the first thread that calls Canoa" could be a worker thread. The debug check tests each use of module state, so the runtime records the thread at the first such use. A function that is not free but uses no module state, such as one that only calls an `extern fn`, does not set it.

## FFI11 — `canoa check --compile`

`canoa check --compile` is the check of target text. It runs the real build tool of each configured target in check mode, inside the host project:

- TypeScript: the project's own `tsc --noEmit`;
- Rust: `cargo check --message-format=json`;
- Swift: `swift build`;
- Kotlin: the Kotlin compile task of Gradle.

It reports each error at a position, through the span map of TOOL11:

- An error in a file that the compiler did not write (a host file or another native file) keeps its own file and position; an error in a copy goes to the original file.
- An error in raw text, or in an entry of an `extern type`, keeps its position in that text. A label names its `extern` declaration or its top-level raw block.
- An error in other code that the compiler writes for an `extern fn` goes to the name of the `extern fn`. This code is the check line or check function, the name of the host function in a generated import, the wrapper with the catch of ERR5, and the generated function around inline text. The specifier of the TypeScript import of `host.ts` goes to the first host-form `extern fn` of the module.
- An error in code printed from a Canoa construct goes to that construct. This includes the conversion of a foreign value to a Canoa type (FFI5a, point 3) and the entry conversion of the result of a host-form `extern fn` at its call (FFI9, rule 5).
- An error in other code made by the compiler is an internal error (TOOL11).

It names every configured target that it could not check; such a target is exit code 2, never a silent skip.

**TypeScript in plain `canoa check`.** For the TypeScript target this check is also part of plain `canoa check` and `canoa watch` when the project has a `typescript` package, and the language server runs it on save.

- In plain `canoa check` it is a named stage that runs after steps 1 to 3 (TOOL2): steps 5 to 7 write the generated TypeScript and the runtime file into `.canoa/check/ts/`, the stage copies there each hand-written TypeScript file of the source folder, byte for byte, and the project's `tsc` checks that folder.
- The stage gives target-text errors only. An error of `tsc` on a foreign value is a target-text error (G6).
- With no `typescript` package, no platform package for it or no runtime for it, `canoa check` says "TypeScript target code was not checked: <reason>"; then the foreign values are not checked either.
- The language server runs the same stage on save, in the same folder `.canoa/check/ts/`, and its errors come with tier 2 of TOOL7.

**Foreign values.** The `tsc` check also covers foreign values (FFI5a): every operation on a foreign value and every conversion to a Canoa type.

This is the only check of raw text, of inline `extern` text, of host functions and of the types of foreign values in 0.1 (TEST2).

**Why.** With Vite the generated files are only in memory, so the stage of plain `canoa check` writes them into a folder of its own. A run of `tsc` does not fit the budget of 0.5 s for a cold `canoa check`; that budget is for steps 1 to 3 (TEST4). With files on disk `tsc` resolves `./todos.cn.ts` to the file next to the importer before another `rootDirs` folder (`tsc` 7.0.2). So a folder with only the generated files checked the hand-written files against old generated files; with the copies the folder is the whole TypeScript side of the package. `tsc` reports a missing host function only at the generated import (TS2305), and a missing `host.ts` only at the specifier of that import (TS2307; `tsc` 7.0.2). It reports a wrong result of a host function in the wrapper of ERR5 at the `Ok` value, outside the call (TS2322). In the generated function around inline text it reports a text of the wrong type outside the text: at `return`, or in the entry conversion (TS2322, TS18048; `tsc` 5.9.3, 6.0.3 and 7.0.2). So all this code goes to the `extern fn`, and none of it is an internal error. A top-level raw block has no `extern` declaration, so its errors stay at their position in the raw text.
