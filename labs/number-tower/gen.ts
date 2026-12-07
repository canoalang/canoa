// gen.ts: expands the kernel template of each target one time for each design variant.
// The result is the code that an emitter prints for kernels.cn. No generic code, no indirection:
// each variant is plain monomorphic source of the target.
//
//   bun gen.ts <outDir>        (or: node gen.ts <outDir>)
//
// A template uses macros. A macro is NAME(arg, ...). The table of a variant gives the text of each macro.
//   ADD SUB MUL            a result that the range analysis does not prove
//   ADDP SUBP MULP         proved in range in design A and in design B
//   ADDPA SUBPA            proved in range in design A only
//   AT SET                 element access that is not proved in bounds;  ATP SETP: proved in bounds
//   LEN STRLEN IDX MIN LIT DIV2P REMCP         small target differences
// Plain tokens are replaced too: INT, XS, DA, DB, SORTED, KEYS, and TEMPS (the temporaries of the inline checks in TypeScript).
// Lines between `//#if big` and `//#endif` are kept only for variants with 64-bit values.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

type Macro = string | ((args: string[]) => string);
type Macros = Record<string, Macro>;
type Variant = { id: string; name: string; int: string; big: boolean; late?: boolean; tokens: Record<string, string>; macros: Macros };

const lab = dirname(fileURLToPath(import.meta.url));
const out = process.argv[2];
if (!out) { console.error("usage: gen.ts <outDir>"); process.exit(2); }

