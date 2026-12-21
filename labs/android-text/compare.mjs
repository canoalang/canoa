// Lab L9: compares the outputs of the JVM and of Android, and the JVM with the oracle.
//   node compare.mjs <cases-dir> <jvm-dir> <android-dir>
// The gate of L9 is "Android = JVM" for every line of every table. The oracle is information.
import { readFileSync } from "node:fs";
const [cases, jvm, android] = process.argv.slice(2);
const read = (path) => readFileSync(path, "utf8").replace(/\n$/, "").split("\n");
let fail = false;

function table(name, inputs, a, b, oracle) {
  const kinds = new Map();
  let mismatch = 0;
  const shown = [];
  for (let i = 0; i < a.length; i++) {
    const op = name.startsWith("floats") ? "float.text" : inputs[i].split("\t")[0];
    const k = kinds.get(op) ?? { n: 0, android: 0, oracle: 0, oracleN: 0 };
    kinds.set(op, k);
    k.n++;
    if (a[i] !== b[i]) {
      k.android++;
      mismatch++;
      if (shown.length < 8) shown.push(`  ${inputs[i]}\n    jvm     ${a[i]}\n    android ${b[i]}`);
    }
    if (oracle && oracle[i] !== "?") {
      k.oracleN++;
      if (oracle[i] !== a[i]) k.oracle++;
    }
  }
  console.log(`${name}: ${a.length} lines, jvm and android differ on ${mismatch}`);
  for (const [op, k] of kinds) {
    console.log(`  ${op.padEnd(12)} ${String(k.n).padStart(8)} cases, android != jvm: ${String(k.android).padStart(6)}, jvm != oracle: ${k.oracleN ? `${k.oracle} of ${k.oracleN}` : "no oracle"}`);
  }
  for (const s of shown) console.log(s);
  if (a.length !== b.length || mismatch) fail = true;
}

for (const [name, inputFile, outFile, oracleFile] of [
  ["tables", "tables.txt", "tables.out", "oracle.txt"],
  ["floats", "floats.txt", "floats.out", "floats.oracle.txt"],
  ["floats-other", "floats.txt", "floats-other.out", "floats.oracle.txt"],
]) {
  const inputs = read(`${cases}/${inputFile}`);
  table(name, inputs, read(`${jvm}/${outFile}`), read(`${android}/${outFile}`), read(`${cases}/${oracleFile}`));
}
console.log(fail ? "FAIL: a table of Android is not the table of the JVM" : "every table of Android is the table of the JVM");
process.exit(fail ? 1 : 0);
