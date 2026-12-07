# TGT. Targets

C-n, A1 to A6, "issue n" and R1-n to R4-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`; the R keys are in Part 6).

The target chapters (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`) hold the mapping of every construct, the names, the files, the runtime and the settings of each target. The chapter `../toolchain/ir.md` holds the IR, the intrinsics, the capability table and `legalize`.

## TGT1 — Generated code never relies on the project's settings

Generated code is written to be correct under the strictest settings of each ecosystem, and a test proves it (TEST3).

Speed flags are the one place where the project's settings matter; the templates set them (TGT6).

## TGT2 — TypeScript

Erasable syntax only (no `enum`, `namespace`, parameter properties), ES2025, `import type`, `.ts` import extensions (configurable), explicit types on every export, strict under the settings of TEST3.

**Runtimes.** The floors are Node 24 and Bun 1.4. Deno and browsers are supported when they run ES2025.

**Records** are object literals with a fixed field order and a fixed set of keys: every literal and every copy writes every field, an absent optional field as `undefined`. An optional field is `name: T | undefined` inside the project and `name?: T | undefined` on a `public` type. So a record type has one object shape (reads are 2.3 to 3.0 times faster than with absent keys).

**Other types.** Arrays, `Map` and `Set` are native. A tuple `[A, B]` is `readonly [A, B]`. An enum with payloads is a discriminated union on `kind`; a fieldless enum is a string-literal union; methods are exported functions `Type_method`.

**`null`:**

1. A Canoa `null` is `undefined`.
2. A value of optional type that enters from foreign code (also the result of an inline `extern`) or from `JSON.parse` is normalized at the border (`x ?? undefined`). So inside Canoa values `null` never occurs: generated tests are `=== undefined`, and derived equality uses `===`. A test of absence directly on a foreign value (FFI5a) is printed `== null`, and the literal `null` in a foreign argument position is printed as `null`. `x!` on a foreign value is printed `(x ?? cn_trapNull())`, so it traps on `null` and on `undefined`; inside an optional chain it tests only its own part (FFI5a). These three forms for foreign values (`== null`, the literal `null` and `x!`) are in 0.1, with FFI5a.
3. The field rule above.
4. A parameter whose type is optional or is a type parameter never uses the native default: the default is passed at the call (`legalize`, TGT7).
5. `xs[i]` on an array whose element type is optional or is a type parameter tests the index against the length (ERR4).
6. An array whose element type is optional or is a type parameter is never sorted by the native `sort`.
7. A template hole and `string(x)` print `null`; `json.encode` writes `null` for a `null` at the top and inside an array.
8. `Map<K, V?>.get` gives one `null` for an absent key and for a stored `null` (TYP4).

**Checks** (overflow, index, conversion) are printed inline at the operation, never through a shared helper function: a helper call is 3.0 to 7.9 times slower, and a shared `at(xs, i)` helper made code that never calls it 2.2 to 3.15 times slower (number lab, `canoa/labs/number-tower/README.md`). The spelling of each check is fixed by NUM1 and ERR4.

**Extern code** (FFI2). The check lines of a module stand inside one function that is never called: `export function cn_check(): void { deviceName satisfies () => string }` (FFI2). So no top-level expression names an import (MOD8, VAL8).

**Imports.** With files on disk a generated file imports another generated file by its file name (`./util.cn.ts`); in Vite the import keeps the id `./util.cn` (TOOL10, FFI8). The Bun loader `canoa/bun` (PRJ2) serves its generated files from memory too, so its imports and re-exports use the id `./util.cn`, as under Vite. Each imported name is a value name or a type-only name. A foreign name has the kind of FFI4. Any other name is type-only when the file writes it only in types. Otherwise it is a value name. The value names of one import stand in one `import` declaration, and its type-only names stand in one `import type` declaration. No name has the mark `type` inside braces. The text of an inline `extern` is one expression, and the emitter writes `return (text)`. When the result needs the entry conversion, it writes `const cn_v = (text); return <conversion of cn_v>;`, with `await (text)` in an `extern async fn` (FFI2).

**Runtime:** no `instanceof` on its own classes and no `#private` field (two copies of a module must work together); a trap is an `Error` marked with `Symbol.for("canoa.trap")`. This marked `Error` is the `CnTrap` exception of ERR3, point 7, and the runtime exports `cn_isTrap(e)` to test it. Copy functions for records, and for enums and tuples with changeable parts (VAL3); the hidden function parameters of generic code (TYP13). A JavaScript flavour (types replaced by spaces) serves Vite with the same source map.

