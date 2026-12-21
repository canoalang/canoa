const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 100_000_000) {
  throw new Error("size must be an integer from 0 to 100000000");
}
let counter = 0;
const values: number[] = [];

function bump(step: number): void {
  counter += step;
}

function record(): void {
  const slot = counter % 1000;
  values[slot] = (values[slot] + counter) % 1000003;
}

function peek(): number {
  const slot = (counter * 7) % 1000;
  return counter + values[slot];
}

for (let i = 0; i < 1000; i++) values.push(i);
let digest = 0;
for (let i = 0; i < n; i++) {
  bump((i % 7) + 1);
  record();
  digest = (digest * 31 + peek()) % 1000000007;
}
let sum = 0;
for (const v of values) sum += v;
console.log(`${digest} ${sum}`);
