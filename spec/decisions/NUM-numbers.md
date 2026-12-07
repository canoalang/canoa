# NUM. Numbers

The rules of this area are the final rules of the number lab, with the corrections of the consistency review.
With the helpers of the lab, Rust, Swift, Kotlin, Node and Bun give the same result for 29,612 cases.

The chapter `../language/numbers-and-text.md` specifies the interval proof, the operator mapping tables, the float
text and parsing.

Evidence: the number lab (`canoa/labs/number-tower`), its critique (`canoa-specs/survey/critique-numbers-text.md`),
and the rulings of the design lead (`canoa-specs/survey/design-lead-rulings.md`, issues 9, 19, 28, 31 and 39).

## NUM1 — `int`, the default whole number

`int` is a whole number that is exact on every target: the range is -(2^53 - 1) to 2^53 - 1.

It is `number` in TypeScript, `i64` in Rust, `Int` in Swift (64-bit platforms only), `Long` in Kotlin.

`+`, `-`, `*` and `**` trap when the result leaves the range. `-x` cannot leave it. An `int` is never `-0`.

**Proof.** The compiler omits a check when interval arithmetic proves the result in range. It knows the interval of:

- a literal;
- a fixed-width type;
- the length of an array or of `Bytes`, and the size of a `Map` or of a `Set` (0 to 2^31 - 1; TYP5);
- an index of an array or of `Bytes` after its bounds check has passed, the index in a pair of `xs.entries()` of an array `xs`, and the index parameter of a lambda that is written at the call as the callback of an array method (STD1, rule 5): 0 to 2^31 - 2, because a valid index is below a length; before the check an index is any `int`, and the index rule below covers it; a key of a `Map` is not an index;
- `c.code` of a `char` (0 to 0x10FFFF);
- a loop counter over a range;
- a value after a comparison with a value of known interval.

The interval of a length or a size is always correct: an array, a `Bytes` value, a `Map` or a `Set` never has more than 2^31 - 1 elements. When one would pass this limit, the process stops; it never goes on (TYP5; G10, point 8).

The analysis is specified in `../language/numbers-and-text.md` and runs one time, before the emitters.

**Index position.** A `+` or a `*` on `int` is in index position when it is the index of an element access (`xs[e]` or `b[e]`: a read, a store, a compound store or an `&` argument), or when it is an operand of a `+` or a `*` in index position. Index position is syntax; it does not depend on the proof. When the result of such an operation leaves the range, the program traps with `index out of range`, not with `integer overflow`.

**Index rule.** A `+` or a `*` in index position has no range check when the proof shows three things:

- its two operands are not negative;
- each `+` or `*` above it, up to the element access, has two operands that are not negative, and each such `*` has its other operand at least 1;
- nothing that runs after it and before the bounds check of the access can write output, change a value or trap with another line. VAL12 fixes that order, and `../language/numbers-and-text.md` lists what may run there.

Then a result above the range only grows on its way to the access. The bounds check rejects it, and the program traps with the same line and the same output as with the range check.

The proof and the index rule exist only for speed. Their plain form is the check, which is always correct and lands first (ROAD, rule 4).

**Emitters** (no change of meaning):

- TypeScript prints each check inline, in the spellings of the operator mapping tables (`../language/numbers-and-text.md`), never through a shared helper.
- A value proved inside 32 bits may be an `Int` in Kotlin and is written with `| 0` in TypeScript.
- On Rust, Swift and Kotlin the test of a `+` or a `*` in index position is a call of a runtime function: the range test where the index rule does not apply, and the test of the 64-bit word where it applies. Both trap with `index out of range`. `../language/numbers-and-text.md` names these functions. TypeScript prints the range test inline with the index trap, and plain arithmetic where the index rule applies. No emitter relies on a native overflow trap there (the `+` of Swift, `Math.multiplyExact` in Kotlin): it gives no line of ERR2, or the line `integer overflow`.

