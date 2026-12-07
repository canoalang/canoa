// Text lab, TypeScript target (Node and Bun): string operations by scalar position (STR2), the representation of `char` (STR1),
// what the native string functions answer (STR3), and the builder forms for one page of 1,000 rows (STR4).
//   node ts/text.ts facts|ops|page      (bun: the same)
import { H, engine } from "./harness.ts";
import { strLength, strAt, strSlice, strIndexOf } from "./rt.ts";

// ---------------------------------------------------------------- data (the same on every target)
let seed = 777;
const next = (): number => {
  seed = (Math.imul(seed, 1664525) + 1013904223) | 0;
  return seed >>> 8;
};
function asciiChar(r0: number): number {
  const r = r0 % 64;
  return r < 26 ? 97 + r : r < 52 ? 65 + r - 26 : r < 62 ? 48 + r - 52 : 32;
}
function makeText(n: number, mixed: boolean): string {
  const parts: string[] = [];
  for (let i = 0; i < n; i++) {
    const kind = mixed ? next() % 16 : 15;
    const r = next();
    parts.push(String.fromCodePoint(kind === 0 ? 0x1f600 + (r % 80) : kind === 1 ? 0x4e00 + (r % 1024) : kind === 2 ? 0xe0 + (r % 32) : asciiChar(r)));
  }
  // `join` gives one flat string. A string built with `+=` is a tree of pieces in V8 and in JavaScriptCore.
  return parts.join("");
}

// ---------------------------------------------------------------- STR2: operations by scalar position
type T = string[];
type P = number[];
function lengthScalars(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += strLength(t); return s; }
// The plain walk over the code units, with no test by the engine: what the helpers of `rt.ts` do for short pieces.
function walkLength(s: string): number {
  let pairs = 0;
  for (let i = 0; i < s.length; i++) {
    if ((s.charCodeAt(i) & 0xfc00) === 0xd800 && i + 1 < s.length && (s.charCodeAt(i + 1) & 0xfc00) === 0xdc00) { pairs++; i++; }
  }
  return s.length - pairs;
}
function walkAt(s: string, i: number): number {
  let o = 0;
  for (let k = 0; k < i; k++) if ((s.charCodeAt(o++) & 0xfc00) === 0xd800 && (s.charCodeAt(o) & 0xfc00) === 0xdc00) o++;
  return s.codePointAt(o)!;
}
function lengthWalk(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += walkLength(t); return s; }
function atWalk(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += walkAt(t, pos[j]!); return s; }
function lengthNative(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += t.length; return s; }
function atScalars(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += strAt(t, pos[j]!); return s; }
function atNative(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += t.charCodeAt(pos[j]!); return s; }
function sliceScalars(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += strSlice(t, pos[j]!, pos[j]! + 8).codePointAt(0)!; return s; }
function sliceNative(texts: T, pos: P): number { let s = 0; for (const t of texts) for (let j = 0; j < pos.length; j++) s += t.slice(pos[j]!, pos[j]! + 8).charCodeAt(0); return s; }
// Both engines move a call with the same arguments out of the loop over the positions: with `texts[i]` here, `indexOf` in
// a text of 65,536 units "took" 96 ns on Node and 18 ns on Bun. `zero` holds zeros that the engine reads again in every
// round, so it does not know the text of a call before the call.
function indexOfScalars(texts: T, zero: P, needles: T): number { let s = 0; for (let i = 0; i < texts.length; i++) for (let j = 0; j < zero.length; j++) s += strIndexOf(texts[i + zero[j]!]!, needles[i]!); return s; }
function indexOfNative(texts: T, zero: P, needles: T): number { let s = 0; for (let i = 0; i < texts.length; i++) for (let j = 0; j < zero.length; j++) s += texts[i + zero[j]!]!.indexOf(needles[i]!); return s; }
// iteration: a `char` as a number (the code point), or as a string of one scalar
function iterNumbers(texts: T): number {
  let s = 0;
  for (const t of texts) for (let i = 0; i < t.length;) { const c = t.codePointAt(i)!; s += c; i += c > 0xffff ? 2 : 1; }
  return s;
}
function iterStrings(texts: T): number { let s = 0; for (const t of texts) for (const c of t) s += c.codePointAt(0)!; return s; }
function iterNative(texts: T): number { let s = 0; for (const t of texts) for (let i = 0; i < t.length; i++) s += t.charCodeAt(i); return s; }
function charsNumbers(texts: T): number {
  let s = 0;
  for (const t of texts) {
    const v: number[] = [];
    for (let i = 0; i < t.length;) { const c = t.codePointAt(i)!; v.push(c); i += c > 0xffff ? 2 : 1; }
    s += v.length + v[v.length - 1]!;
  }
  return s;
}
function charsStrings(texts: T): number { let s = 0; for (const t of texts) { const v = Array.from(t); s += v.length + v[v.length - 1]!.codePointAt(0)!; } return s; }
function charsNative(texts: T): number { let s = 0; for (const t of texts) { const v = t.split(""); s += v.length + v[v.length - 1]!.charCodeAt(0); } return s; }
function loopAt(t: string): number { const n = strLength(t); let s = 0; for (let i = 0; i < n; i++) s += strAt(t, i); return s; }
function loopOf(t: string): number { let s = 0; for (let i = 0; i < t.length;) { const c = t.codePointAt(i)!; s += c; i += c > 0xffff ? 2 : 1; } return s; }
function loopNative(t: string): number { let s = 0; for (let i = 0; i < t.length; i++) s += t.charCodeAt(i); return s; }

