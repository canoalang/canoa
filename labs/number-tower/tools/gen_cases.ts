// gen_cases.ts: writes the cases of the edge-equivalence suite, with the expected result of each case.
//
//   node tools/gen_cases.ts curated <dir>          edges.in, parse.in, floattext.in (each with its .expected file), native.in
//   node tools/gen_cases.ts random <dir> <count>   <dir>/random.in, <dir>/random.expected   (seeded, the same on every run)
//   node tools/gen_cases.ts doubles <file> <count> <count> random doubles as raw little-endian bytes (for the float text test)
//   node tools/gen_cases.ts math <dir> <count>     <dir>/math.in (pow, exp, log, sin; the reference is the output of Node)
//
// A case is one line: `op arg arg ...`, then an optional comment after ` # `.
// A program of the suite prints the line, ` => `, and the result.
//   whole number: decimal        float: f:<16 hex digits of the IEEE bits>     text: "..."
//   trap: the operation trapped  none: a parse returned none
// The expected results of whole-number operations come from BigInt arithmetic here, not from any target.
// The expected results of float operations (Math.round, the text of a float, fround) come from the JavaScript engine
// that runs this file: ECMAScript is the definition (NUM2, NUM5).
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const MAX = 2n ** 53n - 1n;
const I32_MIN = -(2n ** 31n), I32_MAX = 2n ** 31n - 1n;
type Ty = { name: string; bits: number; signed: boolean };
const TYPES: Ty[] = [
  { name: "i8", bits: 8, signed: true }, { name: "i16", bits: 16, signed: true }, { name: "i32", bits: 32, signed: true },
  { name: "i64", bits: 64, signed: true }, { name: "u8", bits: 8, signed: false }, { name: "u16", bits: 16, signed: false },
  { name: "u32", bits: 32, signed: false }, { name: "u64", bits: 64, signed: false },
];
const ty = (n: string): Ty => TYPES.find((t) => t.name === n)!;
const lo = (t: Ty): bigint => (t.signed ? -(2n ** BigInt(t.bits - 1)) : 0n);
const hi = (t: Ty): bigint => (t.signed ? 2n ** BigInt(t.bits - 1) - 1n : 2n ** BigInt(t.bits) - 1n);
const wrapTo = (t: Ty, v: bigint): bigint => (t.signed ? BigInt.asIntN(t.bits, v) : BigInt.asUintN(t.bits, v));
const fits = (name: string, v: bigint): boolean => (name === "int" ? v >= -MAX && v <= MAX : v >= lo(ty(name)) && v <= hi(ty(name)));

const buf = new DataView(new ArrayBuffer(8));
export function bits(x: number): string {
  if (Number.isNaN(x)) return "f:7ff8000000000000";
  buf.setFloat64(0, x);
  return "f:" + buf.getBigUint64(0).toString(16).padStart(16, "0");
}
export function fromBits(s: string): number {
  buf.setBigUint64(0, BigInt("0x" + s.slice(2)));
  return buf.getFloat64(0);
}

const trap = "trap";
const inA = (r: bigint): string => (r >= -MAX && r <= MAX ? String(r) : trap);
const inB = (r: bigint): string => (r >= I32_MIN && r <= I32_MAX ? String(r) : trap);
const inC = (r: bigint): string => String(BigInt.asIntN(32, r));