function expand(src: string, macros: Macros): string {
  let res = "";
  let i = 0;
  const re = /\b([A-Z][A-Z0-9]*)\(/g;
  for (;;) {
    re.lastIndex = i;
    const m = re.exec(src);
    if (!m) { res += src.slice(i); break; }
    const name = m[1]!;
    const open = m.index + m[0].length;
    if (!(name in macros)) { res += src.slice(i, open); i = open; continue; }
    res += src.slice(i, m.index);
    const args: string[] = [];
    let depth = 1, j = open, start = open;
    for (; j < src.length; j++) {
      const ch = src[j]!;
      if (ch === "(" || ch === "[" || ch === "{") depth++;
      else if (ch === ")" || ch === "]" || ch === "}") { depth--; if (depth === 0) break; }
      else if (ch === "," && depth === 1) { args.push(src.slice(start, j)); start = j + 1; }
    }
    args.push(src.slice(start, j));
    const ex = args.map((a) => expand(a.trim(), macros));
    const m_ = macros[name]!;
    res += typeof m_ === "string" ? m_.replace(/\$(\d)/g, (_, d) => ex[Number(d) - 1] ?? "") : m_(ex);
    i = j + 1;
  }
  return res;
}

function instantiate(template: string, v: Variant): string {
  const lines: string[] = [];
  let keep = true;
  for (const line of template.split("\n")) {
    const t = line.trim();
    if (t.startsWith("//#if ")) { keep = t.slice(6).trim() === "big" ? v.big : true; continue; }
    if (t === "//#endif") { keep = true; continue; }
    if (keep) lines.push(line);
  }
  let text = lines.join("\n").replaceAll("@V@", v.id).replaceAll("@VN@", v.name);
  for (const [k, val] of Object.entries({ INT: v.int, ...v.tokens })) text = text.replace(new RegExp(`\\b${k}\\b`, "g"), val);
  return expand(text, v.macros);
}

// One triple of spellings (add, sub, mul) for each proof class.
type Ops = { add: Macro; sub: Macro; mul: Macro };
const ops = (unproved: Ops, p: Ops, pa: Ops): Macros => ({
  ADD: unproved.add, SUB: unproved.sub, MUL: unproved.mul,
  ADDP: p.add, SUBP: p.sub, MULP: p.mul,
  ADDPA: pa.add, SUBPA: pa.sub,
});

// ---------------------------------------------------------------- Rust
function rust(): Variant[] {
  const wrap = (t: string): Ops => ({ add: `${t}::wrapping_add($1, $2)`, sub: `${t}::wrapping_sub($1, $2)`, mul: `${t}::wrapping_mul($1, $2)` });
  const chk = (m: string): Ops => ({ add: `rt::${m}::add($1, $2)`, sub: `rt::${m}::sub($1, $2)`, mul: `rt::${m}::mul($1, $2)` });
  const base = (t: string): Macros => ({
    AT: "$1[($2) as usize]", ATP: "$1[($2) as usize]", SET: "$1[($2) as usize] = $3", SETP: "$1[($2) as usize] = $3",
    LEN: `($1.len() as ${t})`, STRLEN: `($1.len() as ${t})`, IDX: "(($1) as usize)", MIN: `${t}::min($1, $2)`, LIT: "$1",
    DIV2P: "($1 / 2)", REMCP: "($1 % $2)",
  });
  const tok = (bits: string) => ({ XS: `xs${bits}`, DA: `da${bits}`, DB: `db${bits}`, SORTED: `sorted${bits}`, KEYS: `keys${bits}` });
  const v = (id: string, name: string, t: string, o: Macros): Variant =>
    ({ id, name, int: t, big: t === "i64", tokens: tok(t === "i64" ? "64" : "32"), macros: { ...base(t), ...o } });
  return [
    v("a_chk", "A-chk", "i64", ops(chk("ia"), chk("ia"), chk("ia"))),
    v("a_ra", "A-ra", "i64", ops(chk("ia"), wrap("i64"), wrap("i64"))),
    v("a_none", "A-none", "i64", ops(wrap("i64"), wrap("i64"), wrap("i64"))),
    v("n64_chk", "N64-chk", "i64", ops(chk("n64"), chk("n64"), chk("n64"))),
    v("b_chk", "B-chk", "i32", ops(chk("ib"), chk("ib"), chk("ib"))),
    v("b_ra", "B-ra", "i32", ops(chk("ib"), wrap("i32"), chk("ib"))),
    v("c", "C", "i32", ops(wrap("i32"), wrap("i32"), wrap("i32"))),
  ];
}

// ---------------------------------------------------------------- Swift
function swift(): Variant[] {
  const wrap: Ops = { add: "($1 &+ $2)", sub: "($1 &- $2)", mul: "($1 &* $2)" };
  const native: Ops = { add: "($1 + $2)", sub: "($1 - $2)", mul: "($1 * $2)" };       // Swift traps on overflow
  const chkA: Ops = { add: "cnAddA($1, $2)", sub: "cnSubA($1, $2)", mul: "cnMulA($1, $2)" };
  const base = (t: string, lenChecked: boolean): Macros => t === "Int"
    ? { AT: "$1[$2]", ATP: "$1[$2]", SET: "$1[$2] = $3", SETP: "$1[$2] = $3", LEN: "$1.count", STRLEN: "$1.count", IDX: "($1)",
        MIN: "min($1, $2)", LIT: "$1", DIV2P: "($1 / 2)", REMCP: "($1 % $2)" }
    : { AT: "$1[Int($2)]", ATP: "$1[Int($2)]", SET: "$1[Int($2)] = $3", SETP: "$1[Int($2)] = $3",
        LEN: lenChecked ? "Int32($1.count)" : "Int32(truncatingIfNeeded: $1.count)",
        STRLEN: lenChecked ? "Int32($1.count)" : "Int32(truncatingIfNeeded: $1.count)", IDX: "Int($1)",
        MIN: "min($1, $2)", LIT: "$1", DIV2P: "($1 / 2)", REMCP: "($1 % $2)" };
  const tok = (bits: string) => ({ XS: `xs${bits}`, DA: `da${bits}`, DB: `db${bits}`, SORTED: `sorted${bits}`, KEYS: `keys${bits}` });
  // A Swift range traps when the upper bound is below the lower bound; a Canoa range is empty then.
  // So a range is `stride` unless the analysis proves lower <= upper (RNGP).
  const stride: Macros = { RNG: "stride(from: $1, to: $2, by: 1)", RNGP: "stride(from: $1, to: $2, by: 1)", RNGC: "stride(from: $1, through: $2, by: 1)" };
  const ranges: Macros = { ...stride, RNGP: "$1..<$2" };
  const v = (id: string, name: string, t: string, lenChecked: boolean, o: Macros): Variant =>
    ({ id, name, int: t, big: t === "Int", tokens: tok(t === "Int" ? "64" : "32"), macros: { ...base(t, lenChecked), ...o } });
  return [
    v("a_chk", "A-chk", "Int", true, { ...ops(chkA, chkA, chkA), ...stride }),
    v("a_ra", "A-ra", "Int", true, { ...ops(chkA, wrap, wrap), ...ranges }),
    v("a_none", "A-none", "Int", true, { ...ops(wrap, wrap, wrap), ...ranges }),
    v("n64_chk", "N64-chk", "Int", true, { ...ops(native, native, native), ...stride }),
    v("b_chk", "B-chk", "Int32", true, { ...ops(native, native, native), ...stride }),
    v("b_ra", "B-ra", "Int32", false, { ...ops(native, wrap, native), ...ranges }),
    v("c", "C", "Int32", false, { ...ops(wrap, wrap, wrap), ...ranges }),
  ];
}

// ---------------------------------------------------------------- Kotlin
function kotlin(): Variant[] {
  const wrap: Ops = { add: "($1 + $2)", sub: "($1 - $2)", mul: "($1 * $2)" };         // the JVM wraps
  const exact: Ops = { add: "Math.addExact($1, $2)", sub: "Math.subtractExact($1, $2)", mul: "Math.multiplyExact($1, $2)" };
  const chkA: Ops = { add: "cnAddA($1, $2)", sub: "cnSubA($1, $2)", mul: "cnMulA($1, $2)" };
  const base = (t: string, idxChecked: boolean): Macros => t === "Long"
    ? { AT: idxChecked ? "$1[cnIdx($2)]" : "$1[($2).toInt()]", ATP: "$1[($2).toInt()]",
        SET: idxChecked ? "$1[cnIdx($2)] = $3" : "$1[($2).toInt()] = $3", SETP: "$1[($2).toInt()] = $3",
        LEN: "$1.size.toLong()", STRLEN: "$1.length.toLong()", IDX: idxChecked ? "cnIdx($1)" : "($1).toInt()",
        MIN: "minOf($1, $2)", LIT: "$1L", DIV2P: "($1 / 2)", REMCP: "($1 % $2)" }
    : { AT: "$1[$2]", ATP: "$1[$2]", SET: "$1[$2] = $3", SETP: "$1[$2] = $3", LEN: "$1.size", STRLEN: "$1.length", IDX: "($1)",
        MIN: "minOf($1, $2)", LIT: "$1", DIV2P: "($1 / 2)", REMCP: "($1 % $2)" };
  const tok = (bits: string, arr: string) =>
    ({ XS: `xs${bits}`, DA: `da${bits}`, DB: `db${bits}`, SORTED: `sorted${bits}`, KEYS: `keys${bits}`, INTARRAY: arr,
       TOINT: bits === "64" ? "toLong" : "toInt" });
  const v = (id: string, name: string, t: string, idxChecked: boolean, o: Macros): Variant =>
    ({ id, name, int: t, big: t === "Long", tokens: tok(t === "Long" ? "64" : "32", t === "Long" ? "LongArray" : "IntArray"),
       macros: { ...base(t, idxChecked), ...o } });
  return [
    v("a_chk", "A-chk", "Long", true, { ...ops(chkA, chkA, chkA), ATP: "$1[cnIdx($2)]", SETP: "$1[cnIdx($2)] = $3" }),
    v("a_ra", "A-ra", "Long", true, ops(chkA, wrap, wrap)),
    v("a_none", "A-none", "Long", false, ops(wrap, wrap, wrap)),
    v("n64_chk", "N64-chk", "Long", true, { ...ops(exact, exact, exact), ATP: "$1[cnIdx($2)]", SETP: "$1[cnIdx($2)] = $3" }),
    v("b_chk", "B-chk", "Int", true, ops(exact, exact, exact)),
    v("b_ra", "B-ra", "Int", true, ops(exact, wrap, exact)),
    v("c", "C", "Int", true, ops(wrap, wrap, wrap)),
  ];
}

// ---------------------------------------------------------------- TypeScript
// The spellings below are the fastest ones found on V8 and on JavaScriptCore (README, "Spelling of a check in TypeScript").
// The slower spellings are measured apart, in ts/check_forms.ts and in the index forms of ts/bench_main.ts.
function ts(): Variant[] {
  const M = "9007199254740991";
  const bad53 = (v: string) => `(${v} > ${M} || ${v} < -${M})`;
  const simple = (e: string) => /^[A-Za-z_]\w*$|^\d+$/.test(e);
  const plain: Ops = { add: "($1 + $2)", sub: "($1 - $2)", mul: "($1 * $2)" };
  const callA: Ops = { add: "addA($1, $2)", sub: "subA($1, $2)", mul: "mulA($1, $2)" };
  // Design A, inline. "int32 first": `t !== (t | 0)` is free for small values; the 53-bit comparisons run only for large ones.
  // The product is `Math.imul` first: exact when it fits an int32, and it cannot be -0.
  // An emitter gives each nesting level its own temporaries; these kernels need one level.
  const inlA: Ops = {
    add: `(t = $1 + $2, t !== (t | 0) && ${bad53("t")} && rangeTrap(), t)`,
    sub: `(t = $1 - $2, t !== (t | 0) && ${bad53("t")} && rangeTrap(), t)`,
    mul: ([a, b]) => simple(a!) && simple(b!)
      ? `(t = Math.imul(${a}, ${b}), t !== (p = ${a} * ${b}) && (${bad53("p")} && rangeTrap(), t = p), t)`
      : `(x = ${a}, y = ${b}, t = Math.imul(x, y), t !== (p = x * y) && (${bad53("p")} && rangeTrap(), t = p), t)`,
  };
  const callB: Ops = { add: "addB($1, $2)", sub: "subB($1, $2)", mul: "mulB($1, $2)" };
  const inlB: Ops = {
    add: "(t = $1 + $2, t !== (t | 0) && overflowTrap(), t)",
    sub: "(t = $1 - $2, t !== (t | 0) && overflowTrap(), t)",
    mul: ([a, b]) => simple(a!) && simple(b!)
      ? `(t = Math.imul(${a}, ${b}), t !== ${a} * ${b} && overflowTrap(), t)`
      : `(x = ${a}, y = ${b}, t = Math.imul(x, y), t !== x * y && overflowTrap(), t)`,
  };
  const wrap32: Ops = { add: "($1 + $2 | 0)", sub: "($1 - $2 | 0)", mul: "Math.imul($1, $2)" };
  // `xs[i]` not proved in bounds. The element types of these kernels hold no `undefined`, so `??` is the check.
  const atCall: Macros = { AT: "at($1, $2)", SET: "setAt($1, $2, $3)" };
  const atInl: Macros = {
    AT: "($1[$2] ?? indexTrap())",
    SET: ([xs, i, v]) => simple(i!) ? `{ ${xs}[${i}] ?? indexTrap(); ${xs}[${i}] = ${v}; }` : `{ const k_ = ${i}; ${xs}[k_] ?? indexTrap(); ${xs}[k_] = ${v}; }`,
  };
  const atNone: Macros = { AT: "$1[$2]!", SET: "$1[$2] = $3" };
  const proved: Macros = { ATP: "$1[$2]!", SETP: "$1[$2] = $3" };
  const base: Macros = { LEN: "$1.length", STRLEN: "$1.length", IDX: "($1)", MIN: "Math.min($1, $2)", LIT: "$1" };
  const temps = "let t = 0, p = 0, x = 0, y = 0;";
  const a53 = { DIV2P: "(Math.trunc($1 / 2) + 0)", REMCP: "($1 % $2 + 0)" };          // no proof: 53-bit forms, -0 removed
  const i32 = { DIV2P: "(($1 / 2) | 0)", REMCP: "($1 % $2)" };                        // proved int32 and not negative
  const tok = { XS: "xs", DA: "da", DB: "db", SORTED: "sorted", KEYS: "keys" };
  const v = (id: string, name: string, big: boolean, t: string, o: Macros): Variant =>
    ({ id, name, int: "number", big, tokens: { ...tok, TEMPS: t }, macros: { ...base, ...o } });
  const allAt: Macros = { ...atInl, ATP: atInl.AT!, SETP: atInl.SET! };
  const allAtCall: Macros = { ...atCall, ATP: "at($1, $2)", SETP: "setAt($1, $2, $3)" };
  return [
    v("a_chk_call", "A-chk-call", true, "", { ...ops(callA, callA, callA), ...allAtCall, ...a53 }),
    v("a_chk", "A-chk", true, temps, { ...ops(inlA, inlA, inlA), ...allAt, ...a53 }),
    // Proved to fit an int32 (class P): `| 0` tells the engine so. Proved to fit 53 bits only (class PA): plain.
    v("a_ra", "A-ra", true, temps, { ...ops(inlA, wrap32, plain), ...atInl, ...proved, ...i32 }),
    v("a_none", "A-none", true, "", { ...ops(plain, plain, plain), ...atNone, ...proved, DIV2P: "Math.trunc($1 / 2)", REMCP: "($1 % $2)" }),
    v("b_chk_call", "B-chk-call", false, "", { ...ops(callB, callB, callB), ...allAtCall, DIV2P: "(($1 / 2) | 0)", REMCP: "($1 % $2 | 0)" }),
    v("b_chk", "B-chk", false, temps, { ...ops(inlB, inlB, inlB), ...allAt, DIV2P: "(($1 / 2) | 0)", REMCP: "($1 % $2 | 0)" }),
    v("b_ra", "B-ra", false, temps, { ...ops(inlB, wrap32, inlB), ...atInl, ...proved, ...i32 }),
    v("c_chk", "C-chk", false, "", { ...ops(wrap32, wrap32, wrap32), ...allAt, DIV2P: "(($1 / 2) | 0)", REMCP: "($1 % $2 | 0)" }),
    v("c", "C", false, "", { ...ops(wrap32, wrap32, wrap32), ...atInl, ...proved, ...i32 }),
    // Second copies of two variants. They run after the kernels with values above 2^31 (runBig), with small values.
    // The copy with helper calls shares the helpers (and their type feedback); the inline copy shares nothing.
    { ...v("a_chk_call_late", "A-chk-call (helpers saw big values)", false, "", { ...ops(callA, callA, callA), ...allAtCall, ...a53 }), late: true },
    { ...v("a_chk_late", "A-chk (second copy, after big values)", false, temps, { ...ops(inlA, inlA, inlA), ...allAt, ...a53 }), late: true },
  ];
}

// ---------------------------------------------------------------- output
type Target = { dir: string; template: string; file: string; variants: Variant[]; head: string; tail: (vs: Variant[]) => string };
const targets: Target[] = [
  { dir: "rust", template: "kernels.rs.tmpl", file: "kernels_gen.rs", variants: rust(), head: "// generated by gen.ts\n",
    tail: (vs) => `pub fn run_small(h: &mut H, d: &Data) {\n${vs.map((v) => `    run_${v.id}(h, d);`).join("\n")}\n}\n` +
      `pub fn run_big(h: &mut H, d: &Data) {\n${vs.filter((v) => v.big).map((v) => `    run_big_${v.id}(h, d);`).join("\n")}\n}\n` },
  { dir: "swift", template: "kernels.swift.tmpl", file: "kernels_gen.swift", variants: swift(), head: "// generated by gen.ts\n",
    tail: (vs) => `func runSmall(_ h: inout H, _ d: Data) {\n${vs.map((v) => `    run_${v.id}(&h, d)`).join("\n")}\n}\n` +
      `func runBig(_ h: inout H, _ d: Data) {\n${vs.filter((v) => v.big).map((v) => `    run_big_${v.id}(&h, d)`).join("\n")}\n}\n` },
  { dir: "kotlin", template: "Kernels.kt.tmpl", file: "KernelsGen.kt", variants: kotlin(), head: "// generated by gen.ts\n",
    tail: (vs) => `fun runSmall(h: H, d: Data) {\n${vs.map((v) => `    run_${v.id}(h, d)`).join("\n")}\n}\n` +
      `fun runBig(h: H, d: Data) {\n${vs.filter((v) => v.big).map((v) => `    run_big_${v.id}(h, d)`).join("\n")}\n}\n` },
  { dir: "ts", template: "kernels.ts.tmpl", file: "kernels_gen.ts", variants: ts(),
    head: `// generated by gen.ts\nimport { addA, subA, mulA, addB, subB, mulB, at, setAt, rangeTrap, overflowTrap, indexTrap } from ${JSON.stringify(join(lab, "ts", "rt.ts"))};\n` +
      `import type { H, Data } from ${JSON.stringify(join(lab, "ts", "harness.ts"))};\n`,
    tail: (vs) => `export function runSmall(h: H, d: Data): void {\n${vs.filter((v) => !v.late).map((v) => `  run_${v.id}(h, d);`).join("\n")}\n}\n` +
      `export function runBig(h: H, d: Data): void {\n${vs.filter((v) => v.big).map((v) => `  run_big_${v.id}(h, d);`).join("\n")}\n}\n` +
      `export function runLate(h: H, d: Data): void {\n${vs.filter((v) => v.late).map((v) => `  run_${v.id}(h, d);`).join("\n")}\n}\n` },
];

for (const t of targets) {
  const template = readFileSync(join(lab, t.dir, t.template), "utf8");
  const body = t.variants.map((v) => `// ===== variant ${v.name} =====\n${instantiate(template, v)}`).join("\n");
  mkdirSync(join(out, t.dir), { recursive: true });
  writeFileSync(join(out, t.dir, t.file), t.head + body + "\n" + t.tail(t.variants));
  console.log(`${join(out, t.dir, t.file)}: ${t.variants.length} variants`);
}
