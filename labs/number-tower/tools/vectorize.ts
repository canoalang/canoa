// vectorize.ts: says which kernel variants the Rust and Swift compilers vectorized.
//   node tools/vectorize.ts <rust .s file> <swift .s file> > results/vectorize.md
// run.sh makes the two assembly files (part "asm"). A loop counts as vectorized when the function holds
// packed arithmetic on several lanes: paddq, paddd, pmuludq, pmulld, addpd, mulpd (SSE2 names; `v` prefix with AVX).
import { readFileSync } from "node:fs";

const KERNELS: [string, string][] = [["sum", "sum"], ["sumBytes", "sum_bytes"], ["dot", "dot"], ["matmul", "matmul"], ["sieve", "sieve"], ["bsearch", "bsearch"]];
const VARIANTS: [string, string][] = [["A-chk", "a_chk"], ["A-ra", "a_ra"], ["A-none", "a_none"], ["N64-chk", "n64_chk"], ["B-chk", "b_chk"], ["B-ra", "b_ra"], ["C", "c"]];
const PACKED = /^\s+v?(padd[bwdq]|psub[bwdq]|pmuludq|pmulld|pmullw|pmuldq|pmaddwd|addpd|subpd|mulpd)\b/;

type Fn = { packed: Map<string, number>; same?: string; size: number };
/** label -> its packed arithmetic. `same` names the label that holds the body, when the compiler merged equal functions:
 *  an alias `a = b` (rustc), or a function that is one jump to another function (swiftc). */
function scan(file: string): Map<string, Fn> {
  const res = new Map<string, Fn>();
  let cur: Fn | undefined;
  for (const line of readFileSync(file, "utf8").split("\n")) {
    const alias = /^([\w$.]+) = ([\w$.]+)$/.exec(line);
    if (alias) { res.set(alias[1]!, { packed: new Map(), same: alias[2]!, size: 1 }); continue; }
    if (/^[A-Za-z_$][\w$.]*:/.test(line)) {
      cur = { packed: new Map(), size: 0 };
      res.set(line.slice(0, line.indexOf(":")), cur);
      continue;
    }
    if (!cur || !/^\s+[a-z]/.test(line)) continue;
    cur.size++;
    const jump = /^\s+jmp\s+\(?([A-Za-z_$][\w$.]*)\)?/.exec(line);
    if (jump) cur.same = jump[1]!;
    const m = PACKED.exec(line);
    if (m) cur.packed.set(m[1]!, (cur.packed.get(m[1]!) ?? 0) + 1);
  }
  return res;
}
/** The body of the function with this source name. A mangled label holds `<length><name>` (rustc v0, swiftc). */
function find(all: Map<string, Fn>, name: string): { fn: Fn; merged: boolean } | undefined {
  for (const [label, first] of all) {
    if (!label.includes(`${name.length}${name}`) || label.includes("closure") || label.endsWith("Tm")) continue;
    let fn = first, merged = false;
    while (fn.size === 1 && fn.same !== undefined && all.has(fn.same)) { fn = all.get(fn.same)!; merged = true; }
    return { fn, merged };
  }
  return undefined;
}

const [rustFile, swiftFile] = process.argv.slice(2);
for (const [target, file] of [["Rust (`rustc -O`, baseline x86-64: SSE2)", rustFile], ["Swift (`swiftc -O`, baseline x86-64: SSE2)", swiftFile]] as [string, string | undefined][]) {
  if (!file) continue;
  const all = scan(file);
  console.log(`\n**${target}: packed arithmetic in the machine code of each kernel**\n`);
  console.log(`| Kernel | ${VARIANTS.map(([v]) => v).join(" | ")} |`);
  console.log(`| --- | ${VARIANTS.map(() => "---").join(" | ")} |`);
  for (const [k, fn] of KERNELS) {
    const cells = VARIANTS.map(([, v]) => {
      const f = find(all, `${fn}_${v}`);
      if (f === undefined) return "(not found)";
      return f.fn.packed.size === 0 ? "scalar" : [...f.fn.packed].map(([op, n]) => `${op} x${n}`).join(", ");
    });
    console.log(`| ${k} | ${cells.join(" | ")} |`);
  }
}
