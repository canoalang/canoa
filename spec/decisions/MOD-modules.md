# MOD. Modules, visibility, programs, tests

The chapter `../language/execution.md` holds the rules for the start of a program (MOD3) and for tests (MOD4) in full.

## MOD1 — Modules and imports

A file is a module. `import { a, b as c } from "./file"`, `import * as m from "./file"`. No default export.

**Specifiers:**

- A `std` module is imported only as a name space: `import * as json from "std:json"`; the editor adds this import when a known `std` name space is used. A named import from a `std` module is an error; the fix writes the name-space form and qualifies each use (`decode` becomes `json.decode`). A `std` module is not re-exported: `export { decode } from "std:json"` is an error.
- `ts:`, `rust:`, `swift:`, `kotlin:` name foreign modules (FFI4).
- A specifier with no `./` and no prefix names a module of a dependency package (PRJ4); its first part is the package name: `import { Todo } from "shared/todo"`.
- A relative import cannot leave the source folder of its package.

`export { a, b } from "./file"` re-exports names.

**Rows of SYN14**, each with a fix:

- a default import or export;
- `import type` (remove `type`);
- `export *` (list the names);
- an import of a folder (name the file);
- `require`.

## MOD2 — Visibility: private, `export`, `public`

A declaration is private to its file.

- `export` makes it visible to the project and to the packages that depend on it. In TypeScript output an `export` name is emitted as written, so a TypeScript file of the same package can import it (FFI8); a name that is a reserved word of TypeScript is declared under a mangled name and exported as written (MOD5). On the other targets `export` maps to the visibility of the crate, module or package.
- `public` makes it part of the library's native API on every target, with a stable, readable native name (MOD5) and a complete native signature (FFI9).

**No body can change a `public` signature** (decided, C-2):

- data parameters are read-only;
- function parameters are kept;
- the result is owned;
- a `public` generic function always takes the copy function of every type parameter (TYP13; `T: Clone` in Rust).

The one fact that a `public` signature shows is the Swift isolation of ASY3.

**The recorded API.** `canoa sync` and `canoa build` write the native signatures of all `public` declarations to `.canoa/api/<target>.txt`, a text file that the user commits. The Swift isolation is recorded in `.canoa/api/swift.txt`. `canoa check` reports a difference from the recorded API as a warning that names the function whose body caused it. The comparison is a named stage of `canoa check`: it runs after steps 1 to 3, with step 4, because it needs the facts (TOOL2). It gives a warning, never an error of the program (G6).

**Why.** A `public` signature that followed the body broke a hand-written Rust caller: a body edit changed `&Todo` to `Todo` (E0308; VAL5). The Swift isolation is the one exception: a declaration cannot fix it without making every `public` function `@MainActor`, and then a pure function cannot be called from plain Swift code (ASY3; `canoa-specs/survey/critique-synthesis.md`, C-2). The hidden copy function of TYP13 followed the body in the same way: `public fn pair<T>(x: T): T[]` lost a parameter in TypeScript and Kotlin when its body stopped copying. The comparison with the recorded API needs the facts of step 4, so it cannot be one of the steps 1 to 3, which give every error of a program (`canoa-specs/survey/design-lead-rulings.md`, issues 4 and 7).

## MOD3 — Programs, `main` and the start function

A program has `export fn main()` (it can be `async`, can take `args: string[]`, can return an `int`). A module has declarations only.

A top-level statement is an error: "A module holds declarations. Put this code in `export fn main()`."; the fix moves the statements into `main` when the module has none.

The entry module of a program is the module that the key `"main"` of `canoa.json` names, by its path in the source folder (PRJ1). A module that the key names and that declares no function `main` is an error: the key is only for a program. Without the key, `main.cn` or `main.canoa` in the source folder is the entry module when it declares a top-level function `main`. A `main.cn` without such a function is an ordinary module, and a package without an entry module is a library. A module that is imported never runs `main`.

**The start function.** On every target the generated tree of a program has the start function `cn_main`. It passes `args`, ends the program by ASY6, prints a trap and exits with 70 (ERR3). A browser has no exit: there it prints a trap with `console.error` and does nothing else (ERR3, point 1). In Rust, Swift and Kotlin it also returns the exit status. The entry file of a program is a hand-written file of the template that calls `cn_main`.

