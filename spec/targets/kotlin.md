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
- **Runtime files.** The Kotlin files of the runtime (TGT6): `cn_rt.kt`, and `cn_rt_async.kt` when a printed file names one of its items (sections 10 and 12.1).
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
| kotlinx.coroutines | 1.10.2, only when step 7 writes `cn_rt_async.kt` (section 10) | TGT5, TGT6 |

The bytecode target is the JVM floor, so a build on a newer JDK still runs on JDK 21. (CD-kotlin-1)

### 2.2 The flags of generated code

Generated code compiles with no warning under these flags (TEST3; `../toolchain/ir.md`, section 10.3):

```text
-language-version 2.2 -api-version 2.2 -Werror -jvm-target 21
```

`-progressive` is not set: kotlinc warns when the language version is below its own, and `-Werror` makes that warning an error (TEST3). In Gradle the same settings are `languageVersion`, `apiVersion`, `allWarningsAsErrors` and `jvmTarget` of `compilerOptions`; the project sets them, and the compiler never edits a build file (G7).

Each module file and each runtime file starts with the file-level `@Suppress` list of TGT5 (section 15.7). The list holds the diagnostic names that a printed form or the runtime can raise: under these flags kotlinc 2.4.10 reports four of them (`UNCHECKED_CAST`, `REDUNDANT_ELSE_IN_WHEN`, `DIVISION_BY_ZERO`, `USELESS_IS_CHECK`), and section 15.7 gives the forms of the four others.

### 2.3 What generated code never uses

Generated code never uses:

1. a `data class`, for any type (VAL10; section 15.2);
2. a Kotlin string template (`"$x"`, `"${x}"`) or `+` and `+=` on strings: text is built with `StringBuilder.append` (TGT5, STR4);
3. `println`, `print`, `System.out.println` or any write that chooses an encoding or a line end of the platform (`../language/numbers-and-text.md`, section 13.2);
4. `kotlin.Result`, `runCatching`, `Any.toString()` of a Canoa value, `equals` or `compareTo` of a value that can hold a `Double` (VAL10; section 15.3);
5. `lateinit`, `lazy { }`, `by` delegation, `@JvmInline value class`, `Sequence`, `Regex`, reflection (the runtime uses reflection only in the terminal test of section 11.2); an `object` declaration is only a variant with no payload (section 5.2), a companion object (section 5.4), or one of the two objects of the runtime, `CnState` of the part `core` and `CnSup` of `cn_rt_async.kt` (section 12.2);
6. an API that needs `@OptIn`, an experimental feature, or a feature above the language version 2.2;
7. `Char` for a Canoa `char`: a `char` is an `Int` code point (section 4);
8. the native `round` of `kotlin.math` (`../language/numbers-and-text.md`, section 6.1);
9. `!!` on a value that is not proved present; and, in code from a source body, any `!!`, `?:` or `== null` on a value whose type is a type parameter (R4-001; section 7.7). The derived JSON writer holds the one exception, `IsNull` (section 6.5, rule 1);
10. a name of kotlinx.coroutines outside `cn_rt_async.kt`, which is written only when a printed file names one of its items (TGT5; section 10);
11. a call of `kotlin.system.exitProcess` outside the runtime.

## 3. Files, packages and names

### 3.1 Output layout and the path rule

`<out>` is the output folder of the Kotlin target, which PRJ1 wires into the Gradle source set. Step 7 writes these files:

| File | Package | Content | When |
| --- | --- | --- | --- |
| `<out>/<p>.kt` | `<base>.<q>` | the module file of the module with path `p` | always |
| `<out>/cn_rt.kt` | `<base>` | the runtime (section 12) | always |
| `<out>/cn_rt_async.kt` | `<base>` | the async part of the runtime (section 10) | when a printed file names one of its items (section 12.1) |
| `<out>/cn_native_<path>.kt` | the package that the file declares | a copy of a hand-written file (`../language/interop.md`, section 5.1, rule 7) | for each file that a module imports with `kotlin:./` |
| `<out>/cn_rec.kt` | `<base>` | the inline record types of PRJ7 | when a module uses one |
| `<out>/cn_test.kt` | `<base>` | the start function of the test program (section 5.11) | when `options.tests` is on |
| `<out>/.canoa-manifest.json` | | the list of written files (PRJ6) | always |

The path rule (MOD5; CD-kotlin-2):

1. The module path `p` is the path of the source file under the source folder of its package (`src` of `canoa.json`, by default `src/main/canoa/` in a Gradle project; PRJ1, PRJ2), with `/` between parts and without the extension `.cn` or `.canoa` (ID2). A module of a dependency has the package name as its first part (MOD5): `shared/todo.cn` of the dependency `shared` gives `<out>/shared/todo.kt` and the package `<base>.shared.todo`, with the `<base>` of the build unit.
2. In each part of `p`, every `-` becomes `_`. Two modules whose paths are then equal are an error of MOD5, so the rule is injective.
3. The file is `<out>/` followed by `p` and `.kt`. The file `todo/model-store.cn` gives `<out>/todo/model_store.kt`.
4. The package `<base>.<q>` takes the parts of `p` in order, joined by `.`. A part that is a Kotlin keyword (section 3.4) is written in backticks: `todo/in.cn` gives the package ``<base>.todo.`in` ``. kotlinc 2.4.10 compiled and ran ``package dev.example.app.`in`.forms``.
5. A module path never starts with the reserved prefix (MOD5), so no module file is `cn_rt.kt`, `cn_rt_async.kt`, `cn_rec.kt` or `cn_test.kt`, and no module package is `<base>` itself.

A file is written only when its bytes change (PRJ6). Two output roots in one Gradle module are a configuration error (TGT6).

### 3.2 The head of a file

A module file starts with exactly these lines, in this order:

```kotlin
// Generated by canoa from src/main/canoa/shapes.cn. Do not edit.
@file:JvmName("CnFile")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app.shapes

import dev.example.app.*
```

1. The first line is the header line of PRJ6, with the source path from the project root.
2. `@file:JvmName("CnFile")` names the JVM class of the top-level functions. Each module is its own package, so the class `<base>.<q>.CnFile` is unique, and the reserved prefix keeps it apart from every user type. Without it a user type `ShapesKt` would clash with the class of `shapes.kt`. (CD-kotlin-3)
3. The `@Suppress` list is the list of section 15.7.
4. One empty line, the `package` line, one empty line.
5. The import of the runtime: `import <base>.*`. A star import has a lower priority than a declaration of the package and than an explicit import, and a higher one than the default imports of Kotlin. So the runtime type `Result` hides `kotlin.Result`, and a user name of the module is never hidden by a runtime name. kotlinc 2.4.10 compiled the shared sample (section 16) with this import. (CD-kotlin-4)
6. The imports of Canoa modules, one line `import <base>.<q>.<name>` for each `ImportName` of `FileIr::imports`, in the order of that list (`../toolchain/ir.md`, section 11.3, step 12). Section 3.7 lists the places where the printer writes a declaration name. Then the imports of the host functions that the file calls, `import <base>.<name>`, in the byte order of the names (section 5.8, rule 1; CD-interop-2).
7. The foreign imports of the module (FFI4): `import java.io.File`, or `import java.io.File as JFile` for `import { File as JFile } from "java.io"` (`../language/interop.md`, section 5).
8. One empty line, then the items.

The runtime files, `cn_rec.kt` and `cn_test.kt` start in the same way, with the header line `// Generated by canoa from canoa.json. Do not edit.`, with `@file:JvmName("CnRt")`, `@file:JvmName("CnRtAsync")`, `@file:JvmName("CnRec")` and `@file:JvmName("CnTests")`, and with no import of `<base>.*`: they are in the package `<base>` (sections 3.8, 5.11 and 12.1).

Kotlin reports no unused import, so the star import is written in every module file.

### 3.3 The start of each item

Before each top-level item, and before each function inside a type, the printer writes the position comment `// <path>:<line>` of `../toolchain/ir.md`, section 12.3 (CD-architecture-45). `<path>` is the path of the source file under the source folder, with the package name first for a module of a dependency (`shapes.cn`, `todo/model.cn`, `shared/todo.cn`; section 3.1). `<line>` is the line of the start of the span of the origin of the item (`../toolchain/ir.md`, section 4.1, rule 6). A doc comment of the source follows the position comment as a KDoc `/** ... */`. The text of an attribute `@kotlin(...)` follows on its own line (`../language/interop.md`, section 8), then the modifiers.

In the samples of this chapter, a first line `// <name>.cn` names the file of the sample and is not part of the file: the lines of the file count from 1 at the line after it.

The visibility modifier of a printed item (CD-kotlin-5):

| `Vis` of the IR | Kotlin modifier |
| --- | --- |
| `Private` | `private` |
| `Export` | none |
| `Public` | none (the native entry of section 5.10) |

The body `cn_b_<name>` of a `public` function has the modifier of `Export` (`../language/interop.md`, section 10.1, rule 4).

### 3.4 Kotlin keywords (issue 33)

A Canoa name, a field name, a member name or a part of a module path that is one of these words is written in backticks at its declaration and at every use, also at a member access (MOD5, R1-033):

```text
as break class continue do else false for fun if in interface is null object
package return super this throw true try typealias typeof val var when while
dynamic suspend
```

The first two lines are the hard keywords of Kotlin 2.2. `dynamic` and `suspend` are soft, but in the place of a type each starts another type, so `x: suspend` is no type (measured with kotlinc 2.4.21). The other soft keywords and the modifier keywords (`by`, `catch`, `data`, `field`, `inline`, `open`, `value`, ...) are legal names in every place where the printer writes a name, so they take no backticks. The entries `init` and `constructor` of an `enum class` are the exception: their declarations take them, because these words start another member there. The declaration of an entry with a raw value also takes them when the entry is one of these modifier words, because `open(1L)` starts a member (measured with kotlinc 2.4.21): `abstract`, `actual`, `annotation`, `companion`, `const`, `context`, `crossinline`, `data`, `enum`, `expect`, `external`, `final`, `infix`, `inline`, `inner`, `internal`, `lateinit`, `noinline`, `open`, `operator`, `out`, `override`, `private`, `protected`, `public`, `reified`, `sealed`, `tailrec`, `value`, `vararg`. A positional record construction writes no field name (section 7.10); a named argument of a construction takes the backticks too. kotlinc 2.4.10 compiled `` class Event(var `object`: String, var `when`: Long) ``, `` Event(`when` = 2L, `object` = "o") `` and `` e.`object` = "p" ``.

The name of an import is the exception: kotlinc 2.4.21 accepts `` import app.a.`object` as `object` `` and then does not find `` `object` ``. So a module calls an imported name that is one of these words `cn_u_<name>` (`` import app.a.`object` as cn_u_object ``). (CD-kotlin-39)

A type with the name `out` is written `` `out` `` where it is used: `List<out>` starts a projection.

### 3.5 Fixed Kotlin names

The printer writes these Kotlin names with no package:

```text
Any Array ArrayList Boolean Byte ByteArray Character Double Exception Float
Int Integer JvmField JvmName LinkedHashMap LinkedHashSet List Long
LongProgression Map Math MutableList MutableMap MutableSet Nothing Result
Set Short String StringBuilder Suppress UByte UInt ULong Unit UShort
java kotlin maxOf minOf mutableListOf run
```

`JvmName` and `Suppress` are the annotations of the head (section 3.2), `JvmField` the annotation of the field `raw` (section 5.2), `Exception` the type of the `catch` of sections 5.8 and 5.10, `Character` the class of the code-point loop (section 7.4), `Math` the class of the forms of `Math` (section 13), `Integer` the class of `Integer.signum` in the form of `math.sign` (section 13), and `LongProgression` the type of a `Range` (section 4). `Result` is the sealed interface of the runtime (section 12.2), the one runtime name without the reserved prefix: a module may declare a type `Result`, because a module declaration hides a prelude name (CD-prelude-5). The test file of section 5.11 also writes `arrayOf`, but its package `<base>` declares no Canoa name.

A declaration of the package, or an explicit import, hides a default import of Kotlin. A Canoa type `List` in a module would then turn every `List<...>` of the printed module into the user type. A function name is safe when its parameters do not fit the call: kotlinc 2.4.10 took the standard `run`, `mutableListOf` and `minOf` beside user functions `run()`, `mutableListOf()` and `minOf(x: String)` with other parameters. A user function with parameters that fit a printed call would take the call.

So the name table of Kotlin writes a Canoa name that is equal to a fixed Kotlin name as `cn_` followed by the name: a type `List` is `cn_List`, a function `run` is `cn_run`, a local `minOf` is `cn_minOf`. A user name never starts with the reserved prefix, so `cn_List` meets no user name, and no fixed name holds `_`, so it meets no made name of section 3.6. This holds for every user name: a top-level name, a local, a parameter, a type parameter, a field, a method, a static function and a variant. A field or a member name stands after a receiver, but inside a class a field or a member hides a fixed name for the code of the class, and the methods stand in the class (section 5.4). kotlinc 2.4.10 sent the printed `run { val cn_v: Stats = v; this.n = cn_v.n }` to a method `fun run(f: () -> Unit) {}`, so the field kept its old value; a property `run` of a function type did the same; a static function `maxOf(a: Long, b: Long)` took `maxOf(a, b)`; a field `java` made `java.lang.Long.signum(x)` fail ("unresolved reference 'lang'"); a type parameter `List` broke `List<Long>`. A property `run: Long` took nothing, but one rule for every name is simpler than a rule by type. (CD-kotlin-6)

A `public` top-level declaration, a field, a method, a static function or a variant of a `public` type (section 5.2), or a parameter of a `public` function, with such a name is the error `kotlin-reserved-name` in a build unit with the Kotlin target: "`<name>` is a name that the Kotlin output uses; rename it." (CD-kotlin-6) So the native API never shows `cn_<name>` (MOD5). This is the Kotlin form of `swift-reserved-name` (`swift.md`, section 3.4, rule 5). A type parameter is no `public` name, because no native call writes it: it is written `cn_<name>` and is no error (MOD5).

### 3.6 Made names

The printer writes no name of its own (`../toolchain/ir.md`, section 12.5; CD-ir-1). The Kotlin spelling of each made name keeps the canonical spelling of `../toolchain/ir.md`, section 12.5, with one exception, the start function:

| Name | Kotlin spelling |
| --- | --- |
| a temporary `Temp { prefix, n }` | `cn_t<n>`; `cn_i<n>` for the scratch index of role `i`; `cn_s<n>` for the string of a code-point loop |
| a made label | `cn_l<n>` |
| a derived function | `cn_copy_<T>`, `cn_eq_<T>`, `cn_cmp_<T>`, `cn_show_<T>`, `cn_inner_<T>`, `cn_jsonw_<T>`, `cn_jsonr_<T>`; `cn_<kind>_<n>` for a structural type |
| a default of a parameter or a field | `cn_default_<func>_<index>`, `cn_default_<Owner>_<func>_<index>`, `cn_default_<Ty>_<field>` |
| an append form | `cn_<func>_into`; `cn_show_<T>_into`, `cn_inner_<T>_into`; a member `cn_<func>_into` of the type for a method |
| a holder and its fields | the class `cn_holder_<func>` or `cn_holder_<Owner>_<func>`; the fields `result` and `p<i>` |
| the buffer parameter of an append form | `cn_out` |
| a pattern parameter, a pattern cell, a conversion | `cn_arg<index>`, `cn_state_<first>`, `cn_from<n>` |
| a hidden parameter | `cn_p<i>_<k>`, with `k` in `copy`, `eq`, `cmp`, `show`, `inner`, `jsonw`, `jsonr`, `list`; `i` counts from 0 |
| the start function | `cnMain` (MOD3); the start function of a test program is `cnTestMain` (PRJ7) |
| a part of a body over the limit of a JVM method, and its object | `cn_part_<n>`, `CnPart<m>` (section 5.5) |
| the function of a `test` block, `Test { index }` of `../toolchain/ir.md`, section 12.5 | `cn_test_<index>` (CD-kotlin-7) |
| the body of a `public` function | `cn_b_<name>` |
| a lazy cell and its access | `cn_cell_<x>`, `cn_get_<x>` |
| a top-level name that a member hides | `cn_u_<name>` |
| a check line, a wrapper of a host function | `cn_check_<name>`, `cn_x_<name>` |
| an inline record type | `CnRec_<f1>_<f2>...` of PRJ7 |
| names that a printed form adds in its own scope | `cn_v`, `cn_o`, `cn_e`, `cn_k`, `cn_a`, `cn_a<i>`, `cn_f<i>` |

So the derived copy of `Member` is `cn_copy_Member`, and its function reference is `::cn_copy_Member`. A hidden parameter is `cn_p0_copy`, never a camel-case form (L9). A `data class` `copy()` is shallow, so it is never the derived copy (TGT5).

**A member hides a top-level name.** Inside a class, Kotlin reads `size` as the member when the class has one. So for each top-level function, `const` and `let` whose name is also the name of a field or a method of a type of the file, the file imports the item with another name, `import app.shapes.size as cn_u_size`, and writes `cn_u_size` in every place: an import with another name takes the first name away from the whole file, also for an item of the same package. The access function of a lazy cell follows the same rule: the companion object of a type with a lazy `const x` has `cn_get_x`, so the file imports the one of the module, `import app.shapes.cn_get_x as cn_u_cn_get_x`.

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
4. **The Gradle wiring** (PRJ2). One Gradle task class runs `canoa build --target kotlin`. On the JVM its output folder is added with `kotlin.sourceSets.main.kotlin.srcDir(...)` from the task output (`../toolchain/cli-and-projects.md`, section 10.6); on Android with `addGeneratedSourceDirectory` of the variant API. [next]: the Gradle plugin `org.canoalang.canoa` writes this wiring.
5. **The coroutines line.** When the build unit needs `cn_rt_async.kt` (section 10) and the manifest of the module does not list kotlinx.coroutines, `canoa check` reports the line to add (TGT6):

```text
implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
```

### 3.9 The name space of a conformance case

With `EmitOptions::namespace` set (TEST1; `../toolchain/testing.md`, section 6.3), the package `<base>.<id>` stands before the package of each module. `cn_rec.kt` and `cn_test.kt` are in the package `<base>.<id>`, and the runtime stays in the package `<base>`. A case with host files is never built with a name space: FFI2 reaches a host function by a fixed name.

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
| `T[]` | `MutableList<T'>`, made as `ArrayList` | only at the top of a place (section 15.4): `CnLongList` for `int`, `CnDoubleList` for `float`, `CnBoolList` for `bool`, `CnIntList` for `char` and `i32`, `CnByteList` for `i8`, `CnShortList` for `i16`, `CnUByteList` for `u8`, `CnUShortList` for `u16`, `CnUIntList` for `u32`, `CnULongList` for `u64`, `CnFloatList` for `f32` | section 15.4; `i64[]` takes `CnLongList` |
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
| `http.Headers`, `http.Request`, `http.Response`, `http.HttpErrorKind`, `http.HttpError`, `http.FetchOptions`, `http.ServeOptions` | `CnHeaders`, `CnRequest`, `CnResponse`, `CnHttpErrorKind`, `CnHttpError`, `CnFetchOptions`, `CnServeOptions` | | runtime; the types and helpers only (STD4); section 12.4 |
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
// todo.cn:1
private var lastId: Long = 0L

// todo.cn:3
private fun nextId(): Long {
    lastId = cnIntAdd(lastId, 1L)
    return lastId
}

// todo.cn:8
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

// todo.cn:8
fun cn_default_Todo_id(): Long {
    return nextId()
}

// todo.cn:8
fun cn_default_Todo_done(): Boolean {
    return false
}
```

The derived items of `Todo` follow the default functions (section 6). Every field default has a hidden function in the declaring module, with the visibility of the type, `Export` in place of `Public` (CD-ir-19).

**Accessor names.** kotlinc gives each `var` property a getter and a setter: `getOpen` and `setOpen` for `open`, and `isOpen` and `setOpen` for `isOpen`. Two properties of one class can have the same accessor (`open` and `isOpen`, `x` and `X`), and so can a property and a member function (`name` and `fn getName(self)`); kotlinc then reports "platform declaration clash". Such a property is a `@JvmField var`, which has no accessor. Kotlin code reads and writes it in the same way. The rule holds for a record, for a variant with the functions of its enum, and for a class of `cn_rec.kt`. (CD-kotlin-36)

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
                "left" -> Left
                "right" -> Right
                else -> null
            }
        }

        val all: MutableList<Align>
            get() = values().toMutableList()
    }
}
```

`all` builds a new list at each read, because an array is not shared (VAL3).

Inside `from` the variants stand without the name of the enum, because `raw`, `all` or a variant can have that name. `all` names no variant: in a getter `field` is the value of the property.

A variant `entries`, `name` or `ordinal` of an `enum class` would meet a member of `java.lang.Enum`, and a variant `Companion` of any enum the companion object. Such a variant is written `cn_<name>`, and on a `public` enum it is the error `kotlin-reserved-name`. (CD-kotlin-13)

An enum with payload is a `sealed interface`. Each variant is a class nested in it, with one `var` property for each payload field (TYP3: `var` payload fields). A variant with no payload is an `object` when the enum has no type parameter, and a class with no property when it has one. Such a class has `override fun equals(other: Any?): Boolean = other is <V><*>` and `override fun hashCode(): Int = <i>`, where `<i>` is the index of the variant, so two of its values are equal, as an `object` is to itself, also as the key of a `Map` or a `Set`. An enum with a type parameter is a sealed interface also when no variant has a payload (a phantom type parameter, `rust.md`, section 5.1, point 5), and a test of its variant is `is <Name>.<V><*>`. A generic enum gives its type parameters to every variant class, with no variance (CD-kotlin-10):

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

Inside the body of a type the name of a member also hides a type of the module or of an import with the same name: a variant (in `enum Kind { Op(op: Op), End }` the property `op` would have the type `Kind.Op`), a field (`state.idle` in a method of `type Step = { state: int }`), a constant of an `impl`, and `Companion`, `all`, `entries`, `name`, `ordinal` and `raw` of an enum. So a module that declares a type with such a member calls the hidden type by an alias in all of its code, `import app.main.Op as cn_t_Op`, and the type keeps its own name for other modules and for native callers (CD-kotlin-35).

`Result<T, E>` is the sealed interface of the runtime (section 12.2). A module type named `Result` is written `cn_Result` (section 3.5), so it never meets the runtime type. kotlinc 2.4.10 compiled `Result.Ok(item)` against the result type `Result<Item, CnError>`, and `is Result.Err` with no type arguments.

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

An `&self` method of a row 7 type (an enum, for example) has a store-back `self` (`../toolchain/ir.md`, section 11.4, row 7). Kotlin cannot assign `this`. When the body assigns `self`, the method starts with `var self = this`, and every use of `self` in the body is `self` (CD-kotlin-12). The method returns the new value, or a holder. The caller stores it back: `m.toggle()` is `val cn_t1: Mode = m.toggle()` and `m = cn_t1` (row 7, points 2 to 4).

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

A member whose name is `equals`, `hashCode` or `toString` would meet a member of `Any`. On the JVM, `finalize`, `getClass`, `notify`, `notifyAll` and `wait` meet a member of `java.lang.Object`, and in an `enum class` (section 5.2) a member function `clone`, `compareTo`, `describeConstable`, `getDeclaringClass`, `name` or `ordinal` meets a member of `java.lang.Enum`. The name table writes such a member name as `cn_` followed by the name: `fn toString(self)` is `fun cn_toString()`. A call writes the same name. (CD-kotlin-13) The first two groups hold for a method and a static function; a field follows section 3.5. On a `public` type such a name is the error `kotlin-reserved-name` (MOD5), so the native API never shows `cn_toString`. Measured with kotlinc 2.4.21: `fun notify()` in a class gave "accidental override", and `fun finalize()` compiled and would have been run by the garbage collector.

The static members `entries`, `valueOf` and `values` of an `enum class` follow the same two rules, and in an `enum class` all these names also hold for a static function and a constant: `fn compareTo(self, o: Mode)` is `fun cn_compareTo(o: Mode)`, and on a `public` enum the name is the error `kotlin-reserved-name` (CD-kotlin-13).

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

A Kotlin parameter is a `val`. A store-back parameter that the body assigns is copied into a local of the same name as the first statement of the body (note 17). For `export fn bump(&n: int) { n += 1 }`, whose `+` has the mark `Checked`:

```kotlin
fun bump(n: Long): Long {
    var n = n
    n = cnIntAdd(n, 1L)
    return n
}
```

kotlinc 2.4.10 reports no warning for `var n = n`, also with no `@Suppress`; the name `NAME_SHADOWING` stays in the list of section 15.7 for the checkers that report it. The form needs no new name, so row 7 of `../toolchain/ir.md`, section 11.4, needs no change for it (CD-ir-1).

In an `inline fun`, each inline parameter (`../toolchain/ir.md`, section 4.5, rule 6) is `crossinline`, and every other parameter of a function type or of a nullable function type, hidden parameters included, is `noinline` (section 15.6, CD-kotlin-33).

**A body over the limit of a JVM method** (CD-kotlin-43). A JVM method holds at most 65535 bytes of code, and kotlinc stops with "Method too large" above it. A table of 400 rows of 8 numbers passes the limit, and so does a body of 600 `print` calls with holes. An `async` body passes it with 70 calls of `await`, because each `await` keeps and restores every local of the body. The other targets have no such limit. So the printer estimates the code of the body of each function and of each lazy cell from its IR. At an estimate of 60000 bytes or less it prints the body as every other section says. The estimate is higher than the real size for most code, about four times for a `match`, so a body that Kotlin would accept can be printed in parts too. Above it, the printer moves parts of the body to functions of their own, of about 6000 estimated bytes each (HotSpot compiles no method of more than 8000 bytes):

```kotlin
private fun squares(): MutableList<MutableList<Long>> {
    return cnListFor<MutableList<Long>>(5000).also { cn_items -> CnPart1.cn_part_1(cn_items); CnPart1.cn_part_2(cn_items); ... }
}

fun main() {
    var bad: Long = 0L
    val base: Long = 3L
    bad = CnPart2.cn_part_90(base, bad)
    ...
}

private object CnPart1 {
    fun cn_part_1(cn_items: MutableList<MutableList<Long>>) {
        cn_items.add(CnLongList.lit(0L, 1L, 4L, 9L, 16L, 25L, 36L, 49L))
        ...
    }
}
```

1. **Literal data.** A temporary that holds literal data (a literal, a function value with no capture, or an array, a tuple, a record, a variant, a map or a set of such values) goes back to its one use, when this use is in other literal data, in the first value of a local, in an assignment or in a `return` of the same block or of a `Scope` in it. Such a value has no effect and reads no name, so the time when it is made cannot be seen. Then each long array literal of the body, at any depth, makes its list, and each part puts some of the values into the list, in their order.
2. **Runs of statements.** A run of statements of one block goes to one part when no statement leaves the run (`return`, or a `break` or `continue` of a loop around the run), none names `self`, the counter of a range loop around it or a function `equals`, `hashCode` or `toString` (every Kotlin object has members of these names), and no later statement names a local that the run declares. The part takes the locals that the run reads, 100 at most. When the run assigns one local of the body, the part gives its new value back. A run that assigns two such locals is cut before the second one. A part with an `await` is a `suspend fun`. The last statement of a block stays, because the block can end there. A long block inside a statement that stays is split in the same way.
3. **Places.** The functions `cn_part_<n>` count from 1 in the module. They stand after the items of the module in the objects `private object CnPart<m>`, with at most 60000 estimated bytes in each: a JVM class holds at most 65535 constants, and a table of 5000 rows of 8 different numbers has more.
4. **What stays.** A function with type parameters is not split. A body can also stay too large after the split: a run of assignments to several locals, a method that names `self` in every statement, a `match` with thousands of arms, an array literal of thousands of calls (each result is a local that only the literal reads), a `test` block with 850 assertions (each one can leave the block). Then kotlinc refuses the program, and Canoa reports `target-text-error` at the function, with a message that names the limit (`../language/diagnostics.md`, section 7.10, rule 2). The objects do not lift the limits of the class of the module itself: about 2400 lazy cells with 8 numbers each fill its constants.

Measured with kotlinc 2.4.21 on a loaded machine: a table of 5000 rows of 8 numbers compiles in 15 s, 5000 records in 21 s, 5000 `print` calls in 15 s and 400 calls of `await` in 15 s. Before the split, 200 calls of `await` ran for more than 250 s and then failed.

### 5.6 Generic functions and hidden parameters

A generic function keeps its type parameters with no bound (R3-001, R4-002). Each entry of `TypeParam::needs` adds one hidden parameter after the written parameters (FFI9; `../toolchain/ir.md`, section 8.5). The order: the copy functions in type-parameter order, then the constraint functions (each type parameter in order, its constraints in the written order), then the list factories. (note 12)

| Hidden parameter | Kotlin type | What a caller passes for a concrete type `X` |
| --- | --- | --- |
| `cn_p<i>_copy` | `(T) -> T` | `::cn_copy_X`; `::cnSame` for a plain type, a shared type and an `extern type` (VAL3) |
| `cn_p<i>_eq` | `(T, T) -> Boolean` | `::cn_eq_X`; for `float` `::cnEqFloat`, for `f32` `::cnEqF32`; for every other type of the prelude with `==` `::cnEqSame` |
| `cn_p<i>_cmp` | `(T, T) -> Long` | `::cn_cmp_X`; `::cnFloatCompare`, `::cnF32Compare`, `::cnStrCompare`, and `::cnCmpSame` for `bool`, `char` and the whole-number types |
| `cn_p<i>_show` | `(T) -> String` | `::cn_show_X`; `::cnShowPlain` for `bool` and the whole-number types, `::cnShowFloat`, `::cnShowF32`, `::cnShowChar`, and `::cnSame` for `string`; the functions of sections 12.2 to 12.4 for the other prelude types |
| `cn_p<i>_inner` | `(T) -> String` | `::cn_inner_X`; `::cnQuote` for `string`, `::cnQuoteChar` for `char`; for every other type of the prelude, the function passed for `cn_p<i>_show` |
| `cn_p<i>_jsonw` | `(CnJsonWriter, T) -> Unit` | `::cn_jsonw_X`, or the runtime writer of the prelude type |
| `cn_p<i>_jsonr` | `(CnJsonReader) -> T` | `::cn_jsonr_X`, or the runtime reader of the prelude type |
| `cn_p<i>_list` | `() -> MutableList<T>` | `{ ArrayList() }`; with the speed form, the list class of section 15.4 for a primitive element: `::CnLongList` |

A module of Canoa may write a lambda with the same text in place of a runtime function of this table. The runtime functions are there for native callers of a generic `public` function (FFI9). So the part `show` of section 12.1 is written when a module of the build unit has such a function, and the list classes of section 15.4 are written with it when `options.primitive_lists` is on. A native caller may pass `{ ArrayList() }` as the list factory for every type. For a type of `../toolchain/ir.md`, section 8.1, rule 4 (`Error`, `Bytes`), it passes a lambda. (CD-kotlin-41)

The list factory exists only where `../toolchain/ir.md`, section 8.5, rule 3, puts it: for every type parameter when `options.primitive_lists` is on, and for a `public` generic function and a generic `extern fn` also when it is off. In the plain form a private or `export` generic function has no list factory, and the empty literal of a type that holds a type parameter is `ArrayList<T>()`.

A caller that passes its own hidden parameter on writes its name (`item` is `None`). A structural type argument passes its numbered item: `::cn_copy_3`. A hidden parameter of a generic type argument is a lambda that passes the hidden functions of its own arguments: for `Box<int>` in the plain form, `{ cn_v: Box<Long> -> cn_copy_Box(cn_v, ::cnSame) }`. The lambda follows `HiddenArg::hidden` of `../toolchain/ir.md`, section 8.5, rule 4. Its parameters are `cn_v` for a function of one parameter, and `cn_a0` and `cn_a1` for two. A type of `../toolchain/ir.md`, section 8.1, rule 4 passes its runtime function of section 6.7, inside such a lambda when the function has hidden parameters (`Result`).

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
    for (cn_a in 0 until xs.size) {
        val x: T = xs[cn_a]
        if (!cnArrIncludes(out, x, cn_p0_eq)) {
            out.add(cn_p0_copy(x))
        }
    }
    return out
}
```

A call is `dedupe(names, ::cnSame, ::cnEqSame)` for `string[]`. `out.push(x)` stores a part of a read-only parameter, so the store is `copy(param-stored)` (VAL4). `out` is changed in place, so it is a `var` (`Local::changed`, `../toolchain/ir.md`, section 11.3). With the speed form the function has the parameter `cn_p0_list: () -> MutableList<T>` after `cn_p0_eq`, the empty literal is `cn_p0_list()` (TGT5), and the call adds `{ ArrayList() }`.

**TYP4 members in generic code** (R3-001, note 5). A prelude member that returns `X?` for an element type `X` (TYP4: `at`, `first`, `last`, `find`, `pop`, `shift`, `get`, `min`, `max`, `ok`, `err`) is printed as the native member or the runtime function of section 13, which gives one `null` for "absent" and for "a `null` element". A dropped value of such a call is printed with no flatten. Generic code gets no bound, no hidden parameter and no type test for these members.

**R4-001.** In code from a source body, the printer writes no `== null`, `!= null`, `?:` or `!!` on a value whose type is a type parameter `T`. A test on a value of the type `U?` is the native test `x == null` or `x != null`, and `a ?? b` on it is `a ?: b`. A proved unwrap of a value of the type `Optional(Param(i))` is `x as T` (`../toolchain/ir.md`, section 12.4). `UNCHECKED_CAST` is in the list of section 15.7, because kotlinc 2.4.10 reports "unchecked cast of 'T?' to 'T'".

### 5.7 Top-level bindings

A top-level binding is a plain binding or a lazy cell (VAL8; `../language/execution.md`, sections 4.1 and 4.7). The forms (CD-execution-21, note 8):

| Binding | Kotlin text |
| --- | --- |
| a plain `const` of `int`, `float`, `bool` or `string` whose initializer is a literal; a `string` literal has at most 21845 UTF-16 code units | `const val limit: Long = 10L` |
| any other plain `const` | `val origin: Point = Point(0L, 0L)`, `val kib: Long = cnIntPow(2L, 10L)` |
| a plain `let` | `var hits: Long = 0L` |
| a lazy cell `x` (a `const` or a `let`) | `private val cn_cell_x = CnCell<T'>("x", <debug>) { <init> }`, and the access function `cn_get_x()` below; `<debug>` is `true` in a `--debug` build and else `false` |
| a pattern binding over a plain cell | each name is a plain binding with its part of the value |
| a pattern binding over a lazy cell | the cell `private val cn_cell_cn_state_<first> = CnCell<T'>("", <debug>) { <init> }` with its private access function, and for each name `x` a lazy cell of its own, whose initializer reads its part |

