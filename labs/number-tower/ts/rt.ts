// Runtime helpers that a Canoa runtime for TypeScript would hold. Erasable syntax only: Node runs this file as it is.
// Each helper sits between `// region: name` and `// endregion`; tools/sizes.ts counts their lines.
//
// Two rules of spelling come from the measurements (README, "Spelling of a check in TypeScript"):
//   1. A check is `(t = a + b, bad(t) && trap(), t)` or an `if` statement. It is never `bad(t) ? trap() : t`:
//      V8 runs that form 1.2 to 2.5 times slower.
//   2. The range check of a 53-bit `int` tests "is an int32" first. Both engines keep small whole numbers
//      as int32, and the test `t !== (t | 0)` then costs nothing. The two comparisons with 2^53 - 1 run only for large values.

// region: trap
export class CnTrap extends Error {}
export function trap(message: string): never {
  throw new CnTrap(message);
}
export function rangeTrap(): never {
  throw new CnTrap("int out of range");
}
export function overflowTrap(): never {
  throw new CnTrap("int overflow");
}
export function indexTrap(): never {
  throw new CnTrap("index out of range");
}
// endregion

// region: int-a
/** Design A: `int` is a `number` that holds a whole number in -(2^53 - 1) .. 2^53 - 1, never -0. */
const MAX = 9007199254740991;
export function addA(a: number, b: number): number {
  const t = a + b;
  if (t !== (t | 0) && (t > MAX || t < -MAX)) rangeTrap();
  return t;
}
export function subA(a: number, b: number): number {
  const t = a - b;
  if (t !== (t | 0) && (t > MAX || t < -MAX)) rangeTrap();
  return t;
}
/** `Math.imul` gives the exact product when it fits an int32, and never -0 (`0 * -1` is -0 in JavaScript). */
export function mulA(a: number, b: number): number {
  const t = Math.imul(a, b);
  const p = a * b;
  if (t === p) return t;
  if (p > MAX || p < -MAX) rangeTrap();
  return p; // not an int32, so not zero: no -0 here
}
/** `-a`: `0 - a`, because `-0` must not appear. */
export function negA(a: number): number {
  return 0 - a;
}
/** `a.div(b)`: rounds toward zero. The quotient of two safe integers is exact after `Math.trunc`. */
export function divA(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  return Math.trunc(a / b) + 0;
}
/** `a % b`: sign of the left operand (the JavaScript meaning), without -0. */
export function remA(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  return (a % b) + 0;
}
/** `a ** b` on two `int`: exact, traps out of range and for a negative exponent. `Math.pow` is not exact. */
export function powA(a: number, b: number): number {
  if (b < 0) trap("negative exponent");
  let base = a, e = b, r = 1;
  while (e > 0) {
    if (e % 2 === 1) r = mulA(r, base);
    e = Math.floor(e / 2);
    if (e > 0) base = mulA(base, base);
  }
  return r;
}
/** `float` to `int` after `Math.floor`, `Math.round`, `Math.trunc`, `Math.ceil`: traps on NaN and out of range. */
export function intFromFloat(r: number): number {
  if (!(r >= -MAX && r <= MAX)) trap("float out of int range");
  return r + 0;
}
// endregion

// region: int-b
/** Design B: `int` is a `number` that holds an int32; overflow traps. */
export function addB(a: number, b: number): number {
  const t = a + b;
  if (t !== (t | 0)) overflowTrap();
  return t;
}
export function subB(a: number, b: number): number {
  const t = a - b;
  if (t !== (t | 0)) overflowTrap();
  return t;
}
export function mulB(a: number, b: number): number {
  const t = Math.imul(a, b);
  if (t !== a * b) overflowTrap();
  return t;
}
export function divB(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  const r = a / b;
  if (r === 2147483648) overflowTrap(); // minimum / -1
  return r | 0;
}
export function remB(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  return (a % b) | 0;
}
// endregion

// region: index
/**
 * `xs[i]` with the trap of ERR4, for an element type that holds no `undefined` and no `null`
 * (numbers, booleans, strings, objects). Reading past the end gives `undefined` in JavaScript: `??` turns it into the trap.
 * V8 removes this test in hot code; a comparison with `xs.length` costs up to 8 times more there.
 */
export function at<T extends {}>(xs: readonly T[], i: number): T {
  return xs[i] ?? indexTrap();
}
/** `xs[i] = v` for the same element types: read first, then store. */
export function setAt<T extends {}>(xs: T[], i: number, v: T): void {
  xs[i] ?? indexTrap();
  xs[i] = v;
}
/** `xs[i]` for an element type that may hold `undefined` or `null` (`T?`): the comparison is the only way. */
export function atOpt<T>(xs: readonly T[], i: number): T {
  if (i < 0 || i >= xs.length) indexTrap();
  return xs[i] as T;
}
export function setAtOpt<T>(xs: T[], i: number, v: T): void {
  if (i < 0 || i >= xs.length) indexTrap();
  xs[i] = v;
}
// endregion

// region: fixed-width
/**
 * NUM3 in TypeScript. i8, i16, i32, u8, u16, u32 live in a `number`; the emitter narrows after each operation:
 *   i8 `x << 24 >> 24`   i16 `x << 16 >> 16`   i32 `x | 0`   u8 `x & 255`   u16 `x & 65535`   u32 `x >>> 0`
 * and the product is `Math.imul(a, b)` before the narrowing. i64 and u64 are `bigint`, narrowed by
 * `BigInt.asIntN(64, x)` and `BigInt.asUintN(64, x)`. Only the division and the remainder need helpers (the trap on zero).
 */
