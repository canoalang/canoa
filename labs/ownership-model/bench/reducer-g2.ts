// What the TypeScript emitter would print for 03-reducer.canoa if `Item` and `Meta` were
// IMMUTABLE record types: shared, never copied, replaced as a whole. This is the rule that
// draft 1 already has for enums and tuples (VAL3, TYP3), applied to a record (proposal R10).
// Reading A for parameters (state: read-only). The array `items` is still a changeable array.
import { idx } from "../ts/cn_rt.ts"
import type { Action, State } from "../ts/03-reducer.ts"

// The copy of a State: a new array, the same (immutable) items.
export function State_copy(v: State): State {
  return { items: v.items.slice(), total: v.total, version: v.version, meta: v.meta }
}

// Style 1: change in place. An element is replaced as a whole.
export function apply(state: State, action: Action): void {
  switch (action.kind) {
    case "Add": {
      const it = idx(state.items, action.id)
      state.items[action.id] = { id: it.id, name: it.name, qty: it.qty + action.amount, tags: it.tags }
      state.total = state.total + action.amount
      break
    }
    case "Rename": {
      const it = idx(state.items, action.id)
      state.items[action.id] = { id: it.id, name: action.name, qty: it.qty, tags: it.tags }
      break
    }
    case "Clear": {
      const items = state.items
      for (let i = 0; i < items.length; i++) {
        const it = items[i]!
        items[i] = { id: it.id, name: it.name, qty: 0, tags: it.tags }
      }
      state.total = 0
      break
    }
  }
  state.version = state.version + 1
}

// Style 2: the immutable style. `: it` and `...state` share (the types are immutable).
export function reduce(state: State, action: Action): State {
  switch (action.kind) {
    case "Add": {
      const id = action.id
      const amount = action.amount
      return {
        items: state.items.map((it) => (it.id === id ? { id: it.id, name: it.name, qty: it.qty + amount, tags: it.tags } : it)),
        total: state.total + amount,
        version: state.version + 1,
        meta: state.meta,
      }
    }
    case "Rename": {
      const id = action.id
      const name = action.name
      return {
        items: state.items.map((it) => (it.id === id ? { id: it.id, name: name, qty: it.qty, tags: it.tags } : it)),
        total: state.total,
        version: state.version + 1,
        meta: state.meta,
      }
    }
    case "Clear": {
      return {
        items: state.items.map((it) => ({ id: it.id, name: it.name, qty: 0, tags: it.tags })),
        total: 0,
        version: state.version + 1,
        meta: state.meta,
      }
    }
  }
}