**`const val`** (CD-kotlin-34). "A literal" is an initializer that is one `Lit` of `../toolchain/ir.md`, section 4.8, or the sign `-` before a number `Lit`; a template with no hole is a string `Lit`. Every other constant initializer (`../language/execution.md`, section 4.1), also one of these four types, gives a top-level `val`. A Kotlin `const val` needs an initializer that kotlinc can evaluate, and the Kotlin forms of the operators of SYN8 can call the runtime: `const n = 2 ** 10` is `cnIntPow(2L, 10L)`, a comparison of strings calls `cnStrCompare`, a `float` power is `Math.pow`. kotlinc 2.4.10 rejected `const val a: Long = cnIntPow(2L, 3L)` and `const val b: Double = Math.pow(2.0, 3.0)` with "const 'val' initializer must be a constant value". A `val` holds the same value, and another module reads it by the same name. A `string` literal of more than 21845 UTF-16 code units also gives a top-level `val`. A JVM class file holds a constant string in at most 65535 bytes of modified UTF-8, and one UTF-16 code unit takes at most 3 of them. kotlinc 2.4.10 stopped with an internal error ("UTF8 string too large") on a `const val` of 21846 times U+4E00 (65538 bytes). It compiled a `const val` of 21845 times U+4E00, a `const val` of 65535 ASCII letters, and a top-level `val` of 70000 letters (R5-077).

The visibility modifier of section 3.3 is written before `const val`, `val` and `var`. Every use of a lazy cell, also inside the declaring module, goes through `cn_get_x()`: a read is `cn_get_x().value`, a write is `cn_get_x().value = v`. `CnCell` runs the table of `../language/execution.md`, section 4.2 (section 11.6). `<name>` in a trap line is the name of the binding as written, so the cell holds it. The cell of a pattern has no name of its own (`""`): its trap line has the name of the part that started last.

**A string of module state that grows** (`../language/numbers-and-text.md`, section 11.2; CD-kotlin-40). An append to a `string` of a `let`, or to a `string` field of the record that a `let` holds, writes into a buffer of the cell, and the next read of the string stores the text of the buffer one time:

| Use | Kotlin text |
| --- | --- |
| `log += e` | `cn_get_log().text().append(<e>)` |
| `doc.text += e` | `cn_get_doc().text("text", { it.text }, { cn_r, cn_v -> cn_r.text = cn_v }).append(<e>)` |
| a read of `log` or of the whole `doc` | `cn_get_log().value`, `cn_get_doc().value`: every buffer of the cell is stored first |
| a use of `doc.text` | `cn_get_doc().at("text").text`: the buffer of this field is stored first |
| `doc.text = e` | `cn_get_doc().store("text", <e>) { cn_r, cn_v -> cn_r.text = cn_v }`: the buffer is dropped after `e` runs |
| a use of another field | `cn_get_doc().raw.count`: the buffers stay |

A part of `e` that runs code, reads module state or can trap is ready in a local before the append, so nothing reads the string while its buffer is open.

**The access function** (`../toolchain/ir.md`, section 12.5; note 51). The access to a lazy name `x` is a top-level function `cn_get_x()`. It runs the initializer at the first use and gives the cell, a `CnCell<T'>`, whose property `value` is read and, for a `let`, written. Another module imports the function and uses it in the same way: `cn_get_x().value` and `cn_get_x().value = v`. Its visibility is the visibility of `x`. (CD-kotlin-14)

```canoa
// config.cn
export const limit = 10
export let hits = 0
export let names: string[] = loadNames()
export const [lo, hi]: [int, int] = bounds()
```

```kotlin
// config.cn:1
const val limit: Long = 10L

// config.cn:2
var hits: Long = 0L

// config.cn:3
private val cn_cell_names = CnCell<MutableList<String>>("names", false) {
    return@CnCell loadNames()
}
fun cn_get_names(): CnCell<MutableList<String>> = cn_cell_names.use()

// config.cn:4
private val cn_cell_cn_state_lo = CnCell<CnTuple2<Long, Long>>("", false) {
    return@CnCell bounds()
}
private fun cn_get_cn_state_lo(): CnCell<CnTuple2<Long, Long>> = cn_cell_cn_state_lo.use()

// config.cn:4
private val cn_cell_lo = CnCell<Long>("lo", false) {
    return@CnCell cn_get_cn_state_lo().value.v0
}
fun cn_get_lo(): CnCell<Long> = cn_cell_lo.use()

// config.cn:4
private val cn_cell_hi = CnCell<Long>("hi", false) {
    return@CnCell cn_get_cn_state_lo().value.v1
}
fun cn_get_hi(): CnCell<Long> = cn_cell_hi.use()
```

A write of a name of a pattern over a lazy `let` stores the value in the cell of that name; the cell of the pattern keeps the value of the initializer.

In another module, with `import dev.example.app.config.hits` and `import dev.example.app.config.cn_get_names`:

```kotlin
hits = cnIntAdd(hits, 1L)
cn_get_names().value.add("new")
cn_get_names()
cn_get_names().value = mutableListOf<String>()
```

A write calls `cn_get_x()` first, so the initializer runs before the new value is computed.

A plain binding of another module is imported by its name and read and written by its name: Kotlin allows an assignment to an imported top-level `var`.

**The thread check** (FFI10; `../language/execution.md`, section 4.8). In a build with the mode `--debug`, which only the Kotlin printer reads (`../toolchain/ir.md`, section 12.1), a plain `let` gets accessors that test the thread, and each lazy cell is made with the check on:

```kotlin
var hits: Long = 0L
    @JvmName("cn_get_hits")
    get() {
        cnThread()
        return field
    }
    @JvmName("cn_set_hits")
    set(v) {
        cnThread()
        field = v
    }

private val cn_cell_names = CnCell<MutableList<String>>("names", true) {
    return@CnCell loadNames()
}
```

So every use is tested, and the text of a use does not change with the build mode. The JVM names keep the accessors apart from a function `getHits` and from the accessors of another `let`, `Hits`. A plain `const` has no test (CD-execution-22). (CD-kotlin-15)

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
} catch (cn_e: Exception) {
    Result.Err<String, CnError>(cnError(cn_e))
}

// device.cn:7
private val cn_check_loadNote: suspend (Long) -> String? = ::loadNote

// device.cn:8
private fun <T> cn_check_first(xs: List<T>, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): T? = first(xs, cn_p0_copy, cn_p0_list)

// device.cn:9
private typealias Path = java.nio.file.Path

