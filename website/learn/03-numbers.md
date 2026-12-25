# 3. Numbers

Canoa has two everyday number types, `int` and `float`, and a set of fixed-width types for
bits, bytes and native code. The same expression gives the same result on every target.

## Contents

- [int and float](#int-and-float)
- [Arithmetic](#arithmetic)
- [Division](#division)
- [Overflow is a trap](#overflow-is-a-trap)
- [Rounding and Math](#rounding-and-math)
- [Conversions](#conversions)
- [Reading numbers from text](#reading-numbers-from-text)
- [Writing numbers as text](#writing-numbers-as-text)
- [Special floats](#special-floats)
- [Money](#money)
- [Fixed-width numbers](#fixed-width-numbers)
- [Bits](#bits)
- [Reference](#reference)
- [Exercises](#exercises)

## int and float

An `int` is a whole number from `int.MIN` to `int.MAX`, that is -(2^53 - 1) to 2^53 - 1.
A `float` is a 64-bit floating-point number. A literal with a `.` or an exponent is a
`float`; other number literals are an `int`.

<!-- test: run -->
```canoa
export fn main() {
  print(1_000_000)
  print(0xFF)
  print(0b1010)
  print(3.14)
  print(2.0)
  print(1e3)
  print(int.MAX)
  print(int.MIN)
}
```

```text
1000000
255
10
3.14
2
1000
9007199254740991
-9007199254740991
```

`2.0` prints as `2`: the text of a `float` with no fraction has no `.0`.

An `int` becomes a `float` where a `float` is expected. No other number and no text
converts by itself.

<!-- test: run -->
```canoa
fn half(x: float): float {
  return x / 2
}

export fn main() {
  const n = 7
  print(half(n))
  const mixed = n * 1.5
  print(mixed)
}
```

```text
3.5
10.5
```

## Arithmetic

<!-- test: run -->
```canoa
export fn main() {
  print(7 + 2)
  print(7 - 2)
  print(7 * 2)
  print(7 % 2)
  print(-7 % 3)
  print(2 ** 10)
  print(1 + 2 * 3)
  print((1 + 2) * 3)
  let n = 10
  n -= 3
  n *= 2
  print(n)
}
```

```text
9
5
14
1
-1
1024
7
9
14
```

- `%` has the sign of the left side, as in TypeScript: `-7 % 3` is `-1`.
- `**` is the power operator. `-2 ** 2` is an error, because it reads two ways. Write
  `-(2 ** 2)` or `(-2) ** 2`.

## Division

`/` always gives a `float`, also between two `int`s. `a.div(b)` divides whole numbers and
drops the fraction.

<!-- test: run -->
```canoa
export fn main() {
  print(7 / 2)
  print((7).div(2))
  print((-7).div(2))
  const minutes = 135
  print(`${minutes.div(60)}h ${minutes % 60}min`)
}
```

```text
3.5
3
-3
2h 15min
```

A `float` does not fit an `int`, so this is an error and not a silent rounding:

<!-- test: error CN2122 -->
```canoa
export fn main() {
  const half: int = 7 / 2
  print(half)
}
```

For a negative number, `div` rounds toward zero and `Math.floor` rounds down. Pick the one
you mean. A modulo that is never negative, useful to wrap an index around a list, is:

<!-- test: run -->
```canoa
fn wrap(i: int, length: int): int {
  return ((i % length) + length) % length
}

export fn main() {
  const days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
  print(days[wrap(-1, days.length)])
  print(days[wrap(8, days.length)])
}
```

```text
Sun
Tue
```

## Overflow is a trap

`+`, `-`, `*` and `**` on `int` check the range. A result that does not fit stops the
program with `integer overflow`, where TypeScript would silently lose precision.

<!-- test: run 70 -->
```canoa
export fn main() {
  const big = int.MAX
  print(big)
  print(big + 1)
}
```

```text
9007199254740991
```

`a.div(0)` and `a % 0` on `int` trap with `division by zero`. A `float` never traps: `1 / 0`
is `Infinity`.

[Chapter 13](13-errors.md) explains traps. They are for bugs, not for input that can be
wrong.

## Rounding and Math

`Math.floor`, `Math.ceil`, `Math.round` and `Math.trunc` take a `float` and give an `int`,
ready to use as an index or a count.

<!-- test: run -->
```canoa
export fn main() {
  const x = 2.5
  print(Math.floor(x))
  print(Math.ceil(x))
  print(Math.round(x))
  print(Math.trunc(-2.5))
  print(Math.round(-2.5))
  print(Math.abs(-4))
  print(Math.sign(-0.5))
  print(Math.max(3, 9, 4))
  print(Math.min(2.5, 1))
  print(Math.sqrt(2))
  print(Math.hypot(3, 4))
  print(Math.PI)
}
```

```text
2
3
3
-2
-2
4
-1
9
1
1.4142135623730951
5
3.141592653589793
```

- `Math.round` rounds a half up, toward positive infinity, as TypeScript does.
- `Math.abs`, `Math.sign`, `Math.min` and `Math.max` keep the type: two `int`s give an
  `int`.
- `Math.sin`, `Math.exp`, `Math.log` and the other functions of this kind come from the
  target. Their last digit may differ between targets. Round them before you print or
  compare.

<!-- test: run -->
```canoa
fn degrees(radians: float): float {
  return radians * 180 / Math.PI
}

export fn main() {
  print(Math.sin(Math.PI / 6).toFixed(6))
  print(degrees(Math.atan2(1, 1)).toFixed(3))
  print(Math.log2(1024).toFixed(0))
}
```

```text
0.500000
45.000
10
```

## Conversions

A conversion is a call with the name of the type.

<!-- test: run -->
```canoa
export fn main() {
  const n = 65
  print(float(n) / 2)
  print(string(n) + "!")
  print(char(n))
  print(i32(n))
  print('A'.code)
  print(int(i32(7)))
}
```

```text
32.5
65!
A
65
65
7
```

`int(x)` on a `float` is an error: it would hide how the fraction goes away. Say it with
one of the four rounding functions.

<!-- test: error CN2501 -->
```canoa
export fn main() {
  const price = 9.99
  print(int(price))
}
```

## Reading numbers from text

`int.parse` and `float.parse` return an optional: `null` when the text is not a number.
The whole text must be the number, with no space around it.

<!-- test: run -->
```canoa
export fn main() {
  print(int.parse("42"))
  print(int.parse("-7"))
  print(int.parse("4x2"))
  print(int.parse(" 42"))
  print(int.parse(" 42".trim()))
  print(float.parse("3.5"))
  print(float.parse("1e3"))
  print(float.parse(""))
  const port = int.parse("80a") ?? 8080
  print(port)
}
```

```text
42
-7
null
null
42
3.5
1000
null
8080
```

Reading a list of numbers, and refusing the whole list when one is wrong:

<!-- test: run -->
```canoa
fn numbers(text: string): int[]? {
  let out: int[] = []
  for (const part of text.split(",")) {
    out.push(int.parse(part.trim()) ?? return null)
  }
  return out
}

export fn main() {
  print(numbers("1, 2, 3"))
  print(numbers("1, two, 3"))
}
```

```text
[1, 2, 3]
null
```

## Writing numbers as text

A template puts any number into text. `toFixed(n)` gives a fixed count of decimals.
`padStart` lines columns up.

<!-- test: run -->
```canoa
fn thousands(n: int): string {
  const digits = string(Math.abs(n))
  let out = ""
  for (const [i, c] of digits.chars().entries()) {
    if (i > 0 && (digits.count() - i) % 3 == 0) {
      out += ","
    }
    out += string(c)
  }
  return n < 0 ? `-${out}` : out
}

export fn main() {
  const total = 1234.5
  print(`total: ${total}`)
  print(total.toFixed(2))
  print((0.1 + 0.2).toFixed(2))
  print(0.1 + 0.2)
  for (const n of [7, 42, 1300]) {
    print(string(n).padStart(6))
  }
  print(thousands(1234567))
  print(thousands(-1000))
}
```

```text
total: 1234.5
1234.50
0.30
0.30000000000000004
     7
    42
  1300
1,234,567
-1,000
```

`+` never turns a number into text. `"n = " + 1` is an error: write `` `n = ${n}` ``.

## Special floats

<!-- test: run -->
```canoa
export fn main() {
  const nothing = 0.0 / 0
  print(nothing)
  print(nothing.isNaN())
  print(nothing == nothing)
  print(1 / 0)
  print((-1 / 0).isFinite())
  print(float.MAX)
  print(float.EPSILON)
}
```

```text
NaN
true
false
Infinity
false
1.7976931348623157e+308
2.220446049250313e-16
```

Two floats that come from a calculation are rarely exactly equal. Compare the distance:

<!-- test: run -->
```canoa
fn near(a: float, b: float, tolerance: float = 1e-9): bool {
  return Math.abs(a - b) <= tolerance
}

export fn main() {
  print(0.1 + 0.2 == 0.3)
  print(near(0.1 + 0.2, 0.3))
}
```

```text
false
true
```

## Money

Keep money in the smallest unit, as an `int`. Then sums are exact and an overflow is a
trap, not a wrong balance.

<!-- test: run -->
```canoa
type Money = { cents: int }

impl Money {
  fn parse(text: string): Money? {
    const [whole, rest]: [string, string] = text.splitOnce(".") ?? [text, "00"]
    if (rest.count() != 2) {
      return null
    }
    const units = int.parse(whole) ?? return null
    const cents = int.parse(rest) ?? return null
    return { cents: units * 100 + cents }
  }

  fn percent(self, rate: float): Money {
    return { cents: Math.round(float(self.cents) * rate / 100) }
  }

  fn plus(self, other: Money): Money {
    return { cents: self.cents + other.cents }
  }

  fn text(self): string {
    const rest = string(self.cents % 100).padStart(2, "0")
    return `${self.cents.div(100)}.${rest}`
  }
}

export fn main() {
  const price = Money.parse("19.90") ?? return
  const tax = price.percent(8.25)
  print(tax.text())
  print(price.plus(tax).text())
  print(Money.parse("19.9"))
}
```

```text
1.64
21.54
null
```

This `Money` accepts positive amounts only. Handling a negative sign is a good exercise.

## Fixed-width numbers

`i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64` and `f32` are for bytes, hashes, file
formats and native interfaces. Use `int` for everything else.

<!-- test: run -->
```canoa
export fn main() {
  const byte = u8(200)
  print(byte + u8(100))
  print(u8.wrap(300))
  print(u8.MAX)
  print(i32.MAX + i32(1))
  print(i64.MAX)
  print(int(byte) + 100)
  const typed: u16 = 500
  print(typed)
}
```

```text
44
44
255
-2147483648
9223372036854775807
300
500
```

- Their whole-number arithmetic **wraps**: `u8(200) + u8(100)` is `44`. It never traps.
- `u8(x)` checks the range and traps with `conversion out of range`. `u8.wrap(x)` keeps the
  low bits.
- The two sides of an operator have the same type. Convert one side: `int(byte) + 100`.
- `i64` and `u64` are `bigint` in TypeScript, which is slow. Use them when you need all 64
  bits.

## Bits

The operators `&`, `|`, `^`, `~`, `<<` and `>>` work on `i8` to `u64`, not on `int`.

<!-- test: run -->
```canoa
type Rgb = { r: u8, g: u8, b: u8 }

fn unpack(color: u32): Rgb {
  return { r: u8.wrap(color >> 16), g: u8.wrap(color >> 8), b: u8.wrap(color) }
}

fn pack(c: Rgb): u32 {
  return u32(c.r) << 16 | u32(c.g) << 8 | u32(c.b)
}

export fn main() {
  const teal = unpack(0x1ABC9C)
  print(teal)
  print(pack(teal) == 0x1ABC9C)
}
```

```text
{ r: 26, g: 188, b: 156 }
true
```

A set of flags in one number:

<!-- test: run -->
```canoa
const READ: u8 = 1
const WRITE: u8 = 2
const ADMIN: u8 = 4

fn has(flags: u8, flag: u8): bool {
  return (flags & flag) != 0
}

export fn main() {
  let flags = READ | WRITE
  print(flags)
  print(has(flags, WRITE))
  print(has(flags, ADMIN))
  flags &= ~WRITE
  print(flags)
}
```

```text
3
true
false
1
```

The parentheses in `(flags & flag) != 0` are needed: `!=` binds more tightly than `&`, as
in TypeScript.

[Chapter 22](22-bits-and-bytes.md) goes further: checksums, binary formats and base64.

## Reference

| Call | Result |
| --- | --- |
| `a.div(b)` | whole division, toward zero; traps on 0 |
| `int.parse(s)`, `float.parse(s)` | `int?`, `float?` |
| `int.MIN`, `int.MAX` | the range of `int` |
| `Math.floor(x)`, `ceil`, `round`, `trunc` | `int`; traps when it does not fit |
| `Math.abs(x)`, `sign`, `min(a, b, ...)`, `max(a, b, ...)` | the type of the arguments |
| `Math.sqrt(x)`, `cbrt`, `hypot(a, b)`, `exp`, `log`, `log2`, `log10` | `float` |
| `Math.sin(x)`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2(y, x)` | `float` |
| `Math.PI`, `E`, `SQRT2`, `SQRT1_2`, `LN2`, `LN10`, `LOG2E`, `LOG10E` | constants |
| `x.toFixed(n)` | text with `n` decimals |
| `x.isNaN()`, `x.isFinite()` | `bool` |
| `float.NaN`, `float.Infinity`, `float.MAX`, `float.EPSILON` | constants |
| `int(w)`, `float(n)`, `string(n)`, `char(code)`, `i32(n)`, ... | conversions |
| `i32.wrap(n)`, `u8.wrap(n)`, ... | keeps the low bits |
| `i32.MIN`, `u8.MAX`, ... | the range of a fixed width |

There is no `Math.random` and no `Math.pow` in 0.1. Write `**` for a power;
[chapter 29](29-cookbook.md#a-repeatable-random-generator) has a random generator.

## Exercises

1. Write `isPrime(n: int): bool`.
2. Write `gcd(a: int, b: int): int` with Euclid's algorithm.
3. Convert 98.6 °F to °C and print it with one decimal.

<details>
<summary>Answers</summary>

<!-- test: run -->
```canoa
fn isPrime(n: int): bool {
  if (n < 2) {
    return false
  }
  let d = 2
  while (d * d <= n) {
    if (n % d == 0) {
      return false
    }
    d++
  }
  return true
}

fn gcd(a: int, b: int): int {
  return b == 0 ? a : gcd(b, a % b)
}

export fn main() {
  for (const n of 1..=20) {
    if (isPrime(n)) {
      print(n)
    }
  }
  print(gcd(84, 36))
  print(((98.6 - 32) * 5 / 9).toFixed(1))
}
```

```text
2
3
5
7
11
13
17
19
12
37.0
```

</details>

---

[Previous: Values and variables](02-values-and-variables.md) · [Contents](README.md) · [Next: Text](04-text.md)