**Why.** It is the TypeScript "safe integer": timestamps, sizes and ids fit, and JSON works. Lab: the trap is the cost, not the width. Geometric mean of eight kernels against wrapping 32-bit code: 53 bits with a trap 1.31 (Node) to 2.05 (Kotlin); 32 bits with a trap 1.18 to 1.74. A 32-bit `int` makes every value above 2^31 a `bigint` in TypeScript: 2.8 times slower on Node and 14 times on Bun for a sum. The proof is worth up to 3.3 times (`sumBytes`), the index rule 4.3 times on Rust (`matmul`). A check through a shared helper costs 3.0 to 7.9 times in TypeScript. The claim of draft 1 ("1 to 4% on Node") holds only for a sum of small values. Wrapping speed is one type away: `i32` (NUM3). The interval of a length needs a hard limit: if the process went on with more than 2^31 - 1 elements in an array, arithmetic with no check would give a wrong value in silence. So the process stops at the limit (TYP5; G10, point 8; evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 9). The index rule was not exact in three ways (ruling R1-044). First, its plain form trapped with `integer overflow` where the fast form trapped with `index out of range`, so the two forms gave two outputs (ROAD, rule 4). Second, a factor of 0 brought an unchecked result back into the range: `xs[(a + b) * c]`, with `a + b` above the range and `c` equal to 0, read `xs[0]`. Third, in `ys[p * q] = f()` the call ran and printed before the trap, because a plain store checks its index after the value (VAL12). The rules for the emitters in the critique of the lab named native traps for the test of the 64-bit word (the `+` of Swift, `Math.multiplyExact`). They give no line of ERR2, or the line `integer overflow`. `matmul` keeps the rule: each of its accesses meets the three conditions. An index that passed its bounds check is below a length, so its bound is 2^31 - 2. With 2^31 - 1 the proof gave other marks than the chapter, for example for `mid + 1` in a binary search. An index source names the array, because the first part of a pair of `m.entries()` and the second parameter of the callback of `m.forEach` are keys of a `Map`, and a key of a `Map<int, V>` is any `int` (ruling R1-047).

## NUM2 — `float`, rounding, division and power [0.1] and [next]

`float` is IEEE 754 binary64 on every target.

**`int` and `float`.** An `int` converts to `float` implicitly (the conversion is exact). `float` to `int` is explicit: `Math.floor(x)`, `Math.ceil(x)`, `Math.trunc(x)`, `Math.round(x)` return `int` and trap when the result is NaN, infinite or outside the range of `int`.

`Math.round` rounds a half toward plus infinity, as ECMAScript does (`Math.round(2.5)` is `3`, `Math.round(-2.5)` is `-2`); no emitter uses the native `round`.

**Division.** `/` is real division and its result is `float` also for two `int` operands (`7 / 2` is `3.5`). It never traps: `1 / 0` is `Infinity` and `0 / 0` is `NaN`.

Whole division is `a.div(b)` and rounds toward zero; `a % b` has the sign of `a`; so `a == a.div(b) * b + a % b`. Both trap when `b` is zero.

`%` on two `float` is the remainder of the truncated division.

**Power.** `a ** b` on two `int` is an `int`: it traps when `b` is negative or when the result leaves the range.

**The same bits.** `+ - * /`, `%`, `Math.sqrt`, `Math.abs`, the rounding functions and every conversion give the same bits on every target.

**Functions of the target.** `**` on a `float` and the `Math` functions of the closed list of G10, point 3 (`Math.exp`, `Math.log`, `Math.sin` and the others there) are the functions of the target. The special cases of `**` are those of ECMAScript on every target: `1 ** Infinity`, `(-1) ** Infinity` and `1 ** NaN` are `NaN`.

**Not in 0.1.** `Math.sinh`, `Math.cosh`, `Math.tanh`, `Math.asinh`, `Math.acosh`, `Math.atanh`, `Math.expm1` and `Math.log1p` are not in that list, so they are absent in 0.1; each is a row of SYN14. They are **[next]**: each gets a form that is measured on the four targets, with a runtime function where the native function is far off (Kotlin `asinh`, `acosh` and `atanh`; Rust `atanh`). Where a form still differs by more than the last bit, G10, point 3 names the function and its measured difference before the function lands.

