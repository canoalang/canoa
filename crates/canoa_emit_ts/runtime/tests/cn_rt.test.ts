// Native tests of the TypeScript runtime, with no test framework: `node cn_rt.test.ts` and `bun cn_rt.test.ts`.
// Exit status 0 when every check passes. The `CANOA_TARGET_TESTS=1` test of `canoa_emit_ts` runs both.
//   - float_text.txt: 1,000 values with the text of Node's `Number.prototype.toString` (NUM5): the 285 values of
//     the number lab (`labs/number-tower/cases/floattext.in`), then the first 715 values of its seeded `doubles`
//     generator (`labs/number-tower/tools/gen_cases.ts`).
//   - int_edges.txt: the `a.*` cases of the lab (`labs/number-tower/cases/edges.expected`), run through the
//     TypeScript forms of `language/numbers-and-text.md`, section 6.1, as the printer writes them.
//   - child.ts: each trap line, the flush before it, and the exit status, in a child process.
import {
  cn_convTrap,
  cn_indexTrap,
  cn_index,
  cn_unwrap,
  cn_sized,
  cn_sizeLimit,
  cn_pushAll,
  cn_spliceAll,
  cn_concatAll,
  cn_filled,
  cn_swap,
  cn_divTrap,
  cn_intPow,
  cn_isLimit,
  cn_isTrap,
  cn_overflowTrap,
  cn_strCompare,
  cn_trap,
  cn_utf8Encode,
} from "../cn_rt.ts";

type Fs = { readFileSync(path: string, encoding: "utf8"): string };
type Run = { status: number | null; stdout: string; stderr: string };
type ChildProcess = { spawnSync(command: string, args: string[], options: { encoding: "utf8" }): Run };
type Process = {
  execPath: string;
  exitCode?: number;
  getBuiltinModule(id: "node:fs"): Fs;
  getBuiltinModule(id: "node:child_process"): ChildProcess;
};
declare const console: { log(text: string): void; error(text: string): void };

const proc = (globalThis as unknown as { process: Process }).process;
const here = (import.meta as unknown as { dirname: string }).dirname;
const read = (name: string): string[] => proc.getBuiltinModule("node:fs").readFileSync(`${here}/${name}`, "utf8").trimEnd().split("\n");
const engine = (globalThis as { Bun?: unknown }).Bun === undefined ? "node" : "bun";

let failed = 0;
let passed = 0;
function check(name: string, actual: unknown, expected: unknown): void {
  if (actual === expected) {
    passed++;
    return;
  }
  failed++;
  console.error(`FAIL ${name}: got ${JSON.stringify(actual)}, expected ${JSON.stringify(expected)}`);
}

// ----- float text (NUM5) -----

const view = new DataView(new ArrayBuffer(8));
function fromBits(hex: string): number {
  view.setBigUint64(0, BigInt("0x" + hex));
  return view.getFloat64(0);
}
function bits(x: number): string {
  if (Number.isNaN(x)) return "7ff8000000000000";
  view.setFloat64(0, x);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
}
const floats = read("float_text.txt");
check("the float table has 1,000 values", floats.length, 1000);
for (const line of floats) {
  const [hex = "", text = ""] = line.split(" ");
  const x = fromBits(hex);
  check(`String(${hex})`, String(x), text);
  check(`template hole ${hex}`, `${x}`, text);
}

// ----- the checked forms of section 6.1, as printed -----

