// Edge-equivalence suite, TypeScript target (Node and Bun). Each case runs the code that an emitter prints for the operation,
// with the helpers of rt.ts. A trap is a CnTrap. A result that is -0 prints as "-0": it must never appear in an `int`.
//   node ts/edges.ts <cases.in> | --native-parse <parse.in> | --floattext <doubles.bin>
import { readFileSync, writeSync } from "node:fs";
import {
  CnTrap, rangeTrap, addA, subA, mulA, negA, divA, remA, powA, intFromFloat, addB, subB, mulB, divB, remB,
  divI32, remI32, divU32, remU32, divI64, divU64, remBig, toI8, toI16, toI32, toU8, toU16, toU32, toI64, toU64, intFromBig,
  intParse, floatParse,
} from "./rt.ts";

const engine: string = (globalThis as any).Bun ? "ts-bun" : "ts-node";
const M = 9007199254740991;
const view = new DataView(new ArrayBuffer(8));
function fbits(x: number): string {
  if (Number.isNaN(x)) return "f:7ff8000000000000";
  view.setFloat64(0, x);
  return "f:" + view.getBigUint64(0).toString(16).padStart(16, "0");
}
function pf(s: string): number {
  view.setBigUint64(0, BigInt("0x" + s.slice(2)));
  return view.getFloat64(0);
}
const int = (r: number): string => (Object.is(r, -0) ? "-0" : String(r));

// The inline spellings that the emitter prints in hot code (the same text as in gen.ts). They must agree with the helpers.
let t = 0, p = 0;
const inlAdd = (a: number, b: number): number => (t = a + b, t !== (t | 0) && (t > M || t < -M) && rangeTrap(), t);
const inlSub = (a: number, b: number): number => (t = a - b, t !== (t | 0) && (t > M || t < -M) && rangeTrap(), t);
const inlMul = (x: number, y: number): number => (t = Math.imul(x, y), t !== (p = x * y) && ((p > M || p < -M) && rangeTrap(), t = p), t);
function both(a: number, b: number, helper: (a: number, b: number) => number, inline: (a: number, b: number) => number): string {
  const run = (f: (a: number, b: number) => number): string => {
    try { return int(f(a, b)); } catch (e) { if (e instanceof CnTrap) return "trap"; throw e; }
  };
  const r = run(helper);
  if (r !== run(inline)) throw new Error(`the helper and the inline spelling differ for ${a} and ${b}`);
  if (r === "trap") rangeTrap();
  return r;
}

// Fixed-width types in a `number`: the narrowing expression and the mask of a shift count.
const NARROW: Record<string, { fix: (v: number) => number; mask: number; to: (v: number) => number }> = {
  i8: { fix: (v) => v << 24 >> 24, mask: 7, to: toI8 }, i16: { fix: (v) => v << 16 >> 16, mask: 15, to: toI16 },
  i32: { fix: (v) => v | 0, mask: 31, to: toI32 }, u8: { fix: (v) => v & 255, mask: 7, to: toU8 },
  u16: { fix: (v) => v & 65535, mask: 15, to: toU16 }, u32: { fix: (v) => v >>> 0, mask: 31, to: toU32 },
};
const isBig = (ty: string): boolean => ty === "i64" || ty === "u64";

