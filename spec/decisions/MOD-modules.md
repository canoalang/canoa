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

## MOD2 — Visibility: private, `export`, `public` [0.1] and [next]

A declaration is private to its file.

- `export` makes it visible to the project and to the packages that depend on it. In TypeScript output an `export` name is emitted as written, so a TypeScript file of the same package can import it (FFI8); a name that is a reserved word of TypeScript is declared under a mangled name and exported as written (MOD5). On the other targets `export` maps to the visibility of the crate, module or package.
- `public` makes it part of the library's native API on every target, with a stable, readable native name (MOD5) and a complete native signature (FFI9).

**No body can change a `public` signature** (decided, C-2):

- data parameters are read-only;
- function parameters are kept;
- the result is owned;
- a `public` generic function always takes the copy function of every type parameter (TYP13; `T: Clone` in Rust).

The one fact that a `public` signature shows is the Swift isolation of ASY3.

**`public` bindings** [0.1]. A `public` top-level binding is a `const` with one name. Its type, after aliases, is `bool`, `int`, `float`, a fixed-width number type, `char`, `string` or a `public` enum without payload. Its initializer is one literal of that type or one variant of that enum. A literal here is a number literal with or without a `-` in front, a string literal, a template with no hole, `true`, `false` or a `char` literal. Native code reads the binding as a native constant: `export const` in TypeScript, `pub const` in Rust, `nonisolated public let` in Swift, and `const val` or `val` in Kotlin. Its native form depends only on its declaration, and it needs no entry check and no thread test. Any other `public` top-level binding is the error `public-binding`: a `let`, a pattern, another type or another initializer. Native code reaches such state through a `public fn`. A `public` binding gets at most one error. A `const` whose initializer is a lambda gets `exported-lambda` (SYN4). Otherwise a binding that breaks this rule gets `public-binding`, also when its type is not `public`: for a binding, this error takes the place of the type errors of an exported and of a `public` signature. Only when neither applies can it get `export-needs-type` (TYP8). So a `public const` with no written type and one variant as its initializer gets only `export-needs-type`. Native access to module state is [next] (ROAD).

**The recorded API.** `canoa sync` and `canoa build` write the native signatures of all `public` declarations to `.canoa/api/<target>.txt`, a text file that the user commits. The Swift isolation is recorded in `.canoa/api/swift.txt`. `canoa check` reports each entry of the recorded API that changed, is new or is gone as a warning (`../language/interop.md`, section 10.2). A function entry that changed only in the parts that the facts decide, the Swift isolation and the mark of a free function (FFI10), comes from a body. When the function is not free now, the warning names the function whose body caused the change, with the chain of calls. When the function is free now, no body has a cause, and the warning says that the function can now be called from any thread. The comparison is a named stage of `canoa check`: it runs after steps 1 to 3, with step 4, because it needs the facts (TOOL2). It does not run when steps 1 to 3 give an error, because a body that reaches an error has conservative facts (MOD7). It gives a warning, never an error of the program (G6). The recorded API holds the `public` declarations of the source and nothing else. A derived function (TOOL2) of a `public` type, such as its equality, order, text, copy or JSON function, is not part of the native API: it is not recorded, and `canoa check` does not compare it. On TypeScript and Kotlin a native caller still names it to pass a hidden argument (TYP13, FFI9). Its name and its head follow from its type, which is recorded. Swift requires `public` on a member that satisfies a requirement of a public protocol in a `public` type, also on the member that a derived function gives to a conformance. That word does not make the member part of the native API.

**Why.** A `public` signature that followed the body broke a hand-written Rust caller: a body edit changed `&Todo` to `Todo` (E0308; VAL5). The Swift isolation is the one exception: a declaration cannot fix it without making every `public` function `@MainActor`, and then a pure function cannot be called from plain Swift code (ASY3; `canoa-specs/survey/critique-synthesis.md`, C-2). The hidden copy function of TYP13 followed the body in the same way: `public fn pair<T>(x: T): T[]` lost a parameter in TypeScript and Kotlin when its body stopped copying. The comparison with the recorded API needs the facts of step 4, so it cannot be one of the steps 1 to 3, which give every error of a program (`canoa-specs/survey/design-lead-rulings.md`, issues 4 and 7). A warning cannot name the function whose body caused a change when the function became free: no body has a cause then. With an error, the conservative facts made each function that reaches the broken body not free, so its entry differed from the record until the error was fixed. `public` bindings: a `public let` was a native variable that native code could set with no entry check and no thread test (a Swift `public var`, a Kotlin `var`, a Rust `Cell`). A `public const` took the access function `cn_get_<x>()` when its initializer was not a constant initializer. The compiler infers that fact, so an edit of the initializer changed the native API (G11). In TypeScript and Kotlin a native reader could change a constant array. One binding gets one error, because one mistake gives one diagnostic (TOOL5). Derived functions: swiftc 6.4.2 rejects an internal `==` or `cnShow` in a `public` type ("must be declared public because it matches a requirement in public protocol"). So the Swift word `public` cannot mark the native API (R5-062).

