const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 100_000_000) {
  throw new Error("size must be an integer from 0 to 100000000");
}
let value = 0;
let hash = 7;
for (let i = 0; i < n; i++) {
  hash = (hash * 31 + value) % 1000000007;
  value++;
}
console.log(hash);
