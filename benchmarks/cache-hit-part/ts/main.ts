const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 1_000_000) {
  throw new Error("size must be an integer from 0 to 1000000");
}
type Entry = { key: string; lines: string[] };
type Cache = { entries: Map<string, Entry>; hits: number };

function lookup(cache: Cache, key: string): string[] | undefined {
  const entry = cache.entries.get(key);
  if (entry === undefined) return undefined;
  cache.hits += 1;
  return entry.lines;
}

const cache: Cache = { entries: new Map(), hits: 0 };
for (let k = 0; k < 20; k++) {
  const lines: string[] = [];
  for (let j = 0; j < 20; j++) lines.push(`line ${k}.${j}`);
  cache.entries.set(`k${k}`, { key: `k${k}`, lines });
}
let digest = 0;
for (let i = 0; i < n; i++) {
  const lines = lookup(cache, `k${i % 24}`);
  if (lines !== undefined) {
    digest = (digest * 31 + lines.length + (lines[i % 20].endsWith("7") ? 1 : 0)) % 1000000007;
  }
}
console.log(`${digest} ${cache.hits}`);
