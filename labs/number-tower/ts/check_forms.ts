// Spelling of a check in TypeScript: the same check written in several ways, on sum, dot and fib.
// Each form runs in its own process, so no form sees the type feedback of another one.
//   node ts/check_forms.ts list            prints the names
//   node ts/check_forms.ts sum.a_comma     runs one form   (bun: the same)
import { H, makeData } from "./harness.ts";

const M = 9007199254740991;
function rangeTrap(): never {
  throw new RangeError("int out of range");
}
// shared helpers (the "call" forms)
function addA2(a: number, b: number): number { const r = a + b; if (r > M || r < -M) rangeTrap(); return r; }
function mulA2(a: number, b: number): number { const r = a * b; if (r > M || r < -M) rangeTrap(); return r + 0; }
function addA(a: number, b: number): number { const t = a + b; if (t !== (t | 0) && (t > M || t < -M)) rangeTrap(); return t; }
function mulA(a: number, b: number): number { const t = Math.imul(a, b); const p = a * b; if (t === p) return t; if (p > M || p < -M) rangeTrap(); return p; }
function addB(a: number, b: number): number { const t = a + b; if (t !== (t | 0)) rangeTrap(); return t; }
function mulB(a: number, b: number): number { const t = Math.imul(a, b); if (t !== a * b) rangeTrap(); return t; }

