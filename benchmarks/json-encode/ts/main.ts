const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 1_000_000) {
  throw new Error("size must be an integer from 0 to 1000000");
}
type Rec = { id: number; name: string; score: number; active: boolean; tags: string[] };
const recs: Rec[] = [];
for (let i = 0; i < n; i++) {
  const name = i % 10 === 0 ? `say "hi" ${i}` : `user ${i}`;
  recs.push({ id: i, name, score: (i * 37) % 1000, active: i % 3 === 0, tags: ["a", `t${i % 10}`] });
}
const text = JSON.stringify(recs);
console.log(`${text.length} ${text.slice(0, 100)}`);