## MOD3 — Programs, `main` and the start function

A program has `export fn main()` (it can be `async`, can take `args: string[]`, can return an `int`). A module has declarations only.

A top-level statement is an error: "A module holds declarations. Put this code in `export fn main()`."; the fix moves the statements into `main` when the module has none.

The entry module of a program is the module that the key `"main"` of `canoa.json` names, by its path in the source folder (PRJ1). A module that the key names and that declares no function `main` is an error: the key is only for a program. The project model reports it at the value of the key, as the configuration error CN5104 with exit code 2 (TOOL5). Without the key, `main.cn` or `main.canoa` in the source folder is the entry module when it declares a top-level function `main`. A `main.cn` without such a function is an ordinary module, and a package without an entry module is a library. A module that is imported never runs `main`.

**The start function.** On every target the generated tree of a program has the start function `cn_main`. It passes `args`, ends the program by ASY6, prints a trap and exits with 70 (ERR3). A browser has no exit: there it prints a trap with `console.error` and does nothing else (ERR3, point 1). In Rust, Swift and Kotlin it also returns the exit status. The entry file of a program is a hand-written file of the template that calls `cn_main`.

- **TypeScript:** the generated tree exports `cn_main`, and the generated module of `main.cn` has no top-level call. The entry is `src/entry.ts` (`import { cn_main } from "./main.cn"; cn_main()`), named in `index.html` and in the `node` and `bun` scripts. With files on disk the import names the generated file, `./main.cn.ts` (FFI8). The template `web` writes `index.html` (PRJ3). PRJ3 has no Node or Bun template in 0.1; on a server platform the `node` and `bun` scripts are the commands `node src/entry.ts` and `bun src/entry.ts`, and the scratch host of MOD4 writes its own Node entry.
- **Rust and Kotlin:** `cn_main` starts the async runtime when the program uses async (ASY6). The entry is `fn main` in Rust and `fun main` in Kotlin. On Kotlin `cn_main` is spelled `cnMain`, as on Swift: `fun cnMain(args: Array<String>): Int` in the package of the entry module.
- **Swift:** `cn_main` is `@MainActor public func cnMain(_ args: [String]) async -> Int32`. The entry is `main.swift`: `import Foundation`, then `exit(await cnMain(CommandLine.arguments))`. The other form is an `@main` type with `static func main() async`, in a file that imports `Foundation`. `exit` needs `Foundation`. An entry in another Swift module than the generated tree, such as the command-line target of the template `swift` (PRJ3), also imports the module of the generated tree. So `cnMain` is `public`.

A SwiftUI `App` and an Activity do not call `cn_main`; they call `public` functions.

Canoa never writes the entry file of a program. The one exception is the scratch host of MOD4, which the tool writes and owns.

**Libraries.** A build unit without `main` is a library: native code calls its `public` declarations. A library has no `cn_main`. Status 70, the flush of standard output, the panic hook, the process handlers and the signal handlers of ERR3 belong to the start functions only: `cn_main`, and the test start function of MOD4 (PRJ7). What native code sees when a `public` function traps is in ERR3, point 7.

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
  - any `ts:` import, when the `ts` platform of the package is not `node` (PRJ1): the TypeScript scratch host runs on Node;
  - a foreign import of a native package that the scratch host does not hold: on Rust a crate other than `std`, `core` and `alloc`; on Swift a module other than `Swift`, `Foundation` and `Dispatch`; on Kotlin a package outside `kotlin.*` and `java.*`.
