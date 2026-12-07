// Number kernels, TypeScript target (Node and Bun). Run: see ../README.md (run.sh does it).
//   node ts/bench_main.ts <build dir>/ts/kernels_gen.ts
//   bun  ts/bench_main.ts <build dir>/ts/kernels_gen.ts
import { H, makeData } from "./harness.ts";
import { at, atOpt, indexTrap } from "./rt.ts";

const gen = await import(process.argv[2]!);
const h = new H();
const d = makeData();

// ---- K4: fixed-width wrapping types (NUM3). The same code in designs A, B and C.
function fnv1a32(data: Uint8Array): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < data.length; i++) {
    h = Math.imul(h ^ data[i]!, 0x01000193) >>> 0;
  }
  return h;
}
// `u8[]` as a plain array of numbers (what "arrays are native" gives without a byte type)
function fnv1a32Array(data: number[]): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < data.length; i++) {
    h = Math.imul(h ^ data[i]!, 0x01000193) >>> 0;
  }
  return h;
}
// `u64` is a bigint (NUM3)
function fnv1a64(data: Uint8Array): bigint {
  let h = 0xcbf29ce484222325n;
  for (let i = 0; i < data.length; i++) {
    h = BigInt.asUintN(64, (h ^ BigInt(data[i]!)) * 0x100000001b3n);
  }
  return BigInt.asIntN(64, h);
}

// ---- 64-bit values in designs B and C: `i64` is a bigint (NUM3, wrapping)
function sumBigI64(xs: bigint[]): bigint {
  let s = 0n;
  for (let i = 0; i < xs.length; i++) {
    s = BigInt.asIntN(64, s + xs[i]!);
  }
  return s;
}
function sumBigI64Typed(xs: BigInt64Array): bigint {
  let s = 0n;
  for (let i = 0; i < xs.length; i++) {
    s = BigInt.asIntN(64, s + xs[i]!);
  }
  return s;
}
function formatBigI64(n: number, base: bigint): number {
  let out = "";
  for (let i = 0; i < n; i++) {
    const v = BigInt.asIntN(64, base + BigInt(Math.imul(i, 7919) % 1000003));
    out += `${v},`;
  }
  return out.length;
}

// ---- The spellings of the bounds check of `xs[i]` (ERR4), with wrapping 32-bit index arithmetic.
// `??`: the test for `undefined` (element types without `undefined`). `len`: the comparison with `xs.length`.
function dotNone(a: number[], b: number[]): number {
  const n = Math.min(a.length, b.length);
  let s = 0;
  for (let i = 0; i < n; i++) s = (s + Math.imul(a[i]!, b[i]!)) | 0;
  return s;
}
function dotNullish(a: number[], b: number[]): number {
  const n = Math.min(a.length, b.length);
  let s = 0;
  for (let i = 0; i < n; i++) s = (s + Math.imul(a[i] ?? indexTrap(), b[i] ?? indexTrap())) | 0;
  return s;
}
function dotLenCond(a: number[], b: number[]): number {
  const n = Math.min(a.length, b.length);
  let s = 0, u = 0;
  for (let i = 0; i < n; i++) {
    s = (s + Math.imul((u = i) < 0 || u >= a.length ? indexTrap() : a[u]!, (u = i) < 0 || u >= b.length ? indexTrap() : b[u]!)) | 0;
  }
  return s;
}
function dotLenIf(a: number[], b: number[]): number {
  const n = Math.min(a.length, b.length);
  let s = 0;
  for (let i = 0; i < n; i++) {
    if (i < 0 || i >= a.length) indexTrap();
    if (i < 0 || i >= b.length) indexTrap();
    s = (s + Math.imul(a[i]!, b[i]!)) | 0;
  }
  return s;
}
function dotCallAt(a: number[], b: number[]): number {
  const n = Math.min(a.length, b.length);
  let s = 0;
  for (let i = 0; i < n; i++) s = (s + Math.imul(at(a, i), at(b, i))) | 0;
  return s;
}
function dotCallAtOpt(a: number[], b: number[]): number {
  const n = Math.min(a.length, b.length);
  let s = 0;
  for (let i = 0; i < n; i++) s = (s + Math.imul(atOpt(a, i), atOpt(b, i))) | 0;
  return s;
}

