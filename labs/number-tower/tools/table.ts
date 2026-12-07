// table.ts: prints the tables of the README from the raw result files.
//   node tools/table.ts [results dir] > tables.md
// A time is the best sample of a row; when a target ran several passes, the best of the passes.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = process.argv[2] ?? join(dirname(fileURLToPath(import.meta.url)), "..", "results");
const TARGETS = ["rust", "swift", "kotlin", "ts-node", "ts-bun"];
const NAME: Record<string, string> = { rust: "Rust", swift: "Swift", kotlin: "Kotlin (JVM)", "ts-node": "Node 26", "ts-bun": "Bun" };

type Row = { best: number; median: number; check: string };
/** target -> kernel -> variant -> row */
function load(prefix: string): Map<string, Map<string, Map<string, Row>>> {
  const all = new Map<string, Map<string, Map<string, Row>>>();
  for (const file of readdirSync(dir).filter((f) => f.startsWith(prefix + ".") && f.endsWith(".tsv")).sort()) {
    for (const line of readFileSync(join(dir, file), "utf8").split("\n")) {
      const c = line.split("\t");
      if (c[0] !== "RESULT") continue;
      const [, target, kernel, variant, best, median, check] = c as [string, string, string, string, string, string, string];
      const t = all.get(target) ?? all.set(target, new Map()).get(target)!;
      const k = t.get(kernel) ?? t.set(kernel, new Map()).get(kernel)!;
      const old = k.get(variant);
      if (old && old.check !== check) throw new Error(`checksum of ${target} ${kernel} ${variant} differs between passes`);
      k.set(variant, { best: Math.min(old?.best ?? Infinity, Number(best)), median: Math.min(old?.median ?? Infinity, Number(median)), check });
    }
  }
  return all;
}
function facts(prefix: string): Map<string, Map<string, string>> {
  const all = new Map<string, Map<string, string>>();
  for (const file of readdirSync(dir).filter((f) => f.startsWith(prefix + ".") && f.endsWith(".tsv")).sort()) {
    for (const line of readFileSync(join(dir, file), "utf8").split("\n")) {
      const c = line.split("\t");
      if (c[0] !== "FACT") continue;
      (all.get(c[2]!) ?? all.set(c[2]!, new Map()).get(c[2]!)!).set(c[1]!, c[3]!);
    }
  }
  return all;
}

const sig = (x: number): string => (x >= 100 ? Math.round(x).toLocaleString("en-US") : x >= 10 ? x.toFixed(1) : x >= 1 ? x.toFixed(2) : x.toFixed(3));
const us = (ns: number | undefined): string => (ns === undefined ? "" : sig(ns / 1000));
const nsText = (ns: number | undefined): string => (ns === undefined ? "" : sig(ns));
const ratio = (a: number | undefined, b: number | undefined): string => (a === undefined || b === undefined ? "" : (a / b).toFixed(2));
function md(title: string, head: string[], rows: string[][]): void {
  console.log(`\n**${title}**\n`);
  console.log(`| ${head.join(" | ")} |`);
  console.log(`| ${head.map((_, i) => (i === 0 ? "---" : "---:")).join(" | ")} |`);
  for (const r of rows) console.log(`| ${r.join(" | ")} |`);
}
const geo = (xs: number[]): number => Math.exp(xs.reduce((s, x) => s + Math.log(x), 0) / xs.length);

