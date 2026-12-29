# 24. Calling native code

A Canoa program can call code that is written in TypeScript, Rust, Swift or Kotlin. You need this
for what the language and its library do not have: a sensor of a phone, a fast routine of a
platform library, a function that your app already has.

You declare such a function with `extern fn`: the name, the parameters and the result are Canoa,
the body is text of the target language. The rest of the program calls it like any other function
and does not know what is behind it.

## Contents

- [Do you need it?](#do-you-need-it)
- [A first native function](#a-first-native-function)
- [The rules of native text](#the-rules-of-native-text)
- [How values look on the other side](#how-values-look-on-the-other-side)
- [Values that come back are checked](#values-that-come-back-are-checked)
- [Absent values](#absent-values)
- [Errors](#errors)
- [Names of a platform library](#names-of-a-platform-library)
- [More than one expression](#more-than-one-expression)
- [Native objects](#native-objects)
- [Callbacks](#callbacks)
- [Async functions](#async-functions)
- [Functions of some targets only](#functions-of-some-targets-only)
- [Functions of the host project](#functions-of-the-host-project)
- [When the native compiler complains](#when-the-native-compiler-complains)
- [What it costs](#what-it-costs)
- [Rules to stay safe](#rules-to-stay-safe)
- [Not in 0.1](#not-in-01)
- [Reference](#reference)
- [Exercises](#exercises)

## Do you need it?

Every native function is code that you write and test four times. Look for a shorter way first:

| You want | Use |
| --- | --- |
| text, numbers, JSON, HTTP, time | the [standard library](17-standard-library.md) |
| a different value for each platform | [`#if`](23-platform-code.md) |
| an npm package or a browser API, on TypeScript only | a [`ts:` import](25-typescript-libraries.md) |
| native code that calls Canoa | a [`public` function](26-canoa-in-native-apps.md) |
| Canoa that calls native code, on any target | `extern fn`, this chapter |

## A first native function

A `float` is 64 bits in memory. Canoa has no function that shows these bits, but every target
language has one:

<!-- test: run -->
```canoa
extern fn bitsOf(x: float): u64 {
  ts`new BigUint64Array(new Float64Array([x]).buffer)[0]!`
  rust`x.to_bits()`
  swift`x.bitPattern`
  kotlin`x.toRawBits().toULong()`
}

export fn main() {
  print(bitsOf(1.0))
  print(bitsOf(-0.0) == bitsOf(0.0))
}
```

```text
4607182418800017408
false
```

An **entry** is the name of a target, directly followed by text between back quotes. The build of
a target uses its entry and ignores the others. The caller sees only
`bitsOf(x: float): u64`.

## The rules of native text

- **One expression.** The text is the value that the function returns. Do not write `return`. For
  statements see [More than one expression](#more-than-one-expression).
- **Parameters keep their names.** Only Rust writes them in `snake_case`: `userName` is
  `user_name` in the Rust text.
- **It is not a template.** `${x}` means what it means in the target language. Canoa does not look
  into the text and changes nothing in it.
- **A back quote in the text** needs a longer fence, with a space inside. So the entry
  for a TypeScript template is ``` ts`` `Hi ${name}` `` ```.
- **Two entries for one target** are an error.

<!-- test: error CN4001 -->
```canoa
extern fn now(): int { ts`Date.now()` ts`performance.now()` }
```

Since Canoa does not read the text, a mistake in it is found by the compiler of the target.
[When the native compiler complains](#when-the-native-compiler-complains) shows how.

An `extern fn` cannot have a rest parameter or a pattern as a parameter. Take an array or a record:

<!-- test: error CN4003 CN4004 -->
```canoa
type Point = { x: int, y: int }

extern fn sum(...values: int[]): int

extern fn length({ x, y }: Point): float
```

## How values look on the other side

The text gets each value in the normal type of its language:

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `bool` | `boolean` | `bool` | `Bool` | `Boolean` |
| `int` | `number` | `i64` | `Int` | `Long` |
| `float` | `number` | `f64` | `Double` | `Double` |
| `u8`, `i32` and the like | `number` | `u8`, `i32` | `UInt8`, `Int32` | `UByte`, `Int` |
| `i64`, `u64` | `bigint` | `i64`, `u64` | `Int64`, `UInt64` | `Long`, `ULong` |
| `char` | `number` | `char` | `Unicode.Scalar` | `Int` |
| `string` parameter | `string` | `&str` | `String` | `String` |
| `string` result | `string` | `String` | `String` | `String` |
| `T?` | `T \| undefined` | `Option<T>` | `T?` | `T?` |
| `T[]` parameter | `readonly T[]` | `&[T]` | `[T]` | `List<T>` |
| `T[]` result | `T[]` | `Vec<T>` | `[T]` | `MutableList<T>` |
| `Bytes` parameter | `Uint8Array` | `&[u8]` | `[UInt8]` | `ByteArray` |
| `Bytes` result | `Uint8Array` | `Vec<u8>` | `[UInt8]` | `ByteArray` |
| a record parameter | an object | `&Name` | a struct | a class |
| `(x: A) => R` | a function | `Rc<dyn Fn(A) -> R>` | a `@MainActor` closure | a function |
| no result | `void` | `()` | `Void` | `Unit` |

The [boundary rules](../../spec/language/interop.md#92-native-types-at-the-boundary) list every
type. Rust is the one with two columns in one: a parameter is borrowed, a result is owned. That is
why Rust entries often end in `.to_string()` or `.to_vec()`.

Your own records and enums have the same names in the native text:

<!-- test: run -->
```canoa
type Point = { x: int, y: int }

enum Level { Low, High }

extern fn label(point: Point, level: Level): string {
  ts`point.x + "," + point.y + (level === "High" ? "!" : "")`
  rust`format!("{},{}{}", point.x, point.y, if level == Level::High { "!" } else { "" })`
  swift`"\(point.x),\(point.y)" + (level == .high ? "!" : "")`
  kotlin`"${point.x},${point.y}" + (if (level == Level.High) "!" else "")`
}

extern fn corners(size: int): Point[] {
  ts`[{ x: 0, y: 0 }, { x: size, y: size }]`
  rust`vec![Point { x: 0, y: 0 }, Point { x: size, y: size }]`
  swift`[Point(x: 0, y: 0), Point(x: size, y: size)]`
  kotlin`mutableListOf(Point(0L, 0L), Point(size, size))`
}

export fn main() {
  print(label({ x: 1, y: 2 }, .High))
  print(corners(5))
}
```

```text
1,2!
[{ x: 0, y: 0 }, { x: 5, y: 5 }]
```

An `&` parameter may be changed in place, as in Canoa. The caller writes the `&`:

<!-- test: run -->
```canoa
extern fn reverse(&values: int[]) {
  ts`void values.reverse()`
  rust`values.reverse()`
  swift`values.reverse()`
  kotlin`values.reverse()`
}

export fn main() {
  let values = [1, 2, 3]
  reverse(&values)
  print(values)
}
```

```text
[3, 2, 1]
```

Without `&` the text must not change a value. TypeScript and Kotlin cannot stop every such change,
so this one is a promise that you make.

## Values that come back are checked

A native `number` can hold `0.5` or `2 ** 60`, and a Canoa `int` cannot. So the compiler adds a
check to every result. A wrong value stops the program at the border, on every target, and not
three functions later:

<!-- test: run 70 -->
```canoa
extern fn big(): int { ts`2 ** 60` rust`1i64 << 60` swift`1 << 60` kotlin`1L shl 60` }

export fn main() {
  print("before")
  print(big())
}
```

```text
before
```

The rest is on standard error: `canoa: trap: conversion out of range`. The exit status is 70.

The check looks at each `int` of the result, also inside records and arrays. It does not look at
types: when a TypeScript text returns a string where you declared an `int`, `tsc` is the one that
finds it. For numbers above `int.MAX`, declare `i64` or `u64`, as `bitsOf` does.

## Absent values

A `T?` is the absent value of the target: `undefined`, `None`, `nil` or `null`. On TypeScript both
`null` and `undefined` become the `null` of Canoa, because many APIs use one or the other.

<!-- test: run -->
```canoa
extern fn firstLong(words: string[], length: int): string? {
  ts`words.find((word) => word.length >= length)`
  rust`words.iter().find(|word| word.len() as i64 >= length).cloned()`
  swift`words.first { $0.utf8.count >= length }`
  kotlin`words.firstOrNull { it.length >= length }`
}

export fn main() {
  print(firstLong(["a", "tree", "house"], 3) ?? "none")
  print(firstLong(["a"], 3) ?? "none")
}
```

```text
tree
none
```

This function has a trap for you: it is right for `"tree"` and different for `"maçã"`. Rust and
Swift count bytes here, TypeScript and Kotlin count UTF-16 units. Canoa code gives the same result
everywhere, and native text gives what the target gives. Here plain Canoa is better:
`words.find((word) => word.count() >= length)`.

## Errors

Native code fails in its own ways: TypeScript and Kotlin throw, Swift throws from a `throws`
function, Rust returns `Err`. Declare the result as `Result<T, Error>`, and all four become
`.Err`:

<!-- test: run -->
````canoa
extern fn toNumber(text: string): Result<int, Error> {
  ts`Number(BigInt(text))`
  rust`text.parse::<i64>()`
  swift`try parseInt(text)`
  kotlin`text.toLong()`
}

swift```
struct NotANumber: Error {}

func parseInt(_ text: String) throws -> Int {
  guard let value = Int(text) else { throw NotANumber() }
  return value
}
```

fn addTexts(a: string, b: string): Result<int, Error> {
  return .Ok(try toNumber(a) + try toNumber(b))
}

export fn main() {
  print(addTexts("20", "22").ok())
  print(addTexts("20", "x").ok())
}
````

```text
42
null
```

The Rust text is a `Result` whose error can be printed. The other three return the plain value and
throw. (The block that starts with `swift` and three back quotes is explained in
[More than one expression](#more-than-one-expression).)

`error.message` holds the message of the platform, and it is different on each target: do not test
it and do not show it to a user as it is. If callers must tell failures apart, turn the error into
your own enum in Canoa code (see [Errors](13-errors.md)).

Without `Result`, a native exception is a bug of the program and stops it:

<!-- test: run 70 -->
```canoa
extern fn toNumber(text: string): int {
  ts`Number(BigInt(text))`
  rust`text.parse::<i64>().unwrap()`
  swift`Int(text)!`
  kotlin`text.toLong()`
}

export fn main() {
  print(toNumber("12"))
  print(toNumber("x"))
}
```

```text
12
```

The program ends with status 70 and `canoa: trap: foreign exception` on standard error. On Swift
it stops too, but Swift itself writes the message: a failed `!` ends the process at once, and no
code can catch it.

The other direction does not exist: a trap of Canoa code in a callback is not an error that native
code should catch.

## Names of a platform library

Native text can use full names, such as `std::fs::read` or `java.io.File`. Where a language needs
an import, write it at the top of the file with the target as a prefix:

| Form | Becomes |
| --- | --- |
| `import { readFileSync } from "ts:node:fs"` | `import { readFileSync } from "node:fs"` |
| `import { HashMap } from "rust:std::collections"` | `use std::collections::HashMap;` |
| `import "swift:Foundation"` | `import Foundation` |
| `import { File } from "kotlin:java.io"` | `import java.io.File` |

This program reads and writes a file of bytes on all four targets:

<!-- test: run -->
```canoa
import { readFileSync, unlinkSync, writeFileSync } from "ts:node:fs"
import "swift:Foundation"
import { File } from "kotlin:java.io"

extern fn readFile(path: string): Result<Bytes, Error> {
  ts`readFileSync(path)`
  rust`std::fs::read(path)`
  swift`[UInt8](try Data(contentsOf: URL(fileURLWithPath: path)))`
  kotlin`File(path).readBytes()`
}

extern fn writeFile(path: string, data: Bytes): Result<void, Error> {
  ts`writeFileSync(path, data)`
  rust`std::fs::write(path, data)`
  swift`try Data(data).write(to: URL(fileURLWithPath: path))`
  kotlin`File(path).writeBytes(data)`
}

extern fn removeFile(path: string): Result<void, Error> {
  ts`unlinkSync(path)`
  rust`std::fs::remove_file(path)`
  swift`try FileManager.default.removeItem(atPath: path)`
  kotlin`java.nio.file.Files.delete(File(path).toPath())`
}

fn roundTrip(path: string, text: string): Result<string, Error> {
  try writeFile(path, text.bytes())
  const data = try readFile(path)
  try removeFile(path)
  return .Ok(string.fromUtf8(data) ?? "not a text")
}

export fn main() {
  print(roundTrip("canoa-example.txt", "maçã").ok())
  print(readFile("canoa-example.txt").ok() == null)
}
```

```text
maçã
true
```

The names of a `rust:`, `swift:` or `kotlin:` import exist only in native text. Canoa code cannot
use them, because Canoa does not know what they are. (`ts:` names can be used in Canoa code; that
is the subject of the [next chapter](25-typescript-libraries.md).)

<!-- test: error CN4204 -->
```canoa
import { Instant } from "rust:std::time"

export fn main() {
  print(Instant.now())
}
```

A library that is not part of the platform must be a dependency of the host project: a crate in
`Cargo.toml`, a package in `Package.swift`, an artifact in `build.gradle.kts`, a package in
`package.json`. Canoa adds none of them.

## More than one expression

When one expression is not enough, put a helper function in a **raw block**. It is the name of a
target and a text with three back quotes on their own lines, at the top level of the file:

<!-- test: run -->
````canoa
extern fn luhn(digits: string): bool {
  ts`checkDigits(digits)`
  rust`check_digits(digits)`
  swift`checkDigits(digits)`
  kotlin`checkDigits(digits)`
}

ts```
function checkDigits(text: string): boolean {
  let sum = 0;
  for (let i = 0; i < text.length; i += 1) {
    const digit = Number(text[text.length - 1 - i]);
    sum += i % 2 === 0 ? digit : digit > 4 ? digit * 2 - 9 : digit * 2;
  }
  return sum % 10 === 0;
}
```

rust```
fn check_digits(text: &str) -> bool {
    let sum: u32 = text
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, byte)| {
            let digit = u32::from(byte - b'0');
            if i % 2 == 0 { digit } else if digit > 4 { digit * 2 - 9 } else { digit * 2 }
        })
        .sum();
    sum % 10 == 0
}
```

swift```
private func checkDigits(_ text: String) -> Bool {
  var sum = 0
  for (i, byte) in text.utf8.reversed().enumerated() {
    let digit = Int(byte) - 48
    sum += i % 2 == 0 ? digit : digit > 4 ? digit * 2 - 9 : digit * 2
  }
  return sum % 10 == 0
}
```

kotlin```
private fun checkDigits(text: String): Boolean {
    var sum = 0
    for ((i, c) in text.reversed().withIndex()) {
        val digit = c - '0'
        sum += if (i % 2 == 0) digit else if (digit > 4) digit * 2 - 9 else digit * 2
    }
    return sum % 10 == 0
}
```

export fn main() {
  print(luhn("4539578763621486"))
  print(luhn("4539578763621487"))
}
````

```text
true
false
```

The compiler copies the text of a raw block into the output file of that target and changes
nothing. Only native text sees the names in it.

When the helpers grow, move them into files of their own, one for each target, with one name and
different extensions. The editor then helps you with the native code. After the signature, `from`
names the file without its extension:

<!-- test: shell -->
```sh
mkdir -p size/src && cd size
```

<!-- test: write canoa.json -->
```json
{
  "name": "size",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {}
  }
}
```

<!-- test: write src/size.ts -->
```ts
import { statSync } from "node:fs";

export function fileSize(path: string): number {
  return statSync(path).size;
}
```

<!-- test: write src/size.rs -->
```rust
pub fn file_size(path: &str) -> std::io::Result<i64> {
    Ok(std::fs::metadata(path)?.len() as i64)
}
```

<!-- test: write src/main.cn -->
```canoa
extern fn fileSize(path: string): Result<int, Error> from "./size"

export fn main() {
  print((fileSize("src/size.ts").ok() ?? 0) > 0)
  print(fileSize("nothing").ok())
}
```

<!-- test: shell -->
```sh
canoa run --target ts
canoa run --target rust
cd ..
```

<!-- test: stdout -->
```text
true
null
true
null
```

TypeScript takes `fileSize` from `size.ts`, and Rust takes `file_size` from `size.rs`: Rust names are
in snake case. For the other two targets add `Size.swift` and `Size.kt`. File names have the style of
their language too: `"./fileSize"` is `fileSize.ts`, `file_size.rs`, `FileSize.swift` and
`FileSize.kt`. Another spelling, such as `FileSize.rs` or `"./file-size"`, is found too: case, `_`, `-`
and spaces do not count. Only the targets of your `canoa.json` need a file. A target with a raw entry
after the path, as in ``from "./size" { ts`...` }``, does not need the file. This works in a package
that others use too: the [library example](../../examples/library/README.md) has a file for each
target.

When the native names differ, or you need a type of the file, import the file instead:
`import { sizeOf } from "ts:./size.ts"`, the same with `rust:` and `kotlin:`, and
`import "swift:./Size.swift"`, which names no function because all Swift files are one module. A raw
entry of the `extern fn` then calls the name.

The raw block above also shows when **not** to write native code: the function is plain arithmetic, and in Canoa it
is ten lines that you write once. Use raw blocks for what only the platform can do.

## Native objects

Some native things are not data: a socket, a window, a buffer that is changed in place. Declare
such a type with `extern type` and give the native type of each target. Canoa code holds a value
of it, passes it on and stores it in records, and cannot look inside.

Here is a pixel buffer. Every target has a different type for it:

<!-- test: run -->
````canoa
export extern type Pixels {
  ts`Uint8Array`
  rust`std::rc::Rc<std::cell::RefCell<Vec<u8>>>`
  swift`PixelBuffer`
  kotlin`ByteArray`
}

swift```
final class PixelBuffer {
  var bytes: [UInt8]
  init(_ count: Int) { bytes = [UInt8](repeating: 0, count: count) }
}
```

extern fn newPixels(count: int): Pixels {
  ts`new Uint8Array(count)`
  rust`std::rc::Rc::new(std::cell::RefCell::new(vec![0; count as usize]))`
  swift`PixelBuffer(count)`
  kotlin`ByteArray(count.toInt())`
}

extern fn putPixel(pixels: Pixels, at: int, value: u8) {
  ts`void (pixels[at] = value)`
  rust`pixels.borrow_mut()[at as usize] = value`
  swift`pixels.bytes[at] = value`
  kotlin`pixels.set(at.toInt(), value.toByte())`
}

extern fn getPixel(pixels: Pixels, at: int): u8 {
  ts`pixels[at]!`
  rust`pixels.borrow()[at as usize]`
  swift`pixels.bytes[at]`
  kotlin`pixels[at.toInt()].toUByte()`
}

export type Canvas = { width: int, height: int, pixels: Pixels }

impl Canvas {
  fn create(width: int, height: int): Canvas {
    return { width, height, pixels: newPixels(width * height) }
  }

  fn set(self, x: int, y: int, value: u8) {
    if (x >= 0 && x < self.width && y >= 0 && y < self.height) {
      putPixel(self.pixels, y * self.width + x, value)
    }
  }

  fn row(self, y: int): u8[] {
    return Array.filled(self.width, 0).map((_, x) => getPixel(self.pixels, y * self.width + x))
  }
}

export fn main() {
  const canvas = Canvas.create(4, 2)
  const same = canvas
  same.set(1, 1, 200)
  same.set(9, 9, 1)
  print(canvas.row(0))
  print(canvas.row(1))
}
````

```text
[0, 0, 0, 0]
[0, 200, 0, 0]
```

Four things to learn from it:

- **A native object is shared, not copied.** `same` and `canvas` are two records, and both hold
  the same buffer. This is the one place in Canoa where a change through one name shows through
  another. It is also why `set` takes `self` and not `&self`: the record does not change.
- **Wrap it.** The three `extern fn`s are private. Other modules see `Canvas`, and `set` tests the
  position before native code gets it. An `extern type` cannot have an `impl` of its own, and an
  `extern fn` cannot stand in an `impl`: a record around the handle gives you methods.
- **Rust needs a handle that can be cloned.** `Rc<...>` is the usual form, with `RefCell` when the
  content changes.
- **The object lives as long as something holds it.** A file or a socket still needs a `close`
  function that you call.

A native object has no `==`, cannot be printed and has no JSON form:

<!-- test: error CN2323 CN2501 -->
```canoa
extern type Socket { ts`WebSocket` rust`std::rc::Rc<u8>` swift`Int` kotlin`Int` }

fn describe(a: Socket, b: Socket) {
  print(a == b)
  print(a)
}
```

## Callbacks

A parameter can be a function. Canoa code passes a lambda, and native code calls it:

<!-- test: run -->
```canoa
extern fn everyThird(count: int, visit: (n: int) => bool): int {
  ts`Array.from({ length: Math.ceil(count / 3) }, (_, i) => i * 3).filter(visit).length`
  rust`(0..count).step_by(3).filter(|n| visit(*n)).count() as i64`
  swift`stride(from: 0, to: count, by: 3).filter { visit($0) }.count`
  kotlin`(0L until count step 3L).filter { visit(it) }.size.toLong()`
}

export fn main() {
  let seen: int[] = []
  const even = everyThird(10, (n) => {
    seen.push(n)
    return n % 2 == 0
  })
  print(`${even} of ${seen}`)
}
```

```text
2 of [0, 3, 6, 9]
```

The TypeScript text gives `visit` to `filter`, which calls it with three arguments. That is fine
here, since JavaScript drops arguments that a function does not take.

Native code may also keep the function and call it later, as an event source does:

<!-- test: run -->
````canoa
extern fn onKey(handler: (code: int) => void) {
  ts`void handlers.push(handler)`
  rust`HANDLERS.with_borrow_mut(|all| all.push(handler))`
  swift`handlers.append(handler)`
  kotlin`handlers.plusAssign(handler)`
}

// Stands for the platform that sends the events. It returns the number of handlers.
extern fn pressKey(code: int): int {
  ts`(handlers.forEach((handler) => handler(code)), handlers.length)`
  rust`fire_all(code)`
  swift`fireAll(code)`
  kotlin`handlers.onEach { it(code) }.size.toLong()`
}

ts```
const handlers: ((code: number) => void)[] = [];
```

rust```
type Handler = std::rc::Rc<dyn Fn(i64)>;

thread_local! {
    static HANDLERS: std::cell::RefCell<Vec<Handler>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn fire_all(code: i64) -> i64 {
    let all = HANDLERS.with_borrow(|all| all.clone());
    for handler in &all {
        handler(code);
    }
    all.len() as i64
}
```

swift```
@MainActor private var handlers: [@MainActor (Int) -> Void] = []

@MainActor private func fireAll(_ code: Int) -> Int {
  for handler in handlers { handler(code) }
  return handlers.count
}
```

kotlin```
private val handlers = mutableListOf<(Long) -> Unit>()
```

export fn main() {
  let codes: int[] = []
  onKey((code) => {
    codes.push(code)
  })
  onKey((code) => print(`key ${code}`))
  print(pressKey(104))
  print(pressKey(105))
  print(codes)
}
````

```text
key 104
2
key 105
2
[104, 105]
```

**A callback runs on the thread of the program.** Canoa code is not made for two threads at once.
Many platform libraries call back on a thread of their own; then the native text must switch
first: `Dispatchers.Main` or a `Handler` on Android, the main actor on Swift. Swift refuses a call
from another thread when it compiles. A debug build of Rust and Kotlin stops with the trap
`wrong thread` when such a call uses state of a module; a release build does not look.

Give every "start" function a "stop", or the handlers and all that they hold live forever.

## Async functions

`extern async fn` is a native function that takes time. The entry gives the value to wait for: a
promise in TypeScript, an expression with `.await` in Rust, with `await` in Swift, and a call of a
`suspend` function in Kotlin.

<!-- test: run -->
```canoa
extern async fn after(ms: int, text: string): string {
  ts`new Promise((done) => setTimeout(() => done(text), ms))`
  rust`{ tokio::time::sleep(std::time::Duration::from_millis(ms as u64)).await; text.to_string() }`
  swift`await { try? await Task.sleep(for: .milliseconds(ms)); return text }()`
  kotlin`run { kotlinx.coroutines.delay(ms); text }`
}

export async fn main() {
  const slow = spawn after(30, "slow")
  const fast = spawn after(1, "fast")
  print(await Task.all([slow, fast]))
  print(await after(1, "done"))
}
```

```text
["slow", "fast"]
done
```

`await`, `spawn` and `Task.all` work as in [Async](18-async.md). An `extern async fn` can return a
`Result<T, Error>` too: a rejected promise is then an `.Err`.

Async Rust code runs on `tokio`, and async Kotlin code on `kotlinx.coroutines`. The host project
must have them as dependencies; `canoa build` warns when `Cargo.toml` has no `tokio`. The program
runs on one thread, so a native call that blocks, such as reading a large file, stops all tasks.
Use the async form of the platform for it.

## Functions of some targets only

An `extern fn` that has no entry for a configured target is not an error yet. It means: this target
has the function in its [host project](#functions-of-the-host-project). When the target has nothing
to offer, say so with `#if` and give the function a normal body:

<!-- test: run -->
```canoa
#if (ts || kotlin) {
  extern fn lowerIn(language: string, text: string): string? {
    ts`text.toLocaleLowerCase(language)`
    kotlin`text.lowercase(java.util.Locale.forLanguageTag(language))`
  }
} #else {
  fn lowerIn(language: string, text: string): string? {
    return language == "en" ? text.toLowerCase() : null
  }
}

export fn main() {
  print(lowerIn("en", "TITLE") ?? "cannot do that here")
}
```

```text
title
```

Both branches have the same signature, so callers need no `#if`, and the result type `string?`
tells them that some platforms say no. [Platform code](23-platform-code.md#say-what-is-not-possible)
shows more of this pattern.

## Functions of the host project

An app usually has native code already: a class that reads the battery, a client of an API. To
call it, declare the `extern fn` without a body. The function then lives in a hand-written file of
the project, the **host file**, and the target compiler joins the two.

<!-- test: shell -->
```sh
mkdir device && cd device
```

<!-- test: write canoa.json -->
```json
{
  "name": "device",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" }
  }
}
```

<!-- test: write src/main.cn -->
```canoa
export type Battery = { level: int, charging: bool }

extern fn deviceName(): string

extern fn battery(): Battery

extern fn share(title: string, tags: string[]): bool

extern fn readSetting(key: string): Result<string, Error>

export fn main() {
  print(deviceName())
  print(battery())
  print(share("a note", ["x", "y"]))
  match (readSetting("theme")) {
    .Ok(value) => print(value),
    .Err(error) => print(error.message),
  }
}
```

On TypeScript the host file is `host.ts` in the source folder. It exports a function with the name
of each declaration. The types that the module exports can be imported from its output file:

<!-- test: write src/host.ts -->
```ts
import type { Battery } from "./main.cn.ts";

export function deviceName(): string {
  return "my computer";
}

export function battery(): Battery {
  return { level: 80, charging: false };
}

export function share(title: string, tags: readonly string[]): boolean {
  return title !== "" && tags.length > 0;
}

export function readSetting(key: string): string {
  throw new Error(`no setting "${key}"`);
}
```

`canoa run` cannot start this program, because it does not know your host project. Build it, and
start it from a file of the host:

<!-- test: write start.ts -->
```ts
import { cn_main } from "./src/main.cn.ts";

cn_main();
```

<!-- test: shell -->
```sh
canoa build
node start.ts
```

<!-- test: stdout -->
```text
my computer
{ level: 80, charging: false }
true
no setting "theme"
```

The other targets have the same idea and their own place for the file:

| Target | The host function of `deviceName` |
| --- | --- |
| TypeScript | `export function deviceName()` in `host.ts` of the source folder |
| Rust | `pub fn device_name()` in the module `crate::host` |
| Swift | `func deviceName()` at the top level of any file of the Swift module |
| Kotlin | `fun deviceName()` at the top level of any file of the package in `canoa.json` |

In a Rust project, `src/host.rs` belongs to the crate through the line `mod host;` in `src/lib.rs`:

```rust
use crate::canoa::main::Battery;

pub fn device_name() -> String {
    "my computer".to_string()
}

pub fn battery() -> Battery {
    Battery { level: 80, charging: false }
}

pub fn share(title: &str, tags: &[String]) -> bool {
    !title.is_empty() && !tags.is_empty()
}

pub fn read_setting(key: &str) -> Result<String, String> {
    Err(format!("no setting \"{key}\""))
}
```

Swift functions have no argument labels, so each parameter starts with `_`:

```swift
func deviceName() -> String {
  "my computer"
}

func battery() -> Battery {
  Battery(level: 80, charging: false)
}

func share(_ title: String, _ tags: [String]) -> Bool {
  !title.isEmpty && !tags.isEmpty
}

struct SettingError: Error, CustomStringConvertible {
  let description: String
}

func readSetting(_ key: String) throws -> String {
  throw SettingError(description: "no setting \"\(key)\"")
}
```

In Kotlin a type of the module `main.cn` is in the package `main` below your own package:

```kotlin
package dev.example.device

import dev.example.device.main.Battery

fun deviceName(): String = "my computer"

fun battery(): Battery = Battery(level = 80, charging = false)

fun share(title: String, tags: List<String>): Boolean = title.isNotEmpty() && tags.isNotEmpty()

fun readSetting(key: String): String = throw IllegalStateException("no setting \"$key\"")
```

With these files the same `main.cn` prints the same four lines in a Cargo, a SwiftPM and a Gradle
project. [Canoa inside a native app](26-canoa-in-native-apps.md) shows how such a project starts
the Canoa compiler.

Which form should you choose?

| | Text in the `.cn` file | Native file of the package | Host file |
| --- | --- | --- | --- |
| good for | one short expression | longer code | code that the app has already |
| works in `canoa run` and `canoa test` | yes | yes | no |
| works in a package that others use | yes | yes | each app must write the functions |
| editor help for the native code | no | yes | yes |

You can mix them: a declaration with entries for two targets uses its file, or the host file, on the others.

Tests need no host file when the logic does not call the host itself. Take the value as a
parameter, `fn status(battery: Battery): string`, and only `main` calls `battery()`.

## When the native compiler complains

`canoa check` reads the declaration, not the text. The compiler of the target reads the text:

- `canoa run` and `canoa test` compile the program with it and report an error at your `.cn` file;
- `canoa check --compile` does the same inside your host project, for all targets, without a run.
  It needs the host: a `Cargo.toml`, a `Package.swift` or a Gradle build;
- for TypeScript, plain `canoa check` is enough when the project has the `typescript` package;
- without it, a type error in a TypeScript text stays hidden: Node removes types and does not check
  them.

Here the Rust entry forgets that a parameter is borrowed:

<!-- test: shell -->
```sh
mkdir ../greet && cd ../greet && mkdir src
```

<!-- test: write canoa.json -->
```json
{
  "name": "greet",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "rust": {}
  }
}
```

<!-- test: write src/main.cn -->
```canoa
extern fn polite(name: string): string { rust`name` }

export fn main() {
  print(polite("Ann"))
}
```

<!-- test: shell -->
```sh
canoa check
canoa run 2>&1 | head -5
```

<!-- test: stdout -->
```text
error[CN4601]: E0308: mismatched types
 --> src/main.cn:1:47
  |
1 | extern fn polite(name: string): string { rust`name` }
  | ----------------------------------------------^------ Target text for `polite` is declared here.
```

`canoa check` found nothing, and `canoa run` shows the error of `rustc` with its code `E0308`.
`name.to_string()` corrects it. For a host function that does not match, `canoa check --compile`
says: "The host function `share` in `crate::host` does not match `extern fn share`."

## What it costs

- **The call is a normal call** of the target language. There is no bridge, no copy of a string and
  no JSON in between. A parameter is not copied.
- **An `int` in the result is checked**, which is one comparison. An `int[]` is checked element by
  element, so a result of a million numbers costs one pass. A `float[]`, a `string` and `Bytes` are
  not checked.
- **`print` is written out before each native call**, so that the output of both sides keeps its
  order. A native call for each printed line makes the output slower.
- **One call that handles an array is better than a call for each element**, because these small steps
  then happen once.

[Performance](../guide/performance.md) has the full list of costs.

## Rules to stay safe

Canoa checks the types, the numbers and the absent values. The rest is up to you:

1. **Keep a value only when it is yours.** A read-only parameter is valid during the call. Copy it
   to keep it. Functions and native objects may be kept.
2. **Return new values.** Do not return an array that native code keeps and changes later.
3. **Change only `&` parameters.**
4. **Call Canoa on its own thread.**
5. **Test all four.** A wrong Kotlin entry is not seen by a test on TypeScript. `canoa test` runs
   every configured target and compares them.
6. **Do not build code from text.** Data that a user typed belongs in parameters, never in a shell
   command or an SQL text that the native code puts together.
7. **Keep the border small.** One module with private `extern fn`s and a few exported functions is
   easy to read and to replace.

## Not in 0.1

- an `extern fn` inside an `impl` (write a top-level one and call it);
- an `extern type` with type parameters, or with methods;
- native text in the middle of a Canoa function;
- types of the native library read by the compiler: you write each signature yourself, except on
  TypeScript;
- a weak reference to a native object: a cycle of a native object and a Canoa function that holds
  it is never freed on Rust and Swift.

## Reference

| Form | Meaning |
| --- | --- |
| ``extern fn f(x: int): int { ts`...` rust`...` }`` | a function with native text for each target |
| `extern fn f(x: int): int` | a function of the host project |
| `extern fn f(x: int): int from "./file"` | a function in `file.ts`, `file.rs`, `File.swift` and `File.kt` of the package |
| `extern async fn f(): T` | an async native function; call it with `await` or `spawn` |
| `extern fn f(): Result<T, Error>` | a native exception or `Err` becomes `.Err` |
| `extern fn f(): T` | a native exception is the trap `foreign exception` |
| `extern fn f(): T?` | the absent value of the target becomes `null` |
| ``extern type Name { ts`...` rust`...` }`` | a native type, held by reference |
| `ts`, `rust`, `swift` or `kotlin` and three back quotes | a raw block: native declarations |
| `import { A } from "rust:a::b"` | a native import for the native text |
| `import { f } from "rust:./file.rs"` | a native file of the package; also `ts:`, `kotlin:`, and `import "swift:./file.swift"` |
| `canoa check --compile` | let the target compilers check the text |

| Code | Reason |
| --- | --- |
| [CN4001](../errors/CN4001.md) | two entries for one target |
| [CN4002](../errors/CN4002.md) | two modules declare the same host function |
| [CN4003](../errors/CN4003.md), [CN4004](../errors/CN4004.md) | a rest parameter, a pattern |
| [CN4204](../errors/CN4204.md) | a native name used in Canoa code |
| [CN4402](../errors/CN4402.md) | an `extern type` used on a target for which it has no entry |
| [CN4601](../errors/CN4601.md) | an error of the target compiler |

## Exercises

1. Write `extern fn cpuCount(): int` for all four targets (`os.availableParallelism()` of
   `node:os`, `std::thread::available_parallelism()`, `ProcessInfo.processInfo.activeProcessorCount`,
   `Runtime.getRuntime().availableProcessors()`). Print only whether it is at least 1.
2. The function below works in every test and still has a mistake. Which one?

   ```ts
   let last: readonly string[] = [];

   export function remember(names: readonly string[]): void {
     last = names;
   }
   ```

3. Write a counter as a native object: `extern type Counter`, a function that makes one and a
   function that adds to it and returns the new value. Show that two names share it.
4. Write `fn decodeBase64(text: string): Bytes?` for the targets `ts` and `kotlin`, and let the
   other targets return `null`. Kotlin has `java.util.Base64`; on TypeScript use
   `Buffer.from(text, "base64")`.

<details>
<summary>Answers</summary>

1. Two of the four need a conversion to the native type of `int`:

<!-- test: run -->
```canoa
import { availableParallelism } from "ts:node:os"
import "swift:Foundation"

extern fn cpuCount(): int {
  ts`availableParallelism()`
  rust`std::thread::available_parallelism().map_or(1, |n| n.get() as i64)`
  swift`ProcessInfo.processInfo.activeProcessorCount`
  kotlin`Runtime.getRuntime().availableProcessors().toLong()`
}

export fn main() {
  print(cpuCount() >= 1)
}
```

```text
true
```

2. It keeps a read-only parameter after the call. The Canoa caller may change its array later, and
   `last` changes with it. Write `last = [...names]`.

3. Each target has its own cell:

<!-- test: run -->
````canoa
extern type Counter {
  ts`{ value: number }`
  rust`std::rc::Rc<std::cell::Cell<i64>>`
  swift`CounterBox`
  kotlin`java.util.concurrent.atomic.AtomicLong`
}

swift```
final class CounterBox { var value = 0 }
```

extern fn newCounter(): Counter {
  ts`{ value: 0 }`
  rust`std::rc::Rc::new(std::cell::Cell::new(0))`
  swift`CounterBox()`
  kotlin`java.util.concurrent.atomic.AtomicLong()`
}

extern fn add(counter: Counter, amount: int): int {
  ts`(counter.value += amount)`
  rust`{ counter.set(counter.get() + amount); counter.get() }`
  swift`{ counter.value += amount; return counter.value }()`
  kotlin`counter.addAndGet(amount)`
}

export fn main() {
  const a = newCounter()
  const b = a
  print(add(a, 2))
  print(add(b, 3))
}
````

```text
2
5
```

4. The branches of `#if` have the same signature:

<!-- test: run -->
```canoa
#if (ts || kotlin) {
  extern fn decodeBase64(text: string): Bytes? {
    ts`new Uint8Array(Buffer.from(text, "base64"))`
    kotlin`java.util.Base64.getDecoder().decode(text)`
  }
} #else {
  fn decodeBase64(text: string): Bytes? {
    return null
  }
}

export fn main() {
  const data = decodeBase64("Y2Fub2E=")
  print(data == null || string.fromUtf8(data) == "canoa")
}
```

```text
true
```

</details>

---

[Previous: Platform code](23-platform-code.md) · [Contents](README.md) · [Next: TypeScript libraries](25-typescript-libraries.md)
