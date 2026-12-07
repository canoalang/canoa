// Timing harness and shared data of the TypeScript programs of this lab. Erasable syntax only.
//
// Two facts about the JavaScript engines shape this harness (measured on Node 26, see README "Method"):
//   1. V8 runs a hot loop in three tiers of machine code (Maglev, TurboFan entered in the loop, TurboFan), and the same
//      source ran at 850, 650 and 450 microseconds in these tiers. The last tier can arrive after more than 1,000 calls.
//      So the warm-up is long (2 seconds and 30 runs at least), and the samples come after it.
//   2. A kernel that the engine inlines into the harness is compiled with the harness, not alone.
//      So every kernel is called from one shared call site that sees many functions: no engine inlines there.

export const engine: string = (globalThis as any).Bun ? "ts-bun" : (globalThis as any).Deno ? "ts-deno" : "ts-node";

export function envNum(name: string, fallback: number): number {
  const v = process.env[name];
  return v === undefined || v === "" ? fallback : Number(v);
}

type Kernel = (a: any, b: any, c: any, d: any) => number | bigint;
type MatKernel = (a: number[], b: number[], c: number[], n: number) => void;

export class H {
  samples = envNum("CN_SAMPLES", 15);
  sampleMs = envNum("CN_SAMPLE_MS", 500);
  warmMs = envNum("CN_WARM_MS", 2000);
  minWarmRuns = envNum("CN_WARM_RUNS", 30);
  only: string[] = process.env.CN_ONLY ? process.env.CN_ONLY.split(",") : [];
  /** CN_SKIP=call leaves out the rows whose variant name holds "call"; CN_KEEP=call runs only those (README, "Shared helpers"). */
  skip: string = process.env.CN_SKIP ?? "";
  keep: string = process.env.CN_KEEP ?? "";
  /** The number of operations in one call of the kernel: the printed times are for one operation. */
  per = 1;

  constructor() {
    // Make the two shared call sites see many functions before the first kernel runs.
    const dummies: Kernel[] = [() => 1, () => 2, () => 3, () => 4, () => 5, () => 6, () => 7, () => 8];
    const mats: MatKernel[] = [() => {}, () => {}, () => {}, () => {}, () => {}, () => {}, () => {}, () => {}];
    for (let i = 0; i < 200; i++) {
      this.call(dummies[i % 8]!, 0, 0, 0, 0);
      this.mat(mats[i % 8]!, [], [], 0);
    }
  }

  call(f: Kernel, a: unknown, b: unknown, c: unknown, d: unknown): number | bigint {
    return f(a, b, c, d);
  }

  /** Runs `f(a, b, c, d)` until the warm-up is over, then takes timed runs: `samples` at least, and for `sampleMs` at least.
   *  Prints the best and the median, in ns. */
  bench(kernel: string, variant: string, f: Kernel, a?: unknown, b?: unknown, c?: unknown, d?: unknown): void {
    if (this.only.length > 0 && !this.only.includes(kernel)) return;
    if ((this.skip !== "" && variant.includes(this.skip)) || (this.keep !== "" && !variant.includes(this.keep))) return;
    const t0 = performance.now();
    const check = this.call(f, a, b, c, d);
    let runs = 1;
    while (runs < this.minWarmRuns || performance.now() - t0 < this.warmMs) {
      if (this.call(f, a, b, c, d) !== check) throw new Error(`${kernel} ${variant}: the result changed between runs`);
      runs++;
    }
    const times: number[] = [];
    const s0 = performance.now();
    while (times.length < this.samples || (performance.now() - s0 < this.sampleMs && times.length < 5000)) {
      const t = performance.now();
      const r = this.call(f, a, b, c, d);
      times.push(performance.now() - t);
      if (r !== check) throw new Error(`${kernel} ${variant}: the result changed between runs`);
    }
    times.sort((x, y) => x - y);
    const ns = (ms: number) => (this.per === 1 ? String(Math.round(ms * 1e6)) : ((ms * 1e6) / this.per).toFixed(2));
    console.log(`RESULT\t${engine}\t${kernel}\t${variant}\t${ns(times[0]!)}\t${ns(times[times.length >> 1]!)}\t${check}`);
  }

  /** The matmul row: a fresh result matrix, the kernel, the checksum. Use: `h.bench("matmul", name, h.mat, kernel, a, b, n)`. */
  mat = (kernel: MatKernel, a: number[], b: number[], n: number): number => {
    const c: number[] = new Array<number>(a.length).fill(0);
    kernel(a, b, c, n);
    let s = 0;
    for (let i = 0; i < c.length; i++) s += c[i]!;
    return Math.trunc(s * 1000);
  };
}

export type Data = {
  xs: number[]; da: number[]; db: number[]; big: number[]; bytes: number[]; bytes8: Uint8Array;
  sorted: number[]; keys: number[]; ma: number[]; mb: number[];
  fibN: number; sieveN: number; formatN: number; matN: number; bigBase: number;
};

/**
 * The same pseudo-random data on every target: a 32-bit LCG, values from bits 8..32.
 * Each array has its own loop. V8 records the kind of elements (small integers or doubles) for each place that creates an array;
 * one shared helper would make the arrays of whole numbers created after `big` arrays of doubles.
 */
export function makeData(): Data {
  let seed = 12345;
  const next = (): number => {
    seed = (Math.imul(seed, 1664525) + 1013904223) | 0;
    return seed >>> 8;
  };
  const n = 1_000_000;
  const matN = envNum("CN_MAT_N", 160);
  const xs: number[] = [];
  for (let i = 0; i < n; i++) xs.push(next() % 1000);
  const da: number[] = [];
  for (let i = 0; i < n; i++) da.push((next() % 41) - 20);
  const db: number[] = [];
  for (let i = 0; i < n; i++) db.push((next() % 41) - 20);
  const big: number[] = [];
  for (let i = 0; i < n; i++) big.push(5_000_000_000 + (next() % 1_000_000));
  const bytes: number[] = [];
  for (let i = 0; i < n; i++) bytes.push(next() >>> 16);
  const sorted: number[] = [];
  for (let i = 0; i < n; i++) sorted.push(2 * i);
  const keys: number[] = [];
  for (let i = 0; i < 200_000; i++) keys.push(next() % 2_000_000);
  const ma: number[] = [];
  for (let i = 0; i < matN * matN; i++) ma.push((next() % 1000) / 1000.0);
  const mb: number[] = [];
  for (let i = 0; i < matN * matN; i++) mb.push((next() % 1000) / 1000.0);
  return {
    xs, da, db, big, bytes, bytes8: Uint8Array.from(bytes), sorted, keys, ma, mb,
    fibN: envNum("CN_FIB_N", 35), sieveN: envNum("CN_SIEVE_N", 5_000_000), formatN: envNum("CN_FORMAT_N", 200_000), matN,
    bigBase: envNum("CN_BIG_BASE", 1_700_000_000_000),
  };
}
