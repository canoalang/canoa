const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 4_000_000) {
  throw new Error("size must be an integer from 0 to 4000000");
}
type Item = { id: number; qty: number };
const items: Item[] = [];
for (let i = 0; i < n; i++) items.push({ id: i, qty: (i * 7) % 100 });
let digest = 0;
for (let round = 0; round < 10; round++) {
  let sum = 0;
  for (const it of items) {
    if ((it.qty + round) % 3 === 0) sum += it.id;
  }
  digest += sum;
}
console.log(digest);
