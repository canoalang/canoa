const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 100_000_000) {
  throw new Error("size must be an integer from 0 to 100000000");
}
let value = 0;
let sum = 0;
for (let i = 0; i < n; i++) {
  sum += value;
  value += 1;
}
console.log(sum);