/** The expected result of one case. This function is the oracle. */
function expected(op: string, a: string[]): string {
  const I = (i: number) => BigInt(a[i]!);
  const F = (i: number) => fromBits(a[i]!);
  switch (op) {
    // ---- design A: whole numbers in -(2^53 - 1) .. 2^53 - 1, a trap outside
    case "a.add": return inA(I(0) + I(1));
    case "a.sub": return inA(I(0) - I(1));
    case "a.mul": return inA(I(0) * I(1));
    case "a.neg": return inA(-I(0));
    case "a.div": return I(1) === 0n ? trap : inA(I(0) / I(1));        // BigInt division rounds toward zero
    case "a.rem": return I(1) === 0n ? trap : inA(I(0) % I(1));        // sign of the left operand
    case "a.pow": {
      const x = I(0), y = I(1);
      if (y < 0n) return trap;
      if (x === 0n) return y === 0n ? "1" : "0";
      if (x === 1n) return "1";
      if (x === -1n) return y % 2n === 0n ? "1" : "-1";
      return y > 64n ? trap : inA(x ** y);
    }
    case "a.fdiv": return bits(Number(I(0)) / Number(I(1)));           // `/` of two whole numbers: real division (NUM2)
    case "a.floor": case "a.round": case "a.trunc": case "a.ceil": {
      const x = F(0);
      const r = op === "a.floor" ? Math.floor(x) : op === "a.round" ? Math.round(x) : op === "a.trunc" ? Math.trunc(x) : Math.ceil(x);
      return Number.isNaN(r) || !Number.isFinite(r) ? trap : inA(BigInt(r));
    }
    case "a.text": return JSON.stringify(String(I(0)));
    // ---- design B: 32 bits, a trap on overflow;  design C: 32 bits, wraps
    case "b.add": return inB(I(0) + I(1));
    case "b.sub": return inB(I(0) - I(1));
    case "b.mul": return inB(I(0) * I(1));
    case "b.neg": return inB(-I(0));
    case "b.div": return I(1) === 0n ? trap : inB(I(0) / I(1));
    case "b.rem": return I(1) === 0n ? trap : inB(I(0) % I(1));
    case "c.add": return inC(I(0) + I(1));
    case "c.sub": return inC(I(0) - I(1));
    case "c.mul": return inC(I(0) * I(1));
    case "c.neg": return inC(-I(0));
    case "c.div": return I(1) === 0n ? trap : inC(I(0) / I(1));
    case "c.rem": return I(1) === 0n ? trap : inC(I(0) % I(1));
    // ---- fixed-width types (NUM3): arithmetic wraps; a shift count is taken modulo the width
    case "w.add": case "w.sub": case "w.mul": case "w.div": case "w.rem": case "w.shl": case "w.shr": case "w.neg": case "w.not":
    case "w.and": case "w.or": case "w.xor": {
      const t = ty(a[0]!), x = I(1), y = a.length > 2 ? I(2) : 0n;
      const n = BigInt.asUintN(64, y) % BigInt(t.bits);
      switch (op) {
        case "w.add": return String(wrapTo(t, x + y));
        case "w.sub": return String(wrapTo(t, x - y));
        case "w.mul": return String(wrapTo(t, x * y));
        case "w.div": return y === 0n ? trap : String(wrapTo(t, x / y));
        case "w.rem": return y === 0n ? trap : String(wrapTo(t, x % y));
        case "w.shl": return String(wrapTo(t, x << n));
        case "w.shr": return String(wrapTo(t, x >> n));                  // x is in the range of t: `>>` is arithmetic for signed, logical for unsigned
        case "w.neg": return String(wrapTo(t, -x));
        case "w.not": return String(wrapTo(t, ~x));
        case "w.and": return String(wrapTo(t, x & y));
        case "w.or": return String(wrapTo(t, x | y));
        default: return String(wrapTo(t, x ^ y));
      }
    }
    // ---- conversions between whole-number types: `T(x)` traps when the value does not fit, `T.wrap(x)` keeps the low bits
    case "conv": return fits(a[1]!, I(2)) ? String(I(2)) : trap;
    case "wrap": return String(wrapTo(ty(a[1]!), I(2)));
    case "tofloat": return bits(Number(I(1)));                           // round to nearest, ties to even
    case "tof32": return bits(Math.fround(Number(I(1))));
    // ---- f32 (NUM3): the value of each operation is rounded to 32 bits
    case "f32.of": return bits(Math.fround(F(0)));
    case "f32.add": return bits(Math.fround(Math.fround(F(0)) + Math.fround(F(1))));
    case "f32.mul": return bits(Math.fround(Math.fround(F(0)) * Math.fround(F(1))));
    case "f32.div": return bits(Math.fround(Math.fround(F(0)) / Math.fround(F(1))));
    // ---- float
    case "f.text": return JSON.stringify(String(F(0)));
    case "f.rem": return bits(F(0) % F(1));
    default: throw new Error("no oracle for " + op);
  }
}

// ---- parse: the grammar that the critique recommends for int.parse and float.parse (NUM5)
const INT_RE = /^-?[0-9]+$/;
const FLOAT_RE = /^-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?$/;
function expectedParse(op: string, text: string): string {
  if (op === "p.int") {
    if (!INT_RE.test(text)) return "none";
    const v = BigInt(text);
    return v >= -MAX && v <= MAX ? String(v) : "none";
  }
  if (text === "NaN") return bits(NaN);
  if (text === "Infinity") return bits(Infinity);
  if (text === "-Infinity") return bits(-Infinity);
  return FLOAT_RE.test(text) ? bits(Number(text)) : "none";
}