**Why.** `null` rules 5 and 6: in a generic function the element type is `T`, and `T` can be `int?`. With `xs[i] ?? cn_indexTrap()` a stored `null` trapped as `index out of range`, and `sort(cmp)` on a `T[]` had the same gap (issue 20). `null` rule 4: TypeScript runs a native default for `undefined`, also when the caller passes it. Canoa runs a default only when the argument is left out (SYN11, VAL12), and a type parameter can be bound to an optional type (TYP4). With `fn keep<U>(u: U = trap("no value")): U`, `keep<int?>(null)` trapped on TypeScript (Node 26.14.0, Bun 1.4.5) and gave `null` on Kotlin 2.4.10, Swift 6.4.2 and Rust 1.100.1 (R4-001). The rules for foreign values are in 0.1 because foreign values are in 0.1 (FFI5a, A2). Extern code: a check line at the top level of a module is an expression that names an import. MOD8 and VAL8 forbid that, so that import cycles are safe, and `host.ts` often imports Canoa modules (FFI8). A body `Date.now()` returns nothing in TypeScript, so the inline text is printed after `return` (issue 32). Runtimes: Node 20.20.2 lacks `RegExp.escape`, `Promise.try`, `Float16Array`, the set methods and the iterator helpers of ES2025; Node 24.19 and Bun 1.4.5 have them all (measured). The floors fix the Unicode version of G10, point 4 (R1-046). Imports: with no value name beside it, `import { type X }` loaded its module on Node and not on Bun, and the JavaScript flavour blanks only whole declarations (FFI4).

## TGT3 — Rust [0.1] and [next]

Edition 2024, `rust-version = "1.98"`, stable features, `unsafe` forbidden in generated code. 64-bit platforms only, as on Swift (TGT4). The runtime holds `const _: () = assert!(usize::BITS == 64);`, so a build for a 32-bit target fails at compile time.

**Types.** `String` / `&str`, `Vec<T>` / `&[T]`, `struct`, `enum`, `Option`, `Result`, `i64`, `f64`. A tuple `[A, B]` is `(A, B)`. Data that holds no function value is `Send`.

**Parameters and views.** Parameters are `&T`, `&mut T` or `T` from the modes (VAL5); a parameter of a `public` function is never `T`. A view is `&T`, `Option<&T>`, `&[T]` or `&str`.

**Lambdas.** A parameter that takes a lambda that borrows its captures (VAL7: a direct lambda, or a lambda value written as the argument of a parameter that the facts show is only called, outside a `spawn`) is `impl FnMut`. The type is written on the parameter of the callee, which cannot depend on the lambda of a caller, and `impl FnMut` accepts a lambda that changes a capture and one that does not. A function value is `Rc<dyn Fn>` (3.21 times a direct call). At an `impl FnMut` parameter, a function value is passed as `&*f`, also when it is a temporary, and an own `impl FnMut` parameter is passed on as `&mut f`. rustc rejects an `Rc<dyn Fn>` there (E0277). A reference to an `Fn` and a mutable reference to an `FnMut` are `FnMut` (VAL7). rustc lends `&mut f` to one part of a call at a time (E0499). So a call in which one part holds the parameter and another part names it keeps the parameter (VAL5).

**Other forms.** Templates are `push_str` into one buffer (STR4). A trap is an unwinding panic (ERR3). The text of an inline `extern` is printed as the body `{ text }`, inside the entry conversion when the result needs one: `{ cn_rt::int_in({ text }) }` (FFI2).

**Module state** (decided, C-8): a top-level `let` or a lazy `const` is a `thread_local!` that holds a leaked `&'static RefCell<T>` (or `Cell<T>` for a `Copy` type), so that a view can live in a function body. Every read of a cell ends before a write of the same cell starts, and no borrow is held across a call that may reach the cell or across an `await`. A generated `struct CnState` passed as hidden parameters, with no `thread_local!`, is **[next]**, behind the module-state workload of TEST4 (1.48 times faster on a state read: `canoa-specs/survey/critique-performance.md`, E17).