// device.cn:11
fun greeting(): String {
    val tags: MutableList<String> = cnListFor<String>(2).also { cn_items -> cn_items.add("canoa"); cn_items.add("demo"); }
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
5. **`Result<T, Error>`** (ERR5). The host form gets the wrapper `cn_x_<name>` with the visibility of the `extern fn` (CD-interop-6); every call of the `extern fn` calls the wrapper. The inline form has the same `try` around the text inside its own function. When `T` needs the entry conversion of section 5.10, it stands inside the `try`: `Result.Ok<Long, CnError>(cnIntIn(readCount(key)))` for `Result<int, Error>`, and the inline form converts its text in the same way. The `CnTrap` of a failed check reaches `cnError(cn_e)`, which throws it again (`../language/interop.md`, section 3.7, rule 7). `cnError(cn_e)` throws `e` again when it is a `CnTrap` or a `CancellationException`, and otherwise makes the `CnError` of section 12.2; so the two tests of `../language/interop.md`, section 3.7, rules 3 and 4, stand in one place (CD-kotlin-16). The `catch` of `Exception` never takes a `VirtualMachineError`, so a limit passes (ERR3, point 3).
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
    } catch (cn_e: Exception) {
        throw cnEntryTrap(cn_e)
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
    return StringBuilder(41).append(done).append(" of ").append(list.size.toLong()).append(" done").toString()
}
```

**The native entry** (CD-kotlin-17):

1. Its head is the head of the body with the native types of `../language/interop.md`, section 9.2: a read-only array, map and set is `List<T'>`, `Map<K', V'>` and `Set<T'>`; an `&` one is `MutableList<T'>`, `MutableMap<K', V'>` and `MutableSet<T'>`. It has the hidden parameters of all three groups (copy, constraints, list factories; FFI9 note 4) and no default value (CD-interop-47).
2. Its body is one `try`. In it, for each parameter in order:
   - a read-only collection is converted to the type of the body: `val cn_a<i> = cnListIn(x)`, `cnMapIn(x)`, `cnSetIn(x)`. These functions return the argument itself when it is a mutable JVM collection, and copy it when it is a read-only Kotlin collection (`emptyList()`), which no cast to `MutableList` accepts. `cnListIn` also copies a list that is not `RandomAccess` (a `LinkedList`), because a loop reads each element by its index (section 9). When the element type holds a collection, a cast to the full type of the body follows: `cnListIn(rows) as MutableList<MutableList<Long>>`. A read-only parameter is never changed (VAL5), so the cast is safe;
   - the entry conversion of section 9.4 of that chapter runs on the parameter: the **check** below;
   - then `return cn_b_<name>(<the arguments>)`.
3. The `catch (cn_e: Exception)` throws `cnEntryTrap(cn_e)`: the exception itself when it is a `CnTrap` or a `CancellationException`, and else a new `CnTrap` with the line `canoa: trap: foreign exception` (ERR3, point 7; `../language/execution.md`, section 5.8). A `VirtualMachineError` is not an `Exception`, so a limit passes unchanged.
4. A `public async fn` gives a `suspend` entry and a `suspend` body.

**The check** of a value `e` of the type `T` is the visit of `../language/interop.md`, section 9.4, for the parts that need work (an `int` and a `char` at every depth, and a function value at the top of the value; `../language/interop.md`, section 9.4, rule 1):

| Part | Kotlin |
| --- | --- |
| `int` | `cnIntIn(e)` |
| `char` | `cnCharIn(e)` |
| `T?` | `e?.let { cn_v -> <check of cn_v> }` |
| `T[]`, `Set<T>` | `for (cn_e in e) <check of cn_e>` |
| `Map<K, V>` | `for ((cn_k, cn_e) in e) { <check of cn_k>; <check of cn_e> }` |
| tuple | the check of `e.v0`, `e.v1`, ... in order |
| a record or an enum | `e.cnIn()`; for a generic type `e.cnIn(<one lambda for each type parameter>)` |
| a function value `(A) => R` | at the top of the value: the wrapper `{ cn_a0: A' -> <check of the result of e(cn_a0)> }` stored into `cn_a<i>`; a function value given to native code gets the wrapper that checks its arguments; inside a `T?` at the top, `val cn_a<i> = e?.let { cn_v -> <the wrapper of cn_v> }`. Below the top: nothing (`../language/interop.md`, section 9.4, rule 1) |

The wrappers compose (`../language/interop.md`, section 9.4, "The wrappers compose"). The wrapper of a native function value gives each Canoa function value that it passes the wrapper that checks its arguments. The wrapper of a Canoa function value given to native code gives the same wrapper to a Canoa function value that it returns.

A nested loop reuses the name `cn_e`: `for (cn_e in e) for (cn_e in cn_e) cnIntIn(cn_e)` checks an `int[][]`; kotlinc 2.4.10 gives no warning for it. The value of a parameter of the type `int` or `char` is passed on as it is, after the check.

**The member `cnIn()`** (CD-kotlin-17). The class of each record, and each variant class of an enum, whose fields hold a part that needs work gets the member `fun cnIn()`, after `hashCode`. Its body checks each such field in field order, with the forms of the table. A field is below the top of the value, so only its `int` and `char` parts need work there. A field of function type gets no check and no wrapper (`../language/interop.md`, section 9.4, rule 1; section 9.5, may-not 11). So a function field alone does not give a class the member, and a class whose fields hold no `int` part, no `char` part and no part whose type is a type parameter has no `cnIn()`. The sealed interface of such an enum declares `fun cnIn() {}`, and the variant classes that need work write `override fun cnIn()`. A generic record or enum whose fields use a type parameter gets `fun cnIn(cn_f0: (A) -> Unit, cn_f1: (B) -> Unit, ...)`, with one check function for each type parameter, in their order (the names `cn_f<i>` of `../toolchain/ir.md`, section 12.5). Its sealed interface declares `fun cnIn(cn_f0: (A) -> Unit, ...) {}`. The member calls the check function on a field of that type (`cn_f0(value)`), also inside the forms of the table, for example for a field `T[]`. It passes a check function on to the `cnIn` of a field of a generic type (`b.cnIn(cn_f0)`). The entry knows the type arguments, so it passes the check of each one: `{ cn_v -> cnIntIn(cn_v) }` for `int`, and `{}` for a type argument that needs no work. A field of a generic type inside a record passes its checks in the same way. Where the type argument is a type parameter of the boundary function, the entry passes `{}` (`../language/interop.md`, section 9.4, rule 6). A type that needs no work once its type arguments are put in gets no call. A record type that holds itself, through an array for example, is checked by the recursion of `cnIn()`.

**The recorded API** (MOD2; `../language/interop.md`, section 10.2). `print_api` writes each head with the function that writes it in the module file:

```text
canoa-api 1 kotlin

module todo
type Todo: class Todo(var id: Long, var title: String, var done: Boolean)
fn summary: fun summary(list: List<Todo>): String [free]
```

The entries are in the byte order of the Canoa names, so `Todo` comes before `summary`.

The head of a function is the native entry up to its body. The head of a record is its class line up to `{`. The head of an enum without payload is `enum class <Name> { <variants> }`, with a raw value `enum class <Name>(@JvmField val raw: String) { A("a"), B("b") }` (`Long` and `A(1L)` for raw values of `int`), the class line of section 5.2 with the constants and without the companion object. The head of an enum with payload is `sealed interface <Name> { class V(var f: F'); object W }`, with the variant heads in declaration order and `;` between them. The head of an alias and of an `extern type` is its `typealias` line, and of a `const` its `const val` or `val` line without the value (`const val limit: Long`). Runs of white space are one space (CD-interop-38).

An `extern` declaration that is not `public` has no line in the recorded API. The hover prints its entry with `ApiDecls::One`, with the native text of `../language/interop.md`, section 10.2, rule 6: for an inline `extern fn`, the head of its generated function as the module file holds it; for a host-form `extern fn`, the head of its host function; for an `extern type`, its alias. The host forms `extern fn deviceName(): string` and `extern fn readSetting(key: string): Result<string, Error>` give `fun deviceName(): String` and `fun readSetting(key: String): String`.

**Types.** A `public` record is the class of section 5.1 with its `var` fields; a `public` enum is the `enum class` or the `sealed interface` of section 5.2. A host calls `Todo(1L, "a", false)`: every field is passed (CD-interop-47).

kotlinc 2.4.10 compiled this module with a hand-written caller under the TEST3 flags. `summary(listOf(Todo(1L, "a", true), Todo(2L, "b", false)))` gave `1 of 2 done`, `summary(emptyList())` gave `0 of 0 done`, and a `Todo` with the `id` 2^60 gave the `CnTrap` with the line `canoa: trap: conversion out of range`.

A test of the suite of the Kotlin target calls `public fn f(b: Box<int>): int` with a `value` of 2^60, and the call gives the `CnTrap` with the line `canoa: trap: conversion out of range`. kotlinc 2.4.10 under the TEST3 flags compiled the generic forms of `cnIn`: a generic class, a sealed interface, `Box<Box<Long>>`, `Box<Long>?`, and `Pair<Long, T>` with `{}`; a value of 2^60 trapped (ruling R5-043). It also compiled the wrapper inside a `T?` at the top, which traps on a result of 2^60. A native function value in a record field gets no wrapper, so its result 2^60 enters unchecked, as `../language/interop.md`, section 9.5, may-not 11, says (ruling R5-040).

### 5.11 Tests

A `test` block (MOD4) exists only when `options.tests` is on. It is the function `cn_test_<index>` with no parameter and no result, where `<index>` is `Test::index`, the position of the test in its file from 0 (CD-kotlin-7). It is `internal`, so the test file of step 7 calls it from the package `<base>`, and it is `suspend` when the body holds `await` (CD-execution-43).

A failure directly in the block (`StmtKind::FailTest`, CD-execution-46) is `cnFailTest(<message>, <line>L)`. The message of `assertEqual(a, b)` is built from the inner texts of the two values (STR7):

```kotlin
// counter.cn:12
internal fun cn_test_1() {
    val cn_t1: Long = next()
    val cn_t2: Long = 3L
    if (!(cn_t1 == cn_t2)) {
        cnFailTest(StringBuilder(47).append("expected ").append(cn_t2).append(", got ").append(cn_t1).toString(), 13L)
    }
}
```

Step 7 writes the test file `<out>/cn_test.kt` in the package `<base>` (`@file:JvmName("CnTests")`). It holds the start function `cnTestMain` of the test program (CD-execution-50), with the tests in the order of `../language/execution.md`, section 8.3:

```kotlin
// Generated by canoa from canoa.json. Do not edit.
@file:JvmName("CnTests")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app

fun cnTestMain(args: Array<String>): Int = cnTestRun(args, arrayOf(
    CnTest("first", "counter.cn", 8L),
    CnTest("second", "counter.cn", 12L),
    CnTest("traps", "counter.cn", 16L),
    CnTest("fresh", "counter.cn", 21L),
)) { cn_k ->
    when (cn_k) {
        0 -> dev.example.app.counter.cn_test_0()
        1 -> dev.example.app.counter.cn_test_1()
        2 -> dev.example.app.counter.cn_test_2()
        3 -> dev.example.app.counter.cn_test_3()
        else -> cnUnreachable()
    }
}
```

`CnTest` holds the name, the file and the line of the keyword `test` (CD-execution-54). The call of a test names it with its full package, so no import is needed. When the test program uses async (ASY6), the function is `cnTestRunAsync` and the lambda is `suspend`. The entry file of the scratch host, `src/main/kotlin/cn_entry.kt`, is written by the tool (`../toolchain/cli-and-projects.md`, section 11.5):

```kotlin
// Generated by canoa from canoa.json. Do not edit.
package cn_scratch

import kotlin.system.exitProcess

fun main(args: Array<String>) {
    exitProcess(dev.example.app.cnTestMain(args))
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

1. **Names.** `cn_copy_<T>`, `cn_eq_<T>`, `cn_cmp_<T>`, `cn_show_<T>` and `cn_show_<T>_into`, `cn_inner_<T>` and `cn_inner_<T>_into`, `cn_jsonw_<T>`, `cn_jsonr_<T>` for a named type; `cn_<kind>_<n>` for a structural type (section 3.6; L9).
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

// shapes.cn:7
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
| `E[]`, `E` not shared | `return cnArrMap(x, { e: E', _: Long -> <part(copy, e)> })`, the form of `array.map` (section 13); the lambda leaves out the index, so its second parameter is `_: Long` (section 7.6) |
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

// shapes.cn:7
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

// shapes.cn:7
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
2. A template as a value is one `StringBuilder(c)` chain, or one `cnText(c)` chain when each part is a text or a variable (section 7.9, rule 1). In the append form the chain is broken into statements wherever a part is not one `.append` call (`../language/numbers-and-text.md`, section 11.1). `c` is the count of the units of the literal parts plus 16 for each hole (`../toolchain/ir.md`, section 12.4).
3. The inner text of a `string` or a `char` is `$Quote(e)`, printed `cnQuote(e)`, and appended with `.append(...)`. The inner text of an optional `e` is the `Cond` `if (e == null) "null" else <inner text of e!!>`. The inner text of a raw-value enum with `string` raw values is a call of its `Inner` item, `cn_inner_<T>`, or `cn_inner_<T>_into` in an append form. The enum has the item next to its type, used or not, and each arm of the item returns the raw value in double quotes as a literal (`../toolchain/ir.md`, sections 8.1 and 8.3.3; ruling R5-015). The inner text of a type parameter is a call of the hidden `cn_p<i>_inner` (section 6.6).
4. The text of a `float` part is `cnAppendFloat(out, e)` (NUM5); of an `f32` part `cnAppendFloat(out, e.toDouble())`; of an `int` part `.append(e)`.
5. The items of an array, a set and a map write into a builder `s` (CD-numtext-29) and return `s.toString()`:

```kotlin
// shapes.cn:7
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

// shapes.cn:7
private fun cn_show_4_into(cn_out: StringBuilder, x: MutableList<String>) {
    cn_out.append("[")
    for ((i, e) in x.withIndex()) {
        if (i.toLong() > 0L) {
            cn_out.append(", ")
        }
        cn_out.append(cnQuote(e))
    }
    cn_out.append("]")
    return
}

// shapes.cn:79
private fun cn_show_8(x: MutableMap<String, Long>): String {
    val s: StringBuilder = StringBuilder()
    s.append("Map {")
    var n: Long = 0L
    for ((k, v) in x) {
        s.append(if (n == 0L) " " else ", ")
        n += 1L
        s.append(cnQuote(k)).append(": ").append(v)
    }
    s.append(if (n == 0L) "}" else " }")
    return s.toString()
}

// shapes.cn:79
private fun cn_show_8_into(cn_out: StringBuilder, x: MutableMap<String, Long>) {
    cn_out.append("Map {")
    var n: Long = 0L
    for ((k, v) in x) {
        cn_out.append(if (n == 0L) " " else ", ")
        n += 1L
        cn_out.append(cnQuote(k)).append(": ").append(v)
    }
    cn_out.append(if (n == 0L) "}" else " }")
    return
}
```

6. `for i, e of x #entries` is `for ((i, e) in x.withIndex())`: `i` is the `Int` counter of a loop over a length (TGT5, indexes), and `i.toLong()` gives the `int` of the comparison.
7. The interval analysis proves the counter `n` of the map item: it starts at 0 and grows by 1 for each entry, and a collection never holds more than 2^31 - 1 elements (G10, point 8). So `n += 1` is an add without a check, printed `n += 1L` (section 8). Rust prints the same node `n = n.wrapping_add(1i64)`.
8. The append form of a structural text item builds into `cn_out` in place of `s` and ends with `return` (`../toolchain/ir.md`, section 10.2.9, rule 6, form A, case 2; CD-ir-38). `cn_show_Item_into` calls `cn_show_4_into`, and `print(byTag)` calls `cn_show_8_into` (section 16). The plain items `cn_show_4` and `cn_show_8` stay, although no item of the sample calls them: on Kotlin row 22 removes only JSON items (`../toolchain/ir.md`, section 11.4).

**Numbers and position comments of structural items.** Lowering numbers the structural items of a file in the order of the first need (`../toolchain/ir.md`, section 8.2; CD-ir-9), on the IR that all targets share. In `shapes.cn` the items of `Item` need `#1` (copy of `string[]`), `#2` (equality of `string[]`), `#3` (equality of `string?`), `#4` (text of `string[]`), and its JSON writer and reader need `#5` to `#7` (the JSON items of `string[]` and `string?`); `print(byTag)` needs `#8` (text of `Map<string, int>`). Kotlin removes the JSON items that no kept item names (row 22), so `cn_jsonw_Item`, `cn_jsonr_Item` and `#5` to `#7` are not printed, and the printed numbers are 1, 2, 3, 4 and 8. The position comment of a structural item gives the start of the span of the node that first needed it. A node inside a derived item has the span of the declaration of its type (`../toolchain/ir.md`, section 4.1, rule 6), so `#1` to `#4` name line 7, the line of `export type Item`, and `#8` names line 79. `legalize` keeps the numbers of lowering (TOOL12).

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
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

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

// store.cn:5
private fun cn_jsonw_1(w: CnJsonWriter, x: MutableList<String>) {
    w.beginArray()
    for (e in x) {
        w.writeString(e)
    }
    w.endArray()
}

// store.cn:9
private fun cn_jsonr_2(r: CnJsonReader): MutableList<String> {
    var xs: MutableList<String> = ArrayList<String>()
    if (r.readArray()) {
        while (r.nextElem()) {
            xs.add(r.readString())
        }
    }
    return xs
}

// store.cn:9
private fun cn_jsonr_3(r: CnJsonReader): String? {
    if (r.readNull()) {
        return null
    }
    return r.readString()
}

// store.cn:5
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

// store.cn:9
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

// store.cn:5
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

// store.cn:9
private fun cn_jsonr_Shape(r: CnJsonReader): Shape {
    val kind: String? = r.findKind()
    if (kind == null) {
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

**Position comments.** `Item` and `Shape` are declared in another file, so the span of their declarations is not a span of `store.cn`: a span is a range of the text of one file (`../toolchain/ir.md`, section 4.1). A JSON item of a named type of another module therefore has the span of the node of this file that first needs it, and every node inside it has that span too. So the writers name line 5 (`json.encode(item)`) and the readers name line 9 (`json.decode<Item>(text)`), and so do the structural items that they need first. (CD-kotlin-28; section 18, problem 8, reports the gap in `../toolchain/ir.md`.)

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
| | | `NextMapKey(r)` | `r.nextMapKey()` |
| `BeginArray(w)`, `EndArray(w)` | `w.beginArray()`, `w.endArray()` | `ReadArray(r)`, `NextElem(r)` | `r.readArray()`, `r.nextElem()` |
| `IsNull(x)` | `x == null` | `Skip(r)` | `r.skip()` |
| | | `FindKind(r)` | `r.findKind()` |
| | | `Fail(r, m)` | `r.fail(m)` |
| | | `FailMember(r, name, m)` | `r.failMember(name, m)` |
| | | `TakeError(r)`, `PutError(r, e)` | `r.takeError()`, `r.putError(e)` |
| | | `Absent(r, name)` | `r.absent(name)` |
| | | `Unknown(t)` | `cnJsonUnknown(t)` |

Rules:

1. **Generic fields** (R4-002). A field whose type is a type parameter is written only when `!(x.f == null)`: `IsNull(x)` is `x == null`, the one place where generated code tests a value of a type parameter against `null` (R4-001). The reader keeps `ki`, and for a missing key reads `val ai = r.absent("f")`, then `vi = cn_p<j>_jsonr(ai)` and `ei = ai.takeError()` (`../toolchain/ir.md`, section 8.3.4, step 4). The value of such a field in the result is `vi as T`, never `vi!!`, because the value can be `null` (`../toolchain/ir.md`, section 12.4).
2. **The plain value** of a type is the value of `../toolchain/ir.md`, section 8.3.4: `0L`, `0.0`, `false`, `""`, `0` for a `char`, an empty list made with `ArrayList`, `null` for an optional, the first variant of an enum without payload, and for `Shape` its first variant `Shape.Circle(0.0)`.
3. **The paths of `missing field` and of `kind`.** Step 4 of the record reader prints `FailMember` of `../toolchain/ir.md`, section 7.4, as `r.failMember("<field>", "missing field")`. `findKind()` keeps the error of a value that is not an object, of a depth above 512 and of the member `kind`, passes the value and gives `null`. The enum reader then returns its plain value. For a `kind` that names no variant, the reader prints `r.failMember("kind", cnJsonUnknown(kind!!))` and `r.skip()`. (CD-kotlin-18)
4. **Unknown variant.** The message is `cnJsonUnknown(kind)`, the form of `Unknown` of `../toolchain/ir.md`, section 7.4: `unknown variant ` and the kind as `encode` writes a string (`unknown variant "Squre"`; `../language/prelude-and-std.md`, section 17.6). For a raw-value enum with `int` raw values it is the overload for `Long`, with the digits (`unknown variant 7`).
5. **The entry points.** `json.encode(x)` is `cnJsonEncode(x, ::cn_jsonw_T)` and `json.decode<T>(text)` is `cnJsonDecode(text, ::cn_jsonr_T)`: the key passes its hidden argument like any generic function (TYP13). `cnJsonDecode` returns `Result.Err` with the kept error, or `Result.Ok` with the value.
6. A `Map<string, V>` writes `w.key(k)` for each entry. Its reader reads each key with `r.nextMapKey()` and puts it into the map. A `Map<K, V>` with another key type writes an array of pairs (STD3).

kotlinc 2.4.10 compiled `store.kt` with the shared sample and the declarations of the JSON part of the runtime (section 12.3) under the TEST3 flags, with no warning. The writer of the part `json` ran in the checks of section 16.6; no body of the reader ran for this chapter (section 12.3).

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

The inner text of a field whose type is a type parameter is a call of the hidden `cn_p<i>_inner` (`../toolchain/ir.md`, section 8.3.3). The text item of `Box<T>` calls only that function, and it takes both text functions (section 5.6). `print(Box<string> { value: "a" })` passes `cnTestQuote` as the inner text and prints `{ value: "a" }` (STR7).

### 6.7 Derived functions in the runtime

`RtOp::Builtin(kind)` of `../toolchain/ir.md`, section 7.4, names a function of the runtime (sections 12.2 to 12.4):

| Type | Copy | Eq | Compare | Show | JSON writer | JSON reader |
| --- | --- | --- | --- | --- | --- | --- |
| `Bytes` | (shared) | `cnBytesEq(a, b)` | (not `Comparable`) | (not `Display`) | `cnJsonwBytes(w, x)` | `cnJsonrBytes(r)` |
| `Error` | (shared) | `cnErrorEq(a, b)` | (not `Comparable`) | `cnShowError(x)`, `cnShowErrorInto(out, x)` | `cnJsonwError(w, x)` | `cnJsonrError(r)` |
| `http.Headers` | `cnCopyHeaders(x)` | `cnHeadersEq(a, b)` | (not `Comparable`) | `cnShowHeaders(x)`, `cnShowHeadersInto(out, x)` | `cnJsonwHeaders(w, x)` | `cnJsonrHeaders(r)` |
| `json.Value` | `cnCopyJsonValue(x)` | `cnJsonValueEq(a, b)` | (not `Comparable`) | `cnShowJsonValue(x)`, `cnShowJsonValueInto(out, x)` | `cnJsonwValue(w, x)` | `cnJsonrValue(r)` |
| `TextWriter` | `cnCopyWriter(x)` | | | | | |

| `Result` | `cn_copy_Result` | `cn_eq_Result` | `cn_cmp_Result` | `cn_show_Result`, `cn_show_Result_into` | `cn_jsonw_Result` | `cn_jsonr_Result` |
| `json.JsonError` | `cn_copy_JsonError` | `cn_eq_JsonError` | `cn_cmp_JsonError` | `cn_show_JsonError`, `cn_show_JsonError_into` | `cn_jsonw_JsonError` | `cn_jsonr_JsonError` |
| `http.Request` | `cn_copy_Request` | `cn_eq_Request` |  |  | `cn_jsonw_Request` | `cn_jsonr_Request` |
| `http.Response` | `cn_copy_Response` | `cn_eq_Response` |  |  | `cn_jsonw_Response` | `cn_jsonr_Response` |
| `http.HttpErrorKind` |  | `cn_eq_HttpErrorKind` | `cn_cmp_HttpErrorKind` | `cn_show_HttpErrorKind`, `cn_show_HttpErrorKind_into` | `cn_jsonw_HttpErrorKind` | `cn_jsonr_HttpErrorKind` |
| `http.HttpError` | `cn_copy_HttpError` | `cn_eq_HttpError` | `cn_cmp_HttpError` | `cn_show_HttpError`, `cn_show_HttpError_into` | `cn_jsonw_HttpError` | `cn_jsonr_HttpError` |
| `http.FetchOptions` | `cn_copy_FetchOptions` | `cn_eq_FetchOptions` |  |  | `cn_jsonw_FetchOptions` | `cn_jsonr_FetchOptions` |
| `http.ServeOptions` | `cn_copy_ServeOptions` | `cn_eq_ServeOptions` |  | `cn_show_ServeOptions`, `cn_show_ServeOptions_into` | `cn_jsonw_ServeOptions` | `cn_jsonr_ServeOptions` |

Each derived function of `Result<T, E>` takes the hidden parameters of `T` and `E` after its arguments, in the order of section 5.6. Every call of these builtin items prints `RtOp::Builtin(kind)` by this table.

The capabilities of each type are those of TYP7. A function reference to one of them is a hidden argument: `::cnBytesEq`.

**The record and enum types of `std`** (CD-kotlin-29). `json.JsonError`, `http.Request`, `http.Response`, `http.HttpErrorKind`, `http.HttpError`, `http.FetchOptions` and `http.ServeOptions` are ordinary declarations with derived functions (`../language/prelude-and-std.md`, section 2.1), but `std` has no module file (CD-architecture-53). So each is a class of the runtime with the form of section 5.1 or 5.2, named `Cn<Name>` (section 4). Its copy, equality, order and text items are functions of the runtime next to the class. They keep the names of section 6.1 for the Canoa name of the type, `cn_eq_JsonError`, because those are the names of `../toolchain/ir.md`, section 12.5, that a call of the item prints. Its JSON writer and reader are runtime functions too, `cn_jsonw_<Name>` and `cn_jsonr_<Name>`. Sections 12.3 and 12.4 list the runtime functions, one for each kind that the type has by TYP7 and VAL3. TGT6 and `../toolchain/ir.md`, section 8.1, rule 4 give this home (ruling R5-046).

## 7. Statements and expressions

The printer prints the legalized IR (`../toolchain/ir.md`, sections 4.7 to 4.10). After `legalize` for Kotlin, rows 3, 6, 7, 14, 15, 17, 20 and 24 are already rewritten, and the printer prints rows 1, 2, 4, 5, 8, 9, 13, 16, 18, 19 and 21 natively (`../toolchain/ir.md`, section 11.1). The printer adds no temporary and evaluates every node in IR order (`../toolchain/ir.md`, section 12.2).

Two rules hold for every form:

1. **Parentheses.** An operand is written in parentheses when it is not a name, a literal, a call, a member access, an index access or a parenthesized expression, and Kotlin would bind it in another way (`../language/numbers-and-text.md`, section 6, printing rule 1). A form of that section is printed as written, with the parentheses that its row shows: `(a.toDouble() / b.toDouble())`, and `(a + b)` for `+` of `In53` or of `i32`. A row that says "the operator" (the `float` rows) has no parentheses of its own and gets them only where its context binds tighter: `3.141592653589793 * r * r`.
2. **Types.** Every local that a `Let` of the IR declares (temporaries of `legalize` included), every parameter, result and type argument is written with its Kotlin type (section 4). The printer never leaves a type to inference, except in the parameters of a callable reference and in the lambdas of section 7.6, whose expected type gives it. The locals that a fixed form of this chapter declares are written as the form shows them, with or without a type: `var n = n` and `var self = this` (sections 5.4 and 5.5), `var h` of `hashCode` (section 5.1), the subject `val cn_v` of a `when` (section 7.5), `cn_v`, `cn_i<n>` and `cn_a` of sections 5.7, 7.3, 7.4 and 7.9, and the locals of the derived JSON reader (section 6.5).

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
    return cnText(33).append(n).append(" ").append(name).toString()
}
```

A record pattern reads `t.x`. A value that is not simple is first a temporary `cn_t<n>`. A pattern parameter is the parameter `cn_arg<i>` (section 5.5), and the bindings stand at the top of the body.

### 7.3 Places and assignments

A place is printed from its root and its steps (`../toolchain/ir.md`, section 4.9):

| Step | Kotlin, read | Kotlin, as the target of `=` |
| --- | --- | --- |
| `Root::Local(x)` | `x` | `x = v` |
| `Root::State(x)` | section 5.7: `x`, `cn_get_x().value` | `x = v`, `cn_get_x().value = v` |
| `Field(f)` | `p.f` | `p.f = v` |
| `Elem(i)` | `t.v<i>` | (none: a tuple is replaced as a whole, TYP3) |
| `Payload { variant, field }` | `(p as T.V).f` | `(p as T.V).f = v` |
| `Index` on an array | `xs[cnIndex(i, xs.size)]` | `xs[cnIndex(i, xs.size)] = v` |
| `Index` on `Bytes` | `b[cnIndex(i, b.size)].toUByte()` | (none: `Bytes` never changes) |
| `Entry { key }` | `cnUnwrap(m[k])` | (none: the entry is a prefix, `cnUnwrap(m[k]).count = v`) |
| `Unwrap { proved: false }` | `(x ?: cnNullTrap())` | (a prefix only) |
| `Unwrap { proved: true }` | `x!!`; `x as T` on the type `Optional(Param(i))` (section 7.7) | (a prefix only) |

`cnIndex(i, n)` tests `0 <= i < n` and returns the `Int` index (ERR4; `../language/numbers-and-text.md`, section 6.6). Its `Int` overload takes a `Counter32` counter and the index of `withIndex()` (section 7.4). Where a read and a store of the same element follow each other, `val t: Int = cnIndex(i, xs.size)` stands before them and both use `t` (`../toolchain/ir.md`, section 11.3, step 21).

| Assignment | Kotlin |
| --- | --- |
| `p = v` | `<place> = <v>` |
| `p op= v`, `Checked` | `<place> = <the form of p op v>`: `n = cnIntAdd(n, 1L)`, `xs[cnIndex(i, xs.size)] = cnIntMul(xs[cnIndex(i, xs.size)], 2L)` (`../language/numbers-and-text.md`, section 6, rule 5) |
| `p += v`, `p -= v` with `In53` on `int` | `<place> += <v>`, `<place> -= <v>` (the exception of rule 5 of `../language/numbers-and-text.md`, section 6) |
| `p += v`, `p -= v` with `In32` on `int` | `<place> = (<place> + <v>)`, `<place> = (<place> - <v>)`: rule 5 keeps the compound form only for `In53` |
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
| `ForEach` over an array that a local, a field path in a local (`n.kids`) or a list class of section 15.4 holds, `View` or `Consume` | `for (cn_a in 0 until xs.size) { val x: T = xs[cn_a] ... }`, with `xs.getAt(cn_a)` for a list class: the body cannot change the length (VAL13), so the tests of an iterator say nothing |
| `ForEach` over another array or a set, `View` or `Consume` | `for (x in xs) { }` |
| `ForEach` over a value of type `Range` | `for (x in r) { }` |
| `ForEach` with `KeyValue(k, v)` over a map | `for ((k, v) in m) { }` |
| `ForEach` with `IndexElem(i, x)` | `for ((i, x) in xs.withIndex()) { }`; `i` is an `Int` |
| `ForEach` over a string | the loop over code points below |
| `ForEach` with `Mut(InPlace)`, an element of a record, array, map, set or `TextWriter` | `for (cn_a in 0 until xs.size) { val x: T = xs[cn_a] ... }` for a local or a field path in a local, else `for (x in xs) { }`: `x` is the object itself |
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

After rows 3 and 24, every pattern is flat (`../toolchain/ir.md`, section 4.10), and a guard stands only on an arm whose pattern binds no name. A `match` value that rows 3 or 24 rewrite was first hoisted (`../toolchain/ir.md`, section 11.3, step 5). A `match` statement and every other `match` value (row 1: anywhere) are a `when` with a subject:

1. The subject is `when (<s>)` when it is simple, and `when (val cn_v = <s>)` otherwise. The arms then read `cn_v`.
2. Each arm is printed by its pattern:

| Pattern | Kotlin condition | Bindings at the start of the arm |
| --- | --- | --- |
| `_` | `else` | |
| a name `x` | `else` | `val x: T' = <subject>` |
| a literal | the literal of section 8, rules 2 to 4: `1L`, `2.5`, `true`, `97` (a `char`), `"stop"`, `(-128).toByte()` (an `i8`) | |
| `null` | `null` | |
| `.V`, any payload | `is T.V` for a variant class or object; `T.V` for an `enum class` constant | |
| `.V(p1, ..., pn)` | `is T.V` | `val xi: Fi' = (<subject> as T.V).fi` for each name, in order (the `Payload` step) |
| a tuple or a record pattern | `else` | `val a: A' = <subject>.v0`, `val b: B' = <subject>.f` |
| `p1 \| ... \| pn` | `c1, c2, ...` | |
| `p if (g)`, where `p` binds no name | `<the condition of p> if (<g'>)` | |

3. An arm with a block body is `<condition> -> { <bindings> <body> }`. An expression arm of a `match` value is `<condition> -> <value>`, or `<condition> -> { <bindings> <value> }` when it has bindings. `ArmValue::Leave(b)` is `<condition> -> { <b> }`: the block ends in `return`, `break`, `continue` or a call of type `Nothing`, so it has the type `Nothing`.
4. **Guards** (CD-kotlin-19). A guard is a Kotlin 2.2 guard condition. Row 24 leaves a guard only on an arm whose pattern binds no name, so the guard reads no name of the pattern, and the printer prints it as it stands: `.Num if (strict)` is `is Tok.Num if (strict)`. A guard on an arm whose pattern binds a name reaches the printer as the labeled block of row 24 (below). Kotlin declares no pattern name before a guard condition, so a guard condition would run before the bindings, and a printer does not rewrite the guard (TGT7). Kotlin allows no guard on an arm with more than one condition (kotlinc 2.4.10: "use of comma in 'when' condition with guard statement is not allowed."), so an arm `p1 | p2 if (g)` is printed as one arm for each alternative, each with the guard and the same body; only one alternative matches a value, so the guard runs at most one time.
5. The `when` is exhaustive because the `match` is. Kotlin needs no `else` for a sealed interface, an `enum class` or `Boolean` subject, and needs one for any other subject; the arm `_` or a name gives it. An `else` that Kotlin finds redundant gives `REDUNDANT_ELSE_IN_WHEN` (kotlinc 2.4.10: "'when' is exhaustive so 'else' is redundant here"). A guarded arm before an arm with the same condition is the form of `DUPLICATE_BRANCH_CONDITION_IN_WHEN`, which kotlinc 2.4.10 does not report. Both names are in the list of section 15.7.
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

`classify` has a guard on an arm that binds `n`. So step 5 of `legalize` hoists the `match` value by the rule of row 1 and rewrites it by row 24 (`../toolchain/ir.md`, sections 11.3 and 11.4). The printer prints the labeled block by section 7.1:

```kotlin
// tok.cn:9
private fun classify(t: Tok): String {
    val cn_t1: String
    run cn_l1@{
        if ((t as Tok) is Tok.Num) {
            val n: Long = (t as Tok.Num).value
            if (n < 0L) {
                cn_t1 = "negative"
                return@cn_l1
            }
        }
        if ((t as Tok) is Tok.Num) {
            val n: Long = (t as Tok.Num).value
            cn_t1 = cnText(23).append("number ").append(n).toString()
            return@cn_l1
        }
        if ((t as Tok) is Tok.Word) {
            val w: String = (t as Tok.Word).text
            cn_t1 = w
            return@cn_l1
        }
        if ((t as Tok) is Tok.End) {
            cn_t1 = "end"
            return@cn_l1
        }
        cnUnreachable()
    }
    return cn_t1
}
```

A guard on an arm that binds no name stays a guard condition: `match (t) { .Num if (strict) => "number", _ => "other" }` is `return when (t) { is Tok.Num if (strict) -> "number" else -> "other" }`. An arm whose test is always true, with a guard and a binding, puts its bindings and the inner `if` in a `Scope`, `when { else -> { } }` (section 7.1). The forms were checked with the TEST3 flags: `classify` gave `negative`, `number 4`, `hi` and `end` for `Num(-3)`, `Num(4)`, `Word("hi")` and `End`; the no-binding guard gave `number`, `other` and `other`. `match (n) { x if (x > 10) => "big", x => `small ${x}` }` gave `big` and `small 3` for 20 and 3 (R5-047).

**Nested patterns.** Row 3 rewrites a `match` with a nested pattern into a labeled block of `if` statements, which the printer prints by section 7.1. `match (t) { .Word("stop") => { break }, .Word(w) => { out = w }, _ => { } }` on a `Tok?` inside a `for` loop gives:

```kotlin
run cn_l1@{
    if (t != null && (t!! as Tok) is Tok.Word && (t!! as Tok.Word).text == "stop") {
        break
    }
    if (t != null && (t!! as Tok) is Tok.Word) {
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
2. A direct lambda and a lambda value have the same text. A direct lambda at a parameter of an `inline` function of the runtime (`cnArrMap`, `cnArrFilter`, `cnArrForEach` and the other callback functions of section 12.4) is inlined by kotlinc, so it makes no object.
3. **Captures** (CD-kotlin-26). A Kotlin lambda captures variables. The modes `Ref`, `MutRef`, `Cell`, `Store(Plain)`, `Store(Share)`, `Store(Move)`, `Store(Alias)` and `Store(Copy(FrozenCapture))` print nothing: the variable itself gives the value of each mode, because no code changes it after the capture, it is a cell, or the capture is frozen and the lambda and the function share the value (VAL7). A `Keeping` lambda with a capture of the mode `Store(Copy(reason))`, where `reason` is not `FrozenCapture`, is printed inside `run`, with one `val` of the same name for each such capture, in capture order, and the lambda as the value of `return@run`:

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
2. A proved `!!` never throws: a test proved the value. kotlinc 2.4.10 gives no warning for a `!!` on a value that a smart cast already proves under the TEST3 flags. At its default language version 2.4 it reports "unnecessary non-null assertion" (`UNNECESSARY_NOT_NULL_ASSERTION`, a name of the list of section 15.7).
3. **R4-001.** The printer writes no `== null`, `!= null`, `?:` or `!!` on a value whose type is a type parameter. Lowering never makes such a node in code from a source body (TYP4). A proved unwrap of `Optional(Param(i))` is `x as T` (`../toolchain/ir.md`, section 12.4), which gives `UNCHECKED_CAST`, a name of the list of section 15.7. The only test of `null` on such a value is `IsNull` of a JSON writer (section 6.5).
4. A test on a value of the type `U?`, where `U` cannot be bound to an optional type, is the native test.
5. **A place that Kotlin knows to be `null`** (CD-kotlin-44). After `x == null`, after `x = null` and in the arm `null` of a match, a smart cast of Kotlin gives `x` the type `Nothing?`. `x!!` is then a `Nothing`: it fits each overload of a function ("overload resolution ambiguity") and has no members ("unresolved reference"). Such code is valid in Canoa: `x?.join("/")` below `if (x == null)`. The printer follows the tests, the assignments and the leaving branches of a body. When the body unwraps a place where that place is known to be `null`, each unwrap of the same variable in the body takes the type: `(x as MutableList<String>?)!!`, `cnUnwrap(x as MutableList<String>?)`. A cast to a list, map or set type calls a small test function of Kotlin (`TypeIntrinsics.asMutableList`), as the cast in a test on `null` does; a loop of 300 million rounds with three such casts took the same time as the loop without them (Kotlin 2.4.21, Java 25). A body without such an unwrap keeps its text.

### 7.8 `try` and `Result`

Row 6 hoists each `try` (`../toolchain/ir.md`, section 11.4). The Kotlin text of the rewrite:

```kotlin
val cn_t1: Result<Item, CnError> = check(first)
if ((cn_t1 as Result<Item, CnError>) is Result.Err) {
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

1. As a value: `StringBuilder(c)`, one `.append` call for each part, `.toString()`. `c` is the count of the UTF-16 units of the literal parts plus 16 for each hole. When each part is a literal text, or a local or a field path in a local, the chain starts with `cnText(c)`: `cnText(21).append("item ").append(id).toString()`. `cnText` gives the one buffer of the isolate, empty, so a short text makes no builder and no garbage. A part that is a call, an index or a cell of module state can run code that builds a text in the same buffer, so it keeps `StringBuilder(c)`. On another thread than the one of the isolate `cnText` makes a new builder. (CD-kotlin-37)
2. In append position, into `out` (a builder, `cn_out`, `cn_o` or a `TextWriter`): the parts are statements on `out`, and a run of parts that are each one `.append` call stays one chain: `out.append("#").append(item.id).append(" ")`.
3. A `float` hole is `.also { cn_o -> cnAppendFloat(cn_o, e) }` in a chain and `cnAppendFloat(out, e)` as a statement. An `f32` hole passes `e.toDouble()`. A `float` hole has no `.toDouble()`: kotlinc 2.4.10 reports "redundant call of conversion method" for it, and `-Werror` makes that an error. `../language/numbers-and-text.md`, section 11.1 writes the same forms, and its section 6, rule 8 gives the rule for every conversion (ruling R5-021; section 18, problem 6).
4. A `char` hole is `.appendCodePoint(e)`. A `UByte`, `UShort` or `UInt` hole is `.append(e.toLong())`, and a `ULong` hole `.append(e.toString())`.
5. A hole of a function that returns `string` calls its append form: `.also { cn_o -> cn_describe_into(cn_o, item) }` in a chain, `cn_describe_into(out, item)` as a statement.
6. A hole of an optional number, `bool`, `char` or `string` is `.also { cn_o -> val cn_v = e; if (cn_v == null) cn_o.append("null") else <the hole of cn_v into cn_o> }`.
7. `$Quote(e)` is `cnQuote(e)` for a `string` and `cnQuote(cnCharText(e))` for a `char`.
8. `print(e)` is `cnPrint { cn_o -> <the parts of e into cn_o> }` (`../language/numbers-and-text.md`, section 13.2).
9. A text that the writer of JSON quotes is `.cnAppendJsonQuoted(e)`: the pieces between the escapes go from the text into the buffer, with no string in between.
10. `w.toString().count()` of a `TextWriter` is `cnStrCount(w)`: it counts the buffer and makes no text. Lowering keeps the `toString()` in place for this form.

### 7.10 Literals and constructions

| Canoa | IR | Kotlin |
| --- | --- | --- |
| `{ id: 1, name: "a" }` of a record `T` | `Record` | `T(1L, "a", ...)`: every field, positional, in the order of the type (R1-033; row 5 is native, so the fields are evaluated in the written order, which lowering already put in the vector) |
| an inline record | `Record` of a shape | `CnRec_a_b<A', B'>(a, b)` (PRJ7) |
| `{ ...base, x: 1 }` | `Record` with `FieldFrom::Spread` | `T(base.a, 1L, base.c)`: each spread field reads the stable `base` |
| `[a, b]` of an array | `Array` | `cnListFor<T'>(2).also { cn_items -> cn_items.add(a); cn_items.add(b); }`; with more than 8 elements `mutableListOf<T'>(a, b, ...)` (rule 3) |
| `[]` | `Array([])` | `ArrayList<T'>()` |
| `[a, ...xs, b]` | `Array` with `Spread` | `ArrayList<T'>().also { cn_v -> cn_v.add(a); cn_v.addAll(xs); cn_v.add(b) }` |
| `[a, b]` of a tuple | `Tuple` | `CnTuple2<A', B'>(a, b)` |
| `Map<K, V>()` | `map.construct` | `LinkedHashMap<K', V'>()` |
| `Map(entries)` | `map.construct.entries` | `cnMapOf(<entries>)` |
| `Set<T>()`, `Set(values)` | `set.construct`, `set.construct.values` | `LinkedHashSet<T'>()`, `LinkedHashSet<T'>(<values>)` |
| `.V(a, b)`, `T.V(a, b)` | `Variant` | `T.V(a, b)` |
| `.V` with no payload | `Variant` | `T.V`: an `object` or an `enum class` constant |
| `a..<b`, `a..=b` as a value | `Range` | `(a until b)`, `(a..b)`, with the `ops` of section 7.4 |
| `x is .V` | `Is` | `(x as T) is T.V`; `x == T.V` for an `enum class`. After a test that proves another variant, kotlinc 2.4.21 rejects `x is T.V`: "check for instance is always 'false'", a warning under the TEST3 flags and an error at language version 2.4. The cast hides the smart cast and gives no bytecode. |
| a payload field after a narrowing | `Payload` step | `(x as T.V).f` |
| `c ? a : b` | `Cond` | `if (c) a else b` |
| `a && b`, `a \|\| b`, `!a` | `And`, `Or`, `Unary(Not)` | `a && b`, `a \|\| b`, `!a` |
| a literal of `int`, `float`, `string`, `char`, `bool` | `Lit` | `../language/numbers-and-text.md`, section 2.4: `1L`, `2.5`, `"a"`, `97`, `true` |
| `ListOf(x)` | `ListOf` | `CnLongList.of(x)` and the like, only with the speed form (section 15.4) |

1. A record literal with an absent optional field passes `null`; a field with a default passes the default function `cn_default_<Ty>_<field>()`, or the literal of the default (section 5.1).
2. A spread in an array literal evaluates its array, then stores each element (`../toolchain/ir.md`, section 4.8). `cn_v` is a name of the printed form.
3. A literal of 1 to 8 elements takes them one by one into a list that `cnListFor(n)` makes with its exact room: `mutableListOf` makes three arrays and a wrapper for each list. A longer literal is a table, and keeps `mutableListOf` for the size of the text and of the method (CD-kotlin-42). Both return an `ArrayList` on the JVM and on Android, so every array that Canoa makes keeps the order of insertion and accepts `add` (TGT5).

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
| an operation of the compiler (`Callee::Rt`) | sections 12.2 to 12.4 and the tables of section 6 |
| a call of a function value | `f(args)`; a field of function type `x.f` is `x.f(args)` |
| hidden arguments | after the written arguments, in the order of FFI9: `largest(items, { ... }, ::cn_copy_Item)` |

1. **Defaults** (row 8: native on Kotlin). A parameter with a default is printed `x: T' = <default>` exactly when `ParamDefault::native` holds (section 5.5). No `Arg::Default` reaches the printer: `legalize` has dropped the trailing run of left-out arguments and has replaced every other one with the call of its default function (`../toolchain/ir.md`, section 10.2.6, rule 5). So `tag("b")` is printed as it stands, and a left-out argument before a rest list is passed: `open("a.txt", cn_default_open_1(), mutableListOf<String>())`. When `legalize` has dropped a left-out argument of a call, each hidden argument of the call is named: `pad(x, cn_p0_show = ::cnShowInt, cn_p0_inner = ::cnShowInt)` (R5-015). Kotlin then binds it to the hidden parameter, and the default to the left-out one.
2. **Rest parameters.** The rest parameter is one `MutableList<T'>` (section 5.5). The call passes one list literal: `sum(1, 2, 3)` is `sum(<the literal [1, 2, 3] of section 7.10>)`; a spread `sum(...xs)` passes `xs`, or the array literal of section 7.10 when it mixes elements and spreads. Kotlin `vararg` is never printed.
3. **Generic calls.** A call of a generic function writes its type arguments only when a type parameter of the callee appears in no parameter type of its head: `emptyBox<Long>()`. Every other call leaves them to Kotlin, which infers them from the arguments: `largest(items, { ... }, ::cn_copy_Item)`. The prelude forms of section 13 write the type arguments that their table shows.
4. An argument of a function type gets a lambda or a callable reference (section 7.6). After lowering, the argument of a `@called` parameter of the prelude is always a lambda.
5. A call that is the whole of an `Expr` statement and leaves its value unused is printed as it is: Kotlin reports no unused result. A conversion that prints its operand alone (section 13, rule 6) and `string(x)` with `x: string` are never such a call: lowering makes their statement `Drop(x)` (`../toolchain/ir.md`, section 10.2.2), printed `cnDiscard(x)`, because kotlinc 2.4.10 reports the statement `x` ("expression is unused"). A `Drop` is printed by section 15.8, `cnDiscard(<e>)`, also when its value is a call.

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

The operator tables of `../language/numbers-and-text.md`, section 6, are normative for Kotlin: section 6.1 for `int`, 6.2 for `float`, 6.3 for the whole-number types, 6.4 for `f32`, 6.5 for the conversions and 6.6 for the checks of an element access. The printer selects the row by the marks of the node (`OpMark`, `fit_test`; `../toolchain/ir.md`, section 6.4). This section shows the printed form of a checked add, an index, a conversion and a division, in one function.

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
    val w: Int = (small.toInt() + 2147483647)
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
| `+` of `i32` | (wraps) | `(a + b)` on `Int`: the native wrap (NUM3) |

With `stats([5, 8, 1], 0, 2)` the program prints `6.5 6 13 -2147483636`. With `stats([5, 8], 1, 2)` it traps with `canoa: trap: index out of range` and the status 70. kotlinc 2.4.10 compiled and ran both under the TEST3 flags.

Rules that only Kotlin needs:

1. A `Counter32` counter is an `Int` (CD-numtext-14; section 7.4).
2. A literal is printed by the Kotlin column of `../language/numbers-and-text.md`, section 2.4: `42L` for `int`, `(-128).toByte()` for `i8`, `255u.toUByte()` for `u8`, `4294967295u` for `u32`, `Int.MIN_VALUE` and `Long.MIN_VALUE` for the least `i32` and `i64`, digits and `uL` for `u64`.
3. A `float` literal is the text of NUM5 with `.0` added when it has no `.` and no `e`: `2.0`, `0.5`, `1e+21`; -0 prints `-0.0`. An `f32` literal is the `D` of its binary32 value read as a `float`, with the suffix `f`: `0.10000000149011612f` for `0.1`, and `-0.0f` for -0.
4. A `char` is an `Int` code point, so a `char` literal is its number: `'a'` is `97`.
5. The runtime functions of `../language/numbers-and-text.md`, section 14.1, are top-level Kotlin functions; the JIT inlines them. Section 12.4 lists them.
6. A division of `float` or `f32` by a literal zero (`x / 0.0`, `1.0 / 0.0`) gives the IEEE result, an infinity or a NaN (NUM2). kotlinc 2.4.10 reports "division by zero" for it, and `-Werror` would make that an error, so `DIVISION_BY_ZERO` is in the list of section 15.7 (TGT5). kotlinc 2.4.10 does not report `x % 0.0` and `x / -0.0`.

## 9. Ownership marks

The printer reads the marks of `../toolchain/ir.md`, sections 6.1 to 6.3, and spells them by section 12.4 of that chapter. Kotlin has no move and no borrow, so most marks print nothing. A copy prints a call.

| Mark | Kotlin text |
| --- | --- |
| `Use` with `Read` (a view) | the value |
| `Store(Plain)` | the value |
| `Store(Move)` | the value |
| `Store(Alias)` | the value |
| `Store(Share)`: a function value, a `Task`, a value of an `extern type`, a shared second reference before later arguments (`share` of VAL4) | the value |
| `Store(Copy(reason))`, type of the class owned, `reason` not `FrozenCapture` | the call of the entry of `FileIr::copy_fns` (`../toolchain/ir.md`, section 8.2): `cn_copy_Item(item)`, `cn_copy_1(tags)`, `cn_p0_copy(item)`, `cnCopyWriter(w)`; `cn_copy_JsonError(x)` for a `json.JsonError`, a record of the class owned (`../language/prelude-and-std.md`, section 17.6; section 12.3) |
| `Store(Copy(reason))`, type of the class shared heap (`string`, `Bytes`, `Error`, `Range`, a shared enum with an indirect field, and a tuple, optional or enum with such a part; `../language/values-and-ownership.md`, section 3.1) | the value: a shared heap value is never changed (VAL3) |
| `Store(Copy(reason))` in a read context (the `copy-before` of VAL4) | the call around the argument, the receiver or the operand: `f(cn_copy_1(xs))` |
| a `for` over a `Use` with `Store(Copy(_))` (a snapshot) | `for (x in cn_copy_1(xs))` |
| `BindMark::View`, `BindMark::Moved` | `val x: T' = <part>` |
| `BindMark::Copied(reason)` | `val x: T' = <the copy call of the part>` |
| `LoopKind::View`, `LoopKind::Consume` | `for (x in xs)`, or the loop over the index for an array that a local holds |
| `LoopKind::Mut(InPlace)` | section 7.4 |
| `LoopKind::Mut(CopyInOut)` | the temporary of row 17 (below) |
| `Match::consumed` | nothing |
| `Call::consuming`, `Chain::consuming` | nothing: the consuming form of a prelude method is its plain form on Kotlin |
| `frozen` (`CopyReason::FrozenCapture` on a capture) | the variable itself (VAL7; section 7.6, rule 3) |
| `LocalRepr::Cell`, `LocalRepr::StackCell` | the variable itself |
| a cell of module state (`ItemKind::State`) | section 5.7 |
| copy in, copy out (`MutPass::CopyInOut`, after row 17) | `var cn_t1: T' = <the place, as a store>`, the access on `cn_t1`, then `<place> = cn_t1` |
| an owned parameter (`ParamMode::Owned`) | `x: T'`: the caller passes a value that it does not use again, or a copy |
| a read-only parameter (`ParamMode::Read`) | `x: T'` |
| an `&` parameter | section 7.12, by its `MutRepr` |
| `TextWriter.toString` (a consuming form that moves the buffer on Rust) | `w.toString()`: it copies the text, and the writer keeps it |
| the copy of a task result at `await t` and in `Task.all` | the copy call for a type of the class owned (`cn_copy_1(cnAwait(t))`); nothing for a `string` and every other shared heap value (VAL3, VAL4; `../language/values-and-ownership.md`, section 9.14) |

**The copy reasons.** Every reason of VAL9 except `FrozenCapture` prints the same call; only `FileIr::copies` and the probe of TEST7 keep the reason:

| `CopyReason` | Where it stands | Kotlin |
| --- | --- | --- |
| `UsedLater`, `CannotMove`, `ChangesWhileViewed` | a store or a read context | the copy call |
| `ParamStored` | a store of a part of a read-only parameter: `best = item` in `largest`, `.Ok(item)` in `check` (section 16) | `cn_p0_copy(item)`, `cn_copy_Item(item)` |
| `SharedAcrossCall` | a shared variable across a call or an `await` | the copy call |
| `CopyInOut` | the temporary of row 17 | `var cn_t1: T' = cn_copy_T(<place>)` |
| `Capture` | a capture of a `Keeping` lambda | the `run` form of section 7.6 |
| `FrozenCapture` | a frozen capture of a `Keeping` lambda | nothing: the variable itself (VAL7) |
| `SwiftPayload` | Swift only | never on Kotlin |
| `Boundary` | a list from generic or native code stored into a primitive list class (Kotlin only) | `ListOf`: `CnLongList.of(x)` (section 15.4) |
| `Unproved` | every copy with `--ownership=off` (TEST1) | the copy call |

A copy of a plain value, of a handle and of a shared heap value prints nothing, because the IR marks such a store `Plain` or `Share`, or the class is shared heap (values-and-ownership, section 3.1; CD-ownership-2). A frozen capture prints nothing either: its copy keeps its entry in `FileIr::copies` with its own reason, and the lambda and the function share the value (VAL7, VAL9). So the count of printed copy calls of a run equals the count of entries of `FileIr::copies` whose type is of the class owned and whose reason is not `FrozenCapture`.

## 10. Async

A program and a test program use async by ASY6. The printer of the entry module reads the fact from `EmitOptions::uses_async`, and the test file of step 7 reads it from the module records (`ModuleMeta::spawns`, `TestMeta::is_async`). An `async fn` alone is a `suspend fun`, which needs only the Kotlin standard library. Step 7 writes `cn_rt_async.kt` when a printed file names one of its items (section 12.1, rule 2). A program or a test program that uses async always names one (`cnStartAsync`, `cnTestRunAsync`, `cnSpawn`), and so does a library that holds a `spawn` or a `public async fn`, whose native entry calls `cnLibEnter` (point 8; section 18, problem 13). Only when that file is written does the project need kotlinx.coroutines (TGT5, TGT6).

| Canoa | Kotlin |
| --- | --- |
| `async fn f(x: T): R` | `suspend fun f(x: T'): R'` |
| `async (x) => e` | a lambda of the type `suspend (T') -> R'` (section 7.6) |
| `await f(x)` | `f(x)`: a call of a `suspend` function |
| `await t` (`t: Task<T>`) | `cnAwait(t)`; for an owned `T`, inside the copy call of section 9: `cn_copy_Item(cnAwait(t))` |
| `await Task.all(ts)` | `cnAll(ts)`; for an owned element type, inside the copy call of section 9: `cn_copy_<n>(cnAll(ts))` |
| `const t = spawn load(id)` | `val cn_t1: Long = id`, then `val t: CnTask<String> = cnSpawn { load(cn_t1) }` |
| `spawn tick()` as a statement | `cnSpawn { tick() }` |
| `await time.sleep(ms)` | `cnSleep(ms)`: `delay(ms)`, and `yield()` for `ms <= 0`, which still suspends (CD-prelude-32) |
| `Task<T>` | `CnTask<T'>` |

**The arguments of a spawn** (`../language/execution.md`, sections 7.3 and 7.9). The task stores its callee, its receiver and its arguments at the `spawn`, but a Kotlin lambda reads a variable when its body runs. So lowering hoists the stored parts of each `Spawn` into temporaries `cn_t<n>` before the statement, on every target, by the row of `../toolchain/ir.md`, section 9.5. The ownership pass decides the store into each temporary (a move, a copy or a share). The lambda then reads only literals, declared functions and temporaries that no code changes. (CD-kotlin-22)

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
    return cnText(21).append("item ").append(id).toString()
}

// tasks.cn:11
suspend fun main() {
    var id: Long = 1L
    val cn_t1: Long = id
    val t: CnTask<String> = cnSpawn { load(cn_t1) }
    id = 9L
    val ts: MutableList<CnTask<String>> = cnListFor<CnTask<String>>(2).also { cn_items -> cn_items.add(cnSpawn { load(2L) }); cn_items.add(cnSpawn { load(3L) }); }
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
5. `cnAwait` and `cnAll` add their waiters first, wait for `done`, and raise the kept trap again as a `CnTrap` with the same line. When native code cancels the coroutine of a wait, `cnDrop` takes it out of `waiters`, and `cnLost` writes a trap that no wait gets then (CD-execution-64).
6. `cnRunAsync(body)` runs `runBlocking`, makes the scope `CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]))`, sets the flush hook, runs the body, then completes and joins the supervisor job.
7. **The flush hook** (`../language/execution.md`, section 3.7; note 9). Inside `cnRunAsync`, `CnState.flushHook` is `{ launch { cnFlush() } }`. `cnPrint` calls it when its bytes go into an empty buffer and standard output is not a terminal. The `launch` queues the flush in the scope of `runBlocking`, so the buffer is empty before the isolate waits. The supervisor does not count the flush. A program that prints `a`, sleeps 1.5 s and prints `b`, with standard output into a pipe, gave `a` after 0.06 s and `b` after 1.56 s; with the hook set to `null`, both lines came after 1.56 s (kotlinc 2.4.10, kotlinx.coroutines 1.10.2).
8. **The library case.** The native entry of each `public async fn` calls `cnLibEnter()` first. Under the start function the scope exists already, and the call returns at once. Without the start function, the first call makes the scope `CoroutineScope(SupervisorJob() + d)`, where `d` is the dispatcher of the caller, or `Dispatchers.Main` when the caller has none or runs on a `MainCoroutineDispatcher`; `Dispatchers.Main` queues, and `Dispatchers.Main.immediate` is never used (`../language/execution.md`, section 7.8). A `spawn` before any such call uses `Dispatchers.Main`: on Android that is the main thread, and on the JVM it needs a module that provides a main dispatcher (not verified here). A limit in a task of a library goes to the uncaught-exception handler of the thread and is thrown again (`cnLimit`; `../language/execution.md`, section 5.6).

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
| `export async fn main()` and the three other `async` forms; also each form above when the program uses async (ASY6; `EmitOptions::uses_async`) | the same form with `cnStartAsync` in place of `cnStart` |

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

`cnStart` runs the steps of `../language/execution.md`, section 3.6: `cnMark` sets `underMain`, the terminal test and the isolate thread, and keeps a copy of the arguments, each through `cnWellFormed` (steps 1, 3 and 4); Kotlin installs no handler (step 2); the `try` around the body is the boundary of the main task (steps 6 and 7); `cnStatus` traps with `conversion out of range` outside 0 to 255 (step 8); `cnFlush` runs at the end (step 11); the status goes back to the entry file (step 12). `cnStartAsync` adds steps 5, 9 and 10: `runBlocking` with the supervisor, `cnWaitAll`, and the status 70 after an unobserved trap. `cnArgs()` returns a new list on each call, because `main` owns its argument.

### 11.2 Standard output

1. **The buffer.** `cnPrint(f)` is `inline`, so no class stands for `f`: it builds the line with `f` and gives it to `cnPrintLine`, which adds a line feed, encodes it as UTF-8 and puts the bytes into `CnState.buf`, 65536 bytes. When the bytes do not fit, it flushes first; when they are more than 65536 bytes, it writes them at once (`../language/execution.md`, section 3.7). The line is built in a new local `StringBuilder`, so a trap in `f` leaves no part of the line, and a `print` inside `f` writes its own line first (STR7).
2. **Without the start function**, and on a thread that is not the isolate, `cnPrint` writes through: `System.out.write`, then `System.out.flush()`.
3. **The terminal test** (L2; note 6). `cnMark` runs the test one time. `System.console()` loads more than 100 classes, so the test first reads the link `/proc/self/fd/1`: a target outside `/dev/`, or `/dev/null`, is not a terminal, and the test ends there. A system without `/proc` goes on. `System.console()` is `null` when no terminal is attached; else the method `isTerminal` of `java.io.Console`, which JDK 22 added, gives the answer, and on JDK 21 its absence means a terminal, because the JDK 21 `System.console()` returns a console only for a terminal. The method is called by reflection, so the runtime compiles against the JDK 21 floor. When standard output is a terminal, `cnPrint` flushes after each line (flush point 5 of `../language/execution.md`, section 3.7).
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
5. A trap leaves a lazy cell "failed": the `finally` of `CnCell.use` sets the state 3.

### 11.4 Errors from foreign code

`cnError(e: Exception): CnError` makes the `Error` value of a foreign exception that the catch of an `extern fn` with the result `Result<T, Error>` takes (`../language/interop.md`, section 3.7, rule 5; ERR5). Its rule (CD-kotlin-16; note 10):

1. A `CnTrap` and a `CancellationException` are thrown again: a trap stays a trap (ERR5), and a cancellation is never an error.
2. `name` is `e.javaClass.simpleName`, or `"Error"` when it is empty (an anonymous class).
3. `message` is `e.message`, or `""` when it is `null`.

So `java.io.FileNotFoundException("a.txt (No such file or directory)")` gives `FileNotFoundException: a.txt (No such file or directory)` as its text (`../language/prelude-and-std.md`, section 12.2).

### 11.5 Test programs

A test program has the start function `cnTestMain` (CD-kotlin-7; section 5.11). `cnTestRun` (or `cnTestRunAsync` when the test program uses async, ASY6) follows the protocol of `../language/execution.md`, section 8.4:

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

A lazy cell is a `CnCell<T>` (section 5.7), which holds the name of its binding. `use()` runs the table of `../language/execution.md`, section 4.2:

| State | `use()` |
| --- | --- |
| 0, not started | sets 1, runs the initializer in `try`/`finally`, stores the value, sets 2 (or 3 when the initializer left with an exception), returns the cell |
| 1, running | traps with `<name> is used while it is being initialized` |
| 2, done | returns the cell |
| 3, failed | traps with `initializer of <name> failed` |

The property `value` reads or stores the value after `use()`, so a write also runs the initializer of a cell that is not done. A cell made with `CnCell<T>(<name>, true) { ... }` (the `--debug` build of section 5.7) tests the thread first (FFI10). A plain binding needs no cell: its initializer is a constant expression (`../language/execution.md`, section 4.1).

`StateInit::Part` (note 19): a name of a pattern over a lazy cell is a lazy cell whose initializer reads its part through the cell of the pattern, `cn_get_cn_state_<first>().value.v0`, and a name over a plain cell is a plain binding of its part (section 5.7). Another module reads and writes a binding of this module as section 5.7 gives.

## 12. The runtime

### 12.1 Files, parts, and what is written only when used

The runtime is the file `<out>/cn_rt.kt` and, when a printed file names one of its items (rule 2; section 10), the file `<out>/cn_rt_async.kt`, both in the package `<base>` (TGT6; section 3.1). Its text is fixed. The emitter holds each part as a text constant and writes it byte for byte. Three things depend on `canoa.json` and on the options of the build: the `package` line, the value of `CN_ANDROID` (rule 4), and the forms of two functions of the part `text` (rule 6). A file starts with the head of section 3.2: the header line `// Generated by canoa from canoa.json. Do not edit.`, `@file:JvmName("CnRt")` or `@file:JvmName("CnRtAsync")`, the `@Suppress` list of section 15.7, one empty line, the `package` line and one empty line. `cn_rt_async.kt` then holds the imports of kotlinx.coroutines of section 12.2. `cn_rt.kt` holds no import: a part names the Java library and the parts of the Kotlin library outside the default imports by their full names (`java.math.BigDecimal`, `kotlin.system.exitProcess`). Then come the parts, in the order of the table. Each part starts with the line `// ---- part <name> ----`, and one empty line separates two items. The runtime declares no map and no set type: a `Map` is a `LinkedHashMap` and a `Set` a `LinkedHashSet`, which keep the order of insertion (TGT5; section 4). The types `CnMap` and `CnSet` of `../language/interop.md`, section 9.2, point 2, exist only on Swift and Rust (TGT6).

1. The parts `platform` and `core` are always written.
2. Every other part is written only when the build unit uses it: when a printed file (a module file, `cn_rec.kt` or `cn_test.kt`) names one of its items, or when a written part names one. The column "Part" of section 13 and the forms of sections 5 to 11 give the part of each runtime item that a printed form names. The emitter collects these parts while it prints, and then closes the set over the column "Needs".
3. A written part is written whole.
4. `targets.kotlin.platform` of `canoa.json` (PRJ1; `../toolchain/cli-and-projects.md`) chooses the text of `platform`: `const val CN_ANDROID: Boolean = true` for `"android"`, and `false` for `"jvm"` (section 12.6).
5. The parts `async` and `asynctest` go into `cn_rt_async.kt`; every other part goes into `cn_rt.kt`. TGT6 asks for one runtime copy and keeps the parts that need a native dependency separate. The two files are one copy in one package, and only `cn_rt_async.kt` needs kotlinx.coroutines.
6. With `options.primitive_lists` on (`../toolchain/ir.md`, section 3.3), the part `text` holds the speed forms of `cnStrChars` and `cnJoinChars` in place of their plain forms: `CnIntList` in place of `MutableList<Int>` (section 12.4). The part `text` then needs the part `list` too. With the switch off, no part names a list class.

7. With `EmitOptions::namespace` set (TEST1), every part is written, an exception to rule 2. `cn_rt_async.kt` is always written, with `async` and `asynctest`. Rules 4 and 6 still choose their texts. So the runtime has the same bytes for every case.

| Part | Needs | Used when |
| --- | --- | --- |
| `platform` | | always |
| `core` | `platform` | always |
| `tuple` | `core` | a tuple type (section 4) |
| `num` | `core` | an operation, a conversion or a text of a number of section 8; `int.parse`, `float.parse`, `toFixed`; an element access with `cnIndex` |
| `text` | `num`, `tuple`; also `list` by rule 6 | the quoted text of a `string` or a `char` (`cnQuote`, `cnCharText`); a function of `string`, of `Bytes` or `join` of section 13 that is not native; the copy of a `TextWriter` |
| `show` | `num`, `text` | a generic `public` function (section 5.6, CD-kotlin-41): `cnSame`, `cnEqSame`, `cnEqFloat`, `cnEqF32`, `cnCmpSame`, `cnFloatCompare`, `cnF32Compare`, `cnShowPlain`, `cnShowFloat`, `cnShowF32`, `cnShowChar`, `cnQuote`, `cnQuoteChar` |
| `error` | `core` | the type `Error` |
| `entry` | `num` | a `public` function or type, the member `cnIn()` (section 5.10), an `extern fn` with `Result` (section 5.8) |
| `array` | `num`, `tuple` | an array function of section 13 that is not native |
| `map` | `tuple` | `Map(entries)`, and `delete`, `entries` and `forEach` of `Map` |
| `set` | `core` | `forEach` of `Set` |
| `range` | `core` | `.step` of a `Range` |
| `result` | `core` | `map`, `mapErr`, `ok` and `err` of `Result`; the copy, equality, order and text of `Result` |
| `state` | `core` | a lazy cell (section 5.7) |
| `json` | `text`, `error` | `std:json`; a JSON item of section 6.5 |
| `sys` | `core` | `time.now`, `time.monotonic`, `env.get` |
| `html` | `core` | `html.escape` |
| `http` | `json`, `show` | a type or a helper of `std:http` |
| `test` | `core` | a test build (`canoa test`) |
| `probe` | `core` | `options.probe` on: the probe builds of TEST7, point 3 |
| `list` | `num` | `options.primitive_lists` on, and a printed file or a written part names a list class (section 15.4) |
| `async` | `core` | a printed file names one of its items: `cnStartAsync`, `cnSpawn`, `cnAwait`, `cnAll`, `cnSleep`, `cnLibEnter`, `CnTask` (section 10) |
| `asynctest` | `async`, `test` | a test build whose test program uses async (ASY6): `cnTestRunAsync` |

`TextWriter` is a `StringBuilder` and needs no part. `print`, `process.exit`, `process.args`, `assert` and `trap` are in `core`. `time.sleep` and `Task.all` are in `async`. The shared sample uses `platform`, `core`, `tuple`, `num`, `text`, `error` and `entry` (section 16.4).

Each part was compiled alone, with the closure of its column "Needs", under the TEST3 flags with kotlinc 2.4.10, and so were all parts together in both files: no warning (section 16.6).

### 12.2 The text of `platform`, `core`, `error`, `entry`, `state`, `test` and `cn_rt_async.kt`

These parts are written as below. The first block is `cn_rt.kt` with these six parts only. When other parts are written, each one stands at its place in the order of the table of section 12.1: `tuple`, `num`, `text` and `show` between `core` and `error`, `array` to `result` between `entry` and `state`, and so on.

```kotlin
// Generated by canoa from canoa.json. Do not edit.
@file:JvmName("CnRt")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app

// ---- part platform ----
const val CN_ANDROID: Boolean = false

// ---- part core ----
class CnTrap(val line: String) : RuntimeException(line)

object CnState {
    @JvmField var underMain: Boolean = false
    @JvmField var terminal: Boolean = false
    @JvmField var testing: Boolean = false
    @JvmField var unobserved: Boolean = false
    @JvmField val isolate: java.util.concurrent.atomic.AtomicReference<Thread?> = java.util.concurrent.atomic.AtomicReference<Thread?>(null)
    @JvmField val buf: ByteArray = ByteArray(65536)
    @JvmField var len: Int = 0
    @JvmField var args: Array<String> = arrayOf()
    @JvmField var flushHook: (() -> Unit)? = null
    @JvmField var trapHook: ((String) -> Unit)? = null
}

fun cnTrap(text: String): Nothing = throw CnTrap(StringBuilder("canoa: trap: ").append(text).toString())

fun cnNullTrap(): Nothing = cnTrap("null value")

fun cnUnreachable(): Nothing = throw IllegalStateException("canoa: unreachable")

fun cnTrapLine(e: Throwable): String? = when (e) {
    is CnTrap -> e.line
    is VirtualMachineError -> null
    else -> "canoa: trap: foreign exception"
}

fun cnWrite(out: java.io.PrintStream, b: ByteArray, n: Int) {
    out.write(b, 0, n)
    out.flush()
}

fun cnErrLine(line: String) {
    val b = StringBuilder(line.length + 1).append(line).append('\n').toString().toByteArray(Charsets.UTF_8)
    cnWrite(System.err, b, b.size)
}

fun cnIsTerminal(): Boolean {
    val c = System.console() ?: return false
    return try {
        java.io.Console::class.java.getMethod("isTerminal").invoke(c) as Boolean
    } catch (e: NoSuchMethodException) {
        true
    }
}

fun cnWellFormed(v: String): String {
    var i = 0
    while (i < v.length) {
        if (Character.isSurrogate(v[i])) {
            if (Character.isHighSurrogate(v[i]) && i + 1 < v.length && Character.isLowSurrogate(v[i + 1])) { i += 2; continue }
            val sb = StringBuilder(v.length)
            sb.append(v, 0, i)
            while (i < v.length) {
                val c = v[i]
                if (Character.isHighSurrogate(c) && i + 1 < v.length && Character.isLowSurrogate(v[i + 1])) { sb.append(c).append(v[i + 1]); i += 2 }
                else { sb.append(if (Character.isSurrogate(c)) '�' else c); i += 1 }
            }
            return sb.toString()
        }
        i += 1
    }
    return v
}

fun cnMark(args: Array<String>) {
    val s = CnState
    s.underMain = true
    s.terminal = cnIsTerminal()
    s.isolate.set(Thread.currentThread())
    s.args = Array(args.size) { cnWellFormed(args[it]) }
}

fun cnArgs(): MutableList<String> {
    val s = CnState
    return if (s.testing) ArrayList<String>() else ArrayList<String>(s.args.asList())
}

fun cnStatus(v: Long): Int {
    if (v < 0L || v > 255L) cnTrap("conversion out of range")
    return v.toInt()
}

fun cnDie(e: Throwable): Nothing {
    if (e is kotlin.coroutines.cancellation.CancellationException) throw e
    val line = cnTrapLine(e)
    if (line != null) CnState.trapHook?.invoke(line)
    cnFlush()
    cnErrLine(line ?: e.toString())
    kotlin.system.exitProcess(70)
}

fun cnStart(args: Array<String>, body: () -> Long): Int {
    cnMark(args)
    val status = try {
        cnStatus(body())
    } catch (e: Throwable) {
        cnDie(e)
    }
    cnFlush()
    return status
}

fun cnExit(code: Long): Nothing {
    if (code < 0L || code > 255L) cnTrap("conversion out of range")
    cnFlush()
    kotlin.system.exitProcess(code.toInt())
}

fun cnAssert(c: Boolean, message: String?) {
    if (!c) cnTrap("assertion failed")
}

fun cnPos(p: Long, n: Long): Long = if (p < 0L) Math.max(n + p, 0L) else Math.min(p, n)

inline fun cnPrint(f: (StringBuilder) -> Unit) {
    val sb = StringBuilder()
    f(sb)
    sb.append('\n')
    cnPut(sb.toString().toByteArray(Charsets.UTF_8))
}

fun cnPut(b: ByteArray) {
    val s = CnState
    if (!s.underMain || Thread.currentThread() !== s.isolate.get()) {
        cnWrite(System.out, b, b.size)
        return
    }
    if (s.len + b.size > s.buf.size) cnFlush()
    if (b.size > s.buf.size) {
        cnWrite(System.out, b, b.size)
        return
    }
    val empty = s.len == 0
    System.arraycopy(b, 0, s.buf, s.len, b.size)
    s.len += b.size
    if (s.terminal) {
        cnFlush()
    } else if (empty) {
        s.flushHook?.invoke()
    }
}

fun cnFlush() {
    val s = CnState
    if (s.len == 0 || Thread.currentThread() !== s.isolate.get()) return
    val n = s.len
    s.len = 0
    cnWrite(System.out, s.buf, n)
}

fun cnThread(debug: Boolean = true) {
    val t = Thread.currentThread()
    val r = CnState.isolate
    if (r.get() === t || r.compareAndSet(null, t)) return
    if (debug) cnTrap("wrong thread")
}

fun <T> cnDiscard(x: T) {}

fun <T> cnSame(x: T): T = x

sealed interface Result<T, E> {
    class Ok<T, E>(@JvmField var value: T) : Result<T, E>

    class Err<T, E>(@JvmField var error: E) : Result<T, E>
}

// ---- part error ----
class CnError(@JvmField val name: String, @JvmField val message: String)

fun cnError(e: Exception): CnError {
    if (e is CnTrap || e is kotlin.coroutines.cancellation.CancellationException) throw e
    val n = e.javaClass.simpleName
    return CnError(if (n.isEmpty()) "Error" else n, e.message ?: "")
}

fun cnErrorEq(a: CnError, b: CnError): Boolean = a.name == b.name && a.message == b.message

fun cnShowErrorInto(out: StringBuilder, x: CnError) {
    if (x.name.isEmpty()) {
        out.append(x.message)
    } else if (x.message.isEmpty()) {
        out.append(x.name)
    } else {
        out.append(x.name).append(": ").append(x.message)
    }
}

fun cnShowError(x: CnError): String {
    val sb = StringBuilder()
    cnShowErrorInto(sb, x)
    return sb.toString()
}

// ---- part entry ----
fun cnIntIn(x: Long): Long {
    if (x > CN_INT_MAX || x < -CN_INT_MAX) cnTrap("conversion out of range")
    return x
}

fun cnCharIn(c: Int): Int {
    if (c < 0 || c > 0x10FFFF || (c >= 0xD800 && c <= 0xDFFF)) cnTrap("invalid char")
    return c
}

fun <T> cnListIn(x: List<T>): MutableList<T> = if (x is MutableList<*> && x is RandomAccess) x as MutableList<T> else ArrayList<T>(x)

fun <K, V> cnMapIn(x: Map<K, V>): MutableMap<K, V> = if (x is MutableMap<*, *>) x as MutableMap<K, V> else LinkedHashMap<K, V>(x)

fun <T> cnSetIn(x: Set<T>): MutableSet<T> = if (x is MutableSet<*>) x as MutableSet<T> else LinkedHashSet<T>(x)

fun cnEntryTrap(e: Exception): Exception = if (e is CnTrap || e is kotlin.coroutines.cancellation.CancellationException) e else CnTrap("canoa: trap: foreign exception")

// ---- part state ----
class CnCell<T>(private val label: String, private val debug: Boolean = true, private val init: () -> T) {
    private var state = 0
    private var stored: Any? = null
    private val name get() = label.ifEmpty { cnStarting }

    fun use(): CnCell<T> {
        cnThread(debug)
        when (state) {
            2 -> return this
            1 -> cnTrap("$name is used while it is being initialized")
            3 -> cnTrap("initializer of $name failed")
        }
        state = 1
        cnStarting = name
        try {
            stored = init()
            state = 2
        } finally {
            if (state == 1) state = 3
        }
        return this
    }

    var value: T
        get() = stored as T
        set(v) {
            stored = v
        }

    // `raw`, `at`, `store` and `text`: the buffers of a string that grows (section 5.7)
}

// ---- part test ----
class CnTest(@JvmField val name: String, @JvmField val file: String, @JvmField val line: Long)

class CnFail(@JvmField val text: String, @JvmField val line: Long) : RuntimeException(text)

fun cnFailTest(message: String, line: Long): Nothing = throw CnFail(message, line)

fun cnTestLine(t: CnTest, message: String, line: Long) {
    cnPrint { cn_o -> cn_o.append("FAILED ").append(t.name).append(": ").append(message.replace("\n", "\\n")).append(" at ").append(t.file).append(':').append(line) }
}

fun cnTestBegin(t: CnTest) {
    CnState.trapHook = { line -> cnTestLine(t, line.removePrefix("canoa: "), t.line) }
}

fun cnTestStart(args: Array<String>, tests: Array<CnTest>): Int {
    if (args.isEmpty()) return 0
    for (k in tests.indices) {
        if (tests[k].name == args[0]) return k
    }
    cnErrLine(StringBuilder("canoa: unknown test ").append(args[0]).toString())
    return -1
}

fun cnTestRun(args: Array<String>, tests: Array<CnTest>, run: (Int) -> Unit): Int {
    CnState.testing = true
    cnMark(args)
    val first = cnTestStart(args, tests)
    if (first < 0) return 2
    for (k in first until tests.size) {
        val t = tests[k]
        cnTestBegin(t)
        try {
            run(k)
            cnPrint { cn_o -> cn_o.append("ok ").append(t.name) }
        } catch (e: CnFail) {
            cnTestLine(t, e.text, e.line)
        } catch (e: Throwable) {
            cnDie(e)
        }
    }
    cnFlush()
    return 0
}
```

1. **Traps and limits.** `cnTrap(text)` throws `CnTrap` with the line `canoa: trap: <text>` (ERR2). `cnNullTrap()` is the trap `null value`. `cnUnreachable()` stands where lowering proved that no path arrives (`../toolchain/ir.md`, section 8.3.2); an `IllegalStateException` is not a `CnTrap`, so if it ever ran, `cnTrapLine` would make it `canoa: trap: foreign exception`. Section 11.3 gives `cnTrapLine`, `cnDie` and the limits.
2. **Start and output.** `cnMark`, `cnStatus`, `cnStart` and `cnArgs` are the steps of section 11.1. `cnWellFormed(v)` gives `v` with U+FFFD in place of each unpaired surrogate, and `v` itself when it has none (STR1); `cnMark` passes each argument through it, and `cnEnvGet` the value of a variable (section 12.4). `cnPrint`, `cnPut`, `cnFlush`, `cnWrite`, `cnErrLine` and `cnIsTerminal` are the output of section 11.2.
3. **Positions.** `cnPos(p, n)` is rule 1 of `../language/prelude-and-std.md`, section 8.2, and `../language/numbers-and-text.md`, section 9.1: a negative `p` counts from the end, then the result is clamped to `0..n`. The parts `text` and `array` use it.
4. **`assert` outside a test block.** `cnAssert(c, message)` traps with `assertion failed` when `c` is `false`. The message is evaluated by the call and not written (`../language/prelude-and-std.md`, section 3.2, case 2).
5. **`process.exit`.** `cnExit(code)` traps with `conversion out of range` outside 0 to 255, flushes standard output, and ends the process with `exitProcess`, which abandons the live tasks (`../language/prelude-and-std.md`, section 18.3).
6. **Small functions.** `cnDiscard(x)` is the dropped value of section 15.8. `cnSame(x)` is the copy function of a shared type (section 5.6). `cnThread()` is the thread check of FFI10 (sections 5.7 and 11.6).
7. **`Result`.** The sealed interface of section 7.8. Its fields are `@JvmField var`, so a read is a field access.
8. **`cnError(e)`** (CD-kotlin-16). The `name` is the simple name of the class of `e`, or `Error` when the class has none (an anonymous class). The `message` is `e.message`, or `""` when it is `null` (`../language/interop.md`, section 3.7).
9. **The parts `entry`, `state` and `test`** are the forms of sections 5.10, 11.6 and 11.5.

The whole file `cn_rt_async.kt`, with both of its parts:

```kotlin
// Generated by canoa from canoa.json. Do not edit.
@file:JvmName("CnRtAsync")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainCoroutineDispatcher
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import kotlin.coroutines.ContinuationInterceptor
import kotlin.coroutines.cancellation.CancellationException

// ---- part async ----
class CnTask<T> {
    @JvmField var running: Boolean = true
    @JvmField var value: T? = null
    @JvmField var line: String? = null
    @JvmField var waiters: Int = 0
    @JvmField val done: CompletableDeferred<Unit> = CompletableDeferred<Unit>()
}

object CnSup {
    @JvmField var scope: CoroutineScope? = null
    @JvmField var live: Int = 0
    @JvmField var idle: CompletableDeferred<Unit>? = null
}

fun <T> cnSpawn(start: suspend () -> T): CnTask<T> {
    val t = CnTask<T>()
    val scope = CnSup.scope ?: CoroutineScope(SupervisorJob() + Dispatchers.Main).also { CnSup.scope = it }
    CnSup.live += 1
    scope.async(start = CoroutineStart.DEFAULT) {
        try {
            val v = start()
            cnFinish(t, v, null)
        } catch (e: CancellationException) {
            throw e
        } catch (e: VirtualMachineError) {
            cnLimit(e)
        } catch (e: Throwable) {
            cnFinish(t, null, cnTrapLine(e))
        }
    }
    return t
}

fun <T> cnFinish(t: CnTask<T>, v: T?, line: String?) {
    t.value = v
    t.line = line
    t.running = false
    CnSup.live -= 1
    cnLost(t)
    t.done.complete(Unit)
    if (CnSup.live == 0) CnSup.idle?.complete(Unit)
}

/** Writes the trap of `t` when it has no waiter. The log then counts as one, so a trap is written one time. */
fun cnLost(t: CnTask<*>) {
    val line = t.line
    if (line == null || t.waiters > 0) return
    t.waiters = 1
    if (CnState.testing) cnDie(CnTrap(line))
    cnFlush()
    cnErrLine(line)
    CnState.unobserved = true
}

/** Takes a wait that native code cancelled out of the count of `t`. */
fun cnDrop(t: CnTask<*>) {
    t.waiters -= 1
    cnLost(t)
}

suspend fun <T> cnAwait(t: CnTask<T>): T {
    t.waiters += 1
    try {
        if (t.running) t.done.await()
    } catch (e: CancellationException) {
        cnDrop(t)
        throw e
    }
    val line = t.line
    if (line != null) throw CnTrap(line)
    return t.value as T
}

suspend fun <T> cnAll(ts: MutableList<CnTask<T>>): MutableList<T> {
    for (t in ts) t.waiters += 1
    try {
        for (t in ts) {
            if (t.running) t.done.await()
        }
    } catch (e: CancellationException) {
        for (t in ts) cnDrop(t)
        throw e
    }
    for (t in ts) {
        val line = t.line
        if (line != null) throw CnTrap(line)
    }
    val out = ArrayList<T>(ts.size)
    for (t in ts) out.add(t.value as T)
    return out
}

suspend fun cnWaitAll() {
    while (CnSup.live > 0) {
        val d = CompletableDeferred<Unit>()
        CnSup.idle = d
        d.await()
    }
}

suspend fun cnSleep(ms: Long) {
    if (ms <= 0L) yield() else delay(ms)
}

fun cnLimit(e: Throwable): Nothing {
    if (CnState.underMain) cnDie(e)
    val t = Thread.currentThread()
    t.uncaughtExceptionHandler?.uncaughtException(t, e)
    throw e
}

fun <R> cnRunAsync(body: suspend () -> R): R = runBlocking {
    val sup = SupervisorJob(coroutineContext[Job])
    CnSup.scope = CoroutineScope(coroutineContext + sup)
    val top: CoroutineScope = this
    CnState.flushHook = { top.launch { cnFlush() } }
    val r = body()
    cnWaitAll()
    sup.complete()
    sup.join()
    CnState.flushHook = null
    r
}

fun cnStartAsync(args: Array<String>, body: suspend () -> Long): Int {
    cnMark(args)
    val status = cnRunAsync {
        try {
            cnStatus(body())
        } catch (e: Throwable) {
            cnDie(e)
        }
    }
    cnFlush()
    return if (CnState.unobserved) 70 else status
}

suspend fun cnLibEnter() {
    if (CnSup.scope != null) return
    val d = currentCoroutineContext()[ContinuationInterceptor]
    val main = d == null || d is MainCoroutineDispatcher || d !is CoroutineDispatcher
    CnSup.scope = CoroutineScope(SupervisorJob() + (if (main) Dispatchers.Main else d as CoroutineDispatcher))
}

// ---- part asynctest ----
fun cnTestRunAsync(args: Array<String>, tests: Array<CnTest>, run: suspend (Int) -> Unit): Int {
    CnState.testing = true
    cnMark(args)
    val first = cnTestStart(args, tests)
    if (first < 0) return 2
    cnRunAsync {
        for (k in first until tests.size) {
            val t = tests[k]
            cnTestBegin(t)
            var fail: CnFail? = null
            try {
                run(k)
            } catch (e: CnFail) {
                fail = e
            } catch (e: Throwable) {
                cnDie(e)
            }
            cnWaitAll()
            if (fail == null) {
                cnPrint { cn_o -> cn_o.append("ok ").append(t.name) }
            } else {
                cnTestLine(t, fail.text, fail.line)
            }
        }
    }
    cnFlush()
    return 0
}
```

Section 10 gives the rules of these items. `cnSpawn` before any start function or library entry makes the scope on `Dispatchers.Main` (section 10, point 8). `cnSleep(ms)` is `delay(ms)`, and `yield()` for `ms <= 0`: `delay` returns at once for such a value with no suspension, and `time.sleep(0)` is still an await (CD-prelude-32).

### 12.3 The part `json`

The JSON codec of the runtime (STD3; `../language/prelude-and-std.md`, section 17). Section 6.5 gives the operations that a JSON item prints, and `../toolchain/ir.md`, section 7.4, their meaning.

| Item | Signature | Meaning |
| --- | --- | --- |
| `CnJsonError` | `class CnJsonError(var message: String, var path: String)` | `json.JsonError`, a record class of section 5.1 (CD-kotlin-29) |
| its functions | `cn_copy_JsonError(x: CnJsonError): CnJsonError`, `cn_eq_JsonError(a: CnJsonError, b: CnJsonError): Boolean`, `cn_cmp_JsonError(a: CnJsonError, b: CnJsonError): Long`, `cn_show_JsonError(x: CnJsonError): String`, `cn_show_JsonError_into(cn_out: StringBuilder, x: CnJsonError)` | the derived functions of section 6.1; the text is `{ message: "missing field", path: "$.name" }` |
| `CnJsonValue` | `sealed interface CnJsonValue` with `object Null`, `class Bool(var value: Boolean)`, `class Number(var value: Double)`, `class cn_String(var value: String)`, `class cn_Array(var items: MutableList<CnJsonValue>)`, `class Object(var fields: MutableMap<String, CnJsonValue>)` | `json.Value` (section 4); the variants `String` and `Array` take the prefix of section 3.5; `equals` and `hashCode` by section 5.1 |
| its functions | `cnCopyJsonValue(x: CnJsonValue): CnJsonValue`, `cnJsonValueEq(a: CnJsonValue, b: CnJsonValue): Boolean`, `cnShowJsonValue(x: CnJsonValue): String`, `cnShowJsonValueInto(out: StringBuilder, x: CnJsonValue)`, `cnJsonwValue(w: CnJsonWriter, x: CnJsonValue)`, `cnJsonrValue(r: CnJsonReader): CnJsonValue` | section 6.7; the codec of `json.Value` (CD-prelude-31) |
| `CnJsonWriter` | `class CnJsonWriter` with `writeNull()`, `writeBool(x: Boolean)`, `writeWhole(x: Long)` and its overloads for `Int`, `Short`, `Byte`, `UInt`, `UShort`, `UByte`, `writeWholeText(x: Long)`, `writeWholeText(x: ULong)`, `writeFloat(x: Double)`, `writeFloat(x: Float)`, `writeChar(x: Int)`, `writeString(x: String)`, `beginObject()`, `key(name: String)`, `endObject()`, `beginArray()`, `endArray()`, `finish(): String` | the writer operations of `../toolchain/ir.md`, section 7.4; the writer writes each `,`; `writeFloat` writes `null` for a NaN and the infinities and the text of section 8 otherwise (`-0.0` is `0`) |
| `cnJsonQuote` | `fun cnJsonQuote(text: String): String`, `fun StringBuilder.cnAppendJsonQuoted(text: String): StringBuilder` | a string, and its form in append position, with the escapes of `../language/prelude-and-std.md`, section 17.3 (CD-prelude-24) |
| `CnJsonReader` | `class CnJsonReader(private val text: String)`, which keeps two `IntArray`s with one entry for each value of the text (its first unit, and the value after its parts or the unit after its end), with `readNull(): Boolean`, `readBool(): Boolean`, `readWhole(lo: Long, hi: Long): Long`, `readI64(): Long`, `readU64(): ULong`, `readFloat(): Double`, `readChar(): Int`, `readString(): String`, `readObject(): Boolean`, `nextKey(): String?`, `nextMapKey(): String?`, `readArray(): Boolean`, `nextElem(): Boolean`, `skip()`, `findKind(): String?`, `fail(message: String)`, `failMember(name: String, message: String)`, `takeError(): CnJsonError?`, `putError(e: CnJsonError)`, `absent(name: String): CnJsonReader`, `finish(): CnJsonError?` | the reader operations of `../toolchain/ir.md`, section 7.4, with `failMember` for `FailMember` (section 6.5, rule 3; CD-kotlin-18); `findKind()`, `nextMapKey()` and `putError` have the meaning of `FindKind`, `NextMapKey` and `PutError` in that section; `readI64` and `readU64` are `ReadWholeText` with `unsigned` false and true; `finish` checks that only white space follows the value and gives the kept error. No operation traps or leaves the function |
| `cnJsonUnknown` | `fun cnJsonUnknown(kind: String): String`, and the overload `fun cnJsonUnknown(t: Long): String` | `unknown variant ` and the kind as `encode` writes a string; for the overload, `unknown variant ` and the digits |
| `cnJsonEncode` | `fun <T> cnJsonEncode(x: T, write: (CnJsonWriter, T) -> Unit): String` | `json.encode` |
| `cnJsonDecode` | `fun <T> cnJsonDecode(text: String, read: (CnJsonReader) -> T): Result<T, CnJsonError>` | `json.decode`: `read`, then `finish`; `Result.Err` with the kept error, or `Result.Ok` with the value |
| `Bytes` and `Error` | `cnJsonwBytes(w: CnJsonWriter, x: ByteArray)`, `cnJsonrBytes(r: CnJsonReader): ByteArray`, `cnJsonwError(w: CnJsonWriter, x: CnError)`, `cnJsonrError(r: CnJsonReader): CnError` | section 6.7: Base64 of RFC 4648, section 4, with padding (`java.util.Base64`); an object with `name`, then `message` |

The writer ran in the checks of section 16.6. The reader is fixed by its signatures and by the meaning of each operation in `../toolchain/ir.md`, section 7.4, and `../language/prelude-and-std.md`, section 17: this chapter gives no text for its bodies. Its signatures compiled with the shared sample and `store.kt` of section 6.5; no body of the reader ran for this chapter (section 16.6).

The part `json` also holds `cn_jsonw_Result` and `cn_jsonr_Result`; these functions name `CnJsonWriter` and `CnJsonReader`, so they cannot stand in `core`, whose only dependency is `platform`. The functions of `CnJsonError` include `cn_jsonw_JsonError(w: CnJsonWriter, x: CnJsonError)` and `cn_jsonr_JsonError(r: CnJsonReader): CnJsonError`.

### 12.4 The items of the other parts

**`tuple`.** `class CnTuple2<A, B>(@JvmField val v0: A, @JvmField val v1: B)`, and `CnTuple3` to `CnTuple6` with the fields `v0` to `v5` in the same form (TGT5, TYP3).

**`num`.** The functions of `../language/numbers-and-text.md`, section 14.1, column Kotlin, with these signatures and these items besides them:

| Item | Signature | Meaning |
| --- | --- | --- |
| `CN_INT_MAX` | `const val CN_INT_MAX: Long = 9007199254740991L` | 2^53 - 1 (NUM1) |
| checked `int` operations | `cnIntAdd(a: Long, b: Long): Long`, `cnIntSub`, `cnIntMul`, `cnIntDiv`, `cnIntRem`, `cnIntPow` (the same signature) | section 8; `cnIntMul` tests `Math.multiplyHigh` and the range; for a second factor from -1024 to 1024 the range test alone is exact, so with a small constant factor the JIT leaves the other test out |
| index operations | `cnIdxMul(a: Long, b: Long): Long`, `cnIdxCheckedAdd`, `cnIdxCheckedMul` | `../language/numbers-and-text.md`, section 3.3.7 |
| `cnIndex` | `cnIndex(i: Long, n: Int): Int`, `cnIndex(i: Int, n: Int): Int` | the index test: traps with `index out of range` unless `0 <= i < n` |
| float to `int` | `cnIntFromFloat(x: Double): Long`, `cnRoundHalfUp(x: Double): Double` | traps with `conversion out of range` for a NaN, an infinity and a value outside the range of `int` |
| order of floats | `cnFloatCompare(a: Double, b: Double): Long`, `cnF32Compare(a: Float, b: Float): Long` | VAL10: `-0.0` equals `0.0`, a NaN is above every number and equal to a NaN |
| fixed `.div`, `%` | `cnDiv(a: T, b: T): T`, `cnRem(a: T, b: T): T`, for `T` of `Byte`, `Short`, `Int`, `Long`, `UByte`, `UShort`, `UInt`, `ULong` | traps with `division by zero`; `MIN.div(-1)` is `MIN` (NUM3) |
| `T(x)` with a test | `cnToI8(x: Long): Byte`, `cnToI16(x: Long): Short`, `cnToI32(x: Long): Int`, `cnToI64(x: Long): Long`, `cnToU8(x: Long): UByte`, `cnToU16(x: Long): UShort`, `cnToU32(x: Long): UInt`, `cnToU64(x: Long): ULong`, and the same eight for `x: ULong` | trap with `conversion out of range` |
| `int(x)` of 64 bits | `cnIntFromI64(x: Long): Long`, `cnIntFromU64(x: ULong): Long` | trap with `conversion out of range` |
| `char(n)` | `cnCharFrom(n: Long): Int` | traps with `invalid char` |
| text of a float | `cnAppendFloat(sb: StringBuilder, x: Double)`, `cnFloatText(x: Double): String`, `cnShortestDigits(a: Double): String`, `@JvmField val cnExactDigits: Boolean` | NUM5: the text of ECMAScript `String(x)`. `cnFloatText` takes the digits of `Double.toString`, or of `cnShortestDigits` when `cnExactDigits` is `true` (section 12.6), and lays them out again |
| `toFixed` | `cnAppendFixed(sb: StringBuilder, x: Double, d: Long)`, `cnToFixed(x: Double, d: Long): String` | NUM6; traps with `invalid argument` outside 0 to 100 |
| parsers | `cnParseInt(text: String): Long?`, `cnParseFloat(text: String): Double?` | NUM5; `null` for a text outside the grammar of `../language/prelude-and-std.md`, section 4 |

**`text`.** The functions of `../language/numbers-and-text.md`, section 14.2, column Kotlin, with these signatures:

| Item | Signature | Meaning |
| --- | --- | --- |
| `cnQuote` | `cnQuote(s: String): String` | `$Quote` of `../toolchain/ir.md`, section 7.4: the escapes of STR7 |
| `cnCharText` | `cnCharText(c: Int): String` | a string of one scalar |
| `cnText` | `cnText(size: Int): StringBuilder` | the empty builder of a template whose parts are texts and variables (section 7.9, rule 1) |
| `cnStrCount` | `cnStrCount(s: String): Long`, `cnStrCount(s: StringBuilder): Long` | `s.count()` |
| `cnStrCompare` | `cnStrCompare(a: String, b: String): Long` | the order of scalars (STR5) |
| `cnCopyWriter` | `cnCopyWriter(w: StringBuilder): StringBuilder` | the copy of a `TextWriter` (section 6.7) |
| `cnStrChars` | `cnStrChars(s: String): MutableList<Int>`; with the speed form `cnStrChars(s: String): CnIntList` | `s.chars()` |
| `cnStrAt` | `cnStrAt(s: String, i: Long): Int?` | `s.at(i)` |
| `cnStrSlice` | `cnStrSlice(s: String, a: Long): String`, `cnStrSlice(s: String, a: Long, b: Long): String` | `s.slice(a)`, `s.slice(a, b)`; an end of type `int?` is printed `(b ?: 9007199254740991L)` (CD-numtext-21) |
| positions | `cnStrIndexOf(s: String, t: String): Long?`, `cnStrLastIndexOf` | in scalars |
| cut functions | `cnStrBefore(s: String, t: String): String?`, `cnStrAfter`, `cnStrBeforeLast`, `cnStrAfterLast`, `cnStrStripPrefix`, `cnStrStripSuffix`; `cnStrSplitOnce(s: String, t: String): CnTuple2<String, String>?` | section 10.3 of that chapter |
| `cnStrSplit`, `cnStrLines` | `cnStrSplit(s: String, t: String): MutableList<String>`, `cnStrLines(s: String): MutableList<String>` | `split` traps with `invalid argument` for an empty `t` |
| trim | `cnStrTrim(s: String): String`, `cnStrTrimStart`, `cnStrTrimEnd` | the white space and line terminators of ECMAScript |
| `cnStrReplaceAll` | `cnStrReplaceAll(s: String, t: String, r: String): String` | reads `$$`, `$&`, `` $` `` and `$'` from left to right |
| padding | `cnStrPadStart(s: String, n: Long, f: String): String`, `cnStrPadEnd` | `n` counts scalars |
| `cnStrRepeat` | `cnStrRepeat(s: String, n: Long): String` | traps with `invalid argument` for `n < 0` |
| `join` | `cnJoin(xs: MutableList<E>, sep: String): String`, one overload for each `E` of `Boolean`, `Long`, `Double`, `Float`, `Byte`, `Short`, `Int`, `UByte`, `UShort`, `UInt`, `ULong`, with the JVM name `cnJoin<E>` (`@JvmName`); `cnJoinChars(xs: MutableList<Int>, sep: String): String`, with `CnIntList` in place of `MutableList<Int>` in the speed form | the text of each element by section 8 |
| UTF-8 | `cnUtf8Decode(b: ByteArray): String?` | `null` for bytes that are not UTF-8 |
| `Bytes` | `cnBytesFrom(xs: MutableList<UByte>): ByteArray`, `cnBytesToArray(b: ByteArray): MutableList<UByte>`, `cnBytesSlice(b: ByteArray, a: Long, e: Long): ByteArray`, `cnBytesEq(a: ByteArray, b: ByteArray): Boolean` | `Bytes.from`, `toArray`, `slice`, `==` (section 6.7) |

A result that would hold more than 2^31 - 1 UTF-16 units throws `OutOfMemoryError`: a limit, not a trap (G10, point 8).

**`show`.** The functions of the plain types that a caller passes as hidden arguments (section 5.6):

| Item | Signature |
| --- | --- |
| text | `cnShowPlain(x: Any): String` for `bool` and the whole-number types, `cnShowFloat(x: Double): String`, `cnShowF32(x: Float): String`, `cnShowChar(x: Int): String`; the inner texts `cnQuote(x: String): String` and `cnQuoteChar(x: Int): String` |
| equality | `cnEqFloat(a: Double, b: Double): Boolean`, `cnEqF32(a: Float, b: Float): Boolean`, `fun <T> cnEqSame(a: T, b: T): Boolean` |
| copy | `fun <T> cnSame(x: T): T` |
| order | `fun <T : Comparable<T>> cnCmpSame(a: T, b: T): Long` for `bool`, `char` and the whole-number types, `cnFloatCompare(a: Double, b: Double): Long`, `cnF32Compare(a: Float, b: Float): Long`, and `cnStrCompare` of the part `text` |

`cnEqFloat` and `cnEqF32` compare on the static types `Double` and `Float`, so they are IEEE equality (VAL10). `cnEqSame` is `a == b` for the types whose Kotlin `equals` is Canoa `==`: `bool`, `char`, `string`, the whole-number types, and an enum without payload.

**`array`.** The array functions of section 13 that are not native. `<f>` is a Canoa lambda; lowering makes it a `Lambda` with every parameter, so its index is a `Long` (`../toolchain/ir.md`, section 10.2.8, the wrap). The functions marked (i) are `inline`, so a lambda argument makes no object (section 15.6).

| Item | Signature |
| --- | --- |
| element and search | `cnArrAt(xs: MutableList<T>, i: Long): T?`; (i) `cnArrIncludes(xs: MutableList<T>, x: T, eq: (T, T) -> Boolean): Boolean`; (i) `cnArrIndexOf(xs: MutableList<T>, x: T, eq: (T, T) -> Boolean): Long?`, `cnArrLastIndexOf` (the same) |
| making | `cnArrFilled(count: Long, value: T, copy: (T) -> T): MutableList<T>`, `cnListFor(source: List<*>): MutableList<T>` (an empty list with room for one value for each element of `source`, for a list that the loop after it fills with one `push` for each element), `cnListFor(count: Int): MutableList<T>` (an empty list with room for `count` values, for a short literal: section 7.10, rule 3), `cnArrSlice(xs: MutableList<T>, start: Long, end: Long): MutableList<T>`, `cnArrConcat(xs: MutableList<T>, others: MutableList<MutableList<T>>): MutableList<T>`, `cnArrEntries(xs: MutableList<T>): MutableList<CnTuple2<Long, T>>`, `cnArrToReversed(xs: MutableList<T>): MutableList<T>` |
| changing | `cnArrSplice(xs: MutableList<T>, start: Long, deleteCount: Long, items: MutableList<T>): MutableList<T>`, `cnArrSwap(xs: MutableList<T>, i: Long, j: Long)` |
| callbacks | (i) `cnArrFind(xs: MutableList<T>, f: (T, Long) -> Boolean): T?`, `cnArrFindLast` (the same), `cnArrFindIndex(xs: MutableList<T>, f: (T, Long) -> Boolean): Long?`, `cnArrFindLastIndex` (the same), `cnArrFilter(xs: MutableList<T>, f: (T, Long) -> Boolean): MutableList<T>`, `cnArrMap(xs: MutableList<T>, f: (T, Long) -> U): MutableList<U>`, `cnArrFlatMap(xs: MutableList<T>, f: (T, Long) -> MutableList<U>): MutableList<U>`, `cnArrForEach(xs: MutableList<T>, f: (T, Long) -> Unit)`, `cnArrSome(xs: MutableList<T>, f: (T, Long) -> Boolean): Boolean`, `cnArrEvery` (the same), `cnArrCount(xs: MutableList<T>, f: (T, Long) -> Boolean): Long`, `cnArrReduce(xs: MutableList<T>, f: (A, T, Long) -> A, initial: A): A` |
| order | (i) `cnArrSort(xs: MutableList<T>, crossinline cmp: (T, T) -> Long)`, `cnArrSortBy(xs: MutableList<T>, key: (T) -> K, crossinline cmp: (K, K) -> Long)`, `cnArrToSorted(xs: MutableList<T>, crossinline cmp: (T, T) -> Long): MutableList<T>`, `cnArrMin(xs: MutableList<T>, cmp: (T, T) -> Long): T?`, `cnArrMax` (the same) |

1. The rules of `../language/prelude-and-std.md`, section 8.2, hold: positions by `cnPos`; `null` from a search; callbacks in index order (from the end for `findLast` and `findLastIndex`); `swap` traps with `index out of range`; `filled` traps with `invalid argument` for a negative count.
2. **Sort** (R1-064). `cnArrSort` copies the elements into an array, sorts it with `java.util.Arrays.sort` and a comparator that calls `cmp`, and writes the elements back only when the sort ends. So the comparator calls are those of `sortWith`, and a trap in `cmp` leaves the list unchanged. A comparator that breaks the contract of TimSort throws `IllegalArgumentException`, which is the trap `invalid argument`. `cnArrSortBy` calls `key` one time for each element in index order, then sorts the order of the indexes by the keys, stable.
3. `min` and `max` give the first of several equal elements (CD-prelude-44).
4. A result above 2^31 - 1 elements throws `OutOfMemoryError`, a limit (G10, point 8).
5. **Left-out ends** (CD-kotlin-31). `cnArrSlice` takes both ends as `Long`, by the rule of CD-numtext-21 for `string.slice`: a left-out start is `0L`, a left-out end is `9007199254740991L`, and an end `b` of type `int?` is `(b ?: 9007199254740991L)`. `cnPos` clamps 2^53 - 1 to the length. A left-out `deleteCount` of `splice` is `9007199254740991L` in the same way. So each function has one signature, and no `Long?` crosses the call.

**`map`, `set`, `range`, `result`.**

| Item | Signature | Meaning |
| --- | --- | --- |
| `cnMapOf` | `fun <K, V> cnMapOf(entries: MutableList<CnTuple2<K, V>>): MutableMap<K, V>` | `Map(entries)`: a `LinkedHashMap`; the last value wins, at the first position |
| `cnMapDelete` | `fun <K, V> cnMapDelete(m: MutableMap<K, V>, k: K): Boolean` | `containsKey`, then `remove`: right also for a stored `null` |
| `cnMapEntries` | `fun <K, V> cnMapEntries(m: MutableMap<K, V>): MutableList<CnTuple2<K, V>>` | the pairs in iteration order |
| `cnMapForEach` | `inline fun <K, V> cnMapForEach(m: MutableMap<K, V>, f: (V, K) -> Unit)` | `f(value, key)` in iteration order |
| `cnSetForEach` | `inline fun <T> cnSetForEach(s: MutableSet<T>, f: (T) -> Unit)` | in insertion order |
| `cnRangeStep` | `fun cnRangeStep(r: LongProgression, n: Long): LongProgression` | traps with `invalid argument` for `n <= 0`, then `r.step(n)` |
| `cnResultMap` | `inline fun <T, E, U> cnResultMap(r: Result<T, E>, f: (T) -> U): Result<U, E>` | `result.map` |
| `cnResultMapErr` | `inline fun <T, E, F> cnResultMapErr(r: Result<T, E>, f: (E) -> F): Result<T, F>` | `result.mapErr`; also the conversion of `try` (section 7.8) |
| `cnResultOk`, `cnResultErr` | `fun <T, E> cnResultOk(r: Result<T, E>): T?`, `fun <T, E> cnResultErr(r: Result<T, E>): E?` | `result.ok`, `result.err` |

**`sys`, `html`, `probe`.**

| Item | Signature | Meaning |
| --- | --- | --- |
| `cnTimeNow` | `fun cnTimeNow(): Long` | `System.currentTimeMillis()` |
| `cnTimeMonotonic` | `fun cnTimeMonotonic(): Double`, with `@JvmField val cnTimeStart: Long` | milliseconds from `System.nanoTime()`, with a fraction; the origin is fixed when the class `CnRt` is initialized, at the first call of the runtime |
| `cnEnvGet` | `fun cnEnvGet(name: String): String?` | `null` for a name that is empty or holds `=` or U+0000, and for a variable that is not set; else `cnWellFormed(System.getenv(name))`, which puts U+FFFD in place of each unpaired surrogate (a value on Windows can hold one; STR1). The repair is a loop over the UTF-16 units (part `core`, section 12.2). A round trip through `toByteArray(Charsets.UTF_8)` would write `?` in place of an unpaired surrogate (OpenJDK 25.0.5.1: `61 3f 62`). The JVM decodes the environment when it starts, with the charset of the locale (`sun.jnu.encoding`). Under a UTF-8 locale each invalid sequence becomes U+FFFD, and an encoded surrogate (`ED A0 80`) gives one U+FFFD where the other targets give three. Under the locale `C` or `POSIX` the charset is ASCII, and each byte above 0x7F becomes U+FFFD, also in valid text: `é` gives two U+FFFD (OpenJDK 25.0.5.1). Under a locale with another charset, the JVM decodes the bytes with that charset. STD4 and G10, point 11 allow these results |
| `cnHtmlEscape` | `fun cnHtmlEscape(s: String): String` | the five entities of CD-prelude-35; the input itself when nothing changes |
| `cnHtmlEscapeInto` | `fun cnHtmlEscapeInto(out: StringBuilder, s: String)` | the native append form (CD-prelude-6; CD-kotlin-30) |
| `cnProbe` | `fun cnProbe(func: String, line: Long, name: String, text: String)` | `$Probe`: the line `canoa: probe: <func>:<line> <name> = <text>` on standard error (CD-ir-37) |

The body of `cnEnvGet` is `if (name.isEmpty() || name.indexOf('=') >= 0 || name.indexOf('\u0000') >= 0) return null`, then `val v: String = System.getenv(name) ?: return null`, then `return cnWellFormed(v)`. kotlinc 2.4.10 compiled `cnWellFormed`, `cnMark` and `cnEnvGet` under the TEST3 flags with no warning.

**`http`.** The types and helpers of `std:http` (STD4; `../language/prelude-and-std.md`, section 19). `fetch` and `serve` are not on Kotlin in 0.1 (section 13).

| Item | Signature | Meaning |
| --- | --- | --- |
| `CnHeaders` | `class CnHeaders(@JvmField val entries: MutableList<CnTuple2<String, String>>)` | the entries in insertion order; names compare with the ASCII letters mapped to lower case (CD-prelude-38) |
| its functions | `cnHeaders(entries: MutableList<CnTuple2<String, String>>): CnHeaders`, `cnHeadersGet(h: CnHeaders, name: String): String?`, `cnHeadersSet(h: CnHeaders, name: String, value: String)`, `cnHeadersEntries(h: CnHeaders): MutableList<CnTuple2<String, String>>` | `Headers(entries)`, `get`, `set`, `entries` |
| its derived functions | `cnCopyHeaders(x: CnHeaders): CnHeaders`, `cnHeadersEq(a: CnHeaders, b: CnHeaders): Boolean`, `cnShowHeaders(x: CnHeaders): String`, `cnShowHeadersInto(out: StringBuilder, x: CnHeaders)`, `cnJsonwHeaders(w: CnJsonWriter, x: CnHeaders)`, `cnJsonrHeaders(r: CnJsonReader): CnHeaders` | section 6.7 |
| record classes | `class CnRequest(var method: String, var path: String, var query: String, var headers: CnHeaders, var body: ByteArray)`, `class CnResponse(var status: Long, var headers: CnHeaders, var body: ByteArray)`, `class CnHttpError(var kind: CnHttpErrorKind, var message: String)`, `class CnFetchOptions(var url: String, var method: String?, var headers: CnHeaders?, var body: ByteArray?, var timeoutMs: Long?)`, `class CnServeOptions(var port: Long, var host: String?, var maxBodyBytes: Long?)` | the records of section 19.1 of that chapter, with `equals` and `hashCode` of section 5.1 and no `cnIn()`: no type of `std` crosses the native boundary (FFI9, rule 6) |
| `CnHttpErrorKind` | `enum class CnHttpErrorKind { Network, Timeout, InvalidUrl }` | an enum without payload (section 5.2) |
| derived functions (CD-kotlin-29) | `cn_copy_Request`, `cn_eq_Request`, `cn_copy_Response`, `cn_eq_Response`, `cn_eq_HttpErrorKind`, `cn_cmp_HttpErrorKind`, `cn_show_HttpErrorKind`, `cn_show_HttpErrorKind_into`, `cn_copy_HttpError`, `cn_eq_HttpError`, `cn_cmp_HttpError`, `cn_show_HttpError`, `cn_show_HttpError_into`, `cn_copy_FetchOptions`, `cn_eq_FetchOptions`, `cn_copy_ServeOptions`, `cn_eq_ServeOptions`, `cn_show_ServeOptions`, `cn_show_ServeOptions_into` | the kinds that each type has by TYP7 and VAL3, with the signatures of section 6.1 over the runtime class: `fun cn_eq_Request(a: CnRequest, b: CnRequest): Boolean` |
| request helpers | `cnRequestText(r: CnRequest): String?`, `fun <T> cnRequestJson(r: CnRequest, read: (CnJsonReader) -> T): Result<T, CnJsonError>` | `request.text()`, `request.json<T>()`; a body that is not UTF-8 gives `Err` with `invalid UTF-8` and the path `$` |
| response helpers | `cnResponseText(status: Long, text: String): CnResponse`, `cnResponseHtml(status: Long, text: String): CnResponse`, `fun <T> cnResponseJson(status: Long, value: T, write: (CnJsonWriter, T) -> Unit): CnResponse`, `cnResponseTextRead(r: CnResponse): String?`, `fun <T> cnResponseJsonRead(r: CnResponse, read: (CnJsonReader) -> T): Result<T, CnJsonError>` | the helpers of section 19.3 of that chapter, with its fixed header texts (CD-prelude-39) |

The part `result` also holds `cn_copy_Result`, `cn_eq_Result`, `cn_cmp_Result`, `cn_show_Result` and `cn_show_Result_into`, with the hidden parameters of section 5.6. The derived functions of the part `http` (CD-kotlin-29) also include `cn_jsonw_<Name>` and `cn_jsonr_<Name>` for `Request`, `Response`, `HttpErrorKind`, `HttpError`, `FetchOptions` and `ServeOptions`. The part `http` needs `json` (section 12.1).

### 12.5 The list classes

The part `list` holds eleven final list classes over primitive arrays, the speed form of TGT5 (section 15.4). This is the text of `cnGrow`, `cnRoom` and `CnLongList`:

```kotlin
// ---- part list ----
fun cnGrow(n: Int): Int {
    if (n == 2147483647) throw OutOfMemoryError("canoa: array size limit")
    return if (n >= 1073741824) 2147483647 else n * 2
}

fun cnRoom(n: Int, m: Int): Int {
    if (m > 2147483647 - n) throw OutOfMemoryError("canoa: array size limit")
    return maxOf(n + m, if (n >= 1073741824) 2147483647 else n * 2)
}

class CnLongList private constructor(@JvmField var a: LongArray, @JvmField var n: Int) : AbstractMutableList<Long>(), RandomAccess {
    constructor() : this(LongArray(8), 0)

    constructor(xs: CnLongList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Long = a[i]

    fun setAt(i: Int, v: Long) {
        a[i] = v
    }

    fun push(v: Long) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Long = a[cnIndex(index, n)]

    override fun set(index: Int, element: Long): Long {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Long) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Long>): Boolean {
        if (elements !is CnLongList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Long>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnLongList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Long {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Long>): CnLongList {
            if (xs is CnLongList) return xs
            val r = CnLongList(LongArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Long): CnLongList {
            val r = CnLongList(LongArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}
```

The other ten classes have the same text with the names of the table. An unsigned element is stored in the signed array of the same width, with `toByte()` and `toUByte()` and the like at each access.

| Class | Element | Array | `lit` |
| --- | --- | --- | --- |
| `CnLongList` | `Long` (`int`, `i64`) | `LongArray` | yes |
| `CnDoubleList` | `Double` (`float`) | `DoubleArray` | yes |
| `CnBoolList` | `Boolean` | `BooleanArray` | yes |
| `CnIntList` | `Int` (`char`, `i32`) | `IntArray` | yes |
| `CnByteList` | `Byte` (`i8`) | `ByteArray` | yes |
| `CnShortList` | `Short` (`i16`) | `ShortArray` | yes |
| `CnFloatList` | `Float` (`f32`) | `FloatArray` | yes |
| `CnUByteList` | `UByte` (`u8`) | `ByteArray` | no |
| `CnUShortList` | `UShort` (`u16`) | `ShortArray` | no |
| `CnUIntList` | `UInt` (`u32`) | `IntArray` | no |
| `CnULongList` | `ULong` (`u64`) | `LongArray` | no |

1. `get`, `set`, `add` and `removeAt` test the index with `cnIndex` and trap with `index out of range`, so native and generic code that use the class as a `MutableList` get the checks of Canoa. `getAt` and `setAt` test nothing; the printer writes them only where the index is tested before or proved in range (section 15.4). `push` appends one element with no index and returns nothing. `addAll` of a list of the same class copies the array, so a spread boxes no element. `addAll` at an index and `removeRange` move the elements after the place one time: the text of `AbstractList` moves them for each element, so `clear` and `splice` of a long list took quadratic time.
2. `of(xs)` returns `xs` itself when it is already the class, and else copies it (TGT5). The constructor `CnLongList(xs)` copies.
3. A `vararg` of an unsigned type needs an opt-in (kotlinc 2.4.10: "this declaration needs opt-in"), and generated code uses none (section 2.3), so the unsigned classes have no `lit`.
4. `cnGrow` and `cnRoom` double the capacity, and stop at 2^31 - 1 elements with `OutOfMemoryError`, a limit (G10, point 8).

### 12.6 Android

1. **The platform part.** `CN_ANDROID` is `true` when `targets.kotlin.platform` is `"android"` (PRJ1). Only `cnExactDigits` reads it.
2. **The routine that only Android uses** (R1-054). `cnFloatText` takes the digits of `Double.toString` when they are the shortest digits that read back as the value, as on JDK 19 and later; the floor JDK 21 has them. The start test `java.lang.Double.toString(Math.scalb(1.0, -44)).length > 21` is `false` there: it is one call when the class `CnRt` is initialized, and `Math.scalb` keeps kotlinc from folding it to a constant. Lab L9 ran on Android 14 (API 34), the floor of TGT5: its `Double.toString` does not give the shortest digits (it writes 2^-44 as `5.6843418860808015E-14`, and 1,541 of 1,000,000 floats differ), so a build for Android takes `cnShortestDigits`, the exact routine over `java.math.BigDecimal`. With it, every table of NUM5, NUM6 and STR3 on Android 14 is the table of the JVM, byte for byte (`labs/android-text`). A test of `Double.toString` of a constant would not do: kotlinc evaluates it when it compiles, on its own JDK.
3. **The forced run** (TEST6). The Kotlin suite also runs on the JVM with the runtime written for the platform `android` (`CN_ANDROID = true`), so the exact routine runs in CI. This chapter ran both texts of the runtime on the same 17 special values and 299,856 random values (300,000 random bit patterns with the NaNs left out): the output was the same byte for byte (section 14).
4. **The main dispatcher.** On Android `Dispatchers.Main` is the main thread and needs `kotlinx-coroutines-android` (section 10, point 8). Not verified here.

## 13. The intrinsic table

This table gives the Kotlin form of every intrinsic key of `../language/prelude-and-std.md` (STD2, TGT6): one row for each of the 232 keys, in the order of that chapter (its section 2.3, Appendix A and Appendix B). The match of the printer on `Intrinsic` lists every key and has no `_` arm (`../toolchain/ir.md`, section 7.1, rule 2), so this table is the specification of that match. The column "Part" names the parts of the runtime (section 12.1) that the form needs. An empty cell means that the form uses the Kotlin standard library alone.

**Operand names.** The column "Kotlin form" writes each operand of the IR call by a short name. The name stands for the printed expression of that operand.

| Name | Operand |
| --- | --- |
| `xs`, `s`, `m`, `st`, `bs`, `w`, `h`, `r`, `e` | the receiver: an array, a `string`, a `Map`, a `Set`, `Bytes`, a `TextWriter`, `Headers`, a `Result` (a `Request` or a `Response` in the rows of `http`), an `Error` |
| `x` | the one operand of a conversion or of a function of one number, `char` or value |
| `a`, `b` | the two operands of a function of two values (`compare`, `div`, `min`); the start and the end of a slice |
| `c`, `msg` | a condition; a message |
| `f`, `key`, `cmp` | a function argument |
| `v`, `k`, `i`, `j`, `n`, `d` | a value to store; a literal index; an index; a second index; a count; the digits of `toFixed` |
| `t`, `r` | in the rows of `string`: the searched text; the replacement |
| `sep`, `out` | a separator; the builder of an append position (section 7.9) |
| `T'`, `K'`, `V'` | the Kotlin type (section 4) of the element type, the key type, the value type |
| `X` | the Canoa name of the named type of a derived function (`cn_jsonw_X`, section 6.1) |

Every other operand keeps the name of its parameter in the prelude: `initial`, `deleteCount`, `entries`, `values`, `items`, `name`, `value`, `status`, `text`, `code`, `ms`, `ts`, `y`.

**Rules.**

1. **Order.** Each form keeps the operands in the order of the IR call, and Kotlin evaluates a receiver and the arguments of a call from left to right, so the order of VAL12 holds. Where an operand must run at another point, `legalize` has already moved it into a temporary (`../toolchain/ir.md`, section 9). No form evaluates an operand twice or leaves one out.
2. **Function arguments.** At a `@called` parameter of the prelude, `f`, `key` and `cmp` are always a `Lambda` in the IR: a written lambda, or the wrap of a function value with every parameter of the prelude type (`../toolchain/ir.md`, section 10.2.8). So the callback of an array function takes the index as a `Long`, a parameter that the lambda leaves out is `_: T'`, and the lambda is printed by section 7.6. The runtime functions that take callbacks are `inline` (section 12.4, mark (i)), so a lambda argument makes no object.
3. **Hidden arguments.** `<eq of T>`, `<cmp of T>` and `<copy of T>` print the `HiddenArg` of the call (`Call::hidden`; `../toolchain/ir.md`, section 8.5) by the table of section 5.6: a function reference such as `::cnEqSame`, `::cnEqFloat`, `::cnFloatCompare`, `::cnStrCompare`, `::cnCmpSame`, `::cnSame` or `::cn_eq_X`, a function of section 6.7 such as `::cnBytesEq`, or the hidden parameter `cn_p<i>_<k>` of the caller.
4. **Append forms** (CD-prelude-6). A row that gives a form "into `out`" is the native append form of its key. The printer writes it when `Call::append` is set, at an append position of section 7.9; in a chain of `.append` calls it stands inside `.also { cn_o -> ... }`, as point 5 of section 7.9 writes a function. `string(x)` in an append position appends the parts of points 3 and 4 of section 7.9. Every other key that returns `string` is called, and its result is appended. (CD-kotlin-30)
5. **Left-out arguments.** A row gives the value that the form passes for an optional argument that the call leaves out: the fill of `padStart`, the separator of `join`, the count of `splice`, the ends of `slice`. CD-numtext-21 gives the end of `string.slice` and `bytes.slice`, and CD-kotlin-31 the ends of `array.slice` (section 12.4, the part `array`, note 5).
6. **Conversions to the same type.** A conversion whose operand has the result type already ("from `i8`: `x`") prints the operand alone. The test compares Kotlin types, not Canoa types (`../language/numbers-and-text.md`, section 6, rule 8): `int` and `i64` are both `Long`, so `i64(x)` and `i64.wrap(x)` with `x: int` print `x`, and a read `i.toLong()` of a `Counter32` counter is a `Long` too. kotlinc 2.4.10 reports "redundant call of conversion method" for `b.toByte()` on a `Byte`, for `l.toLong()`, `d.toDouble()`, `f.toFloat()` and `u.toUByte()`, and `-Werror` makes that an error.
7. **`void` keys.** A call of a key whose result is `void` stands only as a statement (`Expr`), also as the body of a lambda whose result is `void` (`../toolchain/ir.md`, section 10.2.8; `../language/types-and-checking.md`, CD-types-29). So a form may have a Kotlin result that nothing reads: `xs.add(v)` and `st.add(v)` return a `Boolean`, and `m[k] = v` is a Kotlin assignment.
8. **Speed forms.** With `options.primitive_lists` on, a receiver of a list class takes the forms of the table, because each class implements `MutableList` with the checks of Canoa (section 12.5). `array.push` of one value on a list class is `xs.push(v)`. `string.chars` returns a `CnIntList`, and `array.join` of a `char[]` takes one (section 12.1, rule 6). The result of a runtime function that builds a list, such as `cnArrMap`, is a `MutableList`; where it is stored into a place of a list class, `legalize` writes `ListOf` (sections 7.10 and 15.4).
9. **Chains.** A `Chain` node (`../toolchain/ir.md`, section 10.2.10) is printed in the plain form: the form of each combinator row applied to the result of the step before it, then the form of the reducer row. Kotlin then runs each step over the whole array before the next step, which is the order that the node allows (CD-ir-25). The end `Iterate` is the `for` loop of section 7.4 over the last step.
10. **Keys that Kotlin does not have.** `http.fetch` and `http.serve` do not exist on Kotlin in 0.1 (`targets` of `IntrinsicInfo`; STD4). Step 3 rejects a use, so no IR for Kotlin holds them (`../toolchain/ir.md`, section 7.1, rule 3), and their arm of the match of the printer is never reached.

kotlinc 2.4.10 compiled one check file with a call of the form of every row that has a form, except the rows of the JSON reader (`json.decode`, `http.request.json`, `http.response.json.read`) and the two async rows, together with the runtime of section 12 under the TEST3 flags. The run printed the values that `../language/prelude-and-std.md` gives for each call. A second file checked the speed forms of rule 8, and a third file the append form of row 181 (section 16.6).

| # | Key | Kotlin form | Part |
| --- | --- | --- | --- |
| 1 | `core.print` | `cnPrint { cn_o -> <the parts of x into cn_o> }` (section 7.9, point 8) | `core` |
| 2 | `core.assert` | `cnAssert(c, msg)`; with no message `cnAssert(c, null)`. Directly in a `test` block lowering writes `FailTest` in its place (section 11.5) | `core` |
| 3 | `core.assertEqual` | `cnAssert(<a == b>, null)`, where `<a == b>` is the equality of `T` (section 6.3). Directly in a `test` block lowering writes `FailTest` in its place (section 11.5) | `core` |
| 4 | `core.trap` | `cnTrap(msg)` | `core` |
| 5 | `core.compare` | `cnCmpSame(a, b)` for `int`, `bool`, `char` and the whole-number types; `cnFloatCompare(a, b)` for `float`; `cnFloatCompare(a.toDouble(), b.toDouble())` for `f32` (`../language/numbers-and-text.md`, section 6.4); `cnStrCompare(a, b)` for `string`; `cn_cmp_X(a, b)` for a type with an order item; `cn_p<i>_cmp(a, b)` for a type parameter. Each form is `<cmp of T>(a, b)`, except the form for `f32`: its hidden argument `<cmp of f32>` stays `::cnF32Compare` (section 5.6) | `show`, `num`, `text` |
| 6 | `type.Error` | `CnError` | `error` |
| 7 | `error.construct` | `CnError("Error", msg)` | `error` |
| 8 | `error.name` | `e.name` | `error` |
| 9 | `error.message` | `e.message` | `error` |
| 10 | `result.map` | `cnResultMap(r, f)` | `result` |
| 11 | `result.mapErr` | `cnResultMapErr(r, f)` | `result` |
| 12 | `result.ok` | `cnResultOk(r)` | `result` |
| 13 | `result.err` | `cnResultErr(r)` | `result` |
| 14 | `type.Task` | `CnTask<T'>` | `async` |
| 15 | `task.all` | `cnAll(ts)`, a `suspend` call (section 10) | `async` |
| 16 | `type.TextWriter` | `StringBuilder` |  |
| 17 | `textwriter.construct` | `StringBuilder()` |  |
| 18 | `textwriter.write` | the parts of `text` into `w`, an append position (section 7.9): `w.append(text)` for a `string` value |  |
| 19 | `textwriter.toString` | `w.toString()` |  |
| 20 | `type.Bytes` | `ByteArray` |  |
| 21 | `bytes.from` | `cnBytesFrom(xs)` | `text` |
| 22 | `bytes.toArray` | `cnBytesToArray(bs)` | `text` |
| 23 | `bytes.length` | `bs.size.toLong()` |  |
| 24 | `bytes.slice` | `cnBytesSlice(bs, a, b)`; a left-out start is `0L`, a left-out end `9007199254740991L`, an end of type `int?` `(b ?: 9007199254740991L)` (CD-numtext-21) | `text` |
| 25 | `type.Range` | `LongProgression` |  |
| 26 | `range.reversed` | `r.reversed()` |  |
| 27 | `range.step` | `cnRangeStep(r, n)` | `range` |
| 28 | `int.construct` | from `i8` to `i32` and `u8` to `u32`: `x.toLong()`; from `i64`: `cnIntFromI64(x)`; from `u64`: `cnIntFromU64(x)`; from `int`: `x` | `num` |
| 29 | `int.parse` | `cnParseInt(text)` | `num` |
| 30 | `int.MIN` | `-9007199254740991L` |  |
| 31 | `int.MAX` | `9007199254740991L` |  |
| 32 | `int.div` | with `zeroTest`: `cnIntDiv(a, b)`; without: `(a / b)` (`../language/numbers-and-text.md`, section 6.1) | `num` |
| 33 | `float.construct` | `x.toDouble()`; from `float`: `x` |  |
| 34 | `float.parse` | `cnParseFloat(text)` | `num` |
| 35 | `float.NaN` | `Double.NaN` |  |
| 36 | `float.Infinity` | `Double.POSITIVE_INFINITY` |  |
| 37 | `float.MAX` | `1.7976931348623157e+308` |  |
| 38 | `float.EPSILON` | `2.220446049250313e-16` |  |
| 39 | `float.isNaN` | `x.isNaN()` |  |
| 40 | `float.isFinite` | `x.isFinite()` |  |
| 41 | `float.toFixed` | `cnToFixed(x, d)`; into `out`: `cnAppendFixed(out, x, d)` | `num` |
| 42 | `i8.construct` | with `fitTest`: `cnToI8(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toByte()`; from `i8`: `x` | `num` |
| 43 | `i8.wrap` | `x.toByte()`; from `i8`: `x` |  |
| 44 | `i8.MIN` | `(-128).toByte()` |  |
| 45 | `i8.MAX` | `127.toByte()` |  |
| 46 | `i8.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b).toByte()` (CD-numtext-13) | `num` |
| 47 | `i16.construct` | with `fitTest`: `cnToI16(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toShort()`; from `i16`: `x` | `num` |
| 48 | `i16.wrap` | `x.toShort()`; from `i16`: `x` |  |
| 49 | `i16.MIN` | `(-32768).toShort()` |  |
| 50 | `i16.MAX` | `32767.toShort()` |  |
| 51 | `i16.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b).toShort()` (CD-numtext-13) | `num` |
| 52 | `i32.construct` | with `fitTest`: `cnToI32(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toInt()`; from `i32`: `x` | `num` |
| 53 | `i32.wrap` | `x.toInt()`; from `i32`: `x` |  |
| 54 | `i32.MIN` | `Int.MIN_VALUE` |  |
| 55 | `i32.MAX` | `2147483647` |  |
| 56 | `i32.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b)` (CD-numtext-13) | `num` |
| 57 | `i64.construct` | with `fitTest`: `cnToI64(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toLong()`; from `int` or `i64`: `x` | `num` |
| 58 | `i64.wrap` | `x.toLong()`; from `int` or `i64`: `x` |  |
| 59 | `i64.MIN` | `Long.MIN_VALUE` |  |
| 60 | `i64.MAX` | `9223372036854775807L` |  |
| 61 | `i64.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b)` (CD-numtext-13) | `num` |
| 62 | `u8.construct` | with `fitTest`: `cnToU8(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toUByte()`; from `u8`: `x` | `num` |
| 63 | `u8.wrap` | `x.toUByte()`; from `u8`: `x` |  |
| 64 | `u8.MIN` | `0u.toUByte()` |  |
| 65 | `u8.MAX` | `255u.toUByte()` |  |
| 66 | `u8.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b).toUByte()` (CD-numtext-13) | `num` |
| 67 | `u16.construct` | with `fitTest`: `cnToU16(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toUShort()`; from `u16`: `x` | `num` |
| 68 | `u16.wrap` | `x.toUShort()`; from `u16`: `x` |  |
| 69 | `u16.MIN` | `0u.toUShort()` |  |
| 70 | `u16.MAX` | `65535u.toUShort()` |  |
| 71 | `u16.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b).toUShort()` (CD-numtext-13) | `num` |
| 72 | `u32.construct` | with `fitTest`: `cnToU32(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toUInt()`; from `u32`: `x` | `num` |
| 73 | `u32.wrap` | `x.toUInt()`; from `u32`: `x` |  |
| 74 | `u32.MIN` | `0u` |  |
| 75 | `u32.MAX` | `4294967295u` |  |
| 76 | `u32.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b)` (CD-numtext-13) | `num` |
| 77 | `u64.construct` | with `fitTest`: `cnToU64(x)`, after `x.toLong()` for an operand that is not a `Long` or a `ULong`; without `fitTest`: `x.toULong()`; from `u64`: `x` | `num` |
| 78 | `u64.wrap` | `x.toULong()`; from `u64`: `x` |  |
| 79 | `u64.MIN` | `0uL` |  |
| 80 | `u64.MAX` | `18446744073709551615uL` |  |
| 81 | `u64.div` | `cnDiv(a, b)`; when `b` is a literal other than 0: `(a / b)` (CD-numtext-13) | `num` |
| 82 | `f32.construct` | from `float`: `x.toFloat()`; from a whole-number type: `x.toDouble().toFloat()`; from `f32`: `x` |  |
| 83 | `math.E` | `2.718281828459045` |  |
| 84 | `math.LN10` | `2.302585092994046` |  |
| 85 | `math.LN2` | `0.6931471805599453` |  |
| 86 | `math.LOG10E` | `0.4342944819032518` |  |
| 87 | `math.LOG2E` | `1.4426950408889634` |  |
| 88 | `math.PI` | `3.141592653589793` |  |
| 89 | `math.SQRT1_2` | `0.7071067811865476` |  |
| 90 | `math.SQRT2` | `1.4142135623730951` |  |
| 91 | `math.abs` | `int`, `float`, `f32`, `i32`, `i64`: `Math.abs(a)`; `i8`, `i16`: `Math.abs(a.toInt()).toByte()` and `.toShort()`; an unsigned type: `a` |  |
| 92 | `math.sign` | `int`, `i64`: `java.lang.Long.signum(a).toLong()`; `float`, `f32`: `Math.signum(a)`; `i32`: `Integer.signum(a)`; `i8`, `i16`: `Integer.signum(a.toInt()).toByte()` and `.toShort()`; an unsigned type `U`: `minOf(a, 1.toU())`, with `toUByte`, `toUShort`, `toUInt`, `toULong` |  |
| 93 | `math.min` | `int` and the whole-number types: `minOf(a, b)`; `float`, `f32`: `Math.min(a, b)`. More arguments nest from the left: `minOf(minOf(a, b), c)` |  |
| 94 | `math.max` | `int` and the whole-number types: `maxOf(a, b)`; `float`, `f32`: `Math.max(a, b)`. More arguments nest from the left |  |
| 95 | `math.floor` | `cnIntFromFloat(Math.floor(x))` | `num` |
| 96 | `math.ceil` | `cnIntFromFloat(Math.ceil(x))` | `num` |
| 97 | `math.trunc` | `cnIntFromFloat(x)` | `num` |
| 98 | `math.round` | `cnIntFromFloat(cnRoundHalfUp(x))` | `num` |
| 99 | `math.sqrt` | `Math.sqrt(x)` |  |
| 100 | `math.sin` | `Math.sin(x)` |  |
| 101 | `math.cos` | `Math.cos(x)` |  |
| 102 | `math.tan` | `Math.tan(x)` |  |
| 103 | `math.asin` | `Math.asin(x)` |  |
| 104 | `math.acos` | `Math.acos(x)` |  |
| 105 | `math.atan` | `Math.atan(x)` |  |
| 106 | `math.atan2` | `Math.atan2(y, x)` |  |
| 107 | `math.exp` | `Math.exp(x)` |  |
| 108 | `math.log` | `Math.log(x)` |  |
| 109 | `math.log2` | `kotlin.math.log2(x)` |  |
| 110 | `math.log10` | `Math.log10(x)` |  |
| 111 | `math.cbrt` | `Math.cbrt(x)` |  |
| 112 | `math.hypot` | `Math.hypot(a, b)` |  |
| 113 | `char.construct` | `cnCharFrom(n)` | `num` |
| 114 | `char.code` | `c.toLong()` |  |
| 115 | `string.construct` | the text of `x` (section 7.9): `x` for a `string`; `x.toString()` for `int`, `bool` and a whole-number type; `cnFloatText(x)` for `float`; `cnFloatText(x.toDouble())` for `f32`; `cnCharText(x)` for `char`; `cn_show_X(x)` and the text functions of section 12 for a type with a text item; the template `` `${x}` `` for an optional type. Into `out`: the hole of `x` (section 7.9, rules 1 to 6) | `num`, `text` |
| 116 | `string.fromUtf8` | `cnUtf8Decode(bs)` | `text` |
| 117 | `string.isEmpty` | `s.isEmpty()` |  |
| 118 | `string.count` | `cnStrCount(s)`, which is `s.codePointCount(0, s.length).toLong()`; for `w.toString().count()` of a `TextWriter`, `cnStrCount(w)` |  |
| 119 | `string.chars` | `cnStrChars(s)` | `text` |
| 120 | `string.bytes` | `s.encodeToByteArray()` |  |
| 121 | `string.at` | `cnStrAt(s, i)` | `text` |
| 122 | `string.slice` | `cnStrSlice(s, a)`; `cnStrSlice(s, a, b)`; a left-out start is `0L`; an end of type `int?` is `(b ?: 9007199254740991L)` (CD-numtext-21); `s.slice()` is `s` | `text` |
| 123 | `string.indexOf` | `cnStrIndexOf(s, t)` | `text` |
| 124 | `string.lastIndexOf` | `cnStrLastIndexOf(s, t)` | `text` |
| 125 | `string.includes` | `s.contains(t)` |  |
| 126 | `string.startsWith` | `s.startsWith(t)` |  |
| 127 | `string.endsWith` | `s.endsWith(t)` |  |
| 128 | `string.split` | `cnStrSplit(s, t)` | `text` |
| 129 | `string.lines` | `cnStrLines(s)` | `text` |
| 130 | `string.trim` | `cnStrTrim(s)` | `text` |
| 131 | `string.trimStart` | `cnStrTrimStart(s)` | `text` |
| 132 | `string.trimEnd` | `cnStrTrimEnd(s)` | `text` |
| 133 | `string.replaceAll` | `s.replace(t, r)` when `t` is a non-empty literal and `r` a literal with no `$`; else `cnStrReplaceAll(s, t, r)` | `text` |
| 134 | `string.toUpperCase` | `s.uppercase()` |  |
| 135 | `string.toLowerCase` | `s.lowercase()` |  |
| 136 | `string.padStart` | `cnStrPadStart(s, n, f)`; a left-out fill is `" "` | `text` |
| 137 | `string.padEnd` | `cnStrPadEnd(s, n, f)`; a left-out fill is `" "` | `text` |
| 138 | `string.repeat` | `cnStrRepeat(s, n)` | `text` |
| 139 | `string.before` | `cnStrBefore(s, t)` | `text` |
| 140 | `string.after` | `cnStrAfter(s, t)` | `text` |
| 141 | `string.beforeLast` | `cnStrBeforeLast(s, t)` | `text` |
| 142 | `string.afterLast` | `cnStrAfterLast(s, t)` | `text` |
| 143 | `string.stripPrefix` | `cnStrStripPrefix(s, t)` | `text` |
| 144 | `string.stripSuffix` | `cnStrStripSuffix(s, t)` | `text` |
| 145 | `string.splitOnce` | `cnStrSplitOnce(s, t)` | `text` |
| 146 | `array.filled` | `cnArrFilled(n, v, <copy of T>)` | `array` |
| 147 | `array.length` | `xs.size.toLong()` |  |
| 148 | `array.at` | `xs.getOrNull(k)` for a literal `k` from 0 to 2^31 - 2, printed as an `Int` literal; else `cnArrAt(xs, i)` | `array` |
| 149 | `array.first` | `xs.firstOrNull()` |  |
| 150 | `array.last` | `xs.lastOrNull()` |  |
| 151 | `array.push` | one value: `xs.add(v)`, and with the speed form on a list class `xs.push(v)`; several values: `xs.addAll(<the literal [a, b] of section 7.10>)`; a spread array: `xs.addAll(ys)` |  |
| 152 | `array.pop` | `xs.removeLastOrNull()` |  |
| 153 | `array.shift` | `xs.removeFirstOrNull()` |  |
| 154 | `array.unshift` | one value: `xs.add(0, v)`; several values: `xs.addAll(0, <the literal [a, b] of section 7.10>)` |  |
| 155 | `array.splice` | `cnArrSplice(xs, start, deleteCount, <the literal of the items>)`; a left-out `deleteCount` is `9007199254740991L` | `array` |
| 156 | `array.clear` | `xs.clear()` |  |
| 157 | `array.swap` | `cnArrSwap(xs, i, j)` | `array` |
| 158 | `array.slice` | `cnArrSlice(xs, a, b)`; a left-out start is `0L`, a left-out end `9007199254740991L`, an end of type `int?` `(b ?: 9007199254740991L)` (CD-kotlin-31) | `array` |
| 159 | `array.concat` | `cnArrConcat(xs, <the literal of the others>)` | `array` |
| 160 | `array.find` | `cnArrFind(xs, f)` | `array` |
| 161 | `array.findIndex` | `cnArrFindIndex(xs, f)` | `array` |
| 162 | `array.findLast` | `cnArrFindLast(xs, f)` | `array` |
| 163 | `array.findLastIndex` | `cnArrFindLastIndex(xs, f)` | `array` |
| 164 | `array.filter` | `cnArrFilter(xs, f)` | `array` |
| 165 | `array.map` | `cnArrMap(xs, f)` | `array` |
| 166 | `array.flatMap` | `cnArrFlatMap(xs, f)` | `array` |
| 167 | `array.forEach` | `cnArrForEach(xs, f)` | `array` |
| 168 | `array.some` | `cnArrSome(xs, f)` | `array` |
| 169 | `array.every` | `cnArrEvery(xs, f)` | `array` |
| 170 | `array.count` | `cnArrCount(xs, f)` | `array` |
| 171 | `array.reduce` | `cnArrReduce(xs, f, initial)` | `array` |
| 172 | `array.entries` | `cnArrEntries(xs)` | `array` |
| 173 | `array.reverse` | `xs.reverse()` |  |
| 174 | `array.toReversed` | `cnArrToReversed(xs)` | `array` |
| 175 | `array.sort.cmp` | `cnArrSort(xs, cmp)` | `array` |
| 176 | `array.sortBy` | `cnArrSortBy(xs, key, <cmp of K>)` | `array` |
| 177 | `array.toSorted.cmp` | `cnArrToSorted(xs, cmp)` | `array` |
| 178 | `array.includes` | `cnArrIncludes(xs, v, <eq of T>)` | `array` |
| 179 | `array.indexOf` | `cnArrIndexOf(xs, v, <eq of T>)` | `array` |
| 180 | `array.lastIndexOf` | `cnArrLastIndexOf(xs, v, <eq of T>)` | `array` |
| 181 | `array.join` | `string[]`: `xs.joinToString(sep)`; `char[]`: `cnJoinChars(xs, sep)`; another `Joinable` element: `cnJoin(xs, sep)`. A left-out separator is `","`. Into `out`: the loop of `../language/numbers-and-text.md`, sections 11.1 and 11.3, with the scratch index `cn_i<n>` of `../toolchain/ir.md`, section 9.4: `for (cn_i1 in 0 until xs.size) { if (cn_i1 > 0) out.append(sep); <the part of xs[cn_i1] into out> }`, inside `.also { cn_o -> ... }` in a chain of `.append` calls (section 7.9, point 5). The part of an element is the part of a hole of its type, as a statement (section 7.9, points 2 to 4): `out.append(xs[cn_i1])`, `cnAppendFloat(out, xs[cn_i1])`, `out.appendCodePoint(xs[cn_i1])`. The loop reads `xs` and `sep` more than one time, so `legalize` has made each of them simple (`../toolchain/ir.md`, section 11.4, row 20). On a list class of the speed form the element is `xs.getAt(cn_i1)` (section 15.4). (CD-kotlin-30) | `text` |
| 182 | `array.sort` | `cnArrSort(xs, <cmp of T>)` | `array` |
| 183 | `array.toSorted` | `cnArrToSorted(xs, <cmp of T>)` | `array` |
| 184 | `array.min` | `cnArrMin(xs, <cmp of T>)` | `array` |
| 185 | `array.max` | `cnArrMax(xs, <cmp of T>)` | `array` |
| 186 | `type.Map` | `MutableMap<K', V'>` |  |
| 187 | `map.construct` | `LinkedHashMap<K', V'>()` |  |
| 188 | `map.construct.entries` | `cnMapOf(entries)` | `map` |
| 189 | `map.size` | `m.size.toLong()` |  |
| 190 | `map.get` | `m[k]` |  |
| 191 | `map.set` | `m[k] = v` |  |
| 192 | `map.has` | `m.containsKey(k)` |  |
| 193 | `map.delete` | `cnMapDelete(m, k)` | `map` |
| 194 | `map.clear` | `m.clear()` |  |
| 195 | `map.keys` | `ArrayList<K'>(m.keys)` |  |
| 196 | `map.values` | `ArrayList<V'>(m.values)` |  |
| 197 | `map.entries` | `cnMapEntries(m)` | `map` |
| 198 | `map.forEach` | `cnMapForEach(m, f)` | `map` |
| 199 | `type.Set` | `MutableSet<T'>` |  |
| 200 | `set.construct` | `LinkedHashSet<T'>()` |  |
| 201 | `set.construct.values` | `LinkedHashSet<T'>(values)` |  |
| 202 | `set.size` | `st.size.toLong()` |  |
| 203 | `set.has` | `st.contains(v)` |  |
| 204 | `set.add` | `st.add(v)` |  |
| 205 | `set.delete` | `st.remove(v)` |  |
| 206 | `set.clear` | `st.clear()` |  |
| 207 | `set.values` | `ArrayList<T'>(st)` |  |
| 208 | `set.forEach` | `cnSetForEach(st, f)` | `set` |
| 209 | `json.encode` | `cnJsonEncode(x, ::cn_jsonw_X)`, with the writer item of the type (section 6.5) | `json` |
| 210 | `json.decode` | `cnJsonDecode(text, ::cn_jsonr_X)`, with the reader item of the type (section 6.5) | `json` |
| 211 | `json.Value` | `CnJsonValue` | `json` |
| 212 | `time.now` | `cnTimeNow()` | `sys` |
| 213 | `time.monotonic` | `cnTimeMonotonic()` | `sys` |
| 214 | `time.sleep` | `cnSleep(ms)`, a `suspend` call | `async` |
| 215 | `env.get` | `cnEnvGet(name)` | `sys` |
| 216 | `process.exit` | `cnExit(code)` | `core` |
| 217 | `process.args` | `cnArgs()` | `core` |
| 218 | `html.escape` | `cnHtmlEscape(text)`; into `out`: `cnHtmlEscapeInto(out, text)` (CD-kotlin-30) | `html` |
| 219 | `http.Headers` | `CnHeaders` | `http` |
| 220 | `http.headers.construct` | `cnHeaders(entries)`; with no argument `cnHeaders(mutableListOf<CnTuple2<String, String>>())` | `http` |
| 221 | `http.headers.get` | `cnHeadersGet(h, name)` | `http` |
| 222 | `http.headers.set` | `cnHeadersSet(h, name, value)` | `http` |
| 223 | `http.headers.entries` | `cnHeadersEntries(h)` | `http` |
| 224 | `http.request.text` | `cnRequestText(r)` | `http` |
| 225 | `http.request.json` | `cnRequestJson(r, ::cn_jsonr_X)` | `http` |
| 226 | `http.response.text` | `cnResponseText(status, text)` | `http` |
| 227 | `http.response.html` | `cnResponseHtml(status, text)` | `http` |
| 228 | `http.response.json` | `cnResponseJson(status, value, ::cn_jsonw_X)` | `http` |
| 229 | `http.response.text.read` | `cnResponseTextRead(r)` | `http` |
| 230 | `http.response.json.read` | `cnResponseJsonRead(r, ::cn_jsonr_X)` | `http` |
| 231 | `http.fetch` | none in 0.1: a use on Kotlin is an error of `canoa check` (STD4); `fetch` on Kotlin is [next] |  |
| 232 | `http.serve` | none in 0.1: a use on Kotlin is an error of `canoa check` (STD4); `serve` on Kotlin is [next] |  |

## 14. Costs

The numbers come from the labs that the decisions cite, and from runs made for this chapter on the machine of section 1 (OpenJDK 25.0.5.1, Linux x64). "Budget" is a start value of TEST4: generated time divided by the time of hand-written Kotlin. "Number lab" is `canoa/labs/number-tower/README.md`, and "ownership lab" is `canoa/labs/ownership-model/README.md`, part 2. A time is for one run of a kernel unless the row gives another unit.

| Form of this chapter | Cost | Source |
| --- | --- | --- |
| `int` arithmetic with the trap (`cnIntAdd` and the others, section 8) | 2.05 times wrapping 32-bit code, the geometric mean of eight kernels (1.52 for a 32-bit `int` with the trap); numeric loop budget 2.2 on Kotlin; loops of `i32`, `i64` and `float` 1.1 | NUM1, TEST4; number lab, finding 1 |
| the checks that the interval analysis leaves | `sum` with its check takes 1.9 times the loop with no check; the analysis makes `fib` 1.6 times faster | number lab, finding 3 |
| 64-bit elements and index arithmetic on `Long` | `dot`: 1,471 µs with the 53-bit `int`, 620 with a 32-bit `int` with the trap, 100 with wrapping 32-bit code, the only form that the JIT vectorizes; the index rule of NUM1 gains nothing on Kotlin (6,014 against 5,878 µs), because 64-bit index arithmetic is slow on the JVM by itself (3,548 µs with no check against 1,633 µs for 32-bit code) | number lab, findings 1 to 3 |
| a sum of `u8` values | the 53-bit `int` needs no check there: 207 µs against 296 µs for a 32-bit `int` with the trap | number lab, finding 1 |
| the plain form of `int[]` (`MutableList<Long>`, section 15.4) | 24 bytes for each element against 8 in `CnLongList`; `sum` 1,263 µs against 487 µs; `dot` 1,650 µs against 1,326 µs (931 µs for a `MutableList<Int>` of wrapping code); a boxed list in general takes 24 to 28 bytes for each element, and a sum is 2.6 to 6.7 times slower | TGT5; number lab, finding 6, and `results/jvm-subset.kotlin.2.tsv` |
| `ListOf` (`CnLongList.of(x)`) | no copy when `x` is already the class; one copy of the elements otherwise, for example after each `cnArrMap` into a place of a list class | section 12.5, note 2 |
| the text of a float on the JVM (`cnAppendFloat`, `cnFloatText`) | 131 ns for one value against 61 ns for `Double.toString`; the routine of the lab is 60 lines of Kotlin; a whole number below 2^53 is appended as a `Long` with no text routine | NUM5; number lab, finding 8 |
| the exact float routine (`cnShortestDigits`, a build for Android) | 23,715 ns for one value against 395 ns for the JVM path, over 300,000 random bit patterns: 60 times slower, with the same output byte for byte; the lab measured its routine for a JDK older than 19 at 19,174 ns; on the Android 14 emulator, about 46 µs for one value against 1.5 µs for `Double.toString` (lab L9) | NUM5, R1-054; number lab, table "float text"; this chapter |
| positions in scalars (`cnStrAt`, `cnStrSlice`, `codePointCount`) | a text of 65,536 Latin-1 scalars: `count` 0.5 ns, `at` 1.4 ns, `slice` 8.3 ns, because the JDK counts the code points of a Latin-1 string at once; a text with other characters: one pass, `at` 13 µs and `count` 23 µs at 65,536 scalars; a loop `s.at(i)` over 16,384 scalars of such text takes 54 ms, against 27 µs for 65,536 scalars with `for (const c of s)` | STR2; number lab, finding 9 |
| `s.chars()` | 23 µs for 65,536 ASCII scalars into an `IntArray`, the store of `CnIntList`; the plain form `MutableList<Int>` boxes each element | number lab, finding 9 |
| templates and builders (section 7.9) | one page of 1,000 rows: 33.0 µs with chained `append`, 36.2 with a template for each row, 56.4 with `joinToString`, 2,128 with `out += template` (64 times); with class files for JVM 1.8 a template takes 66.1 and `+=` 8,945; a capacity hint gains 1.26 to 1.40 times; TGT5 gives `+=` as 64 to 271 times slower | STR4, TGT5; number lab, finding 11 |
| `&` of a row 7 type with a holder (section 7.12) | 0.35 ns for each call, against 0.67 ns for a `Pair` and 0.38 ns for a cell of the caller; the JIT removes the holder when it inlines the call | VAL6; ownership lab, P2.3 |
| `&s: string` as a `StringBuilder` (section 7.12) | 138 and 930 times faster than a function that returns the appended string | VAL6 |
| moves and copies (section 9) | a reducer in place: 0.21 µs for one action; the immutable style: 37.34 µs with the refined rules against 34.94 µs by hand (1.07 times), 153.71 µs by the letter of the rules (4.4 times); `recount`: 19.79 µs refined against 177.61 µs by the letter; a state machine: 0.03 µs refined against 8.28 µs; one deep copy of 10,000 items: 187.34 µs; budgets 1.1, 1.2, 1.5 and 1.1 | VAL3, TEST4; ownership lab, P2.4 |
| a reducer that keeps a history | 149.43 µs in place with a copy and 192.11 µs in the immutable style, against 39.84 µs for hand-written sharing (3.8 and 4.8 times); measured, with no budget in 0.1 | TEST4; ownership lab, P2.4 |
| a page with `html.escape`, parts into the writer | 188.9 µs against 209.8 µs for tuned hand code (0.90 times), 228.7 µs by the letter of the rules; budget 1.1 | TEST4; ownership lab, P2.4 |
| JSON codecs (section 6.5) | budget encode 1.3 and decode 1.5 against kotlinx.serialization; not measured | TEST4 |
| module state (sections 5.7 and 11.6) | budget 1.2; a lazy cell adds one state test to each use | TEST4 |
| `cnArrSort` (section 12.4) | one copy of the references into an array and back; the comparator calls are those of `sortWith`: 1,264 calls for 200 elements in both | R1-064; this chapter |
| the flush before an `extern fn` (`cnFlush`) | one length test when the buffer is empty | L2; section 11.2 |
| the thread check of `--debug` (`cnThread`, CD-kotlin-15) | one read of the current thread for each use of module state, in a `--debug` build only | FFI10 |
| `inline fun` (section 15.6) | not measured; the derived list is its benchmark on Kotlin | TGT5, TEST4 |

## 15. Rules that only Kotlin has

### 15.1 The Kotlin 2.2 subset

Generated code and the runtime are Kotlin 2.2: the language version and the API version 2.2 of the TEST3 flags (section 2.2), which is what a new Android project compiles (TGT5). With these flags kotlinc rejects a language feature and a library API above 2.2. Section 2.3 lists the features of 2.2 that generated code never uses. Of the rest, generated code uses these forms, and no other form that a feature flag or an opt-in governs:

1. guard conditions in `when` (`is Tok.Num if (...)`, section 7.5; CD-kotlin-19), which are stable in Kotlin 2.2;
2. `sealed interface`, `enum class`, `object` for a variant with no payload, and `companion object` for static functions (sections 5.2 and 5.4);
3. `inline fun` with `crossinline` and `noinline` parameters (section 15.6);
4. the unsigned types `UByte`, `UShort`, `UInt` and `ULong` with their literals (`255u`, `18446744073709551615uL`); never an unsigned `vararg` or an unsigned array type, which need an opt-in (section 12.5, note 3);
5. `suspend` functions and lambdas, with kotlinx.coroutines 1.10.2 (section 15.9);
6. the annotations `@JvmField`, `@JvmName`, `@JvmStatic` and `@file:Suppress`.

Every Kotlin text of this chapter compiled with kotlinc 2.4.10 under the TEST3 flags (section 16.6).

### 15.2 Classes, never a `data class`

A record is a class with one `var` property for each field (section 5.1), and a variant with a payload is a class nested in its `sealed interface` (section 5.2). The class writes `equals` and `hashCode` by the rules of section 5.1 (CD-kotlin-8). The copy is the derived function `cn_copy_<T>` (section 6.1), never a member `copy()`. Generated code never declares a `data class`, for any type (section 2.3, point 1). The generated members of a `data class` do not have the meaning of Canoa. kotlinc 2.4.10 and JDK 25 gave, with `data class D(val x: Double)`:

| Kotlin | Result | Canoa `==` (VAL10) |
| --- | --- | --- |
| `D(0.0) == D(-0.0)` | `false` | `true` |
| `D(Double.NaN) == D(Double.NaN)` | `true` | `false` |

The `copy()` of a `data class` is shallow: it shares an array field, so it is not a derived copy (TGT5; section 3.6), and its `toString()` is not the text of STR7. TGT5 forbids a `data class` for a type that can hold a `Double`. This chapter writes none at all, so a type does not change its form when one of its fields changes type.

### 15.3 Floats: no native equality or order on a value that can hold a `Double`

VAL10 makes `-0.0 == 0.0` true and `NaN == NaN` false, and orders `-0.0` equal to `0.0` and a NaN after every number. Kotlin gives these results only where the static type is `Double` or `Float`, or their nullable forms; elsewhere it uses `Double.equals` and `Double.compareTo`, which order by bits. kotlinc 2.4.10 and JDK 25 gave:

| Kotlin | Result | VAL10 |
| --- | --- | --- |
| `a == b` with `a: Double = 0.0`, `b: Double = -0.0` | `true` | `true` |
| `a == b` with `a: Double = Double.NaN`, `b: Double = Double.NaN` | `false` | `false` |
| `a == b` with `a: Double? = 0.0`, `b: Double? = -0.0` | `true` | `true` |
| `a == b` with `a: Any = 0.0`, `b: Any = -0.0`; also `a.equals(b)` | `false` | `true` |
| `(0.0).compareTo(-0.0)` | `1` | equal |
| `listOf(0.0, -0.0).sorted()` | `[-0.0, 0.0]` | equal values: a stable sort keeps the order `0.0, -0.0` |
| `mutableListOf(Double.NaN).contains(Double.NaN)` | `true` | `false` |
| `mutableListOf(-0.0).contains(0.0)` | `false` | `true` |

So the printer follows these rules (VAL10):

1. `==`, `!=`, `<`, `<=`, `>` and `>=` on operands of the static type `Double` or `Float` are native (`../language/numbers-and-text.md`, section 6.2): Kotlin applies IEEE 754 there.
2. The equality of a type that holds a `float` or an `f32` in a part is its derived function `cn_eq_<T>` (section 6.3). A hidden equality is `cnEqFloat` or `cnEqF32`, which compare on the static types `Double` and `Float` (section 12.4). Generated code never calls `equals`, `contains`, `indexOf` or `remove(element)` of the Kotlin library on such values: the forms of section 13 pass `<eq of T>` (`cnArrIncludes`, `cnArrIndexOf`).
3. The order of such a type is `cnFloatCompare`, `cnF32Compare` or `cn_cmp_<T>`. Generated code never calls `compareTo`, `sorted`, `sortedBy`, `max` or `min` of the Kotlin library on such values, and never uses `Comparable`.
4. A `float` is never a key of a `Map` or an element of a `Set`: such a type is not `Hashable` (TYP7). So `HashMap` and `HashSet` never compare a `Double`.
5. The members `equals` and `hashCode` of a class are written for native code (section 5.1). `equals` calls `cn_eq_<T>`, so native code gets Canoa `==`. No Canoa operation calls either member (TGT5).

### 15.4 Primitive lists: the speed form after the plain form

The switch `options.primitive_lists` (`../toolchain/ir.md`, section 3.3) chooses between two forms of `T[]` (TGT5; issue 8; A1):

- **The plain form** (switch off). Every array is a `MutableList<T'>`, made as an `ArrayList`. It lands first.
- **The speed form** (switch on). A place whose whole Canoa type is an array of `int`, `float`, `bool`, `char` or a fixed-width number has the list class of section 4 (`CnLongList` over a `LongArray`, and the others of section 12.5); a list inside another type stays `MutableList<T'>` (below). It lands after the plain form, behind its benchmarks (the numeric loop and the map cache on Kotlin, TEST4), with a unit test against the plain form (ROAD, rule 4), and it gives the same output (A1).

The example of issue 8, with its source:

```canoa
// lists.cn
fn one<T>(x: T): T[] {
  return [x]
}

export fn main() {
  let xs = one(1)
  xs.push(2)
  let total = 0
  for (const x of xs) {
    total += x
  }
  print(`${xs.length} ${total} ${xs[1]}`)
}
```

**Before: the plain form.** The module file with the switch off. The runtime holds the parts `platform`, `core` and `num`.

```kotlin
// Generated by canoa from src/main/canoa/lists.cn. Do not edit.
@file:JvmName("CnFile")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app.lists

import dev.example.app.*

// lists.cn:1
private fun <T> one(x: T, cn_p0_copy: (T) -> T): MutableList<T> {
    return cnListFor<T>(1).also { cn_items -> cn_items.add(cn_p0_copy(x)); }
}

// lists.cn:5
fun main() {
    var xs: MutableList<Long> = one(1L, ::cnSame)
    xs.add(2L)
    var total: Long = 0L
    for (cn_a in 0 until xs.size) {
        val x: Long = xs[cn_a]
        total = cnIntAdd(total, x)
    }
    cnPrint { cn_o -> cn_o.append(xs.size.toLong()).append(" ").append(total).append(" ").append(xs[cnIndex(1L, xs.size)]) }
}

// lists.cn:5
fun cnMain(args: Array<String>): Int = cnStart(args) {
    main()
    0L
}
```

**After: the speed form.** The module file with the switch on. The runtime holds the parts `platform`, `core`, `num` and `list`.

```kotlin
// Generated by canoa from src/main/canoa/lists.cn. Do not edit.
@file:JvmName("CnFile")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app.lists

import dev.example.app.*

// lists.cn:1
private fun <T> one(x: T, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): MutableList<T> {
    return cn_p0_list().also { cn_v -> cn_v.add(cn_p0_copy(x)) }
}

// lists.cn:5
fun main() {
    var xs: CnLongList = CnLongList.of(one(1L, ::cnSame, ::CnLongList))
    xs.push(2L)
    var total: Long = 0L
    for (cn_a in 0 until xs.size) {
        val x: Long = xs.getAt(cn_a)
        total = cnIntAdd(total, x)
    }
    cnPrint { cn_o -> cn_o.append(xs.size.toLong()).append(" ").append(total).append(" ").append(xs.getAt(cnIndex(1L, xs.size))) }
}

// lists.cn:5
fun cnMain(args: Array<String>): Int = cnStart(args) {
    main()
    0L
}
```

Both programs print `2 3 2` and end with the status 0. kotlinc 2.4.10 compiled each one, with its runtime and a host `main` that calls `cnMain`, under the TEST3 flags. The lines that differ:

| Source | Plain form | Speed form |
| --- | --- | --- |
| `fn one<T>(x: T): T[]` (line 1) | `private fun <T> one(x: T, cn_p0_copy: (T) -> T): MutableList<T>` | the list factory is added: `private fun <T> one(x: T, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): MutableList<T>` |
| `return [x]` (line 2) | `return cnListFor<T>(1).also { cn_items -> cn_items.add(cn_p0_copy(x)); }` | `return cn_p0_list().also { cn_v -> cn_v.add(cn_p0_copy(x)) }` |
| `let xs = one(1)` (line 6) | `var xs: MutableList<Long> = one(1L, ::cnSame)` | `var xs: CnLongList = CnLongList.of(one(1L, ::cnSame, ::CnLongList))` |
| `xs.push(2)` (line 7) | `xs.add(2L)` | `xs.push(2L)` |
| `for (const x of xs)` (line 9) | `for (cn_a in 0 until xs.size) {`, then `val x: Long = xs[cn_a]` | `for (cn_a in 0 until xs.size) {`, then `val x: Long = xs.getAt(cn_a)` |
| `xs[1]` (line 12) | `xs[cnIndex(1L, xs.size)]` | `xs.getAt(cnIndex(1L, xs.size))` |

`one` is private, so in the plain form it has no list factory (`../toolchain/ir.md`, section 8.5, rule 3). A `public` generic function takes the list factory in both forms, so its native signature does not depend on the switch. The result of `one` is a `MutableList<Long>` by its static type, so `ListOf` converts it at the store into `xs`; the factory made a `CnLongList`, so `of` returns it with no copy.

**Only the top of a place** (conflict C15, answer (c)). The list class stands only where the array is the whole type of the place: a local, a parameter, a field, a top-level name or a result of the type `int[]`. A list inside another type stays `MutableList<T'>`: an element of `int[][]`, a value of `Map<string, int[]>`, the value of `int[]?` and a type argument, so `int[][]` is `MutableList<MutableList<Long>>` and `Box<int[]>` is `Box<MutableList<Long>>`, the types of the plain form. A loop variable and a pattern binding take their list from inside another type, so they keep `MutableList<T'>` too, and so does a temporary of lowering (`cn_t<n>`), which can stand for a list inside another value; a temporary whose first value has a list class (a list literal, a place of the class, a call whose result has it) has the class, so no store of it converts. A list class is a `MutableList<T'>`, so a list of a list class goes into such a type with no conversion: `[[1, 2], [3]]` is `mutableListOf<MutableList<Long>>(CnLongList.lit(1L, 2L), CnLongList.lit(3L))`. `ListOf` converts only at the top (`../toolchain/ir.md`, section 4.8, rule 5): a list read from inside another type and stored into a place of a list class takes `L.of(x)`, which copies it once when it is not yet the class, as `const first: int[] = parts[0]` and `total(box.value)` do. A list class has no place in a native signature, because native code makes and reads these values: a field of a `public` type, a `public` top-level name and the native entry of a `public` function keep `MutableList<T'>`. A type with a field of a list class has a second constructor with the types of the plain form, which converts with `of`, for native code of the module and for the derived functions: `constructor(name: String, xs: MutableList<Long>) : this(name, CnLongList.of(xs))`. Three forms follow from this rule:

- **A function value.** A function type keeps `MutableList<T'>`, so a function whose parameter has a list class is passed as a lambda that converts its argument with `of`, never as `::f`: `each(parts, show)` with `fn show(xs: int[])` passes `{ cn_a0: MutableList<Long> -> show(CnLongList.of(cn_a0)) }`.
- **An `&` argument from inside another type.** The converted list is stored back before the call, so the callee changes the list that the outer value holds: `scale(&grid[0], 2.0)` with `fn scale(&xs: float[], k: float)` is `scale(CnDoubleList.of(g).also { cn_v -> g = cn_v }, 2.0)`, where `g` is the access to `grid[0]` (with no `Unwrap` step at its end on the left of `=`). An `&` local that holds a `MutableList<T'>`, such as the variable of `for (&row of rows)`, is converted into `cn_m<i>` (`i` the index of the argument), and after the call its elements are copied back when `of` made a new list: `run { val cn_m0 = CnDoubleList.of(row); scale(cn_m0, 2.0).also { if (cn_m0 !== row) { row.clear(); row.addAll(cn_m0) }; } }`.
- **A native entry.** The native entry of a `public` function (CD-kotlin-17) converts a list parameter of a list class with `L.of`; an `&` one takes the `cn_m<i>` form above around the call of `cn_b_<name>`.

**The forms of the speed form** (TGT5; CD-kotlin-32). With the switch on, the printer writes these forms for a place of a list class `L` with the element type `E'` (for example `CnLongList` and `Long`):

| IR | Kotlin |
| --- | --- |
| `Array` with elements, `L` one of the seven classes with `lit` | `L.lit(a, b)` |
| `Array` with elements, `L` an unsigned class | `L().also { cn_v -> cn_v.push(a); cn_v.push(b) }` |
| `Array([])` | `L()` |
| `Array` with a spread | `L().also { cn_items -> cn_items.push(a); cn_items.addAll(xs); cn_items.push(b) }` (`cn_items`, as in the plain form, since a derived copy function names its parameter `cn_v`) |
| `Array` whose element type is a type parameter with a list factory | `cn_p<i>_list().also { cn_v -> cn_v.add(a); cn_v.addAll(xs) }`; `cn_p<i>_list()` for `[]` |
| `ListOf(x)` | `L.of(x)` (section 7.10) |
| the copy of an array of a list class | `L(x)` (section 6.2) |
| a read `xs[i]` | `xs.getAt(cnIndex(i, xs.size))` |
| a write `xs[i] = v` | `xs.setAt(cnIndex(i, xs.size), v)` |
| `ForEach` with `View` or `Consume` | `for (cn_a in 0 until xs.size) {`, then `val x: E' = xs.getAt(cn_a)` and the body |
| `ForEach` with `IndexElem(i, x)` | `for (i in 0 until xs.size) {`, then `val x: E' = xs.getAt(i)`; `i` is read as a `Counter32` counter (CD-kotlin-24) |
| `ForEach` with `Mut(InPlace)` (an element of a row 7 type) | the loop of CD-kotlin-23 with `var x: E' = xs.getAt(cn_a)` and `xs.setAt(cn_a, x)` in the `finally` |
| `array.push` of one value | `xs.push(v)` |
| a hidden list factory of a primitive element type | `::L` (section 5.6) |

A top-level name that is not `public` has the list class too, with or without a cell (section 11.6), also where another module uses it. `getAt` and `setAt` test nothing. The printer writes them only after `cnIndex`, or in a loop whose bound is `xs.size` over a local or a field in one, where the body cannot change the length of `xs` (VAL13). The loops read the element with `getAt`, so no element is boxed: the iterator of a `MutableList` would box each one. Every other operation is the `MutableList` form of section 13; the class implements it with the checks of Canoa (section 12.5, note 1).

### 15.5 `&` parameters

A Kotlin parameter is a `val`, and Kotlin has no reference to a local variable. So an `&` parameter takes one of three representations (VAL6; `../toolchain/ir.md`, section 11.4, row 7):

1. **The object itself** (`MutRepr::Native`): a record, an array, a map, a set and a `TextWriter`. The callee changes the object of the caller (section 7.12). A whole assignment `p = v` writes the value into the object: each field, the elements, the entries or the text (CD-kotlin-20).
2. **Store back** (`MutRepr::StoreBack`): every other type, a row 7 type. With one such parameter and the result `void`, the function returns the new value, and the caller stores it: `val cn_t1: Mode = m.toggle()`, then `m = cn_t1`. In every other case the function returns the holder `cn_holder_<f>`, a class with the `@JvmField val` fields `result` and `p<i>` (section 7.12). A body that assigns such a parameter starts with `var n = n` (section 5.5). An `&self` of a row 7 type starts with `var self = this` when the body assigns `self` (CD-kotlin-12). A loop `for (&x of xs)` over a row 7 element type copies the element into a `var` and stores it back in a `finally` (CD-kotlin-23).
3. **A builder** (`MutRepr::Builder`): `&s: string` is a `StringBuilder` in every function, so the choice needs no fact about the body (VAL6). The body appends with `s.append(...)` and reads `s.toString()`. The caller makes the temporary `StringBuilder(name)` and copies the text back with `name = cn_t2.toString()`; a caller whose own place is a builder passes it with no temporary (section 7.12).

The holder costs 0.35 ns for each call, and the JIT removes it when it inlines the call. The builder is 138 to 930 times faster than a function that returns the string (section 14).

### 15.6 Inline functions

`Func::kotlin_inline` is set by lowering when `options.kotlin_inline` is on and the function is `Private`, is not a method with `self` of an enum with a payload, has the fact `recursive` false (MOD7), has no chain of calls and uses as a value through the functions of its module, their lambdas included, that leads back to it, has an inline parameter, and passes an inline parameter as an argument only to an inline parameter of an `inline fun` (`../toolchain/ir.md`, section 4.5, rule 6; TGT5). An inline parameter is a parameter whose mode is `OnlyCalled`, whose type is a function type that is not optional, that has no default, and that the function names only as the callee of a call or as a whole argument. The printer then writes:

1. `inline fun`, and `crossinline` on each inline parameter (`../toolchain/ir.md`, section 12.4). A `crossinline` parameter can be called inside a lambda that is not inlined. A Canoa lambda never returns from the function around it, because each `return` of a lambda is `return@cn_f<d>` (section 7.6), so `crossinline` changes no result (TGT5).
2. `noinline` on every other parameter whose Kotlin type is a function type or a nullable function type: a `Kept` parameter, a parameter whose type is an optional function type (the Canoa `x?: (a: A) => R`, printed `x: ((A') -> R')? = null`, and `x: ((a: A) => R)?`), also when its mode is `OnlyCalled`, a parameter with a default (section 5.5: `f: (A') -> R' = cn_default_<f>_<i>()`), an only-called parameter that the function names in another way (`_ = k`, printed `cnDiscard(k)`, or a conditional branch `if (c) k else j` or `j ?: k`), and every hidden parameter of section 5.6. Kotlin makes every parameter of a function type of an `inline fun` an inline parameter unless it is `noinline`. kotlinc 2.4.10 rejected an inline parameter that is stored, returned or passed to a function that is not inline ("illegal usage of inline parameter ... Add 'noinline' modifier"), a nullable one, also with `crossinline` ("inline parameter ... cannot be nullable"), and a `crossinline` parameter passed to a `noinline` parameter of another `inline fun`. The same functions with `noinline` compiled and ran under the TEST3 flags, `largest` of section 16.2 among them. A hidden parameter is a function value that the caller made, and the generic code passes it on to other functions (`cnArrIncludes(out, x, cn_p0_eq)` in section 5.6), so it is always `noinline`. kotlinc 2.4.10 and 2.2.21 crashed in the back end ("Couldn't inline method call") on a `crossinline` parameter with that default at a call that leaves it out, and compiled the same parameter with `noinline`. kotlinc 2.4.10 rejected `cnDiscard(k)`, `h(if (c) k else j)`, `h(j ?: k)` and `(if (c) k else j)(1L)` with a `crossinline` `k` ("illegal usage of inline parameter"), and compiled them with `noinline`. (CD-kotlin-33)

An `export` function, a method with `self` of an enum with a payload and a recursive function stay plain. kotlinc 2.4.10 rejected an `internal inline fun` that builds or reads a private record ("non-private inline function ... cannot access members of private class"), and warned, an error under `-Werror`, when it names a private type. A method with `self` of an enum with a payload is a member of a `sealed interface` (section 5.4), where kotlinc rejected `inline` ("'inline' modifier on virtual members is prohibited"). An `inline` member with no visibility modifier of a private `class`, of a private `enum class` and of a `companion object` compiled and ran. kotlinc rejected two `inline fun` that call each other ("inline cycle") and `::f` inside the `inline fun` `f` ("cannot be recursive"), and compiled a cycle through a plain `fun` (R5-076).

So an `inline fun` has at least one `crossinline` parameter. An `inline fun` with only `noinline` parameters gets the warning "expected performance impact from inlining is insignificant" from kotlinc 2.4.10, and `-Werror` makes it an error.

With the switch off, the function is a plain `fun` with no `crossinline` and no `noinline`: the plain form, which lands first (ROAD, rule 4). The functions of the runtime marked (i) in section 12.4 are `inline` in both forms, because their text is fixed (section 12.1). They count as `inline` for the rule above: a prelude function counts by its Kotlin form (TGT5). `largest` in the shared sample is an `inline fun` (section 16.2).

### 15.7 The file-level `@Suppress` list

Each module file, `cn_rec.kt`, `cn_test.kt` and each runtime file holds this line as the third line of its head (section 3.2):

```kotlin
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")
```

The list is fixed: the same eight names in this order in every file, so the head of a file does not change when a form comes or goes. TGT5 gives this list, so that a project can build with `-Werror` (TEST3). `../language/types-and-checking.md`, section 15, allows a generated file to turn off a warning that a target gives for a form that Canoa accepts.

| Name | The form that raises it | kotlinc 2.4.10 |
| --- | --- | --- |
| `UNCHECKED_CAST` | `x as T` for a type parameter `T`: a proved unwrap of a value of type `T?` (section 7.7, point 3), `vi as T` in a JSON reader (section 6.5), and the casts of the runtime (`t.value as T` in `cnAwait`) | reports it: "unchecked cast of 'T?' to 'T'" |
| `USELESS_CAST` | the `Payload` step `(<subject> as T.V).f` in an arm `is T.V`, where the smart cast of Kotlin already gives `T.V` (section 7.5), and the cast of a test, `(x as T) is T.V` (section 7.10) | does not report it under the TEST3 flags; at its default language version 2.4 it reports "no cast needed" |
| `NAME_SHADOWING` | `var n = n` at the start of a body that assigns a store-back parameter (section 5.5), and the `val` of a captured copy inside `run` (section 7.6, point 3) | does not report it |
| `REDUNDANT_ELSE_IN_WHEN` | the arm `else` of a `when` whose other arms already cover a sealed type, an `enum class` or `Boolean` (section 7.5, point 5) | reports it: "'when' is exhaustive so 'else' is redundant here" |
| `DUPLICATE_BRANCH_CONDITION_IN_WHEN` | an arm with a guard before an arm with the same condition (section 7.5, point 5) | does not report it |
| `DIVISION_BY_ZERO` | a division of `float` or `f32` by a literal zero, `x / 0.0` or `1.0 / 0.0`, whose result is an infinity or a NaN (NUM2; section 8, rule 6) | reports it: "division by zero" |

| `USELESS_IS_CHECK` | `is T.V` on a value that a smart cast of Kotlin already proves to be `T.V`: the arm `is T.V` of a `when` whose subject a test narrowed to `.V` (section 7.5), and the test `v is T.V` inside a branch that proves it | reports both: "check for instance is always 'true'"; kotlinc 2.2.21 reports the test and an arm of a `when` with `else` |
| `UNNECESSARY_NOT_NULL_ASSERTION` | a proved unwrap `x!!` of a value that a smart cast of Kotlin already proves not `null` (section 7.7) | does not report it under the TEST3 flags; at its default language version 2.4 it reports "unnecessary non-null assertion" |

The four names that kotlinc 2.4.10 does not report for these forms under the TEST3 flags stay in the list. At its default language version 2.4 it reports `USELESS_CAST` and `UNNECESSARY_NOT_NULL_ASSERTION`. The project compiles generated code with the Kotlin compiler of its own Gradle build, which can be another version, and a name that no form raises changes nothing. kotlinc 2.4.10 compiled every file of this chapter with this line under the TEST3 flags, with no warning. The shared sample of section 16 with this line also compiled with no warning at the default language version of kotlinc 2.4.10, and with kotlinc 2.2.21 under the TEST3 flags (R5-074).

### 15.8 Dropped values: `discard(...)`

A value that the program computes and does not use is the statement `Drop(e)`: `_ = e` (SYN16; `../toolchain/ir.md`, section 10.2.2), and the initializer of an unused local, or the value assigned to it, when it is not quiet (`../toolchain/ir.md`, section 11.3, step 12). Row 21 of `../toolchain/ir.md`, section 11.1, which writes a `Drop` for each operand before an expression of type `never`, is "yes" for Kotlin: the printer prints the code after `never` as it stands. kotlinc 2.4.10 gave no warning under the TEST3 flags for `log(describe(x), fail("q"))` followed by a statement, where `fail` returns `Nothing`. TGT5 sends a dropped value through `discard(...)`. On Kotlin that is the runtime function `cnDiscard` of the part `core`:

```kotlin
fun <T> cnDiscard(x: T) {}
```

`Drop(e)` is the statement `cnDiscard(<e>)` (section 7.1). A bare expression statement gives warnings: kotlinc 2.4.10 reported "expression is unused" for a statement that is a name, a literal or an `if` whose branches are names, and "lambda expression is never invoked" for a lambda. The same values passed to `cnDiscard` compiled with no warning under the TEST3 flags (R5-075). The call evaluates `e` once, in its place, and the JIT removes the empty call.

### 15.9 Coroutines only when async is used

A program and a test program use async by ASY6. The async forms are of two kinds (TGT5, TGT6):

1. `suspend fun` for an `async fn` and a `suspend` lambda for an `async` lambda: forms of the language, which need only the Kotlin standard library;
2. the runtime items of section 10 (`CnTask`, `cnSpawn`, `cnAwait`, `cnAll`, `cnSleep`, `cnLibEnter`) and the start functions `cnStartAsync` and `cnTestRunAsync` (sections 11.1 and 5.11). They are the parts `async` and `asynctest` of `cn_rt_async.kt`, the only text that imports kotlinx.coroutines (section 12.2).

`cn_rt_async.kt` is written when a printed file names one of its items (section 12.1, rule 2). A program or a test program that uses async always names one, and so does a library with a `spawn` or a `public async fn`, whose native entry calls `cnLibEnter()` (section 10, point 8). A build unit that names none needs no dependency on kotlinx.coroutines (section 2.3, point 10). When the project needs it and the manifest does not list it, `canoa check` reports the line of section 3.8, point 5. No compiler flag is needed: coroutines are stable in Kotlin 2.2, and the runtime uses no API that needs `@OptIn`.

### 15.10 The JVM and Android

The printed module files are the same for both platforms. Only the runtime and the project differ:

| Point | `targets.kotlin.platform = "jvm"` | `targets.kotlin.platform = "android"` |
| --- | --- | --- |
| `CN_ANDROID` (section 12.6) | `false` | `true` |
| the digits of a float | `Double.toString` of JDK 21 and later | the exact routine `cnShortestDigits`: the `Double.toString` of Android 14 does not give the shortest digits (lab L9, R1-054) |
| the floor | JDK 21, bytecode for JVM 21 (`-jvm-target 21`) | API 34 (TGT5, R1-046) |
| the Gradle wiring (section 3.8, point 4) | `kotlin.sourceSets.main.kotlin.srcDir(...)` | `addGeneratedSourceDirectory` of the variant API |
| `Dispatchers.Main` (section 10, point 8) | needs a module that provides a main dispatcher | the main thread, with `kotlinx-coroutines-android` |

The Unicode tables of both floors are 15.0 (G10, point 4). The suite of the Kotlin target runs the runtime text for `"android"` on the JVM too (TEST6); this chapter did so for the float text (section 12.6, point 3). No Android SDK and no device were available, so no build for Android was run: every Android point of this chapter is not verified here.

### 15.11 The package from `canoa.json`

`<base>` is the value of `targets.kotlin.package` in the root `canoa.json` (PRJ1, MOD5). The key is required for the Kotlin target. Each of its parts matches `[A-Za-z_][A-Za-z0-9_]*`, is not a hard keyword of Kotlin, and the first part is not `java` or `kotlin` (CD-cli-28 of `../toolchain/cli-and-projects.md`). So the printer writes `<base>` as it is, with no backticks:

1. the runtime files, `cn_rec.kt` and `cn_test.kt` are in the package `<base>` (section 3.1);
2. the module file of the module with the path `p` is in the package `<base>.<q>`, where `q` takes the parts of `p`, with a part that is a Kotlin keyword in backticks (section 3.1, rule 4; CD-kotlin-2);
3. each module file imports the runtime with `import <base>.*` (CD-kotlin-4), and each host function with `import <base>.<name>` (section 5.8, rule 1; CD-interop-2);
4. a module of a dependency takes `<base>` of the root `canoa.json` too, because the build unit takes every native name from the root (MOD5).

## 16. The shared sample

### 16.1 The Canoa text

The shared sample of the target chapters, the file `src/main/canoa/shapes.cn`:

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

The project file `canoa.json`:

```text
{
  "src": "src/main/canoa",
  "main": "shapes.cn",
  "targets": {
    "kotlin": { "package": "dev.example.app", "platform": "jvm", "out": "out" }
  }
}
```

### 16.2 The printed module file

The complete file `out/shapes.kt` that the printer writes for `shapes.cn`, with these switches of `../toolchain/ir.md`, section 3.3: `ownership`, `interval_proof`, `chain_nodes`, `builders`, `append_forms` and `kotlin_inline` on (their speed forms), and `primitive_lists`, `conservative_facts`, `tests` and `probe` off (the solved facts, and the plain form of the lists). The marks show it: the loop `for (item in items)` copies nothing and `n += 1L` in `cn_show_8` has no check, which needs the ownership pass and the interval analysis; `largest` takes no list factory, which `primitive_lists` on would add (`cn_p0_list`, with the argument `::ArrayList`; section 5.6):

```kotlin
// Generated by canoa from src/main/canoa/shapes.cn. Do not edit.
@file:JvmName("CnFile")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app.shapes

import dev.example.app.*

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

    // shapes.cn:16
    fun area(): Double {
        return when (this) {
            is Shape.Circle -> {
                val r: Double = (this as Shape.Circle).radius
                3.141592653589793 * r * r
            }
            is Shape.Rect -> {
                val w: Double = (this as Shape.Rect).width
                val h: Double = (this as Shape.Rect).height
                w * h
            }
            is Shape.Empty -> 0.0
        }
    }
}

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
class Item(var id: Long, var name: String, var shape: Shape, var tags: MutableList<String>, var note: String?) {
    override fun equals(other: Any?): Boolean = other is Item && cn_eq_Item(this, other)

    override fun hashCode(): Int {
        var h = 0
        h = 31 * h + id.hashCode()
        h = 31 * h + name.hashCode()
        h = 31 * h + (note?.hashCode() ?: 0)
        return h
    }

    fun cnIn() {
        cnIntIn(id)
    }
}

// shapes.cn:7
fun cn_copy_Item(x: Item): Item {
    return Item(x.id, x.name, x.shape, cn_copy_1(x.tags), x.note)
}

// shapes.cn:7
fun cn_eq_Item(a: Item, b: Item): Boolean {
    return a.id == b.id && a.name == b.name && cn_eq_Shape(a.shape, b.shape) && cn_eq_2(a.tags, b.tags) && cn_eq_3(a.note, b.note)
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

// shapes.cn:25
private inline fun <T> largest(items: MutableList<T>, crossinline size: (item: T) -> Double, noinline cn_p0_copy: (T) -> T): T? {
    var best: T? = null
    var bestSize: Double = -1.0
    for (item in items) {
        val s: Double = size(item)
        if (s > bestSize) {
            best = cn_p0_copy(item)
            bestSize = s
        }
    }
    return best
}

// shapes.cn:38
private fun rename(item: Item, name: String) {
    item.name = name
    item.tags.add("renamed")
}

// shapes.cn:43
private fun describe(item: Item): String {
    val note: String = item.note ?: "no note"
    return StringBuilder(71).append("#").append(item.id).append(" ").append(item.name).append(": ").also { cn_o -> cnAppendFloat(cn_o, item.shape.area()) }.append(" (").append(note).append(")").toString()
}

// shapes.cn:43
private fun cn_describe_into(cn_out: StringBuilder, item: Item) {
    val note: String = item.note ?: "no note"
    cn_out.append("#").append(item.id).append(" ").append(item.name).append(": ")
    cnAppendFloat(cn_out, item.shape.area())
    cn_out.append(" (").append(note).append(")")
    return
}

// shapes.cn:48
private fun check(item: Item): Result<Item, CnError> {
    if (item.id < 0L) {
        return Result.Err<Item, CnError>(CnError("Error", "negative id"))
    }
    return Result.Ok<Item, CnError>(cn_copy_Item(item))
}

// shapes.cn:55
private fun firstValid(items: MutableList<Item>): Result<String, CnError> {
    val first: Item = items.getOrNull(0) ?: return Result.Err<String, CnError>(CnError("Error", "empty"))
    val cn_t1: Result<Item, CnError> = check(first)
    if ((cn_t1 as Result<Item, CnError>) is Result.Err) {
        return Result.Err<String, CnError>((cn_t1 as Result.Err<Item, CnError>).error)
    }
    val item: Item = (cn_t1 as Result.Ok<Item, CnError>).value
    return Result.Ok<String, CnError>(describe(item))
}

// shapes.cn:61
fun main() {
    var items: MutableList<Item> = cnListFor<Item>(2).also { cn_items -> cn_items.add(Item(1L, "disc", Shape.Circle(2.0), ArrayList<String>(), null)); cn_items.add(Item(2L, "card", Shape.Rect(3.0, 4.5), cnListFor<String>(1).also { cn_items -> cn_items.add("flat"); }, "blue")); }
    rename(items[cnIndex(0L, items.size)], "wheel")
    var byTag: MutableMap<String, Long> = LinkedHashMap<String, Long>()
    for (item in items) {
        for (tag in item.tags) {
            byTag[tag] = cnIntAdd(byTag[tag] ?: 0L, 1L)
        }
    }
    val big: Item? = largest(items, { item: Item -> item.shape.area() }, ::cn_copy_Item)
    if (big != null) {
        cnPrint { cn_o -> cn_describe_into(cn_o, big!!) }
    }
    cnPrint { cn_o -> cn_show_8_into(cn_o, byTag) }
    when (val cn_v = firstValid(items)) {
        is Result.Ok -> {
            val text: String = (cn_v as Result.Ok<String, CnError>).value
            cnPrint { cn_o -> cn_o.append(text) }
        }
        is Result.Err -> {
            val error: CnError = (cn_v as Result.Err<String, CnError>).error
            cnPrint { cn_o -> cn_o.append("error: ").append(error.message) }
        }
    }
    when (val cn_v = firstValid(ArrayList<Item>())) {
        is Result.Ok -> {
            val text: String = (cn_v as Result.Ok<String, CnError>).value
            cnPrint { cn_o -> cn_o.append(text) }
        }
        is Result.Err -> {
            val error: CnError = (cn_v as Result.Err<String, CnError>).error
            cnPrint { cn_o -> cn_o.append("error: ").append(error.message) }
        }
    }
}

// shapes.cn:61
fun cnMain(args: Array<String>): Int = cnStart(args) {
    main()
    0L
}

// shapes.cn:7
private fun cn_copy_1(x: MutableList<String>): MutableList<String> {
    return ArrayList<String>(x)
}

// shapes.cn:7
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

// shapes.cn:7
private fun cn_eq_3(a: String?, b: String?): Boolean {
    if (a == null) {
        return b == null
    }
    if (b == null) {
        return false
    }
    return a!! == b!!
}

// shapes.cn:7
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

// shapes.cn:7
private fun cn_show_4_into(cn_out: StringBuilder, x: MutableList<String>) {
    cn_out.append("[")
    for ((i, e) in x.withIndex()) {
        if (i.toLong() > 0L) {
            cn_out.append(", ")
        }
        cn_out.append(cnQuote(e))
    }
    cn_out.append("]")
    return
}

// shapes.cn:79
private fun cn_show_8(x: MutableMap<String, Long>): String {
    val s: StringBuilder = StringBuilder()
    s.append("Map {")
    var n: Long = 0L
    for ((k, v) in x) {
        s.append(if (n == 0L) " " else ", ")
        n += 1L
        s.append(cnQuote(k)).append(": ").append(v)
    }
    s.append(if (n == 0L) "}" else " }")
    return s.toString()
}

// shapes.cn:79
private fun cn_show_8_into(cn_out: StringBuilder, x: MutableMap<String, Long>) {
    cn_out.append("Map {")
    var n: Long = 0L
    for ((k, v) in x) {
        cn_out.append(if (n == 0L) " " else ", ")
        n += 1L
        cn_out.append(cnQuote(k)).append(": ").append(v)
    }
    cn_out.append(if (n == 0L) "}" else " }")
    return
}
```

The parts of the file follow the sections of this chapter: the enum `Shape` with `area` inside it (sections 5.2 and 5.4) and its derived items (section 6), the record `Item` with `equals`, `hashCode` and `cnIn` (sections 5.1 and 5.10), the inline function `largest` with its hidden copy parameter (sections 5.6 and 15.6), the native `&` parameter of `rename` (section 7.12), the append form `cn_describe_into` (section 7.9), `try` in `firstValid` (section 7.8), `main` and the start function (section 11.1), and the structural items `cn_copy_1` to `cn_show_8_into` at the end of the file (section 6.4).

### 16.3 The host file

A program needs a JVM `main`. The project writes it by hand: the host file `host/Main.kt` calls the start function and ends the process with its status (section 11.1):

```kotlin
package dev.example.app

import dev.example.app.shapes.cnMain
import kotlin.system.exitProcess

fun main(args: Array<String>) {
    exitProcess(cnMain(args))
}
```

### 16.4 The runtime items that the sample uses

The printed file names items of the parts `core`, `num`, `text`, `error` and `entry`, so step 7 writes `out/cn_rt.kt` with the parts `platform`, `core`, `tuple`, `num`, `text`, `error` and `entry` (the closure of section 12.1; `text` needs `tuple`). Each written part is written whole. The runtime text is kept in the source tree of the Kotlin emitter; this chapter states its signatures and behavior. The golden suite compares the printed runtime with that copy. The block below shows the head and the items that the sample uses, directly or through another item, in file order; it is an excerpt, not the whole runtime file.

```kotlin
// Generated by canoa from canoa.json. Do not edit.
@file:JvmName("CnRt")
@file:Suppress("UNCHECKED_CAST", "USELESS_CAST", "NAME_SHADOWING", "REDUNDANT_ELSE_IN_WHEN", "DUPLICATE_BRANCH_CONDITION_IN_WHEN", "DIVISION_BY_ZERO", "USELESS_IS_CHECK", "UNNECESSARY_NOT_NULL_ASSERTION")

package dev.example.app

// ---- part platform ----
const val CN_ANDROID: Boolean = false

// ---- part core ----
class CnTrap(val line: String) : RuntimeException(line)

object CnState {
    @JvmField var underMain: Boolean = false
    @JvmField var terminal: Boolean = false
    @JvmField var testing: Boolean = false
    @JvmField var unobserved: Boolean = false
    @JvmField val isolate: java.util.concurrent.atomic.AtomicReference<Thread?> = java.util.concurrent.atomic.AtomicReference<Thread?>(null)
    @JvmField val buf: ByteArray = ByteArray(65536)
    @JvmField var len: Int = 0
    @JvmField var args: Array<String> = arrayOf()
    @JvmField var flushHook: (() -> Unit)? = null
    @JvmField var trapHook: ((String) -> Unit)? = null
}

fun cnTrap(text: String): Nothing = throw CnTrap(StringBuilder("canoa: trap: ").append(text).toString())

fun cnUnreachable(): Nothing = throw IllegalStateException("canoa: unreachable")

fun cnTrapLine(e: Throwable): String? = when (e) {
    is CnTrap -> e.line
    is VirtualMachineError -> null
    else -> "canoa: trap: foreign exception"
}

fun cnWrite(out: java.io.PrintStream, b: ByteArray, n: Int) {
    out.write(b, 0, n)
    out.flush()
}

fun cnErrLine(line: String) {
    val b = StringBuilder(line.length + 1).append(line).append('\n').toString().toByteArray(Charsets.UTF_8)
    cnWrite(System.err, b, b.size)
}

fun cnIsTerminal(): Boolean {
    val c = System.console() ?: return false
    return try {
        java.io.Console::class.java.getMethod("isTerminal").invoke(c) as Boolean
    } catch (e: NoSuchMethodException) {
        true
    }
}

fun cnWellFormed(v: String): String {
    var i = 0
    while (i < v.length) {
        if (Character.isSurrogate(v[i])) {
            if (Character.isHighSurrogate(v[i]) && i + 1 < v.length && Character.isLowSurrogate(v[i + 1])) { i += 2; continue }
            val sb = StringBuilder(v.length)
            sb.append(v, 0, i)
            while (i < v.length) {
                val c = v[i]
                if (Character.isHighSurrogate(c) && i + 1 < v.length && Character.isLowSurrogate(v[i + 1])) { sb.append(c).append(v[i + 1]); i += 2 }
                else { sb.append(if (Character.isSurrogate(c)) '�' else c); i += 1 }
            }
            return sb.toString()
        }
        i += 1
    }
    return v
}

fun cnMark(args: Array<String>) {
    val s = CnState
    s.underMain = true
    s.terminal = cnIsTerminal()
    s.isolate.set(Thread.currentThread())
    s.args = Array(args.size) { cnWellFormed(args[it]) }
}

fun cnStatus(v: Long): Int {
    if (v < 0L || v > 255L) cnTrap("conversion out of range")
    return v.toInt()
}

fun cnDie(e: Throwable): Nothing {
    if (e is kotlin.coroutines.cancellation.CancellationException) throw e
    val line = cnTrapLine(e)
    if (line != null) CnState.trapHook?.invoke(line)
    cnFlush()
    cnErrLine(line ?: e.toString())
    kotlin.system.exitProcess(70)
}

fun cnStart(args: Array<String>, body: () -> Long): Int {
    cnMark(args)
    val status = try {
        cnStatus(body())
    } catch (e: Throwable) {
        cnDie(e)
    }
    cnFlush()
    return status
}

inline fun cnPrint(f: (StringBuilder) -> Unit) {
    val sb = StringBuilder()
    f(sb)
    sb.append('\n')
    cnPut(sb.toString().toByteArray(Charsets.UTF_8))
}

fun cnPut(b: ByteArray) {
    val s = CnState
    if (!s.underMain || Thread.currentThread() !== s.isolate.get()) {
        cnWrite(System.out, b, b.size)
        return
    }
    if (s.len + b.size > s.buf.size) cnFlush()
    if (b.size > s.buf.size) {
        cnWrite(System.out, b, b.size)
        return
    }
    val empty = s.len == 0
    System.arraycopy(b, 0, s.buf, s.len, b.size)
    s.len += b.size
    if (s.terminal) {
        cnFlush()
    } else if (empty) {
        s.flushHook?.invoke()
    }
}

fun cnFlush() {
    val s = CnState
    if (s.len == 0 || Thread.currentThread() !== s.isolate.get()) return
    val n = s.len
    s.len = 0
    cnWrite(System.out, s.buf, n)
}

sealed interface Result<T, E> {
    class Ok<T, E>(@JvmField var value: T) : Result<T, E>

    class Err<T, E>(@JvmField var error: E) : Result<T, E>
}

// ---- part num ----
const val CN_INT_MAX: Long = 9007199254740991L

fun cnIntAdd(a: Long, b: Long): Long {
    val r = a + b
    if (r > CN_INT_MAX || r < -CN_INT_MAX) cnTrap("integer overflow")
    return r
}

fun cnIndex(i: Long, n: Int): Int {
    try {
        return java.util.Objects.checkIndex(i, n.toLong()).toInt()
    } catch (e: IndexOutOfBoundsException) {
        cnTrap("index out of range")
    }
}

fun cnIndex(i: Int, n: Int): Int {
    if (i < 0 || i >= n) cnTrap("index out of range")
    return i
}

fun cnFloatCompare(a: Double, b: Double): Long {
    if (a < b) return -1L
    if (a > b) return 1L
    if (a == b) return 0L
    val na = a != a
    val nb = b != b
    return if (na == nb) 0L else if (na) 1L else -1L
}

@JvmField val cnExactDigits: Boolean = CN_ANDROID || java.lang.Double.toString(Math.scalb(1.0, -44)).length > 21

fun cnAppendFloat(sb: StringBuilder, x: Double) {
    if (x == Math.rint(x) && Math.abs(x) < 9007199254740992.0) {
        sb.append(x.toLong())
        return
    }
    sb.append(cnFloatText(x))
}

fun cnFloatText(x: Double): String {
    if (x != x) return "NaN"
    if (x == 0.0) return "0"
    val a = Math.abs(x)
    if (a == Double.POSITIVE_INFINITY) return if (x > 0.0) "Infinity" else "-Infinity"
    if (a < 9007199254740992.0 && a == Math.rint(a)) return x.toLong().toString()
    val j = if (cnExactDigits) cnShortestDigits(a) else a.toString()
    val d = CharArray(j.length)
    var k = 0
    var n = 0
    var point = false
    var p = 0
    while (p < j.length) {
        val c = j[p]
        if (c == 'E') {
            n += j.substring(p + 1).toInt()
            break
        }
        if (c == '.') {
            point = true
        } else if (k == 0 && c == '0') {
            if (point) n--
        } else {
            d[k++] = c
            if (!point) n++
        }
        p++
    }
    while (k > 1 && d[k - 1] == '0') k--
    if (k == 2 && n < -300) {
        val exact = java.math.BigDecimal(a)
        var best: java.math.BigDecimal? = null
        var bestDigit = 0
        for (digit in (d[0] - '0')..(d[0] - '0' + 1)) {
            val c = java.math.BigDecimal(java.math.BigInteger.valueOf(digit.toLong()), 1 - n)
            if (c.toDouble() != a) continue
            val dist = c.subtract(exact).abs()
            if (best == null || dist < best) {
                best = dist
                bestDigit = digit
            }
        }
        if (best != null) {
            k = 1
            if (bestDigit == 10) {
                d[0] = '1'
                n++
            } else {
                d[0] = '0' + bestDigit
            }
        }
    }
    val sb = StringBuilder(k + 8)
    if (x < 0.0) sb.append('-')
    if (k <= n && n <= 21) {
        sb.append(d, 0, k)
        for (z in 0 until n - k) sb.append('0')
    } else if (0 < n && n <= 21) {
        sb.append(d, 0, n).append('.').append(d, n, k - n)
    } else if (-6 < n && n <= 0) {
        sb.append("0.")
        for (z in 0 until -n) sb.append('0')
        sb.append(d, 0, k)
    } else {
        sb.append(d[0])
        if (k > 1) sb.append('.').append(d, 1, k - 1)
        sb.append('e').append(if (n - 1 < 0) '-' else '+').append(Math.abs(n - 1))
    }
    return sb.toString()
}

fun cnShortestDigits(a: Double): String {
    val exact = java.math.BigDecimal(a)
    for (p in 1..17) {
        val down = exact.round(java.math.MathContext(p, java.math.RoundingMode.DOWN))
        val up = exact.round(java.math.MathContext(p, java.math.RoundingMode.UP))
        val okDown = down.toDouble() == a
        val okUp = up.toDouble() == a
        if (!okDown && !okUp) continue
        val side = if (okDown && okUp) exact.subtract(down).compareTo(up.subtract(exact)) else if (okDown) -1 else 1
        val pick = if (side < 0 || (side == 0 && !down.unscaledValue().testBit(0))) down else up
        val digits = pick.unscaledValue().toString()
        return StringBuilder("0.").append(digits).append('E').append(digits.length - pick.scale()).toString()
    }
    return a.toString()
}

// ---- part text ----
fun cnQuote(s: String): String {
    val sb = StringBuilder(s.length + 2)
    sb.append('"')
    for (c in s) {
        when (c) {
            '"' -> sb.append("\\\"")
            '\\' -> sb.append("\\\\")
            '\n' -> sb.append("\\n")
            '\r' -> sb.append("\\r")
            '\t' -> sb.append("\\t")
            else -> if (c < ' ') sb.append("\\u{").append(Integer.toHexString(c.code)).append('}') else sb.append(c)
        }
    }
    sb.append('"')
    return sb.toString()
}

// ---- part error ----
class CnError(@JvmField val name: String, @JvmField val message: String)

// ---- part entry ----
fun cnIntIn(x: Long): Long {
    if (x > CN_INT_MAX || x < -CN_INT_MAX) cnTrap("conversion out of range")
    return x
}
```

### 16.5 Commands and result

The run used the Kotlin compiler of the Gradle 9.8.1 distribution, by the recipe of `canoa/labs/number-tower/run.sh` without `-nowarn`, on OpenJDK 25.0.5.1:

```text
GLIB=$HOME/.gradle/wrapper/dists/gradle-9.8.1-bin/<hash>/gradle-9.8.1/lib
STDLIB=$GLIB/kotlin-stdlib-2.4.10.jar
KCP=$GLIB/kotlin-compiler-embeddable-2.4.10.jar:$STDLIB:$GLIB/kotlin-script-runtime-2.4.10.jar:$GLIB/kotlin-reflect-2.4.10.jar:$GLIB/kotlin-daemon-embeddable-2.4.10.jar:$GLIB/annotations-24.0.1.jar:$GLIB/kotlinx-coroutines-core-jvm-1.10.2.jar
java --enable-native-access=ALL-UNNAMED -cp "$KCP" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -cp "$STDLIB" \
  -language-version 2.2 -api-version 2.2 -Werror -jvm-target 21 \
  out/shapes.kt out/cn_rt.kt host/Main.kt -d classes
java -cp "classes:$STDLIB" dev.example.app.MainKt
```

Result:

1. kotlinc exits with 0 and gives no diagnostic. The JVM that runs the compiler prints four lines that start with `WARNING:` about `sun.misc.Unsafe::invokeCleaner`, which the jar reader of the compiler calls; they come from OpenJDK 25, not from kotlinc, and `-Werror` does not see them.
2. The program exits with the status 0, writes nothing to standard error, and writes exactly these four lines to standard output:

```text
#2 card: 13.5 (blue)
Map { "renamed": 1, "flat": 1 }
#1 wheel: 12.566370614359172 (no note)
error: empty
```

The same commands with `out/cn_rt.kt` replaced by the block of section 16.4 alone gave the same result: the block holds every item that the sample needs.

### 16.6 The other checks of this chapter

Every check ran with kotlinc 2.4.10 under the TEST3 flags, with kotlinx.coroutines 1.10.2 where the program uses async, and with the runtime parts of section 12 as written.

| Check | Result |
| --- | --- |
| each of the 23 parts of section 12.1 alone, with the closure of its column "Needs"; all parts together in both files; all parts with `CN_ANDROID = true` | exit 0, no diagnostic, in all 25 runs |
| the shared sample with the parts of section 16.4, and with the block of section 16.4 alone (sections 16.2 to 16.5) | exit 0, the four lines, status 0, nothing on standard error |
| the async sample of section 10 | `item 1 2 9` on standard output, `canoa: trap: bad input` on standard error, status 70 |
| the test program of section 5.11 | first run: `ok first`, `FAILED second: expected 3, got 2 at counter.cn:13`, `FAILED traps: trap: index out of range at counter.cn:16`, the trap line on standard error, status 70; with `fresh`: `ok fresh`, status 0; with `nope`: `canoa: unknown test nope` on standard error, status 2 |
| `stats` of section 8 | `6.5 6 13 -2147483636`, status 0; the second call: `canoa: trap: index out of range`, status 70 |
| `store.kt` of section 6.5 with the shared sample and the part `json` | exit 0, no diagnostic (compiled, not run) |
| the forms of section 13: one call of each row that has a form, except the JSON reader and the async rows | 46 lines with the values of `../language/prelude-and-std.md`, status 0 |
| the append form of `array.join` (section 13, row 181) for elements of `string`, `int`, `float`, `f32`, `char`, `bool`, `u8` and `u64`, and for an empty and a one-element array, as statements and inside `.also { cn_o -> ... }`, in the plain form and with `getAt` on `CnIntList` and `CnLongList` of the speed form; `compare` of `f32` (section 13, row 5) | no diagnostic; the same text as the value forms `joinToString`, `cnJoin` and `cnJoinChars`; `0`, `1`, `-1` and `0` for `-0.0` against `0.0`, a NaN against `1.0`, `1.0` against a NaN, and a NaN against a NaN; status 0 |
| the speed forms of section 13, rule 8, with the part `list` | the expected values, status 0 |
| the functions of the parts `text`, `array`, `map`, `sys`, `html`, `http` and `json` (the writer) on edge cases: `lines`, `split`, `slice`, `at`, `padStart`, `replaceAll`, `trim`, `html.escape`, `splice`, `Headers`, `json.encode`, `join`, `fromUtf8`, `range.step`, `sortBy`, `min`, `reduce`, `toFixed`, `parse` | the values of `../language/prelude-and-std.md` and `../language/numbers-and-text.md`, status 0 |
| the plain and the speed form of section 15.4 | `2 3 2`, status 0, in both |
| the float text of the JVM path against the exact routine (section 12.6, point 3) | the same 299,873 lines byte for byte (17 special values and 299,856 random values) |
| the sort of R1-064 (section 12.4, the part `array`, note 2) | 1,264 comparator calls for 200 elements, the same as `sortWith` |
| the flush hook of section 10, point 7: `a`, a sleep of 1.5 s, then `b`, with standard output into a pipe | with the hook: `a` after 0.06 s and `b` after 1.56 s; with the hook set to `null`: both after 1.56 s |
| the probes of sections 5.7 (`const val`), 15.2, 15.3, 15.6 (`crossinline` and `noinline`), 15.7 and 15.8, of rule 6 of section 13, and of `env.get` (section 12.4) | the results that those sections quote |

Not run: the bodies of the JSON reader (section 12.3), a build for Android (section 15.10), and the library case of section 10, point 8, on a JVM with a main dispatcher.

## 17. Index of the chapter decisions

Each row is a rule that closes a gap of the decisions and the foundation chapters. The text of the section named in the last column is the rule; this table only points to it.

| ID | Rule | Reason | Section |
| --- | --- | --- | --- |
| CD-kotlin-1 | The JVM bytecode target is `-jvm-target 21`, the JVM floor. | A build on a newer JDK still runs on JDK 21 (TGT5). | 2.1 |
| CD-kotlin-2 | The module path under the source folder of its package (the package name first for a module of a dependency), without its extension and with `-` written `_` in every part, gives the file `<out>/<p>.kt` and the package `<base>.<q>`; a part that is a hard keyword of Kotlin is written in backticks. | MOD5 fixes the package `<base>.<path>`, but not the file name and the escape of a part; the rule is injective. | 3.1 |
| CD-kotlin-3 | Every module file has `@file:JvmName("CnFile")`. | Without it a user type `ShapesKt` clashes with the JVM class of `shapes.kt`; the reserved prefix keeps `CnFile` apart from every user type. | 3.2 |
| CD-kotlin-4 | A module file imports the runtime with `import <base>.*`. | A star import has a lower priority than a declaration of the module and a higher one than the default imports, so no runtime name hides a user name, and the runtime `Result` hides `kotlin.Result`. | 3.2 |
| CD-kotlin-5 | `Private` is `private`; `Export` and `Public` have no modifier. | An `inline fun` is always private (TGT5), so no `Export` function needs `internal`; a test stays `internal` (CD-kotlin-7). | 3.3 |
| CD-kotlin-6 | A user name that is equal to a fixed Kotlin name of section 3.5 is written `cn_<name>`, also a field, a method, a static function, a variant and a type parameter; this covers `Result` and `Integer`. A `public` top-level declaration, a field, a method, a static function or a variant of a `public` type, or a parameter of a `public` function, with such a name is the error `kotlin-reserved-name`. | A declaration of the package hides a default import and the star import, so a user type `List` would capture every printed `List<...>`. Inside a class a member hides a fixed name for the methods: a method `run(f)` took the printed `run { ... }`. | 3.5 |
| CD-kotlin-7 | A test is the `internal` function `cn_test_<index>`, and the start function of a test program is `cnTestMain`. | The test file of step 7 calls the tests from another package; the start function follows the camel case of `cnMain` (CD-execution-8). | 3.6, 5.11, 11.5 |
| CD-kotlin-8 | Only the class of a record or variant whose type is `Equatable` and has no type parameter gets `equals`, through `cn_eq_T`, and `hashCode`, over the fields whose native hash follows Canoa equality. | JVM collections and native code call these members; a generic class cannot reach the equality of its type arguments; `Double.hashCode` differs for `0.0` and `-0.0`. | 5.1 |
| CD-kotlin-9 | Inside Canoa code every array, map and set has the mutable Kotlin type; the read-only types appear only at the native boundary. | Any array value then passes to any array parameter with no conversion, and an `&` collection of native code changes in place. | 4 |
| CD-kotlin-10 | A generic enum gives its type parameters to every variant class, with no variance; a variant with no payload of a generic enum is a class with no property. | An `object` takes no type parameter, and a `var` payload field (TYP3) cannot have an `out` type. | 5.2 |
| CD-kotlin-11 | A function with `self` or `&self` is a member function; a function without `self` is a member of the `companion object`, called as `T.f(...)`. | Kotlin has no static function; TGT5 does not fix the form of an `impl`. | 5.4 |
| CD-kotlin-12 | A method that assigns a store-back `self` starts with `var self = this` and returns the new value or a holder. | Kotlin cannot assign `this`. | 5.4 |
| CD-kotlin-13 | A method or a static function with the name of a member of `Any` or `java.lang.Object`, and a method of an `enum class` with the name of a member of `java.lang.Enum`, is written `cn_<name>`, and so is a variant `entries`, `name` or `ordinal` of an `enum class` and a variant `Companion`; on a `public` type it is the error `kotlin-reserved-name`. | It would meet that member. | 5.2, 5.4 |
| CD-kotlin-14 | The access to a lazy top-level name `x` is the top-level function `cn_get_x()`, which gives the cell after its first use; the value is `cn_get_x().value`. | Another module reaches the cell through one name (note 51; `../toolchain/ir.md`, section 12.5). | 5.7 |
| CD-kotlin-15 | In a `--debug` build every plain `let` gets accessors that test the thread, and each lazy cell is made with the check on; the text of a use stays the same. | The thread check of FFI10 then covers every use, and no use depends on the build mode. | 5.7 |
| CD-kotlin-16 | `cnError(e)` throws `e` again when it is a `CnTrap` or a `CancellationException`, and else makes the `CnError` with the name and the message of section 11.4. | The two tests of `../language/interop.md`, section 3.7, rules 3 and 4, stand in one place (note 10). | 5.8, 11.4 |
| CD-kotlin-17 | The native entry of a `public` function converts read-only collections (`cnListIn`, `cnMapIn`, `cnSetIn`), checks each parameter, calls the body `cn_b_<name>` and turns a foreign exception into a trap (`cnEntryTrap`); a class whose fields need checks gets the member `cnIn()`. | `../language/interop.md`, section 9.4, asks for the entry conversion, and no cast makes a read-only Kotlin collection mutable. | 5.10 |
| CD-kotlin-18 | A JSON reader reports a missing field and a `kind` that names no variant with `failMember`, which gives the path of the member; `findKind()` keeps every other error of `kind`. | `../language/prelude-and-std.md`, section 17.6, and STD3 rule 7 give these errors the path of the member, while `Fail` keeps the path of the object. | 6.5 |
| CD-kotlin-19 | A guard on an arm whose pattern binds no name is a Kotlin 2.2 guard condition, printed as it stands; a guard on an arm whose pattern binds a name reaches the printer as the labeled block of row 24; an arm with alternatives and a guard is one arm for each alternative. | Kotlin declares no pattern name before a guard condition, and Canoa makes the bindings of an arm before its guard (SYN3; `../toolchain/ir.md`, section 4.7); a printer does not rewrite the guard (TGT7). Kotlin allows no guard on an arm with more than one condition. | 7.5 |
| CD-kotlin-20 | An assignment `p = v` to a native `&` binding (`MutRepr::Native`: a record, an array, a map, a set, a `TextWriter`) writes the value into the object, through `cn_v`; for an `&s: string` (`MutRepr::Builder`) it is `setLength(0)` and `append`. | A Kotlin parameter cannot be assigned, and the caller must see the new value in its own object. | 7.3, 7.12 |
| CD-kotlin-21 | `Labeled` is `run cn_l<n>@{ ... }`, and a `Break` of its label is `return@cn_l<n>`. | Kotlin has no labeled block; `run` is inline, so `return`, `break` and `continue` keep their meaning. | 7.1 |
| CD-kotlin-22 | Lowering hoists the stored parts of a `Spawn` into temporaries `cn_t<n>` (`../toolchain/ir.md`, section 9.5). | A Kotlin lambda reads a variable when it runs, but a task takes its arguments at the `spawn` (`../language/execution.md`, sections 7.3 and 7.9). | 10 |
| CD-kotlin-23 | A loop `for (&x of xs)` over a row 7 element type copies the element into a `var` and writes it back in a `finally`. | Every exit of the body stores the element: its end, `continue`, `break` and `return` (VAL6). | 7.4 |
| CD-kotlin-24 | The index of an `entries()` loop is the `Int` index of `withIndex()`, read as a `Counter32` counter. | An array has at most 2^31 - 1 elements (TYP5), so no `Long` counter is needed. | 7.4 |
| CD-kotlin-25 | A lambda whose body is not one `return` has the label `cn_f<d>`, where `d` counts the lambdas around it in its item. | A `return` inside a nested lambda names its own lambda. | 7.6 |
| CD-kotlin-26 | A `Keeping` lambda with a capture of the mode `Store(Copy(...))` other than `Store(Copy(FrozenCapture))` is printed inside `run`, with one `val` copy for each such capture; the other capture modes print nothing. | A Kotlin lambda captures variables, not values. | 7.6 |
| CD-kotlin-27 | A `Counter32` header converts each bound and the step with `.toInt()`, writes a literal as an `Int` literal and `xs.length` as `xs.size`; every other read of the counter is `i.toLong()`. | The header never writes `.toLong().toInt()`, and an index takes the `Int` overload of `cnIndex`. | 7.4 |
| CD-kotlin-28 | A JSON item of a named type of another module has the span of the node of this file that first needs it. | A span is a range of one file (`../toolchain/ir.md`, section 4.1). | 6.5 |
| CD-kotlin-29 | The record and enum types of `std` are runtime classes `Cn<Name>`, with all their derived functions in the runtime, the JSON writer and reader included. | `std` has no module file (CD-architecture-53); TGT6 puts the derived functions of a type of a declaration file in the runtime. | 6.7, 12.3, 12.4 |
| CD-kotlin-30 | The native append forms are `cnHtmlEscapeInto`, `cnAppendFixed`, and for `join` the index loop over `xs` with the scratch index `cn_i<n>` (section 13, row 181); `string(x)` in an append position appends its parts. | CD-prelude-6 names the keys that have an append form, but not their Kotlin text. | 12.4, 13 |
| CD-kotlin-31 | `cnArrSlice` takes both ends as `Long`: a left-out start is `0L`, a left-out end `9007199254740991L`, an end of type `int?` is `(b ?: 9007199254740991L)`; a left-out `deleteCount` of `splice` is `9007199254740991L`. | Each function has one signature and no `Long?` crosses the call, by the rule of CD-numtext-21. | 12.4, 13 |
| CD-kotlin-32 | The speed forms of the list classes are those of the table of section 15.4: `L.lit(...)`, `L()`, `L.of(x)`, `getAt` and `setAt` only after a tested or proved index, `push`, the counter loop over `size`, and the factory `::L`. A list class stands only at the top of a place; a function value with a parameter of a list class is a lambda that converts with `of`, and an `&` argument from inside another type is stored back before the call. | TGT5 gives the classes but not each printed form; each form keeps the result of the plain form; conflict C15, answer (c), keeps a list inside another type a `MutableList<T'>`. | 15.4 |
| CD-kotlin-33 | In an `inline fun`, each inline parameter of `../toolchain/ir.md`, section 4.5, rule 6 (mode `OnlyCalled`, a function type that is not optional, no default, named only as a callee or a whole argument) is `crossinline`, and every other parameter of a function type or of a nullable function type, hidden parameters included, is `noinline`. | kotlinc rejects a function-typed parameter without `noinline` that is stored, returned, passed to a plain function or to a `noinline` parameter, given to `cnDiscard`, used as a branch of `if` or `?:`, or nullable, and its back end crashes on a `crossinline` parameter with a call default that a call leaves out. | 5.5, 15.6 |
| CD-kotlin-34 | A plain `const` is a `const val` only when its type is `int`, `float`, `bool` or `string` and its initializer is one `Lit`, or `-` before a number `Lit`; every other plain `const` is a top-level `val`; a `string` literal has at most 21845 UTF-16 code units. | The Kotlin forms of the operators of SYN8 can call the runtime (`cnIntPow`, `cnStrCompare`, `Math.pow`), and kotlinc rejects a call in the initializer of a `const val`; a JVM class file holds a constant string in at most 65535 bytes. | 5.7 |
| CD-kotlin-35 | A module that declares a type with a member named like a type that the module declares or imports names that type `cn_t_<Name>`, by an import with `as`. | Inside a Kotlin class the nested class hides the outer one, and a payload type named like its variant is common. A qualified name could meet a local with the name of the package. | 5.2 |
| CD-kotlin-36 | A property whose accessor has the JVM name of another accessor or of a member function of its class is a `@JvmField var`. | kotlinc rejects the clash; a renamed property would change the native API. | 5.1 |
| CD-kotlin-37 | A template as a value whose parts are texts and variables builds its text in the buffer of `cnText`, which the isolate keeps; the next call drops a buffer of more than 1,024 units. | A builder for each text is most of the garbage of a program that makes many short texts: the workload state-machine used 1.105 times the memory of the hand-written program, and 1.05 with the buffer. STR4 keeps the append chain. | 7.9 |
| CD-kotlin-38 | A temporary whose first value has a list class has that class. | As a `MutableList<Long>` it boxed each element of a loop: tree-leaves took 1.44 times the time of the hand-written program, and 0.86 with the class. | 15.4 |
| CD-kotlin-39 | A module calls an imported name that is a hard keyword of Kotlin `cn_u_<name>`, by an import with `as`. | kotlinc accepts an alias in backticks and then does not find it; without `as` two imports could have one name. | 3.4 |
| CD-kotlin-40 | An append to a string of module state writes into a buffer of its cell, and the next read stores the text. | A Kotlin string never changes, so `n` appends to a top-level `let` built the whole text `n` times. | 5.7 |
| CD-kotlin-41 | The runtime on disk holds the hidden functions of the plain types when the build unit has a generic `public` function, and the text functions give a `String`. | Only a native caller names them, so the rule "written when a module names it" left them out, and no Kotlin host could call such a function by the table of section 5.6. | 5.6, 12.1 |
| CD-kotlin-42 | An array literal of 1 to 8 elements fills a list with exact room, one `add` for each element; a longer one is `mutableListOf`. | `mutableListOf(a, b)` makes three arrays and a wrapper for one list. The workload json-encode, with one such list in each record, used 1.39 times the memory of the hand-written program, and 1.10 with this form. A runtime function with `vararg` still makes one array more, and gave 1.37. | 7.10 |
| CD-kotlin-43 | A body of more than 60000 estimated bytes of code is printed in parts: its long array literals and its runs of statements go to functions of private objects after the items. A smaller body keeps its text. | A JVM method holds at most 65535 bytes, and the other targets accept such a program. | 5.5 |
| CD-kotlin-44 | An unwrap of a variable that Kotlin knows to be `null` names the type of the value: `(x as T?)!!`. | The smart cast to `Nothing?` made kotlinc refuse valid programs, such as `x?.join("/")` below `if (x == null)`. | 7.7 |

## 18. Problems in the decisions and chapters

This chapter follows each text below as far as it can. Each item names the place, what this chapter does, and a proposal.

1. **The inner text of a type parameter.** Settled by ruling R5-015: `Display` names two text functions, and the inner text of a type parameter calls the hidden `cn_p<i>_inner` (sections 5.6 and 6.6).
2. Resolved by R5-073: the Kotlin runtime declares neither name (TGT5, TGT6).
3. **MOD5 and the fixed Kotlin names.** Answered by MOD5 (R5-033).
4. **The check of a field whose type is a type parameter.** Settled by ruling R5-043: the 0.1 part is the generic member `cnIn(cn_f0, ...)` of section 5.10, and the hidden check function for a type parameter of the boundary function is a ROAD [next] item (FFI9, rule 5).
5. **The path of `missing field`.** Settled by ruling R5-045.
6. **The Kotlin form of a `float` hole.** Answered (ruling R5-021): `../language/numbers-and-text.md`, section 11.1 writes `e` for a `float` hole and `e.toDouble()` for an `f32` hole, and its section 6, rule 8 gives the rule for every conversion.
7. **The temporaries of a spawn.** Settled by ruling R5-027: lowering hoists the stored parts of each `Spawn` on every target, by the row of `../toolchain/ir.md`, section 9.5 (section 10; CD-kotlin-22).
8. **The span of a made item for a type of another file.** Closed by R5-118: `../toolchain/ir.md`, section 4.1, rule 6 gives the span of the first use in this file.
9. **Where the items of a `std` type live.** Settled by ruling R5-046: the runtime holds every derived function of a type of a declaration file, its JSON items included.
10. **The name of the test start function.** Resolved by the table in `../language/execution.md`, section 3.5 (R5-103).
11. **`env.get` and a value that is not Unicode.** Settled by ruling R5-044.
12. Resolved by R5-074: TGT5 names the eight names.
13. **When a library uses async.** Settled by ruling R5-028: a library has no "uses async" (ASY6), and `cn_rt_async.kt` follows the names rule of sections 10 and 12.1 (TGT6).
14. Resolved by R5-075.
15. **The numbers of the structural items of the shared sample.** **Settled** (R5-054). TOOL12 and `../toolchain/ir.md`, section 8.2, say that lowering numbers the structural items on the IR that every target shares, JSON items included, and that `legalize` keeps every number. The four target chapters print `cn_show_8`.
16. Resolved by R5-076.
17. Resolved by R5-077.
