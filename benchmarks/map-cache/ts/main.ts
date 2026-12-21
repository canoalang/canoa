const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 10_000_000) {
  throw new Error("size must be an integer from 0 to 10000000");
}
const counts = new Map<string, number>();
let hits = 0;
for (let i = 0; i < n; i++) {
  const word = `w${(i * 7919) % 127}`;
  counts.set(word, (counts.get(word) ?? 0) + 1);
  hits += counts.get(`w${(i * 31) % 181}`) ?? 0;
}
console.log(`${counts.size} ${hits}`);
