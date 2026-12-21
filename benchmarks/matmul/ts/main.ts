const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 10_000) {
  throw new Error("size must be an integer from 0 to 10000");
}
const size = 160;

function matmul(a: Float64Array, b: Float64Array, c: Float64Array, n: number): void {
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < n; k++) {
      const aik = a[i * n + k];
      for (let j = 0; j < n; j++) {
        c[i * n + j] += aik * b[k * n + j];
      }
    }
  }
}

const a = new Float64Array(size * size);
const b = new Float64Array(size * size);
for (let i = 0; i < size; i++) {
  for (let j = 0; j < size; j++) {
    a[i * size + j] = (i * 3 + j * 7) % 10;
    b[i * size + j] = (i * 5 + j * 2) % 10;
  }
}
let digest = 0;
for (let round = 0; round < n; round++) {
  const c = new Float64Array(size * size);
  matmul(a, b, c, size);
  let total = 0;
  for (const value of c) total += value;
  digest += Math.floor(total);
  a[(round * 17) % (size * size)] = Math.floor(c[(round * 131) % (size * size)]) % 10;
}
console.log(digest);