- A foreign import with a relative specifier (`rust:./file.rs`) names a file of the package, so the scratch host holds it. A `ts:./file.ts` runs from its own place, by the rule for the `ts` platform above. The file form of an `extern fn` (FFI2) counts as such an import.
- When the `ts` platform is `node`, an npm package, a `node:` module and `ts:global` need nothing: the scratch host stands inside the folder of the package, so Node finds the `node_modules` of the package.
- The rule reads declarations and foreign imports. It never reads native text: raw text and the entries of an `extern type` (FFI2, FFI3). Native text can name a package by its path with no foreign import: a Rust path such as `uuid::Uuid`, a Kotlin name such as `android.view.View`. The rule does not see that package, and the build of the test program of that target fails with an error of the target compiler at that text (FFI11). The fix is a foreign import of the package (FFI4), which the rule sees.
- A test in a module that needs the host project on a target is not in the test program of that target. `canoa test` lists it as "needs the host project" and runs it on the other targets. Such code is tested from the host project's own test tool through `public` declarations.
- The test program of a target holds the modules of the root package that do not need the host project on that target, with their tests, and the modules of dependency packages that these modules import, directly or through other imports, without their tests.

The test program starts at `cn_test_main` (`cnTestMain` on Swift and Kotlin) in the entry of the tests (PRJ7). The entry file of the scratch host calls it, as the entry file of a program calls `cn_main` (MOD3).

`canoa run` builds the scratch host in the same folder, `.canoa/test/<target>/` (ID3), and runs `cn_main` in it (TOOL5). The scratch host of `canoa run` holds the entry module and the modules that it imports, directly or through other imports. A scratch host gets only its modules: steps 5 to 7 of TOOL2 run on them alone, so a project file of step 7, such as the module tree of Rust or the entry of the tests, names no other module. Steps 1 to 4 still run on every module of the build unit, so an error in any module stops `canoa run`, and `canoa test` skips that target. A program whose entry module needs the host project cannot run there: `canoa run` says so and names the host project, with exit code 2.

**[next]:** Canoa tests written into the native test tools (`#[test]`, Swift Testing, `kotlin.test`, `node:test` or Vitest), so that they run inside the host project.

**Why.** Four native test tools give four output formats, and a comparison of the results across targets needs one protocol. The tests of an app need the dependencies and the host files of the app, so they cannot run in a scratch host; that is the [next] part (`canoa-specs/survey/critique-synthesis.md`, C-7). When only Swift started the program again after a trap, module state was fresh on Swift and kept on the other three targets. A later test that reads a top-level `let` then gave another result, and `canoa test` reported a difference that is not a bug of the program (`canoa-specs/survey/design-lead-rulings.md`, issue 36). One import that the scratch host cannot build or load stops the whole test program of a target, not one test. No rule lets a user leave such a module out. A crate, a Swift module or a Kotlin package that the scratch host does not hold stops the native build. A relative `ts:` import names a hand-written file of the host project, as `host.ts` does. On Node 26.14, `import { serve } from "bun"` stopped the TypeScript test program before its first test with `ERR_MODULE_NOT_FOUND`, and an npm library that reads `document` when it loads stopped it with a `ReferenceError`. A rule by platform is known from `canoa.json` and the imports alone. The compiler does not read native text (FFI3), so the rule cannot see a package that the text names by its path. No decision said whether `assert` takes a message (NS 67), and two chapters wrote two texts for a failed `assertEqual`.

## MOD5 — Names in generated code

Names in generated code follow one table. The chapter of each target holds the complete table for that target: `../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`.

**Modules.** A module maps to:

- the same path in TypeScript;
- the module `canoa::<path>` in Rust;
- one file `<path with dots>.cn.swift` in the one Swift module;
- the package `<base>.<path>` in Kotlin (`<base>` from `canoa.json`).

In Rust, a module file `ui.cn` and a folder `ui/` beside it are one module `canoa::ui`: it holds the items of `ui.cn`, and each module file and each folder in `ui/` is a child module of it.

A module of a dependency has the package name as its first path part. So a package has no top-level module and no top-level folder in its source folder whose name equals the name of a package that it depends on, directly or through other packages, when `-` becomes `_` in both names. In a build unit with that package as its root, the two would have one module path.

**Module file names.** A module file name matches `[A-Za-z_][A-Za-z0-9_-]*` before its extension. A module file name has no dot except the extension. In a module file name `-` becomes `_` in Rust and Kotlin; two modules that are equal after that are an error. A path part that is a keyword of a target is escaped on that target.

