const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 10_000) {
  throw new Error("size must be an integer from 0 to 10000");
}
type Item = { id: number; name: string; qty: number; tags: string[] };
type State = { items: Item[]; total: number; version: number; meta: { owner: string; labels: string[] } };
type Action =
  | { kind: "add"; id: number; amount: number }
  | { kind: "rename"; id: number; name: string }
  | { kind: "clear" };

function initial(): State {
  const items: Item[] = [];
  let total = 0;
  for (let i = 0; i < 500; i++) {
    const qty = i % 7;
    items.push({ id: i, name: `item ${i}`, qty, tags: ["new", "stock"] });
    total += qty;
  }
  return { items, total, version: 0, meta: { owner: "bench", labels: ["a", "b"] } };
}

function action(i: number): Action {
  const id = (i * 7919) % 500;
  if (i % 200 === 199) return { kind: "clear" };
  if (i % 10 === 9) return { kind: "rename", id, name: `renamed ${i}` };
  return { kind: "add", id, amount: (i % 13) + 1 };
}

function reduce(state: State, action: Action): State {
  switch (action.kind) {
    case "add":
      return {
        ...state,
        items: state.items.map((it) => (it.id === action.id ? { ...it, qty: it.qty + action.amount } : it)),
        total: state.total + action.amount,
        version: state.version + 1,
      };
    case "rename":
      return {
        ...state,
        items: state.items.map((it) => (it.id === action.id ? { ...it, name: action.name } : it)),
        version: state.version + 1,
      };
    case "clear":
      return {
        ...state,
        items: state.items.map((it) => ({ ...it, qty: 0 })),
        total: 0,
        version: state.version + 1,
      };
  }
}

function checksum(state: State): number {
  let sum = 0;
  for (const it of state.items) {
    sum = (sum * 31 + it.qty + it.id) % 1000000007;
    if (it.name.startsWith("renamed")) sum += 1;
  }
  return sum + state.total + state.version;
}

let state = initial();
const history: State[] = [];
for (let i = 0; i < n; i++) {
  history.push(state);
  state = reduce(state, action(i));
}
let versions = 0;
let totals = 0;
for (const old of history) {
  versions += old.version;
  totals += old.total;
}
console.log(`${checksum(state)} ${history.length} ${versions} ${totals}`);