**Derived functions** (decided, C-13): copy, equality, order, text and JSON of a type are emitted with the type, in the module that declares it, used or not, so that the output of a module does not depend on its users (MOD6); JSON codecs are the exception of TOOL2. M2 measures the cost of this rule (ROAD). A derived hash comes with record keys **[next]** (TYP5).

- A native derive is used only where its meaning is Canoa's (TGT7): `Clone` for every type (the native type of an `extern type` is `Clone`, TYP12); `PartialEq` for every `Equatable` type of TYP7 (the derived `==` is IEEE on floats and by scalars on strings, as VAL10 and STR5 ask), so not for a record with a function field; `Eq` and `Hash` only for an enum without payload.
- Order (`compare`), text and JSON are always generated functions.
- A generic function has `T: Clone` on each type parameter that the facts say it copies (MOD7). A `public` generic function, an `extern fn` and a generic function used as a value always have `T: Clone` on every type parameter (TYP13).

**Attributes and names.** The generated root module carries the outer attributes `#[allow(dead_code, unused_variables, unused_assignments, non_snake_case, non_camel_case_types, non_upper_case_globals)]` and `#[forbid(unsafe_code)]`. `dead_code` and `unused_variables` are off for private items and locals that nothing uses. `unused_assignments` is off for a first value that no path reads (`let x = 0`, then `x = f()`). Canoa accepts that value, because the dead-change error of VAL9 covers only changes, and Swift, Kotlin and TypeScript give no warning for it. The three naming lints are off because most generated names keep their Canoa spelling: MOD5 converts only `public` names, a type and an enum variant keep their name, and PRJ7 names inline record types `CnRec_x_y`. A module whose output holds a `native_if` (FFI4) also carries `#[allow(unused_mut, unused_imports)]` on its `mod`, because the branch that the native build drops can be the only user of an import or of a `mut`. `unused_assignments` is off at the root, so a value that only the dropped branch reads gives no warning either. Every other lint stays on, so `-D warnings` still checks the decisions about local variables (TEST7, point 2). The generated tree has one root file that declares the root item itself (`#[allow(...)] #[forbid(unsafe_code)] pub mod canoa { ... }`), with the module tree inside it: every module is an inline `mod` of that file, so no `mod x;` line has to find a file from inside `include!`. `src/lib.rs` of the template includes that file with `include!`, from `$OUT_DIR/canoa/` or from the `out` folder on disk, so the same file works in both forms of PRJ2.

**Map and Set** are the ordered types of the runtime (`CnMap`, `CnSet`):

- entries (hash, key, value) in insertion order in one `Vec`;
- one open-addressing table of `u32` positions;
- each key stored one time;
- the hasher is `std::hash::RandomState`, never a hand-written one;
- a removed entry is a hole, and the map is packed when half of its entries are holes;
- `get` and `has` take the key by reference (`&str` for a `String` key);
- `set` clones the key only when it is new;
- `m.set(k, f(m.get(k) ?? d))` with the same key expression is one lookup (1.25 times a hand-written `HashMap` loop; iteration is 7 times faster).

**Why.** Lambdas: the class of a lambda is syntax, and the inferred fact "only called" chooses the representation and nothing else (issue 1). `impl Fn` of draft 2 was rejected by rustc for a lambda that changes a capture (E0594), and the callee cannot know the lambdas of its callers (the ownership lab, `canoa/labs/ownership-model/README.md`, rule R7 and case C05b). `T: Clone`: when it followed the body, a body edit changed the native signature of a `public` generic function, and MOD2 says that no body can change a `public` signature (issue 4, C-2). `Eq` and `Hash`: only simple types are keys in 0.1, and portable code has no `hash()` (TYP5); so Rust gets the native `Eq` and `Hash` derives only for an enum without payload (issue 14). Attributes: there is no generated crate. The tree is included into the user's crate (PRJ1), and an included file cannot hold an inner attribute such as `#![allow(...)]` (issue 33). Lints: under `-D warnings`, rustc 1.100.1 rejected `CnRec_x_y` (`non_camel_case_types`), a `const` with its Canoa name (`non_upper_case_globals`), and a module whose dropped `native_if` branch was the only user of an import, a `mut` or an assigned value (R1-027). `unused_assignments`: under `-D warnings`, rustc 1.100.1 rejected `let mut x = 0; x = f();` ("value assigned to `x` is never read"), and swiftc 6.4.2, Kotlin 2.4.10 and `tsc` 7.0.2 accepted the same code under TEST3 (R2-048). 64 bits: `xs[i as usize]` traps for every index outside the array only when `usize` has 64 bits (ERR4); on a 32-bit target `4294967296 as usize` is 0. With the assert, a build for `wasm32-unknown-unknown` failed at compile time (rustc 1.100.1; R1-052).