- Every folder name on the path of a module matches the same pattern (`2fa/x.cn` is an error).
- A path part that is `self`, `super`, `crate` or `Self` is an error, because Rust cannot escape it.
- A path part that starts with the reserved prefix (ID3) after `-` becomes `_` is an error: for example `cn_rec.cn`, `cn-rt/x.cn`, or a dependency named `cn_rec`. The runtime of TGT6 and the project files of PRJ7 stand beside the modules under such names (`canoa::cn_rt` and `canoa::cn_rec` in Rust).

**`public` names.** A `public` name is converted by a fixed rule and by nothing else:

- functions, fields and variables are `camelCase` in TypeScript, Swift and Kotlin and `snake_case` in Rust;
- types keep their name;
- an enum variant keeps its name, and in Swift it starts with a small letter;
- a constant and a top-level `let` are `UPPER_SNAKE` in Rust, not `snake_case` (changed in the chapter review);
- a Swift function has no argument labels (`_ name: Type`);
- a reserved word of the target is escaped.

In Swift `Align.all` is printed as `allCases` (`CaseIterable`) and `Align.from(raw)` as `init?(rawValue:)`. So a variant `AllCases` of a raw-value enum is an error in a build unit that has the Swift target.

**Reserved words.** TypeScript: a reserved word is declared under a mangled name and exported with `export { cn_delete as delete }`. Rust: `r#name`; `self`, `super`, `crate` and `Self` as `public` names are errors. A field or member name (SYN4) that is a reserved word of a target is escaped on that target. TypeScript writes it as it is, because a property name needs no escape. Rust writes `r#name`. Swift and Kotlin write backticks at the declaration and at each member access. A Swift argument label takes no backticks, except `inout`: in a call of the initializer of a record or of the case of an enum, and in a case pattern. In Rust a field or a method named `self`, `super`, `crate` or `Self` gets a mangled name with the reserved prefix when it is not `public`. In TypeScript a field named `__proto__` is written as the computed key `["__proto__"]` in every object literal, because `__proto__: v` sets the prototype and makes no field.

**Collisions.** Two public names that are equal after conversion are an error in `canoa check`. A public top-level name is unique in a build unit that has the Swift target. No rename depends on a collision (NS 93 is dropped).

**Target names.** Some names cannot stand as they are in the output of Rust, Swift or Kotlin. In a build unit that has the target, the rules below give such a name a fixed form or an error (changed in the chapter review). The errors are a closed list. The target chapter holds the lists of names, the conversions and the messages.

- **Rust** (`../targets/rust.md`, sections 3.1, 3.5 and 3.6): a top-level `const` or `let` has the Rust name `UPPER_SNAKE` in every visibility, because Rust reads a local with the name of a `const` or a `static` in scope as a pattern of that item (E0005, E0308). An `extern fn` and its parameters have `snake_case` Rust names in every visibility, because the host function and the native text use these names (`../language/interop.md`, sections 3.2 and 3.3). Two names of one scope that are equal after a conversion to `snake_case` or `UPPER_SNAKE` are the error `rust-name-collision` (two `public` names are `public-name-collision`). A local, a parameter or a pattern name that is equal to the Rust name of a top-level `const` or `let` of its module is the error `rust-local-name`. A name of the Rust type name space of a module `ui.cn` (a record, an enum, an alias or an `extern type`), declared or imported, that is the Rust name of a module file or a folder in the folder `ui/` beside it is the error `rust-child-module-name`, because types and modules share one Rust name space (E0428, E0255). A module file or a folder in `ui/` whose Rust name is a type or trait name of the Rust prelude, or `std`, is the same error when `ui.cn` exists: the code of `ui.cn` uses these names, and its output does not depend on the folder (MOD6). A name that a module declares, or that its `use` lines bring in, never hides a Rust item or a primitive type that generated code uses: the printer then writes the item through its path (`std::vec::Vec`, `std::primitive::i64`, `::std::`; `../targets/rust.md`, section 3.5). A user method `clone` never takes a copy: the printer then writes the copy as `Clone::clone(&x)`.
- **Swift** (`../targets/swift.md`, sections 3.4 and 3.5): every enum variant starts with a small letter, also in an enum that is not `public`. Two variants of one enum that are then equal are the error `swift-variant-collision` (two variants of a `public` enum are `public-name-collision`). Two top-level names of two modules that have one Swift name and are not both private are the error `swift-name-collision`, because all module files share one Swift name space (two `public` names are `public-name-collision`). A user name in the list L1 of section 3.4, and an `export` top-level name in its list L2, are written `cn_<name>`, because a user name with that spelling hides the standard name that generated code uses. A `public` declaration, or a field or variant of a `public` type, with a name in L1, and a `public` top-level name in L2, are the error `swift-reserved-name`.
- **Kotlin** (`../targets/kotlin.md`, sections 3.5 and 5.4): a user name that is equal to a fixed Kotlin name of section 3.5 is written `cn_<name>`, also a field, a method, a static function and a variant. A top-level name hides the Kotlin name in its module, and a field or a member hides it in the code of its class, which holds the methods. A method or a static function named `equals`, `hashCode` or `toString` is also written `cn_<name>`, because it meets a member of `Any`. A `public` top-level declaration, a field, a method, a static function or a variant of a `public` type, and a parameter of a `public` function, with such a name are the error `kotlin-reserved-name`.