// ---------------------------------------------------------------- curated cases
function curated(): { edges: string[]; parse: string[] } {
  const L: string[] = [];
  const add = (line: string, note = "") => L.push(note ? `${line} # ${note}` : line);
  const m = MAX;
  // + - * at the edges of the 53-bit range
  for (const [x, y] of [[m, 0n], [m, 1n], [m - 1n, 1n], [-m, -1n], [-m, 0n], [m, m], [-m, -m], [m, -m], [4503599627370496n, 4503599627370495n],
    [4503599627370496n, 4503599627370496n], [0n, 0n], [-1n, 1n], [2147483647n, 1n], [-2147483648n, -1n], [4294967295n, 1n]] as [bigint, bigint][]) add(`a.add ${x} ${y}`);
  for (const [x, y] of [[m, 0n], [m, -1n], [-m, 1n], [-m, 0n], [0n, m], [0n, -m], [-m, m], [m, m], [-1n, m], [-2n, m], [0n, 0n],
    [-2147483648n, 1n], [0n, -2147483648n]] as [bigint, bigint][]) add(`a.sub ${x} ${y}`);
  for (const [x, y, n] of [[94906265n, 94906265n, "largest square in range"], [94906266n, 94906266n, "first square out of range"],
    [94906265n, 94906266n, ""], [94906267n, 94906265n, ""], [m, 1n, ""], [m, -1n, ""], [-m, -1n, ""], [m, 2n, ""], [4503599627370496n, 2n, "2^53"],
    [4503599627370495n, 2n, ""], [-4503599627370496n, 2n, "-2^53"], [3n, 3002399751580330n, ""], [3n, 3002399751580331n, ""],
    [4294967296n, 4294967296n, "2^64: the 64-bit product wraps to 0"], [4294967296n, 2147483648n, "2^63: the 64-bit product wraps to the minimum"],
    [3037000500n, 3037000500n, "above 2^63"], [-3037000500n, 3037000500n, ""], [9007199254740991n, 9007199254740991n, ""],
    [-9007199254740991n, 9007199254740991n, ""], [1n << 26n, 1n << 26n, "2^52"], [1n << 26n, 1n << 27n, "2^53"], [(1n << 27n) - 1n, 1n << 26n, ""],
    [0n, -5n, "0 * -5 is -0 in JavaScript: the result must be 0"], [-3n, 0n, "-0 in JavaScript"], [0n, 0n, ""], [-1n, -1n, ""],
    [65536n, 65536n, ""], [46341n, 46341n, ""], [2147483647n, 2147483647n, ""], [-2147483648n, -2147483648n, ""], [123456789n, 987654n, ""],
    [-123456789n, 72957603n, ""], [-123456789n, 72957604n, ""]] as [bigint, bigint, string][]) add(`a.mul ${x} ${y}`, n);
  for (const x of [0n, 1n, -1n, m, -m]) add(`a.neg ${x}`, x === 0n ? "-0 in JavaScript" : "");
  // a.div(b) and % with negative operands and with zero
  for (const [x, y] of [[7n, 2n], [-7n, 2n], [7n, -2n], [-7n, -2n], [6n, 3n], [-6n, 3n], [0n, 5n], [0n, -5n], [1n, 2n], [-1n, 2n], [5n, 0n], [0n, 0n],
    [-5n, 0n], [m, 1n], [m, -1n], [-m, -1n], [-m, 1n], [m, m], [-m, m], [m, 2n], [-m, 2n], [m, 3n], [m - 1n, m], [1n, m], [-1n, m],
    [9007199254740990n, 94906265n], [-9007199254740990n, 94906265n], [9007199254740991n, 4503599627370496n], [-4n, 2n], [4n, -2n]] as [bigint, bigint][]) {
    add(`a.div ${x} ${y}`);
    add(`a.rem ${x} ${y}`, x === -4n || x === 0n && y === -5n ? "-0 in JavaScript" : "");
    add(`a.fdiv ${x} ${y}`);
  }
  // **
  for (const [x, y] of [[2n, 0n], [2n, 1n], [2n, 10n], [2n, 52n], [2n, 53n], [-2n, 52n], [-2n, 53n], [-2n, 51n], [3n, 33n], [3n, 34n], [-3n, 33n],
    [10n, 15n], [10n, 16n], [0n, 0n], [0n, 5n], [7n, 0n], [-7n, 0n], [1n, m], [-1n, m], [-1n, m - 1n], [0n, m], [2n, -1n], [1n, -1n], [0n, -1n],
    [94906265n, 2n], [94906266n, 2n], [208063n, 3n], [208064n, 3n], [5n, 22n], [5n, 23n], [2n, 64n], [2n, 1000n], [m, 1n], [m, 2n], [-m, 1n], [3n, 2n]] as [bigint, bigint][]) add(`a.pow ${x} ${y}`);
  // float to int: Math.floor, Math.round, Math.trunc, Math.ceil (they return `int`, and trap on NaN and out of range)
  const fl = [0, -0, 0.5, -0.5, 1.5, -1.5, 2.5, -2.5, 3.5, -3.5, 0.49999999999999994, -0.49999999999999994, 0.5000000000000001, -0.5000000000000001,
    1e-320, -1e-320, 5e-324, -5e-324, 0.1, -0.1, 0.9999999999999999, -0.9999999999999999, 1, -1, 1.4999999999999998, 4503599627370495.5,
    -4503599627370495.5, 4503599627370496, 4503599627370497, -4503599627370497, 2251799813685247.5, 2251799813685248.5, 9007199254740990,
    9007199254740991, -9007199254740991, 9007199254740992, -9007199254740992, 9007199254740994, 1e16, -1e16, 1e300, -1e300, 1.7976931348623157e308,
    NaN, Infinity, -Infinity, 2147483647.5, -2147483648.5, 4294967295.5, 123456789.5, -123456789.5, 1e15 + 0.5, -(1e15 + 0.5), 0.3, -0.7];
  for (const op of ["a.round", "a.floor", "a.trunc", "a.ceil"]) for (const x of fl) add(`${op} ${bits(x)}`, String(Object.is(x, -0) ? "-0" : x));
  for (const x of [0n, m, -m, 1000000n, -1n]) add(`a.text ${x}`);
  // 32-bit designs
  const e32 = [[2147483647n, 1n], [2147483647n, 0n], [-2147483648n, -1n], [-2147483648n, 1n], [2147483647n, 2147483647n], [-2147483648n, -2147483648n],
    [46340n, 46340n], [46341n, 46341n], [65536n, 65536n], [-2147483648n, 2147483647n], [0n, -5n], [7n, 2n], [-7n, 2n], [7n, -2n], [-7n, -2n], [5n, 0n],
    [0n, 0n], [-2147483648n, 2n], [1n, -2147483648n], [-4n, 2n], [123456n, 17395n], [123456n, 17396n], [-123456n, 17396n]] as [bigint, bigint][];
  for (const d of ["b", "c"]) {
    for (const [x, y] of e32) for (const op of ["add", "sub", "mul", "div", "rem"]) add(`${d}.${op} ${x} ${y}`);
    for (const x of [0n, 1n, 2147483647n, -2147483648n]) add(`${d}.neg ${x}`);
  }
  // fixed-width types
  for (const t of TYPES) {
    const a = lo(t), b = hi(t), w = BigInt(t.bits);
    const pairs: [bigint, bigint][] = [[b, 1n], [a, 1n], [b, b], [a, b], [1n, b], [0n, 1n], [b / 2n, 3n], [(b / 3n) | 1n, 7n]];
    if (t.signed) pairs.push([a, -1n], [-1n, -1n], [-7n, 2n], [7n, -2n], [a, a]);
    for (const [x, y] of pairs) for (const op of ["add", "sub", "mul", "div", "rem", "and", "or", "xor"]) add(`w.${op} ${t.name} ${x} ${y}`);
    add(`w.div ${t.name} ${b} 0`); add(`w.rem ${t.name} ${b} 0`);
    for (const x of t.signed ? [1n, -1n, a, b, -8n] : [1n, b, b - 7n]) {
      for (const n of [0n, 1n, w - 1n, w, w + 1n, 2n * w - 1n, 3n]) { add(`w.shl ${t.name} ${x} ${n}`, n >= w ? "count >= width" : ""); add(`w.shr ${t.name} ${x} ${n}`, n >= w ? "count >= width" : ""); }
      add(`w.neg ${t.name} ${x}`); add(`w.not ${t.name} ${x}`);
    }
  }
  // conversions
  const names = ["int", ...TYPES.map((t) => t.name)];
  const rangeOf = (n: string): [bigint, bigint] => (n === "int" ? [-MAX, MAX] : [lo(ty(n)), hi(ty(n))]);
  for (const s of names) for (const t of names) {
    if (s === t) continue;
    const [sl, sh] = rangeOf(s), [tl, th] = rangeOf(t);
    const vals = new Set<bigint>([0n, 1n, sl, sh, tl, th, tl - 1n, th + 1n, -1n, th / 2n + 1n, sh - 1n, sl + 1n]);
    for (const v of [...vals].filter((v) => v >= sl && v <= sh).sort((p, q) => (p < q ? -1 : 1))) {
      add(`conv ${s} ${t} ${v}`);
      if (t !== "int") add(`wrap ${s} ${t} ${v}`);
    }
  }
  for (const [s, v] of [["int", m], ["int", -m], ["int", 0n], ["i64", 2n ** 63n - 1n], ["i64", -(2n ** 63n)], ["i64", 2n ** 53n + 1n], ["i64", 2n ** 53n + 3n],
    ["i64", 2n ** 60n + 129n], ["u64", 2n ** 64n - 1n], ["u64", 2n ** 64n - 1025n], ["u64", 2n ** 63n], ["u64", 2n ** 53n + 1n], ["i32", -2147483648n],
    ["u32", 4294967295n], ["i64", 123456789012345678n], ["u64", 12345678901234567890n], ["i64", -9223372036854775807n], ["u64", 9223372036854775809n]] as [string, bigint][]) add(`tofloat ${s} ${v}`);
  for (const [s, v] of [["int", m], ["int", 16777217n], ["int", 16777219n], ["i32", 2147483647n], ["u64", 2n ** 64n - 1n], ["i64", -(2n ** 63n)], ["int", 0n]] as [string, bigint][]) add(`tof32 ${s} ${v}`);
  add("tof32 i64 1152921573326323713", "2^60 + 2^36 + 1: one rounding gives 2^60 + 2^37, the rule `f32(float(x))` gives 2^60");
  // f32
  for (const x of [0.1, 0.2, 1 / 3, 16777217, 3.4028234663852886e38, 3.4028235677973366e38, 1e39, -1e39, 1e-46, 1.401298464324817e-45, 7.006492321624085e-46, NaN, -0, 1.0000000596046448]) add(`f32.of ${bits(x)}`, String(x));
  for (const [x, y] of [[0.1, 0.2], [16777216, 1], [1e38, 1e38], [1e-30, 1e-30], [1 / 3, 3], [0.7, 0.1]]) for (const op of ["add", "mul", "div"]) add(`f32.${op} ${bits(x)} ${bits(y)}`, `${x} ${y}`);
  for (const [x, y] of [[5.5, 2], [-5.5, 2], [5.5, -2], [-5.5, -2], [1, 0], [0, 1], [-0, 1], [Infinity, 2], [2, Infinity], [1e308, 1e-308], [4, 2], [-4, 2]]) add(`f.rem ${bits(x)} ${bits(y)}`, `${x} % ${y}`);

  // parse
  const ints = ["0", "-0", "7", "-7", "007", "+5", " 5", "5 ", "", "-", "+", "1_000", "0x10", "0b11", "1e3", "1.0", "1.", "9007199254740991", "9007199254740992",
    "-9007199254740991", "-9007199254740992", "99999999999999999999", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "12a", "a12",
    "٣", "１２", "--5", "5-", "\t5", "0000000000000000000000000000000000012", "Infinity", "NaN", "1,000", "²"];
  const floats = ["0", "-0", "1", "-1", "1.5", "-1.5", "1.", ".5", "-.5", "1e3", "1E3", "1e+3", "1e-3", "1.5e3", "1e", "e3", "1e+", "0x1p3", "0x10", "1f", "1d", "1.0f",
    "NaN", "nan", "-NaN", "Infinity", "-Infinity", "+Infinity", "inf", "-inf", "infinity", "INFINITY", " 1", "1 ", "", "-", "+1", "--1", "1,5", "1_000.5", "0.1", "0.30000000000000004",
    "1e999", "-1e999", "1e-999", "-1e-999", "4.9e-324", "5e-324", "2.4703282292062327e-324", "2.4703282292062328e-324", "2.2250738585072014e-308",
    "2.2250738585072011e-308", "1.7976931348623157e308", "1.7976931348623158e308", "1.7976931348623159e308", "9007199254740993", "9007199254740995",
    "1e23", "8.41e21", "123456789012345678901234567890", "0.1000000000000000055511151231257827021181583404541015625",
    "0.500000000000000166533453693773481063544750213623046875", "1.00000000000000011102230246251565404236316680908203125",
    "1.00000000000000011102230246251565404236316680908203124", "1.00000000000000011102230246251565404236316680908203126", "007.50", "1e0003", "٣.٥", "1.5e3.2", "1..5", "1e1e1", "\t1"];
  const P = [...ints.map((t) => `p.int |${t}|`), ...floats.map((t) => `p.float |${t}|`)];
  return { edges: L, parse: P };
}

