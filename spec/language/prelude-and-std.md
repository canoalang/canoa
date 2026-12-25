# The prelude and the standard library

This chapter is the normative text for every name of the prelude and of the `std` modules of Canoa 0.1. It gives each name its signature, its meaning, its traps, its cost and its ownership summary, the table of TypeScript names (STD1), the JSON wire format (STD3), and the declaration files that the compiler embeds (TOOL3).

The exact rules of the text functions (what `split`, `trim` or `padStart` return for each input) are in `numbers-and-text.md`. This chapter gives their signatures and their summaries only. The rules of traps, tasks and the end of a program are in `execution.md`. The rules of types and capabilities are in `types-and-checking.md`. The ownership pass that reads the summaries of this chapter is in `values-and-ownership.md`. The list of intrinsics in the IR is in `../toolchain/ir.md`.

## Contents

1. [Terms](#1-terms)
2. [How the prelude and `std` are declared](#2-how-the-prelude-and-std-are-declared)
3. [Global functions](#3-global-functions)
4. [Numbers and `Math`](#4-numbers-and-math)
5. [`char`](#5-char)
6. [`string`](#6-string)
7. [`Bytes`](#7-bytes)
8. [Arrays: `T[]` and `Array`](#8-arrays-t-and-array)
9. [`Map`](#9-map)
10. [`Set`](#10-set)
11. [Tuples, ranges and optionals](#11-tuples-ranges-and-optionals)
12. [`Result` and `Error`](#12-result-and-error)
13. [`Task`](#13-task)
14. [`TextWriter`](#14-textwriter)
15. [The table of TypeScript names](#15-the-table-of-typescript-names)
16. [The `std` modules of 0.1](#16-the-std-modules-of-01)
17. [`std:json`](#17-stdjson)
18. [`std:time`, `std:env`, `std:process`, `std:html`](#18-stdtime-stdenv-stdprocess-stdhtml)
19. [`std:http`](#19-stdhttp)
20. [What comes later](#20-what-comes-later)
21. [Index of the chapter decisions](#21-index-of-the-chapter-decisions)
- [Appendix A. The prelude declaration files](#appendix-a-the-prelude-declaration-files)
- [Appendix B. The `std` declaration files](#appendix-b-the-std-declaration-files)

## 1. Terms

**Prelude.** The set of names that every module sees with no import (STD1): global functions, types, the methods of the built-in types, and the name spaces `Math` and `Array`.

**`std` module.** A module of the standard library. A program imports it only as a name space, with the specifier `std:<name>`: `import * as json from "std:json"`. A named import and a re-export from a `std` module are errors (MOD1). Section 16 lists the modules of 0.1.

**Declaration file.** A file of Canoa text that declares prelude or `std` names. The compiler embeds the declaration files in the crate `canoa_check` (TOOL3). Appendix A and Appendix B hold their complete text.

**Intrinsic.** A prelude or `std` function, constant or type whose meaning this chapter fixes and that each emitter maps to native code (STD2). An intrinsic has no body in its declaration file.

**Key.** The stable name of an intrinsic, written in its declaration as `@intrinsic("key")`, for example `array.push`, `string.split`, `math.floor`. The `enum Intrinsic` of `canoa_ir` is made from the keys (STD2). Section 2.3 gives the form of a key.

**Receiver.** The value before the dot of a method call: `xs` in `xs.push(1)`.

**View, store, owned, consuming.** These are the words of VAL4 and VAL5, defined in `values-and-ownership.md`. In this chapter:

- a result that is a **view** names a place of the receiver (VAL4); reading it never copies;
- a result that is a **new value** is owned by the caller (VAL5);
- a parameter that is **stored** keeps its argument: the argument is moved when it is dead after the store and copied otherwise (VAL4);
- a function with a **consuming form** builds its result from the elements of its receiver; when the receiver is a temporary or is dead after the node of the receiver, the elements move into the result, and a callback gets each element as an owner (VAL4, C-9). The node of the receiver comes before the arguments. The call uses every place that a lambda argument uses, so a lambda argument that uses the receiver keeps it live: `xs.map((x) => x + xs.length)` is not consuming (`values-and-ownership.md`, section 7.7). For `TextWriter.toString` the consuming form moves the buffer into the result (STR4), and for `string.bytes` and `http.Headers(entries)` it moves the text and the list `entries`.

**Only called.** A parameter of function type that the declaration file marks with `@called`. The function calls the argument and never stores it. A lambda that is written as the argument of such a parameter is a **direct lambda** (VAL7). Every other lambda is a lambda value. This mark is declared, not inferred (G11).

**Cost class.** The cost of one call, in the notation below. The cost is a bound for every target; a target may be faster.

| Notation | Meaning |
| --- | --- |
| `O(1)` | constant |
| `O(1)*` | constant, amortized over a sequence of calls on one value |
| `O(n)` | linear in `n`, the length of the receiver: elements of a collection, entries of a map or set, the size of a text in native code units |
| `O(m)` | linear in `m`, the total size of the arguments |
| `O(t)` | linear in `t`, the size of the text that the call writes or reads |
| `O(p)` | linear in the distance from the start of a text to a position, at most `O(n)` |
| `O(n log n)` | a comparison sort |
| `+ f` | the callback is called at most once for each element, in the order of section 8.2, rule 5, and its cost adds |

**Listed difference.** A name whose state in the table of TypeScript names (section 15) is "same name, listed difference" (STD1, G3). Such a name gives a result that differs from TypeScript only on the inputs that the table prints.

**Stage marks.** This chapter is about 0.1. A name marked **[next]** comes in the first releases after 0.1; **[later]** comes after them; **[no]** never comes (ROAD). Only a decision gives a stage: a name that this chapter leaves out and that no decision stages is marked "not in 0.1", with no stage.

## 2. How the prelude and `std` are declared

### 2.1 The declaration files

The prelude and every `std` module of 0.1 are declared in Canoa text (TOOL3). The text lives in the crate `canoa_check` under `crates/canoa_check/prelude/`, in these files (CD-prelude-1):

| File | Declares |
| --- | --- |
| `prelude/core.canoa` | `print`, `assert`, `assertEqual`, `trap`, `compare`, `Error`, `Result`, `Task`, `TextWriter`, `Bytes`, `Range` |
| `prelude/numbers.canoa` | `int`, `float`, the fixed-width types, `Math` |
| `prelude/text.canoa` | `char`, `string` |
| `prelude/collections.canoa` | `T[]` and `Array`, `Map`, `Set` |
| `std/json.canoa` | `std:json` |
| `std/time.canoa` | `std:time` |
| `std/env.canoa` | `std:env` |
| `std/process.canoa` | `std:process` |
| `std/html.canoa` | `std:html` |
| `std/http.canoa` | `std:http` |

The build of `canoa_check` embeds each file as a string (`include_str!`). The checker parses and checks the files with the same parser and checker as user code, in the prelude dialect of section 2.2. `Workspace::new` parses them one time for each workspace (`../toolchain/architecture.md`); a process has one workspace, except the test runners. A declaration file has no `test` block and no function body.

**One identity.** Each `std` module has one module identity for the whole build: `std:json` names the same module in every file and in every package of a build. A type of a `std` module (`json.JsonError`, `http.Request`) is one type everywhere. No copy of a declaration file is written next to a user file. (This is the POC defect "`std` as virtual files" that TOOL13 rejects.)

**Derived functions.** A type that a declaration file declares has no module in the generated code (TGT6). The runtime of each target declares it, or the target uses a native type for it. The runtime holds every derived function that TYP7 and VAL3 give the type, the JSON writer and reader included. This holds for `Result`, the opaque types, and the records and enums of `std:json` and `std:http`. No generated module holds a derived item of such a type (`../toolchain/ir.md`, section 8.1, rule 4). The one exception is a `Result` whose type arguments hold `i64` or `Bytes` on Rust, or `Bytes` on Swift, at a generic place: there each module that encodes or decodes it has its own JSON items (TYP7). Arrays, `Map` and `Set` are structural: each file that needs one of their derived functions has its own item.

**Diagnostics.** A diagnostic inside a declaration file is the internal error CN0003 `internal-declaration-file` of the compiler (`../toolchain/architecture.md`). The test suite of `canoa_check` checks every declaration file with no diagnostic.

### 2.2 The prelude dialect

The declaration files use the syntax of SYN-syntax.md with eight additions. Each addition is legal only in a declaration file (SYN12). Step 1 (`lower_hir`) knows a declaration file by `FileId::is_declaration`: the ten files have the ids 0 to 9 and the paths `canoa:<name>`, which no path of a project can name (`../toolchain/architecture.md`, CD-architecture-9).

In a user file each addition is an error with one diagnostic (SYN12, TOOL5). Where a user rule covers the form, the error of that rule is the diagnostic:

- a `fn` without a body is `missing-body`, and a binding without `=` is `binding-without-value`, except in the cases of SYN12 (`@intrinsic`, `ts-function`, `declare`, `ts-overload`; `grammar.md`, section 5.4, rules 4 and 11; CD-grammar-22);
- a `type` with no `=` part, followed on its line by `{`, is `type-without-eq` (`grammar.md`, section 5.4, rule 8; CD-grammar-50), not the error "only the prelude text can use this form";
- `impl` on a built-in type or on a prelude name space is `impl-foreign-type` (`types-and-checking.md`, section 12.3);
- `impl` on a name that nothing declares is `unknown-type` (`types-and-checking.md`, section 3.2);
- a constraint in an `impl` of a user type is `impl-type-parameters` (`types-and-checking.md`, CD-types-59);
- two top-level functions with one name are `duplicate-name` (SYN15; `types-and-checking.md`, section 11.2);
- two functions of one type with one name, in one `impl` or in two, are `duplicate-member` (`types-and-checking.md`, sections 3.7 and 12.3; CD-types-14).

A form with `@intrinsic`, and every other addition, gives the error "only the prelude text can use this form" (CD-prelude-2). The code table of `diagnostics.md` gives that message one code (for example `prelude-only-form`).

(1) **`@intrinsic("key")`** before a `fn`, a `const`, a `type` or an `enum`. The declaration has no body (a `fn`) or no `=` part (a `type`). A `const` has a number literal that gives its exact value (`int.MAX`), or no initializer when the target gives the value (`float.NaN`). The key names the intrinsic. A `type` with `@intrinsic` and no `=` part is an opaque type: its capabilities come from the table of TYP7, which has a row for each opaque type of 0.1 (`Bytes`, `Error`, `Headers`, `TextWriter`, a range, `Task`, `Map`, `Set`), and its representation from the target chapters. At the boundary, `Bytes`, `Error`, `Map` and `Set` have rows in the table of `interop.md`, section 9.2. `Task`, `TextWriter`, `Range` and `Headers` have no row: such a type cannot stand in the signature of an `extern fn` or of a `public` function (the error `boundary-type`, note 8 of that table), and a foreign value never converts to such a type or to a type that holds one (`interop.md`, section 6.4). An `enum` with `@intrinsic` keeps its variants and the capabilities of an enum, but its JSON codec is not the codec of an enum: it is the intrinsic of the key. Its derived functions are in the runtime, as for every type of a declaration file (section 2.1). Only `json.Value` has this form (section 17.7, CD-prelude-31).

```canoa
@intrinsic("type.Map")
type Map<K extends Hashable, V>

impl Map<K, V> {
  @intrinsic("map.has")
  fn has(self, key: K): bool
}
```

(2) **`@property`** before a method with no parameter except `self`. The method is read without parentheses: `xs.length`, `s.isEmpty`, `c.code`, `m.size`. A call with parentheses (`xs.length()`) is an error that shows the form without parentheses.

(3) **Summary marks.** These marks give the ownership summary of an intrinsic (VAL4, C-9). The ownership pass reads them in place of a body.

- `@called` before a parameter of function type: the parameter is only called (VAL7). A lambda written as its argument is a direct lambda.
- `@stored` before a parameter: the function stores the whole argument (an owned parameter, VAL5). A rest parameter with `@stored` stores each element.
- `@view` before a method: the result is a view of a place of the receiver (VAL4).
- `@consuming` before a method: the method has a consuming form (section 1).

A parameter with no mark is read-only. A parameter of function type with no `@called` is kept (VAL7). A result with no `@view` is a new value. A method with `&self` changes its receiver: the receiver must be a place that can change (a `let`, an `&` parameter, or a field or element of one), or the call is error X6 (VAL13).

(4) **`construct`.** A static function named `construct` inside `impl T` is called as `T(args)`, never as `T.construct(args)`. With an expected type the type arguments can be left out: `let seen: Set<int> = Set()` (TYP5).

```canoa
impl Error {
  @intrinsic("error.construct")
  fn construct(message: string): Error
}
```

(5) **`impl` on a built-in type and on a name space.** SYN12 allows `impl` only for a type of the same module. The declaration files write `impl` for the built-in types: `impl int`, `impl float`, `impl i8` to `impl u64`, `impl f32`, `impl char`, `impl string`, `impl Array<T>`, `impl Map<K, V>`, `impl Set<T>`. In the prelude dialect `Array<T>` is the spelling of the type `T[]`. In user code the type is spelled only `T[]` (the row `ts-array-type` of SYN14), and `Array` names only the name space of its static functions (`Array.filled`). An `impl` with a name that no `type` declares (`impl Math`) declares a name space: the name has static members and is no type.

(6) **A constrained `impl`.** `impl Array<T extends Comparable> { ... }` declares methods that exist only when the type argument meets the constraint. A call on a receiver whose type argument does not meet it is an error that names the constraint and the element type (TYP7).

(7) **Two declarations with one name.** Two functions of one type (in one `impl` or in two), or two top-level functions, may have one name when their numbers of parameters differ. A static function and a method of one type may also have one name: `Response.text(status, text)` and `response.text()` (STD4). A call chooses in two steps. First the call form chooses between the static functions and the methods: `Type.name(args)` calls a static function, and `value.name(args)` calls a method (SYN12). Then the number of arguments chooses the declaration whose number of parameters equals the number of arguments, counting a parameter with a default as optional. The declaration files never hold two declarations of one name and one call form that accept the same number of arguments, so the choice is always unique. Each declaration has its own key. This replaces overloads for `sort()` and `sort(cmp)`, `toSorted()` and `toSorted(cmp)`, `Map()` and `Map(entries)`, `Set()` and `Set(values)`, and the static functions and methods `text` and `json` of `http.Response` (section 19.3). User code has no overloads (SYN15).

(8) **Prelude constraints.** Three constraint names exist only in the declaration files, next to the five capabilities of TYP7 (CD-prelude-3):

| Name | The types that meet it |
| --- | --- |
| `AnyNumber` | `int`, `float`, `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` |
| `AnyWhole` | `int`, `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64` |
| `Joinable` | `string`, `char`, `bool` and the types of `AnyNumber` |

A constraint may join several names with `&`: `T extends Equatable & Display`. A type meets a joined constraint when it meets each joined name (TYP7). User code has this form too, with the five capabilities only (TYP7). A joined constraint is not a type, so the capability table of TYP7 has no row for it.

A type argument that does not meet a constraint of a declaration file (a prelude constraint or a capability) is the error `constraint-not-met`, with the message of `types-and-checking.md`, section 17.1. The declaration files have no form for a message. Three cases have their own message, given here by key (CD-prelude-48):

| Key | Type argument | Message |
| --- | --- | --- |
| `int.construct` | `N` is `float` or `f32` | "`int(x)` does not round a `<type>`. Write `Math.floor(<x>)`, `Math.ceil(<x>)`, `Math.trunc(<x>)` or `Math.round(<x>)`." (NUM6) |
| `i8.construct` to `u64.construct`, `i8.wrap` to `u64.wrap` | `N` is `float` or `f32` | "`<f>(x)` does not round a `<type>`. Write `<f>(Math.trunc(<x>))`." (NUM6) |
| `type.Map`, `type.Set` | `K` of `Map` or `T` of `Set` is `float` or `f32` | "A `<type>` is never a key." (TYP5; `types-and-checking.md`, section 4.2) |

In these messages `<type>` is the type argument, `<x>` is the source text of the argument of the call, and `<f>` is the function as the call writes it: `<T>` for `T.construct` and `<T>.wrap` for `T.wrap`, for example `i32` and `i32.wrap`. For an `f32` argument the message writes `float(<x>)` in place of `<x>`, because the four rounding functions take a `float` and an `f32` never converts to `float` implicitly (NUM3; section 4.5).

**Constants.** A `const` inside an `impl` of a declaration file is a static constant, read as `Type.NAME` (`Math.PI`, `int.MAX`). Each has `@intrinsic` and a key (point 1).

**Other forms.** In a `std` file a name that a user module imports has `export` (MOD2); a prelude file needs no `export`, because the prelude is a scope (section 2.4). A `type` or `enum` with a body (`Result`, `json.JsonError`, `http.Request`) is an ordinary declaration with no key: it has the capabilities that TYP7 gives a user type of the same shape. Its derived functions are in the runtime (section 2.1), and they give the results of a user type of that shape. The one exception is the codec of `json.Value`, which reads any JSON (point 1).

### 2.3 Keys and the list of intrinsics

A key is a text of the form `<owner>.<name>` or `<owner>.<name>.<variant>` (CD-prelude-4).

- `<owner>` is `core` for a global function; the lower-case name of the type or name space for a member (`array`, `map`, `set`, `string`, `char`, `int`, `float`, `i8` to `u64`, `f32`, `math`, `bytes`, `range`, `result`, `error`, `task`, `textwriter`); `type` for an opaque prelude type; the module name for a top-level name of a `std` module (`json`, `time`, `env`, `process`, `html`, `http`); `http.request` and `http.response` for the members of `http.Request` and `http.Response`, and `http.headers` for the members of `http.Headers`.
- `<name>` is the Canoa name as written (`findIndex`, `construct`, `NaN`).
- `<variant>` tells apart two declarations with one name (section 2.2, point 7): `array.sort` and `array.sort.cmp`.

The list of intrinsics is exactly the set of keys of Appendix A and Appendix B. The `enum Intrinsic` of `canoa_ir` has one variant for each key, and `../toolchain/ir.md`, section 7.2, gives the rule that makes the variant name from the key (`array.sort.cmp` is `ArraySortCmp`; CD-ir-6). Each emitter matches the enum with no `_` arm (STD2). A key never changes after a release; a new intrinsic gets a new key.

A derived function (equality, order, text, copy, JSON codec) is not an intrinsic. It is an IR item with a body (TOOL2). The derived functions of a type that a declaration file declares are runtime text, not IR items, with the one exception of section 2.1 (TOOL2). `compare`, `json.encode` and `json.decode` are intrinsics that call the derived functions of their type argument.

### 2.4 Names, scope and availability

**Scope.** The prelude is the outermost scope of every module. A name that a module declares or imports hides the prelude name of the same name in that module (CD-prelude-5). So a module can declare `fn compare(a: Todo, b: Todo): int`; inside that module `compare` is the module's function. Methods of built-in types are not names of the scope and are never hidden.

**A `std` module** is imported only as a name space (MOD1): `import * as http from "std:http"`. Its names are reached as `http.serve`, `http.Request`, `http.Response.text`. The editor adds the import when a known name space of `std` is used (MOD1). A named import from a `std` module (`import { decode } from "std:json"`) is an error, and the fix writes the name-space form and qualifies each use (`decode` becomes `json.decode`). A re-export from a `std` module (`export { decode } from "std:json"`) is an error too (MOD1). Both are the error `std-named-import` (`types-and-checking.md`, section 3.5).

**Availability.** A declaration of a `std` file that exists only on some targets stands inside `#if` (SYN13), as an `extern` does (FFI2). So a use of it outside its set of configurations, on a configured target, is a normal error of `canoa check`, never an error of the build (STD4). The message names the module, the function and the targets where it exists. Inside a user `#if` branch whose configurations all have the name, the use is legal:

```canoa
// config.cn: the ts target has the platform browser in canoa.json
import * as env from "std:env"

export fn port(): int {
  #if (node || bun || deno) {
    return int.parse(env.get("PORT") ?? "") ?? 8080
  }
  return 8080
}
```

### 2.5 Native implementation and the chain node

Every intrinsic is implemented natively on each target (STD2). The target chapters (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`) give the native form of each key and list the runtime parts.

- A portable implementation in Canoa of an intrinsic may exist as the reference of a test. It is never shipped.
- When the native function of a target does not give the result of this specification, the runtime holds its own function. That function works on the native code units (UTF-8 bytes in Rust and Swift, UTF-16 units in Kotlin and TypeScript), never on a list of `char`, and returns a part of its input where the target has one (STD2).
- Each key has an equivalence test in the conformance suite: one table of inputs, the same output on four targets.

**Callbacks.** A function value that is passed to a parameter marked `@called` gets exactly the arguments of its own type, also when it is a named function. When it is not a lambda, lowering wraps it in a lambda on every target, whatever its parameter count (TYP6; `../toolchain/ir.md`, section 10.2.8). A native TypeScript callback passes more arguments than the Canoa callback type: the array to the callback of an array method, the map to `Map.forEach`, and the value again and the set to `Set.forEach`. The native callbacks with an index of Rust, Swift and Kotlin have another shape. So `xs.map(half)` with `fn half(n: int): float` prints `xs.map((cn_t1) => half(cn_t1))` in TypeScript (the names of `../toolchain/ir.md`, section 12.5), and `half` never gets the index or the array. A function with a default parameter has, as a value, the type of all its parameters (`types-and-checking.md`, CD-types-25): `xs.map(parse)` with `fn parse(text: string, radix: int = 10): int` has the callback type `(string, int) => int`, so it gets the index as `radix` on every target, as `parseInt` does in JavaScript. Write `xs.map((s) => parse(s))`.

**The chain node.** A chain of prelude combinators on one receiver is one node of the IR (STD1). The combinators are `filter`, `map`, `flatMap` and `entries` of an array. A chain is a receiver, then one or more combinators, then optionally one reducer: `length`, `join`, `includes`, `some`, `every`, `find`, `reduce`, `count`, or a `for` over the chain. Rust prints one iterator chain and collects at most one time. Swift prints `lazy` when the chain ends in a reducer. A chain that ends in a reducer builds no list on Rust and Swift. TypeScript and Kotlin print the native calls. The chain node exists only for speed. Its plain form is one call for each method, and the plain form lands first (ROAD, rule 4). `../toolchain/ir.md` defines the node.

```canoa
// stats.cn
export type Todo = { title: string, done: bool }

export fn openCount(todos: Todo[]): int {
  return todos.filter((t) => !t.done).map((t) => t.title).length
}
```

**Append forms.** Every function that Canoa emits and that returns `string` has an append form on Rust, Swift and Kotlin (STR4). Of the intrinsics, these have a native append form that writes into the buffer of the caller in append position (a template hole, the right side of `+=` on a builder, an argument of `TextWriter.write`): `string(x)`, `x.toFixed(d)`, `xs.join(sep)` and `html.escape(text)` (STD4). Every other intrinsic that returns `string` is called, and its result is appended (CD-prelude-6).

## 3. Global functions

The prelude has five global functions. Their declarations are in `prelude/core.canoa` (Appendix A.1).

| Key | Signature | Cost | Ownership |
| --- | --- | --- | --- |
| `core.print` | `fn print<T extends Display>(value: T)` | `O(t)`, `t` the size of the text | `value` read-only |
| `core.assert` | `fn assert(condition: bool, message?: string)` | `O(1)`; `O(t)` when it fails | read-only |
| `core.assertEqual` | `fn assertEqual<T extends Equatable & Display>(actual: T, expected: T)` | the cost of `==`; `O(t)` when it fails | read-only |
| `core.trap` | `fn trap(message: string): never` | `O(t)` | read-only |
| `core.compare` | `fn compare<T extends Comparable>(a: T, b: T): int` | the cost of the derived order | read-only |

### 3.1 `print`

`print(value)` writes the text of `value` (STR7), then one line feed (U+000A), to standard output, as UTF-8. The text is the text of a template hole and of `string(x)`. A type that is not `Display` is a compile error that names the part with no text (TYP7). On the TypeScript platform `browser`, which has no standard output, `print` writes the text with `console.log`, with no line feed (STR7; `execution.md`, section 2.1). `print` evaluates its argument before it writes, as every call does, and writes nothing before the whole text is built. A trap or a `process.exit` in the argument writes no part of the line, and a `print` inside the argument writes its own line first (STR7).

`print` takes one argument. `print(a, b)` is an error; the fix of the SYN14 row `ts-console` builds a template.

An error of the native write (a closed pipe, a full disk), also at a flush, is ignored: `print` never traps (STR7). Under the start function `print` also never stops the program: there the Swift runtime ignores `SIGPIPE`, as the runtimes of Rust, TypeScript and Kotlin already do, so a write to a closed pipe is only an error that `print` ignores (ERR3, point 5). In a library the host owns `SIGPIPE` (STR7). A full pipe is not an error: the write waits until the reader takes the bytes, also where standard output is a pipe in non-blocking mode, which answers `EAGAIN` on TypeScript (STR7). `execution.md`, section 3.7, gives the native write of each target and the wait after `EAGAIN` (CD-execution-61). Under the start function the runtime may keep the bytes in a buffer and flushes it at the points of STR7; the time of a write between two flush points is not observable (`execution.md`, section 3.7). Without the start function (a library) `print` writes through, with no buffer of the runtime (STR7; `execution.md`, CD-execution-11).

```canoa
// hello.cn
export fn main() {
  const name = "Ana"
  const scores = [3, 1, 2]
  print(`hello, ${name}`)   // hello, Ana
  print(scores)             // [3, 1, 2]
  print({ name, total: 6 }) // { name: "Ana", total: 6 }
}
```

### 3.2 `assert` and `assertEqual`

`assert(condition, message)` does nothing when `condition` is `true`. `assertEqual(actual, expected)` does nothing when `actual == expected`, with the `==` of the type (VAL10): so `assertEqual(float.NaN, float.NaN)` fails. MOD4 gives both signatures, the optional `message` of `assert`, and the failure texts below. `execution.md`, section 8, holds the rules of tests; this section repeats what a caller needs.

When the check fails, two cases decide what happens (MOD4):

1. **Directly in a `test` block**: the nearest enclosing function, lambda or `test` block of the call is that `test` block. So the call stands in the body, also inside `if`, `else`, a loop or an arm of `match`, and not inside a lambda (CD-prelude-8; `execution.md`, CD-execution-45). The failure is the failure of the test, not a trap. The rest of the body does not run (`execution.md`, CD-execution-46). The test program prints `FAILED <name>: <message> at <file>:<line>` and goes on with the next test (MOD4).
2. **Anywhere else** (in a function that the test calls, in a lambda, in `main`): the failure is the trap `assertion failed`. The first line on standard error is exactly `canoa: trap: assertion failed` (ERR2). The `message` of `assert` is not part of that line, and the runtime does not write it (MOD4). Inside a test this trap fails the test (MOD4, ERR3).

The `<message>` of case 1 (MOD4):

- `assert`: the text of `message`; with no message (or `null`), `assertion failed`.
- `assertEqual`: `expected <E>, got <A>`, where `<E>` is the text of `expected` and `<A>` the text of `actual`. Both texts are the text of STR7 for a value **inside another value**, so a string is in double quotes with its escapes: `expected "a b", got "a  b"`.

```canoa
// todos.cn
test "a new todo is open" {
  let store = newStore()
  assert(add(&store, "write the spec") is .Ok, "add must accept a title")
  assertEqual(store.todos.length, 1)
  assertEqual(summary(store), "1 of 1 left")
}
```

### 3.3 `trap`

`trap(message)` stops the current task with a trap (ERR3). The first line on standard error is `canoa: trap: ` followed by `message`, as it is: the runtime does not escape or change the message. A line feed inside `message` ends the first line, and only the first line is compared (CD-prelude-10; `execution.md`, section 5.3, CD-execution-26; G9). An empty `message` gives the line `canoa: trap: `. The result type is `never`, so `trap` can end any branch.

```canoa
fn checkedRatio(a: int, b: int): float {
  if (b == 0) {
    trap("checkedRatio needs a divisor that is not zero")
  }
  return a / b
}
```

### 3.4 `compare`

`compare(a, b)` is the total order of VAL10. It returns `-1` when `a` is before `b`, `0` when they are equal in the order, and `1` when `a` is after `b`. It exists for every `Comparable` type of TYP7:

- numbers by value; on `float` and `f32`, `-0.0` equals `0.0`, and every NaN equals every NaN and is after every number (VAL10);
- `bool`: `false` first; `char`: by scalar value; `string`: scalar by scalar (STR5);
- an enum without payload: declaration order; an enum with payload: variant order, then the payload fields in order;
- a record or a tuple: the parts in the order of the type (TYP2); an array: element by element, then the shorter first.

`sort()`, `toSorted()`, `sortBy`, `min()` and `max()` use `compare` (VAL10). On a type that is not a number, `a < b` is `compare(a, b) < 0` (VAL10).

```canoa
xs.sort((a, b) => compare(a.title, b.title))
```

## 4. Numbers and `Math`

The number types are in NUM1 to NUM6. The text of a number and the rules of the parsers are in `numbers-and-text.md`, section 7. This section gives the prelude members of each number type and of `Math`. Their declarations are in `prelude/numbers.canoa` (Appendix A.2).

### 4.1 Conversions

A conversion is a call of a type name (NUM6). Each is a `construct` of section 2.2.

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `int.construct` | `int<N extends AnyWhole>(value: N): int` | The same number. Traps with `conversion out of range` when the value is outside the range of `int` (an `i64` or `u64`). `int(x)` of a `float` or an `f32` is the error `constraint-not-met`, whose message names `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round` (NUM6; section 2.2, point 8). | `O(1)` |
| `float.construct` | `float<N extends AnyNumber>(value: N): float` | The nearest `float`, ties to even. Exact for `int` and for every type up to 32 bits. | `O(1)` |
| `i8.construct` to `u64.construct` | `i32<N extends AnyWhole>(value: N): i32` (the same form for each of `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`) | The same number. Traps with `conversion out of range` when it does not fit. `i32(x)` of a `float` or `f32` is the error `constraint-not-met`, whose message shows `i32(Math.trunc(x))` (NUM6; section 2.2, point 8). | `O(1)` |
| `i8.wrap` to `u64.wrap` | `i32.wrap<N extends AnyWhole>(value: N): i32` (the same form for each whole-number type) | The low bits of the two's complement value, read as the target type. Never traps. `i32.wrap(x)` of a `float` or `f32` is the error `constraint-not-met`, whose message shows `i32.wrap(Math.trunc(x))` (NUM6; section 2.2, point 8). | `O(1)` |
| `f32.construct` | `f32<N extends AnyNumber>(value: N): f32` | From a `float`: nearest, ties to even. From a whole number `x`: `f32(float(x))` (NUM6). From an `f32`: the same value. | `O(1)` |
| `string.construct` | `string<T extends Display>(value: T): string` | The text of `value` (STR7), as in a template hole. | `O(t)` |
| `char.construct` | `char(code: int): char` | The scalar with that code. Traps with `invalid char` when `code` is not a scalar value (below 0, above `0x10FFFF`, or `0xD800` to `0xDFFF`). | `O(1)` |

A conversion of a value to its own type is the value itself. Every conversion result is a new value of a shared type (VAL3).

### 4.2 `int`

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `int.parse` | `int.parse(text: string): int?` | The value of `text` when the whole text matches `-?[0-9]+` and the value is in the range of `int`; otherwise `null` (NUM5). | `O(n)` |
| `int.MIN` | `const MIN: int = -9007199254740991` | The smallest `int`, -(2^53 - 1). | `O(1)` |
| `int.MAX` | `const MAX: int = 9007199254740991` | The largest `int`, 2^53 - 1. | `O(1)` |
| `int.div` | `x.div(divisor: int): int` | Whole division, rounded toward zero. Traps with `division by zero` when `divisor` is 0 (NUM2). | `O(1)` |

An `int` receiver also has `isNaN()`, `isFinite()` and `toFixed(d)` of `float`, through the implicit conversion from `int` to `float` (NUM6): `(3).toFixed(2)` is `"3.00"`.

`int.MIN` and `int.MAX` are the Canoa names of `Number.MIN_SAFE_INTEGER` and `Number.MAX_SAFE_INTEGER` (CD-prelude-11).

### 4.3 `float`

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `float.parse` | `float.parse(text: string): float?` | The nearest `float` (ties to even) when the whole text matches `-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?`, or is `NaN`, `Infinity` or `-Infinity`; otherwise `null`. A value too large gives an infinity (NUM5). | `O(n)` |
| `float.NaN` | `const NaN: float` | A quiet NaN. | `O(1)` |
| `float.Infinity` | `const Infinity: float` | Positive infinity. `-float.Infinity` is negative infinity. | `O(1)` |
| `float.MAX` | `const MAX: float = 1.7976931348623157e308` | The largest finite `float` (`Number.MAX_VALUE`). | `O(1)` |
| `float.EPSILON` | `const EPSILON: float = 2.220446049250313e-16` | 2^-52 (`Number.EPSILON`). | `O(1)` |
| `float.isNaN` | `x.isNaN(): bool` | `true` when `x` is a NaN. | `O(1)` |
| `float.isFinite` | `x.isFinite(): bool` | `true` when `x` is neither a NaN nor an infinity. | `O(1)` |
| `float.toFixed` | `x.toFixed(digits: int): string` | The text of ECMAScript `Number.prototype.toFixed` (NUM6): the exact decimal value of `x` rounded to `digits` digits after the point, a half away from zero; from 1e21 the text of NUM5. Traps with `invalid argument` when `digits` is outside 0 to 100. | `O(t)` |

`float.MAX`, `float.EPSILON` and `isFinite` are added to the names of NUM6 so that the names `Number.MAX_VALUE`, `Number.EPSILON` and `Number.isFinite` of the table have a Canoa form (CD-prelude-11).

`isNaN`, `isFinite` and `toFixed` take a `float` receiver. An `int` converts implicitly; an `f32` converts first with `float(x)` (NUM6).

### 4.4 Fixed-width numbers

Each whole-number type `T` of `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64` has these members, besides `T(x)` and `T.wrap(x)` of section 4.1:

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `i32.MIN` (and each type) | `const MIN: i32 = -2147483648` | The smallest value of the type. | `O(1)` |
| `i32.MAX` (and each type) | `const MAX: i32 = 2147483647` | The largest value of the type. | `O(1)` |
| `i32.div` (and each type) | `x.div(divisor: i32): i32` | Whole division, rounded toward zero. Traps with `division by zero` when `divisor` is 0. `MIN.div(-1)` is `MIN` (NUM3). | `O(1)` |

The values of `MIN` and `MAX` are in Appendix A.2. `f32` has no member besides `f32(x)`: it has the operators of `float` (NUM3), and `isNaN`, `isFinite` and `toFixed` after `float(x)`.

The bit operators, `%`, `+`, `-` and `*` of the fixed-width types are operators, not prelude members (NUM3). Bit counting functions (`countOnes`, `leadingZeros`, rotations) are not in 0.1.

### 4.5 `Math`

`Math` is a name space (section 2.2, point 5). It has exactly the members below (CD-prelude-12). `numbers-and-text.md`, section 4.4, gives the class of each member (the same bits, or a function of the target), and its section 6 the form on each target. The functions that are not exact are exactly the functions of G10, point 3; a function that is not exact and is not in that closed list is absent in 0.1 (section 15.4).

**Constants.** Each is the `float` of ECMAScript:

| Key | Constant | Value |
| --- | --- | --- |
| `math.E` | `Math.E` | `2.718281828459045` |
| `math.LN10` | `Math.LN10` | `2.302585092994046` |
| `math.LN2` | `Math.LN2` | `0.6931471805599453` |
| `math.LOG10E` | `Math.LOG10E` | `0.4342944819032518` |
| `math.LOG2E` | `Math.LOG2E` | `1.4426950408889634` |
| `math.PI` | `Math.PI` | `3.141592653589793` |
| `math.SQRT1_2` | `Math.SQRT1_2` | `0.7071067811865476` |
| `math.SQRT2` | `Math.SQRT2` | `1.4142135623730951` |

**Exact functions.** Each gives the same bits on every target (NUM2). `AnyNumber` is the prelude constraint of section 2.2, point 8: the type argument is any number type.

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `math.abs` | `Math.abs<N extends AnyNumber>(x: N): N` | The absolute value. On `int` it never traps, because the range is symmetric (NUM1). On `float` and `f32` it clears the sign: `Math.abs(-0.0)` is `0`, and a NaN stays a NaN. On a signed fixed-width type, `Math.abs(T.MIN)` is `T.MIN`, because unary `-` wraps (NUM3). On an unsigned type it is `x`. | `O(1)` |
| `math.sign` | `Math.sign<N extends AnyNumber>(x: N): N` | `-1`, `0` or `1` by the sign of `x`. On `float` and `f32`, `0.0`, `-0.0` and a NaN give the argument itself (ECMAScript). On an unsigned type it is `0` or `1`. | `O(1)` |
| `math.min` | `Math.min<N extends AnyNumber>(a: N, b: N, ...more: N[]): N` | The smallest argument. On `float` and `f32` it is the ECMAScript function: a NaN when an argument is a NaN, and `-0.0` is below `0.0` (VAL10). More than two arguments are taken from the left: `Math.min(a, b, c)` is `Math.min(Math.min(a, b), c)`. | `O(m)` |
| `math.max` | `Math.max<N extends AnyNumber>(a: N, b: N, ...more: N[]): N` | The largest argument, with the same rules. | `O(m)` |
| `math.floor` | `Math.floor(x: float): int` | The largest whole number not above `x`. Traps with `conversion out of range` when `x` is NaN, infinite, or the result is outside the range of `int` (NUM2). | `O(1)` |
| `math.ceil` | `Math.ceil(x: float): int` | The smallest whole number not below `x`. The same traps. | `O(1)` |
| `math.trunc` | `Math.trunc(x: float): int` | `x` without its fraction (toward zero). The same traps. | `O(1)` |
| `math.round` | `Math.round(x: float): int` | The nearest whole number; a half rounds toward plus infinity (`Math.round(2.5)` is `3`, `Math.round(-2.5)` is `-2`), as in ECMAScript. The same traps. No emitter uses the native `round` (NUM2). | `O(1)` |
| `math.sqrt` | `Math.sqrt(x: float): float` | The correctly rounded square root (IEEE 754). A NaN for a NaN and for `x < 0`; `Math.sqrt(-0.0)` is `-0.0`, because `-0.0` is not below 0. | `O(1)` |

The type argument `N` comes from the arguments by the generic inference of `types-and-checking.md`, section 6.4: `Math.min(3, 7)` is an `int`, `Math.abs(-2.5)` a `float`, and `Math.max(x, 0)` with `x: u8` a `u8`. With an `int` and a `float` argument, `N` is `float`, and the `int` converts (NUM2). Two arguments of two other number types (`i32` and `int`, `f32` and `float`) are the error `conflicting-type-arguments` of that section. An `f32` argument never converts implicitly to a parameter of type `float`: `Math.floor(x)` with `x: f32` is an error that shows `Math.floor(float(x))` (NUM3, NUM6).

**Functions of the target** (G10, point 3). Each takes and returns `float`, and its last bit may differ between targets and between two JavaScript engines:

| Key | Signature |
| --- | --- |
| `math.sin`, `math.cos`, `math.tan` | `Math.sin(x: float): float` (the same form for `cos` and `tan`) |
| `math.asin`, `math.acos`, `math.atan` | `Math.asin(x: float): float` (the same form for `acos` and `atan`) |
| `math.atan2` | `Math.atan2(y: float, x: float): float` |
| `math.exp`, `math.log`, `math.log2`, `math.log10`, `math.cbrt` | `Math.exp(x: float): float` (the same form for each) |
| `math.hypot` | `Math.hypot(a: float, b: float): float` |

Each costs `O(1)`. The special cases (a NaN argument, an infinity, a zero) are those of ECMAScript on every target. `Math.hypot` takes two arguments in 0.1; a call with another number of arguments is a type error.

`**` on a `float` operand is an operator with the same status (NUM2, G10 point 3).

```canoa
// geometry.cn
export fn area(radius: float): float {
  return Math.PI * radius ** 2
}

export fn bucket(value: float, size: int): int {
  return Math.floor(value / size)
}
```

**Absent in 0.1** (each a row of SYN14, section 15.4): `Math.random` (`std:random` is [next], STD1 rule 11), `Math.pow` (write `a ** b`), `Math.fround` (write `f32(x)`), `Math.imul` and `Math.clz32` (the fixed-width types), and the functions that are not exact and are not in the closed list of G10, point 3: `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `expm1`, `log1p`. These eight functions are [next] (NUM2).

## 5. `char`

`char` is one Unicode scalar value (STR1). Its declarations are in `prelude/text.canoa` (Appendix A.3).

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `char.construct` | `char(code: int): char` | Section 4.1. Traps with `invalid char`. | `O(1)` |
| `char.code` | `c.code: int` (`@property`) | The scalar value, 0 to `0x10FFFF`. | `O(1)` |

A `char` is `Equatable`, `Hashable`, `Comparable` (by scalar value), `Display` and `Json` (TYP7). Its text is a string of one scalar (STR7). `string(c)` gives that string. A `char` literal is `'a'` (SYN10). There is no conversion between `char` and `string` by `+` or by `==` (SYN10).

```canoa
fn isDigit(c: char): bool {
  return c >= '0' && c <= '9'
}

fn digitValue(c: char): int {
  return c.code - '0'.code
}
```

Classification functions (`isDigit`, `isWhitespace`, case mapping of one `char`) are not in 0.1.

## 6. `string`

`string` is immutable text, a sequence of Unicode scalar values, stored as the native string of each target (STR1). This section gives the signature, the summary and the cost of each member. The exact result of each text function for each input is in `numbers-and-text.md`, sections 9 and 10 (STR2, STR3); the conformance suite holds a table of cases for each key. `numbers-and-text.md`, sections 8.6, 9.2, 10.13, 11.1 and 12, gives the native form of each member on each target. The declarations are in `prelude/text.canoa` (Appendix A.3).

A `string` is a shared type (VAL3): a result of type `string` never needs a copy, and an emitter may return a part of the input where the target has one (STD2). So the column "Ownership" below says only whether the result is a view in the sense of VAL4. Only `trim` gives a view, because VAL4 names it. `trimStart`, `trimEnd`, `slice` and the cut functions give a new value, which may still be a part of the input (STD2). Rust builds an owned `String` from such a part where the result is stored, returned, captured or passed as an owned argument. It uses the part as it is in an append position, as a read-only argument and as a receiver. Swift builds a `String` everywhere except in an append position. This conversion builds the new value: it is not a copy of VAL9. More views of string results are [next] (VAL11).

`n` is the size of the receiver in native code units. A position counts scalars (STR2).

| Key | Signature | Meaning and traps | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `string.construct` | `string<T extends Display>(value: T): string` | Section 4.1. | `O(t)` | new |
| `string.fromUtf8` | `string.fromUtf8(bytes: Bytes): string?` | The text whose UTF-8 encoding is `bytes`, or `null` when `bytes` is not valid UTF-8. A byte order mark at the start stays in the text as U+FEFF (CD-prelude-13). | `O(n)` | new |
| `string.isEmpty` | `s.isEmpty: bool` (`@property`) | `true` when the text has no scalar. | `O(1)` | - |
| `string.count` | `s.count(): int` | The number of scalars. | `O(n)` | - |
| `string.chars` | `s.chars(): char[]` | The scalars, in order. | `O(n)` | new |
| `string.bytes` | `s.bytes(): Bytes` | The UTF-8 encoding. | `O(n)` | new; consuming |
| `string.at` | `s.at(index: int): char?` | The scalar at `index`; a negative `index` counts from the end; `null` outside the text (STR2). Listed difference (section 15). | `O(p)` | - |
| `string.slice` | `s.slice(start: int = 0, end?: int): string` | The scalars from `start` up to `end` (not included); `end` is the end of the text when `null`; negative positions count from the end; a position outside the text is clamped (STR2). Listed difference. | `O(n)` | new |
| `string.indexOf` | `s.indexOf(search: string): int?` | The position of the first match of `search`, or `null`. Listed difference. | `O(n·m)` | - |
| `string.lastIndexOf` | `s.lastIndexOf(search: string): int?` | The position of the last match, or `null`. Listed difference. | `O(n·m)` | - |
| `string.includes` | `s.includes(search: string): bool` | `true` when `search` occurs in `s`. | `O(n·m)` | - |
| `string.startsWith` | `s.startsWith(search: string): bool` | `true` when `s` starts with `search`. | `O(m)` | - |
| `string.endsWith` | `s.endsWith(search: string): bool` | `true` when `s` ends with `search`. | `O(m)` | - |
| `string.split` | `s.split(separator: string): string[]` | The parts between the matches of `separator`, empty parts kept (STR3). A literal `""` as separator is the compile error `ts-string-split-empty` (CN2707), which names `s.chars()`; an empty separator at run time traps with `invalid argument`. | `O(n)` | new |
| `string.lines` | `s.lines(): string[]` | The lines of the text, without their line terminators (`numbers-and-text.md`, section 10.5). | `O(n)` | new |
| `string.trim` | `s.trim(): string` | The text without the white space and line terminators of ECMAScript at both ends (STR3). | `O(n)` | view (VAL4) |
| `string.trimStart` | `s.trimStart(): string` | The same at the start only. | `O(n)` | new |
| `string.trimEnd` | `s.trimEnd(): string` | The same at the end only. | `O(n)` | new |
| `string.replaceAll` | `s.replaceAll(search: string, replacement: string): string` | Every match of `search` replaced by `replacement`. `replacement` is read from left to right, and `$$`, `$&`, `` $` `` and `$'` in it are read as in TypeScript (STR3). Listed difference (an empty `search`). | `O(n·m)` | new |
| `string.toUpperCase` | `s.toUpperCase(): string` | The full Unicode upper-case mapping, with no locale (STR3; G10 point 4). | `O(n)` | new |
| `string.toLowerCase` | `s.toLowerCase(): string` | The full Unicode lower-case mapping, final sigma included, with no locale. | `O(n)` | new |
| `string.padStart` | `s.padStart(length: int, fill: string = " "): string` | `s` with copies of `fill` in front until it has `length` scalars. Listed difference. | `O(n + length)` | new |
| `string.padEnd` | `s.padEnd(length: int, fill: string = " "): string` | The same at the end. Listed difference. | `O(n + length)` | new |
| `string.repeat` | `s.repeat(count: int): string` | `count` copies of `s`. Traps with `invalid argument` when `count` is negative. | `O(n·count)` | new |
| `string.before` | `s.before(search: string): string?` | The text before the first match of `search`, or `null` when there is no match (STR2). | `O(n·m)` | new |
| `string.after` | `s.after(search: string): string?` | The text after the first match. | `O(n·m)` | new |
| `string.beforeLast` | `s.beforeLast(search: string): string?` | The text before the last match. | `O(n·m)` | new |
| `string.afterLast` | `s.afterLast(search: string): string?` | The text after the last match. | `O(n·m)` | new |
| `string.stripPrefix` | `s.stripPrefix(prefix: string): string?` | `s` without `prefix` when it starts with it, or `null`. | `O(m)` | new |
| `string.stripSuffix` | `s.stripSuffix(suffix: string): string?` | `s` without `suffix` when it ends with it, or `null`. | `O(m)` | new |
| `string.splitOnce` | `s.splitOnce(separator: string): [string, string]?` | The text before and after the first match of `separator`, or `null`. | `O(n·m)` | new |

`m` is the size of the argument text. The bounds `O(n·m)` are the worst case of a plain search; a target may search faster.

**Operators and loops.** `+` joins two strings; `==` and `!=` compare scalar by scalar; `<`, `<=`, `>`, `>=` order scalar by scalar (STR5, a listed difference); `for (const c of s)` gives the scalars (STR2). These are not prelude members.

**Not in `string`.** `s.length` and `s[i]` are errors that name `s.count()`, `s.isEmpty`, `for (const c of s)` and `s.chars()` (STR2). A lint reports `s.at(i)` or `s.slice(i, ..)` in a loop whose counter is `i` (STR2). A scanner type (`s.scanner()`) is **[next]** (STR2). Search with a regular expression is `std:regex` **[next]** (STD4).

```canoa
// parse.cn
export fn parseHeader(line: string): [string, string]? {
  const [name, value] = line.splitOnce(":") ?? return null
  return [name.trim().toLowerCase(), value.trim()]
}

export fn words(text: string): int {
  return text.split(" ").count((w) => !w.isEmpty)
}
```

## 7. `Bytes`

`Bytes` is an immutable sequence of `u8`, stored as the native byte buffer (`Uint8Array`, `Vec<u8>`, `[UInt8]`, `ByteArray`) (STR6). It is a shared type: no part of it can change (VAL3). It is `Equatable` and `Json` (Base64); it is not `Hashable`, not `Comparable` and not `Display` (TYP7). The declarations are in `prelude/core.canoa` (Appendix A.1).

| Key | Signature | Meaning and traps | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `bytes.from` | `Bytes.from(values: u8[]): Bytes` | The bytes of the array, in order. | `O(n)` | new |
| `bytes.toArray` | `b.toArray(): u8[]` | The bytes as an array. | `O(n)` | new |
| `bytes.length` | `b.length: int` (`@property`) | The number of bytes. | `O(1)` | - |
| `bytes.slice` | `b.slice(start: int = 0, end?: int): Bytes` | The bytes from `start` up to `end` (not included), with the position rules of array `slice` (section 8.2). | `O(end - start)` | new |

`b[i]` reads one byte as a `u8`; it traps with `index out of range` when `i < 0` or `i >= b.length` (ERR4). It is an index operation of the checker, like `xs[i]`, not an intrinsic. A `Bytes` value has no index assignment. `s.bytes()` and `string.fromUtf8(b)` (section 6) convert between text and bytes.

`numbers-and-text.md`, section 12, gives the native form of each member on each target, also of `slice` with an argument left out.

Builders, Base64 and hex functions are `std:bytes` **[next]** (STR6).

```canoa
fn checksum(data: Bytes): u32 {
  let sum: u32 = 0
  for (const i of 0..<data.length) {
    sum = (sum << 5) ^ u32(data[i])
  }
  return sum
}
```

## 8. Arrays: `T[]` and `Array`

`T[]` is a growable array of at most 2^31 - 1 elements (TYP5). The declarations are in `prelude/collections.canoa` (Appendix A.4), where the type is spelled `Array<T>` (section 2.2, point 5).

### 8.1 Members

`n` is the length of the receiver; `m` is the number of arguments or of elements of the argument arrays. "Called" means that the parameter is marked `@called` (only called). "Consuming" means that the method has a consuming form (section 1).

| Key | Signature | Meaning and traps | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `array.filled` | `Array.filled(count: int, value: T): T[]` | An array of `count` copies of `value` (STD1 rule 10). Traps with `invalid argument` when `count` is negative. | `O(count)` | new; `value` read and copied |
| `array.length` | `xs.length: int` (`@property`) | The number of elements. | `O(1)` | - |
| `array.at` | `xs.at(index: int): T?` | The element at `index`; a negative `index` counts from the end (`xs.at(-1)` is the last element); `null` outside the array (STD1 rules 1 and 2). | `O(1)` | view |
| `array.first` | `xs.first(): T?` | The first element, or `null` for an empty array. | `O(1)` | view |
| `array.last` | `xs.last(): T?` | The last element, or `null`. | `O(1)` | view |
| `array.push` | `xs.push(...values: T[])` | Appends the values at the end, in order. Returns `void` (STD1 rule 8). | `O(m)*` | `&self`; values stored |
| `array.pop` | `xs.pop(): T?` | Removes and returns the last element, or `null` when empty. | `O(1)` | `&self`; new (moved out) |
| `array.shift` | `xs.shift(): T?` | Removes and returns the first element, or `null` when empty. | `O(n)` | `&self`; new (moved out) |
| `array.unshift` | `xs.unshift(...values: T[])` | Inserts the values at the start, in order. Returns `void`. | `O(n + m)` | `&self`; values stored |
| `array.splice` | `xs.splice(start: int, deleteCount: int = int.MAX, ...items: T[]): T[]` | Removes `deleteCount` elements from `start` and inserts `items` there; returns the removed elements (rules in 8.2). | `O(n + m)` | `&self`; items stored; new (moved out) |
| `array.clear` | `xs.clear()` | Removes every element (CD-prelude-43). | `O(n)` | `&self` |
| `array.swap` | `xs.swap(i: int, j: int)` | Exchanges the elements at `i` and `j` (VAL6). Traps with `index out of range` when `i` or `j` is outside the array. | `O(1)` | `&self` |
| `array.slice` | `xs.slice(start: int = 0, end?: int): T[]` | The elements from `start` up to `end` (not included); rules in 8.2. | `O(end - start)` | new; consuming |
| `array.concat` | `xs.concat(...others: T[][]): T[]` | The elements of `xs`, then the elements of each array of `others`, in order. | `O(n + m)` | new; consuming; `others` stored |
| `array.includes` | `xs.includes(value: T): bool` (`T` `Equatable`) | `true` when an element `== value` (STD1 rule 7). Listed difference. | `O(n)` | - |
| `array.indexOf` | `xs.indexOf(value: T): int?` (`T` `Equatable`) | The index of the first element `== value`, or `null`. Listed difference. | `O(n)` | - |
| `array.lastIndexOf` | `xs.lastIndexOf(value: T): int?` (`T` `Equatable`) | The index of the last element `== value`, or `null`. Listed difference. | `O(n)` | - |
| `array.find` | `xs.find(f: (value: T, index: int) => bool): T?` | The first element for which `f` is `true`, or `null`. | `O(n) + f` | view; `f` called |
| `array.findIndex` | `xs.findIndex(f: (value: T, index: int) => bool): int?` | The index of the first element for which `f` is `true`, or `null`. | `O(n) + f` | `f` called |
| `array.findLast` | `xs.findLast(f: (value: T, index: int) => bool): T?` | The last element for which `f` is `true`, or `null`. `f` is called from the last element backward. | `O(n) + f` | new (not a view: 0.1 has only the views of VAL4); `f` called |
| `array.findLastIndex` | `xs.findLastIndex(f: (value: T, index: int) => bool): int?` | The index of the last element for which `f` is `true`, or `null`. | `O(n) + f` | `f` called |
| `array.filter` | `xs.filter(f: (value: T, index: int) => bool): T[]` | The elements for which `f` is `true`, in order. | `O(n) + f` | new; consuming; `f` called |
| `array.map` | `xs.map<U>(f: (value: T, index: int) => U): U[]` | The results of `f` for each element, in order. | `O(n) + f` | new; consuming; `f` called |
| `array.flatMap` | `xs.flatMap<U>(f: (value: T, index: int) => U[]): U[]` | The elements of the arrays that `f` returns, in order. | `O(n + m) + f` | new; consuming; `f` called |
| `array.forEach` | `xs.forEach(f: (value: T, index: int) => void)` | Calls `f` for each element, in order. | `O(n) + f` | `f` called |
| `array.some` | `xs.some(f: (value: T, index: int) => bool): bool` | `true` when `f` is `true` for an element; stops at the first. | `O(n) + f` | `f` called |
| `array.every` | `xs.every(f: (value: T, index: int) => bool): bool` | `true` when `f` is `true` for every element; stops at the first `false`. | `O(n) + f` | `f` called |
| `array.count` | `xs.count(f: (value: T, index: int) => bool): int` | The number of elements for which `f` is `true` (VAL9). | `O(n) + f` | `f` called |
| `array.reduce` | `xs.reduce<A>(f: (accumulator: A, value: T, index: int) => A, initial: A): A` | Starts with `initial` and replaces it with `f(accumulator, value, index)` for each element, in order. The initial value is required. | `O(n) + f` | new; `f` called; `initial` stored |
| `array.entries` | `xs.entries(): [int, T][]` | The pairs `[index, element]`, in order (STD1 rule 6). | `O(n)` | new; consuming |
| `array.join` | `xs.join(separator: string = ","): string` (`T` `Joinable`) | The texts of the elements (STR7, top level) with `separator` between them; `""` for an empty array. | `O(t)` | new |
| `array.reverse` | `xs.reverse()` | Reverses the order in place. Returns `void` (STD1 rule 3). | `O(n)` | `&self` |
| `array.toReversed` | `xs.toReversed(): T[]` | A new array in the reverse order. | `O(n)` | new; consuming |
| `array.sort` | `xs.sort()` (`T` `Comparable`) | Sorts in place by `compare`, ascending, stable (STD1 rule 4). Listed difference. | `O(n log n)` | `&self` |
| `array.sort.cmp` | `xs.sort(comparator: (a: T, b: T) => int)` | Sorts in place, stable: `a` comes before `b` when `comparator(a, b)` is negative. | `O(n log n)` calls of `comparator` | `&self`; `comparator` called |
| `array.sortBy` | `xs.sortBy<K extends Comparable>(key: (value: T) => K)` | Calls `key` one time for each element, in index order, then sorts in place, stable, by the `compare` of the keys (CD-prelude-45). | `O(n log n) + f` | `&self`; `key` called |
| `array.toSorted` | `xs.toSorted(): T[]` (`T` `Comparable`) | A new array, sorted as by `sort()`. Listed difference. | `O(n log n)` | new; consuming |
| `array.toSorted.cmp` | `xs.toSorted(comparator: (a: T, b: T) => int): T[]` | A new array, sorted as by `sort(comparator)`. | `O(n log n)` calls of `comparator` | new; consuming; `comparator` called |
| `array.min` | `xs.min(): T?` (`T` `Comparable`) | The smallest element by `compare`, or `null` for an empty array (VAL10). Of several elements that `compare` finds equal, the first in index order (CD-prelude-44). | `O(n)` | new |
| `array.max` | `xs.max(): T?` (`T` `Comparable`) | The largest element by `compare`, or `null`. Of several equal elements, the first in index order (CD-prelude-44). | `O(n)` | new |

The index operation `xs[i]` and the assignment `xs[i] = v` are not prelude members: they are operations of the checker. `xs[i]` traps with `index out of range` when `i < 0` or `i >= xs.length` (ERR4).

### 8.2 Rules for all members

1. **Positions.** In `at`, `slice` and `splice`, a negative position `p` means `p + length`. `at` gives `null` when the position is then below 0 or at least `length`. In `slice`, an `end` that is left out or `null` is `length`. In `slice` and `splice`, a position that is still below 0 becomes 0, and a position above `length` becomes `length` (STD1 rule 2; the ECMAScript rules). `slice` gives an empty array when `start >= end` after these steps.
2. **`splice(start, deleteCount, ...items)`.** `start` follows rule 1. A `deleteCount` that is left out is `int.MAX`, so it removes every element from `start` to the end, as in TypeScript. `deleteCount` is an `int`, not an `int?`: TypeScript `xs.splice(i, undefined)` removes nothing, so an `int?` argument is a type error and not another result (G3). A negative `deleteCount` removes nothing. A `deleteCount` above `length - start` removes to the end. The result holds the removed elements in order.
3. **Search results are optionals** (STD1 rule 1). `xs.indexOf(x) == -1`, `!= -1` and `>= 0` are rows of SYN14 that name `== null` and `includes`.
4. **Callbacks** of `map`, `filter`, `forEach`, `find`, `findIndex`, `findLast`, `findLastIndex`, `some`, `every`, `flatMap` and `count` receive `(value, index)`. A lambda may leave out the index (TYP6). The callback of `reduce` receives `(accumulator, value, index)`. The key function of `sortBy` receives `(value)`. A comparator receives `(a, b)` (STD1 rule 5).
5. **Order of calls.** A callback is called one time for each element, in index order (in reverse index order for `findLast` and `findLastIndex`), with these stops: `find`, `findIndex`, `findLast` and `findLastIndex` stop after the first call that gives `true`; `some` stops after the first `true`; `every` stops after the first `false`. Every other callback is called for every element. `sortBy(key)` calls `key` one time for each element, in index order, before it compares (CD-prelude-45). Which calls of a comparator happen (`sort(comparator)`, `toSorted(comparator)`) is not fixed: which pairs it gets, how many calls, and in which order. The sort that the target uses chooses them (G10, point 7; STD1 rule 4). So the effects of a comparator (a `print`, a change of a variable) and a trap inside it can differ between targets. A program whose output depends on them has more than one correct result, and the conformance suite has no such program (TEST1).
6. **Equality in a search** is Canoa `==`: by content, IEEE for floats (STD1 rule 7; VAL10). `xs.includes(float.NaN)` is `false`.
7. **Sorting** is stable on every target. A comparator is a **consistent order** on an array when, for all elements `a`, `b` and `c` of the array: `comparator(a, b)` and `comparator(b, a)` have opposite signs or are both 0; `comparator(a, b) <= 0` and `comparator(b, c) <= 0` give `comparator(a, c) <= 0`; and two calls with the same pair give the same sign. With a comparator that is not a consistent order, the order of the result is not specified, and the call may trap (G10, point 7); when a target traps there, the trap is `invalid argument` (ERR2; `execution.md`, section 5.2). When a trap leaves `sort(comparator)`, from inside the comparator or from the sort itself, the array holds its old content or a permutation of it (ERR3, point 4). Which content it holds can differ between targets (G10, point 5). The in-place sort of Kotlin (`sortWith` on an `ArrayList`) breaks this rule when the comparator traps during a merge: one object then stands in two slots, so a later change through one slot shows in the other (VAL1). So on Kotlin, `sort(comparator)` sorts a copy and writes it back when the sort ends (`../targets/kotlin.md`). An array whose element type is optional or is a type parameter is never sorted with the native TypeScript `sort` (TGT2).
8. **Change during a call.** The receiver of a method without `&self` is a read-only argument, so it is a view for the rest of the call (VAL4). When a callback of the call can change the receiver, the view is not valid, and the pass copies the receiver at the start of the call (VAL4, "one rule for views"): the method works on the content from before the call, and the callback changes the variable itself. The receiver of a `&self` method (`sort(comparator)`, `sortBy(key)`) is an `&` argument: a lambda argument that names a place that overlaps it is error X2 (VAL13). When the receiver is a shared variable or a part of one (VAL1), and the call may reach that variable by its name, the method works on a copy of the receiver. The copy is stored back when the call returns (VAL6; `values-and-ownership.md`, section 9.12). The call may reach the variable when an argument is a function value that is not a lambda written at the call, a named function included. The wrap of section 2.5 does not change this (TYP6). The call may also reach the variable when the body of a lambda argument calls a function whose facts read or write the variable. It may also reach it when that body holds a point that may change every shared variable (VAL8), such as a call of a function value. Then the code that the call reaches through these arguments sees the old value of the variable, and a write by name in that code is lost. W1 reports such a use when the compiler sees it (VAL13). A loop over an array sees the content from before the loop (VAL4).
9. **Size limit.** An array never has more than 2^31 - 1 elements. A call that would pass the limit stops the process (TYP5; G10, point 8).
10. **Optional elements.** Every member of `Array`, `Map` and `Set` that returns `T?` or `V?` returns one `null` both for "absent" and for "a `null` element" (TYP4): the members that TYP4 lists. `length`, `indexOf`, `has` and `includes(null)` tell the two apart. For these members the result type on an element type `X` is `X` when `X` is optional and `X?` otherwise, and the rules of TYP4 for a type parameter written `T?`, at the use and in a generic body, do not apply to them (TYP4; `types-and-checking.md`, sections 4.6 and 10.4). Those rules do apply to `Result.ok()` and `Result.err()` (section 12.1). In a generic body, such a member on a collection whose element or value type is a type parameter that can be bound to an optional type is the error `optional-of-type-parameter` in 0.1, unless its value is dropped (TYP4; `types-and-checking.md`, section 4.6, point 6). The flatten that makes it legal is [next]. Where the element or value type is an optional type, Rust and Swift flatten the native result (`Option<Option<X>>` to `Option<X>`, `X??` to `X?`). In every other case, and always on TypeScript and Kotlin, such a member is the native member with no flatten.
11. **Views.** `at`, `first`, `last` and `find` give a view (VAL4). A view is read-only: an assignment through it is error X6, whose fix names `xs[i]` and `findIndex` (VAL13). Every other result is a new value.
12. **`join`.** `join` exists for the element types of `Joinable` (section 2.2, point 8): for these types the text of an element at the top level (STR7) is the text that ECMAScript `String(x)` gives for the same value, where a `char` counts as a string of one scalar. For any other element type `join` is an error whose fix writes `xs.map((x) => string(x)).join(separator)` (CD-prelude-18).

```canoa
// groups.cn
export fn byFirstLetter(words: string[]): Map<char, string[]> {
  let groups = Map<char, string[]>()
  for (const word of words) {
    const letter = word.at(0) ?? continue
    if (!groups.has(letter)) {
      groups.set(letter, [])
    }
    groups.get(letter)!.push(word)
  }
  return groups
}

export fn ranking(scores: int[]): string {
  let sorted = scores.toSorted()
  sorted.reverse()
  return sorted.slice(0, 3).join(", ")
}
```

## 9. `Map`

`Map<K, V>` maps keys to values. A key type is `Hashable`: `bool`, `int`, a fixed-width whole number, `char`, `string`, or an enum without payload (TYP5). A `float` is never a key. Iteration follows the order of first insertion; setting a value for a present key keeps its position; a key that is deleted and inserted again goes to the end; `delete` is `O(1)*` on every target (TYP5). The declarations are in `prelude/collections.canoa` (Appendix A.4).

`n` is the number of entries.

| Key | Signature | Meaning and traps | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `map.construct` | `Map<K, V>()` | An empty map. With an expected type the type arguments can be left out (TYP5). | `O(1)` | new |
| `map.construct.entries` | `Map<K, V>(entries: [K, V][])` | A map with the entries in order; for two equal keys, the last value wins and the position is the first one. | `O(m)` | new; `entries` stored |
| `map.size` | `m.size: int` (`@property`) | The number of entries. | `O(1)` | - |
| `map.get` | `m.get(key: K): V?` | The value of `key`, or `null` when the key is absent (TYP4: one `null` also for a stored `null`). | `O(1)` | view |
| `map.set` | `m.set(key: K, value: V)` | Sets the value of `key`. A new key goes to the end. Returns `void`. | `O(1)*` | `&self`; `key` and `value` stored |
| `map.has` | `m.has(key: K): bool` | `true` when `key` is present. | `O(1)` | - |
| `map.delete` | `m.delete(key: K): bool` | Removes `key`; `true` when it was present. | `O(1)*` | `&self` |
| `map.clear` | `m.clear()` | Removes every entry. | `O(n)` | `&self` |
| `map.keys` | `m.keys(): K[]` | The keys, in iteration order. | `O(n)` | new; consuming |
| `map.values` | `m.values(): V[]` | The values, in iteration order. | `O(n)` | new; consuming |
| `map.entries` | `m.entries(): [K, V][]` | The pairs `[key, value]`, in iteration order. | `O(n)` | new; consuming |
| `map.forEach` | `m.forEach(f: (value: V, key: K) => void)` | Calls `f` for each entry, in iteration order. | `O(n) + f` | `f` called |

**Change of a value inside a map.** On a `let` map or an `&` map, `m.get(k)!` is a place that can change: `m.get(k)!.push(x)`, `m.get(k)!.count += 1` (TYP5, VAL4). An absent key traps with `null value` (ERR2). Without `!`, `m.get(k)` is a read-only view (VAL4): `&` on it is error X6 (VAL13). An assignment to it or through it is not X6: `m.get(k) = v` is `assign-to-read-only`, `m.get(k).f = v` is `optional-member`, and `m.get(k)?.f = v` is `assign-through-optional-chain` (`types-and-checking.md`, sections 7.2 and 7.5).

**Loops and literals.** `for (const [k, v] of m)` visits the entries in iteration order and sees the content from before the loop (SYN7, VAL4). `map[k]` and `map[k] = v` are errors that name `get` and `set` (TYP5). `Map` has no literal; `Map([["a", 1], ["b", 2]])` builds one from entries.

`keys()`, `values()` and `entries()` return new arrays, not iterators. Selection views that build no array are **[next]** (VAL11). `m.set(a, 1).set(b, 2)` is a type error, because `set` returns `void`.

A `Map` is `Equatable` when `V` is (same entries, order ignored), `Display` and `Json` when its parts are (TYP7). It is not `Hashable` and not `Comparable`. Its text is `Map { "a": 1, "b": 2 }` (STR7).

```canoa
// counts.cn
export fn wordCounts(words: string[]): Map<string, int> {
  let counts: Map<string, int> = Map()
  for (const word of words) {
    counts.set(word, (counts.get(word) ?? 0) + 1)
  }
  return counts
}
```

On Rust and Swift, `m.set(k, f(m.get(k) ?? d))` with the same key expression is one lookup (TGT3).

## 10. `Set`

`Set<T>` holds distinct values of a `Hashable` type `T` (TYP5), in the order of first insertion. The declarations are in `prelude/collections.canoa` (Appendix A.4).

| Key | Signature | Meaning and traps | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `set.construct` | `Set<T>()` | An empty set. | `O(1)` | new |
| `set.construct.values` | `Set<T>(values: T[])` | A set with the values in order; a repeated value keeps its first position. | `O(m)` | new; `values` stored |
| `set.size` | `s.size: int` (`@property`) | The number of values. | `O(1)` | - |
| `set.has` | `s.has(value: T): bool` | `true` when `value` is in the set. | `O(1)` | - |
| `set.add` | `s.add(value: T)` | Adds `value` at the end when it is absent; does nothing when it is present. Returns `void`. | `O(1)*` | `&self`; `value` stored |
| `set.delete` | `s.delete(value: T): bool` | Removes `value`; `true` when it was present. | `O(1)*` | `&self` |
| `set.clear` | `s.clear()` | Removes every value. | `O(n)` | `&self` |
| `set.values` | `s.values(): T[]` | The values, in insertion order. | `O(n)` | new; consuming |
| `set.forEach` | `s.forEach(f: (value: T) => void)` | Calls `f` for each value, in insertion order. | `O(n) + f` | `f` called |

`for (const x of s)` visits the values in insertion order. A `Set` is `Equatable` (same values, order ignored), `Display` and `Json` when `T` is (TYP7). Its text is `Set [1, 2]` (STR7).

The set operations of ECMAScript 2025 (`union`, `intersection`, `difference`, `symmetricDifference`, `isSubsetOf`, `isSupersetOf`, `isDisjointFrom`) are not in 0.1.

```canoa
fn unique(ids: int[]): int[] {
  return Set(ids).values()
}
```

## 11. Tuples, ranges and optionals

### 11.1 Tuples

A tuple `[A, B]` has no prelude member. It is built by a literal (`[name, 3]` where a tuple is expected, or a literal whose elements have different types, TYP5). It is read with a tuple pattern (`const [name, count] = pair`, SYN1) or with an `int` literal index from 0 to the number of elements minus 1 (`pair[0]`, TYP5). That read has the type of the element and never traps; any other index on a tuple is an error whose fix writes a tuple pattern (TYP5). An element is never assigned: a tuple is replaced as a whole (TYP3). A tuple type has at most six elements; a longer one is an error whose fix declares a record (TGT4). A tuple has each of the capabilities `Equatable`, `Comparable`, `Display` and `Json` when all its parts have it. A tuple is never `Hashable`, so it is never a key of a `Map` or an element of a `Set` (TYP7, TYP5).

```canoa
fn minMax(xs: int[]): [int, int]? {
  const low = xs.min() ?? return null
  const high = xs.max() ?? return null
  return [low, high]
}
```

### 11.2 Ranges

`a..<b` is the half-open range from `a` up to `b`, and `a..=b` is the closed range from `a` to `b` (SYN7). The bounds are `int`, and a range is a value of the opaque prelude type `Range`, a name that user code can write (CD-prelude-19). No part of a range can change, so `Range` is a shared type (VAL3). It has no capability: no `==`, no order, no text and no JSON (TYP7).

A range is a sequence of `int` values, defined by a first value, a last value and a stride:

- `a..<b` has the values `a`, `a + 1`, ... up to `b - 1`; it is empty when `a >= b`.
- `a..=b` has the values `a`, ... up to `b`; it is empty when `a > b`.

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `range.reversed` | `r.reversed(): Range` | The same values in the reverse order. | `O(1)` |
| `range.step` | `r.step(n: int): Range` | The first value of `r`, then every `n`-th value after it, in the order of `r`. Traps with `invalid argument` when `n <= 0` (SYN7, ERR2). | `O(1)` |

`r.step(a).step(b)` keeps every `a * b`-th value; `(0..<9).step(3).reversed()` is `6, 3, 0`, and `(0..<9).reversed().step(3)` is `8, 5, 2`. The stride `a * b` is an `int` product: `step` traps with `integer overflow` when it leaves the range of `int` (NUM1, ERR2; CD-prelude-19). The bounds and the stride are evaluated one time, before the first iteration (VAL12).

A range is used in `for (const i of range)` (SYN7). The emitters print a native counted loop. A method call on a range literal needs parentheses: `(0..<n).step(2)`.

```canoa
for (const i of (0..<10).step(3)) {
  print(i)            // 0, 3, 6, 9
}
for (const i of (1..=3).reversed()) {
  print(i)            // 3, 2, 1
}
```

Ranges of other number types and of `char`, and other members (`includes`, `toArray`), are not in 0.1.

### 11.3 Optionals

`T?` has no prelude member. Its operations are operators of the grammar: `x != null`, `x ?? y`, `x?.f`, `x?.[i]`, `x?.(args)`, `x!` (trap `null value`), `x ?? return`, `x ?? break`, `x ?? continue` (SYN1, TYP4, ERR1). `x!` is a view of `x` (VAL4). An optional is not `Comparable` (TYP7).

## 12. `Result` and `Error`

The declarations are in `prelude/core.canoa` (Appendix A.1).

### 12.1 `Result`

`Result<T, E>` is the prelude enum `{ Ok(value: T), Err(error: E) }` (TYP3, ERR1). It is an ordinary enum on every target (C-12): the leading dot, `match`, `is` and `try` work on it as on any enum. A statement whose value is a `Result` is an error (SYN16): write `try`, `match`, or `_ = ...`.

| Key | Signature | Meaning | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `result.map` | `r.map<U>(f: (value: T) => U): Result<U, E>` | `Ok(f(value))` for `Ok(value)`; the same `Err` otherwise. | `O(1) + f` | new; consuming; `f` called |
| `result.mapErr` | `r.mapErr<F>(f: (error: E) => F): Result<T, F>` | `Err(f(error))` for `Err(error)`; the same `Ok` otherwise. The fix of ERR1 inserts it. | `O(1) + f` | new; consuming; `f` called |
| `result.ok` | `r.ok(): T?` | The value of `Ok`, or `null`. | `O(1)` | new; consuming |
| `result.err` | `r.err(): E?` | The error of `Err`, or `null`. | `O(1)` | new; consuming |

`map`, `mapErr`, `ok` and `err` are added so that a failure can be converted in one expression (CD-prelude-20). `ok()` and `err()` follow TYP4: on a `Result<int?, E>` a call of `ok()` is an error at the use, because the signature writes `T?`.

The capabilities of `Result<T, E>` are those of an enum with payload (TYP7). Its text is `Ok("hi")` or `Err(...)` (STR7); its JSON form is `{"kind":"Ok","value":...}` (section 17). In 0.1 a `Result` with a `void` part, such as `Result<void, E>`, is not `Json` and has no JSON form (section 17.2).

```canoa
// load.cn
import * as json from "std:json"

export type Config = { port: int, name: string }

export fn readConfig(text: string): Result<Config, Error> {
  const config = try json.decode<Config>(text)
  if (config.port <= 0) {
    return .Err(Error("port must be above 0"))
  }
  return .Ok(config)
}
```

In this sample `try` converts the `json.JsonError` to `Error`, because the function fails with `Error` and `JsonError` is `Display` (ERR1). The `name` of that `Error` is `JsonError`.

### 12.2 `Error`

`Error` is the opaque prelude type of a failure (ERR5). It has two read-only properties, `name` and `message`, and no field: no part of an `Error` can change, and a record literal is never an `Error` (ERR5). So `Error` is a shared type (VAL3). Its capabilities are its own row `Error` of TYP7, not the row of a record: it is `Equatable` (the same `name` and the same `message`), `Display` and `Json`; it is not `Hashable` and not `Comparable`.

| Key | Signature | Meaning | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `error.construct` | `Error(message: string): Error` | An `Error` with the `name` `"Error"` and the given `message` (ERR1, ERR5). | `O(1)` | new |
| `error.name` | `e.name: string` (`@property`) | The name of the failure. | `O(1)` | new |
| `error.message` | `e.message: string` (`@property`) | The message of the failure. | `O(1)` | new |

The `name` comes from one of the six sources of ERR5:

1. `Error(text)` gives the `name` `"Error"` (ERR1, ERR5).
2. The conversion of `try` gives the Canoa type name of the converted value, by the rule of `execution.md`, section 6.1 (CD-execution-31): `JsonError`, `HttpError` (ERR1).
3. A foreign failure gives the native type name. `interop.md`, section 3.7, rule 5, names the runtime function of each target that makes it.
4. An `Error` that native code passes or returns gives the `name` that the value holds (`interop.md`, section 9.2, CD-interop-36).
5. An `Error` made from a foreign value gives the `name` that the value holds (`interop.md`, section 6.4).
6. `json.decode<Error>` gives the `name` that the JSON text holds (STD3, section 17.5).

The first two are made by Canoa code. The next three come from outside the program, so they can differ between targets (ERR5; G10, point 11). The last gives the `name` of the JSON text.

The text of an `Error` is `<name>: <message>`, the text of ECMAScript `Error.prototype.toString`: the name alone when the message is empty, and the message alone when the name is empty. It is the same at the top level and inside another value (STR7; `numbers-and-text.md`, section 13). Its JSON form is the object with the string members `name`, then `message` (STD3); `json.decode<Error>` reads that object (section 17.5).

`new Error("m")` is a row of SYN14 whose fix removes `new`. `e.name = "x"` is an error, because a property is not a place (`types-and-checking.md`, section 7.1). `e.stack` and `e.cause` are absent.

## 13. `Task`

`Task<T>` is the handle of a task that `spawn` started (ASY1). `spawn f(x)` gives a `Task<T>`; `await task` gives its result, and a second `await` gives the same result or the same trap. A `Task` has no capability: no `==`, no text and no JSON (TYP7). `Task<T>` is a shared type, and a `Task` value is a handle (VAL3): a second binding refers to the same task, and a store never copies the task (VAL1; `execution.md`, section 7.3). The declarations are in `prelude/core.canoa` (Appendix A.1).

| Key | Signature | Meaning and traps | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `task.all` | `async Task.all(tasks: Task<T>[]): T[]` | Waits until every task has ended, also after one of them trapped. If some tasks trapped, it raises the trap of the first of them in argument order (ASY1). Otherwise it gives the results in argument order: `[]` for an empty argument, and the value twice for a task that stands twice (`execution.md`, section 7.4, CD-execution-36). | `O(n)` and the wait | new |

`Task.all` is called with `await`: `const pages = await Task.all(ids.map((id) => spawn load(id)))`. For tasks of different types, `spawn` each and then `await` each (ASY1). `Task.race`, cancellation and timeouts are **[next]** (ASY4). `Promise<T>`, `.then(...)` and `Promise.all` are rows of SYN14.

```canoa
// pages.cn
async fn load(id: int): string {
  return `page ${id}`
}

export async fn main() {
  const tasks = [1, 2, 3].map((id) => spawn load(id))
  const pages = await Task.all(tasks)
  print(pages)                 // ["page 1", "page 2", "page 3"]
}
```

## 14. `TextWriter`

`TextWriter` is a value with a text buffer, for text built across functions (STR4). A copy copies the buffer. It is changed through `&` (VAL6): a function that writes takes `&w: TextWriter`. It is not a shared type (VAL3). It has no capability (TYP7). The declarations are in `prelude/core.canoa` (Appendix A.1).

| Key | Signature | Meaning | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `textwriter.construct` | `TextWriter()` | An empty writer. | `O(1)` | new |
| `textwriter.write` | `w.write(text: string)` | Appends `text` to the buffer. | `O(m)*` | `&self` |
| `textwriter.toString` | `w.toString(): string` | The text of the buffer. | `O(n)` | new; consuming |

- A template that is the argument of `w.write` is pushed part by part into the buffer, with no temporary string (STR4). A call that returns `string` in a hole of that template uses its append form (section 2.5).
- `w.toString()` at the last use of `w` moves the buffer in Rust; Swift and the JVM copy (STR4).
- In TypeScript and Kotlin an `&` parameter of type `TextWriter` passes the object itself (VAL6).

`TextWriter` has exactly these three members in 0.1 (CD-prelude-22). Other members (`writeLine`, `clear`, a length) are not in 0.1.

```canoa
// page.cn
fn row(&out: TextWriter, name: string, count: int) {
  out.write(`<li>${name}: ${count}</li>`)
}

export fn page(items: [string, int][]): string {
  let out = TextWriter()
  out.write("<ul>")
  for (const [name, count] of items) {
    row(&out, name, count)
  }
  out.write("</ul>")
  return out.toString()
}
```

## 15. The table of TypeScript names

This is the one table of STD1. It lists the names of TypeScript's `Array`, `string`, `Map`, `Set`, `Math`, `JSON`, `console`, `Number` and `Object` that a developer may type, with one state for each:

- **same**: the same name, and the same result as TypeScript for every input of the Canoa type, or the type checker shows the difference (for example a result type `void` in place of a length, or `int?` in place of `-1`). A name whose result differs from TypeScript only on inputs where Canoa traps (ERR2) is "same", and the column "Difference, or reason" prints those inputs (STD1, G3). A wrap of a fixed-width type (NUM3) comes from the type of the result, so the type checker shows it.
- **listed difference**: the same name; the result differs from TypeScript only on the inputs that the column "Difference, or reason" prints (STD1, G3).
- **renamed**: another result, so another name; the TypeScript name is a row of SYN14 whose message and fix give the Canoa form of this table.
- **absent**: no Canoa name; the TypeScript name is a row of SYN14 with the reason and the nearest Canoa form of this table.

The checker finds a renamed or absent name where a member lookup fails: the receiver has a Canoa type, the member does not exist, and the pair (the TypeScript counterpart of the type, the name) is in this table. The message is that of the SYN14 row; `typescript-forms.md` holds the rows, their keys and their fixes. A name on a foreign value (FFI5a) is never looked up here: `console.error(...)` with `import { console } from "ts:global"` is a foreign call.

### 15.1 `Array`

| TypeScript | State | Canoa form | Difference, or reason |
| --- | --- | --- | --- |
| `xs.length` | same | `xs.length` | Read-only. `xs.length = 0` is a row of SYN14 that names `xs.clear()`. |
| `xs.at(i)` | same | `xs.at(i)` | Gives `T?`. |
| `xs.concat(ys)` | same | `xs.concat(ys)` | Each argument is an array; a value that is not an array is a type error. |
| `xs.copyWithin(...)` | absent | index assignments, `xs.swap(i, j)` | Rare; no form in 0.1. |
| `xs.entries()` | same | `xs.entries()` | Gives an array of `[index, value]`, not an iterator. |
| `xs.every(f)` | same | `xs.every(f)` | |
| `xs.fill(v)` | absent | `Array.filled(n, v)`; `for (&x of xs) { x = v }` | One spelling for each concept (G4). |
| `xs.filter(f)` | same | `xs.filter(f)` | |
| `xs.find(f)` | same | `xs.find(f)` | Gives `T?`, a read-only view. |
| `xs.findIndex(f)` | same | `xs.findIndex(f)` | Gives `int?`. |
| `xs.findLast(f)` | same | `xs.findLast(f)` | Gives `T?`. |
| `xs.findLastIndex(f)` | same | `xs.findLastIndex(f)` | Gives `int?`. |
| `xs.flat()` | absent | `xs.flatMap((x) => x)` | One level only; G4. |
| `xs.flatMap(f)` | same | `xs.flatMap(f)` | `f` returns an array. |
| `xs.forEach(f)` | same | `xs.forEach(f)` | |
| `xs.includes(x)` | listed difference | `xs.includes(x)` | Canoa compares with `==` (STD1 rule 7), and TypeScript compares an object by identity (the second group of STD1). The result can differ for an element type whose TypeScript form is an object or an array: a record, a tuple, an array, an enum with payload, `Map`, `Set`, `Bytes`, `http.Headers`, `Error`. `xs.includes(NaN)` is `false` in Canoa and `true` in TypeScript when the array holds a NaN. |
| `xs.indexOf(x)` | listed difference | `xs.indexOf(x)` | Gives `int?`; `== -1`, `!= -1` and `>= 0` are rows of SYN14 (STD1 rule 1). Canoa compares with `==` (STD1 rule 7), and TypeScript compares an object by identity (the second group of STD1). The result can differ for an element type whose TypeScript form is an object or an array: a record, a tuple, an array, an enum with payload, `Map`, `Set`, `Bytes`, `http.Headers`, `Error`. A NaN is never found, as in TypeScript. |
| `xs.join(sep)` | same | `xs.join(sep)` | For the element types of `Joinable`; for other types an error whose fix maps with `string(x)` first (section 8.2, rule 12). |
| `xs.keys()` | absent | `0..<xs.length` | A range is the Canoa form of a list of indexes. |
| `xs.lastIndexOf(x)` | listed difference | `xs.lastIndexOf(x)` | Gives `int?`. The inputs of `indexOf` (the second group of STD1). |
| `xs.map(f)` | same | `xs.map(f)` | A named function gets exactly its own parameters (TYP6). |
| `xs.pop()` | same | `xs.pop()` | Gives `T?`. |
| `xs.push(x)` | same | `xs.push(x)` | Returns `void`, not the length (STD1 rule 8). |
| `xs.reduce(f, init)` | same | `xs.reduce(f, init)` | The initial value is required. |
| `xs.reduceRight(f, init)` | absent | `xs.toReversed().reduce(f, init)` | G4; the index of the callback then counts in the reversed array. |
| `xs.reverse()` | same | `xs.reverse()` | Changes a `let` in place and returns `void` (STD1 rule 3). |
| `xs.shift()` | same | `xs.shift()` | Gives `T?`. |
| `xs.slice(a, b)` | same | `xs.slice(a, b)` | |
| `xs.some(f)` | same | `xs.some(f)` | |
| `xs.sort()` | listed difference | `xs.sort()` | Canoa orders by `compare` (VAL10); TypeScript orders by the text of each element, unit by unit in UTF-16. The result can differ for every element type except `bool`: numbers, `char`, `i64` and `u64` (`[10, 9, 1].sort()` gives `1, 9, 10` in Canoa and `1, 10, 9` in TypeScript); enums, records, tuples and arrays, which TypeScript orders by their text; strings only with a scalar above U+FFFF (STR5). Returns `void`. |
| `xs.sort(cmp)` | same | `xs.sort(cmp)`, `xs.sortBy(key)` | The comparator returns an `int`. `(a, b) => a.price - b.price` on `float` is a row of SYN14 that names `sortBy`. Stable on every target. Which calls of the comparator happen is not fixed, as between two JavaScript engines (G10, point 7). |
| `xs.splice(...)` | same | `xs.splice(start, deleteCount, ...items)` | A `deleteCount` that is left out removes to the end. An `int?` count is a type error, because TypeScript `splice(i, undefined)` removes nothing. |
| `xs.toLocaleString()` | absent | `xs.join(", ")` | No locale in 0.1 (G10, point 4). |
| `xs.toReversed()` | same | `xs.toReversed()` | |
| `xs.toSorted()` | listed difference | `xs.toSorted()` | The inputs of `xs.sort()`. |
| `xs.toSorted(cmp)` | same | `xs.toSorted(cmp)` | As `xs.sort(cmp)`. |
| `xs.toSpliced(...)` | absent | `let ys = xs.slice()`, then `ys.splice(...)` | G4. |
| `xs.toString()` | renamed | `xs.join(",")`, or `string(xs)` | `string(xs)` gives `[1, 2]` (STR7), not `1,2`. |
| `xs.unshift(x)` | same | `xs.unshift(x)` | Returns `void`. |
| `xs.values()` | absent | `xs` | An array is iterable. |
| `xs.with(i, v)` | absent | `let ys = xs.slice()`, then `ys[i] = v` | G4. |
| `Array.from(x)` | absent | `s.chars()`, `m.keys()`, `set.values()`, `Array.filled(n, v)` | Each source has its own form. |
| `Array.isArray(x)` | absent | none | Every type is known when compiling. |
| `Array.of(a, b)` | absent | `[a, b]` | A literal. |
| `new Array(n)`, `Array(n).fill(v)` | renamed | `Array.filled(n, v)` | STD1 rule 10. |

### 15.2 `string`

| TypeScript | State | Canoa form | Difference, or reason |
| --- | --- | --- | --- |
| `s.length` | renamed | `s.count()`, `s.isEmpty` | `count()` counts scalars and costs a pass (STR2); `"\u{1F600}".length` is 2, `count()` is 1. |
| `s[i]` | absent | `s.at(i)`, `for (const c of s)`, `s.chars()` | No constant-time scalar index (STR2). |
| `s.at(i)` | listed difference | `s.at(i)` | Gives `char?`. Positions count scalars: on text with a scalar above U+FFFF the result differs (STR2). |
| `s.charAt(i)` | absent | `s.at(i)` | G4. |
| `s.charCodeAt(i)` | absent | `s.at(i)?.code` | Canoa has scalars, not UTF-16 units. |
| `s.codePointAt(i)` | absent | `s.at(i)?.code` | The position counts scalars. |
| `s.concat(t)` | absent | `s + t`, a template | G4. |
| `s.endsWith(t)` | same | `s.endsWith(t)` | No position argument: the row `ts-string-position-argument`. |
| `s.includes(t)` | same | `s.includes(t)` | No position argument: the row `ts-string-position-argument`. |
| `s.indexOf(t)` | listed difference | `s.indexOf(t)` | Gives `int?`. Positions count scalars: on text with a scalar above U+FFFF the result differs. No position argument (the row `ts-string-position-argument`). |
| `s.lastIndexOf(t)` | listed difference | `s.lastIndexOf(t)` | The same. No position argument (the row `ts-string-position-argument`). |
| `s.localeCompare(t)` | absent | `compare(s, t)` | No locale; Canoa orders by scalar (STR5). |
| `s.match(r)`, `s.matchAll(r)`, `s.search(r)` | absent | none | `std:regex` [next]. |
| `s.normalize()` | absent | none | Canoa never normalizes a string (STR5). |
| `s.padEnd(n, f)` | listed difference | `s.padEnd(n, f)` | Counts scalars: on text with a scalar above U+FFFF the result differs. |
| `s.padStart(n, f)` | listed difference | `s.padStart(n, f)` | The same. |
| `s.repeat(n)` | same | `s.repeat(n)` | A negative `n` traps with `invalid argument`; TypeScript throws (STD1: a trap keeps the state "same"). |
| `s.replace(a, b)` | absent | `s.replaceAll(a, b)`; `s.splitOnce(a)` for the first match | `replace` with a string replaces the first match only; with a regular expression it needs `std:regex` [next]. |
| `s.replaceAll(a, b)` | listed difference | `s.replaceAll(a, b)` | With an empty `a`, Canoa inserts `b` at the scalar boundaries and TypeScript between UTF-16 units, so the result differs on text with a scalar above U+FFFF. `b` is read from left to right, with `$$`, `$&`, `` $` `` and `$'` as in TypeScript (STR3). A function as `b` is the row `ts-string-replace-function`. |
| `s.slice(a, b)` | listed difference | `s.slice(a, b)` | Positions count scalars: on text with a scalar above U+FFFF the result differs. |
| `s.split(sep)` | same | `s.split(sep)` | No limit argument: the row `ts-string-split-limit`; `split("")` is the error `ts-string-split-empty`, which names `s.chars()` (STR3). A separator that is empty at run time traps with `invalid argument`; TypeScript gives the UTF-16 units (STD1: a trap keeps the state "same"). |
| `s.startsWith(t)` | same | `s.startsWith(t)` | No position argument: the row `ts-string-position-argument`. |
| `s.substring(a, b)`, `s.substr(a, n)` | absent | `s.slice(a, b)` | `substring` swaps its arguments and `substr` takes a length; G4. |
| `s.toLowerCase()`, `s.toUpperCase()` | same | the same | Full Unicode mappings with no locale (G10, point 4). |
| `s.toLocaleLowerCase()`, `s.toLocaleUpperCase()` | absent | `s.toLowerCase()`, `s.toUpperCase()` | No locale in 0.1. |
| `s.toString()`, `s.valueOf()` | absent | `s` | The value itself. |
| `s.trim()`, `s.trimStart()`, `s.trimEnd()` | same | the same | The white space and line terminators of ECMAScript (STR3). |
| `s.trimLeft()`, `s.trimRight()` | absent | `s.trimStart()`, `s.trimEnd()` | G4. |
| `s.isWellFormed()`, `s.toWellFormed()` | absent | none | A Canoa string is always well formed (STR1). |
| `String(x)` | renamed | `string(x)` | The text of STR7. |
| `String.fromCharCode(n)` | absent | `string(char(n))` | Canoa has scalars, not UTF-16 units. |
| `String.fromCodePoint(n)` | renamed | `string(char(n))` | `char(n)` traps with `invalid char` where TypeScript throws. |
| `String.raw` | absent | none | Raw strings are not in 0.1. |

### 15.3 `Map` and `Set`

| TypeScript | State | Canoa form | Difference, or reason |
| --- | --- | --- | --- |
| `new Map()`, `new Map(entries)` | same | `Map()`, `Map(entries)` | Written without `new` (a row of SYN14 removes it). |
| `m.clear()` | same | `m.clear()` | |
| `m.delete(k)` | same | `m.delete(k)` | |
| `m.entries()`, `m.keys()`, `m.values()` | same | the same | Each gives an array, not an iterator. |
| `m.forEach(f)` | same | `m.forEach(f)` | `f` receives `(value, key)`. |
| `m.get(k)` | same | `m.get(k)` | Gives `V?`. |
| `m.has(k)` | same | `m.has(k)` | |
| `m.set(k, v)` | same | `m.set(k, v)` | Returns `void`, not the map. |
| `m.size` | same | `m.size` | |
| `m[k]`, `m[k] = v` | absent | `m.get(k)`, `m.set(k, v)` | TYP5. |
| `Map.groupBy(xs, f)` | absent | a loop with `m.get(k)!.push(x)` | Not in 0.1. |
| `new Set()`, `new Set(values)` | same | `Set()`, `Set(values)` | Written without `new`. |
| `s.add(v)` | same | `s.add(v)` | Returns `void`, not the set. |
| `s.clear()`, `s.delete(v)`, `s.has(v)`, `s.size` | same | the same | |
| `s.values()` | same | `s.values()` | Gives an array. |
| `s.forEach(f)` | same | `s.forEach(f)` | `f` receives `(value)`. |
| `s.keys()`, `s.entries()` | absent | `s.values()` | G4. |
| `s.union(t)`, `s.intersection(t)`, `s.difference(t)`, `s.symmetricDifference(t)`, `s.isSubsetOf(t)`, `s.isSupersetOf(t)`, `s.isDisjointFrom(t)` | absent | a loop with `has` and `add` | Not in 0.1 (section 10). |

### 15.4 `Math`

| TypeScript | State | Canoa form | Difference, or reason |
| --- | --- | --- | --- |
| `Math.E`, `Math.LN10`, `Math.LN2`, `Math.LOG10E`, `Math.LOG2E`, `Math.PI`, `Math.SQRT1_2`, `Math.SQRT2` | same | the same | |
| `Math.abs(x)` | same | `Math.abs(x)` | The result has the type of the argument, so on a signed fixed-width type `Math.abs(T.MIN)` is `T.MIN` (section 4.5). The type checker shows this wrap (STD1). |
| `Math.sign(x)` | same | `Math.sign(x)` | The result has the type of the argument. |
| `Math.min(a, b)`, `Math.max(a, b)` | same | the same | At least two arguments; `Math.max(...xs)` is a row of SYN14 that names `xs.max()`. |
| `Math.floor(x)`, `Math.ceil(x)`, `Math.trunc(x)`, `Math.round(x)` | same | the same | The result type is `int`; a NaN, an infinity or a value outside `int` traps with `conversion out of range` (NUM2; STD1: a trap keeps the state "same"). |
| `Math.sqrt(x)` | same | `Math.sqrt(x)` | |
| `Math.sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `exp`, `log`, `log2`, `log10`, `cbrt` | same | the same | The last bit is the target's (G10, point 3), as between two JavaScript engines. |
| `Math.hypot(a, b)` | same | `Math.hypot(a, b)` | Two arguments. |
| `Math.pow(a, b)` | absent | `a ** b` | G4. |
| `Math.fround(x)` | renamed | `f32(x)` | A conversion is a call of the type (NUM6). |
| `Math.imul(a, b)`, `Math.clz32(x)` | absent | `i32(a) * i32(b)` | The fixed-width types (NUM3). Bit counting is not in 0.1 (section 4.4). |
| `Math.random()` | absent | none | `std:random` [next] (STD1 rule 11). |
| `Math.sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `expm1`, `log1p` | absent | none | Not exact, and not in the closed list of G10, point 3 (section 4.5); [next] (NUM2). |
| `Math.f16round`, `Math.sumPrecise` | absent | none | No `f16` type; not in 0.1. |

### 15.5 `JSON` and `console`

| TypeScript | State | Canoa form | Difference, or reason |
| --- | --- | --- | --- |
| `JSON.parse(text)` | renamed | `json.decode<T>(text)` | Names the type, checks the value and gives a `Result` (section 17). |
| `JSON.stringify(value)` | renamed | `json.encode(value)` | Writes the wire format of STD3: a `Map` as an object or pairs, `i64` as a string, a NaN as `null`. |
| `JSON.stringify(value, null, 2)` | absent | `json.encode(value)` | JSON with indentation is not in 0.1. |
| `console.log(x)` | renamed | `print(x)` | One argument; the fix builds a template for several. |
| `console.info(x)`, `console.debug(x)` | renamed | `print(x)` | |
| `console.assert(c, m)` | renamed | `assert(c, m)` | `assert` traps or fails the test; `console.assert` only writes. |
| `console.error`, `console.warn`, `console.trace`, `console.table`, `console.dir`, `console.time`, `console.timeEnd`, `console.count`, `console.group` | absent | `print(x)` | 0.1 has no portable writer for standard error. On a TypeScript target `import { console } from "ts:global"` gives the foreign `console` (FFI5a). |

### 15.6 `Number` and the global number functions

| TypeScript | State | Canoa form | Difference, or reason |
| --- | --- | --- | --- |
| `Number(x)` | renamed | `float(x)` for a number; `int.parse(s)`, `float.parse(s)` for text | The parsers give `null`, not NaN, and accept the whole text only (NUM5). |
| `parseInt(s)`, `Number.parseInt(s)` | renamed | `int.parse(s)` | Whole text only; no radix; no leading white space. |
| `parseFloat(s)`, `Number.parseFloat(s)` | renamed | `float.parse(s)` | Whole text only. |
| `isNaN(x)`, `Number.isNaN(x)` | renamed | `x.isNaN()` | |
| `isFinite(x)`, `Number.isFinite(x)` | renamed | `x.isFinite()` | |
| `Number.isInteger(x)` | absent | an `int` is whole; for a `float`: `x.isFinite() && x % 1 == 0` | Two number types (NUM1, NUM2). |
| `Number.isSafeInteger(x)` | absent | none | Every `int` is safe (NUM1). |
| `Number.MAX_SAFE_INTEGER`, `Number.MIN_SAFE_INTEGER` | renamed | `int.MAX`, `int.MIN` | |
| `Number.EPSILON`, `Number.MAX_VALUE` | renamed | `float.EPSILON`, `float.MAX` | |
| `Number.MIN_VALUE` | absent | none | Rare. |
| `NaN`, `Number.NaN` | renamed | `float.NaN` | |
| `Infinity`, `Number.POSITIVE_INFINITY`, `Number.NEGATIVE_INFINITY` | renamed | `float.Infinity`, `-float.Infinity` | |
| `x.toFixed(d)` | same | `x.toFixed(d)` | The ECMAScript rule (NUM6); a `d` outside 0 to 100 traps with `invalid argument` where TypeScript throws (STD1: a trap keeps the state "same"). |
| `x.toString()` | renamed | `string(x)`, a template | The same text for a number (NUM5); one spelling for every type. |
| `x.toString(radix)` | absent | none | Not in 0.1. |
| `x.toPrecision(p)`, `x.toExponential(d)`, `x.toLocaleString()` | absent | `x.toFixed(d)` | Not in 0.1; no locale (G10, point 4). |

### 15.7 `Object` and copies

| TypeScript | State | Canoa form | Difference, or reason |
| --- | --- | --- | --- |
| `Object.keys(o)`, `Object.values(o)`, `Object.entries(o)`, `o[key]` | absent | the fields by name; a `Map` for keys known at run time | A record has fixed fields (TYP2). |
| `Object.assign(a, b)` | absent | `{ ...a, ...b }` | A spread builds a new value. |
| `Object.freeze(o)` | absent | `const` | `const` protects the whole value (VAL2). |
| `Object.fromEntries(entries)` | renamed | `Map(entries)` | |
| `Object.is(a, b)` | absent | `a == b` | Equality by content (VAL10). |
| `Object.groupBy(xs, f)` | absent | a loop with `m.get(k)!.push(x)` | Not in 0.1. |
| `Object.create`, `Object.defineProperty`, `Object.getPrototypeOf`, `Object.setPrototypeOf`, `Object.getOwnPropertyNames`, `Object.hasOwn`, `o.hasOwnProperty(k)` | absent | a `Map` and `m.has(k)` | No prototypes and no dynamic keys in records. |
| `structuredClone(x)` | renamed | `const b = a` | A binding has its own value (VAL1). |

## 16. The `std` modules of 0.1

The `std` modules of 0.1 and the targets where each exists (STD4, C-6):

| Module | Names | Targets |
| --- | --- | --- |
| `std:json` | `encode`, `decode`, `JsonError`, `Value` | four |
| `std:time` | `now`, `monotonic`, `sleep` | four |
| `std:env` | `get` | Rust, Swift, Kotlin; TypeScript on a server platform (`node`, `bun`, `deno`) |
| `std:process` | `exit`, `args` | the targets of `std:env` |
| `std:html` | `escape` | four |
| `std:http`, the types | `Request`, `Response`, `Headers`, `HttpError`, `HttpErrorKind`, `FetchOptions`, `ServeOptions` | four |
| `std:http`, the client | `fetch` | TypeScript (every platform) |
| `std:http`, the server | `serve` | Rust |

**Availability.** Section 2.4 gives the rule. A use of a name on a configured target where it does not exist is an error of `canoa check` (STD4). For a `ts` target with the platform `browser`, a use of `std:env` or `std:process` is legal only inside `#if (node || bun || deno)`; such code runs in the Vite environment `server`, whose platform is `serverPlatform` (STD4, PRJ1, TOOL10).

**Values from outside.** The clocks, the environment, the arguments and the network give values that enter from outside the program; they may differ between runs and between targets (G10, point 11). No conformance case prints such a value.

**Effects.** A `std` function reads and writes no shared variable (VAL1); the one exception is the handler that `http.serve` calls, which is user code. `print`, the clocks, the environment, the network and `process.exit` act on the world outside the program; for the ownership pass they are calls with no effect on shared variables. An `await` of `time.sleep`, `http.fetch` or `http.serve` is an `await`, with the effects of ASY2.

## 17. `std:json`

`std:json` encodes a Canoa value as JSON text and decodes JSON text into a Canoa value of a given type (STD3). The codecs are derived by the compiler for every `Json` type (TYP7). The declarations are in `std/json.canoa` (Appendix B.1).

```canoa
import * as json from "std:json"
```

### 17.1 Names

| Key | Signature | Meaning | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `json.encode` | `fn encode<T extends Json>(value: T): string` | The JSON text of `value` by the wire format of section 17.3. It never fails. | `O(t)` | `value` read-only; new |
| `json.decode` | `fn decode<T extends Json>(text: string): Result<T, JsonError>` | The value of type `T` that `text` holds, by the rules of sections 17.4 to 17.6, or the first error. | `O(n)` | new |
| - | `type JsonError = { message: string, path: string }` | The error of `decode`: a message of section 17.6 and the path of the value. | - | - |
| - | `enum Value { Null, Bool(value: bool), Number(value: float), String(value: string), Array(items: Value[]), Object(fields: Map<string, Value>) }` | JSON of unknown shape (section 17.7). | - | - |

The type argument of `decode` is written (`json.decode<User[]>(text)`) or comes from the expected type (`const r: Result<User, json.JsonError> = json.decode(text)`, TYP8). With neither, the call is an error whose message shows `json.decode<T>(text)`.

`decode` returns a `Result`, so a statement that drops it is an error (SYN16). `try json.decode<T>(text)` in a function that fails with `Error` converts the `JsonError` to an `Error` (ERR1): its `name` is `JsonError`, and its `message` is the text of the `JsonError` value (STR7), for example `{ message: "missing field", path: "$.name" }`.

### 17.2 The `Json` capability

A type has a codec exactly when it is `Json` by the table of TYP7. A function type, a `Task`, an `extern type`, a foreign value, a `TextWriter` and a range have no codec. A call of `encode` or `decode` with a type that is not `Json` is the error `constraint-not-met`. Its message names the first part with no codec and its place in the type (`types-and-checking.md`, sections 10.2 and 17.1), for example "`Button` is not `Json`: its field `onClick` is a function."

In 0.1 a `void` part has every capability except `Json` (STD3). So a call of `encode` or `decode` with a type that has a `void` part, such as `Result<void, E>`, is the error that names the part. A wire form of `void` (`Ok()` as `{"kind":"Ok"}`) is **[next]**.

A record or an enum that has no finite value is not `Json` (STD3, TYP7). Such a type is a record that needs the type again, or an enum whose every variant needs it again, with no optional, array or `Map` in between. So a type argument for `T extends Json` that holds such a type is the error of a missing capability: at `encode` and `decode`, at `request.json<T>()` and `response.json<T>()` (section 19.3), and at every other type parameter with the constraint `Json`. The message says that the type has no finite value. No target emits a codec for such a type.

In generic code a type parameter needs the constraint `T extends Json`. The TypeScript and Kotlin emitters pass the codec of the type argument as a hidden parameter, the Rust emitter writes a trait bound, and the Swift emitter a protocol of the runtime, on the type parameter (TYP13; `../toolchain/ir.md`, section 8.5, rule 5). A generic type has the wire form of the type with its type arguments put in (STD3; section 17.3).

A codec is a derived function (TOOL2). On TypeScript and Kotlin it is emitted in each module that uses it, as a private function, and not with the type: the wire format makes two copies of one codec equal. On Rust and Swift the codec of a named `Json` type is emitted in its declaring module, next to the type, used or not (STD3). On these two targets a codec is an impl of the runtime trait (Rust) or a conformance to the runtime protocol (Swift), which the `Json` bound of TYP13 reaches, and such an impl cannot be private to a module. The runtime of these two targets holds the generic codecs of optionals, arrays, maps, sets and tuples, and the project file of PRJ7 holds those of the inline record types (TOOL2). A type that a declaration file declares (`Result`, `Bytes`, `Error`, `json.JsonError`, `json.Value` and the types of `std:http`) has its codec in the runtime of each target, with its other derived functions (section 2.1; TGT6). The one exception is a `Result` with `i64` or `Bytes` in its type arguments on Rust and Swift (section 2.1).

### 17.3 The wire format: encoding

The wire format is part of the specification (STD3). `encode` writes exactly this text on every target.

**Spacing.** The text has no white space outside strings: `{"a":1,"b":[true,null]}`. This is the text of `JSON.stringify(value)` with no space argument.

| Canoa type | JSON text |
| --- | --- |
| `bool` | `true` or `false` |
| `int`, `i8` to `i32`, `u8` to `u32` | a number: decimal digits, `-` in front of a negative value, no fraction, no exponent |
| `i64`, `u64` | a string of decimal digits, with `-` in front of a negative value: `"9007199254740993"` |
| `float`, `f32` | a number written with the text of NUM5 (`1`, `0.5`, `1e+21`, `1e-7`; `-0.0` is `0`); a NaN and the infinities are `null` |
| `string` | a string (escapes below) |
| `char` | a string of one scalar |
| `T?` | the JSON of the value, or `null`. A field of a record whose value is `null` is left out, and so is a payload field whose value is `null`, as `JSON.stringify` leaves out a field that is `undefined` in TypeScript (STD3). This holds also for a field whose type is a type parameter: `{ value: null }` of `type Box<T> = { value: T }` as `Box<int?>` is `{}`, and `Ok(null)` of `Result<int?, string>` is `{"kind":"Ok"}`. The exception is a record field of an optional type with a default other than `null`, such as `x: int? = 5`: it is written also when its value is `null` (`{"x":null}`), so the text decodes into the same value (STD3; section 17.5, rule 1). An element of an array, a tuple or a `Set`, and a value of a `Map`, is written as `null`. |
| record | an object; the fields of a named record in declaration order, the fields of an inline record type in the order written in the type (TYP2); a field with a default is written like any other field |
| enum without payload | the variant name as a string (`"Active"`); for a raw-value enum, its raw value (a string or a number) |
| enum with payload | an object: `"kind"` first, with the variant name as a string, then the payload fields by name, in declaration order. A variant without payload in such an enum is `{"kind":"Empty"}` (CD-prelude-23). `Result` is `{"kind":"Ok","value":...}` or `{"kind":"Err","error":...}`. |
| `T[]`, `Set<T>` | an array, in index order or in insertion order |
| tuple | an array of its elements, in order |
| `Map<string, V>` | an object, keys in insertion order, on every target; a `null` value is written as `null` |
| `Map<K, V>`, `K` not `string` | an array of `[key, value]` arrays, in insertion order; the key is written by its own row |
| `Bytes` | a string: Base64 of RFC 4648, section 4, with padding |
| `http.Headers` | an object: one key for each name, as stored, in insertion order; each value a string (STD4) |
| `Error` | an object with `name`, then `message` (ERR5) |
| `json.Value` | the JSON that it holds (section 17.7) |

**Field keys.** The key of a record field and of a payload field is the Canoa field name on every target, never the escaped native name (SYN4, MOD5): a field named `type` is written `"type"`, also where Rust names it `r#type`.

**Strings.** A string, a `char`, a key and a variant name are written between `"` with these escapes, and with every other scalar written as itself in UTF-8 (CD-prelude-24):

| Scalar | Written as |
| --- | --- |
| `"` (U+0022) | `\"` |
| `\` (U+005C) | `\\` |
| U+0008, U+0009, U+000A, U+000C, U+000D | `\b`, `\t`, `\n`, `\f`, `\r` |
| every other scalar from U+0000 to U+001F | `\u00` and two lower-case hex digits (`\u001b`) |

This is the escaping of ECMAScript `JSON.stringify` for a well-formed string. `/`, U+007F, U+2028 and U+2029 are written as themselves.

**A payload field named `kind`.** An enum with payload cannot have a payload field named `kind` (STD3). The error `payload-field-kind` (`types-and-checking.md`, sections 4.5 and 17.1) is at the declaration of the enum, also when the enum is never encoded, because the TypeScript form of an enum is a union on `kind` (TGT2) (CD-prelude-23).

### 17.4 Decoding: the text

`decode` first checks that the whole text matches the grammar below, also the parts that the walk of section 17.5 does not read (STD3, rule 6). Otherwise the error is `invalid JSON` with the path `$`, whatever else is wrong (STD3, rule 8). This is the only check of the whole text: half of a surrogate pair and a depth above 512 are errors only in a value that the walk reads (section 17.5, rules 5 and 6).

A raw surrogate cannot occur in the text: a Canoa `string` is always well formed (STR1).

The grammar is the grammar of RFC 8259, written here over the scalars of the text:

```text
text    = ws value ws
value   = "null" | "true" | "false" | number | string | array | object
array   = "[" ws "]" | "[" ws value ws ( "," ws value ws )* "]"
object  = "{" ws "}" | "{" ws member ws ( "," ws member ws )* "}"
member  = string ws ":" ws value
number  = "-"? ( "0" | [1-9] [0-9]* ) ( "." [0-9]+ )? ( [eE] [+-]? [0-9]+ )?
string  = '"' ( unescaped | escape )* '"'
unescaped = any scalar except '"', '\' and U+0000 to U+001F
escape  = '\' ( '"' | '\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' | 'u' hex hex hex hex )
hex     = [0-9a-fA-F]
ws      = ( U+0020 | U+0009 | U+000A | U+000D )*
```

So these are `invalid JSON` (STD3, rule 6): text after the value, a trailing comma, a comment, a byte order mark (U+FEFF is not `ws`), an empty text, a single-quoted string, a leading `+`, a leading zero (`01`), `NaN` and `Infinity`, and a raw control character inside a string. `"\ud83d"` matches the grammar; for the type `string` it fails rule 5 of section 17.5, with the path `$`. `{"skip":"\ud83d","name":"Ana"}` matches the grammar too, and it decodes into `{ name: string }` as `Ok`, because the walk never reads `skip`.

### 17.5 Decoding: the value

After the text check, `decode` walks the JSON value with the expected type `T`. The walk reads values in the order below, and the first error in that order is the result (STD3, rule 8).

**The order of the walk.** Depth first. Inside a value:

- a record or a payload: its fields in the order of the type (for an enum with payload, `kind` first); a missing field is found at its place in that order;
- an array, a set or a tuple: its elements in index order (for a tuple, the number of elements first);
- a `Map<string, V>`, `http.Headers` and the `Object` of `json.Value`: the members in the order of rule 4 below; a repeated key keeps the place of its first occurrence;
- a `Map<K, V>` with another key type: the pairs in index order, and in each pair the number of elements, then the key, then the value.

On one value the check of its kind comes first, then rules 5 and 6, then the other checks (STD3, rule 8).

**What the walk does not read.** The walk does not read an unknown member of an object, and it does not read a member when a later member of that object has the same key (the same text after the escapes are read). It reads every element of an array, so every pair of a `Map<K, V>`, also a pair whose key comes again later. It reads both members of `http.Headers` whose names differ only in case. A member that the walk does not read gives no error of this section, neither half of a surrogate pair nor a depth above 512; section 17.4 has checked its grammar.

**The rules** (STD3 rules 1 to 7, made exact):

1. **Fields.** A missing field is `null` for an optional field, the default for a field with a default (evaluated at the decode, as at a literal, VAL12 point 5), and the error `missing field` otherwise. A field is optional when its type, with the type arguments put in, is optional (STD3): with `type Box<T> = { value: T }`, `{}` is `{ value: null }` as `Box<int?>` and `missing field` at `$.value` as `Box<int>`. A field whose type is a generic type, such as `Box<T>` or `T[]`, is optional only when its type is written optional. A missing field of an optional type with a default other than `null` (`x: int? = 5`) takes the default, as at a literal (STD3). `encode` writes such a field also when its value is `null`, so the text decodes into the same value (section 17.3). An unknown member is ignored. For a repeated key the last value wins. This holds also for two pairs of a `Map<K, V>` with equal keys, and for two members of `http.Headers` whose names differ only in case.
2. **Whole numbers.** A field of `int`, `i8` to `i32` or `u8` to `u32` accepts a JSON number whose value, read as a `float` (the nearest `float`, ties to even), is whole and in the range of the type. `1`, `1.0` and `1e3` are accepted for `int`; `1.5` is `not a whole number`; `9007199254740993` reads as 2^53 and is `out of range for int`; `-0` is 0. An `i64` or `u64` field accepts the same JSON numbers with its own range, and also a string that matches `-?(0|[1-9][0-9]*)` and whose exact value is in the range; `"-0"` is 0. A string that does not match is `invalid digits`.
3. **Floats.** A `float` field accepts every JSON number, read as the nearest `float`: `1e400` is `Infinity`, `-1e400` is `-Infinity`, `-0` is `-0.0`. An `f32` field reads the number as a `float`, then converts it with `f32(x)` (NUM6) (CD-prelude-27). JSON `null` for a type that is not optional is an error, also for a `float`: a NaN that `encode` wrote as `null` does not decode into a `float`.
4. **Key order of a map.** The entries of a decoded `Map<string, V>` are in the ECMAScript order: first the keys that are the decimal text of a whole number from 0 to 2^32 - 2 without leading zeros, in rising numeric order; then the other keys in the order of their first occurrence in the text. Each key has the value of its last occurrence. `http.Headers` and the `Object` of `json.Value` use the same order. A map that is decoded and encoded again keeps the order of the decode.
5. **Surrogates.** A string that the walk reads and that holds half of a surrogate pair is the error `half of a surrogate pair`. A pair is a `\u` escape of a high surrogate (`D800` to `DBFF`) followed at once by a `\u` escape of a low surrogate (`DC00` to `DFFF`), and it is one scalar; every other `\u` escape of a surrogate (`D800` to `DFFF`) is half of a pair. The walk reads a string value where the type accepts a string (also the value of `kind` and the digits of an `i64` or a `u64`), and every key of a `Map<string, V>`, of `http.Headers` and of the `Object` of `json.Value`. The path is the path of the string, and for a key the path of its object. A key of a `Map<string, V>`, of `http.Headers` or of the `Object` of `json.Value` that holds half of a pair is an error of its object. It comes before the errors of the members of that object, because on one value rule 5 comes before the other checks (STD3, rule 8), and no later member replaces it. A key of a record that holds half of a pair names no field, so its member is unknown (rule 1). So every string that enters the program is well formed (STR1).
6. **Depth.** An array or an object that the walk reads at depth 513 or more is the error `nesting deeper than 512`, at its path. The value of the text has depth 1, and a value inside an array or an object of depth `d` has depth `d + 1`. The other cases of STD3 rule 6 are grammar errors (section 17.4).
7. **Order of members.** The members of an object are accepted in any order, also `kind`. The native readers find `kind` with one skip pass over the object, then read the payload fields (STD3). The skip pass gives the value of the last member `kind` (rule 1).

**By type.** The JSON that each type accepts, and the value it gives:

| Canoa type | Accepted JSON | Value |
| --- | --- | --- |
| `bool` | `true`, `false` | the same |
| `int`, `i8` to `i32`, `u8` to `u32` | a number (rule 2) | the whole number |
| `i64`, `u64` | a number or a string of digits (rule 2) | the whole number |
| `float`, `f32` | a number (rule 3) | the number |
| `string` | a string | the text (rule 5) |
| `char` | a string of exactly one scalar | the scalar; another length is `expected one character` |
| `Bytes` | a string of Base64 (RFC 4648, section 4) with padding: the length is a multiple of 4, `=` only at the end and at most two, the unused bits of the last group are zero, no other character | the bytes; any other string is `invalid Base64` (CD-prelude-28) |
| `T?` | `null`, or the JSON of `T` | `null`, or the value |
| record | an object (rules 1 and 7) | the record |
| enum without payload | the variant name as a string; for a raw-value enum, only a raw value: a string for `enum E: string`, a number by rule 2 for `enum E: int` | the variant; another value is `unknown variant` (CD-prelude-29) |
| enum with payload | an object with a member `kind` whose value is a string that names a variant, and the payload fields of that variant (rule 1) | the variant. Every error of the member `kind` has the path of `kind`: a missing `kind` is `missing field`, a `kind` that is not a string is `expected a string, found <F>`, and a `kind` that names no variant is `unknown variant` (STD3, rule 7) |
| `T[]` | an array | the elements in order |
| `Set<T>` | an array | the elements, added in index order; a repeated value keeps its first position |
| tuple of `N` parts | an array of exactly `N` elements | the tuple; another length is `expected N elements, found M` |
| `Map<string, V>` | an object | the entries in the order of rule 4 |
| `Map<K, V>`, other `K` | an array of arrays of exactly 2 elements | each pair set in index order, as by `m.set(key, value)` |
| `http.Headers` | an object whose member values are strings | each member set in the order of rule 4, as by `headers.set(name, value)` (section 19.2) |
| `Error` | an object, read as a record `{ name: string, message: string }` (rules 1 and 7; the walk reads `name`, then `message`) | the `Error` with that `name` and that `message` |
| `json.Value` | any JSON | section 17.7 |

### 17.6 `JsonError`

`JsonError` is `{ message: string, path: string }` (STD3). Its message is one of the texts below, and its path names the value where the walk found the error (CD-prelude-30).

**Path.** A path starts with `$`, the whole value. Each step down adds:

- `.name` for a field of a record or of a payload, and for `kind`;
- `[i]` for an element of an array, a set or a tuple, and for a pair of a `Map<K, V>`; then `[0]` for the key of the pair and `[1]` for its value;
- `["key"]` for a member of a `Map<string, V>`, of `http.Headers` or of the `Object` of `json.Value`, with the key written as `encode` writes a string.

A missing field has the path of the field: `$.user.name`. Every error of the member `kind` of an enum with payload has the path of `kind`: `$.shape.kind` (STD3, rule 7). `invalid JSON` has the path `$`.

**Messages.**

| Message | When |
| --- | --- |
| `invalid JSON` | the text fails the grammar of section 17.4; the path is `$` |
| `expected <E>, found <F>` | the JSON value has the wrong kind for the type |
| `missing field` | rule 1 |
| `not a whole number` | rule 2 |
| `out of range for <type>` | rule 2; `<type>` is the Canoa name of the type (`int`, `u8`, `i64`) |
| `invalid digits` | rule 2, a string for `i64` or `u64` |
| `expected one character` | a `char` |
| `expected <N> elements, found <M>` | a tuple, or a pair of a `Map<K, V>` (`N` is 2) |
| `unknown variant <V>` | an enum; `<V>` is the JSON value as `encode` writes it: `unknown variant "Squre"`, `unknown variant 7`; for an enum with payload, the path is the path of `kind` |
| `invalid Base64` | a `Bytes` |
| `half of a surrogate pair` | rule 5 of section 17.5; the path of the string, or for a key the path of its object |
| `nesting deeper than 512` | rule 6 of section 17.5; the path of the array or the object |
| `invalid UTF-8` | `request.json<T>()` or `response.json<T>()` with a body that is not UTF-8 (section 19.3); the path is `$` |

`<F>` is one of `null`, `a boolean`, `a number`, `a string`, `an array`, `an object`. `<E>` comes from the expected type:

| Expected type | `<E>` |
| --- | --- |
| `bool` | `a boolean` |
| `int`, `float`, the fixed-width types except `i64` and `u64`; an `int` raw-value enum | `a number` |
| `i64`, `u64` | `a number or a string` |
| `string`, `char`, `Bytes`; an enum without payload that is not an `int` raw-value enum | `a string` |
| `T[]`, `Set<T>`, a tuple, `Map<K, V>` with a key type that is not `string`, a pair | `an array` |
| a record, an enum with payload, `Map<string, V>`, `http.Headers`, `Error` | `an object` |

For `T?` the expected text is the text of `T`.

```canoa
// users.cn
import * as json from "std:json"

type User = { id: int, name: string, email?: string }

export fn main() {
  const good = json.decode<User[]>("[{\"id\":1,\"name\":\"Ana\"}]")
  print(good)    // Ok([{ id: 1, name: "Ana", email: null }])
  const bad = json.decode<User>("{\"id\":1.5,\"name\":\"Bo\"}")
  print(bad)     // Err({ message: "not a whole number", path: "$.id" })
  print(json.encode({ name: "Ana", age: 31 }))   // {"name":"Ana","age":31}
}
```

A generic type is read and written with its type arguments put in (STD3):

```canoa
// box.cn
import * as json from "std:json"

type Box<T> = { value: T }

export fn main() {
  const b: Box<int?> = { value: null }
  print(json.encode(b))                              // {}
  print(json.decode<Box<int?>>("{}"))                // Ok({ value: null })
  print(json.decode<Box<int?>>("{\"value\":null}"))  // Ok({ value: null })
  print(json.decode<Box<int>>("{}"))                 // Err({ message: "missing field", path: "$.value" })
  print(json.decode<Box<int>>("{\"value\":null}"))   // Err({ message: "expected a number, found null", path: "$.value" })
}
```

### 17.7 `json.Value`

`json.Value` is the enum of `std:json` for JSON of unknown shape (STD3). The row `ts-any` of SYN14 names it. Its declaration (Appendix B.1) has the key `json.Value`, the key of its codec (section 2.2, point 1):

```canoa
@intrinsic("json.Value")
export enum Value {
  Null,
  Bool(value: bool),
  Number(value: float),
  String(value: string),
  Array(items: Value[]),
  Object(fields: Map<string, Value>),
}
```

`Value` has its own codec, not the codec of an enum with payload (CD-prelude-31):

- **Decode** accepts any JSON: `null` gives `Null`, `true` and `false` give `Bool`, a number gives `Number` with the nearest `float`, a string gives `String`, an array gives `Array`, an object gives `Object` with the keys in the order of rule 4 and the last value of each key. Its only errors are those of rules 5 and 6 of section 17.5.
- **Encode** writes the JSON that the value holds: `Number` by the `float` row of section 17.3 (a NaN and the infinities as `null`), `Object` with the keys in insertion order.

`Value` is `Equatable`, `Display` and `Json`; it is not `Hashable` and not `Comparable` (TYP7, enum with payload). Its text is the text of an enum (STR7): `Object(Map { "a": Number(1) })`.

```canoa
import * as json from "std:json"

fn countKeys(value: json.Value): int {
  return match (value) {
    .Object(fields) => fields.size,
    .Array(items) => items.length,
    _ => 0,
  }
}
```

### 17.8 The codecs on each target

The target chapters hold the generated code. In short (STD3):

- **TypeScript, `encode`.** When the memory shape of the type is its wire shape (no type parameter of the enclosing declaration, `Map`, `Set`, `i64`, `u64`, `char`, `Bytes`, `Error`, `http.Headers`, `json.Value`, field of an optional type with a default other than `null`, `public` record type with an optional field, or `public` type with a field whose native name is not its Canoa name (MOD5) inside; STD3), `encode` is `JSON.stringify(value)`: the fast path. A `public` record type with an optional field leaves the fast path: a TypeScript host may leave out the key of that field, and a key that Canoa code sets later comes last (`interop.md`, section 9.5, May 9). A `public` type with a field `user_name` leaves it too: its object has the key `userName`, and the text has the Canoa name. `JSON.stringify` already writes a NaN and the infinities as `null`, `-0` as `0`, and leaves out a field that is `undefined`. A `null` at the top level is written as `null` (TGT2, `null` rule 7). A type that holds a `Map`, `http.Headers` or `json.Value` is written by the derived writer, with a small text writer of the runtime, never through an object, so the keys of a `Map<string, V>`, the names of `http.Headers` and the keys of the `Object` of `json.Value` stay in insertion order. This is the `Text` path. A type that holds a type parameter of the enclosing declaration takes the `Text` path too, because it is the one path that is right for every type argument: on the `Value` path a `Map` argument would lose the order of its keys. A type that holds an `Error`, and no type parameter, `Map`, `http.Headers` or `json.Value`, is converted by the generated function, whose part for `Error` writes `name`, then `message`. Every other type is converted by a generated function, then given to `JSON.stringify`. These two cases are the `Value` path. Lowering chooses the path at each call of `encode` and of `Response.json` (section 19.3), from the type of the value with its type arguments put in (STD3; `../toolchain/ir.md`, section 8.3.4).
- **TypeScript, `decode`.** Two parts, in this order. `JSON.parse` checks the grammar of section 17.4: its `SyntaxError` is the error `invalid JSON`. Then one generated function for the type walks the parsed value in the order of section 17.5, checks every value that it reads, and builds every record again with its literal (one object shape; `null` becomes `undefined`; unknown keys are dropped). The walk tests each string that it reads with `isWellFormed()` (section 17.5, rule 5), unless the text holds no escape `\u` whose first hex digit is `d` or `D`. It tests the depth (section 17.5, rule 6) only where the type can reach a depth above 512 (a recursive type, `json.Value`). Nesting that passes a limit of the engine inside `JSON.parse` is the limit of G10, point 8.
- **Rust, Swift, Kotlin.** A typed writer and reader with no reflection and no proc macro. The derived code is IR (TOOL2); it calls a native writer and reader of the runtime (`writeQuoted`, `writeInt`, `expectKey`, `readString`, `readInt`), and no loop over characters comes from the IR. The reader makes one pass and gives the error of STD3, rule 8:
  - It checks the grammar of the whole text while it reads, and it makes the checks of rules 5 and 6 of section 17.5 on the values that it reads.
  - After an error it returns plain values and reads on to the end of the text. So a text that is not JSON gives `invalid JSON` also after another error.
  - It keeps, for each object, the result of each field and member until the object ends. A later member with the same key replaces the earlier result, also an error (section 17.5, rule 1). The error of a key that holds half of a pair is an error of the object, so no later member replaces it (section 17.5, rule 5).
  - After an error it still reads each member of an enclosing object with its type, because a later member can replace the member with the error or hold an error that comes first.
  - Inside an array it may read the elements after the first element with an error with the grammar check only, because index order is text order. It still counts them for a tuple and for a pair of a `Map<K, V>`.
  - The skip pass for `kind` (section 17.5, rule 7) gives the value of the last member `kind`. It reads only that last member. The reader skips the object after an error of the object or of `kind`, and after a `kind` that names no variant (`../toolchain/ir.md`, sections 7.4 and 8.3.4).
  - It skips an unknown member with the grammar check only, without recursion and with no limit of depth, as `JSON.parse` does. An array or an object that it reads at a depth above 512 gives the error of rule 6; the reader keeps that error and skips the rest of the value in the same way.

  So `invalid JSON` wins over every other error, and of the other errors the first in the order of STD3, rule 8 is the result.

- **Generic types** (STD3). A field whose type is a type parameter is written only when its value is not `null`: TypeScript tests `!== undefined`, Kotlin `!= null`, Rust calls `cn_is_null` of the runtime trait, and Swift reads `cnIsNull` of the runtime protocol. The reader keeps a flag for "the key was read" and reads a missing key from an absent member, which gives `null` for an optional type argument and `missing field` for any other (`../toolchain/ir.md`, section 8.3.4).

## 18. `std:time`, `std:env`, `std:process`, `std:html`

### 18.1 `std:time`

Four targets. The declarations are in `std/time.canoa` (Appendix B.2).

| Key | Signature | Meaning | Cost |
| --- | --- | --- | --- |
| `time.now` | `fn now(): int` | The wall clock: whole milliseconds since 1970-01-01T00:00:00Z, rounded down. It can go backward when the system clock is set. | `O(1)` |
| `time.monotonic` | `fn monotonic(): float` | A clock in milliseconds, with a fraction, that never goes backward inside one process. Its origin is fixed by the runtime when the process starts; only differences are meaningful. | `O(1)` |
| `time.sleep` | `async fn sleep(ms: int)` | The current task waits until at least `ms` milliseconds have passed on the clock of `monotonic` (CD-prelude-32); other tasks of the isolate can run meanwhile (ASY2). | the wait |

- `sleep(ms)` with `ms <= 0` does not wait, but it is still an `await`: other ready tasks can run before the task goes on (ASY2; CD-prelude-32).
- Every `ms` up to `int.MAX` waits that long. A runtime whose native timer has a smaller limit (the 2^31 - 1 milliseconds of `setTimeout`, the `UInt64` nanoseconds of Swift) waits in several steps (CD-prelude-32).
- The values of `now` and `monotonic` enter from outside (G10, point 11).

Calendars and time zones are **[next]** (STD4). A text of a date is not in 0.1.

```canoa
import * as time from "std:time"

export async fn main() {
  const start = time.monotonic()
  await time.sleep(20)
  const elapsed = time.monotonic() - start
  print(elapsed >= 20.0)      // true
}
```

### 18.2 `std:env`

Rust, Swift, Kotlin, and TypeScript on a server platform (`node`, `bun`, `deno`) (STD4). The declarations are in `std/env.canoa` (Appendix B.3).

| Key | Signature | Meaning | Cost |
| --- | --- | --- | --- |
| `env.get` | `fn get(name: string): string?` | The value of the environment variable `name` at the time of the call, or `null` when it is not set. | `O(n)` |

- `get` gives `null` when the variable is not set, and for a name that is empty or holds `=` or U+0000. The test of the name comes first on every target (CD-prelude-33).
- `get` gives every other value as a `string`, also a value that is not valid text. Each invalid sequence becomes U+FFFD, so the string is well formed (STR1; STD4). Bytes that are not UTF-8 are invalid, and so is an unpaired surrogate in a value on Windows. On Linux, Rust, Swift, Node and Bun give the same text: each maximal invalid part of the bytes becomes one U+FFFD. So `61 FF 62` gives `a`, U+FFFD, `b`, and `61 ED A0 80 62` gives `a`, three U+FFFD, `b`. The JVM decodes the environment when it starts, with the charset of the locale. Under a UTF-8 locale an encoded surrogate (`ED A0 80`) gives one U+FFFD. Under the locale `C` or `POSIX` each byte above 0x7F becomes U+FFFD, also in valid text. Under a locale with another charset the JVM decodes the bytes with that charset. Deno refuses such a value (`Deno.errors.InvalidData`), and `get` gives `null` there (CD-prelude-33).
- When the platform refuses the access (Deno without the permission `--allow-env`), the native exception is the trap `foreign exception` (ERR2, ERR5) (CD-prelude-33).
- The value enters from outside (G10, point 11), so the results above may differ between targets. No conformance case reads such a value.

### 18.3 `std:process`

The targets of `std:env` (STD4). The declarations are in `std/process.canoa` (Appendix B.4).

| Key | Signature | Meaning and traps | Cost |
| --- | --- | --- | --- |
| `process.exit` | `fn exit(code: int): never` | Flushes standard output (STR7), ends the program at once with the exit status `code`, and abandons the tasks that are alive (ASY6). Traps with `conversion out of range` when `code` is outside 0 to 255 (STD4). | `O(1)` |
| `process.args` | `fn args(): string[]` | The arguments of the program, in order: the list that `main` receives as its parameter (MOD3; `execution.md`, section 3.3, CD-execution-7). Each call gives a new array. | `O(n)` |

- The list is the list of `execution.md`, section 3.3: it does not hold the path of the program, the runtime (`node`, `bun`, `deno`) or the script, and each invalid sequence of an argument becomes U+FFFD, by the rule of `env.get` (section 18.2; `execution.md`, section 3.3).
- The start function `cn_main` keeps the list in the runtime, and `args()` reads it. In a build unit that runs without `cn_main` (a library) `args()` is `[]` on every target, and in a test program it is `[]` too (`execution.md`, CD-execution-51) (CD-prelude-34).
- `exit` in a library ends the whole host process; `canoa check` gives no warning for it.

```canoa
import * as process from "std:process"

export fn main(args: string[]): int {
  if (args.length == 0) {
    print("usage: greet <name>")
    process.exit(2)
  }
  print(`hello, ${args[0]}`)
  return 0
}
```

### 18.4 `std:html`

Four targets. The declarations are in `std/html.canoa` (Appendix B.5).

| Key | Signature | Meaning | Cost |
| --- | --- | --- | --- |
| `html.escape` | `fn escape(text: string): string` | `text` with each of five scalars replaced by its entity, and every other scalar as itself (CD-prelude-35). | `O(n)` |

| Scalar | Written as |
| --- | --- |
| `&` | `&amp;` |
| `<` | `&lt;` |
| `>` | `&gt;` |
| `"` | `&quot;` |
| `'` | `&#39;` |

- The result is safe as the content of an element and as an attribute value in double or single quotes. It is not safe in an attribute without quotes, in a URL, in `<script>` or in `<style>`.
- `escape` scans the text one time. When no scalar needs a change, the result is the input itself, with no new string.
- In append position (a template hole, `+=` on a builder, `TextWriter.write`) `escape` writes into the buffer of the caller and makes no string (STD4, STR4).

```canoa
import * as html from "std:html"

fn item(title: string): string {
  return `<li>${html.escape(title)}</li>`
}
```

## 19. `std:http`

`std:http` has three parts (STD4, C-6): the types on four targets, the client `fetch` on TypeScript, and the server `serve` on Rust. The declarations are in `std/http.canoa` (Appendix B.6).

```canoa
import * as http from "std:http"
```

### 19.1 The types

```canoa
type Request = { method: string, path: string, query: string, headers: Headers, body: Bytes }
type Response = { status: int, headers: Headers, body: Bytes }
enum HttpErrorKind { Network, Timeout, InvalidUrl }
type HttpError = { kind: HttpErrorKind, message: string }
type FetchOptions = { url: string, method?: string, headers?: Headers, body?: Bytes, timeoutMs?: int }
type ServeOptions = { port: int, host?: string, maxBodyBytes?: int }
```

The two option records of STD4 get the names `FetchOptions` and `ServeOptions`, so that a signature of `std` holds no inline record type (CD-prelude-36). A literal with the expected type builds them: `http.fetch({ url: "/api/users" })`.

`Request` and `Response` are records: a program can build them with literals, for example in a test of a handler. They are `Equatable` and `Json`. They are not `Display`, because `Bytes` has no text (TYP7). `HttpError` is `Equatable`, `Display` and `Json`.

**A `Request` that `serve` builds** (CD-prelude-37). `t` is the request target as received (RFC 9112, section 3.2). No part is decoded: percent escapes stay as they are.

- `method`: the method as received (`GET`, `POST`), not changed.
- `path` and `query`:
  1. When `t` starts with `/` (the origin form), `path` is `t` up to its first `?` or its end, and `query` is the text after that `?`, or `""` when `t` has no `?`.
  2. When `t` starts with a scheme and `://`, as `http://` (the absolute form), the scheme and the authority (up to the first `/`, `?` or the end) are removed, and the rest gives `path` and `query` by step 1; `path` is `/` when the rest gives an empty path.
  3. Otherwise (the asterisk form `*`, the authority form of `CONNECT`), `path` is `t` and `query` is `""`.
  4. A fragment is not legal in a request target. The text from the first `#` on is removed before step 1.
- `headers`: one entry for each header name, with the name in lower case. The entries are in ascending order of their names, compared scalar by scalar (STR5); the values of a name that occurs more than once are joined with `", "` in the order received. This is also the order of a `Response` of `fetch` (section 19.4, step 4).
- `body`: the whole body (bodies are buffered, STD4).

### 19.2 `Headers`

`Headers` is an opaque type of `std:http` with entries `(name, value)` of two strings, in insertion order (STD4). A name occurs at most one time. Names compare without case: two names are equal when they are equal after each ASCII letter `A` to `Z` is mapped to `a` to `z`; other scalars compare exactly (CD-prelude-38).

| Key | Signature | Meaning | Cost | Ownership |
| --- | --- | --- | --- | --- |
| `http.headers.construct` | `Headers(entries: [string, string][] = [])` | A `Headers` with each entry set in order, as by `set`. | `O(m)` | new; consuming (`entries`) |
| `http.headers.get` | `h.get(name: string): string?` | The value of `name`, or `null`. | `O(1)` | - |
| `http.headers.set` | `h.set(name: string, value: string)` | Sets the value of `name`. A present name keeps its position and its first spelling, and gets the new value; a new name goes to the end. | `O(1)*` | `&self` |
| `http.headers.entries` | `h.entries(): [string, string][]` | The entries in insertion order, with the names as stored. | `O(n)` | new |

- `Headers` is `Equatable`, `Display` and `Json` by the row `Headers` (STD4) of the table of TYP7. `Headers` is not `Hashable` and not `Comparable` (TYP7).
- Two `Headers` values are equal when they have the same names (compared without case) and an equal value for each name; order and spelling are ignored (CD-prelude-38).
- Its text is `Headers { "content-type": "text/html" }`, with the names as stored, in insertion order (STR7); an empty `Headers` prints `Headers {}` (`numbers-and-text.md`, section 13).
- Its JSON form is an object (section 17.3).
- `Headers` does not check names or values; `fetch` and `serve` do (sections 19.4, 19.5).
- A header that repeats (`Set-Cookie`) is **[next]** (STD4). `has` and `delete` are not in 0.1.

### 19.3 Helpers of `Request` and `Response`

| Key | Signature | Meaning | Cost |
| --- | --- | --- | --- |
| `http.response.text` | `Response.text(status: int, text: string): Response` | A response with the body `text` in UTF-8 and the header `content-type: text/plain; charset=utf-8`. | `O(n)` |
| `http.response.html` | `Response.html(status: int, text: string): Response` | The same with `content-type: text/html; charset=utf-8`. | `O(n)` |
| `http.response.json` | `Response.json<T extends Json>(status: int, value: T): Response` | A response with the body `json.encode(value)` in UTF-8 and `content-type: application/json`. | `O(t)` |
| `http.request.text` | `request.text(): string?` | `string.fromUtf8(request.body)`: the body as text, or `null` when it is not UTF-8. | `O(n)` |
| `http.request.json` | `request.json<T extends Json>(): Result<T, json.JsonError>` | `json.decode<T>` of the body text. A body that is not UTF-8 gives `Err({ message: "invalid UTF-8", path: "$" })`. | `O(n)` |
| `http.response.text.read` | `response.text(): string?` | `string.fromUtf8(response.body)`: the body as text, or `null` when it is not UTF-8. | `O(n)` |
| `http.response.json.read` | `response.json<T extends Json>(): Result<T, json.JsonError>` | `json.decode<T>` of the body text. A body that is not UTF-8 gives `Err({ message: "invalid UTF-8", path: "$" })`. | `O(n)` |

The header names and values of the helpers, and the error `invalid UTF-8` with the path `$` of `request.json` and `response.json`, are fixed text (CD-prelude-39). Each result is a new value; `value` is read-only.

A static function and a method of `Response` share the names `text` and `json` (STD4). The call form chooses first (SYN12), then the number of arguments (section 2.2, point 7). Each has its own key, and each emitter maps the key to its own native name (STD2).

### 19.4 The client: `fetch`

TypeScript only, on every platform (STD4, C-6).

| Key | Signature | Cost |
| --- | --- | --- |
| `http.fetch` | `async fn fetch(options: FetchOptions): Result<Response, HttpError>` | the network |

`fetch` is the platform `fetch`. It works in these steps (CD-prelude-40):

1. **URL.** On the platform `browser` a relative URL is resolved against the base URL of the document, as the platform `fetch` does. On a server platform a relative URL is not legal. A URL that cannot be parsed, that is relative on a server platform, or whose scheme is not `http` or `https`, gives `Err` with the kind `InvalidUrl`, and nothing is sent.
2. **Timeout.** With `timeoutMs` absent there is no timeout. With `timeoutMs <= 0` the result is `Err` with the kind `Timeout`, and nothing is sent. Otherwise, when the whole response (status, headers and body) has not arrived `timeoutMs` milliseconds after the call, the request is aborted and the result is `Err` with the kind `Timeout`. A `timeoutMs` above the limit of `setTimeout` (2^31 - 1) is waited in several steps, as in `time.sleep` (section 18.1).
3. **Request.** The method is `options.method`, or `GET` when it is absent. The headers are the entries of `options.headers`, with the names as stored. The body is `options.body`, or no body when it is absent. Redirects are followed as the platform does by default.
4. **Response.** A response with any status, also 4xx and 5xx, is `Ok(Response)` (STD4). Its headers are the entries that the iteration of the platform `Headers` gives: the names in lower case, in ascending order of the names (the "sort and combine" of the Fetch standard); the values of a name that occurs more than once are joined with `", "` in the order received, also for `set-cookie`. Its body is the whole body.
5. **Failure.** Every other failure (no connection, a name that does not resolve, a refused request, an invalid header name or value, a body with `GET`) is `Err` with the kind `Network`.

The `message` of an `HttpError` is `invalid URL` for the kind `InvalidUrl` and `timeout` for the kind `Timeout`. For the kind `Network` it is the text of the platform, and it can differ between platforms (G10, point 11). The kind is fixed by the steps above.

```canoa
// client.cn: a ts target with the platform browser
import * as http from "std:http"

type User = { id: int, name: string }

async fn loadUsers(): Result<User[], Error> {
  const response = try await http.fetch({ url: "/api/users", timeoutMs: 5000 })
  if (response.status != 200) {
    return .Err(Error(`The server answered ${response.status}.`))
  }
  return .Ok(try response.json<User[]>())
}
```

`fetch` on Rust, Swift and Kotlin is **[next]** (STD4); until then an `extern async fn` serves a native client (FFI2). Its parameters and its result are types of the project, not types of `std:http`, because in 0.1 no type of a `std` module crosses the boundary (FFI9, rule 6).

### 19.5 The server: `serve`

Rust only, in the Rust runtime: hyper on one current-thread tokio runtime (STD4, ASY3).

| Key | Signature | Cost |
| --- | --- | --- |
| `http.serve` | `async fn serve(options: ServeOptions, handler: async (request: Request) => Response): Result<void, HttpError>` | the network |

`serve` returns `Result<void, HttpError>` (STD4). It works in these steps:

1. **Options.** A `port` outside 0 to 65535 traps with `conversion out of range` (STD4, ERR2), and a negative `maxBodyBytes` with `invalid argument`.
2. **Bind.** The server listens on `host` (default `"0.0.0.0"`, every interface) and `port`. `host` is an address in text form (`"127.0.0.1"`, `"::1"`) or a name that the system resolves (`"localhost"`); the runtime binds as Rust `TcpListener::bind((host, port))` does, on the first address that it can bind (CD-prelude-41). When it cannot listen (the port is in use, no permission, a host that does not resolve to an address of the machine), `serve` returns `Err` with the kind `Network` (STD4), and the `message` is the text of the platform (G10, point 11).
3. **Serve.** Otherwise `serve` serves until the program ends, and in 0.1 it never returns (STD4). It accepts connections with HTTP/1.0 and HTTP/1.1 only, and keeps connections alive as hyper does (CD-prelude-41).
4. **Each request.** The runtime builds a `Request` (section 19.1), starts the handler in its own task of the isolate (`execution.md`, section 7.10), awaits its `Response`, and writes it. The body is buffered. The runtime writes the headers of the `Response` in insertion order, except `content-length` and `transfer-encoding`: hyper writes `content-length` from the body. hyper adds the header `date` when the `Response` has none (CD-prelude-42).
5. **A trap in the handler**: the runtime flushes standard output, writes the line of the trap to standard error, and answers with status 500, the body `internal error` and the header `content-type: text/plain; charset=utf-8`. The server goes on with the next request (ERR3, point 3), and the trap does not change the exit status (`execution.md`, CD-execution-41 and CD-execution-42; CD-prelude-42).
6. **A response that cannot be written** is a trap in the handler, with the steps of step 5: a status outside 200 to 599 is the trap `conversion out of range`; a header name that is not a token of RFC 9110, or a value with a control character other than a tab, such as U+000D, U+000A or U+0000, is the trap `invalid argument` (the kinds of ERR2; CD-prelude-42). A status from 100 to 199 is no final response (RFC 9110), so a handler cannot give it.
7. **Limits** (CD-prelude-49). A client cannot hold memory or a connection without end, and a request that passes a limit never reaches the handler:
   - A body of more than `maxBodyBytes` bytes gets the status 413 with the body `body too large`, and the connection closes. The default is 2,097,152 (2 MiB). A length that the client names in `content-length` is tested before the body is read.
   - The server closes a connection when the head of a request does not arrive whole in 30 seconds. The time also runs between two requests of one connection.
   - When no part of a body arrives for 30 seconds, the answer is the status 408 with the body `timeout`, and the connection closes.
   - A body that ends early, or that is not legal chunked coding, gets the status 400 with the body `invalid body`, and the connection closes.
   - After the last response of a connection the server closes its side, then drops what the client still sends until the client closes, for at most 30 seconds. So a client that sends its whole body before it reads gets the answer 413, and not a reset of the connection (RFC 9112, section 9.6).
   - The server closes a connection when the client reads no part of a response for 30 seconds.
   - hyper answers a head that is too large with 431 or 414, and a head that is not HTTP with 400.
   - The time that a handler takes has no limit.

- The handler is a parameter of function type that is not only called: it is kept (VAL7).
- Handlers of several requests are tasks of one isolate: each runs alone between two `await`s (ASY2), and they share the module state (VAL8).
- No streaming, no WebSocket, no TLS (STD4), and no HTTP/2 (step 3). A server on several isolates is **[next]** (STD4, ASY4).
- Nothing can cancel the server in 0.1; `process.exit` ends it (ASY6).
- Lab L3, the first task of M5, confirms this rule or changes it (STD4).

```canoa
// api/src/main.cn: a rust target
import * as http from "std:http"
import * as html from "std:html"

type Todo = { id: int, title: string, done: bool }

let todos: Todo[] = []

async fn handle(request: http.Request): http.Response {
  if (request.method == "GET" && request.path == "/todos") {
    return http.Response.json(200, todos)
  }
  if (request.method == "POST" && request.path == "/todos") {
    match (request.json<Todo>()) {
      .Ok(todo) => {
        todos.push(todo)
        return http.Response.json(201, todos.last())
      }
      .Err(error) => { return http.Response.text(400, error.message) }
    }
  }
  if (request.path == "/") {
    return http.Response.html(200, `<h1>${html.escape("Todos & more")}</h1>`)
  }
  return http.Response.text(404, "not found")
}

export async fn main(): int {
  match (await http.serve({ port: 8080 }, handle)) {
    .Ok(_) => { return 0 }
    .Err(error) => {
      print(`cannot listen: ${error.message}`)
      return 1
    }
  }
}
```

**On TypeScript, Swift and Kotlin** the handler has the same function type, `async (request: Request) => Response`, and hand-written host code serves it (STD4). In 0.1 no type of a `std` module crosses the boundary (FFI9, rule 6). So the host code calls a `public` function of the project that takes and returns `public` types, and that function calls the handler (STD4). In this sample the module `handler.cn` exports the function `handle` of the sample above, and the host code calls `serveOne` for each request:

```canoa
// api/src/host.cn: a ts, swift or kotlin target
import * as http from "std:http"
import { handle } from "./handler"

public type HostRequest = { method: string, path: string, query: string, headers: [string, string][], body: Bytes }
public type HostResponse = { status: int, headers: [string, string][], body: Bytes }

public async fn serveOne(request: HostRequest): HostResponse {
  const response = await handle({
    method: request.method,
    path: request.path,
    query: request.query,
    headers: http.Headers(request.headers),
    body: request.body,
  })
  return { status: response.status, headers: response.headers.entries(), body: response.body }
}
```

## 20. What comes later

**[next]** for `std` (STD4, ROAD):

- `std:http`: `serve` on TypeScript (Node, Bun, Deno) first (C-6); then `serve` on Swift and Kotlin; `fetch` on Rust, Swift and Kotlin; a server on several isolates (ASY4); streaming; repeated headers.
- `std:fs`, `std:regex`, `std:bytes`, `std:crypto` with `randomUUID()` for a UUID, `std:async`, `std:random` (STD1 rule 11), and `std:io` (standard input by lines, output with no line feed, on the targets of `std:env`).
- The types of `std` modules at the boundary (FFI9, rule 6): their native names on each target, and a row for `Headers`.
- Calendars and time zones in `std:time`.
- A JSON wire form of `void` in `std:json`: `Ok()` as `{"kind":"Ok"}` (STD3; section 17.2).

**[later]** for `std` (STD4): `std:collections` (a deque, a heap, a sorted map), `std:bigint` and `std:decimal`, each with the native type where the target has one (STD2).

**[next]** in the prelude: selection views that build no array, and views of the `string` results that are a part of the receiver (VAL11); `Task.race`, cancellation and timeouts (ASY4); a scanner type for strings, `s.scanner()` (STR2); the `Math` functions `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `expm1` and `log1p` (NUM2); in a generic body, the members of section 8.2, point 10 on a collection whose element or value type is a type parameter that can be bound to an optional type, with a flatten in Rust and Swift (TYP4).

**Not in 0.1**, with no stage in the decisions (section 1, "Stage marks"): the set operations of ECMAScript 2025, `Map.groupBy` and `Object.groupBy`, classification of a `char`, bit counting on the fixed-width types, ranges of other types, `x.toString(radix)`, `toPrecision` and `toExponential`, JSON with indentation, more members of `TextWriter`, `has` and `delete` of `Headers`, and a text of a date. The prelude and `std` of 0.1 have exactly the names of sections 3 to 19 (STD1).

**The names of the POC** that are not TypeScript names are not in 0.1, with no stage (STD1): `insert`, `removeAt`, `zip`, `groupBy`, `sum`, `distinct`, `chunks`, `getOrPut`, `takeIf`, `memoize`, `checkedAdd` and `floorDiv`. The table of section 15 has no row for them, because they are not TypeScript names. A form that a TypeScript developer already writes serves each need:

| POC name | Canoa form |
| --- | --- |
| `insert`, `removeAt` | `xs.splice(i, 0, x)`, `xs.splice(i, 1)` |
| `zip` | `xs.map((x, i) => [x, ys[i]])`, or a loop |
| `groupBy` | a loop with `m.get(k)` |
| `sum` | `xs.reduce((a, b) => a + b, 0)` |
| `distinct` | `Set(xs).values()` |
| `chunks` | a loop with `slice` |
| `getOrPut` | `m.get(k)` with `??`, and `m.set(k, v)` |
| `takeIf` | a conditional expression |
| `memoize` | a `Map` in module state |
| `checkedAdd` | `int` arithmetic, which traps (NUM1) |
| `floorDiv` | `Math.floor(a / b)` |

A name of this chapter that is not a TypeScript name and that no decision names keeps its row in section 21 (for example CD-prelude-20 and CD-prelude-43).

**[no]:** `std:math`. `Math` stays in the prelude until a function needs a module (STD4).

## 21. Index of the chapter decisions

Each row is a gap in the decisions that this chapter fills. A later decision replaces the row. A removed row keeps its ID, and no other rule takes the ID. A ratified row names the decision that now holds its rule.

| ID | Rule | Section |
| --- | --- | --- |
| CD-prelude-1 | The declaration files are the ten files of section 2.1 under `crates/canoa_check/prelude/`, embedded with `include_str!`; each `std` module has one identity. | 2.1 |
| CD-prelude-2 | The eight additions of the prelude dialect are legal only in a declaration file (SYN12), which step 1 knows by `FileId::is_declaration`. In a user file each addition gives one diagnostic: the error of the user rule that covers the form, else "only the prelude text can use this form". | 2.2 |
| CD-prelude-3 | The constraints `AnyNumber`, `AnyWhole` and `Joinable` exist only in declaration files. Constraints join with `&`, as in user code (TYP7). | 2.2 |
| CD-prelude-4 | A key has the form `<owner>.<name>[.<variant>]`; the list of intrinsics is the set of keys of the appendices; a key never changes after a release. | 2.3 |
| CD-prelude-5 | A name that a module declares or imports hides the prelude name; methods are never hidden. | 2.4 |
| CD-prelude-6 | Of the intrinsics, only `string(x)`, `toFixed`, `join` and `html.escape` have a native append form. | 2.5 |
| CD-prelude-7 | Ratified: now STR7. `print` ignores an error of the native write, also at a flush, and never traps. | 3.1 |
| CD-prelude-8 | A call stands directly in a `test` block when its nearest enclosing function, lambda or `test` block is that block (the same rule as CD-execution-45). | 3.2 |
| CD-prelude-9 | Ratified: now MOD4. `assert` has an optional `message`. The message of a failure directly in a test is `message`, or `assertion failed` without one; for `assertEqual` it is `expected <E>, got <A>` with the nested text of STR7. Outside that case the message is not written. | 3.2 |
| CD-prelude-10 | `trap` writes its message as it is; the first line ends at the first line feed (the same rule as CD-execution-26). | 3.3 |
| CD-prelude-11 | `int.MIN`, `int.MAX`, `float.MAX`, `float.EPSILON` and `isFinite` exist. | 4.2, 4.3 |
| CD-prelude-12 | `Math` has exactly the eight constants, `abs`, `sign`, `min` and `max` on every number type, `floor`, `ceil`, `trunc`, `round`, `sqrt`, and the functions of G10, point 3 (`hypot` with two arguments). | 4.5 |
| CD-prelude-13 | `string.fromUtf8` keeps a byte order mark. | 6 |
| CD-prelude-14 | Removed: STR3 makes `replaceAll` read the `$` patterns as TypeScript does, and STD1 lists the empty search text. | 6, 15.2 |
| CD-prelude-15 | Removed: VAL4 already makes `findLast` a new value, because 0.1 has only the projections that VAL4 lists. | 8.1 |
| CD-prelude-16 | Ratified: now ERR2. A comparator that a target finds inconsistent traps only with `invalid argument`. | 8.2 |
| CD-prelude-17 | Ratified: now TYP4. The one-`null` rule of TYP4 holds for every member of `Array`, `Map` and `Set` that returns `T?` or `V?`; on an optional element type the result type is the element type, and the rules of TYP4 for a type parameter written `T?` do not apply to these members. | 8.2 |
| CD-prelude-18 | `join` exists for the element types of `Joinable`. | 8.2 |
| CD-prelude-19 | Range bounds are `int`, and `Range` is a type name of user code; a stride that leaves the range of `int` traps with `integer overflow`. The trap `invalid argument` of `step(n)` with `n <= 0` is ratified: now SYN7 and ERR2. | 11.2 |
| CD-prelude-20 | `Result` has `map`, `mapErr`, `ok` and `err`. | 12.1 |
| CD-prelude-21 | Removed: VAL1 already says that a copy of a `Task` refers to the same task (`execution.md`, section 7.3). | 13 |
| CD-prelude-22 | `TextWriter` has exactly `TextWriter()`, `write` and `toString` in 0.1; other members are not in 0.1. | 14 |
| CD-prelude-23 | A variant without payload of an enum with payload is `{"kind":"Empty"}`; a payload field named `kind` is an error at the enum. | 17.3 |
| CD-prelude-24 | The escapes that `encode` writes in a JSON string. | 17.3 |
| CD-prelude-25 | Removed: STD3 rule 8 gives the order of the errors (ruling R1-059). | 17.4, 17.8 |
| CD-prelude-26 | Removed: STD3 rules 5 and 6 now apply to the values that the walk reads (ruling R1-058). | 17.5 |
| CD-prelude-27 | `f32` decodes by rounding to `float`, then to `f32`. | 17.5 |
| CD-prelude-28 | Base64 decoding is strict. | 17.5 |
| CD-prelude-29 | Enum decoding accepts only what `encode` writes; a raw `int` value uses the whole-number rule. | 17.5 |
| CD-prelude-30 | The path syntax and the messages of `JsonError`. | 17.6 |
| CD-prelude-31 | `json.Value` has the key `json.Value` and its own codec in the runtime: decode accepts any JSON, encode writes the JSON that it holds. | 2.2, 17.7 |
| CD-prelude-32 | `time.sleep` waits on the clock of `monotonic`; with `ms <= 0` it does not wait but is still an `await`; a long wait is made in several steps. | 18.1 |
| CD-prelude-33 | `env.get` gives `null` for a variable that is not set and for an invalid name; a value that is not valid text has U+FFFD in place of each invalid sequence (on Deno `null`); a refused access is a foreign exception. | 18.2 |
| CD-prelude-34 | `process.args()` reads the list that `cn_main` keeps; without `cn_main` (a library) it is `[]` on every target. | 18.3 |
| CD-prelude-35 | The five entities of `html.escape`. | 18.4 |
| CD-prelude-36 | The option records are the named types `FetchOptions` and `ServeOptions`. | 19.1 |
| CD-prelude-37 | How `serve` fills a `Request`: `path` and `query` by the form of the request target, not decoded; headers with lower-case names in ascending order, repeated values joined with `", "`. | 19.1 |
| CD-prelude-38 | `Headers` names compare with ASCII case folding; `Headers` equality ignores order and spelling; the entries of the constructor default to `[]`. | 19.2 |
| CD-prelude-39 | The `content-type` texts of the `Response` helpers; the error `invalid UTF-8` with the path `$` of `request.json` and `response.json`. | 19.3 |
| CD-prelude-40 | The steps of `fetch`: URL check, timeout, request, response headers in the order of the Fetch iteration, the kinds of `HttpError`, and the messages `invalid URL` and `timeout`. | 19.4 |
| CD-prelude-41 | The default host is `"0.0.0.0"`, bound as Rust `TcpListener::bind`; HTTP/1.0 and HTTP/1.1 only. | 19.5 |
| CD-prelude-42 | A handler trap or a response that cannot be written: flush, trap line, status 500 with `internal error`, exit status unchanged (the same as CD-execution-41 and CD-execution-42); hyper writes `content-length` from the body and adds a missing `date`. | 19.5 |
| CD-prelude-43 | `xs.clear()` removes every element of an array. | 8.1 |
| CD-prelude-44 | `min()` and `max()` give the first of the elements that `compare` finds equal. | 8.1 |
| CD-prelude-45 | `sortBy(key)` calls `key` one time for each element, in index order, before it compares. | 8.1, 8.2 |
| CD-prelude-46 | Ratified: now ERR5. `Error` is an opaque type with the properties `name` and `message`, with no field and no literal. | 12.2 |
| CD-prelude-47 | Ratified: now STD3. A payload field whose value is `null` is left out of the JSON, as a record field is. | 17.3 |
| CD-prelude-48 | The declaration files have no form for a message. `constraint-not-met` has its own message only for `int(x)`, `T(x)` and `T.wrap(x)` of a `float` or an `f32`, and for a `float` or `f32` key of `Map` or `Set`. | 2.2 |
| CD-prelude-49 | The limits of `serve`: `maxBodyBytes` (default 2 MiB, status 413) and 30 seconds for the head of a request, for each part of a body and for each part of a response. | 19.5 |

## Appendix A. The prelude declaration files

These are the complete texts of the four prelude files (CD-prelude-1). They use the prelude dialect of section 2.2. The fences have the tag `canoa`, but the files end in `.canoa` and are legal only as declaration files. Each mark gives the ownership summary of the tables above. A parameter with no mark is read-only, a parameter of function type with no `@called` is kept, and a result with no `@view` is a new value (section 2.2, point 3).

The types `bool`, `int`, `float`, `i8` to `u64`, `f32`, `char`, `string`, `T[]`, the tuples and the optionals are types of the checker (TYP1, TYP5). The files declare their members with `impl` and declare no `type` for them.

### A.1 `prelude/core.canoa`

```canoa
// prelude/core.canoa: global functions, Error, Result, Task, TextWriter, Bytes, Range

@intrinsic("core.print")
fn print<T extends Display>(value: T)

@intrinsic("core.assert")
fn assert(condition: bool, message?: string)

@intrinsic("core.assertEqual")
fn assertEqual<T extends Equatable & Display>(actual: T, expected: T)

@intrinsic("core.trap")
fn trap(message: string): never

@intrinsic("core.compare")
fn compare<T extends Comparable>(a: T, b: T): int

@intrinsic("type.Error")
type Error

impl Error {
  @intrinsic("error.construct")
  fn construct(message: string): Error

  @intrinsic("error.name") @property
  fn name(self): string

  @intrinsic("error.message") @property
  fn message(self): string
}

enum Result<T, E> {
  Ok(value: T),
  Err(error: E),
}

impl Result<T, E> {
  @intrinsic("result.map") @consuming
  fn map<U>(self, @called f: (value: T) => U): Result<U, E>

  @intrinsic("result.mapErr") @consuming
  fn mapErr<F>(self, @called f: (error: E) => F): Result<T, F>

  @intrinsic("result.ok") @consuming
  fn ok(self): T?

  @intrinsic("result.err") @consuming
  fn err(self): E?
}

@intrinsic("type.Task")
type Task<T>

impl Task<T> {
  @intrinsic("task.all")
  async fn all(tasks: Task<T>[]): T[]
}

@intrinsic("type.TextWriter")
type TextWriter

impl TextWriter {
  @intrinsic("textwriter.construct")
  fn construct(): TextWriter

  @intrinsic("textwriter.write")
  fn write(&self, text: string)

  @intrinsic("textwriter.toString") @consuming
  fn toString(self): string
}

@intrinsic("type.Bytes")
type Bytes

impl Bytes {
  @intrinsic("bytes.from")
  fn from(values: u8[]): Bytes

  @intrinsic("bytes.toArray")
  fn toArray(self): u8[]

  @intrinsic("bytes.length") @property
  fn length(self): int

  @intrinsic("bytes.slice")
  fn slice(self, start: int = 0, end?: int): Bytes
}

@intrinsic("type.Range")
type Range

impl Range {
  @intrinsic("range.reversed")
  fn reversed(self): Range

  @intrinsic("range.step")
  fn step(self, n: int): Range
}
```

### A.2 `prelude/numbers.canoa`

```canoa
// prelude/numbers.canoa: conversions, number members, Math

impl int {
  @intrinsic("int.construct")
  fn construct<N extends AnyWhole>(value: N): int

  @intrinsic("int.parse")
  fn parse(text: string): int?

  @intrinsic("int.MIN")
  const MIN: int = -9007199254740991

  @intrinsic("int.MAX")
  const MAX: int = 9007199254740991

  @intrinsic("int.div")
  fn div(self, divisor: int): int
}

impl float {
  @intrinsic("float.construct")
  fn construct<N extends AnyNumber>(value: N): float

  @intrinsic("float.parse")
  fn parse(text: string): float?

  @intrinsic("float.NaN")
  const NaN: float

  @intrinsic("float.Infinity")
  const Infinity: float

  @intrinsic("float.MAX")
  const MAX: float = 1.7976931348623157e308

  @intrinsic("float.EPSILON")
  const EPSILON: float = 2.220446049250313e-16

  @intrinsic("float.isNaN")
  fn isNaN(self): bool

  @intrinsic("float.isFinite")
  fn isFinite(self): bool

  @intrinsic("float.toFixed")
  fn toFixed(self, digits: int): string
}

impl i8 {
  @intrinsic("i8.construct")
  fn construct<N extends AnyWhole>(value: N): i8

  @intrinsic("i8.wrap")
  fn wrap<N extends AnyWhole>(value: N): i8

  @intrinsic("i8.MIN")
  const MIN: i8 = -128

  @intrinsic("i8.MAX")
  const MAX: i8 = 127

  @intrinsic("i8.div")
  fn div(self, divisor: i8): i8
}

impl i16 {
  @intrinsic("i16.construct")
  fn construct<N extends AnyWhole>(value: N): i16

  @intrinsic("i16.wrap")
  fn wrap<N extends AnyWhole>(value: N): i16

  @intrinsic("i16.MIN")
  const MIN: i16 = -32768

  @intrinsic("i16.MAX")
  const MAX: i16 = 32767

  @intrinsic("i16.div")
  fn div(self, divisor: i16): i16
}

impl i32 {
  @intrinsic("i32.construct")
  fn construct<N extends AnyWhole>(value: N): i32

  @intrinsic("i32.wrap")
  fn wrap<N extends AnyWhole>(value: N): i32

  @intrinsic("i32.MIN")
  const MIN: i32 = -2147483648

  @intrinsic("i32.MAX")
  const MAX: i32 = 2147483647

  @intrinsic("i32.div")
  fn div(self, divisor: i32): i32
}

impl i64 {
  @intrinsic("i64.construct")
  fn construct<N extends AnyWhole>(value: N): i64

  @intrinsic("i64.wrap")
  fn wrap<N extends AnyWhole>(value: N): i64

  @intrinsic("i64.MIN")
  const MIN: i64 = -9223372036854775808

  @intrinsic("i64.MAX")
  const MAX: i64 = 9223372036854775807

  @intrinsic("i64.div")
  fn div(self, divisor: i64): i64
}

impl u8 {
  @intrinsic("u8.construct")
  fn construct<N extends AnyWhole>(value: N): u8

  @intrinsic("u8.wrap")
  fn wrap<N extends AnyWhole>(value: N): u8

  @intrinsic("u8.MIN")
  const MIN: u8 = 0

  @intrinsic("u8.MAX")
  const MAX: u8 = 255

  @intrinsic("u8.div")
  fn div(self, divisor: u8): u8
}

impl u16 {
  @intrinsic("u16.construct")
  fn construct<N extends AnyWhole>(value: N): u16

  @intrinsic("u16.wrap")
  fn wrap<N extends AnyWhole>(value: N): u16

  @intrinsic("u16.MIN")
  const MIN: u16 = 0

  @intrinsic("u16.MAX")
  const MAX: u16 = 65535

  @intrinsic("u16.div")
  fn div(self, divisor: u16): u16
}

impl u32 {
  @intrinsic("u32.construct")
  fn construct<N extends AnyWhole>(value: N): u32

  @intrinsic("u32.wrap")
  fn wrap<N extends AnyWhole>(value: N): u32

  @intrinsic("u32.MIN")
  const MIN: u32 = 0

  @intrinsic("u32.MAX")
  const MAX: u32 = 4294967295

  @intrinsic("u32.div")
  fn div(self, divisor: u32): u32
}

impl u64 {
  @intrinsic("u64.construct")
  fn construct<N extends AnyWhole>(value: N): u64

  @intrinsic("u64.wrap")
  fn wrap<N extends AnyWhole>(value: N): u64

  @intrinsic("u64.MIN")
  const MIN: u64 = 0

  @intrinsic("u64.MAX")
  const MAX: u64 = 18446744073709551615

  @intrinsic("u64.div")
  fn div(self, divisor: u64): u64
}

impl f32 {
  @intrinsic("f32.construct")
  fn construct<N extends AnyNumber>(value: N): f32
}

impl Math {
  @intrinsic("math.E")
  const E: float = 2.718281828459045

  @intrinsic("math.LN10")
  const LN10: float = 2.302585092994046

  @intrinsic("math.LN2")
  const LN2: float = 0.6931471805599453

  @intrinsic("math.LOG10E")
  const LOG10E: float = 0.4342944819032518

  @intrinsic("math.LOG2E")
  const LOG2E: float = 1.4426950408889634

  @intrinsic("math.PI")
  const PI: float = 3.141592653589793

  @intrinsic("math.SQRT1_2")
  const SQRT1_2: float = 0.7071067811865476

  @intrinsic("math.SQRT2")
  const SQRT2: float = 1.4142135623730951

  // Exact functions (NUM2).

  @intrinsic("math.abs")
  fn abs<N extends AnyNumber>(x: N): N

  @intrinsic("math.sign")
  fn sign<N extends AnyNumber>(x: N): N

  @intrinsic("math.min")
  fn min<N extends AnyNumber>(a: N, b: N, ...more: N[]): N

  @intrinsic("math.max")
  fn max<N extends AnyNumber>(a: N, b: N, ...more: N[]): N

  @intrinsic("math.floor")
  fn floor(x: float): int

  @intrinsic("math.ceil")
  fn ceil(x: float): int

  @intrinsic("math.trunc")
  fn trunc(x: float): int

  @intrinsic("math.round")
  fn round(x: float): int

  @intrinsic("math.sqrt")
  fn sqrt(x: float): float

  // Functions of the target (G10, point 3).

  @intrinsic("math.sin")
  fn sin(x: float): float

  @intrinsic("math.cos")
  fn cos(x: float): float

  @intrinsic("math.tan")
  fn tan(x: float): float

  @intrinsic("math.asin")
  fn asin(x: float): float

  @intrinsic("math.acos")
  fn acos(x: float): float

  @intrinsic("math.atan")
  fn atan(x: float): float

  @intrinsic("math.atan2")
  fn atan2(y: float, x: float): float

  @intrinsic("math.exp")
  fn exp(x: float): float

  @intrinsic("math.log")
  fn log(x: float): float

  @intrinsic("math.log2")
  fn log2(x: float): float

  @intrinsic("math.log10")
  fn log10(x: float): float

  @intrinsic("math.cbrt")
  fn cbrt(x: float): float

  @intrinsic("math.hypot")
  fn hypot(a: float, b: float): float
}
```

### A.3 `prelude/text.canoa`

```canoa
// prelude/text.canoa: char and string

impl char {
  @intrinsic("char.construct")
  fn construct(code: int): char

  @intrinsic("char.code") @property
  fn code(self): int
}

impl string {
  @intrinsic("string.construct")
  fn construct<T extends Display>(value: T): string

  @intrinsic("string.fromUtf8")
  fn fromUtf8(bytes: Bytes): string?

  @intrinsic("string.isEmpty") @property
  fn isEmpty(self): bool

  @intrinsic("string.count")
  fn count(self): int

  @intrinsic("string.chars")
  fn chars(self): char[]

  @intrinsic("string.bytes") @consuming
  fn bytes(self): Bytes

  @intrinsic("string.at")
  fn at(self, index: int): char?

  @intrinsic("string.slice")
  fn slice(self, start: int = 0, end?: int): string

  @intrinsic("string.indexOf")
  fn indexOf(self, search: string): int?

  @intrinsic("string.lastIndexOf")
  fn lastIndexOf(self, search: string): int?

  @intrinsic("string.includes")
  fn includes(self, search: string): bool

  @intrinsic("string.startsWith")
  fn startsWith(self, search: string): bool

  @intrinsic("string.endsWith")
  fn endsWith(self, search: string): bool

  @intrinsic("string.split")
  fn split(self, separator: string): string[]

  @intrinsic("string.lines")
  fn lines(self): string[]

  @intrinsic("string.trim") @view
  fn trim(self): string

  @intrinsic("string.trimStart")
  fn trimStart(self): string

  @intrinsic("string.trimEnd")
  fn trimEnd(self): string

  @intrinsic("string.replaceAll")
  fn replaceAll(self, search: string, replacement: string): string

  @intrinsic("string.toUpperCase")
  fn toUpperCase(self): string

  @intrinsic("string.toLowerCase")
  fn toLowerCase(self): string

  @intrinsic("string.padStart")
  fn padStart(self, length: int, fill: string = " "): string

  @intrinsic("string.padEnd")
  fn padEnd(self, length: int, fill: string = " "): string

  @intrinsic("string.repeat")
  fn repeat(self, count: int): string

  @intrinsic("string.before")
  fn before(self, search: string): string?

  @intrinsic("string.after")
  fn after(self, search: string): string?

  @intrinsic("string.beforeLast")
  fn beforeLast(self, search: string): string?

  @intrinsic("string.afterLast")
  fn afterLast(self, search: string): string?

  @intrinsic("string.stripPrefix")
  fn stripPrefix(self, prefix: string): string?

  @intrinsic("string.stripSuffix")
  fn stripSuffix(self, suffix: string): string?

  @intrinsic("string.splitOnce")
  fn splitOnce(self, separator: string): [string, string]?
}
```

### A.4 `prelude/collections.canoa`

```canoa
// prelude/collections.canoa: T[] (spelled Array<T> here), Map, Set

impl Array<T> {
  @intrinsic("array.filled")
  fn filled(count: int, value: T): T[]

  @intrinsic("array.length") @property
  fn length(self): int

  @intrinsic("array.at") @view
  fn at(self, index: int): T?

  @intrinsic("array.first") @view
  fn first(self): T?

  @intrinsic("array.last") @view
  fn last(self): T?

  @intrinsic("array.push")
  fn push(&self, @stored ...values: T[])

  @intrinsic("array.pop")
  fn pop(&self): T?

  @intrinsic("array.shift")
  fn shift(&self): T?

  @intrinsic("array.unshift")
  fn unshift(&self, @stored ...values: T[])

  @intrinsic("array.splice")
  fn splice(&self, start: int, deleteCount: int = int.MAX, @stored ...items: T[]): T[]

  @intrinsic("array.clear")
  fn clear(&self)

  @intrinsic("array.swap")
  fn swap(&self, i: int, j: int)

  @intrinsic("array.slice") @consuming
  fn slice(self, start: int = 0, end?: int): T[]

  @intrinsic("array.concat") @consuming
  fn concat(self, @stored ...others: T[][]): T[]

  @intrinsic("array.find") @view
  fn find(self, @called f: (value: T, index: int) => bool): T?

  @intrinsic("array.findIndex")
  fn findIndex(self, @called f: (value: T, index: int) => bool): int?

  @intrinsic("array.findLast")
  fn findLast(self, @called f: (value: T, index: int) => bool): T?

  @intrinsic("array.findLastIndex")
  fn findLastIndex(self, @called f: (value: T, index: int) => bool): int?

  @intrinsic("array.filter") @consuming
  fn filter(self, @called f: (value: T, index: int) => bool): T[]

  @intrinsic("array.map") @consuming
  fn map<U>(self, @called f: (value: T, index: int) => U): U[]

  @intrinsic("array.flatMap") @consuming
  fn flatMap<U>(self, @called f: (value: T, index: int) => U[]): U[]

  @intrinsic("array.forEach")
  fn forEach(self, @called f: (value: T, index: int) => void)

  @intrinsic("array.some")
  fn some(self, @called f: (value: T, index: int) => bool): bool

  @intrinsic("array.every")
  fn every(self, @called f: (value: T, index: int) => bool): bool

  @intrinsic("array.count")
  fn count(self, @called f: (value: T, index: int) => bool): int

  @intrinsic("array.reduce")
  fn reduce<A>(self, @called f: (accumulator: A, value: T, index: int) => A, @stored initial: A): A

  @intrinsic("array.entries") @consuming
  fn entries(self): [int, T][]

  @intrinsic("array.reverse")
  fn reverse(&self)

  @intrinsic("array.toReversed") @consuming
  fn toReversed(self): T[]

  @intrinsic("array.sort.cmp")
  fn sort(&self, @called comparator: (a: T, b: T) => int)

  @intrinsic("array.sortBy")
  fn sortBy<K extends Comparable>(&self, @called key: (value: T) => K)

  @intrinsic("array.toSorted.cmp") @consuming
  fn toSorted(self, @called comparator: (a: T, b: T) => int): T[]
}

impl Array<T extends Equatable> {
  @intrinsic("array.includes")
  fn includes(self, value: T): bool

  @intrinsic("array.indexOf")
  fn indexOf(self, value: T): int?

  @intrinsic("array.lastIndexOf")
  fn lastIndexOf(self, value: T): int?
}

impl Array<T extends Joinable> {
  @intrinsic("array.join")
  fn join(self, separator: string = ","): string
}

impl Array<T extends Comparable> {
  @intrinsic("array.sort")
  fn sort(&self)

  @intrinsic("array.toSorted") @consuming
  fn toSorted(self): T[]

  @intrinsic("array.min")
  fn min(self): T?

  @intrinsic("array.max")
  fn max(self): T?
}

@intrinsic("type.Map")
type Map<K extends Hashable, V>

impl Map<K, V> {
  @intrinsic("map.construct")
  fn construct(): Map<K, V>

  @intrinsic("map.construct.entries")
  fn construct(@stored entries: [K, V][]): Map<K, V>

  @intrinsic("map.size") @property
  fn size(self): int

  @intrinsic("map.get") @view
  fn get(self, key: K): V?

  @intrinsic("map.set")
  fn set(&self, @stored key: K, @stored value: V)

  @intrinsic("map.has")
  fn has(self, key: K): bool

  @intrinsic("map.delete")
  fn delete(&self, key: K): bool

  @intrinsic("map.clear")
  fn clear(&self)

  @intrinsic("map.keys") @consuming
  fn keys(self): K[]

  @intrinsic("map.values") @consuming
  fn values(self): V[]

  @intrinsic("map.entries") @consuming
  fn entries(self): [K, V][]

  @intrinsic("map.forEach")
  fn forEach(self, @called f: (value: V, key: K) => void)
}

@intrinsic("type.Set")
type Set<T extends Hashable>

impl Set<T> {
  @intrinsic("set.construct")
  fn construct(): Set<T>

  @intrinsic("set.construct.values")
  fn construct(@stored values: T[]): Set<T>

  @intrinsic("set.size") @property
  fn size(self): int

  @intrinsic("set.has")
  fn has(self, value: T): bool

  @intrinsic("set.add")
  fn add(&self, @stored value: T)

  @intrinsic("set.delete")
  fn delete(&self, value: T): bool

  @intrinsic("set.clear")
  fn clear(&self)

  @intrinsic("set.values") @consuming
  fn values(self): T[]

  @intrinsic("set.forEach")
  fn forEach(self, @called f: (value: T) => void)
}
```

## Appendix B. The `std` declaration files

These are the complete texts of the six `std` files of 0.1. A name that a program imports has `export`. A declaration that exists only on some targets stands inside `#if` (section 2.4).

### B.1 `std/json.canoa`

```canoa
// std/json.canoa: the module std:json

@intrinsic("json.encode")
export fn encode<T extends Json>(value: T): string

@intrinsic("json.decode")
export fn decode<T extends Json>(text: string): Result<T, JsonError>

export type JsonError = { message: string, path: string }

// Value has its own codec (section 17.7); the runtime of each target holds it.
@intrinsic("json.Value")
export enum Value {
  Null,
  Bool(value: bool),
  Number(value: float),
  String(value: string),
  Array(items: Value[]),
  Object(fields: Map<string, Value>),
}
```

### B.2 `std/time.canoa`

```canoa
// std/time.canoa: the module std:time

@intrinsic("time.now")
export fn now(): int

@intrinsic("time.monotonic")
export fn monotonic(): float

@intrinsic("time.sleep")
export async fn sleep(ms: int)
```

### B.3 `std/env.canoa`

```canoa
// std/env.canoa: the module std:env

#if (!ts || node || bun || deno) {
  @intrinsic("env.get")
  export fn get(name: string): string?
}
```

### B.4 `std/process.canoa`

```canoa
// std/process.canoa: the module std:process

#if (!ts || node || bun || deno) {
  @intrinsic("process.exit")
  export fn exit(code: int): never

  @intrinsic("process.args")
  export fn args(): string[]
}
```

### B.5 `std/html.canoa`

```canoa
// std/html.canoa: the module std:html

@intrinsic("html.escape")
export fn escape(text: string): string
```

### B.6 `std/http.canoa`

```canoa
// std/http.canoa: the module std:http

import * as json from "std:json"

export type Request = { method: string, path: string, query: string, headers: Headers, body: Bytes }

export type Response = { status: int, headers: Headers, body: Bytes }

export enum HttpErrorKind { Network, Timeout, InvalidUrl }

export type HttpError = { kind: HttpErrorKind, message: string }

export type FetchOptions = { url: string, method?: string, headers?: Headers, body?: Bytes, timeoutMs?: int }

export type ServeOptions = { port: int, host?: string, maxBodyBytes?: int }

@intrinsic("http.Headers")
export type Headers

impl Headers {
  @intrinsic("http.headers.construct") @consuming
  fn construct(entries: [string, string][] = []): Headers

  @intrinsic("http.headers.get")
  fn get(self, name: string): string?

  @intrinsic("http.headers.set")
  fn set(&self, name: string, value: string)

  @intrinsic("http.headers.entries")
  fn entries(self): [string, string][]
}

impl Request {
  @intrinsic("http.request.text")
  fn text(self): string?

  @intrinsic("http.request.json")
  fn json<T extends Json>(self): Result<T, json.JsonError>
}

impl Response {
  @intrinsic("http.response.text")
  fn text(status: int, text: string): Response

  @intrinsic("http.response.html")
  fn html(status: int, text: string): Response

  @intrinsic("http.response.json")
  fn json<T extends Json>(status: int, value: T): Response

  @intrinsic("http.response.text.read")
  fn text(self): string?

  @intrinsic("http.response.json.read")
  fn json<T extends Json>(self): Result<T, json.JsonError>
}

#if (ts) {
  @intrinsic("http.fetch")
  export async fn fetch(options: FetchOptions): Result<Response, HttpError>
}

#if (rust) {
  // handler has no @called: serve keeps it (VAL7).
  @intrinsic("http.serve")
  export async fn serve(options: ServeOptions, handler: async (request: Request) => Response): Result<void, HttpError>
}
```
