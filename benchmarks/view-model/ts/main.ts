const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 10_000_000) {
  throw new Error("size must be an integer from 0 to 10000000");
}
type Item = { id: number; name: string; qty: number; tags: string[] };
type State = { items: Item[]; owner: string; labels: string[] };
type View = { owner: string; labels: string[]; count: number; first: Item };

function viewOf(state: State, i: number): View {
  return { owner: state.owner, labels: state.labels, count: state.items.length, first: state.items[i % state.items.length] };
}

const items: Item[] = [];
for (let i = 0; i < 10; i++) items.push({ id: i, name: `item ${i}`, qty: i % 7, tags: ["new", "stock"] });
const labels: string[] = [];
for (let j = 0; j < 10; j++) labels.push(`label ${j}`);
const state: State = { items, owner: "bench", labels };
let digest = 0;
for (let i = 0; i < n; i++) {
  const view = viewOf(state, i);
  digest = (digest * 31 + view.labels.length + view.count + view.first.qty + view.first.id + view.owner.length) % 1000000007;
}
console.log(digest);