## TGT4 — Swift

Swift 6 language mode, floor 6.2. 64-bit platforms only. The runtime holds `#if _pointerBitWidth(_32)` with `#error("Canoa output needs a 64-bit Int")`, so a build for a 32-bit platform fails at compile time, as on Rust (TGT3). Isolation is written on every declaration (ASY3), and the output compiles with and without `-default-isolation MainActor` (TEST3).

**Apple systems.** The standard library of Swift is part of the system, so the floors there are macOS 15, iOS 18, tvOS 18 and visionOS 2. watchOS is not supported: a watchOS build holds `arm64_32` code, where `Int` has 32 bits.

**Types.** `struct`, `enum` (`indirect` when it holds itself), `Int`, `Double`, `String`, `[T]`, `inout`, no warnings. A tuple `[A, B]` is the runtime struct `CnTuple2<A, B>` (up to a fixed size). The runtime has `CnTuple2` to `CnTuple6`; a tuple type with more than six elements is an error on every target, and the fix declares a record. A `void` type argument is the runtime struct `CnVoid` with the runtime conformances, as `CnTuple2` replaces a tuple. The ordered map and set of the runtime have the layout of TGT3, with one lookup for a read-then-write, and are `Sendable` and `Equatable` under conditions. `Result` is an enum of the runtime (FFI9).

**Module state** is `@MainActor var`; copy in, copy out (VAL6) removes every overlapping access, so no exclusivity failure can happen. The run-time exclusivity check of Swift stays on (decided, C-18): it costs 14.25 ns against 0.84 ns for each access with `@exclusivity(unchecked)`, and it is the only check of the pass on Swift.

**Runtime.** The runtime is compiled into the module of the generated code, so that its generic code is specialized without a flag of the project.

**Written types and equality.** Every binding, closure parameter and literal that Swift would have to infer through an operator or a closure has a written type. A function parameter is `@escaping` only when the facts say that it is kept. A `public` function, an `extern fn` and a function value always take a parameter of function type as kept (VAL7, C-2), so there its type is `@escaping @MainActor (A) -> R` (FFI9, ASY3). Equality of a record or an enum that holds a string or a float is written by the emitter; it is never synthesized for such a type (STR5, VAL10). Another type may use the synthesized `Equatable`, because its meaning is Canoa's (TGT7).

**Print forms of ownership:**

- `consuming` for an owned parameter;
- `switch consume x` with `var` bindings for a `match` that takes its subject over;
- a loop in place for a consuming `map` with the same element type;
- "bind, empty the place, change, store back" for a payload change in place (TYP3);
- the plain expression for alias, copy, view and snapshot;
- no text for cells and copy parameters.

**The hidden case.** For an enum whose payload changes in place, the Swift emitter adds one hidden case with no payload (`cnMoved`). No Canoa code sees it, and it is left out of `match`, text and JSON. For a `public` enum the hidden case is not added and the change copies; the copy has the reason "Swift payload" in VAL9.

- The declaring module decides alone, so its output does not depend on its users (MOD6): it adds the hidden case to every enum that is not `public`, that has a payload, and whose variants all have payloads. An enum that is not `public` and has a variant with no payload empties the place with its first variant with no payload, in declaration order, and needs no hidden case.
- A Swift `switch` must be exhaustive, so a generated `switch` and a generated `==` have one arm for `cnMoved` that calls a runtime function that never returns.

**Other forms.** A byte writer over raw memory for templates (interpolation is 11 times slower; a writer over `[UInt8]` 2.2 times); an own `replaceAll`. A `public` type has a written `init`. Swift does not narrow, so every use after a test prints the unwrapped binding or `x!`. The text of an inline `extern` is printed as the body `{ text }`, inside the entry conversion when the result needs one: `{ cnIntIn(text) }` (FFI2). Traps: ERR2, ERR3.

