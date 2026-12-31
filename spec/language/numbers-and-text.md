# Numbers and text

This chapter specifies the numeric types, the interval proof of `int`, the operator mapping tables of the four emitters, the text of a number, the parse functions, the string and `char` model, every string function, templates and builders, `Bytes`, the text of a value and `print`.

The decisions of the areas NUM and STR are the source of every rule here. A rule that comes from a decision cites it in parentheses, for example (NUM1). A sentence marked (CD-numtext-n) is a chapter decision: the decisions do not fix the point, and this chapter fixes it with the simplest rule that fits the goals. The list of chapter decisions is in section 15.

The chapter is about version 0.1. A part that is later is marked [next] or [later].

## Contents

1. [Scope, terms and notation](#1-scope-terms-and-notation)
2. [Number literals](#2-number-literals)
3. [`int` and the interval proof](#3-int-and-the-interval-proof)
4. [`float`](#4-float)
5. [Fixed-width numbers](#5-fixed-width-numbers)
6. [The operator mapping tables](#6-the-operator-mapping-tables)
7. [The text of a number, and parsing](#7-the-text-of-a-number-and-parsing)
8. [`string` and `char`](#8-string-and-char)
9. [Positions](#9-positions)
10. [The string functions](#10-the-string-functions)
11. [Templates, builders, append forms and `TextWriter`](#11-templates-builders-append-forms-and-textwriter)
12. [`Bytes`](#12-bytes)
13. [The text of a value, and `print`](#13-the-text-of-a-value-and-print)
14. [The runtime functions of this chapter](#14-the-runtime-functions-of-this-chapter)
15. [Chapter decisions](#15-chapter-decisions)

## 1. Scope, terms and notation

### 1.1 Terms

- **MAX** is 9007199254740991, that is 2^53 - 1. The **range of `int`** is -MAX to MAX, both included (NUM1).
- The **int32 range** is -2147483648 to 2147483647 (-2^31 to 2^31 - 1).
- A **Unicode scalar value**, or **scalar**, is a code point in U+0000 to U+D7FF or U+E000 to U+10FFFF. A surrogate (U+D800 to U+DFFF) is not a scalar.
- A **code unit** is one element of the native encoding of a string: a byte of UTF-8 in Rust and Swift, a 16-bit unit of UTF-16 in TypeScript and Kotlin.
- A **trap** is one of the closed list of ERR2. This chapter names a trap by its line without the prefix `canoa: trap: `: `integer overflow`, `division by zero`, `conversion out of range`, `negative exponent`, `invalid char`, `invalid argument`, `index out of range`.
- A **runtime function** is a function of the runtime library of a target (TGT6). Its name carries the reserved prefix of ID3. Section 14 lists every runtime function of this chapter with its signature.
- A **temporary** is a local variable that lowering or `legalize` adds to one function to hold an intermediate value (TGT7). A temporary that only the printed form of one node uses is a scratch local: `legalize` makes it for the forms of its own target and names it in the node (`../toolchain/ir.md`, section 9.4, CD-ir-15). On TypeScript `legalize` declares the scratch locals of a checked form (`cn_t`, `cn_p`, `cn_x`, `cn_y`, and `cn_b` for a `bigint`) with one `Let` for each at the start of the innermost function or lambda body, in the order of the numbers (`../toolchain/ir.md`, section 9.4, rule 2), and the printer writes each as `let cn_t1: number = 0;` or `let cn_b1: bigint = 0n;` (`../targets/typescript.md`, section 7.1, rule 2). Every other temporary is declared where its form puts it: the index `cn_i` by its loop, the string `cn_s` of a loop over code points by a `const` before the loop (8.6), the buffer `cn_s` of a Rust template value by the template, and the writer `cn_w` of a Swift template value by a `var` (11.1). Each occurrence of a form gets its own temporaries (CD-numtext-33). Lowering and `legalize` number the temporaries of a function 1, 2, 3, ... in IR order, which is the source order of TOOL12 (`../toolchain/ir.md`, section 9.4, CD-ir-14). No number names two temporaries, so a form inside an operand of another form never overwrites a temporary that the outer form still needs. The printer gives no name and no number (TGT7). The names in the tables stand for these numbered temporaries: `cn_t`, `cn_p`, `cn_x` and `cn_y` are spelled `cn_t<n>` (`cn_b<n>` for a `bigint`), and `cn_s`, `cn_w` and `cn_i` are spelled `cn_s<n>`, `cn_w<n>` and `cn_i<n>`. A name that a printed form adds in its own scope is a fixed name of the form, not a temporary. It starts with the reserved prefix (TGT7, ID3), so it never meets a user name: `cn_v` is the value of the `T?` row of 11.1 or the part that the Rust form of a cut function keeps (10.13), and `cn_o` is the buffer parameter of a closure that a form writes (the Kotlin `.also` forms of 11.1 and the `print` forms of 13.2).
- A **simple operand** is a name of a local variable or of a parameter, or a number literal. A TypeScript form that reads an operand more than once needs simple operands. When an operand is not simple, the form starts by storing each operand in a temporary, left to right: `(cn_x = A, cn_y = B, <form with cn_x and cn_y>)`. So each operand is evaluated one time, in the order of VAL12.
- The **kept-with form** of a fixed-width type in TypeScript is the expression that brings a `number` or `bigint` back into the range of the type (the NUM table, section 5.1). `K_T(e)` is the kept-with form of type `T` applied to the expression `e`.

### 1.2 Notation in the tables

- `a`, `b` are operands; `x` is the operand of a conversion; `n` is a shift count.
- A cell with a function name such as `cn_rt::int_add(a, b)` is a call of the runtime function of section 14.
- `MAX` in a cell is printed as the literal `9007199254740991`. `-MAX` is printed as `-9007199254740991`.
- Every row of the tables in section 6 is normative: an emitter prints exactly that text, with the operands and temporaries in place (NUM, the NUM table).
- Printing rule 1 of section 6, with its rule for the parentheses of Rust, holds for every table of this chapter. So `c.code` (section 8.4) prints `c as i64` as an argument and `(c as i64)` as an operand, and `b.length` (section 12) prints `b.len() as i64` as a `let` value.

## 2. Number literals

### 2.1 Forms

A number literal has one of these forms (NUM4):

| Form | Example | Kind |
| --- | --- | --- |
| decimal digits | `42`, `1_000_000` | whole |
| `0x` and hex digits | `0xff`, `0xcbf2_9ce4_8422_2325` | whole |
| `0b` and binary digits | `0b1010` | whole |
| `0o` and octal digits | `0o755` | whole |
| digits, `.`, digits | `3.25`, `0.5` | float |
| digits, then `e` or `E`, an optional sign, digits | `1e3`, `2.5e-4` | float |

A `_` may stand between two digits. The lexical rules are in `grammar.md`. A literal has no sign of its own: a `-` in front of a literal is the unary operator, with the special rule of section 2.3.

### 2.2 The type of a literal

1. A whole literal without an expected type is an `int`. Its value must be in the range of `int`; otherwise it is an error (NUM4).
2. A float literal (with `.` or an exponent) without an expected type is a `float`.
3. With an expected type `T` (TYP8), a literal takes `T` when `T` holds its value exactly (NUM4):
   - `const b: u8 = 255` is a `u8`; `const c: u8 = 256` is an error;
   - `const n: int = 1e3` is an `int` (the value of `1e3` is whole); `const m: int = 1.5` is an error;
   - `const h: u64 = 0xcbf29ce484222325` is a `u64`;
   - `const x: float = 1` is a `float`.
4. A float literal with the expected type `float` or `f32` rounds its exact decimal value to the nearest value of that type (binary64 or binary32), ties to even, in one step (NUM4): `const x: float = 0.1` and `const y: f32 = 0.1` are legal. A whole literal with the expected type `float` or `f32` takes that type only when the type holds its value exactly: `const y: f32 = 16777217` and `const z: float = 9007199254740993` are errors.
5. A float literal whose nearest binary64 value is infinite (`1e400`) is an error. A float literal with the expected type `f32` whose nearest binary32 value is infinite (`const z: f32 = 1e39`) is an error. A nonzero literal that rounds to zero is legal (NUM4).
6. A literal that fits no possible type is an error (NUM4).

```canoa
const count = 3                 // int
const ratio = 0.75              // float
const mask: u8 = 0xff           // u8
const seed: u64 = 0xcbf29ce484222325
const big: int = 1e15           // int, the value is whole
const half: f32 = 0.5           // f32
```

**Literals in an operator.** `types-and-checking.md`, section 6.6, types the operands of a binary operator (arithmetic, bit, comparison, equality, compound assignment). For a number literal, with or without a unary `-`, its rules give:

- next to an operand of a number type `T`, the literal takes `T` by the rules above: `x + 256` with `x: u8` is an error;
- next to an operand whose type is not a number type or the optional of one (a `string`, an enum, a type parameter, a foreign value), the literal takes its own type by rules 1 and 2, and the operator checks the pair: `"n = " + 5` is `string-plus`. The one exception is an `int` literal that is an operand of `==` or `!=` next to a raw-value enum or its optional: `prio == 1` is `literal-for-enum` (`types-and-checking.md`, section 6.6) (ruling R5-009);
- a literal with `.` or an exponent next to an `int` takes `float`, and the `int` operand converts (section 3.2): `n * 0.5` and `n * 2.0` are `float`;
- two literals take their own types by rules 1 and 2. The expected type of the whole operation does not reach them: `200 + 100` is an `int`, so `const x: u8 = 200 + 100` is an error.

A shift count is not part of the result (NUM3), so a literal count is an `int`. The arguments of a generic function such as `Math.max` follow the generic inference of `types-and-checking.md`, section 6.4: `Math.max(x, 0)` with `x: u8` is a `u8`.

```canoa
fn hash(h: u32, b: u8): u32 {
  return (h ^ u32(b)) * 0x01000193   // the literal is a u32
}
```

### 2.3 The sign and `**`

The `-` in front of a literal belongs to the literal for its type and its range, and for nothing else (NUM4, issue 31):

- `const m: i8 = -128` is legal: the value -128 fits `i8`, although 128 alone does not.
- `const lo: int = -9007199254740991` is legal; `-9007199254740992` is an error.
- The rule holds with or without spaces between `-` and the literal (CD-numtext-3). It does not hold with parentheses: `-(128)` as an `i8` is an error, because `128` alone does not fit.

Precedence does not change (SYN8). `-2 ** 2` and `-x ** 2` are errors, as in TypeScript. The fix adds parentheses: `(-2) ** 2` is 4, `-(2 ** 2)` is -4 (SYN14).

```canoa
const a = (-2) ** 2    // 4
const b = -(2 ** 2)    // -4
const m: i8 = -128
```

### 2.4 How each emitter prints a literal

A literal is printed from its value and its type, never from its source text (CD-numtext-4). A whole value is printed in decimal. `D` below is the text of a `float` value by section 7.2 (the text of NUM5).

| Type | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `int` | digits: `42`, `-7` | digits and `i64`: `42i64`, `-7i64` | digits: `42`, `-7` | digits and `L`: `42L`, `-7L` |
| `float` | `D`: `0.5`, `1e+21` | `D` and `f64`: `0.5f64`, `1f64`, `1e+21f64` | `D`, with `.0` added when `D` has no `.` and no `e`: `0.5`, `1.0`, `1e+21` | the same as Swift |
| `i8`, `i16`, `i32` | digits | digits and the type: `-128i8` | `Int8(-128)`, `Int16(..)`, `Int32(..)` | `i8`: `(-128).toByte()`; `i16`: `(..).toShort()`; `i32`: digits, and `Int.MIN_VALUE` for -2147483648 |
| `u8`, `u16`, `u32` | digits | digits and the type: `255u8` | `UInt8(255)`, `UInt16(..)`, `UInt32(..)` | `u8`: `255u.toUByte()`; `u16`: `..u.toUShort()`; `u32`: `4294967295u` |
| `i64` | digits and `n`: `-5n` | digits and `i64` | `Int64(-5)` | digits and `L`, and `Long.MIN_VALUE` for -2^63 |
| `u64` | digits and `n` | digits and `u64` | `UInt64(..)` | digits and `uL` |
| `f32` | `D` of the binary32 value | `D` of the binary32 value and `f32` | `Float(D)` with the `D` of the binary32 value | `D` of the binary32 value and `f` |

The binary32 value of an `f32` literal is computed by the compiler (rule 4 of section 2.2). Every binary32 value is a binary64 value, and its text `D` reads back as that binary64 value; so each target reads `D` back as the same binary32 value in one rounding step (CD-numtext-4). For `0.1` as an `f32` every target prints `0.10000000149011612` with the form of its row. A `float` or `f32` literal whose value is -0 keeps its sign, although its `D` is `0` (section 7.2, rule 2): TypeScript `-0`, Rust `-0f64` and `-0f32`, Swift `-0.0` and `Float(-0.0)`, Kotlin `-0.0` and `-0.0f` (CD-numtext-4).

## 3. `int` and the interval proof

### 3.1 The type

`int` is a whole number that is exact on every target. Its range is -MAX to MAX (NUM1).

| Target | Native type |
| --- | --- |
| TypeScript | `number`, always a whole number in the range, never `-0` |
| Rust | `i64` |
| Swift | `Int` (64-bit platforms only, TGT4) |
| Kotlin | `Long` |

**The trap.** `+`, `-`, `*` and `**` trap with `integer overflow` when the exact result leaves the range (NUM1). A `+` or a `*` in index position traps with `index out of range` instead (section 3.3.7; NUM1). The test is made at each operation, never once for a whole expression: `a + b - b` traps when `a + b` leaves the range. The same holds for `++`, `--`, `+=`, `-=`, `*=`: each is one operation with one test.

**No `-0`.** An `int` is never `-0` (NUM1). Unary `-` cannot leave the range, because the range is symmetric. TypeScript is the only target with a `-0`; the TypeScript forms of section 6.1 never produce it.

### 3.2 Operations

| Operation | Result type | Meaning |
| --- | --- | --- |
| `a + b`, `a - b`, `a * b` | `int` | the exact result; trap `integer overflow` outside the range; a `+` or a `*` in index position traps with `index out of range` (section 3.3.7) |
| `-a` | `int` | the negation; never traps |
| `a / b` | `float` | real division of `float(a)` by `float(b)` (NUM2); never traps |
| `a.div(b)` | `int` | the quotient rounded toward zero; trap `division by zero` when `b` is 0 (NUM2) |
| `a % b` | `int` | `a - a.div(b) * b`: the sign of `a`; trap `division by zero` when `b` is 0 (NUM2) |
| `a ** b` | `int` | `a` multiplied `b` times; `0 ** 0` is 1; trap `negative exponent` when `b < 0`; trap `integer overflow` when the result leaves the range (NUM2) |
| `==`, `!=`, `<`, `<=`, `>`, `>=` | `bool` | the order of whole numbers |
| `Math.abs(a)` | `int` | the absolute value; never traps, because the range is symmetric (`prelude-and-std.md`, section 4.5) |
| `Math.sign(a)` | `int` | `-1`, `0` or `1` by the sign of `a` (`prelude-and-std.md`, section 4.5) |
| `Math.min(a, b, ...)`, `Math.max(a, b, ...)` | `int` | the least or the greatest argument; at least two arguments (`prelude-and-std.md`, section 4.5) |

`.div` and `%` never leave the range: the range is symmetric, so `MIN.div(-1)` does not exist for `int`.

**`int` and `float`.** An `int` converts to `float` implicitly; the conversion is exact (NUM2). The places of the conversion are those of `types-and-checking.md`, section 5.1: where a `float` is expected (TYP8), the receiver of a `float` method (`isNaN`, `isFinite`, `toFixed`), and the `int` operand of an operator whose other operand is a `float`. A `float` never converts to `int` implicitly. The errors of NUM2 with their fixes:

- a `float` from `/` where an `int` is expected: "`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down)";
- a `float` stored into a `let` that started as a whole literal: "Start it as `0.0`".

```canoa
fn mean(xs: int[]): float {
  let sum = 0
  for (const x of xs) { sum += x }
  return sum / xs.length          // a float: 7 / 2 is 3.5
}
fn half(n: int): int {
  return n.div(2)                 // -7 gives -3; Math.floor(n / 2) gives -4
}
```

### 3.3 The interval analysis

The interval analysis exists only for speed. Its plain form is the check on every operation, which is always correct and lands first (NUM1; ROAD, rule 4). The analysis never changes a result: it removes a test only where the test cannot fail, or, by the index rule, where the bounds check gives the same line and the same output (section 3.3.7).

**Where it runs.** The analysis runs one time for each function body and each lambda body, on the typed IR after the ownership pass and before `legalize` (TGT7). Its marks are the same for the four targets (CD-numtext-7). It reads only the body that it marks: it uses no fact and no result of another function, so the output of a module does not depend on other bodies (MOD6, G11).

#### 3.3.1 The domain

An **interval** is a pair `[lo, hi]` of whole numbers with `lo <= hi`, or the empty interval `⊥`. The bounds are clamped to `-2^100` and `2^100`: an arithmetic result below `-2^100` becomes `-2^100`, one above `2^100` becomes `2^100`. A clamped bound is far outside the range of `int`, so every decision below gives the same answer with it (CD-numtext-7). An implementation uses `i128` with saturating operations.

- `FULL` is `[-MAX, MAX]`.
- `LEN` is `[0, 2^31 - 1]`: the length of an array, of `Bytes`, of a `Map` or of a `Set` (TYP5).
- `IDX` is `[0, 2^31 - 2]`: an index that has passed a bounds check, the index in a pair of `entries()` of an array, and the index parameter of the callback of an array method (NUM1). Every valid index is below a length, and a length is at most 2^31 - 1 (TYP5; G10, point 8).
- `hull(A, B)` is `[min(A.lo, B.lo), max(A.hi, B.hi)]`; `hull(⊥, B)` is `B`.
- `A ∩ B` is `[max(A.lo, B.lo), min(A.hi, B.hi)]`, or `⊥` when that is not an interval.

A **state** maps each tracked variable to an interval. The state of an unreachable point is `⊥`. The join of two states is the `hull` of each variable.

#### 3.3.2 Tracked variables

A **tracked variable** of a body is a binding of type `int` that is one of these:

- a parameter without `&`;
- a local `const` or `let`, a `for` counter, the index of `for (const [i, x] of xs.entries())` when `xs` is an array;

and that no lambda inside the body assigns (`=`, `op=`, `++`, `--`) and that is never passed with `&`. Every other value of type `int` (a field, an element, a top-level binding, a call result, a captured `let` inside a lambda) has the interval `FULL` at each read, except for the sources below. Inside a lambda body, a captured `const` of the enclosing body keeps the interval that it had at its declaration (CD-numtext-7).

#### 3.3.3 Sources

The interval of an expression `e` of type `int`, written `I(e)`:

| Expression | Interval |
| --- | --- |
| a literal `n` (with its `-`) | `[n, n]` |
| a tracked variable | its interval in the current state |
| a top-level `const` whose initializer is a literal `n` | `[n, n]` |
| `int.MIN`, `int.MAX` | `[-MAX, -MAX]`, `[MAX, MAX]` |
| `xs.length` of an array, `b.length` of `Bytes`, `m.size` of a `Map` or `Set` | `LEN` |
| the index parameter of a lambda written as the callback of an array method (STD1, rule 5; `prelude-and-std.md`, section 8.2, rule 4) | `IDX` (NUM1) |
| `int(x)` of a fixed-width whole number of type `T` | the range of `T` ∩ `FULL` (NUM1) |
| `c.code` of a `char` | `[0, 1114111]` (NUM1) |
| `Math.abs(a)`, with `[lo, hi] = I(a)` | `[min(abs(lo), abs(hi)), max(abs(lo), abs(hi))]` when `lo >= 0` or `hi <= 0`; otherwise `[0, max(abs(lo), abs(hi))]` |
| `Math.sign(a)`, with `[lo, hi] = I(a)` | `[sign(lo), sign(hi)]`, where `sign` gives `-1`, `0` or `1` |
| `Math.min(a, b)` | `[min(A.lo, B.lo), min(A.hi, B.hi)]`; with more arguments, applied from the left |
| `Math.max(a, b)` | `[max(A.lo, B.lo), max(A.hi, B.hi)]`; with more arguments, applied from the left |
| an operation of the table in 3.3.4 | its result interval |
| any other expression | `FULL` |

A key is not an index: the first part of a pair of `m.entries()` and the key parameter of the callback of `m.forEach` have `FULL`.

#### 3.3.4 Operators

For operands with intervals `A = [a1, a2]` and `B = [b1, b2]`, the **exact result interval** `R` of an operation is:

| Operation | `R` |
| --- | --- |
| `a + b` | `[a1 + b1, a2 + b2]` |
| `a - b` | `[a1 - b2, a2 - b1]` |
| `a * b` | `[min(P), max(P)]` with `P` = `{a1*b1, a1*b2, a2*b1, a2*b2}` |
| `-a` | `[-a2, -a1]` |
| `a.div(b)` | when `a1 >= 0` and `b1 > 0`: `[a1.div(b2), a2.div(b1)]`; otherwise `[-M, M]` with `M = max(abs(a1), abs(a2))` |
| `a % b` | with `K = max(abs(b1), abs(b2)) - 1` and `L = min(K, max(abs(a1), abs(a2)))`: `[0, L]` when `a1 >= 0`; `[-L, 0]` when `a2 <= 0`; `[-L, L]` otherwise. When `K < 0` (the divisor is 0), `[0, 0]` |
| `a ** b` | `FULL` |
| `Math.floor`, `Math.ceil`, `Math.trunc`, `Math.round` | `FULL` |

If an operand is `⊥`, the result is `⊥`.

The **interval of the value** of an operation, used by the operations that read it, is `R ∩ FULL` for an operation that has a range test, and `R` for the others. The operations with a range test are `+`, `-`, `*` and `**` on `int`, also a `+` or a `*` in index position, whose range test traps with `index out of range` (section 3.3.7). In the plain form a value outside the range never reaches a reader.

#### 3.3.5 The flow

The analysis works on the control-flow graph of the body. The nodes are the steps of evaluation in the order of VAL12. `&&`, `||`, `??`, `?:`, `if`, `while`, `for`, `match`, `break`, `continue`, `return`, `trap` and `try` are edges of the graph. The state flows forward along the edges.

1. **Entry.** At the entry of the body, each tracked parameter has `FULL`.
2. **A binding or an assignment** of a tracked variable `v` to `e` sets `v` to `I(e)`. `v += e` sets `v` to the interval of the value of `v + e`; the same for `-=`, `*=`, `%=`, `++` (as `v + 1`) and `--` (as `v - 1`).
3. **An element access** `xs[i]` or `b[i]` (a read, a store or a compound store), where `i` is a tracked variable, sets `i` to `i ∩ IDX` on the edge after the access: the access traps for every other value (ERR4).
4. **A branch on a comparison.** When the condition of a branch is `x op e` or `e op x`, where `x` is a tracked variable and `op` is a comparison, the two edges refine `x` with `E = I(e)`:

   | Condition | True edge | False edge |
   | --- | --- | --- |
   | `x < e` | `x ∩ [-2^100, E.hi - 1]` | `x ∩ [E.lo, 2^100]` |
   | `x <= e` | `x ∩ [-2^100, E.hi]` | `x ∩ [E.lo + 1, 2^100]` |
   | `x > e` | `x ∩ [E.lo + 1, 2^100]` | `x ∩ [-2^100, E.hi]` |
   | `x >= e` | `x ∩ [E.lo, 2^100]` | `x ∩ [-2^100, E.hi - 1]` |
   | `x == e` | `x ∩ E` | no change |
   | `x != e` | no change | `x ∩ E` |

   `e op x` is read as `x op' e` with the mirrored operator. When both sides are tracked variables, both are refined, the left one first. `!c` swaps the edges of `c`. `c1 && c2` and `c1 || c2` are two branches in the graph, so their refinements combine through the flow. A refinement that gives `⊥` makes the edge unreachable. Every other condition refines nothing.
5. **A merge** of edges joins their states.
6. **A `return`, `trap`, or early exit** ends its path: its state reaches no later node.

```canoa
fn fib(n: int): int {
  if (n < 2) { return n }
  return fib(n - 1) + fib(n - 2)   // n is [2, MAX] here: n - 1 and n - 2 are proved in 53 bits
}
```

#### 3.3.6 Loops

Each loop `L` has a head node, a body and an exit. Its **trip bound** `T(L)` is the most iterations that its body can run (CD-numtext-9):

| Loop | `T(L)` |
| --- | --- |
| `for (const x of xs)` over an array, `Bytes`, a `Set`, a `Map`, or `xs.entries()` | 2^31 - 1 (TYP5; the loop sees the content from before the loop, VAL4) |
| `for (const i of a..<b)`, with `.reversed()` or `.step(s)` or neither | `max(0, I(b).hi - I(a).lo)` |
| `for (const i of a..=b)`, with `.reversed()` or `.step(s)` or neither | `max(0, I(b).hi - I(a).lo + 1)` |
| `for (const c of s)` over a string, `while` | unbounded |

**The counter of a range.** `I(a)` and `I(b)` are taken before the loop, where the bounds are evaluated (VAL12). In the body of `a..<b` the counter has `[I(a).lo, I(b).hi - 1]`; in the body of `a..=b` it has `[I(a).lo, I(b).hi]`. In the body of `a..<b`, when `b` is a tracked variable that the body does not assign, `b` is refined to `b ∩ [I(a).lo + 1, 2^100]`; when `a` is a tracked variable that the body does not assign, `a` is refined to `a ∩ [-2^100, I(b).hi - 1]`. In the body of `a..=b` the refinements are `[I(a).lo, ..]` and `[.., I(b).hi]`. The body runs only when the range is not empty, so these refinements hold (CD-numtext-10).

**Accumulators.** A tracked variable `v` is an **accumulator** of `L` when every assignment to `v` inside the body of `L` is `v += e`, `v -= e`, `v++` or `v--`, and none of them is inside a nested loop or a lambda. Its **step** in one pass over the body is `D(v) = [Σ min(0, d.lo), Σ max(0, d.hi)]`, summed over its assignments `s` in the body, where `d` is `I(e)` at `s` for `+=`, `-I(e)` at `s` for `-=`, `[1, 1]` for `++` and `[-1, -1]` for `--`.

**The fixpoint.** Let `E` be the state on the edge that enters the loop, with the refinements of the head (the counter, and the true edge of the condition of a `while` belongs to the body). The analysis computes the state `H` at the head:

1. `H := E`; for each variable, `count(v) := 0`.
2. Analyse the body from `H`, with the true edge of the loop condition for a `while`. Nested loops are analysed to their own fixpoint inside this step. Let `B` be the join of the states at the end of the body and at each `continue` of `L`.
3. For each tracked variable `v`:
   - If `v` is an accumulator of `L` and `T(L)` is bounded: let `A(v) = [E(v).lo + T(L) * D(v).lo, E(v).hi + T(L) * D(v).hi] ∩ FULL`. If `A(v)` lies inside `H(v)`, `v` is stable. Otherwise, if `count(v) < 2`, set `H(v) := hull(H(v), A(v))` and add 1 to `count(v)`; else **widen** `v`.
   - Otherwise: let `N(v) = hull(E(v), B(v))`. If `N(v)` lies inside `H(v)`, `v` is stable. Otherwise, if `count(v) < 2`, set `H(v) := hull(H(v), N(v))` and add 1 to `count(v)`; else **widen** `v`. So a variable that each pass brings back into a range keeps that range: the `h` of `h = (h * 31 + x) % 1000000007` is `[-1000000006, 1000000006]`, and `h * 31` is proved in 53 bits.
   - **Widen** `v`: when `N(v).lo < H(v).lo` (or `A(v).lo < H(v).lo`), set `H(v).lo := -MAX`; when the upper bound grew, set `H(v).hi := MAX`.
4. If every variable is stable, stop. Otherwise go to step 2.

Each variable takes at most two such steps and then moves each bound at most one time to `-MAX` or `MAX`, so the loop ends. The interval of an `int` variable never leaves `FULL`, because every operation that writes it is checked or proved; so the clamp of `A(v)` to `FULL` is correct.

**The exit.** The state after `L` is the join of `H` refined by the false edge of the condition (for a `while`; for a `for`, `H` itself) and the states at each `break` of `L`.

**The marks.** When every loop is at its fixpoint, one last pass over the body computes `I` at each operation from the final states and writes the marks of section 3.4.

```canoa
fn sumBytes(xs: u8[]): int {
  let s = 0
  for (const x of xs) { s += int(x) }   // s is [0, 255 * (2^31 - 1)] at the head: proved in 53 bits
  return s
}
fn bsearch(xs: int[], key: int): int {
  let lo = 0
  let hi = xs.length
  while (lo < hi) {
    const mid = lo + (hi - lo).div(2)   // hi - lo in 32 bits; lo + .. in 53 bits
    if (xs[mid] < key) { lo = mid + 1 } else { hi = mid }   // mid + 1 in 32 bits: mid passed the bounds check
  }
  return lo
}
```

#### 3.3.7 The index rule

An expression is in **index position** when it is the index of an element access `xs[e]` or `b[e]` (a read, a store, a compound store or an `&` argument), or when it is an operand of a `+` or a `*` that is in index position (NUM1). Index position is syntax: it does not depend on the proof. `xs.at(e)` is not an element access. Lowering sets index position before it hoists an index of `op=`, so a hoisted operation keeps it (`../toolchain/ir.md`, `OpMark::in_index`).

When the result of a `+` or a `*` on `int` in index position leaves the range, the program traps with `index out of range`, not with `integer overflow` (NUM1). This holds in the plain form too: there the operation is `Checked`, and its range test calls the index trap (section 6.1).

**The three conditions.** A `+` or a `*` in index position that is not `In32` or `In53` (section 3.4) gets the mark `Index` when the intervals of the analysis show three things (NUM1):

1. the intervals of its two operands have `lo >= 0`;
2. each `+` or `*` above it, up to the element access, has two operands whose intervals have `lo >= 0`, and in each such `*` the operand that does not hold the operation has `lo >= 1`;
3. everything that runs after it and before the bounds check of the access is in the list below.

Then its range test is left out. A result above the range only grows on its way to the access, and the bounds check rejects it, because a length is at most 2^31 - 1. So the program traps with the same line and the same output as with the range test (NUM1). An operation in index position that fails a condition keeps its range test: its mark is `Checked`. For example, the two operations of `i * n + k` meet the first two conditions when `i`, `n` and `k` are not negative. In `(a + b) * c` the `+` meets them only when `c` is at least 1.

**What may run before the bounds check.** The list of condition 3 is closed:

- an expression that is quiet by `../toolchain/ir.md`, section 9.1, with the marks of the analysis;
- an element read of an array or of `Bytes`: its trap line is the same;
- another `+` or `*` in index position.

Each item may hold only parts of this list. These are not in the list: a call, a read of module state with a lazy initializer (VAL8), `await`, `x!`, and `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round` (`conversion out of range`).

**Where the bounds check stands** (VAL12). A read and a compound store check the index first. A plain store checks it after the value. An `&` argument checks it after the other arguments. The access that reads the temporary of a hoisted index checks that index.

On Rust and Swift the `Index` form keeps a test of the 64-bit machine word: on an overflow of 64 bits it traps with `index out of range` (NUM1). On Kotlin a product of 2^31 or more becomes 2^31, which is above every length, so the bounds check rejects it; a sum is a plain `+`, which would need more than 1,000 terms near 2^53 to leave the word. This test and the range test in index position are calls of runtime functions (section 6.1). No emitter relies on a native overflow trap there (the `+` of Swift, `Math.multiplyExact` in Kotlin), because it gives no line of ERR2, or the line `integer overflow` (NUM1). TypeScript uses plain arithmetic: a rounded value above 2^53 still fails the bounds check.

The analysis never removes a bounds check (CD-numtext-12).

**The samples of NUM1.** Each function below proves its arguments not negative before the access:

```canoa
fn f(): int {
  print("f ran")
  return 1
}

fn sum(xs: int[], p: int, q: int): int {
  if (p < 0 || q < 0) { return -1 }
  return xs[p + q]               // p + q has the mark Index
}

fn scaled(xs: int[], a: int, b: int, c: int): int {
  if (a < 0 || b < 0 || c < 0) { return -1 }
  return xs[(a + b) * c]         // c may be 0, so a + b keeps its range test
}

fn put(&ys: int[], p: int, q: int) {
  if (p < 0 || q < 0) { return }
  ys[p * q] = f()                // f() runs before the bounds check, so p * q keeps its range test
}
```

`m` is `int.MAX`, and `h` is 2^30. `h * h` is 2^60: it is above the range, and it fits in the 64-bit machine word. `xs` and `ys` hold three elements. Each call gives the same output in the plain form (every range test) and in the fast form (the marks of the analysis):

| Call | Output | Without the rule |
| --- | --- | --- |
| `sum(xs, m, m)` | the trap `index out of range` | with the line `integer overflow` for the range test, the plain form gave another line than the fast form |
| `scaled(xs, m, m, 0)` | the trap `index out of range` | without condition 2, the fast form read `xs[0]` and did not trap |
| `put(&ys, h, h)` | the trap `index out of range`, and no line of `f` | without condition 3, the fast form printed `f ran` before the trap |

```canoa
fn matmul(a: float[], b: float[], &c: float[], n: int) {
  for (const i of 0..<n) {          // n is [1, MAX] in the body; i is [0, MAX - 1]
    for (const k of 0..<n) {
      const aik = a[i * n + k]      // i * n and .. + k have the mark Index
      for (const j of 0..<n) {
        c[i * n + j] += aik * b[k * n + j]
      }
    }
  }
}
```

Each access of `matmul` meets the three conditions. No operand is negative. Nothing runs between an operation and its bounds check, because the two reads and the compound store check the index first. Lowering hoists the index of the compound store into a temporary, and its operations keep index position.

### 3.4 The marks for the emitters

Each operation on `int` carries one **proof mark** (TGT7, marks: the check bits of NUM1):

| Mark | When | Meaning for the emitters |
| --- | --- | --- |
| `NoCheck` | the operation cannot trap with `integer overflow`: unary `-`, `.div` (when it is not `In32`), `%`, `Math.abs`, `Math.sign`, `Math.min`, `Math.max`, a comparison | no range test |
| `In32` | `+`, `-`, `*`: `R` lies inside the int32 range. `.div`: `I(a)`, `I(b)` and `R` lie inside the int32 range | no range test; the 32-bit form of section 6.1 |
| `In53` | `+`, `-`, `*`: `R` lies inside `FULL` and not inside the int32 range. `%`: `a` is a **wide product**, and `I(a)` does not lie inside the int32 range | no range test; the plain 64-bit form. For `%`, the TypeScript form that needs no `fmod` (section 6.1) |
| `Index` | section 3.3.7 | no range test; the machine-word test on Rust, Swift and Kotlin |
| `Checked` | every other `+`, `-`, `*`, and every `**` | the range test of section 6.1; in index position its trap is `index out of range` |

In unreachable code (the state is `⊥`) every operation gets `Checked`.

A value is a **wide product** when it is the result of a `*` whose mark is not `In32`, or of a `+` or `-` whose mark is not `In32` and that has a wide product as an operand. A local that holds the value keeps this fact; a variable that two paths join does not (CD-numtext-38).

Two more bits are part of the mark (CD-numtext-13):

- `zeroTest` on `.div` and `%`: false when `0` is not in `I(b)`, true otherwise. A false bit removes the test for `division by zero`.
- `nonNegative` on `*` and `%`: for `*`, true when `I(a).lo >= 0` and `I(b).lo >= 0`; for `%`, true when `I(a).lo >= 0`. TypeScript uses it to leave out `+ 0` (a result that cannot be `-0`).

The `In32` form of `.div` needs the bound on `R`: `(-2147483648).div(-1)` is `2147483648`, and `| 0` would turn it into `-2147483648` (CD-numtext-13).

A range loop also carries a **counter mark**: `Counter32` when `I(a)` and `I(b)` both lie inside the int32 range (and `I(s)` too for `.step(s)`), and `Counter64` otherwise. Kotlin declares a `Counter32` counter as an `Int` (TGT5, NUM1). The header converts each bound and the step with `.toInt()`, which is exact. Where the counter is the whole index of an element access, it is passed as it is to the `Int` overload of `cnIndex` (section 6.6). Every other read of the counter is printed as `i.toLong()`. The other targets ignore the mark (CD-numtext-14).

A conversion `T(x)`, `int(x)` or `u64(x)` carries the bit `fitTest`: false when `I(x)` (for an `int` operand) or the range of the operand type (for a fixed-width operand) lies inside the range of `T`; true otherwise.

## 4. `float`

### 4.1 The type and its operators

`float` is IEEE 754 binary64 on every target (NUM2): `number` in TypeScript, `f64` in Rust, `Double` in Swift and Kotlin.

| Operation | Meaning | Same bits on every target |
| --- | --- | --- |
| `a + b`, `a - b`, `a * b`, `a / b` | IEEE 754, round to nearest, ties to even | yes |
| `-a` | the sign flips; `-(0.0)` is `-0.0` | yes |
| `a % b` | the remainder of the truncated division (C `fmod`): exact, the sign of `a`; `x % 0` is NaN | yes |
| `a ** b` | IEEE `pow` with the special cases of ECMAScript | no: G10, point 3, when the result is not exact |
| `==`, `!=`, `<`, `<=`, `>`, `>=` | IEEE comparisons: `NaN == NaN` is `false`; `0.0 == -0.0` is `true` (VAL10) | yes |
| `compare(a, b)` | the total order of VAL10 | yes |
| `+=`, `-=`, `*=`, `/=`, `%=`, `++`, `--` | the operator, then the store | yes |

`1 / 0` is `Infinity`, `-1 / 0` is `-Infinity`, `0 / 0` is NaN; `/` never traps (NUM2).

**NaN.** No operation of 0.1 reads the bits of a `float`, so the sign and the payload of a NaN are not observable; "the same bits" counts every NaN as one value (CD-numtext-15).

**`compare` on floats** (VAL10). `compare(a, b)` returns:

1. `-1` when `a < b`; `1` when `a > b`; `0` when `a == b` (so `-0.0` equals `0.0`);
2. otherwise at least one is NaN: `0` when both are NaN; `1` when `a` is NaN; `-1` when `b` is NaN.

### 4.2 Power

`a ** b` where at least one operand is a `float` converts the other operand to `float` and is the power of the target, with the special cases of ECMAScript on every target (NUM2):

- `x ** NaN` is NaN for every `x`, also `1 ** NaN`;
- `1 ** Infinity`, `1 ** -Infinity`, `(-1) ** Infinity` and `(-1) ** -Infinity` are NaN;
- `x ** 0` and `x ** -0` are 1 for every `x`, also NaN.

Rust and Swift need a runtime function for the cases of the first two lines; TypeScript and Kotlin give them natively (section 6.2).

### 4.3 Conversions and rounding

| Call | Result | Rule |
| --- | --- | --- |
| implicit `int` to `float` | `float` | exact (NUM2) |
| `float(x)` | `float` | `x` of any numeric type; round to nearest, ties to even; exact for `int`, `f32` and the whole-number types up to 32 bits (NUM6) |
| `Math.floor(x)` | `int` | toward minus infinity |
| `Math.ceil(x)` | `int` | toward plus infinity |
| `Math.trunc(x)` | `int` | toward zero |
| `Math.round(x)` | `int` | to the nearest whole number; a half goes toward plus infinity: `Math.round(2.5)` is 3, `Math.round(-2.5)` is -2 (NUM2) |
| `int(x)` of a `float` | error | the error names the four rounding functions (NUM6) |

The four rounding functions trap with `conversion out of range` when the rounded value is NaN, infinite or outside `FULL` (NUM2). ERR2 gives them this kind.

**`Math.round`** is computed on every target as: `f = floor(x)`; the result is `f + 1` when `x - f >= 0.5`, else `f`. TypeScript uses the native `Math.round`, which is this function. No emitter uses a native `round`, and no emitter uses `floor(x + 0.5)` (which gives 1 for `0.49999999999999994`) (NUM2).

### 4.4 The functions of `Math`

The members of `Math` and their signatures are those of `prelude-and-std.md`, section 4.5 (CD-prelude-12). This section gives the class of each member: the result has the same bits on every target, or it is a function of the target (NUM2; G10, point 3). The forms of each target are in section 6.

| Member | Arguments | Result | Class |
| --- | --- | --- | --- |
| `Math.PI`, `Math.E`, `Math.LN2`, `Math.LN10`, `Math.LOG2E`, `Math.LOG10E`, `Math.SQRT2`, `Math.SQRT1_2` | | the `float` constant of ECMAScript, printed as a literal (section 2.4) | same bits |
| `Math.abs(x)`, `Math.sign(x)` | one value of a number type `N` (`AnyNumber`: `int`, `float` and the fixed-width types) | `N` | same bits |
| `Math.min(a, b, ...)`, `Math.max(a, b, ...)` | at least two values of one number type `N`; with `int` and `float` arguments `N` is `float` | `N`; on `float` and `f32`: NaN when an argument is NaN, and `-0.0` below `0.0` (VAL10) | same bits |
| `Math.floor`, `Math.ceil`, `Math.trunc`, `Math.round` | `float` | `int` (section 4.3) | same bits |
| `Math.sqrt(x)` | `float` | `float`, correctly rounded; `Math.sqrt(-0.0)` is `-0.0` | same bits |
| `Math.sin`, `Math.cos`, `Math.tan`, `Math.asin`, `Math.acos`, `Math.atan`, `Math.atan2(y, x)` | `float` | `float` | the target's (G10, point 3) |
| `Math.exp`, `Math.log`, `Math.log2`, `Math.log10`, `Math.cbrt` | `float` | `float` | the target's (G10, point 3) |
| `Math.hypot(a, b)` | exactly two `float` | `float` | the target's (G10, point 3) |

- A parameter of type `float` takes an `int` argument, which converts (NUM2). An `f32` argument there is an error whose fix shows `float(x)`: `Math.floor(float(x))` (NUM3, NUM6).
- On a signed whole-number type, `Math.abs(T.MIN)` is `T.MIN`, because unary `-` wraps (NUM3). On an unsigned type, `Math.abs(x)` is `x` and `Math.sign(x)` is `0` or `1`.
- `Math.sign` of a `float` or an `f32` is `-1` or `1` by the sign, and the argument itself when it is `0.0`, `-0.0` or NaN (ECMAScript).
- `Math.min` and `Math.max` with more than two arguments are evaluated from the left, as nested calls: `Math.min(a, b, c)` is `Math.min(Math.min(a, b), c)`.

The other members of the TypeScript `Math` are absent or renamed; each is a row of SYN14 (`prelude-and-std.md`, section 15.4): `Math.pow` (write `a ** b`), `Math.fround` (write `f32(x)`), `Math.imul` and `Math.clz32` (the fixed-width types), `Math.random` (`std:random` [next], STD1 rule 11), and `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `expm1`, `log1p`. The eight functions `sinh` to `log1p` are [next] (NUM2).

These number members are in the prelude too (NUM6; `prelude-and-std.md`, sections 4.2 to 4.4, CD-prelude-11): `float.NaN`, `float.Infinity`, `float.MAX`, `float.EPSILON`, `x.isNaN()`, `x.isFinite()`, `int.MIN`, `int.MAX`, and `T.MIN` and `T.MAX` of each whole-number type. A constant is printed as a literal of its type (section 2.4). `isNaN` and `isFinite` take a `float` receiver, and so an `int` through the implicit conversion; an `f32` converts first with `float(x)` (NUM6).

```canoa
const r = Math.sqrt(2.0)          // same bits everywhere
const s = Math.sin(1.0)           // the last bit may differ (G10, point 3)
const n = Math.round(-2.5)        // int: -2
const m = Math.min(3, 7)          // int: 3
const low: i8 = -128
const w = Math.abs(low)           // i8: -128, it wraps
const z = Math.sign(-0.0)         // float: -0.0
```

## 5. Fixed-width numbers

### 5.1 The types

The fixed-width numbers are `i8 i16 i32 i64 u8 u16 u32 u64 f32` (NUM3). The **whole-number types** are `i8` to `u64`; `f32` is IEEE 754 binary32.

| Type | Range | TypeScript | kept-with form `K_T(e)` | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- | --- |
| `i8` | -128 to 127 | `number` | `(e) << 24 >> 24` | `i8` | `Int8` | `Byte` |
| `i16` | -32768 to 32767 | `number` | `(e) << 16 >> 16` | `i16` | `Int16` | `Short` |
| `i32` | -2^31 to 2^31 - 1 | `number` | `(e) \| 0` | `i32` | `Int32` | `Int` |
| `u8` | 0 to 255 | `number` | `(e) & 255` | `u8` | `UInt8` | `UByte` |
| `u16` | 0 to 65535 | `number` | `(e) & 65535` | `u16` | `UInt16` | `UShort` |
| `u32` | 0 to 2^32 - 1 | `number` | `(e) >>> 0` | `u32` | `UInt32` | `UInt` |
| `i64` | -2^63 to 2^63 - 1 | `bigint` | `BigInt.asIntN(64, e)` | `i64` | `Int64` | `Long` |
| `u64` | 0 to 2^64 - 1 | `bigint` | `BigInt.asUintN(64, e)` | `u64` | `UInt64` | `ULong` |
| `f32` | binary32 | `number` | `Math.fround(e)` | `f32` | `Float` | `Float` |

`i64` and `u64` are `bigint` in TypeScript. The documentation gives the measured cost: 5 times slower on Node and 65 times on Bun in a hash loop (NUM3).

The **width** `w` of a whole-number type is 8, 16, 32 or 64.

### 5.2 The operators of the whole-number types

| Operation | Meaning |
| --- | --- |
| `a + b`, `a - b`, `a * b`, `-a` | the exact result modulo 2^w, in the range of the type: they wrap (NUM3) |
| `a & b`, `a \| b`, `a ^ b`, `~a` | bit operations on the two's complement form |
| `a << n` | shift left by `n mod w` bits; the bits above the width are dropped |
| `a >> n` | shift right by `n mod w` bits; a signed type copies the sign bit in, an unsigned type shifts in zeros (NUM3) |
| `a.div(b)` | the quotient rounded toward zero; trap `division by zero` when `b` is 0; `MIN.div(-1)` is `MIN` (NUM3) |
| `a % b` | `a - a.div(b) * b` with wrapping: the sign of `a`; trap `division by zero` when `b` is 0; `MIN % -1` is 0 (NUM3) |
| `==`, `!=`, `<`, `<=`, `>`, `>=` | the order of the values (an unsigned type compares unsigned) |
| `+=`, `-=`, `*=`, `%=`, `&=`, `\|=`, `^=`, `<<=`, `>>=`, `++`, `--` | the operator, then the store (SYN3) |

`MIN` is the least value of a signed type. Both operands of a binary operator have the same type; there is no implicit conversion (NUM3). `/`, `**` and `>>>` are not defined on a whole-number type: `/` names `.div`, `**` names a conversion first, and `>>>` names an unsigned type (NUM3, SYN8).

**The shift count** `n` is an `int` or a value of any whole-number type; it needs no conversion. "`n mod w`" keeps the low bits of the two's complement form of `n`: a count of -1 on a 32-bit type shifts by 31, and a count of 33 shifts by 1 (NUM3). `1 << 32` on `u32` is 1.

```canoa
fn fnv1a(data: u8[]): u32 {
  let h: u32 = 0x811c9dc5
  for (const b of data) { h = (h ^ u32(b)) * 0x01000193 }
  return h
}
const sign: i8 = -128
const back = sign >> 7              // -1: the sign is kept
const top: u8 = 0x80
const low = top >> 7                // 1: zeros shift in
```

### 5.3 `f32`

`f32` has the operators of `float`: `+ - * / %`, unary `-`, the comparisons, `compare`, `+=`, `-=`, `*=`, `/=`, `%=`, `++`, `--` (NUM3, issue 19). Each result is rounded to binary32. It has no bit operators, no `.div` and no `**`.

Binary64 has more than twice the precision of binary32 plus two bits, so a `+ - * /` of two binary32 values computed in binary64 and then rounded to binary32 gives the binary32 result. `%` is exact. So the TypeScript form `Math.fround(a + b)` gives the bits of the native `f32` operation of the other targets.

The text of an `f32` is the text of the same value as a `float` (NUM5): `f32(0.1)` prints `0.10000000149011612`.

```canoa
const x: f32 = 0.1
const y = x * 3                     // f32: the literal takes f32

export fn main() {
  print(float(y) > 0.3)             // true
}
```

### 5.4 Conversions

A conversion is a call (NUM6). The table gives every legal pair; every other pair is an error.

| Call | Operand | Result |
| --- | --- | --- |
| `int(x)` | a whole-number type | the value; trap `conversion out of range` when it is outside `FULL` (only `i64` and `u64` can be) |
| `int(x)` | `int` | the value itself (`prelude-and-std.md`, section 4.1) |
| `int(x)` | `float`, `f32` | error that names `Math.floor`, `Math.ceil`, `Math.trunc`, `Math.round` |
| `float(x)` | any numeric type | the nearest binary64 value, ties to even |
| `T(x)`, `T` a whole-number type | `int` or a whole-number type | the value; trap `conversion out of range` when it does not fit `T` |
| `T.wrap(x)`, `T` a whole-number type | `int` or a whole-number type | the value modulo 2^w, in the range of `T`: the low bits |
| `T(x)`, `T.wrap(x)` | `float`, `f32` | error that shows `i32(Math.trunc(x))` |
| `f32(x)` | `float` | the nearest binary32 value, ties to even |
| `f32(x)` | `int` or a whole-number type | `f32(float(x))`: two roundings for `i64` and `u64`, one for the others (NUM6) |
| `f32(x)` | `f32` | the value itself (`prelude-and-std.md`, section 4.1) |
| `string(x)` | any `Display` type | the text of STR7 (section 13) |
| `c.code` | `char` | the scalar value as an `int` |
| `char(n)` | `int` | the scalar; trap `invalid char` when `n` is not a scalar (NUM6) |

Text to a number is `int.parse` and `float.parse` only (NUM5, section 7.4).

```canoa
const n: int = 300
const a = u8.wrap(n)                // 44
const b = u8(n)                     // trap: conversion out of range
const c = i32(Math.trunc(2.9))      // 2
const d = int(c) + 1                // int
```

## 6. The operator mapping tables

These tables are normative for the emitters (NUM, the NUM table). The checked forms come from the edge suite of the number lab (five runtimes), and the proved forms from its kernels, except the product proved in 53 bits, which comes from one direct run on Node and Bun. Six groups of rows are new in this chapter and were not run by the lab: the Swift and Kotlin index tests of 6.6 (ERR2, ERR4), the `Index` functions of Rust, Swift and Kotlin (NUM1), the `Checked` forms of `+` and `*` in index position (3.3.7; NUM1), the Swift `toFixed` of 7.3 (CD-numtext-19), the rows of `Math.sign`, and the rows of `Math` on the fixed-width types and on `f32` (6.3, 6.4). A case of the conformance suite covers each row of these groups and lands with the row (NUM, the NUM table; TEST1).

**Printing rules for every row.**

1. A form is printed as written, with the operands in place. The printer adds parentheses around an operand that is not a name, a literal, a call, a member access or a parenthesized expression, and around a whole form whose context binds tighter than the form. On Rust a pair of parentheses, written in a form or added by this rule, stands only where the expression inside it is an operand of an operator, the receiver of a method call or of a field access, or the operand of a cast: `(xs.len() as i64) < n`, `(a as f64).sqrt()`, and `(-7i64).abs()` for a negative literal (section 2.4). In every other place the printer drops them: an argument, a `let` initializer, an assigned value, a `return` value, a closure body, a condition, a `match` subject and an index, where rustc reports `unused_parens` and `-D warnings` (TEST3) makes it an error, and an element or a field of a literal, which follows the same rule so that each place has one form (`../targets/rust.md`, section 7.2, CD-rust-23).
2. A TypeScript form that names `cn_t`, `cn_p` or `cn_b` uses temporaries of the function (section 1.1). A TypeScript form that reads an operand twice needs simple operands; otherwise it stores the operands in temporaries first, left to right (section 1.1).
3. On Rust, Swift and Kotlin an operand that is not simple and whose native order of evaluation differs from VAL12 is moved into a temporary by `legalize` (VAL12, point 6). The tables assume operands in the order of VAL12.
4. The checks of TypeScript are printed inline, never through a shared helper (NUM1, TGT2). The calls of the runtime in the columns of Rust, Swift and Kotlin are small functions that the runtime marks for inlining (`#[inline(always)]` in Rust, `@inline(__always)` in Swift); Kotlin relies on the JIT.
5. A compound assignment `v op= e` is printed as `v = <the form of v op e>`, with `v` read one time where `v` is not simple. `v++` and `v--` are `v += 1` and `v -= 1`. Exception: `+=`, `-=`, `++` and `--` on an `int` with the mark `In53` keep the native compound form (`v += e`, `v++` in TypeScript and Kotlin; `v = v.wrapping_add(e)` in Rust; `v = v &+ e` in Swift). `*=` has no such exception, because the TypeScript product needs `+ 0` (section 6.1).
6. A form of Rust, Swift or Kotlin that reads an operand two times needs a simple operand, as in TypeScript; `legalize` stores an operand that is not simple in a temporary first.
7. A prelude constant (`int.MAX`, `i32.MIN`, `float.EPSILON`, `Math.PI`) is printed as a literal of its type by section 2.4.
8. **Conversions between equal native types.** A native conversion whose operand already has the native type that the conversion gives is the identity: an `as` of Rust, an initializer `T(x)` or `T(truncatingIfNeeded: x)` of Swift, a call `x.toT()` of Kotlin (`toLong()`, `toDouble()` and the others), and `Number(x)` or `BigInt(x)` of TypeScript. Where a form of this chapter applies such a conversion to such an operand, the printer writes the operand alone. The native type of an operand is the native type of its Canoa type (the NUM table; sections 3.1, 4.1, 5.1 and 8.2). So the test compares native types, not Canoa types: `int` and `i64` are both `i64` on Rust and both `Long` on Kotlin. A read of a Kotlin `Counter32` counter is printed `i.toLong()` (section 3.4), so it is a `Long` too. Examples: `i64(x)` and `i64.wrap(x)` with `x: int` print `x` on Rust and Kotlin (6.5); `i64(i)` with a Kotlin `Counter32` counter `i` prints `i.toLong()`; the Rust count form of a `u32` count `n` is `n` (6.3); the holes of 11.1 write `cn_rt::write_int(out, e)` for an `int` and `cnAppendFloat(cn_o, e)` for a `float`. The TypeScript rows already choose `x`, `BigInt(x)` or `Number(x)` by native type. The rule drops only these native conversions. It never drops a call of the runtime (a check such as `cnToT`, `cnFit`, `cn_rt::fit`, `cnIntFromI64` or `cn_rt::int_from_i64`), a kept-with form `K_T` or `Math.fround`. kotlinc 2.4.10 reports a conversion to the same type as a "redundant call of conversion method", and `-Werror` makes that an error (TEST3). rustc 1.100.1 and swiftc 6.4.2 accept it; one rule keeps the four printers alike (ruling R5-021).

### 6.1 `int`

`MAX` stands for `9007199254740991`.

| Canoa | Mark | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| `a + b` | `Checked` | `(cn_t = a + b, cn_t !== (cn_t \| 0) && (cn_t > MAX \|\| cn_t < -MAX) && cn_overflowTrap(), cn_t)` | `cn_rt::int_add(a, b)` | `cnIntAdd(a, b)` | `cnIntAdd(a, b)` |
| `a + b` | `Checked`, in index position | `(cn_t = a + b, cn_t !== (cn_t \| 0) && (cn_t > MAX \|\| cn_t < -MAX) && cn_indexTrap(), cn_t)` | `cn_rt::idx_checked_add(a, b)` | `cnIdxCheckedAdd(a, b)` | `cnIdxCheckedAdd(a, b)` |
| `a + b` | `In32` | `((a + b) \| 0)` | `a.wrapping_add(b)` | `(a &+ b)` | `(a + b)` |
| `a + b` | `In53` | `(a + b)` | `a.wrapping_add(b)` | `(a &+ b)` | `(a + b)` |
| `a + b` | `Index` | `(a + b)` | `cn_rt::idx_add(a, b)` | `cnIdxAdd(a, b)` | `(a + b)` |
| `a - b` | `Checked` | `(cn_t = a - b, cn_t !== (cn_t \| 0) && (cn_t > MAX \|\| cn_t < -MAX) && cn_overflowTrap(), cn_t)` | `cn_rt::int_sub(a, b)` | `cnIntSub(a, b)` | `cnIntSub(a, b)` |
| `a - b` | `In32` | `((a - b) \| 0)` | `a.wrapping_sub(b)` | `(a &- b)` | `(a - b)` |
| `a - b` | `In53` | `(a - b)` | `a.wrapping_sub(b)` | `(a &- b)` | `(a - b)` |
| `a * b` | `Checked` | `(cn_t = Math.imul(a, b), cn_t !== (cn_p = a * b) && ((cn_p > MAX \|\| cn_p < -MAX) && cn_overflowTrap(), cn_t = cn_p), cn_t)` | `cn_rt::int_mul(a, b)` | `cnIntMul(a, b)` | `cnIntMul(a, b)` |
| `a * n`, `n * a` with a literal `n > 0` | `Checked` | `(cn_t = a * n, cn_t !== (cn_t \| 0) && (cn_t > MAX \|\| cn_t < -MAX) && cn_overflowTrap(), cn_t)`; in index position with `cn_indexTrap()` | the row of `a * b` | the row of `a * b` | the row of `a * b` |
| `a * b` | `Checked`, in index position | `(cn_t = Math.imul(a, b), cn_t !== (cn_p = a * b) && ((cn_p > MAX \|\| cn_p < -MAX) && cn_indexTrap(), cn_t = cn_p), cn_t)` | `cn_rt::idx_checked_mul(a, b)` | `cnIdxCheckedMul(a, b)` | `cnIdxCheckedMul(a, b)` |
| `a * b` | `In32` | `Math.imul(a, b)` | `a.wrapping_mul(b)` | `(a &* b)` | `(a * b)` |
| `a * b` | `In53` | `(a * b + 0)`; `(a * b)` when `nonNegative` | `a.wrapping_mul(b)` | `(a &* b)` | `(a * b)` |
| `a * b` | `Index` | `(a * b)` | `cn_rt::idx_mul(a, b)` | `cnIdxMul(a, b)` | `cnIdxMul(a, b)` |
| `-a` | `NoCheck` | `(0 - a)` | `(-a)` | `(-a)` | `(-a)` |
| `a / b` | | `(a / b)` | `(a as f64 / b as f64)` | `(Double(a) / Double(b))` | `(a.toDouble() / b.toDouble())` |
| `a.div(b)` | `zeroTest` | `(b === 0 && cn_divTrap(), Math.trunc(a / b) + 0)`; when `In32`: `(b === 0 && cn_divTrap(), (a / b) \| 0)` | `cn_rt::int_div(a, b)` | `cnIntDiv(a, b)` | `cnIntDiv(a, b)` |
| `a.div(b)` | no `zeroTest` | `(Math.trunc(a / b) + 0)`; when `In32`: `((a / b) \| 0)` | `(a / b)` | `(a / b)` | `(a / b)` |
| `a % b` | `zeroTest` | `(b === 0 && cn_divTrap(), a % b + 0)`; when `nonNegative`: `(b === 0 && cn_divTrap(), a % b)` | `cn_rt::int_rem(a, b)` | `cnIntRem(a, b)` | `cnIntRem(a, b)` |
| `a % b` | no `zeroTest` | `(a % b + 0)`; when `nonNegative`: `(a % b)` | `(a % b)` | `(a % b)` | `(a % b)` |
| `a % b` | `In53` | `(a === (a \| 0) ? a % b + 0 : a - Math.trunc(a / b) * b)`, with `a % b` when `nonNegative`; with `zeroTest`, `b === 0 && cn_divTrap(), ` comes first in the parentheses | the rows above | the rows above | the rows above |
| `a ** b` | `Checked` | `cn_intPow(a, b)` | `cn_rt::int_pow(a, b)` | `cnIntPow(a, b)` | `cnIntPow(a, b)` |
| `a == b`, `a != b` | | `(a === b)`, `(a !== b)` | `(a == b)`, `(a != b)` | `(a == b)`, `(a != b)` | `(a == b)`, `(a != b)` |
| `a < b`, `<=`, `>`, `>=` | | the operator | the operator | the operator | the operator |
| `Math.abs(a)` | `NoCheck` | `Math.abs(a)` | `a.abs()` | `Swift.abs(a)` | `Math.abs(a)` |
| `Math.sign(a)` | `NoCheck` | `Math.sign(a)` | `a.signum()` | `a.signum()` | `java.lang.Long.signum(a).toLong()` |
| `Math.min(a, b)` | `NoCheck` | `Math.min(a, b)` | `a.min(b)` | `Swift.min(a, b)` | `minOf(a, b)` |
| `Math.max(a, b)` | `NoCheck` | `Math.max(a, b)` | `a.max(b)` | `Swift.max(a, b)` | `maxOf(a, b)` |
| `int` to `float` | | `a` | `(a as f64)` | `Double(a)` | `a.toDouble()` |
| `Math.floor(x)` | | `(cn_t = Math.floor(x), cn_t >= -MAX && cn_t <= MAX \|\| cn_convTrap(), cn_t + 0)` | `cn_rt::int_from_float(x.floor())` | `cnIntFromFloat(x.rounded(.down))` | `cnIntFromFloat(Math.floor(x))` |
| `Math.ceil(x)` | | the same with `Math.ceil(x)` | `cn_rt::int_from_float(x.ceil())` | `cnIntFromFloat(x.rounded(.up))` | `cnIntFromFloat(Math.ceil(x))` |
| `Math.trunc(x)` | | the same with `Math.trunc(x)` | `cn_rt::int_from_float(x.trunc())` | `cnIntFromFloat(x.rounded(.towardZero))` | `cnIntFromFloat(x)` (the conversion to `Long` rounds toward zero) |
| `Math.round(x)` | | the same with `Math.round(x)` | `cn_rt::int_from_float(cn_rt::round_half_up(x))` | `cnIntFromFloat(cnRoundHalfUp(x))` | `cnIntFromFloat(cnRoundHalfUp(x))` |

`Math.min` and `Math.max` with more than two arguments nest from the left: `Math.min(a, b, c)` is printed as the form of `Math.min(Math.min(a, b), c)`.

Notes on the rows:

- **Why `+` needs one test on Rust, Swift and Kotlin.** Two values in the range add to less than 2^54, so the 64-bit `+` never wraps and one range test is exact. A product can wrap 64 bits and land in the range (`2^53 * 2^12` is 0 after wrapping), so `int_mul` tests the 64-bit overflow first (`checked_mul`, `multipliedReportingOverflow`, `Math.multiplyHigh`) and then the range.
- **The index functions** (section 3.3.7; NUM1). `idx_checked_add` and `idx_checked_mul` (Swift and Kotlin `cnIdxCheckedAdd`, `cnIdxCheckedMul`) are `int_add` and `int_mul` with the trap `index out of range` in place of `integer overflow`. `idx_add` and `idx_mul` (Swift `cnIdxAdd`, `cnIdxMul`) test only the 64-bit word, and trap with `index out of range` when it overflows. `cnIdxMul` of Kotlin never traps: it returns 2^31 for each product of 2^31 or more. None of them relies on a native overflow trap.
- **Why the TypeScript test is exact.** An exact result outside the range rounds to a `number` outside the range, because rounding is monotone and 2^53 is a `number`. The test `cn_t !== (cn_t | 0)` is true for every value outside the int32 range, so the two comparisons run only for large values.
- **`-0` in TypeScript.** `0 - a` is never `-0`. `Math.imul` never gives `-0`. In the `Checked` product, `cn_p` is used only when it is not an int32, so it is not zero. A product with a positive literal is `-0` only when the other factor is `-0`, and no `int` is. `a * b + 0`, `a % b + 0`, `Math.trunc(..) + 0` and `cn_t + 0` turn `-0` into `0`. A form marked `nonNegative` cannot give `-0`.
- **Why a wide product has its own form of `%` in TypeScript.** V8 and JavaScriptCore compute `a % b` with a call of `fmod` when `a` is not an int32: 5 ns on Node and 20 ns on Bun, against 2 ns for the quotient, the product and the difference. The form is exact: `Math.trunc(a / b)` is the exact quotient `q` (see the note on `Math.trunc(a / b)` below), `q * b` is not larger than `a` in magnitude, and so the product and the difference are whole numbers below 2^53. It never gives `-0`, because `x - x` is `0`. The test keeps the int32 operation of the engine for a small dividend; a dividend that is no product is small in most programs and keeps `a % b` (CD-numtext-38).
- **`int_div`, `int_rem`** test `b == 0` and trap with `division by zero`, then divide natively. `MIN.div(-1)` cannot occur for `int`.
- **`Math.trunc(a / b)` and `(a / b) | 0` are exact** for two `int` operands: when the quotient is not whole, its distance to the next whole number is at least `1 / abs(b)`, and the rounding error of `a / b` is below that, because `abs(a) < 2^53`.
- **`int_from_float`, `cnIntFromFloat`** trap with `conversion out of range` unless `-MAX <= x <= MAX` (false for NaN), then convert (`x as i64`, `Int(x)`, `x.toLong()`). The argument is already whole, except in the Kotlin row of `Math.trunc`, where the conversion truncates. There the test on the value before the truncation gives the same answer, because a `float` with a fraction is below 2^52 in magnitude.
- **`int_pow`** (all four targets): trap `negative exponent` when `b < 0`; then `r = 1`, `base = a`, `e = b`; while `e > 0`: when `e` is odd, `r` becomes the checked product `r * base`; `e` becomes `e.div(2)`; when `e > 0`, `base` becomes the checked product `base * base`. The checked product is the `Checked` form of `*`. This order squares `base` only when a higher bit of `e` needs it, so the function traps exactly when the result leaves the range.

### 6.2 `float`

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `a + b`, `a - b`, `a * b`, `a / b` | the operator | the operator | the operator | the operator |
| `a % b` | `(a % b)` | `(a % b)` | `a.truncatingRemainder(dividingBy: b)` | `(a % b)` |
| `-a` | `(-a)` | `(-a)` | `(-a)` | `(-a)` |
| `a ** b` | `(a ** b)` | `cn_rt::float_pow(a, b)` | `cnFloatPow(a, b)` | `Math.pow(a, b)` |
| `a == b`, `a != b` | `(a === b)`, `(a !== b)` | `(a == b)`, `(a != b)` | `(a == b)`, `(a != b)` | `(a == b)`, `(a != b)` on two values of the static type `Double` |
| `a < b`, `<=`, `>`, `>=` | the operator | the operator | the operator | the operator |
| `compare(a, b)` | `cn_floatCompare(a, b)` | `cn_rt::float_compare(a, b)` | `cnFloatCompare(a, b)` | `cnFloatCompare(a, b)` |
| `Math.sqrt(x)` | `Math.sqrt(x)` | `x.sqrt()` | `x.squareRoot()` | `Math.sqrt(x)` |
| `Math.abs(x)` | `Math.abs(x)` | `x.abs()` | `Swift.abs(x)` | `Math.abs(x)` |
| `Math.sign(x)` | `Math.sign(x)` | `cn_rt::float_sign(x)` | `cnFloatSign(x)` | `Math.signum(x)` |
| `Math.min(a, b)` | `Math.min(a, b)` | `cn_rt::float_min(a, b)` | `cnFloatMin(a, b)` | `Math.min(a, b)` |
| `Math.max(a, b)` | `Math.max(a, b)` | `cn_rt::float_max(a, b)` | `cnFloatMax(a, b)` | `Math.max(a, b)` |
| `Math.sin(x)` (and `cos`, `tan`, `asin`, `acos`, `atan`, `exp`, `cbrt`) | `Math.sin(x)` | `x.sin()` | `cnSin(x)` (and `cnCos`, `cnTan`, `cnAsin`, `cnAcos`, `cnAtan`, `cnExp`, `cnCbrt`) | `Math.sin(x)` |
| `Math.log(x)` | `Math.log(x)` | `x.ln()` | `cnLog(x)` | `Math.log(x)` |
| `Math.log2(x)`, `Math.log10(x)` | `Math.log2(x)`, `Math.log10(x)` | `x.log2()`, `x.log10()` | `cnLog2(x)`, `cnLog10(x)` | `kotlin.math.log2(x)`, `Math.log10(x)` |
| `Math.atan2(y, x)` | `Math.atan2(y, x)` | `y.atan2(x)` | `cnAtan2(y, x)` | `Math.atan2(y, x)` |
| `Math.hypot(a, b)` | `Math.hypot(a, b)` | `a.hypot(b)` | `cnHypot(a, b)` | `Math.hypot(a, b)` |
| `Math.PI` and the other constants, `float.MAX`, `float.EPSILON` | the value as a `float` literal (section 2.4) | the same | the same | the same |
| `float.NaN` | `NaN` | `f64::NAN` | `Double.nan` | `Double.NaN` |
| `float.Infinity` | `Infinity` | `f64::INFINITY` | `Double.infinity` | `Double.POSITIVE_INFINITY` |
| `x.isNaN()` | `Number.isNaN(x)` | `x.is_nan()` | `x.isNaN` | `x.isNaN()` |
| `x.isFinite()` | `Number.isFinite(x)` | `x.is_finite()` | `x.isFinite` | `x.isFinite()` |

Notes on the rows:

- The Swift runtime functions `cnSin` to `cnHypot` are `@inline(__always)` and call the function of the C library of the platform (`Darwin`, `Glibc`, `Musl` or `Android`, `../targets/swift.md`, section 2.4) with the module name, for example `Glibc.sin(x)`; they do not use Foundation. `Swift.abs`, `Swift.min` and `Swift.max` are qualified, because a member or a user function with the same base name hides the unqualified name, and no printed form of a module file imports the C library (`../targets/swift.md`, section 8.2, CD-swift-22).
- Kotlin `Math.pow` already gives NaN for `1 ** Infinity` and `x ** NaN` (the JVM rules), so it needs no runtime function. `float_pow` and `cnFloatPow` return NaN when `b` is NaN, or when `b` is infinite and `abs(a) == 1`, and call the native `pow` otherwise. On Swift the native `pow` is the C function. `cnFloatPow` calls it through the private wrapper `cnCPow(_ a: Double, _ b: Double) -> Double`, which names the module (`Glibc.pow(a, b)`; `../targets/swift.md`, section 2.4). So a user function `pow` does not hide it. Measured with swiftc 6.4.2: an unqualified `pow` in the runtime called a user `pow`.
- `float_min` and `cnFloatMin`: NaN when an argument is NaN; when `a == b`, the argument that is `-0.0` if there is one; otherwise the smaller. `float_max` is the mirror. Rust `f64::min` and Swift `min` return the other argument for a NaN, so they are not used.
- `float_sign` and `cnFloatSign`: `1.0` when `x > 0`, `-1.0` when `x < 0`, and `x` itself otherwise (`0.0`, `-0.0`, NaN). Rust `f64::signum` gives `1.0` for `0.0`, so it is not used. Kotlin `Math.signum` already has this rule.
- Swift warns about a comparison with a name `nan`, also when the name is a variable or a field of the user ("comparison with '.nan' using '==' is always false"). An operand of a comparison whose text ends with the name `nan` is printed with a prefix `+`, which gives the operand itself: `(x == +Double.nan)`, `(+nan == x)`, `cn_e == +nan`. The same rule holds for `f32`.
- Swift has no `%` on `Double` (NUM2).
- A Kotlin `==` on a `Double` that is boxed (in generic code, in a `data class`, in `equals`) is not IEEE; VAL10 forbids those forms, and the generated code compares the unboxed values.

### 6.3 The whole-number types

`T` is the operand type and `w` its width. `K_T` is the kept-with form of section 5.1. Kotlin names the **narrow** types `Byte`, `Short`, `UByte`, `UShort` and the **wide** types `Int`, `Long`, `UInt`, `ULong`; `toT` is the Kotlin conversion to `T` (`toByte`, `toShort`, `toUByte`, `toUShort`, `toInt`, `toLong`, `toUInt`, `toULong`).

**The shift count.** `C` is the count form:

| Count `n` | TypeScript, `T` of 32 bits or less | TypeScript, `T` of 64 bits | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| an `int` or a type held in a `number` | `(n & (w - 1))` with the value of `w - 1` printed: `(n & 7)` | `BigInt(n & 63)` | `(n as u32)` | `n` | `n.toInt()`, or `n` for an `Int` |
| `i64` or `u64` (a `bigint`) | `Number(n & BigInt(w - 1))` printed with the value: `Number(n & 7n)` | `(n & 63n)` | `(n as u32)` | `n` | `n.toInt()` |

`n as u32` and `n.toInt()` keep the low 32 bits, and the shift then keeps the low `log2(w)` bits of those; so all targets take the count modulo `w`.

| Canoa | TypeScript, 32 bits or less | TypeScript, `i64` and `u64` | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| `a + b` | `K_T(a + b)` | `K_T(a + b)` | `a.wrapping_add(b)` | `(a &+ b)` | wide: `(a + b)`; narrow: `(a + b).toT()` |
| `a - b` | `K_T(a - b)` | `K_T(a - b)` | `a.wrapping_sub(b)` | `(a &- b)` | wide: `(a - b)`; narrow: `(a - b).toT()` |
| `a * b` | `K_T(Math.imul(a, b))` | `K_T(a * b)` | `a.wrapping_mul(b)` | `(a &* b)` | wide: `(a * b)`; narrow: `(a * b).toT()` |
| `-a` | `K_T(-a)` | `K_T(-a)` | `a.wrapping_neg()` | `(0 &- a)` | `Int`, `Long`: `(-a)`; `UInt`: `(0u - a)`; `ULong`: `(0uL - a)`; `Byte`, `Short`: `(-a).toT()`; `UByte`, `UShort`: `(0u - a).toT()` |
| `~a` | `K_T(~a)` | `K_T(~a)` | `(!a)` | `(~a)` | `Byte`, `Short`: `a.toInt().inv().toT()`; the others: `a.inv()` |
| `a & b`, `a \| b`, `a ^ b` | `K_T(a & b)`, `K_T(a \| b)`, `K_T(a ^ b)` | `(a & b)`, `(a \| b)`, `(a ^ b)`: two values in the range of `i64` or `u64` give a value in the range | `(a & b)`, `(a \| b)`, `(a ^ b)` | `(a & b)`, `(a \| b)`, `(a ^ b)` | `Byte`, `Short`: `(a.toInt() and b.toInt()).toT()` (and `or`, `xor`); the others: `(a and b)`, `(a or b)`, `(a xor b)` |
| `a << n` | `K_T(a << C)` | `K_T(a << C)` | `a.wrapping_shl(C)` | `(a &<< C)` | wide: `(a shl C)`; narrow: `(a.toInt() shl (C and (w - 1))).toT()` |
| `a >> n` | signed: `(a >> C)`; unsigned: `(a >>> C)` | `(a >> C)` | `a.wrapping_shr(C)` | `(a &>> C)` | wide: `(a shr C)`; `Byte`, `Short`: `(a.toInt() shr (C and (w - 1))).toT()`; `UByte`, `UShort`: `(a.toInt() ushr (C and (w - 1))).toT()` |
| `a.div(b)` | `(b === 0 && cn_divTrap(), Q)` | `(b === 0n && cn_divTrap(), Q)` | `cn_rt::wrap_div(a, b)` | `cnWrapDiv(a, b)` | `cnDiv(a, b)` |
| `a % b` | `(b === 0 && cn_divTrap(), M)` | `(b === 0n && cn_divTrap(), (a % b))` | `cn_rt::wrap_rem(a, b)` | `cnWrapRem(a, b)` | `cnRem(a, b)` |
| `==`, `!=` | `===`, `!==` | `===`, `!==` | `==`, `!=` | `==`, `!=` | `==`, `!=` |
| `<`, `<=`, `>`, `>=` | the operator | the operator | the operator | the operator | the operator |

`Q` and `M`, the quotient and the remainder of TypeScript:

| Type | `Q` | `M` |
| --- | --- | --- |
| `i8`, `i16` | `K_T((a / b) \| 0)` | `((a % b) \| 0)` |
| `i32` | `((a / b) \| 0)` | `((a % b) \| 0)` |
| `u8`, `u16`, `u32` | `((a / b) >>> 0)` | `(a % b)` |
| `i64` | `BigInt.asIntN(64, a / b)` | (in the table above) |
| `u64` | `(a / b)` | (in the table above) |

When `b` is a literal other than 0, the zero test is left out (CD-numtext-13): TypeScript prints `Q` or `M` alone; Rust prints `a.wrapping_div(b)` and `a.wrapping_rem(b)`; Swift prints `a.dividedReportingOverflow(by: b).partialValue` and `a.remainderReportingOverflow(dividingBy: b).partialValue`; Kotlin prints `(a / b)` and `(a % b)` for a wide type and `(a / b).toT()` and `(a % b).toT()` for a narrow type.

**`Math` on the whole-number types** (section 4.4). `T.MIN` and `T.MAX` are literals (section 2.4).

| Canoa | TypeScript, 32 bits or less | TypeScript, `i64` and `u64` | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| `Math.abs(a)`, signed `T` | `K_T(Math.abs(a))` | `(a < 0n ? K_T(-a) : a)` | `a.wrapping_abs()` | `cnWrapAbs(a)` | `Int`, `Long`: `Math.abs(a)`; `Byte`, `Short`: `Math.abs(a.toInt()).toT()` |
| `Math.abs(a)`, unsigned `T` | `a` | `a` | `a` | `a` | `a` |
| `Math.sign(a)`, signed `T` | `Math.sign(a)` | `(a > 0n ? 1n : a < 0n ? -1n : 0n)` | `a.signum()` | `a.signum()` | `Int`: `Integer.signum(a)`; `Long`: `java.lang.Long.signum(a).toLong()`; `Byte`, `Short`: `Integer.signum(a.toInt()).toT()` |
| `Math.sign(a)`, unsigned `T` | `Math.sign(a)` | `(a > 0n ? 1n : 0n)` | `a.min(1)` | `Swift.min(a, 1)` | `minOf(a, 1.toT())` |
| `Math.min(a, b)` | `Math.min(a, b)` | `(a < b ? a : b)` | `a.min(b)` | `Swift.min(a, b)` | `minOf(a, b)` |
| `Math.max(a, b)` | `Math.max(a, b)` | `(a > b ? a : b)` | `a.max(b)` | `Swift.max(a, b)` | `maxOf(a, b)` |

`cnWrapAbs` returns `0 &- a` when `a < 0`, else `a`. `Math.abs` of the most negative value wraps to itself on every row: `K_T` brings `128` back to `-128`, and the JVM `Math.abs` of `Int.MIN_VALUE` is `Int.MIN_VALUE`. A value of a whole-number type is never `-0` in TypeScript, because every `K_T` form gives `+0`.

Notes on the rows:

- `MIN.div(-1)`: in TypeScript, `-2147483648 / -1` is `2147483648`, and `| 0` gives `-2147483648`; `-128 / -1` is `128`, and `K_i8` gives `-128`; `BigInt.asIntN(64, ..)` wraps the `bigint` quotient. The JVM wraps `Int.MIN_VALUE / -1` and `Long.MIN_VALUE / -1` itself; a narrow Kotlin type divides as an `Int` and `toT()` wraps. Rust `wrapping_div` and Swift `dividedReportingOverflow` give `MIN`. The plain Rust and Swift operators stop the program there, so they are never used.
- `MIN % -1` is 0: `| 0` turns the `-0` of TypeScript into 0; the other forms give 0.
- `wrap_div`, `wrap_rem`, `cnWrapDiv`, `cnWrapRem`, `cnDiv`, `cnRem` test `b == 0` and trap with `division by zero`, then use the wrapping division of the target.
- `K_T(a + b)` is exact for the types held in a `number`: the operands are below 2^32, so the `number` sum is exact before `K_T`. `Math.imul` gives the product modulo 2^32, and `K_T` then keeps the low `w` bits.
- `>>` on `i8` and `i16` in TypeScript needs no `K_T`: the value is held sign-extended, so `a >> C` stays in the range.

### 6.4 `f32`

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `a + b`, `a - b`, `a * b`, `a / b` | `Math.fround(a + b)` (and `-`, `*`, `/`) | the operator | the operator | the operator |
| `a % b` | `Math.fround(a % b)` | `(a % b)` | `a.truncatingRemainder(dividingBy: b)` | `(a % b)` |
| `-a` | `(-a)` | `(-a)` | `(-a)` | `(-a)` |
| `==`, `!=`, `<`, `<=`, `>`, `>=` | as for `float` | the operator | the operator | the operator |
| `compare(a, b)` | `cn_floatCompare(a, b)` | `cn_rt::float_compare(a as f64, b as f64)` | `cnFloatCompare(Double(a), Double(b))` | `cnFloatCompare(a.toDouble(), b.toDouble())` |
| `Math.abs(x)` | `Math.abs(x)` | `x.abs()` | `Swift.abs(x)` | `Math.abs(x)` |
| `Math.sign(x)` | `Math.sign(x)` | `(cn_rt::float_sign(x as f64) as f32)` | `Float(cnFloatSign(Double(x)))` | `Math.signum(x)` |
| `Math.min(a, b)` | `Math.min(a, b)` | `(cn_rt::float_min(a as f64, b as f64) as f32)` | `Float(cnFloatMin(Double(a), Double(b)))` | `Math.min(a, b)` |
| `Math.max(a, b)` | `Math.max(a, b)` | `(cn_rt::float_max(a as f64, b as f64) as f32)` | `Float(cnFloatMax(Double(a), Double(b)))` | `Math.max(a, b)` |

The conversions to binary64 and back are exact, so these rows give the binary32 result. The TypeScript `Math` functions return a value of the operands, which is already a binary32 value.

### 6.5 Conversions

`LO` and `HI` are the least and the greatest value of the result type `T`, printed as `number` literals, or as `bigint` literals (with `n`) where the operand is a `bigint`. A row with `fitTest` is printed when the bit of section 3.4 is true; otherwise the row "no `fitTest`" is printed.

| Canoa | Case | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| `int(x)` | `x` of `i8` to `i32`, `u8` to `u32` | `x` | `i64::from(x)` | `Int(x)` | `x.toLong()` |
| `int(x)` | `x` of `i64` | `(cn_b = x, (cn_b > 9007199254740991n \|\| cn_b < -9007199254740991n) && cn_convTrap(), Number(cn_b))` | `cn_rt::int_from_i64(x)` | `cnIntFromI64(x)` | `cnIntFromI64(x)` |
| `int(x)` | `x` of `u64` | `(cn_b = x, cn_b > 9007199254740991n && cn_convTrap(), Number(cn_b))` | `cn_rt::int_from_u64(x)` | `cnIntFromU64(x)` | `cnIntFromU64(x)` |
| `float(x)` | `x` of `int`, `i8` to `u32`, `f32` | `x` | `(x as f64)` | `Double(x)` | `x.toDouble()` |
| `float(x)` | `x` of `i64`, `u64` | `Number(x)` | `(x as f64)` | `Double(x)` | `x.toDouble()` |
| `T(x)`, `fitTest` | `x` and `T` held in a `number` | `(cn_t = x, (cn_t < LO \|\| cn_t > HI) && cn_convTrap(), cn_t)` | `cn_rt::fit::<T, _>(x)` | `cnFit(x, T.self)` | `cnToT(x)` |
| `T(x)`, `fitTest` | `x` a `bigint`, `T` held in a `number` | `(cn_b = x, (cn_b < LO \|\| cn_b > HI) && cn_convTrap(), Number(cn_b))` | the same | the same | the same |
| `T(x)`, `fitTest` | `x` held in a `number`, `T` is `u64` | `(cn_t = x, cn_t < 0 && cn_convTrap(), BigInt(cn_t))` | the same | the same | the same |
| `T(x)`, `fitTest` | `x` of `u64`, `T` is `i64` | `(cn_b = x, cn_b > 9223372036854775807n && cn_convTrap(), cn_b)` | the same | the same | the same |
| `T(x)`, `fitTest` | `x` of `i64`, `T` is `u64` | `(cn_b = x, cn_b < 0n && cn_convTrap(), cn_b)` | the same | the same | the same |
| `T(x)`, no `fitTest` | any | `x`; `BigInt(x)` from a `number` to a `bigint`; `Number(x)` from a `bigint` to a `number` | `(x as T)` | `T(truncatingIfNeeded: x)` | `x.toT()` |
| `T.wrap(x)` | `x` and `T` held in a `number` | `K_T(x)` | `(x as T)` | `T(truncatingIfNeeded: x)` | `x.toT()` |
| `T.wrap(x)` | `x` held in a `number`, `T` is `i64` or `u64` | `K_T(BigInt(x))` | the same | the same | the same |
| `T.wrap(x)` | `x` a `bigint`, `T` held in a `number` | `K_T(Number(BigInt.asIntN(32, x)))` | the same | the same | the same |
| `T.wrap(x)` | `x` a `bigint`, `T` is `i64` or `u64` | `K_T(x)` | the same | the same | the same |
| `f32(x)` | `x` of `float` | `Math.fround(x)` | `(x as f32)` | `Float(x)` | `x.toFloat()` |
| `f32(x)` | `x` of `int`, `i8` to `u32` | `Math.fround(x)` | `(x as f64 as f32)` | `Float(Double(x))` | `x.toDouble().toFloat()` |
| `f32(x)` | `x` of `i64`, `u64` | `Math.fround(Number(x))` | `(x as f64 as f32)` | `Float(Double(x))` | `x.toDouble().toFloat()` |
| `c.code` | | `c` | `(c as i64)` | `Int(c.value)` | `c.toLong()` |
| `char(n)` | | `(cn_t = n, (cn_t < 0 \|\| cn_t > 1114111 \|\| cn_t >= 55296 && cn_t <= 57343) && cn_charTrap(), cn_t)` | `cn_rt::char_from(n)` | `cnCharFrom(n)` | `cnCharFrom(n)` |

The Kotlin functions `cnToI8`, `cnToI16`, `cnToI32`, `cnToI64`, `cnToU8`, `cnToU16`, `cnToU32`, `cnToU64` take a `Long` or a `ULong`. An operand of another Kotlin type is widened first with `x.toLong()` (sign-extended for a signed type, zero-extended for an unsigned type), which is exact. `cnFit` (Swift) and `fit` (Rust) are generic functions over the integer types of the target that test with `T(exactly:)` and `T::try_from`.

A conversion whose operand already has the result type is the value itself (`prelude-and-std.md`, section 4.1; section 5.4): `i8(x)` or `i8.wrap(x)` with `x: i8`, `int(x)` with `x: int`, `float(x)` with `x: float`, `f32(x)` with `x: f32`. It prints the operand alone on every target, in place of the rows above. As a statement it is `Drop(x)` (`../toolchain/ir.md`, section 10.2.2): kotlinc 2.4.10 reports a statement that is a name or a literal ("expression is unused"), and rustc reports the statement `x;` (`path_statements`). Kotlin needs the operand alone: kotlinc reports `x.toByte()` on a `Byte` as a redundant conversion, and `-Werror` makes it an error (`../targets/kotlin.md`, section 13, rule 6). The same holds where the operand and the result share one native type on a target (section 6, rule 8): `i64(x)` and `i64.wrap(x)` with `x: int` print `x` on Rust, where both types are `i64`, and on Kotlin, where both are `Long`. The value does not change, because every `int` is in the range of `i64`. Swift and TypeScript print the rows above, because there the two types have two native types.

### 6.6 The checks of an element access

The full rule is ERR4; `execution.md` holds it. This table repeats the spellings, because the index rule of section 3.3.7 depends on them.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `xs[i]` read, the element type holds no `null` | `(xs[i] ?? cn_indexTrap())` | `xs[i as usize]` | `xs[cnIndex(i, xs.count)]` | `xs[cnIndex(i, xs.size)]` |
| `xs[i]` read, the element type is optional or a type parameter | `((i < 0 \|\| i >= xs.length) && cn_indexTrap(), xs[i])` for an optional element type; `((i < 0 \|\| i >= xs.length) && cn_indexTrap(), xs[i] as T)` for a type-parameter element `T` | the same as above | the same as above | the same as above |
| `xs[i] = v`, no `null` | `xs[i] ?? cn_indexTrap(); xs[i] = v;` | `xs[i as usize] = v;` | `xs[cnIndex(i, xs.count)] = v` | `xs[cnIndex(i, xs.size)] = v` |
| `xs[i] = v`, optional or type parameter | `if (i < 0 \|\| i >= xs.length) cn_indexTrap(); xs[i] = v;` | the same as above | the same as above | the same as above |
| `b[i]` of `Bytes` | `(b[i] ?? cn_indexTrap())` | `b[i as usize]` | `b[cnIndex(i, b.count)]` | `b[cnIndex(i, b.size)].toUByte()` |

- Rust relies on the native bounds panic; the runtime turns it into the line `index out of range` (ERR2, ERR3). `i as usize` of a negative `i` is above every length. Generated Rust needs a 64-bit `usize`: the Rust runtime holds `const _: () = assert!(usize::BITS == 64);`, so a build for a 32-bit target fails at compile time (TGT3). Generated Swift needs a 64-bit `Int` in the same way, because an `int` is an `Int` there (section 3.1): the Swift runtime holds `#if _pointerBitWidth(_32)` with `#error`, so a build for a 32-bit platform fails at compile time (TGT4).
- Swift tests every condition itself (ERR2): `cnIndex(i, n)` traps with `index out of range` unless `0 <= i < n`, and returns `i`.
- Kotlin tests the `Long` value before any conversion (ERR4): `cnIndex(i, n)` traps unless `0 <= i < n` and returns `i.toInt()`. It calls `Objects.checkIndex`, which HotSpot takes out of a loop; an overload takes an `Int` for a `Counter32` counter.
- On TypeScript and Kotlin a store that follows a read of the same element does not check the index again (`../toolchain/ir.md`, section 11.3, step 21).
- In TypeScript the store reads first (ERR4). Operands that are not simple are stored in temporaries in the order of VAL12: the index, then the value, then the check and the store.
- In TypeScript the read `xs[i]` has the type `T | undefined` under `noUncheckedIndexedAccess` (TEST3), and `tsc` rejects it where a `T` is needed (TS2322). So the read of a type-parameter element adds `as T`. An optional element type already includes `undefined`, so its read adds nothing (`../targets/typescript.md`, section 8, CD-ts-27).

## 7. The text of a number, and parsing

### 7.1 Whole numbers

The text of an `int` and of a fixed-width whole number is its decimal digits, with `-` in front of a negative value and nothing else: no `+`, no leading zero, no separator, no `n` (NUM5). `0` is `0`.

| Type | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `int`, `i8` to `u32` | `${x}` in a template literal; `string(x)` is `` `${x}` `` (11.1) | `cn_rt::write_int(out, x)` (`x as i64` for `i8` to `u32`) into a builder; `string(x)` is the value form of a template with one hole (11.1) | `w.write(x)` (`w.write(Int(x))` for `i8` to `u32`) into a writer; `String(x)` for a value alone | `sb.append(x)`, with `sb.append(x.toLong())` for `UByte`, `UShort` and `UInt` (the hole of 11.1); `x.toString()` for a value alone |
| `i64`, `u64` | `${x}` in a template literal (a `bigint` prints no `n`); `string(x)` is `` `${x}` `` (11.1) | `cn_rt::write_int(out, x)` and `cn_rt::write_uint(out, x)` into a builder; `string(x)` as above | the same as above | `sb.append(x)`, with `sb.append(x.toString())` for `ULong` (the hole of 11.1); `x.toString()` for a value alone (`ULong.toString()` is unsigned) |

`write_int` and `write_uint` format into a buffer on the stack and append it (STR4); they never allocate a `String` of their own.

### 7.2 `float` and `f32`

The text of a `float` is the ECMAScript `Number::toString(x)` text with radix 10 (NUM5). The text of an `f32` is the text of `float(x)`, the same value as a `float` (NUM5). The algorithm:

1. If `x` is NaN, the text is `NaN`.
2. If `x` is `+0` or `-0`, the text is `0`.
3. If `x < 0`, the text is `-` followed by the text of `-x`.
4. If `x` is `+Infinity`, the text is `Infinity`.
5. Let `n`, `k` and `s` be whole numbers with `k >= 1`, `10^(k-1) <= s < 10^k`, such that `s * 10^(n-k)` reads back as `x` (rounds to nearest, ties to even, to `x`), and `k` is as small as possible. Of several such `s`, take the one for which `s * 10^(n-k)` is closest to `x`. Of two equally close, take the even `s`. The digits of `s` are `d1 .. dk`.
6. If `k <= n <= 21`: the `k` digits, then `n - k` digits `0`.
7. Else if `0 < n <= 21`: the first `n` digits, `.`, then the other `k - n` digits.
8. Else if `-6 < n <= 0`: `0.`, then `-n` digits `0`, then the `k` digits.
9. Else, with `e = n - 1`: the digit `d1`; when `k > 1`, `.` and the digits `d2 .. dk`; then `e`, then `+` when `e >= 0` or `-` when `e < 0`, then the decimal digits of `abs(e)`.

| Value | Text | Rule |
| --- | --- | --- |
| `1.0` | `1` | 6 |
| `-0.0` | `0` | 2 |
| `100.0` | `100` | 6 |
| `0.1` | `0.1` | 8 |
| `0.1 + 0.2` | `0.30000000000000004` | 8 |
| `123.456` | `123.456` | 7 |
| `1 / 3` | `0.3333333333333333` | 8 |
| `0.000001` | `0.000001` | 8 |
| `1e-7` | `1e-7` | 9 |
| `-1.5e-10` | `-1.5e-10` | 3, 9 |
| `1e20` | `100000000000000000000` | 6 |
| `1e21` | `1e+21` | 9 |
| `2 ** 53` | `9007199254740992` | 6 |
| `2 ** 60` | `1152921504606847000` | 6 |
| `1.5e300` | `1.5e+300` | 9 |
| `5e-324` | `5e-324` | 9 |
| `1.7976931348623157e308` | `1.7976931348623157e+308` | 9 |
| `662936471232937.25` | `662936471232937.2` | 5 (two candidates equally close; the even one) |
| `float.NaN` | `NaN` | 1 |
| `-float.Infinity` | `-Infinity` | 3, 4 |
| `f32(0.1)` | `0.10000000149011612` | the `float` text of the `f32` value |

**The routine of each runtime.** Each runtime has one routine that appends the text to the buffer of its caller (NUM5). The routines below give the table above for every value; the lab checked them against Node on 1,000,000 values (NUM5, Why).

- **TypeScript:** the template hole `${x}`. It applies ECMAScript `Number::toString`, which is this algorithm. `string(x)` is `` `${x}` `` (11.1).
- **Rust:** `cn_rt::write_float(out: &mut String, x: f64)`.
  1. Steps 1 to 4 as above.
  2. When `abs(x) < 2^53` and `x` is whole, write the digits of `abs(x) as u64` (rule 6 gives the same text).
  3. When `n / 10^2` or `n / 10^6` is `abs(x)`, with `n` the nearest whole number to `abs(x)` times that power and `n < 10^15`, write the digits of `n` with the point in its place and without the zeros at the end. Two decimals of at most 15 digits are never the same `float`, so a decimal of that size that reads back is the shortest one, and the division is the one that reads it. (CD-numtext-39)
  4. When `abs(x) >= 10^-6` and the value has more than 25 bits after the binary point, there is no tie, and `{}` of Rust gives the text of step 7 or 8.
  5. Otherwise format `abs(x)` with `{:e}` into a buffer on the stack. This gives the shortest digits and the exponent, but on a tie it takes the upper candidate.
  6. The tie fix: when the last digit is odd and the value has at most 25 bits after the binary point (`max(exponent field, 1) - 1075 + trailing zeros of the significand >= -25`), format again with `{:.*e}` and `k - 1` digits after the point, which rounds the exact value half to even. When that text differs and reads back as `abs(x)`, use its digits. A value with `f >= 1` bits after the binary point has `f` decimals, and a tie lies half a unit of the last shortest digit away, so it has one decimal more than the shortest digits. The runtime leaves this step out when `f` is another number, as for `0.5`.
  7. Lay out the digits by steps 6 to 9.
- **Swift:** `cnWriteFloat(_ w: inout CnWriter, _ x: Double)` and `cnFloatText(_ x: Double) -> String`. Steps 1 to 4; a whole value below 2^53 as in Rust; otherwise the digits and the exponent are read from `abs(x).description`, which gives the shortest digits, and are laid out by steps 6 to 9.
- **Kotlin:** `cnAppendFloat(sb: StringBuilder, x: Double)` and `cnFloatText(x: Double): String`. Steps 1 to 4; a whole value below 2^53 as in Rust; otherwise the digits and the exponent are read from `abs(x).toString()`. Two repairs: `Double.toString` never writes fewer than two digits, so when it gives two digits and the exponent is below -300, the routine tests with `BigDecimal` whether one digit reads back, and takes the closest one-digit candidate. On a JDK older than 19 and on Android (lab L9 on API 34), `Double.toString` does not give the shortest digits. A build for the platform `android` always takes the exact routine (`CN_ANDROID`, `../targets/kotlin.md`, section 12.6); on the JVM the runtime tests this once at start (`java.lang.Double.toString(Math.scalb(1.0, -44)).length > 21`, where `Math.scalb` keeps kotlinc from folding the test to a constant of the JDK that compiles). The exact routine finds the shortest digits with `BigDecimal` arithmetic: for `p` from 1 to 17, round the exact value down and up to `p` digits; the first `p` where one of them reads back wins, the closer one, and of two equally close, the one with the even last digit.

On the JVM the supported floor of section 10.12 (JDK 21) never takes the slow path; the path stays for a JDK that a user brings. Android is not a JDK, so there the start test decides. On Android, lab L9 decides too (NUM5): where the table fails, a build for the platform `android` takes the slow path, and the Kotlin suite forces that path on the JVM (TEST6). [next]: a port of a shortest-digits algorithm in its place.

### 7.3 `toFixed`

`x.toFixed(d)` takes a `float` receiver (an `int` through the implicit conversion) and an `int` `d` (NUM6). It gives the text of ECMAScript `Number.prototype.toFixed`:

1. If `d < 0` or `d > 100`, trap `invalid argument` (ERR2). This test comes first, also for NaN and the infinities.
2. If `x` is not finite, the text is the text of section 7.2 (`NaN`, `Infinity`, `-Infinity`).
3. Let `sign` be `-` when `x < 0`, and empty otherwise; `-0` has an empty sign. Let `a` be `abs(x)`, as an exact real number.
4. If `a >= 10^21`, the text is `sign` followed by the text of section 7.2 for `a`.
5. Let `m` be the whole number for which `m / 10^d - a` is closest to zero. Of two such `m`, take the larger. (So a half rounds away from zero, on the exact value of `x`.)
6. Let `t` be the decimal digits of `m` (`0` when `m` is 0). If `d > 0`: when `t` has `d` digits or fewer, put `d + 1 - (number of digits)` digits `0` in front of it; then put `.` before its last `d` digits.
7. The text is `sign` followed by `t`.

| Call | Text | Why |
| --- | --- | --- |
| `(2.5).toFixed(0)` | `3` | a half, away from zero |
| `(-2.5).toFixed(0)` | `-3` | a half, away from zero |
| `(0.5).toFixed(0)` | `1` | a half |
| `(1.25).toFixed(1)` | `1.3` | `1.25` is exact; a half |
| `(1.005).toFixed(2)` | `1.00` | the exact value is below `1.005` |
| `(1.45).toFixed(1)` | `1.4` | the exact value is below `1.45` |
| `(1.35).toFixed(1)` | `1.4` | the exact value is above `1.35` |
| `(999.995).toFixed(2)` | `1000.00` | the exact value is above the half; the carry adds a digit |
| `(123.456).toFixed(10)` | `123.4560000000` | |
| `(0.000001).toFixed(7)` | `0.0000010` | step 6 adds zeros in front |
| `(0).toFixed(2)` | `0.00` | |
| `(-0.0).toFixed(1)` | `0.0` | `-0` has no sign |
| `(-0.0000001).toFixed(2)` | `-0.00` | the sign of `x`, the value rounds to 0 |
| `(1e21).toFixed(2)` | `1e+21` | step 4 |
| `float.NaN.toFixed(2)` | `NaN` | step 2 |
| `(-float.Infinity).toFixed(1)` | `-Infinity` | step 2 |
| `(1.5).toFixed(101)` | trap `invalid argument` | step 1 |
| `float.NaN.toFixed(-1)` | trap `invalid argument` | step 1 comes first |

The routine of each runtime:

- **TypeScript:** `x.toFixed(d)` when `d` is an `int` literal in 0 to 100; otherwise `((cn_t = d) < 0 || cn_t > 100 ? cn_argTrap() : x.toFixed(cn_t))`, with the simple-operand rule for `x`. The native function is this algorithm; the test only replaces its `RangeError` with the trap.
- **Rust:** `cn_rt::to_fixed(out: &mut String, x: f64, d: i64)`. Steps 1 to 4. Then, when `d <= 6` and the last bit of `a` stands 1 to 100 places after the binary point: `a * 10^d` is a whole number of that last place in 128 bits, so half a unit is added, the places after the point are cut, and the digits are written with the point in its place (CD-numtext-39). For any other value: let `f` be the number of bits after the binary point of `a` (0 for a whole number). When `f == d + 1`, the exact value ends in the digit `5` at place `d + 1`, so it is a tie: format `a` with `{:.*}` and `d + 1` digits (exact), drop the last digit, and add one unit at the last kept place with carry (`9.95` with `d = 1` becomes `10.0`). Otherwise format `a` with `{:.*}` and `d` digits; there is no tie, so the half-to-even rounding of Rust gives step 5. Write `sign`, then the digits.
- **Swift:** `cnToFixed(_ x: Double, _ d: Int) -> String` and `cnWriteFixed(_ w: inout CnWriter, _ x: Double, _ d: Int)`. The same steps as Rust, with the C function `vsnprintf` and the format `"%.*f"` of the platform C library (`Darwin`, `Glibc`, `Musl` or `Android`, `../targets/swift.md`, section 2.4) in place of `{:.*}`. Swift cannot call the variadic `snprintf`, so the runtime calls `Swift.withVaList([Int32(digits), a]) { cnCFormatFixed(&buf, buf.count, $0) }` with a buffer `[Swift.CChar]` of 512 elements (`10^21` has 22 digits, and `digits` is at most 101). `cnCFormatFixed(_ p: UnsafeMutablePointer<Swift.CChar>, _ n: Int, _ a: Swift.CVaListPointer) -> Int32` is a private wrapper in each branch of `../targets/swift.md`, section 2.4. It names the module: `Glibc.vsnprintf(p, n, "%.*f", a)`. So no user name hides `withVaList`, `CChar` or `vsnprintf` (`../targets/swift.md`, section 2.3, item 9; measured with swiftc 6.4.2). These libraries format the exact binary value and round a half to even, as Rust does, so the tie step is the same (CD-numtext-19). For Darwin, Musl and Android this is not verified here.
- **Kotlin:** `cnToFixed(x: Double, d: Long): String`. Steps 1 to 4; then `java.math.BigDecimal(a).setScale(d.toInt(), java.math.RoundingMode.HALF_UP).toPlainString()`, with `sign` in front. `BigDecimal(a)` is the exact value, and `HALF_UP` is step 5.

### 7.4 `int.parse` and `float.parse`

`int.parse(text): int?` and `float.parse(text): float?` take the whole text or nothing (NUM5). Each runtime first scans the text with the grammar below, byte by byte or unit by unit, and calls the native parser only on a text that the scan accepts, because every native parser accepts other texts (NUM5, Why).

**`int.parse`.**

1. The text must match `-?[0-9]+`, where `[0-9]` is the ASCII digits only.
2. The value must be in the range of `int`. Leading zeros are allowed and do not count for the range.
3. Otherwise the result is `null`.

**`float.parse`.**

1. The texts `NaN`, `Infinity` and `-Infinity` give NaN, `+Infinity` and `-Infinity`.
2. Otherwise the text must match `-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?`, with ASCII digits only.
3. The result is the `float` nearest to the exact decimal value; of two equally near, the one with the even significand. A value at or beyond `2^1024 - 2^970` gives an infinity with the sign of the text. A value that rounds to zero gives `0` or `-0` by the sign of the text.
4. Otherwise the result is `null`.

So `float.parse` reads every text that section 7.2 writes (NUM5).

| Text | `int.parse` | `float.parse` |
| --- | --- | --- |
| `0` | `0` | `0` |
| `-0` | `0` | `-0` |
| `007` | `7` | `7` |
| `007.50` | `null` | `7.5` |
| `9007199254740991` | `9007199254740991` | `9007199254740991` |
| `9007199254740992` | `null` | `9007199254740992` |
| `-9007199254740992` | `null` | `-9007199254740992` |
| `9223372036854775807` | `null` | `9223372036854775807` (rounded) |
| `9007199254740993` | `null` | `9007199254740992` (ties to even) |
| `+5` | `null` | `null` |
| ` 5`, `5 `, `\t5` | `null` | `null` |
| (empty) | `null` | `null` |
| `-` | `null` | `null` |
| `--5`, `5-` | `null` | `null` |
| `1_000`, `1,000` | `null` | `null` |
| `0x10`, `0b11`, `0x1p3` | `null` | `null` |
| `1e3` | `null` | `1000` |
| `1E3`, `1e+3`, `1e0003` | `null` | `1000` |
| `1e-3` | `null` | `0.001` |
| `1.`, `.5`, `-.5` | `null` | `null` |
| `1e`, `1e+`, `e3` | `null` | `null` |
| `1.5e3.2`, `1..5`, `1e1e1` | `null` | `null` |
| `1f`, `1d`, `1.0f` | `null` | `null` |
| `NaN` | `null` | NaN |
| `Infinity`, `-Infinity` | `null` | the infinity |
| `nan`, `-NaN`, `inf`, `infinity`, `INFINITY`, `+Infinity` | `null` | `null` |
| `1e999`, `-1e999` | `null` | `Infinity`, `-Infinity` |
| `1e-999`, `-1e-999` | `null` | `0`, `-0` |
| `4.9e-324` | `null` | `5e-324` |
| `2.4703282292062327e-324` | `null` | `0` |
| `2.4703282292062328e-324` | `null` | `5e-324` |
| `1.7976931348623158e308` | `null` | `1.7976931348623157e+308` |
| `1.7976931348623159e308` | `null` | `Infinity` |
| `٣`, `１２`, `²` (digits that are not ASCII) | `null` | `null` |

The native parser after the scan:

| | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `int.parse` | `cn_parseInt(text)`: the scan adds up the digits, which is exact up to 15 of them; for a longer text, `Number(text)`; then `+ 0` (so `-0` gives `0`) and the range test. On Bun `parseInt(text, 10)` comes first, because `charCodeAt` first copies a part of `split` and `parseInt` does not: a value that is not a safe integer gives `null`, and one whose sign and digits are as long as the text is the result. For a text of at most 15 units with zeros in front, `parseInt("1" + text, 10)` shows whether all of it is digits. The scan decides the other texts: those with a `-` and the longer ones | `cn_rt::parse_int(text)`: the scan, then `text.parse::<i64>()` and the range test; an overflow of `i64` is `null` | `cnParseInt(text)`: the scan, then `Int(text)` and the range test | `cnParseInt(text)`: the scan, then `text.toLongOrNull()` and the range test |
| `float.parse` | `cn_parseFloat(text)`: the three names, the scan, then `Number(text)` | `cn_rt::parse_float(text)`: the three names, the scan, then `text.parse::<f64>()` | `cnParseFloat(text)`: the three names, the scan, then `Double(text)` | `cnParseFloat(text)`: the three names, the scan, then `java.lang.Double.parseDouble(text)` |

In TypeScript the range test of `int.parse` on `Number(text)` is exact: a text whose value is above MAX rounds to a `number` of at least 2^53, because rounding is monotone and 2^53 is a `number`; so it fails the test. The scan also excludes every text for which `Number` would give a value that is not whole.

## 8. `string` and `char`

### 8.1 The model

- A `string` is immutable text: a finite sequence of Unicode scalar values (STR1). Two strings are equal when the sequences are equal (STR5).
- A `char` is one scalar (STR1). Its `int` code is `c.code`, in 0 to 0x10FFFF and outside 0xD800 to 0xDFFF.
- A Canoa string never holds half of a surrogate pair (STR1). No operation of this chapter makes one: every position counts scalars, and every cut falls between two scalars. A string from foreign TypeScript or Kotlin code is not checked in 0.1 (G10, point 10).
- No operation normalizes (STR5). `"\u{E9}"` (`é`, one scalar) and `"e\u{301}"` (`e` and a combining acute accent, two scalars) are different strings with different counts.
- There is no conversion between `char` and `string` (SYN10). `string(c)` and a template hole give the text of one scalar (STR7).

### 8.2 Native storage

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `string` | `string` (UTF-16) | `String` (UTF-8) | `String` (UTF-8 native storage) | `String` (UTF-16) |
| `char` | `number`, the code point | `char` | `Unicode.Scalar` | `Int`, the code point |

How a `string` parameter or a borrowed `string` is passed in Rust (`&str` or `String`) is a rule of the ownership chapter, not of this one.

### 8.3 Literals

A string literal is `"text"` (SYN10). The escapes of a Canoa string literal are those of TypeScript; an escape that names a surrogate (`"\uD800"`, also as the half of a pair written as two escapes, `"\uD83D\uDE00"`) is a compile error that names `\u{1F600}`, and so is `\u{...}` above `10FFFF` (CD-numtext-20).

Each emitter prints a string literal from its scalars (CD-numtext-20):

| Scalar | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| U+0020 to U+007E, other than the rows below | itself | itself | itself | itself |
| `"` | `\"` | `\"` | `\"` | `\"` |
| `\` | `\\` | `\\` | `\\` | `\\` |
| `$` | `$` | `$` | `$` | `\$` |
| `'` | itself | itself in a string literal; `\'` in a `char` literal | itself | itself |
| `` ` `` in a template literal, `${` in a template literal | `` \` ``, `\${` | itself | itself | itself |
| U+000A, U+000D, U+0009 | `\n`, `\r`, `\t` | `\n`, `\r`, `\t` | `\n`, `\r`, `\t` | `\n`, `\r`, `\t` |
| any other scalar below U+0020, U+007F | `\u{hex}` | `\u{hex}` | `\u{hex}` | `\uXXXX` |
| the bidirectional controls U+202A to U+202E and U+2066 to U+2069 | `\u{hex}` | `\u{hex}` | `\u{hex}` | `\uXXXX` |
| any other scalar above U+007F | itself (the file is UTF-8) | itself | itself | itself |

`hex` is lower case with no leading zero; `XXXX` is four lower-case hex digits. A Canoa template literal is printed by the rules of section 11.1, not as a literal. `rustc` rejects a bidirectional control as text inside a literal (the lint `text_direction_codepoint_in_literal` is an error by default; checked with rustc 1.100), so every emitter prints these nine scalars as escapes (CD-numtext-20).

A direction control written as itself is the error `direction-control` (`grammar.md`, section 2.3, CD-grammar-3). So it reaches a literal only through an escape, and the row of the bidirectional controls prints it as an escape again.

A `char` literal is `'c'` (SYN10), with the same escapes. Each emitter prints it as:

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `'a'` | `97` | `'a'` | `("a" as Unicode.Scalar)` | `97` |
| `'\u{1F600}'` | `128512` | `'\u{1f600}'` | `("\u{1F600}" as Unicode.Scalar)` | `128512` |

The TypeScript and Kotlin printers add the scalar as a comment after the number when it is printable (`97 /* a */`); the comment is not normative.

### 8.4 Operations on `char`

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `c == d`, `c != d` | `===`, `!==` | `==`, `!=` | `==`, `!=` | `==`, `!=` |
| `c < d` and the other orders | the operator | the operator | the operator | the operator |
| `c.code` | `c` | `(c as i64)` | `Int(c.value)` | `c.toLong()` |
| `char(n)` | section 6.5 | `cn_rt::char_from(n)` | `cnCharFrom(n)` | `cnCharFrom(n)` |
| `string(c)` | `String.fromCodePoint(c)` | the value form of a template with one hole (11.1) | `String(Character(c))` | `cnCharText(c)` |
| `c` in a template hole | `${String.fromCodePoint(c)}` | `out.push(c)` | `w.write(c)` | `sb.appendCodePoint(c)` |

The order of `char` is the order of the code. It agrees with the order of strings (STR5).

### 8.5 Equality, order and keys

Two strings are equal when their scalar sequences are equal (STR5). The order of strings is scalar by scalar: the first position where the two sequences differ decides by the order of `char`; when one sequence is a prefix of the other, the shorter one is less (STR5). This is also the order of the UTF-8 bytes.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `a == b` | `(a === b)` | `(a == b)` | `cnStrEq(a, b)` | `(a == b)` |
| `a != b` | `(a !== b)` | `(a != b)` | `!cnStrEq(a, b)` | `(a != b)` |
| `a < b` | `(cn_strCompare(a, b) < 0)` | `(a < b)` | `(cnStrCompare(a, b) < 0)` | `(cnStrCompare(a, b) < 0)` |
| `a <= b`, `a > b`, `a >= b` | the same with `<=`, `>`, `>=` | the operator | the same with `<=`, `>`, `>=` | the same with `<=`, `>`, `>=` |
| `compare(a, b)` | `cn_strCompare(a, b)` | `cn_rt::str_compare(a, b)` | `cnStrCompare(a, b)` | `cnStrCompare(a, b)` |
| a key of `Map` or `Set` | the native `Map` and `Set` (TGT2) | the runtime `CnMap` and `CnSet` (TGT3) | the runtime `CnMap` and `CnSet`, with byte keys (STR5, TGT4) | the native `LinkedHashMap` and `LinkedHashSet` (TGT5) |

**`cn_strCompare` and the Kotlin `cnStrCompare`** (UTF-16): they return `-1`, `0` or `1`.

1. If `a` and `b` are the same text, return 0.
2. Let `i` be the first unit position where `a` and `b` differ. If there is none, the shorter text is less; return `-1`, `0` or `1` by the lengths.
3. Let `x` and `y` be the units at `i`. If `x >= 0xD800` and `y >= 0xD800`, replace each of them by `u < 0xE000 ? u + 0x2000 : u - 0x800`.
4. Return `-1` when `x < y`, and `1` otherwise.

Step 3 moves the surrogates (U+D800 to U+DFFF) above U+E000 to U+FFFF, so a pair, which encodes a scalar above U+FFFF, orders after every unit of the Basic Multilingual Plane. When the two units are both high surrogates or both low surrogates, the step keeps their order. A unit below U+D800 needs no change.

**`cn_rt::str_compare`** is `a.cmp(b)` turned into `-1`, `0` or `1`; Rust orders `str` by bytes.

**`cnStrEq`** (Swift): first, when `MemoryLayout<String>.size` is 16 and the two values have the same 16 bytes of representation, return `true`, because two such values hold the same bytes, so the answer equals the bytewise one (the owner chose this step on 2026-12-21: conflict C22 of `../../tests/diagnostics/conflicts/README.md`). Then, when the native `a == b` is `false`, return `false` (equal bytes are always canonically equal); otherwise return `true` when the UTF-8 counts are equal and `memcmp` of the contiguous UTF-8 storage gives 0 (STR5). A string that has no contiguous UTF-8 storage (a bridged string) is first made native with `makeContiguousUTF8()` on a copy.

**`cnStrCompare`** (Swift): `memcmp` of the two UTF-8 storages over the shorter length; when it gives 0, the shorter text is less.

**The Swift map.** A `Map` or `Set` with a `string` key uses the runtime key `CnStr`: a struct that holds the `String`, whose `==` is `cnStrEq` and whose `hash(into:)` hashes the UTF-8 bytes. A record key is [next] (TYP5). TGT4 gives the rest of the map: the ordered map and set of the runtime have the layout of TGT3. The members of `Map` and `Set` are in `prelude-and-std.md`, sections 9 and 10.

| Case | Canoa | TypeScript native | Swift native |
| --- | --- | --- | --- |
| `"\u{E9}" == "e\u{301}"` | `false` | `false` | `true` |
| `"\u{FF5E}" < "\u{1F600}"` | `true` | `false` | `true` |
| `"" < "a"` | `true` | `true` | `true` |
| `"ab" < "abc"` | `true` | `true` | `true` |
| `"Z" < "a"` | `true` (no locale) | `true` | `true` |

### 8.6 Scalars, count and empty

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `for (const c of s) body` | `for (let cn_i = 0; cn_i < s.length; ) { const c = s.codePointAt(cn_i)!; cn_i += c > 0xffff ? 2 : 1; body }` | `for c in s.chars() { body }` | `for c in s.unicodeScalars { body }` | `var cn_i = 0; while (cn_i < s.length) { val c = s.codePointAt(cn_i); cn_i += Character.charCount(c); body }` |
| `s.chars()` | `cn_strChars(s)` | `s.chars().collect::<Vec<char>>()` | `Array(s.unicodeScalars)` | `cnStrChars(s)` |
| `s.bytes()` | `cn_utf8Encode(s)` | `s.as_bytes().to_vec()`; `s.into_bytes()` at the last use of an owned `s` | `Array(s.utf8)` | `s.encodeToByteArray()` |
| `s.isEmpty` | `(s.length === 0)` | `s.is_empty()` | `s.isEmpty` | `s.isEmpty()` |
| `s.count()` | `cn_strCount(s)` | `cn_rt::str_count(s)` | `s.unicodeScalars.count` | `s.codePointCount(0, s.length).toLong()` |

- `cn_i` is a temporary with a number (section 1.1), so two loops in one function never share it. When `s` is not a simple operand, the TypeScript and Kotlin loops first store it in a temporary `cn_s` with a number (`const cn_s = f();` and `val cn_s = f()`), and the loop reads `cn_s`; so `s` is evaluated one time, before the loop (VAL12; CD-numtext-33). A `continue` in `body` still reaches the step, because the step comes before `body`.
- `s.count()` returns an `int` (STR2). `cn_strCount` returns `s.length` when the text has no surrogate (one regular-expression test, `/[\uD800-\uDFFF]/`), and otherwise `s.length` minus the number of high surrogates. `cn_rt::str_count` is `s.chars().count() as i64`.
- `cn_strChars` and `cnStrChars` build the native array of `char`, one element for each scalar: a `number[]` in TypeScript and a `CnIntList` in Kotlin (TGT5, section 14).
- `cn_utf8Encode` is section 11.6.
- `s.length` and `s[i]` do not exist; the errors name `s.count()`, `s.isEmpty`, `for (const c of s)` and `s.chars()` (STR2).

## 9. Positions

### 9.1 The rules

A position is an `int` that counts scalars from the start of the text (STR2). `n` is `s.count()`. The rules are the ECMAScript rules of `at` and `slice`, with scalars in place of UTF-16 units (STR2, decided C-15).

**`s.at(i): char?`**

1. If `i < 0`, let `i` be `n + i`.
2. If `i < 0` or `i >= n`, the result is `null`.
3. Otherwise the result is the scalar at position `i`.

**`s.slice(a = 0, b?): string`**

1. When `a` is left out, `a` is 0. When `b` is left out or `null`, `b` is `n` (`prelude-and-std.md`, section 6).
2. Resolve each of `a` and `b`: a negative `p` becomes `max(n + p, 0)`; a `p` above `n` becomes `n`.
3. If `a >= b`, the result is `""`.
4. Otherwise the result is the scalars at positions `a` to `b - 1`.

**`s.indexOf(t): int?`** is the least position `p` such that the scalars of `s` from `p` are the scalars of `t`; `null` when there is none. An empty `t` gives `0`.

**`s.lastIndexOf(t): int?`** is the greatest such position; `null` when there is none. An empty `t` gives `n`.

These four functions take exactly the arguments above. The second argument of TypeScript's `indexOf(t, p)` and `lastIndexOf(t, p)` is CN2303 `argument-count`, with the message of the row `ts-string-position-argument` of SYN14 (STR3; `typescript-forms.md`, section 13). The message names `s.slice(p).indexOf(t)`, whose result counts from `p`, and `s.slice(0, p + t.count()).lastIndexOf(t)`. The row has no fix for these two functions.

| Call, `s = "a😀b"` | Canoa | TypeScript |
| --- | --- | --- |
| `s.count()` / `s.length` | `3` | `4` |
| `s.at(1)` | `'😀'` | `"\ud83d"` |
| `s.at(-1)` | `'b'` | `"b"` |
| `s.at(3)` | `null` | `"b"` |
| `s.at(-4)` | `null` | `"a"` |
| `s.slice(1, 2)` | `"😀"` | `"\ud83d"` |
| `s.slice(-2)` | `"😀b"` | `"\ude00b"` |
| `s.slice(2, 1)` | `""` | `""` |
| `s.slice(-99, 99)` | `"a😀b"` | `"a😀b"` |
| `s.indexOf("b")` | `2` | `3` |
| `s.indexOf("")` | `0` | `0` |
| `s.lastIndexOf("")` | `3` | `4` |
| `s.indexOf("x")` | `null` | `-1` |

| Call | Result |
| --- | --- |
| `"".at(0)`, `"".at(-1)` | `null` |
| `"".slice(0)`, `"".slice(-1, 5)` | `""` |
| `"".indexOf("")`, `"".lastIndexOf("")` | `0` |
| `"e\u{301}x".count()` | `3` (the accent is a scalar) |
| `"e\u{301}x".at(1)` | `'\u{301}'` |
| `"e\u{301}x".indexOf("\u{E9}")` | `null` (no normalization) |
| `"abab".lastIndexOf("ab")` | `2` |

For text in the Basic Multilingual Plane every count and position equals JavaScript's; the table of STD1 lists the difference above U+FFFF (STR2, STD1).

### 9.2 Cost and the runtime functions

Each call costs up to one pass over the text up to the position; a negative position needs the count, which is one pass (STR2). A runtime answers in one step where the platform can tell that the text has one unit for each scalar (STR2):

- TypeScript: the runtime tests the text (for `slice` and `at` with a negative position, and for `indexOf`, the whole text; for a position `i >= 0`, the first `i + 1` units) with `/[\uD800-\uDFFF]/`. When it holds no surrogate, the unit position is the scalar position, and the native `at`, `slice`, `indexOf` or `lastIndexOf` gives the answer; `at` returns `codePointAt`, and a missing scalar is `undefined`.
- Kotlin: the runtime compares `s.codePointCount(0, s.length)` with `s.length`; when they are equal, unit positions are scalar positions, and the native `codePointAt`, `substring`, `indexOf` and `lastIndexOf` give the answer.
- Otherwise the runtime walks the units from the start, and converts positions with the count of scalars seen. Rust walks `char_indices()`; Swift walks `unicodeScalars.indices`; TypeScript and Kotlin step one or two units by the test of a high surrogate. The search of `indexOf` and `lastIndexOf` is the native search on units (a match of a whole text of scalars starts and ends between scalars in UTF-8 and in UTF-16, because `t` holds no half pair), and the runtime converts the unit position of the match to a scalar position.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `s.at(i)` | `cn_strAt(s, i)` | `cn_rt::str_at(s, i)` | `cnStrAt(s, i)` | `cnStrAt(s, i)` |
| `s.slice(a)` | `cn_strSlice(s, a)` | `cn_rt::str_slice_from(s, a)` | `cnStrSlice(s, a)` | `cnStrSlice(s, a)` |
| `s.slice(a, b)` | `cn_strSlice(s, a, b)` | `cn_rt::str_slice(s, a, b)` | `cnStrSlice(s, a, b)` | `cnStrSlice(s, a, b)` |
| `s.indexOf(t)` | `cn_strIndexOf(s, t)` | `cn_rt::str_index_of(s, t)` | `cnStrIndexOf(s, t)` | `cnStrIndexOf(s, t)` |
| `s.lastIndexOf(t)` | `cn_strLastIndexOf(s, t)` | `cn_rt::str_last_index_of(s, t)` | `cnStrLastIndexOf(s, t)` | `cnStrLastIndexOf(s, t)` |

**Left-out and optional arguments** (CD-numtext-21). `s.slice()` is `s` itself: a `string` is a shared type, so it needs no copy (VAL3). An end `b` of type `int?` is printed as `b ?? MAX` in the form of each target: `(b ?? 9007199254740991)`, `b.unwrap_or(9007199254740991i64)`, `(b ?? 9007199254740991)`, `(b ?: 9007199254740991L)`. The call then takes the row of `s.slice(a, b)`. A `null` end means the end of the text, and an end above the count is clamped to the count by rule 2, so the two give the same result.

**Parts of the input** (STD2). A runtime function that returns a part of its input returns a native borrowed string where the target has one. A native borrowed string is not by itself a view of VAL4. The ownership pass reads the result of `trim` as a view, because the prelude marks `trim` `@view` (VAL4), and the result of every other function as a new value. Rust returns `&str` into `s`, and `../targets/rust.md`, section 4.4, gives where it becomes a `String`. Swift returns a `Substring` (or a `Substring?`). The Swift emitter prints `String(e)` around such a call, and `e.map(String.init)` around an optional one, except where the call is a part in append position (section 11.3): there `CnWriter.write(_ s: Substring)` writes it as it is (CD-numtext-34). A runtime function whose result is a tuple or an array builds `String` values itself (`cnStrSplitOnce`, `cnStrSplit`, `cnStrLines`). The same holds for the cut functions and `trim` of section 10.

### 9.3 The lint

The lint `text-index-loop` (CD-numtext-23) reports a call `s.at(i)`, `s.slice(i)` or `s.slice(i, e)` in the body of a loop `L`, outside every lambda of that body, when `i` is a name and one of these holds:

1. `L` is a range loop (`for (const i of a..<b)` and its other forms), and `i` is its counter;
2. `L` is a `while` loop, `i` is a local `let`, the body of `L` assigns `i`, and every assignment to `i` in that body is `i += 1`, `i -= 1`, `i++` or `i--`.

Canoa has no C-style `for` (SYN7), so these two forms are the index loops of TypeScript code. The message names `for (const c of s)` and `s.chars()` (STR2). It is a warning, not an error.

```canoa
fn countVowels(s: string): int {
  let n = 0
  for (const c of s) {
    if (c == 'a' || c == 'e' || c == 'i' || c == 'o' || c == 'u') {
      n += 1
    }
  }
  return n
}
```

## 10. The string functions

### 10.1 Definitions used in this section

- `S` is the scalar sequence of the receiver `s`, and `T` the sequence of the argument `t`. `|S|` is its length in scalars. `S[a..b]` is the scalars at positions `a` to `b - 1`.
- `t` **occurs at** `p` in `s` when `0 <= p <= |S| - |T|` and `S[p..p+|T|] = T`, scalar by scalar, with no normalization (STR3, STR5). An empty `t` occurs at every `p` from 0 to `|S|`.
- The **first occurrence** is the least such `p`; the **last occurrence** is the greatest.
- The **occurrences from the left** of a non-empty `t`: take the first occurrence `p1`; then the first occurrence at or after `p1 + |T|`; and so on. They never overlap.
- **White space** is the set of ECMAScript WhiteSpace and LineTerminator (STR3): U+0009, U+000A, U+000B, U+000C, U+000D, U+0020, U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF. The set is fixed by this list, not by a Unicode version (CD-numtext-24). U+0085 and U+180E are not in it.
- Every function takes exactly the arguments shown (STR3). An extra argument of TypeScript is a row of SYN14 (`typescript-forms.md`, section 13). A position in `includes`, `startsWith` and `endsWith` is CN2303 `argument-count` with the row `ts-string-position-argument`, whose fix writes `s.slice(p).includes(t)`, `s.slice(p).startsWith(t)` or `s.slice(0, p).endsWith(t)`. The limit of `split` is CN2303 with the row `ts-string-split-limit`, whose fix writes `s.split(t).slice(0, n)`. A function as the replacement of `replaceAll` is CN2121 `type-mismatch` with the row `ts-string-replace-function`, whose message names `s.split(t).join(r)`. Canoa has no regular-expression literal (`grammar.md`, section 3.10), and `std:regex` is [next] (STD4).
- A runtime function of this section works on the native code units and returns a part of its input where the target has one (STD2). A result too long for the target is a limit of G10 point 8, not a trap.

### 10.2 Search: `includes`, `startsWith`, `endsWith`

- `s.includes(t): bool` is `true` when `t` occurs in `s`.
- `s.startsWith(t): bool` is `true` when `t` occurs at 0.
- `s.endsWith(t): bool` is `true` when `t` occurs at `|S| - |T|`.

An empty `t` gives `true` for all three.

A match of a whole `t` in the native units starts and ends between scalars, because `t` holds no half pair (8.1); so the native search of UTF-8 and UTF-16 is the search by scalars. Swift's `contains` and `hasPrefix` match by canonical equivalence and by `Character`, so Swift uses runtime functions on the UTF-8 bytes (STR5).

| Case | Result | Note |
| --- | --- | --- |
| `"".includes("")` | `true` | |
| `"".includes("a")` | `false` | |
| `"a😀b".includes("😀")` | `true` | |
| `"e\u{301}".includes("e")` | `true` | native Swift `contains` gives `false` |
| `"\u{E9}".includes("e")` | `false` | no normalization |
| `"e\u{301}".startsWith("e")` | `true` | native Swift `hasPrefix` gives `false` |
| `"e\u{301}".endsWith("\u{301}")` | `true` | |
| `"😀".endsWith("")` | `true` | |

### 10.3 Cut functions

- `s.before(t): string?` is `S[0..p]` for the first occurrence `p`; `null` when `t` does not occur.
- `s.after(t): string?` is `S[p+|T|..|S|]` for the first occurrence `p`; `null` when `t` does not occur.
- `s.beforeLast(t): string?` and `s.afterLast(t): string?` are the same with the last occurrence.
- `s.stripPrefix(t): string?` is `S[|T|..|S|]` when `s.startsWith(t)`; otherwise `null`.
- `s.stripSuffix(t): string?` is `S[0..|S|-|T|]` when `s.endsWith(t)`; otherwise `null`.
- `s.splitOnce(t): [string, string]?` is `[s.before(t), s.after(t)]` for the first occurrence; `null` when `t` does not occur.

| Case | Result |
| --- | --- |
| `"k=v=w".before("=")`, `.after("=")` | `"k"`, `"v=w"` |
| `"k=v=w".beforeLast("=")`, `.afterLast("=")` | `"k=v"`, `"w"` |
| `"k=v=w".splitOnce("=")` | `["k", "v=w"]` |
| `"abc".before("x")`, `"abc".splitOnce("x")` | `null`, `null` |
| `"abc".before("")`, `"abc".after("")` | `""`, `"abc"` (first occurrence 0) |
| `"abc".beforeLast("")`, `"abc".afterLast("")` | `"abc"`, `""` (last occurrence 3) |
| `"abc".splitOnce("")` | `["", "abc"]` |
| `"".before("")`, `"".stripPrefix("")` | `""`, `""` |
| `"abc".stripPrefix("ab")`, `"abc".stripPrefix("b")` | `"c"`, `null` |
| `"abc".stripSuffix("bc")`, `"abc".stripSuffix("")` | `"a"`, `"abc"` |
| `"a😀b".after("😀")`, `"😀😀".beforeLast("😀")` | `"b"`, `"😀"` |
| `"e\u{301}x".after("e")` | `"\u{301}x"` (a cut can fall before a combining mark) |

### 10.4 `split`

`s.split(t): string[]`, `t` not empty:

1. Let `p1 .. pk` be the occurrences of `t` from the left.
2. The result has `k + 1` parts: `S[0..p1]`, `S[p1+|T|..p2]`, ..., `S[pk+|T|..|S|]`. Empty parts stay (STR3).

A `t` that is the literal `""` is the compile error `ts-string-split-empty` (CN2707). It is the own checker row of SYN14 that names `s.chars()` (STR3; `typescript-forms.md`, section 13; `diagnostics.md`, section 7.1), and it has no other code. A `t` that is empty at run time is the trap `invalid argument` (STR3, ERR2).

| Case | Result |
| --- | --- |
| `"a,,b".split(",")` | `["a", "", "b"]` |
| `",".split(",")` | `["", ""]` |
| `"".split(",")` | `[""]` |
| `"aaa".split("aa")` | `["", "a"]` (from the left, no overlap) |
| `"a😀b😀".split("😀")` | `["a", "b", ""]` |
| `"e\u{301}".split("e")` | `["", "\u{301}"]` |
| `s.split("")` | compile error `ts-string-split-empty` (CN2707), which names `s.chars()` |
| `s.split(sep)` with `sep == ""` at run time | trap `invalid argument` |

### 10.5 `lines`

`s.lines(): string[]` (STR2):

1. If `s` is empty, the result is `[]`.
2. Split `s` at each U+000A, as `split("\n")` does.
3. If `s` ends with U+000A, drop the last part (it is empty).
4. In each part, remove one U+000D at the end, when the part had a U+000A after it in `s`.

So a line ends at `\n` or at `\r\n`. A lone `\r` is not a line end and stays in the line.

| Case | Result |
| --- | --- |
| `""` | `[]` |
| `"a"` | `["a"]` |
| `"a\n"` | `["a"]` |
| `"a\n\n"` | `["a", ""]` |
| `"\n"` | `[""]` |
| `"a\r\nb"` | `["a", "b"]` |
| `"a\rb"` | `["a\rb"]` |
| `"a\r"` | `["a\r"]` |
| `"a\r\r\n"` | `["a\r"]` |
| `"😀\n\u{301}"` | `["😀", "\u{301}"]` |

This is the result of Rust `str::lines`.

### 10.6 `trim`, `trimStart`, `trimEnd`

- `s.trimStart()` removes the longest prefix of `S` whose scalars are all white space (10.1).
- `s.trimEnd()` removes the longest such suffix.
- `s.trim()` is `s.trimStart().trimEnd()`.

| Case | `trim()` |
| --- | --- |
| `""`, `" "` | `""` |
| `" \t\n a b \r\n"` | `"a b"` |
| `"\u{FEFF}\u{3000}a\u{A0}"` | `"a"` |
| `"\u{85}a"` | `"\u{85}a"` (U+0085 is not ECMAScript white space; Rust `trim` and Kotlin `trim` remove it) |
| `"\u{200B}a"` | `"\u{200B}a"` (U+200B is not white space) |
| `" 😀 "` | `"😀"` |
| `" \u{301}"` | `"\u{301}"` |

### 10.7 `replaceAll`

`s.replaceAll(t, r): string`:

1. When `t` is not empty, let `p1 .. pk` be the occurrences of `t` from the left. When `t` is empty, let them be every position from 0 to `|S|`, that is, every boundary between two scalars and both ends. With an empty `t` the matches are at the scalar boundaries. TypeScript also matches between the two UTF-16 units of a pair, so on text with a scalar above U+FFFF the result differs; the table of STD1 lists this difference.
2. The result is `S` with the part `S[pi..pi+|T|]` at each `pi` replaced by the replacement that rule 3 reads from `r`. The parts between the matches stay.
3. `r` is read from left to right. `$$` stands for one `$`, `$&` for the match, `` $` `` for the part of `S` before the match, and `$'` for the part of `S` after it; every other `$` stands for itself (STR3). This is the replacement of TypeScript for a string search.

| Case | Result |
| --- | --- |
| `"aaa".replaceAll("aa", "b")` | `"ba"` |
| `"abc".replaceAll("x", "y")` | `"abc"` |
| `"".replaceAll("", "-")` | `"-"` |
| `"ab".replaceAll("", "-")` | `"-a-b-"` |
| `"😀".replaceAll("", "-")` | `"-😀-"` (the TypeScript and Kotlin natives give `"-\ud83d-\ude00-"`) |
| `"e\u{301}".replaceAll("", "-")` | `"-e-\u{301}-"` |
| `"abc".replaceAll("b", "$&")` | `"abc"`, as in TypeScript |
| `"abc".replaceAll("b", "$$")` | `"a$c"` |
| `"abc".replaceAll("b", "$$&")` | `"a$&c"` |
| ``"abc".replaceAll("b", "[$`\|$']")`` | `"a[a\|c]c"` |
| `"abc".replaceAll("b", "$1")` | `"a$1c"` |
| ``"ab".replaceAll("", "[$`]")`` | `"[]a[a]b[ab]"` |
| `"\u{E9}".replaceAll("e", "x")` | `"\u{E9}"` (no normalization) |
| `"e\u{301}".replaceAll("e", "x")` | `"x\u{301}"` |

### 10.8 `toUpperCase`, `toLowerCase`

`s.toUpperCase()` and `s.toLowerCase()` apply the full case mappings of Unicode (`SpecialCasing.txt` and `UnicodeData.txt`) to each scalar, with no locale and no tailoring (STR3). `toLowerCase` applies the condition `Final_Sigma`: U+03A3 becomes U+03C2 when it follows a cased letter (with case-ignorable scalars between) and no cased letter follows it (with case-ignorable scalars between); otherwise it becomes U+03C3. No other condition of `SpecialCasing.txt` applies, because they all need a locale. The Unicode version is section 10.12.

| Case | Result |
| --- | --- |
| `"".toUpperCase()` | `""` |
| `"ß".toUpperCase()` | `"SS"` (the length changes) |
| `"\u{FB01}".toUpperCase()` (the ligature fi) | `"FI"` |
| `"\u{130}".toLowerCase()` | `"i\u{307}"` (two scalars) |
| `"Σ".toLowerCase()` | `"σ"` |
| `"ΑΣ".toLowerCase()` | `"ας"` (native Swift gives `"ασ"`) |
| `"ΑΣΒ".toLowerCase()` | `"ασβ"` |
| `"ΑΣ.".toLowerCase()` | `"ας."` |
| `"😀ß".toUpperCase()` | `"😀SS"` |
| `"e\u{301}".toUpperCase()` | `"E\u{301}"` |
| `"i".toUpperCase()` | `"I"` (no Turkish rule) |

### 10.9 `padStart`, `padEnd`

`s.padStart(n, f = " "): string`, with `n` an `int` and `f` a `string`:

1. If `n <= |S|` or `f` is empty, the result is `s`.
2. Let `m = n - |S|`. Let `F` be the scalars of `f` repeated, cut to its first `m` scalars.
3. The result is `F` followed by `S`.

`s.padEnd(n, f = " ")` is the same with `S` followed by `F`. Both count scalars (STR3).

| Case | Result |
| --- | --- |
| `"abc".padStart(6, "12")` | `"121abc"` |
| `"abc".padEnd(6, "12")` | `"abc121"` |
| `"abc".padStart(2)`, `"abc".padStart(-1)` | `"abc"` |
| `"a".padStart(3, "")` | `"a"` |
| `"".padStart(2)` | `"  "` |
| `"😀".padStart(3, "ab")` | `"ab😀"` (TypeScript gives `"a😀"`) |
| `"a".padStart(3, "😀")` | `"😀😀a"` |
| `"e\u{301}".padStart(3, "x")` | `"xe\u{301}"` (the accent counts) |

### 10.10 `repeat`

`s.repeat(n): string`, with `n` an `int`:

1. If `n < 0`, trap `invalid argument` (STR3, ERR2).
2. The result is `n` copies of `s`, one after another. `n == 0` and `s == ""` give `""`, whatever the size of `n`.

| Case | Result |
| --- | --- |
| `"ab".repeat(0)` | `""` |
| `"ab".repeat(3)` | `"ababab"` |
| `"".repeat(9007199254740991)` | `""` |
| `"😀".repeat(2)` | `"😀😀"` |
| `"a".repeat(-1)` | trap `invalid argument` |

### 10.11 `join`

`xs.join(sep = ","): string` takes a receiver whose element type is `Joinable`: `string`, `char`, `bool` or a number type (`prelude-and-std.md`, CD-prelude-18). The result is the text of each element at the top level (STR7, section 13) in order, with `sep` between two neighbours.

| Case | Result |
| --- | --- |
| `[].join(",")` | `""` |
| `["a"].join(",")` | `"a"` |
| `["a", "", "b"].join("-")` | `"a--b"` |
| `["a", "b"].join("")` | `"ab"` |
| `["a", "b"].join()` | `"a,b"` |
| `[1.0, 0.5, -0.0].join(" ")` | `"1 0.5 0"` |
| `['a', '😀'].join("")` | `"a😀"` |

### 10.12 The Unicode version

The Unicode version of this specification is **15.0** (CD-numtext-26). It is the oldest Unicode version of the runtime floors of TGT2 to TGT5, which the table below gives. G10 point 4 names this version: `toUpperCase` and `toLowerCase` of a scalar that Unicode assigned after 15.0, or whose mapping changed after 15.0, may differ between targets. Every other function of this chapter uses no Unicode table: the white space of 10.1 is a fixed list, and every search and order is by scalar.

| Runtime | Floor | Unicode of the floor |
| --- | --- | --- |
| Node | 24 (TGT2) | newer than 15.0 |
| Bun | 1.4 (TGT2) | newer than 15.0 |
| Deno and browsers | a version that runs ES2025 (TGT2) | not measured; this chapter states a version only from a measurement |
| JVM | JDK 21 (TGT5) | 15.0 |
| Android | API 34, ICU 72 (TGT5) | 15.0; lab L9 runs the tables of STR3 on this floor before the release (NUM5) |
| Swift on Linux | 6.2 (TGT4) | 15.0 or newer |
| Swift on Apple systems | macOS 15, iOS 18, tvOS 18 and visionOS 2 (TGT4) | 15.0 or newer |
| Rust | 1.98 (TGT3) | newer than 15.0 |

On Apple systems the Swift standard library is part of the system, so its Unicode tables are those of the oldest supported version of each system, not those of the compiler. TGT4 fixes these floors, and their tables are Unicode 15.0 or newer. watchOS is not supported (TGT4).

The conformance suite uses for case mapping only scalars whose mappings are the same in Unicode 15.0 and in the newest version of the runtimes of the table.

### 10.13 The mapping of each function

"native" means the native call shown; a runtime function name means the helper of section 14. A cell "native when ..." names the condition that the emitter tests at compile time; otherwise the helper is printed.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `s.includes(t)` | `s.includes(t)` | `s.contains(t)` | `cnStrIncludes(s, t)` | `s.contains(t)` |
| `s.startsWith(t)` | `s.startsWith(t)` | `s.starts_with(t)` | `cnStrStartsWith(s, t)` | `s.startsWith(t)` |
| `s.endsWith(t)` | `s.endsWith(t)` | `s.ends_with(t)` | `cnStrEndsWith(s, t)` | `s.endsWith(t)` |
| `s.before(t)` and the other cut functions | `cn_strBefore(s, t)` (and `cn_strAfter`, `cn_strBeforeLast`, `cn_strAfterLast`, `cn_strStripPrefix`, `cn_strStripSuffix`, `cn_strSplitOnce`) | `s.split_once(t).map(\|(cn_v, _)\| cn_v)`; `after`: `.map(\|(_, cn_v)\| cn_v)`; `beforeLast`, `afterLast`: `s.rsplit_once(t)` with the same maps; `s.strip_prefix(t)`; `s.strip_suffix(t)`; `splitOnce`: `s.split_once(t)` | `cnStrBefore(s, t)` and so on | `cnStrBefore(s, t)` and so on |
| `s.split(t)` | native `s.split(t)` when `t` is a non-empty literal; else `cn_strSplit(s, t)` | native `s.split(t).map(String::from).collect::<Vec<String>>()` when `t` is a non-empty literal; else `cn_rt::str_split(s, t)` | `cnStrSplit(s, t)` | `cnStrSplit(s, t)` |
| `s.lines()` | `cn_strLines(s)` | `s.lines().map(String::from).collect::<Vec<String>>()` | `cnStrLines(s)` | `cnStrLines(s)` |
| `s.trim()`, `s.trimStart()`, `s.trimEnd()` | `s.trim()`, `s.trimStart()`, `s.trimEnd()` | `cn_rt::str_trim(s)`, `cn_rt::str_trim_start(s)`, `cn_rt::str_trim_end(s)` | `cnStrTrim(s)`, `cnStrTrimStart(s)`, `cnStrTrimEnd(s)` | `cnStrTrim(s)`, `cnStrTrimStart(s)`, `cnStrTrimEnd(s)` |
| `s.replaceAll(t, r)` | native `s.replaceAll(t, r)` when `t` is a non-empty literal; else `cn_strReplaceAll(s, t, r)` | native `s.replace(t, r)` when `r` is a literal with no `$`; else `cn_rt::str_replace_all(s, t, r)` | `cnStrReplaceAll(s, t, r)` | native `s.replace(t, r)` when `t` is a non-empty literal and `r` is a literal with no `$`; else `cnStrReplaceAll(s, t, r)` |
| `s.toUpperCase()` | `s.toUpperCase()` | `s.to_uppercase()` | `s.uppercased()` | `s.uppercase()` |
| `s.toLowerCase()` | `s.toLowerCase()` | `s.to_lowercase()` | `cnStrLower(s)` | `s.lowercase()` |
| `s.padStart(n, f)` | `cn_strPadStart(s, n, f)` | `cn_rt::str_pad_start(s, n, f)` | `cnStrPadStart(s, n, f)` | `cnStrPadStart(s, n, f)` |
| `s.padEnd(n, f)` | `cn_strPadEnd(s, n, f)` | `cn_rt::str_pad_end(s, n, f)` | `cnStrPadEnd(s, n, f)` | `cnStrPadEnd(s, n, f)` |
| `s.repeat(n)` | `s.repeat(n)` when `n` is a literal `>= 0`; else `((cn_t = n) < 0 ? cn_argTrap() : s.repeat(cn_t))` | `cn_rt::str_repeat(s, n)` | `cnStrRepeat(s, n)` | `cnStrRepeat(s, n)` |
| `xs.join(sep)`, `string[]` | `xs.join(sep)` | `xs.join(sep)` | `xs.joined(separator: sep)` | `xs.joinToString(sep)` |
| `xs.join(sep)`, other `Joinable` | `xs.join(sep)`; for `char[]`: `cn_joinChars(xs, sep)` | `cn_rt::join(&xs, sep)` | `cnJoin(xs, sep)` | `cnJoin(xs, sep)`; for `char[]`: `cnJoinChars(xs, sep)` |

Notes:

- The native TypeScript `trim` uses the ECMAScript set; the native `toUpperCase` and `toLowerCase` are full, with no locale, with `Final_Sigma`. Kotlin `uppercase()` and `lowercase()` use `Locale.ROOT` and the JDK applies `Final_Sigma`; Rust applies it too. Swift `lowercased()` does not (STR3; checked: `"ΑΣ".lowercased()` is `"ασ"`).
- `cn_strPadStart` and `cn_strPadEnd` call the native function when neither `s` nor `f` holds a surrogate; otherwise they count scalars.
- `cn_strReplaceAll` calls the native `s.replaceAll(t, r)` when `t` is not empty, because the native search by units equals the search by scalars (10.2) and the native replacement reads the four patterns of rule 3 of 10.7. For an empty `t` it inserts at the scalar boundaries and reads the four patterns at each boundary. `cn_rt::str_replace_all` and the `cnStrReplaceAll` of Swift and of Kotlin read the four patterns from left to right. Rust `str::replace` and Kotlin `String.replace(String, String)` insert their argument as it is, so they serve only an `r` with no `$`. With an empty pattern Rust `str::replace` inserts at `char` boundaries, as 10.7 says. The Kotlin native also needs a non-empty `t`, because with an empty pattern it inserts between the two units of a pair.
- `cn_joinChars`, `cn_rt::join`, `cnJoin` and `cnJoinChars` append the text of each element by section 13 (the top-level text; for a `float` the routine of 7.2) and `sep` between them. The native `join` of TypeScript gives the same text for `string`, `bool` and the numbers held in a `number` or a `bigint`, because ECMAScript `String(x)` is NUM5; it gives digits for a `char`, which is a `number` there, so `char[]` uses the helper. On Kotlin a `char[]` and an `i32[]` have the same type, `CnIntList` (TGT5), so an overload of `cnJoin` cannot tell them apart; a `char[]` uses `cnJoinChars`.
- `cn_rt::str_repeat`, `cnStrRepeat`: trap for `n < 0`; return `""` for an empty `s`; otherwise the native repeat (`str::repeat`, `String(repeating:count:)`, `String.repeat`) with `n` converted to the native size type. An `n` that does not fit that type is the limit of G10 point 8.
- `s.lines()`: Rust uses the native `str::lines`, collected, because its result is the rule of 10.5. TypeScript and Swift have no such function, so they use a runtime function. Kotlin uses `cnStrLines` and never uses `lines()` or `lineSequence()`: they also end a line at a lone `\r`, keep an empty last line after a final `\n`, and give `[""]` for an empty text (STR2).
- The result of `split` and `lines` is a new `string[]`: a `string[]` in TypeScript, `Vec<String>` in Rust (TGT3), `[String]` in Swift, and the `MutableList<String>` (`ArrayList`) of TGT5 in Kotlin. The native Kotlin `split` gives a read-only `List<String>`, so Kotlin always calls `cnStrSplit`, which builds the `ArrayList` itself. A `split` whose list is only iterated, indexed and measured keeps its parts as views of the text on Rust (`cn_rt::Parts` or the iterator, `../targets/rust.md`, row 131); a part becomes a new `string` where it escapes, so the program sees the same values.

## 11. Templates, builders, append forms and `TextWriter`

### 11.1 Templates

A template `` `text ${e} text` `` is a sequence of **parts**: literal texts and holes. A hole takes a value of any `Display` type and writes its text (STR7, section 13). The holes are evaluated from left to right, each one time (VAL12).

`string(x)` has the text of the template `` `${x}` ``. In append position it writes the part of `x` (the table below). As a value it prints the row `string.construct` of the intrinsic table of each target chapter. For a number or a `char` that row gives the template literal `` `${x}` `` on TypeScript (`String.fromCodePoint(c)` for a `char`), the value form of a template with one hole on Rust, and the text calls of sections 7.1, 7.2 and 8.4 on Swift and Kotlin (`String(x)`, `x.toString()`, `cnFloatText(x)`, `String(Character(c))`, `cnCharText(c)`).

`a + b` on two strings is the template `` `${a}${b}` ``, and a chain `a + b + c` of `string` operands is one template with three holes (CD-numtext-27). `+` never converts: `"n=" + 1` is a compile error that names `` `n=${1}` `` (NUM6).

A template compiles to the fastest native text building of the target (STR4):

| | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| The template as a value | a template literal | `{ let mut cn_s = String::with_capacity(c); <parts into cn_s>; cn_s }` | a string literal with interpolation, `"text \(e) text"`, when every hole is a `string` or an `int`, whose text in interpolation is the Canoa text, and row 18 of `../toolchain/ir.md`, section 11.4, leaves the template a value; otherwise `legalize` makes statements: `var cn_w = CnWriter(capacity: c)`, `<parts into cn_w>`, then the value `cn_w.finish()` (`cn_w` is a temporary with a number, section 1.1) | `StringBuilder(c)<parts as .append calls>.toString()`; `cnText(c)` starts the chain when each part is a text or a variable (`../targets/kotlin.md`, section 7.9, rule 1) |
| The template in append position, into `out` | (no append position) | `<parts into out>` | `<parts into out>` | `out<parts as .append calls>` |

`c` is the length in bytes (Rust, Swift) or units (Kotlin) of the literal parts plus 16 for each hole; it is a hint and not normative. A template with no hole is a string literal. A Kotlin string template and Rust `format!` are never printed (STR4).

How each part is written:

| Part | TypeScript (inside the template literal) | Rust, into `out: &mut String` | Swift, into `out: inout CnWriter` | Kotlin, into `out: StringBuilder` |
| --- | --- | --- | --- | --- |
| literal text | the text, with the escapes of 8.3 | `out.push_str("text")` | `out.write("text")` | `.append("text")` |
| `string` | `${e}` | `out.push_str(&e)` (or `e` when it is a `&str`) | `out.write(e)` | `.append(e)` |
| `char` | `${String.fromCodePoint(e)}` | `out.push(e)` | `out.write(e)` | `.appendCodePoint(e)` |
| `bool` | `${e}` | `out.push_str(if e { "true" } else { "false" })` | `out.write(e ? "true" : "false")` | `.append(e)` |
| `int`, `i8` to `u32` | `${e}` | `cn_rt::write_int(out, e)` for `int`; `cn_rt::write_int(out, e as i64)` for `i8` to `u32` | `out.write(e)` for `int`; `out.write(Int(e))` for `i8` to `u32` | `.append(e)`; `UByte`, `UShort`, `UInt`: `.append(e.toLong())` |
| `i64`, `u64` | `${e}` | `cn_rt::write_int(out, e)`, `cn_rt::write_uint(out, e)` | `out.write(e)` | `.append(e)`; `ULong`: `.append(e.toString())` |
| `float`, `f32` | `${e}` | `cn_rt::write_float(out, e)` for `float`; `cn_rt::write_float(out, e as f64)` for `f32` | `cnWriteFloat(&out, e)` for `float`; `cnWriteFloat(&out, Double(e))` for `f32` | `.also { cn_o -> cnAppendFloat(cn_o, e) }`, with `e.toDouble()` for `f32`; in a statement: `cnAppendFloat(out, e)` (`e.toDouble()` for `f32`) |
| `T?`, where `T` is a number, `bool`, `char` or `string` | `${e ?? "null"}` when the text of `T` is its TypeScript text; else `${e === undefined ? "null" : <the hole of T>}` (a Canoa `null` is `undefined`: TGT2, `null` rules 1 and 2) | `match e { Some(cn_v) => <the hole of cn_v>, None => out.push_str("null") }` | `if let cn_v = e { <the hole of cn_v> } else { out.write("null") }` | `.also { cn_o -> val cn_v = e; if (cn_v == null) cn_o.append("null") else <the hole of cn_v into cn_o> }` |
| a call of a Canoa `fn` that returns `string` | `${f(args)}` | `cn_f_into(out, args)` (11.3) | `cn_f_into(&out, args)` | `.also { cn_o -> cn_f_into(cn_o, args) }`; in a statement: `cn_f_into(out, args)` |
| `x.toFixed(d)` | `${x.toFixed(d)}` (with the test of 7.3) | `cn_rt::to_fixed(out, x, d)` | `cnWriteFixed(&out, x, d)` | `.also { cn_o -> cnAppendFixed(cn_o, x, d) }` |
| `xs.join(sep)` | `${xs.join(sep)}` | a loop over `xs` that writes each element and `sep` between them | the same | the same |
| a template | its parts, flattened | its parts | its parts | its parts |
| any other `Display` value | `${cn_show_<T>(e)}` | `cn_show_<T>_into(out, &e)` | `cn_show_<T>_into(&out, e)` | `.also { cn_o -> cn_show_<T>_into(cn_o, e) }` |

- A conversion to the parameter type of a runtime function or method (`e as i64`, `Int(e)`, `e.toDouble()`) stands only where the native type of the operand differs from that type (section 6, rule 8). kotlinc reports a conversion to the same type as redundant, and `-Werror` makes that an error (`../targets/kotlin.md`, section 7.9, rule 3).
- On Kotlin the emitter breaks the chain of `.append` calls into statements (`out.append(..); cnAppendFloat(out, e); out.append(..)`) whenever a part is not one `.append` call; the `.also { }` forms above are used only when the template is an expression that must stay one expression. Both give the same text.
- A hole `float(n)` of an `int` is written as the hole `n`, which has the same text, on every target (`../toolchain/ir.md`, section 10.2.9, rule 2).
- `cn_v` and `cn_o` carry the reserved prefix (1.1), so a builder named `v` or a lambda parameter named `it` keeps its meaning inside these forms.
- **Text items** (CD-numtext-28). For each `Display` type that is an array, a tuple, an optional, a `Set`, a `Map`, a record (inline records included) or an enum, lowering derives one text item (TOOL2): the item of a named type exists used or not, and the item of another type exists when a node needs it (`../toolchain/ir.md`, section 8.1). It is named `cn_show_<T>` for a named type `T`, and `cn_show_<n>` for a type that no module declares. `n` is the number that lowering gives the item in its file, from 1, in the order of the first need (TOOL12; `../toolchain/ir.md`, section 8.2, CD-ir-9). In the row "any other `Display` value", `<T>` is the name of the type or its number. `Error` and `Headers` have their text functions in the runtime (`../toolchain/ir.md`, section 8.1, rule 4), and a hole of one of these types calls that function. The item writes the text of section 13 at the top level and returns `string` on every target (`function cn_show_<T>(x: T): string` in TypeScript). Like every function that returns `string` (STR4, 11.3), it has the append form `cn_show_<T>_into` on Rust, Swift and Kotlin, which appends to the buffer of its caller (CD-ir-38). The item itself is the plain form of ROAD rule 4. A nested value is written by the text item of its own type, through its append form on Rust, Swift and Kotlin, with the nested rules of section 13 for `string` and `char`. A raw-value enum with `string` raw values also has an inner text item `cn_inner_<T>`, next to the type, used or not. Its body returns the quoted raw value as a literal. A nested value of such an enum is written by this item, through its append form on Rust, Swift and Kotlin (STR7). An optional of a `string`, a `char`, such an enum or a type parameter has an inner text item `cn_inner_<n>` when a hidden argument needs it (`../toolchain/ir.md`, section 8.3.3). An optional of a type other than a number, `bool`, `char` or `string` is written by the row "any other `Display` value", with the text item of the optional type (`../toolchain/ir.md`, section 10.2.9, rule 2). In the tables of 11.1, `out` stands for the buffer: a builder, `cn_out`, `cn_s<n>`, `cn_w<n>`, `cn_o` or a `TextWriter`.

### 11.2 Builders

A local string that is only appended to is emitted as a builder on Rust, Swift and Kotlin, and stays a `+=` in TypeScript (STR4). A `let` variable `s` of type `string` is a **builder** when all of these hold (CD-numtext-29):

1. `s` is declared with `let` in the body of a function or a lambda, not at the top level of a module.
2. After its declaration, every write of `s` is `s += e`, where `e` is a `string`. A plain `s = e` makes `s` an ordinary variable.
3. `s` is not captured by a lambda.
4. `s` is never passed with `&`.
5. No `s += e` can run after a read of `s` (a read is any use other than the left side of `+=`). Lowering tests this on the control-flow graph (`../toolchain/ir.md`, section 10.2.9, rule 5): no `+=` on `s` is reachable from a read of `s`. So a loop that appends and reads `s` in the body does not make a builder.

| | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `let s = init` | `let s = init;` | `let mut s = String::new();`, then the parts of `init` into `s` (11.1) | `var s = CnWriter()`, then the parts of `init` into `s` | `val s = StringBuilder()`, then the parts of `init` into `s` |
| `s += e` | `s += e;` | the parts of `e` into `s` (11.1) | the parts of `e` into `s` | the parts of `e` into `s` |
| a read of `s` | `s` | `s` (a Rust builder is a `String`) | `s.toString()`; a read with the store mark `move` (the last use of `s`): `s.finish()` | `s.toString()` |

Each read of a builder is printed by the last row. No `+=` can run after a read (condition 5), so every read sees the whole text. A builder whose only read is `return s` converts its buffer one time; a builder with two reads converts it two times, and both give the same text.

The right side of `s += e` is an append position (11.3): a template is pushed part by part, and a call of a Canoa `fn` uses its append form; a part that leaves moves out first (11.3).

A `String` of Rust and of Swift can grow where it is. So an append to a string that is no builder does not build the text again on these two targets: for a local or a field of a local that `e` does not name, `p += e` and `p = p + e` print the parts of `e` into `p` on Rust, and `p += e` on Swift. On Rust `e` may also name another field of that local, as in `self.out += self.name`, because Rust borrows two fields apart. A string that is read between two appends, an `&` parameter and a field of a record are such places. On Kotlin, where a string never changes, each append of these builds a new string (CD-numtext-37).

A string of module state, a top-level `let` or a `string` field of the record that it holds, grows in its cell on Rust, Swift and Kotlin; Kotlin keeps a buffer in the cell (`../targets/kotlin.md`, section 5.7). Each part of `e` that runs code, reads module state or can trap is ready before the append.

The builder exists only for speed; its plain form is a plain string, and the plain form lands first (STR4, ROAD rule 4).

### 11.3 Append forms

Every `fn` that Canoa emits and that returns `string`, methods included, is emitted on Rust, Swift and Kotlin in two forms (STR4):

- the **plain form** `name(args): string`;
- the **append form**, which appends the result to a buffer of its caller:

| Rust | Swift | Kotlin |
| --- | --- | --- |
| `fn cn_name_into(cn_out: &mut String, args)` | `func cn_name_into(_ cn_out: inout CnWriter, args)` | `fun cn_name_into(cn_out: StringBuilder, args)` |

The buffer parameter is the made name `Out` of the IR, spelled `cn_out` (`../toolchain/ir.md`, sections 4.1 and 12.5), so it never meets a user parameter named `out`. A method `T.name` has the append form `cn_name_into` as a method of the same type. The name carries the reserved prefix of ID3, so it never collides with a user name (STR4, MOD5).

**The body of the append form** (CD-numtext-30):

- **Form A, the copied body.** The body is in form A when one of these holds:
  1. every `return e` of the body returns a template or a string literal;
  2. every `return` of the body is `return s` for one builder local `s` (11.2) whose declaration is not inside a loop, and `s` has no other read.

  The append form has the same body with these changes. In case 1, each `return e` becomes "the parts of `e` into `cn_out`", then `return`. In case 2, `s` becomes `cn_out` itself: `let s = init` becomes "the parts of `init` into `cn_out`", `s += e` becomes "the parts of `e` into `cn_out`", and `return s` becomes `return`. Every other statement stays. A `return` inside a lambda of the body belongs to the lambda and does not count. A body that mixes the two cases (a builder that is returned on one path and a literal on another) is in form B: the appends to the builder would already be in `cn_out` when the literal is returned.

  A `return` inside an expression, `a ?? return e` (ERR1), is a `return` of the body. It counts for case 1 and case 2 like a `return` statement. In the copied body it becomes a statement before its case changes it: `if (a == null) { return e }` stands before the statement that holds it, and that statement then reads `a`, which the test proves is not `null`. A temporary holds `a` first when `a` is not a simple operand. The parts of the statement that must run before `a` move into temporaries before the test, so the order of VAL12 holds (`../toolchain/ir.md`, sections 9.2 and 9.3). This is the split that `legalize` writes for TypeScript and Swift (TGT7, row 2). The plain form keeps `?? return`. The appends that the cases make are append positions, so the paragraph **Parts that leave** applies to them. This also covers a `return` in a block arm of a `match` value.
- **Form B, the wrapper.** Otherwise the append form calls the plain form and appends its result: `cn_out.push_str(&name(args))`, `cn_out.write(name(args))`, `cn_out.append(name(args))`.

A body is in form A only by its own text; a caller never needs a fact about the body of the callee (MOD7). A function in form A whose body would write part of the text and then trap leaves that part in the buffer of the caller; this is point 5 of G10 (the content of a place whose change was in progress when a trap unwound).

**Append position.** A call uses the append form when it is in append position (STR4):

- a hole of a template that is itself written into a buffer (a template in append position, a template as a value on Rust, Swift and Kotlin);
- the right side of `+=` on a builder;
- the argument of `w.write` on a `TextWriter`.

A call of a function value, of an `extern fn` or of an `async fn` in append position uses the plain form and appends its result (STR4). `xs.map(f).join(sep)` in append position is a loop over `xs` that appends `sep` and the text of `f(x)`, with `f` called in append position when it is a Canoa `fn` (STR4).

**Parts that leave** (CD-numtext-36). On Rust, Swift and Kotlin a template in append position is written into the buffer part by part. When a part leaves (`?? return`, `?? break`, `?? continue`, `try`, or a `match` value with a block arm), the parts before it are already in the buffer. The plain form builds the whole text first, so it writes nothing. So lowering moves each such part out of a template in append position, before its statement, with the split above. It does this in every function and on every target (`../toolchain/ir.md`, section 10.2.9, rule 3). The rule holds for the right side of `+=` on a builder, for the argument of `w.write`, and for each append of an append form, the appends that come from the change of a `return` included. For example, `` html += `<li>${u.name ?? continue}</li>` `` writes `<li>` only when `u.name` is not `null`. A part that traps is not moved (G10, point 5).

A `public` function exports the plain form only (STR4). The append form is `pub(crate)` in Rust and `internal` in Swift and Kotlin.

```canoa
fn row(name: string, count: int): string {
  return `<li>${name}: ${count}</li>`
}

export fn list(items: [string, int][]): string {
  let html = "<ul>"
  for (const [name, count] of items) {
    html += row(name, count)
  }
  html += "</ul>"
  return html
}
```

Here `html` is a builder; `html += row(name, count)` calls `cn_row_into(&mut html, name, count)` in Rust. `row` is in form A: its append form pushes `<li>`, the name, `: `, the count and `</li>` into the buffer of `list`. `list` is in form A too.

`` fn row(u: User): string { const name = u.name ?? return ""; return `<li>${name}</li>` } `` is in form A. Its append form returns at once when `u.name` is `null`. Otherwise it appends `<li>`, the name and `</li>` to the buffer of its caller.

### 11.4 `TextWriter`

`TextWriter` is a value with a buffer, for text built across functions (STR4). A copy copies the buffer; it is changed through `&` (VAL6). The members are `TextWriter()`, `w.write(text)` and `w.toString()` (`prelude-and-std.md`, section 14).

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| the type | `CnTextWriter` | `String` | `CnWriter` | `StringBuilder` |
| `TextWriter()` | `cn_writer()` | `String::new()` | `CnWriter()` | `StringBuilder()` |
| `w.write(e)` | `cn_append(w, e);` | the parts of `e` into `w` | the parts of `e` into `w` | the parts of `e` into `w` |
| `w.toString()` | `cn_written(w)` | `w.clone()`; at the last use of `w`: `w` (a move) | `w.toString()` (a copy); with the mark `consuming` (the last use of `w`): `(consume w).finish()`, which releases the parts of the buffer while it writes the `String` (STR4) | `w.toString()` (a copy) |
| a copy `const w2 = w` | `cn_writer(w)` | `w.clone()` | `w` (a value type; the buffer is copied on write) | `StringBuilder(w)` |
| an `&w` parameter | the object itself | `&mut String` | `inout CnWriter` | the object itself |

The argument of `w.write` is an append position (11.3). A template there is pushed part by part, with no temporary string (STR4).

### 11.5 `CnWriter` (Swift)

`CnWriter` is the byte writer of the Swift runtime (STR4). It is a struct that owns a growable buffer of UTF-8 bytes in raw memory and copies it on write when it is shared.

- `init()` and `init(capacity: Int)` make an empty writer; the capacity is a hint in bytes.
- `write(_ s: String)` and `write(_ s: Substring)` copy the UTF-8 bytes of `s` (through `withUTF8` on the contiguous storage).
- `write(_ c: Unicode.Scalar)` writes the UTF-8 encoding of `c`.
- `write(_ n: Int)`, `write(_ n: Int64)`, `write(_ n: UInt64)` write the decimal digits (7.1) without an intermediate `String`.
- `consuming func finish() -> String` builds one `String` from the bytes with `String(unsafeUninitializedCapacity:initializingUTF8With:)` and ends the writer; a template as a value (11.1) calls it one time, at its end. A buffer above 1 MiB that no other writer shares goes into the `String` part by part, from its end, and each part is released at once, so a long text does not stand in memory two times. `toString() -> String` builds the same `String` and leaves the writer as it was; a read of a builder (11.2) and `w.toString()` of a `TextWriter` (11.4) call it. A read that ends the writer calls `finish()` in place of `toString()`: a read of a builder with the store mark `move`, and `w.toString()` with the mark `consuming`. These marks stand only on the last use of the writer (`values-and-ownership.md`, section 9.2; `../toolchain/ir.md`, section 11.4, row 18). The bytes are valid UTF-8, because every write writes whole scalars.

### 11.6 The flattening read of TypeScript

A JavaScript engine can hold a string built with `+=` as a tree of pieces (a rope). Encoding such a string to UTF-8 is slow on some engines until the tree is flattened. The TypeScript runtime reads one character of a string before it encodes the string to bytes (STR4):

```ts
let cn_flat = 0;
function cn_utf8Encode(s: string): Uint8Array {
  cn_flat ^= s.charCodeAt(0);   // flattens a rope; the kept result keeps the read
  return cn_encoder.encode(s);
}
```

The runtime cannot know whether a string was a builder in Canoa, so it reads one character of every string before it encodes it (STR4). An engine drops a read whose result is not used, so the runtime keeps the result in `cn_flat`. For an empty string `charCodeAt(0)` is NaN, and `^` turns it into 0, so the form needs no length test. `cn_encoder` is one `TextEncoder` of the runtime. `cn_utf8Encode` serves `s.bytes()`, `print` and every `std` function that writes text as bytes.

## 12. `Bytes`

`Bytes` is an immutable sequence of `u8`, stored as the native byte buffer (STR6). It is a shared type (VAL3); it is `Equatable` and `Json`, and not `Hashable`, `Comparable` or `Display` (TYP7). `u8[]` stays an ordinary array (STR6). The members and their signatures are in `prelude-and-std.md`, section 7. Builders, Base64 and hex functions are `std:bytes` [next] (STR6).

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| the type | `Uint8Array` | `Vec<u8>` | `[UInt8]` | `ByteArray` |
| `Bytes.from(xs)` | `Uint8Array.from(xs)` | `xs.to_vec()`; `xs` at the last use of an owned `xs` | `xs` | `cnBytesFrom(xs)` |
| `b.toArray()` | `Array.from(b)` | `b.to_vec()`; `b` at the last use of an owned `b` | `b` | `cnBytesToArray(b)` |
| `b.length` | `b.length` | `(b.len() as i64)` | `b.count` | `b.size.toLong()` |
| `b[i]` | section 6.6 | section 6.6 | section 6.6 | section 6.6 |
| `b.slice(a, e)` | `b.slice(a, e)` | `cn_rt::bytes_slice(&b, a, e)` | `cnBytesSlice(b, a, e)` | `cnBytesSlice(b, a, e)` |
| `a == b` | `cn_bytesEq(a, b)` | `(a == b)` | `(a == b)` | `a.contentEquals(b)` |
| `s.bytes()` | `cn_utf8Encode(s)` (11.6) | `s.as_bytes().to_vec()`; `s.into_bytes()` at the last use of an owned `s` (8.6) | `Array(s.utf8)` | `s.encodeToByteArray()` |
| `string.fromUtf8(b)` | `cn_utf8Decode(b)` | `std::str::from_utf8(&b).ok().map(str::to_owned)` | `cnUtf8Decode(b)` | `cnUtf8Decode(b)` |

- `b.slice(start = 0, end?)` (`prelude-and-std.md`, section 7). TypeScript prints the native call with the arguments as written. The other targets print a left-out start as `0` and a left-out end as MAX, each an `int` literal of section 2.4 (`0i64` and `9007199254740991i64` on Rust). An end of type `int?` is printed as `e ?? MAX`, as for a string (section 9.2). A `null` end and an end of MAX both mean the end of the bytes (CD-numtext-21).
- `b.slice(a, e)` resolves `a` and `e` by the rules of array `slice` (negative from the end, clamped; `prelude-and-std.md`, section 8.2), counted in bytes. The native `Uint8Array.prototype.slice` has these rules and copies. The other runtimes resolve and then copy (`b[a..e].to_vec()`, `Array(b[a..<e])`, `b.copyOfRange(a, e)`).
- `Bytes` is immutable, so no generated code writes into the buffer. A Swift `[UInt8]` and a TypeScript `Uint8Array` can be shared without a copy for this reason.
- `cnBytesFrom` and `cnBytesToArray` convert between `ByteArray` and the native type of `u8[]` (TGT5), whose elements are `UByte`, one element at a time.
- `cn_bytesEq` compares the lengths, then the bytes in a loop.

**`string.fromUtf8(b)`** gives the text whose UTF-8 encoding is `b`, or `null` when `b` is not well-formed UTF-8 in the sense of Unicode, Table 3-7: no overlong form, no surrogate (`ED A0 80` to `ED BF BF`), no value above U+10FFFF, no cut sequence, no lone continuation byte. A byte order mark at the start stays in the text as U+FEFF (`prelude-and-std.md`, CD-prelude-13).

- `cn_utf8Decode` (TypeScript): `new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })`, made once; `decode(b)` in a `try`; an exception gives `undefined`.
- `cnUtf8Decode` (Kotlin): `Charsets.UTF_8.newDecoder()` with `CodingErrorAction.REPORT` for malformed and unmappable input; `decode(ByteBuffer.wrap(b)).toString()` in a `try`; a `CharacterCodingException` gives `null`. The JDK decoder keeps a byte order mark.
- `cnUtf8Decode` (Swift): `String(validating: b, as: UTF8.self)` where the system has it (an `#available` test). Every floor of TGT4 has it: Swift 6.2 on Linux, and macOS 15, iOS 18, tvOS 18 and visionOS 2, which ship the standard library of Swift 6 (checked with Swift 6.4 on Linux). On an older Apple system, below these floors, the runtime decodes with `Unicode.UTF8.decode` in a loop and returns `nil` at the first `.error`. The runtime keeps the `#available` test and this loop because it compiles into the user's module under the deployment target of the user's project, and TGT1 does not let generated code rely on that setting (ruling R1-046). Both check Table 3-7 and keep a byte order mark (CD-numtext-35).
- Rust `str::from_utf8` checks Table 3-7 and keeps a byte order mark.

| Bytes | `string.fromUtf8` |
| --- | --- |
| (empty) | `""` |
| `61 62` | `"ab"` |
| `00` | `"\u{0}"` |
| `EF BB BF 61` | `"\u{FEFF}a"` (the mark stays) |
| `F0 9F 98 80` | `"😀"` |
| `65 CC 81` | `"e\u{301}"` |
| `C0 80`, `E0 80 80` (overlong) | `null` |
| `ED A0 80` (a surrogate) | `null` |
| `F4 90 80 80` (above U+10FFFF) | `null` |
| `E2 82` (cut) | `null` |
| `80`, `61 FF` | `null` |

## 13. The text of a value, and `print`

### 13.1 The text of a value

`print`, a template hole, `string(x)`, `join` and the message of `assertEqual` write this text (STR7). The text of a value `v` at a **level** (top or nested) is:

| Type of `v` | Top level | Nested (inside another value) |
| --- | --- | --- |
| `int`, fixed-width whole number | decimal digits (7.1) | the same |
| `float`, `f32` | section 7.2 | the same |
| `bool` | `true`, `false` | the same |
| `null` (a `T?` that holds no value) | `null` | the same |
| `T?` that holds `x` | the text of `x` at the same level (STR7) | the same |
| `string` | the text itself | `"`, the text with the escapes below, `"` |
| `char` | the scalar itself | `"`, the scalar with the escapes below, `"` |
| `T[]`, tuple | `[`, the elements nested, separated by `, `, `]`; `[]` when empty | the same |
| `Set<T>` | `Set [`, the elements nested in iteration order, separated by `, `, `]`; `Set []` when empty | the same |
| `Map<K, V>` | `Map { `, then for each entry in iteration order the key nested, `: `, the value nested, separated by `, `, then ` }`; `Map {}` when empty | the same |
| record | `{ `, then for each field in the order of the type (TYP2) its Canoa name, `: `, its value nested, separated by `, `, then ` }`; `{}` when there is no field | the same |
| enum variant without payload | its name | the same |
| enum variant with payload | its name, `(`, the payload values nested in order, separated by `, `, `)` | the same |
| raw-value enum | the text of its raw value at the same level (STR7) | the same: a `string` raw value is in quotes |
| `Error` (ERR5) | the text of ECMAScript `Error.prototype.toString`: `name: message`; the name alone when the message is empty; the message alone when the name is empty | the same, with no quotes (STR7) |
| `Headers` (STD4) | `Headers { `, then for each field in insertion order the name nested, `: `, the value nested, separated by `, `, then ` }`; `Headers {}` when empty (STR7) | the same |

Generic code writes the same text. A value of a type parameter has the text of its type argument at its level, because `Display` passes both text functions (TYP13).

A record prints the Canoa name of each field on every target, never the escaped native name of MOD5 (SYN4): a field named `type` prints `type`, also where Rust writes `r#type`.

The escapes of a nested `string` or `char` (STR7): `"` is `\"`, `\` is `\\`, U+000A is `\n`, U+000D is `\r`, U+0009 is `\t`, and every other code point below U+0020 is `\u{hex}` with lower-case hex digits and no leading zero (`\u{1b}`, `\u{0}`). Every other scalar, U+007F included, is itself.

A function, a `Task`, a foreign type, `Bytes`, `TextWriter` and a range have no text: a compile error that names the part with no text (STR7, TYP7).

```canoa
type Point = { x: int, y: int }
type Box = { name: string, at: Point, tag: string? }
enum Shape { Empty, Circle(radius: float), Rect(w: int, h: float) }

export fn main() {
  const empty: int[] = []
  const box: Box = { name: "box", at: { x: 5, y: 6 }, tag: null }
  const results: Result<string, Error>[] = [.Ok("hi"), .Err(Error(""))]

  print(42)                               // 42
  print(-0.0)                             // 0
  print(1e21)                             // 1e+21
  print("a\"b")                           // a"b
  print(['a', '😀'])                      // ["a", "😀"]
  print(["x\ty", "\u{1b}"])               // ["x\ty", "\u{1b}"]
  print([1, 2, 3])                        // [1, 2, 3]
  print(empty)                            // []
  print(box)                              // { name: "box", at: { x: 5, y: 6 }, tag: null }
  print(Shape.Rect(2, 3.5))               // Rect(2, 3.5)
  print(Shape.Empty)                      // Empty
  print(Set([1, 2]))                      // Set [1, 2]
  print(Map([["a", 1], ["b", 2]]))        // Map { "a": 1, "b": 2 }
  print(Map<string, int>())               // Map {}
  print(Error("not found"))               // Error: not found
  print(results)                          // [Ok("hi"), Err(Error)]
  print([1.5, float.NaN])                 // [1.5, NaN]
}
```

A module holds declarations only, so the calls stand in `main` (MOD3).

The emitters write this text through the text items of 11.1 and their append forms, and through the routines of section 7. The TypeScript text of a type whose text at the top level equals ECMAScript `String(x)` (`string`, `bool`, the numbers held in a `number` or a `bigint`) is that native conversion, through the template hole `${x}` (11.1).

### 13.2 `print`

`print(x)` writes the text of `x` at the top level and one line feed (U+000A) to standard output as UTF-8, on every target and every platform (STR7). An error of the native write is ignored (`prelude-and-std.md`, CD-prelude-7).

Under the start function `cn_main` the runtime may keep the bytes in a buffer of its own, and it flushes at the end of the program (ASY6), in `process.exit`, before it writes the line of a trap (STR7), and at the end of a test program. The buffer never holds more than 65,536 bytes, and it is empty whenever the isolate waits (STR7). Without `cn_main` (a library, ERR3 point 7) `print` writes through with no buffer of its own. The flush points and the native writes of each target are in `execution.md`, section 3.7; this chapter fixes only the bytes:

| | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `print(x)` | `cn_print(<text of x>)` | `cn_rt::print(\|cn_o\| <the text of x into cn_o>)` | `cnPrint { (cn_o: inout CnWriter) in <the text of x into cn_o> }` | `cnPrint { cn_o -> <the text of x into cn_o> }` |

- The text of `x` is built by 11.1, then the runtime appends U+000A and writes the UTF-8 bytes. Rust, Swift and Kotlin build the text in a buffer that only this call of `print` uses and that starts empty (STR7); Kotlin encodes it with `Charsets.UTF_8`; TypeScript encodes with `cn_utf8Encode` (11.6) on a server platform. The native write is that of `execution.md`, section 3.7. The runtime passes the line on only when its text is complete: into its own buffer under `cn_main`, or to the native write without it (`execution.md`, section 3.7). So a `print` inside a function that `x` calls writes its line first, as on TypeScript, and a trap or a `process.exit` in `x` leaves no part of the line (STR7). A flush while `x` is evaluated (before a trap line, in `process.exit`, before a call of an `extern fn`, or at the end of an inner `print` on a terminal) writes only whole lines of other calls of `print`.
- The Swift closure writes the type of `cn_o`, because TGT4 gives a written type to every closure parameter that Swift would infer through a closure (`../targets/swift.md`, section 7.7).
- The argument of `print` holds no part that leaves or waits. Rust, Swift and Kotlin write its text inside a closure. In a closure a `return` leaves only the closure or does not compile, and `break`, `continue`, a native `?` and `await` do not compile. So lowering first moves out of the argument each `?? return`, `?? break`, `?? continue`, `try`, `match` value with a block arm and `await`, with the split of 11.3. It does this on every target, with or without append forms (CD-numtext-36; `../toolchain/ir.md`, section 10.2.9, rule 9).
- In a browser `print` is `console.log(text)` with no line feed of its own (`execution.md`).
- The bytes never depend on the platform: no `\r\n` on Windows, no encoding of the console. Kotlin never uses `System.out.println`, whose encoding and line end depend on the platform.

## 14. The runtime functions of this chapter

The runtime of each target holds these functions (NUM5, STR3, TGT6). The target chapters (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`) list the whole runtime; this section gives the functions that the rows of this chapter call, with their signatures. A function that traps calls the trap function of `execution.md` with the line named in the column "Traps". A TypeScript function with an optional result returns `undefined` for `null`, because a Canoa `null` is `undefined` there (TGT2, `null` rules 1 and 2). The native types of `char[]`, `string[]`, `u8[]` and of a tuple are those of TGT2 to TGT5; the tables write a native type only where a decision or this chapter fixes it. On Kotlin a `char[]` is a `CnIntList` over `IntArray`, as an `i32[]` is (TGT5). The Kotlin functions that make or read a `char[]`, `cnStrChars` and `cnJoinChars`, use it. In the plain form of TGT5 a `char[]` is a `MutableList<Int>`, and these two functions use that type in place of `CnIntList` (ROAD, rule 4; the switch `primitive_lists` of `../toolchain/ir.md`, section 3.3).

### 14.1 Numbers

| Function | TypeScript | Rust (`cn_rt::`) | Swift | Kotlin | Traps | Section |
| --- | --- | --- | --- | --- | --- | --- |
| overflow trap | `cn_overflowTrap(): never` | (inside the functions below) | (inside) | (inside) | `integer overflow` | 6.1 |
| division trap | `cn_divTrap(): never` | (inside) | (inside) | (inside) | `division by zero` | 6.1, 6.3 |
| conversion trap | `cn_convTrap(): never` | (inside) | (inside) | (inside) | `conversion out of range` | 6.1, 6.5 |
| char trap | `cn_charTrap(): never` | (inside) | (inside) | (inside) | `invalid char` | 6.5 |
| argument trap | `cn_argTrap(): never` | (inside) | (inside) | (inside) | `invalid argument` | 7.3, 10.10 |
| index trap | `cn_indexTrap(): never` | (the native bounds panic) | (inside `cnIndex`) | (inside `cnIndex`) | `index out of range` | 6.1, 6.6 |
| checked `+`, `-`, `*` | (inline) | `int_add(a: i64, b: i64) -> i64`, `int_sub`, `int_mul` | `cnIntAdd(_ a: Int, _ b: Int) -> Int`, `cnIntSub`, `cnIntMul` | `cnIntAdd(a: Long, b: Long): Long`, `cnIntSub`, `cnIntMul` | `integer overflow` | 6.1 |
| `.div`, `%` of `int` | (inline) | `int_div(a: i64, b: i64) -> i64`, `int_rem` | `cnIntDiv(_ a: Int, _ b: Int) -> Int`, `cnIntRem` | `cnIntDiv(a: Long, b: Long): Long`, `cnIntRem` | `division by zero` | 6.1 |
| `**` of `int` | `cn_intPow(a: number, b: number): number` | `int_pow(a: i64, b: i64) -> i64` | `cnIntPow(_ a: Int, _ b: Int) -> Int` | `cnIntPow(a: Long, b: Long): Long` | `negative exponent`, `integer overflow` | 6.1 |
| index sum and product | (plain) | `idx_add(a: i64, b: i64) -> i64`, `idx_mul` | `cnIdxAdd(_ a: Int, _ b: Int) -> Int`, `cnIdxMul` | (plain), `cnIdxMul(a: Long, b: Long): Long` | `index out of range` (Kotlin: none) | 3.3.7, 6.1 |
| checked `+`, `*` in index position | (inline) | `idx_checked_add(a: i64, b: i64) -> i64`, `idx_checked_mul` | `cnIdxCheckedAdd(_ a: Int, _ b: Int) -> Int`, `cnIdxCheckedMul` | `cnIdxCheckedAdd(a: Long, b: Long): Long`, `cnIdxCheckedMul` | `index out of range` | 3.3.7, 6.1 |
| index test | (inline) | (native) | `cnIndex(_ i: Int, _ n: Int) -> Int` | `cnIndex(i: Long, n: Int): Int`, `cnIndex(i: Int, n: Int): Int` | `index out of range` | 6.6 |
| float to `int` | (inline) | `int_from_float(x: f64) -> i64` | `cnIntFromFloat(_ x: Double) -> Int` | `cnIntFromFloat(x: Double): Long` | `conversion out of range` | 6.1 |
| `Math.round` step | (native `Math.round`) | `round_half_up(x: f64) -> f64` | `cnRoundHalfUp(_ x: Double) -> Double` | `cnRoundHalfUp(x: Double): Double` | none | 4.3 |
| `**` of `float` | (native `**`) | `float_pow(a: f64, b: f64) -> f64` | `cnFloatPow(_ a: Double, _ b: Double) -> Double` | (native `Math.pow`) | none | 6.2 |
| `Math.min`, `Math.max` of `float` | (native) | `float_min(a: f64, b: f64) -> f64`, `float_max` | `cnFloatMin(_ a: Double, _ b: Double) -> Double`, `cnFloatMax` | (native) | none | 6.2 |
| `Math.sign` of `float` | (native `Math.sign`) | `float_sign(x: f64) -> f64` | `cnFloatSign(_ x: Double) -> Double` | (native `Math.signum`) | none | 6.2 |
| C math functions | (native `Math`) | (native methods) | `cnSin(_ x: Double) -> Double`, `cnCos`, `cnTan`, `cnAsin`, `cnAcos`, `cnAtan`, `cnExp`, `cnLog`, `cnLog2`, `cnLog10`, `cnCbrt`, `cnAtan2(_ y: Double, _ x: Double) -> Double`, `cnHypot(_ a: Double, _ b: Double) -> Double` | (native `Math` and `kotlin.math.log2`) | none | 6.2 |
| `Math.abs` of a signed fixed type | (inline) | (native `wrapping_abs`) | `cnWrapAbs<T: FixedWidthInteger & SignedInteger>(_ a: T) -> T` | (native) | none | 6.3 |
| `compare` of `float` | `cn_floatCompare(a: number, b: number): number` | `float_compare(a: f64, b: f64) -> i64` | `cnFloatCompare(_ a: Double, _ b: Double) -> Int` | `cnFloatCompare(a: Double, b: Double): Long` | none | 4.1 |
| `.div`, `%` of a fixed type | (inline) | `wrap_div<T: CnFixed>(a: T, b: T) -> T`, `wrap_rem`; `CnFixed` is a trait of the runtime with one impl for each type of `i8` to `u64` (`../targets/rust.md`, section 12.2, CD-rust-7) | `cnWrapDiv<T: FixedWidthInteger>(_ a: T, _ b: T) -> T`, `cnWrapRem` | `cnDiv(a: T, b: T): T`, `cnRem`, one overload for each of `Byte`, `Short`, `Int`, `Long`, `UByte`, `UShort`, `UInt`, `ULong` | `division by zero` | 6.3 |
| `T(x)` with a test | (inline) | `fit<T: TryFrom<S>, S>(x: S) -> T` | `cnFit<T: FixedWidthInteger, S: BinaryInteger>(_ x: S, _ type: T.Type) -> T` | `cnToI8(x: Long): Byte`, `cnToI16`, `cnToI32`, `cnToI64`, `cnToU8(x: Long): UByte`, `cnToU16`, `cnToU32`, `cnToU64`, and the same eight for `x: ULong` | `conversion out of range` | 6.5 |
| `int(x)` of `i64`, `u64` | (inline) | `int_from_i64(x: i64) -> i64`, `int_from_u64(x: u64) -> i64` | `cnIntFromI64(_ x: Int64) -> Int`, `cnIntFromU64(_ x: UInt64) -> Int` | `cnIntFromI64(x: Long): Long`, `cnIntFromU64(x: ULong): Long` | `conversion out of range` | 6.5 |
| `char(n)` | (inline) | `char_from(n: i64) -> char` | `cnCharFrom(_ n: Int) -> Unicode.Scalar` | `cnCharFrom(n: Long): Int` | `invalid char` | 6.5 |
| text of a whole number | (native) | `write_int(out: &mut String, x: i64)`, `write_uint(out: &mut String, x: u64)` | `CnWriter.write(_:)` | (native `append`) | none | 7.1 |
| text of a `float` | (native) | `write_float(out: &mut String, x: f64)` | `cnWriteFloat(_ w: inout CnWriter, _ x: Double)`, `cnFloatText(_ x: Double) -> String` | `cnAppendFloat(sb: StringBuilder, x: Double)`, `cnFloatText(x: Double): String` | none | 7.2 |
| `toFixed` | (native, with the test of 7.3) | `to_fixed(out: &mut String, x: f64, d: i64)` | `cnWriteFixed(_ w: inout CnWriter, _ x: Double, _ d: Int)`, `cnToFixed(_ x: Double, _ d: Int) -> String` | `cnAppendFixed(sb: StringBuilder, x: Double, d: Long)`, `cnToFixed(x: Double, d: Long): String` | `invalid argument` | 7.3 |
| `int.parse` | `cn_parseInt(text: string): number \| undefined` | `parse_int(text: &str) -> Option<i64>` | `cnParseInt(_ text: String) -> Int?` | `cnParseInt(text: String): Long?` | none | 7.4 |
| `float.parse` | `cn_parseFloat(text: string): number \| undefined` | `parse_float(text: &str) -> Option<f64>` | `cnParseFloat(_ text: String) -> Double?` | `cnParseFloat(text: String): Double?` | none | 7.4 |

The Rust functions carry `#[inline(always)]` and the Swift functions `@inline(__always)`, except the text routines and the parsers. The Rust runtime holds `const _: () = assert!(usize::BITS == 64);`, and the Swift runtime holds `#if _pointerBitWidth(_32)` with `#error` (6.6; TGT3, TGT4).

### 14.2 Text

| Function | TypeScript | Rust (`cn_rt::`) | Swift | Kotlin | Traps | Section |
| --- | --- | --- | --- | --- | --- | --- |
| order of strings | `cn_strCompare(a: string, b: string): number` | `str_compare(a: &str, b: &str) -> i64` | `cnStrCompare(_ a: String, _ b: String) -> Int` | `cnStrCompare(a: String, b: String): Long` | none | 8.5 |
| equality of strings | (native) | (native) | `cnStrEq(_ a: String, _ b: String) -> Bool` | (native) | none | 8.5 |
| map key | (native) | (native) | `struct CnStr: Hashable { let s: String }` | (native) | none | 8.5 |
| text of a `char` | (native) | (native) | (native) | `cnCharText(c: Int): String` | none | 8.4 |
| count | `cn_strCount(s: string): number` | `str_count(s: &str) -> i64` | (native) | (native) | none | 8.6 |
| chars | `cn_strChars(s: string): number[]` | (native) | (native) | `cnStrChars(s: String): CnIntList` (TGT5) | none | 8.6 |
| `at` | `cn_strAt(s: string, i: number): number \| undefined` | `str_at(s: &str, i: i64) -> Option<char>` | `cnStrAt(_ s: String, _ i: Int) -> Unicode.Scalar?` | `cnStrAt(s: String, i: Long): Int?` | none | 9 |
| `slice` | `cn_strSlice(s: string, a: number, b?: number): string` | `str_slice(s: &str, a: i64, b: i64) -> &str`, `str_slice_from(s: &str, a: i64) -> &str` | `cnStrSlice(_ s: String, _ a: Int) -> Substring`, `cnStrSlice(_ s: String, _ a: Int, _ b: Int) -> Substring` | `cnStrSlice(s: String, a: Long): String`, `cnStrSlice(s: String, a: Long, b: Long): String` | none | 9 |
| `indexOf`, `lastIndexOf` | `cn_strIndexOf(s: string, t: string): number \| undefined`, `cn_strLastIndexOf` | `str_index_of(s: &str, t: &str) -> Option<i64>`, `str_last_index_of` | `cnStrIndexOf(_ s: String, _ t: String) -> Int?`, `cnStrLastIndexOf` | `cnStrIndexOf(s: String, t: String): Long?`, `cnStrLastIndexOf` | none | 9 |
| search | (native) | (native) | `cnStrIncludes(_ s: String, _ t: String) -> Bool`, `cnStrStartsWith`, `cnStrEndsWith` | (native) | none | 10.2 |
| cut functions | `cn_strBefore(s: string, t: string): string \| undefined`, `cn_strAfter`, `cn_strBeforeLast`, `cn_strAfterLast`, `cn_strStripPrefix`, `cn_strStripSuffix`; `cn_strSplitOnce(s: string, t: string): readonly [string, string] \| undefined` (the tuple of TGT2) | (native) | `cnStrBefore(_ s: String, _ t: String) -> Substring?` and the five others; `cnStrSplitOnce(_ s: String, _ t: String) -> CnTuple2<String, String>?` (the tuple of TGT4) | `cnStrBefore(s: String, t: String): String?` and the five others; `cnStrSplitOnce(s: String, t: String): CnTuple2<String, String>?` (the tuple of TGT5) | none | 10.3 |
| `split` | `cn_strSplit(s: string, t: string): string[]` | `str_split(s: &str, t: &str) -> Vec<String>` | `cnStrSplit(_ s: String, _ t: String) -> [String]` | `cnStrSplit(s: String, t: String): MutableList<String>` | `invalid argument` | 10.4 |
| `lines` | `cn_strLines(s: string): string[]` | (native) | `cnStrLines(_ s: String) -> [String]` | `cnStrLines(s: String): MutableList<String>` | none | 10.5 |
| `trim`, `trimStart`, `trimEnd` | (native) | `str_trim(s: &str) -> &str`, `str_trim_start`, `str_trim_end` | `cnStrTrim(_ s: String) -> Substring`, `cnStrTrimStart`, `cnStrTrimEnd` | `cnStrTrim(s: String): String`, `cnStrTrimStart`, `cnStrTrimEnd` | none | 10.6 |
| `replaceAll` | `cn_strReplaceAll(s: string, t: string, r: string): string` | `str_replace_all(s: &str, t: &str, r: &str) -> String` | `cnStrReplaceAll(_ s: String, _ t: String, _ r: String) -> String` | `cnStrReplaceAll(s: String, t: String, r: String): String` | none | 10.7 |
| `toLowerCase` | (native) | (native) | `cnStrLower(_ s: String) -> String` | (native) | none | 10.8 |
| `padStart`, `padEnd` | `cn_strPadStart(s: string, n: number, f: string): string`, `cn_strPadEnd` | `str_pad_start(s: &str, n: i64, f: &str) -> String`, `str_pad_end` | `cnStrPadStart(_ s: String, _ n: Int, _ f: String) -> String`, `cnStrPadEnd` | `cnStrPadStart(s: String, n: Long, f: String): String`, `cnStrPadEnd` | none | 10.9 |
| `repeat` | (inline) | `str_repeat(s: &str, n: i64) -> String` | `cnStrRepeat(_ s: String, _ n: Int) -> String` | `cnStrRepeat(s: String, n: Long): String` | `invalid argument` | 10.10 |
| `join` of other `Joinable` | `cn_joinChars(xs: number[], sep: string): string` | `join<T: CnText>(xs: &[T], sep: &str) -> String` | `cnJoin<T>(_ xs: [T], _ sep: String) -> String` | `cnJoin(xs, sep: String): String`, one overload for each Kotlin element type of the other `Joinable` types; `cnJoinChars(xs: CnIntList, sep: String): String` for a `char[]` (TGT5) | none | 10.11 |
| writer | (none) | (`String`) | `struct CnWriter` with `init()`, `init(capacity: Int)`, `write(_:)` for `String`, `Substring`, `Unicode.Scalar`, `Int`, `Int64`, `UInt64`, `consuming func finish() -> String`, `toString() -> String` (11.5) | (`StringBuilder`) | none | 11.5 |
| UTF-8 encode | `cn_utf8Encode(s: string): Uint8Array` | (native) | (native) | (native) | none | 11.6 |
| UTF-8 decode | `cn_utf8Decode(b: Uint8Array): string \| undefined` | (native) | `cnUtf8Decode(_ b: [UInt8]) -> String?` | `cnUtf8Decode(b: ByteArray): String?` | none | 12 |
| `Bytes` | `cn_bytesEq(a: Uint8Array, b: Uint8Array): boolean` | `bytes_slice(b: &[u8], a: i64, e: i64) -> Vec<u8>` | `cnBytesSlice(_ b: [UInt8], _ a: Int, _ e: Int) -> [UInt8]` | `cnBytesFrom(xs): ByteArray`, `cnBytesToArray(b: ByteArray)`, `cnBytesSlice(b: ByteArray, a: Long, e: Long): ByteArray` | none | 12 |
| `print` | `cn_print(text: string): void` | `print(f: impl FnOnce(&mut String))` | `cnPrint(_ f: (inout CnWriter) -> Void)` | `cnPrint(f: (StringBuilder) -> Unit)` | none | 13.2 |

`CnText` is a trait of the Rust runtime with one method `fn write_text(&self, out: &mut String)`, implemented for the `Joinable` types with the routines of section 7 and with `push` for `char`.

## 15. Chapter decisions

Each row is a point that the decisions do not fix; this chapter fixes it. A row marked "Removed" keeps its number so that no number is used two times: another chapter or a decision fixes that point, and this chapter cites it. A row marked "Ratified" is a point that a decision now fixes as this chapter fixed it; the section cites that decision.

| ID | Rule | Section |
| --- | --- | --- |
| CD-numtext-1 | Removed. NUM4 fixes this point (ruling R1-075); section 2.2 cites it. | 2.2 |
| CD-numtext-2 | Removed. The types of literal operands are the rules of `types-and-checking.md`, section 6.6; section 2.2 cites them. | 2.2 |
| CD-numtext-3 | The `-` in front of a literal belongs to the literal for the type and the range, with any spacing; it never changes precedence. | 2.3 |
| CD-numtext-4 | Every emitter prints a literal from its value in decimal, with the spellings of each target; an `f32` literal prints the text `D` of its binary32 value as a `float` (section 7.2), `0.10000000149011612` for `0.1`; a `float` or `f32` literal whose value is -0 keeps its sign. | 2.4 |
| CD-numtext-5 | Removed. `Math.abs`, `Math.sign`, `Math.min` and `Math.max` take every number type by `prelude-and-std.md` (CD-prelude-12); section 3.2 cites it. | 3.2 |
| CD-numtext-6 | Removed. The places of the implicit conversion from `int` to `float` are those of `types-and-checking.md`, section 5.1; section 3.2 cites them. | 3.2 |
| CD-numtext-7 | The interval analysis runs once, after the ownership pass and before `legalize`; it is intraprocedural; bounds clamp at ±2^100; a captured `const` keeps its interval. | 3.3 |
| CD-numtext-8 | Removed. NUM1 fixes this point (ruling R1-047); section 3.3 cites it. | 3.3.3 |
| CD-numtext-9 | The trip bound of each kind of loop. | 3.3.6 |
| CD-numtext-10 | The body of a range loop refines a bound variable that the body does not assign. | 3.3.6 |
| CD-numtext-11 | Removed. NUM1 fixes this point (ruling R1-044); section 3.3.7 cites it. | 3.3.7 |
| CD-numtext-12 | No bounds check is ever removed by the analysis. | 3.3.7 |
| CD-numtext-13 | The bits `zeroTest` and `nonNegative`; `.div` is `In32` when `I(a)`, `I(b)` and `R` lie inside the int32 range; a non-zero literal divisor of a whole-number type needs no zero test. | 3.4, 6.3 |
| CD-numtext-14 | Kotlin declares a `Counter32` counter as an `Int`: the header converts the bounds and the step with `.toInt()`, the `Int` overload of `cnIndex` takes the counter as a whole index, and every other read is `i.toLong()`. | 3.4 |
| CD-numtext-15 | The payload of a NaN is not observable. | 4.1 |
| CD-numtext-16 | Ratified: now ERR2 (ruling R1-006). | 4.3 |
| CD-numtext-17 | Removed. The member list of `Math` is CD-prelude-12 of `prelude-and-std.md`; section 4.4 gives the class of each member and section 6 its forms. | 4.4 |
| CD-numtext-18 | Ratified: now TGT3 (ruling R1-052). | 6.6 |
| CD-numtext-19 | Swift `toFixed` formats with the C `vsnprintf`, with the format `"%.*f"` and the tie step of Rust. It calls `vsnprintf` through the private wrapper `cnCFormatFixed`, which names the module, inside `Swift.withVaList`. | 7.3 |
| CD-numtext-20 | An escape of a surrogate or of a value above `10FFFF` in a literal is a compile error; the table of literal spellings for each target, with the bidirectional controls always escaped and `\'` in a Rust `char` literal. | 8.3 |
| CD-numtext-21 | `s.slice()` is `s`; an end of type `int?` is printed as `b ?? MAX`; the same for `Bytes.slice`, whose left-out start is `0` and left-out end is MAX outside TypeScript. | 9.2, 12 |
| CD-numtext-22 | Ratified: now STR3 (ruling R5-014). | 9.1, 10.1 |
| CD-numtext-23 | The lint `text-index-loop` is a warning. It reports `s.at(i)` and `s.slice(i, ..)` where `i` is the counter of the enclosing range loop, or a `let` that the enclosing `while` loop changes only by steps of 1. | 9.3 |
| CD-numtext-24 | White space is the fixed list of 10.1, not a Unicode property. | 10.1 |
| CD-numtext-25 | Ratified: now STR2 (ruling R1-048). | 10.5 |
| CD-numtext-26 | The Unicode version is 15.0, with the floors of TGT2 to TGT5. | 10.12 |
| CD-numtext-27 | `+` on strings is a template; a chain of `+` is one template. | 11.1 |
| CD-numtext-28 | Lowering derives one text item for each `Display` array, tuple, optional, set, map, record and enum type: `cn_show_<T>` for a named type, otherwise `cn_show_<n>`, numbered per file in the order of the first need (`../toolchain/ir.md`, section 8.2). It returns `string`, and its append form appends on Rust, Swift and Kotlin. A raw-value enum with `string` raw values also has `cn_inner_<T>`, and an optional of a `string`, a `char`, such an enum or a type parameter has `cn_inner_<n>` when a hidden argument needs it (ruling R5-015). | 11.1 |
| CD-numtext-29 | The five conditions of a builder; the parts of its initializer are written into an empty buffer, and each read converts the buffer (`toString()` on Swift and Kotlin; on Swift `finish()` at a read with the store mark `move`, which is the last use). | 11.2 |
| CD-numtext-30 | The body of an append form: the copied body (form A: every `return` returns a template or a literal, or every `return` is `return s` of one builder local that is not declared inside a loop and has no other read) or the wrapper (form B); a `return` in `a ?? return e` counts, and the copied body first makes it the statement `if (a == null) { return e }`. | 11.3 |
| CD-numtext-31 | Removed. STR4 fixes this point (ruling R1-051); section 11.6 cites it. | 11.6 |
| CD-numtext-32 | Ratified: now STR7 (ruling R1-055). | 13.1 |
| CD-numtext-33 | Each occurrence of a form gets its own temporaries. Lowering and `legalize` number the temporaries of a function in IR order. A string loop stores a receiver that is not simple in a temporary first. A name that a printed form adds carries the reserved prefix (`cn_v`, `cn_o`). | 1.1, 8.6 |
| CD-numtext-34 | Swift prints `String(e)`, or `e.map(String.init)` for an optional, around a runtime call that returns a `Substring`, except in append position; a runtime function whose result is a tuple or an array builds `String` values. | 9.2 |
| CD-numtext-35 | Swift `string.fromUtf8` uses `String(validating:as:)` where the system has it, and a strict `Unicode.UTF8` decode loop otherwise. | 12 |
| CD-numtext-36 | A template in append position holds no part that leaves, and the argument of `print` holds no part that leaves or waits. Lowering first moves out of it each `?? return`, `?? break`, `?? continue`, `try` and `match` value with a block arm, and in `print` also each `await`, on every target. The text of `print` is built in a buffer of the call and passed on whole; this part is ratified as STR7 (ruling R5-019). | 11.2, 11.3, 13.2 |
| CD-numtext-37 | On Rust and Swift an append to a string that is no builder grows it in place. | A loop that reads its text, or that appends to a field or an `&` parameter, takes linear time on the two targets that allow it; the condition reads only the statement. | 11.2 |
| CD-numtext-38 | The mark `In53` on `%` says that the dividend is a product beyond 32 bits; TypeScript then prints a form with no `fmod` for a dividend that is not an int32. | A hash step `(h * 31 + x) % m` spent most of its time in `fmod`; the form is exact for every `int`. | 3.4, 6.1 |
| CD-numtext-39 | On Rust `write_float` writes a decimal of at most 15 digits, 6 of them after the point, with one division, and `toFixed(0)` to `toFixed(6)` is exact arithmetic in 128 bits. Only the other values go through the formatter of the standard library. No text changes. | 7.2, 7.3 |