function ops(h: H): void {
  for (const [label, mixed] of [["ascii", false], ["non-BMP", true]] as [string, boolean][]) {
    for (const n of [64, 65536]) {
      const texts: T = [];
      for (let i = 0; i < (n === 64 ? 16 : 1); i++) texts.push(makeText(n, mixed));
      const pos: P = [];
      for (let j = 0; j < (n === 64 ? 8 : 64); j++) pos.push(n === 64 ? j * 8 : (j * 1021 + 17) % (n - 16));
      const needles = texts.map((t) => strSlice(t, n - 16, n - 8));
      const k = (op: string): string => `${op} ${label} ${n}`;
      h.per = texts.length * pos.length;
      h.bench(k("length"), "scalars", lengthScalars, texts, pos);
      h.bench(k("length"), "scalars, walk only (no test for surrogates)", lengthWalk, texts, pos);
      h.bench(k("length"), "native", lengthNative, texts, pos);
      h.bench(k("at"), "scalars", atScalars, texts, pos);
      h.bench(k("at"), "scalars, walk only (no test for surrogates)", atWalk, texts, pos);
      h.bench(k("at"), "native", atNative, texts, pos);
      h.bench(k("slice"), "scalars", sliceScalars, texts, pos);
      h.bench(k("slice"), "native", sliceNative, texts, pos);
      const zero: P = pos.map(() => 0);
      h.bench(k("indexOf"), "scalars", indexOfScalars, texts, zero, needles);
      h.bench(k("indexOf"), "native", indexOfNative, texts, zero, needles);
      h.per = texts.length;
      h.bench(k("iterate"), "scalars: codePointAt loop (a number for each char)", iterNumbers, texts);
      h.bench(k("iterate"), "scalars: for (const c of s) (a string for each char)", iterStrings, texts);
      h.bench(k("iterate"), "native: charCodeAt loop (UTF-16 units)", iterNative, texts);
      h.bench(k("chars()"), "scalars: number[]", charsNumbers, texts);
      h.bench(k("chars()"), "scalars: Array.from(s) (string[])", charsStrings, texts);
      h.bench(k("chars()"), "native: s.split(\"\")", charsNative, texts);
      if (n === 65536) {
        // The loop that a TypeScript developer writes: `for (let i = 0; i < s.length; i++) use(s.at(i))`.
        h.per = 1;
        for (const m of [4096, 16384]) {
          const t = strSlice(texts[0]!, 0, m);
          h.bench(`index loop ${label} ${m}`, "scalars: at(i) for each i", loopAt, t);
          h.bench(`index loop ${label} ${m}`, "scalars: for c of s", loopOf, t);
          h.bench(`index loop ${label} ${m}`, "native: UTF-16 unit at i", loopNative, t);
        }
      }
    }
  }
}

