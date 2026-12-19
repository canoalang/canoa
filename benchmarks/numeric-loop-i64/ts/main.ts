const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 10_000_000) {
  throw new Error("size must be an integer from 0 to 10000000");
}
let value = 0n;
let hash = -3750763034362895579n;
for (let i = 0; i < n; i++) {
  hash = BigInt.asIntN(64, (hash ^ value) * 1099511628211n);
  value = BigInt.asIntN(64, value + 1n);
}
console.log(String(hash));