/** The table of the float text test (NUM5): every layout of ECMAScript `Number::toString`, and the hard cases of the digit algorithms. */
function floatTable(): number[] {
  const v: number[] = [0, -0, NaN, Infinity, -Infinity, 1e21, 1e-7, 0.1 + 0.2, 0.1 + 0.7, 1, -1, 0.5, -0.5, 1.5, 100, 1e6, 123456789, 0.1, 0.2, 0.3,
    // the two limits of the plain layout: 10^21 above, 10^-6 below
    1e20, 999999999999999900000, 123456789012345680000, 1.2345678901234568e21, 1e22, 1.5e21, 1e-6, 0.000001234, 1.234e-7, 9.999999e-7, 0.00001, 1.5e-7,
    // whole numbers at the edges of the 53 bits and above
    2147483647, 2147483648, 4294967295, 4294967296, 9007199254740991, 9007199254740992, 9007199254740994, 1e15, 1e16, 1e17, 123456789012345680,
    9223372036854775807, 18446744073709551615, 4503599627370495.5, 4503599627370496, 1e15 + 0.5, 0.9999999999999999, 1.0000000000000002,
    // subnormals and the ends of the range
    5e-324, 1e-323, 1.5e-323, 2e-323, 2.5e-323, 3e-323, 4.4e-323, 9.4e-323, 9.9e-323, 1e-322, 4.94e-322, 9.88e-322, 1e-320, 1.2345e-315, 1e-310,
    2.2250738585072009e-308, 2.225073858507201e-308, 2.2250738585072014e-308, 4.450147717014403e-308, 1.7976931348623157e308, 8.98846567431158e307,
    // values that old digit algorithms print with one digit too many, and classic hard cases
    5.684341886080802e-14, 1e23, 9.999999999999999e22, 8.41e21, 2e23, 5e22, 4.35, 2.675, 1.005, 123456.789, Math.PI, Math.E, 1 / 3, 2 / 3, 1e100, 1.7e-100,
    1.234e50, 2.2e-16, 2.220446049250313e-16, 1.1102230246251565e-16, 9.5e-5, 0.000123, 6.02214076e23, 6.62607015e-34, 299792458, 1.602176634e-19,
    // two candidates at the same distance: the one with the even last digit (Rust `{}` gives the other one)
    662936471232937.25, 1709448349065955.75, 100000000000000.125, 100000000000000.375, 10000000000000.0625, -662936471232937.25,
    4.9e-324, 7.2057594037927933e16, 1.8446744073709552e19, 3.4028234663852886e38, 1.401298464324817e-45, 16777217, 0.30000000000000004, 0.7999999999999999];
  for (let e = -25; e <= 25; e++) v.push(Number(`1e${e}`), Number(`-2.5e${e}`));                     // powers of ten on both sides of the limits
  for (let e = -80; e <= 80; e += 8) v.push(2 ** e);                                                 // powers of two
  let d = "1.";
  for (let k = 2; k <= 9; k++) { d += String(k); v.push(Number(d), Number(d + "e-9"), Number(d + "e30")); } // 2 to 9 digits
  for (let k = 1; k <= 9; k++) v.push(k / 10, k * 1e21, k * 1e-7);
  return v;
}