Two errors with fixes:

- a `float` where an `int` is expected, when it comes from `/` ("`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down)");
- a `float` given to a `let` that started as a whole literal ("Start it as `0.0`").

**Why.** `7 / 2 == 3` is the most frequent silent false friend for the audience. Lab: the natives disagree on rounding a half (Kotlin 2 and -2, Rust and Swift 3 and -3, JavaScript 3 and -2), on a float out of range, on `1 ** Infinity`. `Math.floor(a / b)` on two `int` is exact (11,999,782 pairs tested). `exp` differs from Node in 1,935 to 1,954 of 20,000 cases on the other runtimes. The message of the first error gives the direction of each form, because the two forms differ for a negative `n`: for `n` equal to -7, `n.div(2)` is -3 and `Math.floor(n / 2)` is -4. The form that equals `n.div(2)` is `Math.trunc(n / 2)` (evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 31). Ruling R1-050 measured the eight functions that are not in the list (Linux x86-64, 20,025 values for each, against Node 26). On Bun, Swift and Rust, `sinh`, `tanh`, `acosh` and `atanh` differ by up to 2 units of the last place, and `cosh`, `asinh`, `expm1` and `log1p` by up to 1. Rust `atanh` is the exception: at -0.9999999999999999 it gives -18.368, and Node gives -18.715. On the JVM, `sinh`, `cosh`, `tanh`, `expm1` and `log1p` stay within 2 units, but `asinh`, `acosh` and `atanh` differ by up to 5,150, 2,499,428 and 1,930 units. So each function needs its own measured form, 2 units are more than the last bit, and 0.1 does not need them.

## NUM3 — Fixed-width numbers

Fixed-width numbers for binary data, hashing, bit work and native interop: `i8 i16 i32 i64 u8 u16 u32 u64 f32`. The types `i8` to `u64` are the whole-number types; `f32` is IEEE 754 binary32.

**Arithmetic.** `+`, `-`, `*` and unary `-` wrap on the whole-number types `i8` to `u64`.

**Bit operators.** The bit operators `& | ^ ~ << >>` exist only on the whole-number types `i8` to `u64`. A shift count is taken modulo the width of the type. `>>` keeps the sign on a signed type and shifts in zeros on an unsigned type; there is no `>>>`.

The shift count is an `int` or a value of any whole-number type; it needs no conversion, because it is not a part of the result. "Modulo the width" keeps the low bits of the count, as Rust `wrapping_shl` and JavaScript do: a count of -1 on a 32-bit type shifts by 31.

**Division.** `/` is not defined on the whole-number types `i8` to `u64`: `a.div(b)` rounds toward zero and `a % b` has the sign of `a`; both trap when `b` is zero; `MIN.div(-1)` is `MIN` and `MIN % -1` is `0`.

**`f32`.** `f32` has the operators of `float` (`+ - * / %`, the comparisons, `/=`); each result is rounded to binary32 (`Math.fround` in TypeScript); it has no bit operators and no `.div`.

**Power.** `**` is not defined on a fixed-width number: convert first (NUM6).

**Conversion.** No implicit conversion between two fixed-width types or to `int` / `float` (NUM6).

**TypeScript.** `i64` and `u64` are `bigint` in TypeScript. The documentation gives the measured cost: 5 times slower on Node and 65 times on Bun in a hash loop.

**Why.** Wrapping costs nothing where the target has it: a `u32` hash loop takes 816 to 919 µs on all five runtimes. The natives differ on a shift by the width, on `MIN.div(-1)` and on `i64` to `f32`; each now has one rule. Each rule names its types: in draft 2 the rules of the whole-number types stood for every fixed-width number, so by the letter `f32` had bit operators and no `/`. `**` on a fixed-width number had no rule (evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 19).

## NUM4 — Number literals

A whole-number literal is an `int`; a literal with `.` or an exponent is a `float`.

A literal takes the expected type when that type holds its value exactly (`const b: u8 = 255`, `const n: int = 1e3`, `const h: u64 = 0xcbf29ce484222325`).

