// Idiomatic hand-written TypeScript for the reducer task (the comparison side of the measurements).
export type Item = { id: number; name: string; qty: number; tags: string[] }
export type Meta = { owner: string; labels: string[] }
export type State = { items: Item[]; total: number; version: number; meta: Meta }
export type Action = { kind: "Add"; id: number; amount: number } | { kind: "Rename"; id: number; name: string } | { kind: "Clear" }

/** In place. */
export function apply(state: State, action: Action): void {
  switch (action.kind) {
    case "Add":
      state.items[action.id]!.qty += action.amount
      state.total += action.amount
      break
    case "Rename":
      state.items[action.id]!.name = action.name
      break
    case "Clear":
      for (const it of state.items) it.qty = 0
      state.total = 0
      break
  }
  state.version++
}

/** The immutable style as most TypeScript is written: spread and `map`, unchanged parts are shared. */
export function reduce(state: State, action: Action): State {
  switch (action.kind) {
    case "Add":
      return {
        ...state,
        items: state.items.map((it) => (it.id === action.id ? { ...it, qty: it.qty + action.amount } : it)),
        total: state.total + action.amount,
        version: state.version + 1,
      }
    case "Rename":
      return { ...state, items: state.items.map((it) => (it.id === action.id ? { ...it, name: action.name } : it)), version: state.version + 1 }
    case "Clear":
      return { ...state, items: state.items.map((it) => ({ ...it, qty: 0 })), total: 0, version: state.version + 1 }
  }
}

/** The immutable style of a developer who knows the index: `slice` and one new record. */
export function reduceSlice(state: State, action: Action): State {
  switch (action.kind) {
    case "Add": {
      const items = state.items.slice()
      const it = items[action.id]!
      items[action.id] = { ...it, qty: it.qty + action.amount }
      return { ...state, items, total: state.total + action.amount, version: state.version + 1 }
    }
    case "Rename": {
      const items = state.items.slice()
      items[action.id] = { ...items[action.id]!, name: action.name }
      return { ...state, items, version: state.version + 1 }
    }
    case "Clear":
      return { ...state, items: state.items.map((it) => ({ ...it, qty: 0 })), total: 0, version: state.version + 1 }
  }
}

export function recount(state: State): void {
  let total = 0
  for (const it of state.items) total += it.qty
  state.total = total
}