// ---------------------------------------------------------------- number kernels
// TypeScript ran in three kinds of process (README, "Shared helpers"): `kernels` holds the inline variants alone,
// `calls` the variants that call the runtime helpers, `mixed` everything in one process.
const K = load("kernels");
const CALLS = load("calls");
const MIXED = load("mixed");
const get = (t: string, k: string, v: string): number | undefined => (K.get(t)?.get(k)?.get(v) ?? CALLS.get(t)?.get(k)?.get(v))?.best;
const KERNELS = ["sum", "sumBytes", "dot", "fib", "sieve", "format", "bsearch", "matmul"];
const BIG = ["sumBig", "formatBig"];
if (K.size > 0) {
  console.log("\n### Number kernels\n");
  // checksums must agree on every target
  for (const k of [...KERNELS, ...BIG, "fnv1a32", "fnv1a64"]) {
    const seen = new Set<string>();
    for (const t of TARGETS) for (const r of K.get(t)?.get(k)?.values() ?? []) seen.add(r.check);
    if (seen.size > 1) console.log(`CHECKSUM MISMATCH in ${k}: ${[...seen].join(", ")}`);
  }
  for (const t of TARGETS) {
    if (!K.has(t)) continue;
    const native = !t.startsWith("ts-");
    const vs = native ? ["A-chk", "A-ra", "A-none", "N64-chk", "B-chk", "B-ra", "C"] : ["A-chk", "A-ra", "A-none", "B-chk", "B-ra", "C-chk", "C"];
    md(`${NAME[t]}: time of one run of the kernel, in microseconds`, ["Kernel", ...vs],
      [...KERNELS, ...BIG].map((k) => [k, ...vs.map((v) => us(get(t, k, v)))]));
  }
  const present = TARGETS.filter((t) => K.has(t));
  const designs: [string, string][] = [["A", "A-ra"], ["B", "B-ra"], ["C", "C"]];
  {
    const rows: string[][] = [];
    const acc = new Map<string, number[]>();
    for (const k of KERNELS) {
      const row = [k];
      for (const t of present) {
        const times = designs.map(([, v]) => get(t, k, v));
        const min = Math.min(...times.filter((x): x is number => x !== undefined));
        designs.forEach(([d], i) => {
          row.push(times[i] === undefined ? "" : (times[i]! / min).toFixed(2));
          if (times[i] !== undefined) (acc.get(t + d) ?? acc.set(t + d, []).get(t + d)!).push(times[i]! / min);
        });
      }
      rows.push(row);
    }
    rows.push(["**geometric mean**", ...present.flatMap((t) => designs.map(([d]) => `**${geo(acc.get(t + d) ?? [1]).toFixed(2)}**`))]);
    md("Ratio to the fastest design on each target (each design with the checks that a simple range analysis leaves: A-ra, B-ra, C)",
      ["Kernel", ...present.flatMap((t) => designs.map(([d]) => `${NAME[t]} ${d}`))], rows);
  }
  {
    const pairs: [string, string, string][] = [["A", "A-chk", "A-ra"], ["B", "B-chk", "B-ra"]];
    md("Benefit of the range analysis: time with every check divided by time with the proved checks left out",
      ["Kernel", ...present.flatMap((t) => pairs.map(([d]) => `${NAME[t]} ${d}`))],
      [...KERNELS, ...BIG].map((k) => [k, ...present.flatMap((t) => pairs.map(([, a, b]) => ratio(get(t, k, a), get(t, k, b))))]));
    md("Cost of the checks that remain after the range analysis: A-ra divided by A-none (no check at all)",
      ["Kernel", ...present.map((t) => NAME[t]!)], [...KERNELS, ...BIG].map((k) => [k, ...present.map((t) => ratio(get(t, k, "A-ra"), get(t, k, "A-none")))]));
  }
  md("FNV-1a over one million bytes with the fixed-width wrapping types (NUM3), in microseconds",
    ["Kernel", ...present.map((t) => NAME[t]!)],
    [["fnv1a32 (`u32`)", ...present.map((t) => us(get(t, "fnv1a32", "NUM3")))],
      ["fnv1a32, bytes in a `number[]`", ...present.map((t) => us(get(t, "fnv1a32", "NUM3 number[]")))],
      ["fnv1a64 (`u64`; `bigint` in TypeScript)", ...present.map((t) => us(get(t, "fnv1a64", "NUM3")))]]);
  const tsT = present.filter((t) => t.startsWith("ts-"));
  if (tsT.length > 0) {
    const rowsOf = (pairs: [string, string, string][]): string[][] => pairs.map(([label, k, v]) => [label, ...tsT.map((t) => us(get(t, k, v)))]);
    md("TypeScript: a check as a call of a runtime helper (another module) against the inline spelling, in microseconds", ["Row", ...tsT.map((t) => NAME[t]!)],
      rowsOf(["sum", "sumBytes", "dot", "fib", "sieve", "bsearch", "matmul"].flatMap((k) => [[`${k}, A, helper calls`, k, "A-chk-call"], [`${k}, A, inline`, k, "A-chk"],
        [`${k}, B, helper calls`, k, "B-chk-call"], [`${k}, B, inline`, k, "B-chk"]] as [string, string, string][])));
    md("TypeScript: the same code after the process handled values above 2^31 (design A), in microseconds", ["Row", ...tsT.map((t) => NAME[t]!)],
      rowsOf(["sum", "dot", "matmul"].flatMap((k) => [[`${k}, helper calls, first copy`, k, "A-chk-call"], [`${k}, helper calls, second copy after big values`, k, "A-chk-call (helpers saw big values)"],
        [`${k}, inline, first copy`, k, "A-chk"], [`${k}, inline, second copy after big values`, k, "A-chk (second copy, after big values)"]] as [string, string, string][])));
    if (MIXED.size > 0) {
      const mixed = (t: string, k: string, v: string): number | undefined => MIXED.get(t)?.get(k)?.get(v)?.best;
      const pairs: [string, string][] = [["sum", "C"], ["dot", "A-chk"], ["dot", "A-ra"], ["dot", "B-ra"], ["dot", "C"], ["dot", "idx none"], ["dot", "A-chk (second copy, after big values)"],
        ["bsearch", "C"], ["matmul", "C"], ["sieve", "C"]];
      md("TypeScript: the inline code alone in a process, and in a process that also ran the helper variants (microseconds, ratio)",
        ["Kernel, variant", ...tsT.flatMap((t) => [`${NAME[t]} alone`, `${NAME[t]} mixed`, "ratio"])],
        pairs.map(([k, v]) => [`${k}, ${v}`, ...tsT.flatMap((t) => [us(get(t, k, v)), us(mixed(t, k, v)), ratio(mixed(t, k, v), get(t, k, v))])]));
    }
    const idx = ["idx none", "idx ??", "idx len if", "idx len ?:", "idx call at (??)", "idx call atOpt (len)", "idx store read first", "idx store len if"];
    md("TypeScript: spelling of the bounds check, in microseconds", ["Spelling", ...tsT.flatMap((t) => [`${NAME[t]} dot`, `${NAME[t]} matmul`])],
      idx.map((v) => [v.slice(4), ...tsT.flatMap((t) => [us(get(t, "dot", v)), us(get(t, "matmul", v))])]));
    md("TypeScript: 64-bit values (`i64` is `bigint`), sum of one million values, in microseconds", ["Row", ...tsT.map((t) => NAME[t]!)],
      [["`int` (number), values near 5 * 10^9, A-chk", ...tsT.map((t) => us(get(t, "sumBig", "A-chk")))],
        ["`i64` in a `bigint[]`", ...tsT.map((t) => us(get(t, "sumBig", "i64 bigint[]")))],
        ["`i64` in a `BigInt64Array`", ...tsT.map((t) => us(get(t, "sumBig", "i64 BigInt64Array")))]]);
  }
  if (get("kotlin", "sum", "A-chk MutableList<Long>") !== undefined) {
    md("Kotlin (JVM): a list of whole numbers as the boxed `MutableList` and as a list class over a primitive array, in microseconds", ["Row", "sum", "dot"],
      [["design A, `MutableList<Long>` (24 bytes for each element)", "A-chk MutableList<Long>"], ["design A, list over `LongArray` (8 bytes for each element)", "A-chk CnLongList"],
        ["design A, plain `LongArray` (the kernel tables)", "A-chk"], ["design C, `MutableList<Int>`", "C MutableList<Int>"], ["design C, plain `IntArray` (the kernel tables)", "C"]]
        .map(([label, v]) => [label!, us(get("kotlin", "sum", v!)), us(get("kotlin", "dot", v!))]));
  }
  // The JVM again on six kernels (run.sh, part "jvm"): the same class files, then no vectorizer, then class files for JVM 21.
  const SUB = load("jvm-subset"), SW = load("superword-off"), J21 = load("jvm21");
  if (SUB.has("kotlin")) {
    const vs = ["A-chk", "A-ra", "A-none", "N64-chk", "B-chk", "B-ra", "C"];
    const six = ["sum", "sumBytes", "dot", "fib", "format", "matmul"];
    const sub = (k: string, v: string): number | undefined => SUB.get("kotlin")?.get(k)?.get(v)?.best;
    const pair = (title: string, a: (k: string, v: string) => number | undefined, b: (k: string, v: string) => number | undefined): void =>
      md(title, ["Kernel", ...vs], six.map((k) => [k, ...vs.map((v) => `${us(a(k, v))} / ${us(b(k, v))} (${ratio(b(k, v), a(k, v))})`)]));
    pair("Kotlin (JVM): the process of the kernel tables, which runs every kernel / a process that runs six kernels only (microseconds; ratio six / all)",
      (k, v) => get("kotlin", k, v), sub);
    if (SW.has("kotlin")) pair("Kotlin (JVM), six kernels only: with the vectorizer of the JIT / with `-XX:-UseSuperWord` (microseconds; ratio off / on)",
      sub, (k, v) => SW.get("kotlin")?.get(k)?.get(v)?.best);
    if (J21.has("kotlin")) pair("Kotlin (JVM), six kernels only: class files for JVM 1.8, the default of the compiler / for JVM 21 (microseconds; ratio 21 / 1.8)",
      sub, (k, v) => J21.get("kotlin")?.get(k)?.get(v)?.best);
  }
}

