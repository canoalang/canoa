const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 1_000_000) {
  throw new Error("size must be an integer from 0 to 1000000");
}
type Item = { id: number; qty: number };
type State = { items: Item[]; total: number };

function recount(state: State): void {
  state.total = 0;
  for (const it of state.items) state.total += it.qty;
}

const items: Item[] = [];
for (let i = 0; i < 10000; i++) items.push({ id: i, qty: i % 7 });
const state: State = { items, total: 0 };
let digest = 0;
for (let round = 0; round < n; round++) {
  state.items[(round * 7919) % 10000].qty += (round % 5) + 1;
  recount(state);
  digest = (digest * 31 + state.total) % 1000000007;
}
console.log(`${digest} ${state.total}`);