- **TypeScript:** the generated tree exports `cn_main`, and the generated module of `main.cn` has no top-level call. The entry is `src/entry.ts` (`import { cn_main } from "./main.cn"; cn_main()`), named in `index.html` and in the `node` and `bun` scripts. With files on disk the import names the generated file, `./main.cn.ts` (FFI8). The template `web` writes `index.html` (PRJ3). PRJ3 has no Node or Bun template in 0.1; on a server platform the `node` and `bun` scripts are the commands `node src/entry.ts` and `bun src/entry.ts`, and the scratch host of MOD4 writes its own Node entry.
- **Rust and Kotlin:** `cn_main` starts the async runtime when the program uses async. The entry is `fn main` in Rust and `fun main` in Kotlin.
- **Swift:** `cn_main` is `@MainActor public func cnMain(_ args: [String]) async -> Int32`. The entry is `main.swift`: `import Foundation`, then `exit(await cnMain(CommandLine.arguments))`. The other form is an `@main` type with `static func main() async`, in a file that imports `Foundation`. `exit` needs `Foundation`. An entry in another Swift module than the generated tree, such as the command-line target of the template `swift` (PRJ3), also imports the module of the generated tree. So `cnMain` is `public`.

A SwiftUI `App` and an Activity do not call `cn_main`; they call `public` functions.

Canoa never writes the entry file of a program. The one exception is the scratch host of MOD4, which the tool writes and owns.

**Libraries.** A build unit without `main` is a library: native code calls its `public` declarations. A library has no `cn_main`. Status 70, the flush of standard output, the panic hook, the process handlers and the signal handlers of ERR3 belong to `cn_main` only. What native code sees when a `public` function traps is in ERR3, point 7.

**Exit status.** The `int` that `main` returns is the exit status; a value outside 0 to 255 is a trap (`conversion out of range`); `main` should not return 70.

**Why.** With a start call at the end of the generated entry module, the TypeScript module of `main.cn` ran `main` whenever it was first loaded: from the test entry of MOD4, from a hand-written TypeScript file, or from an import cycle, which MOD8 makes legal. MOD8 and VAL8 say that no code of a module runs at import. Swift has no async runtime to start: Canoa async code runs on the main actor, and a synchronous function on the main thread cannot wait for main-actor tasks, because it deadlocks. So `cn_main` is `async` on Swift. Inside a host app, `exit(70)`, the panic hook and the signal handlers would take over the crash reporting of the app, and `exit` would hide the crash. So they belong to `cn_main` only (`canoa-specs/survey/design-lead-rulings.md`, issues 6, 10 and 11). The first text of the Swift entry did not compile: without `import Foundation` swiftc 6.4.2 reports "cannot find 'exit' in scope". An entry in another Swift module cannot call an `internal` `cnMain` ("cannot find 'cnMain' in scope"). PRJ1 said that every path is relative to `canoa.json`, but its sample and the default of MOD3 put the entry module in the source folder. No rule said what a `main.cn` without a function `main` is.

## MOD4 — Tests and the test runner [0.1] and [next]

`test "name" { ... }` declares a test in any module. The prelude has `assert(condition: bool, message?: string)` and `assertEqual<T>(actual: T, expected: T)`, where `T` is `Equatable` and `Display` (TYP7). Tests are left out of normal builds. The body of a test may hold `await`. Then it runs as the body of an `async` function, and the test program awaits it.

A failed `assert` or `assertEqual` written directly in a `test` block fails that test and the run goes on: on every target it is compiled as the failure of the test, not as a trap. The message of that failure is the `message` of `assert`, or `assertion failed` when there is none. For `assertEqual` it is `expected <E>, got <A>`: `<E>` is the text of `expected` and `<A>` the text of `actual`, each by STR7 for a value inside another value, so a string stands in double quotes. Anywhere else a failed `assert` or `assertEqual` is the trap `assertion failed` (ERR2), and its message is not written.

**[0.1]** (decided, C-7): Canoa's own runner. `canoa test` builds one test program for each configured target in a scratch host under `.canoa/test/<target>/` (a Cargo package, a Swift package, a Gradle project and a Node entry that the tool writes and owns).

- The program runs the tests in source order, by module path, and prints one line for each test: `ok <name>` or `FAILED <name>: <message> at <file>:<line>`.
- A trap inside called code fails the test (ERR3). After a trap in a test, the tool starts the program again at the next test, on every target.
- After a trap the test program prints the `FAILED` line and ends with status 70 on every target. The tool then starts it again with the name of the next test as its first argument, and the program starts there.
- Module state is kept between tests otherwise, and the documentation says so.
- `canoa test` compares the result of each test across the targets and fails when they differ; `--target <name>` runs one target.
- A module **needs the host project** on a target when it, or a module that it imports directly or through other imports, holds one of these for that target:
  - an `extern fn` that uses the host form on that target (FFI2);
  - a `ts:` import with a relative specifier (`ts:./host.ts`): it names a hand-written file of the host project;
  - any `ts:` import, when the `ts` platform of the package is not `node` (PRJ1): the TypeScript scratch host runs on Node;
  - a foreign import of a native package that the scratch host does not hold: on Rust a crate other than `std`, `core` and `alloc`; on Swift a module other than `Swift`, `Foundation` and `Dispatch`; on Kotlin a package outside `kotlin.*` and `java.*`.