// ---------------------------------------------------------------- spellings of a check in TypeScript
const F = load("forms");
if (F.size > 0) {
  console.log("\n### Spelling of a check in TypeScript\n");
  const ft = TARGETS.filter((t) => F.has(t));
  for (const k of ["sum", "sumBig", "dot", "fib"]) {
    const forms = [...(F.get(ft[0]!)?.get("forms:" + k)?.keys() ?? [])];
    const base = (t: string): number | undefined => F.get(t)?.get("forms:" + k)?.get("none")?.best;
    md(`${k}: each form in its own process, microseconds and ratio to no check`, ["Form", ...ft.flatMap((t) => [NAME[t]!, "ratio"])],
      forms.map((f) => [f, ...ft.flatMap((t) => { const x = F.get(t)?.get("forms:" + k)?.get(f)?.best; return [us(x), ratio(x, base(t))]; })]));
  }
}

// ---------------------------------------------------------------- text
const T = load("text");
if (T.size > 0) {
  console.log("\n### Text\n");
  const tt = TARGETS.filter((t) => T.has(t));
  // the rows with scalar positions compute the same checksum on every target
  for (const k of new Set(tt.flatMap((t) => [...T.get(t)!.keys()]))) {
    const seen = new Set<string>();
    for (const t of tt) for (const [v, r] of T.get(t)?.get(k) ?? []) if (v === "scalars" || v.startsWith("scalars, walk only") || v.startsWith("scalars: at(i)") || v.startsWith("scalars: for c of s")) seen.add(r.check);
    if (seen.size > 1) console.log(`CHECKSUM MISMATCH in ${k}: ${[...seen].join(", ")}`);
  }
  const one = (t: string, k: string, prefix: string): number | undefined => {
    for (const [v, r] of T.get(t)?.get(k) ?? []) if (v === prefix || v.startsWith(prefix + ":") || v.startsWith(prefix + ",")) return r.best;
    return undefined;
  };
  for (const label of ["ascii", "non-BMP"]) for (const n of [64, 65536]) {
    md(`${label} text of ${n.toLocaleString("en-US")} scalars: scalar positions / native positions, in ns for one call (ratio)`, ["Operation", ...tt.map((t) => NAME[t]!)],
      ["length", "at", "slice", "indexOf"].map((op) => [op, ...tt.map((t) => {
        const s = T.get(t)?.get(`${op} ${label} ${n}`)?.get("scalars")?.best, nat = one(t, `${op} ${label} ${n}`, "native");
        return s === undefined || nat === undefined ? "" : `${sig(s)} / ${sig(nat)} (${sig(s / nat)}x)`;
      })]));
  }
  for (const t of tt) {
    const rows: string[][] = [];
    for (const op of ["length", "at", "iterate", "chars()"]) {
      const variants = [...(T.get(t)?.get(`${op} ascii 64`)?.keys() ?? [])];
      if ((op === "length" || op === "at") && variants.length <= 2) continue;
      for (const v of variants) rows.push([op, v, ...["ascii 64", "ascii 65536", "non-BMP 64", "non-BMP 65536"].map((c) => nsText(T.get(t)?.get(`${op} ${c}`)?.get(v)?.best))]);
    }
    md(`${NAME[t]}: iteration and \`chars()\`, in ns for one text`, ["Operation", "Form", "ascii 64", "ascii 65,536", "non-BMP 64", "non-BMP 65,536"], rows);
  }
  {
    const rows: string[][] = [];
    for (const t of tt) for (const label of ["ascii", "non-BMP"]) {
      const g = (m: number, p: string): number | undefined => one(t, `index loop ${label} ${m}`, p);
      const a4 = T.get(t)?.get(`index loop ${label} 4096`)?.get("scalars: at(i) for each i")?.best, a16 = T.get(t)?.get(`index loop ${label} 16384`)?.get("scalars: at(i) for each i")?.best;
      const o4 = T.get(t)?.get(`index loop ${label} 4096`)?.get("scalars: for c of s")?.best, o16 = T.get(t)?.get(`index loop ${label} 16384`)?.get("scalars: for c of s")?.best;
      rows.push([`${NAME[t]}, ${label}`, us(a4), us(o4), us(g(4096, "native")), us(a16), us(o16), us(g(16384, "native")), ratio(a16, a4), ratio(a16, o16)]);
    }
    md("The index loop `for (let i = 0; i < s.length; i++) use(s.at(i))` against `for (const c of s)`, in microseconds",
      ["Target, text", "4,096: at(i)", "4,096: for of", "4,096: native index", "16,384: at(i)", "16,384: for of", "16,384: native index", "at(i): 16,384 / 4,096", "at(i) / for of at 16,384"], rows);
  }
  const P = load("page");
  for (const t of TARGETS) {
    const forms = P.get(t)?.get("page");
    if (!forms) continue;
    // The row "not read" is not a page (ts/text.ts): it gets no ratio and is not the base of the others.
    const min = Math.min(...[...forms].filter(([v]) => !v.includes("not read")).map(([, r]) => r.best));
    const title = `one page of 1,000 rows (${[...forms.values()][0]!.check} ${t.startsWith("ts-") ? "UTF-16 units or bytes" : t === "kotlin" ? "UTF-16 units" : "bytes"}), in microseconds`;
    // Kotlin ran two times: class files for JVM 1.8 (the default of the compiler) and for JVM 21 (run.sh, part "jvm21").
    const j21 = t === "kotlin" ? P.get("kotlin-jvm21")?.get("page") : undefined;
    if (j21) {
      const min21 = Math.min(...[...j21.values()].map((r) => r.best));
      md(`${NAME[t]}: ${title}, with class files for JVM 1.8 (the default of the compiler) and for JVM 21`, ["Form", "JVM 1.8", "Ratio", "JVM 21", "Ratio"],
        [...forms].map(([v, r]) => [v, us(r.best), (r.best / min).toFixed(2), us(j21.get(v)?.best), j21.has(v) ? (j21.get(v)!.best / min21).toFixed(2) : ""]));
      continue;
    }
    md(`${NAME[t]}: ${title}`, ["Form", "Time", "Ratio"], [...forms].map(([v, r]) => [v, us(r.best), v.includes("not read") ? "" : (r.best / min).toFixed(2)]));
  }
  const FA = facts("facts");
  if (FA.size > 0) {
    const ft = TARGETS.filter((t) => [...FA.values()].some((m) => m.has(t)));
    md("What each target answers (real runs)", ["Fact", ...ft.map((t) => NAME[t]!)], [...FA].sort().map(([name, m]) => [name.slice(3), ...ft.map((t) => (m.get(t) ?? "").replaceAll(" | ", "; "))]));
  }
}

for (const f of ["vectorize.md", "edges.md", "native.md", "floattext.md", "math.md", "sizes.md"]) {
  if (existsSync(join(dir, f))) console.log("\n" + readFileSync(join(dir, f), "utf8").trimEnd());
}