**Type parameters.** No native call writes the name of a type parameter, so a type parameter is no `public` name. A type parameter is written `cn_<name>` on a target, in every visibility, and is no error, when its name is: on Rust a name of the prelude list or a primitive type of `../targets/rust.md`, section 3.5, or `std`; on Swift a name in L1; on Kotlin a fixed Kotlin name.

**The reserved prefix.** A private name can be mangled with the reserved prefix (ID3), and so can an `export` name outside TypeScript (MOD2). The append form of STR4 has a name with the reserved prefix. A user name that starts with `cn_`, or with `Cn` or `cn` and an upper-case letter, is an error. The form `cn` and an upper-case letter covers the start functions `cnMain` and `cnTestMain` of Swift and Kotlin (MOD3, PRJ7) and the Swift name `cnMoved` (TGT4).

**The conformance build** is the one exception to these rules. It prints each case in its own name space (TEST1): a folder in TypeScript, a module in Rust, a package in Kotlin. In Swift the name space of a case is a prefix (`c0042_`) that the conformance build puts on every top-level name, also on `public` names, and on the file names.

**Why.** In Swift a variant `All` becomes `case all`; with the static `all` of a raw-value enum (SYN5) that was an "invalid redeclaration". TypeScript has no escape for a declaration (`export function delete`), and Rust cannot escape `self`, `super`, `crate` and `Self`. A file `2fa.cn`, `type.cn` or `in.cn` gave no legal name for a Rust module or a Kotlin package. No row forbade a user name that starts with the reserved prefix. A Swift module has no name space inside, so two conformance cases with the same `public` name collided (`canoa-specs/survey/design-lead-rulings.md`, issues 21, 23 and 33). The reserved prefix covered declared names only. A module file `cn_rec.cn` became a second `canoa::cn_rec` beside the declarations of PRJ7, and rustc 1.100.1 rejected the root file (E0428). A folder `cn-rt/` had the same gap with the runtime module `cn_rt` (R1-030). Field and member names: a keyword is a legal field name (SYN4). In Swift `r.self` without backticks is the value `r` itself, so every member access takes backticks. swiftc 6.4.2 with `-warnings-as-errors` rejects ``Event(`default`: true)`` ("keyword 'default' does not need to be escaped in argument list"), and `inout` without backticks is a syntax error in a label. On Node 26 `JSON.stringify({ __proto__: 1 })` gives `{}`, and `JSON.stringify({ ["__proto__"]: 1 })` gives `{"__proto__":1}`. Target names: rustc 1.100.1 reads a local with the name of a `const` or a `static` in scope as a pattern (E0005, E0308). It rejects a type, declared or imported, with the name of a module beside it (E0428, E0255); a function, a `const` or an imported function with that name compiles. An imported type `Box` hid the prelude `Box` (E0107), and a user type `i64`, `str` or `usize` hid the primitive type (E0308); the full paths `std::boxed::Box` and `std::primitive::i64` compile. A child module `ui/Box.cn` hid `Box` in the code of `ui.cn` (E0573), child modules `Fn` and `Clone` gave E0404, and a child module `std` hid the crate `std` (E0433). Full paths cannot answer a child module, because the output of `ui.cn` does not depend on the folder `ui/` (MOD6). A child module `Some`, `None`, `drop`, `core`, `str` or `i64` hid nothing. A user method `clone` took the printed copy `a.clone()` and gave another value; `Clone::clone(&a)` did not. swiftc 6.4.2 reports "invalid redeclaration" for an internal name and a private name with one spelling in two files, and a user `Task`, `String` or `Error` hides the standard name in the whole Swift module. A Kotlin package declaration hides the default imports, so a user type `List` turned every `List<...>` of its module into the user type. In a Kotlin class a member hides a fixed name: kotlinc 2.4.10 sent the printed `run { ... }` to a method `run(f: () -> Unit)` of the class, and the change inside the block was lost; a static function `maxOf(a: Long, b: Long)` took the printed `maxOf(a, b)`; a field `java` broke `java.lang.Long.signum(x)`; a method `toString()` did not compile. A type parameter hides a name in its function: `Option` (E0109), `std` (E0220) and `usize` (E0277) on Rust, `String` on Swift and `List` on Kotlin broke the printed text. Every package of a build unit is `canoa::<name>` in Rust, beside the top-level modules of the root. So a top-level module or folder with the name of a package collided with it also when only a dependency listed that package, and `my_lib.cn` collided with the package `my-lib` (E0428, rustc 1.100.1). The rule holds for every package, so a package gives one result in every build unit (R5-084).

