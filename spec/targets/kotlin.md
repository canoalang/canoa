# The Kotlin target

This chapter gives the exact text that the Kotlin printer writes, and the Kotlin runtime. It is the target chapter that TGT5, TGT6, TGT7, FFI9 and MOD5 name. The chapter is about [0.1]. A rule marked [next] or [later] belongs to a later stage.

The order of authority is the order of the README: the decisions in `../decisions/` first, then the foundation chapters (`../language/grammar.md`, `../language/types-and-checking.md`, `../language/values-and-ownership.md`, `../language/numbers-and-text.md`, `../language/execution.md`, `../language/interop.md`, `../language/prelude-and-std.md`, `../toolchain/architecture.md`, `../toolchain/ir.md`). A sentence marked "(CD-kotlin-n)" is a decision of this chapter. Section 17 lists them. Section 18 lists the problems that this chapter found in the decisions and in other chapters.

## Contents

1. [Terms and scope](#1-terms-and-scope)
2. [Toolchain and settings](#2-toolchain-and-settings)
3. [Files, packages and names](#3-files-packages-and-names)
4. [Type mapping](#4-type-mapping)
5. [Declarations](#5-declarations)
6. [Derived functions](#6-derived-functions)
7. [Statements and expressions](#7-statements-and-expressions)
8. [Numbers](#8-numbers)
9. [Ownership marks](#9-ownership-marks)
10. [Async](#10-async)
11. [The start function, traps and module state](#11-the-start-function-traps-and-module-state)
12. [The runtime](#12-the-runtime)
13. [The intrinsic table](#13-the-intrinsic-table)
14. [Costs](#14-costs)
15. [Rules that only Kotlin has](#15-rules-that-only-kotlin-has)
16. [The shared sample](#16-the-shared-sample)
17. [Index of the chapter decisions](#17-index-of-the-chapter-decisions)
18. [Problems in the decisions and chapters](#18-problems-in-the-decisions-and-chapters)

## 1. Terms and scope

- **Base package.** The value `targets.kotlin.package` of `canoa.json` (PRJ1), for example `dev.example.app`. The chapter writes it `<base>`.
- **Module file.** The one Kotlin file that the printer writes for one Canoa module.
- **Runtime files.** The Kotlin files of the runtime (TGT6): `cn_rt.kt`, and `cn_rt_async.kt` when the program uses async (section 10).
- **Printed form.** The Kotlin text of one IR node. The printer writes it from the legalized IR alone (`../toolchain/ir.md`, section 12.1; TGT7).
- **Plain form, speed form.** The two forms of a switch of `LowerOptions` (`../toolchain/ir.md`, section 3.3; ROAD, rule 4). The plain form lands first.
- **Simple, quiet, stable.** The terms of `../toolchain/ir.md`, section 9.1.
- **Row 7 type.** A type whose `&` parameter is `MutRepr::StoreBack` or `MutRepr::Builder` (`../toolchain/ir.md`, section 11.4, row 7): every type except a record, an array, a map, a set and a `TextWriter`.
- **Native `&` binding.** An `&` parameter, an `&self` or the variable of a `for (&x of xs)` loop whose representation is `MutRepr::Native`: the object itself is passed.
- **Fixed Kotlin name.** A name of section 3.5 that the printer writes with no package and that a Canoa name could hide.
- **Reserved prefix.** `cn_`, and `cn` or `Cn` followed by an upper-case letter (ID3, MOD5).
- **TEST3 flags.** The compiler flags of section 2.2.
- **kotlinc 2.4.10.** The compiler that ran every check of this chapter: the jars of the Gradle 9.8.1 distribution on OpenJDK 25.0.5.1, Linux x64, with the TEST3 flags. No macOS, Xcode or Android SDK was available, so no Android build was run for this chapter ("not verified here").

The Kotlin printer is the crate `canoa_emit_kotlin` (`../toolchain/architecture.md`, section 11.3). Its function `emit` gets an IR with `legal_for == Some(Kotlin)` and writes the module file. Step 7 of the client writes the runtime files and the project files of section 3.8.

## 2. Toolchain and settings

### 2.1 Language and floors

| Item | Value | Source |
| --- | --- | --- |
| Language | the Kotlin 2.2 subset: what a new Android project compiles | TGT5 |
| Language version and API version | 2.2 | TEST3 |
| JVM floor | JDK 21 | TGT5 |
| Android floor | API 34 | TGT5, R1-046 |
| Unicode tables | 15.0 (the oldest version of all floors) | G10, point 4 |
| JVM bytecode | `-jvm-target 21` | CD-kotlin-1 |
| kotlinx.coroutines | 1.10.2, only when the program uses async | TGT5, TGT6 |

The bytecode target is the JVM floor, so a build on a newer JDK still runs on JDK 21. (CD-kotlin-1)

### 2.2 The flags of generated code

Generated code compiles with no warning under these flags (TEST3; `../toolchain/ir.md`, section 10.3):

```text
-language-version 2.2 -api-version 2.2 -Werror -jvm-target 21
```

`-progressive` is not set: kotlinc warns when the language version is below its own, and `-Werror` makes that warning an error (TEST3). In Gradle the same settings are `languageVersion`, `apiVersion`, `allWarningsAsErrors` and `jvmTarget` of `compilerOptions`; the project sets them, and the compiler never edits a build file (G7).

Each module file and each runtime file starts with the file-level `@Suppress` list of section 15.7. The list holds only diagnostic names that kotlinc 2.4.10 reports for a printed form, and the names that the decisions require.

### 2.3 What generated code never uses

Generated code never uses:

1. a `data class`, for any type (VAL10; section 15.2);
2. a Kotlin string template (`"$x"`, `"${x}"`) or `+` and `+=` on strings: text is built with `StringBuilder.append` (TGT5, STR4);
3. `println`, `print`, `System.out.println` or any write that chooses an encoding or a line end of the platform (`../language/numbers-and-text.md`, section 13.2);
4. `kotlin.Result`, `runCatching`, `Any.toString()` of a Canoa value, `equals` or `compareTo` of a value that can hold a `Double` (VAL10; section 15.3);
5. `lateinit`, `lazy { }`, `by` delegation, `object` declarations of user types, `@JvmInline value class`, `Sequence`, `Regex`, reflection (the runtime uses reflection only in the terminal test of section 11.2);
6. an API that needs `@OptIn`, an experimental feature, or a feature above the language version 2.2;
7. `Char` for a Canoa `char`: a `char` is an `Int` code point (section 4);
8. the native `round` of `kotlin.math` (`../language/numbers-and-text.md`, section 6.1);
9. `!!` on a value that is not proved present, and any `!!`, `?:` or `== null` on a value whose type is a type parameter (R4-001; section 7.7);
10. kotlinx.coroutines when the program does not use async (TGT5);
11. a call of `kotlin.system.exitProcess` outside the runtime.

## 3. Files, packages and names

### 3.1 Output layout and the path rule

`<out>` is the output folder of the Kotlin target, which PRJ1 wires into the Gradle source set. Step 7 writes these files:

| File | Package | Content | When |
| --- | --- | --- | --- |
| `<out>/<p>.kt` | `<base>.<q>` | the module file of the module with path `p` | always |
| `<out>/cn_rt.kt` | `<base>` | the runtime (section 12) | always |
| `<out>/cn_rt_async.kt` | `<base>` | the async part of the runtime (section 10) | when the program uses async |
| `<out>/cn_rec.kt` | `<base>` | the inline record types of PRJ7 | when a module uses one |
| `<out>/.canoa-manifest.json` | | the list of written files (PRJ6) | always |

The path rule (MOD5; CD-kotlin-2):

1. The module path `p` is the path of the source file under `src/main/canoa/`, with `/` between parts and without `.cn`.
2. In each part of `p`, every `-` becomes `_`. Two modules whose paths are then equal are an error of MOD5, so the rule is injective.
3. The file is `<out>/` followed by `p` and `.kt`. The file `todo/model-store.cn` gives `<out>/todo/model_store.kt`.
4. The package `<base>.<q>` takes the parts of `p` in order, joined by `.`. A part that is a Kotlin keyword (section 3.4) is written in backticks: `todo/in.cn` gives the package ``<base>.todo.`in` ``. kotlinc 2.4.10 compiled and ran ``package dev.example.app.`in`.forms``.
5. A module path never starts with the reserved prefix (MOD5), so no module file is `cn_rt.kt`, `cn_rt_async.kt` or `cn_rec.kt`, and no module package is `<base>` itself.

A file is written only when its bytes change (PRJ6). Two output roots in one Gradle module are a configuration error (TGT6).

### 3.2 The head of a file

A module file starts with exactly these lines, in this order:

```kotlin
// Generated by canoa from src/main/canoa/shapes.cn. Do not edit.
@file:JvmName("CnFile")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN")

package dev.example.app.shapes

import dev.example.app.*
```

1. The first line is the header line of PRJ6, with the source path from the project root.
2. `@file:JvmName("CnFile")` names the JVM class of the top-level functions. Each module is its own package, so the class `<base>.<q>.CnFile` is unique, and the reserved prefix keeps it apart from every user type. Without it a user type `ShapesKt` would clash with the class of `shapes.kt`. (CD-kotlin-3)
3. The `@Suppress` list is the list of section 15.7.
4. One empty line, the `package` line, one empty line.
5. The import of the runtime: `import <base>.*`. A star import has a lower priority than a declaration of the package and than an explicit import, and a higher one than the default imports of Kotlin. So the runtime type `Result` hides `kotlin.Result`, and a user name of the module is never hidden by a runtime name. kotlinc 2.4.10 compiled the shared sample (section 16) with this import. (CD-kotlin-4)
6. The imports of Canoa modules, one line `import <base>.<q>.<name>` for each `ImportName` of `FileIr::imports`, in the order of that list (`../toolchain/ir.md`, section 11.3, step 12). Section 3.7 lists the places where the printer writes a declaration name.
7. The foreign imports of the module (FFI4): `import java.io.File`, or `import java.io.File as JFile` for `import { File as JFile } from "java.io"` (`../language/interop.md`, section 5).
8. One empty line, then the items.

The runtime files start in the same way, with `@file:JvmName("CnRt")` and `@file:JvmName("CnRtAsync")`, and with no import of `<base>.*`. `cn_rec.kt` has `@file:JvmName("CnRec")`.

Kotlin reports no unused import, so the star import is written in every module file.

### 3.3 The start of each item

Before each top-level item, and before each function inside a type, the printer writes the position comment `// <path>:<line>` of `../toolchain/ir.md`, section 12.3 (CD-architecture-45). `<path>` is the path of the source file under `src/main/canoa/` (`shapes.cn`, `todo/model.cn`). A doc comment of the source follows the position comment as a KDoc `/** ... */`. The text of an attribute `@kotlin(...)` follows on its own line (`../language/interop.md`, section 8), then the modifiers.

The visibility modifier of a printed item (CD-kotlin-5):

| `Vis` of the IR | Kotlin modifier |
| --- | --- |
| `Private` | `private` |
| `Export` | none; `internal` for a function with `Func::kotlin_inline` |
| `Public` | none (the native entry of section 5.10) |

A Kotlin `public` inline function cannot call a `private` function: kotlinc 2.4.10 gave "public-API inline function cannot access non-public-API function". An `internal inline fun` can call one, and other modules of the same Gradle module still call it. So an `Export` function with the inline mark is `internal` (section 15.6).

### 3.4 Kotlin keywords (issue 33)

A Canoa name, a field name, a member name or a part of a module path that is one of these words is written in backticks at its declaration and at every use, also at a member access (MOD5, R1-033):

```text
as break class continue do else false for fun if in interface is null object
package return super this throw true try typealias typeof val var when while
```

These are the hard keywords of Kotlin 2.2. The soft keywords and the modifier keywords (`by`, `catch`, `data`, `field`, `inline`, `open`, `value`, ...) are legal names in every place where the printer writes a name, so they take no backticks. A positional record construction writes no field name (section 7.10); a named argument of a construction takes the backticks too. kotlinc 2.4.10 compiled `` class Event(var `object`: String, var `when`: Long) ``, `` Event(`when` = 2L, `object` = "o") `` and `` e.`object` = "p" ``.

### 3.5 Fixed Kotlin names

The printer writes these Kotlin names with no package:

```text
Any Array ArrayList Boolean Byte ByteArray Double Float Int LinkedHashMap
LinkedHashSet List Long Map MutableList MutableMap MutableSet Nothing Set
Short String StringBuilder UByte UInt ULong Unit UShort
java kotlin maxOf minOf mutableListOf run
```

A declaration of the package, or an explicit import, hides a default import of Kotlin. A Canoa type `List` in a module would then turn every `List<...>` of the printed module into the user type. A function name is safe when its parameters do not fit the call: kotlinc 2.4.10 took the standard `run`, `mutableListOf` and `minOf` beside user functions `run()`, `mutableListOf()` and `minOf(x: String)` with other parameters. A user function with parameters that fit a printed call would take the call.

So the name table of Kotlin writes a Canoa name that is equal to a fixed Kotlin name as `cn_` followed by the name: a type `List` is `cn_List`, a function `run` is `cn_run`, a local `minOf` is `cn_minOf`. A user name never starts with the reserved prefix, so `cn_List` meets no user name, and no fixed name holds `_`, so it meets no made name of section 3.6. This holds for top-level names and for locals. It does not hold for a field or a member name, which the printer writes only after a receiver. (CD-kotlin-6)

A `public` declaration with such a name keeps the native name `cn_<name>` in its native API. Section 18 reports this as a problem of MOD5.

### 3.6 Made names

The printer writes no name of its own (`../toolchain/ir.md`, section 12.5; CD-ir-1). The Kotlin spelling of each made name keeps the canonical spelling of `../toolchain/ir.md`, section 12.5, with one exception, the start function:

| Name | Kotlin spelling |
| --- | --- |
| a temporary `Temp { prefix, n }` | `cn_t<n>`; `cn_i<n>` for the scratch index of role `i`; `cn_s<n>` for the string of a code-point loop |
| a made label | `cn_l<n>` |
| a derived function | `cn_copy_<T>`, `cn_eq_<T>`, `cn_cmp_<T>`, `cn_show_<T>`, `cn_jsonw_<T>`, `cn_jsonr_<T>`; `cn_<kind>_<n>` for a structural type |
| a default of a parameter or a field | `cn_default_<func>_<index>`, `cn_default_<Owner>_<func>_<index>`, `cn_default_<Ty>_<field>` |
| an append form | `cn_<func>_into`; `cn_show_<T>_into`; a member `cn_<func>_into` of the type for a method |
| a holder and its fields | the class `cn_holder_<func>` or `cn_holder_<Owner>_<func>`; the fields `result` and `p<i>` |
| the buffer parameter of an append form | `cn_out` |
| a pattern parameter, a pattern cell, a conversion | `cn_arg<index>`, `cn_state_<first>`, `cn_from<n>` |
| a hidden parameter | `cn_p<i>_<k>`, with `k` in `copy`, `eq`, `cmp`, `show`, `jsonw`, `jsonr`, `list`; `i` counts from 0 |
| the start function | `cnMain` (CD-execution-8); the start function of a test program is `cnTestMain` (CD-kotlin-7) |
| the body of a `public` function | `cn_b_<name>` |
| a lazy cell and its access | `cn_cell_<x>`, `cn_get_<x>` |
| a check line, a wrapper of a host function | `cn_check_<name>`, `cn_x_<name>` |
| an inline record type | `CnRec_<f1>_<f2>...` of PRJ7 |
| names that a printed form adds in its own scope | `cn_v`, `cn_o`, `cn_e`, `cn_k`, `cn_a`, `cn_a<i>`, `cn_f<i>` |

So the derived copy of `Member` is `cn_copy_Member`, and its function reference is `::cn_copy_Member`. A hidden parameter is `cn_p0_copy`, never a camel-case form (L9). A `data class` `copy()` is shallow, so it is never the derived copy (TGT5).

The runtime names are camel case: `cnIntAdd`, `CnTrap`, `cnIntIn`, `cnCharIn`, `CnError`, `CnTuple2`. Section 12 lists them all.

### 3.7 Where the printer writes a declaration name

The import set of `../toolchain/ir.md`, section 11.3, step 12 (V17) must equal the set of Canoa names of other modules that the printed text writes. The Kotlin printer writes the name of a declaration of another module in these places, and only there (note 48):

1. the callee of a call, a function reference `::f`, and the function of an `Arg::Default`;
2. a `Root::State`: a read or a write of a plain top-level binding, and `cn_get_<x>` of a lazy cell or of a part of a pattern cell;
3. a hidden argument, and an entry of `copy_fns`: `::cn_copy_T`, `::cn_eq_T`, `::cn_cmp_T`, `::cn_show_T`, `::cn_jsonw_T`, `::cn_jsonr_T`, and the default functions that a JSON reader calls;
4. a type: of a local, a parameter, a result, a type argument, a field, a holder, a cast `as T.V` and a type test `is T.V`;
5. a record construction `T(...)` and a variant construction `T.V(...)`;
6. a `when` arm on a variant, `is T.V ->` and `T.V ->`;
7. a static function `T.f(...)` and an enum constant `T.V`.

A variant is written after its type (`Shape.Circle`), so only the type is imported. The runtime names come from the star import and are never in the set.

### 3.8 The project files of step 7

1. **The runtime files** of section 12, in `<out>`.
2. **`cn_rec.kt`** (PRJ7). Each inline record type of the build unit is one class `CnRec_<f>_<g><A, B>` in the package `<base>`, with one type parameter for each field, in the order of the fields written in the type. Every `_` of a field name is written `_0` (PRJ7). The class has the form of a record class (section 5.1), with the derived functions of each kind as generic functions that take the hidden parameters of section 6.6. On Kotlin the JSON codec of a shape is not in this file: it is a private item of each module that uses it (`../toolchain/ir.md`, section 12.3; TOOL2, L11).
3. **The manifest** `.canoa-manifest.json` of PRJ6.
4. **The Gradle wiring** (PRJ1). One Gradle task class runs `canoa build --target kotlin`. On the JVM its output folder is added with `kotlin.sourceSets.main.kotlin.srcDir(...)` from the task output (`generatedKotlin.srcDir` in PRJ1); on Android with `addGeneratedSourceDirectory` of the variant API. [next]: the Gradle plugin `org.canoalang.canoa` writes this wiring.
5. **The coroutines line.** When the program uses async and the manifest of the module does not list kotlinx.coroutines, `canoa check` reports the line to add (TGT6):

```text
implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
```

## 4. Type mapping

`T'` is the Kotlin type of `T`. The column "Speed form" applies when `options.primitive_lists` is on (`../toolchain/ir.md`, section 3.3); else the plain form applies.

| Canoa type | Kotlin type | Speed form | Notes |
| --- | --- | --- | --- |
| `bool` | `Boolean` | | |
| `int` | `Long` | | the range -(2^53 - 1) to 2^53 - 1 (NUM1) |
| `float` | `Double` | | IEEE operators only on the static type `Double` (VAL10) |
| `i8`, `i16`, `i32`, `i64` | `Byte`, `Short`, `Int`, `Long` | | |
| `u8`, `u16`, `u32`, `u64` | `UByte`, `UShort`, `UInt`, `ULong` | | |
| `f32` | `Float` | | |
| `char` | `Int` | | a Unicode scalar value, never `Char` |
| `string` | `String` | | valid UTF-16 (STR1) |
| `Bytes` | `ByteArray` | | shared: never changed after it is made (`../language/numbers-and-text.md`, section 12) |
| `void` | `Unit` | | also as a type argument |
| `never` | `Nothing` | | |
| `T?` | `T'?` | | one `null` (TYP4) |
| `T[]` | `MutableList<T'>`, made as `ArrayList` | `CnLongList` for `int`, `CnDoubleList` for `float`, `CnBoolList` for `bool`, `CnIntList` for `char` and `i32`, `CnByteList` for `i8`, `CnShortList` for `i16`, `CnUByteList` for `u8`, `CnUShortList` for `u16`, `CnUIntList` for `u32`, `CnULongList` for `u64`, `CnFloatList` for `f32` | section 15.4; `i64[]` takes `CnLongList` |
| `char[]` | `MutableList<Int>` | `CnIntList` | L6; section 15.4 |
| `Map<K, V>` | `MutableMap<K', V'>`, made as `LinkedHashMap` | | insertion order (TGT5) |
| `Set<T>` | `MutableSet<T'>`, made as `LinkedHashSet` | | insertion order (TGT5) |
| `[A, B]` to `[A, B, C, D, E, F]` | `CnTuple2<A', B'>` to `CnTuple6<...>` | | fields `v0` to `v5`, `val` (TYP3: a tuple is replaced as a whole); more than six elements is an error (TGT4) |
| a named record `T` | the class `T` | | section 5.1 |
| an inline record type `{ a: A, b: B }` | `CnRec_a_b<A', B'>` | | PRJ7; section 3.8 |
| an enum without payload | the `enum class` | | section 5.2 |
| an enum with payload | the `sealed interface` and one class for each variant | | section 5.2 |
| an enum with raw values | the `enum class` with the field `raw` | | section 5.2 |
| a generic type `Box<T>` | `Box<T'>` | | invariant type parameters |
| a type parameter `T` | `T`, with no bound | | R4-002: no `: Any` bound; the hidden parameters of section 5.6 |
| `(a: A, b: B) => R` | `(A', B') -> R'` | | parameter names are kept: `(item: T) -> Double` |
| `async (a: A) => R` | `suspend (A') -> R'` | | |
| `Task<T>` | `CnTask<T'>` | | runtime, async part (section 10) |
| `Result<T, E>` | `Result<T', E'>` | | the sealed interface of the runtime, with `Result.Ok<T, E>` and `Result.Err<T, E>` |
| `Error` | `CnError` | | runtime; fields `name` and `message` |
| `Range` | `LongProgression` | | `a..<b` is `(a until b)`, `a..=b` is `(a..b)` |
| `TextWriter` | `StringBuilder` | | STR4 |
| `json.Value` | `CnJsonValue` | | runtime sealed interface with the variants of `../language/prelude-and-std.md`, section 17.7 |
| `JsonError` | `CnJsonError` | | runtime; fields `message` and `path` |
| `http.Headers`, `http.Request`, `http.Response`, `http.HttpError` | `CnHeaders`, `CnRequest`, `CnResponse`, `CnHttpError` | | runtime; the types and helpers only (STD4) |
| an `extern type` `View` | `View`, declared `typealias View = <the native type>` | | section 5.8 |
| a foreign value (FFI5a) | none | | a foreign value comes only from a `ts:` import; it never reaches the Kotlin printer |

**Signatures of Canoa functions.** Inside Canoa code every array is `MutableList<T'>` (or its list class), every map `MutableMap<K', V'>` and every set `MutableSet<T'>`, also for a read-only parameter. Canoa code makes them as `ArrayList`, `LinkedHashMap` and `LinkedHashSet` (TGT5), so the order of insertion holds for every value that Canoa makes. So any array value can be passed to any array parameter with no conversion, and an `&` map from native code is changed in place. The read-only types `List`, `Map` and `Set` appear only at the native boundary: in the native entry of a `public` function and in an `extern fn` (`../language/interop.md`, section 9.2). A map that native code makes keeps the iteration order of its own class. (CD-kotlin-9)

**Optional values.** `T'?` of a type that is already nullable is the same type. A type parameter `T` can be bound to an optional type when it is outside `Q(d)` (`../language/types-and-checking.md`, section 10.4), so generated code never tests a value of the type `T` against `null` (R4-001), except in a derived JSON writer (`IsNull`, section 6.5).

## 5. Declarations

### 5.1 Records

A record is a class with one `var` property for each field, in the order of the type, all in the primary constructor. It has no default arguments: a literal passes every field (`../toolchain/ir.md`, section 10.2.7). (TGT5)

```canoa
// todo.cn
let lastId = 0

fn nextId(): int {
  lastId += 1
  return lastId
}

export type Todo = { id: int = nextId(), title: string, done: bool = false, note?: string }
```

```kotlin
// todo.cn:2
private var lastId: Long = 0L

// todo.cn:4
private fun nextId(): Long {
    lastId = cnIntAdd(lastId, 1L)
    return lastId
}

// todo.cn:9
class Todo(var id: Long, var title: String, var done: Boolean, var note: String?) {
    override fun equals(other: Any?): Boolean = other is Todo && cn_eq_Todo(this, other)

    override fun hashCode(): Int {
        var h = 0
        h = 31 * h + id.hashCode()
        h = 31 * h + title.hashCode()
        h = 31 * h + done.hashCode()
        h = 31 * h + (note?.hashCode() ?: 0)
        return h
    }

    fun cnIn() {
        cnIntIn(id)
    }
}

// todo.cn:9
fun cn_default_Todo_id(): Long {
    return nextId()
}

// todo.cn:9
fun cn_default_Todo_done(): Boolean {
    return false
}
```

The derived items of `Todo` follow the default functions (section 6). Every field default has a hidden function in the declaring module, with the visibility of the type, `Export` in place of `Public` (CD-ir-19).

**`equals` and `hashCode`** (TGT5; CD-kotlin-8):

1. A class of a record or of a variant whose type is `Equatable` (TYP7) and has no type parameter gets both members. Any other class gets neither, and its `equals` is the identity of the JVM. A generic class cannot reach the equality of its type arguments, which only the hidden parameters carry (section 5.6).
2. `equals` is `override fun equals(other: Any?): Boolean = other is T && cn_eq_T(this, other)`, where `T` is the record type, or the enum type for a variant class. So it has the meaning of Canoa `==` (VAL10: IEEE on floats).
3. `hashCode` starts with `var h = <k>`, where `k` is the index of the variant in declaration order, and 0 for a record. For each field in order whose type is `bool`, `int`, a fixed-width whole number, `char`, `string`, an enum without payload, or an optional of one of these, it adds `h = 31 * h + f.hashCode()`, or `h = 31 * h + (f?.hashCode() ?: 0)` for an optional. It returns `h`. With no such field the member is `override fun hashCode(): Int = <k>`.
4. Other fields are left out of the hash, because their native hash does not follow Canoa equality: `0.0 == -0.0` in Canoa, and `Double.hashCode` differs for them. Equal values still have equal hashes, which is the JVM contract. No Canoa code calls either member (TGT5).

The member `cnIn()` checks the fields of a value that enters from native code (section 5.10). The class has it because the field `id` is an `int`.

### 5.2 Enums

An enum without payload is an `enum class`. Its constants keep the variant names, one on each line, and the last one ends with `;` only when a member follows.

```canoa
enum Mode {
  On,
  Off,
}
```

```kotlin
// modes.cn:1
enum class Mode {
    On,
    Off
}
```

An enum with raw values (SYN5) is an `enum class` with the property `raw`, of the type `String` or `Long`. `Align.from(raw)` and `Align.all` are members of its companion object:

```canoa
enum Align: string {
  Left = "left",
  Right = "right",
}
```

```kotlin
// align.cn:1
enum class Align(@JvmField val raw: String) {
    Left("left"),
    Right("right");

    companion object {
        fun from(raw: String): Align? {
            return when (raw) {
                "left" -> Align.Left
                "right" -> Align.Right
                else -> null
            }
        }

        val all: MutableList<Align>
            get() = mutableListOf(Align.Left, Align.Right)
    }
}
```

`all` builds a new list at each read, because an array is not shared (VAL3).

An enum with payload is a `sealed interface`. Each variant is a class nested in it, with one `var` property for each payload field (TYP3: `var` payload fields). A variant with no payload is an `object` when the enum has no type parameter, and a class with no property when it has one. A generic enum gives its type parameters to every variant class, with no variance (CD-kotlin-10):

```canoa
export enum Shape {
  Circle(radius: float),
  Rect(width: float, height: float),
  Empty,
}

enum Tree<T> {
  Leaf(value: T),
  Empty,
}
```

```kotlin
// shapes.cn:1
sealed interface Shape {
    // shapes.cn:2
    class Circle(var radius: Double) : Shape {
        override fun equals(other: Any?): Boolean = other is Shape && cn_eq_Shape(this, other)

        override fun hashCode(): Int = 0
    }

    // shapes.cn:3
    class Rect(var width: Double, var height: Double) : Shape {
        override fun equals(other: Any?): Boolean = other is Shape && cn_eq_Shape(this, other)

        override fun hashCode(): Int = 1
    }

    // shapes.cn:4
    object Empty : Shape
}

// shapes.cn:7
private sealed interface Tree<T> {
    // shapes.cn:8
    class Leaf<T>(var value: T) : Tree<T>

    // shapes.cn:9
    class Empty<T> : Tree<T>
}
```

An `object` keeps the identity `equals`, which is Canoa equality for a value with no field. A variant is constructed as `Shape.Circle(2.0)`, `Shape.Empty`, `Tree.Leaf(x)` and `Tree.Empty<Long>()`; the printer writes the type arguments of a variant with no property, and Kotlin infers the others. A variant name equal to a fixed Kotlin name is written `cn_<name>` (section 3.5): inside the body of the interface a nested class `String` would hide `kotlin.String`.

`Result<T, E>` is the sealed interface of the runtime (section 12.2), so a module declares no `Result`. kotlinc 2.4.10 compiled `Result.Ok(item)` against the result type `Result<Item, CnError>`, and `is Result.Err` with no type arguments.

### 5.3 Type aliases and generic types

`type Name = string` is `typealias Name = String`, with the visibility modifier. A generic alias keeps its type parameters: `type Pairs<A> = A[]` is `typealias Pairs<A> = MutableList<A>`. A type alias whose right side is a record type is a record, not an alias (TYP2), so section 5.1 applies.

A generic record keeps its type parameters with no bound and no variance:

```canoa
export type Box<T> = { value: T }
```

```kotlin
// box.cn:1
class Box<T>(var value: T)
```

It has no `equals` and no `hashCode` (section 5.1, rule 1). Its derived functions are generic and take the hidden parameters of its type parameters (section 6.6).

### 5.4 Methods and static functions

The functions of `impl T` are printed inside the class or interface of `T`, after `equals`, `hashCode` and `cnIn`, in IR order. A function with `self` or `&self` is a member function. A function without `self` is a member of the `companion object` of `T`, which stands at the end of the body; a call is `T.f(...)`. The receiver `self` is printed as `this`. (CD-kotlin-11)

```canoa
export type Counter = { n: int }

impl Counter {
  fn zero(): Counter {
    return { n: 0 }
  }

  fn get(self): int {
    return self.n
  }

  fn bump(&self, by: int) {
    self.n += by
  }
}
```

```kotlin
// counter.cn:1
class Counter(var n: Long) {
    override fun equals(other: Any?): Boolean = other is Counter && cn_eq_Counter(this, other)

    override fun hashCode(): Int {
        var h = 0
        h = 31 * h + n.hashCode()
        return h
    }

    fun cnIn() {
        cnIntIn(n)
    }

    // counter.cn:8
    fun get(): Long {
        return this.n
    }

    // counter.cn:12
    fun bump(by: Long) {
        this.n = cnIntAdd(this.n, by)
    }

    companion object {
        // counter.cn:4
        fun zero(): Counter {
            return Counter(0L)
        }
    }
}
```

A record is a native `&` binding, so `&self` changes the object itself. A call `c.bump(2)` is `c.bump(2L)`.

An `&self` method of a row 7 type (an enum, for example) has a store-back `self` (`../toolchain/ir.md`, section 11.4, row 7). Kotlin cannot assign `this`. When the body assigns `self`, the method starts with `var self = this`, and every use of `self` in the body is `self` (CD-kotlin-12). The method returns the new value, or a holder. The caller stores it back: `m.toggle()` is `val cn_t1 = m.toggle()` and `m = cn_t1` (row 7, points 2 to 4).

```canoa
enum Mode {
  On,
  Off,
}

impl Mode {
  fn toggle(&self) {
    self = self == .On ? .Off : .On
  }
}
```

```kotlin
// modes.cn:1
enum class Mode {
    On,
    Off;

    // modes.cn:7
    fun toggle(): Mode {
        var self = this
        self = if (self == Mode.On) Mode.Off else Mode.On
        return self
    }
}
```

A method of a generic type is a member, so it uses the type parameters of the class. A static function of a generic type is a generic function of the companion object, with the type parameters that the IR gives it. kotlinc 2.4.10 compiled `companion object { fun <T> of(x: T): Tree<T> }` in a generic sealed interface.

A member whose name is `equals`, `hashCode` or `toString` would meet a member of `Any`. The name table writes such a member name as `cn_` followed by the name: `fn toString(self)` is `fun cn_toString()`. A call writes the same name. (CD-kotlin-13)

### 5.5 Functions and parameters

A function is `fun`, with the modifier of section 3.3, the parameters, the result type and a block body. A result `void` has no result type. A parameter is printed by its mode (VAL5, VAL6):

| Parameter | Kotlin |
| --- | --- |
| read-only `x: T` | `x: T'` |
| owned `x: T` | `x: T'` |
| `&x: T` of a record, an array, a map, a set or a `TextWriter` (`MutRepr::Native`) | `x: T'`: the object itself |
| `&x: T` of another type (`MutRepr::StoreBack`) | `x: T'`; the function returns the value, or a holder (section 7.12) |
| `&s: string` (`MutRepr::Builder`) | `s: StringBuilder` |
| `x: T = d` | `x: T' = <d>`: the literal `lit`, or the call `cn_default_<f>_<i>()` (row 8 is `All` on Kotlin) |
| `x?: T` | `x: T'? = null` |
| `...xs: T[]` | `xs: MutableList<T'>`; the call passes one list (section 7.11) |
| a pattern parameter `{ a, b }: T` | `cn_arg<i>: T'`, then the bindings of section 7.2 at the start of the body |

A Kotlin parameter is a `val`. A store-back parameter that the body assigns is copied into a local of the same name as the first statement of the body (note 17):

```kotlin
fun bump(n: Long): Long {
    var n = n
    n = n + 1L
    return n
}
```

kotlinc 2.4.10 reports no warning for `var n = n`, also with no `@Suppress`; the name `NAME_SHADOWING` stays in the list of section 15.7 for the checkers that report it. The form needs no new name, so `../toolchain/ir.md`, row 7 needs no change for it (CD-ir-1).

A parameter of a function type whose `FnType` is only called is `crossinline` in an `inline fun` (section 15.6).

### 5.6 Generic functions and hidden parameters

A generic function keeps its type parameters with no bound (R3-001, R4-002). Each entry of `TypeParam::needs` adds one hidden parameter after the written parameters (FFI9; `../toolchain/ir.md`, section 8.5). The order: the copy functions in type-parameter order, then the constraint functions (each type parameter in order, its constraints in the written order), then the list factories. (note 12)

| Hidden parameter | Kotlin type | What a caller passes for a concrete type `X` |
| --- | --- | --- |
| `cn_p<i>_copy` | `(T) -> T` | `::cn_copy_X`; `::cnSame` for a plain type, a shared type and an `extern type` (VAL3) |
| `cn_p<i>_eq` | `(T, T) -> Boolean` | `::cn_eq_X`; for `float` `::cnEqFloat`, for `f32` `::cnEqF32`; for every other type of the prelude with `==` `::cnEqSame` |
| `cn_p<i>_cmp` | `(T, T) -> Long` | `::cn_cmp_X`; `::cnFloatCompare`, `::cnF32Compare`, `::cnStrCompare`, and `::cnCmpSame` for `bool`, `char` and the whole-number types |
| `cn_p<i>_show` | `(StringBuilder, T) -> Unit` | `::cn_show_X_into`; `::cnShowInt`, `::cnShowFloat`, `::cnShowBool`, `::cnShowChar`, `::cnShowString` and the functions of section 12.4 for the other prelude types |
| `cn_p<i>_jsonw` | `(CnJsonWriter, T) -> Unit` | `::cn_jsonw_X`, or the runtime writer of the prelude type |
| `cn_p<i>_jsonr` | `(CnJsonReader) -> T` | `::cn_jsonr_X`, or the runtime reader of the prelude type |
| `cn_p<i>_list` | `() -> MutableList<T>` | `::ArrayList`; with the speed form, the list class of section 15.4 for a primitive element: `::CnLongList` |

The list factory exists only where `../toolchain/ir.md`, section 8.5, rule 3, puts it: for every type parameter when `options.primitive_lists` is on, and for a `public` generic function and a generic `extern fn` also when it is off. In the plain form a private or `export` generic function has no list factory, and the empty literal of a type that holds a type parameter is `ArrayList<T>()`.

A caller that passes its own hidden parameter on writes its name (`item` is `None`). A structural type argument passes its numbered item: `::cn_copy_3`. A hidden parameter of a generic type argument is a lambda that passes the hidden functions of its own arguments: for `Box<int>` in the plain form, `{ cn_v: Box<Long> -> cn_copy_Box(cn_v, ::cnSame) }`.

```canoa
fn dedupe<T extends Equatable>(xs: T[]): T[] {
  let out: T[] = []
  for (const x of xs) {
    if (!out.includes(x)) {
      out.push(x)
    }
  }
  return out
}
```

```kotlin
// dedupe.cn:1
private fun <T> dedupe(xs: MutableList<T>, cn_p0_copy: (T) -> T, cn_p0_eq: (T, T) -> Boolean): MutableList<T> {
    var out: MutableList<T> = ArrayList<T>()
    for (x in xs) {
        if (!cnArrIncludes(out, x, cn_p0_eq)) {
            out.add(cn_p0_copy(x))
        }
    }
    return out
}
```

A call is `dedupe(names, ::cnSame, ::cnEqSame)` for `string[]`. `out.push(x)` stores a part of a read-only parameter, so the store is `copy(param-stored)` (VAL4). `out` is changed in place, so it is a `var` (`Local::changed`, `../toolchain/ir.md`, section 11.3). With the speed form the function has the parameter `cn_p0_list: () -> MutableList<T>` after `cn_p0_eq`, the empty literal is `cn_p0_list()` (TGT5), and the call adds `::ArrayList`.

**TYP4 members in generic code** (R3-001, note 5). A prelude member that returns `X?` for an element type `X` (TYP4: `at`, `first`, `last`, `find`, `pop`, `shift`, `get`, `min`, `max`, `ok`, `err`) is printed as the native member or the runtime function of section 13, which gives one `null` for "absent" and for "a `null` element". A dropped value of such a call is printed with no flatten. Generic code gets no bound, no hidden parameter and no type test for these members.

**R4-001.** In code from a source body, the printer writes no `== null`, `!= null`, `?:` or `!!` on a value whose type is a type parameter `T`. A test on a value of the type `U?` is the native test `x == null` or `x != null`, and `a ?? b` on it is `a ?: b`. A proved unwrap of a value of the type `Optional(Param(i))` is `x as T` (`../toolchain/ir.md`, section 12.4). `UNCHECKED_CAST` is in the list of section 15.7, because kotlinc 2.4.10 reports "unchecked cast of 'T?' to 'T'".

### 5.7 Top-level bindings

A top-level binding is a plain binding or a lazy cell (VAL8; `../language/execution.md`, sections 4.1 and 4.7). The forms (CD-execution-21, note 8):

| Binding | Kotlin text |
| --- | --- |
| a plain `const` of `int`, `float`, `bool` or `string` | `const val limit: Long = 10L` |
| a plain `const` of another type | `val origin: Point = Point(0L, 0L)` |
| a plain `let` | `var hits: Long = 0L` |
| a lazy cell `x` (a `const` or a `let`) | `private val cn_cell_x: CnCell<T'> = CnCell { <init> }`, and the access property `cn_get_x` below |
| a pattern binding over a plain cell | each name is a plain binding with its part of the value |
| a pattern binding over a lazy cell | `private val cn_state_<first>: CnCell<T'> = CnCell { <init> }`, and one access property `cn_get_<x>` for each name `x` |

The visibility modifier of section 3.3 is written before `const val`, `val` and `var`. A use inside the declaring module goes through the cell: a read is `cn_cell_x.get("x")`, a write is `cn_cell_x.set("x", v)`. `CnCell` runs the table of `../language/execution.md`, section 4.2 (section 11.6). `<name>` in a trap line is the name of the binding as written, so each use passes it.

**The access property** (`../toolchain/ir.md`, section 12.5; note 51). The access to a lazy name `x` is a top-level property `cn_get_x` with a getter, and with a setter for a `let`. Another module reads it as `cn_get_x` and writes it as `cn_get_x = v`. Its visibility is the visibility of `x`. (CD-kotlin-14)

```canoa
// config.cn
export const limit = 10
export let hits = 0
export let names = loadNames()
export const [lo, hi] = bounds()
```

```kotlin
// config.cn:2
const val limit: Long = 10L

// config.cn:3
var hits: Long = 0L

// config.cn:4
private val cn_cell_names: CnCell<MutableList<String>> = CnCell { loadNames() }

var cn_get_names: MutableList<String>
    get() = cn_cell_names.get("names")
    set(v) {
        cn_cell_names.set("names", v)
    }

// config.cn:5
private val cn_state_lo: CnCell<CnTuple2<Long, Long>> = CnCell { bounds() }

val cn_get_lo: Long
    get() = cn_state_lo.get("lo").v0

val cn_get_hi: Long
    get() = cn_state_lo.get("hi").v1
```

A write of a part of a pattern over a lazy `let` sets the part: for a record pattern `set(v) { cn_state_a.get("a").a = v }`; for a tuple pattern the setter stores a new tuple, because a tuple is replaced as a whole (TYP3): `set(v) { val cn_v = cn_state_a.get("a"); cn_state_a.set("a", CnTuple2(v, cn_v.v1)) }`.

In another module, with `import dev.example.app.config.hits` and `import dev.example.app.config.cn_get_names`:

```kotlin
hits = cnIntAdd(hits, 1L)
cn_get_names.add("new")
cn_get_names = ArrayList()
```

A plain binding of another module is imported by its name and read and written by its name: Kotlin allows an assignment to an imported top-level `var`.

**The thread check** (FFI10; `../language/execution.md`, section 4.8). In a build with the mode `--debug`, which only the Kotlin printer reads (`../toolchain/ir.md`, section 12.1), a plain `let` gets accessors that test the thread, and each lazy cell is made with the check on:

```kotlin
var hits: Long = 0L
    get() {
        cnThread()
        return field
    }
    set(v) {
        cnThread()
        field = v
    }

private val cn_cell_names: CnCell<MutableList<String>> = CnCell(true) { loadNames() }
```

So every use is tested, and the text of a use does not change with the build mode. A plain `const` has no test (CD-execution-22). (CD-kotlin-15)

### 5.8 `extern fn` and `extern type`

The forms of FFI2 and `../language/interop.md`, sections 3.2 to 3.10. The sample module `device.cn`:

```canoa
extern fn deviceName(): string
extern fn share(title: string, tags: string[]): bool
extern fn nowMs(): int {
  kotlin`System.currentTimeMillis()`
}
extern fn readSetting(key: string): Result<string, Error>
extern async fn loadNote(id: int): string?
extern fn first<T>(xs: T[]): T?
extern type Path { kotlin`java.nio.file.Path` }

export fn greeting(): string {
  const tags = ["canoa", "demo"]
  if (share(deviceName(), tags)) {
    return `${deviceName()} at ${nowMs()}`
  }
  return deviceName()
}
```

The hand-written host file of the project, in the package `<base>` (`../language/interop.md`, section 3.2):

```kotlin
package dev.example.app

fun deviceName(): String = "pixel"

fun share(title: String, tags: List<String>): Boolean = title != "" && tags.isNotEmpty()

fun readSetting(key: String): String = if (key == "port") "8080" else throw IllegalStateException("no key " + key)

suspend fun loadNote(id: Long): String? = if (id > 0L) "note" else null

fun <T> first(xs: List<T>, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): T? = if (xs.isEmpty()) null else cn_p0_copy(xs[0])
```

The module file, after its head (section 3.2):

```kotlin
import dev.example.app.deviceName
import dev.example.app.first
import dev.example.app.loadNote
import dev.example.app.readSetting
import dev.example.app.share

// device.cn:1
private val cn_check_deviceName: () -> String = ::deviceName

// device.cn:2
private val cn_check_share: (String, List<String>) -> Boolean = ::share

// device.cn:3
private fun nowMs(): Long = cnIntIn(System.currentTimeMillis())

// device.cn:6
private val cn_check_readSetting: (String) -> String = ::readSetting

// device.cn:6
private fun cn_x_readSetting(key: String): Result<String, CnError> = try {
    Result.Ok<String, CnError>(readSetting(key))
} catch (e: Exception) {
    Result.Err<String, CnError>(cnError(e))
}

// device.cn:7
private val cn_check_loadNote: suspend (Long) -> String? = ::loadNote

// device.cn:8
private fun <T> cn_check_first(xs: List<T>, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): T? = first(xs, cn_p0_copy, cn_p0_list)

// device.cn:9
private typealias Path = java.nio.file.Path

// device.cn:11
fun greeting(): String {
    val tags: MutableList<String> = mutableListOf<String>("canoa", "demo")
    cnFlush()
    val cn_t1: String = deviceName()
    cnFlush()
    if (share(cn_t1, tags)) {
        cnFlush()
        val cn_t2: String = deviceName()
        cnFlush()
        return StringBuilder(36).append(cn_t2).append(" at ").append(nowMs()).toString()
    }
    cnFlush()
    return deviceName()
}
```

Rules:

1. **Host form.** Each module file that calls a host function imports it: one line `import <base>.<name>` for each host function that the file calls, after the Canoa imports, in the byte order of the names (CD-interop-2). The declaring module writes the check line `private val cn_check_<name>: <function type> = ::<name>` (CD-interop-5), with the native types of FFI9 (`../language/interop.md`, section 9.2): a read-only `T[]` is `List<T'>`, an `&` array is `MutableList<T'>`, an `&` of a row 7 type has the store-back form of section 7.12. A host function with other parameter types or another result is an error of kotlinc at the check line (FFI11).
2. **Async.** An `extern async fn` is `suspend`: the check line is `private val cn_check_<name>: suspend (<A'>) -> <R'> = ::<name>`, and the inline form is `private suspend fun <name>(...): R' = text`.
3. **Generic.** A generic `extern fn` takes the copy function and the list factory of each type parameter, also in the plain form (FFI9; `../toolchain/ir.md`, section 8.5, rule 3). Kotlin has no generic function value, so the check is the private generic function `cn_check_<name>` that is never called (CD-interop-4). A call passes the hidden arguments: `first(names, ::cnSame, ::ArrayList)` for `string[]`.
4. **Inline form.** The generated function is `fun <name>(<params>): R' = text`, with the visibility modifier of section 3.3. When the result needs the entry conversion of section 5.10, the text stands inside it: `= cnIntIn(text)` for `int`, `= cnCharIn(text)` for `char` (TGT5, FFI2). The text is printed byte for byte (FFI3).
5. **`Result<T, Error>`** (ERR5). The host form gets the wrapper `cn_x_<name>` with the visibility of the `extern fn` (CD-interop-6); every call of the `extern fn` calls the wrapper. The inline form has the same `try` around the text inside its own function. `cnError(e)` throws `e` again when it is a `CnTrap` or a `CancellationException`, and otherwise makes the `CnError` of section 12.3; so the two tests of `../language/interop.md`, section 3.7, rules 3 and 4, stand in one place (CD-kotlin-16). The `catch` of `Exception` never takes a `VirtualMachineError`, so a limit passes (ERR3, point 3).
6. **The call.** A call of an `extern fn` is a plain call of the host function, the generated function or the wrapper. The entry conversion of a host-form result stands around the call: `cnIntIn(hostCount())` (FFI2; section 5.10).
7. **The flush.** `$Flush()` of `../toolchain/ir.md`, section 10.2.6, is the statement `cnFlush()`. Lowering puts it before the statement that holds the call, after the hoists of CD-ir-43, so `deviceName()` is hoisted out of the argument list of `share`. `cnFlush()` is one length test when the buffer is empty, and on another thread than the isolate it does nothing (section 12.2).
8. **`extern type`.** `typealias <Name> = <entry>`, at the top level of the file, with the visibility modifier of section 3.3 (CD-interop-9). A value of the type is a handle: a store prints the value itself (`../toolchain/ir.md`, section 8.1, rule 5).
9. A host function that throws for an `extern fn` whose result is not `Result<T, Error>` gives the trap `foreign exception` at the boundary that catches it (ERR5; section 11.3).

kotlinc 2.4.10 compiled this module, the host file and a caller with the TEST3 flags, with no warning; `greeting()` gave `pixel at <time>`, `cn_x_readSetting("color")` gave `Err` with the name `IllegalStateException` and the message `no key color`, and `first(names, ::cnSame, ::ArrayList)` gave `a`.

### 5.9 Top-level raw blocks

A top-level `kotlin` raw block (FFI3) is printed into the module file after the imports and before the generated items, in source order, after its position comment (`../language/interop.md`, section 4.2, rule 3). The text is printed byte for byte. A raw block of another target prints nothing.

````canoa
kotlin```
fun clamp01(x: Double): Double = if (x < 0.0) 0.0 else if (x > 1.0) 1.0 else x
```

extern fn opacity(level: float): float { kotlin`clamp01(level)` }
````

```kotlin
// todo.cn:1
fun clamp01(x: Double): Double = if (x < 0.0) 0.0 else if (x > 1.0) 1.0 else x

// todo.cn:5
private fun opacity(level: Double): Double = clamp01(level)
```

The declarations of a raw block are in the package of the module (MOD5). A raw declaration with a name that the module also declares, or with the reserved prefix, is an error of kotlinc (`../language/interop.md`, section 4.2, rule 6).

### 5.10 `public` declarations, the native entry and the recorded API

A `public` function is printed two times (CD-interop-37; `../toolchain/ir.md`, section 12.3): the **native entry** with the `public` name and the native signature of FFI9, and the **body** `cn_b_<name>`, which is the function itself. Canoa code calls the body.

```canoa
// todo.cn
public type Todo = { id: int, title: string, done: bool = false }

public fn summary(list: Todo[]): string {
  let done = 0
  for (const t of list) {
    if (t.done) {
      done += 1
    }
  }
  return `${done} of ${list.length} done`
}
```

```kotlin
// todo.cn:1
class Todo(var id: Long, var title: String, var done: Boolean) {
    override fun equals(other: Any?): Boolean = other is Todo && cn_eq_Todo(this, other)

    override fun hashCode(): Int {
        var h = 0
        h = 31 * h + id.hashCode()
        h = 31 * h + title.hashCode()
        h = 31 * h + done.hashCode()
        return h
    }

    fun cnIn() {
        cnIntIn(id)
    }
}

// todo.cn:3
fun summary(list: List<Todo>): String {
    try {
        val cn_a0: MutableList<Todo> = cnListIn(list)
        for (cn_e in cn_a0) cn_e.cnIn()
        return cn_b_summary(cn_a0)
    } catch (e: Exception) {
        throw cnEntryTrap(e)
    }
}

// todo.cn:3
fun cn_b_summary(list: MutableList<Todo>): String {
    var done: Long = 0L
    for (t in list) {
        if (t.done) {
            done = cnIntAdd(done, 1L)
        }
    }
    return StringBuilder(40).append(done).append(" of ").append(list.size.toLong()).append(" done").toString()
}
```

**The native entry** (CD-kotlin-17):

1. Its head is the head of the body with the native types of `../language/interop.md`, section 9.2: a read-only array, map and set is `List<T'>`, `Map<K', V'>` and `Set<T'>`; an `&` one is `MutableList<T'>`, `MutableMap<K', V'>` and `MutableSet<T'>`. It has the hidden parameters of all three groups (copy, constraints, list factories; FFI9 note 4) and no default value (CD-interop-47).
2. Its body is one `try`. In it, for each parameter in order:
   - a read-only collection is converted to the type of the body: `val cn_a<i> = cnListIn(x)`, `cnMapIn(x)`, `cnSetIn(x)`. These functions return the argument itself when it is a mutable JVM collection, and copy it when it is a read-only Kotlin collection (`emptyList()`), which no cast to `MutableList` accepts. When the element type holds a collection, a cast to the full type of the body follows: `cnListIn(rows) as MutableList<MutableList<Long>>`. A read-only parameter is never changed (VAL5), so the cast is safe;
   - the entry conversion of section 9.4 of that chapter runs on the parameter: the **check** below;
   - then `return cn_b_<name>(<the arguments>)`.
3. The `catch (e: Exception)` throws `cnEntryTrap(e)`: the exception itself when it is a `CnTrap` or a `CancellationException`, and else a new `CnTrap` with the line `canoa: trap: foreign exception` (ERR3, point 7; `../language/execution.md`, section 5.8). A `VirtualMachineError` is not an `Exception`, so a limit passes unchanged.
4. A `public async fn` gives a `suspend` entry and a `suspend` body.

**The check** of a value `e` of the type `T` is the visit of `../language/interop.md`, section 9.4, for the parts that need work (an `int`, a `char`, a function value):

| Part | Kotlin |
| --- | --- |
| `int` | `cnIntIn(e)` |
| `char` | `cnCharIn(e)` |
| `T?` | `e?.let { cn_v -> <check of cn_v> }` |
| `T[]`, `Set<T>` | `for (cn_e in e) <check of cn_e>` |
| `Map<K, V>` | `for ((cn_k, cn_e) in e) { <check of cn_k>; <check of cn_e> }` |
| tuple | the check of `e.v0`, `e.v1`, ... in order |
| a record or an enum | `e.cnIn()` |
| a function value `(A) => R` | the wrapper `{ cn_a0: A' -> <check of the result of e(cn_a0)> }` stored into `cn_a<i>`; a function value given to native code gets the wrapper that checks its arguments |

A nested loop reuses the name `cn_e`: `for (cn_e in e) for (cn_e in cn_e) cnIntIn(cn_e)` checks an `int[][]`; kotlinc 2.4.10 gives no warning for it. The value of a parameter of the type `int` or `char` is passed on as it is, after the check.

**The member `cnIn()`** (CD-kotlin-17). The class of each record, and each variant class of an enum, whose fields hold a part that needs work gets the member `fun cnIn()`, after `hashCode`. Its body checks each such field in field order, with the forms of the table. The sealed interface of such an enum declares `fun cnIn() {}`, and the variant classes that need work write `override fun cnIn()`. A field whose type is a type parameter gets no check in 0.1: the hidden check function that it needs is [next], and section 18 reports it. A record type that holds itself, through an array for example, is checked by the recursion of `cnIn()`.

**The recorded API** (MOD2; `../language/interop.md`, section 10.2). `print_api` writes each head with the function that writes it in the module file:

```text
canoa-api 1 kotlin

module todo
type Todo: class Todo(var id: Long, var title: String, var done: Boolean)
fn summary: fun summary(list: List<Todo>): String [free]
```

The entries are in the byte order of the Canoa names, so `Todo` comes before `summary`.

The head of a function is the native entry up to its body. The head of a record is its class line up to `{`. The head of an enum without payload is `enum class <Name> { <variants> }`, with a raw value `enum class <Name>(val raw: String) { A("a"), B("b") }`. The head of an enum with payload is `sealed interface <Name> { class V(var f: F'); object W }`, with the variant heads in declaration order and `;` between them. The head of an alias and of an `extern type` is its `typealias` line, and of a `const` or `let` its `const val`, `val` or `var` line without the value (`var hits: Long`). Runs of white space are one space (CD-interop-38).

**Types.** A `public` record is the class of section 5.1 with its `var` fields; a `public` enum is the `enum class` or the `sealed interface` of section 5.2. A host calls `Todo(1L, "a", false)`: every field is passed (CD-interop-47).

kotlinc 2.4.10 compiled this module with a hand-written caller under the TEST3 flags. `summary(listOf(Todo(1L, "a", true), Todo(2L, "b", false)))` gave `1 of 2 done`, `summary(emptyList())` gave `0 of 0 done`, and a `Todo` with the `id` 2^60 gave the `CnTrap` with the line `canoa: trap: conversion out of range`.

### 5.11 Tests

A `test` block (MOD4) exists only when `options.tests` is on. It is the function `cn_test<index>` with no parameter and no result, where `<index>` is `Test::index`, the position of the test in its file from 0 (CD-kotlin-7). It is `internal`, so the test file of step 7 calls it from the package `<base>`, and it is `suspend` when the body holds `await` (CD-execution-43).

A failure directly in the block (`StmtKind::FailTest`, CD-execution-46) is `cnFailTest(<message>, <line>L)`. The message of `assertEqual(a, b)` is built from the inner texts of the two values (STR7):

```kotlin
// counter.cn:12
internal fun cn_test1() {
    val cn_t1: Long = next()
    val cn_t2: Long = 3L
    if (!(cn_t1 == cn_t2)) {
        cnFailTest(StringBuilder(47).append("expected ").append(cn_t2).append(", got ").append(cn_t1).toString(), 13L)
    }
}
```

Step 7 writes the test file `<out>/cn_tests.kt` in the package `<base>` (`@file:JvmName("CnTests")`). It holds the start function `cnTestMain` of the test program (CD-execution-50), with the tests in the order of `../language/execution.md`, section 8.3:

```kotlin
// Generated by canoa from canoa.json. Do not edit.
@file:JvmName("CnTests")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN")

package dev.example.app

fun cnTestMain(args: Array<String>): Int = cnTestRun(args, arrayOf(
    CnTest("first", "counter.cn", 8L),
    CnTest("second", "counter.cn", 12L),
    CnTest("traps", "counter.cn", 16L),
    CnTest("fresh", "counter.cn", 21L),
)) { cn_k ->
    when (cn_k) {
        0 -> dev.example.app.counter.cn_test0()
        1 -> dev.example.app.counter.cn_test1()
        2 -> dev.example.app.counter.cn_test2()
        3 -> dev.example.app.counter.cn_test3()
        else -> cnUnreachable()
    }
}
```

`CnTest` holds the name, the file and the line of the keyword `test` (CD-execution-54). The call of a test names it with its full package, so no import is needed. When the test program uses async (CD-execution-59), the function is `cnTestRunAsync` and the lambda is `suspend`. The entry file of the scratch host is hand-written by the tool (MOD4):

```kotlin
package dev.example.app.test

import dev.example.app.cnTestMain
import kotlin.system.exitProcess

fun main(args: Array<String>) {
    exitProcess(cnTestMain(args))
}
```

`cnTestRun` and `cnTestRunAsync` are in section 12.2. The sample of `../language/execution.md`, section 8.5, compiled with these files and the runtime of section 12 under the TEST3 flags, gave the exact lines of that section: first run `ok first`, `FAILED second: expected 3, got 2 at counter.cn:13`, `FAILED traps: trap: index out of range at counter.cn:16`, the trap line on standard error, status 70; second run with the argument `fresh`, `ok fresh`, status 0. The argument `nope` gave `canoa: unknown test nope` on standard error and status 2.

### 5.12 `#if` and blocks

On Kotlin every condition of `#if` is resolved by lowering (row 10 is "not in the IR"; FFI4): the target, the platform `jvm` or `android`, and `debug`. The printer sees only the branch that lowering keeps. A branch in a block that declares a name in its own scope is a `Scope` (`../toolchain/ir.md`, section 4.7), printed `when { else -> { ... } }` (FFI4; R2-001). A smart cast proved inside it still holds after it, which `run { }` does not give:

```kotlin
when {
    else -> {
        val sum2: Long = cnIntAdd(sum, scale)
        sum = sum2
    }
}
```

`REDUNDANT_ELSE_IN_WHEN` is not reported for this form by kotlinc 2.4.10; the name stays in the list of section 15.7 for the `when` of section 7.5.

## 6. Derived functions

### 6.1 Names, places and the form of a body

The derived functions of TOOL2 are IR items (`../toolchain/ir.md`, section 8). The Kotlin printer prints them as any other function: it adds no item and removes none (TGT7, row 12: Kotlin has no native derive).

1. **Names.** `cn_copy_<T>`, `cn_eq_<T>`, `cn_cmp_<T>`, `cn_show_<T>` and `cn_show_<T>_into`, `cn_jsonw_<T>`, `cn_jsonr_<T>` for a named type; `cn_<kind>_<n>` for a structural type (section 3.6; L9).
2. **Places.** The items of a named type follow the type in its declaring module, with `Vis::Export` (no modifier) when the type is `export` or `public`, and `private` otherwise. The items of structural types and every JSON item are `private` items of the file that needs them (CD-ir-39; `../toolchain/ir.md`, section 8.1, rule 3; L11). On Kotlin a JSON item of a named type of another module is a private item of the using module too.
3. **Parameters.** Every parameter has the mode `read`, so it is printed `x: T'` (`../toolchain/ir.md`, section 8.3).
4. **Parts.** `part(k, e)` of `../toolchain/ir.md`, section 8.3, is a call of the item of the part, a call of the hidden parameter `cn_p<i>_<k>` for a part whose type is a type parameter, a runtime function of section 6.7 for `Bytes`, `Error`, `Headers`, `json.Value` and the copy of a `TextWriter`, and the plain operation for a number, `bool`, `char` and `string`.
5. **Shared types.** A shared type (VAL3) has no copy item: `Shape` of the shared sample has `cn_eq_Shape`, `cn_cmp_Shape` and `cn_show_Shape`, and no `cn_copy_Shape` (`../toolchain/ir.md`, section 8.1, rule 6).

The text below is the exact output for the shared sample (section 16), except for the JSON items. `shapes.cn` uses no JSON, so its file has no JSON item; section 6.5 shows the items that a module `store.cn` gets when it encodes and decodes an `Item`.

### 6.2 Copy

```kotlin
// shapes.cn:7
fun cn_copy_Item(x: Item): Item {
    return Item(x.id, x.name, x.shape, cn_copy_1(x.tags), x.note)
}

// shapes.cn:11
private fun cn_copy_1(x: MutableList<String>): MutableList<String> {
    return ArrayList<String>(x)
}
```

`x.id`, `x.name`, `x.shape` and `x.note` are shared, so `part(copy, e)` is `e` itself. The forms of each row of `../toolchain/ir.md`, section 8.3.1:

| Type | Kotlin body |
| --- | --- |
| record `T` | `return T(<part(copy, x.f1)>, ..., <part(copy, x.fn)>)`, positional, in the order of the type |
| enum with payload | `when (x) { is T.V -> { val a1: F1' = (x as T.V).f1; ...; return T.V(<part(copy, a1)>, ...) } ... is T.W -> { return T.W } }` |
| tuple | `return CnTuple2<A', B'>(<part(copy, x.v0)>, <part(copy, x.v1)>)` |
| `E[]`, `E` shared | `return ArrayList<E'>(x)`; with the speed form, the copy constructor of the list class: `CnLongList(x)` |
| `E[]`, `E` not shared | `return x.mapTo(ArrayList<E'>(x.size)) { e: E' -> <part(copy, e)> }`, the form of `array.map` (section 13) |
| `Map<K, V>` | `var m: MutableMap<K', V'> = LinkedHashMap<K', V'>()`, `for ((k, v) in x) { m[k] = <part(copy, v)> }`, `return m` |
| `Set<E>` | `var s: MutableSet<E'> = LinkedHashSet<E'>()`, `for (e in x) { s.add(e) }`, `return s` |
| `E?` | `return if (x == null) null else <part(copy, x!!)>` |
| `TextWriter` | `cnCopyWriter(x)` (section 6.7) |

`x!!` is the proved unwrap of `x!#proved` on a value whose type is not a type parameter (section 7.7). On the type `T?` of a type parameter it is `x as T`.

### 6.3 Equality and order

```kotlin
// shapes.cn:1
fun cn_eq_Shape(a: Shape, b: Shape): Boolean {
    when (a) {
        is Shape.Circle -> {
            val x1: Double = (a as Shape.Circle).radius
            return b is Shape.Circle && x1 == (b as Shape.Circle).radius
        }
        is Shape.Rect -> {
            val x1: Double = (a as Shape.Rect).width
            val x2: Double = (a as Shape.Rect).height
            return b is Shape.Rect && x1 == (b as Shape.Rect).width && x2 == (b as Shape.Rect).height
        }
        is Shape.Empty -> {
            return b is Shape.Empty
        }
    }
}

// shapes.cn:1
fun cn_cmp_Shape(a: Shape, b: Shape): Long {
    val i: Long = when (a) {
        is Shape.Circle -> 0L
        is Shape.Rect -> 1L
        is Shape.Empty -> 2L
    }
    val j: Long = when (b) {
        is Shape.Circle -> 0L
        is Shape.Rect -> 1L
        is Shape.Empty -> 2L
    }
    if (i != j) {
        return if (i < j) -1L else 1L
    }
    when (a) {
        is Shape.Circle -> {
            val x1: Double = (a as Shape.Circle).radius
            when (b) {
                is Shape.Circle -> {
                    val y1: Double = (b as Shape.Circle).radius
                    val c1: Long = cnFloatCompare(x1, y1)
                    if (c1 != 0L) {
                        return c1
                    }
                    return 0L
                }
                else -> {
                    cnUnreachable()
                }
            }
        }
        is Shape.Rect -> {
            val x1: Double = (a as Shape.Rect).width
            val x2: Double = (a as Shape.Rect).height
            when (b) {
                is Shape.Rect -> {
                    val y1: Double = (b as Shape.Rect).width
                    val y2: Double = (b as Shape.Rect).height
                    val c1: Long = cnFloatCompare(x1, y1)
                    if (c1 != 0L) {
                        return c1
                    }
                    val c2: Long = cnFloatCompare(x2, y2)
                    if (c2 != 0L) {
                        return c2
                    }
                    return 0L
                }
                else -> {
                    cnUnreachable()
                }
            }
        }
        is Shape.Empty -> {
            return 0L
        }
    }
}

// shapes.cn:7
fun cn_eq_Item(a: Item, b: Item): Boolean {
    return a.id == b.id && a.name == b.name && cn_eq_Shape(a.shape, b.shape) && cn_eq_2(a.tags, b.tags) && cn_eq_3(a.note, b.note)
}

// shapes.cn:11
private fun cn_eq_2(a: MutableList<String>, b: MutableList<String>): Boolean {
    if (a.size.toLong() != b.size.toLong()) {
        return false
    }
    for (i in 0 until a.size) {
        if (!(a[cnIndex(i, a.size)] == b[cnIndex(i, b.size)])) {
            return false
        }
    }
    return true
}

// shapes.cn:12
private fun cn_eq_3(a: String?, b: String?): Boolean {
    if (a == null) {
        return b == null
    }
    if (b == null) {
        return false
    }
    return a!! == b!!
}
```

`Item` holds the optional `note`, and an optional is not `Comparable` (TYP7), so `Item` has no `cn_cmp_Item`. The rules of the forms:

1. A `match` on a variant binds each payload field into a local with the cast `(a as T.V).f`; the cast is the form of a `Payload` step (section 7.5). `x1 == y` on two `Double` values is IEEE equality, the equality of VAL10.
2. `index(v)` of `../toolchain/ir.md`, section 8.3.2, is a `when` value with one arm for each variant. `@core.compare` on `int` is `cnCmpSame(a, b)` (section 13), and `if (i < j) -1L else 1L` is the printed `Cond`.
3. The order of a float part is `cnFloatCompare` (VAL10): NaN after every other value, `-0.0` equal to `0.0`. The order of a string part is `cnStrCompare` (STR5).
4. The `_ => { unreachable }` arm of the inner `match` is `else -> { cnUnreachable() }`. It meets the tested variant of the outer arm only, so kotlinc gives no warning for it.
5. In the equality of a map, `@map.has(b, k)` is `b.containsKey(k)`, and the entry `b.entry(k)` after that test is `b[k] as V'`: the key is present, so the cast gives the stored value, also a stored `null` of an optional `V`. The equality of a set uses `b.contains(e)`. `Map` and `Set` are not `Comparable` (TYP7).
6. The equality item of an enum without payload is `return a == b`, the identity of two constants.

### 6.4 Text

```kotlin
// shapes.cn:1
fun cn_show_Shape(x: Shape): String {
    when (x) {
        is Shape.Circle -> {
            val a1: Double = (x as Shape.Circle).radius
            return StringBuilder(24).append("Circle(").also { cn_o -> cnAppendFloat(cn_o, a1) }.append(")").toString()
        }
        is Shape.Rect -> {
            val a1: Double = (x as Shape.Rect).width
            val a2: Double = (x as Shape.Rect).height
            return StringBuilder(40).append("Rect(").also { cn_o -> cnAppendFloat(cn_o, a1) }.append(", ").also { cn_o -> cnAppendFloat(cn_o, a2) }.append(")").toString()
        }
        is Shape.Empty -> {
            return "Empty"
        }
    }
}

// shapes.cn:1
fun cn_show_Shape_into(cn_out: StringBuilder, x: Shape) {
    when (x) {
        is Shape.Circle -> {
            val a1: Double = (x as Shape.Circle).radius
            cn_out.append("Circle(")
            cnAppendFloat(cn_out, a1)
            cn_out.append(")")
            return
        }
        is Shape.Rect -> {
            val a1: Double = (x as Shape.Rect).width
            val a2: Double = (x as Shape.Rect).height
            cn_out.append("Rect(")
            cnAppendFloat(cn_out, a1)
            cn_out.append(", ")
            cnAppendFloat(cn_out, a2)
            cn_out.append(")")
            return
        }
        is Shape.Empty -> {
            cn_out.append("Empty")
            return
        }
    }
}

// shapes.cn:7
fun cn_show_Item(x: Item): String {
    return StringBuilder(121).append("{ id: ").append(x.id).append(", name: ").append(cnQuote(x.name)).append(", shape: ").also { cn_o -> cn_show_Shape_into(cn_o, x.shape) }.append(", tags: ").also { cn_o -> cn_show_4_into(cn_o, x.tags) }.append(", note: ").append(if (x.note == null) "null" else cnQuote(x.note!!)).append(" }").toString()
}

// shapes.cn:7
fun cn_show_Item_into(cn_out: StringBuilder, x: Item) {
    cn_out.append("{ id: ").append(x.id).append(", name: ").append(cnQuote(x.name)).append(", shape: ")
    cn_show_Shape_into(cn_out, x.shape)
    cn_out.append(", tags: ")
    cn_show_4_into(cn_out, x.tags)
    cn_out.append(", note: ").append(if (x.note == null) "null" else cnQuote(x.note!!)).append(" }")
    return
}
```

The rules (`../toolchain/ir.md`, section 8.3.3; `../language/numbers-and-text.md`, sections 11.1 and 13):

1. The item returns a `String`. Its append form `cn_show_<T>_into` takes the buffer `cn_out` first and appends; it ends with `return` because the IR body ends with `return` (CD-ir-38).
2. A template as a value is one `StringBuilder(c)` chain. In the append form the chain is broken into statements wherever a part is not one `.append` call (`../language/numbers-and-text.md`, section 11.1). `c` is the count of the units of the literal parts plus 16 for each hole (`../toolchain/ir.md`, section 12.4).
3. The inner text of a `string` or a `char` is `$Quote(e)`, printed `cnQuote(e)`, and appended with `.append(...)`. The inner text of an optional `e` is the `Cond` `if (e == null) "null" else <inner text of e!!>`.
4. The text of a `float` part is `cnAppendFloat(out, e)` (NUM5); of an `f32` part `cnAppendFloat(out, e.toDouble())`; of an `int` part `.append(e)`.
5. The items of an array, a set and a map write into a builder `s` (CD-numtext-29) and return `s.toString()`:

```kotlin
// shapes.cn:11
private fun cn_show_4(x: MutableList<String>): String {
    val s: StringBuilder = StringBuilder()
    s.append("[")
    for ((i, e) in x.withIndex()) {
        if (i.toLong() > 0L) {
            s.append(", ")
        }
        s.append(cnQuote(e))
    }
    s.append("]")
    return s.toString()
}

// shapes.cn:79
private fun cn_show_5(x: MutableMap<String, Long>): String {
    val s: StringBuilder = StringBuilder()
    s.append("Map {")
    var n: Long = 0L
    for ((k, v) in x) {
        s.append(if (n == 0L) " " else ", ")
        n = cnIntAdd(n, 1L)
        s.append(cnQuote(k)).append(": ").append(v)
    }
    s.append(if (n == 0L) "}" else " }")
    return s.toString()
}
```

`for i, e of x #entries` is `for ((i, e) in x.withIndex())`: `i` is the `Int` counter of a loop over a length (TGT5, indexes), and `i.toLong()` gives the `int` of the comparison. The position comment of a structural item names the first place that needed it (`../toolchain/ir.md`, section 4.1, rule 6).

### 6.5 JSON writer and reader

A module that calls `json.encode` and `json.decode` gets private JSON items for the type and for every type inside it (TOOL2, L11):

```canoa
// store.cn
import * as json from "std:json"
import { Item } from "./shapes"

export fn save(item: Item): string {
  return json.encode(item)
}

export fn load(text: string): Result<Item, json.JsonError> {
  return json.decode<Item>(text)
}
```

```kotlin
// Generated by canoa from src/main/canoa/store.cn. Do not edit.
@file:JvmName("CnFile")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN")

package dev.example.app.store

import dev.example.app.*
import dev.example.app.shapes.Item
import dev.example.app.shapes.Shape

// store.cn:4
fun save(item: Item): String {
    return cnJsonEncode(item, ::cn_jsonw_Item)
}

// store.cn:8
fun load(text: String): Result<Item, CnJsonError> {
    return cnJsonDecode(text, ::cn_jsonr_Item)
}

// shapes.cn:11
private fun cn_jsonw_1(w: CnJsonWriter, x: MutableList<String>) {
    w.beginArray()
    for (e in x) {
        w.writeString(e)
    }
    w.endArray()
}

// shapes.cn:11
private fun cn_jsonr_2(r: CnJsonReader): MutableList<String> {
    var xs: MutableList<String> = ArrayList<String>()
    if (r.readArray()) {
        while (r.nextElem()) {
            xs.add(r.readString())
        }
    }
    return xs
}

// shapes.cn:12
private fun cn_jsonr_3(r: CnJsonReader): String? {
    if (r.readNull()) {
        return null
    }
    return r.readString()
}

// shapes.cn:7
private fun cn_jsonw_Item(w: CnJsonWriter, x: Item) {
    w.beginObject()
    w.key("id")
    w.writeWhole(x.id)
    w.key("name")
    w.writeString(x.name)
    w.key("shape")
    cn_jsonw_Shape(w, x.shape)
    w.key("tags")
    cn_jsonw_1(w, x.tags)
    if (x.note != null) {
        w.key("note")
        w.writeString(x.note!!)
    }
    w.endObject()
}

// shapes.cn:7
private fun cn_jsonr_Item(r: CnJsonReader): Item {
    var v1: Long? = null
    var e1: CnJsonError? = null
    var v2: String? = null
    var e2: CnJsonError? = null
    var v3: Shape? = null
    var e3: CnJsonError? = null
    var v4: MutableList<String>? = null
    var e4: CnJsonError? = null
    var v5: String? = null
    var e5: CnJsonError? = null
    if (!r.readObject()) {
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    while (true) {
        val k: String? = r.nextKey()
        if (k == null) {
            break
        }
        when (k!!) {
            "id" -> {
                v1 = r.readWhole(-9007199254740991L, 9007199254740991L)
                e1 = r.takeError()
            }
            "name" -> {
                v2 = r.readString()
                e2 = r.takeError()
            }
            "shape" -> {
                v3 = cn_jsonr_Shape(r)
                e3 = r.takeError()
            }
            "tags" -> {
                v4 = cn_jsonr_2(r)
                e4 = r.takeError()
            }
            "note" -> {
                v5 = cn_jsonr_3(r)
                e5 = r.takeError()
            }
            else -> {
                r.skip()
            }
        }
    }
    if (e1 != null) {
        r.putError(e1!!)
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (v1 == null) {
        r.failMember("id", "missing field")
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (e2 != null) {
        r.putError(e2!!)
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (v2 == null) {
        r.failMember("name", "missing field")
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (e3 != null) {
        r.putError(e3!!)
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (v3 == null) {
        r.failMember("shape", "missing field")
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (e4 != null) {
        r.putError(e4!!)
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (v4 == null) {
        r.failMember("tags", "missing field")
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    if (e5 != null) {
        r.putError(e5!!)
        return Item(0L, "", Shape.Circle(0.0), ArrayList<String>(), null)
    }
    return Item(v1!!, v2!!, v3!!, v4!!, v5)
}

// shapes.cn:1
private fun cn_jsonw_Shape(w: CnJsonWriter, x: Shape) {
    when (x) {
        is Shape.Circle -> {
            val a1: Double = (x as Shape.Circle).radius
            w.beginObject()
            w.key("kind")
            w.writeString("Circle")
            w.key("radius")
            w.writeFloat(a1)
            w.endObject()
        }
        is Shape.Rect -> {
            val a1: Double = (x as Shape.Rect).width
            val a2: Double = (x as Shape.Rect).height
            w.beginObject()
            w.key("kind")
            w.writeString("Rect")
            w.key("width")
            w.writeFloat(a1)
            w.key("height")
            w.writeFloat(a2)
            w.endObject()
        }
        is Shape.Empty -> {
            w.beginObject()
            w.key("kind")
            w.writeString("Empty")
            w.endObject()
        }
    }
}

// shapes.cn:1
private fun cn_jsonr_Shape(r: CnJsonReader): Shape {
    val kind: String? = r.findKind()
    if (kind == null) {
        r.failMember("kind", "missing field")
        r.skip()
        return Shape.Circle(0.0)
    }
    when (kind!!) {
        "Circle" -> {
            var v1: Double? = null
            var e1: CnJsonError? = null
            if (!r.readObject()) {
                return Shape.Circle(0.0)
            }
            while (true) {
                val k: String? = r.nextKey()
                if (k == null) {
                    break
                }
                when (k!!) {
                    "radius" -> {
                        v1 = r.readFloat()
                        e1 = r.takeError()
                    }
                    else -> {
                        r.skip()
                    }
                }
            }
            if (e1 != null) {
                r.putError(e1!!)
                return Shape.Circle(0.0)
            }
            if (v1 == null) {
                r.failMember("radius", "missing field")
                return Shape.Circle(0.0)
            }
            return Shape.Circle(v1!!)
        }
        "Rect" -> {
            var v1: Double? = null
            var e1: CnJsonError? = null
            var v2: Double? = null
            var e2: CnJsonError? = null
            if (!r.readObject()) {
                return Shape.Circle(0.0)
            }
            while (true) {
                val k: String? = r.nextKey()
                if (k == null) {
                    break
                }
                when (k!!) {
                    "width" -> {
                        v1 = r.readFloat()
                        e1 = r.takeError()
                    }
                    "height" -> {
                        v2 = r.readFloat()
                        e2 = r.takeError()
                    }
                    else -> {
                        r.skip()
                    }
                }
            }
            if (e1 != null) {
                r.putError(e1!!)
                return Shape.Circle(0.0)
            }
            if (v1 == null) {
                r.failMember("width", "missing field")
                return Shape.Circle(0.0)
            }
            if (e2 != null) {
                r.putError(e2!!)
                return Shape.Circle(0.0)
            }
            if (v2 == null) {
                r.failMember("height", "missing field")
                return Shape.Circle(0.0)
            }
            return Shape.Rect(v1!!, v2!!)
        }
        "Empty" -> {
            if (!r.readObject()) {
                return Shape.Circle(0.0)
            }
            while (true) {
                val k: String? = r.nextKey()
                if (k == null) {
                    break
                }
                when (k!!) {
                    else -> {
                        r.skip()
                    }
                }
            }
            return Shape.Empty
        }
        else -> {
            r.failMember("kind", cnJsonUnknown(kind!!))
            r.skip()
            return Shape.Circle(0.0)
        }
    }
}
```

The spelling of each JSON operation of `../toolchain/ir.md`, section 7.4 (STD3; R4-002):

| `JsonOp` | Kotlin | `JsonOp` | Kotlin |
| --- | --- | --- | --- |
| `WriteNull(w)` | `w.writeNull()` | `ReadNull(r)` | `r.readNull()` |
| `WriteBool(w, x)` | `w.writeBool(x)` | `ReadBool(r)` | `r.readBool()` |
| `WriteWhole(w, x)` | `w.writeWhole(x)`, one overload for `Long`, `Int`, `Short`, `Byte`, `UInt`, `UShort`, `UByte` | `ReadWhole(r, lo, hi)` | `r.readWhole(loL, hiL)`, then the conversion of the type: `r.readWhole(-128L, 127L).toByte()` |
| `WriteWholeText(w, x)` | `w.writeWholeText(x)`, for `Long` and `ULong` | `ReadWholeText(r, false)`, `ReadWholeText(r, true)` | `r.readI64()`, `r.readU64()` |
| `WriteFloat(w, x)` | `w.writeFloat(x)`, for `Double` and `Float` | `ReadFloat(r)` | `r.readFloat()`; `r.readFloat().toFloat()` for `f32` |
| `WriteChar(w, x)` | `w.writeChar(x)` | `ReadChar(r)` | `r.readChar()` |
| `WriteString(w, x)` | `w.writeString(x)` | `ReadString(r)` | `r.readString()` |
| `BeginObject(w)`, `EndObject(w)` | `w.beginObject()`, `w.endObject()` | `ReadObject(r)` | `r.readObject()` |
| `Key(w, name)` | `w.key(name)` | `NextKey(r)` | `r.nextKey()` |
| `BeginArray(w)`, `EndArray(w)` | `w.beginArray()`, `w.endArray()` | `ReadArray(r)`, `NextElem(r)` | `r.readArray()`, `r.nextElem()` |
| `IsNull(x)` | `x == null` | `Skip(r)` | `r.skip()` |
| | | `FindKind(r)` | `r.findKind()` |
| | | `Fail(r, m)` | `r.fail(m)`; `r.failMember(name, m)` for a missing field and for `kind` (rule 3) |
| | | `TakeError(r)`, `PutError(r, e)` | `r.takeError()`, `r.putError(e)` |
| | | `Absent(r, name)` | `r.absent(name)` |

Rules:

1. **Generic fields** (R4-002). A field whose type is a type parameter is written only when `!(x.f == null)`: `IsNull(x)` is `x == null`, the one place where generated code tests a value of a type parameter against `null` (R4-001). The reader keeps `ki`, and for a missing key reads `val ai = r.absent("f")`, then `vi = cn_p<j>_jsonr(ai)` and `ei = ai.takeError()` (`../toolchain/ir.md`, section 8.3.4, step 4). The value of such a field in the result is `vi as T`, never `vi!!`, because the value can be `null` (`../toolchain/ir.md`, section 12.4).
2. **The plain value** of a type is the value of `../toolchain/ir.md`, section 8.3.4: `0L`, `0.0`, `false`, `""`, `0` for a `char`, an empty list made with `ArrayList`, `null` for an optional, the first variant of an enum without payload, and for `Shape` its first variant `Shape.Circle(0.0)`.
3. **The path of `missing field`.** `../language/prelude-and-std.md`, section 17.6, gives a missing field the path of the field (`$.name`). `Fail` of `../toolchain/ir.md`, section 7.4, keeps the current path, which after `}` is the path of the object. So the reader names the member: step 4 of the record reader prints `r.failMember("<field>", "missing field")`, and the enum reader prints `r.failMember("kind", ...)` for a missing or unknown `kind`, then `r.skip()` to pass over the object. `failMember(name, m)` keeps `m` with the path of the member `name` of the object that the reader read last. (CD-kotlin-18; section 18 reports the gap in `../toolchain/ir.md`.)
4. **Unknown variant.** The message is `cnJsonUnknown(kind)`: `unknown variant ` and the kind as `encode` writes a string (`unknown variant "Squre"`; `../language/prelude-and-std.md`, section 17.6).
5. **The entry points.** `json.encode(x)` is `cnJsonEncode(x, ::cn_jsonw_T)` and `json.decode<T>(text)` is `cnJsonDecode(text, ::cn_jsonr_T)`: the key passes its hidden argument like any generic function (TYP13). `cnJsonDecode` returns `Result.Err` with the kept error, or `Result.Ok` with the value.
6. A `Map<string, V>` writes `w.key(k)` for each entry and reads each key into the map; a `Map<K, V>` with another key type writes an array of pairs (STD3).

kotlinc 2.4.10 compiled `store.kt` with the shared sample and the declarations of the JSON part of the runtime (section 12.3) under the TEST3 flags, with no warning. The JSON runtime itself was not run for this chapter (section 18).

### 6.6 Generic types

The derived items of a generic type are generic functions with the hidden parameters of each type parameter (TYP13; `../toolchain/ir.md`, section 8.5):

```canoa
export type Box<T> = { value: T }
```

```kotlin
// box.cn:1
fun <T> cn_copy_Box(x: Box<T>, cn_p0_copy: (T) -> T): Box<T> {
    return Box(cn_p0_copy(x.value))
}
```

A `Box<T>` whose `T` is `Equatable` has `cn_eq_Box(a: Box<T>, b: Box<T>, cn_p0_eq: (T, T) -> Boolean)`, with the order of section 5.6 when it has more than one. The class `Box` has no `equals` (section 5.1, rule 1).

### 6.7 Derived functions in the runtime

`RtOp::Builtin(kind)` of `../toolchain/ir.md`, section 7.4, names a function of the runtime (section 12.4):

| Type | Copy | Eq | Compare | Show | JSON writer | JSON reader |
| --- | --- | --- | --- | --- | --- | --- |
| `Bytes` | (shared) | `cnBytesEq(a, b)` | (not `Comparable`) | (not `Display`) | `cnJsonwBytes(w, x)` | `cnJsonrBytes(r)` |
| `Error` | (shared) | `cnErrorEq(a, b)` | (not `Comparable`) | `cnShowError(x)`, `cnShowErrorInto(out, x)` | `cnJsonwError(w, x)` | `cnJsonrError(r)` |
| `http.Headers` | `cnCopyHeaders(x)` | `cnHeadersEq(a, b)` | (not `Comparable`) | `cnShowHeaders(x)`, `cnShowHeadersInto(out, x)` | `cnJsonwHeaders(w, x)` | `cnJsonrHeaders(r)` |
| `json.Value` | `cnCopyJsonValue(x)` | `cnJsonValueEq(a, b)` | (not `Comparable`) | `cnShowJsonValue(x)`, `cnShowJsonValueInto(out, x)` | `cnJsonwValue(w, x)` | `cnJsonrValue(r)` |
| `TextWriter` | `cnCopyWriter(x)` | | | | | |

The capabilities of each type are those of TYP7. A function reference to one of them is a hidden argument: `::cnBytesEq`.

## 7. Statements and expressions

The printer prints the legalized IR (`../toolchain/ir.md`, sections 4.7 to 4.10). After `legalize` for Kotlin, rows 3, 6, 7, 14, 15, 17 and 20 are already rewritten, and the printer prints rows 1, 2, 4, 5, 8, 9, 13, 16, 18, 19 and 21 natively (`../toolchain/ir.md`, section 11.1). The printer adds no temporary and evaluates every node in IR order (`../toolchain/ir.md`, section 12.2).

Two rules hold for every form:

1. **Parentheses.** An operand is written in parentheses when it is not a name, a literal, a call, a member access, an index access or a parenthesized expression, and Kotlin would bind it in another way (`../language/numbers-and-text.md`, section 6, printing rule 1).
2. **Types.** Every local, parameter, result and type argument is written with its Kotlin type (section 4). The printer never leaves a type to inference, except in the parameters of a callable reference and in the lambdas of section 7.6, whose expected type gives it.

kotlinc 2.4.10 compiled and ran every form of this section under the TEST3 flags in one file of 40 functions. Its output matched the values written below.

### 7.1 Blocks, bindings and locals

| IR | Kotlin |
| --- | --- |
| `Let` with `changed` false | `val x: T' = <init>` |
| `Let` with `changed` true | `var x: T' = <init>` |
| `Let` with no initializer (a temporary that every path assigns before a read, `../toolchain/ir.md`, section 4.7) | `val cn_t1: T'` or `var cn_t1: T'`, by `changed`; kotlinc checks that each path assigns it |
| `Let` of a builder (`LocalRepr::Builder`) | `val s: StringBuilder = StringBuilder()`, then the parts of the initializer into `s` (`../language/numbers-and-text.md`, section 11.2) |
| a read of a builder | `s.toString()` |
| `Expr(e)` | `<e>` |
| `Drop(e)` | `cnDiscard(<e>)` (section 15.8) |
| `Return(None)`, `Return(Some(e))` | `return`, `return <e>`; inside a lambda `return@cn_f<d>` (section 7.6) |
| `Break(None)`, `Continue(None)` | `break`, `continue` |
| `Break(Some(l))`, `Continue(Some(l))` | `break@<l>`, `continue@<l>` |
| `Labeled { label, body }` | `run cn_l<n>@{ <body> }`; a `Break` of the label inside it is `return@cn_l<n>` (CD-kotlin-21) |
| `Scope(b)` | `when { else -> { <b> } }` (`../toolchain/ir.md`, section 12.4) |
| `FailTest { message, line }` | `cnFailTest(<message>, <line>L)` (section 11.5) |
| `Unreachable` | `cnUnreachable()` |
| `NativeIf` | never: an IR for Kotlin holds none (`../toolchain/ir.md`, section 3.2) |

1. A builder is `val`, also when `changed` is true: the printer changes the `StringBuilder` and never assigns the variable. Every other local follows `changed`. A local that is only changed in place, such as an array that a loop fills, is a `var`; kotlinc reports no warning for it.
2. A cell (`LocalRepr::Cell`, `StackCell`) is the variable itself. A Kotlin lambda captures the variable, so a write in the lambda is seen outside it (VAL7).
3. `Local::unused` and `HiddenParam::unused` are not read. kotlinc 2.4.10 gave no warning for an unused local, loop variable, destructured name, lambda parameter or parameter under the TEST3 flags.
4. **`Labeled`.** Kotlin has no labeled block. `run` is an inline function, so a `return` of the function, and a `break` or a `continue` of a loop around the block, keep their meaning inside it: Kotlin 2.2 allows `break` and `continue` in an inline lambda. The block is the value of no expression. (CD-kotlin-21)
5. **`Scope`.** `when { else -> { } }` opens a scope and is no lambda, so a name declared in it ends with it, and a later declaration of the same name in the block around it compiles.

### 7.2 Destructuring and pattern parameters

Lowering writes each name of a pattern as a `Let` of a part (`../toolchain/ir.md`, section 10.2.3). The printer prints the parts as member reads. It never prints a Kotlin destructuring declaration: the classes have no `component1()`.

```canoa
fn label(p: [int, string]): string {
  const [n, name] = p
  return `${n} ${name}`
}
```

```kotlin
// pairs.cn:1
private fun label(p: CnTuple2<Long, String>): String {
    val n: Long = p.v0
    val name: String = p.v1
    return StringBuilder(33).append(n).append(" ").append(name).toString()
}
```

A record pattern reads `t.x`. A value that is not simple is first a temporary `cn_t<n>`. A pattern parameter is the parameter `cn_arg<i>` (section 5.5), and the bindings stand at the top of the body.

### 7.3 Places and assignments

A place is printed from its root and its steps (`../toolchain/ir.md`, section 4.9):

| Step | Kotlin, read | Kotlin, as the target of `=` |
| --- | --- | --- |
| `Root::Local(x)` | `x` | `x = v` |
| `Root::State(x)` | section 5.7: `x`, `cn_cell_x.get("x")`, `cn_get_x` | `x = v`, `cn_cell_x.set("x", v)`, `cn_get_x = v` |
| `Field(f)` | `p.f` | `p.f = v` |
| `Elem(i)` | `t.v<i>` | (none: a tuple is replaced as a whole, TYP3) |
| `Payload { variant, field }` | `(p as T.V).f` | `(p as T.V).f = v` |
| `Index` on an array | `xs[cnIndex(i, xs.size)]` | `xs[cnIndex(i, xs.size)] = v` |
| `Index` on `Bytes` | `b[cnIndex(i, b.size)].toUByte()` | (none: `Bytes` never changes) |
| `Entry { key }` | `(m[k] ?: cnNullTrap())` | (none: the entry is a prefix, `(m[k] ?: cnNullTrap()).count = v`) |
| `Unwrap { proved: false }` | `(x ?: cnNullTrap())` | (a prefix only) |
| `Unwrap { proved: true }` | `x!!`; `x as T` on the type `Optional(Param(i))` (section 7.7) | (a prefix only) |

`cnIndex(i, n)` tests `0 <= i < n` and returns the `Int` index (ERR4; `../language/numbers-and-text.md`, section 6.6). Its `Int` overload takes a `Counter32` counter and the index of `withIndex()` (section 7.4).

| Assignment | Kotlin |
| --- | --- |
| `p = v` | `<place> = <v>` |
| `p op= v`, `Checked` | `<place> = <the form of p op v>`: `n = cnIntAdd(n, 1L)`, `xs[cnIndex(i, xs.size)] = cnIntMul(xs[cnIndex(i, xs.size)], 2L)` (`../language/numbers-and-text.md`, section 6, rule 5) |
| `p += v`, `p -= v` with `In32` or `In53` on `int` | `<place> += <v>`, `<place> -= <v>` |
| `p op= v` on `float`, `f32` and the whole-number types | `<place> = <the form of p op v>`: `x = x * 2.0`, `k = cnDiv(k, d)` |
| `s += t` on a builder | the parts of `t` into `s`: `s.append(t)` (section 7.9) |
| `s += t` on a `string` that is not a builder | `s = StringBuilder(c).append(s).append(t).toString()`: the template `` `${s}${t}` `` (CD-numtext-27) |
| `x = v`, where `x` is a native `&` binding of a record | `run { val cn_v: T' = <v>; x.f1 = cn_v.f1; ...; x.fn = cn_v.fn }` |
| the same of an array or a set | `run { val cn_v: T' = <v>; x.clear(); x.addAll(cn_v) }` |
| the same of a map | `run { val cn_v: T' = <v>; x.clear(); x.putAll(cn_v) }` |
| the same of a `TextWriter` | `run { val cn_v: String = <v>.toString(); x.setLength(0); x.append(cn_v) }` |

The index and key expressions of a compound place are simple after lowering (`../toolchain/ir.md`, section 10.2.2), so the place is read two times with the same value. `p ??= v` is the `If` of lowering (`if (p == null) { p = v }`).

**A whole assignment to a native `&` binding.** A native `&` binding is the object of the caller (section 1), and a Kotlin parameter cannot be assigned. So `p = v` writes the value into the object: each field of a record, the elements of an array or a set, the entries of a map, the text of a `TextWriter`. `cn_v` holds the value first, so a value that reads `p` sees the old content. (CD-kotlin-20)

```canoa
fn moveTo(&p: Point, x: int) {
  p = { x: x, y: p.y }
}
```

```kotlin
// points.cn:3
private fun moveTo(p: Point, x: Long) {
    run {
        val cn_v: Point = Point(x, p.y)
        p.x = cn_v.x
        p.y = cn_v.y
    }
}
```

### 7.4 `if`, loops and labels

| IR | Kotlin |
| --- | --- |
| `If { cond, then, els }` | `if (<cond>) { <then> } else { <els> }`; no `else` for an empty `els`; `else if (...)` when `els` holds one `If` alone |
| `While { cond, body }` | `while (<cond>) { <body> }` |
| a label `l` on a loop | `l@ while (...)`, `l@ for (...)`; a source label keeps its name by the name table, a made label is `cn_l<n>` |
| `ForRange`, `a..<b`, `Counter64` | `for (i in a until b) { }` |
| `ForRange`, `a..=b` | `for (i in a..b) { }` |
| `ForRange` with `ops` | each op in order: `.reversed()` is `(<r>).reversed()`, `.step(s)` is `cnRangeStep(<r>, s)`: `for (i in cnRangeStep(0L until n, 2L).reversed())` |
| `ForRange`, `Counter32` | the counter is an `Int`: `for (i in 0 until n.toInt())` |
| `ForEach` over an array or a set, `View` or `Consume` | `for (x in xs) { }` |
| `ForEach` over a value of type `Range` | `for (x in r) { }` |
| `ForEach` with `KeyValue(k, v)` over a map | `for ((k, v) in m) { }` |
| `ForEach` with `IndexElem(i, x)` | `for ((i, x) in xs.withIndex()) { }`; `i` is an `Int` |
| `ForEach` over a string | the loop over code points below |
| `ForEach` with `Mut(InPlace)`, an element of a record, array, map, set or `TextWriter` | `for (x in xs) { }`: `x` is the object itself |
| `ForEach` with `Mut(InPlace)`, an element of a row 7 type | the index loop below |
| `ForEach` over a `Chain` with the end `Iterate` | `for (x in <the chain>) { }`, the plain form of the chain: one native call for each step (`../language/prelude-and-std.md`, section 2.5) |

**The `Counter32` header** (CD-numtext-14). The header converts each bound and the step with `.toInt()`. A literal bound or step is an `Int` literal (`0`), and the bound `xs.length` is `xs.size`, so the header never writes `.toLong().toInt()`. Every other read of the counter is `i.toLong()`, except the whole index of an element access, which takes the `Int` overload of `cnIndex`. (CD-kotlin-27)

**The index of `withIndex()`.** The index of `for (const [i, x] of xs.entries())` is the `Int` index of `withIndex()`, read as a `Counter32` counter: `i.toLong()`, and `cnIndex(i, n)` as a whole index. An array never has more than 2^31 - 1 elements (TYP5), so the index fits. (CD-kotlin-24)

**A loop over code points** (`../language/numbers-and-text.md`, section 8.6). `cn_i<n>` is the scratch local `i` of the node, and the string is simple (row 20 hoists it into `cn_s<n>` otherwise):

```kotlin
var cn_i1 = 0
while (cn_i1 < s.length) {
    val c: Int = s.codePointAt(cn_i1)
    cn_i1 += Character.charCount(c)
    <body>
}
```

The label of the loop stands on the `while`. The index moves before the body, so a `continue` reads the next code point.

**A loop `for (&x of xs)` over a row 7 element type** (VAL6). The element is copied into a `var`, and a `finally` writes it back, so every exit of the body stores it: the end of the body, `continue`, `break` and `return`. (CD-kotlin-23)

```canoa
fn bumpAll(&xs: int[]) {
  for (&x of xs) {
    if (x < 0) {
      continue
    }
    x += 1
  }
}
```

```kotlin
// bump.cn:1
private fun bumpAll(xs: MutableList<Long>) {
    for (cn_a in 0 until xs.size) {
        var x: Long = xs[cn_a]
        try {
            if (x < 0L) {
                continue
            }
            x = cnIntAdd(x, 1L)
        } finally {
            xs[cn_a] = x
        }
    }
}
```

`cn_a` is a name of the printed form (`../toolchain/ir.md`, section 12.5). A nested loop of this form declares its own `cn_a`, and each `finally` reads the `cn_a` of its own loop. The body cannot change the length of `xs` (VAL13), so `xs[cn_a]` needs no check. A loop with `Mut(CopyInOut)` is already the loop over a temporary of `../toolchain/ir.md`, section 11.4, row 17.

### 7.5 `match`

After row 3, every pattern is flat (`../toolchain/ir.md`, section 4.10). A `match` statement and a `match` value (row 1: anywhere) are a `when` with a subject:

1. The subject is `when (<s>)` when it is simple, and `when (val cn_v = <s>)` otherwise. The arms then read `cn_v`.
2. Each arm is printed by its pattern:

| Pattern | Kotlin condition | Bindings at the start of the arm |
| --- | --- | --- |
| `_` | `else` | |
| a name `x` | `else` | `val x: T' = <subject>` |
| a literal | `1L`, `2.5`, `true`, `97` (a `char`), `"stop"` | |
| `null` | `null` | |
| `.V`, any payload | `is T.V` for a variant class or object; `T.V` for an `enum class` constant | |
| `.V(p1, ..., pn)` | `is T.V` | `val xi: Fi' = (<subject> as T.V).fi` for each name, in order (the `Payload` step) |
| a tuple or a record pattern | `else` | `val a: A' = <subject>.v0`, `val b: B' = <subject>.f` |
| `p1 \| ... \| pn` | `c1, c2, ...` | |
| `p if (g)` | `<the condition of p> if (<g'>)` | the bindings of `p` |

3. An arm with a block body is `<condition> -> { <bindings> <body> }`. An expression arm of a `match` value is `<condition> -> <value>`, or `<condition> -> { <bindings> <value> }` when it has bindings. `ArmValue::Leave(b)` is `<condition> -> { <b> }`: the block ends in `return`, `break`, `continue` or a call of type `Nothing`, so it has the type `Nothing`.
4. **Guards** (CD-kotlin-19). A guard is a Kotlin 2.2 guard condition. The names of the pattern are not declared before the guard, so `g'` is the guard with each name replaced by the expression of its binding: `.Num(n) if (n < 0)` is `is Tok.Num if ((t as Tok.Num).value < 0L)`, the rule of `../toolchain/ir.md`, section 11.4, rule 3 of rows 3 and 9. A binding is a view or a copy of a stable part, so the guard sees the same value. Kotlin allows no guard on an arm with more than one condition, so an arm `p1 | p2 if (g)` is printed as one arm for each alternative, each with the guard and the same body; only one alternative matches a value, so the guard runs at most one time.
5. The `when` is exhaustive because the `match` is. Kotlin needs no `else` for a sealed interface, an `enum class` or `Boolean` subject, and needs one for any other subject; the arm `_` or a name gives it. An `else` that Kotlin finds redundant gives `REDUNDANT_ELSE_IN_WHEN`, and a guarded arm and an arm with the same condition give `DUPLICATE_BRANCH_CONDITION_IN_WHEN`. Both names are in the list of section 15.7.
6. A literal of `float` compares with the `==` of `Double`, IEEE equality: `when (x) { 0.0 -> }` takes `-0.0`, as the Canoa pattern does (VAL10). kotlinc 2.4.10 ran this.
7. `consumed` and the marks `View` and `Moved` print nothing; `Copied(reason)` is the copy of section 9.

```canoa
fn classify(t: Tok): string {
  return match (t) {
    .Num(n) if (n < 0) => "negative",
    .Num(n) => `number ${n}`,
    .Word(w) => w,
    .End => "end",
  }
}
```

```kotlin
// tok.cn:9
private fun classify(t: Tok): String {
    return when (t) {
        is Tok.Num if ((t as Tok.Num).value < 0L) -> "negative"
        is Tok.Num -> {
            val n: Long = (t as Tok.Num).value
            StringBuilder(23).append("number ").append(n).toString()
        }
        is Tok.Word -> {
            val w: String = (t as Tok.Word).text
            w
        }
        is Tok.End -> "end"
    }
}
```

**Nested patterns.** Row 3 rewrites a `match` with a nested pattern into a labeled block of `if` statements, which the printer prints by section 7.1. `match (t) { .Word("stop") => { break }, .Word(w) => { out = w }, _ => { } }` on a `Tok?` inside a `for` loop gives:

```kotlin
run cn_l1@{
    if (t != null && t!! is Tok.Word && (t!! as Tok.Word).text == "stop") {
        break
    }
    if (t != null && t!! is Tok.Word) {
        val w: String = (t!! as Tok.Word).text
        out = w
        return@cn_l1
    }
}
```

### 7.6 Lambdas and function values

| IR | Kotlin |
| --- | --- |
| a `Lambda` whose body is one `return e` | `{ p1: T1', p2: T2' -> <e> }`; with no parameter `{ <e> }` |
| any other `Lambda` | `cn_f<d>@{ p1: T1' -> <statements> }`; each `return e` of the lambda is `return@cn_f<d> e`, and `return` is `return@cn_f<d>` |
| a parameter of `ignored` | `_: T'` |
| an `async` lambda | the same text: the expected type `suspend (A') -> R'` makes it a suspend lambda |
| `FnRef` of a function | `::f`; `::cn_b_<name>` for a `public` function (`../toolchain/ir.md`, section 12.3) |
| `FnRef` of a static function | `T.Companion::f` |
| `FnRef` with `type_args` | `::f`: the expected type fixes the type arguments, because a Kotlin callable reference takes none |
| a call of a function value | `f(args)` |

1. **Labels** (CD-kotlin-25). `d` is the number of lambdas around the lambda inside its item: 0 for an outermost lambda, 1 for a lambda inside it. So a `return` inside a nested lambda names its own lambda. The label is printed only on a lambda whose body is not one `return`.
2. A direct lambda and a lambda value have the same text. A direct lambda at a parameter of an inline function of the standard library (`mapTo`, `filterTo`, `forEach`) is inlined by kotlinc.
3. **Captures** (CD-kotlin-26). A Kotlin lambda captures variables. The modes `Ref`, `MutRef`, `Cell`, `Store(Plain)`, `Store(Share)`, `Store(Move)` and `Store(Alias)` print nothing: the variable itself gives the value of each mode, because no code changes it after the capture or it is a cell. A `Keeping` lambda with a capture of the mode `Store(Copy(reason))` is printed inside `run`, with one `val` of the same name for each such capture, in capture order, and the lambda as the value of `return@run`:

```kotlin
val f: () -> Long = run {
    val xs: MutableList<Long> = ArrayList<Long>(xs)
    return@run { xs.size.toLong() }
}
```

The `val` hides the variable inside `run`, so the body of the lambda reads the copy. `return@run` is needed: a lambda on its own line after a call is a trailing lambda of that call (kotlinc 2.4.10: "expression is treated as a trailing lambda argument").

4. The type of a parameter is always written, so a lambda never uses `it`, and `it` stays a legal Canoa name.

### 7.7 Optional values

| Canoa | IR | Kotlin |
| --- | --- | --- |
| `a?.f`, `a?.m(x)`, `a?.[i]` | `a == null ? null : <a!#proved>.f` (`../toolchain/ir.md`, section 10.2.1) | `if (a == null) null else a!!.f` |
| `a ?? b` | `Coalesce(a, b)` | `a ?: b` |
| `a ?? return v`, `a ?? break`, `a ?? continue` | `Coalesce(a, Exit(..))` (row 2: native) | `a ?: return v`, `a ?: break`, `a ?: continue` |
| `x!` | `Unwrap { proved: false }` | `(x ?: cnNullTrap())` |
| `x!` after a narrowing | `Unwrap { proved: true }` | `x!!`; `x as T` on the type `Optional(Param(i))` |
| `x == null`, `x != null` | `Binary(Eq)` with the literal `null` | `x == null`, `x != null` |
| `null` | `Lit::Null` | `null` |

1. `cnNullTrap()` traps with `null value` (ERR2).
2. A proved `!!` never throws: a test proved the value. kotlinc 2.4.10 gives no warning for a `!!` on a value that a smart cast already proves.
3. **R4-001.** The printer writes no `== null`, `!= null`, `?:` or `!!` on a value whose type is a type parameter. Lowering never makes such a node in code from a source body (TYP4). A proved unwrap of `Optional(Param(i))` is `x as T` (`../toolchain/ir.md`, section 12.4), which gives `UNCHECKED_CAST`, a name of the list of section 15.7. The only test of `null` on such a value is `IsNull` of a JSON writer (section 6.5).
4. A test on a value of the type `U?`, where `U` cannot be bound to an optional type, is the native test.

### 7.8 `try` and `Result`

Row 6 hoists each `try` (`../toolchain/ir.md`, section 11.4). The Kotlin text of the rewrite:

```kotlin
val cn_t1: Result<Item, CnError> = check(first)
if (cn_t1 is Result.Err) {
    return Result.Err<String, CnError>((cn_t1 as Result.Err<Item, CnError>).error)
}
val item: Item = (cn_t1 as Result.Ok<Item, CnError>).value
```

| IR | Kotlin |
| --- | --- |
| `Variant` of `Result` | `Result.Ok<T', E'>(v)`, `Result.Err<T', E'>(e)`, always with the type arguments |
| `x is .Ok`, `x is .Err` | `x is Result.Ok`, `x is Result.Err` |
| the `Payload` step `.Ok.value`, `.Err.error` | `(x as Result.Ok<T', E'>).value`, `(x as Result.Err<T', E'>).error` |
| `$ErrorFrom(name, message)` | `CnError(<name>, <message>)` |
| `Error("text")` | `CnError("Error", "text")` |

The conversion of an error type `E` to `Error` (ERR1) is the call of `result.mapErr` that lowering writes inside the `try` (section 13).

### 7.9 Templates and builders

A template is printed by `../language/numbers-and-text.md`, section 11.1, with these Kotlin details:

1. As a value: `StringBuilder(c)`, one `.append` call for each part, `.toString()`. `c` is the count of the UTF-16 units of the literal parts plus 16 for each hole.
2. In append position, into `out` (a builder, `cn_out`, `cn_o` or a `TextWriter`): the parts are statements on `out`, and a run of parts that are each one `.append` call stays one chain: `out.append("#").append(item.id).append(" ")`.
3. A `float` hole is `.also { cn_o -> cnAppendFloat(cn_o, e) }` in a chain and `cnAppendFloat(out, e)` as a statement. An `f32` hole passes `e.toDouble()`. A `float` hole has no `.toDouble()`: kotlinc 2.4.10 reports "redundant call of conversion method" for it, and `-Werror` makes that an error. Section 18 reports the form of `../language/numbers-and-text.md`, section 11.1.
4. A `char` hole is `.appendCodePoint(e)`. A `UByte`, `UShort` or `UInt` hole is `.append(e.toLong())`, and a `ULong` hole `.append(e.toString())`.
5. A hole of a function that returns `string` calls its append form: `.also { cn_o -> cn_describe_into(cn_o, item) }` in a chain, `cn_describe_into(out, item)` as a statement.
6. A hole of an optional number, `bool`, `char` or `string` is `.also { cn_o -> val cn_v = e; if (cn_v == null) cn_o.append("null") else <the hole of cn_v into cn_o> }`.
7. `$Quote(e)` is `cnQuote(e)` for a `string` and `cnQuote(cnCharText(e))` for a `char`.
8. `print(e)` is `cnPrint { cn_o -> <the parts of e into cn_o> }` (`../language/numbers-and-text.md`, section 13.2).

### 7.10 Literals and constructions

| Canoa | IR | Kotlin |
| --- | --- | --- |
| `{ id: 1, name: "a" }` of a record `T` | `Record` | `T(1L, "a", ...)`: every field, positional, in the order of the type (R1-033; row 5 is native, so the fields are evaluated in the written order, which lowering already put in the vector) |
| an inline record | `Record` of a shape | `CnRec_a_b<A', B'>(a, b)` (PRJ7) |
| `{ ...base, x: 1 }` | `Record` with `FieldFrom::Spread` | `T(base.a, 1L, base.c)`: each spread field reads the stable `base` |
| `[a, b]` of an array | `Array` | `mutableListOf<T'>(a, b)` |
| `[]` | `Array([])` | `ArrayList<T'>()` |
| `[a, ...xs, b]` | `Array` with `Spread` | `ArrayList<T'>().also { cn_v -> cn_v.add(a); cn_v.addAll(xs); cn_v.add(b) }` |
| `[a, b]` of a tuple | `Tuple` | `CnTuple2<A', B'>(a, b)` |
| `Map<K, V>()` | `map.construct` | `LinkedHashMap<K', V'>()` |
| `Map(entries)` | `map.construct.entries` | `cnMapOf(<entries>)` |
| `Set<T>()`, `Set(values)` | `set.construct`, `set.construct.values` | `LinkedHashSet<T'>()`, `LinkedHashSet<T'>(<values>)` |
| `.V(a, b)`, `T.V(a, b)` | `Variant` | `T.V(a, b)` |
| `.V` with no payload | `Variant` | `T.V`: an `object` or an `enum class` constant |
| `a..<b`, `a..=b` as a value | `Range` | `(a until b)`, `(a..b)`, with the `ops` of section 7.4 |
| `x is .V` | `Is` | `x is T.V`; `x == T.V` for an `enum class` |
| a payload field after a narrowing | `Payload` step | `(x as T.V).f` |
| `c ? a : b` | `Cond` | `if (c) a else b` |
| `a && b`, `a \|\| b`, `!a` | `And`, `Or`, `Unary(Not)` | `a && b`, `a \|\| b`, `!a` |
| a literal of `int`, `float`, `string`, `char`, `bool` | `Lit` | `../language/numbers-and-text.md`, section 2.4: `1L`, `2.5`, `"a"`, `97`, `true` |
| `ListOf(x)` | `ListOf` | `CnLongList.of(x)` and the like, only with the speed form (section 15.4) |

1. A record literal with an absent optional field passes `null`; a field with a default passes the default function `cn_default_<Ty>_<field>()`, or the literal of the default (section 5.1).
2. A spread in an array literal evaluates its array, then stores each element (`../toolchain/ir.md`, section 4.8). `cn_v` is a name of the printed form.
3. `mutableListOf` returns an `ArrayList` on the JVM and on Android, so every array that Canoa makes keeps the order of insertion and accepts `add` (TGT5).

### 7.11 Calls

| Call | Kotlin |
| --- | --- |
| a function of the module | `f(args)` |
| a function of another module | `f(args)`, with the import of section 3.2 |
| a `public` function from Canoa code | `cn_b_f(args)` (`../toolchain/ir.md`, section 12.3) |
| a method `x.m(a)` (argument 0 is the receiver) | `x.m(a)` |
| a static function `T.f(a)` | `T.f(a)` |
| a hidden function (`Callee::Hidden`) | `cn_p<i>_<k>(args)` |
| an intrinsic | the form of section 13 |
| an operation of the compiler (`Callee::Rt`) | section 12.4 and the tables of section 6 |
| a call of a function value | `f(args)`; a field of function type `x.f` is `x.f(args)` |
| hidden arguments | after the written arguments, in the order of FFI9: `largest(items, { ... }, ::cn_copy_Item)` |

1. **Defaults** (row 8: native on Kotlin). A parameter with a default is printed `x: T' = <default>` (section 5.5), and an `Arg::Default` is left out: `tag("b")`. The left-out arguments are the last written ones, so the written arguments stay positional. When hidden arguments follow a left-out argument, each hidden argument is named: `pad(x, cn_p0_show = ::cnShowInt)`. Kotlin then binds it to the hidden parameter and the default to the left-out one.
2. **Rest parameters.** The rest parameter is one `MutableList<T'>` (section 5.5). The call passes one list literal: `sum(1, 2, 3)` is `sum(mutableListOf<Long>(1L, 2L, 3L))`; a spread `sum(...xs)` passes `xs`, or the array literal of section 7.10 when it mixes elements and spreads. Kotlin `vararg` is never printed.
3. **Generic calls.** A call of a generic function writes its type arguments only when a type parameter of the callee appears in no parameter type of its head: `emptyBox<Long>()`. Every other call leaves them to Kotlin, which infers them from the arguments: `largest(items, { ... }, ::cn_copy_Item)`. The prelude forms of section 13 write the type arguments that their table shows.
4. An argument of a function type gets a lambda or a callable reference (section 7.6). After lowering, the argument of a `@called` parameter of the prelude is always a lambda.
5. A call in a statement that leaves its value unused is printed as it is: Kotlin reports no unused result.

### 7.12 `&` arguments

The representation of an `&` parameter decides the call (VAL6; `../toolchain/ir.md`, section 11.4, row 7):

| Representation | The callee | The call |
| --- | --- | --- |
| `MutRepr::Native` (a record, an array, a map, a set, a `TextWriter`) | `x: T'` | `f(xs)`: the object itself; `f(items[cnIndex(0L, items.size)])` for an element |
| `MutRepr::StoreBack`, one parameter, result `void` | returns `T'` | `val cn_t1: T' = f(x)`, then `x = cn_t1` (row 7, caller points 2 and 4) |
| `MutRepr::StoreBack`, other cases | returns the holder `cn_holder_<f>` | `val cn_t1: cn_holder_take = take(stock, 3L)`, then `stock = cn_t1.p0`, then the result `cn_t1.result` |
| `MutRepr::Builder` (`&s: string`) | `s: StringBuilder` | `val cn_t2: StringBuilder = StringBuilder(name)`, `shout(cn_t2)`, `name = cn_t2.toString()` |
| a `&self` receiver of a row 7 type | `var self = this` when the body assigns `self` (section 5.4) | `val cn_t1: Mode = m.toggle()`, then `m = cn_t1` |

**The holder** (VAL6). Row 7 makes the holder a record with the fields `result` and `p<i>`. Kotlin prints it as a class with `val` fields and no derived function, after the function, with the visibility of the function:

```kotlin
// stock.cn:1
private fun take(stock: Long, k: Long): cn_holder_take {
    var stock = stock
    if (stock < k) {
        return cn_holder_take(false, stock)
    }
    stock = cnIntSub(stock, k)
    return cn_holder_take(true, stock)
}

// stock.cn:1
private class cn_holder_take(@JvmField val result: Boolean, @JvmField val p0: Long)
```

`var stock = stock` is the first statement of a function whose body assigns a store-back parameter (section 5.5; note 17). The holder costs one object for each call; section 14 gives the measure.

**The builder parameter.** `&s: string` is a `StringBuilder` parameter (row 7, point 1). The body appends with `s.append(...)` and reads `s.toString()`. A whole assignment `s = v` is `run { val cn_v: String = <v>; s.setLength(0); s.append(cn_v) }`, so a value that reads `s` sees the old text (CD-kotlin-20). The call makes a builder temporary from the place (row 7, caller point 5): `StringBuilder(name)` copies the text one time, and `name = cn_t2.toString()` copies it back. A caller whose own place is a builder passes it with no temporary.

### 7.13 Async forms and the other nodes

| IR | Kotlin |
| --- | --- |
| `Await(e)` | `<e>`: a call of a `suspend` function suspends by itself; `cnAwait(t)` for a task (section 10) |
| `Spawn(call)` | `cnSpawn { <call> }` (section 10) |
| `Try(e)` | never: row 6 rewrote it |
| `Foreign`, `ToCanoa` | never: only an IR for TypeScript holds them (`../toolchain/ir.md`, section 4.8, rule 4) |
| `Chain` | the plain form: one native call for each step and the reducer (section 13) |
| `Unary(Neg)`, `Binary` | `../language/numbers-and-text.md`, section 6, and section 8 |
| `Call` with `fit_test` | the conversion forms of section 8 |

## 8. Numbers

The operator tables of `../language/numbers-and-text.md`, section 6, are normative for Kotlin: section 6.1 for `int`, 6.2 for `float`, 6.3 for the whole-number types, 6.4 for `f32`, 6.5 for the conversions and 6.6 for the checks of an element access. The printer selects the row by the marks of the node (`OpMark`, `fit_test`; `../toolchain/ir.md`, section 6.4). This section shows the four forms that the task of a target chapter names, in one function.

```canoa
export fn stats(xs: int[], i: int, d: int): string {
  const total = xs[i] + xs[i + 1]
  const avg = total / d
  const q = total.div(d)
  const small = i8(total)
  const w = i32(small) + i32.MAX
  return `${avg} ${q} ${small} ${w}`
}
```

```kotlin
// stats.cn:1
fun stats(xs: MutableList<Long>, i: Long, d: Long): String {
    val total: Long = cnIntAdd(xs[cnIndex(i, xs.size)], xs[cnIndex(cnIdxCheckedAdd(i, 1L), xs.size)])
    val avg: Double = (total.toDouble() / d.toDouble())
    val q: Long = cnIntDiv(total, d)
    val small: Byte = cnToI8(total)
    val w: Int = small.toInt() + 2147483647
    return StringBuilder(67).also { cn_o -> cnAppendFloat(cn_o, avg) }.append(" ").append(q).append(" ").append(small).append(" ").append(w).toString()
}
```

| Form | Mark | Kotlin |
| --- | --- | --- |
| checked add | `Checked` | `cnIntAdd(a, b)`: one range test, because two values of the range add to less than 2^54 |
| an index | `Index` check of ERR4 | `xs[cnIndex(i, xs.size)]`; the `+` in index position with `Checked` is `cnIdxCheckedAdd(i, 1L)`, which traps with `index out of range` |
| a conversion with `fit_test` | `fit_test` true | `cnToI8(total)`: traps with `conversion out of range` outside -128 to 127 |
| a conversion without `fit_test` | `fit_test` false | `small.toInt()`: exact |
| a division of `int` | `/` | `(a.toDouble() / b.toDouble())`: the result is a `float` (NUM2) |
| `.div` with `zero_test` | `zero_test` true | `cnIntDiv(a, b)`: traps with `division by zero` |
| `+` of `i32` | (wraps) | `a + b` on `Int`: the native wrap (NUM3) |

With `stats([5, 8, 1], 0, 2)` the program prints `6.5 6 13 -2147483636`. With `stats([5, 8], 1, 2)` it traps with `canoa: trap: index out of range` and the status 70. kotlinc 2.4.10 compiled and ran both under the TEST3 flags.

Rules that only Kotlin needs:

1. A `Counter32` counter is an `Int` (CD-numtext-14; section 7.4).
2. A literal is printed by the Kotlin column of `../language/numbers-and-text.md`, section 2.4: `42L` for `int`, `(-128).toByte()` for `i8`, `255u.toUByte()` for `u8`, `4294967295u` for `u32`, `Int.MIN_VALUE` and `Long.MIN_VALUE` for the least `i32` and `i64`, digits and `uL` for `u64`.
3. A `float` literal is the text of NUM5 with `.0` added when it has no `.` and no `e`: `2.0`, `0.5`, `1e+21`. An `f32` literal is the text of its binary32 value with the suffix `f`.
4. A `char` is an `Int` code point, so a `char` literal is its number: `'a'` is `97`.
5. The runtime functions of `../language/numbers-and-text.md`, section 14.1, are top-level Kotlin functions; the JIT inlines them. Section 12.3 lists them.

## 9. Ownership marks

The printer reads the marks of `../toolchain/ir.md`, sections 6.1 to 6.3, and spells them by section 12.4 of that chapter. Kotlin has no move and no borrow, so most marks print nothing. A copy prints a call.

| Mark | Kotlin text |
| --- | --- |
| `Use` with `Read` (a view) | the value |
| `Store(Plain)` | the value |
| `Store(Move)` | the value |
| `Store(Alias)` | the value |
| `Store(Share)`: a function value, a `Task`, a value of an `extern type`, a shared second reference before later arguments (`share` of VAL4) | the value |
| `Store(Copy(reason))`, type of the class owned | the call of the entry of `FileIr::copy_fns` (`../toolchain/ir.md`, section 8.2): `cn_copy_Item(item)`, `cn_copy_1(tags)`, `cn_p0_copy(item)`, `cnCopyWriter(w)` |
| `Store(Copy(reason))`, type of the class shared heap (`string`, `Bytes`, `Error`, `JsonError`) | the value: a shared heap value is never changed (VAL3) |
| `Store(Copy(reason))` in a read context (the `copy-before` of VAL4) | the call around the argument, the receiver or the operand: `f(cn_copy_1(xs))` |
| a `for` over a `Use` with `Store(Copy(_))` (a snapshot) | `for (x in cn_copy_1(xs))` |
| `BindMark::View`, `BindMark::Moved` | `val x: T' = <part>` |
| `BindMark::Copied(reason)` | `val x: T' = <the copy call of the part>` |
| `LoopKind::View`, `LoopKind::Consume` | `for (x in xs)` |
| `LoopKind::Mut(InPlace)` | section 7.4 |
| `LoopKind::Mut(CopyInOut)` | the temporary of row 17 (below) |
| `Match::consumed` | nothing |
| `Call::consuming`, `Chain::consuming` | nothing: the consuming form of a prelude method is its plain form on Kotlin |
| `frozen` (`CopyReason::FrozenCapture` on a capture) | the copy capture of section 7.6 |
| `LocalRepr::Cell`, `LocalRepr::StackCell` | the variable itself |
| a cell of module state (`ItemKind::State`) | section 5.7 |
| copy in, copy out (`MutPass::CopyInOut`, after row 17) | `var cn_t1: T' = <the place, as a store>`, the access on `cn_t1`, then `<place> = cn_t1` |
| an owned parameter (`ParamMode::Owned`) | `x: T'`: the caller passes a value that it does not use again, or a copy |
| a read-only parameter (`ParamMode::Read`) | `x: T'` |
| an `&` parameter | section 7.12, by its `MutRepr` |
| `TextWriter.toString` (a consuming form that moves the buffer on Rust) | `w.toString()`: it copies the text, and the writer keeps it |
| the copy of a task result at `await t` and in `Task.all` | the copy call for a type of the class owned (`cn_copy_1(cnAwait(t))`); nothing for a `string` and every other shared heap value (VAL4; note 13) |

**The copy reasons.** Every reason of VAL9 prints the same call; only `FileIr::copies` and the probe of TEST7 keep the reason:

| `CopyReason` | Where it stands | Kotlin |
| --- | --- | --- |
| `UsedLater`, `CannotMove`, `ChangesWhileViewed` | a store or a read context | the copy call |
| `ParamStored` | a store of a part of a read-only parameter: `best = item` in `largest`, `.Ok(item)` in `check` (section 16) | `cn_p0_copy(item)`, `cn_copy_Item(item)` |
| `SharedAcrossCall` | a shared variable across a call or an `await` | the copy call |
| `CopyInOut` | the temporary of row 17 | `var cn_t1: T' = cn_copy_T(<place>)` |
| `Capture`, `FrozenCapture` | a capture of a `Keeping` lambda | the `run` form of section 7.6 |
| `SwiftPayload` | Swift only | never on Kotlin |
| `Boundary` | a list from generic or native code stored into a primitive list class (Kotlin only) | `ListOf`: `CnLongList.of(x)` (section 15.4) |
| `Unproved` | every copy with `--ownership=off` (TEST1) | the copy call |

A copy of a plain value, of a handle and of a shared heap value prints nothing, because the IR marks such a store `Plain` or `Share`, or the class is shared heap (values-and-ownership, section 3.1; CD-ownership-2). So the count of printed copy calls of a run equals the count of entries of `FileIr::copies` whose type is of the class owned.

## 10. Async

A program **uses async** when its `main` is `async` or a module of the build unit holds a `spawn` (CD-execution-59). Only then does step 7 write `cn_rt_async.kt`, and only then does the project need kotlinx.coroutines (TGT5, TGT6).

| Canoa | Kotlin |
| --- | --- |
| `async fn f(x: T): R` | `suspend fun f(x: T'): R'` |
| `async (x) => e` | a lambda of the type `suspend (T') -> R'` (section 7.6) |
| `await f(x)` | `f(x)`: a call of a `suspend` function |
| `await t` (`t: Task<T>`) | `cnAwait(t)` |
| `await Task.all(ts)` | `cnAll(ts)` |
| `const t = spawn load(id)` | `val cn_t1: Long = id`, then `val t: CnTask<String> = cnSpawn { load(cn_t1) }` |
| `spawn tick()` as a statement | `cnSpawn { tick() }` |
| `await time.sleep(ms)` | `cnSleep(ms)` |
| `Task<T>` | `CnTask<T'>` |

**The arguments of a spawn** (`../language/execution.md`, sections 7.3 and 7.9). The task stores its callee, its receiver and its arguments at the `spawn`, but a Kotlin lambda reads a variable when its body runs. So `legalize` for Kotlin hoists (`../toolchain/ir.md`, section 9.2) the receiver, a callee value and each argument of the call of a `Spawn` that is not a literal, in order, into temporaries `cn_t<n>` before the statement; the store into each temporary carries the store mark of the argument (a move, a copy or a share). The lambda then reads only literals and temporaries that no code changes. (CD-kotlin-22) `../toolchain/ir.md`, section 9.5, has no row for this, although `../language/execution.md`, section 7.9, prints the temporary `a0`; section 18 reports it.

**The sample.**

```canoa
// tasks.cn
import * as time from "std:time"

async fn load(id: int): string {
  await time.sleep(5)
  if (id < 0) {
    trap("bad input")
  }
  return `item ${id}`
}

export async fn main() {
  let id = 1
  const t = spawn load(id)
  id = 9
  const ts = [spawn load(2), spawn load(3)]
  spawn load(-1)
  const all = await Task.all(ts)
  const first = await t
  print(`${first} ${all.length} ${id}`)
}
```

```kotlin
// tasks.cn:3
private suspend fun load(id: Long): String {
    cnSleep(5L)
    if (id < 0L) {
        cnTrap("bad input")
    }
    return StringBuilder(21).append("item ").append(id).toString()
}

// tasks.cn:11
suspend fun main() {
    var id: Long = 1L
    val cn_t1: Long = id
    val t: CnTask<String> = cnSpawn { load(cn_t1) }
    id = 9L
    val ts: MutableList<CnTask<String>> = mutableListOf<CnTask<String>>(cnSpawn { load(2L) }, cnSpawn { load(3L) })
    cnSpawn { load(-1L) }
    val all: MutableList<String> = cnAll(ts)
    val first: String = cnAwait(t)
    cnPrint { cn_o -> cn_o.append(first).append(" ").append(all.size.toLong()).append(" ").append(id) }
}

// tasks.cn:11
fun cnMain(args: Array<String>): Int = cnStartAsync(args) {
    main()
    0L
}
```

Standard output is `item 1 2 9`, standard error is `canoa: trap: bad input` (the unobserved trap of the task `load(-1)`), and the status is 70 (`../language/execution.md`, sections 7.5 and 3.6, step 10). The first task got 1, not 9. kotlinc 2.4.10 with kotlinx.coroutines 1.10.2 compiled and ran it under the TEST3 flags.

**The supervisor** (`../language/execution.md`, section 7.8; note 8). `cn_rt_async.kt` holds it; section 12.2 gives the whole text. Its parts:

1. `CnTask<T>` holds `running`, `value`, `line` (the trap line), `waiters` and `done`, a `CompletableDeferred<Unit>`.
2. `CnSup` holds the scope, `live` and the wait of `cnWaitAll`.
3. `cnSpawn(start)` adds 1 to `live` and calls `async(start = CoroutineStart.DEFAULT)` in the scope. The body is in a `try`/`catch` of `Throwable`: a `CancellationException` passes on, a `VirtualMachineError` is a limit (`cnLimit`), and every other `Throwable` ends the task with its trap line (`cnTrapLine`). `runBlocking` queues the body, so it starts after the current task reaches its next suspension (ASY5).
4. `cnFinish` stores the outcome, subtracts 1 from `live`, writes an unobserved trap (no waiter) to standard error after a flush and sets `CnState.unobserved`, wakes the waiters and wakes `cnWaitAll` when `live` is 0. In a test program an unobserved trap ends the test as `FAILED` (`../language/execution.md`, section 8.5).
5. `cnAwait` and `cnAll` add their waiters first, wait for `done`, and raise the kept trap again as a `CnTrap` with the same line.
6. `cnRunAsync(body)` runs `runBlocking`, makes the scope `CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]))`, sets the flush hook, runs the body, then completes and joins the supervisor job.
7. **The flush hook** (`../language/execution.md`, section 3.7; note 9). Inside `cnRunAsync`, `CnState.flushHook` is `{ launch { cnFlush() } }`. `cnPrint` calls it when its bytes go into an empty buffer and standard output is not a terminal. The `launch` queues the flush in the scope of `runBlocking`, so the buffer is empty before the isolate waits. The supervisor does not count the flush.
8. **The library case.** Without the start function, the native entry of each `public async fn` calls `cnLibEnter()` first. On its first call it makes the scope `CoroutineScope(SupervisorJob() + d)`, where `d` is the dispatcher of the caller, or `Dispatchers.Main` when the caller has none or runs on a `MainCoroutineDispatcher`; `Dispatchers.Main` queues, and `Dispatchers.Main.immediate` is never used (`../language/execution.md`, section 7.8). A `spawn` before any such call uses `Dispatchers.Main`: on Android that is the main thread, and on the JVM it needs a module that provides a main dispatcher (not verified here). A limit in a task of a library goes to the uncaught-exception handler of the thread and is thrown again (`cnLimit`; `../language/execution.md`, section 5.6).

**What the project needs.** The dependency `org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2` (section 3.8, point 5), and on Android `kotlinx-coroutines-android` for `Dispatchers.Main`. No compiler flag is needed: coroutines are stable in Kotlin 2.2, and the runtime uses no API that needs `@OptIn`.

## 11. The start function, traps and module state

### 11.1 The start function

`cnMain` is printed in the module file of the entry module, after `main`, with the position comment of `main` (CD-execution-8; `../language/execution.md`, section 3.5). Its form depends on the form of `main` (`../language/execution.md`, section 3.2):

| `main` | `cnMain` |
| --- | --- |
| `export fn main()` | `fun cnMain(args: Array<String>): Int = cnStart(args) {`, `main()`, `0L`, `}` |
| `export fn main(args: string[])` | the same with `main(cnArgs())` |
| `export fn main(): int` | `fun cnMain(args: Array<String>): Int = cnStart(args) {`, `main()`, `}` |
| `export fn main(args: string[]): int` | the same with `main(cnArgs())` |
| `export async fn main()`, and the three other `async` forms | the same four forms with `cnStartAsync` in place of `cnStart` |

```kotlin
// shapes.cn:61
fun cnMain(args: Array<String>): Int = cnStart(args) {
    main()
    0L
}
```

The entry file of the project template (MOD3) calls it:

```kotlin
package dev.example.app

import dev.example.app.shapes.cnMain
import kotlin.system.exitProcess

fun main(args: Array<String>) {
    exitProcess(cnMain(args))
}
```

`cnStart` runs the steps of `../language/execution.md`, section 3.6: `cnMark` sets `underMain`, the terminal test and the isolate thread, and copies the arguments (steps 1, 3 and 4); Kotlin installs no handler (step 2); the `try` around the body is the boundary of the main task (steps 6 and 7); `cnStatus` traps with `conversion out of range` outside 0 to 255 (step 8); `cnFlush` runs at the end (step 11); the status goes back to the entry file (step 12). `cnStartAsync` adds steps 5, 9 and 10: `runBlocking` with the supervisor, `cnWaitAll`, and the status 70 after an unobserved trap. `cnArgs()` returns a new list on each call, because `main` owns its argument.

### 11.2 Standard output

1. **The buffer.** `cnPrint(f)` builds the line with `f` and a line feed, encodes it as UTF-8 and puts the bytes into `CnState.buf`, 65536 bytes. When the bytes do not fit, it flushes first; when they are more than 65536 bytes, it writes them at once (`../language/execution.md`, section 3.7).
2. **Without the start function**, and on a thread that is not the isolate, `cnPrint` writes through: `System.out.write`, then `System.out.flush()`.
3. **The terminal test** (L2; note 6). `cnMark` runs `cnIsTerminal()` one time: `System.console()` is `null` when no terminal is attached; else the method `isTerminal` of `java.io.Console`, which JDK 22 added, gives the answer, and on JDK 21 its absence means a terminal, because the JDK 21 `System.console()` returns a console only for a terminal. The method is called by reflection, so the runtime compiles against the JDK 21 floor. When standard output is a terminal, `cnPrint` flushes after each line (flush point 5).
4. **The flush before an `extern fn`** (note 23). `RtOp::Flush` is `cnFlush()`, a statement right before the statement of each call of an `extern fn` (CD-ir-43). `cnFlush` is one length test when the buffer is empty: `if (s.len == 0 || Thread.currentThread() !== s.isolate.get()) return`, and else one write of the bytes and a flush of `System.out`.
5. **The flush hook** of section 10, point 7.
6. **The native writes.** `cnWrite(out, bytes, n)` calls `out.write(bytes, 0, n)` and `out.flush()`. A trap line is one write to `System.err` (`cnErrLine`). The runtime never calls `println` (`../language/execution.md`, section 3.7).

### 11.3 Traps

| Step | Kotlin (`../language/execution.md`, section 5.5) |
| --- | --- |
| Raise | `cnTrap(text)` throws `CnTrap("canoa: trap: " + text)`; `cnNullTrap()` is `cnTrap("null value")` |
| Travel | a JVM exception; through a coroutine it completes the task |
| Boundary | `try`/`catch` of `Throwable` in `cnStart`, `cnStartAsync`, `cnSpawn`, `cnTestRun` and `cnTestRunAsync` |
| Line | `cnTrapLine(e)`: `e.line` for a `CnTrap`; `null` for a `VirtualMachineError` (a limit); `canoa: trap: foreign exception` for every other `Throwable` |
| In the main task | `cnDie(e)`: it passes a `CancellationException` on, calls the trap hook of a test, flushes, writes the line (or the native text of a limit) to `System.err`, and calls `exitProcess(70)` |
| Extra | none |

1. **The traps of generated code.** Each trap of the closed list (`../language/execution.md`, section 5.2) comes from a call of `cnTrap` in the runtime or in generated code: `integer overflow` (`cnIntAdd`), `division by zero`, `conversion out of range`, `invalid char`, `index out of range`, `null value` (`cnNullTrap`), `negative exponent`, `invalid argument`, the initializer traps of `CnCell`, `wrong thread`, and `trap(message)`, which is `cnTrap(message)`.
2. **Native failures.** Generated Kotlin relies on no native failure: every check is a call of the runtime, and every cast that the printer writes is proved. A native exception that reaches a boundary is a foreign exception (`../language/execution.md`, section 5.6).
3. **Limits.** A `VirtualMachineError` (`StackOverflowError`, `OutOfMemoryError`) is never a trap. Under the start function `cnDie` writes its native text and exits with 70. In a library section 10, point 8 holds.
4. **The library case** (`../language/execution.md`, section 5.8). With no start function, nothing catches a trap in Canoa code: the `CnTrap` reaches the native caller through the native entry, which turns every other exception into `CnTrap("canoa: trap: foreign exception")` with `cnEntryTrap` (section 5.10). `cnUnreachable()` throws an `IllegalStateException`: it marks a bug of the compiler, and a boundary reports it as a foreign exception.
5. A trap leaves a lazy cell "failed": the `finally` of `CnCell.get` sets the state 3.

### 11.4 Errors from foreign code

`cnError(e: Exception): CnError` makes the `Error` value of a foreign exception that the catch of an `extern fn` with the result `Result<T, Error>` takes (`../language/interop.md`, section 3.7, rule 5; ERR5). Its rule (CD-kotlin-16; note 10):

1. A `CnTrap` and a `CancellationException` are thrown again: a trap stays a trap (ERR5), and a cancellation is never an error.
2. `name` is `e.javaClass.simpleName`, or `"Error"` when it is empty (an anonymous class).
3. `message` is `e.message`, or `""` when it is `null`.

So `java.io.FileNotFoundException("a.txt (No such file or directory)")` gives `FileNotFoundException: a.txt (No such file or directory)` as its text (`../language/prelude-and-std.md`, section 12.2).

### 11.5 Test programs

A test program has the start function `cnTestMain` (CD-kotlin-7; section 5.11). `cnTestRun` (or `cnTestRunAsync` when the test program uses async) follows the protocol of `../language/execution.md`, section 8.4:

| Event | Kotlin |
| --- | --- |
| no argument | every test, in order |
| one argument, the name of a test | that test and every test after it |
| one argument that names no test | `canoa: unknown test <name>` to standard error, status 2 |
| a test ends | `ok <name>` |
| `assert` or `assertEqual` fails in the test block | `cnFailTest(message, line)` throws `CnFail`; the line `FAILED <name>: <message> at <file>:<line>`, with each line feed of the message written `\n`; the next test runs |
| a trap in a test | `cnDie`: the trap hook of `cnTestBegin` prints `FAILED <name>: <the trap line without "canoa: "> at <file>:<line of the test>`, then the flush, the trap line on standard error, status 70 |
| the end | `cnFlush()`, status 0 |

`CnState.testing` makes `cnArgs()` return an empty list, so `process.args()` is `[]` in a test program (`../language/prelude-and-std.md`, section 18.3).

### 11.6 Module state

A lazy cell is a `CnCell<T>` (section 5.7). `get(name)` runs the table of `../language/execution.md`, section 4.2:

| State | `get(name)` |
| --- | --- |
| 0, not started | sets 1, runs the initializer in `try`/`finally`, stores the value, sets 2 (or 3 when the initializer left with an exception), returns the value |
| 1, running | traps with `<name> is used while it is being initialized` |
| 2, done | returns the value |
| 3, failed | traps with `initializer of <name> failed` |

`set(name, v)` runs `get(name)` first, so a write runs the initializer of a cell that is not done, then stores `v`. A cell made with `CnCell(true) { ... }` (the `--debug` build of section 5.7) tests the thread first (`cnThread`, FFI10). A plain binding needs no cell: its initializer is a constant expression (`../language/execution.md`, section 4.1).

`StateInit::Part` (note 19): a name of a pattern over a lazy cell reads its part through the cell of the pattern, `cn_state_<first>.get("<name>").v0`, and a name over a plain cell is a plain binding of its part (section 5.7). Another module reads and writes a binding of this module as section 5.7 gives.