export function divI32(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  return (a / b) | 0; // minimum / -1 wraps
}
export function remI32(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  return (a % b) | 0; // `| 0` removes -0
}
export function divU32(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  return (a / b) >>> 0;
}
export function remU32(a: number, b: number): number {
  if (b === 0) trap("division by zero");
  return a % b;
}
export function divI64(a: bigint, b: bigint): bigint {
  if (b === 0n) trap("division by zero");
  return BigInt.asIntN(64, a / b);
}
export function divU64(a: bigint, b: bigint): bigint {
  if (b === 0n) trap("division by zero");
  return a / b;
}
export function remBig(a: bigint, b: bigint): bigint {
  if (b === 0n) trap("division by zero");
  return a % b;
}
// endregion

// region: convert
/** `T(x)`: traps when the value does not fit (NUM3). `T.wrap(x)` is the narrowing expression alone. */
function fitTrap(): never {
  throw new CnTrap("the value does not fit");
}
export function toI8(v: number): number { const r = v << 24 >> 24; if (r !== v) fitTrap(); return r; }
export function toI16(v: number): number { const r = v << 16 >> 16; if (r !== v) fitTrap(); return r; }
export function toI32(v: number): number { const r = v | 0; if (r !== v) fitTrap(); return r; }
export function toU8(v: number): number { const r = v & 255; if (r !== v) fitTrap(); return r; }
export function toU16(v: number): number { const r = v & 65535; if (r !== v) fitTrap(); return r; }
export function toU32(v: number): number { const r = v >>> 0; if (r !== v) fitTrap(); return r; }
export function toI64(v: bigint): bigint { if (BigInt.asIntN(64, v) !== v) fitTrap(); return v; }
export function toU64(v: bigint): bigint { if (BigInt.asUintN(64, v) !== v) fitTrap(); return v; }
/** An i64 or u64 to `int`: traps outside the 53-bit range. */
export function intFromBig(v: bigint): number {
  if (v > 9007199254740991n || v < -9007199254740991n) fitTrap();
  return Number(v);
}
// endregion

// region: parse
const INT_TEXT = /^-?[0-9]+$/;
const FLOAT_TEXT = /^-?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?$/;
/** `int.parse(text)`: the grammar is `-?[0-9]+`. The whole text or none; none also outside the range of `int`. */
export function intParse(text: string): number | undefined {
  if (!INT_TEXT.test(text)) return undefined;
  const v = Number(text); // rounds a longer number to 2^53 or more: the test below sees it
  return v <= MAX && v >= -MAX ? v + 0 : undefined;
}
/**
 * `float.parse(text)`: `-?[0-9]+(.[0-9]+)?([eE][+-]?[0-9]+)?`, or `NaN`, `Infinity`, `-Infinity`. The whole text or none.
 * `Number(text)` alone also accepts "", " 1 ", "0x10", ".5", "5." and "+5".
 */
export function floatParse(text: string): number | undefined {
  if (FLOAT_TEXT.test(text)) return Number(text);
  return text === "NaN" ? NaN : text === "Infinity" ? Infinity : text === "-Infinity" ? -Infinity : undefined;
}
// endregion

// region: string-scalars
/**
 * STR2: positions and lengths count Unicode scalars. A JavaScript string counts UTF-16 code units.
 * A surrogate pair is one scalar; a surrogate alone counts as one (the same reading as `codePointAt` and `for of`).
 * In a piece of text with no surrogate, one unit is one scalar: one test by the engine replaces the walk over that piece.
 * V8 answers the test at once for a one-byte (Latin-1) string; for another string the test is a scan, faster than the walk.
 */
const SURROGATE = /[\uD800-\uDFFF]/;
/** Up to this many units the walk is faster than the test. */
const WALK = 16;
/** The number of scalars in the first `end` units. */
function scalarCount(s: string, end: number): number {
  if (end > WALK && !SURROGATE.test(s.slice(0, end))) return end;
  let pairs = 0;
  for (let i = 0; i < end; i++) {
    if ((s.charCodeAt(i) & 0xfc00) === 0xd800 && i + 1 < end && (s.charCodeAt(i + 1) & 0xfc00) === 0xdc00) {
      pairs++;
      i++;
    }
  }
  return end - pairs;
}
/** `s.count()`: the number of scalars. */
export function strLength(s: string): number {
  return scalarCount(s, s.length);
}
/** The code-unit offset that is `i` scalars after the offset `from`; traps past the end. */
export function strOffset(s: string, i: number, from: number): number {
  if (i < 0) indexTrap();
  const n = s.length;
  const end = from + i;
  if (i > WALK && end <= n && !SURROGATE.test(s.slice(from, end))) return end;
  let o = from;
  for (let k = 0; k < i; k++) {
    if (o >= n) indexTrap();
    if ((s.charCodeAt(o++) & 0xfc00) === 0xd800 && o < n && (s.charCodeAt(o) & 0xfc00) === 0xdc00) o++;
  }
  return o;
}
/** `s.at(i)`: the scalar at the scalar position `i`, as its code point. */
export function strAt(s: string, i: number): number {
  const o = strOffset(s, i, 0);
  if (o >= s.length) indexTrap();
  return s.codePointAt(o)!;
}
/** `s.slice(a, b)` with scalar positions. */
export function strSlice(s: string, a: number, b: number): string {
  if (b < a) indexTrap();
  const start = strOffset(s, a, 0);
  return s.slice(start, strOffset(s, b - a, start));
}
/** `s.indexOf(t)`: the scalar position of the first match, or -1. */
export function strIndexOf(s: string, t: string): number {
  const u = s.indexOf(t);
  return u <= 0 ? u : scalarCount(s, u);
}
// endregion