function mmNone(a: number[], b: number[], c: number[], n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = a[(Math.imul(i, n) + k) | 0]!;
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        c[ij] = c[ij]! + aik * b[(Math.imul(k, n) + j) | 0]!;
      }
    }
  }
}
function mmNullish(a: number[], b: number[], c: number[], n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = a[(Math.imul(i, n) + k) | 0] ?? indexTrap();
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        c[ij] = (c[ij] ?? indexTrap()) + aik * (b[(Math.imul(k, n) + j) | 0] ?? indexTrap());
      }
    }
  }
}
function mmLenCond(a: number[], b: number[], c: number[], n: number): void {
  let u = 0;
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = (u = (Math.imul(i, n) + k) | 0) < 0 || u >= a.length ? indexTrap() : a[u]!;
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        c[ij] = ((u = ij) < 0 || u >= c.length ? indexTrap() : c[u]!) + aik * ((u = (Math.imul(k, n) + j) | 0) < 0 || u >= b.length ? indexTrap() : b[u]!);
      }
    }
  }
}
function mmLenIf(a: number[], b: number[], c: number[], n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const ik = (Math.imul(i, n) + k) | 0;
      if (ik < 0 || ik >= a.length) indexTrap();
      const aik = a[ik]!;
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        if (ij < 0 || ij >= c.length) indexTrap();
        const kj = (Math.imul(k, n) + j) | 0;
        if (kj < 0 || kj >= b.length) indexTrap();
        c[ij] = c[ij]! + aik * b[kj]!;
      }
    }
  }
}
function mmCallAt(a: number[], b: number[], c: number[], n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = at(a, (Math.imul(i, n) + k) | 0);
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        c[ij] = at(c, ij) + aik * at(b, (Math.imul(k, n) + j) | 0);
      }
    }
  }
}
function mmCallAtOpt(a: number[], b: number[], c: number[], n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = atOpt(a, (Math.imul(i, n) + k) | 0);
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        c[ij] = atOpt(c, ij) + aik * atOpt(b, (Math.imul(k, n) + j) | 0);
      }
    }
  }
}
// The check of a store `c[ij] = v` alone (the reads are not checked here).
function mmStoreLen(a: number[], b: number[], c: number[], n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = a[(Math.imul(i, n) + k) | 0]!;
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        const v = c[ij]! + aik * b[(Math.imul(k, n) + j) | 0]!;
        if (ij < 0 || ij >= c.length) indexTrap();
        c[ij] = v;
      }
    }
  }
}
function mmStoreReadFirst(a: number[], b: number[], c: number[], n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = a[(Math.imul(i, n) + k) | 0]!;
      for (let j = 0; j < n; j++) {
        const ij = (Math.imul(i, n) + j) | 0;
        const v = c[ij]! + aik * b[(Math.imul(k, n) + j) | 0]!;
        c[ij] ?? indexTrap();
        c[ij] = v;
      }
    }
  }
}
h.bench("fnv1a32", "NUM3", fnv1a32, d.bytes8);
h.bench("fnv1a32", "NUM3 number[]", fnv1a32Array, d.bytes);
h.bench("fnv1a64", "NUM3", fnv1a64, d.bytes8);

gen.runSmall(h, d); // every helper and every kernel sees only small whole numbers here
h.bench("dot", "idx none", dotNone, d.da, d.db);
h.bench("dot", "idx ??", dotNullish, d.da, d.db);
h.bench("dot", "idx len ?:", dotLenCond, d.da, d.db);
h.bench("dot", "idx len if", dotLenIf, d.da, d.db);
h.bench("dot", "idx call at (??)", dotCallAt, d.da, d.db);
h.bench("dot", "idx call atOpt (len)", dotCallAtOpt, d.da, d.db);
h.bench("matmul", "idx none", h.mat, mmNone, d.ma, d.mb, d.matN);
h.bench("matmul", "idx ??", h.mat, mmNullish, d.ma, d.mb, d.matN);
h.bench("matmul", "idx len ?:", h.mat, mmLenCond, d.ma, d.mb, d.matN);
h.bench("matmul", "idx len if", h.mat, mmLenIf, d.ma, d.mb, d.matN);
h.bench("matmul", "idx call at (??)", h.mat, mmCallAt, d.ma, d.mb, d.matN);
h.bench("matmul", "idx call atOpt (len)", h.mat, mmCallAtOpt, d.ma, d.mb, d.matN);
h.bench("matmul", "idx store len if", h.mat, mmStoreLen, d.ma, d.mb, d.matN);
h.bench("matmul", "idx store read first", h.mat, mmStoreReadFirst, d.ma, d.mb, d.matN);

gen.runBig(h, d); // now the shared helpers addA, mulA, at see values above 2^31
const big64 = d.big.map((x) => BigInt(x));
h.bench("sumBig", "i64 bigint[]", sumBigI64, big64);
const big64Typed = BigInt64Array.from(big64);
h.bench("sumBig", "i64 BigInt64Array", sumBigI64Typed, big64Typed);
h.bench("formatBig", "i64 bigint", formatBigI64, d.formatN, BigInt(d.bigBase));

gen.runLate(h, d); // fresh copies of the kernels, small values again: shows what the shared helpers lost
