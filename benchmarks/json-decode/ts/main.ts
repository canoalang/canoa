const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 1_000_000) {
  throw new Error("size must be an integer from 0 to 1000000");
}
type Rec = { id: number; name: string; score: number; active: boolean; tags: string[] };
const parts: string[] = [];
for (let i = 0; i < n; i++) {
  const name = i % 10 === 0 ? `say \\"hi\\" ${i}` : `user ${i}`;
  parts.push(`{"id":${i},"name":"${name}","score":${(i * 37) % 1000},"active":${i % 3 === 0},"tags":["a","t${i % 10}"]}`);
}
const recs: Rec[] = JSON.parse(`[${parts.join(",")}]`);
let digest = 0;
for (const rec of recs) {
  digest = (digest * 31 + rec.id + rec.score + rec.tags.length) % 1000000007;
  if (rec.active) digest += 1;
  if (rec.name.startsWith("say")) digest += 2;
}
console.log(`${recs.length} ${digest}`);
