// native_table.ts: what each target answers when the emitter prints the plain native operation, with no helper.
//   node tools/native_table.ts <dir with native.<target>.out and parse-native.<target>.out> > results/native.md
// The files come from `edges <cases/native.in>` and `edges --native-parse <cases/parse.in>` on each target (run.sh, part "native").
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = process.argv[2]!;
const lab = join(dirname(fileURLToPath(import.meta.url)), "..");
const TARGETS = ["rust", "swift", "kotlin", "node", "bun"];
const lines = (file: string): string[] => readFileSync(file, "utf8").split("\n").filter((l) => l !== "");
const result = (l: string): string => l.slice(l.lastIndexOf(" => ") + 4);
const cell = (s: string): string => s.replaceAll("|", "\\|");
const hexFloat = (s: string): string => s.replace(/f:([0-9a-f]{16})/g, (_, h: string) => {
  const x = new Float64Array(new BigUint64Array([BigInt("0x" + h)]).buffer)[0]!;
  return Object.is(x, -0) ? "-0" : String(x);
});

const OPS: Record<string, string> = {
  "n.round": "round to nearest of", "n.toint": "float to whole number:", "n.text": "text of the float", "n.div32": "32-bit `/`:",
  "n.rem32": "32-bit `%`:", "n.shl32": "32-bit `<<`:", "n.i2f32": "whole number to `f32`:", "n.pow": "power:",
};
const NATIVE: Record<string, string> = {
  "n.round": "Rust `f64::round`, Swift `.rounded()`, Kotlin `kotlin.math.round` (and Java `Math.round`), JavaScript `Math.round`",
  "n.toint": "Rust `as i64`, Swift `Int(x)`, Kotlin `.toLong()`, JavaScript `Math.trunc(x)` and `x | 0`",
  "n.text": "Rust `{}`, Swift `description`, Kotlin `toString()`, JavaScript `String(x)`",
};
const all = TARGETS.map((t) => lines(join(dir, `native.${t}.out`)));
console.log("**What the plain native operation answers (real runs, no helper)**\n");
console.log("| Case | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |\n| --- | --- | --- | --- | --- | --- |");
all[0]!.forEach((line, i) => {
  const src = line.slice(0, line.lastIndexOf(" => "));
  const [body, comment] = src.split(" # ") as [string, string | undefined];
  const [op, ...args] = body.split(" ");
  const label = `${OPS[op!] ?? op} ${comment ?? args.join(", ")}`;
  console.log(`| ${cell(label)} | ${all.map((a) => cell(hexFloat(result(a[i]!)))).join(" | ")} |`);
});
console.log(`\nThe native operations of the first rows: ${Object.values(NATIVE).join("; ")}.`);

const want = lines(join(lab, "cases", "parse.expected"));
const got = TARGETS.map((t) => lines(join(dir, `parse-native.${t}.out`)));
console.log("\n**Texts where a native parser and the Canoa grammar disagree (real runs)**\n");
console.log("| Function | Text | Canoa | Rust `str::parse` | Swift `Int(_:)`, `Double(_:)` | Kotlin `toLongOrNull`, `toDoubleOrNull` | Node `parseInt(s, 10)`, `Number(s)` | Bun |\n| --- | --- | --- | --- | --- | --- | --- | --- |");
let same = 0;
want.forEach((line, i) => {
  const rs = got.map((g) => result(g[i]!));
  if (rs.every((r) => r === result(line))) { same++; return; }
  const text = line.slice(line.indexOf("|") + 1, line.lastIndexOf("|"));
  const shown = JSON.stringify(text).replace(/[^\x20-\x7e]/g, (c) => `\\u{${c.codePointAt(0)!.toString(16)}}`);
  const cellText = shown.length === 2 ? "(empty text)" : `\`${shown.slice(1, -1).replaceAll("|", "\\|")}\``;
  console.log(`| \`${line.slice(2, line.indexOf(" "))}\` | ${cellText} | ${hexFloat(result(line))} | ${rs.map(hexFloat).join(" | ")} |`);
});
console.log(`\n${same} of the ${want.length} texts get the same answer from every native parser and from the Canoa grammar.`);
