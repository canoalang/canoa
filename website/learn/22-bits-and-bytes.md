# 22. Bits and bytes

File formats, network protocols, checksums and compact storage are made of bytes. This chapter
shows how to read and write them: the fixed-width numbers, the bit operators, `Bytes` and
`u8[]`, the common encodings, and a complete file format with a parser that survives damaged
input.

All of it is portable. The same program gives the same bytes on TypeScript, Rust, Swift and
Kotlin, which is hard to reach by hand: the four languages differ in overflow, in shifts and in
the sign of a byte.

## Contents

- [The number types](#the-number-types)
- [Wrap, convert, check](#wrap-convert-check)
- [The bit operators](#the-bit-operators)
- [Flags](#flags)
- [Fields in one number](#fields-in-one-number)
- [Bytes and u8 arrays](#bytes-and-u8-arrays)
- [Text and bytes](#text-and-bytes)
- [Hex](#hex)
- [Base64](#base64)
- [Byte order](#byte-order)
- [Numbers of variable length](#numbers-of-variable-length)
- [A writer and a reader](#a-writer-and-a-reader)
- [Checksums](#checksums)
- [A complete file format](#a-complete-file-format)
- [Data that arrives in pieces](#data-that-arrives-in-pieces)
- [Speed](#speed)
- [What is not there](#what-is-not-there)
- [Reference](#reference)
- [Exercises](#exercises)

## The number types

| Type | Bits | Range | Typical use |
| --- | --- | --- | --- |
| `u8` | 8 | 0 to 255 | a byte |
| `u16` | 16 | 0 to 65535 | ports, small lengths |
| `u32` | 32 | 0 to 4294967295 | checksums, colors, lengths |
| `u64` | 64 | 0 to 18446744073709551615 | large hashes and ids |
| `i8`, `i16`, `i32`, `i64` | 8 to 64 | negative numbers too | fields of a file format |

A literal can be decimal, hexadecimal or binary, with `_` between the digits. The compiler
checks that it fits:

<!-- test: run -->
```canoa
export fn main() {
  const mask: u8 = 0b0000_1111
  const magic: u32 = 0x89_50_4E_47
  const offset: i16 = -300
  print(mask)
  print(magic)
  print(offset)
  print([u8.MIN, u8.MAX])
  print([i32.MIN, i32.MAX])
}
```

```text
15
2303741511
-300
[0, 255]
[-2147483648, 2147483647]
```

<!-- test: error CN2126 -->
```canoa
export fn main() {
  const byte: u8 = 256
  print(byte)
}
```

Use `int` for every number that only counts something, such as an index or a length. The
fixed-width types are for numbers whose **bits** matter.

## Wrap, convert, check

Arithmetic on `int` traps on overflow. Arithmetic on a fixed-width type **wraps**: it keeps
the low bits, as the processor does. Hash functions and checksums need exactly this.

<!-- test: run -->
```canoa
export fn main() {
  const top: u8 = 255
  print(top + 1)
  const zero: u32 = 0
  print(zero - 1)
  print(i32.MAX + 1)
  const hash: u32 = 0x811C9DC5
  print(hash * 0x01000193)
}
```

```text
0
4294967295
-2147483648
84696351
```

There are three ways to go from one type to another, and no conversion happens by itself:

<!-- test: run -->
```canoa
export fn main() {
  const byte: u8 = 200
  print(int(byte) + 100)
  print(u32(byte) << 8)

  const n = 1000
  print(u16(n))
  print(u8.wrap(n))
  print(i8.wrap(200))
  print(u8.wrap(-1))
}
```

```text
300
51200
1000
232
-56
255
```

| Write | Meaning |
| --- | --- |
| `int(b)`, `u32(b)` | the same number in a type with more room |
| `u8(n)` | the same number, or the trap `conversion out of range` |
| `u8.wrap(n)` | the low 8 bits, never a trap |

Choose by the meaning. A length that must fit is `u16(length)`: a trap is better than a file
with a wrong length. The low byte of a number is `u8.wrap(n)`.

## The bit operators

`&`, `|`, `^`, `~`, `<<` and `>>` take two values of one fixed-width type. The count of a shift
may be any whole number:

<!-- test: run -->
```canoa
fn binary(x: u8): string {
  let text = ""
  for (const i of (0..<8).reversed()) {
    text = `${text}${(x >> i) & 1}`
  }
  return text
}

export fn main() {
  const a: u8 = 0b1100_1010
  const b: u8 = 0b0000_1111
  print(`a      ${binary(a)}`)
  print(`b      ${binary(b)}`)
  print(`a & b  ${binary(a & b)}`)
  print(`a | b  ${binary(a | b)}`)
  print(`a ^ b  ${binary(a ^ b)}`)
  print(`~b     ${binary(~b)}`)
  print(`a << 2 ${binary(a << 2)}`)
  print(`a >> 2 ${binary(a >> 2)}`)
}
```

```text
a      11001010
b      00001111
a & b  00001010
a | b  11001111
a ^ b  11000101
~b     11110000
a << 2 00101000
a >> 2 00110010
```

- `<<` drops the bits that leave at the top. There is no promotion to a wider type, as C has.
- `>>` on an unsigned type fills with zeros. On a signed type it fills with the sign, so
  `i32(-8) >> 1` is `-4`. There is no `>>>`: use an unsigned type.
- The count wraps at the width: `x << 32` on a `u32` is `x`, not 0. It is the rule of
  JavaScript, for all targets.

The operators do not work on `int`. An `int` has 53 bits plus a sign, and a bit operation on it
would mean something else on each target:

<!-- test: error CN2318 -->
```canoa
export fn main() {
  const n = 10
  print(n & 1)
}
```

For the last bit of an `int` write `n % 2`, and for a shift to the right `n.div(2)`.

As in TypeScript, `==` binds more tightly than `&`. Canoa finds the missing parentheses,
because the two sides have no common type:

<!-- test: error CN2318 -->
```canoa
export fn main() {
  const flags: u8 = 5
  print(flags & 4 != 0)
}
```

## Flags

One `u8` holds eight answers of yes or no. Name each bit with a constant:

<!-- test: run -->
```canoa
const READ: u8 = 0b001
const WRITE: u8 = 0b010
const SHARE: u8 = 0b100

fn has(flags: u8, wanted: u8): bool {
  return (flags & wanted) == wanted
}

export fn main() {
  let flags = READ | WRITE
  print(has(flags, WRITE))
  print(has(flags, READ | SHARE))
  flags |= SHARE
  flags &= ~WRITE
  flags ^= READ
  print(flags)
  print(has(flags, SHARE))
}
```

```text
true
false
4
true
```

| To do | Write |
| --- | --- |
| set a bit | `flags \|= BIT` |
| clear a bit | `flags &= ~BIT` |
| turn a bit over | `flags ^= BIT` |
| test a bit | `(flags & BIT) != 0` |

Inside a program, a record with `bool` fields is clearer. Flags are for the outside: a file, a
packet, a native API.

## Fields in one number

A format often puts several small numbers into one. ZIP files store a date in 16 bits: 7 for
the year since 1980, 4 for the month and 5 for the day.

<!-- test: run -->
```canoa
type Date = { year: int, month: int, day: int }

fn pack(date: Date): u16 {
  return u16(date.year - 1980) << 9 | u16(date.month) << 5 | u16(date.day)
}

fn unpack(bits: u16): Date {
  return { year: 1980 + int(bits >> 9), month: int(bits >> 5 & 0b1111), day: int(bits & 0b1_1111) }
}

export fn main() {
  const bits = pack({ year: 2026, month: 12, day: 22 })
  print(bits)
  print(unpack(bits))
}
```

```text
23958
{ year: 2026, month: 12, day: 22 }
```

To write: shift each field to its place, and join with `|`. To read: shift down, and cut with a
mask. Check the range of a field before you pack it; a month of 16 would change the year.

## Bytes and u8 arrays

There are two types for a sequence of bytes:

| | `Bytes` | `u8[]` |
| --- | --- | --- |
| can change | no | yes, as a `let` |
| read a byte | `b[i]` | `xs[i]` |
| length | `b.length` | `xs.length` |
| part | `b.slice(start, end)` | `xs.slice(start, end)` |
| `==` | yes | yes |
| `print` | no | yes |
| JSON | a Base64 text, as a field | an array of numbers |
| loop, `map`, `push` | no | yes |

`Bytes` is a finished block: a file, a message body, the content of a text. Because it cannot
change, a copy costs nothing. `u8[]` is the array in which you build and transform.

<!-- test: run -->
```canoa
export fn main() {
  let buffer: u8[] = [1, 2]
  buffer.push(3, 0xFF)
  const block = Bytes.from(buffer)
  buffer[0] = 9
  print(buffer)
  print(block[0])
  print(block.length)
  print(block.slice(1, 3).toArray())
  print(block == Bytes.from([1, 2, 3, 255]))

  let sum = 0
  for (const i of 0..<block.length) {
    sum += int(block[i])
  }
  print(sum)

  let page: u8[] = Array.filled(4, 0)
  page[2] = 7
  print(page)
}
```

```text
[9, 2, 3, 255]
1
4
[2, 3]
true
261
[0, 0, 7, 0]
```

`Bytes.from` and `toArray` copy the whole block, so convert once and not in a loop. An index
that is out of range traps, as in every array.

Where do bytes come from? In 0.1 the standard library has them in texts and in the bodies of
HTTP messages ([chapter 27](27-http.md)). It has no module for files; a small native function
reads one ([chapter 24](24-calling-native-code.md)).

## Text and bytes

`bytes()` gives the UTF-8 encoding of a text, and `string.fromUtf8` reads it back. The result
is optional, because not every sequence of bytes is text:

<!-- test: run -->
```canoa
export fn main() {
  for (const text of ["canoa", "maçã", "🛶"]) {
    const bytes = text.bytes()
    print(`${text} characters: ${text.count()}, bytes: ${bytes.length}`)
  }
  const half = "maçã".bytes().slice(0, 3)
  print(string.fromUtf8(half))
  print(string.fromUtf8(half.slice(0, 2)))
}
```

```text
canoa characters: 5, bytes: 5
maçã characters: 4, bytes: 6
🛶 characters: 1, bytes: 4
null
ma
```

A limit in a protocol counts bytes, not characters. To cut a text to a number of bytes, do not
cut inside a character. In UTF-8, every byte after the first of a character has the form
`10xxxxxx`:

<!-- test: run -->
```canoa
fn cut(text: string, max: int): string {
  const bytes = text.bytes()
  if (bytes.length <= max) {
    return text
  }
  let end = max
  while (end > 0 && (bytes[end] & 0b1100_0000) == 0b1000_0000) {
    end -= 1
  }
  return string.fromUtf8(bytes.slice(0, end)) ?? ""
}

export fn main() {
  print(cut("maçã", 6))
  print(cut("maçã", 5))
  print(cut("maçã", 3))
  print(cut("🛶", 3).isEmpty)
}
```

```text
maçã
maç
ma
true
```

## Hex

Each byte is two hexadecimal digits. This pair of functions is worth having in every project
that touches bytes, if only to print them:

<!-- test: file hex.cn -->
```canoa
const DIGITS: char[] = "0123456789abcdef".chars()

export fn toHex(bytes: u8[]): string {
  let out = TextWriter()
  for (const byte of bytes) {
    out.write(`${DIGITS[int(byte >> 4)]}${DIGITS[int(byte & 15)]}`)
  }
  return out.toString()
}

export fn fromHex(text: string): u8[]? {
  const digits = text.toLowerCase().chars()
  if (digits.length % 2 != 0) {
    return null
  }
  let bytes: u8[] = []
  for (const i of (0..<digits.length).step(2)) {
    const high = DIGITS.indexOf(digits[i]) ?? return null
    const low = DIGITS.indexOf(digits[i + 1]) ?? return null
    bytes.push(u8(high * 16 + low))
  }
  return bytes
}
```

<!-- test: run -->
```canoa
import { fromHex, toHex } from "./hex"

export fn main() {
  print(toHex("Hi!".bytes().toArray()))
  print(toHex([0, 10, 255]))
  print(fromHex("00FF7f"))
  print(fromHex("abc"))
  print(fromHex("zz"))
}
```

```text
486921
000aff
[0, 255, 127]
null
null
```

`DIGITS` is built at its first use, one time ([chapter 21](21-state-and-closures.md)). A `u8` is
not an index: `int(byte >> 4)` makes one.

## Base64

Base64 puts 3 bytes into 4 characters, 6 bits each. The encoder joins three bytes in a `u32`
and cuts it in four:

<!-- test: run -->
```canoa
const ALPHABET: char[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".chars()

fn toBase64(bytes: u8[]): string {
  let out = TextWriter()
  for (const i of (0..<bytes.length).step(3)) {
    const second = bytes.at(i + 1)
    const third = bytes.at(i + 2)
    const group = u32(bytes[i]) << 16 | u32(second ?? 0) << 8 | u32(third ?? 0)
    out.write(`${ALPHABET[int(group >> 18)]}${ALPHABET[int(group >> 12 & 63)]}`)
    out.write(second == null ? "=" : string(ALPHABET[int(group >> 6 & 63)]))
    out.write(third == null ? "=" : string(ALPHABET[int(group & 63)]))
  }
  return out.toString()
}

export fn main() {
  for (const text of ["", "c", "ca", "can", "canoa"]) {
    print(`"${text}" -> "${toBase64(text.bytes().toArray())}"`)
  }
}
```

```text
"" -> ""
"c" -> "Yw=="
"ca" -> "Y2E="
"can" -> "Y2Fu"
"canoa" -> "Y2Fub2E="
```

In a real program you do not need this function. A field of type `Bytes` is Base64 in JSON,
and the decoder checks it ([chapter 16](16-json.md)). Two records that differ in the type of
one field convert in both directions:

<!-- test: run -->
```canoa
import * as json from "std:json"

type Binary = { data: Bytes }

type Encoded = { data: string }

fn toBase64(data: Bytes): string? {
  const wire: Binary = { data }
  return json.decode<Encoded>(json.encode(wire)).ok()?.data
}

fn fromBase64(data: string): Bytes? {
  const wire: Encoded = { data }
  return json.decode<Binary>(json.encode(wire)).ok()?.data
}

export fn main() {
  print(toBase64("canoa".bytes()))
  print(fromBase64("Y2Fub2E=")?.toArray())
  print(fromBase64("not base64") == null)
  const message: Binary = { data: Bytes.from([0, 255]) }
  print(json.encode(message))
}
```

```text
Y2Fub2E=
[99, 97, 110, 111, 97]
true
{"data":"AP8="}
```

## Byte order

A number of more than one byte can be stored with its high byte first, **big endian**, or with
its low byte first, **little endian**. Network protocols, PNG and Java files are big endian.
ZIP, WAV, BMP and most formats that began on a PC are little endian. The format says which;
the machine that runs the program does not matter when you build the number yourself:

<!-- test: run -->
```canoa
import { toHex } from "./hex"

fn pushU32Big(&out: u8[], value: u32) {
  out.push(u8.wrap(value >> 24), u8.wrap(value >> 16), u8.wrap(value >> 8), u8.wrap(value))
}

fn pushU32Little(&out: u8[], value: u32) {
  out.push(u8.wrap(value), u8.wrap(value >> 8), u8.wrap(value >> 16), u8.wrap(value >> 24))
}

fn u32Big(bytes: u8[], at: int): u32 {
  return (
    u32(bytes[at]) << 24 | u32(bytes[at + 1]) << 16 | u32(bytes[at + 2]) << 8 | u32(bytes[at + 3])
  )
}

fn u32Little(bytes: u8[], at: int): u32 {
  return (
    u32(bytes[at]) | u32(bytes[at + 1]) << 8 | u32(bytes[at + 2]) << 16 | u32(bytes[at + 3]) << 24
  )
}

export fn main() {
  let out: u8[] = []
  pushU32Big(&out, 0x01020304)
  pushU32Little(&out, 0x01020304)
  print(toHex(out))
  print(u32Big(out, 0) == u32Little(out, 4))
  print(u32Big(out, 4))
}
```

```text
0102030404030201
true
67305985
```

For a signed number, read the unsigned one and wrap it: `i32.wrap(u32Big(bytes, at))`.

## Numbers of variable length

Most numbers are small. A **varint** uses 7 bits of each byte for the number, and the highest
bit to say that another byte follows. So 0 to 127 take one byte, and only large numbers take
five. Protocol Buffers, WebAssembly and many databases use this form.

A negative number would always take five bytes, because its high bits are set. **Zigzag** maps
0, -1, 1, -2, 2 to 0, 1, 2, 3, 4 first, so that numbers near zero stay short:

<!-- test: run -->
```canoa
import { toHex } from "./hex"

fn pushVarint(&out: u8[], value: u32) {
  let rest = value
  while (rest >= 0x80) {
    out.push(u8.wrap(rest) | 0x80)
    rest >>= 7
  }
  out.push(u8.wrap(rest))
}

fn zigzag(n: i32): u32 {
  return u32.wrap(n << 1 ^ n >> 31)
}

fn unzigzag(z: u32): i32 {
  return i32.wrap(z >> 1) ^ -i32.wrap(z & 1)
}

export fn main() {
  for (const n of [0, 127, 128, 300, 4294967295]) {
    let out: u8[] = []
    pushVarint(&out, u32(n))
    print(`${n} -> ${toHex(out)}`)
  }
  const signed: i32[] = [0, -1, 1, -2, 2147483647, -2147483648]
  print(signed.map((n) => zigzag(n)))
  print(signed.every((n) => unzigzag(zigzag(n)) == n))
}
```

```text
0 -> 00
127 -> 7f
128 -> 8001
300 -> ac02
4294967295 -> ffffffff0f
[0, 1, 2, 3, 4294967294, 4294967295]
true
```

## A writer and a reader

Positions such as `at + 3` are easy to get wrong. Put the position into a type, and each
function moves it. The reader checks the end before each step, so damaged input gives an error
value and never a trap:

<!-- test: file binary.cn -->
```canoa
export type Writer = { bytes: u8[] = [] }

impl Writer {
  fn byte(&self, value: u8) {
    self.bytes.push(value)
  }

  fn u32(&self, value: u32) {
    self.bytes.push(u8.wrap(value >> 24), u8.wrap(value >> 16))
    self.bytes.push(u8.wrap(value >> 8), u8.wrap(value))
  }

  fn varint(&self, value: u32) {
    let rest = value
    while (rest >= 0x80) {
      self.byte(u8.wrap(rest) | 0x80)
      rest >>= 7
    }
    self.byte(u8.wrap(rest))
  }

  fn signed(&self, n: i32) {
    self.varint(u32.wrap(n << 1 ^ n >> 31))
  }

  fn raw(&self, bytes: Bytes) {
    for (const i of 0..<bytes.length) {
      self.bytes.push(bytes[i])
    }
  }

  fn text(&self, text: string) {
    const bytes = text.bytes()
    self.varint(u32(bytes.length))
    self.raw(bytes)
  }
}

export enum ReadError { Truncated(at: int), BadNumber(at: int), BadText(at: int) }

export type Reader = { bytes: Bytes, at: int = 0 }

impl Reader {
  fn left(self): int {
    return self.bytes.length - self.at
  }

  fn byte(&self): Result<u8, ReadError> {
    if (self.left() < 1) {
      return .Err(.Truncated(self.at))
    }
    self.at += 1
    return .Ok(self.bytes[self.at - 1])
  }

  fn raw(&self, count: int): Result<Bytes, ReadError> {
    if (count < 0 || count > self.left()) {
      return .Err(.Truncated(self.at))
    }
    const start = self.at
    self.at += count
    return .Ok(self.bytes.slice(start, self.at))
  }

  fn u32(&self): Result<u32, ReadError> {
    const b = try self.raw(4)
    return .Ok(u32(b[0]) << 24 | u32(b[1]) << 16 | u32(b[2]) << 8 | u32(b[3]))
  }

  fn varint(&self): Result<u32, ReadError> {
    const start = self.at
    let value: u32 = 0
    for (const shift of (0..<35).step(7)) {
      const part = try self.byte()
      if (shift == 28 && part > 0x0F) {
        break
      }
      value |= u32(part & 0x7F) << shift
      if (part < 0x80) {
        return .Ok(value)
      }
    }
    return .Err(.BadNumber(start))
  }

  fn signed(&self): Result<i32, ReadError> {
    const z = try self.varint()
    return .Ok(i32.wrap(z >> 1) ^ -i32.wrap(z & 1))
  }

  fn text(&self): Result<string, ReadError> {
    const size = int(try self.varint())
    const start = self.at
    const bytes = try self.raw(size)
    return .Ok(string.fromUtf8(bytes) ?? return .Err(.BadText(start)))
  }
}
```

<!-- test: run -->
```canoa
import { Reader, ReadError, Writer } from "./binary"

import { toHex } from "./hex"

type Player = { name: string, score: i32 }

fn read(bytes: Bytes): Result<Player, ReadError> {
  let reader: Reader = { bytes }
  const name = try reader.text()
  const score = try reader.signed()
  if (reader.left() > 0) {
    return .Err(.BadNumber(reader.at))
  }
  return .Ok({ name, score })
}

export fn main() {
  let writer: Writer = {}
  writer.text("Ana")
  writer.signed(-3)
  print(toHex(writer.bytes))
  const bytes = Bytes.from(writer.bytes)
  print(read(bytes))
  print(read(bytes.slice(0, 2)))
  print(read(Bytes.from([1, 0xFF, 0])))
  print(read(Bytes.from([0xFF, 0xFF, 0xFF, 0xFF, 0xFF])))
}
```

```text
03416e6105
Ok({ name: "Ana", score: -3 })
Err(Truncated(1))
Err(BadText(1))
Err(BadNumber(0))
```

- `try` stops at the first problem, and the error says at which byte.
- `read` looks at `reader.left()` at the end. Extra bytes mean that the reader and the file do
  not agree about the format. The check also satisfies the compiler: a last `return
  reader.byte()` would be the error [CN3007](../errors/CN3007.md), because nobody reads the
  position that this call moved.
- A length from the input is only a claim. `raw` compares it with what is left before it takes
  anything. Never write `Array.filled(count, 0)` with a count from outside: four bytes could
  ask for 4 GB.

## Checksums

A checksum tells whether bytes were damaged. CRC-32 is the one of ZIP, PNG and gzip. It works
with a table of 256 numbers, which is a good use of a lazy top-level `const`:

<!-- test: file checksum.cn -->
```canoa
const TABLE: u32[] = Array.filled(256, 0).map((_, i) => tableEntry(u32(i)))

fn tableEntry(index: u32): u32 {
  let value = index
  for (const _ of 0..<8) {
    value = (value & 1) == 1 ? value >> 1 ^ 0xEDB88320 : value >> 1
  }
  return value
}

export fn crc32(bytes: Bytes): u32 {
  let crc: u32 = 0xFFFFFFFF
  for (const i of 0..<bytes.length) {
    crc = TABLE[int(u8.wrap(crc) ^ bytes[i])] ^ crc >> 8
  }
  return ~crc
}

export fn fnv1a(bytes: Bytes): u32 {
  let hash: u32 = 0x811C9DC5
  for (const i of 0..<bytes.length) {
    hash = (hash ^ u32(bytes[i])) * 0x01000193
  }
  return hash
}
```

<!-- test: test -->
```canoa
import { crc32, fnv1a } from "./checksum"

test "the check values of the two standards" {
  assertEqual(crc32("123456789".bytes()), 0xCBF43926)
  assertEqual(crc32("".bytes()), 0)
  assertEqual(fnv1a("a".bytes()), 0xE40C292C)
}

test "one changed bit changes the checksum" {
  assert(crc32("canoa".bytes()) != crc32("banoa".bytes()))
}
```

```text
ok the check values of the two standards
ok one changed bit changes the checksum
```

FNV-1a is shorter and good for hash tables and cache keys, where a rare collision is harmless.
Neither of them protects against a person who changes the bytes on purpose. For passwords,
signatures and tokens, call the cryptography library of the platform
([chapter 24](24-calling-native-code.md)).

When you write an algorithm from a standard, its published check value is your first test.

## A complete file format

A GPS track is a name and a list of positions. As JSON, one point takes about 32 bytes. The
format below takes 2 to 4, because it stores the difference to the point before:

| Part | Form |
| --- | --- |
| magic | the 4 bytes `TRK1` |
| name | a varint with the number of bytes, then UTF-8 |
| count | a varint |
| each point | two zigzag varints: the change of latitude and longitude, in units of 0.00001 degrees |
| checksum | CRC-32 of everything before it, big endian |

<!-- test: file track.cn -->
```canoa
import { Reader, ReadError, Writer } from "./binary"

import { crc32 } from "./checksum"

export type Point = { lat: i32, lon: i32 }

export type Track = { name: string, points: Point[] }

export enum TrackError { NotATrack, Checksum, Damaged(error: ReadError), ExtraBytes(count: int) }

const MAGIC: u32 = 0x54524B31

export fn encodeTrack(track: Track): Bytes {
  let out: Writer = {}
  out.u32(MAGIC)
  out.text(track.name)
  out.varint(u32(track.points.length))
  let last: Point = { lat: 0, lon: 0 }
  for (const point of track.points) {
    out.signed(point.lat - last.lat)
    out.signed(point.lon - last.lon)
    last = point
  }
  out.u32(crc32(Bytes.from(out.bytes)))
  return Bytes.from(out.bytes)
}

export fn decodeTrack(bytes: Bytes): Result<Track, TrackError> {
  const end = bytes.length - 4
  let head: Reader = { bytes }
  if (head.u32().ok() != MAGIC || head.left() < 4) {
    return .Err(.NotATrack)
  }
  let tail: Reader = { bytes, at: end }
  if (tail.u32().ok() != crc32(bytes.slice(0, end)) || tail.left() != 0) {
    return .Err(.Checksum)
  }
  let body: Reader = { bytes: bytes.slice(0, end), at: 4 }
  const track = try readBody(&body).mapErr((error) => TrackError.Damaged(error))
  return body.left() == 0 ? .Ok(track) : .Err(.ExtraBytes(body.left()))
}

fn readBody(&reader: Reader): Result<Track, ReadError> {
  const name = try reader.text()
  const count = int(try reader.varint())
  let points: Point[] = []
  let last: Point = { lat: 0, lon: 0 }
  for (const _ of 0..<count) {
    last = { lat: last.lat + try reader.signed(), lon: last.lon + try reader.signed() }
    points.push(last)
  }
  return .Ok({ name, points })
}
```

<!-- test: run -->
```canoa
import { decodeTrack, encodeTrack, Point, Track } from "./track"

fn sample(): Track {
  const points: Point[] = Array
    .filled(100, 0)
    .map((_, i) => ({ lat: i32(-2290680 + i * 3), lon: i32(-4317290 - i * 5) }))
  return { name: "Guanabara", points }
}

export fn main() {
  const track = sample()
  const bytes = encodeTrack(track)
  print(`${track.points.length} points in ${bytes.length} bytes`)
  match (decodeTrack(bytes)) {
    .Ok(copy) => print(copy == track),
    .Err(error) => print(error),
  }
  print(decodeTrack("hello".bytes()))
  let broken = bytes.toArray()
  broken[20] ^= 0b0000_0001
  print(decodeTrack(Bytes.from(broken)))
}
```

```text
100 points in 225 bytes
true
Err(NotATrack)
Err(Checksum)
```

The order of the checks matters. First the magic number: is this our format at all? Then the
checksum: is it whole? Only then the content. A correct checksum does not make the content
true, because a buggy writer also writes a correct checksum. So the reader below it still
returns errors.

The best tests of a format are properties that hold for every input:

<!-- test: test -->
```canoa
import { decodeTrack, encodeTrack, Point, Track } from "./track"

const far: Point[] = [{ lat: i32.MAX, lon: 0 }, { lat: i32.MIN, lon: 1 }]

test "decode is the opposite of encode" {
  const lists: Point[][] = [[], [{ lat: 1, lon: -1 }], far]
  for (const points of lists) {
    for (const name of ["", "maçã 🛶"]) {
      const track: Track = { name, points }
      assert(decodeTrack(encodeTrack(track)).ok() == track)
    }
  }
}

test "a file that is cut anywhere gives an error" {
  const bytes = encodeTrack({ name: "x", points: far })
  for (const end of 0..<bytes.length) {
    assert(decodeTrack(bytes.slice(0, end)).err() != null)
  }
}

test "a changed byte gives an error" {
  const bytes = encodeTrack({ name: "x", points: far }).toArray()
  for (const i of 0..<bytes.length) {
    let broken = bytes
    broken[i] ^= 0x10
    assert(decodeTrack(Bytes.from(broken)).err() != null)
  }
}
```

```text
ok decode is the opposite of encode
ok a file that is cut anywhere gives an error
ok a changed byte gives an error
```

The points `far` need a difference that does not fit in 32 bits. It wraps when it is written
and wraps back when it is read, so the result is still exact.

## Data that arrives in pieces

A network gives bytes in pieces of any size, not one message at a time. Keep what is not
complete yet, and take the whole messages out. Here each message starts with its length in two
bytes:

<!-- test: run -->
```canoa
type Inbox = { waiting: u8[] = [] }

impl Inbox {
  fn receive(&self, piece: u8[]): string[] {
    self.waiting.push(...piece)
    let messages: string[] = []
    let at = 0
    while (self.waiting.length - at >= 2) {
      const size = int(self.waiting[at]) * 256 + int(self.waiting[at + 1])
      if (self.waiting.length - at - 2 < size) {
        break
      }
      const body = Bytes.from(self.waiting.slice(at + 2, at + 2 + size))
      messages.push(string.fromUtf8(body) ?? "(not text)")
      at += 2 + size
    }
    self.waiting = self.waiting.slice(at)
    return messages
  }
}

export fn main() {
  let inbox: Inbox = {}
  print(inbox.receive([0]))
  print(inbox.receive([2, 104]))
  print(inbox.receive([105, 0, 3, 121, 111, 117, 0]))
  print(inbox.waiting)
}
```

```text
[]
[]
["hi", "you"]
[0]
```

Cut the array once after the loop, not after each message. Many small messages would otherwise
copy the rest again and again. A real protocol also has a largest size, so that a wrong length
does not make the program wait and collect for ever.

## Speed

- `u8`, `u16`, `u32` and the signed types up to 32 bits are fast on every target. `i64` and
  `u64` are `bigint` in TypeScript and much slower there. Use two `u32` when you can.
- Fixed-width arithmetic has no overflow check. In a hot loop it is faster than `int`.
- `Bytes[i]` reads in place. `toArray()` and `Bytes.from` copy all bytes.
- When you know the size, `Array.filled(size, 0)` and an index write avoid the growing of
  `push`.

[Chapter 20](20-ownership-and-performance.md) shows how to find the copies of a program and how
to measure.

## What is not there

In 0.1 there is no function that gives the bits of a `float`, no view of a block as numbers of
another width (`DataView` in JavaScript), and no `for` loop over a `Bytes`. A format with
floating-point fields needs a small native function on each target. For your own formats, store
a whole number of small units, as the track does with its 0.00001 degrees.

## Reference

| Form | Result |
| --- | --- |
| `0xFF`, `0b1010`, `1_000` | literals |
| `u8(n)` | the same number, or a trap |
| `u8.wrap(n)` | the low bits |
| `int(x)`, `u32(x)` | a wider type |
| `u8.MIN`, `u8.MAX` | the range |
| `a & b`, `a \| b`, `a ^ b`, `~a` | bit by bit |
| `a << n`, `a >> n` | shift by `n` modulo the width |
| `&=`, `\|=`, `^=`, `<<=`, `>>=` | change a variable |
| `Bytes.from(xs)`, `b.toArray()` | from and to `u8[]` |
| `b[i]`, `b.length`, `b.slice(start, end)` | read a block |
| `s.bytes()`, `string.fromUtf8(b)` | text to UTF-8, and back to `string?` |

## Exercises

1. Write `fn countOnes(x: u32): int`, which counts the bits that are 1.
2. Write `fn rotateLeft(x: u32, count: int): u32`: the bits that leave at the top come back at
   the bottom.
3. Write `fn characters(bytes: Bytes): int`, which counts the characters of a UTF-8 text without
   decoding it.
4. Run-length encoding writes each run of equal bytes as a count and the byte. Write `squeeze`
   and `expand`, where a run has at most 255 bytes, and a test that they are opposites.
5. Write `fn dump(bytes: Bytes): string[]` that gives lines like
   `0000  63 61 6e 6f  cano`, with 4 bytes in each line and a `.` for a byte that is not
   printable.

<details>
<summary>Answers</summary>

<!-- test: test -->
```canoa
import { toHex } from "./hex"

fn countOnes(x: u32): int {
  let rest = x
  let count = 0
  while (rest != 0) {
    // This clears the lowest bit that is 1.
    rest &= rest - 1
    count += 1
  }
  return count
}

fn rotateLeft(x: u32, count: int): u32 {
  return count % 32 == 0 ? x : x << count | x >> 32 - count
}

fn characters(bytes: Bytes): int {
  return bytes.toArray().count((byte) => (byte & 0xC0) != 0x80)
}

fn squeeze(bytes: u8[]): u8[] {
  let out: u8[] = []
  let i = 0
  while (i < bytes.length) {
    let run = 1
    while (run < 255 && bytes.at(i + run) == bytes[i]) {
      run += 1
    }
    out.push(u8(run), bytes[i])
    i += run
  }
  return out
}

fn expand(bytes: u8[]): u8[]? {
  if (bytes.length % 2 != 0) {
    return null
  }
  let out: u8[] = []
  for (const i of (0..<bytes.length).step(2)) {
    for (const _ of 0..<int(bytes[i])) {
      out.push(bytes[i + 1])
    }
  }
  return out
}

fn dump(bytes: Bytes): string[] {
  let lines: string[] = []
  for (const at of (0..<bytes.length).step(4)) {
    const row = bytes.slice(at, at + 4).toArray()
    const position = toHex([u8.wrap(at.div(256)), u8.wrap(at)])
    const hex = row.map((byte) => toHex([byte])).join(" ").padEnd(11)
    const text = row
      .map((byte) => byte >= 32 && byte < 127 ? string(char(int(byte))) : ".")
      .join("")
    lines.push(`${position}  ${hex}  ${text}`)
  }
  return lines
}

test "bits" {
  assertEqual(countOnes(0xF0F0_0001), 9)
  assertEqual(rotateLeft(0x8000_0001, 1), 3)
  assertEqual(rotateLeft(7, 32), 7)
}

test "characters" {
  assertEqual(characters("maçã 🛶".bytes()), "maçã 🛶".count())
}

test "squeeze and expand are opposites" {
  for (const bytes of ["".bytes(), "aaab".bytes(), "a".repeat(600).bytes()]) {
    assertEqual(expand(squeeze(bytes.toArray())), bytes.toArray())
  }
  assertEqual(squeeze("a".repeat(600).bytes().toArray()).length, 6)
}

test "dump" {
  assertEqual(dump("canoa\n".bytes()), ["0000  63 61 6e 6f  cano", "0004  61 0a        a."])
}
```

```text
ok bits
ok characters
ok squeeze and expand are opposites
ok dump
```

</details>

---

[Previous: State and closures](21-state-and-closures.md) · [Contents](README.md) · [Next: Platform code](23-platform-code.md)