/** Cases that show what each language answers without a helper. They have no expected result: the README shows the answers side by side. */
function nativeCases(): string[] {
  const L: string[] = [];
  for (const x of [0.5, 1.5, 2.5, -0.5, -1.5, -2.5, 0.49999999999999994]) L.push(`n.round ${bits(x)} # ${x}`);
  for (const x of [2.9, -2.9, 1e19, -1e19, 4294967296.5, NaN, Infinity]) L.push(`n.toint ${bits(x)} # ${x}`);
  for (const x of [100, 0.1 + 0.2, 1e21, 1e-7, 1e7, 0.001, 0.0001, 5e-324, 1e16, -0, NaN, Infinity]) L.push(`n.text ${bits(x)} # ${Object.is(x, -0) ? "-0" : x}`);
  for (const [x, y] of [[7, 2], [-7, 2], [-2147483648, -1], [7, 0]]) L.push(`n.div32 ${x} ${y}`, `n.rem32 ${x} ${y}`);
  L.push("n.rem32 -4 2", "n.shl32 1 31", "n.shl32 1 32", "n.shl32 1 33", "n.i2f32 16777217", "n.i2f32 1152921573326323713 # 2^60 + 2^36 + 1");
  for (const [x, y] of [[1, Infinity], [-1, Infinity], [1, NaN], [NaN, 0], [0, 0], [-8, 1 / 3], [2, 0.5], [10, -2]]) L.push(`n.pow ${bits(x)} ${bits(y)} # ${x} ** ${y}`);
  return L;
}