- When the `ts` platform is `node`, an npm package, a `node:` module and `ts:global` need nothing: the scratch host stands inside the folder of the package, so Node finds the `node_modules` of the package.
- The rule reads declarations and foreign imports. It never reads native text: raw text and the entries of an `extern type` (FFI2, FFI3). Native text can name a package by its path with no foreign import: a Rust path such as `uuid::Uuid`, a Kotlin name such as `android.view.View`. The rule does not see that package, and the build of the test program of that target fails with an error of the target compiler at that text (FFI11). The fix is a foreign import of the package (FFI4), which the rule sees.
- A test in a module that needs the host project on a target is not in the test program of that target. `canoa test` lists it as "needs the host project" and runs it on the other targets. Such code is tested from the host project's own test tool through `public` declarations.

`canoa run` builds the scratch host in the same folder, `.canoa/test/<target>/` (ID3), and runs `cn_main` in it (TOOL5). The scratch host of `canoa run` holds the entry module and the modules that it imports. A program whose entry module needs the host project cannot run there: `canoa run` says so and names the host project, with exit code 2.

**[next]:** Canoa tests written into the native test tools (`#[test]`, Swift Testing, `kotlin.test`, `node:test` or Vitest), so that they run inside the host project.

**Why.** Four native test tools give four output formats, and a comparison of the results across targets needs one protocol. The tests of an app need the dependencies and the host files of the app, so they cannot run in a scratch host; that is the [next] part (`canoa-specs/survey/critique-synthesis.md`, C-7). When only Swift started the program again after a trap, module state was fresh on Swift and kept on the other three targets. A later test that reads a top-level `let` then gave another result, and `canoa test` reported a difference that is not a bug of the program (`canoa-specs/survey/design-lead-rulings.md`, issue 36). One import that the scratch host cannot build or load stops the whole test program of a target, not one test. No rule lets a user leave such a module out. A crate, a Swift module or a Kotlin package that the scratch host does not hold stops the native build. A relative `ts:` import names a hand-written file of the host project, as `host.ts` does. On Node 26.14, `import { serve } from "bun"` stopped the TypeScript test program before its first test with `ERR_MODULE_NOT_FOUND`, and an npm library that reads `document` when it loads stopped it with a `ReferenceError`. A rule by platform is known from `canoa.json` and the imports alone. The compiler does not read native text (FFI3), so the rule cannot see a package that the text names by its path. No decision said whether `assert` takes a message (NS 67), and two chapters wrote two texts for a failed `assertEqual`.

## MOD5 — Names in generated code

Names in generated code follow one table. The chapter of each target holds the complete table for that target: `../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`.

**Modules.** A module maps to:

- the same path in TypeScript;
- the module `canoa::<path>` in Rust;
- one file `<path with dots>.cn.swift` in the one Swift module;
- the package `<base>.<path>` in Kotlin (`<base>` from `canoa.json`).

A module of a dependency has the package name as its first path part; a package has no top-level source folder with the name of a dependency.

**Module file names.** A module file name matches `[A-Za-z_][A-Za-z0-9_-]*` before its extension. A module file name has no dot except the extension. In a module file name `-` becomes `_` in Rust and Kotlin; two modules that are equal after that are an error. A path part that is a keyword of a target is escaped on that target.

- Every folder name on the path of a module matches the same pattern (`2fa/x.cn` is an error).
- A path part that is `self`, `super`, `crate` or `Self` is an error, because Rust cannot escape it.
- A path part that starts with the reserved prefix (ID3) after `-` becomes `_` is an error: for example `cn_rec.cn`, `cn-rt/x.cn`, or a dependency named `cn_rec`. The runtime of TGT6 and the project files of PRJ7 stand beside the modules under such names (`canoa::cn_rt` and `canoa::cn_rec` in Rust).

**`public` names.** A `public` name is converted by a fixed rule and by nothing else:

- functions, fields and variables are `camelCase` in TypeScript, Swift and Kotlin and `snake_case` in Rust;
- types keep their name;
- an enum variant keeps its name, and in Swift it starts with a small letter;
- a constant is `UPPER_SNAKE` in Rust;
- a Swift function has no argument labels (`_ name: Type`);
- a reserved word of the target is escaped.

