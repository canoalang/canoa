// Hand-written as the TypeScript emitter would print 02-todo-list.canoa (draft 1: VAL3..VAL8, TGT2).
import { idx, print } from "./cn_rt.ts"
import { probe } from "./probe.ts"

export type Todo = { id: number; title: string; done: boolean }

function Todo_copy(v: Todo): Todo {
  return { id: v.id, title: v.title, done: v.done }
}

// self: read-only
export function Todo_label(self: Todo): string {
  const mark = self.done ? "[x]" : "[ ]" // strings are shared: no copy exists
  return `${mark} ${self.id}. ${self.title}`
}

// &self: a record is passed itself (VAL6)
export function Todo_toggle(self: Todo): void {
  self.done = !self.done
}

// &todos: an array is passed itself. &nextId: an `int` has an immutable representation, so the
// new value is returned and the caller stores it back (VAL6). title: owned.
function add(todos: Todo[], nextId: number, title: string): number {
  todos.push({ id: nextId, title: title, done: false }) // literal -> MOVE; title -> MOVE (a string)
  nextId = nextId + 1
  return nextId
}

function complete(t: Todo): void {
  t.done = true
}

function rename(t: Todo, title: string): void {
  t.title = title
}

export function main(): void {
  let todos: Todo[] = []
  let nextId = 1
  nextId = add(todos, nextId, "write spec")
  nextId = add(todos, nextId, "build lab")
  nextId = add(todos, nextId, "measure")
  nextId = add(todos, nextId, "ship")

  complete(idx(todos, 0)) // `&` argument with an index: the element record is passed itself
  Todo_toggle(idx(todos, 1))
  rename(idx(todos, 3), "ship it")

  // for (&t of todos): the elements are records, changed in place
  for (const t of todos) {
    t.title = t.title.toUpperCase()
  }

  // binding to a `const` that is only read; `todos` is not changed while `first` lives -> ALIAS
  const first = idx(todos, 0)
  probe("first is a view of todos", { todos }, { first: [first, "todos"] })
  print(Todo_label(first))

  // filter: the result is owned by the caller (VAL5), so every kept element -> COPY
  const open = todos.filter((t) => !t.done).map(Todo_copy)
  const titles = open.map((t) => t.title) // strings are shared
  probe("after filter and map", { todos, open, titles })
  print(titles.join(", "))

  // FINDING F2-2: by the letter the temporary array owns copies of the elements, only to be counted.
  const doneCount = todos.filter((t) => t.done).map(Todo_copy).length
  print(`${doneCount} of ${todos.length} done`)

  // binding to a `let` -> COPY
  let copy = Todo_copy(idx(todos, 2))
  Todo_toggle(copy)
  probe("after copy.toggle()", { todos, open, titles, copy })
  print(Todo_label(copy))

  for (const t of todos) {
    print(Todo_label(t))
  }

  // for (&s of scores): an `int` element is read, changed and stored back
  let scores = [1, 2, 3]
  for (let i = 0; i < scores.length; i++) {
    let s = scores[i] as number
    s = s * 2
    scores[i] = s
  }
  print(`${scores.join(",")} next ${nextId}`)
}

if (import.meta.main) main()
