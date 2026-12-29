# The Swift target

This chapter says how the Swift printer of Canoa 0.1 writes a program. It gives the files, the names, the type mapping, the printed text of each declaration, statement and expression, the runtime, the intrinsic table, the costs, and the shared sample, compiled and run. The rules hold for 0.1 unless a rule is marked [next] or [later].

The order of authority is the one of the spec: the decisions in `../decisions/` first, then the foundation chapters (`../language/` and `../toolchain/`), then this chapter. A sentence that ends with "(CD-swift-n)" is a rule of this chapter; section 17 lists them, and section 18 lists the problems found in the decisions and the foundation chapters.

## Contents

- [1. Terms and scope](#1-terms-and-scope)
- [2. Toolchain and settings](#2-toolchain-and-settings)
- [3. Files, modules and names](#3-files-modules-and-names)
- [4. Type mapping](#4-type-mapping)
- [5. Declarations](#5-declarations)
- [6. Derived functions](#6-derived-functions)
- [7. Statements and expressions](#7-statements-and-expressions)
- [8. Numbers](#8-numbers)
- [9. Ownership marks](#9-ownership-marks)
- [10. Async](#10-async)
- [11. Start, traps, output and libraries](#11-start-traps-output-and-libraries)
- [12. The runtime](#12-the-runtime)
- [13. The intrinsic table](#13-the-intrinsic-table)
- [14. Costs](#14-costs)
- [15. The shared sample](#15-the-shared-sample)
- [16. Other checks](#16-other-checks)
- [17. Chapter decisions](#17-chapter-decisions)
- [18. Problems found in decisions and chapters](#18-problems-found-in-decisions-and-chapters)

## 1. Terms and scope

- **Printer.** The Swift emitter of `../toolchain/architecture.md`. It prints a legalized IR (`../toolchain/ir.md`, section 12) and decides no name and no number (TGT7).
- **Build unit.** The one Swift module that holds every generated file of a program or a library, with the runtime (MOD5, TGT6). In a SwiftPM project it is the target that holds the output folder.
- **Runtime.** The file `cn_rt.swift` that the tool writes into the build unit (TGT6). Section 12 lists it.
- **Module file.** The Swift file of one Canoa module.
- **Native API.** What native Swift code may rely on (MOD2, FFI7). It holds the `public` declarations of the source, with the members that their recorded lines imply: the written `init` of a record (section 5.1) and `init?(rawValue:)` of an enum with raw values (section 5.2). It also holds the runtime types that their signatures name (section 3.9). Another `public` word that the printer writes does not add to it: a member that satisfies a protocol requirement in a `public` type (section 3.3), an accessor of a `public` enum (section 5.2), and a runtime declaration outside section 3.9.
- **Main-actor function.** A function printed with `@MainActor`. **Free function.** A function printed with `nonisolated` (or `nonisolated(nonsending)` when it is `async`): it runs on any actor (ASY3; `../language/interop.md`, section 11).
- **Proved.** An IR node with a proof: an unwrap with `proved` (`Unwrap { proved: true }`, written `!#proved` in the text form; `../toolchain/ir.md`, sections 4 and 5), or a proof mark of the interval analysis that removes the range test (`NoCheck`, `In32`, `In53`, `Index`; `../language/numbers-and-text.md`, section 3.4). A proved node needs no run-time test.
- **Written type.** A type that the printer writes on a binding, a closure parameter or a closure result, where Swift would infer one (TGT4).
- **Place.** A binding, a field of a place, an element of a place, or the value of a map entry used as a place (`../language/values-and-ownership.md`).

Swift text in this chapter is exact unless the text says "shape". An identifier in angle brackets, such as `<T>` in a table, stands for the printed form of that part. The samples follow `../language/grammar.md`; Canoa files end in `.cn`.

The chapter covers Linux and the Apple platforms. The text was built and run here with Swift 6.4.2 on Linux x86_64 only. A statement about an Apple platform or Android says "not verified here".

## 2. Toolchain and settings

### 2.1 Language mode, floor and word size

- Generated code is Swift 6 language mode (`-swift-version 6`) with the strict concurrency checks of that mode (TGT4).
- The floor is Swift 6.2: the oldest compiler that must accept the output (TGT4). It is the first release with `-default-isolation` and `nonisolated(nonsending)`. Swift 6.4.2 (`swift-6.4.2-RELEASE`, target `x86_64-unknown-linux-gnu`) was used for every check of this chapter.
- Apple floors (TGT4): macOS 15, iOS 18, tvOS 18, visionOS 2. watchOS is not a target in 0.1. Not verified here.
- `Int` must have 64 bits. The runtime starts with this test, so a 32-bit build stops at compile time (TGT4):

```swift
#if _pointerBitWidth(_32)
#error("Canoa output needs a 64-bit Int")
#endif
```

### 2.2 The flags and the two isolation modes

The output compiles with no warning under these flags (TGT1, TEST3):

```text
swiftc -swift-version 6 -warnings-as-errors -parse-as-library [-O]
```

1. **Both isolation modes.** Every file compiles with `-default-isolation MainActor` and without it (the default is `nonisolated`). So the printer writes an isolation word on every declaration whose isolation would otherwise come from the default isolation, and never depends on the default (ASY3, TGT4). These declarations are a top-level function, type, protocol and binding, and each member of an `extension`. A member in the body of a type or a protocol takes the isolation of its type or protocol, so a field, a case and a protocol requirement carry no word. The written `init` in the body of a type also carries `nonisolated` (sections 5.1 and 5.2), which changes nothing. An `extension` carries no word, and a `typealias` has none. Measured: under `-default-isolation MainActor` a method with no word in an `extension` was `@MainActor`, and swiftc rejects `nonisolated` on a `typealias` and on a `case` (section 16). A type, an extension member and a protocol of the runtime get `nonisolated`; a function gets `@MainActor`, `nonisolated` or `nonisolated(nonsending)` by section 10.1. (CD-swift-1)
2. **Build modes.** Debug is `-Onone`; release is `-O`. `swift build -c release` passes `-O -whole-module-optimization`. `-Ounchecked` is not a supported mode [later].
3. **Exclusivity.** The run-time exclusivity check stays on (the default `-enforce-exclusivity=checked`), in both build modes (TGT4; C-18). Only the stored fields of the runtime classes, which are not `public` (`CnWriter` storage, `CnJsonWriter`, `CnJsonReader`, `CnTask`), are `@exclusivity(unchecked)`: no generated code reaches them, and with the check a template of five parts cost about 195 ns in place of about 41 ns (section 14). No generated code runs while the runtime holds a write access to such a field: a method of these classes calls only runtime code during a write access (`cnJsonQuote(&out, k)`), and `cnSpawn` stores `result` after `await body()` returns (TGT4; R5-068). (CD-swift-17)
4. **SwiftPM.** The tools version is 6.2 (`../toolchain/cli-and-projects.md`). The output folder is part of a normal target; it needs no flag of its own.

### 2.3 What generated code never uses

The printer never writes these. The runtime uses some of them only where section 12 says so.

1. `Foundation`. No printed text of a module file and no part of the runtime imports it. The entry file imports it, for `exit`: the hand-written entry file of the template, and the entry file that the scratch host of `canoa run` and `canoa test` writes (MOD3, MOD4; section 15.3). A raw block of the user may import it (section 5.10).
2. Native text semantics: the `String` operators `==`, `<`, `hash(into:)` and `hashValue` on Canoa strings, `Character`, `String.count`, `String.Index` arithmetic in generated code, and string interpolation (`"\(x)"`). Equality, order, hashing and search go through the runtime, by scalars and bytes (STR5).
3. `Dictionary` and `Set` as a Canoa `Map` or `Set` (the runtime `CnMap` and `CnSet` keep insertion order, TGT4), and native tuples as Canoa tuples (`CnTuple2` to `CnTuple6`, issue 18).
4. A native operation that can fail at run time: `+`, `-` and `*` on `Int` without a proof, `Int(x)` of a `Double`, an array subscript without a test or a proof, `!` on an optional without a proof, `Array.removeFirst` on an empty array, `Character` and `Unicode.Scalar` initializers that fail. Generated code tests every condition of the closed list of traps itself (ERR2; `../language/execution.md`, section 5.9).
5. `fatalError`, `precondition` and `assert`. Only the runtime calls `fatalError`, in the trap function and for a limit (section 11.2).
6. `throws`, `try` and `catch`, except in the wrapper of a host function that throws (section 5.8).
7. `Task.detached`, `async let`, task groups, `DispatchQueue`, actors other than the main actor, and `@unchecked Sendable` or `nonisolated(unsafe)` outside the runtime. One exception: a top-level constant whose type is not `Sendable` (`../language/execution.md`, section 4.7).
8. `@objc`, `dynamic`, implicitly unwrapped optionals (`T!`), `unowned`, `weak`, and unsafe pointers outside the runtime.
9. An unqualified call of a global function of the standard library or of the C library: `Swift.abs`, `Swift.min`, `Swift.max` and `Swift.stride` are qualified, and the C math functions go through the runtime (section 8.2). So a user name `stride` or `min` never hides them (measured, section 16).

### 2.4 Platform modules

The runtime alone imports the C library, with this block. The printed text of a module file imports nothing; only a raw block of the user can add an import there (section 5.10) (CD-swift-2):

```swift
#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#elseif canImport(Android)
import Android
#endif
```

The runtime uses the C library only through private wrappers, one `#if` branch per module, and each wrapper names the module: `Glibc.write(fd, p, n)`, `Glibc.errno == Glibc.EINTR`, `Glibc.signal(Glibc.SIGPIPE, Glibc.SIG_IGN)`. So no user name hides a C name, and no C name is reserved (section 3.4, rule 5). The part `core` uses `exit`, `_exit`, `isatty`, `write`, `errno`, `EINTR`, `pthread_t`, `pthread_self`, `pthread_equal`, `signal`, `SIGILL`, `SIGTRAP`, `SIGABRT`, `SIGPIPE` and `SIG_IGN`; the part `text` `memcmp`; the part `num` the math functions of section 8.2, `pow` through the wrapper `cnCPow` and `vsnprintf` through the wrapper `cnCFormatFixed` (`../language/numbers-and-text.md`, sections 6.2 and 7.3); the part `std` `clock_gettime`, `CLOCK_REALTIME`, `CLOCK_MONOTONIC`, `timespec` and `getenv`. The exact text of the branches is in section 15.4. Linux with Glibc was verified here; Darwin, Musl and Android are not verified here.

## 3. Files, modules and names

### 3.1 Output layout

- Each Canoa module is one Swift file in the build unit: `src/shapes.cn` gives `shapes.cn.swift`, and `src/api/user.cn` gives `api.user.cn.swift`. The file name is the module path with `.` in place of `/`, then `.cn.swift` (MOD5).
- Every file of one build unit is in one Swift module. A dependency package is compiled into the same build unit (MOD5).
- The tool writes these project files next to the module files (PRJ7, TGT6):

| File | Content | Written |
| --- | --- | --- |
| `cn_rt.swift` | the runtime parts that the build unit uses (section 12) | always |
| `cn_native_<path>.swift` | a copy of a hand-written file (`../language/interop.md`, section 5.1, rule 7) | for each file that a module imports with `swift:./` |
| `cn_rec.swift` | the inline record types of PRJ7 with their derived items and JSON codecs | always; only the head line when the build unit has none |
| `cn_test.swift` | the test program (section 5.11) | in a test build only |
| `.canoa-manifest.json` | the list of written files (PRJ7) | always |

- A SwiftPM layout puts these files in `Sources/<Target>/Generated/` and the Canoa sources in `Sources/<Target>/canoa/`, which the target excludes (`../toolchain/cli-and-projects.md`).

### 3.2 The head of a file

1. Line 1 is the header of PRJ6: `// Generated by canoa from src/shapes.cn. Do not edit.` A project file names `canoa.json`: `// Generated by canoa from canoa.json. Do not edit.`
2. Line 2 is empty.
3. Then the raw blocks of the module for the target `swift`, in source order, each as written (FFI3). An `import` that host code needs stands in a raw block.
4. Then the items of the module in IR order (`../toolchain/ir.md`, section 9.4), then the structural derived items in number order (section 6.1).
5. Before each top-level item, before each `extension`, and before each function inside a type or an extension, the printer writes the position comment `// <path>:<line>` of the item (`../toolchain/ir.md`, section 12.3). (CD-swift-31)

Items are separated by one empty line. The indent is four spaces. A file ends with one line feed.

### 3.3 Visibility

| Canoa | Swift word | Notes |
| --- | --- | --- |
| no word (private) | `private` | At file scope Swift `private` is visible in the file only. |
| `export` | none (internal) | Visible in the build unit. |
| `public` | `public` | Part of the native API (MOD2). |

- A function or a constant of an `impl` takes the word of its type.
- A derived function of a named type (`cn_show_Item`) is `private` when the type is private, and internal otherwise. A structural derived item (`cn_show_4`) is `private` (`../toolchain/ir.md`, section 8.1).
- A member that satisfies a protocol requirement (`==`, `cnCmp`, `cnShow`, `cnJsonW`, `cnJsonR`) has no word, except in a `public` type, where Swift requires `public`. Measured: swiftc 6.4.2 rejects an internal one ("must be declared public because it matches a requirement in public protocol"). Such a member is printed for a derived item, so it is not part of the native API and not part of the recorded API (MOD2; section 3.8). `cnEq`, `cnHashKey`, `cnShowInner` and `cnIsNull` come from the `nonisolated public` defaults in the runtime protocol extensions (section 12.2), so the printer writes no member for them. The free derived functions (`cn_cmp_T`, `cn_show_T`, `cn_show_T_into`) keep the word of the bullet above. (CD-swift-30)
- The body `cn_b_<name>` of a `public` function is internal (section 11.4).

### 3.4 Names and reserved words

The printer writes each `Name` of the IR by the name table of MOD5, with these Swift rules:

1. **As written.** A user name keeps its spelling. MOD5 converts a `public` name to the Swift style (camel case for functions, fields and variables); a type name keeps its spelling.
2. **Variants.** A variant name starts with a small letter in every enum, not only in a `public` one: `Circle` is `circle`. So the Swift text of one enum does not depend on its visibility. Two variants of one enum whose converted names are equal are the error `swift-variant-collision` in a build unit with the Swift target; two variants of a `public` enum are `public-name-collision` (MOD5). (CD-swift-3)
3. **Keywords** (R1-033, MOD5). A name in the list below is written in backticks at its declaration and at each use, also after `.`: `` var `default`: Bool ``, `` e.`default` ``, `` Node.`default` ``. An argument label is never escaped, except `inout`: `Event(default: true, class: c)`, `.open(self: n)`, `` Pair(`inout`: 1) ``. Swift warns for an escaped `var` label ("keyword 'var' does not need to be escaped in argument list"), so the rule is exact (measured, section 16).

```text
associatedtype class deinit enum extension fileprivate func import init inout internal
let open operator private precedencegroup protocol public rethrows static struct
subscript typealias var break case catch continue default defer do else fallthrough for
guard if in repeat return throw switch where while Any as await false is nil self Self
super throws true try _ any borrowing consuming each isolated nonisolated
sending some Type Protocol
```

`any`, `borrowing`, `consuming`, `each`, `isolated`, `nonisolated`, `sending` and `some` are no reserved words, but in the place of a type each can start a longer type: `xs: [any]` is no type, and `var a: consuming` takes the word at the start of the next line (measured with swiftc 6.4.2).

`Type` and `Protocol` work as the name of a local, but swiftc 6.4.2 rejects them as the name of a stored member ("type member must not be named 'Type', since it would conflict with the 'foo.Type' expression").

4. **A written `init`** (section 5.1). A parameter for a field whose Swift name is a keyword takes the label without backticks and the internal name `cn_f<i>`, where `i` is the position of the field from 0: ``nonisolated public init(self cn_f0: Int, default cn_f1: Bool)``, with the body ``self.`self` = cn_f0`` and ``self.`default` = cn_f1`` (note R1-033 measured `init(self p0: Int)`; `cn_f<i>` is a made name of `../toolchain/ir.md`, section 12.5, so it never meets a field name). (CD-swift-26)
5. **Standard names.** A user declaration with the name of a standard declaration hides it in its scope, because generated code, the entry file and the runtime live in one Swift module and use these names without a module prefix. Two lists fix what is reserved (CD-swift-5):
   - **L1**, the names that printed text and the entry file use. A user name in L1 is written `cn_<name>` everywhere (a local, a parameter, a type parameter, a label, a field, a method, a variant, a top-level name), by the mangling with the reserved prefix that MOD5 allows for private and export names. A `public` declaration, or a field or variant of a `public` type, with a name in L1 is the error `swift-reserved-name`. A type parameter and a label are none of the declarations of `swift-reserved-name`; no native caller writes their names. Both are written `cn_<name>` even in a `public` declaration. A type parameter is no `public` declaration: no native call writes its name, so it is written `cn_<name>` in every visibility and is no error (MOD5). Measured: a type parameter `String` broke `let s: String = "a"` ("cannot convert value of type 'Swift.String' to specified type 'String'").
   - **L2**, the names that only the runtime uses. Only a top-level declaration of another file can hide them, so only `export` and `public` top-level names are checked: an `export` top-level name in L2 is written `cn_<name>`, and a `public` top-level name in L2 is the error `swift-reserved-name`. A local, a member or a private top-level name in L2 keeps its spelling.

```text
L1: Any AnyObject Array Bool CaseIterable Character CommandLine Double Equatable Error
    Float Hashable Hasher Int Int8 Int16 Int32 Int64 MainActor Never Optional Protocol
    Result Sendable String Substring Swift Task Type UInt UInt8 UInt16 UInt32 UInt64
    Unicode Void exit hashValue
L2: Android ArraySlice CLOCK_MONOTONIC CLOCK_REALTIME Darwin Glibc IteratorProtocol Musl
    ObjectIdentifier Self Sequence UTF8 UnsafeBufferPointer UnsafeMutableBufferPointer
    UnsafeMutablePointer UnsafeMutableRawBufferPointer UnsafeRawBufferPointer
    UnsafeRawPointer _Concurrency clock_gettime clockid_t fatalError getenv
    isKnownUniquelyReferenced timespec withUnsafeMutableBytes
```

   `Type` and `Protocol` are in L1 because `T.Type` and `T.Protocol` are metatypes: a member with such a name is the error "type member must not be named 'Type'". `hashValue` is in L1 because a member with this name meets the synthesized member of `Hashable`.

   The lists are complete for the printed forms of this chapter and for the runtime text of sections 7.6, 10.2, 12.3 and 15.4. They were found by a test (section 16): for each identifier of those texts, a file with `public let <name>: Int = 0` or `public struct <name> {}` was added to each build, and a name is in a list when a build then failed with an error other than "invalid redeclaration". A runtime item outside these sections adds each standard name that it uses without a module prefix to L2. The runtime writes `Swift.` before a name that a program often declares, so these names are not reserved: `type`, `min`, `max`, `Range`, `Slice`, `MemoryLayout`, `StaticString`, `StrideThrough`, `BinaryInteger`, `FixedWidthInteger`, `SignedInteger`, `Copyable`, `UnsafeMutableRawPointer`, `unsafeBitCast` and `withExtendedLifetime`. Without it, a call of `max` in the runtime took an `export fn max(a: int, b: int): int` of the program, and gave a wrong value without an error.

6. **Reserved prefix.** A user name never starts with `cn_`, `Cn` or `cn` followed by a capital letter (ID3, MOD5). So the made names and the runtime names never meet a user name.

### 3.5 Unique names in one Swift module

All module files share one Swift namespace. Swift reports "invalid redeclaration" for an internal name in one file and a `private` name with the same spelling in another file, and accepts two `private` names with one spelling in two files (measured, section 16). So, in a build unit with the Swift target (CD-swift-4):

1. Two top-level declarations that are `export` or `public`, in two modules, with one Swift name, are the error `swift-name-collision`; two `public` names are `public-name-collision` (MOD5; `../language/types-and-checking.md`, section 3.9).
2. A private top-level declaration whose Swift name equals the name of an `export` or `public` top-level declaration of another module is the error `swift-name-collision`.
3. Private names of different modules may be equal.
4. No name is renamed because of a collision (MOD5).

The error names both declarations. Members, locals and parameters are scoped by Swift and need no rule.

### 3.6 Names of module state and made names

- A plain `const` is `nonisolated let x`; a plain `let` is `@MainActor var x`; a lazy cell `x` has the storage `cn_cell_x` and the access function `cn_get_x` (section 5.7).
- The made names of `../toolchain/ir.md`, section 12.5, are printed as their canonical spelling, with these Swift forms:

| Name | Swift |
| --- | --- |
| temporaries, labels | `cn_t1`, `cn_b1`, `cn_s1`, `cn_i1`, `cn_w1`; `cn_l1` |
| derived items | `cn_cmp_Shape`, `cn_show_Item`, `cn_show_Item_into`, `cn_inner_Color`, `cn_inner_Color_into`, `cn_eq_2`, `cn_show_8_into` |
| default parameter and field functions | `cn_default_open_1`, `cn_default_Counter_make_0`, `cn_default_Item_note` |
| append form of a user function | `cn_describe_into` |
| the buffer parameter of an append form | `cn_out` (`../toolchain/ir.md`, sections 4.1 and 12.5; `../language/numbers-and-text.md`, section 11.3) |
| the body of a `public` function | `cn_b_addTodo` |
| check line and wrapper of a host function | `cn_check_readSetting`, `cn_x_readSetting` |
| the check function of a type that holds itself | `cn_in1`, `cn_in<n>` (`ItemKind::EntryCheck`; section 11.4) |
| lazy cell | `cn_cell_limits`, `cn_get_limits` |
| a top-level name that a member hides (rule 1 below) | `cn_u_size` |
| the argument for a type parameter that only the body names (rule 2 below) | `cn_m0`, `cn_m<i>` |
| the cell of a pattern binding | `cn_state_lo` |
| the start function | `cnMain` (MOD5 camel-case form of `cn_main`) |
| the function of a test | `cn_test_<module>_<index>`: `<module>` is the module path (`FileIr::module`) with each `_` written `_0`, each `-` written `_1` and each `/` written `_` (`cn_test_todo_0`; `cn_test_api_user_0` for `api/user`; `cn_test_api_0user_0` for `api_user`; section 5.11, rule 1) |
| the hidden case | `cnMoved` |
| names that a printed form adds in its own scope | `cn_v`, `cn_o`, `cn_e`, `cn_k`, `cn_a`, `cn_a<i>`, `cn_f<i>`, `cn_0`, `cn_1`, ...; `cn_n`, the name parameter of the access function of a pattern over a lazy cell (section 5.7) |
| variant test and payload read (section 5.2) | `cnIs_Circle`, `cnGet_Circle_radius` |

Two rules of Swift need a made name:

1. **A member hides a top-level name.** Inside a type, Swift reads `size(1, 2)` as the member `size` when the type has one, also when only the top-level function takes these arguments. So for each top-level function, `const` and `let` whose name is also the name of a field or a method of a type of the file, the file has a private item `cn_u_<name>` that forwards to it, and the text inside a type uses that name. Outside a type the name stays. A record or an enum of the module with such a name has the alias `private typealias cn_u_<name> = <name>`, which a body inside a type uses; a signature keeps the name, because Swift reads a type there.

   ```swift
   nonisolated private func cn_u_size(_ width: Int, _ height: Int) -> Int { size(width, height) }
   nonisolated private var cn_u_limit: Int { limit }
   @MainActor private var cn_u_names: [String] { names }   // a `const` whose cell is lazy
   @MainActor private var cn_u_items: [String] { _read { yield items } _modify { yield &items } }
   ```
2. **A type parameter that no parameter names.** Swift finds a type argument from the arguments of a call. It rejects a type parameter that only the body names, and it cannot find one that only the result names when nothing around the call gives the type (`gen<int>().length`). So the function takes one more argument for each of them, `_ cn_m0: T.Type`, and a call passes `Int.self`, or `(@MainActor (Int) -> Int).self` for a function type (CD-swift-47). A public function keeps its parameters; a call of it writes the type of the result, `(gen() as [Int])`.

### 3.7 Where the printer writes a declaration name

The import set of `../toolchain/ir.md`, section 11.3, step 12, holds each declaration whose name the printer writes. The Swift printer writes a declaration name in these places, and nowhere else:

1. the type of a local, a parameter, a result, a field, a payload, a type argument and a written type of a closure;
2. a record literal (`Item(id: 1, ...)`) and the type of a variant literal when it is not known from the context;
3. a call of a function, a static function (`Counter.make(...)`), a derived item (`cn_show_Item_into`), a default function and a lazy cell access function (`cn_get_limits()`);
4. a read or a write of a top-level binding of another module (`limit`, `count = 2`, `cn_get_cache()`);
5. a conformance (`extension Item: CnJson`) and the reader call of a field (`Shape.cnJsonR(r)`).

### 3.8 The project files of PRJ7 and the recorded API

- `cn_rec.swift` holds each inline record type of PRJ7 as an internal `nonisolated struct` with the name of PRJ7, sorted by name, each followed by its `CnJson` conformance when a module needs its JSON codec (`ModuleMeta::json_shapes`; `../toolchain/architecture.md`, section 11.4, CD-architecture-23; L12). Its other derived items are structural items of the modules that use it (section 6.1). The type has one type parameter for each field, in the order that the type writes, so it is printed as a generic type of section 5.3: `{ x: int, y: string }` is `CnRec_x_y<Int, String>` (`../language/interop.md`, section 9.2, note 5). With no inline record type, the file holds only its head (section 15.3).

```swift
// Generated by canoa from canoa.json. Do not edit.

nonisolated struct CnRec_x_y<A, B> {
    var x: A
    var y: B
}

extension CnRec_x_y: Sendable where A: Sendable, B: Sendable {}
```
- The recorded API `.canoa/api/swift.txt` follows `../language/interop.md`, section 10.2. The native text of each kind:

| Kind | Native text |
| --- | --- |
| `fn` | `nonisolated public func addTodo(_ list: inout [Todo], _ title: String) -> Todo` with `[free]`; `@MainActor public func applyTwice(_ f: @escaping @MainActor (Int) -> Int, _ x: Int) -> Int`; an `async` free function starts with `nonisolated(nonsending) public func` |
| `fn` in `impl` (`Counter.make`) | `nonisolated public static func make(_ name: String) -> Counter`; a method: `nonisolated public func label() -> String`; a `&self` method: `nonisolated public mutating func bump()` |
| `type` (record) | `nonisolated public struct Todo { public var id: Int; public var title: String; public var done: Bool; public var note: String? }` |
| `type` (alias) | `public typealias Ids = [Int]` |
| `type` (`extern type`) | `public typealias Clock = ContinuousClock` (the native text of the declaration) |
| `enum` | `nonisolated public enum Shape { case circle(radius: Double); case rect(width: Double, height: Double); case empty }`; with raw values: `nonisolated public enum Align: String { case left = "left"; case right = "right" }` |
| `const` | `nonisolated public let limit: Int` (`nonisolated(unsafe)` when the type is not `Sendable`); a lazy cell: `@MainActor public func cn_get_table() -> [Int]`, the head of its access function (section 5.7) |

The type line leaves out the conformances and the members that the printer adds: the written `init` of a record, the written `init?(rawValue:)` of an enum with raw values, the accessors and the members printed for derived items (`../language/interop.md`, section 10.2, rule 4). A `public` enum has no hidden case (section 5.2). It keeps the word `nonisolated` of the head (`../language/interop.md`, section 10.2, rule 4). An alias and an `extern type` are a `typealias`, which takes no isolation word (TGT4; measured: "

An `extern` declaration that is not `public` has no line in the recorded API. The hover prints its entry with `ApiDecls::One`, using `../language/interop.md`, section 10.2, rule 6: the generated function head for an inline `extern fn`, the host function head for a host-form `extern fn`, and the alias for an `extern type`. The host forms `extern fn deviceName(): string` and `extern fn readSetting(key: string): Result<string, Error>` show `func deviceName() -> String` and `func readSetting(_ key: String) throws -> String`, with no isolation word: a host function compiles in both modes (section 5.8, rule 5). A non-public `extern type` shows its entry (`UIView`), because section 5.9 declares no alias for it.

### 3.9 Where the runtime goes (TGT6)

The runtime is Swift source in the build unit, `cn_rt.swift`, written by the tool, never a package dependency (TGT6). Its declarations are `public` when the native API uses them (`CnMap`, `CnSet`, `CnTuple2` to `CnTuple6`, `CnError`, `CnResult`, `CnVoid`, `CnTask`, the protocols of section 4.4, `cnMain` support); the others are `public` too, so a host file of the same package can call them, but they are not part of the recorded API. The tool writes only the parts that the build unit uses (section 12.1).

### 3.10 The name space of a conformance case

With `EmitOptions::namespace` set (TEST1; `../toolchain/testing.md`, section 6.3), the prefix `<id>_` stands on every top-level name of the case, including `public` names and the names of `cn_rec` and `cn_test`, and on every file name. It never stands on a runtime name: ID3 keeps case names apart from runtime names. A case with host files is never built with a name space, because FFI2 reaches a host function by a fixed name.

## 4. Type mapping

### 4.1 The table

Every Canoa type has one Swift form. A form in this table is the form of a value; section 4.4 adds the forms of function types, and section 5.5 the forms of parameters.

| Canoa | Swift | Notes |
| --- | --- | --- |
| `bool` | `Bool` | |
| `int` | `Int` | 64 bits; values stay in -(2^53 - 1) to 2^53 - 1 (NUM1). |
| `float` | `Double` | |
| `i8`, `i16`, `i32`, `i64` | `Int8`, `Int16`, `Int32`, `Int64` | `../language/numbers-and-text.md`, section 5.1. |
| `u8`, `u16`, `u32`, `u64` | `UInt8`, `UInt16`, `UInt32`, `UInt64` | |
| `f32` | `Float` | |
| `char` | `Unicode.Scalar` | |
| `string` | `String` | UTF-8 storage; semantics by the runtime (STR5, section 12). |
| `Bytes` | `[UInt8]` | `../language/numbers-and-text.md`, section 12. |
| `void` | no result type; `CnVoid` as a type argument | `Result<void, Error>` is `CnResult<CnVoid, CnError>`; the value is `CnVoid()` (L11). |
| `never` | `Never` | Only as a result type. |
| `T?` | `T?` | Section 4.2 for an optional of an optional. |
| `T[]` | `[T]` | Copy on write; a change in place keeps one buffer (TGT4). |
| `Map<K, V>` | `CnMap<K, V>` | Insertion order, one lookup per access (TGT3, TGT4). |
| `Set<T>` | `CnSet<T>` | |
| `[A, B]` to `[A, B, C, D, E, F]` | `CnTuple2<A, B>` to `CnTuple6<A, B, C, D, E, F>` | Fields `p0` to `p5`. A tuple with more than 6 parts is the error of TGT4 (issue 18). |
| a record type `T` | `struct T` | Section 5.1. |
| an inline record type | the `struct` of PRJ7 in `cn_rec.swift` | Section 3.8. |
| an enum without payload | `enum T: Hashable, Sendable` | Section 5.2. |
| an enum with payload | `enum T: Sendable`; `indirect enum` when it holds itself (`indirect` mark) | Section 5.2. |
| an enum with raw values | `enum T: String` or `enum T: Int`, with `CaseIterable, Hashable, Sendable` | Section 5.2. |
| an alias | `typealias` | Section 5.3. |
| a generic type `Box<T>` | `struct Box<T>` or `enum Box<T>` | Section 5.3. |
| a type parameter `T` | `T`, with the runtime protocols of its constraints | Section 5.6 (TYP13). |
| a function type | section 4.4 | |
| `Task<T>` | `CnTask<T>` | A `@MainActor` final class (section 10). |
| `Result<T, E>` | `CnResult<T, E>` | Cases `ok(T)` and `err(E)` (FFI9). |
| `Error` | `CnError` | Fields `name` and `message` (section 12.2). |
| `TextWriter` | `CnWriter` | `../language/numbers-and-text.md`, section 11.5. |
| `Range` | `CnRange` | A `struct` made by `init(start:end:closed:)`, with `reversed()` and `step(_:)` (sections 7.3 and 12.2). |
| `json.Value` | `CnJsonValue` | An `indirect enum` (section 12.2). |
| `json.JsonError` | `CnJsonError` | `message` and `path`. |
| `http.Headers`, `http.Request`, `http.Response`, `http.HttpError`, `http.HttpErrorKind`, `http.FetchOptions`, `http.ServeOptions` | `CnHeaders`, `CnHttpRequest`, `CnHttpResponse`, `CnHttpError`, `CnHttpErrorKind`, `CnFetchOptions`, `CnServeOptions` | Types only; `fetch` and `serve` have no Swift form in 0.1 (STD4) [next]. |
| an `extern type` | its native text for `swift` (FFI2) | Written as given. |
| the foreign value type of TypeScript | none | It exists only in an IR that only TypeScript prints (`../toolchain/ir.md`, section 4.3, rule 10). |

A type that a declaration file declares lives in the runtime, with the `Cn` prefix, and the runtime holds all its derived functions (TGT6; `../toolchain/ir.md`, section 8.1, rule 4) (CD-swift-21).

### 4.2 An optional of an optional (R3-001)

Canoa has no optional of an optional: `(T?)?` is `T?` (TYP4). Swift has one. The printer flattens where the Canoa type says so:

1. In code that is not generic, a member of the list of TYP4 (`at`, `first`, `last`, `find`, `findLast`, `pop`, `shift`, `get`) on a collection whose element or value type is optional gives `X?`, not `X??`: `xs.at(i)` on `(int?)[]` prints `cnFlat(cnAt(xs, i))`, and `m.get(k)` on `Map<string, int?>` prints `cnFlat(m.get(k))`. `cnFlat` turns `.some(nil)` into `nil` (section 12.2). `min` and `max` of TYP4 need no flatten: their element type is `Comparable`, and no optional type is (TYP7). Section 13 gives the form of each member. (CD-swift-13)
2. In generic code nothing is flattened. `U?` is the native `U?`; with `U = X?` it is `X??`. A null test on a value of type `U?` is the native `== nil`, true only for the outer `nil` (R4-001). The checker allows no null test on a value of a type parameter itself (R4-001), so the printer never writes one.

### 4.3 `void` and `never`

- A function with the result `void` prints no `->`. `return` with no value prints `return`.
- A function with the result `never` prints `-> Never`. Its body ends in a call of a `Never` function (`cnTrap`, `cnUnreachable`, `cnExit`) or in a loop with no exit.
- `void` as a type argument is `CnVoid`, an empty `struct` of the runtime that is `Sendable`, `Equatable` and `CnJson` (L11).

### 4.4 Function types and isolation

A function type takes one of five forms. `A'` and `R'` are the forms of the parameter and result types.

| Place | Swift |
| --- | --- |
| a parameter that the body only calls (only-called, `Borrowing`) | `(A') -> R'` (not escaping, no isolation word) |
| a parameter that the body keeps (stores, captures in a kept lambda, returns), and every function-typed parameter of a `public` function (its native entry and its body `cn_b_<name>`), of an `extern fn` and of a function type | `@escaping @MainActor (A') -> R'` |
| a field, a local, an array element, a type argument, a result | `@MainActor (A') -> R'` |
| an `&` parameter | `inout @MainActor (A') -> R'`, with no `@escaping`, which Swift refuses after `inout` |
| an `async` function type | `@MainActor (A') async -> R'`, with `@escaping` as above |

The mark `FnType::kept` chooses between the first two rows (`../toolchain/ir.md`, section 12.4); a `public` function, an `extern fn` and a function value always take a function-typed parameter as kept (TGT4, ASY3). So a function type that takes a function prints `@MainActor (@escaping @MainActor (Int) -> Int) -> Int`. A `@MainActor` function type is `Sendable` (Swift 6 makes a global-actor function type `@Sendable`; `../language/execution.md`, section 4.7), so a record that holds one stays `Sendable`. An only-called parameter has no isolation word, so a free function can take it and call it (the sample `largest`, section 15).

## 5. Declarations

The samples of this section come from one package. Each Canoa sample is followed by the exact Swift text that the printer writes for it. Section 6 gives the derived items that follow each type.

### 5.1 Records

```canoa
export type Todo = {
  id: int,
  title: string,
  done: bool = false,
  note?: string,
  tags: string[] = [],
}
```

```swift
// src/todo.cn:1
nonisolated struct Todo: Sendable {
    var id: Int
    var title: String
    var done: Bool
    var note: String?
    var tags: [String]
}
```

1. A record is a `nonisolated struct` with the fields in declaration order. A field `x?: T` is `var x: T?`. Every field is `var`, because a place of the record can change a field (VAL6).
2. The `struct` is `Sendable` when every field type is `Sendable`. The generated types, the runtime types of section 4.1 and `@MainActor` function types are `Sendable`; an `extern type` is `Sendable` when its native type is. A record that holds a non-`Sendable` extern type prints no `Sendable`.
3. A field default (`= false`, `= []`) is not a Swift default. A record literal writes every field in declaration order (`fields_in_written_order` is false), and a missing field gets the `FieldInit` that lowering gives (`../toolchain/ir.md`, sections 4.4 and 10.2.7): for a constant default of a record type of the same module, a copy of the constant expression; for any other default, and for every default of a record type of another module, a call of the hidden field default (`cn_default_Todo_tags()` in another module); for a missing optional field, `nil`. So `{ id: 1, title: "a" }` in `src/todo.cn` prints `Todo(id: 1, title: "a", done: false, note: nil, tags: [])`.
4. Swift makes the memberwise `init` of a non-public `struct`. A `public` record has a written `public init` with every field, in declaration order, with labels and no defaults (TGT4; `../language/interop.md`, section 10.1):

```swift
// src/todo.cn:1
nonisolated public struct Todo: Sendable {
    public var id: Int
    public var title: String
    public var done: Bool
    public var note: String?
    public var tags: [String]

    // src/todo.cn:1
    nonisolated public init(id: Int, title: String, done: Bool, note: String?, tags: [String]) {
        self.id = id
        self.title = title
        self.done = done
        self.note = note
        self.tags = tags
    }
}
```

The head of a `public` record starts with `nonisolated` as every type head does (section 10.1, rule 4). A field whose name is a keyword takes the internal name `cn_f<i>` (section 3.4, rule 4).

### 5.2 Enums

**Without payload.**

```canoa
export enum Align { Left, Center, Right }
```

```swift
// src/todo.cn:9
nonisolated enum Align: Hashable, Sendable {
    case left
    case center
    case right
}
```

An enum without payload is `Hashable` (`swift_hashable`, `../toolchain/ir.md`, section 8.4), so its `==` is native, and it is a key of `CnMap` through `extension Align: CnKey {}` (section 6.1). `x is .Left` prints `(x == .left)`.

**With payload.**

```canoa
enum Event {
  Click(x: int, y: int),
  Key(name: string),
  Quit,
}
```

```swift
// src/todo.cn:11
nonisolated private enum Event: Sendable {
    case click(x: Int, y: Int)
    case key(name: String)
    case quit
}

// src/todo.cn:11
extension Event {
    nonisolated var cnIs_Click: Bool {
        if case .click = self { return true }
        return false
    }
    nonisolated var cnIs_Key: Bool {
        if case .key = self { return true }
        return false
    }
    nonisolated var cnIs_Quit: Bool {
        if case .quit = self { return true }
        return false
    }
    nonisolated var cnGet_Click_x: Int {
        if case .click(x: let v, y: _) = self { return v }
        cnUnreachable()
    }
    nonisolated var cnGet_Click_y: Int {
        if case .click(x: _, y: let v) = self { return v }
        cnUnreachable()
    }
    nonisolated var cnGet_Key_name: String {
        if case .key(name: let v) = self { return v }
        cnUnreachable()
    }
}
```

1. Each variant is a `case` with the payload labels of its fields: construction prints `.click(x: 1, y: 2)` and a pattern prints `case .click(x: let x, y: let y)`.
2. **Accessors.** Swift does not narrow, and `is` with a case is not an expression. So the extension after an enum with payload holds, for each variant `V`, the test `cnIs_V`, and for each payload field `f`, the read `cnGet_V_f`, with the Canoa spellings of `V` and `f`. A legalized test `e is .V` (`../toolchain/ir.md`, section 11.4, rows 3 and 9) prints `e.cnIs_V`, and the read `e.V.f` of a narrowed value prints `e.cnGet_V_f`. A read on the wrong case calls `cnUnreachable()`, which never happens after the test. The accessors have no visibility word in a private or export enum and `public` in a `public` enum. (CD-swift-8)
3. **The hidden case.** An enum gets the hidden case `cnMoved` when its declaration has the mark `swift_moved_case`: it is not `public`, it has a payload, and every variant has a payload (TGT4, L13; `../toolchain/ir.md`, section 4.4, rule 2). The mark does not depend on whether a payload changes in place; the change in place uses the case (`../toolchain/ir.md`, section 6.2, point 8). It stands last: `case cnMoved`. It gets no accessor, and every generated `switch` and `==` on the enum has the arm `case .cnMoved: cnUnreachable()` (`../toolchain/ir.md`, section 8.4, rule 4). Section 9.3 gives the change in place. The printer also writes the hidden case and its arms in an enum that has no finite value also when each type argument has one, `enum Endless<T> { Next(rest: Endless<T>, value: T) }`, `public` or not: swiftc rejects an enum with only recursive cases, and it gives "will never be executed" for the code after a call or a read whose type has no value.

**With raw values.**

```canoa
export enum Color: string {
  Red = "red",
  Green = "green",
}

enum Level: int {
  Low = 1,
  High = 10,
}
```

```swift
// src/todo.cn:20
nonisolated enum Color: String, CaseIterable, Hashable, Sendable {
    case red = "red"
    case green = "green"

    // src/todo.cn:20
    nonisolated init?(rawValue: String) {
        if cnStrEq(rawValue, "red") {
            self = .red
        } else if cnStrEq(rawValue, "green") {
            self = .green
        } else {
            return nil
        }
    }
}

// src/todo.cn:25
nonisolated private enum Level: Int, CaseIterable, Hashable, Sendable {
    case low = 1
    case high = 10
}
```

1. `Color.all` prints `Color.allCases`; `Color.from(raw)` prints `Color(rawValue: raw)`; the raw value of `c` prints `c.rawValue` (MOD5).
2. A `string` raw enum has a written `init?(rawValue:)` that compares with `cnStrEq`, because the native one compares with the native `==` (STR5). An `int` raw enum keeps the native one. (CD-swift-6)
3. A variant called `AllCases` is the error of MOD5.

A written initializer of a `public` string raw enum is `nonisolated public init?(rawValue: String)`, because it satisfies `RawRepresentable`. It is the native form of `from` (MOD5). The recorded head `nonisolated public enum Color: String` implies it, so no separate recorded line lists it (section 3.8; R5-062).

### 5.3 Aliases and generic types

```canoa
export type Ids = int[]

export type Pair<A, B> = { first: A, second: B }

enum Outcome<T> {
  Done(value: T),
  Pending,
}
```

```swift
// src/todo.cn:30
typealias Ids = [Int]

// src/todo.cn:32
nonisolated struct Pair<A, B> {
    var first: A
    var second: B
}

// src/todo.cn:32
extension Pair: Sendable where A: Sendable, B: Sendable {}

// src/todo.cn:34
nonisolated private enum Outcome<T> {
    case done(value: T)
    case pending
}

// src/todo.cn:34
extension Outcome: Sendable where T: Sendable {}
```

1. An alias is a `typealias` with the word of its visibility. Uses print the alias name.
2. A generic type has the type parameters with no constraint. `Sendable` is conditional on every type parameter. The derived conformances are conditional on the protocols that their parts need: `extension Pair: CnShow where A: CnShow, B: CnShow`, and the same for `CnEq`, `CnCompare` and `CnJson` (`../toolchain/ir.md`, section 8.5). A phantom type parameter (`rust.md`, section 5.1, point 5) is a part of no value, so no conformance names it. An enum without payload holds no value of its type parameters: also when it has some, its head is `enum Side<T>: Hashable, Sendable`, with no conditional `Sendable`, and `extension Side: CnKey {}` follows (section 5.2).
3. The accessors of `Outcome` follow the rule of section 5.2 and are generic with the enum.

### 5.4 `impl`: methods, `&self` methods and static functions

```canoa
export type Counter = { name: string, count: int }

impl Counter {
  const START = 0

  fn make(name: string): Counter {
    return { name, count: Counter.START }
  }

  fn label(self): string {
    return `${self.name}=${self.count}`
  }

  fn add(&self, n: int) {
    self.count += n
  }
}
```

```swift
// src/todo.cn:40
nonisolated struct Counter: Sendable {
    var name: String
    var count: Int
}

// src/todo.cn:42
extension Counter {
    // src/todo.cn:43
    nonisolated static let START: Int = 0

    // src/todo.cn:45
    nonisolated static func make(_ name: consuming String) -> Counter {
        return Counter(name: name, count: Counter.START)
    }

    // src/todo.cn:49
    nonisolated func label() -> String {
        return "\(self.name)=\(self.count)"
    }

    // src/todo.cn:53
    nonisolated mutating func add(_ n: Int) {
        self.count = cnIntAdd(self.count, n)
    }
}
```

1. The functions of all `impl` blocks of a type are printed in one `extension T { }` at the place of the first `impl` of the type in IR order (`../toolchain/ir.md`, section 4.2, rule 2), in source order, each with its position comment. The extension has the position comment of the first `impl`. The derived items of the type stay right after the type (section 6.1); in the shared sample the extension of `Shape` stands after the items of `Item` (section 15.2). (CD-swift-7)
2. A function with `self` is an instance method; with an owned `self` (`ParamMode::Owned`: the body stores `self` on every path) it is a `consuming func` (`../toolchain/ir.md`, section 4.5, rule 1; TGT4); with `&self` it is `mutating`; without `self` it is `static`. The other parameters follow section 5.5: `make` stores the whole parameter `name` on every path, so `name` is owned and prints `consuming`. A constant of the `impl` is a `static let`.
3. A call prints `Counter.make("a")`, `c.label()`, `c.add(2)`. A call of a `&self` method on a place `p` prints `p.add(2)`; Swift passes `p` in place.
4. The isolation word of each function follows section 10.1. A `static let` is `nonisolated` when its type is `Sendable`, else `@MainActor` (`../language/execution.md`, section 4.7).

### 5.5 Functions and parameters

| Canoa parameter | Swift parameter |
| --- | --- |
| read-only `x: T` | `_ x: T` |
| `&x: T` | `_ x: inout T`; a call passes `&p` |
| owned (the fact of VAL5: the body stores the whole parameter on every path) | `_ x: consuming T` (TGT4); `_ x: T` for a value that holds an `indirect` case and for an optional that the body reads through `x!`, because swiftc 6.4.2 stops in its move checker for them |
| `x?: T` | `_ x: T? = nil` (rule 3) |
| `x: T = d` | `_ x: T = <d>` (rule 3); `<d>` is the native default of `ParamDefault::native`: `lit` printed by section 7.2, or the call `cn_default_<func>_<i>()` (`../toolchain/ir.md`, sections 10.2.6 and 12.4) |
| `...xs: T[]` | `_ xs: [T]`; a call passes `[a, b]` (no Swift variadic) |
| a function | section 4.4 |
| a pattern parameter | `_ cn_arg<i>: T`, and the first statements of the body bind the pattern (section 7.1) |

1. Every parameter has the label `_`, so a call prints no label (`../language/interop.md`, section 9.3).
2. A `public` function and an `extern fn` print no native default, on the native entry or on the body `cn_b_<name>`: `ParamDefault::native` is false there, and lowering already replaced each left-out argument of a Canoa call by a call of `cn_default_<func>_<i>()` (`../toolchain/ir.md`, section 10.2.6, rule 3). A native caller passes every argument (`../language/interop.md`, section 10.1, point 10). A rest parameter is `_ xs: [T]` on every function, and a pattern parameter of a `public` function is an error of that section.
3. **Defaults.** `legalize` decides every default (`../toolchain/ir.md`, section 10.2.6, rule 5, and section 11.4, row 8; `default_params` is `NotMainActor`). (CD-swift-9)
   - **Declaration.** A parameter prints `= <d>` exactly when `ParamDefault::native` is true, also when a parameter without a default follows it (Swift accepts a default on any parameter; measured, section 16). `native` is false when the default function is `@MainActor` and the function is not, because swiftc rejects that native default. The message is "main actor-isolated default value in a nonisolated context" for `nonisolated` and `nonisolated static`, and "main actor-isolated default value in a caller isolation inheriting-isolated context" for `nonisolated(nonsending)` (measured). The default function has its own isolation by section 10.1.
   - **Call.** No `Arg::Default` reaches the printer. `legalize` has dropped the trailing run of left-out arguments whose defaults are native, and has replaced every other one with the call `cn_default_<func>_<i>()`, which the printer writes as any call. Every parameter has the label `_`, so Swift binds by position. A rest parameter always gets an argument, `[]` when the call passes no value, so a left-out argument before it is always passed.
   - A left-out argument runs the default function at the call in both forms, and the caller counts it as a call (`../language/types-and-checking.md`, section 16, point 1), so a caller of a function whose default function is `@MainActor` is `@MainActor` too (section 10.1).

```canoa
fn open(path: string, mode: string = "r", ...flags: string[]): bool {
  return flags.length > 0 || mode == "w"
}

fn tag(name: string, level: int = 1): string {
  return name.repeat(level)
}
```

```swift
// src/files.cn:1
nonisolated private func open(_ path: String, _ mode: String = "r", _ flags: [String]) -> Bool {
    return flags.count > 0 || cnStrEq(mode, "w")
}

// src/files.cn:1
nonisolated private func cn_default_open_1() -> String {
    return "r"
}

// src/files.cn:5
nonisolated private func tag(_ name: String, _ level: Int = 1) -> String {
    return cnStrRepeat(name, level)
}

// src/files.cn:5
nonisolated private func cn_default_tag_1() -> Int {
    return 1
}
```

After `legalize` the calls `open("a.txt")` and `tag("x")` print `open("a.txt", cn_default_open_1(), [])` and `tag("x")`. The hidden default functions exist for every default (`../toolchain/ir.md`, section 10.2.6, rule 1) and follow their function (section 4.2, rule 2 of that chapter).

### 5.6 Generic functions and bounds (TYP13)

```canoa
export fn maxOf<T extends Comparable & Display>(xs: T[]): T? {
  let best: T? = null
  for (const x of xs) {
    if (best == null || compare(x, best!) > 0) {
      best = x
    }
  }
  return best
}
```

```swift
// src/todo.cn:60
nonisolated func maxOf<T: CnCompare & CnShow>(_ xs: [T]) -> T? {
    var best: T? = nil
    for x in xs {
        if best == nil || x.cnCmp(best!) > 0 {
            best = x
        }
    }
    return best
}
```

Each constraint of TYP13 is one runtime protocol (`TypeParam::needs`; `../toolchain/ir.md`, section 8.5). `Display` is the one protocol `CnShow` for the needs `Show` and `Inner`. Swift gets no hidden argument: the protocol carries the functions. (CD-swift-14)

| Constraint | Protocol | Use in a generic body |
| --- | --- | --- |
| `Equatable` | `CnEq` | `a == b` prints `a.cnEq(b)`; `a != b` prints `!a.cnEq(b)` |
| `Hashable` | `CnKey` (refines `CnEq`) | a key of `CnMap` and `CnSet` |
| `Comparable` | `CnCompare` | `compare(a, b)` prints `a.cnCmp(b)`; `a < b` prints `(a.cnCmp(b) < 0)` |
| `Display` | `CnShow` | a template hole prints `x.cnShow(&cn_w1)`; the inner text prints `x.cnShowInner(&cn_w1)`; the text alone prints `cnShowText(x)` |
| `Json` | `CnJson` | `x.cnJsonW(w)`, `T.cnJsonR(r)`, `x.cnIsNull` |
| `Joinable` | `CnShow` | `cnJoin(xs, sep)` |
| `Copy` | none | Swift copies every value (TGT4) |

A null test `best == nil` is on `T?`, so it is native (R4-001). `best!` is proved by the `||` before it (`#proved`), so it is the native `!`.

### 5.7 Top-level `const` and `let` (VAL8)

```canoa
export const limit = 10
export const names = ["a", "b"]
export let count = 0
export let label = "start"
export const table = load()
export let log: string[] = []
const [low, high] = bounds()
export let [lo, hi] = pair()
```

```swift
// src/cfg.cn:1
nonisolated let limit: Int = 10

// src/cfg.cn:2
nonisolated let names: [String] = ["a", "b"]

// src/cfg.cn:3
@MainActor var count: Int = 0

// src/cfg.cn:4
@MainActor var label: String = "start"

// src/cfg.cn:5
@MainActor var cn_cell_table: CnCell<[Int]> = CnCell()

// src/cfg.cn:5
@MainActor func cn_get_table() -> [Int] {
    if cn_cell_table.state == 0 {
        cn_cell_table.state = 1
        cn_cell_table.value = load()
        cn_cell_table.state = 2
    } else if cn_cell_table.state == 1 {
        cnTrap("table is used while it is being initialized")
    }
    return cn_cell_table.value!
}

// src/cfg.cn:6
@MainActor var log: [String] = []

// src/cfg.cn:7
@MainActor private var cn_cell_cn_state_low: CnCell<CnTuple2<Int, Int>> = CnCell()

// src/cfg.cn:7
@MainActor private func cn_get_cn_state_low(_ cn_n: String) -> CnTuple2<Int, Int> {
    if cn_cell_cn_state_low.state == 0 {
        cn_cell_cn_state_low.state = 1
        cn_cell_cn_state_low.value = bounds()
        cn_cell_cn_state_low.state = 2
    } else if cn_cell_cn_state_low.state == 1 {
        cnTrap(cn_n + " is used while it is being initialized")
    }
    return cn_cell_cn_state_low.value!
}

// src/cfg.cn:8
@MainActor var cn_cell_cn_state_lo: CnCell<CnTuple2<Int, Int>> = CnCell()

// src/cfg.cn:8
@MainActor func cn_get_cn_state_lo(_ cn_n: String) -> CnTuple2<Int, Int> {
    if cn_cell_cn_state_lo.state == 0 {
        cn_cell_cn_state_lo.state = 1
        cn_cell_cn_state_lo.value = pair()
        cn_cell_cn_state_lo.state = 2
    } else if cn_cell_cn_state_lo.state == 1 {
        cnTrap(cn_n + " is used while it is being initialized")
    }
    return cn_cell_cn_state_lo.value!
}

// src/cfg.cn:8
@MainActor func cn_get_lo() -> Int {
    return cn_get_cn_state_lo("lo").p0
}

// src/cfg.cn:8
@MainActor func cn_get_hi() -> Int {
    return cn_get_cn_state_lo("hi").p1
}
```

The forms (`../language/execution.md`, section 4.7; CD-execution-21):

| Binding | Text |
| --- | --- |
| plain `const` | `nonisolated let x: T = v`; `nonisolated(unsafe) let x: T = v` when `T` is not `Sendable` |
| plain `let` | `@MainActor var x: T = v` |
| lazy cell `x` | `@MainActor var cn_cell_x: CnCell<T> = CnCell()` and the access function `@MainActor func cn_get_x() -> T` above |
| pattern over a plain cell (`StateInit::Part`, CD-ir-35) | the cell `nonisolated private let cn_state_a: CnTuple2<Int, Int> = CnTuple2(1, 2)`, then each name as a plain binding whose value is its part: `nonisolated let a: Int = cn_state_a.p0` (`@MainActor var` for `let`) |
| pattern over a lazy cell | the cell as a lazy cell named `cn_state_<first>`, whose access function takes the name of the use, `_ cn_n: String`, and traps with `cnTrap(cn_n + " is used while it is being initialized")` (`../language/execution.md`, section 4.2, CD-execution-17); each name that is not private gets `cn_get_<name>()`, which passes its name and returns its part |

**A change in place of a lazy `let`** (TGT3). The printed text reaches the value through a computed `var x` with `get`, `set` and `_modify { yield &cn_cell_x.use().value }`. With `get` and `set` alone, `cnPush(&x, v)` copies the list for each push, so a loop of `n` pushes costs `n * n`.

1. **`CnCell<T>`** is a runtime `struct` with `state: UInt8` (0 not initialized, 1 running, 2 done) and `value: T?`. One `@MainActor var` holds both, so the storage has the one name `cn_cell_<x>` of `../toolchain/ir.md`, section 12.5 (R5-067). The state "failed" is never seen on Swift: every trap stops the process (`../language/execution.md`, section 5.9). `value!` is proved by the state 2. (CD-swift-23)
2. **Visibility.** A plain binding and an access function take the word of the binding. A `public` binding is always a plain `const` with one literal or variant, `nonisolated public let limit: Int = 10`; every other `public` binding is the error `public-binding` (MOD2, R5-042). The storage `cn_cell_<x>` takes the word of the binding too, so that a write from another module can reach it; the storage of a private binding is `private`.
3. **Uses** in any module:

| Use | Text |
| --- | --- |
| read of a plain binding `x` | `x` |
| write of a plain `let` | `x = v`; a change in place `cnPush(&log, "a")` |
| read of a lazy cell | `cn_get_table()` |
| write of a lazy cell, or a change in place | `_ = cn_get_x()` first, then the write on `cn_cell_x.value!`: `cn_cell_x.value! = v`, `cnPush(&cn_cell_x.value!, v)` |
| read of a name over a lazy cell | `cn_get_lo()` (another module, or a non-private name); `cn_get_cn_state_low("low").p0`, and `cn_get_cn_state_low("high").p1` for `high` (a private name in its module) |
| write of a name over a lazy cell | `_ = cn_get_cn_state_lo("lo")`, then `cn_cell_cn_state_lo.value!.p0 = v` |

4. A function that reads or writes a `@MainActor var` is a main-actor function (ASY3, section 10.1).
5. **Functions that print `@inline(__always)`.** Swift decides before its own inliner runs where one test covers a whole loop, for the exclusivity check (C-18) and for the test that a list has one owner. So the printer asks for the body in the caller in two cases. The function is not `public`, not `async`, not recursive, not a method and has no Swift attribute of the user. (CD-swift-43)
   - It uses module state, is not generic and is small, counted with the small functions that it calls.
   - It is private and has an `&` parameter, and the file names it one time, in a call from a function that is not recursive. Its size does not matter, because the body still stands one time in the program.

   The checks stay on. Swift itself moves a test out of a loop, and only when that keeps the behavior.

### 5.8 `extern fn`: the host form, the inline form and the check line

````canoa
extern fn deviceName(): string
extern fn share(title: string, tags: string[]): bool
extern fn readSetting(key: string): Result<string, Error>
extern fn nowMs(): int { swift`Int(Date().timeIntervalSince1970 * 1000)` }

swift```
import Foundation
```
````

```swift
// Generated by canoa from src/device.cn. Do not edit.

import Foundation

// src/device.cn:1
@MainActor private func cn_check_deviceName() -> String {
    return deviceName()
}

// src/device.cn:2
@MainActor private func cn_check_share(_ cn_0: String, _ cn_1: [String]) -> Bool {
    return share(cn_0, cn_1)
}

// src/device.cn:3
@MainActor private func cn_check_readSetting(_ cn_0: String) throws -> String {
    return try readSetting(cn_0)
}

// src/device.cn:3
@MainActor private func cn_x_readSetting(_ key: String) -> CnResult<String, CnError> {
    do {
        return .ok(try readSetting(key))
    } catch {
        return .err(CnError(error))
    }
}

// src/device.cn:4
@MainActor private func nowMs() -> Int {
    cnIntIn(Int(Date().timeIntervalSince1970 * 1000))
}
```

1. **Host form** (FFI2). The host writes a function with the same name in a Swift file of the same native module, with the types of the boundary table (`../language/interop.md`, section 9.2) and no labels: `func readSetting(_ key: String) throws -> String`. The printer writes the check line `cn_check_<name>` with the parameters `cn_0`, `cn_1`, ...; Swift compiles it only when the host function has the expected type (`../language/interop.md`, section 3.4).
2. A host function with the result `Result<T, Error>` is `throws -> T'`. The printer writes the wrapper `cn_x_<name>`; a call prints `cn_x_readSetting(key)`. `CnError(error)` gives the name and the message of section 12.2. When `T` needs the entry conversion, it stands inside `.ok`: `return .ok(cnIntIn(try readCount(key)))` for `Result<int, Error>`. A failed check is a trap, which the `catch` does not take (`../language/interop.md`, section 3.7, rule 7).
3. Any other host call prints the host name: `deviceName()`, `share(title, tags)`. An `int` result prints `cnIntIn(<call>)`, which traps `conversion out of range` outside -(2^53 - 1) to 2^53 - 1 (`../language/interop.md`, section 9.3).
4. **Inline form.** The function body is the text as one expression with no `return`: `{ <text> }`, and `{ cnIntIn(<text>) }` for the result `int` (FFI2, TGT4; `../language/interop.md`, section 3.3). The body stands on its own line, as every body does. With the result `Result<T, Error>` the body is the catch of item 2 around the text: `do { return .ok(try <text>) } catch { return .err(CnError(error)) }`, with `.ok(cnIntIn(try <text>))` for `Result<int, Error>` (`../language/interop.md`, section 3.7, rule 1). `Date` needs `Foundation`, so the module has a raw block with `import Foundation`, printed after the head (section 5.10).
5. **Isolation.** An extern function and every function that calls one are main-actor functions (ASY3). A host function compiles in both isolation modes, because the check line and the call are on the main actor.
6. **Flush.** Before each call of an extern function, the IR has `RtOp::Flush` (L9), printed `cnFlushOut()`: one length test, and a write of the buffer to standard output when it holds bytes (section 11.3).

### 5.9 `extern type`

An `extern type` prints its native text for `swift` wherever the type appears (FFI2): with the native text `ContinuousClock`, a parameter prints `_ clock: ContinuousClock`. A `public` extern type is a `public typealias` with its Canoa name in the native API. An extern type is a key of `CnMap` only through a `Hashable` constraint that Canoa cannot see; 0.1 gives it no key form [next].

### 5.10 Raw blocks

````canoa
swift```
import Foundation

nonisolated func clamp01(_ x: Double) -> Double {
    return Swift.max(0.0, Swift.min(1.0, x))
}
```

extern fn opacity(level: float): float { swift`clamp01(level)` }
````

```swift
// Generated by canoa from src/style.cn. Do not edit.

import Foundation

nonisolated func clamp01(_ x: Double) -> Double {
    return Swift.max(0.0, Swift.min(1.0, x))
}

// src/style.cn:9
@MainActor private func opacity(_ level: Double) -> Double {
    clamp01(level)
}
```

The printer writes the raw blocks of the target `swift` after the head, as written (FFI3; section 3.2), and the blocks of other targets nowhere. A name that a raw block declares is host code: the rules of section 3.5 do not see it, and the user keeps it unique.

### 5.11 Tests

```canoa
test "label shows the count" {
  const c = Counter.make("a")
  assertEqual(c.label(), "a=0")
}
```

```swift
// src/todo.cn:70
nonisolated func cn_test_todo_0() {
    let c: Counter = Counter.make("a")
    let cn_t1: String = c.label()
    if !cnStrEq(cn_t1, "a=0") {
        var cn_w1 = CnWriter(capacity: 47)
        cn_w1.write("expected ")
        cnWriteQuoted(&cn_w1, "a=0")
        cn_w1.write(", got ")
        cnWriteQuoted(&cn_w1, cn_t1)
        cnFailTest(cn_w1.finish(), 72)
        return
    }
}
```

1. A test is an internal function `cn_test_<module>_<index>` (section 3.6), the Swift spelling of `Test { index }` (`../toolchain/ir.md`, section 12.5), where `<index>` is `Test::index`. All files share one Swift namespace (section 3.5), so the index alone is not unique, and the module path keeps the name independent of the other modules (MOD6, TGT7). A path part starts with a letter or `_` (MOD5). So the index is the digits after the last `_`; before it, an `_` followed by `0` or `1` is an escape, and every other `_` is a `/`. Two tests never get one name. The printer reads the module path from `FileIr::module`, and `cn_test.swift` reads it from `ModuleMeta::module`. An `async` test is `async` and its isolation follows section 10.1. (CD-swift-24)
2. `FailTest { message, line }` prints `cnFailTest(<message>, <line>)` followed by `return`: the failure of section 8.2 of `../language/execution.md`, not a trap. A failed `assert` or `assertEqual` anywhere else prints `cnAssert(c)` or `cnAssertEqual(a, e)`, which trap `assertion failed`.
3. The test program is `cn_test.swift`, written in a test build only:

```swift
// Generated by canoa from canoa.json. Do not edit.

@MainActor public func cnTestMain(_ args: [String]) async -> Int32 {
    return await cnTestRun(args, [
        CnTestCase(file: "todo.cn", name: "label shows the count", line: 70, run: { cn_test_todo_0() }),
    ])
}
```

`run` has the type `@MainActor () async -> Void`; an `async` test prints `run: { await cn_test_todo_1() }`. An entry prints `run: { await ... }` when `TestMeta::is_async` holds. Its `name` and `line` are `TestMeta::name` and `TestMeta::line`, the line of the keyword `test` (`../toolchain/architecture.md`, section 11.3). `cnTestRun` runs the protocol of `../language/execution.md`, section 8.4 (section 12.2). The entry file of the scratch host calls `exit(await cnTestMain(CommandLine.arguments))` (MOD4).

## 6. Derived functions

### 6.1 The items, the native derives and their order

`DerivedKind` has seven kinds (`../toolchain/ir.md`, section 8). `legalize` marks some items native for Swift (`../toolchain/ir.md`, section 8.4); the printer writes no function for a native item.

| Kind | Swift form |
| --- | --- |
| `Copy` | Always native: Swift copies a value on assignment, with copy on write for arrays, strings, `CnMap` and `CnWriter` (`copy` is `Implicit`). |
| `Eq` | Native on a type with `swift_equatable` (an `Equatable` type with no `string`, no `float` and no `f32` at any depth): the declaration lists `Equatable` and Swift makes `==`. Else a written `static func ==` in `extension T: Equatable`, and `a == b` is printed for a call of the item (`../toolchain/ir.md`, section 8.4, rule 2). A structural type with no `string`, no `float` and no `f32` uses the native `==` of Swift; any other structural item is a function `cn_eq_<n>(a, b)`. |
| `Compare` | `cn_cmp_T(a, b) -> Int`, and `extension T: CnCompare` that calls it. |
| `Show` | `cn_show_T(x) -> String` and its append form `cn_show_T_into(_ cn_out: inout CnWriter, _ x: T)`, and `extension T: CnShow` that calls the append form. |
| `Inner` | `cn_inner_T(x) -> String` and its append form `cn_inner_T_into(_ cn_out: inout CnWriter, _ x: T)`, for a raw-value enum with `string` raw values; `extension T: CnShow` overrides `cnShowInner` with a call of the append form. A structural `Inner` item is a `private` function `cn_inner_<n>` with its append form, as a structural text item is. |
| `JsonWrite`, `JsonRead` | Inside `extension T: CnJson`, as `cnJsonW(_ w: CnJsonWriter)` and `static func cnJsonR(_ r: CnJsonReader) -> T`. The conformance stands next to the type whether the build unit uses it or not (L11). Structural codecs are the generic conformances of the runtime (`Optional`, `Array`, `CnMap`, `CnSet`, `CnTuple2` to `CnTuple6`); the printer writes no numbered JSON item, except for a type that holds `Bytes` at a generic place (section 6.4). |

For a named type `T`, the printer writes these items right after the declaration of `T`, in this order (CD-swift-7):

1. the accessor extension of section 5.2 (an enum with payload);
2. `cn_cmp_T` when `T` is `Comparable`;
3. `cn_show_T` and `cn_show_T_into` when `T` is `Display`;
4. `cn_inner_T` and `cn_inner_T_into` when `T` has an `Inner` item;
5. `extension T: Equatable` with the written `==`, when `T` is `Equatable` and not `swift_equatable`;
6. `extension T: CnEq {}` when `T` is `Equatable` (the default `cnEq` of the runtime calls `==`);
7. `extension T: CnKey {}` when `T` is `Hashable` (an enum without payload: the default `cnHashKey` is the value itself);
8. `extension T: CnCompare` when `T` is `Comparable`;
9. `extension T: CnShow` when `T` is `Display`;
10. `extension T: CnJson` when `T` is `Json`.

Only the `CnShow` conformance of a type with an `Inner` item overrides `cnShowInner`. Every other generated conformance keeps the default `cnShowInner`, which calls `cnShow` (section 12.2).

The functions of its `impl` blocks stand in one extension at the place of the first `impl` (section 5.4). The structural derived items (`cn_eq_2`, `cn_show_4`, `cn_show_8`) stand after the last item of the module, in number order, `private` (`../toolchain/ir.md`, sections 4.2, rule 2, and 8.2). The position comment of a structural item gives the line of its `Origin::Made` span (`../toolchain/ir.md`, section 4.1, rule 6): the node that first needed it in the walk of section 8.2 of that chapter. The numbered JSON items `cn_jsonw_<n>` and `cn_jsonr_<n>` of a named type with its type arguments put in (`../toolchain/ir.md`, section 8.4, rule 5) follow this rule too, also when the type is declared in this file. A derived item of a named type has the span of the declaration of the type, so an item that it needs gets that line (`cn_eq_2` gets line 7, the declaration of `Item`); an item that a statement needs gets the line of the statement (`cn_show_8` gets line 79, `print(byTag)`; section 15).

The parameter of a derived function is read-only: `_ x: Item`. A function that writes text has its append form; the value form makes one `CnWriter` with a capacity and returns `finish()` (STR5; the capacity is literal bytes plus 16 per hole, `../language/numbers-and-text.md`, section 11.1). Inside a derived item a field read is `x.f`; a payload read after a test is `cnGet_V_f`; the marks of `../toolchain/ir.md`, section 8.6, give no other text on Swift.

### 6.2 An enum with payload: `Shape`

The enum `Shape` of the shared sample (section 15.1, line 1) gives this text: the declaration, the accessors, compare, text, equality and the JSON codec. The JSON reader of a variant follows steps 1 to 5 of `../toolchain/ir.md`, section 8.3, and its key `match` is legalized by row 9 into a labeled block (section 7.3).

```swift
// src/shapes.cn:1
nonisolated enum Shape: Sendable {
    case circle(radius: Double)
    case rect(width: Double, height: Double)
    case empty
}

// src/shapes.cn:1
extension Shape {
    nonisolated var cnIs_Circle: Bool {
        if case .circle = self { return true }
        return false
    }
    nonisolated var cnIs_Rect: Bool {
        if case .rect = self { return true }
        return false
    }
    nonisolated var cnIs_Empty: Bool {
        if case .empty = self { return true }
        return false
    }
    nonisolated var cnGet_Circle_radius: Double {
        if case .circle(radius: let v) = self { return v }
        cnUnreachable()
    }
    nonisolated var cnGet_Rect_width: Double {
        if case .rect(width: let v, height: _) = self { return v }
        cnUnreachable()
    }
    nonisolated var cnGet_Rect_height: Double {
        if case .rect(width: _, height: let v) = self { return v }
        cnUnreachable()
    }
}

// src/shapes.cn:1
nonisolated func cn_cmp_Shape(_ a: Shape, _ b: Shape) -> Int {
    let i: Int = switch a {
    case .circle: 0
    case .rect: 1
    case .empty: 2
    }
    let j: Int = switch b {
    case .circle: 0
    case .rect: 1
    case .empty: 2
    }
    if i != j {
        return i < j ? -1 : 1
    }
    switch a {
    case .circle(radius: let x1):
        switch b {
        case .circle(radius: let y1):
            let c1: Int = cnFloatCompare(x1, y1)
            if c1 != 0 {
                return c1
            }
            return 0
        default:
            cnUnreachable()
        }
    case .rect(width: let x1, height: let x2):
        switch b {
        case .rect(width: let y1, height: let y2):
            let c1: Int = cnFloatCompare(x1, y1)
            if c1 != 0 {
                return c1
            }
            let c2: Int = cnFloatCompare(x2, y2)
            if c2 != 0 {
                return c2
            }
            return 0
        default:
            cnUnreachable()
        }
    case .empty:
        switch b {
        case .empty:
            return 0
        default:
            cnUnreachable()
        }
    }
}

// src/shapes.cn:1
nonisolated func cn_show_Shape(_ x: Shape) -> String {
    switch x {
    case .circle(radius: let a1):
        var cn_w1 = CnWriter(capacity: 24)
        cn_w1.write("Circle(")
        cnWriteFloat(&cn_w1, a1)
        cn_w1.write(")")
        return cn_w1.finish()
    case .rect(width: let a1, height: let a2):
        var cn_w2 = CnWriter(capacity: 40)
        cn_w2.write("Rect(")
        cnWriteFloat(&cn_w2, a1)
        cn_w2.write(", ")
        cnWriteFloat(&cn_w2, a2)
        cn_w2.write(")")
        return cn_w2.finish()
    case .empty:
        return "Empty"
    }
}

// src/shapes.cn:1
nonisolated func cn_show_Shape_into(_ cn_out: inout CnWriter, _ x: Shape) {
    switch x {
    case .circle(radius: let a1):
        cn_out.write("Circle(")
        cnWriteFloat(&cn_out, a1)
        cn_out.write(")")
        return
    case .rect(width: let a1, height: let a2):
        cn_out.write("Rect(")
        cnWriteFloat(&cn_out, a1)
        cn_out.write(", ")
        cnWriteFloat(&cn_out, a2)
        cn_out.write(")")
        return
    case .empty:
        cn_out.write("Empty")
        return
    }
}

// src/shapes.cn:1
extension Shape: Equatable {
    // src/shapes.cn:1
    nonisolated static func == (a: Shape, b: Shape) -> Bool {
        switch a {
        case .circle(radius: let x1):
            return b.cnIs_Circle && x1 == b.cnGet_Circle_radius
        case .rect(width: let x1, height: let x2):
            return b.cnIs_Rect && x1 == b.cnGet_Rect_width && x2 == b.cnGet_Rect_height
        case .empty:
            return b.cnIs_Empty
        }
    }
}

// src/shapes.cn:1
extension Shape: CnEq {}

// src/shapes.cn:1
extension Shape: CnCompare {
    // src/shapes.cn:1
    nonisolated func cnCmp(_ other: Shape) -> Int {
        return cn_cmp_Shape(self, other)
    }
}

// src/shapes.cn:1
extension Shape: CnShow {
    // src/shapes.cn:1
    nonisolated func cnShow(_ out: inout CnWriter) {
        cn_show_Shape_into(&out, self)
    }
}

// src/shapes.cn:1
extension Shape: CnJson {
    // src/shapes.cn:1
    nonisolated func cnJsonW(_ w: CnJsonWriter) {
        switch self {
        case .circle(radius: let a1):
            w.beginObject()
            w.key("kind")
            w.writeString("Circle")
            w.key("radius")
            w.writeFloat(a1)
            w.endObject()
        case .rect(width: let a1, height: let a2):
            w.beginObject()
            w.key("kind")
            w.writeString("Rect")
            w.key("width")
            w.writeFloat(a1)
            w.key("height")
            w.writeFloat(a2)
            w.endObject()
        case .empty:
            w.beginObject()
            w.key("kind")
            w.writeString("Empty")
            w.endObject()
        }
    }

    // src/shapes.cn:1
    nonisolated static func cnJsonR(_ r: CnJsonReader) -> Shape {
        let k: String? = r.findKind()
        if k == nil {
            return .circle(radius: 0.0)
        }
        cn_l1: do {
            if cnStrEq(k!, "Circle") {
                var v1: Double? = nil
                var e1: CnJsonError? = nil
                if !r.readObject() {
                    return .circle(radius: 0.0)
                }
                while true {
                    let k: String? = r.nextKey()
                    if k == nil {
                        break
                    }
                    cn_l2: do {
                        if cnStrEq(k!, "radius") {
                            v1 = r.readFloat()
                            e1 = r.takeError()
                            break cn_l2
                        }
                        r.skip()
                    }
                }
                if e1 != nil {
                    r.putError(e1!)
                    return .circle(radius: 0.0)
                }
                if v1 == nil {
                    r.failMember("radius", "missing field")
                    return .circle(radius: 0.0)
                }
                return .circle(radius: v1!)
            }
            if cnStrEq(k!, "Rect") {
                var v1: Double? = nil
                var e1: CnJsonError? = nil
                var v2: Double? = nil
                var e2: CnJsonError? = nil
                if !r.readObject() {
                    return .circle(radius: 0.0)
                }
                while true {
                    let k: String? = r.nextKey()
                    if k == nil {
                        break
                    }
                    cn_l3: do {
                        if cnStrEq(k!, "width") {
                            v1 = r.readFloat()
                            e1 = r.takeError()
                            break cn_l3
                        }
                        if cnStrEq(k!, "height") {
                            v2 = r.readFloat()
                            e2 = r.takeError()
                            break cn_l3
                        }
                        r.skip()
                    }
                }
                if e1 != nil {
                    r.putError(e1!)
                    return .circle(radius: 0.0)
                }
                if v1 == nil {
                    r.failMember("width", "missing field")
                    return .circle(radius: 0.0)
                }
                if e2 != nil {
                    r.putError(e2!)
                    return .circle(radius: 0.0)
                }
                if v2 == nil {
                    r.failMember("height", "missing field")
                    return .circle(radius: 0.0)
                }
                return .rect(width: v1!, height: v2!)
            }
            if cnStrEq(k!, "Empty") {
                if !r.readObject() {
                    return .circle(radius: 0.0)
                }
                while true {
                    let k: String? = r.nextKey()
                    if k == nil {
                        break
                    }
                    r.skip()
                }
                return .empty
            }
            r.failMember("kind", cnJsonUnknown(k!))
            r.skip()
            return .circle(radius: 0.0)
        }
    }
}
```

### 6.3 A record: `Item`

The record `Item` (section 15.1, line 7) holds a `string`, so its `==` is written. Its text calls the structural item `cn_show_4_into` for `string[]`; its equality calls `cn_eq_2` (`string[]`) and `cn_eq_3` (`string?`), which are not native because they hold strings (section 15.2 gives them).

```swift
// src/shapes.cn:7
nonisolated struct Item: Sendable {
    var id: Int
    var name: String
    var shape: Shape
    var tags: [String]
    var note: String?
}

// src/shapes.cn:7
nonisolated func cn_show_Item(_ x: Item) -> String {
    var cn_w1 = CnWriter(capacity: 121)
    cn_w1.write("{ id: ")
    cn_w1.write(x.id)
    cn_w1.write(", name: ")
    cnWriteQuoted(&cn_w1, x.name)
    cn_w1.write(", shape: ")
    cn_show_Shape_into(&cn_w1, x.shape)
    cn_w1.write(", tags: ")
    cn_show_4_into(&cn_w1, x.tags)
    cn_w1.write(", note: ")
    if x.note == nil {
        cn_w1.write("null")
    } else {
        cnWriteQuoted(&cn_w1, x.note!)
    }
    cn_w1.write(" }")
    return cn_w1.finish()
}

// src/shapes.cn:7
nonisolated func cn_show_Item_into(_ cn_out: inout CnWriter, _ x: Item) {
    cn_out.write("{ id: ")
    cn_out.write(x.id)
    cn_out.write(", name: ")
    cnWriteQuoted(&cn_out, x.name)
    cn_out.write(", shape: ")
    cn_show_Shape_into(&cn_out, x.shape)
    cn_out.write(", tags: ")
    cn_show_4_into(&cn_out, x.tags)
    cn_out.write(", note: ")
    if x.note == nil {
        cn_out.write("null")
    } else {
        cnWriteQuoted(&cn_out, x.note!)
    }
    cn_out.write(" }")
    return
}

// src/shapes.cn:7
extension Item: Equatable {
    // src/shapes.cn:7
    nonisolated static func == (a: Item, b: Item) -> Bool {
        return a.id == b.id && cnStrEq(a.name, b.name) && a.shape == b.shape && cn_eq_2(a.tags, b.tags) && cn_eq_3(a.note, b.note)
    }
}

// src/shapes.cn:7
extension Item: CnEq {}

// src/shapes.cn:7
extension Item: CnShow {
    // src/shapes.cn:7
    nonisolated func cnShow(_ out: inout CnWriter) {
        cn_show_Item_into(&out, self)
    }
}

// src/shapes.cn:7
extension Item: CnJson {
    // src/shapes.cn:7
    nonisolated func cnJsonW(_ w: CnJsonWriter) {
        w.beginObject()
        w.key("id")
        w.writeWhole(self.id)
        w.key("name")
        w.writeString(self.name)
        w.key("shape")
        self.shape.cnJsonW(w)
        w.key("tags")
        self.tags.cnJsonW(w)
        if self.note != nil {
            w.key("note")
            w.writeString(self.note!)
        }
        w.endObject()
    }

    // src/shapes.cn:7
    nonisolated static func cnJsonR(_ r: CnJsonReader) -> Item {
        var v1: Int? = nil
        var e1: CnJsonError? = nil
        var v2: String? = nil
        var e2: CnJsonError? = nil
        var v3: Shape? = nil
        var e3: CnJsonError? = nil
        var v4: [String]? = nil
        var e4: CnJsonError? = nil
        var v5: String? = nil
        var e5: CnJsonError? = nil
        if !r.readObject() {
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        while true {
            let k: String? = r.nextKey()
            if k == nil {
                break
            }
            cn_l1: do {
                if cnStrEq(k!, "id") {
                    v1 = r.readWhole(-9007199254740991, 9007199254740991)
                    e1 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "name") {
                    v2 = r.readString()
                    e2 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "shape") {
                    v3 = Shape.cnJsonR(r)
                    e3 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "tags") {
                    v4 = [String].cnJsonR(r)
                    e4 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "note") {
                    v5 = String?.cnJsonR(r)
                    e5 = r.takeError()
                    break cn_l1
                }
                r.skip()
            }
        }
        if e1 != nil {
            r.putError(e1!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v1 == nil {
            r.failMember("id", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e2 != nil {
            r.putError(e2!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v2 == nil {
            r.failMember("name", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e3 != nil {
            r.putError(e3!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v3 == nil {
            r.failMember("shape", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e4 != nil {
            r.putError(e4!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v4 == nil {
            r.failMember("tags", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e5 != nil {
            r.putError(e5!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        return Item(id: v1!, name: v2!, shape: v3!, tags: v4!, note: v5)
    }
}
```

Notes on the text:

1. **Copy.** No item: `Item` and `Shape` are value types, and every copy mark prints the plain value (section 9).
2. **Compare.** `Item` is not `Comparable` (an array is not), so it has no `cn_cmp_Item`. `cn_cmp_Shape` compares the variant index first, then the payload fields in order with `cnFloatCompare`, and ends each inner `switch` with `default: cnUnreachable()` (`../toolchain/ir.md`, section 8.3).
3. **Text.** A `string` field is written in double quotes with escapes by `cnWriteQuoted` (STR7, inner form); an optional is `null` or its inner text; a float uses `cnWriteFloat` (`../language/numbers-and-text.md`, section 7.2).
4. **JSON writer.** An absent optional field writes no key (`self.note != nil`, STD3). A field of a named type calls its conformance (`self.shape.cnJsonW(w)`); a structural field calls the runtime conformance (`self.tags.cnJsonW(w)`).
5. **JSON reader.** The locals `v<i>` and `e<i>` hold the value and the first error of each field. The plain value of the type (`Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)`) is returned after an error; `CnJsonReader.finish` turns the first error into the `Err` of `json.decode` (section 12.2). An `int` field reads with `readWhole(-9007199254740991, 9007199254740991)`; an optional field takes `v5` as it is.

### 6.4 JSON codecs and null tests (R4-002)

- `CnJson` has the requirement `var cnIsNull: Bool { get }`, `false` in a protocol extension. `extension Optional: CnJson where Wrapped: CnJson` gives `self == nil`.
- The IR test `IsNull(x)` of a generic codec prints `x.cnIsNull`; a writer of a generic record with an optional-typed field `T` skips the key when `value.cnIsNull`.
- In a generic record, a field whose type is a type parameter `T` and that is absent reads with `T.cnJsonR(r.absent("<name>"))`: an optional type argument gives `nil`, any other type records `missing field` (STD3). A field of a known type uses the steps of `../toolchain/ir.md`, section 8.3, as in section 6.3.
- `json.encode(x)` prints `cnJsonEncode(x)` and `json.decode<T>(text)` prints `cnJsonDecode(text, T.self)` (section 13).
- A field or a value of the Canoa type `i64`, `u64` or `Bytes` calls the codec of its Canoa type directly, by the forms after the table of part `json` in section 12.2: `w.writeWholeText(x)`, `r.readI64()`, `r.readU64()`, `w.writeBytes(x)`, `r.readBytes()` (`../toolchain/ir.md`, section 8.3.4). `Int64` and `UInt64` also have conformances of their own, so a generic codec gives them the string of digits of STD3 too.
- **Two Canoa types, one Swift type.** `Bytes` and `u8[]` are both `[UInt8]`, and the conformance of `Array` is the codec of `u8[]`. So:
  1. In a build unit with the Swift target, a type argument for a type parameter whose constraint holds `Json` is the error `json-type-argument` when it is `Bytes`, or when it is built from `Bytes` with arrays, `Set`, `Map`, tuples, optionals, inline record types and the type arguments of named types (`Bytes[]`, `Map<string, Bytes>`, `Bytes?`, `{ data: Bytes }`, `Box<Bytes>`): "`<type>` cannot be a `Json` type argument on target `swift`; use a record field." (TYP7; `../language/types-and-checking.md`, section 10.3).
  2. A JSON item whose type, with its type arguments put in, holds `Bytes` at a generic place is not native (`../toolchain/ir.md`, section 8.4, rule 5). The generic places are an element of an array or a `Set`, a key or a value of a `Map`, a part of a tuple, the type inside an optional, a field of an inline record type or a type argument of a named type, at any depth. The printer writes it as the numbered functions `cn_jsonw_<n>` and `cn_jsonr_<n>`, as section 6.1 writes `cn_show_<n>`, and each `Bytes` part calls `writeBytes` or `readBytes`. So a record field `parts: Bytes[]` whose value holds one `Bytes` with the byte 65 writes `["QQ=="]`, as on the other targets.
  3. The JSON item of a named type whose type arguments hold `Bytes` at a generic place (`Box<Bytes>`, `Result<Bytes, string>`) is not native either: a named generic type has one generic conformance, and it gives `[UInt8]` the codec of `u8[]`. Step 11 of `../toolchain/ir.md`, section 11.3, gives the file that needs it a private writer and reader, with the type arguments put in (`../toolchain/ir.md`, section 8.4, rule 5; TGT6). So a field `b: Box<Bytes>` or `r: Result<Bytes, string>` of a `Json` record, inline record or payload is legal (CD-swift-41).

  Rules 2 and 3 are the Swift form of CD-rust-10 (`../targets/rust.md`, section 6.4, rule 7). (CD-swift-41)

## 7. Statements and expressions

`e'` is the printed form of `e`. The legalized IR already has the rewrites of `../toolchain/ir.md`, section 11.4, for the Swift row of the capability table (section 11.1 there); this section prints what is left.

### 7.1 Statements

| IR statement | Swift text |
| --- | --- |
| `Let { local, init }` | `let x: T = e'`, or `var x: T = e'` when the local has the mark `changed`. With no `init`: `let x: T` (each path assigns it once). Every binding writes its type (TGT4), except a writer of a builder or a template, `var cn_w1 = CnWriter(capacity: 71)` and `var s = CnWriter()`, whose initializer names the type (`../toolchain/ir.md`, section 11.4, row 18). A literal is printed by section 7.2 with no written type of its own: in printed text a literal stands in a place of known type (a typed binding, a parameter, a field) or beside an operand of known type (`c1 != 0`, `3.141592653589793 * r * r`), and a literal with no such context gets the Swift default type `Int`, `Double`, `Bool` or `String`, which is the type of its Canoa literal (`../language/numbers-and-text.md`, section 2.4; TGT4; R5-069). (CD-swift-10) |
| a pattern binding | `const [a, b] = t` prints `let a: A = t.p0` and `let b: B = t.p1`; `const { id, name } = item` prints `let id: Int = item.id` and `let name: String = item.name`. A subject that is not a local is first bound: `let cn_t1: CnTuple2<A, B> = e'`. |
| `Assign`, no `op` | `p' = e'`. A place that gets its own value is `x = x as T`, because `x = x` is an error of Swift. For `xs[i] = v` Swift evaluates `i`, then the test, then `v` (`xs[cnIndex(i, xs.count)] = v'`; `../toolchain/ir.md`, section 11.1, row 14, measured). |
| `Assign`, with `op` | `p' = <the form of p op e>` (section 8): `n = cnIntAdd(n, 1)`; `n = (n &+ 1)` with `In53`; `x = x * 2.0`; `b = (b & 1)` on a whole-number type. On `string`, `s += t'` (the native append, which joins the UTF-8 bytes). An element place takes its index once: `let cn_i1: Int = cnIndex(i, xs.count)`, then `xs[cn_i1] = cnIntAdd(xs[cn_i1], v')`. (CD-swift-11) |
| `++`, `--` | as `+= 1` and `-= 1` |
| `Expr(e)` | `e'` when `e` has no value or is a call of a `void` function; else `_ = e'`, because Swift warns for an unused result (CD-swift-11) |
| `Drop(e)` | `_ = e'` |
| `If` | `if c' { ... } else { ... }`; an empty `else` is left out; an `else` block that holds one `If` prints `else if` |
| `While` | `while c' { ... }`; `while (true)` prints `while true { ... }`; with a label `cn_l1: while c' { ... }` |
| `ForRange` | section 7.3 |
| `ForEach` | section 7.3 |
| `Match` | section 7.4 |
| `Labeled` | `cn_l1: do { ... }` |
| `Scope` | `do { ... }`. A block with 100 or more `let` statements prints its statements in such scopes, because of the time of swiftc (`../toolchain/ir.md`, section 11.3, step 13; CD-ir-49) |
| `Return` | `return e'` or `return` |
| `Break`, `Continue` | `break`, `continue`, `break cn_l1`, `continue cn_l1`. A `break` that leaves a loop from an arm of a printed `switch` always names the label of the loop, because a Swift `break` there ends the `switch` (measured, section 16). `legalize` gave the loop its label and gave the `break` that label (`../toolchain/ir.md`, section 11.4, row 25). So the printer writes the label of the IR and makes none |
| `FailTest { message, line }` | `cnFailTest(message', line)`, then `return` (section 5.11) |
| `NativeIf` | `#if <cond>` / `#else` / `#endif` around the statements, with the conditions of SYN13 in Swift form: `os(Linux)`, `os(macOS)`, `os(iOS)`, `os(Android)`, `DEBUG` |
| `Unreachable` | `cnUnreachable()` |

### 7.2 Expressions

| IR expression | Swift text |
| --- | --- |
| `Lit::Null` | `nil` |
| `Lit::Bool`, `Lit::Int` | `true`, `42`, `-7`; a fixed type: `Int8(-128)`, `UInt8(255)`, `Int64(-5)` (`../language/numbers-and-text.md`, section 2.4) |
| `Lit::Float` | the text `D` of the value with `.0` added when `D` has no `.` and no `e`: `0.5`, `1.0`, `1e+21`; a value of -0 prints `-0.0`; `f32`: `Float(D)` with the `D` of its binary32 value read as a `float`: `Float(0.10000000149011612)` for `0.1`, and `Float(-0.0)` for -0 (`../language/numbers-and-text.md`, section 2.4) |
| `Lit::Char` | `("a" as Unicode.Scalar)`, with the escapes of `../language/numbers-and-text.md`, section 8.3 |
| `Lit::Str` | `"text"`, with the escapes of `../language/numbers-and-text.md`, section 8.3 |
| `Lit::Big` | `UInt64(18446744073709551615)`, `Int64(-9223372036854775808)` |
| `Use` | section 9 |
| `Call`, `Fn` | `f(a', b')`. Swift infers the type arguments; where it cannot, the binding has the written type (`let x: T = f()`) or the call passes `T.self` (`cnJsonDecode(text, Item.self)`) |
| `Call`, a method | `x'.m(a')`; a static function `T.m(a')` |
| `Call`, `Intrinsic` | section 13 |
| `Call`, `Rt` | the runtime function of section 12; `RtOp::Flush` is `cnFlushOut()` |
| `Call`, `Hidden` | the method of the protocol of the kind, called on the value: `Show` prints `e'.cnShow(&cn_w1)` and `Inner` prints `e'.cnShowInner(&cn_w1)` (section 7.7), and the other kinds print the forms of section 5.6. Swift passes no hidden argument (`../toolchain/ir.md`, section 8.5, rule 5) |
| `Call`, `Value` | `f'(a')`; a function in a field `x.f(a')` |
| `Unary` | section 8 for numbers; `!a'`; the bit not of a whole number `(~a')` |
| `Binary` | section 8 for numbers; equality below |
| `And`, `Or` | `a' && b'`, `a' \|\| b'` |
| `Coalesce` | section 7.5 |
| `Cond` | `c' ? a' : b'` |
| `Is { variant }` | `e'.cnIs_V` (section 5.2); a variant without payload `(e' == .v)` |
| `Unwrap` | section 7.5 |
| `Record` | `T(f1: v1', f2: v2')` with every field in declaration order; `legalize` has hoisted values that must run in written order (`fields_in_written_order` is false) |
| `Variant` | `.v(f: v')` or `.v`. The printer writes the type, `Shape.circle(radius: 2.0)`, where Swift has no expected type: as a receiver, and as an argument of a generic runtime function that it alone fixes. It also writes the type where the expected type is an optional of the enum: `Mode.none` for `let m: Mode? = .None`, because Swift reads `.none` there as `Optional.none` and warns ("assuming you mean 'Optional<Mode>.none'"; measured). The variants of `Result` have no label: `.ok(v')`, `.err(e')` (section 4.1). (CD-swift-37) |
| `Array` | `[a', b']`; empty `[]` (the context gives the type); with a spread `cnSpread([xs', [a'], ys'])`, which reserves once and tests the length (section 12.2) |
| `Tuple` | `CnTuple2(a', b')` to `CnTuple6(...)` (CD-swift-25) |
| `Range` (a value) | `CnRange(start: a', end: b', closed: false)`, then `.reversed()` and `.step(n')` in the order written |
| `Lambda` | section 7.6 |
| `FnRef` | the function name `f` where a function value is expected; Swift converts it to the function type |
| `Match` (a value) | `switch s' { case <p>: e' ... }` as an expression (`match_value` is `WholeValue`); an arm that needs statements was hoisted by row 1, and a `match` value with a string literal pattern was hoisted and rewritten by row 9 (`../toolchain/ir.md`, section 11.3, step 5) |
| `Template` | section 7.7 |
| `Chain` | `xs'`, then each step as an eager native call with a parenthesized closure: `.filter({ (cn_v: T) -> Bool in ... })`, `.map({ (cn_v: T) -> U in ... })`, `.flatMap({ ... })`, `Entries` `.enumerated()`; the end `Collect` gives the array, `Reduce` the method of section 13 |
| `Try(e)` | legalized (`native_try` is false): `let cn_t1: CnResult<T, E> = e'`, `if cn_t1.cnIs_Err { return .err(cn_t1.cnGet_Err_error) }`, and the node `cn_t1.cnGet_Ok_value` |
| `Exit` (`?? return`, `?? break`, `?? continue`) | legalized by row 2: `let cn_t1: T? = a'`, `if cn_t1 == nil { return e' }`, and the node `cn_t1!` (proved) |
| `Await` | `await e'` |
| `Spawn` | section 10 |
| `ListOf(e)` | `e'` |
| `Foreign`, `ToCanoa`, `FromForeign` | not in a Swift IR (TypeScript only) |

**Equality.** `a == b` prints by its type: the native `==` for numbers, `bool`, `char`, an enum without payload, and a structural type with no `string`, no `float` and no `f32` (section 6.1); `cnStrEq(a', b')` for `string` (STR5); `a' == b'` for a named type (its `Equatable` conformance, section 6.1); `cn_eq_<n>(a', b')` for any other structural type; `a'.cnEq(b')` for a type parameter. `!=` prints `!` before the same form, or `!=` for a native `==`.

**Parentheses.** The forms of section 8 that start with `(` keep their parentheses only as an operand of an operator or as a receiver: `n = (n &+ 1)` is written with them because the rows of `../language/numbers-and-text.md`, section 6 give them, and Swift accepts them.

**Large literals** (CD-swift-46). Lowering holds each value of a literal in a local, and swiftc 6.4.2 needs time that grows with the cube of the number of these locals: without optimization all of it goes to one mandatory pass, `MandatoryARCOpts`. One long expression has no such locals, but the memory and the time of its type check grow faster than its length: an array of 1000 records took more than 9 GB. So a body of a function or of a lazy cell is printed in another form when it holds an array literal of more than 192 values (the array itself and the values inside its values count too), or more than 192 locals that rule 1 puts back:

```swift
@MainActor private let cn_cell_words: CnCell<CnSet<String>> = CnCell("words",  {
    func cn_part_1() -> [String] { return ["w0", "w1", ...] }
    func cn_part_2() -> [String] { return ["w64", "w65", ...] }
    ...
    return CnSet(values: cnSpread([cn_part_1(), cn_part_2(), ...]))
})
```

1. **Literal data.** A local that holds literal data (a literal, a function value with no capture, or an array, a tuple, a record, a variant, a map or a set of such values) goes back to its one use, when this use is in other literal data, in the first value of a local, in an assignment or in a `return` of the same block or of a `Scope` in it. Such a value has no effect and reads no name, so the time when it is made cannot be seen. Every other value stays in its local, so the calls run in their order. The Kotlin printer uses the same step (`kotlin.md`, section 5.5).
2. **Parts.** Each array literal of the body with more than 192 values, at any depth, is a `cnSpread` of parts of at least 64 values each, in their order; the last part, and a part before a spread, can be shorter. A part that is all literal data is a local function `cn_part_<n>` before the statement; the functions count from 1 in the body. A local function needs no isolation word and no name of the module, and it can stand in an `#if`, in a method and in a generic function. A part with another value is an array literal in the list. A shorter literal, as the ten lists of one record, is not in parts.
3. **One value for all calls.** A function can run many times, and `swiftc -O` makes a static array of a literal of numbers, but not of a `cnSpread`. So a large array literal of a function that is all literal data is the static value of a local type before the statement: `enum CnData5 { nonisolated static let all: [Int] = cnSpread([cn_part_1(), ...]) }`, and `CnData5.all` stands at its place; its parts are `nonisolated func`. The number comes from the count of the parts. The value is a copy-on-write array, so a change of the copy never reaches the next call. This form needs a function with no type parameter (Swift has no static stored value in a generic context) and a type that holds no function, no foreign value and no task. Every other literal is joined at each call. Measured with `-O`, 20000000 reads of a table of 256 numbers in the function: 0.06 s as one literal, 2.3 s with a join at each call, 0.07 s with the static value; 2000000 reads of 200 strings: 1.6, 3.6 and 0.06 s.
4. **What stays.** A body with no such literal and no such number of locals keeps its text. A literal of thousands of calls keeps one local for each call.

Measured on one module with one constant (user seconds of `swift-frontend -c -Onone`, before and after):

| Constant | before | after |
| --- | --- | --- |
| 50, 100, 170 records with 9 to 12 values each | 4.0, 26, 120 | 0.6, 0.7, 0.7 |
| 1000 records | | 2.1 |
| 200, 400, 1000 strings in an array | 0.8, 12, 230 | 0.2, 0.2, 0.3 |
| 5000 strings in an array | stopped at 236 | 0.9 |
| 1000, 5000 strings in a set | stopped at 297, | 0.4, 0.9 |
| 400, 5000 entries of a map | 106, | 0.6, 3.5 |
| 1000 rows of 3 numbers | 206 | 1.2 |
| 5000 rows of 3 numbers | stopped at 229 | 3.8 |
| a record of 10 lists of 100 strings | stopped at 119 | 0.4 |
| a function with 8 lists of 100 strings | 29 | 0.3 |

With `-O` the runtime takes about 19 s of each run, and the same constants took: 170 records 34 and 21, 1000 strings 20 and 20, 1000 rows 128 and 14.

### 7.3 Loops and ranges

| Canoa | Swift |
| --- | --- |
| `for (const i of a..b)` | `for i in Swift.stride(from: a', to: b', by: 1) { ... }` |
| the closed range | `for i in Swift.stride(from: a', through: b', by: 1) { ... }` |
| a range with `.reversed()` or `.step(n)` | `for i in CnRange(start: a', end: b', closed: false).reversed().step(n') { ... }`; `step` traps `invalid argument` for `n <= 0` (SYN7) |
| `for (const x of r)`, `r` a `Range` value | `for x in r' { ... }` (`CnRange` is a `Sequence`) |
| `for (const x of xs)`, an array (`View`, `Consume`, `snapshot`) | `for x in xs' { ... }`; Swift iterates a copy-on-write snapshot, so a change of `xs` in the body does not change the iteration |
| `for (&x of xs)` (`Mut`, `in-place`) | `for cn_i1 in xs'.indices { ... }`, where each use of `x` in the body prints `xs'[cn_i1]` (CD-swift-34) |
| `for (const x of s)`, a set | `for x in s' { ... }` |
| `for (const [k, v] of m)`, a map | `for (k, v) in m' { ... }` |
| `for (const [i, x] of xs.entries())` | `for (i, x) in xs'.enumerated() { ... }` |
| `for (const c of s)`, a string | `for c in s'.unicodeScalars { ... }` |
| a loop variable that the body never reads | `_` in its place (`for _ in ...`; `../toolchain/ir.md`, section 12.4) |

`Swift.stride` gives an empty loop when `a' >= b'`; the native `a'..<b'` would stop the process when `a' > b'`, so the printer never writes it for a loop (section 2.3, item 4). The module name keeps a user name `stride` from hiding it (section 2.3, item 9). A `ForRange` of a derived item prints the same form (`cn_eq_2`, section 15.2). (CD-swift-22) A `Chain` with the end `Iterate` prints `for x in <chain> { ... }` with the parenthesized closures of section 7.2, because a trailing closure is not allowed in the head of a `for`.

A loop with a label prints the label and `: ` before `for` or `while`: `cn_l1: for x in xs' { ... }`. A made label is `cn_l<n>`. A source label follows section 3.4: a keyword is in backticks (`` `repeat`: for x in xs' { ... } ``), and a name in L1 is `cn_<name>`. A made label that no break names compiles with no warning (R5-064).

### 7.4 `match`

A `match` statement prints `switch s' { ... }`; with the mark `consumed`, `switch consume s' { ... }` (section 9). Each arm is `case <p>:` followed by its statements; an arm with no statement prints `break`. The wildcard arm `_ =>` prints `default:`.

| Pattern | Swift |
| --- | --- |
| `.Empty` | `case .empty:` |
| `.Circle(r)` | `case .circle(radius: let r):`; with `moved` under `switch consume`: `case .circle(radius: var r):` when the arm changes `r`, else `let` |
| `.Rect(w, _)` | `case .rect(width: let w, height: _):` |
| a nested pattern `.Ok(.Circle(r))` | `case .ok(.circle(radius: let r)):` (`nested_patterns` is true; a `Result` variant has no label) |
| an `int`, `bool` or `char` literal | `case 1:`, `case true:`, `case ("a" as Unicode.Scalar):` |
| a `string` literal | none: `string_patterns` is false, so row 9 has made a labeled block with `cnStrEq` tests (below) |
| `null` and a name, on an optional | `case nil:` and `case let x?:` |
| any other pattern, on an optional | the pattern with `?` after it: `case .fast?:`, `case .circle(radius: let r)?:`; a variant whose Swift name is `none` or `some` writes its type, `case Mode.none?:`, because Swift reads `.none` there as `Optional.none` (measured). (CD-swift-37) |
| `A \| B` | `case .a, .b:` |
| a guard `p if g` | `case <p> where g':` |
| a tuple or record pattern | the subject as a native tuple of the parts that the patterns read, in the order of the type: `switch (t'.p0, t'.p1) { case (0, let y): ... }`, `switch (item'.id, item'.name) { case (0, let name): ... }`. A `Tuple` subject (`match ([a, b])`) prints `switch (a', b')`. A subject that is neither a `Tuple` nor stable (`../toolchain/ir.md`, section 9.1) is read once, through a closure that the printed form adds: `switch ({ (cn_v: CnTuple2<Int, String>) -> (Int, String) in (cn_v.p0, cn_v.p1) }(pair(n))) { ... }` (measured). The native tuple exists only in the head of the `switch` (CD-swift-28) |

**After legalize** (rows 3 and 9 of `../toolchain/ir.md`, section 11.4). A `match` that Swift cannot print as a `switch` is a labeled block. The shape, from the reader of `Shape` (section 6.2 gives the exact text):

```swift
cn_l1: do {
    if cnStrEq(k!, "Circle") {
        ...
        return .circle(radius: v1!)
    }
    ...
    r.failMember("kind", cnJsonUnknown(k!))
    r.skip()
    return .circle(radius: 0.0)
}
```

The test of an arm `.V(p..)` is `e'.cnIs_V && <tests of p on e'.cnGet_V_f>`, and its bindings are `let x: F = e'.cnGet_V_f`. The last arm that always matches has no `if`. (CD-swift-28)

**A `match` value.** `let n: Int = switch shape { case .circle: 0 case .rect: 1 case .empty: 2 }` is printed one arm per line, as in `cn_cmp_Shape` (section 6.2), and `return switch self { ... }` in `area` (section 15.2).

### 7.5 Optionals

| Canoa | Swift |
| --- | --- |
| `x == null`, `x != null` | `x' == nil`, `x' != nil` |
| `x!`, proved (`#proved`, TYP9) | `x'!` |
| `x!`, not proved | `cnUnwrap(x')`; it traps `null value` |
| `a ?? b` | `a' ?? b'` (Swift evaluates `b'` only when `a'` is `nil`, as Canoa does) |
| `x?.f`, `x?.m(a)` | `x'?.f`, `x'?.m(a')`; Swift flattens an optional field in the chain, as Canoa does |
| a narrowed use of `x` (TYP9) | the proved `x'!`; Swift does not narrow (the sample `big!`, section 15.2) |
| `m.get(k)!` as a place: `m.get(k)!.n += 1` | `m'.cnModify(k') { (cn_v: inout V) in cn_v.n = cnIntAdd(cn_v.n, 1) }`; it traps `null value` when `k` is absent (TYP5) |
| an optional element (R3-001) | section 4.2 |

A value stored into an optional place needs no text: Swift wraps `T` into `T?`.

### 7.6 Lambdas and calls

| Canoa | Swift |
| --- | --- |
| a direct lambda (`direct`, `borrowing`) | `{ (item: Item) -> Double in item.shape.area() }`, with written parameter and result types; a body with statements `{ (x: Int) -> Int in ... return v }` |
| a lambda value (`value`, `keeping`) | the same closure, stored in a place of type `@MainActor (A') -> R'`; a capture with a copy mark is in the capture list: `{ [x] (a: Int) -> Int in cnIntAdd(a, x) }` (section 9) |
| a call with a left-out default | section 5.5, rule 3 |
| a call of a rest parameter | `f(a', [b', c'])`; a spread argument `f(a', xs')` |
| an `&` argument | `f(&p')`. A step of `p` that is not proved prints a runtime accessor whose `_modify` tests it when the access starts, after the later arguments (VAL12, point 4; `mut_check_after_args` is true, TGT7; measured, section 16): an index prints `[cnPlace: i']` (`f(&xs[cnPlace: i'], g')`; traps `index out of range`), the key of `m.get(k)!` prints `m'[cnPlace: k']` (traps `null value`; the `_modify` accessor of `CnMap`, TYP5), and `p!` prints `p'.cnPlace` (traps `null value`). The index and the key are evaluated at their position. A proved index or `!` prints the native `&xs[i']` or `&p'!`. The receiver of an intrinsic that changes it is such an argument too: `cnPush(&m'[cnPlace: k'], x')`. (CD-swift-40) |
| a method, a `&self` method, a static function | `x'.m(a')`, `p'.m(a')`, `T.m(a')`; the place `p'` of a `&self` method follows the row above: `xs[cnPlace: i'].add(a')`, `m'[cnPlace: k'].add(a')`, `o'.cnPlace.add(a')` |
| a function value in a field | `x'.f(a')` |
| `m.set(k, f(m.get(k) ?? d))` with one key | `m'.cnSetWith(k') { (cn_v: V?) -> V in f'(cn_v ?? d') }`: one hash lookup (TGT3; `../language/prelude-and-std.md`, section 9). With an optional `V`, `cn_v` is `cnFlat(cn_v)` (CD-swift-29) |

A closure is a parenthesized argument, except the last argument of `cnPrint`, `cnSetWith`, `cnModify` and `cnSpawn`, which is a trailing closure.

The three accessors are runtime items: `[cnPlace:]` of `Array` in part `array`, `[cnPlace:]` of `CnMap` in part `map`, and `cnPlace` of `Optional` in part `core` (section 12.2). Their text:

```swift
extension Array {
    @inline(__always) nonisolated public subscript(cnPlace i: Int) -> Element {
        get {
            return self[cnIndex(i, count)]
        }
        _modify {
            let j: Int = cnIndex(i, count)
            yield &self[j]
        }
    }
}

extension CnMap {
    @inline(__always) nonisolated public subscript(cnPlace key: K) -> V {
        get {
            guard let i = index[key.cnHashKey] else {
                cnTrap("null value")
            }
            return slots[i]!.value
        }
        _modify {
            guard let i = index[key.cnHashKey] else {
                cnTrap("null value")
            }
            yield &slots[i]!.value
        }
    }
}

extension Optional {
    @inline(__always) nonisolated public var cnPlace: Wrapped {
        get {
            if let v = self {
                return v
            }
            cnTrap("null value")
        }
        _modify {
            if self == nil {
                cnTrap("null value")
            }
            yield &self!
        }
    }
}
```

`&xs[cnIndex(i', xs.count)]` would test the index at its position, before the later arguments. The native `&xs[i']` tests it when the access starts, but it stops with the message of Swift, not with the trap of ERR2 (section 2.3, item 4). A subscript with `get` and `set` would copy the place: a change of an inner array then copies that array each time (section 16). `_modify` gives the place itself. The same holds for a key and for `!`: `cnUnwrap(p')` is not a place, the native `&p'!` stops with the message of Swift, and a closure such as `m'.cnModify(k') { ... }` would evaluate the earlier arguments inside it, after the check. `yielding mutate` (SE-0474) needs the experimental feature `CoroutineAccessors` in Swift 6.4.2, so the accessors use `_modify` (R5-070).

### 7.7 Templates, builders, `print` and `TextWriter`

- **A template value.** `template_value` is `StringAndIntHoles` (`../toolchain/ir.md`, section 11.4, row 18). A template in a value place whose holes are all `string` and `int` values, none of them a call with `Call::append` or of an `RtOp` and none holding a `Lambda`, is a string literal with interpolation: its text parts with the escapes of `Lit::Str` (section 7.2), and `\(e')` for each hole, with the parts of a hole that is a template in its place: `"sold \(k) of \(name)"`. Such a hole has the same text in Swift interpolation as in Canoa; a `float` does not, because its `description` is not the text of NUM5. Every other template in a value place is a builder (row 18): `var cn_w1 = CnWriter(capacity: c)`, its parts, and `cn_w1.finish()`. A template with no hole is a string literal. The owner chose the interpolation of `string` and `int` holes on 2026-12-21 (conflict C22 of `../../tests/diagnostics/conflicts/README.md`). (CD-swift-42)
- **Parts.** Each hole writes into the writer by `../language/numbers-and-text.md`, section 11.1: `cn_w1.write("text")`; `string` and `char` `cn_w1.write(e')`; `bool` `cn_w1.write(e' ? "true" : "false")`; `int` `cn_w1.write(e')`; `i8` to `u32` `cn_w1.write(Int(e'))`; `i64`, `u64` `cn_w1.write(e')`; `float` `cnWriteFloat(&cn_w1, e')`; `f32` `cnWriteFloat(&cn_w1, Double(e'))`; an optional `if let cn_v = e' { <the part of cn_v> } else { cn_w1.write("null") }`; a named type `cn_show_T_into(&cn_w1, e')`; a structural type `cn_show_<n>_into(&cn_w1, e')`; a type parameter (kind `Show`) `e'.cnShow(&cn_w1)`; the inner text of a type parameter (kind `Inner`) `e'.cnShowInner(&cn_w1)`; a call of a function with an append form `cn_f_into(&cn_w1, args')`; `x.toFixed(d)` `cnWriteFixed(&cn_w1, x', d')`.
- **Builders.** A local with the mark `#builder` is `var s = CnWriter()`; `s += e` writes the parts of `e` into `s`; a read is `s.toString()`; a read with the store mark `move` (the last use of `s`) is `s.finish()`, which copies the bytes too (STR4) and releases a long buffer part by part while it copies (`../language/numbers-and-text.md`, section 11.2).
- **Append forms.** Every function that returns `string`, methods included, has the append form `cn_<name>_into(_ cn_out: inout CnWriter, args)` (the `AppendForm` item, `../toolchain/ir.md`, section 4.3, rule 7), with the isolation word of the function and its visibility, except that a `public` function has an internal append form (`../language/numbers-and-text.md`, section 11.3). Its body is form A or form B of that section (`cn_describe_into`, section 15.2). A call in append position uses it: `cn_describe_into(&cn_o, big!)`.
- **`print(e)`** prints `cnPrint { (cn_o: inout CnWriter) in <the parts of e into cn_o> }` (`../language/numbers-and-text.md`, section 13.2); section 11.3 gives the buffer. With one part, the closure stands on one line: `cnPrint { (cn_o: inout CnWriter) in cn_o.write(text) }`. With more parts, each part is one statement on its own line inside the closure, and `}` stands on its own line (section 15.2). (CD-swift-39)
- **`TextWriter`.** `TextWriter()` prints `CnWriter()`; `w.write(x)` writes the parts of `x` into `w`; `w.toString()` prints `w.toString()` (a copy) or, with `consuming`, `(consume w).finish()` (the last use of `w`; it copies the bytes too, STR4, and releases a long buffer part by part while it copies) (`../language/numbers-and-text.md`, section 11.4).

### 7.8 `split` as byte ranges

A list of `split` keeps its parts as pairs of byte offsets into one copy of the text, and builds no `[String]`, when all of these hold (conflict C19; CD-swift-45):

- the uses of the list are those of the view form (`rust.md`, row 131); the text can be any value, because its bytes are copied;
- no part is read in a closure that can outlive the text or run more than one time;
- no part would become a `String` more than one time in a run: a list whose parts escape in two places, or in a loop inside, keeps the `[String]`.

The printed forms are:

- **The text:** `let cn_u<n> = CnText(s')`, which owns the bytes. The parts of a part use the bytes of the outer list.
- **A list that one `for` consumes:** `var xs = CnParts(cn_u<n>, cn_u<n>.all, t')` and `while let x = xs.next(cn_u<n>) { ... }`. The parts are found one by one.
- **Every other list:** `let xs = CnPartList(cn_u<n>, cn_u<n>.all, t')`, which an index, `length` and a `for` read.

A comparison, `int.parse`, `float.parse`, `count`, `isEmpty`, `includes`, `startsWith` and `endsWith` read the range itself. Every other use builds the `String` of the part there. An empty separator traps `invalid argument`, as in `cnStrSplit`.

## 8. Numbers

### 8.1 The mapping

The Swift columns of `../language/numbers-and-text.md` give the text of every number operation: section 2.4 (literals), 6.1 (`int`), 6.2 (`float`), 6.3 (the whole-number types), 6.4 (`f32`), 6.5 (conversions), 6.6 (element access), 7 (text and parsing), and section 14.1 for the runtime functions. Section 8.2 below changes four kinds of rows. A sample with each kind of test:

```canoa
fn pick(xs: int[], i: int, x: float): int {
  const a = xs[i] + xs[i + 1]
  const b = a.div(i)
  const c = u8(b)
  return b + Math.floor(x) + int(c)
}
```

```swift
// src/num.cn:1
nonisolated private func pick(_ xs: [Int], _ i: Int, _ x: Double) -> Int {
    let a: Int = cnIntAdd(xs[cnIndex(i, xs.count)], xs[cnIndex(cnIdxCheckedAdd(i, 1), xs.count)])
    let b: Int = cnIntDiv(a, i)
    let c: UInt8 = cnFit(b, UInt8.self)
    return cnIntAdd(cnIntAdd(b, cnIntFromFloat(x.rounded(.down))), Int(c))
}
```

- **Checked add.** `+` on `int` outside index position is `cnIntAdd` (traps `integer overflow` outside -(2^53 - 1) to 2^53 - 1); with the mark `In53` it is `(a &+ b)`.
- **Index.** `xs[i]` is `xs[cnIndex(i, xs.count)]` (traps `index out of range`); a proved index is `xs[i]`. `+` in index position is `cnIdxCheckedAdd`, or `cnIdxAdd` with the mark `Index`.
- **Division.** `a.div(b)` is `cnIntDiv(a, b)` and `a % b` is `cnIntRem(a, b)` (trap `division by zero`); `a / b` is `(Double(a) / Double(b))` and never traps.
- **Conversion.** `Math.floor(x)` is `cnIntFromFloat(x.rounded(.down))` (trap `conversion out of range`); `u8(b)` with `fitTest` is `cnFit(b, UInt8.self)`; `int(c)` of `u8` is `Int(c)`.

### 8.2 The changes for Swift

The Swift columns of `../language/numbers-and-text.md`, sections 6.1 to 6.4, print four kinds of rows in a qualified form or through the runtime, because of two Swift rules (measured, section 16):

1. Inside a type, a member with the same base name hides a global function: in a `struct` with a method `min()`, the call `min(a, b)` fails ("use of 'min' refers to instance method rather than global function 'min' in module 'Swift'"), and the same for `sin`.
2. A top-level function of the build unit with the same signature hides the function of the standard library or of the C library: with a user `func log(_ x: Double) -> Double`, `log(x)` calls the user function. And a file that calls `sin` must import the C library itself, and no printed form imports it (section 2.4).

So these rows print, as the tables of that chapter show (CD-swift-22):

| Row of `../language/numbers-and-text.md` | Swift text |
| --- | --- |
| `Math.abs(a)` (`int`, `float`, `f32`) | `Swift.abs(a)` |
| `Math.min(a, b)`, `Math.max(a, b)` (`int`, whole-number types) | `Swift.min(a, b)`, `Swift.max(a, b)` |
| `Math.sign(a)` of an unsigned type | `Swift.min(a, 1)` |
| `Math.sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `exp`, `log`, `log2`, `log10`, `cbrt` | `cnSin(x)`, `cnCos(x)`, `cnTan(x)`, `cnAsin(x)`, `cnAcos(x)`, `cnAtan(x)`, `cnExp(x)`, `cnLog(x)`, `cnLog2(x)`, `cnLog10(x)`, `cnCbrt(x)` |
| `Math.atan2(y, x)`, `Math.hypot(a, b)` | `cnAtan2(y, x)`, `cnHypot(a, b)` |

The runtime functions are `@inline(__always)` and call the C function with the module name, in the branches of section 2.4: `Glibc.sin(x)`. A user name never starts with `cn` and a capital letter (section 3.4), so nothing hides them. `x.squareRoot()`, `x.rounded(...)`, `x.isNaN`, `x.isFinite` and the other members of `Double` are unchanged: a member call is not hidden.

A user name `Swift` is in L1, so it is written `cn_Swift`, also as a type parameter or a label (section 3.4), and it never hides the module name. A type parameter `Swift` made `Swift.max(a, b)` fail ("type 'Swift' has no member 'max'"). A label hides no name, but it follows the same rule. Where `../language/numbers-and-text.md` names a C function inside a runtime routine, the runtime calls it in the same way. `cnFloatPow` calls `pow` through `cnCPow` (section 6.2 of that chapter). `cnWriteFixed` and `cnToFixed` call `vsnprintf` through `cnCFormatFixed`, inside `Swift.withVaList` (section 7.3 of that chapter).

### 8.3 Literals and the text of a number

- A literal prints by section 2.4 of `../language/numbers-and-text.md` (section 7.2 of this chapter). `Math.PI` is the literal `3.141592653589793`.
- The text of an `int` is `CnWriter.write(_ n: Int)`: the digits with `-` for a negative value.
- The text of a `float` is `cnWriteFloat`: `NaN`, `Infinity`, `-Infinity`, `0` for both zeros, the digits of a whole value below 2^53, and else the shortest digits of `abs(x).description` laid out by steps 6 to 9 of the ECMAScript rule (`../language/numbers-and-text.md`, section 7.2). The sample prints `13.5` and `12.566370614359172` with it (section 15.5).

## 9. Ownership marks

`copy` is `Implicit` on Swift: every value type copies on assignment, with copy on write for arrays, strings, `CnMap`, `CnSet` and `CnWriter`. So most marks of `../language/values-and-ownership.md`, section 9.2, print the plain value. The exceptions are the `inout` forms, `consuming`, `switch consume`, the capture list and the forms of section 9.3.

### 9.1 The marks

| Mark | Swift text |
| --- | --- |
| store: `move` | the value: `let b: Item = a`. At the last use of an owned local in a store into an owned place, `consume a` when the printer moves out of a local that the next statements do not read again in the same scope. A part of the payload of an enum moves out as `(consume a).cnGet_...`. swiftc 6.4.2 refuses each `consume` of a local ("applied to value that the compiler does not support") when its declaration builds the enum in place and the enum can hold a value of a type parameter in place, such as `let a: Maybe<T> = .some(value: x)`. So the declaration of such a local, also with a `?:` that builds one, has two statements: `let a: Maybe<T>`, then `a = .some(value: x)` |
| store: `alias(place)`, `share` | the value |
| store: `copy(reason, targets)` | the value, for every reason; the copy happens on the first write (copy on write). Reason `swift-payload`: section 9.3 |
| a read-only argument or receiver: `view`, `copy-before(reason)`, `share` | the value; a Swift parameter borrows by default |
| an `&` argument, a `&self` receiver: `in-place` | `&p'` to an `inout` parameter; a `mutating` method on the place |
| `copy-in-out` | `copy_in_out` is false, so `legalize` wrote it: `var cn_t1: T = p'`, `f(&cn_t1)`, `p' = cn_t1`. The copy keeps a closure that shares the root from meeting the run-time exclusivity check |
| `for (const x of P)`: `view`, `consume`, `snapshot(reason)` | `for x in P' { ... }`; a Swift loop iterates a copy-on-write snapshot |
| `for (&x of P)`: `in-place` | the index loop of section 7.3; `copy-in-out`: the loop on `var cn_t1: [T] = P'`, then `P' = cn_t1` |
| a pattern binding: `view(place)`, `copied(reason)` | `let x` in the `case` (Swift retains the payload) |
| a pattern binding: `moved` | `let x` or `var x` in a `case` of `switch consume` |
| a `match`: `consumed` | `switch consume s'`. Inside an arm, each use of the old value of the subject prints the variant built again from the payload of the arm (`.v(f0: x0, f1: x1)`); a use of the name of a name pattern is such a use. In such an arm, the pattern binds with `let cn_f<i>` each payload field that it leaves out, and a `_` or name pattern prints one `case` for each variant that it covers, each with the statements of the arm. The other bindings follow section 7.4 (`../language/values-and-ownership.md`, section 9.9; TGT4) |
| a lambda: `direct`, `value`, `borrowing`, `keeping` | section 4.4 and 7.6 |
| a capture of a keeping lambda: none, `share`, `shared` | the plain name; Swift captures a `var` by reference, which is the shared cell |
| a capture: `moved`, `copied(param-stored)`, `copied(capture)`, `copied(frozen-capture)` | the name in the capture list `[x]`: Swift binds the value when it makes the closure (CD-swift-35; TGT4; R5-071) |
| a binding: `owner` | `let` or `var` |
| a binding: `view(place)` | `let x: T = p'` |
| a binding: `cell` | `var x: T`; a keeping closure that captures it makes Swift box it |
| a binding: `stack-cell(call)` | `var x: T` |
| a binding: `changed` | `var`; without it `let` |
| a prelude call or chain node: `consuming` | `w.toString()` of a `TextWriter` prints `(consume w).finish()`. `xs.map(f)` with the same element type on an owned local at its last use prints a loop in place: `var ys: [T] = consume xs`, then `for cn_i1 in ys.indices { ys[cn_i1] = f'(ys[cn_i1]) }` |
| a function value that is not a lambda: its adapter or wrap (VAL5, TYP6) | a closure that converts: `{ (cn_a0: Int) -> Int in f(cn_a0) }` |
| a call of a generic function: the hidden copy arguments | none (section 5.6) |
| a statement: `split` | its statements in order |
| a copy of the value of a task (`await t`, `Task.all`) | none: `cnAwait` and `cnAll` return the value, and Swift retains it (section 10.2) |

### 9.2 Parameters

| Parameter | Swift |
| --- | --- |
| read-only (`view`) | `_ x: T` |
| owned | `_ x: consuming T`. A call passes the value; at the last use of an owned local it passes `consume x` only when the printer moves (above) |
| `&` of a record, an array, a map, a string or a scalar | `_ x: inout T`, called with `&p'` |
| owned `self` | `consuming func` (section 5.4) |
| `&self` | `mutating func` |

### 9.3 A payload changed in place (TYP3, L13)

After narrowing to one variant, a payload field of a place can change in place (TYP3). Swift cannot change a payload in place, so the printer uses "bind, empty, change, store back" (`../toolchain/ir.md`, section 6.2, point 8):

```canoa
type Draft = { lines: string[] }

enum Doc {
  Editing(draft: Draft, dirty: bool),
  Saved(draft: Draft),
}

enum Mode {
  Open(draft: Draft),
  Closed,
}

type App = { doc: Doc, mode: Mode }

fn addLine(&app: App, line: string) {
  if (app.doc is .Editing) {
    app.doc.draft.lines.push(line)
  }
  if (app.mode is .Open) {
    app.mode.draft.lines.push(line)
  }
}

fn save(doc: Doc): Doc {
  match (doc) {
    .Editing(draft, _) => {
      draft.lines.push("saved")
      return .Saved(draft)
    },
    .Saved(draft) => { return .Saved(draft) },
  }
}
```

```swift
// src/doc.cn:15
nonisolated private func addLine(_ app: inout App, _ line: String) {
    if app.doc.cnIs_Editing {
        if case .editing(draft: var cn_f0, dirty: let cn_f1) = app.doc {
            app.doc = .cnMoved
            cnPush(&cn_f0.lines, line)
            app.doc = .editing(draft: cn_f0, dirty: cn_f1)
        }
    }
    if app.mode.cnIs_Open {
        if case .open(draft: var cn_f0) = app.mode {
            app.mode = .closed
            cnPush(&cn_f0.lines, line)
            app.mode = .open(draft: cn_f0)
        }
    }
}

// src/doc.cn:24
nonisolated private func save(_ doc: consuming Doc) -> Doc {
    switch consume doc {
    case .editing(draft: var draft, dirty: _):
        cnPush(&draft.lines, "saved")
        return .saved(draft: draft)
    case .saved(draft: let draft):
        return .saved(draft: draft)
    case .cnMoved:
        cnUnreachable()
    }
}
```

1. **Bind** the payload with `if case .v(f0: var cn_f0, f1: let cn_f1) = p` (`var` for the field that changes; `cn_f<i>` for the payload field at position `i`), **empty** the place, **change** the bound field, **store back** the variant. (CD-swift-33) The place never holds a second reference to the payload, so the change does not copy (the lab measured 0.01 µs for one event in place of 67 µs; issue 24).
2. **Empty.** A non-public enum with a variant without payload empties with its first such variant in declaration order (`app.mode = .closed`). A non-public enum whose variants all have payloads empties with the hidden case `cnMoved` (`app.doc = .cnMoved`; L13).
3. **A `public` enum** gets no hidden case, and the printer does not empty the place: "copy, change, store back" (`../toolchain/ir.md`, section 6.2, point 8). The bind is the same, so the place still holds the payload, and the change copies it on the first write (reason `swift-payload`): `if case .open(draft: var cn_f0) = p { cnPush(&cn_f0.lines, line); p = .open(draft: cn_f0) }`.
4. **A consumed `match`** prints `switch consume doc` with the arm `case .cnMoved: cnUnreachable()` when the enum has the hidden case. The parameter is `consuming` because the body stores it (owned). A pass of `legalize` for Swift decides the form (`../toolchain/ir.md`, section 11.4). A `match` statement takes it when all of these hold, and else its bindings are views or copies:
   - the subject is a whole local or an owned parameter of a function that is not `public`, nothing changes it, and the `match` is its last use;
   - a read-only parameter counts as owned, and becomes `consuming`, when its function is private, not recursive and not a method, the file names the function one time, in a call from a function that is not recursive, and the argument is a new value or a temporary with no other use: no one else can read the argument after the call (CD-swift-44);
   - the enum is not `Result`, no arm has a guard or an or-pattern, and no arm changes one of its bindings;
   - in some arm a part that is not plain moves out of the payload.

   Each binding is `let`. A part that moves on its last use prints `consume`, as an owned parameter does. An arm that uses the whole subject (`return doc`) binds every field of its variant and builds the variant again.

The text above was compiled and run in both isolation modes (section 16).

## 10. Async

### 10.1 The isolation of functions (ASY3, issue 3)

1. The printer prints the mark `Func::isolation` (`ExternFn::isolation` for an extern function), which lowering sets from the facts (`../toolchain/ir.md`, sections 4.3 and 12.4); it decides nothing. A function is a **main-actor function**, printed `@MainActor`, exactly when ASY3 says so: when it, or a function that it calls (the least fixpoint, MOD7), does one of these:
   - it reads or writes module state: a top-level `let`, or a top-level `const` that is a lazy cell (a `@MainActor var`, section 5.7);
   - it holds a `spawn`;
   - it calls an extern function of either form;
   - it calls a function value that is not one of its own only-called parameters;
   - it passes a kept function value (type `@MainActor (A') -> R'`), a named main-actor function or an extern function to an only-called parameter whose type is not `async`.

   A call counts with its hidden calls: the first use of a lazy cell, and a left-out argument, which calls its default function (`../language/types-and-checking.md`, section 16, point 1). The body of a direct or borrowing lambda counts for the function around it; the body of any other lambda does not, because its type is `@MainActor (A') -> R'`. A `public` function with a parameter of function type, the function around inline Swift text (section 5.8) and the start function are main-actor functions too (ASY3; `../language/interop.md`, section 10.2).
2. Every other function is a **free function**: `nonisolated`, or `nonisolated(nonsending)` when it is `async`, so that it runs on the actor of its caller. The made functions follow the same rule by their bodies: a default function, an append form (the isolation of its function), a derived item (always free, rule 4) and the body `cn_b_<name>` of a `public` function (the isolation of the function). (CD-swift-32)
3. The start function, the test program and the runtime functions that touch tasks are `@MainActor`. `cnPrint`, `cnTrap` and the other runtime functions that generated free code calls are `nonisolated`.
4. A type, a protocol, an accessor and a derived member are `nonisolated`. A `@MainActor` function type is `Sendable`, so a free function can hold one but not call it (rule 1).
5. The mark `[free]` of the recorded API is written for a free function (`../language/interop.md`, section 11).

### 10.2 The runtime pieces

The supervisor contract of `../language/execution.md`, section 7.8 on Swift: a task is a `@MainActor` final class that holds the value and the handle of a `Task { @MainActor in ... }`. The value lives in a `@MainActor` field, so `T` need not be `Sendable`. A trap never reaches `finish`: it stops the process (section 11.2). The exact text of the part `task` (CD-swift-27):

```swift
// ---- part task ----
@MainActor public final class CnTask<T> {
    @exclusivity(unchecked) @usableFromInline var result: T? = nil
    @exclusivity(unchecked) @usableFromInline var handle: _Concurrency.Task<Void, Never>? = nil
    @usableFromInline init() {}
}

@MainActor var cnLive: [ObjectIdentifier: _Concurrency.Task<Void, Never>] = [:]

@MainActor public func cnSpawn<T>(_ body: @escaping @MainActor () async -> T) -> CnTask<T> {
    let t = CnTask<T>()
    let id = ObjectIdentifier(t)
    let h = _Concurrency.Task { @MainActor in
        let v: T = await body()
        t.result = v
        cnLive[id] = nil
    }
    t.handle = h
    cnLive[id] = h
    return t
}

// The result is a value of its own, so a free function takes it also when `T` is not known to be `Sendable`.
@MainActor public func cnAwait<T>(_ t: CnTask<T>) async -> sending T {
    if t.result == nil {
        await t.handle!.value
    }
    nonisolated(unsafe) let v = t.result!
    return v
}

@MainActor public func cnAll<T>(_ ts: [CnTask<T>]) async -> sending [T] {
    nonisolated(unsafe) var out: [T] = []
    for t in ts {
        out.append(await cnAwait(t))
    }
    return out
}

@MainActor public func cnWaitAll() async {
    while let h = cnLive.values.first {
        await h.value
    }
}

nonisolated(nonsending) public func cnSleep(_ ms: Int) async {
    if ms <= 0 {
        await _Concurrency.Task.yield()
        return
    }
    var left: Int = ms
    while left > 0 {
        let step: Int = Swift.min(left, 1_000_000_000)
        try? await _Concurrency.Task.sleep(nanoseconds: UInt64(step) * 1_000_000)
        left -= step
    }
}
```

`_Concurrency.Task` names the standard type with its module, so a user type `Task` (written `cn_Task`, section 3.4) never meets it. `cnSleep` sleeps in steps of at most 10^9 ms, because `Task.sleep(nanoseconds:)` takes a `UInt64`; `time.sleep(0)` and a negative value yield once (`../language/prelude-and-std.md`, section 18).

### 10.3 The printed forms (`../language/execution.md`, section 7.9)

| Canoa | Swift |
| --- | --- |
| `const t = spawn load(id)` | `let cn_t1: Int = id` and `let t: CnTask<String> = cnSpawn { await load(cn_t1) }` (the stored argument of section 7.3 of execution.md, in the temporary of `../toolchain/ir.md`, section 9.5) |
| `spawn tick()` | `_ = cnSpawn { await tick() }` |
| `await t` | `await cnAwait(t)` |
| `await Task.all(ts)` | `await cnAll(ts)` |
| `await load(id)` | `await load(id)` |
| `await time.sleep(ms)` | `await cnSleep(ms)` |
| `async fn load(id: int): string` | `nonisolated(nonsending) private func load(_ id: Int) async -> String` for a free function; `@MainActor private func load(_ id: Int) async -> String` otherwise |

A program with `spawn tick()`, three `load` tasks through `Task.all`, `await t` and a last `spawn` was compiled and run in both isolation modes; it printed `tick`, `["page 1", "page 2", "page 3"]`, `page 4` and `tick`, in that order, with status 0 (section 16).

### 10.4 The start of a program that uses async

A program uses async by ASY6; the printer reads the fact from `EmitOptions::uses_async` (`../toolchain/architecture.md`, section 11.3). Then `cnMain` calls `await cnWaitAll()` after `main` returns and before the status (section 11.1). Swift starts no executor of its own: the main actor of the process runs the tasks (ASY3).

### 10.5 Host async functions and `http.serve`

- An `async` host function has the native form `func name(_ a: A') async -> R'` (`../language/interop.md`, section 9.2). Its check line is `@MainActor private func cn_check_name(_ cn_0: A') async -> R' { return await name(cn_0) }`, and a call prints `await name(a')`.
- `http.serve` and `http.fetch` have no Swift form in 0.1 (STD4): a hand-written Swift server calls a `public` Canoa function for each request (`../language/prelude-and-std.md`, section 19) [next].

## 11. Start, traps, output and libraries

### 11.1 The start function and the native entry

The start function is `cnMain` in the module file of the entry module, after its last item, with the position comment of `main` (`../language/execution.md`, section 3.5; MOD3). Its text, for the eight forms of `main` (CD-swift-20):

```swift
// src/shapes.cn:61
@MainActor public func cnMain(_ args: [String]) async -> Int32 {
    cnStart(args)
    main()
    return cnEnd(0)
}
```

| Form of `main` | The call line |
| --- | --- |
| `export fn main()` | `main()` and `return cnEnd(0)` |
| `export fn main(args: string[])` | `main(cnArgs)` and `return cnEnd(0)` |
| `export fn main(): int` | `let cn_s: Int32 = cnStatus(main())` and `return cnEnd(cn_s)` |
| `export fn main(args: string[]): int` | `let cn_s: Int32 = cnStatus(main(cnArgs))` and `return cnEnd(cn_s)` |
| the `async` forms | the same with `await main()` |

When the program uses async (ASY6; `EmitOptions::uses_async`), `await cnWaitAll()` stands before `return` (section 10.4). `cnStatus` traps `conversion out of range` outside 0 to 255 (step 8 of section 3.6 of execution.md).

`cnStart` runs steps 1 to 4 of `../language/execution.md`, section 3.6: it sets `cnUnderMain`, records the main thread, tests `isatty(1)` once, installs the handlers of section 11.2, ignores `SIGPIPE`, and keeps the arguments after the program name in `cnArgs`. `cnEnd` flushes standard output and returns the status (steps 11 and 12).

The entry file of a project is hand-written (MOD3). In a SwiftPM project it is `main.swift` of the executable target, which depends on the target of the generated files and imports it (`../toolchain/cli-and-projects.md`, section 10.4):

```swift
import Foundation
import AppCore
exit(await cnMain(CommandLine.arguments))
```

The scratch host of `canoa run` and `canoa test` writes its own `main.swift` in the module of the generated files, so it imports no module of the project (`../toolchain/cli-and-projects.md`, section 11.4; for `canoa test` the call is `cnTestMain`):

```swift
// Generated by canoa from canoa.json. Do not edit.
import Foundation
exit(await cnMain(CommandLine.arguments))
```

With `-parse-as-library` (one module that holds every file), the `@main` form, in a file of the build unit:

```swift
import Foundation

@main
struct Entry {
    static func main() async {
        exit(await cnMain(CommandLine.arguments))
    }
}
```

The three forms were compiled and run with the sample (section 15.5). A generated function named `main` does not meet the `static func main` of the `@main` type.

### 11.2 Traps

Every trap of the closed list (ERR2; `../language/execution.md`, section 5.2) is a call of `cnTrap(_ text: String) -> Never`, through the runtime function that tests its condition. Swift cannot unwind (ERR3, point 5), so the trap function ends the process (CD-swift-19):

| Kind | Raised by (Swift) |
| --- | --- |
| index | `cnIndex`, `cnIdxAdd`, `cnIdxMul`, `cnIdxCheckedAdd`, `cnIdxCheckedMul`, `cnSwap` |
| null | `cnUnwrap`, `CnMap.cnModify`, the subscript `[cnPlace:]` of `CnMap`, the property `cnPlace` of `Optional` |
| overflow | `cnIntAdd`, `cnIntSub`, `cnIntMul`, `cnIntPow` |
| division | `cnIntDiv`, `cnIntRem`, `cnWrapDiv`, `cnWrapRem` |
| conversion | `cnIntFromFloat`, `cnFit`, `cnIntFromI64`, `cnIntFromU64`, `cnIntIn`, `cnStatus`, `cnExit` |
| exponent | `cnIntPow` |
| char | `cnCharFrom` |
| argument | `cnStrRepeat`, `CnRange.step`, `cnFilled`, `cnStrSplit`, `cnToFixed`, `cnWriteFixed` |
| assertion | `cnAssert`, `cnAssertEqual` |
| foreign | never on Swift: a host error crosses only as a `Result` (section 5.8), and Swift has no other exception |
| thread | never on Swift: the compiler checks the isolation (ASY3) |
| cycle | the access function of a lazy cell (section 5.7) |
| failed | never seen on Swift (section 5.7) |
| message | `trap(message)` prints `cnTrap(message')` |

The exact text of `cnTrap` and of the rest of the part `core` is in the runtime of the sample (section 15.4). Its steps:

1. Make the line `canoa: trap: <text>`.
2. **Under the start function** (`cnUnderMain`): on the main thread, in a test program, write the `FAILED` line of the current test into the buffer (`FAILED <name>: trap: <text> at <file>:<line>`, a line feed in the text written as `\n`; `../language/execution.md`, section 8.5), then flush standard output. Then write the line and a line feed to file descriptor 2 in one `write`, and call `exit(70)`.
3. **Else** (a library): `fatalError(line)`. The host sees the Swift report, with the line first (`../language/execution.md`, section 5.8).

**Handlers.** `cnStart` installs handlers for `SIGILL`, `SIGTRAP` and `SIGABRT` that write the buffer to standard output and end with `_exit(70)`; they write no trap line, because the Swift runtime has written its own report (`../language/execution.md`, section 3.6, step 2). They catch a native failure that generated code does not test, such as the run-time exclusivity check (C-18). `SIGPIPE` is ignored, so a write to a closed pipe fails and `print` ignores the error (STR7). There is no handler for `SIGINT` or `SIGTERM`.

**Limits.** A collection above 2^31 - 1 elements is a limit, not a trap (ERR2): `cnPush`, `cnPushAll`, `cnSpread` and the growth of `CnMap` call `cnLimit`, which calls `fatalError("canoa: limit: an array cannot hold more than 2147483647 elements")` (or `a map ... entries`). Under the start function a signal handler then writes the buffer and ends with status 70; the status and the text of a limit are not compared (G10). (CD-swift-12)

**Measured.** A program that traps `integer overflow` after one `print` wrote the printed line to standard output, `canoa: trap: integer overflow` to standard error and ended with status 70. A program that broke the exclusivity check wrote the earlier line, the Swift report, and ended with status 70 through the `SIGABRT` handler. A program that called `cnLimit` after one `print` wrote the line, the Swift report with `canoa: limit: an array cannot hold more than 2147483647 elements`, and ended with status 70 (section 16).

### 11.3 Standard output and the flush (STR7, L2, L9)

1. **The buffer.** Under the start function, `print` on the main thread appends its line to the buffer `cnOut` (65,536 bytes before a flush). Each `print` first writes its parts into a new local writer and appends the whole line after; so a trap in a part leaves no part of the line, and a `print` in a function that the argument calls writes its own line first, as the order of evaluation says (STR7). (CD-swift-18)
2. **Terminal.** `cnStart` tests `isatty(1)` once. When standard output is a terminal, `print` writes the buffer at the end of each call (L2).
3. **Flush hook.** A `print` into an empty buffer starts `Task { @MainActor in cnFlush() }`, so the buffer is written at the next suspension of the main actor (`../language/execution.md`, section 3.7, CD-execution-60).
4. **Before host code.** Before each call of an extern function, `cnFlushOut()` tests the length once and writes the buffer when it holds bytes (`RtOp::Flush`, L9).
5. **The end.** `cnEnd`, `cnExit` and the trap function flush. The signal handlers write the buffer.
6. **Other threads and libraries.** Off the main thread, or without the start function, `print` writes its line with one `write(1, ...)` and keeps no buffer.
7. **Errors.** `cnWriteFd` retries after `EINTR` and drops the rest of the bytes after any other error, so a closed pipe never stops the process (STR7).

### 11.4 Libraries

A library has no start function. `cnUnderMain` stays false: `print` writes through (section 11.3, item 6), a trap calls `fatalError` (section 11.2), and no handler is installed (`../language/execution.md`, section 5.8).

A `public` function has a native entry and an internal body `cn_b_<name>` (CD-interop-37). The entry only converts (`../language/interop.md`, sections 9.4 and 10.1): it tests each `int` that comes from native code with `cnIntIn`, at every depth. It wraps each function value at the top of a parameter or a result: a native function value so that its `int` results are tested, and a Canoa function value so that its `int` arguments are tested (see below). Inside a `T?` at the top the wrapper is `let cn_a<i>: (@MainActor (A) -> R)? = if let cn_v = f { <the wrapper of cn_v> } else { nil }`. swiftc 6.4.2 fails on `f.map { ... }` with "failed to produce diagnostic for expression"; the `if let` form compiles in both isolation modes, and 2^60 traps. A function value below the top gets no wrapper, and the wrappers compose (`../language/interop.md`, section 9.4, rule 1 and "The wrappers compose"). The sample is the library of `../language/interop.md`, section 10.1 (`shared/src/todo.cn`), without `summary` and with one more function:

```canoa
public type Todo = { id: int, title: string, done: bool = false, note?: string }

public fn addTodo(&list: Todo[], title: string): Todo {
  const todo: Todo = { id: list.length + 1, title }
  list.push(todo)
  return todo
}

public fn applyTwice(f: (x: int) => int, x: int): int {
  return f(f(x))
}
```

```swift
// src/todo.cn:3
nonisolated public func addTodo(_ list: inout [Todo], _ title: String) -> Todo {
    for cn_e in list {
        _ = cnIntIn(cn_e.id)
    }
    return cn_b_addTodo(&list, title)
}

// src/todo.cn:3
nonisolated func cn_b_addTodo(_ list: inout [Todo], _ title: String) -> Todo {
    let todo: Todo = Todo(id: cnIntAdd(list.count, 1), title: title, done: false, note: nil)
    cnPush(&list, todo)
    return todo
}

// src/todo.cn:9
@MainActor public func applyTwice(_ f: @escaping @MainActor (Int) -> Int, _ x: Int) -> Int {
    return cn_b_applyTwice({ (cn_a0: Int) -> Int in cnIntIn(f(cn_a0)) }, cnIntIn(x))
}

// src/todo.cn:9
@MainActor func cn_b_applyTwice(_ f: @escaping @MainActor (Int) -> Int, _ x: Int) -> Int {
    return f(f(x))
}
```

The entry conversion uses the names that a printed form adds in its own scope (section 3.6): the loop over the elements of a collection binds `cn_e` (an inner loop binds `cn_e` again, which hides the outer one), and a wrapper names its parameters `cn_a0`, `cn_a1`, ... from 0 in parameter order (`../language/interop.md`, section 6.5, CD-interop-24). A key of a map is `cn_k`. (CD-swift-38) Generated code calls the body `cn_b_<name>` directly; native code calls the entry. A trap inside a `public` function of a library calls `fatalError` with the line, which the host cannot stop (ERR3, point 5). The text above was compiled and run in both isolation modes (section 16).

The visit follows rule 6 of `../language/interop.md`, section 9.4. It puts in the type arguments: for `b: Box<Int>` the entry writes `_ = cnIntIn(b.value)`. A bare `cnIntIn(b.value)` is the error "result of call to 'cnIntIn' is unused" under `-warnings-as-errors` (swiftc 6.4.2). A part whose type is a type parameter of the boundary function gets no work.

A record or an enum that holds itself is checked by its `EntryCheck` item (`../toolchain/ir.md`, section 4.3, rule 11): `nonisolated private func cn_in1(_ cn_v: Node)`, and with a type parameter `nonisolated private func cn_in2<T>(_ cn_v: Tree<T>, _ cn_f0: (T) -> Void)`. Its body follows the visit, with `cn_f<i>(x)` for a part of the type parameter `i`. Inside an `if let cn_v = cn_v.next { ... }`, the new `cn_v` hides the parameter. The caller passes `{ (cn_v: Int) -> Void in _ = cnIntIn(cn_v) }` for `int`; `{ _ in }` for a type argument that needs no work or is a type parameter of the boundary function; and, inside a check function, its own `cn_f<i>`. The function is `private`, so two module files that each have a `cn_in1` compile in one Swift module.

A Canoa function value given to native code (the result of a `public` function, an argument of an `extern fn`) whose parameter types need work gets the wrapper that checks its arguments. A `public` function that returns `(x: int) => int` writes `let cn_v: @MainActor (Int) -> Int = cn_b_makeAdder(cnIntIn(k))`, then `return { (cn_a0: Int) -> Int in cn_v(cnIntIn(cn_a0)) }`.

Tests: the `Box<int>` case and the `Node` case of `../targets/typescript.md`, section 5.10, and a native call of the returned function with 2^60. On Swift each ends the process with the trap line (ERR3, point 5). These forms were checked with swiftc 6.4.2, `-swift-version 6 -warnings-as-errors`, with and without `-default-isolation MainActor`.

## 12. The runtime

### 12.1 Parts, and what is written only when used

The runtime is one file, `cn_rt.swift`, with the header of a project file (section 3.2) and the parts below in this order, each after a line `// ---- part <name> ----`. The tool writes each runtime item that the printed text names, directly or through another runtime item, and each runtime conformance that a native derived item stands for (`../toolchain/ir.md`, section 8.4). Every other item is left out (TGT6). An item is a top-level function, a type with its members, or a conformance. The part `core` is always written whole, and `CnWriter` always, because the start function, `print` and the trap function need them. The sample of section 15 shows the result for one program. (CD-swift-15)

| Part | Content |
| --- | --- |
| `core` | the 64-bit test, the platform block (section 2.4), the C wrappers, the process state, `print`, the flush, the trap function, the handlers, the start helpers, `cnIndex`, `cnUnwrap`, `cnPush`, `cnFlat` |
| `num` | the number functions of `../language/numbers-and-text.md`, section 14.1, the math wrappers of section 8.2, `cnIntIn` |
| `text` | `CnWriter`, the text functions of `../language/numbers-and-text.md`, section 14.2, `cnWriteQuoted`, `cnShowText`, `cnHtmlEscape` |
| `error` | `CnResult`, `CnError`, `CnVoid` |
| `array` | the array functions of section 13, the subscript `[cnPlace:]` (section 7.6), `CnRange`, `CnTuple2` to `CnTuple6` |
| `eq` | `CnEq` and its conformances |
| `map` | `CnKey`, `CnStr`, `CnMap`, `CnSet` |
| `show` | `CnShow` and its conformances |
| `compare` | `CnCompare` and its conformances |
| `json` | `CnJsonError`, `CnJsonWriter`, `CnJsonReader`, `CnJson` and its conformances, `CnJsonValue`, `cnJsonEncode`, `cnJsonDecode` |
| `cell` | `CnCell` |
| `task` | the supervisor of section 10.2 |
| `test` | the test runner (section 12.3), `cnAssert`, `cnAssertEqual` |
| `std` | `cnNow`, `cnMonotonic`, `cnEnvGet`, the `http` types |

Every runtime declaration is `public`, so a host file of the same package can use it; only the types of section 3.9 are part of the native API. Each declaration follows the isolation-word rules of sections 2.2 and 10.1; fields, cases and protocol requirements inherit their owner's isolation, and an extension or typealias has no word.

With `EmitOptions::namespace` set (TEST1), step 7 writes every item of every part, in the order of the parts: the one exception to CD-swift-15. So the runtime has the same bytes for every case.

### 12.2 The items and their signatures

**Part `core`.** The exact text is in section 15.4.

| Item | Signature |
| --- | --- |
| process state | `nonisolated(unsafe) var cnUnderMain: Bool`, `cnTerminal: Bool`, `cnOut: CnWriter`, `cnArgs: [String]`, `cnTesting: Bool`, `cnTestName: String`, `cnTestFile: String`, `cnTestLine: Int`; `nonisolated(unsafe) private var cnMainThread: CnCThread?`; `nonisolated let cnOutMax: Int = 65536` (the variables are read and written on the main thread only) |
| C wrappers | one branch for each of `Darwin`, `Glibc`, `Musl`, `Android` (section 2.4): `private typealias CnCThread = <module>.pthread_t`; `private func cnCExit(_ status: Int32) -> Never`, `cnCExitNow(_ status: Int32) -> Never`, `cnCIsatty(_ fd: Int32) -> Int32`, `cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int`, `cnCInterrupted() -> Bool`, `cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32`, `cnCThread() -> CnCThread`, `cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool`, `cnCHandleSignals()` |
| output | `func cnOnMainThread() -> Bool`; `func cnWriteFd(_ fd: Int32, _ w: borrowing CnWriter)`; `public func cnFlush()`; `public func cnFlushOut()`; `public func cnPrint(_ body: (inout CnWriter) -> Void)` |
| traps | `public func cnTrap(_ text: String) -> Never`; `public func cnWriteProtocolText(_ w: inout CnWriter, _ text: String)`; `public func cnUnreachable() -> Never`; `public func cnLimit(_ text: String) -> Never`; `private func cnOnSignal(_ signal: Int32)` |
| start | `@MainActor public func cnStart(_ args: [String])`; `@MainActor public func cnEnd(_ status: Int32) -> Int32`; `public func cnStatus(_ n: Int) -> Int32`; `public func cnExit(_ code: Int) -> Never` |
| checks | `public func cnIndex(_ i: Int, _ n: Int) -> Int`; `public func cnUnwrap<T>(_ x: T?) -> T`; `extension Optional { nonisolated public var cnPlace: Wrapped }`, whose `get` and `_modify` accessors trap `null value` on `nil` when the access starts (section 7.6; CD-swift-40); `public func cnPush<T>(_ xs: inout [T], _ v: T)`; `public func cnFlat<T>(_ x: T??) -> T?` |

**Part `num`.** The signatures of `../language/numbers-and-text.md`, section 14.1, Swift column: `cnIntAdd`, `cnIntSub`, `cnIntMul`, `cnIntDiv`, `cnIntRem`, `cnIntPow`, `cnIdxAdd`, `cnIdxMul`, `cnIdxCheckedAdd`, `cnIdxCheckedMul` (all `(_ a: Int, _ b: Int) -> Int`), `cnIntFromFloat(_ x: Double) -> Int`, `cnRoundHalfUp(_ x: Double) -> Double`, `cnFloatPow`, `cnFloatMin`, `cnFloatMax` (`(_ a: Double, _ b: Double) -> Double`), `cnFloatSign(_ x: Double) -> Double`, `cnWrapAbs<T: FixedWidthInteger & SignedInteger>(_ a: T) -> T`, `cnFloatCompare(_ a: Double, _ b: Double) -> Int`, `cnWrapDiv<T: FixedWidthInteger>(_ a: T, _ b: T) -> T`, `cnWrapRem`, `cnFit<T: FixedWidthInteger, S: BinaryInteger>(_ x: S, _ type: T.Type) -> T`, `cnIntFromI64(_ x: Int64) -> Int`, `cnIntFromU64(_ x: UInt64) -> Int`, `cnCharFrom(_ n: Int) -> Unicode.Scalar`, `cnWriteFloat(_ w: inout CnWriter, _ x: Double)`, `cnFloatText(_ x: Double) -> String`, `cnWriteFixed(_ w: inout CnWriter, _ x: Double, _ d: Int)`, `cnToFixed(_ x: Double, _ d: Int) -> String`, `cnParseInt(_ text: String) -> Int?`, `cnParseFloat(_ text: String) -> Double?`. Added by this chapter:

| Item | Signature |
| --- | --- |
| math wrappers | `@inline(__always) public func cnSin(_ x: Double) -> Double`, and `cnCos`, `cnTan`, `cnAsin`, `cnAcos`, `cnAtan`, `cnExp`, `cnLog`, `cnLog2`, `cnLog10`, `cnCbrt` with the same type; `cnAtan2(_ y: Double, _ x: Double) -> Double`; `cnHypot(_ a: Double, _ b: Double) -> Double` |
| C wrappers of `num` | one branch for each module of section 2.4: `@inline(__always) nonisolated private func cnCPow(_ a: Double, _ b: Double) -> Double`, whose body is `<module>.pow(a, b)`, and `nonisolated private func cnCFormatFixed(_ p: UnsafeMutablePointer<Swift.CChar>, _ n: Int, _ a: Swift.CVaListPointer) -> Int32`, whose body is `<module>.vsnprintf(p, n, "%.*f", a)`; `cnFloatPow` calls `cnCPow`, and `cnWriteFixed` and `cnToFixed` call `cnCFormatFixed` |
| boundary | `@inline(__always) public func cnIntIn(_ x: Int) -> Int` (traps `conversion out of range` outside -(2^53 - 1) to 2^53 - 1) |

**Part `text`.**

| Item | Signature |
| --- | --- |
| `CnWriter` | `public struct CnWriter: @unchecked Sendable` with storage in a `final class` that owns a raw UTF-8 buffer, copied on write when shared (`isKnownUniquelyReferenced`). API of `../language/numbers-and-text.md`, section 11.5: `init()`, `init(capacity: Int)`, `write(_: String)`, `write(_: Substring)`, `write(_: Unicode.Scalar)`, `write(_: Int)`, `write(_: Int64)`, `write(_: UInt64)`, `toString() -> String`, `consuming func finish() -> String`; and `count: Int`, `writeByte(_: UInt8)`, `append(_: borrowing CnWriter)`, `clear()`, `withBytes<R>(_: (UnsafeRawBufferPointer) -> R) -> R` (CD-swift-17) |
| strings | the signatures of `../language/numbers-and-text.md`, section 14.2, Swift column: `cnStrEq`, `cnStrCompare`, `cnStrAt`, `cnStrSlice`, `cnStrIndexOf`, `cnStrLastIndexOf`, `cnStrIncludes`, `cnStrStartsWith`, `cnStrEndsWith`, `cnStrBefore`, `cnStrAfter`, `cnStrBeforeLast`, `cnStrAfterLast`, `cnStrStripPrefix`, `cnStrStripSuffix`, `cnStrSplitOnce`, `cnStrSplit` and its scan `cnSplitParts`, `cnStrLines`, `cnStrTrim`, `cnStrTrimStart`, `cnStrTrimEnd`, `cnStrReplaceAll`, `cnStrLower`, `cnStrPadStart`, `cnStrPadEnd`, `cnStrRepeat`, `cnJoin`, `cnUtf8Decode`, `cnBytesSlice` |
| text of values | `public func cnWriteQuoted(_ w: inout CnWriter, _ text: String)` (STR7 inner form: `"` with `\"`, `\\`, `\n`, `\r`, `\t`, and `\u{hex}` in lower case with no leading zero for every other scalar below U+0020; `../language/numbers-and-text.md`, section 13.1); `public func cnShowText<T: CnShow>(_ x: T) -> String` |
| `html.escape` | `public func cnHtmlEscape(_ text: String) -> String`; `public func cnHtmlEscapeInto(_ w: inout CnWriter, _ text: String)` (the five entities, `../language/prelude-and-std.md`, section 18) |

**Part `error`.** (CD-swift-16)

| Item | Signature |
| --- | --- |
| `CnResult` | `nonisolated public enum CnResult<T, E> { case ok(T); case err(E) }`; `extension CnResult: Sendable where T: Sendable, E: Sendable`; accessors `cnIs_Ok`, `cnIs_Err`, `cnGet_Ok_value: T`, `cnGet_Err_error: E`; `func map<U>(_ f: (T) -> U) -> CnResult<U, E>`, `func mapErr<F>(_ f: (E) -> F) -> CnResult<T, F>`, `func ok() -> T?`, `func err() -> E?`; conditional `CnEq`, `CnCompare` (variant order, then payload), `CnShow` (text `Ok(<inner>)`, `Err(<inner>)`), `CnJson` (`{"kind":"Ok","value":...}`) |
| `CnError` | `nonisolated public struct CnError: Sendable` with `public let name: String`, `public let message: String`; `init(_ message: String)` (name `"Error"`), `init(name: String, message: String)`, `init(_ error: any Swift.Error)`; `CnEq` by name and message with `cnStrEq`; `CnShow` (`<name>: <message>`); `CnJson` (name, then message) |
| `CnError(error)` | the name is `String(describing: Swift.type(of: error))` cut before the first `<` and after the last `.`; the message is `String(describing: error)` (the `description` of a `CustomStringConvertible` error). The runtime never imports `Foundation` (section 2.3, item 1), so `LocalizedError` is not read. A host error that wants its own message conforms to `CustomStringConvertible` (`../language/interop.md`, section 3.7, rule 5) |
| `CnVoid` | `nonisolated public struct CnVoid: Sendable, Equatable` with `init()`; `CnEq`, `CnJson` (L11) |

**Part `array`.**

| Item | Signature |
| --- | --- |
| access | `cnAt<T>(_ xs: [T], _ i: Int) -> T?` (a negative `i` counts from the end); `cnSwap<T>(_ xs: inout [T], _ i: Int, _ j: Int)` (traps `index out of range`); `extension Array { nonisolated public subscript(cnPlace i: Int) -> Element }`, whose `get` and `_modify` accessors call `cnIndex(i, count)` when the access starts (the text of section 7.6; CD-swift-40) |
| growth | `cnPushAll<T>(_ xs: inout [T], _ ys: [T])`; `cnUnshift<T>(_ xs: inout [T], _ ys: [T])`; `cnSpread<T>(_ parts: [[T]]) -> [T]`; `cnFilled<T>(_ n: Int, _ x: T) -> [T]` (traps `invalid argument` for `n < 0`). Each tests the new length against 2^31 - 1 first and calls `cnLimit` above it (TYP5; note 7) |
| change | `cnShift<T>(_ xs: inout [T]) -> T?`; `cnSplice<T>(_ xs: inout [T], _ start: Int, _ count: Int, _ items: [T]) -> [T]`; `cnSlice<T>(_ xs: [T], _ a: Int, _ b: Int) -> [T]` (positions of `../language/prelude-and-std.md`, section 8.2) |
| search | `cnIncludes<T: CnEq>(_ xs: [T], _ v: T) -> Bool`; `cnIndexOf<T: CnEq>(_ xs: [T], _ v: T) -> Int?`; `cnLastIndexOf<T: CnEq>(_ xs: [T], _ v: T) -> Int?`; `cnCount<T>(_ xs: [T], _ f: (T) -> Bool) -> Int` |
| order | `cnSort<T: CnCompare>(_ xs: inout [T])`; `cnSorted<T: CnCompare>(_ xs: [T]) -> [T]`; `cnSortCmp<T>(_ xs: inout [T], _ f: (T, T) -> Int)`; `cnSortedCmp<T>(_ xs: [T], _ f: (T, T) -> Int) -> [T]`; `cnSortBy<T, K: CnCompare>(_ xs: inout [T], _ f: (T) -> K)`; `cnMin<T: CnCompare>(_ xs: [T]) -> T?`; `cnMax<T: CnCompare>(_ xs: [T]) -> T?`. Every sort is stable: a merge sort that compares with the given function (`../language/prelude-and-std.md`, section 8.2) |
| entries | `cnEntries<T>(_ xs: [T]) -> [CnTuple2<Int, T>]` |
| index callbacks | `cnFindI`, `cnFindIndexI`, `cnFindLastI`, `cnFindLastIndexI`, `cnFilterI`, `cnMapI`, `cnFlatMapI`, `cnForEachI`, `cnSomeI`, `cnEveryI`, `cnCountI`, `cnReduceI`: the forms of section 13 for a callback with the parameters `(value, index)`, which get `i` as `Int` (CD-swift-36) |
| `CnRange` | `nonisolated public struct CnRange: Sendable, Sequence` with `init(start: Int, end: Int, closed: Bool)`, `reversed() -> CnRange`, `step(_ n: Int) -> CnRange` (traps `invalid argument` for `n <= 0`; the stride product is checked, `../language/prelude-and-std.md`, section 11) |
| tuples | `nonisolated public struct CnTuple2<A, B> { public var p0: A; public var p1: B; public init(_ p0: A, _ p1: B) }` to `CnTuple6`; conditional `Sendable`, `CnEq`, `CnCompare`, `CnShow` (`[a, b]`), `CnJson` (an array); never `CnKey` (`../language/prelude-and-std.md`, section 11; CD-swift-25) |

**Parts `eq`, `show`, `compare`.** (CD-swift-14)

| Item | Signature |
| --- | --- |
| `CnEq` | `nonisolated public protocol CnEq { func cnEq(_ other: Self) -> Bool }`; `extension CnEq where Self: Equatable { nonisolated public func cnEq(_ other: Self) -> Bool { self == other } }`; conformances: `Int`, `Bool`, `Double`, `Float`, `Unicode.Scalar`, the fixed types (by the default), `String` (`cnStrEq`), `Optional`, `Array`, `CnMap`, `CnSet` and the tuples (element by element with `cnEq`) |
| `CnShow` | `nonisolated public protocol CnShow { func cnShow(_ out: inout CnWriter); func cnShowInner(_ out: inout CnWriter) }`; `cnShowInner` defaults to `cnShow`; `String`, `Unicode.Scalar` and `Optional` override it (quotes, `null`), and so does the generated conformance of a type with an `Inner` item (section 6.1); conformances for the numbers, `Bool`, `String`, `Unicode.Scalar`, `Optional`, `Array` (`[a, b]`), `CnMap` (`Map { k: v }`), `CnSet` (`Set [a]`), the tuples, `CnResult`, `CnError` (STR7) |
| `CnCompare` | `nonisolated public protocol CnCompare { func cnCmp(_ other: Self) -> Int }`; conformances for `Int`, `Double` (`cnFloatCompare`), `String` (`cnStrCompare`), `Unicode.Scalar`, the fixed types, the tuples (part by part) |

**Part `map`.** (CD-swift-15)

| Item | Signature |
| --- | --- |
| `CnKey` | `nonisolated public protocol CnKey: CnEq { associatedtype CnHashKey: Hashable & Sendable; var cnHashKey: CnHashKey { get } }`; `extension CnKey where Self: Hashable & Sendable { nonisolated public var cnHashKey: Self { self } }`; conformances: `Int`, `Bool`, `Unicode.Scalar`, the fixed types, an enum without payload (generated), `String` (key `CnStr`) |
| `CnStr` | `nonisolated public struct CnStr: Hashable, Sendable` that holds a `String`; `==` is `cnStrEq` and `hash(into:)` hashes the UTF-8 bytes (`../language/numbers-and-text.md`, section 8.5) |
| `CnMap` | `nonisolated public struct CnMap<K: CnKey, V>`: an index `[K.CnHashKey: Int]` into an array of slots `[(key: K, value: V)?]` in insertion order, with holes after `delete` and a live count. API: `init()`, `init(entries: [CnTuple2<K, V>])`, `count: Int`, `get(_ k: K) -> V?`, `has(_ k: K) -> Bool`, `set(_ k: K, _ v: V)`, `delete(_ k: K) -> Bool`, `clear()`, `keys() -> [K]`, `values() -> [V]`, `entries() -> [CnTuple2<K, V>]`, `cnSetWith(_ k: K, _ f: (V?) -> V)` (one hash lookup with `index[k, default: -1]`), `cnModify(_ k: K, _ f: (inout V) -> Void)` (traps `null value` when absent); as an item of its own, written only when a printed form names it, `extension CnMap { nonisolated public subscript(cnPlace k: K) -> V }`, whose `get` and `_modify` trap `null value` for an absent key when the access starts (TYP5; section 7.6; CD-swift-40); `Sequence` of `(key: K, value: V)`; conditional `Sendable`, `CnEq`, `CnShow`, `CnJson` (a JSON object for `string` keys). `delete` compacts the slots when more than half are holes |
| `CnSet` | `nonisolated public struct CnSet<T: CnKey>` over `CnMap<T, CnVoid>`: `init()`, `init(values: [T])`, `count`, `has`, `add`, `delete`, `clear`, `values() -> [T]`, `Sequence` of `T` |

**Part `json`.** (CD-swift-21)

| Item | Signature |
| --- | --- |
| `CnJsonError` | `nonisolated public struct CnJsonError: Sendable { public var message: String; public var path: String }` (`json.JsonError`), with `CnEq`, `CnCompare`, `CnShow` and `CnJson` |
| `CnJsonWriter` | `nonisolated public final class CnJsonWriter`: `beginObject()`, `endObject()`, `beginArray()`, `endArray()`, `key(_: String)`, `writeNull()`, `writeBool(_: Bool)`, `writeWhole(_: Int)`, `writeWholeText(_: Int64)` and `writeWholeText(_: UInt64)` (the string of decimal digits of STD3), `writeFloat(_: Double)` (`null` for a value that is not finite), `writeString(_: String)`, `writeBytes(_: [UInt8])` (Base64 of RFC 4648, section 4, with padding), `finish() -> String` |
| `CnJsonReader` | `nonisolated public final class CnJsonReader`, which keeps the UTF-8 bytes of the text and 8 bytes for each value of it (its first byte, and the value after its parts or the byte after its end); a text of more than 2147483647 bytes is a resource limit: `init(_ text: String)`, `readNull() -> Bool`, `readBool() -> Bool`, `readWhole(_ lo: Int, _ hi: Int) -> Int`, `readI64() -> Int64` and `readU64() -> UInt64` (the string form or the number form of rule 2 of STD3), `readFloat() -> Double`, `readString() -> String`, `readBytes() -> [UInt8]` (the strict rules of `../language/prelude-and-std.md`, section 17, CD-prelude-28; else `invalid Base64`), `readObject() -> Bool`, `nextKey() -> String?`, `nextMapKey() -> String?`, `readArray() -> Bool`, `nextElem() -> Bool`, `skip()`, `findKind() -> String?`, `fail(_ message: String)`, `failMember(_ name: String, _ message: String)`, `takeError() -> CnJsonError?`, `putError(_: CnJsonError)`, `absent(_ name: String) -> CnJsonReader`, `finish<T>(_ v: T) -> CnResult<T, CnJsonError>`; the messages and paths of `../language/prelude-and-std.md`, section 17 |
| `CnJson` | `nonisolated public protocol CnJson { func cnJsonW(_ w: CnJsonWriter); static func cnJsonR(_ r: CnJsonReader) -> Self; var cnIsNull: Bool { get } }`, `cnIsNull` `false` by default (R4-002); conformances: `Bool`, `Int`, `Double`, the fixed types (`Int64` and `UInt64` by `writeWholeText`, `readI64` and `readU64`), `String`, `Unicode.Scalar`, `Optional` (`cnIsNull` is `self == nil`), `Array`, `CnMap` with `string` keys, `CnSet`, the tuples, `CnVoid`, `CnError`, `CnResult`, `CnHeaders` (an object: one key for each name, as stored, in insertion order; each value a string), `CnJsonValue`, `CnJsonError`, `CnHttpRequest`, `CnHttpResponse`, `CnHttpErrorKind`, `CnHttpError`, `CnFetchOptions` and `CnServeOptions` (L11) |
| helpers | `cnJsonQuote(_ w: inout CnWriter, _ s: String)`; `cnJsonRangeName(_ lo: Int, _ hi: Int) -> String`; `cnJsonUnknown(_ kind: String) -> String`; `cnJsonEncode<T: CnJson>(_ x: T) -> String`; `cnJsonDecode<T: CnJson>(_ text: String, _ type: T.Type) -> CnResult<T, CnJsonError>` |
| `CnJsonValue` | `nonisolated public indirect enum CnJsonValue: Sendable { case null; case bool(Bool); case number(Double); case string(String); case array([CnJsonValue]); case object(CnMap<String, CnJsonValue>) }` with its own codec (`../language/prelude-and-std.md`, section 17) |

`WriteWholeText` and `ReadWholeText` of `../toolchain/ir.md`, section 7.4, print `w.writeWholeText(x)`, and `r.readI64()` when `unsigned` is false or `r.readU64()` when it is true. `RtOp::Builtin(JsonWrite)` and `RtOp::Builtin(JsonRead)` print `w.writeBytes(x)` and `r.readBytes()` for `Bytes`. For every other type of `../toolchain/ir.md`, section 8.1, rule 4 they print `x.cnJsonW(w)` and `<T>.cnJsonR(r)`, with the runtime type for `<T>` (`CnError.cnJsonR(r)`, `CnHeaders.cnJsonR(r)`, `CnResult<Int, String>.cnJsonR(r)`) (`../toolchain/ir.md`, section 8.3.4). `RtOp::Builtin` of the other kinds prints the protocol call of section 5.6, and copy is the value itself. A `CnResult` whose type arguments hold `Bytes` at a generic place keeps private JSON items in the file that uses it (`../toolchain/ir.md`, sections 8.1, rule 4, and 8.4, rule 5).

**Parts `cell`, `task`, `test`, `std`.**

| Item | Signature |
| --- | --- |
| `CnCell` | `nonisolated public struct CnCell<T> { public var state: UInt8 = 0; public var value: T? = nil; public init() }` (section 5.7) |
| task | `CnTask<T>`, `cnLive`, `cnSpawn`, `cnAwait`, `cnAll`, `cnWaitAll`, `cnSleep` (section 10.2) |
| test | `CnTestCase`, `cnTestFailure`, `cnFailTest`, `cnTestRun` (section 12.3); `public func cnAssert(_ c: Bool)`; `public func cnAssertEqual<T: CnEq & CnShow>(_ a: T, _ e: T)` (trap `assertion failed`) |
| time | `public func cnNow() -> Int` (ms since 1970 from `clock_gettime(CLOCK_REALTIME)`); `public func cnMonotonic() -> Double` (ms from `CLOCK_MONOTONIC`) |
| env | `public func cnEnvGet(_ name: String) -> String?` (`nil` for an empty name, a name with `=` or U+0000, and a variable that is not set; else `getenv` with `String(cString:)`, which puts U+FFFD in place of each invalid sequence; STD4; `../language/prelude-and-std.md`, section 18.2). The runtime does not use `String(validatingCString:)`, which gives `nil` for such a value. The test of the name comes first and is needed: with the variable `A` set to `B=x`, `getenv("A=B")` gives `x` (Swift 6.4.2, glibc) |
| http | `CnHeaders` (case-insensitive names, insertion order), and the members of `../language/prelude-and-std.md`, section 19. `CnHttpRequest`, `CnHttpResponse` and `CnFetchOptions`: `CnEq` and `CnJson`. `CnHttpErrorKind`: `Hashable`, `CnKey` (part `map`), `CnEq`, `CnCompare`, `CnShow`, `CnJson`. `CnHttpError`: `CnEq`, `CnCompare`, `CnShow`, `CnJson`. `CnServeOptions`: `CnEq`, `CnShow`, `CnJson`. Copy is the native value copy; `CnHttpErrorKind` gets `CnEq` from `Equatable`. |

`FailMember`, `NextMapKey` and `Unknown` of `../toolchain/ir.md`, section 7.4 print `r.failMember(name, m)`, `r.nextMapKey()` and `cnJsonUnknown(t)`. `cnJsonUnknown(_ t: Int) -> String` writes `unknown variant ` followed by the digits. The `CnMap` conformance for string keys, `CnHeaders` and `CnJsonValue` read keys with `nextMapKey()`. The reader checks surrogate halves only on strings the typed walk reads; `readChar()` follows `readString()` for that check.

### 12.3 The part `test`

The exact text of the test runner. It runs the protocol of `../language/execution.md`, section 8.4; the trap function writes the `FAILED` line of a trap (section 11.2).

```swift
// ---- part test ----
nonisolated public struct CnTestCase {
    public let file: String
    public let name: String
    public let line: Int
    public let run: @MainActor () async -> Void

    public init(file: String, name: String, line: Int, run: @escaping @MainActor () async -> Void) {
        self.file = file
        self.name = name
        self.line = line
        self.run = run
    }
}

nonisolated(unsafe) var cnTestFailure: String? = nil

nonisolated public func cnFailTest(_ message: String, _ line: Int) {
    if cnTestFailure == nil {
        var w = CnWriter()
        w.write("FAILED ")
        w.write(cnTestName)
        w.write(": ")
        cnWriteProtocolText(&w, message)
        w.write(" at ")
        w.write(cnTestFile)
        w.write(":")
        w.write(line)
        cnTestFailure = w.finish()
    }
}

@MainActor public func cnTestRun(_ args: [String], _ tests: [CnTestCase]) async -> Int32 {
    cnStart(args)
    cnTesting = true
    var first: Int = 0
    if cnArgs.count > 0 {
        let name: String = cnArgs[0]
        var found: Int = -1
        for (i, t) in tests.enumerated() where found < 0 && cnStrEq(t.name, name) {
            found = i
        }
        if found < 0 {
            var w = CnWriter()
            w.write("canoa: unknown test ")
            w.write(name)
            w.writeByte(10)
            cnWriteFd(2, w)
            return 2
        }
        first = found
    }
    cnArgs = []
    for t in tests[first...] {
        cnTestName = t.name
        cnTestFile = t.file
        cnTestLine = t.line
        cnTestFailure = nil
        await t.run()
        await cnWaitAll()
        let line: String = cnTestFailure ?? ("ok " + t.name)
        cnPrint { (cn_o: inout CnWriter) in cn_o.write(line) }
    }
    return cnEnd(0)
}
```

## 13. The intrinsic table

Each row is one key of `@intrinsic` (`../language/prelude-and-std.md`), in the order of the prelude and the std modules. The text uses `xs` for an array, `s` for a string, `m` for a map or a set, `b` for `Bytes`, `w` for a `TextWriter`, `r` for a `Result` or a `Range`, `f` for a function argument and `e'` for the printed form of `e`.

- **Function arguments.** `f'` is the printed callback: a closure literal with written types (`{ (x: Item) -> Bool in x.id > 0 }`) or a function name. A callback with the parameters `(value, index)` uses the runtime form of the same row with the suffix `I` (`cnFilterI(xs', f')`, section 12.2). (CD-swift-36)
- **Mutating rows.** A row that changes the receiver (`push`, `pop`, `sort`, `set`, `add`, ...) works on the place `xs'` in place: `cnPush(&items[0].tags, "x")`, `xs'.popLast()`.
- **Numbers and text.** The rows of `int`, `float`, the fixed types, `Math`, `char`, `string` and `Bytes` are the Swift columns of `../language/numbers-and-text.md` (sections 6, 7, 8 to 10 and 12), with the changes of section 8.2.

| # | Key | Swift text |
| --- | --- | --- |
| 1 | `core.print` | `cnPrint { (cn_o: inout CnWriter) in <parts> }` (section 7.7) |
| 2 | `core.assert` | `cnAssert(c')`; directly in a `test` block, `FailTest` (section 5.11) |
| 3 | `core.assertEqual` | `cnAssertEqual(a', e')`; directly in a `test` block, `FailTest` (section 5.11) |
| 4 | `core.trap` | `cnTrap(m')` |
| 5 | `core.compare` | by the type: the `compare` rows of `../language/numbers-and-text.md`, sections 6.1 to 6.4, 8.4 and 8.5 (`cnFloatCompare(a', b')`, `cnStrCompare(a', b')`); `cn_cmp_T(a', b')` for a named type; `a'.cnCmp(b')` for a tuple or a type parameter |
| 6 | `type.Error` | `CnError` |
| 7 | `error.construct` | `CnError(m')` |
| 8 | `error.name` | `e'.name` |
| 9 | `error.message` | `e'.message` |
| 10 | `result.map` | `r'.map(f')` |
| 11 | `result.mapErr` | `r'.mapErr(f')` |
| 12 | `result.ok` | `r'.ok()` |
| 13 | `result.err` | `r'.err()` |
| 14 | `type.Task` | `CnTask<T>` |
| 15 | `task.all` | `await cnAll(ts')` |
| 16 | `type.TextWriter` | `CnWriter` |
| 17 | `textwriter.construct` | `CnWriter()` |
| 18 | `textwriter.write` | the part of `x` into `w` (section 7.7): `w.write(x')` for a `string` |
| 19 | `textwriter.toString` | `w.toString()`; with `consuming`, `(consume w).finish()` |
| 20 | `type.Bytes` | `[UInt8]` |
| 21 | `bytes.from` | `xs'` |
| 22 | `bytes.toArray` | `b'` |
| 23 | `bytes.length` | `b'.count` |
| 24 | `bytes.slice` | `cnBytesSlice(b', a', e')` |
| 25 | `type.Range` | `CnRange` |
| 26 | `range.reversed` | `r'.reversed()` |
| 27 | `range.step` | `r'.step(n')` |
| 28 | `int.construct` | `Int(x')` for `i8` to `u32`; `cnIntFromI64(x')`, `cnIntFromU64(x')` (`../language/numbers-and-text.md`, section 6.5) |
| 29 | `int.parse` | `cnParseInt(s')` |
| 30 | `int.MIN` | `-9007199254740991` |
| 31 | `int.MAX` | `9007199254740991` |
| 32 | `int.div` | `cnIntDiv(a', b')` |
| 33 | `float.construct` | `Double(x')` |
| 34 | `float.parse` | `cnParseFloat(s')` |
| 35 | `float.NaN` | `Double.nan` |
| 36 | `float.Infinity` | `Double.infinity` |
| 37 | `float.MAX` | `1.7976931348623157e+308` |
| 38 | `float.EPSILON` | `2.220446049250313e-16` |
| 39 | `float.isNaN` | `x'.isNaN` |
| 40 | `float.isFinite` | `x'.isFinite` |
| 41 | `float.toFixed` | `cnToFixed(x', d')`; in a hole `cnWriteFixed(&w, x', d')` |
| 42 | `i8.construct` | `cnFit(x', Int8.self)` with `fitTest` (traps `conversion out of range`); else `Int8(truncatingIfNeeded: x')` |
| 43 | `i8.wrap` | `Int8(truncatingIfNeeded: x')` |
| 44 | `i8.MIN` | `Int8(-128)` |
| 45 | `i8.MAX` | `Int8(127)` |
| 46 | `i8.div` | `cnWrapDiv(a', b')` |
| 47 | `i16.construct` | `cnFit(x', Int16.self)` with `fitTest` (traps `conversion out of range`); else `Int16(truncatingIfNeeded: x')` |
| 48 | `i16.wrap` | `Int16(truncatingIfNeeded: x')` |
| 49 | `i16.MIN` | `Int16(-32768)` |
| 50 | `i16.MAX` | `Int16(32767)` |
| 51 | `i16.div` | `cnWrapDiv(a', b')` |
| 52 | `i32.construct` | `cnFit(x', Int32.self)` with `fitTest` (traps `conversion out of range`); else `Int32(truncatingIfNeeded: x')` |
| 53 | `i32.wrap` | `Int32(truncatingIfNeeded: x')` |
| 54 | `i32.MIN` | `Int32(-2147483648)` |
| 55 | `i32.MAX` | `Int32(2147483647)` |
| 56 | `i32.div` | `cnWrapDiv(a', b')` |
| 57 | `i64.construct` | `cnFit(x', Int64.self)` with `fitTest` (traps `conversion out of range`); else `Int64(truncatingIfNeeded: x')` |
| 58 | `i64.wrap` | `Int64(truncatingIfNeeded: x')` |
| 59 | `i64.MIN` | `Int64(-9223372036854775808)` |
| 60 | `i64.MAX` | `Int64(9223372036854775807)` |
| 61 | `i64.div` | `cnWrapDiv(a', b')` |
| 62 | `u8.construct` | `cnFit(x', UInt8.self)` with `fitTest` (traps `conversion out of range`); else `UInt8(truncatingIfNeeded: x')` |
| 63 | `u8.wrap` | `UInt8(truncatingIfNeeded: x')` |
| 64 | `u8.MIN` | `UInt8(0)` |
| 65 | `u8.MAX` | `UInt8(255)` |
| 66 | `u8.div` | `cnWrapDiv(a', b')` |
| 67 | `u16.construct` | `cnFit(x', UInt16.self)` with `fitTest` (traps `conversion out of range`); else `UInt16(truncatingIfNeeded: x')` |
| 68 | `u16.wrap` | `UInt16(truncatingIfNeeded: x')` |
| 69 | `u16.MIN` | `UInt16(0)` |
| 70 | `u16.MAX` | `UInt16(65535)` |
| 71 | `u16.div` | `cnWrapDiv(a', b')` |
| 72 | `u32.construct` | `cnFit(x', UInt32.self)` with `fitTest` (traps `conversion out of range`); else `UInt32(truncatingIfNeeded: x')` |
| 73 | `u32.wrap` | `UInt32(truncatingIfNeeded: x')` |
| 74 | `u32.MIN` | `UInt32(0)` |
| 75 | `u32.MAX` | `UInt32(4294967295)` |
| 76 | `u32.div` | `cnWrapDiv(a', b')` |
| 77 | `u64.construct` | `cnFit(x', UInt64.self)` with `fitTest` (traps `conversion out of range`); else `UInt64(truncatingIfNeeded: x')` |
| 78 | `u64.wrap` | `UInt64(truncatingIfNeeded: x')` |
| 79 | `u64.MIN` | `UInt64(0)` |
| 80 | `u64.MAX` | `UInt64(18446744073709551615)` |
| 81 | `u64.div` | `cnWrapDiv(a', b')` |
| 82 | `f32.construct` | `Float(x')` from `float`; `Float(Double(x'))` from a whole number (`../language/numbers-and-text.md`, section 6.5) |
| 83 | `math.E` | `2.718281828459045` |
| 84 | `math.LN10` | `2.302585092994046` |
| 85 | `math.LN2` | `0.6931471805599453` |
| 86 | `math.LOG10E` | `0.4342944819032518` |
| 87 | `math.LOG2E` | `1.4426950408889634` |
| 88 | `math.PI` | `3.141592653589793` |
| 89 | `math.SQRT1_2` | `0.7071067811865476` |
| 90 | `math.SQRT2` | `1.4142135623730951` |
| 91 | `math.abs` | `Swift.abs(a')` for `int`, `float` and `f32`; `cnWrapAbs(a')` for a signed fixed type; `a'` for an unsigned type (section 8.2) |
| 92 | `math.sign` | `a'.signum()` for `int` and a signed fixed type; `Swift.min(a', 1)` unsigned; `cnFloatSign(x')`; `Float(cnFloatSign(Double(x')))` for `f32` |
| 93 | `math.min` | `Swift.min(a', b')` for `int` and the whole-number types; `cnFloatMin(a', b')`; `Float(cnFloatMin(Double(a'), Double(b')))` for `f32` |
| 94 | `math.max` | `Swift.max(a', b')` for `int` and the whole-number types; `cnFloatMax(a', b')`; `Float(cnFloatMax(Double(a'), Double(b')))` for `f32` |
| 95 | `math.floor` | `cnIntFromFloat(x'.rounded(.down))` |
| 96 | `math.ceil` | `cnIntFromFloat(x'.rounded(.up))` |
| 97 | `math.trunc` | `cnIntFromFloat(x'.rounded(.towardZero))` |
| 98 | `math.round` | `cnIntFromFloat(cnRoundHalfUp(x'))` |
| 99 | `math.sqrt` | `x'.squareRoot()` |
| 100 | `math.sin` | `cnSin(x')` |
| 101 | `math.cos` | `cnCos(x')` |
| 102 | `math.tan` | `cnTan(x')` |
| 103 | `math.asin` | `cnAsin(x')` |
| 104 | `math.acos` | `cnAcos(x')` |
| 105 | `math.atan` | `cnAtan(x')` |
| 106 | `math.atan2` | `cnAtan2(y', x')` |
| 107 | `math.exp` | `cnExp(x')` |
| 108 | `math.log` | `cnLog(x')` |
| 109 | `math.log2` | `cnLog2(x')` |
| 110 | `math.log10` | `cnLog10(x')` |
| 111 | `math.cbrt` | `cnCbrt(x')` |
| 112 | `math.hypot` | `cnHypot(a', b')` |
| 113 | `char.construct` | `cnCharFrom(n')` |
| 114 | `char.code` | `Int(c'.value)` |
| 115 | `string.construct` | `String(Character(c'))` for a `char`; else the text of the value (STR7): `String(n')` for a whole number, `cnFloatText(x')`, `(b' ? "true" : "false")`, `cn_show_T(x')` for a named type, `cn_show_<n>(x')` for a structural type (section 6.1), `cnShowText(x')` for a type parameter |
| 116 | `string.fromUtf8` | `cnUtf8Decode(b')` |
| 117 | `string.isEmpty` | `s'.isEmpty` |
| 118 | `string.count` | `s'.unicodeScalars.count` |
| 119 | `string.chars` | `Array(s'.unicodeScalars)` |
| 120 | `string.bytes` | `Array(s'.utf8)` |
| 121 | `string.at` | `cnStrAt(s', i')` |
| 122 | `string.slice` | `String(cnStrSlice(s', a'))`, `String(cnStrSlice(s', a', b'))`; in append position the call alone, `cn_w1.write(cnStrSlice(s', a'))` (the runtime returns a `Substring`; CD-numtext-34). This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 123 | `string.indexOf` | `cnStrIndexOf(s', t')` |
| 124 | `string.lastIndexOf` | `cnStrLastIndexOf(s', t')` |
| 125 | `string.includes` | `cnStrIncludes(s', t')` |
| 126 | `string.startsWith` | `cnStrStartsWith(s', t')` |
| 127 | `string.endsWith` | `cnStrEndsWith(s', t')` |
| 128 | `string.split` | the range form of section 7.8 when the list meets its conditions; else `cnStrSplit(s', t')` |
| 129 | `string.lines` | `cnStrLines(s')` |
| 130 | `string.trim` | `String(cnStrTrim(s'))`; in append position the call alone (as row 122) |
| 131 | `string.trimStart` | `String(cnStrTrimStart(s'))`; in append position the call alone. This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 132 | `string.trimEnd` | `String(cnStrTrimEnd(s'))`; in append position the call alone. This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 133 | `string.replaceAll` | `cnStrReplaceAll(s', t', r')` |
| 134 | `string.toUpperCase` | `s'.uppercased()` |
| 135 | `string.toLowerCase` | `cnStrLower(s')` |
| 136 | `string.padStart` | `cnStrPadStart(s', n', f')` |
| 137 | `string.padEnd` | `cnStrPadEnd(s', n', f')` |
| 138 | `string.repeat` | `cnStrRepeat(s', n')` |
| 139 | `string.before` | `cnStrBefore(s', t').map(String.init)` (the runtime returns a `Substring?`; CD-numtext-34). This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 140 | `string.after` | `cnStrAfter(s', t').map(String.init)`. This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 141 | `string.beforeLast` | `cnStrBeforeLast(s', t').map(String.init)`. This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 142 | `string.afterLast` | `cnStrAfterLast(s', t').map(String.init)`. This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 143 | `string.stripPrefix` | `cnStrStripPrefix(s', t').map(String.init)`. This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 144 | `string.stripSuffix` | `cnStrStripSuffix(s', t').map(String.init)`. This conversion builds the new value of a result that is not `@view`. It is not a copy of VAL9 (STD2). |
| 145 | `string.splitOnce` | `cnStrSplitOnce(s', t')` |
| 146 | `array.filled` | `cnFilled(n', x')` |
| 147 | `array.length` | `xs'.count` |
| 148 | `array.at` | `cnAt(xs', i')`; an optional element type `cnFlat(cnAt(xs', i'))` (section 4.2) |
| 149 | `array.first` | `xs'.first`; an optional element type `cnFlat(xs'.first)` |
| 150 | `array.last` | `xs'.last`; an optional element type `cnFlat(xs'.last)` |
| 151 | `array.push` | `cnPush(&xs', v')`; more values `cnPushAll(&xs', [a', b'])`; a spread `cnPushAll(&xs', ys')` |
| 152 | `array.pop` | `xs'.popLast()`; an optional element type `cnFlat(xs'.popLast())` (section 4.2) |
| 153 | `array.shift` | `cnShift(&xs')`; an optional element type `cnFlat(cnShift(&xs'))` |
| 154 | `array.unshift` | `cnUnshift(&xs', [v'])` |
| 155 | `array.splice` | `cnSplice(&xs', start', count', [a', b'])` |
| 156 | `array.clear` | `xs'.removeAll()` |
| 157 | `array.swap` | `cnSwap(&xs', i', j')` |
| 158 | `array.slice` | `cnSlice(xs', a', b')` |
| 159 | `array.concat` | `cnSpread([xs', ys'])` |
| 160 | `array.find` | `xs'.first(where: f')`; an optional element type `cnFlat(xs'.first(where: f'))` |
| 161 | `array.findIndex` | `xs'.firstIndex(where: f')` |
| 162 | `array.findLast` | `xs'.last(where: f')`; an optional element type `cnFlat(xs'.last(where: f'))` |
| 163 | `array.findLastIndex` | `xs'.lastIndex(where: f')` |
| 164 | `array.filter` | `xs'.filter(f')` |
| 165 | `array.map` | `xs'.map(f')`; `consuming` with the same element type: the loop in place of section 9.1 |
| 166 | `array.flatMap` | `xs'.flatMap(f')` |
| 167 | `array.forEach` | `xs'.forEach(f')` |
| 168 | `array.some` | `xs'.contains(where: f')` |
| 169 | `array.every` | `xs'.allSatisfy(f')` |
| 170 | `array.count` | `cnCount(xs', f')` |
| 171 | `array.reduce` | `xs'.reduce(init', f')` |
| 172 | `array.entries` | `cnEntries(xs')`; as the source of a loop, `xs'.enumerated()` (section 7.3) |
| 173 | `array.reverse` | `xs'.reverse()` |
| 174 | `array.toReversed` | `Array(xs'.reversed())` |
| 175 | `array.sort.cmp` | `cnSortCmp(&xs', f')` |
| 176 | `array.sortBy` | `cnSortBy(&xs', f')` |
| 177 | `array.toSorted.cmp` | `cnSortedCmp(xs', f')` |
| 178 | `array.includes` | `cnIncludes(xs', v')` |
| 179 | `array.indexOf` | `cnIndexOf(xs', v')` |
| 180 | `array.lastIndexOf` | `cnLastIndexOf(xs', v')` |
| 181 | `array.join` | `xs'.joined(separator: sep')` for `string[]`; else `cnJoin(xs', sep')` (`../language/numbers-and-text.md`, section 10.13) |
| 182 | `array.sort` | `cnSort(&xs')` |
| 183 | `array.toSorted` | `cnSorted(xs')` |
| 184 | `array.min` | `cnMin(xs')` |
| 185 | `array.max` | `cnMax(xs')` |
| 186 | `type.Map` | `CnMap<K, V>` |
| 187 | `map.construct` | `CnMap()` (the binding has the written type `CnMap<K, V>`) |
| 188 | `map.construct.entries` | `CnMap(entries: es')` |
| 189 | `map.size` | `m'.count` |
| 190 | `map.get` | `m'.get(k')`; an optional value type `cnFlat(m'.get(k'))`; as a place, section 7.5 |
| 191 | `map.set` | `m'.set(k', v')`; the one-lookup update `m'.cnSetWith(k') { ... }` (section 7.6) |
| 192 | `map.has` | `m'.has(k')` |
| 193 | `map.delete` | `m'.delete(k')` |
| 194 | `map.clear` | `m'.clear()` |
| 195 | `map.keys` | `m'.keys()` |
| 196 | `map.values` | `m'.values()` |
| 197 | `map.entries` | `m'.entries()`; as the source of a loop, `m'` (section 7.3) |
| 198 | `map.forEach` | `for (cn_k, cn_v) in m' { f'(cn_v, cn_k) }` |
| 199 | `type.Set` | `CnSet<T>` |
| 200 | `set.construct` | `CnSet()` (the binding has the written type `CnSet<T>`) |
| 201 | `set.construct.values` | `CnSet(values: xs')` |
| 202 | `set.size` | `s'.count` |
| 203 | `set.has` | `s'.has(v')` |
| 204 | `set.add` | `s'.add(v')` |
| 205 | `set.delete` | `s'.delete(v')` |
| 206 | `set.clear` | `s'.clear()` |
| 207 | `set.values` | `s'.values()` |
| 208 | `set.forEach` | `for cn_v in s' { f'(cn_v) }` |
| 209 | `json.encode` | `cnJsonEncode(x')` |
| 210 | `json.decode` | `cnJsonDecode(text', T.self)` |
| 211 | `json.Value` | `CnJsonValue` |
| 212 | `time.now` | `cnNow()` |
| 213 | `time.monotonic` | `cnMonotonic()` |
| 214 | `time.sleep` | `await cnSleep(ms')` |
| 215 | `env.get` | `cnEnvGet(name')` |
| 216 | `process.exit` | `cnExit(code')` |
| 217 | `process.args` | `cnArgs` |
| 218 | `html.escape` | `cnHtmlEscape(text')`; in append position (section 7.7) `cnHtmlEscapeInto(&w, text')`, where `w` is the writer of that position (`cn_w1`, `cn_o`, `cn_out` or a builder) |
| 219 | `http.Headers` | `CnHeaders` |
| 220 | `http.headers.construct` | `CnHeaders(entries')` |
| 221 | `http.headers.get` | `h'.get(name')` |
| 222 | `http.headers.set` | `h'.set(name', value')` |
| 223 | `http.headers.entries` | `h'.entries()` |
| 224 | `http.request.text` | `req'.text()` |
| 225 | `http.request.json` | `req'.json(T.self)` |
| 226 | `http.response.text` | `CnHttpResponse.text(status', text')` |
| 227 | `http.response.html` | `CnHttpResponse.html(status', text')` |
| 228 | `http.response.json` | `CnHttpResponse.json(status', value')` |
| 229 | `http.response.text.read` | `resp'.text()` |
| 230 | `http.response.json.read` | `resp'.json(T.self)` |
| 231 | `http.fetch` | none: `fetch` is TypeScript only in 0.1 (STD4) [next] |
| 232 | `http.serve` | none: `serve` is Rust only in 0.1 (STD4; section 10.5) [next] |

## 14. Costs

The lab numbers come from the decisions. The numbers marked "here" were measured for this chapter with the runtime of section 15.4, Swift 6.4.2 on Linux x86_64, `-O -wmo`, in four runs (`spec-build/swift/bench/`); a range gives the lowest and the highest run.

| Item | Cost | Source |
| --- | --- | --- |
| run-time exclusivity check on module state | 14.25 ns for each access, against 0.84 ns with `@exclusivity(unchecked)`; the check stays on | TGT4, C-18 |
| a template into a byte writer | interpolation is 11 times slower, a writer over `[UInt8]` 2.2 times | TGT4 lab |
| a template of five parts (two `Int`, three literals) | 40 to 42 ns with `CnWriter`; 93 to 99 ns with `x += "#\(i): \(n);"` (about 2.3 times); 193 to 196 ns when the writer storage keeps the exclusivity check | here |
| a template value with `string` and `int` holes, as a new string (the benchmarks `reducer-in-place` at size 3,000,000 and `map-cache` at n = 3,000,000) | interpolation 0.043 s and 0.65 s, against 0.049 s and 0.79 s with `CnWriter`; so section 7.7 writes interpolation | C22, 2026-12-21 |
| `cnStrEq` on two short strings, most of them different | 3.5 to 3.8 ns, against 2.2 to 2.3 ns for the native `==` (the native test runs first, `../language/numbers-and-text.md`, section 8.5); 13 ns when the bytes are compared first | here |
| `cnStrEq` on the equal keys of `map-cache` (n = 10,000,000) | the program takes 2.37 s; 2.1 s with the first test of the 16 bytes of representation; 1.96 s with the native `==` alone, which is not exact | C22, 2026-12-21 |
| one update `m.cnSetWith(k) { ... }` with a 4 to 6 byte `string` key | 47 to 48 ns, against 31 to 36 ns for `Dictionary` with `d[k, default: 0] += 1` (about 1.5 times); 258 to 261 ns without whole-module optimization, because the generic `CnMap` is not specialized across files | here |
| a payload changed in place | 0.01 µs for one event, against 67 µs when the payload is copied (no hidden case); 0.05 µs against 245 µs for "replaced as a whole" | TYP3; ownership lab, sections 5.4, P2.2 and P2.4 |
| `cnIntAdd`, `cnIndex` | two compares and a branch each; the interval proof removes them (`In32`, `In53`, `Index`) | `../language/numbers-and-text.md`, section 3.4 |
| `print` | one append to the buffer for each line; one `write` for each 64 KiB, or for each line at a terminal | section 11.3 |
| the text of a `float` | one `description` and its layout | section 8.3 |
| `split` (row 128) | `text-scan` at n = 2,000: 11.0 times the hand-written Swift with the `[String]` of `cnStrSplit` before `cnSplitParts` (median of three runs on a host that is not qualified). At n = 1,000 the program takes 0.89 s with that `[String]`, 0.71 s with the `[String]` of `cnSplitParts`, and 1.05 s with parts as `Substring` views (alternative (a) of conflict C19, 13.0 times at n = 2,000): a `Substring` part checks that its bounds are on scalar boundaries and holds a counted reference to the text, while a part of up to 15 bytes is a small `String` with neither; so Swift keeps the `[String]` where a part is stored, and reads the other parts as byte ranges (section 7.8), which count no reference | C19, 2026-12-21 |

Whole-module optimization matters for the runtime: SwiftPM release builds use it (`-c release`), and a build with plain `swiftc` should pass `-wmo`. The output stays correct without it.

## 15. The shared sample

### 15.1 The Canoa text

`src/shapes.cn`:

```canoa
export enum Shape {
  Circle(radius: float),
  Rect(width: float, height: float),
  Empty,
}

export type Item = {
  id: int,
  name: string,
  shape: Shape,
  tags: string[],
  note?: string,
}

impl Shape {
  fn area(self): float {
    return match (self) {
      .Circle(r) => Math.PI * r * r,
      .Rect(w, h) => w * h,
      .Empty => 0.0,
    }
  }
}

fn largest<T>(items: T[], size: (item: T) => float): T? {
  let best: T? = null
  let bestSize = -1.0
  for (const item of items) {
    const s = size(item)
    if (s > bestSize) {
      best = item
      bestSize = s
    }
  }
  return best
}

fn rename(&item: Item, name: string) {
  item.name = name
  item.tags.push("renamed")
}

fn describe(item: Item): string {
  const note = item.note ?? "no note"
  return `#${item.id} ${item.name}: ${item.shape.area()} (${note})`
}

fn check(item: Item): Result<Item, Error> {
  if (item.id < 0) {
    return .Err(Error("negative id"))
  }
  return .Ok(item)
}

fn firstValid(items: Item[]): Result<string, Error> {
  const first = items.at(0) ?? return .Err(Error("empty"))
  const item = try check(first)
  return .Ok(describe(item))
}

export fn main() {
  let items: Item[] = [
    { id: 1, name: "disc", shape: .Circle(2.0), tags: [] },
    { id: 2, name: "card", shape: .Rect(3.0, 4.5), tags: ["flat"], note: "blue" },
  ]
  rename(&items[0], "wheel")

  let byTag = Map<string, int>()
  for (const item of items) {
    for (const tag of item.tags) {
      byTag.set(tag, (byTag.get(tag) ?? 0) + 1)
    }
  }

  const big = largest(items, (item) => item.shape.area())
  if (big != null) {
    print(describe(big))
  }
  print(byTag)

  match (firstValid(items)) {
    .Ok(text) => print(text),
    .Err(error) => print(`error: ${error.message}`),
  }
  match (firstValid([])) {
    .Ok(text) => print(text),
    .Err(error) => print(`error: ${error.message}`),
  }
}
```

The four expected lines of standard output:

```text
#2 card: 13.5 (blue)
Map { "renamed": 1, "flat": 1 }
#1 wheel: 12.566370614359172 (no note)
error: empty
```

### 15.2 The printed module file

`shapes.cn.swift`, complete. The structural items are numbered as in the IR of every target (`../toolchain/ir.md`, section 8.2): 1 is the copy of `string[]` (native, not printed), 2 the equality of `string[]`, 3 the equality of `string?`, 4 the text of `string[]`, 5 to 7 the JSON items of `string[]` and `string?` (native: the runtime conformances), 8 the text of `Map<string, int>`.

```swift
// Generated by canoa from src/shapes.cn. Do not edit.

// src/shapes.cn:1
nonisolated enum Shape: Sendable {
    case circle(radius: Double)
    case rect(width: Double, height: Double)
    case empty
}

// src/shapes.cn:1
extension Shape {
    nonisolated var cnIs_Circle: Bool {
        if case .circle = self { return true }
        return false
    }
    nonisolated var cnIs_Rect: Bool {
        if case .rect = self { return true }
        return false
    }
    nonisolated var cnIs_Empty: Bool {
        if case .empty = self { return true }
        return false
    }
    nonisolated var cnGet_Circle_radius: Double {
        if case .circle(radius: let v) = self { return v }
        cnUnreachable()
    }
    nonisolated var cnGet_Rect_width: Double {
        if case .rect(width: let v, height: _) = self { return v }
        cnUnreachable()
    }
    nonisolated var cnGet_Rect_height: Double {
        if case .rect(width: _, height: let v) = self { return v }
        cnUnreachable()
    }
}

// src/shapes.cn:1
nonisolated func cn_cmp_Shape(_ a: Shape, _ b: Shape) -> Int {
    let i: Int = switch a {
    case .circle: 0
    case .rect: 1
    case .empty: 2
    }
    let j: Int = switch b {
    case .circle: 0
    case .rect: 1
    case .empty: 2
    }
    if i != j {
        return i < j ? -1 : 1
    }
    switch a {
    case .circle(radius: let x1):
        switch b {
        case .circle(radius: let y1):
            let c1: Int = cnFloatCompare(x1, y1)
            if c1 != 0 {
                return c1
            }
            return 0
        default:
            cnUnreachable()
        }
    case .rect(width: let x1, height: let x2):
        switch b {
        case .rect(width: let y1, height: let y2):
            let c1: Int = cnFloatCompare(x1, y1)
            if c1 != 0 {
                return c1
            }
            let c2: Int = cnFloatCompare(x2, y2)
            if c2 != 0 {
                return c2
            }
            return 0
        default:
            cnUnreachable()
        }
    case .empty:
        switch b {
        case .empty:
            return 0
        default:
            cnUnreachable()
        }
    }
}

// src/shapes.cn:1
nonisolated func cn_show_Shape(_ x: Shape) -> String {
    switch x {
    case .circle(radius: let a1):
        var cn_w1 = CnWriter(capacity: 24)
        cn_w1.write("Circle(")
        cnWriteFloat(&cn_w1, a1)
        cn_w1.write(")")
        return cn_w1.finish()
    case .rect(width: let a1, height: let a2):
        var cn_w2 = CnWriter(capacity: 40)
        cn_w2.write("Rect(")
        cnWriteFloat(&cn_w2, a1)
        cn_w2.write(", ")
        cnWriteFloat(&cn_w2, a2)
        cn_w2.write(")")
        return cn_w2.finish()
    case .empty:
        return "Empty"
    }
}

// src/shapes.cn:1
nonisolated func cn_show_Shape_into(_ cn_out: inout CnWriter, _ x: Shape) {
    switch x {
    case .circle(radius: let a1):
        cn_out.write("Circle(")
        cnWriteFloat(&cn_out, a1)
        cn_out.write(")")
        return
    case .rect(width: let a1, height: let a2):
        cn_out.write("Rect(")
        cnWriteFloat(&cn_out, a1)
        cn_out.write(", ")
        cnWriteFloat(&cn_out, a2)
        cn_out.write(")")
        return
    case .empty:
        cn_out.write("Empty")
        return
    }
}

// src/shapes.cn:1
extension Shape: Equatable {
    // src/shapes.cn:1
    nonisolated static func == (a: Shape, b: Shape) -> Bool {
        switch a {
        case .circle(radius: let x1):
            return b.cnIs_Circle && x1 == b.cnGet_Circle_radius
        case .rect(width: let x1, height: let x2):
            return b.cnIs_Rect && x1 == b.cnGet_Rect_width && x2 == b.cnGet_Rect_height
        case .empty:
            return b.cnIs_Empty
        }
    }
}

// src/shapes.cn:1
extension Shape: CnEq {}

// src/shapes.cn:1
extension Shape: CnCompare {
    // src/shapes.cn:1
    nonisolated func cnCmp(_ other: Shape) -> Int {
        return cn_cmp_Shape(self, other)
    }
}

// src/shapes.cn:1
extension Shape: CnShow {
    // src/shapes.cn:1
    nonisolated func cnShow(_ out: inout CnWriter) {
        cn_show_Shape_into(&out, self)
    }
}

// src/shapes.cn:1
extension Shape: CnJson {
    // src/shapes.cn:1
    nonisolated func cnJsonW(_ w: CnJsonWriter) {
        switch self {
        case .circle(radius: let a1):
            w.beginObject()
            w.key("kind")
            w.writeString("Circle")
            w.key("radius")
            w.writeFloat(a1)
            w.endObject()
        case .rect(width: let a1, height: let a2):
            w.beginObject()
            w.key("kind")
            w.writeString("Rect")
            w.key("width")
            w.writeFloat(a1)
            w.key("height")
            w.writeFloat(a2)
            w.endObject()
        case .empty:
            w.beginObject()
            w.key("kind")
            w.writeString("Empty")
            w.endObject()
        }
    }

    // src/shapes.cn:1
    nonisolated static func cnJsonR(_ r: CnJsonReader) -> Shape {
        let k: String? = r.findKind()
        if k == nil {
            return .circle(radius: 0.0)
        }
        cn_l1: do {
            if cnStrEq(k!, "Circle") {
                var v1: Double? = nil
                var e1: CnJsonError? = nil
                if !r.readObject() {
                    return .circle(radius: 0.0)
                }
                while true {
                    let k: String? = r.nextKey()
                    if k == nil {
                        break
                    }
                    cn_l2: do {
                        if cnStrEq(k!, "radius") {
                            v1 = r.readFloat()
                            e1 = r.takeError()
                            break cn_l2
                        }
                        r.skip()
                    }
                }
                if e1 != nil {
                    r.putError(e1!)
                    return .circle(radius: 0.0)
                }
                if v1 == nil {
                    r.failMember("radius", "missing field")
                    return .circle(radius: 0.0)
                }
                return .circle(radius: v1!)
            }
            if cnStrEq(k!, "Rect") {
                var v1: Double? = nil
                var e1: CnJsonError? = nil
                var v2: Double? = nil
                var e2: CnJsonError? = nil
                if !r.readObject() {
                    return .circle(radius: 0.0)
                }
                while true {
                    let k: String? = r.nextKey()
                    if k == nil {
                        break
                    }
                    cn_l3: do {
                        if cnStrEq(k!, "width") {
                            v1 = r.readFloat()
                            e1 = r.takeError()
                            break cn_l3
                        }
                        if cnStrEq(k!, "height") {
                            v2 = r.readFloat()
                            e2 = r.takeError()
                            break cn_l3
                        }
                        r.skip()
                    }
                }
                if e1 != nil {
                    r.putError(e1!)
                    return .circle(radius: 0.0)
                }
                if v1 == nil {
                    r.failMember("width", "missing field")
                    return .circle(radius: 0.0)
                }
                if e2 != nil {
                    r.putError(e2!)
                    return .circle(radius: 0.0)
                }
                if v2 == nil {
                    r.failMember("height", "missing field")
                    return .circle(radius: 0.0)
                }
                return .rect(width: v1!, height: v2!)
            }
            if cnStrEq(k!, "Empty") {
                if !r.readObject() {
                    return .circle(radius: 0.0)
                }
                while true {
                    let k: String? = r.nextKey()
                    if k == nil {
                        break
                    }
                    r.skip()
                }
                return .empty
            }
            r.failMember("kind", cnJsonUnknown(k!))
            r.skip()
            return .circle(radius: 0.0)
        }
    }
}

// src/shapes.cn:7
nonisolated struct Item: Sendable {
    var id: Int
    var name: String
    var shape: Shape
    var tags: [String]
    var note: String?
}

// src/shapes.cn:7
nonisolated func cn_show_Item(_ x: Item) -> String {
    var cn_w1 = CnWriter(capacity: 121)
    cn_w1.write("{ id: ")
    cn_w1.write(x.id)
    cn_w1.write(", name: ")
    cnWriteQuoted(&cn_w1, x.name)
    cn_w1.write(", shape: ")
    cn_show_Shape_into(&cn_w1, x.shape)
    cn_w1.write(", tags: ")
    cn_show_4_into(&cn_w1, x.tags)
    cn_w1.write(", note: ")
    if x.note == nil {
        cn_w1.write("null")
    } else {
        cnWriteQuoted(&cn_w1, x.note!)
    }
    cn_w1.write(" }")
    return cn_w1.finish()
}

// src/shapes.cn:7
nonisolated func cn_show_Item_into(_ cn_out: inout CnWriter, _ x: Item) {
    cn_out.write("{ id: ")
    cn_out.write(x.id)
    cn_out.write(", name: ")
    cnWriteQuoted(&cn_out, x.name)
    cn_out.write(", shape: ")
    cn_show_Shape_into(&cn_out, x.shape)
    cn_out.write(", tags: ")
    cn_show_4_into(&cn_out, x.tags)
    cn_out.write(", note: ")
    if x.note == nil {
        cn_out.write("null")
    } else {
        cnWriteQuoted(&cn_out, x.note!)
    }
    cn_out.write(" }")
    return
}

// src/shapes.cn:7
extension Item: Equatable {
    // src/shapes.cn:7
    nonisolated static func == (a: Item, b: Item) -> Bool {
        return a.id == b.id && cnStrEq(a.name, b.name) && a.shape == b.shape && cn_eq_2(a.tags, b.tags) && cn_eq_3(a.note, b.note)
    }
}

// src/shapes.cn:7
extension Item: CnEq {}

// src/shapes.cn:7
extension Item: CnShow {
    // src/shapes.cn:7
    nonisolated func cnShow(_ out: inout CnWriter) {
        cn_show_Item_into(&out, self)
    }
}

// src/shapes.cn:7
extension Item: CnJson {
    // src/shapes.cn:7
    nonisolated func cnJsonW(_ w: CnJsonWriter) {
        w.beginObject()
        w.key("id")
        w.writeWhole(self.id)
        w.key("name")
        w.writeString(self.name)
        w.key("shape")
        self.shape.cnJsonW(w)
        w.key("tags")
        self.tags.cnJsonW(w)
        if self.note != nil {
            w.key("note")
            w.writeString(self.note!)
        }
        w.endObject()
    }

    // src/shapes.cn:7
    nonisolated static func cnJsonR(_ r: CnJsonReader) -> Item {
        var v1: Int? = nil
        var e1: CnJsonError? = nil
        var v2: String? = nil
        var e2: CnJsonError? = nil
        var v3: Shape? = nil
        var e3: CnJsonError? = nil
        var v4: [String]? = nil
        var e4: CnJsonError? = nil
        var v5: String? = nil
        var e5: CnJsonError? = nil
        if !r.readObject() {
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        while true {
            let k: String? = r.nextKey()
            if k == nil {
                break
            }
            cn_l1: do {
                if cnStrEq(k!, "id") {
                    v1 = r.readWhole(-9007199254740991, 9007199254740991)
                    e1 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "name") {
                    v2 = r.readString()
                    e2 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "shape") {
                    v3 = Shape.cnJsonR(r)
                    e3 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "tags") {
                    v4 = [String].cnJsonR(r)
                    e4 = r.takeError()
                    break cn_l1
                }
                if cnStrEq(k!, "note") {
                    v5 = String?.cnJsonR(r)
                    e5 = r.takeError()
                    break cn_l1
                }
                r.skip()
            }
        }
        if e1 != nil {
            r.putError(e1!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v1 == nil {
            r.failMember("id", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e2 != nil {
            r.putError(e2!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v2 == nil {
            r.failMember("name", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e3 != nil {
            r.putError(e3!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v3 == nil {
            r.failMember("shape", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e4 != nil {
            r.putError(e4!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if v4 == nil {
            r.failMember("tags", "missing field")
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        if e5 != nil {
            r.putError(e5!)
            return Item(id: 0, name: "", shape: .circle(radius: 0.0), tags: [], note: nil)
        }
        return Item(id: v1!, name: v2!, shape: v3!, tags: v4!, note: v5)
    }
}

// src/shapes.cn:15
extension Shape {
    // src/shapes.cn:16
    nonisolated func area() -> Double {
        return switch self {
        case .circle(radius: let r): 3.141592653589793 * r * r
        case .rect(width: let w, height: let h): w * h
        case .empty: 0.0
        }
    }
}

// src/shapes.cn:25
nonisolated private func largest<T>(_ items: [T], _ size: (T) -> Double) -> T? {
    var best: T? = nil
    var bestSize: Double = -1.0
    for item in items {
        let s: Double = size(item)
        if s > bestSize {
            best = item
            bestSize = s
        }
    }
    return best
}

// src/shapes.cn:38
nonisolated private func rename(_ item: inout Item, _ name: consuming String) {
    item.name = name
    cnPush(&item.tags, "renamed")
}

// src/shapes.cn:43
nonisolated private func describe(_ item: Item) -> String {
    let note: String = item.note ?? "no note"
    var cn_w1 = CnWriter(capacity: 71)
    cn_w1.write("#")
    cn_w1.write(item.id)
    cn_w1.write(" ")
    cn_w1.write(item.name)
    cn_w1.write(": ")
    cnWriteFloat(&cn_w1, item.shape.area())
    cn_w1.write(" (")
    cn_w1.write(note)
    cn_w1.write(")")
    return cn_w1.finish()
}

// src/shapes.cn:43
nonisolated private func cn_describe_into(_ cn_out: inout CnWriter, _ item: Item) {
    let note: String = item.note ?? "no note"
    cn_out.write("#")
    cn_out.write(item.id)
    cn_out.write(" ")
    cn_out.write(item.name)
    cn_out.write(": ")
    cnWriteFloat(&cn_out, item.shape.area())
    cn_out.write(" (")
    cn_out.write(note)
    cn_out.write(")")
    return
}

// src/shapes.cn:48
nonisolated private func check(_ item: Item) -> CnResult<Item, CnError> {
    if item.id < 0 {
        return .err(CnError("negative id"))
    }
    return .ok(item)
}

// src/shapes.cn:55
nonisolated private func firstValid(_ items: [Item]) -> CnResult<String, CnError> {
    let cn_t1: Item? = cnAt(items, 0)
    if cn_t1 == nil {
        return .err(CnError("empty"))
    }
    let first: Item = cn_t1!
    let cn_t2: CnResult<Item, CnError> = check(first)
    if cn_t2.cnIs_Err {
        return .err(cn_t2.cnGet_Err_error)
    }
    let item: Item = cn_t2.cnGet_Ok_value
    return .ok(describe(item))
}

// src/shapes.cn:61
nonisolated func main() {
    var items: [Item] = [
        Item(id: 1, name: "disc", shape: .circle(radius: 2.0), tags: [], note: nil),
        Item(id: 2, name: "card", shape: .rect(width: 3.0, height: 4.5), tags: ["flat"], note: "blue"),
    ]
    rename(&items[0], "wheel")
    var byTag: CnMap<String, Int> = CnMap()
    for item in items {
        for tag in item.tags {
            byTag.cnSetWith(tag) { (cn_v: Int?) -> Int in cnIntAdd(cn_v ?? 0, 1) }
        }
    }
    let big: Item? = largest(items, { (item: Item) -> Double in item.shape.area() })
    if big != nil {
        cnPrint { (cn_o: inout CnWriter) in cn_describe_into(&cn_o, big!) }
    }
    cnPrint { (cn_o: inout CnWriter) in cn_show_8_into(&cn_o, byTag) }
    switch firstValid(items) {
    case .ok(let text):
        cnPrint { (cn_o: inout CnWriter) in cn_o.write(text) }
    case .err(let error):
        cnPrint { (cn_o: inout CnWriter) in
            cn_o.write("error: ")
            cn_o.write(error.message)
        }
    }
    switch firstValid([]) {
    case .ok(let text):
        cnPrint { (cn_o: inout CnWriter) in cn_o.write(text) }
    case .err(let error):
        cnPrint { (cn_o: inout CnWriter) in
            cn_o.write("error: ")
            cn_o.write(error.message)
        }
    }
}

// src/shapes.cn:61
@MainActor public func cnMain(_ args: [String]) async -> Int32 {
    cnStart(args)
    main()
    return cnEnd(0)
}

// src/shapes.cn:7
nonisolated private func cn_eq_2(_ a: [String], _ b: [String]) -> Bool {
    if a.count != b.count {
        return false
    }
    for i in Swift.stride(from: 0, to: a.count, by: 1) {
        if !cnStrEq(a[i], b[i]) {
            return false
        }
    }
    return true
}

// src/shapes.cn:7
nonisolated private func cn_eq_3(_ a: String?, _ b: String?) -> Bool {
    if a == nil {
        return b == nil
    }
    if b == nil {
        return false
    }
    return cnStrEq(a!, b!)
}

// src/shapes.cn:7
nonisolated private func cn_show_4(_ x: [String]) -> String {
    var s = CnWriter()
    s.write("[")
    for (i, e) in x.enumerated() {
        if i > 0 {
            s.write(", ")
        }
        cnWriteQuoted(&s, e)
    }
    s.write("]")
    return s.finish()
}

// src/shapes.cn:7
nonisolated private func cn_show_4_into(_ cn_out: inout CnWriter, _ x: [String]) {
    cn_out.write("[")
    for (i, e) in x.enumerated() {
        if i > 0 {
            cn_out.write(", ")
        }
        cnWriteQuoted(&cn_out, e)
    }
    cn_out.write("]")
    return
}

// src/shapes.cn:79
nonisolated private func cn_show_8(_ x: CnMap<String, Int>) -> String {
    var s = CnWriter()
    s.write("Map {")
    var n: Int = 0
    for (k, v) in x {
        s.write(n == 0 ? " " : ", ")
        n = (n &+ 1)
        cnWriteQuoted(&s, k)
        s.write(": ")
        s.write(v)
    }
    s.write(n == 0 ? "}" : " }")
    return s.finish()
}

// src/shapes.cn:79
nonisolated private func cn_show_8_into(_ cn_out: inout CnWriter, _ x: CnMap<String, Int>) {
    cn_out.write("Map {")
    var n: Int = 0
    for (k, v) in x {
        cn_out.write(n == 0 ? " " : ", ")
        n = (n &+ 1)
        cnWriteQuoted(&cn_out, k)
        cn_out.write(": ")
        cn_out.write(v)
    }
    cn_out.write(n == 0 ? "}" : " }")
    return
}
```

Notes:

1. `rename(&items[0], "wheel")`: the index 0 is proved for a literal array of two elements, so it has no test. The body of `rename` stores the whole parameter `name` on every path (`item.name = name`), so `name` is owned and prints `consuming` (VAL5; section 9.2).
2. `firstValid` shows the legalized `?? return` (row 2) and `try` (row 6).
3. `byTag.cnSetWith(tag) { ... }` is the one-lookup form of `byTag.set(tag, (byTag.get(tag) ?? 0) + 1)` (section 7.6).
4. `largest` is free: it calls only its own only-called parameter `size`, so `size` has the type `(T) -> Double` with no isolation word (section 4.4). Every function of the module is free; `cnMain` is `@MainActor`.
5. `big!` is the narrowed use of `big` after `big != nil` (section 7.5).
6. The `match` statements on `firstValid(...)` are native `switch` statements with `case .ok(let text)` and `case .err(let error)`.

### 15.3 The project files and the entry

`cn_rec.swift` (the sample has no inline record type):

```swift
// Generated by canoa from canoa.json. Do not edit.
```

The entry for the `swiftc -parse-as-library` build, `entry.swift`:

```swift
import Foundation

@main
struct Entry {
    static func main() async {
        exit(await cnMain(CommandLine.arguments))
    }
}
```

The form of the scratch host, `main.swift` in the module of the generated files (a `swiftc` build without `-parse-as-library`):

```swift
// Generated by canoa from canoa.json. Do not edit.
import Foundation
exit(await cnMain(CommandLine.arguments))
```

### 15.4 The runtime items of the sample

The runtime written for the sample holds the whole part `core`, `CnWriter`, and the items that the sample names (section 12.1):

- `core`: the whole part.
- `num`: `cnIntAdd`, `cnFloatCompare`, `cnWriteFloat`.
- `text`: `CnWriter`, `cnStrEq`, `cnWriteQuoted`.
- `error`: `CnResult` with its accessors, `CnError`.
- `array`: `cnAt`.
- `eq`: `CnEq`, its default for `Equatable` types, `String: CnEq` (needed by `CnKey`).
- `map`: `CnKey`, `CnStr`, `String: CnKey`, `CnMap` with `Sequence`.
- `show`: `CnShow`. `compare`: `CnCompare`.
- `json`: `CnJsonError`, `CnJsonWriter`, `CnJsonReader`, `cnJsonQuote`, `cnJsonRangeName`, `cnJsonUnknown`, `CnJson`, and the conformances of `String`, `Optional` and `Array`, which the codecs of `Item` use (L11: the codecs stand next to the types, used or not).

This is the exact text that was compiled (`cn_rt.swift`):

```swift
// Generated by canoa from canoa.json. Do not edit.
// ---- part core ----
#if _pointerBitWidth(_32)
#error("Canoa output needs a 64-bit Int")
#endif

#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#elseif canImport(Android)
import Android
#endif

#if canImport(Darwin)
private typealias CnCThread = Darwin.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Darwin.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Darwin._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Darwin.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Darwin.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Darwin.errno == Darwin.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Darwin.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Darwin.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Darwin.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Darwin.signal(Darwin.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Darwin.signal(Darwin.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Darwin.signal(Darwin.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Darwin.signal(Darwin.SIGPIPE, Darwin.SIG_IGN)
}
#elseif canImport(Glibc)
private typealias CnCThread = Glibc.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Glibc.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Glibc._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Glibc.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Glibc.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Glibc.errno == Glibc.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Glibc.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Glibc.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Glibc.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Glibc.signal(Glibc.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Glibc.signal(Glibc.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Glibc.signal(Glibc.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Glibc.signal(Glibc.SIGPIPE, Glibc.SIG_IGN)
}
#elseif canImport(Musl)
private typealias CnCThread = Musl.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Musl.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Musl._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Musl.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Musl.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Musl.errno == Musl.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Musl.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Musl.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Musl.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Musl.signal(Musl.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Musl.signal(Musl.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Musl.signal(Musl.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Musl.signal(Musl.SIGPIPE, Musl.SIG_IGN)
}
#elseif canImport(Android)
private typealias CnCThread = Android.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Android.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Android._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Android.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Android.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Android.errno == Android.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Android.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Android.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Android.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Android.signal(Android.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Android.signal(Android.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Android.signal(Android.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Android.signal(Android.SIGPIPE, Android.SIG_IGN)
}
#endif

nonisolated(unsafe) var cnUnderMain: Bool = false
nonisolated(unsafe) var cnTerminal: Bool = false
nonisolated(unsafe) private var cnMainThread: CnCThread? = nil
nonisolated(unsafe) var cnOut: CnWriter = CnWriter(capacity: 65536)
nonisolated(unsafe) var cnArgs: [String] = []
nonisolated(unsafe) var cnTesting: Bool = false
nonisolated(unsafe) var cnTestName: String = ""
nonisolated(unsafe) var cnTestFile: String = ""
nonisolated(unsafe) var cnTestLine: Int = 0
nonisolated let cnOutMax: Int = 65536

@inline(__always) nonisolated func cnOnMainThread() -> Bool {
    if let t = cnMainThread {
        return cnCSameThread(cnCThread(), t)
    }
    return false
}

nonisolated func cnWriteFd(_ fd: Int32, _ w: borrowing CnWriter) {
    w.withBytes { (p: UnsafeRawBufferPointer) in
        var done: Int = 0
        while done < p.count {
            let n: Int = cnCWrite(fd, p.baseAddress! + done, p.count - done)
            if n > 0 {
                done += n
            } else if n < 0 && cnCInterrupted() {
                continue
            } else {
                return
            }
        }
    }
}

nonisolated public func cnFlush() {
    if cnOut.count > 0 {
        cnWriteFd(1, cnOut)
        cnOut.clear()
    }
}

@inline(__always) nonisolated public func cnFlushOut() {
    if cnOut.count > 0 {
        cnFlush()
    }
}

nonisolated public func cnPrint(_ body: (inout CnWriter) -> Void) {
    var w = CnWriter(capacity: 64)
    body(&w)
    w.writeByte(10)
    if cnUnderMain && cnOnMainThread() {
        let wasEmpty: Bool = cnOut.count == 0
        cnOut.append(w)
        if cnTerminal || cnOut.count > cnOutMax {
            cnFlush()
        } else if wasEmpty {
            Task { @MainActor in cnFlush() }
        }
    } else {
        cnWriteFd(1, w)
    }
}

nonisolated public func cnTrap(_ text: String) -> Never {
    let line: String = "canoa: trap: " + text
    if cnUnderMain {
        if cnOnMainThread() {
            if cnTesting {
                cnOut.write("FAILED ")
                cnOut.write(cnTestName)
                cnOut.write(": ")
                cnWriteProtocolText(&cnOut, "trap: " + text)
                cnOut.write(" at ")
                cnOut.write(cnTestFile)
                cnOut.write(":")
                cnOut.write(cnTestLine)
                cnOut.writeByte(10)
            }
            cnFlush()
        }
        var w = CnWriter()
        w.write(line)
        w.writeByte(10)
        cnWriteFd(2, w)
        cnCExit(70)
    }
    fatalError(line)
}

nonisolated public func cnWriteProtocolText(_ w: inout CnWriter, _ text: String) {
    for c in text.unicodeScalars {
        if c == "\n" {
            w.write("\\n")
        } else {
            w.write(c)
        }
    }
}

nonisolated public func cnUnreachable() -> Never {
    fatalError("canoa: internal error: unreachable code")
}

nonisolated public func cnLimit(_ text: String) -> Never {
    fatalError("canoa: limit: " + text)
}

nonisolated private func cnOnSignal(_ signal: Int32) {
    cnWriteFd(1, cnOut)
    cnCExitNow(70)
}

@MainActor public func cnStart(_ args: [String]) {
    cnUnderMain = true
    cnMainThread = cnCThread()
    cnTerminal = cnCIsatty(1) != 0
    cnArgs = args.count > 0 ? Array(args.dropFirst()) : []
    cnCHandleSignals()
}

@MainActor public func cnEnd(_ status: Int32) -> Int32 {
    cnFlush()
    return status
}

nonisolated public func cnStatus(_ n: Int) -> Int32 {
    if n < 0 || n > 255 {
        cnTrap("conversion out of range")
    }
    return Int32(n)
}

nonisolated public func cnExit(_ code: Int) -> Never {
    if code < 0 || code > 255 {
        cnTrap("conversion out of range")
    }
    if cnOnMainThread() {
        cnFlush()
    }
    cnCExit(Int32(code))
}

@inline(__always) nonisolated public func cnIndex(_ i: Int, _ n: Int) -> Int {
    if i < 0 || i >= n {
        cnTrap("index out of range")
    }
    return i
}

@inline(__always) nonisolated public func cnUnwrap<T>(_ x: T?) -> T {
    if let v = x {
        return v
    }
    cnTrap("null value")
}

extension Optional {
    @inline(__always) nonisolated public var cnPlace: Wrapped {
        get {
            if let v = self {
                return v
            }
            cnTrap("null value")
        }
        _modify {
            if self == nil {
                cnTrap("null value")
            }
            yield &self!
        }
    }
}

@inline(__always) nonisolated public func cnPush<T>(_ xs: inout [T], _ v: T) {
    if xs.count == 2147483647 {
        cnLimit("an array cannot hold more than 2147483647 elements")
    }
    xs.append(v)
}

@inline(__always) nonisolated public func cnFlat<T>(_ x: T??) -> T? {
    if let v = x {
        return v
    }
    return nil
}

// ---- part num ----
@inline(__always) nonisolated public func cnIntAdd(_ a: Int, _ b: Int) -> Int {
    let r: Int = a &+ b
    if r < -9007199254740991 || r > 9007199254740991 {
        cnTrap("integer overflow")
    }
    return r
}

@inline(__always) nonisolated public func cnFloatCompare(_ a: Double, _ b: Double) -> Int {
    if a < b {
        return -1
    }
    if a > b {
        return 1
    }
    if a == b {
        return 0
    }
    return a.isNaN ? (b.isNaN ? 0 : 1) : -1
}

nonisolated public func cnWriteFloat(_ w: inout CnWriter, _ x: Double) {
    if x.isNaN {
        w.write("NaN")
        return
    }
    if x == 0 {
        w.writeByte(48)
        return
    }
    if x < 0 {
        w.writeByte(45)
    }
    let a: Double = Swift.abs(x)
    if a.isInfinite {
        w.write("Infinity")
        return
    }
    if a < 9007199254740992.0 && a == a.rounded(.towardZero) {
        w.write(Int(a))
        return
    }
    // The shortest digits and the exponent from `description`, laid out by steps 6 to 9.
    var digits: [UInt8] = []
    var pointAt: Int = -1
    var exp: Int = 0
    var expSign: Int = 1
    var inExp: Bool = false
    for c in a.description.utf8 {
        if inExp {
            if c == 45 { expSign = -1 } else if c != 43 { exp = exp * 10 + Int(c - 48) }
        } else if c == 101 || c == 69 {
            inExp = true
        } else if c == 46 {
            pointAt = digits.count
        } else {
            digits.append(c)
        }
    }
    if pointAt < 0 {
        pointAt = digits.count
    }
    var lead: Int = 0
    while lead < digits.count - 1 && digits[lead] == 48 {
        lead += 1
    }
    var k: Int = digits.count
    while k > lead + 1 && digits[k - 1] == 48 {
        k -= 1
    }
    let ds: ArraySlice<UInt8> = digits[lead..<k]
    let count: Int = ds.count
    let n: Int = pointAt - lead + expSign * exp
    if count <= n && n <= 21 {
        for d in ds { w.writeByte(d) }
        for _ in 0..<(n - count) { w.writeByte(48) }
    } else if 0 < n && n <= 21 {
        var i: Int = 0
        for d in ds {
            if i == n { w.writeByte(46) }
            w.writeByte(d)
            i += 1
        }
    } else if -6 < n && n <= 0 {
        w.write("0.")
        for _ in 0..<(-n) { w.writeByte(48) }
        for d in ds { w.writeByte(d) }
    } else {
        var i: Int = 0
        for d in ds {
            if i == 1 { w.writeByte(46) }
            w.writeByte(d)
            i += 1
        }
        w.writeByte(101)
        w.writeByte(n - 1 >= 0 ? 43 : 45)
        w.write(Swift.abs(n - 1))
    }
}

// ---- part text ----
nonisolated public struct CnWriter {
    @usableFromInline nonisolated final class Storage {
        @exclusivity(unchecked) @usableFromInline var p: UnsafeMutablePointer<UInt8>
        @exclusivity(unchecked) @usableFromInline var count: Int
        @exclusivity(unchecked) @usableFromInline var capacity: Int
        @usableFromInline init(capacity: Int) {
            p = UnsafeMutablePointer<UInt8>.allocate(capacity: capacity)
            count = 0
            self.capacity = capacity
        }
        deinit {
            p.deallocate()
        }
    }
    @usableFromInline var s: Storage

    public init() {
        s = Storage(capacity: 32)
    }

    public init(capacity: Int) {
        s = Storage(capacity: capacity < 16 ? 16 : capacity)
    }

    public var count: Int {
        return s.count
    }

    @inline(__always) @usableFromInline mutating func reserve(_ n: Int) {
        if !isKnownUniquelyReferenced(&s) {
            let t = Storage(capacity: s.count + n > s.capacity ? (s.count + n) * 2 : s.capacity)
            t.p.update(from: s.p, count: s.count)
            t.count = s.count
            s = t
        } else if s.count + n > s.capacity {
            let c: Int = Swift.max(s.capacity * 2, s.count + n)
            let q = UnsafeMutablePointer<UInt8>.allocate(capacity: c)
            q.moveInitialize(from: s.p, count: s.count)
            s.p.deallocate()
            s.p = q
            s.capacity = c
        }
    }

    @inline(__always) public mutating func writeByte(_ b: UInt8) {
        reserve(1)
        s.p[s.count] = b
        s.count += 1
    }

    @inline(__always) public mutating func write(_ text: String) {
        var t: String = text
        t.withUTF8 { (b: UnsafeBufferPointer<UInt8>) in
            reserve(b.count)
            (s.p + s.count).update(from: b.baseAddress!, count: b.count)
            s.count += b.count
        }
    }

    @inline(__always) public mutating func write(_ text: Substring) {
        var t: Substring = text
        t.withUTF8 { (b: UnsafeBufferPointer<UInt8>) in
            reserve(b.count)
            (s.p + s.count).update(from: b.baseAddress!, count: b.count)
            s.count += b.count
        }
    }

    public mutating func write(_ c: Unicode.Scalar) {
        for b in UTF8.encode(c)! {
            writeByte(b)
        }
    }

    public mutating func write(_ n: Int) {
        write(Int64(n))
    }

    public mutating func write(_ n: Int64) {
        if n < 0 {
            writeByte(45)
            write(n.magnitude)
        } else {
            write(UInt64(n))
        }
    }

    public mutating func write(_ n: UInt64) {
        var buf: (UInt64, UInt64, UInt64) = (0, 0, 0)
        var v: UInt64 = n
        var len: Int = 0
        withUnsafeMutableBytes(of: &buf) { (b: UnsafeMutableRawBufferPointer) in
            repeat {
                b[23 - len] = UInt8(v % 10) + 48
                v /= 10
                len += 1
            } while v > 0
            reserve(len)
            (s.p + s.count).update(from: b.baseAddress!.assumingMemoryBound(to: UInt8.self) + (24 - len), count: len)
            s.count += len
        }
    }

    public mutating func append(_ other: borrowing CnWriter) {
        let n: Int = other.count
        reserve(n)
        (s.p + s.count).update(from: other.s.p, count: n)
        s.count += n
    }

    public mutating func clear() {
        if isKnownUniquelyReferenced(&s) {
            s.count = 0
        } else {
            s = Storage(capacity: 32)
        }
    }

    public func withBytes<R>(_ body: (UnsafeRawBufferPointer) -> R) -> R {
        return body(UnsafeRawBufferPointer(start: s.p, count: s.count))
    }

    public func toString() -> String {
        let n: Int = s.count
        let p: UnsafeMutablePointer<UInt8> = s.p
        return String(unsafeUninitializedCapacity: n) { (b: UnsafeMutableBufferPointer<UInt8>) -> Int in
            if n > 0 {
                b.baseAddress!.update(from: p, count: n)
            }
            return n
        }
    }

    public consuming func finish() -> String {
        return toString()
    }
}

extension CnWriter: @unchecked Sendable {}

nonisolated public func cnStrEq(_ a: String, _ b: String) -> Bool {
    if !(a == b) {
        return false
    }
    var x: String = a
    var y: String = b
    return x.withUTF8 { (p: UnsafeBufferPointer<UInt8>) -> Bool in
        y.withUTF8 { (q: UnsafeBufferPointer<UInt8>) -> Bool in
            p.count == q.count && (p.count == 0 || cnCMemcmp(p.baseAddress!, q.baseAddress!, p.count) == 0)
        }
    }
}

nonisolated public func cnWriteQuoted(_ w: inout CnWriter, _ text: String) {
    w.writeByte(34)
    for c in text.unicodeScalars {
        switch c {
        case "\"": w.write("\\\"")
        case "\\": w.write("\\\\")
        case "\n": w.write("\\n")
        case "\r": w.write("\\r")
        case "\t": w.write("\\t")
        default:
            if c.value < 0x20 {
                w.write("\\u{")
                w.write(String(c.value, radix: 16))
                w.writeByte(125)
            } else {
                w.write(c)
            }
        }
    }
    w.writeByte(34)
}

// ---- part error ----
nonisolated public enum CnResult<T, E> {
    case ok(T)
    case err(E)
}

extension CnResult: Sendable where T: Sendable, E: Sendable {}

extension CnResult {
    nonisolated public var cnIs_Ok: Bool {
        if case .ok = self { return true }
        return false
    }
    nonisolated public var cnIs_Err: Bool {
        if case .err = self { return true }
        return false
    }
    nonisolated public var cnGet_Ok_value: T {
        if case .ok(let v) = self { return v }
        cnUnreachable()
    }
    nonisolated public var cnGet_Err_error: E {
        if case .err(let v) = self { return v }
        cnUnreachable()
    }
}

nonisolated public struct CnError: Sendable {
    public let name: String
    public let message: String

    public init(_ message: String) {
        self.name = "Error"
        self.message = message
    }

    public init(name: String, message: String) {
        self.name = name
        self.message = message
    }

    public init(_ error: any Swift.Error) {
        var n: Substring = Substring(String(describing: Swift.type(of: error)))
        if let i = n.firstIndex(of: "<") { n = n[..<i] }
        if let i = n.lastIndex(of: ".") { n = n[n.index(after: i)...] }
        self.name = String(n)
        self.message = String(describing: error)
    }
}

// ---- part array ----
@inline(__always) nonisolated public func cnAt<T>(_ xs: [T], _ i: Int) -> T? {
    let j: Int = i < 0 ? i + xs.count : i
    return j >= 0 && j < xs.count ? xs[j] : nil
}

// ---- part eq ----
nonisolated public protocol CnEq {
    func cnEq(_ other: Self) -> Bool
}

extension CnEq where Self: Equatable {
    nonisolated public func cnEq(_ other: Self) -> Bool { self == other }
}

extension String: CnEq {
    nonisolated public func cnEq(_ other: String) -> Bool { cnStrEq(self, other) }
}
// ---- part map ----
nonisolated public protocol CnKey: CnEq {
    associatedtype CnHashKey: Hashable & Sendable
    var cnHashKey: CnHashKey { get }
}

extension CnKey where Self: Hashable & Sendable {
    nonisolated public var cnHashKey: Self { self }
}

nonisolated public struct CnStr: Hashable, Sendable {
    public let s: String
    public init(_ s: String) { self.s = s }
    public static func == (a: CnStr, b: CnStr) -> Bool { cnStrEq(a.s, b.s) }
    public func hash(into h: inout Hasher) {
        var t: String = s
        t.withUTF8 { (b: UnsafeBufferPointer<UInt8>) in h.combine(bytes: UnsafeRawBufferPointer(b)) }
    }
}

extension String: CnKey {
    nonisolated public var cnHashKey: CnStr { CnStr(self) }
}

nonisolated public struct CnMap<K: CnKey, V> {
    @usableFromInline var index: [K.CnHashKey: Int] = [:]
    @usableFromInline var slots: [(key: K, value: V)?] = []
    @usableFromInline var live: Int = 0

    public init() {}

    public var count: Int { live }

    public func get(_ key: K) -> V? {
        if let i = index[key.cnHashKey] {
            return slots[i]!.value
        }
        return nil
    }

    public func has(_ key: K) -> Bool {
        return index[key.cnHashKey] != nil
    }

    public mutating func set(_ key: K, _ value: V) {
        let n: Int = slots.count
        var isNew: Bool = false
        let i: Int = cnSlot(&index[key.cnHashKey, default: -1], n, &isNew)
        if isNew {
            cnGrow(n)
            slots.append((key: key, value: value))
            live += 1
        } else {
            slots[i]!.value = value
        }
    }

    /// One lookup for `m.set(k, E[m.get(k)])` (TGT3).
    public mutating func cnSetWith(_ key: K, _ f: (V?) -> V) {
        let n: Int = slots.count
        var isNew: Bool = false
        let i: Int = cnSlot(&index[key.cnHashKey, default: -1], n, &isNew)
        if isNew {
            cnGrow(n)
            slots.append((key: key, value: f(nil)))
            live += 1
        } else {
            slots[i]!.value = f(slots[i]!.value)
        }
    }

    @inline(__always) @usableFromInline func cnSlot(_ s: inout Int, _ n: Int, _ isNew: inout Bool) -> Int {
        if s < 0 {
            s = n
            isNew = true
        }
        return s
    }

    @inline(__always) @usableFromInline func cnGrow(_ n: Int) {
        if live == 2147483647 {
            cnLimit("a map cannot hold more than 2147483647 entries")
        }
    }
}

extension CnMap: Sendable where K: Sendable, V: Sendable {}

extension CnMap: Sequence {
    nonisolated public struct Iterator: IteratorProtocol {
        @usableFromInline let slots: [(key: K, value: V)?]
        @usableFromInline var i: Int = 0
        public mutating func next() -> (key: K, value: V)? {
            while i < slots.count {
                let s: (key: K, value: V)? = slots[i]
                i += 1
                if let e = s { return e }
            }
            return nil
        }
    }
    nonisolated public func makeIterator() -> Iterator {
        return Iterator(slots: slots)
    }
}

// ---- part show ----
nonisolated public protocol CnShow {
    func cnShow(_ out: inout CnWriter)
    func cnShowInner(_ out: inout CnWriter)
}

extension CnShow {
    nonisolated public func cnShowInner(_ out: inout CnWriter) {
        cnShow(&out)
    }
}

// ---- part compare ----
nonisolated public protocol CnCompare {
    func cnCmp(_ other: Self) -> Int
}

// ---- part json ----
nonisolated public struct CnJsonError: Sendable {
    public var message: String
    public var path: String
}

nonisolated public final class CnJsonWriter {
    @exclusivity(unchecked) @usableFromInline var out: CnWriter = CnWriter()
    @exclusivity(unchecked) @usableFromInline var first: Bool = true

    public init() {}

    @inline(__always) @usableFromInline func sep() {
        if !first { out.writeByte(44) }
        first = false
    }

    public func beginObject() { sep(); out.writeByte(123); first = true }
    public func endObject() { out.writeByte(125); first = false }
    public func beginArray() { sep(); out.writeByte(91); first = true }
    public func endArray() { out.writeByte(93); first = false }
    public func key(_ k: String) { sep(); cnJsonQuote(&out, k); out.writeByte(58); first = true }
    public func writeNull() { sep(); out.write("null") }
    public func writeBool(_ x: Bool) { sep(); out.write(x ? "true" : "false") }
    public func writeWhole(_ x: Int) { sep(); out.write(x) }
    public func writeWholeText(_ x: Int64) { sep(); out.writeByte(34); out.write(x); out.writeByte(34) }
    public func writeWholeText(_ x: UInt64) { sep(); out.writeByte(34); out.write(x); out.writeByte(34) }
    public func writeBytes(_ x: [UInt8]) {
        sep()
        let t: [UInt8] = Array("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".utf8)
        out.writeByte(34)
        var i: Int = 0
        while i < x.count {
            let n: Int = x.count - i
            let v: Int = Int(x[i]) << 16 | (n > 1 ? Int(x[i + 1]) << 8 : 0) | (n > 2 ? Int(x[i + 2]) : 0)
            out.writeByte(t[v >> 18])
            out.writeByte(t[(v >> 12) & 63])
            out.writeByte(n > 1 ? t[(v >> 6) & 63] : 61)
            out.writeByte(n > 2 ? t[v & 63] : 61)
            i += 3
        }
        out.writeByte(34)
    }
    public func writeFloat(_ x: Double) {
        sep()
        if x.isFinite { cnWriteFloat(&out, x) } else { out.write("null") }
    }
    public func writeString(_ s: String) { sep(); cnJsonQuote(&out, s) }
    public func finish() -> String { out.toString() }
}

nonisolated public func cnJsonQuote(_ w: inout CnWriter, _ s: String) {
    w.writeByte(34)
    for c in s.unicodeScalars {
        switch c.value {
        case 0x22: w.write("\\\"")
        case 0x5C: w.write("\\\\")
        case 0x08: w.write("\\b")
        case 0x09: w.write("\\t")
        case 0x0A: w.write("\\n")
        case 0x0C: w.write("\\f")
        case 0x0D: w.write("\\r")
        case 0..<0x20:
            let hex: [UInt8] = Array("0123456789abcdef".utf8)
            w.write("\\u00")
            w.writeByte(hex[Int(c.value >> 4)])
            w.writeByte(hex[Int(c.value & 15)])
        default: w.write(c)
        }
    }
    w.writeByte(34)
}

nonisolated public final class CnJsonReader {
    @usableFromInline let b: [UInt8]
    @exclusivity(unchecked) @usableFromInline var i: Int = 0
    @exclusivity(unchecked) @usableFromInline var error: CnJsonError? = nil
    @exclusivity(unchecked) @usableFromInline var invalid: Bool = false
    @exclusivity(unchecked) @usableFromInline var path: [String] = []
    @exclusivity(unchecked) @usableFromInline var member: [String] = []
    @exclusivity(unchecked) @usableFromInline var first: [Bool] = []
    @exclusivity(unchecked) @usableFromInline var missing: String? = nil
    @exclusivity(unchecked) @usableFromInline var half: Bool = false
    @exclusivity(unchecked) @usableFromInline var mapHalf: [Bool] = []

    public init(_ text: String) {
        b = Array(text.utf8)
    }

    init(absent name: String, at path: [String]) {
        b = []
        self.path = path
        missing = name
    }

    @usableFromInline var pathText: String {
        return "$" + path.joined()
    }

    @inline(__always) @usableFromInline func ws() {
        while i < b.count && (b[i] == 32 || b[i] == 9 || b[i] == 10 || b[i] == 13) { i += 1 }
    }

    @usableFromInline func bad() {
        invalid = true
        i = b.count
    }

    public func fail(_ message: String) {
        if error == nil { error = CnJsonError(message: message, path: pathText) }
    }

    public func failMember(_ name: String, _ message: String) {
        if error == nil { error = CnJsonError(message: message, path: pathText + "." + name) }
    }

    public func takeError() -> CnJsonError? {
        let e: CnJsonError? = error
        error = nil
        return e
    }

    public func putError(_ e: CnJsonError) {
        if error == nil { error = e }
    }

    public func absent(_ name: String) -> CnJsonReader {
        return CnJsonReader(absent: name, at: path)
    }

    @usableFromInline func kind() -> String {
        ws()
        if i >= b.count { return "nothing" }
        switch b[i] {
        case 110: return "null"
        case 116, 102: return "a boolean"
        case 34: return "a string"
        case 91: return "an array"
        case 123: return "an object"
        default: return "a number"
        }
    }

    @usableFromInline func expected(_ e: String) {
        if let name = missing {
            failMember(name, "missing field")
            return
        }
        fail("expected " + e + ", found " + kind())
        skip()
    }

    @usableFromInline func word(_ w: String) -> Bool {
        let u: [UInt8] = Array(w.utf8)
        if i + u.count <= b.count && Array(b[i..<(i + u.count)]) == u {
            i += u.count
            return true
        }
        return false
    }

    public func readNull() -> Bool {
        if missing != nil { return true }
        ws()
        if i < b.count && b[i] == 110 {
            if word("null") { return true }
            bad()
        }
        return false
    }

    public func readBool() -> Bool {
        ws()
        if word("true") { return true }
        if word("false") { return false }
        expected("a boolean")
        return false
    }

    @usableFromInline func number() -> Double? {
        ws()
        let start: Int = i
        if i < b.count && b[i] == 45 { i += 1 }
        guard i < b.count, b[i] >= 48 && b[i] <= 57 else { i = start; return nil }
        if b[i] == 48 { i += 1 } else { while i < b.count && b[i] >= 48 && b[i] <= 57 { i += 1 } }
        if i < b.count && b[i] == 46 {
            i += 1
            guard i < b.count, b[i] >= 48 && b[i] <= 57 else { bad(); return 0 }
            while i < b.count && b[i] >= 48 && b[i] <= 57 { i += 1 }
        }
        if i < b.count && (b[i] == 101 || b[i] == 69) {
            i += 1
            if i < b.count && (b[i] == 43 || b[i] == 45) { i += 1 }
            guard i < b.count, b[i] >= 48 && b[i] <= 57 else { bad(); return 0 }
            while i < b.count && b[i] >= 48 && b[i] <= 57 { i += 1 }
        }
        return Double(String(decoding: b[start..<i], as: UTF8.self)) ?? 0
    }

    public func readFloat() -> Double {
        if let x = number() { return x }
        expected("a number")
        return 0
    }

    public func readWhole(_ lo: Int, _ hi: Int) -> Int {
        guard let x = number() else { expected("a number"); return 0 }
        if x != x.rounded(.towardZero) { fail("not a whole number"); return 0 }
        if x < Double(lo) || x > Double(hi) { fail("out of range for " + cnJsonRangeName(lo, hi)); return 0 }
        return Int(x)
    }

    @usableFromInline func wholeText(_ name: String, _ lo: Double, _ hi: Double) -> (minus: Bool, size: UInt64)? {
        ws()
        if i < b.count && b[i] == 34 {
            let d: [UInt8] = Array((string() ?? "").utf8)
            if half { fail("half of a surrogate pair"); return nil }
            let minus: Bool = d.first == 45
            var k: Int = minus ? 1 : 0
            guard k < d.count, (d[k] == 48 && k + 1 == d.count) || (d[k] >= 49 && d[k] <= 57) else {
                fail("invalid digits")
                return nil
            }
            var m: UInt64 = 0
            var over: Bool = false
            while k < d.count {
                guard d[k] >= 48 && d[k] <= 57 else { fail("invalid digits"); return nil }
                let p: (partialValue: UInt64, overflow: Bool) = m.multipliedReportingOverflow(by: 10)
                let q: (partialValue: UInt64, overflow: Bool) = p.partialValue.addingReportingOverflow(UInt64(d[k] - 48))
                over = over || p.overflow || q.overflow
                m = q.partialValue
                k += 1
            }
            if over { fail("out of range for " + name); return nil }
            return (minus, m)
        }
        guard let x = number() else { expected("a number or a string"); return nil }
        if x != x.rounded(.towardZero) { fail("not a whole number"); return nil }
        if x < lo || x >= hi { fail("out of range for " + name); return nil }
        return x < 0 ? (true, UInt64(-x)) : (false, UInt64(x))
    }

    public func readI64() -> Int64 {
        guard let v = wholeText("i64", -9223372036854775808.0, 9223372036854775808.0) else { return 0 }
        if v.minus {
            if v.size > 9223372036854775808 { fail("out of range for i64"); return 0 }
            return Int64(bitPattern: 0 &- v.size)
        }
        if v.size > 9223372036854775807 { fail("out of range for i64"); return 0 }
        return Int64(v.size)
    }

    public func readU64() -> UInt64 {
        guard let v = wholeText("u64", 0.0, 18446744073709551616.0) else { return 0 }
        if v.minus && v.size != 0 { fail("out of range for u64"); return 0 }
        return v.size
    }

    @usableFromInline func string() -> String? {
        half = false
        ws()
        guard i < b.count, b[i] == 34 else { return nil }
        i += 1
        var out: [UInt8] = []
        while i < b.count {
            let c: UInt8 = b[i]
            i += 1
            if c == 34 { return String(decoding: out, as: UTF8.self) }
            if c < 32 { bad(); return "" }
            if c != 92 { out.append(c); continue }
            guard i < b.count else { bad(); return "" }
            let e: UInt8 = b[i]
            i += 1
            switch e {
            case 34, 92, 47: out.append(e)
            case 98: out.append(8)
            case 102: out.append(12)
            case 110: out.append(10)
            case 114: out.append(13)
            case 116: out.append(9)
            case 117:
                guard let u = hex4() else { bad(); return "" }
                var scalar: UInt32 = u
                if u >= 0xD800 && u <= 0xDBFF && i + 1 < b.count && b[i] == 92 && b[i + 1] == 117 {
                    let save: Int = i
                    i += 2
                    if let l = hex4(), l >= 0xDC00 && l <= 0xDFFF {
                        scalar = 0x10000 + ((u - 0xD800) << 10) + (l - 0xDC00)
                    } else {
                        i = save
                    }
                }
                if scalar >= 0xD800 && scalar <= 0xDFFF {
                    half = true
                    scalar = 0xFFFD
                }
                out.append(contentsOf: UTF8.encode(Unicode.Scalar(scalar)!)!)
            default:
                bad()
                return ""
            }
        }
        bad()
        return ""
    }

    @usableFromInline func hex4() -> UInt32? {
        guard i + 4 <= b.count else { return nil }
        var v: UInt32 = 0
        for _ in 0..<4 {
            let c: UInt8 = b[i]
            i += 1
            switch c {
            case 48...57: v = v * 16 + UInt32(c - 48)
            case 97...102: v = v * 16 + UInt32(c - 87)
            case 65...70: v = v * 16 + UInt32(c - 55)
            default: return nil
            }
        }
        return v
    }

    public func readString() -> String {
        if let s = string() {
            if half { fail("half of a surrogate pair") }
            return s
        }
        expected("a string")
        return ""
    }

    public func readBytes() -> [UInt8] {
        guard let s = string() else { expected("a string"); return [] }
        if half { fail("half of a surrogate pair"); return [] }
        let d: [UInt8] = Array(s.utf8)
        if d.count % 4 != 0 { fail("invalid Base64"); return [] }
        var pad: Int = 0
        while pad < 2 && pad < d.count && d[d.count - 1 - pad] == 61 { pad += 1 }
        var out: [UInt8] = []
        out.reserveCapacity(d.count / 4 * 3)
        var v: Int = 0
        for k in 0..<(d.count - pad) {
            let c: UInt8 = d[k]
            var x: Int = 0
            switch c {
            case 65...90: x = Int(c) - 65
            case 97...122: x = Int(c) - 71
            case 48...57: x = Int(c) + 4
            case 43: x = 62
            case 47: x = 63
            default: fail("invalid Base64"); return []
            }
            v = v << 6 | x
            if k % 4 == 3 {
                out.append(UInt8(v >> 16))
                out.append(UInt8((v >> 8) & 255))
                out.append(UInt8(v & 255))
                v = 0
            }
        }
        if pad == 2 {
            if v & 15 != 0 { fail("invalid Base64"); return [] }
            out.append(UInt8(v >> 4))
        } else if pad == 1 {
            if v & 3 != 0 { fail("invalid Base64"); return [] }
            out.append(UInt8(v >> 10))
            out.append(UInt8((v >> 2) & 255))
        }
        return out
    }

    public func readObject() -> Bool {
        ws()
        guard i < b.count, b[i] == 123, missing == nil else { expected("an object"); return false }
        if first.count >= 512 { fail("nesting deeper than 512"); skip(); return false }
        i += 1
        first.append(true)
        member.append("")
        mapHalf.append(false)
        return true
    }

    public func nextKey() -> String? { return nextKey(mapKey: false) }

    public func nextMapKey() -> String? { return nextKey(mapKey: true) }

    @usableFromInline func nextKey(mapKey: Bool) -> String? {
        ws()
        if member.last != "" { path.removeLast() }
        guard i < b.count else { bad(); return nil }
        if b[i] == 125 {
            i += 1
            first.removeLast()
            member.removeLast()
            if mapHalf.removeLast() { fail("half of a surrogate pair") }
            return nil
        }
        if !first[first.count - 1] {
            guard b[i] == 44 else { bad(); return nil }
            i += 1
        }
        first[first.count - 1] = false
        guard let k = string() else { bad(); return nil }
        ws()
        guard i < b.count, b[i] == 58 else { bad(); return nil }
        i += 1
        member[member.count - 1] = "member"
        if mapKey {
            if half { mapHalf[mapHalf.count - 1] = true }
            var out = CnWriter()
            cnJsonQuote(&out, k)
            path.append("[" + out.finish() + "]")
        } else {
            path.append("." + k)
        }
        return k
    }

    public func readArray() -> Bool {
        ws()
        guard i < b.count, b[i] == 91, missing == nil else { expected("an array"); return false }
        if first.count >= 512 { fail("nesting deeper than 512"); skip(); return false }
        i += 1
        first.append(true)
        member.append("")
        mapHalf.append(false)
        return true
    }

    public func nextElem() -> Bool {
        ws()
        guard i < b.count else { bad(); return false }
        if b[i] == 93 {
            i += 1
            first.removeLast()
            member.removeLast()
            _ = mapHalf.removeLast()
            return false
        }
        if !first[first.count - 1] {
            guard b[i] == 44 else { bad(); return false }
            i += 1
        }
        first[first.count - 1] = false
        return true
    }

    public func skip() {
        var closes: [UInt8] = []
        while true {
            ws()
            guard i < b.count else { bad(); return }
            switch b[i] {
            case 123, 91:
                let close: UInt8 = b[i] == 123 ? 125 : 93
                i += 1
                ws()
                if i < b.count && b[i] == close {
                    i += 1
                } else {
                    closes.append(close)
                    if close == 125 {
                        guard string() != nil else { bad(); return }
                        ws()
                        guard i < b.count, b[i] == 58 else { bad(); return }
                        i += 1
                    }
                    continue
                }
            case 34: _ = string()
            case 116: if !word("true") { bad(); return }
            case 102: if !word("false") { bad(); return }
            case 110: if !word("null") { bad(); return }
            default: if number() == nil { bad(); return }
            }
            if invalid { return }
            while let close = closes.last {
                ws()
                guard i < b.count else { bad(); return }
                if b[i] == close {
                    i += 1
                    closes.removeLast()
                    continue
                }
                guard b[i] == 44 else { bad(); return }
                i += 1
                if close == 125 {
                    guard string() != nil else { bad(); return }
                    ws()
                    guard i < b.count, b[i] == 58 else { bad(); return }
                    i += 1
                }
                break
            }
            if closes.isEmpty { return }
        }
    }

    public func findKind() -> String? {
        ws()
        guard i < b.count, b[i] == 123, missing == nil else { expected("an object"); return nil }
        if first.count >= 512 { fail("nesting deeper than 512"); skip(); return nil }
        let start: Int = i
        i += 1
        var result: String? = nil
        var problem: String = "missing field"
        ws()
        if i < b.count && b[i] == 125 { i += 1 } else {
            while i < b.count {
                guard let k = string() else { bad(); break }
                ws()
                guard i < b.count, b[i] == 58 else { bad(); break }
                i += 1
                ws()
                if cnStrEq(k, "kind") {
                    if let v = string() {
                        result = v
                        problem = half ? "half of a surrogate pair" : ""
                    } else {
                        result = nil
                        problem = "expected a string, found " + kind()
                        skip()
                    }
                } else {
                    skip()
                }
                ws()
                if i < b.count && b[i] == 44 { i += 1; continue }
                if i < b.count && b[i] == 125 { i += 1; break }
                bad()
                break
            }
        }
        if invalid { return nil }
        if !problem.isEmpty {
            failMember("kind", problem)
            return nil
        }
        i = start
        return result
    }

    public func finish<T>(_ v: T) -> CnResult<T, CnJsonError> {
        ws()
        if invalid || i != b.count { return .err(CnJsonError(message: "invalid JSON", path: "$")) }
        if let e = error { return .err(e) }
        return .ok(v)
    }
}

nonisolated public func cnJsonRangeName(_ lo: Int, _ hi: Int) -> String {
    switch hi {
    case 127: return "i8"
    case 32767: return "i16"
    case 2147483647: return "i32"
    case 255: return "u8"
    case 65535: return "u16"
    case 4294967295: return "u32"
    default: return "int"
    }
}

nonisolated public func cnJsonUnknown(_ t: String) -> String {
    var w = CnWriter()
    w.write("unknown variant ")
    cnJsonQuote(&w, t)
    return w.finish()
}

nonisolated public func cnJsonUnknown(_ t: Int) -> String {
    return "unknown variant " + String(t)
}

nonisolated public protocol CnJson {
    func cnJsonW(_ w: CnJsonWriter)
    static func cnJsonR(_ r: CnJsonReader) -> Self
    var cnIsNull: Bool { get }
}

extension CnJson {
    nonisolated public var cnIsNull: Bool { false }
}

extension String: CnJson {
    nonisolated public func cnJsonW(_ w: CnJsonWriter) { w.writeString(self) }
    nonisolated public static func cnJsonR(_ r: CnJsonReader) -> String { r.readString() }
}

extension Optional: CnJson where Wrapped: CnJson {
    nonisolated public func cnJsonW(_ w: CnJsonWriter) {
        if let v = self { v.cnJsonW(w) } else { w.writeNull() }
    }
    nonisolated public static func cnJsonR(_ r: CnJsonReader) -> Wrapped? {
        if r.readNull() { return nil }
        return Wrapped.cnJsonR(r)
    }
    nonisolated public var cnIsNull: Bool { self == nil }
}

extension Array: CnJson where Element: CnJson {
    nonisolated public func cnJsonW(_ w: CnJsonWriter) {
        w.beginArray()
        for e in self { e.cnJsonW(w) }
        w.endArray()
    }
    nonisolated public static func cnJsonR(_ r: CnJsonReader) -> [Element] {
        var xs: [Element] = []
        if r.readArray() {
            var n: Int = 0
            while r.nextElem() {
                r.path.append("[" + String(n) + "]")
                xs.append(Element.cnJsonR(r))
                r.path.removeLast()
                n += 1
            }
        }
        return xs
    }
}
```

### 15.5 Commands and result

The files of sections 15.2 to 15.4 were compiled and run in `spec-build/swift/sample/` with Swift 6.4.2 (`swift-6.4.2-RELEASE`, `x86_64-unknown-linux-gnu`):

```text
$ swiftc -swift-version 6 -warnings-as-errors -parse-as-library -O cn_rt.swift cn_rec.swift shapes.cn.swift entry.swift -o shapes
$ ./shapes
#2 card: 13.5 (blue)
Map { "renamed": 1, "flat": 1 }
#1 wheel: 12.566370614359172 (no note)
error: empty
$ echo $?
0

$ swiftc -swift-version 6 -warnings-as-errors -parse-as-library -O -default-isolation MainActor cn_rt.swift cn_rec.swift shapes.cn.swift entry.swift -o shapes
$ ./shapes
#2 card: 13.5 (blue)
Map { "renamed": 1, "flat": 1 }
#1 wheel: 12.566370614359172 (no note)
error: empty
$ echo $?
0
```

Both builds compiled with no warning and no error, and each output equals the four expected lines byte for byte (`diff` against `expected.txt`). The same holds for the `main.swift` entry without `-parse-as-library`, and for `-Onone`, in both isolation modes.

The SwiftPM project form of section 11.1 was built too (`spec-build/swift/spm/`): a library target `AppCore` with `cn_rt.swift`, `cn_rec.swift` and `shapes.cn.swift` in `Sources/AppCore/Generated/`, and an executable target `hello` whose `main.swift` imports `AppCore`; the package has tools version 6.2, `swiftLanguageModes: [.v6]` and `-warnings-as-errors` on both targets:

```text
$ swift build -c release
Build complete!
$ .build/release/hello
#2 card: 13.5 (blue)
Map { "renamed": 1, "flat": 1 }
#1 wheel: 12.566370614359172 (no note)
error: empty
```

`swift build -c release -v` shows `-O -whole-module-optimization` on each `swiftc` call; `swift build -c debug` gives the same four lines. Neither build printed a warning.

**Repairs made while building the sample.** Three rules of this chapter come from failures of the first builds:

1. `print` first wrote straight into the buffer, by `inout` access to the global. A trap inside a part then met the run-time exclusivity check (the trap function flushes the same buffer), and the process ended with the signal and no `FAILED` line. Now each `print` writes into a local writer and appends it (section 11.3, item 1).
2. The first `cnStrEq` compared the bytes only: 13 ns against 2.2 ns for the native `==`. It now runs the native test first and `memcmp` after, as `../language/numbers-and-text.md`, section 8.5 says: 3.5 to 3.8 ns.
3. The writer storage kept the exclusivity check on its fields: about 195 ns for a template of five parts. With `@exclusivity(unchecked)` on those fields it is about 41 ns (section 2.2, item 3).

## 16. Other checks

Each check below was run with Swift 6.4.2 on Linux x86_64. The files are under `spec-build/swift/`; `verify.sh` there runs the compiled checks again in both isolation modes, and `edit/verify.sh` runs the checks in `edit/` on the current text of this chapter.

| Check | Result |
| --- | --- |
| `swiftc --version`; `swiftc --help` lists `-default-isolation` and `-warnings-as-errors` | `Swift version 6.4.2 (swift-6.4.2-RELEASE)`; both flags exist |
| `-default-isolation MainActor` is honored (`iso/`): a `nonisolated` function that calls a function with no isolation word | error `call to main actor-isolated global function 'f()' in a synchronous nonisolated context` |
| a `private` function and a `private` struct in one file, internal ones with the same names in another file (`names2/`) | `invalid redeclaration of 'helper()'` and `invalid redeclaration of 'Item'` (section 3.5) |
| two `private` functions and two `private` structs, one name each, in two files (`names/`) | compiles; the program prints `3 11` |
| an extension of a type nested in a namespace `enum` (`ns/`) | cannot see the sibling nested types; namespaces were not used |
| a user `log(String)`, `min(String)`, `abs(String)` next to the C library (`shadow/a.swift`) | `log(x)`, `min(1, 2)`, `abs(-3)` still call the library and print `0.6931471805599453`, `1`, `3`: a different signature does not hide |
| a user `func log(_ x: Double) -> Double` that returns -1 (`shadow/g.swift`), and the wrapper `cnLog` that calls `Glibc.log` (`shadow/r.swift`) | prints `-1.0 0.6931471805599453`: `log(x)` calls the user function, `cnLog(x)` the library (section 8.2) |
| a file without its own import calls `sin` (`shadow/h.swift`) | `cannot find 'sin' in scope`: imports are per file (section 2.4) |
| a `struct` with the methods `min()` and `sin()` calls `min(a, b)` and `sin(x)` (`member/`) | `use of 'min' refers to instance method rather than global function`; `Swift.min` and `Glibc.sin` compile (section 8.2) |
| standard names (`hide/`): each of the 464 identifiers of the runtime text and the printed texts of these checks, declared once as `public let <name>: Int = 0` and once as `public struct <name> {}` in an added file, then each build type-checked | 143 names gave "invalid redeclaration" (names of the build unit); 41 gave another error: 40 names of L1 and L2 (section 3.4), and `Date`, which only the hand-written text of an inline extern uses; the rest compiled. The same test on the 64 identifiers of the runtime text added in sections 7.6 and 15.4 (`edit/hide/`): only `Array`, `Bool`, `Double`, `Int`, `Int64`, `String`, `UInt64` and `UInt8` gave another error, and all of them are in L1 |
| keywords (`kw/`): fields `default`, `class`, `var`, `inout`, `self`; the call ``Event(default: true, class: "c", var: 1, `inout`: 2, self: 3)``; `init(self cn_f0: Int, default cn_f1: Bool)`; `case open(self: Int)`; ``func `func`(_ `in`: Int)`` | compiles and runs; an escaped `var` label gives the warning "keyword 'var' does not need to be escaped in argument list" (section 3.4) |
| the sample as a SwiftPM package: a library target with the generated files, an executable target with `main.swift` (`spm/`) | `swift build -c release` and `swift build -c debug` complete with no warning; both programs print the four expected lines; `-v` shows `-O -whole-module-optimization` |
| the test program of `../language/execution.md`, section 8.5 (`counter/`) | first run: `ok first`, `FAILED second: expected 3, got 2 at counter.cn:13`, `FAILED traps: trap: index out of range at counter.cn:16`, standard error `canoa: trap: index out of range`, status 70; run with `fresh`: `ok fresh`, status 0; run with `bogus`: `canoa: unknown test bogus`, status 2 |
| the payload change of section 9.3 (`own/`) | prints `3` and `2`, status 0 |
| the async forms of section 10.3 (`async/`) | `tick`, `["page 1", "page 2", "page 3"]`, `page 4`, `tick`, status 0 |
| the `public` entry, the check lines, the host wrapper and the inline extern of sections 5.8 and 11.4 (`ffi/`) | prints `2`, `linux-box`, `MissingSetting: no setting host`, `3`, `true`, status 0 |
| a trap after one `print` (`trap/`) | standard output `before`, standard error `canoa: trap: integer overflow`, status 70 |
| an exclusivity failure after one `print` (`trap/`) | standard output `before`, the Swift report on standard error, status 70 (the `SIGABRT` handler) |
| a call of `cnLimit` after one `print` (`trap/`) | standard output `before`, standard error `Fatal error: canoa: limit: an array cannot hold more than 2147483647 elements`, status 70 |
| every Swift block of section 5 in one module, with a test program (`forms/`) | compiles in both isolation modes; the test prints `ok label shows the count`, status 0 |
| the costs of section 14 (`bench/`) | the numbers of section 14 |
| verifier run (`spec-build/swift-verify/`): the files of sections 15.2 to 15.4 taken out of this chapter as they stand, built with `swiftc -swift-version 6 -warnings-as-errors -parse-as-library` and `-O` or `-Onone`, with and without `-default-isolation MainActor`, with the `@main` entry and with the `main.swift` entry | all eight builds print the four lines of section 15.5, status 0 |
| free standard names of the printed forms: each identifier of the code spans and Swift blocks of sections 3 to 15 that does not follow `.`, is not a label, has no reserved prefix and is not in L1, L2 or the keyword list, tested with `_ = Swift.<name>` | 19 of 641 names are declared in the module `Swift`; all but `stride` stand only in Canoa text or in prose; `stride` is printed `Swift.stride` (section 2.3, item 9) |
| the same sample with an added file that declares `struct stride {}` and `struct min {}` | type-checks with `Swift.stride` in `cn_eq_2`; with an unqualified `stride` it fails ("for-in loop requires 'stride' to conform to 'Sequence'"), so the printer qualifies it (section 2.3, item 9) |
| a default on a parameter that a parameter without a default follows, `func open(_ path: String, _ mode: String = cn_default_open_1(), _ flags: [String])`, called as `open("a", cn_default_open_1(), [])` | compiles with no warning and runs (section 5.5) |
| a `nonisolated` function whose default calls a `@MainActor` default function; the same default on a `@MainActor` function | the first is the error "main actor-isolated default value in a nonisolated context"; the second compiles and runs, and so does an explicit `cn_default_tag_2()` at the call (section 5.5) |
| `let m: Mode? = .none` for an enum with a case `none`; `case .none:` and `case Mode.none:` on a `Mode?` subject; `case Mode.none?:`, `case .fast?:` and `case 1?:` | the first two are the warning "assuming you mean 'Optional<Mode>.none'"; `case Mode.none:` is the error "pattern of type 'Mode' cannot match 'Mode?'"; the forms with `?` compile and run (sections 7.2 and 7.4) |
| a tuple subject that is a call, read through `switch ({ (cn_v: CnTuple2<Int, String>) -> (Int, String) in (cn_v.p0, cn_v.p1) }(pair(n)))` | compiles in both isolation modes; the call runs once for each `switch` (section 7.4) |
| the field type `@MainActor (@escaping @MainActor (Int) -> Int) -> Int` in a `Sendable` struct | compiles in both isolation modes and runs (section 4.4) |
| an `&` argument and a `&self` receiver at an index that is not proved, with a later argument that prints `v` and an index that prints `i` (`edit/place/`, the subscript of section 7.6): `bump(&xs[cnPlace: idx(5)], v())`, `bs[cnPlace: idx(-1)].add(v())`, `bump(&g[cnPlace: idx(1)][cnPlace: idx(7)], v())`; the same call with `&xs[cnIndex(idx(), xs.count)]` and with the native `&xs[idx()]`, where `idx()` returns 5 (`edit/r15.swift`) | the `cnPlace` forms print `i`, `v` (`i`, `i`, `v` with two steps), then `canoa: trap: index out of range`, status 70, in the four builds (`-O`, `-Onone`, each with and without `-default-isolation MainActor`); the `cnIndex` form traps after `i`, before `v`; the native form prints `i`, `v`, then the message of Swift (section 7.6) |
| the cost of the subscript of section 7.6 (`edit/perf.swift`, `-O`): 10^6 calls `push(&items[k].tags, "x")` | `[cnIndex(k, items.count)]` 12.0 ms, `[cnPlace: k]` 11.6 ms; a subscript with `get` and `set` 1.3 s for 20 000 calls, because it copies the inner array at each call |
| the members `writeWholeText`, `writeBytes`, `readI64`, `readU64` and `readBytes` of section 15.4 (`edit/json/`): `Int64.min`, `Int64.max`, `UInt64.max`; Base64 of 0 to 4 bytes; 42 decodes and two missing fields | the texts and messages of `../language/prelude-and-std.md`, sections 17.3, 17.5 and 17.6: `"-9223372036854775808"`, `"QQ=="`; `"-0"` is 0; `"01"` is `invalid digits`; `"9223372036854775808"` is `out of range for i64`; `1.5` is `not a whole number`; `true` is `expected a number or a string, found a boolean`; `"QR=="`, `"QQ="` and `"Q==="` are `invalid Base64`; one output in the four builds |

Not verified here: Darwin, Musl and Android builds, the Apple floors, Xcode, the forms of sections 7 and 8 that are not in the sample, the parts `num`, `text`, `array` and `std` beyond the items that the sample uses, and the full JSON reader against the messages of `../language/prelude-and-std.md`, section 17, beyond the members `readI64`, `readU64` and `readBytes`.

The R5 checks below extend the table above; the rulings record the complete source and measured results. Every Swift form was checked in both default-isolation modes.

| Check | Result |
| --- | --- |
| A type parameter `Swift`, a type parameter `Int`, and a label `Swift` (R5-061) | The type parameters hide `Swift.max` and the standard `Int`; `cn_Swift` and `cn_Int` compile. The label compiles and runs. |
| User declarations `CChar`, `CVaListPointer`, `UnsafePointer`, `withVaList` and `vsnprintf` beside `toFixed`; a user `pow` (R5-061) | Unqualified C types and `withVaList` fail; unqualified `pow` calls the user function. `[Swift.CChar]`, `Swift.withVaList`, `cnCFormatFixed` and `cnCPow` compile; formatting prints `2 1.00 123.4560000000`, and `cnCPow(2, 10)` gives 1024.0. |
| Internal `==`, `cnShow`, `init?(rawValue:)` in a public type, and an internal default `cnEq` used by a public type (R5-062) | Each must be public to satisfy its public protocol requirement; with public visibility the forms compile and run. |
| A loop break and a continue in a switch case, a labeled do, and a keyword loop label (R5-064) | An unlabeled case break ends the switch (102 over `[.a, .b, .c, .a]`); `break cn_l1` ends the loop (1). Continue continues the loop. An unlabeled break in a do leaves the loop but inside a case ends the switch. The keyword label works; `-Onone` and `-O`. |
| A MainActor default on `nonisolated`, `nonisolated static`, `nonisolated(nonsending)` and MainActor functions; a nonisolated default on a nonsending function (R5-065) | The first two fail with a nonisolated-context default error; the third fails with a caller-isolation error. The MainActor and nonisolated defaults compile, as does `tag("box", cn_default_tag_1(), cn_default_tag_2())` from a MainActor caller (`id-1: box`). |
| `nonisolated` on a typealias, case, stored field, extension and protocol requirement; extension and body methods with no word (R5-066) | The typealias and case reject the modifier; the other three compile. Under default MainActor isolation, an extension method with no word becomes MainActor, while a body method inherits its nonisolated type. |
| An inout argument and a mutating receiver through a map key or optional that is not proved, composed with indices and another argument (R5-070) | All index, key and value arguments run first in source order, then the first place check traps: absent key and nil optional give null value; an earlier absent index gives index out of range. Present values change in place; a nonsending async call compiles and runs. A million pushes: map accessor 28.6 ms, cnModify 28.3 ms (`-O`). |
| The updated runtime reader excerpt (R5-045) | Strict compilation passes. Eight focused checks pass: unknown-member surrogate skip, typed surrogate rejection, last-kind handling, map error paths, 100,000 skipped array levels, and the 512-level typed-walk limit. |

## 17. Chapter decisions

| ID | Rule | Section |
| --- | --- | --- |
| CD-swift-1 | The output compiles with and without `-default-isolation MainActor`; every declaration whose isolation would otherwise come from the default isolation has its isolation word (a top-level declaration and each member of an `extension`); a field, a case and a protocol requirement take the isolation of their type or protocol; an `extension` and a `typealias` have none; types, extension members and runtime protocols are `nonisolated`. | 2.2 |
| CD-swift-2 | Only the runtime imports the C library (Darwin, Glibc, Musl, Android branches) and uses it only through private wrappers that name the module; the printed text of a module file imports nothing (a raw block of the user may). | 2.4 |
| CD-swift-3 | A variant name starts with a small letter in every enum; two variants equal after the conversion are the error `swift-variant-collision` (`public-name-collision` in a `public` enum; MOD5). | 3.4 |
| CD-swift-4 | In a build unit with the Swift target, two `export` or `public` top-level names with one Swift name, or a private top-level name equal to an `export` or `public` top-level name of another module, are the error `swift-name-collision` (two `public` names: `public-name-collision`; MOD5). | 3.5 |
| CD-swift-5 | A user name in the list L1 is written `cn_<name>` in every scope; an `export` top-level name in the list L2 is written `cn_<name>`; a `public` name in L1, or a `public` top-level name in L2, is the error `swift-reserved-name`. A type parameter in L1 is written `cn_<name>` in every visibility and is no error (MOD5). | 3.4 |
| CD-swift-6 | A `string` raw enum has a written `init?(rawValue:)` that compares with `cnStrEq`; an `int` raw enum keeps the native one. | 5.2 |
| CD-swift-7 | The items right after a named type: accessors, `cn_cmp_T`, `cn_show_T` and its append form, `cn_inner_T` and its append form, the `Equatable`, `CnEq`, `CnKey`, `CnCompare`, `CnShow` and `CnJson` conformances. The `impl` functions of the type stand in one extension at the place of the first `impl`. Structural items stand after the last item, `private`, in number order, each with the line of the node that first needed it. | 5.4, 6.1 |
| CD-swift-8 | An enum with payload has the accessors `cnIs_V` and `cnGet_V_f`; a legalized variant test and a narrowed payload read use them. | 5.2 |
| CD-swift-9 | A parameter prints `= <d>` exactly when `ParamDefault::native` holds. `legalize` sets it false for a `@MainActor` default function on a function that is not `@MainActor`, and it resolves every left-out argument by rule 5 of ir.md 10.2.6, so no `Arg::Default` reaches the printer. | 5.5 |
| CD-swift-10 | Every binding writes its type, except a writer whose initializer names its type; a literal gets no written type of its own. | 7.1 |
| CD-swift-11 | A compound assignment prints `p = <op form>`, `+=` on `string` the native append; an unused result of a call prints `_ = e'`. | 7.1 |
| CD-swift-12 | Every growth of an array or a map tests the length against 2^31 - 1 and calls `cnLimit` (`fatalError` with `canoa: limit: ...`). | 11.2 |
| CD-swift-13 | Non-generic code flattens the result of `at`, `first`, `last`, `find`, `findLast`, `pop`, `shift` and `get` on an optional element or value type with `cnFlat`; generic code never flattens. | 4.2, 13 |
| CD-swift-14 | Each TYP13 constraint is a runtime protocol: `CnEq`, `CnKey`, `CnCompare`, `CnShow` (also for `Joinable`), `CnJson`; `Copy` has none. | 5.6, 12.2 |
| CD-swift-15 | The runtime is written item by item when used; `core` and `CnWriter` always; `CnMap` has an index into insertion-ordered slots; `CnSet` wraps `CnMap<T, CnVoid>`. | 12.1, 12.2 |
| CD-swift-16 | `CnResult` is an enum with `ok` and `err`; `CnError(error)` takes the type name and `String(describing: error)`. | 12.2 |
| CD-swift-17 | `CnWriter` keeps a raw UTF-8 buffer in a final class, copied on write; the stored fields of runtime classes, which are not `public`, are `@exclusivity(unchecked)`. | 2.2, 12.2 |
| CD-swift-18 | Each `print` writes its line into a local writer and appends it to the 64 KiB buffer; terminal, flush hook and before-host flush as in section 11.3. The local writer is ratified as STR7 (ruling R5-019); the rest stays a chapter decision. | 11.3 |
| CD-swift-19 | Under the start function `cnTrap` writes the `FAILED` line in a test program, flushes standard output, writes the trap line to file descriptor 2 and calls `exit(70)`; else `fatalError`. | 11.2 |
| CD-swift-20 | The text of `cnMain` and its call line for each form of `main`. | 11.1 |
| CD-swift-21 | A std type is a runtime type with the prefix `Cn`; the JSON codecs use `CnJsonWriter` and `CnJsonReader` with the listed API. | 4.1, 12.2 |
| CD-swift-22 | `Math.abs`, `Math.min`, `Math.max` print `Swift.abs`, `Swift.min`, `Swift.max`; a range loop prints `Swift.stride`; the C math functions print the runtime wrappers `cnSin` to `cnHypot`. | 2.3, 7.3, 8.2 |
| CD-swift-23 | A lazy cell is one `@MainActor var cn_cell_x: CnCell<T>` with `state` and `value`, and the access function `cn_get_x`; a write runs `cn_get_x()` first. | 5.7 |
| CD-swift-24 | A test is the internal function `cn_test_<module>_<index>`; the test program `cn_test.swift` lists `CnTestCase` values. | 5.11 |
| CD-swift-25 | A tuple is `CnTuple2` to `CnTuple6` with the fields `p0` to `p5` and an unlabeled `init`. | 7.2, 12.2 |
| CD-swift-26 | In a written `init`, a field whose name is a keyword takes the internal name `cn_f<i>`. | 3.4 |
| CD-swift-27 | A task is a `@MainActor` final class with the value and the handle; the runtime keeps the live tasks in a dictionary that `cnWaitAll` drains. | 10.2 |
| CD-swift-28 | A tuple or record pattern matches on a native tuple of the parts in the head of the `switch`; a subject that is neither a `Tuple` nor stable is read once through a closure; a legalized arm tests with the accessors. | 7.4 |
| CD-swift-29 | `m.set(k, f(m.get(k) ?? d))` prints `m.cnSetWith(k) { ... }` with one hash lookup. | 7.6 |
| CD-swift-30 | A member that satisfies a protocol requirement (`==`, `cnCmp`, `cnShow`, `cnJsonW`, `cnJsonR`) in a `public` type is `public`, because Swift requires it. It is printed for a derived item and stays outside the native API and the recorded API (MOD2). The written `init?(rawValue:)` of a `public` `string` raw enum is `public` for the same reason; it is the native form of `from`, not a derived item. | 3.3, 5.2 |
| CD-swift-31 | A position comment stands also before each `extension`. | 3.2 |
| CD-swift-32 | The printer prints `Func::isolation`: `@MainActor` by the causes of ASY3 in section 10.1, else `nonisolated`, or `nonisolated(nonsending)` when it is `async`; made functions follow the same rule. | 10.1 |
| CD-swift-33 | A payload changes in place by `if case` with `var cn_f<i>`, empty, change, store back. | 9.3 |
| CD-swift-34 | `for (&x of xs)` prints a loop over `xs.indices` with `xs[cn_i1]` for `x`. | 7.3 |
| CD-swift-35 | A capture with a copy mark is in the capture list `[x]`. | 9.1 |
| CD-swift-36 | A callback with `(value, index)` uses the runtime form with the suffix `I`. | 12.2, 13 |
| CD-swift-37 | A variant writes its type where the expected type is an optional of its enum; a pattern on an optional subject has `?` after it, and a variant named `none` or `some` there writes its type. | 7.2, 7.4 |
| CD-swift-38 | The entry conversion loops over a collection with `cn_e` (and `cn_k` for a key), also in an inner loop; a wrapper names its parameters `cn_a0`, `cn_a1`, ... | 11.4 |
| CD-swift-39 | `cnPrint` with one part stands on one line; with more parts each part is one line and `}` stands on its own line. | 7.7 |
| CD-swift-40 | An `&` argument or a `&self` receiver whose place has an `Index`, an `Entry` or an `Unwrap` step that is not proved prints that step through a runtime accessor: `[cnPlace: i]` of `Array`, `[cnPlace: k]` of `CnMap`, `.cnPlace` of `Optional`. Its `_modify` accessor runs the check when the access starts, after the later arguments. | 7.6, 12.2 |
| CD-swift-41 | The JSON item of a structural type that holds `Bytes`, and of a named type whose type arguments hold `Bytes` at a generic place (`Box<Bytes>`, `Result<Bytes, string>`), is not native: the printer writes private functions `cn_jsonw_<n>` and `cn_jsonr_<n>` in the file that uses it. | 6.4 |
| CD-swift-42 | A template value whose holes are all `string` and `int` values, none of them a call with `Call::append` or of an `RtOp` and none holding a `Lambda`, is a string literal with interpolation `\(e')`; every other template value is a builder (`../toolchain/ir.md`, row 18, CD-ir-47). The owner chose the interpolation of `string` and `int` holes on 2026-12-21 (conflict C22 of `../../tests/diagnostics/conflicts/README.md`). | 7.7 |
| CD-swift-43 | A small function that uses module state, and the one call of a function with an `&` parameter, print `@inline(__always)`, so that one exclusivity check or one test of the owner of a list covers a loop. | 5.7 |
| CD-swift-44 | A read-only parameter of a function with one call, whose argument is a new value, is `consuming` when a `match` takes it over. | 9 |
| CD-swift-45 | A `split` whose parts are only read, or become a `String` at most one time each, keeps byte ranges of one copy of the text. | 7.8 |
| CD-swift-46 | A body with an array literal of more than 192 values, or with more than 192 locals of literal data, holds no literal data in locals. It prints the large literal as a `cnSpread` of local functions of about 64 values each, and a function keeps the result in a static value of a local type. Another body keeps its text. | 7.2 |
| CD-swift-47 | A function type that a call passes as a type argument stands in parentheses before `.self`, because `.self` without them belongs to the result. | 3.6 |

## 18. Problems found in decisions and chapters

1. Answered by MOD5 (R5-033).
2. Closed (R5-061): `../language/numbers-and-text.md`, sections 6.1 to 6.4 and 14.1, print the forms of section 8.2. The runtime calls `pow` through `cnCPow` and `vsnprintf` through `cnCFormatFixed` (sections 6.2 and 7.3 of that chapter).
3. Answered by MOD5 (R5-033).
4. Closed (R5-062): MOD2 says that a derived function is never part of the native API, also where Swift requires `public`. `../toolchain/ir.md`, section 8.1, rule 7 says it for Swift.
5. Closed (R5-063): no decision and no ruling names `LocalizedError`. `../language/interop.md`, section 3.7, rule 5 leaves the rule to this chapter (CD-interop-7). The message is `String(describing: error)`. No `Foundation` branch is planned, because no part of the runtime imports `Foundation` (section 2.3, item 1).
6. Closed (R5-064): row 25 of `../toolchain/ir.md`, section 11.1.
7. Closed (R5-065): TGT7 and the Swift cell of row 8; rule 5 of `../toolchain/ir.md`, section 10.2.6 runs on every target.
8. **The numbers of the structural items of the shared sample.** **Settled** (R5-054). TOOL12 and `../toolchain/ir.md`, section 8.2, say that lowering numbers the structural items on the IR that every target shares, JSON items included, and that `legalize` keeps every number. The four target chapters print `cn_show_8`.
9. Closed (R5-066): `../language/interop.md`, section 10.2, rule 4 and its Swift sample keep the isolation word of a type. TGT4 names the declarations that carry a word.
10. Ruled (R5-067): one `@MainActor var` of the runtime type `CnCell<T>` with the state and the value (CD-swift-23); `../language/execution.md`, section 4.7 and CD-execution-21 say the same.
12. Ruled (R5-068): TGT4 permits unchecked exclusivity only for stored fields of runtime classes and forbids calling generated code while a write access to one is live.
13. Ruled (R5-069): TGT4 gives every binding and closure parameter its written type; literals follow NUM5 and section 2.4 of `../language/numbers-and-text.md`.
14. **`cn_out`, answered (ruling R5-020).** `cn_out` is the made name `Out` of the IR (`../toolchain/ir.md`, section 4.1), and the table of section 12.5 spells it `cn_out`. It is a `Name` of the IR (point 1 of section 12.5), so the list of point 2, which holds only the names that no node holds, does not name it.
15. **`../toolchain/ir.md`, section 8.4, Swift row, against STD3 and TYP7.** Settled: `../toolchain/ir.md`, section 8.4, rule 5 makes the JSON item of a type that holds `Bytes` at a generic place not native, and step 11 of section 11.3 gives `Box<Bytes>` and `Result<Bytes, string>` a private writer and reader in the file that uses them (CD-swift-41; ruling R5-046 for `Result`).