**Why.** Tuples: a Swift tuple cannot conform to a protocol, and TYP13 compiles constraints with a protocol of the runtime. So with a Swift tuple, a tuple as a constrained type argument, or `==` on an array of tuples, did not compile (issue 18). `void`: Swift `Void` is a tuple, so it cannot conform to a protocol either. swiftc 6.4.2 rejected `extension Void: CnJson` and `==` on a `Result<Void, String>` with a conditional `Equatable` (R4-002, lead decision L11). The hidden case: "empty the place" needs a cheap value of the enum type. An enum whose variants all have payloads has none, and `consume` does not work on a field of a struct. Then the payload was copied at every change, and the 0.05 µs of the ownership lab (`canoa/labs/ownership-model/README.md`) became the 67 µs of draft 1; the budget 1.1 of the state machine (TEST4) needs the change without a copy (issue 24). Equality only: the derived functions have no hash in 0.1 (TYP5, issue 14). The Apple floors: the system decides the Unicode tables of G10, point 4. macOS 15, iOS 18, tvOS 18 and visionOS 2 ship the standard library of Swift 6, with tables of Unicode 15.0 or newer. watchOS: `_pointerBitWidth(_32)` is true for `arm64_32-apple-watchos11.0` (swiftc 6.4.2), so its `Int` cannot hold an `int` (NUM1) (R1-046). 64 bits: on a 32-bit platform Swift `Int` has 32 bits, and an `int` (NUM1) does not fit in 32 bits. swiftc 6.4.2 stopped at the `#error` for `arm64_32-apple-watchos11.0` and `armv7-unknown-linux-gnueabihf`, and a 64-bit build is unchanged (R1-052).

## TGT5 — Kotlin

The Kotlin 2.2 language subset (what a new Android project compiles), JVM and Android. The runtime floors are JDK 21 on the JVM and Android API 34.

**Types.** Classes with `var` fields and generated `equals`, `hashCode`, copy (never a `data class` for a type that can hold a `Double`, VAL10); `sealed interface` for enums with payloads and `enum class` for fieldless ones; `Long`, `Double`, `String`. `hashCode` is a native member that the JVM contract of `equals` needs, for native code; it is not a derived function of TOOL2, and no Canoa code calls it. A tuple `[A, B]` is a class of the runtime, `CnTuple2<A, B>`, with the names and the size limit of TGT4. `Map` and `Set` are `LinkedHashMap` and `LinkedHashSet`.

**Lists.** A `T[]` is a `MutableList<T>` (`ArrayList`) when `T` is an object type. For `int`, `float`, `bool`, `char` and the fixed-width numbers it is a final list class of the runtime over a primitive array (`CnLongList` over `LongArray`, `CnDoubleList`, `CnByteList`, and so on); each implements `MutableList<T>`, for foreign and generic code (a boxed list costs 24 to 28 bytes for each element, and a sum is 2.6 to 6.7 times slower). A `char[]` takes the list class of its Kotlin type `Int` (`CnIntList` over `IntArray`, as `i32[]` does), with `CnIntList.of` at the conversions.

- The primitive list class is the type of a place whose Canoa type has no type parameter in it.
- A list that comes from generic code, from a field of a generic type or from native code has the type `MutableList<T>`. It is converted with the `of` function of the list class, for example `CnLongList.of(list)` (no copy when it already is one), where it is stored into such a place (FFI9, rule 3).
- Generic code builds its lists with a hidden list factory of the type argument (TYP13).
- The primitive list is a speed form: the plain form `MutableList<T>` (`MutableList<Int>` for a `char[]`) lands first (ROAD, rule 4).

**Indexes.** The counter of a range over a length is an `Int`; an `int` used as an index is range-checked one time on the `Long` value and then converted (ERR4).

**Functions and other forms.** A function whose function-typed parameter is only called is an `inline fun` when it is not recursive, not `public`, and passes no such parameter to a function that is not an `inline fun` (a prelude function counts by its Kotlin form). Each such parameter of an `inline fun` is `crossinline`, so a lambda that is not inlined can call it. A Canoa lambda never returns from the function around it, so `crossinline` changes no result. `inline` exists only for speed; its plain form is a plain function, and it lands first (ROAD, rule 4). `suspend` with kotlinx.coroutines only when the program uses async. Templates are chained `StringBuilder.append` (never `+=`: 64 to 271 times slower). `&` parameters: the store-back types and the generated holder of VAL6. The text of an inline `extern` is printed as the expression body `= text`, inside the entry conversion when the result needs one: `= cnIntIn(text)` (FFI2).