A literal with `.` or an exponent takes the expected type `float` or `f32` also when that type does not hold its value exactly: the compiler rounds its decimal value to the nearest value of that type (binary64 for `float`, binary32 for `f32`), ties to even, in one step (`const x: float = 0.1` and `const y: f32 = 0.1` are legal). With no expected type, such a literal is a `float`, with the same rounding. A literal whose rounded value is an infinity is an error (`const a = 1e400`, `const z: f32 = 1e39`). A nonzero literal that rounds to zero is legal.

A literal that fits no possible type is an error; a whole-number literal with no expected type must be in the range of `int`.

**The sign.** The `-` in front of a literal belongs to the literal only for its type and range (`-128` as `i8`: `const m: i8 = -128`). Precedence does not change: `-2 ** 2` and `-x ** 2` are errors, as in TypeScript; the fix adds parentheses (SYN8; a row of SYN14).

**Other forms.** `_` separators, `0x`, `0b`, `0o`.

**Why.** The `-` counts for the type and the range because `128` alone does not fit an `i8`. It does not count for precedence, because operators and precedence are TypeScript's (SYN8): with the `-` as a full part of the literal, `-2 ** 2` was 4 in Canoa, a syntax error in TypeScript and -4 in mathematics (evidence: `canoa-specs/survey/critique-numbers-text.md`, section NUM4; `canoa-specs/survey/design-lead-rulings.md`, issue 31). Read alone, "holds its value exactly" seemed to make `const x: float = 0.1` an error. The rule of rounding now names `float`, as it named `f32`. Rounding to nearest gives an infinity above the largest finite value, so the rule names that case too. Before, only the chapter made it an error (CD-numtext-1; ruling R1-075).

## NUM5 — Text of a number, and parsing

**Text.**

- An `int` and a fixed-width whole number: decimal digits, `-` in front of a negative value, nothing else.
- A `float`: the ECMAScript `Number::toString` text (`1.0` prints `1`, `-0` prints `0`, `1e21` prints `1e+21`, `1e-7` prints `1e-7`, then `NaN`, `Infinity`, `-Infinity`). The digits are the shortest that read back as the same value; of several, the closest to the value; of two equally close, the one whose last digit is even.
- The text of an `f32` is the text of the same value as a `float`.

Each runtime implements this in one routine that writes into the buffer of the caller, and the conformance suite holds the table of values.

**Parsing.** `int.parse(text)` and `float.parse(text)` return `T?` and accept the whole text or nothing.

- `int.parse` accepts `-?[0-9]+` when the value is in the range of `int`.
- `float.parse` accepts `-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?`, `NaN`, `Infinity` and `-Infinity`, and gives the nearest `float` (ties to even; a value too large gives an infinity).

So `float.parse` reads every text that the rule above writes.