## MOD6 — What the output of a module depends on

The output of a module depends only on these inputs:

- (a) its own text;
- (b) the **summaries** of the modules that its imports can reach through signatures;
- (c) the **facts** (MOD7) of the functions that it calls;
- (d) the build options;
- (e) for the entry module of a program on Rust, Swift and Kotlin: whether the program uses async (ASY6). The tool computes this fact from every module that the build prints and gives it only to the printer of the entry module, for the start function.

A summary is syntax only (TYP8): the declared names, types and signatures of a file, the same for every target. So one file is parsed, checked and printed alone, in parallel.

After an edit:

- a changed summary checks again the files that can reach it;
- changed facts lower again only the files that call the changed functions;
- an edit that changes neither lowers one file;
- a change of whether the program uses async prints the entry module again, and no other module.

**Why.** Three rows broke this rule and were changed. TYP13 said that the summary records which derived functions a generic function needs; that is a fact of the body (MOD7). TYP8 let a record or array literal with a call inside set the type of an export, so a summary was not syntax only. The append form of STR4 depended on the body of the callee and was not a fact; now every function that returns `string` has that form (`canoa-specs/survey/design-lead-rulings.md`, issues 4 and 39). The start function needs whether the program uses async, and no summary and no fact of the entry module holds it (R5-028).

## MOD7 — Facts

The compiler infers from bodies, and only for speed:

- the mode of each parameter (VAL5);
- whether a parameter of function type is only called (VAL7). This fact chooses the representation (borrow or cell, `impl FnMut` or `Rc<dyn Fn>`, and in Swift the type of the parameter and the isolation of ASY3) and nothing else: the class of a lambda that the error rules and TYP9 use is syntax (VAL7);
- the effects of each function (which top-level `let`s it may read and may write, VAL8; for Swift isolation also which top-level `const`s that are not native constants it reads, ASY3);
- `unknown`: it calls an `extern fn`, or a function value that is not one of its own only-called parameters; or it contains an operation on a foreign value that can run TypeScript code (FFI5a, point 11); or it passes to a callee a function value that is neither a lambda written at the call nor one of its own only-called parameters; or it calls a function that is `unknown`. A lambda written at the call adds the effects of its body to the caller. A hidden call of VAL8 is a call of its initializer or default. The same call class is used by VAL6, VAL8 and ASY3;
- `spawns` (it contains `spawn`, or it calls a function that does; ASY3);
- `recursive`: the function lies on a cycle of the call graph: a chain of calls leads from it back to it, the hidden calls of VAL8 included, and a call inside one of its lambdas counts. This fact chooses the Rust form of an only-called parameter (`impl FnMut` or `&mut dyn FnMut`) and of an `await` of a call (`Box::pin`), both in TGT3, and the Kotlin `inline fun` (TGT5), and nothing else. Its conservative value is true;
- which type parameters need the copy function (TYP13). The functions of a declared constraint follow the declaration and are not facts.

The list is closed. The append form of STR4 is not a fact: every function that returns `string` has it on Rust, Swift and Kotlin.

Each file gives local facts in the check step. One project step solves them over the strongly connected components of the call graph, callees first; the answer is the least fixpoint. The solver is written as an algorithm in `../language/values-and-ownership.md`.

