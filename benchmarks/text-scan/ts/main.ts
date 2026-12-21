const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 100_000) {
  throw new Error("size must be an integer from 0 to 100000");
}
const rows: string[] = [];
for (let i = 0; i < 3000; i++) rows.push(`${i},user${i},${(i * 37) % 1000}`);
const text = rows.join("\n");
let digest = 0;
for (let round = 0; round < n; round++) {
  for (const line of text.split("\n")) {
    const fields = line.split(",");
    const id = Number(fields[0]);
    const score = Number(fields[2]);
    digest = (digest * 31 + id + score + round) % 1000000007;
    if (fields[1].startsWith("user1")) digest += 1;
  }
}
console.log(digest);
