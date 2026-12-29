# Reaching the targets

This chapter is the normative text for the target-level forms of Canoa: `extern`, raw target text, foreign imports, foreign TypeScript values, `#if`, attributes, the boundary between generated code and hand-written native code, the thread rule, and `canoa check --compile`. It makes the decisions FFI1 to FFI11, SYN13, ERR5 and the parts of MOD2, MOD5, TGT2, VAL4 and TOOL11 that touch the boundary exact enough to implement.

The chapter is about stage [0.1]. A rule that belongs to a later stage carries the tag [next] or [later]; section 14 lists these rules.

Other chapters hold the neighbouring rules:

- `grammar.md`: the lexical rules and the grammar of every form named here.
- `types-and-checking.md`: configurations and configuration sets (section 2.4 there), the internal type `{foreign}` (section 4.10 there), the join (section 5.3 there), and the names of the checker errors that this chapter uses (`foreign-needs-type`, `missing-in-configuration`, `boundary-type`, ...).
- `diagnostics.md`: the code of each diagnostic (the CN4xxx codes of this chapter).
- `values-and-ownership.md`: places, stores, the ownership pass and the `&` mapping of VAL6.
- `execution.md`: traps, the start function `cn_main`, tasks, foreign failures (section 6.5 there).
- `../targets/*.md`: the mapping of every construct and the runtime of each target.
- `../toolchain/architecture.md`: the pipeline and the span maps.
- `../toolchain/ir.md`: the IR, lowering, `legalize` and the printers.
- `../toolchain/npm-and-vite.md`: the declaration mirror and the Vite plugin.

## Contents

