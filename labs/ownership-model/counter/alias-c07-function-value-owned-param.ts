// C07. VAL5: "function values use the read-only convention". `keep` has an owned parameter.
// Draft 1 has no rule for a named function used as a value, so no adapter is printed.
// Canoa: let saved: Todo[] = []; fn keep(t: Todo) { saved.push(t) }
//        fn each(xs: Todo[], f: (t: Todo) => void) { for (const x of xs) { f(x) } }
//        let todos = [{ done: false }]; each(todos, keep); todos[0].done = true; print(saved[0].done)
// Expected "false". This code prints "true".
import { idx, print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type Todo = { done: boolean }
let saved: Todo[] = []
function keep(t: Todo): void {
  saved.push(t) // owned parameter: MOVE
}
function each(xs: Todo[], f: (t: Todo) => void): void {
  for (const x of xs) {
    f(x) // read-only convention: no copy
  }
}
export function main(): void {
  saved = []
  let todos: Todo[] = [{ done: false }]
  each(todos, keep)
  idx(todos, 0).done = true
  probe("after todos changed", { todos, saved })
  print(`C07 expected "false", got "${idx(saved, 0).done}"`)
}
if (import.meta.main) main()