**A fact never changes a type, an error or a meaning (G11).** What is unknown is conservative: a call of a function value, an `await`, an `extern fn` and an operation on a foreign value that can run TypeScript code (FFI5a, point 11) may read and write all shared state; a body with an error gives conservative facts. A body has an error when an error of steps 1 to 3 has its primary span inside its declaration: the function with its signature, the top-level binding, the default value or the `test` block. It also has an error when an expression, a pattern or a local in it has the error type of `../language/types-and-checking.md`, section 2.2, for example at a use of a name whose import has an error: such a use reports nothing in the body. A body reaches an error when it has an error, or when it calls a body that reaches an error; a hidden call of VAL8 is a call. A warning that reads facts is not given in a body that reaches an error. No warning reads the facts of a function whose body reaches an error, so W1 is not given for such a function passed as a value (VAL13). The warnings that read facts are the warning of VAL8 for a top-level initializer, W1 and W2 (VAL13). Whether a body reaches an error depends on the errors only, not on the facts mode. It is not a fact: it only removes these warnings. Inside a body, a call of one of the function's own only-called parameters, and a call that passes one to a callee, may also change all shared state (VAL8); the fact `unknown` leaves both out only because each caller adds the effects of the argument that it passes (VAL6, VAL8). The test mode `--facts=conservative` gives every fact its conservative value; every conformance case must print the same output under it (TEST1).

**Why.** Measured (`canoa-specs/survey/critique-compiler-architecture.md`, E7): 3.3 ms for 20,000 functions with 100,000 calls with the component order; a plain worklist took 48,953 ms on the large input. `spawns` is a fact because "contains `spawn`" must hold through calls: in Swift a `nonisolated` function that calls a function with a `spawn` makes a synchronous call into `@MainActor`, and swiftc rejects it. "Only called" chooses the representation only: when it also decided errors, an edit inside a callee that starts to store its callback created an error in the caller, against G11. The functions of a constraint follow the declared constraints, so the copy function is the only derived function that is a fact. The append form of STR4 depended on the body of the callee and was not in the list; a form that every function has needs no fact (`canoa-specs/survey/design-lead-rulings.md`, issues 1, 3, 4 and 39). A function that passed its own only-called parameter to a callee was `unknown`: `fn each(f: (x: int) => void) { xs.forEach(f) }` made every call of `each` a point that may change all shared state. A parameter that the body passes to a parameter that keeps it is kept itself, so the exception covers only parameters that stay only-called. `awaits` was in the list, and no rule read it: an `await` is already a point that may change all shared state (VAL8), a call of an `async` function stands under `await` or `spawn` (ASY1), and ASY3 leaves `await` out on purpose. So it is not a fact. `recursive` is a fact because rustc cannot compile an `impl FnMut` parameter of a recursive function or an unboxed `await` in a recursive `async fn` (TGT3), and TGT5 already read "not recursive" with no fact behind it (R5-060). The conservative facts of a body with an error say that it may write every top-level `let`. So a caller without an error got the warning of VAL8 or W1, and the warning went away when the error was fixed: two diagnostics for one mistake (TOOL5). A use of a name whose import has an error reports nothing in the body, so a rule by spans alone missed that body. A rule for the whole build unit would also remove the warnings of the files that the error does not reach, which the editor shows at tier 2 (`../toolchain/architecture.md`, section 12.4).

## MOD8 — Import cycles are legal

Import cycles are legal for types and functions. Nothing depends on the order of modules: no code of a module runs at import (VAL8).

- Signatures are resolved over all summaries at one time (TOOL2, step 2), and facts are solved over the components of the call graph (MOD7).
- A cycle between top-level initializers is found at run time by the state "running" (VAL8).
- A cycle of type aliases is an error.
- A cycle of types held by value is legal: step 2 marks as indirect every field that lies on such a cycle, also across modules, and the mark does not depend on the order of files (VAL10).

In TypeScript no top-level expression of a generated module names an import, so a cycle of generated modules cannot read a name before its module ran. Two forms follow from these rules: the generated module of `main.cn` has no top-level call (MOD3), and the check lines of the host-form `extern fn`s of a module stand inside one function that is never called (FFI2).

**Why.** Two forms of generated TypeScript broke these rules and were changed. The check line of a host-form `extern fn` (`deviceName satisfies () => string;`) was a top-level expression that names an import. `host.ts` often imports Canoa modules (FFI8), so the cycle is the usual case, and a host function written as `export const f = () => ...` then failed with "cannot access before initialization". The start call at the end of the entry module ran `main` when the module was first loaded (`canoa-specs/survey/design-lead-rulings.md`, issues 10 and 32).