// ---------------------------------------------------------------- random cases (seeded)
let rs = 0x9e3779b97f4a7c15n;
function r64(): bigint {
  rs ^= rs << 13n; rs = BigInt.asUintN(64, rs); rs ^= rs >> 7n; rs ^= rs << 17n; rs = BigInt.asUintN(64, rs);
  return rs;
}
const rn = (n: number): number => Number(r64() % BigInt(n));
/** A whole number in [-limit, limit], with a bias toward the edges and toward small values. */
function rint(limit: bigint): bigint {
  const k = rn(6);
  const sign = rn(2) === 0 ? 1n : -1n;
  if (k === 0) return sign * (limit - BigInt(rn(4)));
  if (k === 1) return sign * BigInt(rn(1000));
  if (k === 2) return sign * (r64() % (limit + 1n));
  const v = r64() % (1n << BigInt(rn(limit.toString(2).length) + 1));
  return sign * (v > limit ? limit : v);
}
function rfloat(): number {
  const k = rn(6);
  if (k === 0) return fromBits("f:" + r64().toString(16).padStart(16, "0"));
  if (k === 1) return (Number(r64() % (1n << 54n)) - 2 ** 53) / 2;                // halves around the whole range of int
  if (k === 2) return (rn(2_000_001) - 1_000_000) / 2;
  if (k === 3) return Number(rint(MAX + 1000n)) + [0, 0.5, -0.5, 0.25][rn(4)]!;
  if (k === 4) return (rn(2001) - 1000) / 1000;
  return Number(rint(1n << 40n)) / 2 ** rn(20);
}
function random(count: number): string[] {
  const L: string[] = [];
  const per = Math.floor(count / 10);
  for (let i = 0; i < per * 2; i++) {
    const op = ["add", "sub", "mul"][i % 3]!;
    const x = rint(MAX), y = op === "mul" && rn(2) === 0 ? rint(1n << BigInt(rn(40) + 1)) : rint(MAX);
    L.push(`a.${op} ${x} ${y}`);
  }
  for (let i = 0; i < per; i++) { const x = rint(MAX), y = rn(3) === 0 ? rint(MAX) : rint(1n << BigInt(rn(30) + 1)); L.push(`a.div ${x} ${y}`, `a.rem ${x} ${y}`, `a.fdiv ${x} ${y}`); }
  for (let i = 0; i < per; i++) L.push(`a.pow ${rint(BigInt(1 << (rn(10) + 1)))} ${rn(60) - 2}`);
  for (let i = 0; i < per * 2; i++) L.push(`${["a.round", "a.floor", "a.trunc", "a.ceil"][i % 4]} ${bits(rfloat())}`);
  for (let i = 0; i < per; i++) {
    const d = i % 2 === 0 ? "b" : "c", op = ["add", "sub", "mul", "div", "rem"][rn(5)]!;
    L.push(`${d}.${op} ${rint(I32_MAX)} ${rn(4) === 0 ? rint(100n) : rint(I32_MAX)}`);
  }
  for (let i = 0; i < per * 2; i++) {
    const t = TYPES[rn(8)]!, op = ["add", "sub", "mul", "div", "rem", "shl", "shr", "and", "or", "xor"][rn(10)]!;
    const v = () => { const x = r64() % (hi(t) - lo(t) + 1n) + lo(t); return rn(4) === 0 ? lo(t) + BigInt(rn(3)) : rn(4) === 0 ? hi(t) - BigInt(rn(3)) : x; };
    L.push(`w.${op} ${t.name} ${v()} ${op === "shl" || op === "shr" ? BigInt(rn(t.bits * 2)) : v()}`);
  }
  const names = ["int", ...TYPES.map((t) => t.name)];
  for (let i = 0; i < per; i++) {
    const s = names[rn(9)]!, t = names[rn(9)]!;
    const [sl, sh] = s === "int" ? [-MAX, MAX] : [lo(ty(s)), hi(ty(s))];
    const raw = rn(3) === 0 ? sl + BigInt(rn(300)) : rn(2) === 0 ? sh - BigInt(rn(300)) : r64() % (sh - sl + 1n) + sl;
    const v = raw < sl ? sl : raw > sh ? sh : raw;
    L.push(`conv ${s} ${t} ${v}`);
    if (t !== "int") L.push(`wrap ${s} ${t} ${v}`);
    if (rn(4) === 0) L.push(`tofloat ${s} ${v}`);
  }
  return L;
}