let cn_t1 = 0;
let cn_t2 = 0;
const forms: Record<string, (a: number, b: number) => number> = {
  "a.add": (a, b) => (cn_t1 = a + b, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1),
  "a.sub": (a, b) => (cn_t1 = a - b, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1),
  "a.mul": (a, b) =>
    (cn_t1 = Math.imul(a, b), cn_t1 !== (cn_t2 = a * b) && ((cn_t2 > 9007199254740991 || cn_t2 < -9007199254740991) && cn_overflowTrap(), cn_t1 = cn_t2), cn_t1),
  "a.neg": (a) => (0 - a),
  "a.div": (a, b) => (b === 0 && cn_divTrap(), Math.trunc(a / b) + 0),
  "a.rem": (a, b) => (b === 0 && cn_divTrap(), a % b + 0),
  "a.pow": (a, b) => cn_intPow(a, b),
  "a.floor": (x) => (cn_t1 = Math.floor(x), cn_t1 >= -9007199254740991 && cn_t1 <= 9007199254740991 || cn_convTrap(), cn_t1 + 0),
  "a.ceil": (x) => (cn_t1 = Math.ceil(x), cn_t1 >= -9007199254740991 && cn_t1 <= 9007199254740991 || cn_convTrap(), cn_t1 + 0),
  "a.trunc": (x) => (cn_t1 = Math.trunc(x), cn_t1 >= -9007199254740991 && cn_t1 <= 9007199254740991 || cn_convTrap(), cn_t1 + 0),
  "a.round": (x) => (cn_t1 = Math.round(x), cn_t1 >= -9007199254740991 && cn_t1 <= 9007199254740991 || cn_convTrap(), cn_t1 + 0),
  "a.fdiv": (a, b) => (a / b),
  "a.text": (a) => a,
};
/** An `int` result: "-0" must never appear. */
const intText = (r: number): string => (Object.is(r, -0) ? "-0" : String(r));
let edges = 0;
for (const line of read("int_edges.txt")) {
  const [input = "", expected = ""] = line.split(" => ");
  const [op = "", ...args] = (input.split(" # ")[0] ?? "").split(" ");
  const form = forms[op];
  if (form === undefined) throw new Error("unknown operation " + op);
  const operand = (k: number): number => (args[k]?.startsWith("f:") ? fromBits(args[k].slice(2)) : Number(args[k] ?? "0"));
  let actual: string;
  try {
    const r = form(operand(0), operand(1));
    actual = op === "a.fdiv" ? "f:" + bits(r) : op === "a.text" ? `"${r}"` : intText(r);
  } catch (e) {
    if (!cn_isTrap(e)) throw e;
    actual = "trap";
  }
  check(line, actual, expected);
  edges++;
}
check("the edge cases of int", edges, 417);
check("the line of a trap", (() => {
  try {
    cn_intPow(2, -1);
  } catch (e) {
    return (e as Error).message;
  }
  return "";
})(), "canoa: trap: negative exponent");

// ----- the order of strings (STR5) and the UTF-8 bytes -----

const orders: [string, string, number][] = [
  ["", "", 0], ["", "a", -1], ["a", "", 1], ["ab", "abc", -1], ["abc", "ab", 1], ["Z", "a", -1], ["a", "b", -1],
  ["\u{FF5E}", "\u{1F600}", -1], ["\u{1F600}", "\u{FF5E}", 1], ["\u{E000}", "\u{1F600}", -1], ["\u{D7FF}", "\u{1F600}", -1],
  ["\u{1F600}", "\u{1F601}", -1], ["\u{10000}", "\u{FFFF}", 1], ["é", "e\u{301}", 1], ["\u{1F600}a", "\u{1F600}b", -1],
];
for (const [a, b, r] of orders) check(`compare ${JSON.stringify(a)} ${JSON.stringify(b)}`, cn_strCompare(a, b), r);
check("the bytes of a scalar above U+FFFF", Array.from(cn_utf8Encode("é\u{1F600}")).join(" "), "195 169 240 159 152 128");
check("the bytes of no text", cn_utf8Encode("").length, 0);

check("missing search index", cn_index(-1), undefined);
check("zero search index", cn_index(0), 0);
check("maximum search index", cn_index(2147483646), 2147483646);
check("unwrap present", cn_unwrap<number>(0), 0);

// ----- Array growth without host argument-spread limits -----
const array: number[] = [1];
cn_pushAll(array, [2, 3]);
check("array spread values", array.join(","), "1,2,3");
cn_pushAll(array, []);
check("empty spread", array.length, 3);
check("sized preserves identity", cn_sized(array) === array, true);
const bigItems = Array.from({ length: 300000 }, (_, index) => index);
const bigArray: number[] = [];
cn_pushAll(bigArray, bigItems);
check("large spread count", bigArray.length, 300000);
check("large spread order", bigArray[299999], 299999);
cn_spliceAll(bigArray, 0, 0, bigItems);
check("large prepend count", bigArray.length, 600000);
check("large prepend old suffix", bigArray[300000], 0);
check("large prepend order", bigArray[599999], 299999);
const concatenated = cn_concatAll([7], Array.from({ length: 300000 }, () => [1]));
check("concat large rest count", concatenated.length, 300001);
check("concat receiver first", concatenated[0], 7);
check("concat rest last", concatenated[300000], 1);
const concatSource = [2, 3];
const concatCopy = cn_concatAll(concatSource, [[], concatSource]);
concatCopy[0] = 9;
check("concat independent container", concatSource.join(","), "2,3");
check("concat ordered parts", concatCopy.join(","), "9,3,2,3");
check("concat empty", cn_concatAll([], []).length, 0);

