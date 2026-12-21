// Lab L9: writes the tables of the lab.
//   node cases.mjs <out-dir>
// `tables.txt`   the inputs of the tables: one case on each line, the fields apart by a tab.
// `oracle.txt`   for each line of `tables.txt`, the result that the spec gives, or `?` when the lab has none.
//                The numbers have an oracle (ECMAScript, and the tables of labs/number-tower); the text functions have none:
//                their gate is the JVM (ROAD, L9).
// `floats.txt`   the bits of the 1,000,000 floats (16 hex digits on each line), and `floats.oracle.txt` their text in Node.
// A text is written in ASCII: `\\` is a backslash, and every other byte outside 0x20 to 0x7e, and the quote, is `\u{hex}` of the scalar.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const out = process.argv[2];
mkdirSync(out, { recursive: true });

export const esc = (s) =>
  [...s].map((c) => {
    const p = c.codePointAt(0);
    return c === "\\" ? "\\\\" : p >= 0x20 && p <= 0x7e && c !== '"' ? c : `\\u{${p.toString(16)}}`;
  }).join("");
const bitsOf = (x) => {
  const b = new DataView(new ArrayBuffer(8));
  b.setFloat64(0, x);
  return b.getBigUint64(0).toString(16).padStart(16, "0");
};
const fromBits = (h) => {
  const b = new DataView(new ArrayBuffer(8));
  b.setBigUint64(0, BigInt("0x" + h));
  return b.getFloat64(0);
};
// The one NaN that a runtime may write (the lab of the numbers writes every NaN as the quiet NaN).
const hexOf = (x) => (Number.isNaN(x) ? "7ff8000000000000" : bitsOf(x));

const lines = [];
const add = (input, want = "?") => lines.push([input, want]);

// ---- the text of a float (NUM5): the 285 values of the lab of the numbers, with the text of Node.
const here = new URL(".", import.meta.url).pathname;
const fixtures = readFileSync(here + "../../crates/canoa_emit_kotlin/runtime/test/floattext.txt", "utf8").trim().split("\n");
for (const line of fixtures) {
  const [bits, text] = [line.slice(0, 16), line.slice(17)];
  add(`float.text\t${bits}`, esc(text));
}