function withExpected(lines: string[]): string[] {
  return lines.map((line) => {
    const body = line.split(" # ")[0]!.split(" ");
    return `${line} => ${expected(body[0]!, body.slice(1))}`;
  });
}

const [mode, target, countArg] = process.argv.slice(2);
if (mode === "curated") {
  const c = curated();
  mkdirSync(target!, { recursive: true });
  writeFileSync(join(target!, "edges.in"), c.edges.join("\n") + "\n");
  writeFileSync(join(target!, "edges.expected"), withExpected(c.edges).join("\n") + "\n");
  writeFileSync(join(target!, "parse.in"), c.parse.join("\n") + "\n");
  writeFileSync(join(target!, "parse.expected"), c.parse.map((l) => `${l} => ${expectedParse(l.slice(0, l.indexOf(" ")), l.slice(l.indexOf("|") + 1, l.lastIndexOf("|")))}`).join("\n") + "\n");
  const table = floatTable().map((x) => `f.text ${bits(x)}`);
  writeFileSync(join(target!, "floattext.in"), table.join("\n") + "\n");
  writeFileSync(join(target!, "floattext.expected"), withExpected(table).join("\n") + "\n");
  writeFileSync(join(target!, "native.in"), nativeCases().join("\n") + "\n");
  console.log(`${c.edges.length} edge cases, ${c.parse.length} parse cases, ${table.length} float text cases, ${nativeCases().length} native cases`);
} else if (mode === "random") {
  const lines = random(Number(countArg ?? 20000));
  mkdirSync(target!, { recursive: true });
  writeFileSync(join(target!, "random.in"), lines.join("\n") + "\n");
  writeFileSync(join(target!, "random.expected"), withExpected(lines).join("\n") + "\n");
  console.log(`${lines.length} random cases`);
} else if (mode === "doubles") {
  // Random doubles of several kinds: any bit pattern, short decimals, whole numbers, values near powers of ten, subnormals.
  const n = Number(countArg ?? 1_000_000);
  const out = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const k = i % 8;
    let x: number;
    if (k <= 2) x = fromBits("f:" + r64().toString(16).padStart(16, "0"));
    else if (k === 3) x = Number(r64() % 1_000_000_000n) / 10 ** rn(12);              // short decimals: 12.34, 0.000567
    else if (k === 4) x = Number(r64() % (1n << BigInt(rn(63) + 1)));                  // whole numbers of every size
    else if (k === 5) x = Number(`${rn(9) + 1}e${rn(640) - 320}`) * (1 + (rn(5) - 2) * 2 ** -52); // next to powers of ten
    else if (k === 6) x = fromBits("f:" + (r64() % (1n << 52n)).toString(16).padStart(16, "0")); // subnormals
    else x = (rn(2) ? 1 : -1) * Number(r64() % 100_000n) / 100 * 10 ** (rn(40) - 20);
    out[i] = Number.isNaN(x) ? NaN : x;
  }
  writeFileSync(target!, new Uint8Array(out.buffer));
  console.log(`${n} doubles`);
} else if (mode === "math") {
  const n = Number(countArg ?? 20000);
  const L: string[] = [];
  const sp = [0, -0, 1, -1, 2, 0.5, -0.5, 3, -2, Infinity, -Infinity, NaN, 1e-320, 1e300, 10, 1024];
  for (const x of sp) for (const y of sp) L.push(`f.pow ${bits(x)} ${bits(y)}`);
  for (let i = 0; i < n; i++) {
    const x = [() => rn(20000) / 100, () => 10, () => 2, () => 1 + (rn(2001) - 1000) / 1e6, () => rn(1000) / 1000, () => -rn(50)][rn(6)]!();
    const y = [() => rn(60) - 30, () => (rn(6001) - 3000) / 100, () => 0.5, () => 1 / 3, () => rn(700) - 350][rn(5)]!();
    L.push(`f.pow ${bits(x)} ${bits(y)}`);
  }
  for (let i = 0; i < n; i++) {
    const x = (rn(2_000_001) - 1_000_000) / 1000;
    L.push(`f.exp ${bits(x / 2)}`, `f.log ${bits(Math.abs(x) + rn(1000) / 1e6)}`, `f.sin ${bits(x)}`, `f.sqrt ${bits(Math.abs(x))}`);
  }
  mkdirSync(target!, { recursive: true });
  writeFileSync(join(target!, "math.in"), L.join("\n") + "\n");
  console.log(`${L.length} math cases`);
} else {
  console.error("usage: gen_cases.ts curated|random|doubles|math ...");
  process.exit(2);
}