let fillCopies = 0;
const fillSource = [1];
const copyFill = (value: number[]): number[] => { fillCopies++; return value.slice(); };
const filled = cn_filled(3, fillSource, copyFill);
check("filled copy count", fillCopies, 3);
filled[0]!.push(2);
check("filled source independent", fillSource.join(","), "1");
check("filled second independent", filled[1]!.join(","), "1");
check("filled third independent", filled[2]!.join(","), "1");
fillCopies = 0;
check("filled empty", cn_filled(0, fillSource, copyFill).length, 0);
check("empty filled no copies", fillCopies, 0);
for (const count of [-1, -9007199254740991]) {
  let error: unknown;
  try { cn_filled(count, fillSource, copyFill); } catch (caught) { error = caught; }
  check("negative filled traps", cn_isTrap(error), true);
  check("negative filled kind", (error as { message: string }).message, "canoa: trap: invalid argument");
}
check("negative filled no copies", fillCopies, 0);
check("filled optional", cn_filled(2, undefined, (value) => value).join(","), ",");
check("filled plain", cn_filled(3, 7, (value) => value).join(","), "7,7,7");

const spliced = [1, 2, 3, 4];
check("splice removed content", cn_spliceAll(spliced, -3, 2, [7]).join(","), "2,3");
check("splice shrinks", spliced.join(","), "1,7,4");
cn_spliceAll(spliced, -100, -2, [0]);
cn_spliceAll(spliced, 100, 100, [5]);
check("splice clamps positions and counts", spliced.join(","), "0,1,7,4,5");
const selfSplice = [1, 2];
cn_spliceAll(selfSplice, 0, 0, selfSplice);
check("splice fixes an aliased input", selfSplice.join(","), "1,2,1,2");
const swapped: (number | undefined)[] = [undefined, 4];
cn_swap(swapped, 0, 1);
check("swap preserves null elements", swapped.join(","), "4,");
for (const index of [-1, swapped.length, 4294967296, 9007199254740991]) {
  let error: unknown;
  try { cn_swap(swapped, 0, index); } catch (caught) { error = caught; }
  check("swap checks before mutation", swapped.join(","), "4,");
  check("swap raises an index trap", cn_isTrap(error), true);
}

for (const index of [-1, array.length, 4294967296, 9007199254740991]) {
  let error: unknown;
  try { array[index] ?? cn_indexTrap(); } catch (caught) { error = caught; }
  check("array bounds produce a trap", cn_isTrap(error), true);
  check("array bounds trap text", (error as Error).message, "canoa: trap: index out of range");
}
const optionalArray: (number | undefined)[] = [undefined];
check("null element is in range", 0 < optionalArray.length ? optionalArray[0] : cn_indexTrap(), undefined);
check("negative at counts from end", array.at(-1), 3);
check("out of range at is absent", array.at(-4), undefined);
let mutated = false;
const fullArray = new Proxy<number[]>([], {
  get: (_target, key) => {
    if (key === "length") return 2147483647;
    if (key === "push") return (): void => { mutated = true; };
    return undefined;
  },
});
check("maximum array size is accepted", cn_sized(fullArray) === fullArray, true);
cn_pushAll(fullArray, []);
check("maximum prepend without growth", cn_spliceAll(fullArray, 0, 0, []).length, 0);
for (const operation of [() => cn_filled(2147483648, fillSource, copyFill), () => cn_filled(9007199254740991, fillSource, copyFill), () => cn_concatAll(fullArray, [[1]]), cn_sizeLimit, () => cn_pushAll(fullArray, [1]), () => cn_spliceAll(fullArray, 0, 0, [1]),
  () => cn_sized(new Proxy<number[]>([], { get: () => 2147483648 }))]) {
  let error: unknown;
  try { operation(); } catch (caught) { error = caught; }
  check("array size is a limit", cn_isLimit(error), true);
  check("array size is not a trap", cn_isTrap(error), false);
}
check("growth is checked before mutation", mutated, false);
check("oversized filled no copies", fillCopies, 0);

