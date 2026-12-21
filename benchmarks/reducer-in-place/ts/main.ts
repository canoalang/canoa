const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 10_000_000) {
  throw new Error("size must be an integer from 0 to 10000000");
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
  for (let i = 0; i < 10000; i++) {
    const qty = i % 7;
    items.push({ id: i, name: `item ${i}`, qty, tags: ["new", "stock"] });
    total += qty;
  }
  return { items, total, version: 0, meta: { owner: "bench", labels: ["a", "b"] } };
}

function action(i: number): Action {
  const id = (i * 7919) % 10000;
  if (i % 2000 === 1999) return { kind: "clear" };
  if (i % 10 === 9) return { kind: "rename", id, name: `renamed ${i}` };
  return { kind: "add", id, amount: (i % 13) + 1 };
}

function apply(state: State, action: Action): void {
  switch (action.kind) {
    case "add":
      state.items[action.id].qty += action.amount;
      state.total += action.amount;
      break;
    case "rename":
      state.items[action.id].name = action.name;
      break;
    case "clear":
      for (const it of state.items) it.qty = 0;
      state.total = 0;
      break;
  }
  state.version += 1;
}

function checksum(state: State): number {
  let sum = 0;
  for (const it of state.items) {
    sum = (sum * 31 + it.qty + it.id) % 1000000007;
    if (it.name.startsWith("renamed")) sum += 1;
  }
  return sum + state.total + state.version;
}

const state = initial();
for (let i = 0; i < n; i++) apply(state, action(i));
console.log(checksum(state));