1. [Terms](#1-terms)
2. [The three levels](#2-the-three-levels)
3. [`extern fn` and `extern type`](#3-extern-fn-and-extern-type)
4. [Raw target text](#4-raw-target-text)
5. [Foreign imports](#5-foreign-imports)
6. [Foreign TypeScript values](#6-foreign-typescript-values)
7. [`#if`](#7-if)
8. [Attributes](#8-attributes)
9. [The boundary](#9-the-boundary)
10. [Native code calls Canoa](#10-native-code-calls-canoa)
11. [The thread rule](#11-the-thread-rule)
12. [`canoa check --compile`](#12-canoa-check---compile)
13. [Diagnostics of this chapter](#13-diagnostics-of-this-chapter)
14. [Later stages](#14-later-stages)
15. [Chapter decisions](#15-chapter-decisions)

## 1. Terms

**Target.** One of `ts`, `rust`, `swift`, `kotlin`. A package lists its targets in `canoa.json` (PRJ1).

**Build unit.** The set of modules that one native build compiles together: the modules of one package and of its dependency packages (PRJ4). A build unit has one runtime copy (TGT6).

**Host project.** The native project (Vite, Cargo, SwiftPM or Xcode, Gradle) that holds the build unit (G7).

**Native code.** Code that a person writes in a target language: host files, raw text, attributes, and the code of native libraries.

**Host file.** A hand-written source file of the host project that implements host-form `extern fn`s (section 3.2).

**Generated code.** Code that the compiler prints from Canoa sources.

**Raw text.** Target text inside a Canoa file (section 4). The compiler prints it and does not read it.

**Foreign import.** An `import` whose specifier starts with `ts:`, `rust:`, `swift:` or `kotlin:` (section 5).

**Foreign value.** A value whose type Canoa does not know: a name from a `ts:` import, and every result of an operation on a foreign value (FFI5a; section 6).

**Foreign type.** A native type that has a Canoa name through `extern type` (TYP12). A value of a foreign type is not a foreign value: Canoa knows its type.

**Configuration.** The facts of one build that a condition of `#if` can test: the target, the platform (on Swift and Rust: the system), and `debug` (section 7.2). The **configuration set** of a declaration, a statement or a use is the set of configurations in which it exists (section 7.3; `types-and-checking.md`, section 2.4).

**Boundary.** The set of places where a value passes between generated code and native code: the parameters and the result of an `extern fn`, the parameters and the result of a `public` function, and the parameters and the result of a function value that one side gives to the other.

**Native signature.** The signature that native code sees at the boundary, in the syntax of the target (FFI9; section 9).

**Check line.** A line of generated code, or a private function that is never called, that only exists so that the target compiler compares a hand-written host function with the native signature of its `extern fn` (FFI2; section 3.4).

**Span map.** For each generated file, the sorted list of (byte range in the output, byte range in the source, the mark "made by the compiler") of TOOL11.

**Entry conversion.** The work that generated code does on a value that enters Canoa from native code (section 9.4).

**Store.** A binding, an assignment, a field or element of a literal, an owned argument, `return`, a spread or a capture that stores a value (VAL4). A store moves, aliases or copies.

## 2. The three levels

Canoa has three levels of code (G5, FFI1):

| Level | What it is | How a reader sees it in the source |
| --- | --- | --- |
| 1. Portable code | Canoa code with one meaning on every target (G1). | No mark. |
| 2. Typed target code | Code that reaches one target through declared types: `extern fn`, `extern type`, a foreign import, a foreign value, `#if`. | The word `extern`; an import specifier with a target prefix (`ts:`, `rust:`, `swift:`, `kotlin:`); `#if`. A foreign value is a name from a `ts:` import, so its import line marks it. |
| 3. Raw target code | Target text that Canoa prints and does not read: the text of an inline `extern fn`, a top-level raw block, the text of an attribute. | A target tag followed by a fence of backticks (`` ts`...` ``); an attribute `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)`. |

Rules:

1. Every level 2 and level 3 form is marked by its spelling. No form of level 1 reaches a target in another way (FFI1).
2. What a target can do, a Canoa project can do at one of the three levels (G5). When no form of level 2 or 3 fits, the work goes into a host file (section 3.2).
3. Only `tsc` and the other target compilers check level 3 text (FFI3, FFI11). The checker of Canoa checks level 1 and the Canoa side of level 2.

A reader finds every place where portability ends with one search: the words `extern` and `#if`, the four prefixes, the four tags.

## 3. `extern fn` and `extern type`

### 3.1 The two forms

An `extern fn` declares a function that is written in a target language (FFI2). It has two forms.

**Host form.** The declaration has no body. The function is written by hand in a host file, one time for each target of the build unit.

```canoa
extern fn deviceName(): string
extern fn share(title: string, tags: string[]): bool
```

**Inline form.** The declaration has a body of raw entries. Each entry is a target tag and one native expression in a fence (section 4.1).

```canoa
extern fn nowMs(): int {
  ts`Date.now()`
  kotlin`System.currentTimeMillis()`
}
```

Rules of the inline body:

1. An entry is a tag (`ts`, `rust`, `swift`, `kotlin`) followed at once by a fence. No white space stands between the tag and the fence: a tag followed by spaces or tabs and a fence on one line is still one raw text token, with the error `raw-tag-space` of the lexer, whose safe fix removes the white space (`grammar.md`, section 3.8, rule 6). White space and line ends separate entries. (CD-interop-1)
2. A body has at most one entry for each target; a second entry for the same target is an error. (CD-interop-1)
3. The body holds only entries. A comment between entries is legal.
4. A target of the build unit with no entry uses the host form for that declaration (FFI2). So one declaration can be inline on two targets and hosted on the other two.

A third form, the **file form**, names the file that holds the function (section 3.11).

`extern` can carry `export` or `public`, as any function can: `export extern fn ...`, `public extern fn ...` (MOD2). The name of an `extern fn` follows the rules of every other name (MOD5).

### 3.2 The host form: where the hand-written function lives

For each target of the build unit that has no inline entry, a host function must exist. Its name and native signature follow FFI9 (section 9) and MOD5.

| Target | Where the host function lives | Its name | How generated code reaches it |
| --- | --- | --- | --- |
| TypeScript | `<src>/host.ts`, where `<src>` is the source folder of the package that is the build unit (PRJ1) | the Canoa name (`deviceName`) | one `import { deviceName } from "<specifier>";` in each generated module that calls it, also when another module declares the `extern fn`. The specifier is the relative path from the generated module to `<src>/host.ts`, or `virtual:canoa/host` from a module of a dependency package under Vite and the Bun loader (`../targets/typescript.md`, section 3.2; CD-interop-2) |
| Rust | the module `crate::host` of the user's crate; the user declares it (`mod host;` in the crate root file that includes the generated tree: `src/lib.rs` in the templates, `../toolchain/cli-and-projects.md`, section 10.3; never `src/main.rs` of a package that also has `src/lib.rs`, because that file is a second crate (PRJ2)) | `snake_case` (`device_name`), `pub` or `pub(crate)` | the full path `crate::host::device_name` at every call |
| Swift | a top-level function in the Swift module of `canoa.json` (`targets.swift.module`) | `camelCase` (`deviceName`), no argument labels: `func deviceName()`; with parameters `func share(_ title: String, _ tags: [String])` | the plain name; the host file and the generated files are one Swift module |
| Kotlin | a top-level function in the Kotlin package `targets.kotlin.package` of `canoa.json` | `camelCase` (`deviceName`) | one `import <package>.<name>` line in each generated file that calls it (CD-interop-2) |

Rules:

1. The name of a host-form `extern fn` is unique in a build unit (FFI2). Two modules that declare a host-form `extern fn` with one name are an error, also when both have the same signature.
2. A host-form `extern fn` of a dependency package is implemented by the host files of the build unit that compiles it (FFI2). A library package has no host files of its own (PRJ4). It brings native code in files that its modules import by a relative path (section 5.1, rules 4 and 7), or [next] that an `extern fn` names (section 3.11).
3. A host file is the user's file. The compiler never writes, moves or deletes it (G7, PRJ6).
4. A host file may import Canoa modules and call `public` functions (section 10). In TypeScript this makes an import cycle between `host.ts` and the generated module; the cycle is safe, because no top-level expression of a generated module names an import (MOD8, VAL8).
5. A host function may carry any native isolation, visibility or attribute that keeps the check line legal. In Swift a host function may be `@MainActor` or `nonisolated`: every generated caller of an `extern fn` is `@MainActor` (ASY3), so both compile.
6. **Other modules and exports.** A module reaches a host function by the row of its target, also when another module declares the `extern fn`. With `Result<T, Error>` it calls the wrapper `cn_x_<name>` of the declaring module instead (section 3.7). In TypeScript, the module that declares an `export` or `public` host-form `extern fn` exports it by its Canoa name. Without `Result` the line is `export { deviceName } from "./host.ts";`, among its re-exports. With `Result<T, Error>` it is `export { cn_x_readSetting as readSetting };`, among the export lines at the end of the file (`../targets/typescript.md`, section 3.6, part 7). Its declaration mirror has the same line. So a TypeScript file finds the name in the declaring module (FFI8), and a re-export (MOD1) of a host-form `extern fn` names the declaring module, as every re-export does. Rust, Swift and Kotlin print nothing for these exports.

### 3.3 The inline form: the generated function

For a target with an inline entry, the compiler writes a real native function (FFI2):

- its name is the native name of the declaration (MOD5);
- its parameters have the declared names, converted by MOD5, and the native types of FFI9;
- its result has the native type of FFI9;
- its body returns the value of the native expression, after the entry conversion of rule 4 when the result type needs one.

The result `int` needs the entry conversion (section 9.4; FFI2), so the table shows it:

| Target | Generated function (`extern fn nowMs(): int`) |
| --- | --- |
| TypeScript | `function nowMs(): number { const cn_v = (Date.now()); return Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap(); }` |
| Rust | `fn now_ms() -> i64 { cn_rt::int_in({ std::time::... }) }` (the text is the block `{ text }`, inside the conversion) |
| Swift | `@MainActor func nowMs() -> Int { cnIntIn(Int(Date().timeIntervalSince1970 * 1000)) }` (the function is always `@MainActor`, ASY3) |
| Kotlin | `private fun nowMs(): Long = cnIntIn(System.currentTimeMillis())` (the expression body `= text`, inside the conversion) |

For a result type whose entry conversion is empty on the target (section 9.4, rule 2; for example `string` or `bool`), the body is the plain form of FFI2: `return (text);`, `{ text }`, `= text`.

Rules:

1. The text is one native expression (FFI2). Statements go into a host function or into a top-level raw block (section 4.2), and the expression calls them.
2. The parameters of the `extern fn` are native variables with their Canoa names, converted by MOD5. In Rust the parameter `firstName` is `first_name` inside the text. There are no holes: `${...}` inside raw text is native text (FFI3).
3. The visibility of the generated function follows the declaration: private, `export` or `public` (MOD2).
4. When the result needs an entry conversion (section 9.4), the generated function applies it to the value of the text, so the generated function is the border. In TypeScript the body is then `const cn_v = (text); return <conversion of cn_v>;`, and when the result needs no conversion it is `return (text);` as FFI2 writes it. In an `extern async fn` the TypeScript body is `const cn_v = await (text); return <conversion of cn_v>;` (section 9.4, the awaited value). On Rust, Swift and Kotlin the conversion wraps the expression: `cn_rt::int_in({ text })`, `cnIntIn(text)`, `= cnIntIn(text)`. (FFI2)
5. An inline `extern fn` whose result is `Result<T, Error>` gets the catch of ERR5 inside the generated function (section 3.7).
6. An error of the target compiler in the generated function, outside the text, is reported at the name of the `extern fn` (FFI2, FFI11; section 12.3). The measured TypeScript cases are: TS2322 at `cn_v + 0` for a text of the wrong type, TS18048 at `cn_v` in `cn_v + 0` for a text that may be `undefined`, and TS2322 at `return` in the plain body (`tsc` 5.9.3, 6.0.3 and 7.0.2). Rust, Swift and Kotlin report such an error inside the text.

### 3.4 The call and the check line

**The call.** Generated code calls an `extern fn` directly, as it calls any function (FFI2):

- inline form: the generated function;
- host form: the host function, with the native name of the table in section 3.2.

The arguments follow the native signature of FFI9: a read-only `string` is `&str` in Rust, a read-only array is `&[T]`, and so on. The result of a host-form call goes through the entry conversion of section 9.4 at the call site (FFI2). Under `cn_main`, before each call of an `extern fn`, the runtime writes the buffer of `print` out when it holds bytes, so that the bytes of `print` come before what the host function or the inline text writes (STR7); `../toolchain/ir.md` gives the IR form of this write.

**The check line.** For each host-form `extern fn` the compiler writes one check line, or one check function, in the generated file of the declaring module, for each target that uses the host form (FFI2). The check line names the host function and the native function type of FFI9; the Swift check function calls the host function as a generated call does (the table). So a missing or different host function is an error of the target compiler at the `extern` line (FFI11; section 12.3). The generated calls of that function can fail as well, each at its Canoa call. In TypeScript a host function with fewer parameters passes `satisfies`, and only its calls fail (TS2554; rule 8).

| Target | Form | Example for `extern fn share(title: string, tags: string[]): bool` |
| --- | --- | --- |
| TypeScript | `name satisfies <function type>`, inside one function of the module that is never called: `export function cn_check(): void { ... }`. The function holds the check lines of all host-form externs of the module, in source order. | `export function cn_check(): void { share satisfies (title: string, tags: readonly string[]) => boolean; }` |
| Rust | `const _: <fn pointer type> = crate::host::<name>;` at the top of the module. | `const _: fn(&str, &[String]) -> bool = crate::host::share;` |
| Swift | one private `@MainActor` function `cn_check_<name>` for each host-form extern, never called (FFI2). Its parameters `cn_0`, `cn_1`, ... have the native types of FFI9, and its result type is the native result type. Its body is `return` and the call of the host function, as a generated call writes it. | `@MainActor private func cn_check_share(_ cn_0: String, _ cn_1: [String]) -> Bool { return share(cn_0, cn_1) }` |
| Kotlin | a typed private constant named `cn_check_<name>`, at the top level of the file. | `private val cn_check_share: (String, List<String>) -> Boolean = ::share` |

Rules:

1. In TypeScript the parameter names in the function type are the Canoa names.
2. In TypeScript the function `cn_check` is exported with the written result type `void`, so `noUnusedLocals` and `isolatedDeclarations` (TEST3) accept it (FFI2). No top-level expression of the module names an import (MOD8).
3. In Rust a function pointer type cannot express an async function, a host error type that is chosen by the host, or a generic function. For an `extern async fn`, for an `extern fn` whose result is `Result<T, Error>`, and for a generic `extern fn`, the check line is one private function that is never called and that calls the host function (CD-interop-4):
   - async: `async fn cn_check_load_note(id: i64) -> Option<String> { crate::host::load_note(id).await }`;
   - `Result<T, Error>`: `fn cn_check_read_setting(key: &str) -> Result<String, String> { crate::host::read_setting(key).map_err(|cn_e| cn_e.to_string()) }` (this also checks `E: Display`; the closure parameter carries the reserved prefix, TGT7);
   - generic: `fn cn_check_first<T: Clone>(xs: &[T]) -> Option<T> { crate::host::first(xs) }`.
   The generated root module carries `#[allow(dead_code)]` (TGT3), so the function gives no warning.
4. In Kotlin the name `cn_check_<name>` uses the Canoa name of the declaration. A `suspend` host function is checked with a `suspend` function type: `private val cn_check_loadNote: suspend (Long) -> String? = ::loadNote`. (CD-interop-5)
5. In Swift the check function has the effects of FFI9: it is `async` for an `extern async fn` and `throws` for the result `Result<T, Error>` (ERR5). The call in its body has `await`, `try` and `&` where a generated call has them: `@MainActor private func cn_check_loadNote(_ cn_0: Int) async -> String? { return await loadNote(cn_0) }`, `@MainActor private func cn_check_readSetting(_ cn_0: String) throws -> String { return try readSetting(cn_0) }`, and for an `&` parameter `@MainActor private func cn_check_bump(_ cn_0: inout Point) { return bump(&cn_0) }`. The parameter names `cn_0`, `cn_1`, ... never hide the host function (FFI2). A host function with argument labels, with another number of parameters, with other parameter types or with another result is an error at the check function. The `return` also checks a `void` extern: a host function with a result is the error "unexpected non-void return value in void function", also when it is `@discardableResult`. A host function that is not `async` for an `extern async fn`, or that does not throw for a `Result<T, Error>` extern, gives the warning "no 'async' operations occur within 'await' expression" or "no calls to throwing functions occur within 'try' expression" at the check function, and the warning is reported at the `extern fn` (section 12.3). The generated call of such a host function still works.
6. A generic `extern fn` is checked with its type parameters and the hidden functions of TYP13 (section 9.2, the row "type parameter"). TypeScript writes a generic function type in the `satisfies` line: `first satisfies <T>(xs: readonly T[], cn_p0_copy: (v: T) => T) => T | undefined;`. Kotlin has no generic function values, so there the check is one private generic function that is never called and that calls the host function, as on Rust (CD-interop-4). On Swift the check function of the table takes the type parameters (FFI2). The two forms:
   - Swift: `@MainActor private func cn_check_first<T>(_ cn_0: [T]) -> T? { return first(cn_0) }`;
   - Kotlin: `private fun <T> cn_check_first(xs: List<T>, cn_p0_copy: (T) -> T, cn_p0_list: () -> MutableList<T>): T? = first(xs, cn_p0_copy, cn_p0_list)` (`private suspend fun` for an `extern async fn`).
   The name is `cn_check_` and the native name of the declaration (MOD5). The hidden parameters have the names of section 9.2, note 4.
7. An inline form has no check line: the generated function is real code, and the target compiler checks its text in place.
8. A TypeScript host function with fewer parameters than the native signature passes `satisfies`. Each generated call of it is the error TS2554 at its Canoa call (section 12.3; `tsc` 7.0.2).

All forms of this table compile under the settings of TEST3: TypeScript 7.0.2, Rust 1.100.1 with `-D warnings`, Swift 6.4.2 with `-warnings-as-errors` with and without `-default-isolation MainActor`, Kotlin 2.2 language version with `-Werror` (run for this chapter; see section 3.5). With a matching host function, the Swift check functions of rules 5 and 6 (plain, `void`, `async`, `throws`, `inout`, function-typed and generic) give no warning under the same Swift settings (measured for ruling R1-017).

### 3.5 A complete sample on four targets

The module `src/device.cn` of a package with the four targets:

```canoa
import "swift:Foundation"

extern fn deviceName(): string
extern fn share(title: string, tags: string[]): bool
extern fn nowMs(): int {
  ts`Date.now()`
  rust`std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)`
  swift`Int(Date().timeIntervalSince1970 * 1000)`
  kotlin`System.currentTimeMillis()`
}

export fn greeting(): string {
  const tags = ["canoa", "demo"]
  if (share(deviceName(), tags)) {
    return `${deviceName()} at ${nowMs()}`
  }
  return deviceName()
}
```

`deviceName` and `share` use the host form on every target. `nowMs` is inline on every target.

**The hand-written host functions.**

```ts
// src/host.ts (TypeScript)
export function deviceName(): string { return navigator.userAgent; }
export function share(title: string, tags: readonly string[]): boolean { return title !== "" && tags.length > 0; }
```

```rust
// src/host.rs (Rust; `mod host;` in src/lib.rs)
pub fn device_name() -> String { "linux".to_string() }
pub fn share(title: &str, tags: &[String]) -> bool { !title.is_empty() && !tags.is_empty() }
```

```swift
// Sources/AppCore/Host.swift (Swift, module AppCore)
func deviceName() -> String { "mac" }
@MainActor func share(_ title: String, _ tags: [String]) -> Bool { !title.isEmpty && !tags.isEmpty }
```

```kotlin
// src/main/kotlin/dev/example/app/Host.kt (Kotlin, package dev.example.app)
package dev.example.app
fun deviceName(): String = "android"
fun share(title: String, tags: List<String>): Boolean = title.isNotEmpty() && tags.isNotEmpty()
```

**The generated code** (abridged to the lines that concern `extern`, without the write of the `print` buffer before each call of an `extern fn` (section 3.4) and without the append form of `greeting`; the text of a template and the names of runtime functions are fixed by the target chapters):

```ts
// Generated by canoa from src/device.cn. Do not edit.
import { cn_convTrap } from "virtual:canoa/runtime";
import { deviceName, share } from "./host.ts";

function nowMs(): number {
  const cn_v = (Date.now());
  return Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap();
}

export function greeting(): string {
  const tags: string[] = ["canoa", "demo"];
  if (share(deviceName(), tags)) {
    return `${deviceName()} at ${nowMs()}`;
  }
  return deviceName();
}

export function cn_check(): void {
  deviceName satisfies () => string;
  share satisfies (title: string, tags: readonly string[]) => boolean;
}
```

```rust
// in `pub mod device { ... }` of the generated tree (TGT3)
const _: fn() -> String = crate::host::device_name;
const _: fn(&str, &[String]) -> bool = crate::host::share;

fn now_ms() -> i64 { cn_rt::int_in({ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }) }

pub(crate) fn greeting() -> String {
    let tags: Vec<String> = vec!["canoa".to_string(), "demo".to_string()];
    if crate::host::share(&crate::host::device_name(), &tags) {
        return {
            let mut cn_s1 = String::with_capacity(36);
            cn_s1.push_str(&crate::host::device_name());
            cn_s1.push_str(" at ");
            cn_rt::write_int(&mut cn_s1, now_ms());
            cn_s1
        };
    }
    return crate::host::device_name();
}
```

```swift
// Sources/AppCore/Generated/device.cn.swift
import Foundation

@MainActor private func cn_check_deviceName() -> String { return deviceName() }
@MainActor private func cn_check_share(_ cn_0: String, _ cn_1: [String]) -> Bool { return share(cn_0, cn_1) }

@MainActor func nowMs() -> Int { cnIntIn(Int(Date().timeIntervalSince1970 * 1000)) }

@MainActor func greeting() -> String {
    let tags: [String] = ["canoa", "demo"]
    if share(deviceName(), tags) {
        return "\(deviceName()) at \(nowMs())"   // the template form of TGT4 in real output
    }
    return deviceName()
}
```

```kotlin
// package dev.example.app.device
import dev.example.app.deviceName
import dev.example.app.share

private val cn_check_deviceName: () -> String = ::deviceName
private val cn_check_share: (String, List<String>) -> Boolean = ::share

private fun nowMs(): Long = cnIntIn(System.currentTimeMillis())

fun greeting(): String {
    val tags: MutableList<String> = cnListFor<String>(2).also { cn_items -> cn_items.add("canoa"); cn_items.add("demo"); }
    if (share(deviceName(), tags)) {
        return StringBuilder(36).append(deviceName()).append(" at ").append(nowMs()).toString()
    }
    return deviceName()
}
```

`greeting` is `@MainActor` on Swift, because it calls an `extern fn` (ASY3). The four forms were compiled and run for this chapter (TypeScript 7.0.2 with every setting of TEST3; rustc 1.100.1 with `-D warnings`; swiftc 6.4.2 with `-swift-version 6 -warnings-as-errors`, with and without `-default-isolation MainActor`; Kotlin with `-language-version 2.2 -Werror`). The Swift check functions have the form of section 3.4, which was measured with the same Swift settings for ruling R1-017.

### 3.6 `extern async fn`

`extern async fn` declares an async function of the target (FFI2). A call needs `await` or `spawn`, as for every async function (ASY1).

```canoa
extern async fn loadNote(id: int): string?
```

| Target | Host function | Check line | Inline form |
| --- | --- | --- | --- |
| TypeScript | `export async function loadNote(id: number): Promise<string \| undefined>` (any function that returns a `Promise`) | `loadNote satisfies (id: number) => Promise<string \| undefined>;` | `async function loadNote(id: number): Promise<string \| undefined> { const cn_v = await (text); return cn_v ?? undefined; }`; the text may contain `await` |
| Rust | `pub async fn load_note(id: i64) -> Option<String>`, or a `fn` that returns `impl Future<Output = Option<String>>` | `async fn cn_check_load_note(id: i64) -> Option<String> { crate::host::load_note(id).await }` | `async fn load_note(id: i64) -> Option<String> { text }`; the text may contain `.await` |
| Swift | `func loadNote(_ id: Int) async -> String?` | `@MainActor private func cn_check_loadNote(_ cn_0: Int) async -> String? { return await loadNote(cn_0) }` | `@MainActor func loadNote(_ id: Int) async -> String? { text }`; the text may contain `await` |
| Kotlin | `suspend fun loadNote(id: Long): String?` | `private val cn_check_loadNote: suspend (Long) -> String? = ::loadNote` | `private suspend fun loadNote(id: Long): String? = text` |

Rules:

1. The future of a Rust host function need not be `Send`: Canoa async code runs on a current-thread runtime (ASY3, FFI10).
2. A Kotlin host `suspend` function must not change the dispatcher for the code that resumes Canoa: it returns on the dispatcher of the isolate (FFI10). It may switch inside with `withContext`, which returns to the caller's dispatcher.
3. A host function must not complete its future, promise or continuation on another thread in a way that resumes Canoa code there. Swift checks this through the isolation of the caller; on the other targets it is a rule for the host (section 11).
4. The entry conversion of section 9.4 applies to the awaited value (FFI2). The TypeScript inline form of the table passes for a text that is a promise, for a text that holds `await`, and for a plain value. The old form `return (text) ?? undefined;` was TS2322 at `return` for a text that is a promise of `string | null` (`tsc` 7.0.2).

### 3.7 An `extern fn` that returns `Result<T, Error>`

A foreign function that can fail is an `extern fn` whose declared result type is exactly `Result<T, Error>`, with the prelude type `Error` (ERR5). Only then the emitter writes a catch. For any other result type no catch is written, and a foreign exception is a trap (rule 6 below).

```canoa
extern fn readSetting(key: string): Result<string, Error>
```

The host function has the native result type of the table, not `Result`:

| Target | Host function | What generated code writes |
| --- | --- | --- |
| TypeScript | `export function readSetting(key: string): string` (it can throw) | `try { return Ok(readSetting(key)); } catch (cn_e) { if (cn_isTrap(cn_e) \|\| cn_isLimit(cn_e)) throw cn_e; return Err(cn_error(cn_e)); }` |
| Rust | `pub fn read_setting(key: &str) -> Result<String, E>` with `E: Display` | `crate::host::read_setting(key).map_err(cn_rt::error_in)`; a panic is a trap |
| Swift | `func readSetting(_ key: String) throws -> String` | `do { return .ok(try readSetting(key)) } catch { return .err(CnError(error)) }` (`try await` when async) |
| Kotlin | `fun readSetting(key: String): String` (it can throw) | `try { Ok(readSetting(key)) } catch (cn_e: Exception) { if (cn_e is CancellationException \|\| cn_e is CnTrap) throw cn_e; Err(cnError(cn_e)) }` |

`Ok(...)`, `Err(...)`, `.ok`, `.err` stand for the native forms of the `Result` variants of each target chapter. The caught value is `cn_e`: a name that a printed form adds in its own scope carries the reserved prefix (ERR5; TGT7, ID3).

Rules:

1. **Where the catch stands.** For the inline form the catch is inside the generated function, around the text. For the host form the compiler writes one wrapper function in the declaring module, named `cn_x_<name>` with the native name rules of MOD5 (`cn_x_readSetting`, `cn_x_read_setting`), that holds the call and the catch; every call of the `extern fn` calls the wrapper. The wrapper has the visibility of its `extern fn` (private, `export` or `public`, MOD2), as the generated function of the inline form has (section 3.3, rule 3), so a call from another module can name it. In Swift the generated function of the inline form writes `try` before the text, unless the text starts with its own `try`. (CD-interop-6)
2. **The check line** checks the host function against the native type of the table: `readSetting satisfies (key: string) => string` in TypeScript, `@MainActor private func cn_check_readSetting(_ cn_0: String) throws -> String { return try readSetting(cn_0) }` in Swift, the private check function of section 3.4 in Rust.
3. **A trap is not caught.** A trap that crosses the foreign frames stays a trap (ERR5): TypeScript tests `cn_isTrap(cn_e)`, Kotlin tests `CnTrap`, Rust does not catch a panic, Swift cannot unwind a trap (ERR3, point 5). A limit (G10, point 8) is not caught either: TypeScript tests `cn_isLimit(cn_e)`, and the Kotlin catch of `Exception` never takes a `VirtualMachineError` (ERR3, point 3).
4. **Kotlin cancellation.** A `CancellationException` is thrown again, so that the cancellation of a coroutine is not turned into an `Err` (ERR5).
5. **The value `Error`.** `Error` is the opaque prelude type of a failure, with the read-only properties `name` and `message` (ERR5; `prelude-and-std.md`, section 12.2). The runtime function that makes it from a native failure is `cn_error(e)` in TypeScript, `cn_rt::error_in(e)` in Rust, `CnError(error)` in Swift and `cnError(e)` in Kotlin. Each one takes the `name` from the native type name of the failure (ERR5) and the `message` from the text of the failure. The exact rule of each target belongs to the runtime of its target chapter (`../targets/*.md`); `execution.md`, section 6.5, refers to this rule. (CD-interop-7) The `name` comes from outside the program and differs between targets (ERR5; G10, point 11).
6. **A foreign exception that is not caught is a trap** with the line `canoa: trap: foreign exception` (ERR2, ERR5). This holds for an `extern fn` whose result is not `Result<T, Error>`, for a call on a foreign value (section 6), and for a host function that panics in Rust. The runtime turns such a failure into that trap only at `cn_main` (ERR3, point 1), at a boundary (a task, a request handler, a test; ERR3, point 3) and in the native entry of a `public` function (section 10.1), where the caller gets `CnTrap`. A lambda given to foreign code and an `export` function that a TypeScript file calls (CD-interop-45) pass it on unchanged, so on TypeScript and Kotlin the catch of an outer `extern fn` with `Result` can take it as an `Err` (ERR5; G10, point 11).
7. **The entry conversion of `T`.** When `T` needs the entry conversion (section 9.4), the wrapper `cn_x_<name>` and the generated function of the inline form convert the value that becomes `Ok`, inside the catch. For `extern fn readCount(key: string): Result<int, Error>` the forms are: TypeScript `try { return Ok(<conversion of readCount(key)>); } catch ...` (`../targets/typescript.md`, section 5.7, rule 7); Rust `crate::host::read_count(key).map(cn_rt::int_in).map_err(cn_rt::error_in)`; Swift `do { return .ok(cnIntIn(try readCount(key))) } catch ...`; Kotlin `try { Result.Ok<Long, CnError>(cnIntIn(readCount(key))) } catch ...`. A failed check is a trap, so the catch passes it on (rule 3). (Measured for R5-039 with rustc 1.100.1, swiftc 6.4.2 and kotlinc 2.4.10.)

### 3.8 Parameters, effects and generic externs

1. **Parameters.** A parameter of an `extern fn` is read-only or `&` (FFI2). There is no owned parameter: the native function copies what it keeps (FFI9, rule 2).
2. **Function parameters.** A parameter of function type is assumed to be kept (FFI2, VAL7). So a lambda written as its argument is a lambda value, and its type on Swift is `@escaping @MainActor (A) -> R` (FFI9). Such a parameter has no `&` (section 10.1, rule 12).
3. **Effects.** For ownership an `extern fn` may read and write all shared state (FFI2, MOD7). Its call is `unknown` (MOD7). So a view of a shared variable does not live across the call (VAL7, VAL8), and an `&` argument that is a shared variable is copied in and copied out (VAL6).
4. **Swift isolation.** A function that calls an `extern fn` of either form, itself or through a function that it calls, is `@MainActor` on Swift (ASY3).
5. **Generic externs.** An `extern fn` may have type parameters. It always takes the copy function of every type parameter (TYP13): in TypeScript and Kotlin a hidden parameter after the declared ones, in Rust the bound `T: Clone`, in Swift nothing. In Kotlin it also takes the list factory of every type parameter (TYP13). The host function declares them; section 9.2 gives the native types. No constraint of its type parameters names `Json` (section 10.1, rule 13).
6. **Default values.** A parameter of an `extern fn` may have a default value. The default is always passed at the call (`legalize`, TGT7), so the host function declares every parameter and no native default. (CD-interop-8)
7. **No rest parameter and no pattern parameter.** An `extern fn` has no rest parameter `...xs: T[]`; the declaration writes `xs: T[]` and callers pass an array. A parameter of an `extern fn` is a name, not a pattern (`{ a, b }: T`, `_: T`), because its native signature needs the name. That signature is the host function, or the function that the compiler writes around inline text (FFI2, FFI9; SYN1). (CD-interop-8)
8. **No place in an `impl`.** An `extern fn` stands at the top level or in a top-level `#if`. In an `impl` it is the error `extern-in-impl`: the host form names a top-level native function, and the receiver has no name in a raw text. A function of the `impl` calls a top-level `extern fn`. (CD-interop-50)

### 3.9 Where an extern exists

An `extern fn` or `extern type` that must not exist on a target is declared inside `#if` (FFI2). Each declaration has its configuration set (section 7.3). A use outside that set, on a configured target, is the normal error `missing-in-configuration` of `canoa check` ("`hapticTap` does not exist on target `rust`"). There is no other "unavailable" rule.

```canoa
#if (swift && ios) {
  import "swift:UIKit"
  extern fn hapticTap() { swift`UIImpactFeedbackGenerator(style: .light).impactOccurred()` }
}

export fn saved() {
  #if (swift && ios) {
    hapticTap()
  }
}
```

### 3.10 `extern type`

`extern type` gives a Canoa name to a native type (FFI2, TYP12):

```canoa
extern type View { ts`HTMLElement` swift`UIView` kotlin`android.view.View` }
```

The entry `` kotlin`android.view.View` `` names its package by its path, and the rule "needs the host project" of MOD4 does not read raw text (section 4.2, rule 8). So for `canoa test` with the Kotlin target, the module needs a foreign import of the package, and the entry names the imported name (MOD4): `import { View as AndroidView } from "kotlin:android.view"` and the entry `` kotlin`AndroidView` ``. Then `canoa test` lists the module as "needs the host project" on Kotlin. The import renames the name with `as` (section 5.1, rule 1), because `View` is already the name of the `extern type`, and one scope holds one declaration of a name (`types-and-checking.md`, section 3.1).

Rules:

1. The body holds raw entries, with the rules of section 3.1. Each entry is a native type expression of its target. A name from a foreign import of the same module may stand in it (FFI4).
2. A use of the type on a configured target with no entry is an error of `canoa check` (FFI2). A use inside an `#if` branch counts only for the configurations of the branch.
3. A value of an `extern type` is a reference with identity: a second binding names the same native object (TYP12). It has no copy function, no derived equality, no order, no text and no `Json` (FFI2, TYP7).
4. The native type fits TYP12: any object type in TypeScript and Kotlin; a class, an actor or an immutable value in Swift; a `Clone` type with handle meaning in Rust, and the emitter writes `.clone()` for a second holder.
5. The generated code declares a native alias for the Canoa name, so that the native signatures of section 9 can name it (CD-interop-9):

   | Target | Generated declaration for `extern type View` |
   | --- | --- |
   | TypeScript | `type View = HTMLElement;` (`export type` when the declaration is `export` or `public`) |
   | Rust | `type View = <entry>;` (`pub type` when `public`) |
   | Swift | `typealias View = UIView` (`public typealias` when `public`) |
   | Kotlin | `typealias View = android.view.View` at the top level of the file (Kotlin forbids a nested alias) |

6. A value of an `extern type` is not a foreign value (TYP12). Canoa code uses it through `extern fn`s. In TypeScript it may also be given to a foreign operation as an argument, and a foreign value may become a value of an `extern type` at a conversion position (section 6.4); the conversion is the identity, and `tsc` checks it.
7. An `extern type` is the way to put a TypeScript library type into the signature of an exported declaration in 0.1 (FFI5a, point 9).
8. An `extern type` has no type parameters in 0.1. (CD-interop-10)
9. **Cycles.** Canoa has no weak reference in 0.1 (TYP12). A reference cycle can pass through native objects: two native objects that hold each other, or a native object that keeps a Canoa function value that captures the object (a lambda that an `extern fn` stores). The no-cycle rule of VAL7 does not cover such a cycle. Rust and Swift never free it, and TypeScript and Kotlin free it: only the memory use differs (G10, point 1). Host code breaks the cycle with native means: an `extern fn` that drops the stored function value, or a weak reference inside host code. A weak reference to a value of an `extern type` is [later] (section 14).

### 3.11 The file form

An `extern fn` can name the hand-written file that holds its function (FFI2). After the signature it has `from` and a path with no extension:

```canoa
extern fn changedAt(path: string): Result<int, Error> from "./changeAt"
```

Each target finds the function by rules that this chapter already has. The table is for a declaration in `src/file.cn`:

| Target | File | Function | How generated code reaches it |
| --- | --- | --- | --- |
| TypeScript | `src/changeAt.ts` | `export function changedAt` | an `import` from the file, with the specifier of section 5.1, rule 4 |
| Rust | `src/change_at.rs` | `pub fn changed_at` | the full path `crate::cn_native_change_at::changed_at` |
| Swift | `src/ChangeAt.swift` | `func changedAt`, not `private` | the plain name |
| Kotlin | `src/ChangeAt.kt` | `fun changedAt` | an `import` from the package that the file declares |

So the declaration above replaces four foreign imports and four raw entries. It is for a function that has one name and one signature on every target. A foreign import stays the form for a native package, because its names differ between the targets (section 5), and a raw entry stays the short form for one expression.

Rules (CD-interop-54):

1. **The path** starts with `./` or `../` and is relative to the folder of the Canoa source file. It has no target prefix and does not end in `.ts`, `.rs`, `.swift`, `.kt`, `.cn` or `.canoa`. Another path is the error `extern-file-path`. A path that leaves the source folder of the package is the error `import-leaves-source`.
2. **The file.** For each target that the declaration uses the file form on, the compiler writes the last part of the path in the file style of the target language and adds the extension. TypeScript takes the name as written, because its projects use several styles, and adds `.ts`. Rust uses snake case with `.rs`, as MOD5 does for a function, and a `-` or a space counts as a `_`. Swift and Kotlin join the words at `-`, `_` and spaces, each with a first capital letter, and add `.swift` or `.kt`. The folders of the path stay as written. When the folder has no file with exactly this name, another spelling of it is also right: case, `_`, `-` and spaces do not count in a file name. So `./changeAt`, `./ChangeAt`, `./change_at`, `./Change_at`, `./change-at` and `./change at` all name `changeAt.rs`, `Change-At.rs` or `change_at.rs`. If several files match and none has exactly the name, the first one in the order of the names is used. The compiler compares the names that the folder lists, and generated code uses the name on the disk, so one path names the same files on every system. The extension and the folders must match exactly, and an import with a target prefix (section 5.1) still names one exact file. A target that the project does not configure, or that an `#if` around the declaration leaves out, needs no file. A file that does not exist is the error `module-not-found` at the path, and the message names the target and the file. The build takes the file as section 5.1, rules 4 and 7 say: it imports a TypeScript file from its place and copies the file of the other targets. Several declarations and foreign imports that name one file give one copy.
3. **The function** has the native name (MOD5) and the native signature (FFI9) of the declaration, as a host function has. It cannot be renamed. The compiler does not read the file to find it.
4. **With raw entries.** A body of raw entries can follow the path. On a target with an entry the declaration uses the inline form, and the compiler does not look for the file of that target. On every other target it uses the file form, never the host form.

   ```canoa
   extern fn nowMs(): int from "./clock" { ts`Date.now()` }
   ```

5. **Everything else is the host form,** with the named file in the place of the host file: the check line (section 3.4), `extern async fn` (section 3.6), the wrapper for `Result<T, Error>` (section 3.7), the parameters (section 3.8), the entry conversion at the call (section 9.4), the exports and the calls from other modules (section 3.2, rule 6), and the error for an attribute on a target with no entry (section 8).
6. **Names.** Section 3.2, rule 1 does not hold for the file form: two modules can declare one name, because each declaration names its file. On Swift all files of a build unit are one module, so two native functions with one name and one signature are an error of `swiftc`.
7. **In a dependency package** the file form works as in the root package, because the file belongs to the package that declares it. Section 3.2, rule 2 is only for the host form.
8. **The host project.** For the rule "needs the host project" of MOD4, the file form counts as a foreign import with a relative specifier on each target that uses it. So `canoa run` and `canoa test` run a module with a file form on Rust, Swift and Kotlin, and on TypeScript when the platform is `node`.

## 4. Raw target text

### 4.1 Fences

Raw text has two places in 0.1 (FFI3):

- the native expression of an inline `extern fn` or the native type of an `extern type` entry (sections 3.3 and 3.10);
- a top-level raw block (section 4.2).

The lexical rule (FFI3; `grammar.md` holds the token):

1. A raw text starts with a target tag (`ts`, `rust`, `swift`, `kotlin`) followed at once by an opening fence: a maximal run of n backticks, n ≥ 1.
2. It ends at the next maximal run of exactly n backticks. A run of another length inside the text is part of the text.
3. Nothing inside is an escape or a hole. `\` and `${` are native text.
4. The text between the fences is printed byte for byte. No white space is removed. (CD-interop-11)
5. A raw text with no closing fence before the end of the file is a syntax error at the opening fence. The parser then treats the rest of the file as the raw text and still returns a tree (TOOL6).
6. The lexer makes a raw text token wherever a word that is exactly `ts`, `rust`, `swift` or `kotlin` is followed at once by a backtick, outside a string, a template, a comment and the text of an attribute (section 8). It does not look at the context. A tag followed by spaces or tabs and then a backtick, all on one line, is still one raw text token, with the error `raw-tag-space` (`grammar.md`, section 3.8, rule 6). The parser accepts the token only as an entry of an `extern fn` or `extern type` body and as a top-level raw block (also inside a top-level `#if` branch); anywhere else it is the error `raw-text-place` of `grammar.md`, section 3.8: "Raw text stands in an `extern` body or at the top level of a module. Raw expressions and raw statements are [later]." Canoa has no tagged template, so no legal program loses a meaning by this rule. (CD-interop-42)

A text that holds backticks uses a longer fence. A TypeScript template literal inside an inline entry:

```canoa
extern fn label(name: string): string { ts`` `Hi ${name}` `` }
```

The text is `` `Hi ${name}` `` with one space on each side; white space at the ends of an expression changes nothing in any target language.

### 4.2 Top-level raw blocks

A top-level raw block is a tag and a fence at the top level of a module. It holds native declarations for that one target (FFI3).

````canoa
ts```
function clamp01(x: number): number {
  return Math.min(1, Math.max(0, x));
}
```

extern fn opacity(level: float): float { ts`clamp01(level)` }
````

Rules:

1. The block is printed into the generated file of its module, for its target only, after the imports of that file and before the generated declarations, in source order (FFI3). (The order of raw blocks among themselves is source order; the generated declarations follow them.)
2. Imports are never written in raw text: a raw block that needs a native module uses a foreign import (section 5), and the compiler writes the import (FFI3).
3. Where the text lands on each target (CD-interop-12):

   | Target | Place |
   | --- | --- |
   | TypeScript | the generated module, at module scope |
   | Rust | inside the `mod` of the module in the generated tree (TGT3), so a raw item is `crate::canoa::<path>::<item>` and generated code of the module names it directly |
   | Swift | the generated file of the module, at file scope; the Swift module is one name space, so a raw declaration is visible to the whole module |
   | Kotlin | the generated file of the module, after the `import` lines; it is in the package of the module (MOD5) |

4. A raw block may stand inside an `#if` branch at the top level. When the condition leaves a native condition for the target of the block (section 7.2), Swift prints the block inside `#if` / `#endif`. Rust cannot: its native condition is an attribute `#[cfg(...)]` on each item, and the compiler does not read the items of raw text. So a `rust` raw block in a branch whose condition leaves a native condition for Rust (a system name or `debug` remains) is the error "A Rust raw block cannot stand under a system or `debug` condition; write `#[cfg(...)]` on its items inside the text." A `rust` block under a condition that Canoa resolves for Rust (`#if (rust)`, `#if (rust && !swift)`) is legal. (CD-interop-43)
5. Canoa code does not call a raw declaration by name. It reaches it through an inline `extern fn` whose text calls it, as in the sample.
6. A raw block must not declare a name that the generated code of the module declares, and must not declare a name with the reserved prefix (ID3). The compiler does not read raw text, so a collision is an error of the target compiler (section 12).
7. In TypeScript a raw declaration that nothing uses is an error of `noUnusedLocals` (TEST3). A raw block exports what other modules or an inline text of another module need.
8. Raw text reaches a native package through a foreign import (rule 2). The scratch host of `canoa test` and `canoa run` (MOD4) does not see a package that only raw text names by its path, such as the Rust path `uuid::Uuid`: the rule "needs the host project" reads foreign imports and never raw text. The build of the test program of that target then fails with an error of the target compiler at that text (FFI11). The fix is a foreign import of the package, which the rule sees (MOD4).

### 4.3 What the formatter and the editor do

1. The formatter never changes raw text (FFI3). It formats the Canoa text around it: one entry of an inline body on each line when the body does not fit on one line, the tag at the indentation of the entry, the closing `}` on its own line.
2. The formatter never changes the fence length.
3. In 0.1 the only check of raw text is the target compiler (FFI3, FFI11): `canoa check --compile` for every target, and the TypeScript stage of plain `canoa check` for `ts` text (section 12). Raw text may hold any scalar, also a control character and a direction control: Canoa copies it byte for byte (section 4.1) and does not check it. `rustc` rejects a direction control in a literal or a comment by default; that is an error of the target compiler (section 12; FFI11).
4. The grammars of the editors (TOOL8) mark a raw text as an embedded language by its tag: `ts` as TypeScript, `rust` as Rust, `swift` as Swift, `kotlin` as Kotlin. The fence of rule 1 of section 4.1 is the embedded-language rule.
5. Hover, completion and signature help inside raw `ts` text come from the TypeScript engine at step M7 (section 6.12). Raw text of the other targets has completion, hover and definition from the packages on the disk, and no signature help in 0.1 (TOOL8; `../toolchain/editors-and-lsp.md`, section 3.18).

**[later]:** raw expressions and raw statements inside Canoa functions, and holes `${expr}` (FFI3).

## 5. Foreign imports

### 5.1 The forms

A foreign import adds the native import to the generated file of its target, with the names that the file uses (section 5.3, rule 4), and does nothing for the other targets (FFI4). The forms are a closed list:

| Canoa | Kind | Printed on its target | Names it binds |
| --- | --- | --- | --- |
| `import { z } from "ts:zod"` | named | `import { z } from "zod";` | `z` |
| `import z from "ts:zod"` | default (only `ts:`) | `import z from "zod";` | `z` |
| `import * as fs from "ts:node:fs"` | name space (only `ts:`) | `import * as fs from "node:fs";` | `fs` |
| `import { Counter } from "ts:./host.ts"` | named, relative | `import { Counter } from "<path>/host.ts";` (rule 4) | `Counter` |
| `import { document, window, console } from "ts:global"` | global names | nothing (section 5.2) | `document`, `window`, `console` |
| `import "swift:Foundation"` | module (only `swift:`) | `import Foundation` | none |
| `import { File } from "kotlin:java.io"` | named | `import java.io.File` | `File` |
| `import { HashMap } from "rust:std::collections"` | named | `use std::collections::HashMap;` | `HashMap` |
| `import { read } from "rust:./file.rs"` | named, relative | `use crate::cn_native_file::read;` (rule 7) | `read` |
| `import { read } from "kotlin:./file.kt"` | named, relative | `import <package of file.kt>.read` (rule 7) | `read` |
| `import "swift:./file.swift"` | file, relative | nothing (rule 7) | none |

Rules:

1. A named import may rename: `import { a as b } from "ts:x"` prints `import { a as b } from "x";`, `import java.io.File as JFile` in Kotlin, `use std::collections::HashMap as Map;` in Rust. (CD-interop-13) An import from `ts:global` is the exception: it cannot rename, and `as` there is the error `global-rename` (section 5.2, rule 5; FFI4).
2. Any other combination is an error: a default or name-space import with `rust:`, `swift:` or `kotlin:`; a named import with `swift:`; a module import (no braces) with `ts:`, `rust:` or `kotlin:`. The message names the forms of the table. (CD-interop-13)
3. The text after the prefix is copied into the native import without change, except rule 4. The compiler does not check that the module exists; the target compiler does (section 12).
4. **Relative `ts:` specifiers.** A specifier `ts:./x` or `ts:../x` is relative to the folder of the Canoa source file. The emitter prints it as the relative path from the generated file to the same file, so it names the same file in every layout of section 12.2 and of `../targets/typescript.md`. (CD-interop-14)
5. A foreign import may stand inside an `#if` branch at the top level (section 7). On Swift and Rust it is then printed inside the native condition: `#if os(iOS)` / `import UIKit` / `#endif`, `#[cfg(target_os = "ios")] use ...;`.
6. A foreign import is not re-exported: `export { z } from "ts:zod"` is an error.
7. **Relative `rust:`, `swift:` and `kotlin:` specifiers.** A specifier that starts with `./` or `../` names a hand-written file, relative to the folder of the Canoa source file. A package, also a dependency package, brings its own native code in this way. (CD-interop-53)
   - **The file** is in the source folder of its package, else the import is the error `import-leaves-source`. A file that does not exist is the error `module-not-found`. The specifier has the extension of the file: `.rs`, `.swift` or `.kt`.
   - **The copy.** The compiler never changes the file. A build of the target writes a copy into the output folder, with the header line of PRJ6 and the name `cn_native_<path>`: the path in the source folder, with the name of the package before it for a dependency, and `_` for each character that is not an ASCII letter or digit. When two files get one name, the second one ends in `_2`. A file that several modules import has one copy. Only the build of a module that has the import takes the file, so an import inside `#if` follows its branch where Canoa resolves it (section 7.2).
   - **Rust.** The copy is a module of the crate root, next to `canoa`. So it can use `unsafe` and it can start with inner attributes. The module imports its `pub` items. A `mod x;` inside the file finds no file, because the copy stands alone.
   - **Swift.** The copy is in the one Swift module, so the import binds no name and prints nothing, and every declaration of the file that is not `private` shares the name space of the generated code. In a SwiftPM or Xcode target the Canoa source folder is excluded, as in the templates; else the target compiles the file two times.
   - **Kotlin.** The file declares its own `package`, and the import reads its names from there.
   - **System and `debug` conditions.** The file is always a part of the build of its target on Rust and Swift. A file for one system holds its own `#[cfg(...)]` or `#if os(...)`.
   - **Errors.** An error of the target compiler in the copy is reported at its place in the hand-written file (section 12.3).

### 5.2 `ts:global`

`import { document, window, console } from "ts:global"` gives the DOM and the other global names of the TypeScript environment (FFI4, FFI5a point 8).

1. No import is written. The generated code names the global directly: `document.querySelector("#a")`.
2. Any identifier may be imported from `ts:global`. Canoa does not know the globals. `tsc` checks each use against the `lib` of the project's `tsconfig.json` and the global declarations of the project (`"lib": ["dom"]` for the browser; `@types/node` for Node). A name that the environment does not have is an error of `tsc` ("Cannot find name"), reported at the Canoa position (section 12.3).
3. A name from `ts:global` is a foreign value like any other name of a `ts:` import (section 6). Type names of the environment (`HTMLInputElement`) are imported the same way and used with `as` (section 6.2).
4. `canoa test` and `canoa run` treat a module as "needs the host project" on TypeScript when it has a `ts:` import and the `ts` platform of the package is not `node` (MOD4). So an import from `ts:global` in a package whose `ts` platform is `browser` is one case of this rule.
5. A name imported from `ts:global` cannot be renamed: `as` in such an import is the error `global-rename` (FFI4). No import is written (rule 1), so a renamed global would be printed with its Canoa name, which `tsc` does not find. A global whose name breaks a Canoa name rule (section 5.3, rule 5) is read as a member of `globalThis`, because a member name can be any word (SYN4): `import { globalThis } from "ts:global"`, then `globalThis.self` (FFI4).

### 5.3 Where a foreign name can be used

In 0.1 a name from a foreign import can be used (FFI4):

- in raw text of its target;
- in the entries of an `extern type` of its target;
- for a `ts:` import, as a foreign value in Canoa code (section 6).

Rules:

1. A name from a `rust:`, `swift:` or `kotlin:` import used in Canoa code outside raw text is an error ("`HashMap` is a Rust name; use it in raw text or through `extern`").
2. A name from a foreign import exists only for its target (FFI4). A use in Canoa code is an error for every other configured target, unless the use is inside an `#if` branch whose configurations are all of that target (section 7.3). So a project with the one target `ts` needs no `#if` around its DOM code (FFI4).
3. The import itself needs no `#if`: it does nothing for the other targets.
4. **Imports and their kinds** (FFI4). `legalize` decides, for each generated file, which names of each foreign import the file imports and, on TypeScript, the kind of each name (`../toolchain/ir.md`, section 11.3, step 12). The printer prints that choice and derives nothing (TGT7). (CD-interop-15, ratified in FFI4)
   - **Uses.** A name is used when Canoa code of the configuration names it, or when a raw text of its target names it, an `extern type` entry included. A raw text names a name when the name occurs in it as a maximal run of the characters `[A-Za-z0-9_$]`. A name that Canoa code writes after `as` (`f as Schema`, `f as ns.Schema`) is used as a type. Every other use in Canoa code is a use as a value.
   - **What is written.** A name that the file does not use is not imported. An import with names is not written when the file uses none of them, on every target. An import with no names (`import "swift:Foundation"`) is always written. `ts:global` writes no import (section 5.2).
   - **Value import** (TypeScript): a name that Canoa code uses as a value, or that a raw text other than an `extern type` entry names. Printed `import { z } from "zod";`, `import z from "zod";`, `import * as fs from "node:fs";`.
   - **Type-only import** (TypeScript): a name that only Canoa code after `as` and `extern type` entries use. Printed `import type { Schema } from "zod";`, `import type z from "zod";`, `import type * as fs from "node:fs";`. Under `verbatimModuleSyntax` a value import of a name that is only a type is the error TS1484.
   - **Two declarations.** The value names of one import stand in one `import` declaration. Its type-only names follow in one `import type` declaration. No name has the inline mark `type` (`import { type Schema } from "zod";`). With no value name beside it, that form loads the module on Node 26.14.0 and not on Bun 1.4.5, and on Node a package that has only types then stops the program (TGT1). The JavaScript flavour blanks a whole `import type` declaration, never a name inside braces (TGT2; `../toolchain/architecture.md`, section 14.2).
   - **Effects.** A type-only import loads nothing, and an import that is not written loads nothing. A module that must load for its effects (a polyfill, a module that defines a custom element) is imported by the host project, for example in `src/entry.ts` (G7). Canoa has no `ts:` module import (rule 2 of section 5.1).
   - **Raw text that needs a type.** The compiler does not read raw text, so a name that a raw text other than an `extern type` entry names gets a value import. That is TS1484 when the name is only a type. For a class it passes `tsc`, but Node 26.14.0 then loads the module and Bun 1.4.5 does not (measured). So a raw text that needs a foreign name only as a type (a raw block that writes `c: Counter`) uses an `extern type` whose entry holds the name (``extern type CounterRef { ts`Counter` }``, then `c: CounterRef`), or a type query (`import("zod").ZodType`). The alias of the `extern type` stays in the file, because the raw text names it (`../toolchain/ir.md`, section 11.3, row 22). A type query keeps its specifier as written, so for a relative `ts:` specifier only the `extern type` form works (rule 4 of section 5.1).
5. A foreign import name follows the name rules of Canoa (MOD5): it is not a reserved word of Canoa and does not start with the reserved prefix (ID3). A native name that breaks a rule is renamed with `as`. A name from `ts:global` is the exception: it cannot be renamed (section 5.2, rule 5), so such a global is read as a member of `globalThis` (FFI4).

## 6. Foreign TypeScript values

This section is FFI5a, the language part [0.1] (step M5), as the design lead ruled it (A2). Section 6.12 is the editor part (step M7).

### 6.1 What a foreign value is

A **foreign value** is (FFI5a):

1. a name from a `ts:` import, `ts:global` included;
2. the result of an operation of section 6.2 on a foreign value;
3. a binding with no written type whose initializer is a foreign value (`const out = document.querySelector("#out")!`);
4. a parameter with no written type of a lambda in a foreign argument position (section 6.6).

Rules:

1. For the checker a foreign value has one type, written here `foreign`. It cannot be written in the source. Canoa does not know the TypeScript type behind it and never evaluates a TypeScript type (FFI5a, points 1 and 9).
2. Foreign values exist only for `ts:` imports (FFI5a, point 10). Code that uses a foreign value exists only in configurations of the `ts` target (section 5.3, rule 2). On the other targets native code is reached through `extern` (sections 3 and 9).
3. A `let` with no written type that holds a foreign value takes only foreign values: an assignment of a Canoa value to it is an error ("`el` holds a TypeScript value; give the binding a Canoa type, or assign a TypeScript value"). (CD-interop-16)
4. A foreign value never appears in the signature of an exported declaration (FFI5a, point 9): an exported or `public` binding needs a written type (TYP8), and no type expression names a foreign value, so a signature in which every type is written never holds one. Of the top-level declarations, only a private binding with no written type can hold a foreign value: the top-level `const schema = z.object(...)` of section 6.9 is one. The way to name a library type in a signature is `extern type` (section 3.10).
5. A foreign value is a reference. A second binding names the same TypeScript object; the ownership pass never copies a foreign value, and every store passes it as it is. (CD-interop-16)

### 6.2 The operations that a foreign value accepts

The compiler accepts the operations of this table on foreign values, prints each one to TypeScript in the form of the table, and does not know the type of the result (FFI5a, point 1). `f` and `g` are foreign values; `v` is any operand.

| Operation | Canoa | Printed TypeScript | Result |
| --- | --- | --- | --- |
| member access | `f.name` | `f.name` | foreign |
| optional access | `f?.name`, `f?.[v]`, `f?.(v)` | the same | foreign |
| call | `f(v, w)`, `f.m(v)` | the same | foreign |
| call with type arguments | `f<T>(v)` | `f<T'>(v)`, where `T'` is the TypeScript type of the Canoa type `T` | foreign |
| `new` | `new F(v)`, `new ns.F(v)` | the same | foreign |
| `await` | `await f` | `await f` | foreign |
| indexing | `f[v]` | `f[v]` | foreign |
| assignment to a member or an index | `f.name = v`, `f[k] = v` | the same, as a statement | none (a statement) |
| assertion | `f as Name`, `f as ns.Name` | the same | foreign |
| non-null | `f!`; inside an optional chain `a?.b!.c` | `(f ?? cn_trapNull())`; `(a == null ? undefined : (a.b ?? cn_trapNull()).c)` | foreign |
| use as a condition | `if (f)`, `while (f)`, `f ? v : w`, a guard, an operand of `&&` or `\|\|` | `(f === true)` | — |
| negation | `!f` | `(f !== true)` | `bool` |
| test of absence | `f == null`, `f != null` | `f == null`, `f != null` | `bool` |
| literals and lambdas in a foreign argument position | `f({ a: v }, [v], (x) => ...)` | the same | — |
| the literal `null` in a foreign argument position | `f(null)` | `f(null)` | — |

Rules for the table:

1. **Order.** The operands are evaluated left to right, as VAL12 says; the printed TypeScript has the same order.
2. **`as`.** The operand of `as` is a name from a `ts:` import or `ns.Name` for a name-space import `ns`, with no type arguments. It is looked up among the names of the `ts:` imports of the module, not as a Canoa type expression, so the error `foreign-name-as-type` does not apply to it. Any other operand (a Canoa type such as `string`, a type parameter) is an error whose message shows the conversion: "`as` takes a TypeScript type name. To make a Canoa value, write `const s: string = ...`." It is the TypeScript assertion, unchecked, with the TypeScript meaning (FFI7). `as` on a Canoa value is the error `as-on-canoa-value` with the fix of SYN14. (CD-interop-17)
3. **Type arguments.** A type argument of a foreign call is a Canoa type with no type parameter of an enclosing function. A name from a `ts:` import in a type argument is the error `foreign-name-as-type`, as in every type expression (`types-and-checking.md`, section 3.2); the result of the call takes `as` instead: `document.querySelector("#note") as HTMLInputElement`. (CD-interop-17)
4. **`new`.** The operand of `new` is a foreign value. `new` on a Canoa name is an error with a fix (SYN14, FFI7).
5. **`f!`** is printed `(f ?? cn_trapNull())` (FFI5a, point 1). It traps with `canoa: trap: null value` when `f` is `null` or `undefined` (ERR2). `cn_trapNull` is the runtime function of TypeScript that traps with that line and has the result type `never`, so the type of the printed expression is `NonNullable` of the type of `f`. A `!` inside an optional chain tests only its own part (FFI5a, point 1; `types-and-checking.md`, section 6.6): `a?.b!.c` is printed `(a == null ? undefined : (a.b ?? cn_trapNull()).c)`. The head `a` is evaluated one time, in a temporary when it is not stable (VAL12). The form in place, `(a?.b ?? cn_trapNull()).c`, would trap on a `null` `a`.
6. **Conditions.** A condition is a `bool` (SYN17). A foreign value in a condition is printed `(f === true)`: `tsc` rejects the comparison when the type of `f` cannot be `true` (TS2367), so a type `false` is an error too, and the form keeps the narrowing of TypeScript, so `if (result.success)` narrows `result` in the printed code. A value of type `boolean | undefined` gives `false` for `undefined`: there is no truthiness. (FFI5a, point 1) The plain form `if (f)` would accept a string by truthiness, and `f satisfies boolean` loses the narrowing (both measured for this chapter with `tsc` 7.0.2). The narrowing has one cost: when TypeScript has already narrowed `f` so that it cannot be `true` (a second test after `if (f) { return }`), `tsc` reports TS2367 on the second test ("the types 'false | undefined' and 'true' have no overlap"), although the Canoa program is legal. The second test is redundant; the fix removes it (measured with `tsc` 5.9.3, 6.0.3 and 7.0.2).
7. **Absence.** `f == null` and `f != null` are the two forms of TGT2, `null` rule 2: they test `null` and `undefined`.
8. **`? :` and `??` with foreign operands.** `??` is not an operation on a foreign value (FFI5a, point 1): a foreign left operand is the error `foreign-needs-type` (section 6.3). Both forms are typed by `types-and-checking.md`, section 6.6. With an expected Canoa type, each branch of `? :` and the right operand of `??` are checked against it, so a foreign one is a conversion position (section 6.4). Without an expected type the result is the join of the operands (section 5.3 there): two foreign branches give a foreign value, and a foreign branch with a Canoa branch is the error `branch-types`, which shows the fix "give the TypeScript value a Canoa type first". (FFI5a, points 1 and 5)
9. **Assignment.** Only `=` assigns to a foreign member or index. `op=`, `++` and `--` on a foreign place need arithmetic and are errors (section 6.3). Assignment through `?.` is an error, as for every place (SYN15). (CD-interop-21)
10. **Literals in a foreign argument position.** A **foreign argument position** is: an argument of a foreign call or `new`; the right side of an assignment to a foreign member or index; a field value or an element of an object or array literal that stands in a foreign argument position; a branch of a `? :` that stands in a foreign argument position. An object literal there is a TypeScript object literal, printed as written, with no Canoa type; `{ title }` is printed `{ title }`. An array literal there is a TypeScript array literal. A spread inside such a literal is printed as written. (FFI5a, point 1)
11. **The literal `null`** in a foreign argument position is printed `null` (TGT2, `null` rule 2), so `history.pushState(null, "", "/todos")` passes a real `null`. Everywhere else a Canoa `null` is `undefined` (TGT2, `null` rule 1).
12. **Statements.** A call, a `new` and an `await` on a foreign value are legal statements (SYN16). Their value is dropped.
13. **Effects.** A call, `new`, a member access (also `?.`), indexing, an assignment to a member or an index, and a conversion to a Canoa value (section 6.4) can run TypeScript code: a getter, a setter, a `Proxy` trap, an iterator. Each one may read and write all shared state (VAL8), makes the function that contains it `unknown` (MOD7), and ends a narrowing fact of a shared variable (TYP9, point 4). The source is FFI5a, point 11. `as`, `f!`, a condition, `!f` and a test of absence run no TypeScript code: their printed forms (an erased assertion, `f ?? cn_trapNull()`, `f === true`, `f !== true`, `== null`) run no `Proxy` trap. `await f` is an `await` (ASY2).

### 6.3 Operations that need a Canoa type

An operation whose generated code depends on the type needs a Canoa type first (FFI5a, point 5). Each of these is the error `foreign-needs-type` (`types-and-checking.md`, section 4.10) when an operand is foreign:

- `==` and `!=`, except with the literal `null`;
- `<`, `<=`, `>`, `>=`;
- arithmetic, unary `-`, bit operators, `**`, and `+` (for strings too);
- `op=`, `++`, `--`;
- a template hole `${f}`;
- `for (... of f)`;
- `match (f)` and `f is .Variant`;
- a pattern: `const { a, b } = f`, `const [a, b] = f`;
- `f ?? v` (also `f ?? return`) and `try f`;
- `spawn` of a call on a foreign value;
- an argument for a parameter whose declared type holds a type parameter of the callee (`print(f)`, `assertEqual(f, 1)`), because then no Canoa type is written. The expected type of the call can write it: `return .Ok(f)` in a function that returns `Result<int, string>` is a conversion to `int` (`types-and-checking.md`, section 6.4, step 5; CD-types-81).

The message names the value and the fix: "`input.value` is a TypeScript value with no Canoa type. Give it one first: `const value: string = input.value`." The fix is not marked "safe": the compiler does not know which Canoa type the developer means. On a member access `.` on a foreign value is always the TypeScript member: a Canoa method is never called on a foreign value.

### 6.4 Where a foreign value becomes a Canoa value

A foreign value becomes a Canoa value only where a Canoa type is written (FFI5a, point 3). Exactly, a **conversion position** is a position that gets an expected type T by the table of `types-and-checking.md`, section 6.2, where T is a Canoa type with no type parameter and no inference variable in it (CD-interop-22). The positions are:

1. the initializer of a `const` or `let` with a written type: `const title: string = parsed.data`;
2. the right side of an assignment to a Canoa place: `draft = input.value`;
3. an argument of a call of a Canoa function, a method, an `extern fn` or a Canoa function value, when the type of the parameter, after the written type arguments and the types that the expected type of the call gives (CD-types-81), holds no type parameter of the callee;
4. the value of `return`, and the expression body of a lambda, in a function or lambda whose result type is a Canoa type;
5. a field value of a record literal of a known record type, an element of an array or tuple literal with an expected type, a payload argument of a variant, a default value of a parameter or a field;
6. a branch of `? :` and an arm of a `match` used as a value, when the whole expression stands at a conversion position; the right operand of `??` when the `??` has an expected type (section 6.2, rule 8);
7. an index of a Canoa array or of `Bytes` (the type `int`);
8. a parameter of a lambda in a foreign argument position, when the lambda writes a Canoa type for it (section 6.6).

A condition is not a conversion position: a foreign condition is printed by section 6.2, rule 6. An operand of an operator, the operand of `try` and the subject of `match` are not conversion positions either (section 6.3). A foreign value where the expected type holds a type parameter or an inference variable is the error `foreign-needs-type`: `tsc` could not check the generated code against a type parameter.

At a conversion position the emitter prints a **conversion** of the foreign expression `e` to T. The conversion does four things:

1. **The `any` rule.** A foreign type `any` where a Canoa type is written is an error, and the generated code gives it (FFI5a, point 4). The printed form is a call of a generic function whose parameter type is `CnV & CnKnown<CnV>`, where the runtime declares `type CnKnown<V> = 0 extends 1 & V ? never : unknown`. For `CnV = any` the parameter type is `never`, and `tsc` reports "Argument of type 'any' is not assignable to parameter of type 'never'" at the Canoa position of `e`. For every other type `CnV & unknown` is `CnV`. (FFI5a, point 4)
2. **The type check.** The generated code carries T, so `tsc` checks that the type of `e` fits T (FFI5a, point 3). A wrong type is an error of `tsc` at the Canoa position (section 12.3).
3. **The `null` rule.** At a `T?` position the value is normalized: `null` and `undefined` become `undefined` (FFI5a, point 3; TGT2, `null` rule 2).
4. **The copy and the checks.** A record, array, map or set is copied one time (FFI5a, point 3), and so is an enum or a tuple with a changeable part (VAL3). The copy reason is "boundary" (VAL9). Every `int` and every other number of section 9.4 is checked on the way.

The printed form (CD-interop-23):

| T | Printed conversion of `e` |
| --- | --- |
| `string`, `float`, `bool`, an enum without payload, a raw-value enum, an `extern type` | `cn_known(e)` |
| the optional of one of these | `cn_known(e) ?? undefined` |
| every other T | `cn_fromN(e)`, a private function of the module |

`cn_known` is the runtime function `function cn_known<CnV>(cn_v: CnV & CnKnown<CnV>): CnV { return cn_v; }`. The JIT inlines it; it does no work at run time.

**The conversion functions.** For each T of the third row that a module converts to, lowering makes one private function in the IR of the module. The functions are named `cn_from1`, `cn_from2`, ..., in IR order of the first conversion to each T (TOOL12, TGT7). The `ToCanoa` node names its function, and the TypeScript printer writes the function in the form below (`../toolchain/ir.md`, sections 4.1, 4.3, 4.8 and 12.5). The names that the form adds carry the reserved prefix (TGT7, ID3). The function is emitted in the module that uses it, as a JSON codec is (TOOL2), so the output of a module does not depend on its users (MOD6). Its head:

```ts
function cn_fromN<CnV extends L(T)>(cn_v: CnV & CnKnown<CnV>): T { ... }
```

L(T) is the **loose type** of T: the TypeScript type that a library value may have when it fits T. The body builds a new value of T from `cn_v`:

| T | L(T) | Body |
| --- | --- | --- |
| `bool`, `float`, `string` | `boolean`, `number`, `string` | `cn_v` |
| `int` | `number` | `Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap()` (`+ 0` turns `-0` into `0`, NUM1) |
| `i8`, `i16`, `i32`, `u8`, `u16`, `u32` | `number` | `Number.isInteger(cn_v) && cn_v >= MIN && cn_v <= MAX ? cn_v + 0 : cn_convTrap()` with the range of the type (NUM3) |
| `i64`, `u64` | `bigint` | `BigInt.asIntN(64, cn_v) === cn_v ? cn_v : cn_convTrap()` (`asUintN` for `u64`) |
| `f32` | `number` | `Math.fround(cn_v)` |
| `char` | `number` | `cn_v` when it is a whole number from 0 to 0x10FFFF and not from 0xD800 to 0xDFFF; else `cn_charTrap()` (`canoa: trap: invalid char`) |
| `Bytes` | `Uint8Array` | `cn_v.slice()` (a foreign buffer can change later; `Bytes` cannot) |
| `T?` | `L(T) \| null \| undefined` | `cn_v == null ? undefined : <body of T>` |
| `T[]` | `readonly L(T)[]` | `Array.from(cn_v, (cn_e) => <body of T for cn_e>)` |
| `Map<K, V>` | `ReadonlyMap<L(K), L(V)>` | `new Map(Array.from(cn_v, ([cn_k, cn_e]) => [<K for cn_k>, <V for cn_e>]))` |
| `Set<T>` | `ReadonlySet<L(T)>` | `new Set(Array.from(cn_v, (cn_e) => <body of T for cn_e>))` |
| tuple `[A, B]` | `readonly [L(A), L(B)]` | `[<A for cn_v[0]>, <B for cn_v[1]>]` |
| record | an object type with one `readonly` property for each field, in declaration order; a field of optional type is `readonly name?: L(T) \| null \| undefined` | an object literal that writes every field in declaration order (TGT2), each with the body of its type |
| enum without payload, raw-value enum | the generated type | `cn_v` |
| enum with payload, `Result<T, E>` | the generated union | a `switch` on `cn_v.kind` that builds each variant with the bodies of its payload types |
| `Error` | `{ readonly name: string; readonly message: string }` | a new `Error` with that `name` and that `message` |
| function `(A) => R` | `(a: A') => L(R)`, where `A'` is the TypeScript type of `A` | `cn_v` when R needs no conversion and every parameter type is shared (VAL3); else `(cn_a) => <body of R for cn_v(a2)>`, where `a2` is `cn_a` for a shared type and a copy of `cn_a` (its copy function) otherwise. An argument that Canoa passes to the foreign function is given to foreign code (section 6.5), and the wrapper cannot know whether it is dead, so it copies it. (CD-interop-44) A Canoa function value among these arguments is passed as it is. So a function type there that section 6.5, rule 4 would wrap is an error (section 6.5, rule 6). |
| `extern type` | its native type | `cn_v` |

A body that reads a field or an element more than one time reads it into a local `cn_f1`, `cn_f2`, ..., numbered in the order of the reads in the function, nested closures included, so a getter runs one time. A field with a default value is required in L(T): the conversion does not apply field defaults. (CD-interop-23) The names that the form adds carry the reserved prefix, because plain names met user names: a type parameter `V` hid a user type named `V` (`tsc` 7.0.2, TS2322), and a local named after its field (a field `Number`) hid a global name that the form uses (ruling R2-042).

The copies of the wrapper of the row "function" belong to the conversion. `canoa check --copies` lists such a conversion as one entry with the reason `boundary` and the target TypeScript, as it lists the copy of a record (VAL9; `values-and-ownership.md`, sections 9.14 and 11). (CD-interop-44) `Task`, `TextWriter`, `Range`, `http.Headers` and every type that holds one of them cannot be converted from a foreign value: the error "A `Task` cannot be made from a TypeScript value" at the position.

A conversion at a position of type T where T is a type with no copy and no check (the first row of the printed form) copies nothing.

### 6.5 A Canoa value given to foreign code

A Canoa value that is given to a foreign operation is a **store** (FFI5a, point 6; VAL4). The positions are:

- an argument of a call or `new` on a foreign value;
- the right side of an assignment to a foreign member or index;
- a field value or an element of an object or array literal in a foreign argument position;
- a branch of a `? :` that stands in one of these positions (section 6.2, rule 10);
- the value of `return` in a lambda in a foreign argument position whose result is a Canoa value (a `return` is a store, VAL4);
- an argument that Canoa code passes to a foreign function value that was converted to a Canoa function type (section 6.4, the row "function").

Rules:

1. The value is **moved** when it is dead afterwards, and **copied** otherwise (VAL4). A value of a shared type (VAL3) is passed as it is: numbers, `bool`, `char`, `string`, `Bytes`, function values, and enums, tuples and optionals of these.
2. So foreign code can keep or change what it gets, and no Canoa binding sees it (FFI5a, point 6). `todos` given to a library is a copy unless it is dead; a change by the library never reaches `todos`. The exception is `Bytes`: it is passed as it is (rule 1), so foreign code must not write into it (section 9.5, "may not" rule 13). For a library function that fills or changes a buffer, give it a buffer of its own: `const buffer = new Uint8Array(data)` makes a copy. (CD-interop-52)
3. A value of an `extern type` is a reference and is passed as it is (TYP12).
4. A Canoa function value `f` given to foreign code at a position of the list above, other than the last, is passed as it is, with two exceptions: a parameter type of `f` is outside the first row of the printed form of section 6.4 (it needs `?? undefined`, a copy or a check), or the result type of `f` is a function type that this rule wraps. Then lowering passes a wrapper in its place: a lambda whose parameters are foreign values and whose body returns `f` called with the conversion of each parameter to the parameter type of `f` (`../toolchain/ir.md`, section 10.2.8). Each argument is a conversion position (section 6.4, position 3). So a value that foreign code passes in is copied, normalized and checked at every depth (FFI5a, point 3), as a typed parameter of a lambda in a foreign argument position is (section 6.6, rule 3). The value that the wrapper returns is a value given to foreign code, so this rule also wraps a function value that `f` returns. At the top of a value of type `F?`, `undefined` stays `undefined`. A lambda written in a foreign argument position gets no wrapper: section 6.6 converts its typed parameters. The parameters of the wrapper are temporaries of lowering (`cn_t1`, ...), so they never meet a user name (TGT7; ruling R2-042). For `onPage(page: int)` the printed form is `lib.on("page", (cn_t1) => onPage(cn_from1(cn_t1)))`. (CD-interop-24)
5. The TypeScript type that `tsc` sees is the generated type of the Canoa value: an `int` is `number`, a record is its generated object type, an enum is its union. `tsc` checks that it fits the foreign parameter.
6. **A function value that would reach foreign code with no wrapper.** A value **reaches foreign code** in three cases: it is given at a position of the list above, it is a part of a value that reaches foreign code, or a function value that reaches foreign code returns it. Rule 4 wraps only at the top of a value given at a position other than the last, and at the top of the value that its wrapper returns. A Canoa function value whose type rule 4 would wrap, and that reaches foreign code in another way, is the error `foreign-unwrapped-function`, because foreign code would call it with no conversion of its arguments. The other ways are:
   - below the top of a value: a field of a record or a tuple, an element of an array or a set, a key or a value of a map, or a payload of an enum, at any depth; the top of a value of type `T?` is the top of its `T`;
   - the last position of the list: the printed body of the row "function" of section 6.4 passes the arguments of Canoa as they are. So the checker visits each function type in a type that a foreign value is converted to (in a part, or in a result type, at any depth). For each one, every parameter type is the type of a value that reaches foreign code there. This also holds for the parameter types of a function value that rule 4 wraps, because its wrapper converts them by section 6.4;
   - a field or an element of the operand of a spread in a foreign literal, which is printed as written (section 6.2, rule 10).
   A Canoa function value that reaches foreign code with a parameter type that holds a type parameter is the same error: no conversion to such a type exists (section 6.4). A part whose type is a type parameter is not looked into. The error stands at the position of the given value, or of the conversion. The fix gives the function at the top of a value given to foreign code, for example as a field of an object literal in the call: `lib.use({ onPage: pager.onPage })`. A store that copies the value and wraps each such function is [next] (ROAD).

### 6.6 Lambdas as callbacks

A lambda in a foreign argument position is a lambda value (FFI5a, point 7; VAL7). So:

1. It may be kept by foreign code and called later. Its captures follow VAL7: a captured `let` that is changed in a lambda or after the capture is a shared variable.
2. A parameter with no written type is a foreign value: `(e) => e.preventDefault()`. `tsc` infers its type from the library.
3. A parameter with a written Canoa type is a conversion position (section 6.4). Lowering gives the parameter the made name `cn_arg<index>` (`Made(PatternParam { index })`, `../toolchain/ir.md`, sections 4.1 and 10.2.3) and converts it at the start of the body (CD-interop-25):

   ```canoa
   ul(list(() => todos, (t: Todo) => li(t.title)))
   ```

   ```ts
   ul(list(() => todos.map(cn_copy_Todo), (cn_arg0) => { const t: Todo = cn_from1(cn_arg0); return li(t.title); }));
   ```

   An expression body becomes a block with one `return`.
4. The result of the lambda: when its body gives foreign values, the result is foreign; when it gives a Canoa value, the value is a store into foreign code (section 6.5). The `return` values of the lambda are joined (`types-and-checking.md`, section 5.3): a lambda that returns a foreign value on one path and a Canoa value on another is the error `branch-types`.
5. The no-cycle rule of VAL7 holds: a `let` that becomes a shared variable through a capture may not hold a foreign value anywhere inside its type (VAL7: "no foreign type anywhere inside it").
6. Swift isolation does not apply: foreign values exist only on TypeScript.
7. A lambda given to foreign code has no catch. A trap inside it passes into foreign code as the marked exception, and foreign code can stop it with a `catch` or a rejection handler (ERR5). A rejection that foreign code drops is not stopped: it reaches the handlers of `cn_main` (ERR3, point 1). An exception of foreign code that the lambda calls crosses it unchanged.

### 6.7 The check

The project's own `tsc` checks the generated file (FFI5a, point 2; FFI11). The check does not use `tsc --api`. It runs in the TypeScript stage of plain `canoa check`, in `canoa watch`, on save in the language server, and in `canoa check --compile` (section 12). The span map turns each error of `tsc` into a Canoa diagnostic at a Canoa position.

The check covers every operation on a foreign value and every conversion to a Canoa type (FFI11). An error of `tsc` on a foreign value is an error of target text (G6). When the project's `tsc` cannot run, `canoa check` gives the warning `typescript-not-checked` (section 12.2, rule 3), and the foreign values are not checked either (FFI11).

Errors measured on the printed code of the samples below with `tsc` 7.0.2 and the settings of TEST3:

| Canoa line | Error of `tsc`, at the Canoa position |
| --- | --- |
| `schema.safeParze(raw)` | TS2551: "Property 'safeParze' does not exist on type 'ZodObject<...>'. Did you mean 'safeParse'?" |
| `const max: int = input.value` | TS2345: "Argument of type 'string' is not assignable to parameter of type 'number'." |
| `const data: string = JSON.parse(raw)` | TS2345: "Argument of type 'any' is not assignable to parameter of type 'never'." |
| `if (input.value) { ... }` | TS2367: "This comparison appears to be unintentional because the types 'string' and 'boolean' have no overlap." |

The second column is the text of `tsc`; the diagnostic adds one note that names the rule ("a conversion to `int`", "a TypeScript `any` cannot become a Canoa value; give the library value a type with `as`", "a condition is a `bool`").

### 6.8 Sample 1: the DOM

`src/notes.cn` (target `ts`, platform `browser`):

```canoa
import { document, window, HTMLInputElement } from "ts:global"

let notes: string[] = []

export fn main() {
  const input = document.querySelector("#note") as HTMLInputElement
  const list = document.getElementById("notes")!
  const saved: string? = window.localStorage.getItem("notes")
  if (saved != null) {
    notes = saved.split("\n")
  }
  const max: int = input.maxLength
  document.querySelector("#add")?.addEventListener("click", () => {
    const text: string = input.value
    if (text != "" && notes.length < max) {
      notes.push(text)
      const item = document.createElement("li")
      item.textContent = text
      list.append(item)
      window.localStorage.setItem("notes", notes.join("\n"))
      input.value = ""
    }
  })
}
```

What the checker knows: `notes`, `saved`, `max`, `text` have Canoa types. `input`, `list`, `item` and every result of a call on `document` and `window` are foreign values.

Generated TypeScript (Vite form):

```ts
// Generated by canoa from src/notes.cn. Do not edit.
import { cn_convTrap, cn_known, cn_trapNull } from "virtual:canoa/runtime";
import type { CnKnown } from "virtual:canoa/runtime";

let notes: string[] = [];

function cn_from1<CnV extends number>(cn_v: CnV & CnKnown<CnV>): number {
  return Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap();
}

export function main(): void {
  const input = document.querySelector("#note") as HTMLInputElement;
  const list = document.getElementById("notes") ?? cn_trapNull();
  const saved: string | undefined = cn_known(window.localStorage.getItem("notes")) ?? undefined;
  if (saved !== undefined) {
    notes = saved.split("\n");
  }
  const max: number = cn_from1(input.maxLength);
  document.querySelector("#add")?.addEventListener("click", () => {
    const text: string = cn_known(input.value);
    if (text !== "" && notes.length < max) {
      notes.push(text);
      const item = document.createElement("li");
      item.textContent = text;
      list.append(item);
      window.localStorage.setItem("notes", notes.join("\n"));
      input.value = "";
    }
  });
}
```

Notes:

- `ts:global` writes no import; `HTMLInputElement` is used only in `as`, and it is a global, so nothing is imported for it.
- `getItem` returns `string | null`; the conversion to `string?` adds `?? undefined` (TGT2, `null` rule 2).
- `input.maxLength` is a `number`; the conversion to `int` checks it.
- `text`, `""` and `notes.join("\n")` are strings, a shared type: they are passed to foreign code as they are.
- The printed forms of `split`, `join`, `push` and `!=` on strings are those of the target chapter.

### 6.9 Sample 2: a validation library from npm

`src/signup.cn` with the npm package `zod` (version 4):

```canoa
import { console } from "ts:global"
import { z } from "ts:zod"

export type Signup = { email: string, age: int, nickname?: string }

export fn readSignup(email: string, age: int, nickname: string?): Signup? {
  const schema = z.object({
    email: z.email(),
    age: z.number().int().min(13),
    nickname: z.string().optional()
  })
  const result = schema.safeParse({ email, age, nickname })
  if (result.success) {
    return result.data
  }
  const issue: string? = result.error.issues[0]?.message
  const message = issue ?? "invalid input"
  console.warn(`signup: ${message}`)
  return null
}
```

Generated TypeScript:

```ts
// Generated by canoa from src/signup.cn. Do not edit.
import { cn_convTrap, cn_known } from "virtual:canoa/runtime";
import type { CnKnown } from "virtual:canoa/runtime";
import { z } from "zod";

export type Signup = { email: string; age: number; nickname: string | undefined };
// cn_copy_Signup and the other derived functions of the type follow here (TGT2).

function cn_from1<CnV extends { readonly email: string; readonly age: number; readonly nickname?: string | null | undefined } | null | undefined>(
  cn_v: CnV & CnKnown<CnV>,
): Signup | undefined {
  if (cn_v == null) return undefined;
  const cn_f1 = cn_v.age;
  return { email: cn_v.email, age: Number.isSafeInteger(cn_f1) ? cn_f1 + 0 : cn_convTrap(), nickname: cn_v.nickname ?? undefined };
}

export function readSignup(email: string, age: number, nickname: string | undefined): Signup | undefined {
  const schema = z.object({ email: z.email(), age: z.number().int().min(13), nickname: z.string().optional() });
  const result = schema.safeParse({ email, age, nickname });
  if (result.success === true) {
    return cn_from1(result.data);
  }
  const issue: string | undefined = cn_known(result.error.issues[0]?.message) ?? undefined;
  const message: string = issue ?? "invalid input";
  console.warn(`signup: ${message}`);
  return undefined;
}
```

Notes:

- `{ email, age, nickname }` is an object literal in a foreign argument position. Its values are a string, an `int` and an optional string, all of shared types: they are passed as they are. `nickname` is `undefined` when it is `null` in Canoa, and zod's `optional()` accepts `undefined`.
- `result.success === true` narrows `result` in TypeScript, so `result.data` has the output type of the schema in the branch.
- `return result.data` is a conversion to `Signup?`: `cn_from1` checks the type through its parameter, copies the record, checks `age` as an `int`, and normalizes `nickname`. The schema output has `nickname?: string | undefined`; the loose type accepts the absent key, and the record that the function builds has every key (TGT2).
- `result.error.issues[0]?.message` is foreign, so it is converted at `const issue: string?` (`cn_known(...) ?? undefined`). `??` is not an operation on a foreign value (section 6.2, rule 8), so the default is written on the Canoa value `issue`. The template hole needs the Canoa type of `message` (section 6.3).
- The schema is built inside the function. A top-level `const schema = z.object(...)` is a cell, and VAL8 warns, because the initializer calls foreign code. The compiler cannot tell `z.object(...)` from a foreign call with an effect, such as `new WebSocket(url)`, so the warning stays. A top-level schema is still legal: it is built one time, at its first use.

Run with Bun 1.4.5 (and type-checked with `tsc` 7.0.2 under every setting of TEST3, zod 4.3.6): `readSignup("a@b.co", 20, null)` gives the record `{ email: "a@b.co", age: 20, nickname: undefined }`; `readSignup("nope", 20, "x")` prints `signup: Invalid email address` and gives `null`.

### 6.10 Sample 3: a user-interface library with children and lambdas

`src/app.cn` with the npm package `nuclo` (0.3), whose tag builders (`div`, `h1`, `button`, ...) are global functions that take children and attribute objects, and whose `list` takes a lambda that gives the items and a lambda that renders one item:

```canoa
import { document, div, h1, input, button, ul, li, HTMLInputElement } from "ts:global"
import { list, update, render } from "ts:nuclo"

type Todo = { title: string, done: bool = false }

let todos: Todo[] = []
let draft = ""

fn add() {
  if (draft != "") {
    todos.push({ title: draft })
    draft = ""
  }
}

export fn main() {
  const app = div(
    h1(() => `${todos.length} to do`),
    input({ value: () => draft, onInput: (e) => { draft = (e.target as HTMLInputElement).value } }),
    button("Add", { onClick: () => { add(); update() } }),
    ul(list(() => todos, (t) => li(t.title)))
  )
  render(app, document.body)
}
```

Generated TypeScript:

```ts
// Generated by canoa from src/app.cn. Do not edit.
import { cn_known } from "virtual:canoa/runtime";
import { list, render, update } from "nuclo";

type Todo = { title: string; done: boolean };
function cn_copy_Todo(v: Todo): Todo { return { title: v.title, done: v.done }; }   // the copy function of TGT2

let todos: Todo[] = [];
let draft: string = "";

function add(): void {
  if (draft !== "") {
    todos.push({ title: draft, done: false });
    draft = "";
  }
}

export function main(): void {
  const app = div(
    h1(() => `${todos.length} to do`),
    input({ value: () => draft, onInput: (e) => {
      draft = cn_known((e.target as HTMLInputElement).value);
    } }),
    button("Add", { onClick: () => { add(); update(); } }),
    ul(list(() => todos.map(cn_copy_Todo), (t) => li(t.title))),
  );
  render(app, document.body);
}
```

Notes:

- The children of `div` are results of foreign calls: foreign values passed to a foreign call, with no conversion.
- Every lambda is a lambda value: nuclo keeps them and calls them at each `update()`. `() => draft` returns a string, a shared type.
- `() => todos` returns the top-level `let` `todos` to foreign code. A `return` is a store, and a shared variable is never moved (VAL4), so each call copies the array (`todos.map(cn_copy_Todo)`; the copy function of an array of records is printed by the target chapter). nuclo sees a fresh array at every update, and a change that nuclo makes never reaches `todos`. This is the cost of value semantics at the boundary (VAL1).
- `(t) => li(t.title)`: `t` has no written type, so it is a foreign value, and `t.title` is a TypeScript member access. Section 6.6, rule 3 shows the form with `t: Todo`, which copies each item one more time.
- `draft = ...` is an assignment to a Canoa place, so the value is converted to `string`.
- `add(); update()` calls a Canoa function and a foreign function in one lambda; `update` is `unknown` for the facts (MOD7).

The three samples were type-checked with `tsc` 7.0.2 under every setting of TEST3 (with `virtual:canoa/runtime` replaced by a local file that holds the runtime functions of this section), with zod 4.3.6 and nuclo 0.3.39.

### 6.11 Runtime parts that this section needs

The TypeScript runtime holds (CD-interop-26):

- `type CnKnown<V> = 0 extends 1 & V ? never : unknown`, the form of the `any` rule (FFI5a, point 4);
- `function cn_known<CnV>(cn_v: CnV & CnKnown<CnV>): CnV`;
- `cn_trapNull(): never`, `cn_convTrap(): never`, `cn_charTrap(): never`: each traps with its line of ERR2 (`null value`, `conversion out of range`, `invalid char`);
- `cn_isTrap(e)`, `cn_isLimit(e)` and `cn_error(e)` (ERR3, ERR5; section 3.7).

The chapter `../targets/typescript.md` lists them with the rest of the runtime (TGT6).

### 6.12 The editor part [0.1, step M7]

Hover, completion and signature help on foreign values and inside raw `ts` text come from `tsc --api` of the project's `typescript` package, version 7.0 or later, started as a child process with the project's `tsconfig.json` (FFI5a, the editor part; TOOL7).

1. The engine reads the generated TypeScript in `.canoa/check/ts/` (section 12.2), which the TypeScript stage writes.
2. The span map turns a Canoa position into a position of the generated file and back (TOOL11). Positions of the API are UTF-16 code units; the server converts them from and to the UTF-8 byte offsets of Canoa (TOOL5).
3. A request on a Canoa position inside a foreign expression or inside raw `ts` text goes to the engine; every other request is answered by Canoa itself. The names of a `ts:` module in import braces and the types after `as` come from the engine too (`../toolchain/editors-and-lsp.md`, section 3.18).
4. With a `typescript` older than 7.0 the engine is off, and the server says so one time (TOOL7).
5. M7 is the last step and not a gate of the release. Lab L4 fixes the interface of the client. If the API cannot be used, this part moves to [next], and 0.1 ships with the check of section 6.7 alone (FFI5a).

## 7. `#if`

### 7.1 The form and the conditions

```canoa
#if (browser) {
  fn storageKey(): string { return "web.notes" }
} #else {
  fn storageKey(): string { return "notes" }
}
```

1. `#if (condition) { ... }`, optionally followed by `#else { ... }` (SYN13). It stands at the top level of a module, in the body of an `impl` and in a block. It is not an expression and does not stand inside a record type, a parameter list, a literal or a `match`. There is no `#else #if`: a chain nests, `#else { #if (c) { ... } }`. `#else #if` is an error, and its fix nests the chain. (SYN13)
2. A branch holds what its place holds: declarations, imports (section 5.1, rule 5) and raw blocks at the top level; functions inside `impl`; statements inside a block. A branch can also hold an `#if` of the same place. A branch at the top level or inside `impl` is not a scope: its declarations belong to the module, and its functions are functions of the type, with the configuration set of the branch (section 7.3). A branch inside a block is a block scope: a name declared in it is not visible after it. Section 7.2 says how each target keeps this scope. (SYN13)
3. A condition is built from names, `!`, `&&`, `||` and parentheses (SYN13). `!` binds tighter than `&&`, and `&&` tighter than `||`, as in TypeScript.
4. The names are a closed list (SYN13):

   | Kind | Names | Who resolves it |
   | --- | --- | --- |
   | target | `ts`, `rust`, `swift`, `kotlin` | Canoa |
   | TypeScript platform | `browser`, `node`, `bun`, `deno` | Canoa |
   | Kotlin platform | `android`, `jvm` | Canoa |
   | system (Swift and Rust) | `ios`, `macos`, `linux`, `windows` | the native build of Swift and Rust |
   | build mode | `debug` | Canoa on TypeScript and Kotlin; the native build on Swift and Rust |

   Any other name is an error that lists these names.

### 7.2 What Canoa resolves and what stays native

A **configuration** is one build that a condition can test:

| Target | Configurations | Values |
| --- | --- | --- |
| `ts` | one for each platform of the package (`platform` and `serverPlatform` of `canoa.json`, PRJ1) and each build mode | the platform name is true, the other TypeScript platform names are false; `debug` is true for `--debug` (TOOL5) |
| `kotlin` | one for each build mode, with the `platform` of `canoa.json` | as for `ts` |
| `swift`, `rust` | one for each system name, one for the system "other", and each value of `debug`: 10 configurations | the system name is true, the other system names are false; on "other" all four system names are false |

On every configuration the target names are true for its target and false for the others, the platform names of another target are false, and the system names are false on `ts` and `kotlin`. The system "other" stands for every system that is not one of the four (Android or FreeBSD for Rust, tvOS or visionOS for Swift): the native build of such a system makes every system condition false, so the checker must see that case too. A 32-bit system is not an example, because TGT3 and TGT4 exclude 32-bit targets (WebAssembly `wasm32`, watchOS `arm64_32`). (CD-interop-28)

**Lowering** (FFI4, TOOL2 step 5) takes one Canoa-resolved configuration: the target, and for `ts` and `kotlin` also the platform and `debug`. For each `#if` it evaluates the condition in two parts (FFI4, SYN13):

1. Replace every name that Canoa resolves for this target with `true` or `false`: the four target names; the six platform names; `debug` on `ts` and `kotlin`; the four system names on `ts` and `kotlin` (all `false`).
2. Simplify with `!true = false`, `!false = true`, `true && x = x`, `false && x = false`, `true || x = true`, `false || x = x` (and the same with the operands swapped), until no rule applies.
3. A condition that is now `true` keeps the first branch; `false` keeps the `#else` branch, or nothing. The other branch is dropped from this configuration. In a block, a kept branch that declares a name in its own scope (a `const` or a `let` stands directly in it, not only in a block inside it) stays one native block (FFI4): `{ ... }` on TypeScript and Rust, `do { ... }` on Swift, `when { else -> { ... } }` on Kotlin. The statements of any other kept branch stand directly in the block around the `#if`.
4. What is left is a condition over the system names and `debug`. It can be left only on `swift` and `rust`. It stays in the IR as one node `native_if(cond, a, b)`; each branch is lowered alone, and only the Swift and Rust printers print it (FFI4; the capability table of TGT7).
5. A statement that no path reaches under the chosen branches is not lowered (`../toolchain/ir.md`, section 3.2, rule 5).

Examples (FFI4): for Swift `#if (swift && ios)` becomes `native_if(ios, a, b)`; for Rust `#if (rust || debug)` is `true`; for Kotlin with platform `android` `#if (android && debug)` is `debug` of the build mode.

**Printing `native_if`.**

| Canoa | Swift | Rust |
| --- | --- | --- |
| `ios` | `os(iOS)` | `target_os = "ios"` |
| `macos` | `os(macOS)` | `target_os = "macos"` |
| `linux` | `os(Linux)` | `target_os = "linux"` |
| `windows` | `os(Windows)` | `target_os = "windows"` |
| `debug` | `DEBUG` | `debug_assertions` |
| `!a` | `!a` | `not(a)` |
| `a && b` | `a && b` | `all(a, b)` |
| `a \|\| b` | `a \|\| b` | `any(a, b)` |

- Swift: `#if P` / first branch / `#else` / second branch / `#endif`, around declarations, imports and statements alike. `DEBUG` is the compilation condition that SwiftPM and Xcode set in a debug build.
- Rust, at the top level: `#[cfg(P)]` on every item and `use` of the first branch, `#[cfg(not(P))]` on every item of the second branch. "Every item" is every native item that a declaration of the branch prints: a type and its `impl` blocks, a native entry and its body (section 10.1), a check line or check function, a wrapper `cn_x_<name>`. A `rust` raw block cannot stand in such a branch (section 4.2, rule 4).
- Rust, inside a function: `#[cfg(P)] { ... }` and `#[cfg(not(P))] { ... }` as two block statements. They are blocks already, so a branch that declares a name in its own scope gets no second pair of braces. The form is never `if cfg!(...)`, which compiles both branches.
- Swift, in a block: a branch that declares a name in its own scope is written as `do { ... }` inside its part of `#if P` / `#else` / `#endif`. Swift's `#if` makes no scope. Without `do`, the active branch gives "invalid redeclaration" for a name of the block around it (swiftc 6.4.2, run for ruling R2-001).
- Swift and Rust: after such a block, a use that a narrowing inside the branch proves is printed without a binding made inside the block (on Swift `x!`, TGT4). A binding made inside `do { }` or a cfg block ends with the block.
- Inside an `impl`: Swift writes `#if P` ... `#endif` around the methods, in the type body or in its extension. Rust writes `#[cfg(P)]` and `#[cfg(not(P))]` on each `fn` of the branch inside the `impl` block, and on the native entry and the body function of a `public` method (section 10.1). Both forms compile, also with two methods of one name in the two branches (run for ruling R2-001).
- Swift and Rust: an item that uses a name which two native branches import from different modules (section 7.3, rule 2) is printed one time for each of the branches, each under its condition, as two declarations of one name are. Where the target name alone decides, the item is printed once.
- Rust: a `use` line that only code under native conditions needs carries `#[cfg(P)]`, with the condition `P` of that code. So a module that this build does not have, because only such a branch imports it, is not named.
- Rust: a module whose output holds a `native_if` carries `#[allow(unused_mut, unused_imports)]` on its `mod`, because the branch that the native build drops can be the only user of an import or of a `mut`. `unused_assignments` is off at the root, so a value that only the dropped branch reads gives no warning either. (TGT3)
- Swift needs no allow list: swiftc 6.4.2 gives no unused or never-mutated warning when the only use is in an inactive `#if` branch.

**A branch that does not complete.** In a block, when one branch of a `native_if` does not complete (`../toolchain/ir.md`, section 4.7, rule 3) and the other completes, `legalize` moves the statements after the `native_if` in that block to the end of the branch that completes, and the printer prints them there (`../toolchain/ir.md`, section 11.4, row 21, rule 4; TEST2). So `#if (debug) { return 1 }` followed by `return 2` prints `#if DEBUG` / `return 1` / `#else` / `return 2` / `#endif` on Swift, and `#[cfg(debug_assertions)] { return 1; }` then `#[cfg(not(debug_assertions))] { return 2; }` on Rust. Written after the `native_if`, that code is unreachable in the builds where the first branch is active, and TEST3 fails: swiftc 6.4.2 with `-D DEBUG -warnings-as-errors` gives "code after 'return' will never be executed", and rustc 1.100.1 with `-D warnings` gives "unreachable statement" in a debug build, also with the allow lists of TGT3. The moved form compiles with no warning in both build modes, also when a local declared before the `native_if` is used only in the moved statements (measured for rulings R1-027 and R2-001).

A sample with all three kinds of name:

```canoa
import "swift:Foundation"

#if (swift && ios) {
  import "swift:UIKit"
  extern fn tap() { swift`UIImpactFeedbackGenerator(style: .light).impactOccurred()` }
}

export fn saved(count: int): string {
  #if (swift && ios) {
    tap()
  }
  let text = `saved ${count}`
  #if (debug) {
    text = `${text} (debug build)`
  }
  return text
}
```

Printed for Swift (one output for every system and both build modes):

```swift
import Foundation
#if os(iOS)
import UIKit
@MainActor func tap() { UIImpactFeedbackGenerator(style: .light).impactOccurred() }
#endif

@MainActor func saved(_ count: Int) -> String {
#if os(iOS)
    tap()
#endif
    var text: String = "saved \(count)"   // the template form of TGT4 in real output
#if DEBUG
    text = "\(text) (debug build)"
#endif
    return text
}
```

On Swift `saved` is `@MainActor` in every system, because the facts of a function do not depend on a native condition: a call of an `extern fn` in any branch counts (ASY3). (CD-interop-30) For TypeScript with `--release`, lowering drops the `#if (debug)` branch and keeps the rest. For Rust `#if (swift && ios)` is `false` and drops the first `#if`, and `#if (debug)` becomes `#[cfg(debug_assertions)] { ... }` inside the function; the `mut` of `text` is then unused in a release build, which the allow list of the module covers. The Swift form compiles with `-warnings-as-errors`: swiftc gives no "never mutated" warning for a change inside an inactive `#if` (run for this chapter).

### 7.3 How branches are checked

The checker checks every branch one time, with the set of configurations in which the branch exists (FFI4, SYN13). The summary of a module is the same on every target (FFI4).

**Configuration sets.** The set of all configurations of the package (section 7.2; for a library package, of the targets that it promises, PRJ4) is U. Each declaration, statement and use has a configuration set, the term of `types-and-checking.md`, section 2.4 (CD-interop-31):

1. A top-level item outside any `#if` has the set U.
2. The first branch of `#if (C)` that stands in a place with set S has the set {k ∈ S : C is true in k}; the `#else` branch has {k ∈ S : C is false in k}. Here every name, also a system name and `debug`, has its value of the configuration k.
3. Everything inside a branch has the set of the branch.

**Rules.**

1. **A use needs its declaration.** A use of a name with set S(u) is legal when the declaration that it resolves to exists in every configuration of S(u). Otherwise it is the error `missing-in-configuration`, which names the declaration and the configurations where it is missing, grouped by target: "`tap` does not exist on target `rust`, and on target `swift` when the system is not `ios`. Put the use inside `#if (swift && ios)`." This is the rule of FFI2 for an `extern` inside `#if`. The rule also holds for a member: a use `value.name()` or `Type.name()` needs the function in every configuration of the use, so the union of the sets of the functions of the type with that name (rule 2) must cover S(u). Otherwise it is the error `missing-in-configuration`.
2. **One name, two branches.** Two declarations of one name in one module are legal when their sets are disjoint and their signatures are equal by CD-types-3: the same kind, the same visibility, the same type parameters and constraints, the same parameter and result types (with `async` and the parameter modes), the same fields or variants. An inline `extern fn` and a host-form `extern fn` have the same kind. A use is then legal when the union of their sets covers S(u). Overlapping sets are the error `duplicate-name` ("`storageKey` is declared twice on target `ts` with platform `browser`"). (SYN3; CD-interop-31) The rule also holds for the functions of one type: two functions of one type with one name are legal when their sets are disjoint and their signatures are equal (CD-types-3). The `#if` can stand inside the `impl` or around the `impl` block, and a chain can hold more than two such functions. Overlapping sets are the error `duplicate-member`; different signatures are the error of this rule (SYN13). Two declarations in one list of items (`grammar.md`, section 5.4, rule 4) always overlap, also when the set of that list is empty. So they are `duplicate-name`, or `duplicate-member` for two functions of one type.

   **Imports.** The rule also holds for an imported name, for a name that a module re-exports, and for a module alias: two imports of one name, or an import and a declaration, are legal when their sets are disjoint. The set of an imported name is the part of its `#if` in which the module exports the name. A use needs the union of the sets, as above, and it means the declaration of the branch that the build has. (CD-interop-51)

   - Functions, `const`s and `let`s need equal signatures by CD-types-3, without the visibility: the importer sees only that the name is exported. A `const` or a `let` of one branch is not a `let` or a `const` of the other. Two aliases need one target type.
   - A record, an enum and an `extern type` need one declaration, which both branches can import, also through re-exports. Two types with the same fields are two types (TYP1), and a value of one could reach code that has the other.
   - A name of a `ts:` import and a Canoa name differ in the kind, and so do a function of `std` and another function. Two names of `ts:` imports need nothing: neither has a Canoa type.
   - For `import * as m`, the rule holds for each name `m.x` that both modules export; a name that one of them exports has the set of its branch.

   Different signatures are the error `branch-signature-mismatch` at the import. Two names of foreign imports with different prefixes never overlap (rule 3).
3. **Foreign names.** A name from a foreign import exists in the configurations of its target (FFI4). So a use of `document` outside `#if` in a package with the targets `ts` and `swift` is an error on `swift`.
4. **`extern type` entries.** A use of an `extern type` with set S(u) is an error when S(u) holds a configuration of a target for which the type has no entry (FFI2).
5. **Host functions.** A host-form `extern fn` needs a host function only on the targets of its set; its check line is printed only in the configurations of its set (inside the native condition on Swift and Rust).
6. **Types and facts.** A branch is type-checked one time; a Canoa type never depends on the configuration. In the control-flow graph each edge into a branch carries the configuration set of the branch (`types-and-checking.md`, section 14). The facts of a function (MOD7) are the union over all its branches: a call inside any branch counts for every configuration. (CD-interop-30)
7. **Other targets.** A use that is legal by these rules needs nothing else from the target: a branch whose set holds no configuration of a target is not lowered for it.

The set is a bit set: there are at most 4 + 2 + 10 + 10 = 26 configurations. The checker evaluates a condition on each configuration of S once.

## 8. Attributes

An attribute puts verbatim text in front of one generated declaration for one target (SYN13):

```canoa
@rust(#[inline])
@kotlin(@Deprecated("Use area2."))
@swift(@available(*, deprecated, message: "Use area2."))
@ts(/** @deprecated Use `area2`. */)
public fn area(width: float, height: float): float {
  return width * height
}
```

The four attributes land on the native entry `area` (section 10.1); the sample compiles with the settings of TEST3 on Swift, Kotlin and Rust (run for this chapter). Not every native attribute fits a native entry: Swift `@inlinable` fails, because the entry calls the internal body `cn_b_area` ("global function 'cn_b_area' is internal and cannot be referenced from an '@inlinable' function"), and Kotlin `@JvmStatic` fails on a top-level function. Such an error is an error of the target compiler (rule 5).

Rules (CD-interop-32):

1. **The forms** are `@ts(...)`, `@rust(...)`, `@swift(...)` and `@kotlin(...)`. The text is everything between the `(` after the tag and the matching `)`. Parentheses inside the text nest; nothing else is counted: there are no strings, escapes or comments inside the text. A text with unbalanced parentheses cannot be written as an attribute; it goes into a host file.
2. **Where.** An attribute stands before a top-level declaration: `fn`, `type`, `enum`, top-level `const` or `let`, an `extern fn` with a body, an `extern type`, and before a `fn` inside `impl`. Several attributes may stand before one declaration, each on its own line or on the line of the declaration. Anywhere else an attribute is the syntax error `misplaced-attribute` (CN1114; `grammar.md`, section 5.3, rule 1): before an `import`, a re-export, an `impl`, a `test`, a raw block, a `#if` or an `extern fn` without a body, and before a statement. An attribute for a target on which an `extern fn` with a body uses the host form (its body has no entry for that target) is `attribute-host-form` (CN4012), because there is no generated declaration for it. The two cases never meet, so one attribute gives at most one error (SYN13; `diagnostics.md`, section 7.7, CD-diagnostics-33).
3. **What is printed.** For its target the text is printed on its own line, immediately before the native declaration that carries the Canoa name, after the doc comment of the declaration and before every modifier (`export`, `pub`, `public`, isolation). Several attributes of one target are printed in source order. For the other targets an attribute prints nothing.
4. **The main declaration.** When one Canoa declaration prints several native declarations (a record type and its copy function, a `public` function and its body function, section 10.1), the text goes before the one that carries the Canoa name: the type, or the native entry of a `public` function.
5. **No check by Canoa.** The compiler does not read the text. The target compiler checks it (FFI11). This holds also for a control character or a direction control in attribute text. An attribute must not change the existence, the name, the signature or the isolation of the declaration (for example `#[cfg(...)]` in Rust or `@MainActor` in Swift); a program that does so is outside this specification, and its result is that of the target.
6. **Formatter.** The formatter keeps the text as it is and puts each attribute on its own line before the declaration.

## 9. The boundary

### 9.1 Where the boundary rules apply

The native signature of these functions uses the types of section 9.2 and no others (FFI9):

- an `extern fn`: the host function, or the generated function around inline text;
- a `public` function (MOD2), as native code sees it;
- a function value that crosses: an argument of function type of an `extern fn` or a `public` function, and a function value that one of them returns.

Every other generated function uses the internal forms of the target chapters (TGT2 to TGT5). Those forms can follow the facts (MOD7); the forms of this section never do, except the Swift isolation of a `public` function (FFI9, rule 6; MOD2).

### 9.2 Native types at the boundary

"Read-only" is a parameter without `&`; "`&`" is a parameter with `&`; "returned" is a result. A row with one entry for a target uses it in every position. `T'` is the native type of `T` in the same position. The rows for records and enums are for the records and enums of the packages of the build: a type of a `std` module has no row in 0.1 (section 9.3, rule 6). (The rows for a tuple, `char`, `Bytes` and `void` are those of issue 18 of the rulings.)

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `bool` | `boolean` | `bool` | `Bool` | `Boolean` |
| `float` | `number` | `f64` | `Double` | `Double` |
| `int` | `number` | `i64` | `Int` | `Long` |
| `i8`, `i16`, `i32` | `number` | `i8`, `i16`, `i32` | `Int8`, `Int16`, `Int32` | `Byte`, `Short`, `Int` |
| `u8`, `u16`, `u32` | `number` | `u8`, `u16`, `u32` | `UInt8`, `UInt16`, `UInt32` | `UByte`, `UShort`, `UInt` |
| `i64`, `u64` | `bigint` | `i64`, `u64` | `Int64`, `UInt64` | `Long`, `ULong` |
| `f32` | `number` | `f32` | `Float` | `Float` |
| `char` | `number` (the code point) | `char` | `Unicode.Scalar` | `Int` (the code point) |
| `string`, read-only | `string` | `&str` | `String` | `String` |
| `string`, returned | `string` | `String` | `String` | `String` |
| `void` | `void` | `()` | `Void` | `Unit` |
| `Bytes`, read-only | `Uint8Array` | `&[u8]` | `[UInt8]` | `ByteArray` |
| `Bytes`, returned | `Uint8Array` | `Vec<u8>` | `[UInt8]` | `ByteArray` |
| `T?` | `T' \| undefined` | `Option<T'>` (`Option<&str>`, `Option<&Todo>` for a read-only parameter) | `T'?` | `T'?` |
| `T[]`, read-only | `readonly T'[]` | `&[T']` | `[T']` | `List<T'>` |
| `T[]`, `&` | `T'[]` | `&mut Vec<T'>` | `inout [T']` | `MutableList<T'>` |
| `T[]`, returned | `T'[]` | `Vec<T'>` | `[T']` | `MutableList<T'>` |
| `Map<K, V>`, read-only | `ReadonlyMap<K', V'>` | `&CnMap<K', V'>` | `CnMap<K', V'>` | `Map<K', V'>` |
| `Map<K, V>`, `&` | `Map<K', V'>` | `&mut CnMap<K', V'>` | `inout CnMap<K', V'>` | `MutableMap<K', V'>` |
| `Map<K, V>`, returned | `Map<K', V'>` | `CnMap<K', V'>` | `CnMap<K', V'>` | `MutableMap<K', V'>` |
| `Set<T>` | as `Map`: `ReadonlySet<T'>`, `Set<T'>` | `&CnSet<T'>`, `&mut CnSet<T'>`, `CnSet<T'>` | `CnSet<T'>`, `inout CnSet<T'>` | `Set<T'>`, `MutableSet<T'>` |
| tuple `[A, B]`, read-only | `readonly [A', B']` | `&(A', B')` | `CnTuple2<A', B'>` | `CnTuple2<A', B'>` |
| tuple `[A, B]`, returned | `readonly [A', B']` | `(A', B')` | `CnTuple2<A', B'>` | `CnTuple2<A', B'>` |
| record, read-only | the generated type | `&T` | the generated type | the generated class |
| record, `&` | the generated type, changed in place | `&mut T` | `inout T` | the generated class, changed in place |
| record, returned | the generated type | `T` | the generated type | the generated class |
| enum, read-only or returned | the generated type | `&T`; `T` when returned | the generated type | the generated class or interface |
| `&` on a number, `bool`, `char`, `string`, an enum, an optional, a tuple or a value of a type parameter | the VAL6 form: the new value is returned, and a function with a result, or with two such parameters, returns the generated holder of VAL6 | `&mut T'` | `inout T'` | the VAL6 form; `&string` is a `StringBuilder` |
| `extern type`, read-only (FFI9) | its native type | `&T` | its native type | its native type |
| `extern type`, returned (FFI9) | its native type | `T` | its native type | its native type |
| a function value `(A) => R` | `(a: A') => R'` | `Rc<dyn Fn(A') -> R'>` | `@escaping @MainActor (A') -> R'` as a parameter; `@MainActor (A') -> R'` as a result | `(A') -> R'` |
| `async fn ...: R` | the function returns `Promise<R'>` | `async fn`; the future is not `Send` | `async` | `suspend` |
| `Result<T, Error>` as the result of an `extern fn` (ERR5) | the function returns `T'` and can throw | returns `Result<T', E>` with `E: Display` | `throws`, returns `T'` | returns `T'` and can throw |
| `Result<T, E>` elsewhere (FFI9, rule 8) | the generated union | `&Result<T', E'>`; `Result<T', E'>` when returned (note 7) | `CnResult<T, E>`, the enum of the runtime | the generated sealed interface |
| `Error` | `CnError`, an object type `{ name: string; message: string }` of the runtime | `&cn_rt::CnError`; `cn_rt::CnError` when returned (note 7) | `CnError` | `CnError` (FFI9) |
| a type parameter `T` | `T`, and a hidden parameter `cn_p<i>_copy: (v: T) => T`, where `i` is the position of `T` (note 4), and one hidden parameter for each derived function that a constraint of `T` names | `&T`; `T` when returned (note 7); with the bound `T: Clone` and the bound of each constraint | `T`, with the protocol of the runtime for each constraint | `T`, and the hidden parameters `cn_p<i>_copy: (T) -> T`, one for each derived function that a constraint of `T` names, and `cn_p<i>_list: () -> MutableList<T>` |

Notes on the table:

1. **Fixed-width numbers and `char`** follow the NUM table (FFI9; NUM6). In TypeScript `i64` and `u64` are `bigint`.
2. **`Map` and `Set` on Swift and Rust** are the runtime types `CnMap` and `CnSet`, which are `public` there and convert to and from the native dictionary and set with one call (TGT6).
3. **Tuples.** Swift and Kotlin use the runtime structs `CnTuple2` to `CnTuple6` (TGT4, TGT5). A tuple of more than six elements is an error on every target (TGT4).
4. **Hidden parameters of generic functions** (TYP13; FFI9). On TypeScript and Kotlin they follow the declared parameters in three groups: first the copy function of each type parameter, in the order of the type parameters; then the constraint functions: for each type parameter in its order, one function for each derived function that its constraints name (equality, order, the two text functions, codec; TYP13), in the order in which the constraints are written (`Hashable` names the equality, and `Comparable` names the equality and then the order, because both imply `Equatable`; TYP7); then, on Kotlin, the list factory of each type parameter, in the order of the type parameters. A boundary function always takes all three groups (TYP13: no fact removes one). On Kotlin it takes the list factory also in the plain form `MutableList<T>` of TGT5, where generated code does not use it. The hidden parameter of kind `k` of the type parameter at position `i` is named `cn_p<i>_<k>` (`../toolchain/ir.md`, section 12.5; ID3). `i` counts from 0, like every other position of the IR, so the first type parameter has the position 0. `k` is `copy`, `eq`, `cmp`, `show`, `inner`, `jsonw`, `jsonr` or `list`. `Display` names `show` and then `inner`: the text at the top level and the text inside another value (STR7). So `first<T>` takes `cn_p0_copy`, and on Kotlin also `cn_p0_list`. The derived functions of a type are named `cn_<kind>_<T>` (`cn_copy_Todo`, `cn_eq_Todo`; `../toolchain/ir.md`, section 8.2). The name table of each target spells both kinds of names (MOD5), and the target chapters give the native types of the constraint functions. A native caller passes the copy function of its type: the generated copy function of a Canoa type (`cn_copy_Todo`, `::cn_copy_Todo`), the identity function for a type that is shared (VAL3) or that is an `extern type`; and the generated derived functions of the type for the constraints. For `inner` a native caller passes the `cn_inner_<T>` function of the type when the type has one. For a `string`, a `char`, a number and a `bool` it passes the runtime function that the target chapter names (on TypeScript `cn_quote` for a `string` and `cn_quoteChar` for a `char`). For every other type it passes the text function of the type. No hidden parameter checks a value of a type parameter: the entry checks such a part only when the type argument is known (section 9.4, rule 6). The hidden check function is [next]. In 0.1 a `public` function and an `extern fn` have no `Json` constraint (section 10.1, rule 13), so a native caller passes no `jsonw` and no `jsonr` function.
5. **Inline record types** cannot stand in a `public` signature (FFI9, rule 6): the error `inline-record-in-public`. In an `extern fn` signature an inline record type is the generated type of PRJ7, which a host function can name. On Rust, Swift and Kotlin its name is `CnRec`, then for each field `_` and the field name, with every `_` of the field name written `_0`; it has one type parameter for each field, in the order that the type writes (PRJ7). So `{ x: A, y: B }` is `CnRec_x_y<A, B>`, and `{ first_name: A }` is `CnRec_first_0name<A>`. A host function writes `crate::canoa::cn_rec::CnRec_x_y<A, B>` in Rust, `CnRec_x_y<A, B>` in the Swift module, and `<base>.CnRec_x_y<A, B>` in Kotlin; in TypeScript the type is an object type. Such a name is one of the generated names that native code may use (section 9.5, "may not" rule 8). (PRJ7)
6. **Kotlin lists** from native code have the type `List<T>` or `MutableList<T>`, never a primitive list class; generated code converts with the `of` function of the list class where it stores such a list into a place whose type is a primitive list class (FFI9, rule 3; TGT5).
7. **Rust parameters** of a `public` function are never an owned value (TGT3): the table writes `&` or `&mut` for every type that is not `Copy` in Rust. A type that the table writes without `&` (`bool`, a number, `char`, and `Option` of one of these) is passed by value: `pub fn area(width: f64, height: f64) -> f64`.
8. **No row, no boundary.** A type that has no row in this table cannot stand in the signature of an `extern fn` or of a `public` function, at any depth: `Task<T>`, `TextWriter`, `Range`, `never`, and in 0.1 every type of a `std` module (`json.JsonError`, `http.Request`, `http.Headers`; FFI9, rule 6). It is the error `boundary-type` (`types-and-checking.md`, section 12.4), which names the type. For a `std` type the error adds the fix "declare a `public type` with the fields that native code needs".

### 9.3 The rules of the boundary

These are the rules of FFI9, with what an implementer needs.

1. **Names** follow MOD5. A Swift function at the boundary has no argument labels: every parameter is `_ name: Type`.
2. **A read-only parameter is a view.** The native function does not change it and does not keep it; to keep it, it copies it. The read-only native type lets the target compiler refuse a change: one level deep in TypeScript (`readonly T[]`, `ReadonlyMap`) and Kotlin (`List`, `Map`); fully in Rust (`&`); Swift copies by itself (value types). Below the first level in TypeScript and Kotlin the rule is a contract that no tool checks.
3. **A result is owned by the caller.** A native function returns a value that nothing else holds: a new array, a new record. In Kotlin a list that comes from native code has the list type of the table (rule 6 of section 9.2).
4. **An `&` parameter** can be changed during the call only. A parameter of function type is kept: the native function may store it and call it later, on the thread of the isolate (section 11). In Swift a `public` function with a parameter of function type is `@MainActor` (ASY3). A parameter of function type has no `&` (section 10.1, rule 12).
5. **Values from native code are checked.** An `int` that comes from native code is checked at every depth of the value: it is a whole number in the range of NUM1, else a trap (`conversion out of range`). The check of a collection is one pass over its elements at each entry: a `public` function with a read-only `int[]` parameter checks every element at each native call (FFI9, rule 5; O13). A `string` that comes from native code follows G10, point 10: a lone surrogate half from TypeScript or Kotlin is not checked in 0.1. Section 9.4 gives the exact work.
6. **A `public` signature** names only `public` types, prelude types and `extern type`s. A type of a `std` module (`json.JsonError`, `http.Request`, `http.Headers`) is none of these. In 0.1 it has no row in the table of section 9.2: the rows for records and enums are for the records and enums of the packages of the build. So a `std` type stands in no `public` signature and in no `extern fn` signature, at any depth. A program that gives such a value to native code declares a `public type` with the fields that native code needs, and converts. STD4 lists the `std` types at the boundary as [next] (FFI9, rule 6).
   - An inline record type in it is an error; the fix declares a `public type`.
   - No parameter mode appears in it (MOD2): a data parameter is read-only on every target, and the result is owned (C-2). `&` is written by the developer and is part of the signature.
   - Only the Swift isolation follows the facts (ASY3). It is recorded in `.canoa/api/swift.txt` (section 10.2), and `canoa check` warns when a body edit changes it.
   - A `public` generic function always takes the copy function of every type parameter, and so does a generic `extern fn` (TYP13).
7. **Hover.** The language server shows, on hover, the native signature of a `public` or `extern` declaration for each configured target (TOOL7). For each configured target, the text is the entry of the declaration that section 10.2 makes, without `<kind> <name>: `: the native text and its marks. For a `public` declaration it is the line that `canoa sync` writes for it in `.canoa/api/<target>.txt`, made from the current sources. A declaration that is `extern` and not `public` has no line there, and the same path makes its entry (section 10.2, rule 6).
8. **`Result` in a `public` signature** is the enum `CnResult` of the runtime on Swift, with the cases `ok` and `err` (Swift's own `Result` needs an error type that conforms to `Error`), `Result<T, E>` on Rust, and the generated union or sealed interface on TypeScript and Kotlin.
9. **A trap in a library.** When native code calls a `public` function and it traps (ERR3, point 7):
   - Rust: the panic unwinds to the caller with the payload `CnTrap`;
   - TypeScript and Kotlin: the caller gets the `CnTrap` exception (in TypeScript the `Error` marked with `Symbol.for("canoa.trap")`, tested with `cn_isTrap(e)`);
   - Swift: `fatalError` with the line of ERR2.
   Status 70, the flush, the panic hook, the process handlers and the signal handlers belong to `cn_main` only. The host decides what to do.

### 9.4 The entry conversion

The **entry conversion** of a value of Canoa type T is the work of rule 5 (and of TGT2, `null` rule 2) on a value that enters Canoa from native code. (FFI9, rule 5)

**Where it runs.**

| Entry | Where the emitter prints it |
| --- | --- |
| the result of a host-form `extern fn` | around the call, at the call site (FFI2) |
| the result of an inline `extern fn` | inside the generated function, around the text (section 3.3, rule 4; FFI2) |
| the awaited value of an `extern async fn` | the same, after the `await` (FFI2) |
| a parameter of a `public` function | in the native entry of the function (section 10.1) |
| a parameter of a Canoa function value that native or foreign code calls | in a wrapper made where the function value is given to native or foreign code (an argument of an `extern fn`, the result of a `public` function, a value given to foreign code, section 6.5) |
| the result of a native function value that Canoa calls | in a wrapper made where the native function value enters (the result of an `extern fn`, a parameter of a `public` function, a conversion of a foreign value) |
| a foreign value at a conversion position (TypeScript) | the conversion of section 6.4, which also copies |

A wrapper is made only when the work of its parameter or result types is not empty. A wrapper is a new function value; its identity differs from the identity of the wrapped function (a function value has no identity in Canoa). A function value below the top of a value gets no wrapper (rule 1).

**The wrappers compose.** A wrapper converts each value that crosses through it, at the top of that value. The wrapper of a native function value gives each Canoa function value that Canoa passes to the native function the wrapper of a Canoa function value given to native code. The wrapper of a Canoa function value given to native code gives the same wrapper to a Canoa function value that it returns. So the work of a function type also counts the function types of its parameters and of its result, and a wrapper is made when that work is not empty.

**Foreign code** is not bound by section 9.5, so its values get the conversion of section 6.4 at every depth. A foreign function value converted to a Canoa function type gets the wrapper of the row "function" of section 6.4. A Canoa function value given to foreign code gets the wrapper of section 6.5, rule 4.

**What it does.** For a value of type T it visits every part of the value whose type needs work, and does:

| Part of type | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `int` | trap unless `Number.isSafeInteger(v)`; at the top of the value, `-0` becomes `0` | trap unless -(2^53 - 1) ≤ v ≤ 2^53 - 1 | the same as Rust | the same as Rust |
| `i8` to `u32` | trap unless a whole number in the range of the type; at the top of the value, `-0` becomes `0` | none | none | none |
| `i64`, `u64` | trap unless `BigInt.asIntN(64, v) === v` (`asUintN` for `u64`) | none | none | none |
| `f32` | at the top of the value, `Math.fround(v)`; below it, none | none | none | none |
| `char` | trap (`invalid char`) unless a scalar value | none | none | trap (`invalid char`) unless a scalar value |
| `T?` at the top of the value | `v ?? undefined` | none | none | none |
| a record, an enum payload, a tuple, an array, a map or a set | visit the parts that need work | the same | the same | the same |
| a function value | at the top of the value, a wrapper, as above; below it, none (rule 1) | the same | the same | the same |

Rules:

1. Outside section 6.4 the entry conversion copies nothing and writes no part of a value: a result is owned by the caller (rule 3), and a read-only parameter is a view (rule 2). It changes only the **top** of the value: the value itself, and for a value of type `T?` the top of its `T`. Below the top it only checks: the checks of an `int`, a fixed-width number and a `char` run at every depth (FFI9, rule 5), and on TypeScript a test of absence there is `!= null`. So, on TypeScript, a `-0` of a whole-number type, an `f32` that `Math.fround` would change and a `null` below the top pass unchanged, and a native function value below the top gets no wrapper. Section 9.5 forbids them to native code (may-not rules 5 and 11). (CD-ts-51)
2. A type whose parts need no work has an empty conversion, and the emitter prints nothing. On Rust such a type has no `int` inside, and its top is not a function type whose wrapper is not empty.
3. The cost of a check on a collection is one pass over its elements, at each entry. A `public` function with a read-only `int[]` parameter checks every element at each native call (FFI9, rule 5; O13).
4. A check that fails is a trap at the entry, with the line of ERR2.
5. The runtime functions of the checks are `cn_convTrap` and `cn_charTrap` in TypeScript (section 6.11), `cn_rt::int_in` in Rust, `cnIntIn` in Swift and Kotlin, and the checks of a `char` in Kotlin `cnCharIn`.
6. **Type arguments and type parameters.** The visit puts in the type arguments of a generic named type: in `Box<int>` the field `value: T` is an `int`, and every target checks it. The visit expands a named type in place, except a record or an enum that holds itself, directly or through other types. Such a type has one check function in each file that needs it (`../toolchain/ir.md`, section 4.3, rule 11). The function checks the parts of the type, and it calls itself, or the check function of another such type, for each part of such a type, so the visit ends. It calls `cn_f<i>` on a part whose type is its type parameter `i`. It takes one check function for each type parameter of the type, in order (`cn_f0`, `cn_f1`, ...). A caller passes, for each type argument, a function that runs the visit of that type argument on its value. It passes a function that does nothing when the type argument needs no work or is a type parameter of the boundary function, and inside a check function it passes its own `cn_f<i>` on for its type parameter `i`. A use whose type, with its type arguments put in, needs no work gets no call. The check function is the member `cnIn` in Kotlin (`../targets/kotlin.md`, section 5.10), and the private function `cn_in<n>` in TypeScript, Swift and Rust. It only checks: it changes nothing and makes no wrapper (rule 1). A part whose type at the entry is a type parameter of the function where the conversion runs gets no work in 0.1. This covers a value of `T` in four places: the native entry of a generic `public` function, the generated function of a generic inline `extern fn`, the call of a generic `extern fn` inside a generic function, and the wrapper of a native function value of generic type. Only the native caller knows the type argument, and TYP13 has no run-time type test (FFI9, rule 5). Section 9.5, may-not 12 gives the rule for native code. The check is [next].

### 9.5 What hand-written native code may do with a value

**May:**

1. read a read-only parameter during the call;
2. copy a read-only parameter, or a part of it, and keep the copy;
3. change an `&` parameter during the call, within its type;
4. keep a parameter of function type and call it later, on the thread of the isolate (section 11);
5. keep, pass and compare a value of an `extern type` (a reference);
6. return a new value of the native result type;
7. call `public` Canoa functions, also from inside a host function that Canoa called (a re-entrant call): generated code holds a borrow of module state across a call only when nothing that the call runs can write that state, and a call of an `extern fn` can write every state (`values-and-ownership.md`, section 6.2; ERR3, point 6; TGT3);
8. throw, in an `extern fn` whose Canoa result is `Result<T, Error>` (section 3.7);
9. in TypeScript, leave out the key of an optional field of a `public` record type, which is `name?: T | undefined` (section 10.1, rule 5; TGT2). The read of the missing key gives `undefined`, which is `null`. `json.encode` of a type that holds such a record type does not take the `JSON.stringify` path (STD3), so a key that Canoa code sets later does not change the text.

**May not:**

1. change a read-only parameter, at any depth, also where the native type does not stop it (rule 2);
2. keep a read-only parameter or a part of it after the call returns, or keep an `&` parameter after the call;
3. return a value that it still holds or changes later, or that another part of the program holds (rule 3);
4. give Canoa an `int` outside the range of NUM1, a fixed-width number outside its range, or a `char` that is not a scalar value, as a result or as an argument (they trap at the entry);
5. give `null` for a non-optional type, as an argument or a result, or leave out a key of a generated record except as May 9 allows (TGT2: a record has every key); `tsc` refuses both in typed host code. In TypeScript, also do not give, below the top of a value (an element, a field, a payload field, a key or a value of a map, a part of a tuple; section 9.4, rule 1), `null` for an absent value, `-0` for `int` or for `i8` to `u32`, or an `f32` value that is not a 32-bit float, because the entry conversion changes only the top. And do not give, at any depth, a record object or an object of an enum variant whose own enumerable string keys are not the keys of its generated type in their order (a key that May 9 lets it leave out excepted), or that has another key: `json.encode` can write the keys of the object as they stand (`../targets/typescript.md`, section 6.4). `tsc` refuses only the nested `null` in typed host code;
6. call Canoa from another thread than the thread of the isolate, except a free function (section 11);
7. depend on the identity of a Canoa value: a value can be copied at any store (VAL1, VAL3);
8. depend on the order of the fields of a generated record type beyond the order of the declaration, or on a generated name that starts with the reserved prefix. The exceptions are the names of this chapter, each only on the targets whose output or runtime declares it, as the target chapters list them (`cn_check`, `cn_main` and `cnMain`, `cn_isolate`, `cn_isTrap`, `CnTrap`, `CnMap`, `CnSet`, `CnTuple2` to `CnTuple6`, `CnError`); the hidden parameters `cn_p<i>_<k>` and the derived functions `cn_<kind>_<T>` of a type (section 9.2, note 4), which the name table of each target spells (MOD5); the PRJ7 names of inline record types in an `extern fn` signature (section 9.2, note 5); and the boundary names that the target chapters list (the Swift enum `CnResult` of the runtime, the constraint functions);
9. throw, in an `extern fn` whose Canoa result is not `Result<T, Error>`: the exception is the trap `foreign exception` (ERR5);
10. resume Canoa code on another thread from an async host function (section 3.6, rule 3);
11. give Canoa, below the top of a value, a function value that returns a value that the entry conversion of its result type would refuse or change, or call a function value that Canoa gave below the top of a value with an argument that the entry conversion of its parameter type would refuse or change. This holds on every target, because no wrapper stands below the top (section 9.4, rule 1);
12. give Canoa, in a part whose type at the entry is a type parameter (section 9.4, rule 6), a value that the entry conversion of the type argument would refuse or change. Examples: an `int` that is not a whole number in the range of NUM1 (`1.5` in TypeScript), a fixed-width number outside its range, a `char` that is not a scalar value; in TypeScript `-0` for `int` or for `i8` to `u32`, an `f32` value that is not a 32-bit float, or `null` for an absent value; and on every target a function value whose parameter or result types need work (the entry would wrap it);
13. change the content of a `Bytes` that it gave to Canoa or got from Canoa, as an argument or a result. `Bytes` is a shared type (VAL3), so Canoa keeps it, passes it on and returns it without a copy. On TypeScript and Kotlin the native type is a buffer that can change (`Uint8Array`, `ByteArray`), and native code that wants to write in it copies it first. Rule 3 of section 9.3 does not make such a result free to change. (CD-interop-52)

A program whose native code breaks a "may not" rule is outside this specification: its result is not fixed by G1. Where a target compiler can refuse the break (rule 2 of section 9.3, the thread rule on Swift), it does.

## 10. Native code calls Canoa

### 10.1 `public` declarations

Native code calls Canoa through `public` declarations (FFI8, MOD2), with the native signature of section 9 and the thread rule of section 11.

1. **What `export` and `public` give.** `export` makes a declaration visible to the project and to dependent packages; in TypeScript an `export` name is emitted as written, so a TypeScript file of the same package can import it (MOD2). `public` makes a declaration part of the native API on every target, with the stable names of MOD5 and the native signature of FFI9.
   A TypeScript file that calls an `export` function that is not `public` calls its internal form (section 9.1): no entry conversion runs, nothing turns a failure into `CnTrap`, and the parameters follow the facts, so the function may keep an argument (VAL5). Such a caller follows section 9.5 and, in addition, passes values of the right range (an `int` is a safe integer) and does not use or change an argument of a type that is not shared (VAL3) after the call. A TypeScript file that needs the checks calls a `public` function. (CD-interop-45)
2. **Names.** A `public` name is converted by the fixed rule of MOD5 and by nothing else: `camelCase` functions in TypeScript, Swift and Kotlin, `snake_case` in Rust; types keep their names; a Swift function has no argument labels; a reserved word is escaped. Two `public` names that are equal after conversion are an error.
3. **No body changes a `public` signature** (MOD2): data parameters are read-only, function parameters are kept, the result is owned, and a generic function takes the copy function of every type parameter. Only the Swift isolation follows the facts.
4. **The native entry and the body** (CD-interop-37). For each `public` function the emitter writes two native functions:
   - the **native entry**: it has the `public` name and the native signature of section 9.2; it runs the entry conversion of each parameter (section 9.4); on TypeScript, Kotlin and Rust it turns a native failure that generated code relies on (ERR2), and a foreign exception, into `CnTrap` (ERR3, point 7; `catch_unwind` with `resume_unwind` of a `CnTrap` payload in Rust, a `catch` in TypeScript and Kotlin); it passes a limit (G10, point 8) on unchanged (ERR3, point 3); then it calls the body;
   - the **body**: the function itself, with the name `cn_b_<name>` (MOD5 rules for the rest of the name) and the visibility `export` (MOD2): `export` in TypeScript, `pub(crate)` in Rust, internal in Swift, and the modifier of `export` in Kotlin (`../targets/kotlin.md`, section 3.3). So every module of the build unit can call it. It is not part of the native API: the recorded API does not list it (section 10.2), and native code does not call it (section 9.5, "may not" rule 8).
   Canoa code calls the body, so the checks and the catch run only for native callers. A `public` function used as a function value inside Canoa is the body. On Swift, where a trap cannot be caught (ERR3, point 5), the native entry only converts.
5. **Types.** A `public` record type is the generated type with public fields: TypeScript `export type` whose optional fields are `name?: T | undefined` (TGT2); Rust `pub struct` with `pub` fields; Swift `nonisolated public struct` with a written `nonisolated public init` (TGT4, ASY3); Kotlin a class with `var` fields. A `public` enum is the generated union, `pub enum`, `nonisolated public enum`, or `sealed interface` / `enum class`.
6. **Generic functions.** A native caller passes the hidden parameters of section 9.2 (row "type parameter").
7. **Async functions.** A `public async fn` is native async on each target (section 9.2). On Rust its future is not `Send` and runs on the current-thread runtime of the isolate (section 11).
8. **Traps.** What a native caller sees when the function traps is rule 9 of section 9.3.
9. **Libraries.** A build unit without `main` is a library; native code calls its `public` declarations, and it has no `cn_main` (MOD3). A native project with no Canoa code of its own uses a library package through a `canoa.json` that lists it as a dependency (PRJ4).
10. **Defaults, rest and pattern parameters.** The native entry declares every parameter, with no native default: a native caller passes every argument, and the default values of Canoa serve only Canoa callers. For a parameter `name?: T` with no value, a native caller passes the absent value of the row `T?` of section 9.2: `undefined` in TypeScript, `None` in Rust, `nil` in Swift and `null` in Kotlin. JavaScript code without types can also pass `null` or leave the argument out. The TypeScript native entry turns `null` into `undefined`, and a left-out argument is `undefined` (section 9.4). A rest parameter `...xs: T[]` is the read-only parameter `xs` of type `T[]` in the native signature. A parameter of a `public` function, also of a function of the `impl` of a `public` type (SYN12), is a name, not a pattern and not `_`, because the native signature needs the name (SYN1); a pattern parameter there is an error whose fix takes the parameter by name and destructures it in the body. For `_` the error has no fix. (CD-interop-47)
11. **Bindings.** A `public` top-level binding follows MOD2. It is a `const` with one name. Its type, after aliases, is `bool`, `int`, `float`, a fixed-width number type, `char`, `string` or a `public` enum without payload. Its initializer is one literal of that type (`types-and-checking.md`, section 12.6, rule 1) or one variant of that enum. It is a plain binding, and native code reads it as the native constant of the target chapter. For the Canoa name `limit` (MOD5): `export const limit: number = 10;`, `pub const LIMIT: i64 = 10;`, `nonisolated public let limit: Int = 10`, `const val limit: Long = 10L`. It has no native entry, no check and no thread test. Any other `public` top-level binding is the error `public-binding`; native code reaches that state through a `public fn` (rule 4). A binding gets at most one of `exported-lambda`, `public-binding` and `export-needs-type`, in this order (`types-and-checking.md`, section 3.6). Native access to other module state is [next].
12. **No `&` function value.** A parameter of a `public` function, also of a function of the `impl` of a `public` type, and a parameter of an `extern fn` do not have both `&` and a function type, optional or not, also through an alias: `fn retry(&next: () => int)` is legal Canoa (VAL6), but the table of section 9.2 has no `&` row for a function value, and a changed function value would need the wrappers of section 9.4 in both directions. Such a parameter is the error `boundary-amp-function` at its type. A function that changes a function value takes it without `&` and returns the new one. An `extern fn` that is also `public` gets the error once, as an `extern fn` (`diagnostics.md`, section 7.7). (CD-interop-48)
13. **No `Json` constraint.** In 0.1 no type parameter of a `public` function or of an `extern fn` has the constraint `Json`. A native caller would pass the codec of its type (note 4 of section 9.2), but no codec of a Canoa type is part of the native API: on TypeScript and Kotlin the JSON items are `Private` and stand only in the modules that use them (`../toolchain/ir.md`, section 8.1, rules 3 and 7), and the rule is the same on the four targets (G1). Such a constraint is the error `boundary-json-constraint` at the word `Json`. A program passes the JSON text as a `string` and decodes it in Canoa. An `extern fn` that is also `public` gets the error once, as an `extern fn` (`diagnostics.md`, section 7.7). The JSON items of a `public` type for native callers are [next] (section 14). (CD-interop-49)

A sample library (`shared/src/todo.cn`):

```canoa
public type Todo = { id: int, title: string, done: bool = false, note?: string }

public fn addTodo(&list: Todo[], title: string): Todo {
  const todo: Todo = { id: list.length + 1, title }
  list.push(todo)
  return todo
}

public fn summary(list: Todo[]): string {
  let done = 0
  for (const t of list) {
    if (t.done) { done++ }
  }
  return `${done} of ${list.length} done`
}
```

The native API that each host sees is the recorded API of section 10.2, below.


### 10.2 The recorded API

`canoa sync` and `canoa build` write the native signatures of all `public` declarations of the build unit to `.canoa/api/<target>.txt`, one file for each configured target (`ts.txt`, `rust.txt`, `swift.txt`, `kotlin.txt`). The user commits these files (MOD2, PRJ6). The Swift isolation is recorded in `swift.txt` (MOD2), and the mark `free` of section 11 in every file (FFI10).

**The exact format** (CD-interop-38):

1. The file is UTF-8 with line ends `\n` (LF) and ends with one line end.
2. The first line is `canoa-api 1 <target>`, with the target name `ts`, `rust`, `swift` or `kotlin`. `1` is the version of the format.
3. Then, for each module that has at least one `public` declaration, in the byte order of the module path: one empty line, the line `module <path>`, and one entry line for each `public` declaration of the module, in the byte order of the Canoa name; two entries with one name (declarations in disjoint `#if` branches, section 7.3) are in source order. The module path is the path of the module without its extension, relative to the source folder; a module of a dependency package starts with the package name (`shared/todo`, MOD1).
4. An entry line is `<kind> <name>: <native text>`, followed by marks, if any:
   - `<kind>` is `fn` (also an `extern fn` that is `public`), `type` (a record type, an alias or an `extern type`), `enum` or `const` (a `public` binding is a `const`, section 10.1, rule 11);
   - `<name>` is the Canoa name; a function inside `impl` is `<Type>.<name>`;
   - `<native text>` is the head of the native declaration as the printer of the target writes it: for a function the native entry of section 10.1 up to its body, with the Swift isolation word in front; for a type the declaration with its fields or variants and with the Swift isolation word in front (`nonisolated`; a Swift `typealias` has none, TGT4). It leaves out the members that the printer adds (derived members, the written `init` of a Swift record, the written `init?(rawValue:)` of a Swift enum with raw values, accessors), conformances, attributes of section 8 and bodies. The raw type of a Swift enum stays (`nonisolated public enum Align: String { ... }`). For a `const` or a `let` that is a plain binding, the native text is the declaration up to its type. For one that is a lazy cell, it is the head of its access `cn_get_<x>`, a function. Both have the Swift isolation word in front (`nonisolated public let limit: Int`, `@MainActor public var count: Int`, `@MainActor public func cn_get_table() -> [Int]`). A name of a pattern binding is plain or lazy as its cell is (`../toolchain/ir.md`, section 4.3, rule 2). Every run of white space, line ends included, is one space; there is no space after `(`, `[` or `<`, and none before `)`, `]`, `>`, `,` or `;`;
   - the marks, in this order, each after one space: `[free]` for a free function (section 11); `[if <condition>]` for a declaration inside `#if`. The condition is the conjunction of the conditions of the enclosing branches, from the outer one to the inner one; an `#else` branch gives `!(C)` (`!C` when `C` is one name). Each name whose value is the same in every configuration of this target in the package (the target names, the system names on `ts` and `kotlin`, a platform name when the target has one platform) is replaced by that value, and the condition is simplified by step 2 of section 7.2. A condition that becomes `true` gives no mark; a declaration whose condition becomes `false` has no entry in this file. The condition is written with `!` directly before its operand, `&&` and `||` with one space on each side, and parentheses only where the precedence of section 7.1 needs them: `[if ios && !debug]`.
5. The text depends only on the sources and the options (TOOL12). `lower_api` of `canoa_lower` makes the IR declarations of the `public` declarations (`ApiDecls::Public`) from the signatures and the facts, with no bodies. `legalize(api, caps(target))` runs on them, because a head depends on marks that `legalize` sets (`../toolchain/ir.md`, section 12.7). `print_api` of the emitter of each target prints them with the same function that prints a head in the module file (`../toolchain/architecture.md`, section 11.5; TOOL3, TGT7). So a recorded line is equal to the head in the generated file by construction (MOD2).
6. **One declaration.** For the hover (section 9.3, rule 7), `lower_api` takes one declaration that is `public` or `extern` (`ApiDecls::One`), and `legalize` and `print_api` run on it as in rule 5. A `public` declaration gives the line of rule 4. A declaration that is `extern` and not `public` gives an entry by the same rules, with this native text:
- An `extern fn` with inline text for the target: the head of its generated function as the module file prints it (section 3.3), with its isolation and visibility words. On Swift: `@MainActor private func nowMs() -> Int`.
- An `extern fn` in the host form on the target: the head of its host function (section 3.2). It has the native name of MOD5, the parameter names of the declaration, the hidden parameters of TYP13 as a `public` generic function of the target writes them, and the types of its check line (section 3.4). For `extern fn deviceName(): string` it is `export function deviceName(): string`, `pub fn device_name() -> String`, `func deviceName() -> String` or `fun deviceName(): String`. Swift writes no isolation word, because a host function may have either (section 3.2, rule 5). An async host function has the first form of the column "Host function" of section 3.6: `export async function loadNote(id: number): Promise<string | undefined>`, `pub async fn load_note(id: i64) -> Option<String>`, `func loadNote(_ id: Int) async -> String?`, `suspend fun loadNote(id: Long): String?`. A result `Result<T, Error>` has the form of section 3.7. Rust writes its error type `impl std::fmt::Display`, because the host may return any type with `Display`. For `extern fn readSetting(key: string): Result<string, Error>` it is `export function readSetting(key: string): string`, `pub fn read_setting(key: &str) -> Result<String, impl std::fmt::Display>`, `func readSetting(_ key: String) throws -> String` or `fun readSetting(key: String): String`.
- An `extern type`: the alias that the module file declares for it (section 3.10, rule 5), with its visibility: `type View = HTMLElement;`, `typealias View = android.view.View`. On a target whose module file declares no alias for it, the native text is its entry: `UIView` on Swift (`../targets/swift.md`, section 5.9). An `extern type` with no entry for the target gives no entry.
Such an entry can have the mark `[if <condition>]` and never has `[free]` (FFI10). A target where its condition is false gives no entry. The entry goes to no file.

`.canoa/api/swift.txt` for the sample library:

```text
canoa-api 1 swift

module todo
type Todo: nonisolated public struct Todo { public var id: Int; public var title: String; public var done: Bool; public var note: String? }
fn addTodo: nonisolated public func addTodo(_ list: inout [Todo], _ title: String) -> Todo [free]
fn summary: nonisolated public func summary(_ list: [Todo]) -> String [free]
```

The same entries in the other files:

```text
canoa-api 1 rust

module todo
type Todo: pub struct Todo { pub id: i64, pub title: String, pub done: bool, pub note: Option<String> }
fn addTodo: pub fn add_todo(list: &mut Vec<Todo>, title: &str) -> Todo [free]
fn summary: pub fn summary(list: &[Todo]) -> String [free]
```

```text
canoa-api 1 kotlin

module todo
type Todo: class Todo(var id: Long, var title: String, var done: Boolean, var note: String?)
fn addTodo: fun addTodo(list: MutableList<Todo>, title: String): Todo [free]
fn summary: fun summary(list: List<Todo>): String [free]
```

```text
canoa-api 1 ts

module todo
type Todo: export type Todo = { id: number; title: string; done: boolean; note?: string | undefined }
fn addTodo: export function addTodo(list: Todo[], title: string): Todo [free]
fn summary: export function summary(list: readonly Todo[]): string [free]
```

The exact text of each type head (default values, the order of `public` and other modifiers) is the head that the target chapter prints; the lines above show the shape.

**The comparison.** `canoa check` compares the API that the sources give now with the recorded files (MOD2). It is a named stage that runs after steps 1 to 3, with step 4, because the isolation and the mark `free` need the facts (TOOL2). It does not run when steps 1 to 3 give an error (MOD2; `../toolchain/cli-and-projects.md`, section 4.1, CD-cli-11). It gives warnings, never errors (G6); `diagnostics.md`, section 7.11, gives their templates and spans (R5-030).

1. **The files.** The file of each configured target is read and compared on its own: it is the record for the native callers of that target, so a change that shows in several files gives one warning for each file. The file of a target that is not configured is not read. A file that is not UTF-8, or whose first line is not `canoa-api 1 <target>` with its own target, counts as missing. A byte order mark at the start and a `\r` directly before a line end are not part of the text. An entry line is a line `<kind> <name>: <text>` with one of the five kinds of the format. An entry line before the first `module` line is skipped, and so is a line that is not empty, not a `module` line and not an entry line. Two `module` lines with one path give one module.
2. **The parts of an entry line.** `<old>` and `<new>` are the text after `<kind> <name>: `, in the file and in the new text. The marks are read from the end of the line: first an optional ` [if <condition>]`, then, on an `fn` line only, an optional ` [free]`. The rest is the native text. On Swift a function is free exactly when its native text starts with `nonisolated` (FFI10; `../targets/swift.md`, section 10.1, rule 5), so a last ` [free]` of a Swift `fn` line is the mark only then: in `fn all: @MainActor public func all() -> [free]` it is the array type of a type named `free`. On the other targets the native text of a function never ends with ` [free]`.
3. **Matching.** Entries match only inside one module path and one name; the kind is not part of the match. First each entry of the new text matches the first entry of the file that has an equal line and no match yet. Then the entries that are left match in their order: the first entry of the file that is left with the first entry of the new text that is left, and so on. Each such pair is a changed entry. An entry of the new text that is left is new; an entry of the file that is left is gone. So one new declaration in an `#if` branch gives one warning, also when it stands before other branches of the same name, and a declaration that changes its kind gives one warning.
4. **A changed entry** gives one warning at the declaration: "The native API of `summary` changed on target `swift`: it was `nonisolated public func summary(_ list: [Todo]) -> String [free]` and is now `@MainActor public func summary(_ list: [Todo]) -> String`."
5. **A change from a body.** A changed entry comes from a body when both lines are `fn` lines with the same `[if]` mark and the same native text after the removal of a Swift isolation word at its start (`@MainActor`, `nonisolated(nonsending)` or `nonisolated`, with the space after it). The facts decide only these parts (section 11, FFI10); a parameter of function type of a `public` function is always `@escaping @MainActor` (`../targets/swift.md`, section 4.4). When the new line has no mark `[free]`, the warning names the function whose body caused the change and adds a note with the call chain from the `public` function to it: "`summary` calls `log`, and `log` writes the module state `count`." The cause is one of the five of ASY3 (module state, `spawn`, a call of an `extern fn`, a call of a function value that is not an own only-called parameter, a pass of a `@MainActor` function value, a named `@MainActor` function or an `extern fn` to an only-called parameter whose type is not `async`). The chain is found by a depth-first search from the `public` function over the call graph, each function visited one time and the calls of a function taken in source order; the first function reached whose own body has a cause ends the chain, and the note names the first cause of that body in source order. When the new line has the mark `[free]`, a cause was removed and no body has one now: the warning says "The change comes from a body: `summary` can now be called from any thread." and has no chain.
6. **A new or a gone entry** gives one warning.
7. **A missing file** gives one warning for the target: "No recorded API for target `swift`. Run `canoa sync`."
8. **The note.** Each warning of points 4 to 6 ends with the note "Run `canoa sync` to record the new API." It is a note, not a fix, because it is no text edit (TOOL5).

### 10.3 Native editors see the generated sources

Generated sources are files in a folder that the native editor indexes, so Xcode, Android Studio and rust-analyzer complete the Canoa API in hand-written code (FFI8): `Sources/<Target>/Generated/` for SwiftPM, the generated source folder of the Gradle task, `$OUT_DIR/canoa/` (or the `out` folder) for Cargo (PRJ2). Each generated declaration carries a comment with its Canoa position (TOOL11), so "go to definition" in a native editor lands next to a line that names the Canoa source.

How hand-written code names `addTodo` of the module `todo.cn` (MOD5, TGT3, PRJ2):

| Target | Where the generated code is | Hand-written code writes |
| --- | --- | --- |
| Rust | the tree `pub mod canoa { pub mod todo { ... } }`, included by `src/lib.rs` with `include!` (TGT3) | `crate::canoa::todo::add_todo(&mut list, "milk")`; another crate writes `<crate>::canoa::todo::add_todo` |
| Swift | the file `todo.cn.swift` in the Swift module of `canoa.json` | the plain name `addTodo(&list, "milk")` in the same module; `import <Module>` and the plain name in another module |
| Kotlin | the package `<base>.todo` | `import <base>.todo.addTodo` |
| TypeScript | section 10.4 | section 10.4 |

### 10.4 TypeScript files that import Canoa modules

The generated TypeScript has explicit types on every export (FFI8, TGT2). In 0.1 a TypeScript file imports the Canoa modules of its own package by relative path, and it sees their `export` and `public` names (FFI8). The import has two forms, by the host tool (FFI8; PRJ2; issue 12 of the rulings):

| Host tool | Generated files | A TypeScript file writes | Types come from | `tsconfig.json` |
| --- | --- | --- | --- | --- |
| Vite (the plugin `canoa/vite`) | in memory | `import { addTodo } from "./todos.cn"` | the declaration mirror | `extends: "./.canoa/tsconfig.json"` |
| Bun with the loader `canoa/bun` | in memory | `import { addTodo } from "./todos.cn"` | the declaration mirror | `extends: "./.canoa/tsconfig.json"` |
| Node, Deno, `tsc` (files on disk from `canoa build` and `canoa watch`) | `todos.cn.ts` next to `todos.cn` | `import { addTodo } from "./todos.cn.ts"` | the generated file itself | `allowImportingTsExtensions` with `noEmit` when Node, Deno or Bun runs the `.ts` files; `rewriteRelativeImportExtensions` when `tsc` writes JavaScript |

With the extension `.canoa` the forms are `./todos.canoa` and `./todos.canoa.ts` (ID2).

**Why two forms.** With files on disk nothing resolves the id `./todos.cn`: the Node loader is [next], and `tsc` keeps the specifier. An import of `./todos.cn` then passes the type check and fails at run time with `ERR_UNKNOWN_FILE_EXTENSION` (FFI8). The generated files import each other in the same form as the host tool: `./util.cn` in Vite, `./util.cn.ts` on disk (TGT2, TOOL10). One conformance case runs on Node: a TypeScript file on disk imports `./todos.cn.ts` (FFI8; ROAD, step M5).

**Re-exports.** The generated TypeScript file and its declaration mirror print a re-export (`export { a } from "./m"`, MOD1) as `export { a } from` the specifier of the module that declares `a`, in the form of TGT2 (`./m.cn` under Vite, under the Bun loader and in the mirror, `./m.cn.ts` for files on disk), and as `export type { a } from` that specifier when `a` is only a type (FFI8). So a TypeScript file can import a re-exported name from the re-exporting module.

**The declaration mirror** (FFI8; the full rules are in `../toolchain/npm-and-vite.md`):

1. For each module `x.cn` of the build unit, the mirror is `x.d.cn.ts` (and `x.d.canoa.ts` for `x.canoa`) under `.canoa/types/`. A module of the package keeps its path in the package (`src/todos.cn` has `.canoa/types/src/todos.d.cn.ts`). A module of a dependency package `p` keeps its path in that package, under `.canoa/types/cn_deps/p/`. The runtime has `.canoa/types/cn_rt.d.ts`. The tree is the one of the check folder (section 12.2). `tsc` needs the files of dependency modules and of the runtime, because a mirror signature can name a type of a dependency module or of the runtime, and a module can re-export a name of a dependency module (FFI8).
2. Its content is the declaration form of the generated module: every name that the generated module exports, with its explicit type (`export declare function addTodo(list: Todo[], title: string): Todo;`, `export type Todo = ...;`), and no bodies. Because every export has an explicit type, the printer writes it without a type checker. The file starts with the header line of PRJ6.
3. `.canoa/tsconfig.json` is written by Canoa:

   ```jsonc
   // Generated by canoa from canoa.json. Do not edit.
   { "compilerOptions": { "allowArbitraryExtensions": true, "rootDirs": ["..", "./types"], "paths": { "virtual:canoa/runtime": ["./types/cn_rt.d.ts", "./check/ts/cn_rt.ts"] } } }
   ```

   The first line is the header line of PRJ6; `tsc` reads `tsconfig.json` as JSON with comments. The project's `tsconfig.json` extends it. `rootDirs` makes `src/` and `.canoa/types/src/` one folder for `tsc`, so `./todos.cn` from `src/main.ts` finds `.canoa/types/src/todos.d.cn.ts`, and `allowArbitraryExtensions` lets `tsc` read a declaration file for the extension `.cn`. A project `tsconfig.json` that sets its own `rootDirs` replaces this one; it must then list both folders. (Run for this chapter with `tsc` 7.0.2.)

   `paths` maps `virtual:canoa/runtime`, the runtime specifier of Vite and Bun (`../targets/typescript.md`, section 3.2), first to the mirror of the runtime and then to the runtime file of the check folder (section 12.2, rule 1). So a TypeScript file that imports `cn_isTrap` or `CnTrap` from it passes `tsc`, also in the check of section 12.2 on a fresh clone, where no mirror exists. The targets are relative to `.canoa/`. The first target keeps its extension: for the target `./types/cn_rt`, `tsc` under `nodenext` took the second target even when the mirror existed. A project `tsconfig.json` that sets its own `paths` replaces this map. One that sets `baseUrl` makes `tsc` 6.0 read the targets from that folder (`tsc` 7.0 rejects `baseUrl`, TS5102). Such a project holds the entry itself: `"virtual:canoa/runtime": ["./.canoa/types/cn_rt.d.ts", "./.canoa/check/ts/cn_rt.ts"]`, with targets from its own folder, or from its `baseUrl` when it sets one. With files on disk a TypeScript file imports the relative `cn_rt.ts`, and `paths` plays no part. When the project's `tsconfig.json` is a solution file (`"files": []` with `references`), the referenced file of section 12.2, folder rule 3 extends `.canoa/tsconfig.json` (FFI8, FFI11). (Run for R5-034 with `tsc` 7.0.2 and 6.0.3, under `bundler` and `nodenext` resolution.)
4. `canoa service`, `canoa watch` and `canoa sync` keep the mirror fresh (FFI8, TOOL10). They write the files under `.canoa/types/` with a write plan for that folder, so the mirror of a removed module is removed, and they write `.canoa/tsconfig.json` only when its bytes differ (`../toolchain/architecture.md`, section 11.4, CD-architecture-61). The TypeScript stage of `canoa check` also writes `.canoa/tsconfig.json`, and no file of `.canoa/types/` (section 12.2, rule 1).

A TypeScript file may import a module of a dependency package only through a Canoa module of its own package in 0.1; a specifier for dependency modules in TypeScript files is [next].

## 11. The thread rule

Native code calls Canoa on the thread of the isolate (FFI10, ASY3). In 0.1 a process has one isolate (ASY3).

| Target | The thread of the isolate | Who checks |
| --- | --- | --- |
| Swift | the main actor | swiftc: a call from a context that is not `@MainActor` into a `@MainActor` function is a compile error. `nonisolated` functions are free. |
| Kotlin | the thread that runs `cnMain`; when no start function runs (a library, or an app whose Activity calls `public` functions), the first thread that uses Canoa module state (the main thread on Android); a generated `suspend` function never changes the dispatcher | the debug check below |
| Rust | the thread on which the host called the generated function `cn_isolate()`; the start function `cn_main` calls it; async Canoa code runs on a current-thread runtime (`tokio::runtime::LocalRuntime`) on that thread | the debug check below |
| TypeScript | the realm: each realm (a page, a worker) has its own module instances and so its own module state | none needed |

**`cn_isolate()` on Rust.** The generated tree has the function `pub fn cn_isolate()` at its root (`crate::canoa::cn_isolate`). The host calls it one time on the thread that will run Canoa code, before the first call of a function that is not free. `cn_main` calls it for a program. In a debug build a second call of `cn_isolate()` on another thread traps with `canoa: trap: wrong thread`, because a process has one isolate in 0.1. (CD-interop-39)

**The Kotlin isolate thread.** The runtime keeps the isolate thread in one atomic reference. In a program `cnMain` sets it to its own thread when it starts. When no start function runs (a library, or an app whose Activity calls `public` functions), the first use of module state (a top-level `let` or a lazy cell, `execution.md`, section 4.8) sets it to the current thread, when it is not set yet; a free function uses no module state, so it never sets it. This is the rule of `execution.md`, section 4.8 (CD-execution-23). (FFI10)

**Free functions.** A `public` function is **free** when it can be called from any thread on every target (FFI10). Exactly, a `public` function `f` is free when:

1. `f` has no parameter of function type; and
2. neither `f` nor a function that it calls (least fixpoint over the call graph, MOD7) reads or writes module state (every top-level `let`, and every top-level `const` that is not a native constant, VAL8), contains `spawn`, calls an `extern fn`, calls a function value that is not one of its own only-called parameters, or passes a function value whose type is written `@MainActor (...) -> T`, a named function that ASY3 makes `@MainActor`, or an `extern fn`, to a parameter that is only called and whose type is not `async`. The body of a lambda counts for the function around it by the lambda rule of ASY3.

These are the conditions under which ASY3 makes a function `nonisolated` on Swift, so a function is free on every target exactly when its Swift isolation is `nonisolated`. The recorded API marks it `[free]` in every file (section 10.2). The mark follows the facts, so the comparison of section 10.2 warns when a body edit changes it.

Rules:

1. A function that is not free is called on the thread of the isolate. A free function may be called from any thread, also at the same time from several threads.
2. A parameter of function type that native code passes is called by Canoa on the thread of the isolate, and native code keeps the function values that Canoa gives it for calls on the thread of the isolate.
3. A native async function that Canoa awaits resumes Canoa on the thread of the isolate: in Swift through the isolation of the caller; in Kotlin on the dispatcher of the caller; in Rust on the current-thread runtime; in TypeScript always.

**The debug check.** In a debug build of Rust and Kotlin, a use of module state on another thread traps with `canoa: trap: wrong thread` (FFI10, ERR2):

- Rust: in a build with `debug_assertions`, each access to a module-state cell first tests a thread-local flag that `cn_isolate()` sets.
- Kotlin: in a build with the mode `--debug` (TOOL5), each access to a module-state cell first compares the current thread with the isolate thread.

In a release build there is no check. A program whose native code breaks the thread rule in a release build is outside this specification: on Rust each thread sees its own module state (four threads and 100 calls gave the counters `[25, 25, 25, 25]`, FFI10), and on Kotlin two threads race.

## 12. `canoa check --compile`

### 12.1 What runs for each target

`canoa check --compile` is the check of target text (FFI11). For each configured target it makes the generated sources fresh, then runs the real build tool of the target in check mode, inside the host project (CD-interop-40):

- `ts`: it writes the folder `.canoa/check/ts/` and, when its bytes differ, `.canoa/tsconfig.json` (section 12.2);
- a target whose generated sources are files on disk that no hook writes (Swift; Rust with `out` in `canoa.json`; PRJ2): it writes them first as `canoa build` does, in the mode `--debug` (TOOL5), only where their bytes change (PRJ6);
- a target whose hook of PRJ2 writes the generated sources during the native build (Cargo with `build.rs`, the Gradle task): it writes nothing; the build tool runs the hook.

| Target | Command | Where | Machine form of the errors |
| --- | --- | --- | --- |
| TypeScript | the project's own `tsc --noEmit --pretty false -p .canoa/check/ts/tsconfig.json` | the package folder | `file(line,col): error TSnnnn: message`, columns in UTF-16 code units |
| Rust | `cargo check --message-format=json` | the folder of the nearest `Cargo.toml` at or above `canoa.json` | the JSON messages of rustc, with byte offsets |
| Swift | `swift build --no-color-diagnostics -Xswiftc -diagnostic-style=llvm` | the folder of the nearest `Package.swift` at or above `canoa.json` | `file:line:col: error\|warning\|note: message`, columns in UTF-8 bytes |
| Kotlin | the Kotlin compile task of Gradle through the wrapper: `./gradlew <project path>:compileKotlin` for the platform `jvm`, `<project path>:compileDebugKotlin` for `android`, with `--console=plain` | the folder of the nearest `gradlew` at or above `canoa.json`; the project path is the folder of `canoa.json` relative to it, with `:` for `/` | `e: file:///path/File.kt:line:col message`, columns in UTF-16 code units |

Swift needs both flags. Measured with Swift 6.4.2: a plain `swift build` writes color codes into a pipe, and its default style puts a note only inside the code snippet of its error, with no file and no position.

Rules:

1. **The project's `tsc`.** Canoa finds the package `typescript` from the folder of `canoa.json` upwards in `node_modules`, takes its real path and reads its version. For version 7.0 or later it resolves the platform package `@typescript/typescript-<platform>-<arch>` from the folder of the `typescript` package, with the names of Node for the system and the processor (`linux`, `darwin`, `win32`; `x64`, `arm64`), as the `lib/getExePath.js` of `typescript` does, and runs its file `lib/tsc` (`lib/tsc.exe` on Windows). For an older version it runs `<typescript>/bin/tsc` with the `node` on `PATH`, or with `bun` when there is no `node`: `tsc` 6.0.3 runs under Bun 1.4.5 with no `node` on `PATH` and prints the machine form of the table (measured). A version outside the table of supported versions of TOOL9 is run, and the result has the warning `typescript-version-unsupported` (CN5203, `diagnostics.md`, section 7.12), which names the table.
2. **A target that could not be checked** is named in the output by the error `target-not-checked` (CN5201): no `typescript` package, or no platform package or runtime for it; a solution `tsconfig.json` with no referenced file that selects a file of the source folder (section 12.2, rule 3); no `Cargo.toml`, `Package.swift` or `gradlew`; a tool that is not on `PATH`; a build tool that failed before it compiled (a dependency error, for example). Such a target gives exit code 2, never a silent skip (FFI11, TOOL5). "No runtime" means that neither `node` nor `bun` is on `PATH` when the `typescript` package is older than 7.0. An Xcode project without `Package.swift` is not checked by `--compile` in 0.1.
3. **Exit codes** (TOOL5, for the whole order): 3 for a bug of the compiler (CN0001, CN0003 or the failure `internal`); else 2 when a configured target could not be checked; else 1 when an error of a target compiler maps to a Canoa position or to a host file (section 12.3); else 3 when the only errors are internal errors (CN0002, section 12.3); else 0. A bug of the compiler comes first, because it can cause every other diagnostic. Then 2 wins over 1, and 1 over the last 3: an error in code made by the compiler often follows from an error of the program.
4. **One configuration for each target.** The command checks one configuration of each target: for `ts` the one of section 12.2; for `kotlin` the `platform` of `canoa.json` in the mode `--debug`, because the build hook passes the mode of the host build and the two tasks of the table build no release variant (TOOL5); for `swift` and `rust` the system of the machine that runs the check, in a debug build. Swift and Rust do not type-check an inactive branch of `#if` or `#[cfg]`, so target text in a branch of another system (an `#if (windows)` branch on Linux) is not checked by this run; `canoa check` checks its Canoa side (section 7.3). iOS is the exception, by rule 6.
5. The command is the only check of raw text, of inline `extern` text, of host functions and of the types of foreign values in 0.1 (FFI11, TEST2), together with the TypeScript stage below for the `ts` target.
6. **Swift for iOS.** On macOS, when `Package.swift` lists iOS in `platforms`, a second build follows a build of Swift that compiled: `swift build` with the flags of the table and `--target <module>`, `--sdk` with the SDK of the iOS simulator, `--triple <arch>-apple-ios<version>-simulator` with the version of `Package.swift`, and `--scratch-path .canoa/check/swift-ios`. `<module>` is `targets.swift.module`, so an executable for macOS only is not in it. When the package has no target with this name, the build has no `--target`. An error or a warning that only this build gives has the last note "Found in the build for iOS." When Xcode has no SDK of iOS and a generated file has the text `os(iOS)`, `swift` is a target that could not be checked. On another system, and for a package that does not list iOS, rule 4 holds. (CD-interop-55)

### 12.2 The TypeScript stage of plain `canoa check`

For the `ts` target the same check is also part of plain `canoa check` and of `canoa watch`, and the language server runs it on save (FFI11). It runs when the build unit has the target `ts`, and steps 1 to 3 and the project model gave no error (`../toolchain/architecture.md`, sections 3.2 and 12.4, CD-architecture-32):

1. It is a named stage that runs after steps 1 to 3 (TOOL2). Steps 5 to 7 write the generated TypeScript and the runtime file (the one output of step 7 that the stage takes) into `.canoa/check/ts/` for one configuration: the `platform` of `canoa.json` and the mode `--debug` (TOOL5). Then the stage writes `.canoa/tsconfig.json` (section 10.4, point 3) when its bytes differ, and no file of `.canoa/types/`. The `tsconfig.json` of the check folder extends the project's `tsconfig.json` (for a solution file, its referenced file; folder rule 3), which extends `.canoa/tsconfig.json` under Vite and Bun (section 10.4). `.canoa/` is not committed, so without this write `tsc` stops with TS5083 on a fresh clone (CD-cli-40; measured with `tsc` 7.0.2 and 6.0.3). Then the project's `tsc` checks that folder.
2. The stage gives target-text errors only; an error of `tsc` on a foreign value is a target-text error (G6).
3. When the project's `tsc` cannot run, the stage runs no step and writes no file, and `canoa check` gives one warning, `typescript-not-checked` (CN5202), "TypeScript target code was not checked: <reason>.", and the foreign values are not checked either (FFI11). The reason names what is missing (section 12.1, rules 1 and 2), or what `tsc` gave:
   - no `typescript` package: "the project has no `typescript` package";
   - no platform package for a `typescript` of version 7.0 or later: "`typescript` `<version>` needs the package `@typescript/typescript-<platform>-<arch>`", with the names of the machine (`@typescript/typescript-linux-x64`);
   - no runtime for an older `typescript` (R1-025): "`typescript` `<version>` needs `node` or `bun` on `PATH`";
   - an error of `tsc` that names no file (TS5083 "Cannot read file", TS18003 "No inputs were found"; measured with `tsc` 7.0.2): "`tsc` gave <code>: <message>", for the first such error. Each further error that names no file is a note of the warning, and the stage still maps the errors that name a file;
   - a run of `tsc` that ends with a status other than 0 and prints no error line: "`tsc` failed before it checked", with the last 20 lines of its output as the notes of the warning, as `../toolchain/cli-and-projects.md`, section 4.3, step 3, point 5 does for the other tools. `tsc` exits with 1 or 2 when it reports errors, so the stage reads the lines, not the status.
   - a solution `tsconfig.json` with no referenced file that selects a file of the source folder: "the solution `tsconfig.json` references no file that includes `<src>`".
   `<version>` is the version that Canoa read from the package. Plain `canoa check` does not exit with 2 for this warning; under `--compile` the same cause is the error `target-not-checked` (CN5201), with exit code 2 (section 12.1, rule 2).
4. The language server runs the same stage on save, in the same folder, and its diagnostics come with tier 2 of TOOL7.

**The folder `.canoa/check/ts/`** (FFI11, ID3). With files on disk a hand-written TypeScript file imports `./todos.cn.ts`, and `tsc` resolves such an import to the file next to it before it looks in another `rootDirs` folder (measured with `tsc` 7.0.2). So a check folder that held only the generated files would check hand-written files against old generated files. The folder therefore holds a whole copy of the TypeScript side of the package:

1. the generated file of each module of the build unit; a module of the package at its path relative to the package folder (`.canoa/check/ts/src/todos.cn.ts`), a module of a dependency package `p` under `.canoa/check/ts/cn_deps/p/` at its path relative to that package's folder; and the runtime file `cn_rt.ts` that step 7 writes (TGT6, ID3), at the root of the check folder: `.canoa/check/ts/cn_rt.ts`. The generated files import it by a relative path: `../cn_rt.ts` from `.canoa/check/ts/src/todos.cn.ts` (`../targets/typescript.md`, sections 3.1 and 3.2);
2. a copy of each hand-written file with the extension `.ts`, `.tsx`, `.mts` or `.cts` (also `.d.ts`) under the source folder of the package, at the same relative path, byte for byte; a file that starts with the header of PRJ6 is generated and is not copied;
When no host TypeScript configuration exists, the check folder also contains a reserved `package.json` with `{"private":true,"type":"module"}`. Generated modules use ES module syntax; this keeps standalone `nodenext` checks from inferring CommonJS from the temporary folder. This file is managed by the check-folder manifest and is removed when a host configuration is selected.

3. the file `.canoa/check/ts/tsconfig.json`:

   ```jsonc
   // Generated by canoa from canoa.json. Do not edit.
   {
     "extends": "../../../tsconfig.json",
     "compilerOptions": { "noEmit": true, "allowImportingTsExtensions": true, "rootDirs": [".", "../../.."], "rootDir": "../../..", "tsBuildInfoFile": "./tsconfig.tsbuildinfo" },
     "files": ["cn_deps/shared/src/todo.cn.ts", "cn_rt.ts", "src/todos.cn.ts"],
     "include": ["src"],
     "exclude": ["src/**/*.test.ts"]
   }
   ```

   This is the file for a project whose `tsconfig.json` writes `"include": ["src"]` and `"exclude": ["src/**/*.test.ts"]`. The first line is the header line of PRJ6; `tsc` 6.0.3 and 7.0.2 read it (ruling R5-099). The form without `extends` has the same first line. The file overrides the project for each of these keys (FFI11):

   - `extends` names the project's `tsconfig.json`. When that file is a solution file (`"files": []` with `references`), it names the first referenced file, in the order of `references`, whose `files` or `include` selects a file of the source folder by the wildcard rules of `tsc`. A reference to a folder means the `tsconfig.json` in it. With no such file, the stage gives `typescript-not-checked` (rule 3). A check that extended the solution file of the `react-ts` template of create-vite inherited no option and gave TS2307 for the runtime import. One that extended its `tsconfig.app.json` passed.
   - `files` holds the path of each file that steps 5 to 7 wrote into the folder (each generated module and the runtime), in the byte order of the paths. It replaces the inherited list, which names the original files, so `tsc` would otherwise check them against the old generated files. A file in `files` is checked even when a pattern of `exclude` matches it.
   - `include` and `exclude` are the arrays that the selected project configuration writes. Patterns of a referenced configuration in a nested folder are first rebased to the package folder; the check copies use package-relative paths. Patterns of a configuration at the package root are copied as written. With no `include` it is `["<src>"]`, where `<src>` is the source folder of `canoa.json`. With no `exclude` it is `[]`. An inherited pattern resolves from the project folder, so an inherited `exclude` that names `.canoa` made `tsc` check no file and exit with 0. A copied pattern resolves from the check folder, where each copy has the path of its source file. So it keeps its meaning for the copies, and `.canoa` names no file there. With `"exclude": []`, a test file that the project excludes gave TS2593; with the copied patterns it was left out.
   - A relative import that does not exist in the check folder falls back to the project folder through `rootDirs`. `"rootDir": "../../.."` keeps such a file under the root. With a project `outDir`, the root is otherwise the check folder or the project's own `rootDir`, and `tsc` gives TS6059 for the file.
   - `allowImportingTsExtensions` is needed because the generated files of the check folder name other generated files, the runtime and the host file with the extension `.ts` (the check layout, `../targets/typescript.md`, section 3.2). A project `tsconfig.json` of the Vite or Bun row of section 10.4 may leave this option out, and without it `tsc` gives TS5097 on each such import.
   - `tsBuildInfoFile` keeps the build information of a project with `incremental` or `composite` in the check folder; otherwise `tsc` wrote into the project's own file. Without these two options `tsc` writes no such file. They are not forced off: `"incremental": false` gave TS6379 under `composite`, and `"composite": false` gave TS5069 for a project that relies on it for `declaration`.
   - The file sets no `paths`, so the map of `.canoa/tsconfig.json` (section 10.4, point 3), or of the project, reaches the copies.

   Packages in `node_modules` resolve from the project, because `.canoa/` is inside it. Limits of 0.1: an `include` or `exclude` that the project's `tsconfig.json` inherits through its own `extends` is not taken. Under `composite`, a file outside the source folder that the folder reaches through `rootDirs` gives TS6307. A copy whose relative import leaves the package folder does not resolve, because `rootDirs` maps only paths inside the package (TS2307). When the package has no `tsconfig.json`, `extends` is left out, `include` is `["<src>"]` and `exclude` is `[]`. `compilerOptions` then also holds the twelve flags of TEST3, each with the value `true`; `"declaration": true`, which `isolatedDeclarations` needs (`../targets/typescript.md`, section 2.3); and `"paths": { "virtual:canoa/runtime": ["./cn_rt.ts"] }`, because no `.canoa/tsconfig.json` is inherited (FFI8). (Measured with `tsc` 7.0.2 and 6.0.3.)
4. The stage writes the folder with one write plan whose outputs are the files of rules 1 to 3, with `tool_folder` true, and the folder has a manifest (PRJ6). So the plan removes the generated file of a removed module and a copy whose source file is gone, without the header test. Every file is written only when its bytes change. The file `tsconfig.tsbuildinfo` belongs to `tsc`: the stage neither writes nor removes it.
5. The generated files are printed for this layout: their relative imports, the imports of `<src>/host.ts` and the relative `ts:` specifiers (section 5.1, rule 4) are computed from their paths in the check folder. The printer gets the layout through the option `EmitOptions::check_layout` (`../toolchain/architecture.md`, sections 3.2 and 11.3).

### 12.3 From an error of a target compiler to a Canoa position

Each error goes back to a Canoa position through the span map (FFI11, TOOL11). The algorithm:

1. Read the error in the machine form of the table of section 12.1: file, line, column (or byte range), severity, native code, message. Only the levels error and warning start a diagnostic. A child of a rustc message (a note or a help) is a note of that diagnostic. So is a swiftc line `file:line:col: note:` right after an error or a warning. A line that does not start with a file and a position is not read: a source line, a caret line, or `Failed frontend command:` and the command after it. A message that names no file is not a diagnostic. These are the rustc messages `aborting due to ...` and `... warnings emitted` (no span; measured with rustc 1.100.1), `failure-note`, the lines of `swift build` that start with `error:` and name no position (`error: SwiftCompile ... failed with a nonzero exit code`, `error: Build failed`; the driver of Swift 6.4 writes a missing module as `error: file:line:col unable to resolve module dependency: 'X'`, and that line is read), and the summary lines of Gradle. One failure of kotlinc without a position is read: "Method too large" names the generated file and the method, and the error stands at that function (`diagnostics.md`, section 7.10, rule 2). A cargo message of a package other than the host crate (its `package_id`) is not mapped. When such a package fails, cargo stops before the host crate, so the target was not checked (`../toolchain/cli-and-projects.md`, section 4.3, step 3, point 5). An error of `tsc` that names no file is the reason of the warning of section 12.2, rule 3, and under `--compile` the reason of `target-not-checked`.
2. If the file is not a generated file (a host file, a copied hand-written file, or another native file), the error stays in that file, and the client reads its text. For a copy in `.canoa/check/ts/`, that is the text of the copy under the path of the original, which is the same byte for byte (FFI11). Step 3 turns the line and the column into a byte offset of that text. A file that `canoa_host::read_text` cannot give (it is missing, or it gives a `HostError`) counts as empty, so the span is the empty span at offset 0. The file can change between the run of the tool and the read, so the offset is clamped as `LineIndex::offset` does (`../toolchain/architecture.md`, section 5.7). A column past the end of its line gives the end of the line, and a line past the end gives the end of the text. A column inside a character gives the offset after that character. A byte offset of rustc past the end gives the end of the text, and one inside a character gives the offset after it. Step 4 does not apply: a native file has no span map entry, no label and no CN0002. Step 5 applies.
3. Turn the line and column into a byte offset of the file: count UTF-16 code units for `tsc` and Kotlin, take the byte offset of rustc, count UTF-8 bytes for swiftc.
4. Find the entry of the span map with the smallest output range that contains the offset.
   - The entry covers raw text, also the text of an entry of an `extern type`: the position is the same offset inside the raw text of the Canoa file, because raw text is printed byte for byte. The error belongs to its `extern` declaration or top-level raw block: the primary span is that position, and a label names the declaration or the raw block (FFI11).
   - The entry is a host reference. Its source range is the name of an `extern fn` that uses the host form on this target. In a module that does not declare that `extern fn`, the range is a use of it instead (see "Host references" below). The primary span is that range. The message says: "The host function `share` in `src/host.ts` does not match `extern fn share`." (or "... does not exist ..." for a missing name). The note holds the text of the target compiler. (FFI11: an error on a check line goes to its `extern` line.)
   - The entry is a conversion of a foreign value (section 6.4), the entry conversion of the result of a host-form `extern fn` at its call (section 9.4), or another node with a Canoa source: the primary span is the Canoa range of the entry (FFI11).
   - The entry is a part of the generated function around inline text, outside the text (section 3.3): such an entry has the kind `Source` and the source range of the name of the `extern fn` (FFI11, TOOL11). So a text of the wrong type in TypeScript (TS2322 at `return` or at `cn_v + 0`, TS18048 at `cn_v`) is an error of target text at the `extern fn`, with the text of `tsc` in the note, and not CN0002.
   - The entry has the mark "made by the compiler": the error is the internal error CN0002 of Canoa, reported at the nearest Canoa position with a request to file a bug (TOOL11). Section 12.1, rule 3 gives the exit code.
   - No entry covers the offset: the same internal error.

   **Foreign imports.** The native import that a foreign import of the user gives (section 5) has the kind `Source` and the range of that import. So a package that the host project does not list is an error of target text at the import, and not CN0002. For a specifier that is no relative path, `tsc`, `swiftc` and `kotlinc` get one more note, "When `swift:X` comes from a package, `Package.swift` must list that package."; it names `package.json` for `tsc` and the Gradle build for `kotlinc`. rustc has a help of its own.

   **Host references** (FFI11, TOOL11). The printer gives these parts of the output the name of the `extern fn` as their source range, without the mark "made by the compiler": the whole check line or check function (section 3.4); the name of a host function in a generated import (`import { deviceName } from "./host.ts"` in TypeScript, `import dev.example.app.deviceName` in Kotlin); the whole wrapper `cn_x_<name>` (section 3.7), because `tsc` reports a wrong result of a host function at the `Ok` value or at its `return` (TS2322), outside the call. The specifier `"./host.ts"` of the TypeScript import maps to the name of the first host-form `extern fn` of the module in source order, so a missing `host.ts` ("TS2307: Cannot find module") lands there. So a missing host function, which `tsc` reports only at the import ("TS2305: Module '"./host.ts"' has no exported member 'deviceName'", measured with `tsc` 7.0.2), lands on the `extern` line and is not an internal error. In a module that does not declare the `extern fn`, the name of its host function in a generated import maps to the first use of that `extern fn` in the module, in source order (a call or a value use). When the module declares no host-form `extern fn`, the specifier of the import of the host file maps to the first use, in source order, of a host function that the import names. The error is reported as a host reference of that `extern fn`. The export lines of section 3.2, rule 6 map to the name of their `extern fn`.
5. The diagnostic has the code CN4601 `target-text-error` for an error and CN4602 `target-text-warning` for a warning (one code, one severity: TOOL5); an error in code that the compiler made is CN0002 (step 4; `diagnostics.md`, section 7.10, rule 4). It has the native code in front of the message (`TS2345: Argument of type ...`) and the first note "Reported by `<tool>`.", with `tsc`, `rustc`, `swiftc` or `kotlinc` (`diagnostics.md`, section 7.10, rule 3). `Diagnostic::source` reads the tool from that note (`../toolchain/architecture.md`, section 5.5).
6. Diagnostics are sorted by path, position and code (TOOL12).

A Swift error at a generated call that has a Canoa source is reported at the Canoa call by step 4.

The Rust and Kotlin span maps are files under `.canoa/maps/` (TOOL11), written by the build that wrote the generated sources; the build hook of Cargo writes them too. The TypeScript span map is kept in memory by the stage that wrote the files, and is also the Source Map v3 file of Vite (TOOL11).

**[next]:** `#sourceLocation` lines in generated Swift, so that a plain Xcode build shows Canoa positions (TOOL11).

## 13. Diagnostics of this chapter

The codes are in `diagnostics.md`: CN4xxx, "targets and foreign code", and CN5201 to CN5203 for a target that was not checked (sections 12.1 and 12.2). This list gives each error and warning of this chapter with its message, and the name of the checker error of `types-and-checking.md` where that chapter has one. A name marked (`grammar.md`) is an error of the lexer or the parser of that chapter, with its code there (CN1xxx). A row without a name is an error that only this chapter defines. A fix is "safe" only where the list says so.

| Rule | Severity | Name in `types-and-checking.md` | Message |
| --- | --- | --- | --- |
| 3.1 | error | — | "`extern fn` `nowMs` has two `ts` entries." |
| 3.2 | error | `extern-name-collision` | "The host-form `extern fn` `share` is declared in `a.cn` and in `b.cn`; a host function name is unique in a build unit." |
| 3.8 | error | `extern-rest-parameter`, `extern-pattern-parameter` | "An `extern fn` has no rest parameter; write `xs: T[]`." and "A parameter of an `extern fn` is a name, not a pattern." For `_`: "A parameter of an `extern fn` is a name, not `_`." |
| 3.8 | error | `extern-in-impl` | "An `extern fn` cannot stand in an `impl`. Declare it at the top level, and call it from a function of the `impl`." |
| 3.9, 7.3 | error | `missing-in-configuration` | "`tap` does not exist on target rust, and on target swift when the system is not ios." |
| 3.10 | error | `missing-in-configuration` | "`View` has no native type for target `kotlin`; add a `kotlin` entry or use it inside `#if`." |
| 3.11 | error | `extern-file-path` | "The path of an `extern fn` starts with `./` or `../` and has no extension: `from \"./file\"`." |
| 3.11 | error | `module-not-found` | "`changedAt` has no file for target `kotlin`: `src/ChangeAt.kt` does not exist." |
| 4.1 | error (syntax) | `unterminated-raw-text` (`grammar.md`) | "This raw text has no closing fence of 2 backticks." |
| 3.1, 4.1 | error (syntax), safe fix | `raw-tag-space` (`grammar.md`) | "No space stands between the tag and the fence." |
| 4.1 | error (syntax) | `raw-text-place` (`grammar.md`) | "Raw text stands in an `extern` body or at the top level of a module. Raw expressions and raw statements are [later]." |
| 4.2 | error | — | "A Rust raw block cannot stand under a system or `debug` condition; write `#[cfg(...)]` on its items inside the text." |
| 5.1 | error | — | "A `swift:` import names a module: `import \"swift:UIKit\"`." (and the other forms of the table) |
| 5.2 | error | `global-rename` | "A global cannot be renamed. Import it under its own name, or read it as a member of `globalThis`." |
| 5.3 | error | `foreign-name-use` | "`HashMap` is a Rust name; use it in raw text or through `extern`." |
| 5.3 | error | `missing-in-configuration` | "`document` is a TypeScript name; it does not exist on target `swift`. Put this code inside `#if (ts)`." |
| 6.1 | error | — | "`el` holds a TypeScript value; give the binding a Canoa type, or assign a TypeScript value." |
| 6.2 | error, fix | `as-on-canoa-value`, `new-on-canoa-value` | "`new` and `as` are for TypeScript values. ..." (the rows of SYN14) |
| 6.2 | error | — | "`as` takes a TypeScript type name. To make a Canoa value, write `const s: string = ...`." |
| 6.2 | error | `foreign-name-as-type` | "`HTMLInputElement` is a TypeScript type; use `as` on the result, or declare an `extern type`." |
| 6.2 | error | `branch-types` | "The branches give a TypeScript value and `string`. Give the TypeScript value a Canoa type first." |
| 6.3, 6.4 | error | `foreign-needs-type` | "`input.value` is a TypeScript value with no Canoa type. Give it one first: `const value: string = input.value`." |
| 6.4 | error | — | "A `Task` cannot be made from a TypeScript value." |
| 6.5, rule 6 | error | — | "TypeScript code would call a function of type `(page: int) => void` here without the conversion of its arguments. It stands below the top of a value of type `Pager`. Give it at the top of a value given to TypeScript code, for example as a field of an object literal in the call." |
| 7.1 | error | — | "`ipad` is not a condition name. The names are `ts`, `rust`, `swift`, `kotlin`, `browser`, `node`, `bun`, `deno`, `android`, `jvm`, `ios`, `macos`, `linux`, `windows`, `debug`." |
| 7.3 | error | `duplicate-name` | "`storageKey` is declared twice on target `ts` with platform `browser`." |
| 7.3 | error | `duplicate-member` | "`Store.key` is declared twice on target `ts` with platform `browser`." |
| 7.3 | error | — | "The two declarations of `storageKey` in `#if` branches have different signatures." |
| 8 | error (syntax) | `misplaced-attribute` (`grammar.md`) | "An attribute stands before a `fn`, a `type`, an `enum`, a top-level `const` or `let`, an `extern fn` with a body or an `extern type`." |
| 8 | error | — | "An attribute needs a generated declaration; `extern fn deviceName` uses the host form on target `rust`." |
| 9.2, note 8 | error | `boundary-type` | "A `Task` cannot cross the boundary: `loadAll` is `public`." For a type of a `std` module it adds the fix "Declare a `public type` with the fields that native code needs." |
| 9.3, rule 6 | error, fix | `inline-record-in-public` | "An inline record type cannot stand in a `public` signature. Declare a `public type`." |
| 10.1 | error | `public-name-collision` | "`isOK` and `isOk` are both `is_ok` in Rust." (MOD5) |
| 10.1, rule 10 | error | `public-pattern-parameter` | "A parameter of a `public` function is a name, not a pattern. Take it by name and destructure it in the body." For `_`: "A parameter of a `public` function is a name, not `_`." |
| 10.1, rule 12 | error | — | "An `&` parameter of function type cannot cross the boundary: `retry` is `public`. Take the function without `&`, and return the new one." |
| 10.1, rule 13 | error | — | "A `Json` constraint cannot cross the boundary: `save` is `public`. Pass the JSON text as a `string`." |
| 10.2 | warning | — | "The native API of `summary` changed on target `swift`: ..." |
| 12 | error | — | the error of the target compiler, at the Canoa position of section 12.3 |
| 12.1, rule 1 | warning | — | "`typescript` `<version>` is not in the table of supported versions: \<versions>." |
| 12.1, rule 2 | error | — | "Target `<target>` was not checked: \<reason>." The reason names the cause of section 12.1, rule 2; for `ts` it is one of the reasons of section 12.2, rule 3. |
| 12.2 | warning | — | "TypeScript target code was not checked: \<reason>." The reason is "the project has no `typescript` package"; with no platform package, "`typescript` `<version>` needs the package `@typescript/typescript-<platform>-<arch>`"; with no runtime, "`typescript` `<version>` needs `node` or `bun` on `PATH`"; for an error of `tsc` that names no file, "`tsc` gave \<code>: \<message>"; for a run that ends with an error status and prints no error, "`tsc` failed before it checked"; or, with a solution `tsconfig.json` whose referenced files select no file of the source folder, "the solution `tsconfig.json` references no file that includes `<src>`" (section 12.1, rule 2; section 12.2, rule 3; R1-025, R5-035). |

## 14. Later stages

- **FFI5b [next]:** foreign TypeScript types in signatures without `extern type`; the virtual file layers of the 7.1 API; the content mapper (FFI5). The editor part of FFI5a joins this item if lab L4 fails (section 6.12).
- **FFI4 [next]:** target variant files: `net.swift.cn` replaces `net.cn` when the target is Swift; a variant exports the same names with the same signatures as the base module, checked for every configured target.
- **FFI7 [next]:** a `class` declaration that implements a foreign interface or extends a foreign class; a type test of a foreign value (`is`); `match` on a foreign enum. In 0.1 a class is written in a host file or in a top-level raw block.
- **FFI8 [next]:** a Node loader for `./todos.cn`; a specifier for modules of dependency packages in TypeScript files.
- **FFI9 [next]:** a `Json` constraint in a `public` signature and an `extern fn` signature (section 10.1, rule 13). On TypeScript and Kotlin the JSON items of a `public` named type are `Export` in its declaring module, so a native caller can pass them; the four runtimes hold the writer and the reader of `prelude-and-std.md`, section 17.8, and Rust and Swift emit the trait and the protocol for them.
- **STD4 [next]:** the types of `std` modules at the boundary: their native names on each target, and a row for `Headers` (FFI9, rule 6; section 9.3, rule 6).
- **TOOL11 [next]:** `#sourceLocation` lines in generated Swift.
- **FFI6 [later]:** importers of foreign types for Swift (symbol graphs), Kotlin and Java (class files and metadata) and Rust (rustdoc JSON). Until then native code on these targets is written in host files, and `canoa check --compile` checks it.
- **FFI3 [later]:** raw expressions and raw statements inside Canoa functions, and holes `${expr}` in raw text.
- **VAL11 [later]:** a form by which an `extern fn` declares that it touches no shared state.
- **TYP12 [later]:** a weak reference to a value of an `extern type` (section 3.10, rule 9).
- **ASY4 [next]:** more isolates; on Swift an isolate becomes an `actor` value. The thread rule of section 11 then has one thread for each isolate.

**[no]:** an index of TypeScript declaration files read in Rust with oxc (FFI5).

## 15. Chapter decisions

Each sentence marked (CD-interop-n) is a rule that the decisions did not fix and that this chapter chose. The design lead ratifies them. A row that says "Ratified in" a decision, or that a decision "now holds this rule", names the decision that holds the rule now: the sections cite that decision in place of the mark, and the row keeps its ID. An ID is never given to another rule.

| Id | Rule | Section |
| --- | --- | --- |
| CD-interop-1 | Inline entries: the tag is followed at once by the fence (a tag, spaces or tabs and a fence on one line are one token with the error `raw-tag-space`, `grammar.md`, CD-grammar-46); entries are separated by white space; at most one entry for each target. | 3.1 |
| CD-interop-2 | TypeScript reaches `<src>/host.ts` by the relative path from the generated module; Kotlin imports each host function by `import <package>.<name>`. | 3.2 |
| CD-interop-3 | Ratified in FFI2 (R1-023): the entry conversion of an inline result runs inside the generated function; of a host-form result, at the call site. | 3.3, 3.4 |
| CD-interop-4 | On Rust the check of an async, `Result` or generic extern, and on Kotlin the check of a generic extern, is a private function `cn_check_<name>` that is never called. On Swift every check is such a function, with the parameters `cn_0`, `cn_1`, ... and a `return` body (FFI2). | 3.4 |
| CD-interop-5 | Kotlin check constants are named `cn_check_<name>`; a `suspend` host function is checked with a `suspend` type. | 3.4 |
| CD-interop-6 | The catch of a host-form `Result<T, Error>` extern stands in a wrapper `cn_x_<name>` with the visibility of the `extern fn`. | 3.7 |
| CD-interop-7 | The runtime functions that make `Error` from a native failure are `cn_error`, `cn_rt::error_in`, `CnError` and `cnError`; each takes the `name` from the native type name (ERR5) and the `message` from the text of the failure; the exact rule of each target is in its target chapter. | 3.7 |
| CD-interop-8 | An extern parameter default is always passed at the call; an extern has no rest parameter and no pattern parameter. The pattern part, `_` included, is ratified in SYN1 (R5-012). | 3.8 |
| CD-interop-9 | An `extern type` prints a native alias on each target. | 3.10 |
| CD-interop-10 | An `extern type` has no type parameters in 0.1. | 3.10 |
| CD-interop-11 | Raw text is printed byte for byte; no white space is removed. | 4.1 |
| CD-interop-12 | Where a top-level raw block lands on each target. | 4.2 |
| CD-interop-13 | Foreign imports may rename with `as`; every other combination of form and prefix is an error. | 5.1 |
| CD-interop-14 | A relative `ts:` specifier is relative to the Canoa file and printed relative to the generated file. | 5.1 |
| CD-interop-15 | Ratified in FFI4 (R1-022, R2-043): `legalize` decides the imported names and, on TypeScript, the kind of each from the uses (value, type-only, not imported); type-only names stand in their own `import type` declaration; an import with names that the file does not use is not written; raw text that needs a foreign name only as a type uses an `extern type` or a type query. | 5.3 |
| CD-interop-16 | A foreign `let` takes only foreign values; a foreign value is a reference that the ownership pass never copies. | 6.1 |
| CD-interop-17 | The operand of `as` is a `ts:` import name, looked up outside the Canoa type expressions; a type argument of a foreign call is a Canoa type with no type parameter of an enclosing function. | 6.2 |
| CD-interop-18 | Ratified in FFI5a, point 1 (R1-018): `f!` on a foreign value prints `(f ?? cn_trapNull())`; inside an optional chain it tests only its own part. | 6.2 |
| CD-interop-19 | Ratified in FFI5a, point 1 (R1-018): a foreign condition prints `(f === true)`; `!f` prints `(f !== true)`. | 6.2 |
| CD-interop-20 | Ratified in FFI5a, points 1 and 5 (R1-018): foreign argument positions, a branch of `? :` included; `? :` and the right operand of `??` follow the expected type or the join of `types-and-checking.md`; a foreign left operand of `??` is `foreign-needs-type`. | 6.2 |
| CD-interop-21 | Only `=` assigns to a foreign place. | 6.2 |
| CD-interop-22 | A conversion position is a position with an expected type (`types-and-checking.md`, section 6.2) that is a Canoa type with no type parameter and no inference variable; a condition, an operand of an operator or of `try` and the subject of `match` are not. | 6.4 |
| CD-interop-23 | The printed conversion: `cn_known(e)`, or a generic `cn_fromN` with the loose type, whose parameter type is `CnV & CnKnown<CnV>`; lowering makes and numbers the `cn_fromN` functions, and the names that their form adds carry the reserved prefix (`cn_v`, `cn_e`, `cn_k`, `cn_a`, `cn_f<i>`; R2-042); no field defaults. The form of the `any` rule is FFI5a, point 4 (R1-026). | 6.4 |
| CD-interop-24 | A Canoa function value given to foreign code is wrapped when a parameter type needs work at a conversion of section 6.4, or when its result needs this wrapper. Lowering writes the wrapper, whose parameters are temporaries that hold foreign values. Elsewhere such a function value is the error `foreign-unwrapped-function` (R2-042, R5-037). | 6.5 |
| CD-interop-25 | A typed lambda parameter in a foreign argument position is converted at the start of the body; lowering names the parameter `cn_arg<index>`. | 6.6 |
| CD-interop-26 | The runtime parts of TypeScript that this chapter needs. | 6.11 |
| CD-interop-27 | SYN13 now holds this rule (R2-001): no `#else #if` (a chain nests); `#if` also stands on functions inside `impl`; a statement-level branch is a block scope. | 7.1 |
| CD-interop-28 | The configurations of each target, `serverPlatform` included, and the system "other" on Swift and Rust. | 7.2 |
| CD-interop-29 | TGT3 now holds this rule (R1-027): a Rust module with a `native_if` allows `unused_mut` and `unused_imports` on its `mod`; `unused_assignments` is off at the root. | 7.2 |
| CD-interop-30 | The facts of a function are the union over all its `#if` branches. | 7.2, 7.3 |
| CD-interop-31 | Configuration sets; two declarations of one name in disjoint branches with the signatures of CD-types-3; an overlap is `duplicate-name`. | 7.3 |
| CD-interop-32 | The text, the place and the printing of attributes. | 8 |
| CD-interop-33 | Ratified in FFI9 (R1-024): hidden parameters of generic boundary functions: the copy functions, then the constraint functions, then on Kotlin the list factories. | 9.2 |
| CD-interop-34 | Ratified in PRJ7 (R1-030): an inline record type in an `extern fn` signature is the generated type of PRJ7, a name that native code may use. | 9.2 |
| CD-interop-35 | Ratified in FFI9, rule 5 (R1-019): the entry conversion: where it runs and what it checks, at every depth. | 9.4 |
| CD-interop-36 | Ratified in FFI9 (R1-024): the native name of the prelude `Error` is `CnError` on every target. | 9.2 |
| CD-interop-37 | A `public` function is a native entry (conversion, catch) around a body that Canoa code calls. | 10.1 |
| CD-interop-38 | The format of `.canoa/api/<target>.txt`: the order of entries (equal names in source order), the `[if]` condition, and the search for the cause chain of a warning. | 10.2 |
| CD-interop-39 | `cn_isolate()` on a second thread traps in a debug build. The Kotlin isolate thread is the thread of `cnMain`, and when no start function runs the thread of the first use of module state (CD-execution-23); this Kotlin part is ratified in FFI10 (R1-029). | 11 |
| CD-interop-40 | The commands, folders and error forms of `canoa check --compile`; which sources it writes first; how it finds `tsc`; the order of the exit codes of TOOL5; one configuration for each target. | 12.1 |
| CD-interop-41 | Ratified in FFI11 and ID3 (R1-021, R5-035): `.canoa/check/ts/` holds the generated files, the runtime file, copies of the hand-written TypeScript files, and its own `tsconfig.json`. Its `files` names every file that the compiler wrote there, and its `include` and `exclude` are copied from the project's `tsconfig.json`. | 12.2 |
| CD-interop-42 | A tag followed at once by a backtick is always a raw text token, and so is a tag followed by spaces or tabs and a backtick on one line (`raw-tag-space`, CD-grammar-46); it is legal only in an `extern` body and as a top-level raw block, and anywhere else it is `raw-text-place`. | 4.1 |
| CD-interop-43 | A `rust` raw block under a condition that leaves a native condition for Rust is an error. | 4.2 |
| CD-interop-44 | The conversion of a foreign function to a Canoa function type copies each argument whose type is not shared; `canoa check --copies` lists such a conversion as one entry with the reason `boundary`. | 6.4 |
| CD-interop-45 | A TypeScript file that calls an `export` function that is not `public` calls the internal form, follows section 9.5, passes values in range and gives up its non-shared arguments. | 10.1 |
| CD-interop-46 | Ratified in FFI11 and TOOL11 (R1-020): check lines, host function names in generated imports and the wrapper `cn_x_<name>` map to the name of the `extern fn`, without the mark "made by the compiler". | 12.3 |
| CD-interop-47 | A `public` native entry declares every parameter with no native default; a rest parameter is an array parameter; a pattern parameter is an error. The pattern part, `_` and the functions of the `impl` of a `public` type included, is ratified in SYN1 (R5-012). | 10.1 |
| CD-interop-48 | An `&` parameter of function type in a `public` function or an `extern fn` is the error `boundary-amp-function`. The owner chose this rule on 2026-12-21 (conflict C16 of `../../tests/diagnostics/conflicts/README.md`). | 10.1 |
| CD-interop-49 | A `Json` constraint of a `public` function or an `extern fn` is the error `boundary-json-constraint` in 0.1; the JSON items of a `public` type for native callers are [next]. The owner chose this rule on 2026-12-21 (conflict C17 of `../../tests/diagnostics/conflicts/README.md`). | 10.1 |
| CD-interop-50 | An `extern fn` in an `impl` is the error `extern-in-impl` (the proposal of O16). | 3.8 |
| CD-interop-51 | Two imports of one name, or an import and a declaration, in `#if` branches with disjoint sets are legal: functions and bindings with equal signatures, types with one declaration, foreign names always. An item that uses such a name is printed once for each native branch. | 7.2, 7.3 |
| CD-interop-52 | Native code never changes the content of a `Bytes` that it gave to Canoa or got from Canoa: the type is shared, and no copy stands at the boundary. | 6.5, 9.5 |
| CD-interop-53 | A relative `rust:`, `swift:` or `kotlin:` specifier names a hand-written file of the package, and the build writes a copy of it into the output. A library can then hold its native code in files of the language itself, and `canoa run` and `canoa test` run it. | 5.1 |
| CD-interop-54 | An `extern fn` can name its hand-written file with `from` and a path with no extension. Each target writes the file name in the style of its language and adds its extension, a file whose name differs only in case, `_`, `-` and spaces is also found, the function has the name and the signature of the declaration, and a raw entry replaces the file on its target. The rest is the host form. | 3.11 |
| CD-interop-55 | On macOS, `canoa check --compile` builds a Swift package that lists iOS a second time, for the simulator of iOS: the build for macOS does not compile the branches of iOS. | 12.1 |