**Runtime.** The float text routine and the two parsers are parts of the runtimes. The chapter of each target (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`) lists the content of its runtime (TGT6).

On Android the Kotlin runtime runs on the Java library of Android, not of a JDK, and no lab has run it. Lab L9 runs the tables of this decision, of NUM6 and of STR3 on the oldest Android version that 0.1 supports, as the first task of step M6 (ROAD). Where a table fails there, the Kotlin runtime of a build for the platform `android` (PRJ1) uses its own routine. For the float text that routine is the exact routine for a JDK older than 19. The Kotlin suite also runs each such routine on the JVM (TEST6).

**Why.** One result on four targets; the JavaScript form is the one the audience knows. Lab: the helpers (74, 53 and 60 lines) give the text of Node for 1,000,000 doubles; Rust `{}` differed on 134 of them (the tie rule). The native parsers disagree on 43 of 109 texts. A JDK older than 19 needs its own digit generation (150 times slower fallback); Android was not run, so lab L9 runs it before the release (ruling R1-054). The runtimes need the two parsers, and the closed list of TGT6 did not have them; so the target chapters list the content of each runtime (evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 39).

## NUM6 — Conversions are calls

A conversion is a call:

- `int(x)` takes a fixed-width whole number and traps outside the range of `int`; `int(x)` of a `float` or an `f32` is an error that names the four rounding functions.
- `float(x)` takes any number and rounds to nearest, ties to even.
- `T(x)` of a whole number, for a whole-number type `T` of `i8` to `u64`, traps when the value does not fit; `T.wrap(x)` keeps the low bits.
- `f32(x)` of a `float` rounds to nearest, ties to even; `f32(x)` of a whole number is `f32(float(x))`.
- A `float` becomes a fixed-width whole number through `int`: `i32(Math.trunc(x))`. `T(x)` and `T.wrap(x)` of a `float` or an `f32` are errors that show this form.
- `string(x)` takes any `Display` value and gives the text that a template gives (STR7).
- `c.code` is the `int` code of a `char`; `char(code)` traps for a value that is no scalar.
- Text to a number is `int.parse` / `float.parse` only (NUM5).

The prelude also has `float.NaN`, `float.Infinity`, `x.isNaN()` and `x.toFixed(d)`. `isNaN` and `toFixed` take a `float` receiver, and so an `int` through the implicit conversion; an `f32` converts first with `float(x)`.

**`toFixed`.** `x.toFixed(d)` gives the text of ECMAScript `Number.prototype.toFixed`:

- it rounds the exact decimal value of `x`, a half away from zero;
- a `d` outside 0 to 100 is the trap `invalid argument` (ERR2);
- from 1e21 the text is the text of NUM5.

One runtime routine implements it, with a table in the conformance suite.

**Why.** Draft 1 had these calls only in FFI7 [next]; `+` never converts, so the first program needs `string(x)`. `x.toFixed(d)` had a name and no rule, and the natives differ on a half: `2.5` with 0 digits gives `3` in JavaScript and Kotlin and `2` in Rust and Swift. Nothing was said for digits outside 0 to 100 or for values from 1e21. The rule of `T(x)` names the whole-number types `i8` to `u64`, as NUM3 does, because `f32(x)` has its own rule (evidence: `canoa-specs/survey/design-lead-rulings.md`, issues 19 and 28).

---

**Mapping of the numeric types (the NUM table).** The table below gives the native type of each numeric type and of `char`.

The operator spellings of each emitter (checked and proved forms) are the operator mapping tables of
`../language/numbers-and-text.md`. They are normative for the emitters. The checked rows come from the edge suite of
the lab, and the proved rows from its kernels; the product proved in 53 bits comes from a direct run on Node and Bun.
The chapter names each group of rows that the lab did not run. A case of the conformance suite covers each such row
and lands with it (TEST1; ROAD, rule 1). Evidence: the tables "Mapping of the operators" of
`canoa-specs/survey/critique-numbers-text.md`. Where that critique spells an index test with a native trap, the
chapter calls a runtime function instead (NUM1, ERR2).

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `int` | `number` (whole, in the range, never `-0`) | `i64` | `Int` | `Long` |
| `float` | `number` | `f64` | `Double` | `Double` |
| `i8` | `number`, kept with `x << 24 >> 24` | `i8` | `Int8` | `Byte` |
| `i16` | `number`, kept with `x << 16 >> 16` | `i16` | `Int16` | `Short` |
| `i32` | `number`, kept with `x \| 0` | `i32` | `Int32` | `Int` |
| `u8` | `number`, kept with `x & 0xff` | `u8` | `UInt8` | `UByte` |
| `u16` | `number`, kept with `x & 0xffff` | `u16` | `UInt16` | `UShort` |
| `u32` | `number`, kept with `x >>> 0` | `u32` | `UInt32` | `UInt` |
| `i64` | `bigint`, kept with `BigInt.asIntN(64, x)` | `i64` | `Int64` | `Long` |
| `u64` | `bigint`, kept with `BigInt.asUintN(64, x)` | `u64` | `UInt64` | `ULong` |
| `f32` | `number`, kept with `Math.fround(x)` | `f32` | `Float` | `Float` |
| `char` | `number` (the code point) | `char` | `Unicode.Scalar` | `Int` (the code point) |
