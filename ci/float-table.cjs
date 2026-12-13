// Regenerate the M1 table: 285 lab inputs and 715 finite SplitMix64 bit patterns (seed 1).
// Run from any folder with Node 26: node ci/float-table.cjs
const { readFileSync, writeFileSync } = require('node:fs');
const { join } = require('node:path');
const assert = require('node:assert/strict');
const root = join(__dirname, '..');
const table = join(root, 'tests/conformance/run/numbers/float-text-1000');
const view = new DataView(new ArrayBuffer(8));
const inputs = readFileSync(join(root, 'labs/number-tower/cases/floattext.in'), 'utf8').trim().split('\n');
assert.equal(inputs.length, 285);
const values = inputs.map(line => {
  const match = /^f\.text f:([0-9a-f]{16})$/.exec(line);
  assert.ok(match, line);
  view.setBigUint64(0, BigInt('0x' + match[1]), true);
  return view.getFloat64(0, true);
});
const expected = readFileSync(join(root, 'labs/number-tower/cases/floattext.expected'), 'utf8')
  .trim().split('\n').map(line => JSON.parse(line.slice(line.indexOf(' => ') + 4)));
assert.equal(expected.length, 285);
values.forEach((value, i) => assert.equal(String(value), expected[i]));
let state = 1n;
const mask = (1n << 64n) - 1n;
while (values.length < 1000) {
  state = (state + 0x9e3779b97f4a7c15n) & mask;
  let bits = state;
  bits = ((bits ^ (bits >> 30n)) * 0xbf58476d1ce4e5b9n) & mask;
  bits = ((bits ^ (bits >> 27n)) * 0x94d049bb133111ebn) & mask;
  bits ^= bits >> 31n;
  view.setBigUint64(0, bits, true);
  const value = view.getFloat64(0, true);
  if (!Number.isFinite(value)) continue;
  values.push(value);
  expected.push(String(value));
}
function literal(value) {
  if (Number.isNaN(value)) return 'float.NaN';
  if (value === Infinity) return 'float.Infinity';
  if (value === -Infinity) return '-float.Infinity';
  if (Object.is(value, -0)) return '-0.0';
  const text = value.toPrecision(17);
  return /[.eE]/.test(text) ? text : text + '.0';
}
let text = '// NUM5/TEST1: the 285 curated float texts, followed by 715 finite IEEE bit patterns\n// from SplitMix64 with seed 1. Literals have 17 significant digits; expected.txt\n// uses ECMAScript number text. Ten functions keep each JVM method below its limit.\n\n';
for (let n = 0; n < 10; n++) {
  text += `fn part${n}() {\n`;
  for (const value of values.slice(n * 100, n * 100 + 100)) text += `  print(${literal(value)})\n`;
  text += '}\n\n';
}
text += 'export fn main() {\n';
for (let n = 0; n < 10; n++) text += `  part${n}()\n`;
text += '}\n';
writeFileSync(join(table, 'main.cn'), text);
writeFileSync(join(table, 'expected.txt'), expected.join('\n') + '\n');
