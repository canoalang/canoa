// 03-reducer.canoa under the REFINED rules (labs/ownership-model/README.md, section 2).
// Only the functions whose code changes are here; the rest comes from ts/03-reducer.ts.
import { idx, print } from "../../ts/cn_rt.ts"
import { probe } from "../../ts/probe.ts"
import { type Action, apply, checksum, initial, script, type State, State_copy, State_eq } from "../../ts/03-reducer.ts"

export { apply, checksum, initial, script, State_copy }
export type { Action, State }

// state: owned (the body spreads it). action: read-only.
export function reduce(state: State, action: Action): State {
  switch (action.kind) {
    case "Add": {
      const id = action.id
      const amount = action.amount
      return {
        // `state.items`: a field of an owner at its last use -> MOVE into the consuming `map`.
        // `{ ...it, qty }`: `it` is owned and at its last use -> `tags` MOVES. `: it` -> MOVE.
        items: state.items.map((it) => (it.id === id ? { id: it.id, name: it.name, qty: it.qty + amount, tags: it.tags } : it)),
        total: state.total + amount,
        version: state.version + 1,
        meta: state.meta, // `...state`: MOVE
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

export function recount(state: State): void {
  state.total = 0
  // The loop reads `state.items`; the body writes `state.total`. The places do not overlap -> no copy.
  for (const it of state.items) {
    state.total = state.total + it.qty
  }
}

function State_array_eq(a: State[], b: State[]): boolean {
  if (a.length !== b.length) return false
  for (let i = 0; i < a.length; i++) if (!State_eq(a[i] as State, b[i] as State)) return false
  return true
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
    b = reduce(b, action) // owned parameter: the value of `b` is dead after the call -> MOVE
  }
  probe("after the immutable loop", { a, b })
  print(`immutable: total ${b.total} version ${b.version} checksum ${checksum(b)}`)
  print(`same result: ${State_eq(a, b)}`)

  let history: State[] = []
  let c = initial(n)
  for (const action of actions) {
    history.push(State_copy(c)) // `c` is used below -> COPY (the one deep copy of each step)
    c = reduce(c, action) // MOVE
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
    log.push(State_copy(d)) // COPY
    apply(d, action)
  }
  print(`log: ${log.length} states, same history ${State_array_eq(log, history)}`)

  recount(a)
  print(`recount: ${a.total}`)
}

if (import.meta.main) main()
