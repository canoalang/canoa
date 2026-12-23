# 23. Platform code

One Canoa program runs on four targets with the same result, so most files never mention a
target. A real app still has a few places where the platforms are different: a browser has no
environment variables, a phone can vibrate, a server cannot. `#if` keeps code for some targets,
platforms or build modes.

This chapter shows how to use it, how the compiler checks code for a target that you do not run,
and how to keep all of it in one small corner of the program.

## Contents

- [Do you need it?](#do-you-need-it)
- [Two versions of a function](#two-versions-of-a-function)
- [The names of a condition](#the-names-of-a-condition)
- [Inside a function](#inside-a-function)
- [What the compiler checks](#what-the-compiler-checks)
- [Equal signatures](#equal-signatures)
- [Debug and release](#debug-and-release)
- [Methods and types](#methods-and-types)
- [Imports for one platform](#imports-for-one-platform)
- [One module for the platform](#one-module-for-the-platform)
- [One file for each platform](#one-file-for-each-platform)
- [Say what is not possible](#say-what-is-not-possible)
- [Pass the platform in](#pass-the-platform-in)
- [Tests on each target](#tests-on-each-target)
- [What comes out](#what-comes-out)
- [Native attributes](#native-attributes)
- [Reference](#reference)
- [Exercises](#exercises)

## Do you need it?

Numbers, text, collections, JSON, tasks, the clock and `print` are the same everywhere. Before
you write `#if`, look for a portable way:

| You want | Portable form |
| --- | --- |
| a different size or color | a parameter or a field of a settings record |
| a different output, such as a log | a function value that the caller passes |
| one native call | an `extern fn` with one entry for each target ([chapter 24](24-calling-native-code.md)) |
| a different meaning on each platform | `#if` |

A program with fewer conditions has fewer versions to test. Each new condition can double them.

## Two versions of a function

`#if (condition) { ... } #else { ... }` stands at the top level, around whole declarations:

<!-- test: shell -->
```sh
mkdir -p notes/src
cd notes
```

<!-- test: write canoa.json -->
```json
{
  "name": "notes",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {}
  }
}
```

<!-- test: write src/main.cn -->
```canoa
#if (ts) {
  fn host(): string {
    return "Node.js"
  }
} #else {
  fn host(): string {
    return "a native program"
  }
}

export fn main() {
  print(`This is ${host()}`)
}
```

<!-- test: shell -->
```sh
canoa run --target ts
canoa run --target rust
```

<!-- test: stdout -->
```text
This is Node.js
This is a native program
```

The condition is decided when the program is **built**. The TypeScript build holds only the first
`host`, and the Rust build only the second. There is no test at run time.

The braces after `#if` are not a scope at the top level: the functions belong to the module, and
`main` calls `host` without knowing that there are two.

## The names of a condition

The list is closed. Another name is the error [CN4401](../errors/CN4401.md):

| Kind | Names | True when |
| --- | --- | --- |
| target | `ts`, `rust`, `swift`, `kotlin` | the build is for this target |
| TypeScript platform | `browser`, `node`, `bun`, `deno` | `platform` of the `ts` target in `canoa.json` |
| Kotlin platform | `android`, `jvm` | `platform` of the `kotlin` target in `canoa.json` |
| system | `ios`, `macos`, `linux`, `windows` | the system for which Swift or Rust compiles |
| mode | `debug` | a debug build |

They combine with `!`, `&&`, `||` and parentheses:

<!-- test: run -->
```canoa
#if (browser || ios || android) {
  const screen: string = "small or large"
} #else {
  const screen: string = "none"
}

fn hasShell(): bool {
  #if (ts && !browser || macos || linux || windows || jvm) {
    return true
  } #else {
    return false
  }
}

export fn main() {
  print(screen)
  print(hasShell())
}
```

```text
none
true
```

**A system name is for Swift and Rust only.** On TypeScript and Kotlin all four are false, also
when Node.js or the JVM runs on Linux, because the same output runs on every system. Ask for the
system at run time there, through a native function.

There is no `test` name, and a program cannot add names of its own. For a switch of your own use
a parameter, a setting from the environment, or a `const`.

## Inside a function

`#if` is also a statement. It is not an expression, so it cannot stand on the right of `=`:

<!-- test: run -->
```canoa
fn lineEnd(): string {
  #if (windows) {
    return "\r\n"
  }
  return "\n"
}

fn describe(count: int): string {
  let text = `saved ${count} notes`
  #if (browser) {
    text = `${text} in this browser`
  }
  return text
}

export fn main() {
  print(describe(3))
  print(lineEnd().count())
}
```

```text
saved 3 notes
1
```

- Inside a function, a branch **is** a scope, as every block. A `const` that you declare in it is
  not visible after it. Declare a `let` before the `#if` and assign to it, or return from the
  branches.
- `#else #if` does not exist ([CN1116](../errors/CN1116.md)). Put the second `#if` inside the
  braces of `#else`.

<!-- test: run -->
```canoa
fn family(): string {
  #if (ts) {
    return "web"
  } #else {
    #if (kotlin || swift) {
      return "app"
    } #else {
      return "system"
    }
  }
}

export fn main() {
  print(["web", "app", "system"].includes(family()))
}
```

```text
true
```

The compiler knows that each path returns, so no `return` is missing after the `#if`.

## What the compiler checks

`canoa check` checks **every branch**, for every build that the project can have, on any
computer. You do not need a Mac to find a type error in the code for iOS:

<!-- test: error CN2121 -->
```canoa
export fn taps(): int {
  #if (ios) {
    return "one"
  }
  return 0
}
```

Think of the builds as a set: each target, each platform, each system, and each with and without
`debug`. A declaration exists in some of them. A use must stand where its declaration exists:

<!-- test: error CN4402 -->
```canoa
#if (swift && ios) {
  fn vibrate() {
    print("bzz")
  }
}

export fn main() {
  vibrate()
}
```

The message names the builds in which `vibrate` is missing. Put the call into a branch with the
same condition, or give the other builds a version of the function:

<!-- test: run -->
```canoa
#if (swift && ios) {
  fn vibrate() {
    print("bzz")
  }
} #else {
  fn vibrate() {}
}

export fn main() {
  vibrate()
  print("saved")
}
```

```text
saved
```

This is a large difference from `#if` in C and Swift, where nobody checks the code of the other
branch until someone builds it.

What Canoa does not check is native text, such as the body of an `extern fn`. The compiler of the
target reads it, and `canoa check --compile` runs those compilers
([chapter 24](24-calling-native-code.md)).

## Equal signatures

When two branches declare one name, both must have the same signature. A caller is checked one
time, against that one signature:

<!-- test: error CN4403 -->
```canoa
#if (ts) {
  export fn limit(): int {
    return 100
  }
} #else {
  export fn limit(): float {
    return 0.5
  }
}
```

The rule covers the parameters, the result, `async`, `export`, the fields of a type and the
variants of an enum. When one target needs to wait and another does not, make both `async`: an
`async fn` with no `await` in it is fine.

The branches must also not overlap. A name that a build would have twice is the error
[CN2001](../errors/CN2001.md):

<!-- test: error CN2001 -->
```canoa
#if (ts) {
  export fn limit(): int {
    return 100
  }
}

#if (node) {
  export fn limit(): int {
    return 200
  }
}
```

Imports follow the same rule. Two branches can import one name from different modules, and each
build uses its own:

<!-- test: file phone.cn -->
```canoa
export fn openPhone(path: string): string {
  return `phone:${path}`
}
```

<!-- test: file desk.cn -->
```canoa
export fn openDesk(path: string): string {
  return `desk:${path}`
}
```

<!-- test: run -->
```canoa
#if (ios || android) {
  import { openPhone as open } from "./phone"
} #else {
  import { openDesk as open } from "./desk"
}

export fn main() {
  print(open("notes"))
}
```

```text
desk:notes
```

The two functions need equal signatures. A type that both branches import must be one type: put it
in a module of its own.

## Debug and release

`canoa run`, `canoa build` and `canoa test` make a debug build. With `--release`, `debug` is
false:

<!-- test: write src/main.cn -->
```canoa
fn trace(text: string) {
  #if (debug) {
    print(`[trace] ${text}`)
  } #else {
    _ = text
  }
}

fn checkInvariants(sorted: int[]) {
  #if (debug) {
    assertEqual(sorted, sorted.toSorted())
  } #else {
    _ = sorted
  }
}

export fn main() {
  const xs = [3, 1, 2].toSorted()
  checkInvariants(xs)
  trace(`sorted ${xs.length} numbers`)
  print(xs)
}
```

<!-- test: shell -->
```sh
canoa run
echo ---
canoa run --release
```

<!-- test: stdout -->
```text
[trace] sorted 3 numbers
[1, 2, 3]
---
[1, 2, 3]
```

- Use it for extra checks and for messages to the developer. Never let a result depend on it: then
  the version that you tested is not the version that you ship.
- `assert` itself stays in a release build. Only what you put in `#if (debug)` goes away.
- In a Swift or Rust project of your own, the native build decides: `debug` is true when Cargo or
  SwiftPM makes a debug build, whatever `canoa build` was told.

## Methods and types

`#if` can stand inside an `impl`, and a branch can declare types, enums and constants:

<!-- test: run -->
```canoa
type Path = { parts: string[] }

impl Path {
  #if (windows) {
    fn text(self): string {
      return self.parts.join("\\")
    }
  } #else {
    fn text(self): string {
      return self.parts.join("/")
    }
  }

  fn parent(self): Path {
    return { parts: self.parts.slice(0, -1) }
  }
}

export fn main() {
  const path: Path = { parts: ["home", "ana", "notes.txt"] }
  print(path.parent().text().replaceAll("\\", "/"))
}
```

```text
home/ana
```

It cannot stand inside a record type, a parameter list or a `match`. A type that two branches
declare has the same fields in both, so a record looks the same in every build. When only one
platform has a value, make the field optional.

## Imports for one platform

Some modules exist on some platforms only. `std:env` and `std:process` have nothing for a browser,
`http.fetch` is for TypeScript and `http.serve` for Rust in 0.1. An import is always allowed; it
is the use that needs the right place:

<!-- test: run -->
```canoa
import * as env from "std:env"

fn setting(name: string, fallback: string): string {
  #if (browser) {
    _ = name
  } #else {
    const value = env.get(name)
    if (value != null) {
      return value
    }
  }
  return fallback
}

export fn main() {
  print(setting("NOTES_LANGUAGE", "en"))
}
```

```text
en
```

When a project has no browser target, `env.get` needs no `#if`. The compiler tells you on the day
when you add one.

An import can also stand inside a top-level branch. Do this for a module that only this branch
uses, so that the other builds do not have it at all.

## One module for the platform

Conditions spread. Ten files with `#if` are hard to change, and nobody can see what a new target
would need. Put everything that depends on the platform into one module with small functions:

<!-- test: write src/platform.cn -->
```canoa
import * as env from "std:env"

/// The name of the person, or "guest" when the platform does not tell it.
export fn userName(): string {
  #if (browser) {
    return "guest"
  } #else {
    return env.get("NOTES_USER") ?? "guest"
  }
}

/// The key under which this program stores its data.
export fn storageKey(): string {
  #if (ts) {
    return "web.notes"
  } #else {
    return "notes"
  }
}
```

<!-- test: write src/main.cn -->
```canoa
import { storageKey, userName } from "./platform"

fn greeting(name: string): string {
  return name == "guest" ? "Welcome" : `Welcome back, ${name}`
}

export fn main() {
  print(greeting(userName()))
  print(`data in ${storageKey()}`)
}
```

<!-- test: shell -->
```sh
canoa run --target ts
NOTES_USER=Ana canoa run --target rust
```

<!-- test: stdout -->
```text
Welcome
data in web.notes
Welcome back, Ana
data in notes
```

The rest of the program is portable, and its tests are the same everywhere. The functions of
`platform.cn` say **what** the program needs, `storageKey`, and not **where** it runs, `isWeb`. A
function `isWeb(): bool` would only move the conditions back into every file.

## One file for each platform

When the two versions are long and share nothing, give each its own file, and choose between them
in a third one:

<!-- test: write src/store_web.cn -->
```canoa
export fn describeStore(): string {
  return "the storage of the page"
}
```

<!-- test: write src/store_native.cn -->
```canoa
export fn describeStore(): string {
  return "a file"
}
```

<!-- test: write src/store.cn -->
```canoa
#if (ts) {
  import * as web from "./store_web"
} #else {
  import * as native from "./store_native"
}

export fn describeStore(): string {
  #if (ts) {
    return web.describeStore()
  } #else {
    return native.describeStore()
  }
}
```

<!-- test: write src/main.cn -->
```canoa
import { describeStore } from "./store"

export fn main() {
  print(`Notes are in ${describeStore()}`)
}
```

<!-- test: shell -->
```sh
canoa run --target ts
canoa run --target rust
```

<!-- test: stdout -->
```text
Notes are in the storage of the page
Notes are in a file
```

The other modules import `./store` and never see the two files. The functions of `store.cn` are
short, but they have to be there: one name cannot come from two files, so neither two imports nor
two re-exports of `describeStore` in the two branches compile. A file name such as
`store.swift.cn`, which would replace `store.cn` on one target by itself, is planned for a later
release.

## Say what is not possible

Sometimes a platform cannot do the work at all. An empty function hides that from the user: the
button is there, and nothing happens. Let the type say it:

<!-- test: run -->
```canoa
enum Shared { Done, NotAvailable }

fn canShare(): bool {
  #if (browser || ios || android) {
    return true
  } #else {
    return false
  }
}

fn share(text: string): Shared {
  if (!canShare()) {
    return .NotAvailable
  }
  print(`sharing "${text}"`)
  return .Done
}

export fn main() {
  match (share("my notes")) {
    .Done => print("shared"),
    .NotAvailable => print("Copy the text to share it"),
  }
}
```

```text
Copy the text to share it
```

The caller must handle `.NotAvailable`, and the screen can ask `canShare()` before it shows the
button.

## Pass the platform in

The strongest form has no `#if` in the core at all. The core takes what it needs as a record of
functions ([chapter 21](21-state-and-closures.md#objects-made-of-closures)), and `main` gives the
functions of the platform:

<!-- test: run -->
```canoa
type Platform = { read: (key: string) => string?, write: (key: string, value: string) => void }

type Saved = { count: int, note: string }

fn saveNote(platform: Platform, note: string): Saved {
  const old = platform.read("count") ?? "0"
  const count = (int.parse(old) ?? 0) + 1
  platform.write("count", string(count))
  platform.write(`note.${count}`, note)
  return { count, note }
}

fn inMemory(): Platform {
  let data: Map<string, string> = Map()
  return {
    read: (key) => data.get(key),
    write: (key, value) => {
      data.set(key, value)
    },
  }
}

export fn main() {
  const platform = inMemory()
  print(saveNote(platform, "buy rope"))
  print(saveNote(platform, "fix the seat"))
  print(platform.read("note.1"))
}
```

```text
{ count: 1, note: "buy rope" }
{ count: 2, note: "fix the seat" }
buy rope
```

The web build passes functions over `localStorage`, the server functions over a database, and a
test passes `inMemory()`. Choose this form when the platform part does real work. For one constant,
`#if` is simpler.

## Tests on each target

`canoa test` runs every test on every target of `canoa.json` and compares the results. A test of
platform code can have its own expectations:

<!-- test: write src/platform_checks.cn -->
```canoa
import { storageKey } from "./platform"

test "the key names the program" {
  assert(storageKey().endsWith("notes"))
}

test "the key of each target" {
  #if (ts) {
    assertEqual(storageKey(), "web.notes")
  } #else {
    assertEqual(storageKey(), "notes")
  }
}

#if (rust) {
  test "a native key has no prefix" {
    assertEqual(storageKey().before("."), null)
  }
}
```

<!-- test: shell -->
```sh
canoa test
```

<!-- test: stdout -->
```text
ok the key names the program
ok the key of each target
ok a native key has no prefix
```

The last test exists on Rust only. When a test passes on one target and fails on another, the
report lists each target:

<!-- test: write src/platform_checks.cn -->
```canoa
import { storageKey } from "./platform"

test "the key is short" {
  assertEqual(storageKey(), "notes")
}
```

<!-- test: shell -->
```sh
canoa test 2> errors.txt | head -n 3
rm errors.txt
```

<!-- test: stdout -->
```text
FAILED the key is short
  ts: FAILED: expected "notes", got "web.notes" at platform_checks.cn:4
  rust: ok
```

`canoa test --target rust` runs one target, which is quicker while you work. Run all of them before
you publish, and in CI. The tests run on the computer that you have: a branch for `ios` or
`windows` is checked on Linux, but it runs only on its own system.

## What comes out

Canoa decides the target, the platform and, for TypeScript and Kotlin, `debug`. The conditions over
a system stay in the Swift and Rust output, because only the native build knows them:

<!-- test: write src/main.cn -->
```canoa
fn system(): string {
  #if (ts) {
    return "the web"
  }
  #if (linux) {
    return "Linux"
  }
  return "another system"
}

export fn main() {
  print(system())
}
```

<!-- test: shell -->
```sh
canoa build --target ts --out-dir out/ts
canoa build --target rust --out-dir out/rust
sed -n '/^function system/,/^}/p' out/ts/src/main.cn.ts
sed -n '/^fn system/,/^}/p' out/rust/main.cn.rs
```

<!-- test: stdout -->
```text
function system(): string {
  return "the web";
}
fn system() -> String {
    #[cfg(target_os = "linux")] {
        return "Linux".to_string();
    }
    #[cfg(not(target_os = "linux"))] {
        return "another system".to_string();
    }
}
```

So one Rust or Swift output serves every system, and you build it once. A TypeScript or Kotlin
output is for one platform: build again for another one.

## Native attributes

An attribute writes native text in front of one declaration, for one target. The other targets
ignore it:

<!-- test: run -->
```canoa
@rust(#[inline(always)])
@swift(@inline(__always))
fn mix(a: u32, b: u32): u32 {
  return (a ^ b) * 0x01000193
}

@ts(/** @deprecated Use `mix`. */)
@kotlin(@Deprecated("Use mix."))
fn oldMix(a: u32, b: u32): u32 {
  return a * 31 + b
}

export fn main() {
  print(mix(1, 2))
  print(oldMix(1, 2))
}
```

```text
50332857
33
```

Canoa copies the text and does not read it; a mistake in it is an error of the target compiler. An
attribute gives a hint to a compiler or a tool. It must not change what the declaration is, so do
not write `#[cfg(...)]` there: `#if` is the form for that.

## Reference

| Form | Meaning |
| --- | --- |
| `#if (ts) { ... } #else { ... }` | at the top level, in an `impl` or in a block |
| `ts`, `rust`, `swift`, `kotlin` | the target |
| `browser`, `node`, `bun`, `deno`, `android`, `jvm` | the platform of `canoa.json` |
| `ios`, `macos`, `linux`, `windows` | the system, on Swift and Rust |
| `debug` | not with `--release` |
| `!`, `&&`, `\|\|`, `( )` | combine conditions |
| `@rust(...)`, `@swift(...)`, `@kotlin(...)`, `@ts(...)` | native text before a declaration |

| Diagnostic | Says |
| --- | --- |
| [CN1115](../errors/CN1115.md) | `#if` stands in an expression, a type or a `match` |
| [CN1116](../errors/CN1116.md) | `#else #if` must be nested |
| [CN2001](../errors/CN2001.md) | a build would have the name twice |
| [CN4401](../errors/CN4401.md) | an unknown name in a condition |
| [CN4402](../errors/CN4402.md) | a name is missing in some build that uses it |
| [CN4403](../errors/CN4403.md) | two branches give one name different signatures |

## Exercises

1. Write `fn newline(): string` that gives `"\r\n"` on Windows and `"\n"` elsewhere, and
   `fn joinLines(lines: string[]): string` that uses it. Which test is right on every system?
2. This code does not compile. Say why, and write it with `#if` in one place only.

   <!-- test: error CN2005 -->
   ```canoa
   export fn serverPort(): int {
     #if (debug) {
       const port = 3000
       print(`developing on ${port}`)
     } #else {
       const port = 80
       print(`serving on ${port}`)
     }
     return port
   }
   ```
3. A program logs to a list in a debug build and nowhere in a release build. Write `log(text)` and
   `logged()` so that the callers need no `#if`.

<details>
<summary>Answers</summary>

<!-- test: test -->
```canoa
fn newline(): string {
  #if (windows) {
    return "\r\n"
  }
  return "\n"
}

fn joinLines(lines: string[]): string {
  return lines.join(newline())
}

test "lines come back" {
  const lines = ["a", "", "b"]
  assertEqual(joinLines(lines).lines(), lines)
}

fn port(): int {
  #if (debug) {
    return 3000
  } #else {
    return 80
  }
}

test "the port fits the build" {
  assert([80, 3000].includes(port()))
}

let messages: string[] = []

fn log(text: string) {
  #if (debug) {
    messages.push(text)
  } #else {
    _ = text
  }
}

fn logged(): string[] {
  return messages
}

test "a debug build keeps the messages" {
  log("start")
  #if (debug) {
    assertEqual(logged(), ["start"])
  } #else {
    assertEqual(logged(), [])
  }
}
```

```text
ok lines come back
ok the port fits the build
ok a debug build keeps the messages
```

1. `lines()` accepts both forms, so a test that splits again is right everywhere. A test for
   `"a\nb"` would fail on Windows.
2. A branch inside a function is a scope, so no `port` is visible at the `return`. Return from the
   branches.

</details>

---

[Previous: Bits and bytes](22-bits-and-bytes.md) · [Contents](README.md) · [Next: Calling native code](24-calling-native-code.md)