// ---------------------------------------------------------------- STR1, STR3: facts
const scalars = (s: string): string => Array.from(s).map((c) => "U+" + c.codePointAt(0)!.toString(16).toUpperCase().padStart(4, "0")).join(" ");
function facts(): void {
  const fact = (name: string, value: string): void => console.log(`FACT\t${engine}\t${name}\t${value}`);
  const samples = ["a", "é", "é", "日", "\u{1F600}", "\u{1F44D}\u{1F3FD}", "\u{1F1E7}\u{1F1F7}", "\u{1F468}‍\u{1F469}‍\u{1F467}"];
  fact("01 type of a char", "no char type: a `number` (the code point) or a `string` of one scalar (1 or 2 UTF-16 code units)");
  fact("02 a value that is not a scalar (U+D800)", "\ud800".length === 1 ? "can exist in a `string` (a lone surrogate) and in a `number`" : "cannot exist");
  fact("03 native length", samples.map((s) => s.length).join(" ") + " (UTF-16 code units)");
  fact("04 length in scalars (helper)", samples.map((s) => strLength(s)).join(" "));
  const composed = "é", decomposed = "é";
  fact("05 native: U+00E9 == U+0065 U+0301", String(composed === decomposed));
  fact("06 native: U+0065 U+0301 starts with U+0065", String(decomposed.startsWith("e")));
  fact("07 native: U+0065 U+0301 includes U+0065", String(decomposed.includes("e")));
  fact("08 native: U+FF5E < U+1F600", String("～" < "\u{1F600}"));
  fact("09 native map: keys U+00E9 and U+0065 U+0301", `${new Set([composed, decomposed]).size} keys`);
  fact("10 native upper case of U+00DF, U+0149", scalars("ß".toUpperCase()) + " | " + scalars("ŉ".toUpperCase()));
  fact("11 native lower case of U+0391 U+03A3, U+0130", scalars("ΑΣ".toLowerCase()) + " | " + scalars("İ".toLowerCase()));
  const ws = [0x09, 0x0b, 0x1c, 0x1f, 0x85, 0xa0, 0x1680, 0x180e, 0x2028, 0x202f, 0x3000, 0xfeff];
  fact("12 native trim removes", ws.filter((c) => (String.fromCodePoint(c) + "x").trim() === "x").map((c) => "U+" + c.toString(16).toUpperCase().padStart(4, "0")).join(" "));
  fact("13 native split of \"a,b,,c\" by \",\"", `${"a,b,,c".split(",").length} parts`);
  fact("14 native split of \"ab\" by \"\"", `${"ab".split("").length} parts`);
  const t = "a\u{1F600}b\u{1F600}";
  fact("15 at(1), slice(1, 3), indexOf of U+1F600 in \"a\" U+1F600 \"b\" U+1F600 (helpers)",
    `${scalars(String.fromCodePoint(strAt(t, 1)))} | ${scalars(strSlice(t, 1, 3))} | ${strIndexOf(t, "\u{1F600}")}`);
}

// ---------------------------------------------------------------- STR4: one page of 1,000 rows
type Row = { id: number; name: string; qty: number };
const encoder = new TextEncoder();
function pageTemplate(rows: Row[]): string {
  let out = "<table>\n";
  for (const r of rows) out += `<tr><td>${r.id}</td><td>${r.name}</td><td>${r.qty}</td></tr>\n`;
  out += "</table>\n";
  return out;
}
function pagePieces(rows: Row[]): string {
  let out = "<table>\n";
  for (const r of rows) {
    out += "<tr><td>";
    out += r.id;
    out += "</td><td>";
    out += r.name;
    out += "</td><td>";
    out += r.qty;
    out += "</td></tr>\n";
  }
  out += "</table>\n";
  return out;
}
function pagePush(rows: Row[]): string {
  const parts: string[] = ["<table>\n"];
  for (const r of rows) parts.push(`<tr><td>${r.id}</td><td>${r.name}</td><td>${r.qty}</td></tr>\n`);
  parts.push("</table>\n");
  return parts.join("");
}
function pageMap(rows: Row[]): string {
  return "<table>\n" + rows.map((r) => `<tr><td>${r.id}</td><td>${r.name}</td><td>${r.qty}</td></tr>\n`).join("") + "</table>\n";
}
// A string made with `+=` is a tree of pieces in both engines until something reads its characters: `charCodeAt` makes
// it flat. The character must be used. Both engines drop a `charCodeAt` whose result is not used (`& 0`), and then the
// string stays a tree: the row "not read" shows the time of that.
let read = 0;
function flat(f: (rows: Row[]) => string, rows: Row[]): number { const out = f(rows); read += out.charCodeAt(out.length >> 1); return out.length; }
function encoded(f: (rows: Row[]) => string, rows: Row[]): number { return encoder.encode(f(rows)).length; }
function flatEncoded(f: (rows: Row[]) => string, rows: Row[]): number { const out = f(rows); read += out.charCodeAt(out.length >> 1); return encoder.encode(out).length; }
function notRead(f: (rows: Row[]) => string, rows: Row[]): number { return f(rows).length; }
function page(h: H): void {
  const rows: Row[] = [];
  for (let i = 1; i <= 1000; i++) rows.push({ id: i, name: `Product ${i}`, qty: (i * 7919) % 1000 });
  h.per = 1;
  for (const [name, f] of [["`out += template` for each row (STR4)", pageTemplate], ["`out += piece` for each piece", pagePieces],
    ["parts.push(row), then join", pagePush], ["rows.map(..).join(\"\")", pageMap]] as [string, (rows: Row[]) => string][]) {
    h.bench("page", name + ", a flat string", flat, f, rows);
    h.bench("page", name + ", then UTF-8 bytes", encoded, f, rows);
  }
  h.bench("page", "`out += template` for each row (STR4), made flat, then UTF-8 bytes", flatEncoded, pageTemplate, rows);
  h.bench("page", "`out += template` for each row (STR4), not read: a tree of pieces, not a page", notRead, pageTemplate, rows);
  if (read === 0) throw new Error("no page was read");
}

const h = new H();
const part = process.argv[2] ?? "";
if (part === "facts") facts();
else if (part === "ops") ops(h);
else if (part === "page") page(h);
else { facts(); ops(h); page(h); }