**Warnings.** A file-level `@Suppress` list, so that the project can use `-Werror`. A dropped value goes through `discard(...)`.

**Why.** Lists: generic code is erased. `fn one<T>(x: T): T[]` builds an `ArrayList`, and `const xs: int[] = one(1)` then held an `ArrayList<Long>` where a `CnLongList` was expected. The same happened for a field `items: T[]` of `Box<int>`, and for a `List<Long>` that hand-written Kotlin passes to a `public` function (issue 8). The floors: JDK 21 and Android API 34 have the tables of Unicode 15.0, the oldest version of all floors (G10, point 4). A lower Android floor makes that version older; O14 asks the owner (R1-046). Inline parameters: an only-called parameter can be passed on to a recursive function, or called in a lambda that a recursive function gets. kotlinc rejected both with a plain inline parameter: "illegal usage of inline parameter ... Add 'noinline' modifier" and "cannot inline ... here: it might contain non-local returns. Add 'crossinline' modifier". A `crossinline` parameter compiled and ran when it was called directly, called in such a lambda, and passed to an `inline fun`.

## TGT6 — Runtime libraries hold what a target lacks [0.1] and [later]

The content of each runtime is listed in the target chapter (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`). The compiler holds the runtime source of each target and writes it with the generated code, so a build needs no package from a registry.

**A build unit has exactly one runtime copy:** one Rust module `cn_rt`, one Swift file, one Kotlin file, one TypeScript module. With no output folder the Vite plugin serves it as `virtual:canoa/runtime`. Two output roots in one crate, Swift module or Gradle module are a configuration error (two copies failed to compile on three targets).

**In a `public` signature** `Map` and `Set` are the runtime types `CnMap` and `CnSet` on Swift and Rust; they are `public` there and convert to and from the native dictionary with one call.

**Native dependencies.** Parts that need a native dependency (tokio, hyper, kotlinx.coroutines) are separate and are written only when the program uses them; when the manifest does not list the dependency, `canoa check` reports the exact line to add. The compiler never edits a manifest (G7).

**Release flags.** Every project template sets the release flags that the benchmarks use (`-O` with whole-module optimization in Swift; `opt-level = 3`, `lto = "fat"`, `codegen-units = 1` in Rust; R8 on Android), and the benchmark report names them.

A published runtime package is **[later]**.

**Why.** Draft 2 closed the list of the runtime parts ("and nothing else"), and other rows add parts to it: `Result`, `Error`, `TextWriter`, the string helpers and comparisons, the number parsers, `html.escape`, the HTTP types. So the list lives in the target chapters (issue 39).

## TGT7 — The emitters are printers

One typed IR holds a small core with a fixed order of evaluation (VAL12). High-level forms stay in it (`match`, ranges, labels, templates, default parameters, `try`, combinator chains, `native_if` of FFI4).

**`legalize`.** Between the ownership pass and each printer, one function `legalize(ir, row)` rewrites exactly the forms that the row of the target in the **capability table** (below, and the whole table in `../toolchain/ir.md`, section 11.1) cannot print, with temporaries that are numbered per function. The table is data in `canoa_lower`. A test asserts that the IR after `legalize` has no form outside the row.

**Printers.** A printer has no rewriting code and cannot fail: it derives no type, no ownership, no order, no check and no name. Lowering and `legalize` decide which made names exist (temporaries, labels, and the functions, parameters and types that the compiler adds), and they number the names that carry a number (TOOL12). The name table of each target chapter spells them (MOD5). A name that a printed form adds in its own scope, such as the parameter of a closure that the form writes, is fixed by the chapter of the form and starts with the reserved prefix (ID3), so it never meets a user name. An emitter crate depends on `canoa_base` and `canoa_ir` only.

**Marks.** The IR carries every mark that a printer needs:

- move, alias or copy at each store with the reason (VAL9);
- `consumed` and `frozen`;
- cells;
- views;
- the chain nodes of STD1;
- the check bits and counter types of NUM1;
- the append positions of STR4;
- the indirect fields of VAL10;
- the Swift isolation of ASY3;
- the Canoa and foreign names that each file imports, and in TypeScript the kind of each (TGT2, FFI4).

Capability table (TGT7). `legalize` rewrites a form for a target whose cell says "no". This table holds the rows that the decisions fix. `../toolchain/ir.md`, section 11.1, holds the whole table, with the rows of other forms that a printer cannot print in the order or the form of the IR.

| Form | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `match` as a value | no | anywhere | only as the whole value of `return`, a binding or `=`, and only when every arm is an expression arm (SYN6) | anywhere |
| `return`, `break`, `continue` inside an expression | no | yes | no | yes |
| nested patterns | no | yes | yes | no |
| the place is evaluated before the value in `a[i] = v` and `a[i] op= v` | yes | no | yes | yes |
| the checks of the place run after the value in `a[i] = v` | no | yes | no | no |
| the old value is read before the value in `place op= v` | yes | no | no | yes |
| the index or key of an `&` argument or of a `&self` receiver is checked when the access starts, after the later arguments | no | no | yes | no |
| literal fields evaluated in the order written | no (fixed key order, TGT2) | yes | no | yes |
| a native pass of an error for `try` | no | yes (`?`) | no | no |
| `&` on a number, a string, an enum, an optional, a tuple | no | yes | yes | no |
| a default parameter | yes; no for a parameter of optional type or of a type parameter (`null` rule 4 of TGT2) | no | yes | yes |
| a string literal as a pattern | yes | yes | no (STR5) | yes |
| `native_if(cond, a, b)`: a system condition or `debug` (FFI4) | not in the IR (lowering takes one configuration) | yes | yes | not in the IR (lowering takes one configuration) |
| copy | generated function | `.clone()` | implicit | generated function |
| native derives with the meaning of Canoa | none | `Clone`; `PartialEq` for an `Equatable` type (TYP7); `Eq`, `Hash` only for an enum without payload | `Equatable` only for a type with no string and no float inside; `Hashable` only for an enum without payload | none |

For a default parameter, `legalize` passes the default at the call. For a string literal as a pattern, it rewrites the pattern to a chain of runtime comparisons. For a row of evaluation order, it puts parts of the statement into temporaries in the order of VAL12: the index and key values of the place, then the old value of `op=`, then the value or the later arguments. A part stays where it is only when that changes no value and no order of effects and traps. `../toolchain/ir.md`, section 9, gives the algorithm.

**Why.** `native_if`: a printer cannot write `#if os(iOS)` from an IR that holds one configuration, and one package serves several systems on Swift and Rust (SYN13, issue 5). A default parameter: Rust has none. A string literal as a pattern: Swift matches it in `switch` with `~=`, which is `==` by canonical equivalence, and STR5 forbids that (issue 22). The derives: only simple types are keys in 0.1 (TYP5, issue 14). The rows of evaluation order follow VAL12. Swift 6.4.2 and rustc 1.100.1 read the old value of `op=` after the right side (11 where VAL12 gives 2). TypeScript, Swift and Kotlin check the place of `a[i] = v` before `v`. TypeScript, Rust and Kotlin check the index of an `&` argument at the argument. A plain local in the place also moves when a later part changes it: for `xs[i] = f(&i)`, rustc 1.100.1 stored into `xs[1]`, where VAL12 gives `xs[0]`. A spread has no row, because lowering writes it as reads of its fields on every target (R1-097). A `match` value on Swift: swiftc 6.4.2 rejects an arm of a `switch` expression that leaves with `return` or `break` ("cannot use 'return' to transfer control out of 'switch' expression"), an arm that is a block ("non-expression branch of 'switch' expression may only end with a 'throw' or 'fallthrough'"), and a `switch` inside a larger expression or after `+=` ("'switch' may only be used as expression in return, throw, or as the source of an assignment"). An arm that calls a function of type `never` is an expression arm, and Swift accepts it (R2-040). Names: a printer that numbers its own temporaries or functions repeats one rule in four printers, and then the IR, its validator and its text form miss names that the output holds. A name that a printed form added without the prefix met user names: the `v` of the optional text form shadowed a builder named `v` on Rust and Swift, the implicit `it` of a Kotlin `.also` form shadowed a lambda parameter named `it`, and the type parameter `V` of a TypeScript conversion function shadowed a user type `V` (ruling R2-042).