// Names: a2 = design A with the two comparisons; a32 = design A, "int32 first"; b = design B; c = design C.
//        cond = `bad ? trap() : t`;  comma = `(t = ..., bad && trap(), t)`;  if = statement;  call = helper function.
const sum: Record<string, (xs: number[]) => number> = {
  none(xs) { let s = 0; for (let i = 0; i < xs.length; i++) s = s + xs[i]!; return s; },
  a2_cond(xs) { let s = 0, t = 0; for (let i = 0; i < xs.length; i++) s = (t = s + xs[i]!) > 9007199254740991 || t < -9007199254740991 ? rangeTrap() : t; return s; },
  a2_comma(xs) { let s = 0, t = 0; for (let i = 0; i < xs.length; i++) s = (t = s + xs[i]!, (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t); return s; },
  a2_if(xs) { let s = 0; for (let i = 0; i < xs.length; i++) { s = s + xs[i]!; if (s > 9007199254740991 || s < -9007199254740991) rangeTrap(); } return s; },
  a2_call(xs) { let s = 0; for (let i = 0; i < xs.length; i++) s = addA2(s, xs[i]!); return s; },
  a_safeint(xs) { let s = 0, t = 0; for (let i = 0; i < xs.length; i++) s = Number.isSafeInteger(t = s + xs[i]!) ? t : rangeTrap(); return s; },
  a32_comma(xs) { let s = 0, t = 0; for (let i = 0; i < xs.length; i++) s = (t = s + xs[i]!, t !== (t | 0) && (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t); return s; },
  a32_if(xs) { let s = 0; for (let i = 0; i < xs.length; i++) { s = s + xs[i]!; if (s !== (s | 0) && (s > 9007199254740991 || s < -9007199254740991)) rangeTrap(); } return s; },
  a32_call(xs) { let s = 0; for (let i = 0; i < xs.length; i++) s = addA(s, xs[i]!); return s; },
  b_cond(xs) { let s = 0, t = 0; for (let i = 0; i < xs.length; i++) s = (t = s + xs[i]!) !== (t | 0) ? rangeTrap() : t; return s; },
  b_comma(xs) { let s = 0, t = 0; for (let i = 0; i < xs.length; i++) s = (t = s + xs[i]!, t !== (t | 0) && rangeTrap(), t); return s; },
  b_if(xs) { let s = 0; for (let i = 0; i < xs.length; i++) { s = s + xs[i]!; if (s !== (s | 0)) rangeTrap(); } return s; },
  b_call(xs) { let s = 0; for (let i = 0; i < xs.length; i++) s = addB(s, xs[i]!); return s; },
  c(xs) { let s = 0; for (let i = 0; i < xs.length; i++) s = (s + xs[i]!) | 0; return s; },
};

const dot: Record<string, (a: number[], b: number[]) => number> = {
  none(a, b) { const n = Math.min(a.length, b.length); let s = 0; for (let i = 0; i < n; i++) s = s + a[i]! * b[i]!; return s; },
  a2_cond(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0; for (let i = 0; i < n; i++) s = (t = s + ((t = a[i]! * b[i]!) > 9007199254740991 || t < -9007199254740991 ? rangeTrap() : t + 0)) > 9007199254740991 || t < -9007199254740991 ? rangeTrap() : t; return s; },
  a2_comma(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0; for (let i = 0; i < n; i++) s = (t = s + (t = a[i]! * b[i]!, (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t + 0), (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t); return s; },
  a2_call(a, b) { const n = Math.min(a.length, b.length); let s = 0; for (let i = 0; i < n; i++) s = addA2(s, mulA2(a[i]!, b[i]!)); return s; },
  a_safeint(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0; for (let i = 0; i < n; i++) s = Number.isSafeInteger(t = s + (Number.isSafeInteger(t = a[i]! * b[i]!) ? t + 0 : rangeTrap())) ? t : rangeTrap(); return s; },
  // int32 first, the product by `*` and `| 0`
  a32_or_comma(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0, p = 0; for (let i = 0; i < n; i++) s = (t = s + (p = a[i]! * b[i]!, t = p | 0, t !== p && ((p > 9007199254740991 || p < -9007199254740991) && rangeTrap(), t = p), t), t !== (t | 0) && (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t); return s; },
  // int32 first, the product by `Math.imul` (the spelling of the kernels)
  a32_imul_comma(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0, p = 0, x = 0, y = 0; for (let i = 0; i < n; i++) s = (t = s + (x = a[i]!, y = b[i]!, t = Math.imul(x, y), t !== (p = x * y) && ((p > 9007199254740991 || p < -9007199254740991) && rangeTrap(), t = p), t), t !== (t | 0) && (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t); return s; },
  a32_call(a, b) { const n = Math.min(a.length, b.length); let s = 0; for (let i = 0; i < n; i++) s = addA(s, mulA(a[i]!, b[i]!)); return s; },
  b_or_cond(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0; for (let i = 0; i < n; i++) s = (t = s + ((t = a[i]! * b[i]!) !== (t | 0) ? rangeTrap() : t | 0)) !== (t | 0) ? rangeTrap() : t; return s; },
  b_or_comma(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0; for (let i = 0; i < n; i++) s = (t = s + (t = a[i]! * b[i]!, t !== (t | 0) && rangeTrap(), t | 0), t !== (t | 0) && rangeTrap(), t); return s; },
  b_imul_comma(a, b) { const n = Math.min(a.length, b.length); let s = 0, t = 0, x = 0, y = 0; for (let i = 0; i < n; i++) s = (t = s + (x = a[i]!, y = b[i]!, t = Math.imul(x, y), t !== x * y && rangeTrap(), t), t !== (t | 0) && rangeTrap(), t); return s; },
  b_call(a, b) { const n = Math.min(a.length, b.length); let s = 0; for (let i = 0; i < n; i++) s = addB(s, mulB(a[i]!, b[i]!)); return s; },
  c(a, b) { const n = Math.min(a.length, b.length); let s = 0; for (let i = 0; i < n; i++) s = (s + Math.imul(a[i]!, b[i]!)) | 0; return s; },
};

function fib_none(n: number): number { return n < 2 ? n : fib_none(n - 1) + fib_none(n - 2); }
function fib_a2_cond(n: number): number { let t = 0; if (n < 2) return n; return (t = fib_a2_cond(n - 1) + fib_a2_cond(n - 2)) > 9007199254740991 || t < -9007199254740991 ? rangeTrap() : t; }
function fib_a2_comma(n: number): number { let t = 0; if (n < 2) return n; return (t = fib_a2_comma(n - 1) + fib_a2_comma(n - 2), (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t); }
function fib_a2_call(n: number): number { if (n < 2) return n; return addA2(fib_a2_call(n - 1), fib_a2_call(n - 2)); }
function fib_a_safeint(n: number): number { let t = 0; if (n < 2) return n; return Number.isSafeInteger(t = fib_a_safeint(n - 1) + fib_a_safeint(n - 2)) ? t : rangeTrap(); }
function fib_a32_comma(n: number): number { let t = 0; if (n < 2) return n; return (t = fib_a32_comma(n - 1) + fib_a32_comma(n - 2), t !== (t | 0) && (t > 9007199254740991 || t < -9007199254740991) && rangeTrap(), t); }
function fib_a32_call(n: number): number { if (n < 2) return n; return addA(fib_a32_call(n - 1), fib_a32_call(n - 2)); }
function fib_b_cond(n: number): number { let t = 0; if (n < 2) return n; return (t = fib_b_cond(n - 1) + fib_b_cond(n - 2)) !== (t | 0) ? rangeTrap() : t; }
function fib_b_comma(n: number): number { let t = 0; if (n < 2) return n; return (t = fib_b_comma(n - 1) + fib_b_comma(n - 2), t !== (t | 0) && rangeTrap(), t); }
function fib_b_call(n: number): number { if (n < 2) return n; return addB(fib_b_call(n - 1), fib_b_call(n - 2)); }
function fib_c(n: number): number { return n < 2 ? n : (fib_c((n - 1) | 0) + fib_c((n - 2) | 0)) | 0; }
const fib: Record<string, (n: number) => number> = {
  none: fib_none, a2_cond: fib_a2_cond, a2_comma: fib_a2_comma, a2_call: fib_a2_call, a_safeint: fib_a_safeint,
  a32_comma: fib_a32_comma, a32_call: fib_a32_call, b_cond: fib_b_cond, b_comma: fib_b_comma, b_call: fib_b_call, c: fib_c,
};

// sumBig runs the forms of `sum` on values near 5 * 10^9 (the sum reaches 5 * 10^15): the check is never an int32.
const bigForms = ["none", "a2_cond", "a2_comma", "a2_if", "a2_call", "a_safeint", "a32_comma", "a32_if", "a32_call"];
const all = [
  ...Object.keys(sum).map((f) => `sum.${f}`), ...Object.keys(dot).map((f) => `dot.${f}`),
  ...Object.keys(fib).map((f) => `fib.${f}`), ...bigForms.map((f) => `sumBig.${f}`),
];

const arg = process.argv[2] ?? "list";
if (arg === "list") {
  console.log(all.join("\n"));
} else {
  const [kernel, form] = arg.split(".") as [string, string];
  const d = makeData();
  const h = new H();
  if (kernel === "sum") h.bench("forms:sum", form, sum[form]!, d.xs);
  else if (kernel === "sumBig") h.bench("forms:sumBig", form, sum[form]!, d.big);
  else if (kernel === "dot") h.bench("forms:dot", form, dot[form]!, d.da, d.db);
  else h.bench("forms:fib", form, fib[form]!, d.fibN);
}
