// C02. VAL4 by the letter: the loop variable `t` is "a local at its last use": `out.push(t)` moves.
// Canoa: fn collect(todos: Todo[]): Todo[] { let out = []; for (const t of todos) { out.push(t) }; return out }
// Expected "false". This code prints "true".
import { idx, print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type Todo = { title: string; done: boolean }
function collect(todos: Todo[]): Todo[] {
  let out: Todo[] = []
  for (const t of todos) {
    out.push(t) // MOVE of a view
  }
  return out
}
export function main(): void {
  let todos: Todo[] = [{ title: "a", done: false }]
  let picked = collect(todos)
  idx(picked, 0).done = true
  probe("after picked changed", { todos, picked })
  print(`C02 expected "false", got "${idx(todos, 0).done}"`)
}
if (import.meta.main) main()
