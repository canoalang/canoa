// C19. `const first = todos[0]; todos[i].done = true; print(first.done)` with i == 0 at run time.
// VAL4: "the source is not changed while that const lives". If "the source" is the element
// `todos[0]`, the statement `todos[i].done = true` names another place: alias.
// Expected "false". This code prints "true". (With `todos.push(x)` TypeScript prints the right
// value and Rust rejects the alias: counter/rust/c19_alias_while_array_grows.rs.)
import { idx, print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type Todo = { title: string; done: boolean }
export function main(): void {
  let todos: Todo[] = [{ title: "a", done: false }]
  const i = todos.length - 1
  const first = idx(todos, 0) // ALIAS (reading: the element `todos[0]` is not changed)
  probe("first taken", { todos }, { first: [first, "todos"] })
  idx(todos, i).done = true
  probe("after todos[i] changed", { todos }, { first: [first, "todos"] })
  print(`C19 expected "false", got "${first.done}"`)
}
if (import.meta.main) main()