In Swift `Align.all` is printed as `allCases` (`CaseIterable`) and `Align.from(raw)` as `init?(rawValue:)`. So a variant `AllCases` of a raw-value enum is an error in a build unit that has the Swift target.

**Reserved words.** TypeScript: a reserved word is declared under a mangled name and exported with `export { cn_delete as delete }`. Rust: `r#name`; `self`, `super`, `crate` and `Self` as `public` names are errors. A field or member name (SYN4) that is a reserved word of a target is escaped on that target. TypeScript writes it as it is, because a property name needs no escape. Rust writes `r#name`. Swift and Kotlin write backticks at the declaration and at each member access. A Swift argument label takes no backticks, except `inout`: in a call of the initializer of a record or of the case of an enum, and in a case pattern. In Rust a field or a method named `self`, `super`, `crate` or `Self` gets a mangled name with the reserved prefix when it is not `public`. In TypeScript a field named `__proto__` is written as the computed key `["__proto__"]` in every object literal, because `__proto__: v` sets the prototype and makes no field.

**Collisions.** Two public names that are equal after conversion are an error in `canoa check`. A public top-level name is unique in a build unit that has the Swift target. No rename depends on a collision (NS 93 is dropped).

**The reserved prefix.** A private name can be mangled with the reserved prefix (ID3), and so can an `export` name outside TypeScript (MOD2). The append form of STR4 has a name with the reserved prefix. A user name that starts with `cn_`, or with `Cn` or `cn` and an upper-case letter, is an error. The form `cn` and an upper-case letter covers the generated Swift names `cnMain` (MOD3) and `cnMoved` (TGT4).

**The conformance build** is the one exception to these rules. It prints each case in its own name space (TEST1): a folder in TypeScript, a module in Rust, a package in Kotlin. In Swift the name space of a case is a prefix (`c0042_`) that the conformance build puts on every top-level name, also on `public` names, and on the file names.

**Why.** In Swift a variant `All` becomes `case all`; with the static `all` of a raw-value enum (SYN5) that was an "invalid redeclaration". TypeScript has no escape for a declaration (`export function delete`), and Rust cannot escape `self`, `super`, `crate` and `Self`. A file `2fa.cn`, `type.cn` or `in.cn` gave no legal name for a Rust module or a Kotlin package. No row forbade a user name that starts with the reserved prefix. A Swift module has no name space inside, so two conformance cases with the same `public` name collided (`canoa-specs/survey/design-lead-rulings.md`, issues 21, 23 and 33). The reserved prefix covered declared names only. A module file `cn_rec.cn` became a second `canoa::cn_rec` beside the declarations of PRJ7, and rustc 1.100.1 rejected the root file (E0428). A folder `cn-rt/` had the same gap with the runtime module `cn_rt` (R1-030). Field and member names: a keyword is a legal field name (SYN4). In Swift `r.self` without backticks is the value `r` itself, so every member access takes backticks. swiftc 6.4.2 with `-warnings-as-errors` rejects ``Event(`default`: true)`` ("keyword 'default' does not need to be escaped in argument list"), and `inout` without backticks is a syntax error in a label. On Node 26 `JSON.stringify({ __proto__: 1 })` gives `{}`, and `JSON.stringify({ ["__proto__"]: 1 })` gives `{"__proto__":1}`.

## MOD6 — What the output of a module depends on

The output of a module depends only on four inputs:

- (a) its own text;
- (b) the **summaries** of the modules that its imports can reach through signatures;
- (c) the **facts** (MOD7) of the functions that it calls;
- (d) the build options.

A summary is syntax only (TYP8): the declared names, types and signatures of a file, the same for every target. So one file is parsed, checked and printed alone, in parallel.

After an edit:

- a changed summary checks again the files that can reach it;
- changed facts lower again only the files that call the changed functions;
- an edit that changes neither lowers one file.

**Why.** Three rows broke this rule and were changed. TYP13 said that the summary records which derived functions a generic function needs; that is a fact of the body (MOD7). TYP8 let a record or array literal with a call inside set the type of an export, so a summary was not syntax only. The append form of STR4 depended on the body of the callee and was not a fact; now every function that returns `string` has that form (`canoa-specs/survey/design-lead-rulings.md`, issues 4 and 39).

## MOD7 — Facts

The compiler infers from bodies, and only for speed:

