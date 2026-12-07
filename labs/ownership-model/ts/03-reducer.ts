// Hand-written as the TypeScript emitter would print 03-reducer.canoa (draft 1 read by the letter).
// Reading used here ("A"): a parameter is owned only when the body stores or returns the whole
// parameter. A spread `{ ...state }` stores parts of it, so `state` stays read-only.
import { idx, print } from "./cn_rt.ts"
import { probe } from "./probe.ts"

export type Item = { id: number; name: string; qty: number; tags: string[] }
export type Meta = { owner: string; labels: string[] }
export type State = { items: Item[]; total: number; version: number; meta: Meta }
export type Action =
  | { readonly kind: "Add"; readonly id: number; readonly amount: number }
  | { readonly kind: "Rename"; readonly id: number; readonly name: string }
  | { readonly kind: "Clear" }

// Generated copy and equality functions (VAL3, VAL10).
export function Item_copy(v: Item): Item {
  return { id: v.id, name: v.name, qty: v.qty, tags: v.tags.slice() }
}
export function Meta_copy(v: Meta): Meta {
  return { owner: v.owner, labels: v.labels.slice() }
}
function Item_array_copy(xs: Item[]): Item[] {
  const n = xs.length
  const out = new Array<Item>(n)
  for (let i = 0; i < n; i++) out[i] = Item_copy(xs[i] as Item)
  return out
}
export function State_copy(v: State): State {
  return { items: Item_array_copy(v.items), total: v.total, version: v.version, meta: Meta_copy(v.meta) }
}
function string_array_eq(a: string[], b: string[]): boolean {
  if (a.length !== b.length) return false
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false
  return true
}
function Item_eq(a: Item, b: Item): boolean {
  return a.id === b.id && a.name === b.name && a.qty === b.qty && string_array_eq(a.tags, b.tags)
}
export function State_eq(a: State, b: State): boolean {
  if (a.items.length !== b.items.length) return false
  for (let i = 0; i < a.items.length; i++) if (!Item_eq(a.items[i] as Item, b.items[i] as Item)) return false
  return a.total === b.total && a.version === b.version && a.meta.owner === b.meta.owner && string_array_eq(a.meta.labels, b.meta.labels)
}
function State_array_eq(a: State[], b: State[]): boolean {
  if (a.length !== b.length) return false
  for (let i = 0; i < a.length; i++) if (!State_eq(a[i] as State, b[i] as State)) return false
  return true
}

export function initial(n: number): State {
  let items: Item[] = []
  let total = 0
  for (let i = 0; i < n; i++) {
    const qty = i % 7
    items.push({ id: i, name: `item ${i}`, qty: qty, tags: ["new", "stock"] }) // literal -> MOVE
    total = total + qty
  }
  // return: a literal -> MOVE. Field `items`: a local at its last use -> MOVE
  return { items: items, total: total, version: 0, meta: { owner: "lab", labels: ["a", "b"] } }
}

export function script(n: number, count: number): Action[] {
  let out: Action[] = []
  for (let i = 0; i < count; i++) {
    const id = (i * 7919) % n
    if (i % 10 === 9) {
      out.push({ kind: "Rename", id: id, name: `renamed ${i}` })
    } else if (i === 25) {
      out.push({ kind: "Clear" })
    } else {
      out.push({ kind: "Add", id: id, amount: i + 1 })
    }
  }
  return out
}

// Style 1. &state: a record is passed itself (VAL6). action: read-only.
export function apply(state: State, action: Action): void {
  switch (action.kind) {
    case "Add": {
      const id = action.id
      const amount = action.amount
      idx(state.items, id).qty = idx(state.items, id).qty + amount
      state.total = state.total + amount
      break
    }
    case "Rename": {
      idx(state.items, action.id).name = action.name // a string is shared: no copy exists
      break
    }
    case "Clear": {
      for (const it of state.items) {
        it.qty = 0
      }
      state.total = 0
      break
    }
  }
  state.version = state.version + 1
}

// Style 2. state: read-only (reading A). The result is owned by the caller.
export function reduce(state: State, action: Action): State {
  switch (action.kind) {
    case "Add": {
      const id = action.id
      const amount = action.amount
      return {
        // map: the lambda parameter is read-only (function-value convention, VAL5).
        // `{ ...it, qty }`: `tags` is a part of a read-only parameter -> COPY
        // `: it`: return of a read-only parameter -> COPY
        items: state.items.map((it) => (it.id === id ? { id: it.id, name: it.name, qty: it.qty + amount, tags: it.tags.slice() } : Item_copy(it))),
        total: state.total + amount,
        version: state.version + 1,
        meta: Meta_copy(state.meta), // `...state`: a part of a read-only parameter -> COPY
      }
    }
    case "Rename": {
      const id = action.id
      const name = action.name
      return {
        items: state.items.map((it) => (it.id === id ? { id: it.id, name: name, qty: it.qty, tags: it.tags.slice() } : Item_copy(it))),
        total: state.total,
        version: state.version + 1,
        meta: Meta_copy(state.meta), // COPY
      }
    }
    case "Clear": {
      return {
        items: state.items.map((it) => ({ id: it.id, name: it.name, qty: 0, tags: it.tags.slice() })),
        total: 0,
        version: state.version + 1,
        meta: Meta_copy(state.meta), // COPY
      }
    }
  }
}

export function recount(state: State): void {
  state.total = 0
  // VAL4: "a loop over a place whose root the body changes works on a copy taken before".
  // The place is `state.items`, its root is `state`, the body changes `state.total` -> COPY of the array.
  const items_copy = Item_array_copy(state.items)
  for (const it of items_copy) {
    state.total = state.total + it.qty
  }
}

export function checksum(state: State): number {
  let sum = 0
  for (const it of state.items) {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if (it.name.startsWith("renamed")) {
      sum = sum + 1
    }
  }
  return sum + state.total + state.version
}

export function main(): void {
  const n = 10000
  const actions = script(n, 40)

  let a = initial(n)
  for (const action of actions) {
    apply(a, action)
  }
  print(`in place:  total ${a.total} version ${a.version} checksum ${checksum(a)}`)

  let b = initial(n)
  for (const action of actions) {
    b = reduce(b, action) // read-only arguments: no copy here; the copy is inside `reduce`
  }
  probe("after the immutable loop", { a, b })
  print(`immutable: total ${b.total} version ${b.version} checksum ${checksum(b)}`)
  print(`same result: ${State_eq(a, b)}`)

  let history: State[] = []
  let c = initial(n)
  for (const action of actions) {
    history.push(State_copy(c)) // owned parameter of push: `c` is read below -> COPY
    c = reduce(c, action)
    if (history.length === 3) probe("history, step 3", { history, c })
  }
  let versions = 0
  let totals = 0
  for (const old of history) {
    versions = versions + old.version
    totals = totals + old.total
  }
  print(`history: ${history.length} states, versions ${versions}, totals ${totals}, first ${idx(history, 0).total}, last ${idx(history, 39).total}`)
  print(`current: total ${c.total} version ${c.version} same ${State_eq(c, a)}`)

  let log: State[] = []
  let d = initial(n)
  for (const action of actions) {
    log.push(State_copy(d)) // owned parameter of push: `d` is changed below -> COPY
    apply(d, action)
    if (log.length === 3) probe("log, step 3", { log, d, c })
  }
  print(`log: ${log.length} states, same history ${State_array_eq(log, history)}`)

  recount(a)
  print(`recount: ${a.total}`)
}

if (import.meta.main) main()