// ---- the parsers (NUM5): the 109 texts of the lab of the numbers, then more.
const parseIn = readFileSync(here + "../number-tower/cases/parse.in", "utf8").trim().split("\n");
const parseOut = readFileSync(here + "../number-tower/cases/parse.expected", "utf8").trim().split("\n");
parseIn.forEach((line, i) => {
  const m = /^p\.(int|float) \|(.*)\|$/s.exec(line);
  const want = parseOut[i].slice(parseOut[i].lastIndexOf(" => ") + 4);
  add(`${m[1]}.parse\t${esc(m[2])}`, want === "none" ? "none" : m[1] === "int" ? want : want.slice(2));
});
for (const t of ["9007199254740991", "9007199254740992", "-9007199254740991", "-9007199254740992", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809", "00000000000000000000000000012", "٣", "１２", "1\u0000", "−5"]) {
  add(`int.parse\t${esc(t)}`);
}
for (const t of ["1e22", "1e23", "1.7976931348623157e+308", "4.35e-322", "123456789.123456789e-5", "0.000001", "0.0000001", "1e-7", "100000000000000000000", "1000000000000000000000", "0.1e1", "٣", "1e1_0", " "]) {
  add(`float.parse\t${esc(t)}`);
}

// ---- toFixed (NUM6): ECMAScript Number.prototype.toFixed.
const fixedValues = [0, -0, 0.5, 1.5, 2.5, -0.5, -1.5, -2.5, 1.005, 8.345, 1.45, 10.235, 0.000001, 1e-10, 123.456, -123.456, 0.1, 0.7, 5e-324,
  1.7976931348623157e308, 999999999999999900000, 1e21, 1e20, 123456789012345680000, 0.3, 2 ** 53, 2 ** 53 + 2, 1 / 3, 2 / 3, NaN, Infinity, -Infinity, 4.35, 0.615, 10.5, 1.255].map(bitsOf);
for (const v of fixedValues) {
  for (const d of [0, 1, 2, 3, 5, 10, 20, 50, 100]) {
    const x = fromBits(v);
    add(`toFixed\t${v}\t${d}`, esc(Math.abs(x) >= 1e21 || !Number.isFinite(x) ? String(x) : x.toFixed(d)));
  }
}
for (const d of [-1, 101, 1000]) add(`toFixed\t${bitsOf(1.5)}\t${d}`, "trap: invalid argument");

// ---- the functions of STR3, over a list of texts that holds the cases that make the natives differ.
const spaces = ["\t", "\n", "\u000b", "\f", "\r", " ", "\u00a0", "\u1680", "\u2000", "\u200a", "\u2028", "\u2029", "\u202f", "\u205f", "\u3000", "\ufeff"];
const notSpaces = ["\u0085", "\u180e", "\u200b", "\u2060", "\u001c", "\u001f"];
const S = ["", "a", "abc", "Hello, World", "  x  ", " \t\n x \u00a0", ...spaces.map((c) => `${c}x${c}`), ...notSpaces.map((c) => `${c}x${c}`),
  "\u00e9", "e\u0301", "\u{1F600}", "a\u{1F600}b", "\u{1F469}\u200d\u{1F680}", "\u0130stanbul", "\u0131i", "\u00df", "\ufb03", "\u0391\u03a3", "\u0391\u03a3 \u03a3",
  "\u03a3\u0391\u03a3", "\u01c5", "\u0149", "\u1fb3", "i\u0307", "\u2167", "\u01f0", "\u0390", "aaa", "a,b,,c,", ",", "a$b", "$$ $& $` $'", "\u{10400}", "\u{1043f}"];
const T = ["a", "aa", ",", "\u00e9", "e", "\u{1F600}", " ", "$", "\u0301", "\u03c3", "x"];
for (const s of S) {
  for (const op of ["trim", "trimStart", "trimEnd", "upper", "lower", "count"]) add(`${op}\t${esc(s)}`);
  for (const t of T) {
    for (const op of ["includes", "startsWith", "endsWith", "split"]) add(`${op}\t${esc(s)}\t${esc(t)}`);
  }
  add(`split\t${esc(s)}\t`);
  for (const t of ["", "a", ",", "\u00e9", "\u{1F600}", "aa"]) {
    for (const r of ["", "x", "$$", "$&", "$`", "$'", "$", "$1", "[$&]", "$$&", "\u{1F600}"]) add(`replaceAll\t${esc(s)}\t${esc(t)}\t${esc(r)}`);
  }
  for (const n of [0, 1, 5, 10]) {
    for (const f of ["", " ", "ab", "\u{1F600}", "\u00e9\u{1F600}x"]) {
      add(`padStart\t${esc(s)}\t${n}\t${esc(f)}`);
      add(`padEnd\t${esc(s)}\t${n}\t${esc(f)}`);
    }
  }
  for (const n of [0, 1, 3, -1]) add(`repeat\t${esc(s)}\t${n}`);
}
for (const list of [[], ["a"], ["a", "b", "c"], ["", ""], ["\u00e9", "\u{1F600}", "$&"]]) {
  for (const sep of ["", ",", ", ", "\u{1F600}"]) add(`join\t${list.map(esc).join("\u0001")}\t${esc(sep)}`);
}
writeFileSync(`${out}/tables.txt`, lines.map(([i]) => i).join("\n") + "\n");
writeFileSync(`${out}/oracle.txt`, lines.map(([, w]) => w).join("\n") + "\n");

// ---- 1,000,000 floats: six classes, one seed. The bits come from xorshift64* (Vigna 2016).
let state = 0x9e3779b97f4a7c15n;
const M = (1n << 64n) - 1n;
const next = () => {
  state ^= state >> 12n;
  state ^= (state << 25n) & M;
  state ^= state >> 27n;
  return (state * 0x2545f4914f6cdd1dn) & M;
};
const f64 = (bits) => {
  const b = new DataView(new ArrayBuffer(8));
  b.setBigUint64(0, bits);
  return b.getFloat64(0);
};
const all = [];
for (let i = 0; i < 400000; i++) all.push(f64(next())); // any bit pattern, NaNs included
for (let i = 0; i < 200000; i++) all.push(f64((0x3ffn << 52n) | (next() >> 12n)) - 1); // the unit interval, 52 random bits
for (let i = 0; i < 200000; i++) all.push(Number(next() % 1000000000n) / 10 ** Number(next() % 11n)); // few digits
for (let i = 0; i < 100000; i++) {
  const x = Math.fround(f64(next() & 0xffffffffffffffffn)); // widened floats, most are 0 or infinity: keep the finite ones
  all.push(Number.isFinite(x) && x !== 0 ? x : Math.fround(Number(next() % 100000000n) / 1e4));
}
for (let e = -324; e <= 308; e++) {
  const p = Number(`1e${e}`);
  for (const k of [-2, -1, 0, 1, 2]) {
    const b = new DataView(new ArrayBuffer(8));
    b.setFloat64(0, p);
    b.setBigUint64(0, b.getBigUint64(0) + BigInt(k));
    all.push(b.getFloat64(0));
  }
}
for (let e = 0; e < 64; e++) for (const k of [-1, 0, 1]) all.push(2 ** e + k);
while (all.length < 1000000) all.push(Number(next() % 10000000n) / 1000 * (next() % 2n ? 1 : -1));
all.length = 1000000;
writeFileSync(`${out}/floats.txt`, all.map(bitsOf).join("\n") + "\n");
writeFileSync(`${out}/floats.oracle.txt`, all.map((x) => String(x === 0 ? 0 : x)).join("\n") + "\n");
console.log(`${lines.length} table cases, ${all.length} floats`);