function wopNum(ty: string, op: string, x: number, y: number): number {
  const { fix, mask } = NARROW[ty]!;
  const signed = ty[0] === "i";
  switch (op) {
    case "w.add": return fix(x + y);
    case "w.sub": return fix(x - y);
    case "w.mul": return fix(Math.imul(x, y));
    case "w.div": return signed ? fix(divI32(x, y)) : divU32(x, y);
    case "w.rem": return signed ? remI32(x, y) : remU32(x, y);
    case "w.shl": return fix(x << (y & mask));
    case "w.shr": return signed ? x >> (y & mask) : x >>> (y & mask);
    case "w.neg": return fix(-x);
    case "w.not": return fix(~x);
    case "w.and": return fix(x & y);
    case "w.or": return fix(x | y);
    default: return fix(x ^ y);
  }
}
function wopBig(ty: string, op: string, x: bigint, y: bigint): bigint {
  const fix = ty === "i64" ? (v: bigint) => BigInt.asIntN(64, v) : (v: bigint) => BigInt.asUintN(64, v);
  switch (op) {
    case "w.add": return fix(x + y);
    case "w.sub": return fix(x - y);
    case "w.mul": return fix(x * y);
    case "w.div": return ty === "i64" ? divI64(x, y) : divU64(x, y);
    case "w.rem": return remBig(x, y);
    case "w.shl": return fix(x << (y & 63n));
    case "w.shr": return x >> (y & 63n);
    case "w.neg": return fix(-x);
    case "w.not": return fix(~x);
    case "w.and": return fix(x & y);
    case "w.or": return fix(x | y);
    default: return fix(x ^ y);
  }
}
function conv(s: string, ty: string, text: string): string {
  if (isBig(s)) {
    const v = BigInt(text);
    if (isBig(ty)) return String(ty === "i64" ? toI64(v) : toU64(v));
    return ty === "int" ? int(intFromBig(v)) : int(NARROW[ty]!.to(Number(v)));
  }
  const v = Number(text);
  if (isBig(ty)) return String(ty === "i64" ? BigInt(v) : toU64(BigInt(v)));
  return ty === "int" ? int(v) : int(NARROW[ty]!.to(v));
}
function wrap(s: string, ty: string, text: string): string {
  if (isBig(ty)) return String(ty === "i64" ? BigInt.asIntN(64, BigInt(text)) : BigInt.asUintN(64, BigInt(text)));
  return int(NARROW[ty]!.fix(isBig(s) ? Number(BigInt.asIntN(32, BigInt(text))) : Number(text)));
}
const toFloat = (s: string, text: string): number => (isBig(s) ? Number(BigInt(text)) : Number(text));

function evalCase(op: string, a: string[]): string {
  const i = (k: number): number => Number(a[k]);
  const f = (k: number): number => pf(a[k]!);
  switch (op) {
    // design A
    case "a.add": return both(i(0), i(1), addA, inlAdd);
    case "a.sub": return both(i(0), i(1), subA, inlSub);
    case "a.mul": return both(i(0), i(1), mulA, inlMul);
    case "a.neg": return int(negA(i(0)));
    case "a.div": return int(divA(i(0), i(1)));
    case "a.rem": return int(remA(i(0), i(1)));
    case "a.pow": return int(powA(i(0), i(1)));
    case "a.fdiv": return fbits(i(0) / i(1));
    case "a.floor": return int(intFromFloat(Math.floor(f(0))));
    case "a.round": return int(intFromFloat(Math.round(f(0))));
    case "a.trunc": return int(intFromFloat(Math.trunc(f(0))));
    case "a.ceil": return int(intFromFloat(Math.ceil(f(0))));
    case "a.text": return `"${i(0)}"`;
    // design B
    case "b.add": return int(addB(i(0), i(1)));
    case "b.sub": return int(subB(i(0), i(1)));
    case "b.mul": return int(mulB(i(0), i(1)));
    case "b.neg": return int(subB(0, i(0)));
    case "b.div": return int(divB(i(0), i(1)));
    case "b.rem": return int(remB(i(0), i(1)));
    // design C
    case "c.add": return int((i(0) + i(1)) | 0);
    case "c.sub": return int((i(0) - i(1)) | 0);
    case "c.mul": return int(Math.imul(i(0), i(1)));
    case "c.neg": return int((0 - i(0)) | 0);
    case "c.div": return int(divI32(i(0), i(1)));
    case "c.rem": return int(remI32(i(0), i(1)));
    // conversions
    case "conv": return conv(a[0]!, a[1]!, a[2]!);
    case "wrap": return wrap(a[0]!, a[1]!, a[2]!);
    case "tofloat": return fbits(toFloat(a[0]!, a[1]!));
    case "tof32": return fbits(Math.fround(toFloat(a[0]!, a[1]!))); // `f32(float(x))`
    case "f32.of": return fbits(Math.fround(f(0)));
    case "f32.add": return fbits(Math.fround(Math.fround(f(0)) + Math.fround(f(1))));
    case "f32.mul": return fbits(Math.fround(Math.fround(f(0)) * Math.fround(f(1))));
    case "f32.div": return fbits(Math.fround(Math.fround(f(0)) / Math.fround(f(1))));
    // float
    case "f.text": return `"${f(0)}"`;
    case "f.rem": return fbits(f(0) % f(1));
    case "f.pow": return fbits(f(0) ** f(1));
    case "f.exp": return fbits(Math.exp(f(0)));
    case "f.log": return fbits(Math.log(f(0)));
    case "f.sin": return fbits(Math.sin(f(0)));
    case "f.sqrt": return fbits(Math.sqrt(f(0)));
    // what the language answers without a helper (the README shows these side by side)
    case "n.round": return `"${Math.round(f(0))}"${Object.is(Math.round(f(0)), -0) ? " (it is -0)" : ""}`;
    case "n.toint": return `Math.trunc: ${Math.trunc(f(0))}, | 0: ${f(0) | 0}`;
    case "n.text": return `"${f(0)}"`;
    case "n.div32": return `/ gives ${i(0) / i(1)}`;
    case "n.rem32": return int(i(0) % i(1));
    case "n.shl32": return int(i(0) << i(1));
    case "n.i2f32": return fbits(Math.fround(Number(BigInt(a[0]!)))) + " (no direct conversion: two roundings)";
    case "n.pow": return `"${f(0) ** f(1)}"`;
    default: {
      if (!op.startsWith("w.")) throw new Error("unknown operation " + op);
      const ty = a[0]!;
      return isBig(ty) ? String(wopBig(ty, op, BigInt(a[1]!), BigInt(a[2] ?? 0))) : int(wopNum(ty, op, Number(a[1]), Number(a[2] ?? 0)));
    }
  }
}