// ----- the trap protocol, in a child process (ERR2, ERR3; `execution.md`, sections 3.6, 3.7 and 5) -----

check("a trap is marked", cn_isTrap((() => { try { cn_trap("x"); } catch (e) { return e; } })()), true);
check("an Error is no trap", cn_isTrap(new Error("canoa: trap: x")), false);
check("a stack overflow is a limit", cn_isLimit(new RangeError("Maximum call stack size exceeded.")), true);
check("a RangeError of a program is no limit", cn_isLimit(new RangeError("toFixed() digits")), false);

const scenes: [string, string, string, number][] = [
  // [scene, standard output, first line of standard error, exit status]
  ["overflow", "before\n", "canoa: trap: integer overflow", 70],
  ["array-filled-negative", "before\n", "canoa: trap: invalid argument", 70],
  ["division", "before\n", "canoa: trap: division by zero", 70],
  ["assert", "before\n", "canoa: trap: assertion failed", 70],
  ["trap", "before\n", "canoa: trap: two words", 70],
  ["conversion", "before\n", "canoa: trap: conversion out of range", 70],
  ["exponent", "before\n", "canoa: trap: negative exponent", 70],
  ["foreign", "before\n", "canoa: trap: foreign exception", 70],
  ["status", "seven\n", "", 7],
  ["status-range", "", "canoa: trap: conversion out of range", 70],
  ["void", "a\nb\n", "", 0],
  ["args", "x|y z\n", "", 0],
];
const child = `${here}/child.ts`;
const spawn = proc.getBuiltinModule("node:child_process");
for (const [scene, stdout, stderr, status] of scenes) {
  const run = spawn.spawnSync(proc.execPath, scene === "args" ? [child, scene, "x", "y z"] : [child, scene], { encoding: "utf8" });
  check(`${scene}: standard output`, run.stdout, stdout);
  check(`${scene}: trap line`, run.stderr.split("\n")[0], stderr);
  check(`${scene}: exit status`, run.status, status);
}
{
  // The buffer: 3,000 lines of 100 bytes pass the bound of 65,536 bytes; then one line of 70,000 bytes; then a trap.
  const run = spawn.spawnSync(proc.execPath, [child, "big"], { encoding: "utf8" });
  const lines = run.stdout.split("\n");
  check("big: line count", lines.length, 3002);
  check("big: order", lines[2999], "2999 " + "x".repeat(95 - String(2999).length));
  check("big: one long line", lines[3000]?.length, 70000);
  check("big: trap line", run.stderr.split("\n")[0], "canoa: trap: integer overflow");
  check("big: exit status", run.status, 70);
}
{
  // On Bun a program that only prints loads no native module, which would take 2 to 4 MB of memory.
  const run = spawn.spawnSync(proc.execPath, [child, "modules"], { encoding: "utf8" });
  check("modules: standard output", run.stdout, "a\nb\n");
  check("modules: loaded", new Set(run.stderr.split("\n")).has("node:fs"), engine !== "bun");
}
{
  // A limit is no trap: the native text, status 70, and the output before it (section 5.6).
  const run = spawn.spawnSync(proc.execPath, [child, "limit"], { encoding: "utf8" });
  check("limit: standard output", run.stdout, "before\n");
  check("limit: native text", run.stderr.startsWith("RangeError: Maximum call stack size exceeded"), true);
  check("limit: exit status", run.status, 70);
}

for (const scene of ["array-limit", "array-splice-limit", "array-concat-limit", "array-filled-limit"]) {
  const run = spawn.spawnSync(proc.execPath, [child, scene], { encoding: "utf8" });
  check("array limit: flushed output", run.stdout, "before\n");
  check("array limit: native text", run.stderr.startsWith("RangeError: Invalid array length"), true);
  check("array limit: process stopped", run.status !== 0, true);
}

console.log(`${engine}: ${passed} checks passed, ${failed} failed`);
if (failed > 0) proc.exitCode = 1;