- the mode of each parameter (VAL5);
- whether a parameter of function type is only called (VAL7). This fact chooses the representation (borrow or cell, `impl FnMut` or `Rc<dyn Fn>`, and in Swift the type of the parameter and the isolation of ASY3) and nothing else: the class of a lambda that the error rules and TYP9 use is syntax (VAL7);
- the effects of each function (which top-level `let`s it may read and may write, VAL8; for Swift isolation also which top-level `const`s that are not native constants it reads, ASY3);
- `unknown`: it calls an `extern fn`, or a function value that is not one of its own only-called parameters; or it contains an operation on a foreign value that can run TypeScript code (FFI5a, point 11); or it passes to a callee a function value that is neither a lambda written at the call nor one of its own only-called parameters; or it calls a function that is `unknown`. A lambda written at the call adds the effects of its body to the caller. A hidden call of VAL8 is a call of its initializer or default. The same call class is used by VAL6, VAL8 and ASY3;
- `spawns` (it contains `spawn`, or it calls a function that does; ASY3);
- which type parameters need the copy function (TYP13). The functions of a declared constraint follow the declaration and are not facts.

The list is closed. The append form of STR4 is not a fact: every function that returns `string` has it on Rust, Swift and Kotlin.

Each file gives local facts in the check step. One project step solves them over the strongly connected components of the call graph, callees first; the answer is the least fixpoint. The solver is written as an algorithm in `../language/values-and-ownership.md`.

**A fact never changes a type, an error or a meaning (G11).** What is unknown is conservative: a call of a function value, an `await`, an `extern fn` and an operation on a foreign value that can run TypeScript code (FFI5a, point 11) may read and write all shared state; a body with an error gives conservative facts. Inside a body, a call of one of the function's own only-called parameters, and a call that passes one to a callee, may also change all shared state (VAL8); the fact `unknown` leaves both out only because each caller adds the effects of the argument that it passes (VAL6, VAL8). The test mode `--facts=conservative` gives every fact its conservative value; every conformance case must print the same output under it (TEST1).

**Why.** Measured (`canoa-specs/survey/critique-compiler-architecture.md`, E7): 3.3 ms for 20,000 functions with 100,000 calls with the component order; a plain worklist took 48,953 ms on the large input. `spawns` is a fact because "contains `spawn`" must hold through calls: in Swift a `nonisolated` function that calls a function with a `spawn` makes a synchronous call into `@MainActor`, and swiftc rejects it. "Only called" chooses the representation only: when it also decided errors, an edit inside a callee that starts to store its callback created an error in the caller, against G11. The functions of a constraint follow the declared constraints, so the copy function is the only derived function that is a fact. The append form of STR4 depended on the body of the callee and was not in the list; a form that every function has needs no fact (`canoa-specs/survey/design-lead-rulings.md`, issues 1, 3, 4 and 39). A function that passed its own only-called parameter to a callee was `unknown`: `fn each(f: (x: int) => void) { xs.forEach(f) }` made every call of `each` a point that may change all shared state. A parameter that the body passes to a parameter that keeps it is kept itself, so the exception covers only parameters that stay only-called. `awaits` was in the list, and no rule read it: an `await` is already a point that may change all shared state (VAL8), a call of an `async` function stands under `await` or `spawn` (ASY1), and ASY3 leaves `await` out on purpose. So it is not a fact.

## MOD8 — Import cycles are legal

Import cycles are legal for types and functions. Nothing depends on the order of modules: no code of a module runs at import (VAL8).

- Signatures are resolved over all summaries at one time (TOOL2, step 2), and facts are solved over the components of the call graph (MOD7).
- A cycle between top-level initializers is found at run time by the state "running" (VAL8).
- A cycle of type aliases is an error.
- A cycle of types held by value is legal: step 2 marks as indirect every field that lies on such a cycle, also across modules, and the mark does not depend on the order of files (VAL10).

In TypeScript no top-level expression of a generated module names an import, so a cycle of generated modules cannot read a name before its module ran. Two forms follow from these rules: the generated module of `main.cn` has no top-level call (MOD3), and the check lines of the host-form `extern fn`s of a module stand inside one function that is never called (FFI2).

**Why.** Two forms of generated TypeScript broke these rules and were changed. The check line of a host-form `extern fn` (`deviceName satisfies () => string;`) was a top-level expression that names an import. `host.ts` often imports Canoa modules (FFI8), so the cycle is the usual case, and a host function written as `export const f = () => ...` then failed with "cannot access before initialization". The start call at the end of the entry module ran `main` when the module was first loaded (`canoa-specs/survey/design-lead-rulings.md`, issues 10 and 32).