function evalLine(line: string, native: boolean): string {
  if (line.startsWith("p.")) {
    const text = line.slice(line.indexOf("|") + 1, line.lastIndexOf("|"));
    if (line.startsWith("p.int")) {
      const v = native ? parseInt(text, 10) : intParse(text);
      return v === undefined || Number.isNaN(v) ? "none" : int(v);
    }
    const v = native ? Number(text) : floatParse(text);
    return v === undefined || (native && Number.isNaN(v)) ? "none" : fbits(v);
  }
  const parts = line.split(" # ")[0]!.split(" ");
  try {
    return evalCase(parts[0]!, parts.slice(1));
  } catch (e) {
    if (e instanceof CnTrap) return "trap";
    throw e;
  }
}

function emit(lines: string[]): void {
  for (let s = 0; s < lines.length; s += 20000) {
    const chunk = Buffer.from(lines.slice(s, s + 20000).join("\n") + "\n");
    for (let off = 0; off < chunk.length;) {
      try { off += writeSync(1, chunk, off); } catch (e) { if ((e as { code?: string }).code !== "EAGAIN") throw e; }
    }
  }
}

const args = process.argv.slice(2);
if (args[0] === "--floattext") {
  const raw = readFileSync(args[1]!);
  const xs = new Float64Array(raw.buffer, raw.byteOffset, raw.byteLength / 8);
  const out: string[] = [];
  for (let k = 0; k < xs.length; k++) out.push(String(xs[k]));
  emit(out);
  let total = 0, best = Infinity;
  for (let round = 0; round < 5; round++) {
    const t0 = performance.now();
    for (let k = 0; k < xs.length; k++) total += String(xs[k]).length;
    best = Math.min(best, (performance.now() - t0) * 1e6 / xs.length);
  }
  console.error(`TIME\t${engine}\tfloat text\tno helper\t\`String(x)\` ${Math.round(best)} ns\t(${total})`);
} else {
  const native = args[0] === "--native-parse";
  const lines = readFileSync(args[native ? 1 : 0]!, "utf8").split("\n");
  if (lines[lines.length - 1] === "") lines.pop();
  emit(lines.map((line) => `${line} => ${evalLine(line, native)}`));
}
