// sizes.ts: the size of each runtime helper of this lab, by target.
//   node tools/sizes.ts > results/sizes.md
// A helper sits between `// region: name` and `// endregion` in the runtime file of a target.
// A line counts when it holds code: blank lines and lines that hold only a comment do not count.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const lab = join(dirname(fileURLToPath(import.meta.url)), "..");
const FILES: [string, string][] = [["Rust", "rust/rt.rs"], ["Swift", "swift/rt.swift"], ["Kotlin", "kotlin/Rt.kt"], ["TypeScript", "ts/rt.ts"]];
const ABOUT: Record<string, string> = {
  "trap": "the trap functions (never inlined, so the fast path stays small)",
  "int-a": "design A: `+ - *` with the 53-bit check, `div`, `%`, `**`, float to `int`",
  "int-b": "design B: `+ - *` with the 32-bit check, `div`",
  "int-n64": "reference: 64-bit overflow check alone",
  "int-32": "`div` and `%` of 32-bit values where the target traps or differs (`MIN.div(-1)`)",
  "index": "TypeScript: element access with a bounds check",
  "fixed-width": "TypeScript: `div` and `%` of the fixed-width types",
  "convert": "`T(x)` with a trap and `T.wrap(x)` where the target has no single expression",
  "float-to-int": "`Math.round` as ECMAScript rounds (half toward +infinity)",
  "float-pow": "`**` on floats: the three cases where C `pow` and ECMAScript differ",
  "float-text": "text of a `float` by the ECMAScript rules (NUM5)",
  "float-text-old-jdk": "Kotlin: shortest digits for a JDK older than 19 (slow path, see the float text table)",
  "parse": "`int.parse`, `float.parse` (strict grammar)",
  "string-scalars": "`length`, `at`, `slice`, `indexOf` with scalar positions (STR2)",
  "text-writer": "Swift: the byte writer of STR4 over `[UInt8]`",
  "text-writer-raw": "Swift: the byte writer of STR4 over raw memory",
};

const sizes = new Map<string, Map<string, [number, number]>>();
for (const [target, file] of FILES) {
  let region = "";
  for (const line of readFileSync(join(lab, file), "utf8").split("\n")) {
    const t = line.trim();
    if (t.startsWith("// region: ")) { region = t.slice(11).trim(); continue; }
    if (t === "// endregion") { region = ""; continue; }
    if (region === "" || t === "" || t.startsWith("//")) continue;
    const m = sizes.get(region) ?? sizes.set(region, new Map()).get(region)!;
    const [lines, bytes] = m.get(target) ?? [0, 0];
    m.set(target, [lines + 1, bytes + t.length + 1]);
  }
}
const order = Object.keys(ABOUT).filter((r) => sizes.has(r));
for (const r of sizes.keys()) if (!order.includes(r)) order.push(r);
console.log("**Size of each runtime helper: lines of code / bytes of source (comments and blank lines not counted)**\n");
console.log(`| Helper | ${FILES.map(([t]) => t).join(" | ")} | What it is |`);
console.log(`| --- | ${FILES.map(() => "---:").join(" | ")} | --- |`);
const total = new Map<string, [number, number]>();
for (const r of order) {
  const cells = FILES.map(([t]) => {
    const s = sizes.get(r)!.get(t);
    if (!s) return "";
    const old = total.get(t) ?? [0, 0];
    total.set(t, [old[0] + s[0], old[1] + s[1]]);
    return `${s[0]} / ${s[1].toLocaleString("en-US")}`;
  });
  console.log(`| \`${r}\` | ${cells.join(" | ")} | ${ABOUT[r] ?? ""} |`);
}
console.log(`| **total** | ${FILES.map(([t]) => { const s = total.get(t)!; return `**${s[0]} / ${s[1].toLocaleString("en-US")}**`; }).join(" | ")} | |`);
