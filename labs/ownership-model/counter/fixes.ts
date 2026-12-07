// Every counter-example with its fix, as the refined rules print it (README, section 4).
// The alias test runs this file: no alias problem, and every line ends with "ok".
import { idx, print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"

type P = { n: number; tags: string[] }
type Todo = { title: string; done: boolean }
type User = { name: string }
type Draft = { title: string; lines: string[] }
type Doc = { readonly kind: "Empty" } | { readonly kind: "Editing"; readonly draft: Draft }
type State = { items: number[] }
type Result<T, E> = { readonly kind: "Ok"; readonly value: T } | { readonly kind: "Err"; readonly error: E }
type Session = { user: string }

const P_copy = (v: P): P => ({ n: v.n, tags: v.tags.slice() })
const Todo_copy = (v: Todo): Todo => ({ title: v.title, done: v.done })
const User_copy = (v: User): User => ({ name: v.name })
const Draft_copy = (v: Draft): Draft => ({ title: v.title, lines: v.lines.slice() })
// R8: an enum with changeable parts is copied like a record
const Doc_copy = (v: Doc): Doc => (v.kind === "Editing" ? { kind: "Editing", draft: Draft_copy(v.draft) } : v)
const State_copy = (v: State): State => ({ items: v.items.slice() })
const ResultState_copy = (v: Result<State, string>): Result<State, string> => (v.kind === "Ok" ? { kind: "Ok", value: State_copy(v.value) } : v)
const Session_copy = (v: Session): Session => ({ user: v.user })

// C01: a view keeps its source alive, so `let c = a` is not the last use of `a` -> COPY
function c01(): string {
  const a: P = { n: 1, tags: ["x"] }
  const b = a
  let c = P_copy(a)
  c.n = 99
  c.tags.push("y")
  probe("c01", { a, c }, { b: [b, "a"] })
  return `${b.n} ${b.tags.length}`
}
// C02: a view is never the source of a move -> COPY
function collect(todos: Todo[]): Todo[] {
  let out: Todo[] = []
  for (const t of todos) out.push(Todo_copy(t))
  return out
}
function c02(): string {
  let todos: Todo[] = [{ title: "a", done: false }]
  let picked = collect(todos)
  idx(picked, 0).done = true
  probe("c02", { todos, picked })
  return `${idx(todos, 0).done}`
}
// C03 and C12: last use by liveness; a use inside a loop or a lambda body is not a last use -> COPY
function c03(): string {
  let a: P = { n: 1, tags: [] }
  let out: P[] = []
  for (let i = 0; i < 3; i++) out.push(P_copy(a))
  ;[1, 2, 3].forEach((_x) => {
    out.push(P_copy(a))
  })
  idx(out, 0).n = 5
  probe("c03", { a, out })
  return `${idx(out, 1).n} ${idx(out, 4).n}`
}
// C04: a read-only argument whose variable a lambda argument of the same call changes -> COPY of the argument
function sumAfter(xs: number[], later: () => void): number {
  later()
  let s = 0
  for (const x of xs) s = s + x
  return s
}
function c04(): string {
  let list = [1, 2, 3]
  const r = sumAfter(list.slice(), () => {
    list.push(100)
  })
  return `${r} ${list.length}`
}
// C06: a capture by an escaping lambda is a store: the parameter is owned, the caller copies
function greeter(user: User): () => string {
  return () => `hi ${user.name}`
}
function c06(): string {
  let u: User = { name: "Ana" }
  const greet = greeter(User_copy(u))
  u.name = "Bia"
  return `${greet()} / ${u.name}`
}
// C07: a named function with an owned parameter, used as a value, gets an adapter that copies
let saved: Todo[] = []
function keep(t: Todo): void {
  saved.push(t)
}
function each(xs: Todo[], f: (t: Todo) => void): void {
  for (const x of xs) f(x)
}
function c07(): string {
  saved = []
  let todos: Todo[] = [{ title: "a", done: false }]
  each(todos, (t) => keep(Todo_copy(t)))
  idx(todos, 0).done = true
  probe("c07", { todos, saved })
  return `${idx(saved, 0).done}`
}
// C08: the payload of an owner moves; an enum with changeable parts is copied, not shared
function addLine(doc: Doc, line: string): Doc {
  switch (doc.kind) {
    case "Editing": {
      let next = doc.draft // MOVE
      next.lines.push(line)
      return { kind: "Editing", draft: next }
    }
    case "Empty":
      return doc
  }
}
function c08(): string {
  let doc: Doc = { kind: "Editing", draft: { title: "a", lines: ["1"] } }
  const before = Doc_copy(doc) // COPY: `doc` is assigned while `before` lives
  doc = addLine(doc, "2")
  probe("c08", { before, doc })
  return before.kind === "Editing" ? before.draft.lines.join("|") : ""
}
// C09: `merge(&a, a)`: a read-only argument that overlaps an `&` argument of the same call -> COPY
function merge(into: number[], from: number[]): void {
  for (const x of from) into.push(x)
}
function c09(): string {
  let a = [1, 2]
  merge(a, a.slice())
  return a.join(",")
}
// C09c: a top-level `let` passed with `&` to a function that also uses it by name: copy in, copy out.
// The callee works on its own value; the write by name is replaced at the return (and the compiler warns).
type Tally = { n: number }
let tally: Tally = { n: 0 }
function bumpTwice(t: Tally): void {
  t.n = t.n + 1
  tally.n = tally.n + 10
}
function c09c(): string {
  tally = { n: 0 }
  const t = { n: tally.n } // copy in
  bumpTwice(t)
  tally = t // copy out
  return `${tally.n}`
}
// C10: a copy of a `T` goes through the copy function that the caller passes
function pair<T>(x: T, T_copy: (v: T) => T): T[] {
  return [T_copy(x), x]
}
function c10(): string {
  let ps: P[] = pair({ n: 1, tags: [] }, P_copy)
  idx(ps, 0).n = 5
  probe("c10", { ps })
  return `${idx(ps, 1).n}`
}
// C19: an index step overlaps every change of the array -> COPY
function c19(): string {
  let todos: Todo[] = [{ title: "a", done: false }]
  const i = todos.length - 1
  const first = Todo_copy(idx(todos, 0))
  idx(todos, i).done = true
  probe("c19", { todos, first })
  return `${first.done}`
}
// C20: a view of a captured `let` does not live across a call -> COPY
function c20(): string {
  let user = { visits: 0 }
  const visit = (): void => {
    user.visits = user.visits + 1
  }
  const snapshot = { visits: user.visits }
  visit()
  probe("c20", { user, snapshot })
  return `${snapshot.visits}`
}
// C21: `return cached` is a real copy of the enum (R8); the payload of the temporary then moves
let cached: Result<State, string> = { kind: "Ok", value: { items: [1] } }
function load(): Result<State, string> {
  return ResultState_copy(cached)
}
function bump(): Result<number, string> {
  const $r = load()
  if ($r.kind === "Err") return { kind: "Err", error: $r.error }
  let s = $r.value // MOVE
  s.items.push(2)
  probe("c21", { s, cached })
  return { kind: "Ok", value: s.items.length }
}
function c21(): string {
  cached = { kind: "Ok", value: { items: [1] } }
  const a = bump()
  const b = bump()
  return `${a.kind === "Ok" ? a.value : -1} ${b.kind === "Ok" ? b.value : -1}`
}
// C16: a view of top-level state does not live across an `await` -> COPY
let sessions = new Map<string, Session>()
async function handle(id: string): Promise<string> {
  const s = Session_copy(sessions.get(id) as Session)
  await new Promise<void>((resolve) => setTimeout(resolve, 0))
  return s.user
}
async function rename(id: string): Promise<void> {
  ;(sessions.get(id) as Session).user = "changed"
}
async function c16(): Promise<string> {
  sessions = new Map([["1", { user: "ana" }]])
  const task = handle("1")
  await rename("1")
  return await task
}

export async function main(): Promise<void> {
  const cases: [string, string, string][] = [
    ["C01", c01(), "1 1"],
    ["C02", c02(), "false"],
    ["C03+C12", c03(), "1 1"],
    ["C04", c04(), "6 4"],
    ["C06", c06(), "hi Ana / Bia"],
    ["C07", c07(), "false"],
    ["C08", c08(), "1"],
    ["C09", c09(), "1,2,1,2"],
    ["C09c", c09c(), "1"],
    ["C10", c10(), "1"],
    ["C19", c19(), "false"],
    ["C20", c20(), "0"],
    ["C21", c21(), "2 2"],
    ["C16", await c16(), "ana"],
  ]
  for (const [name, got, want] of cases) print(`${name} ${got === want ? "ok" : `WRONG: got ${got}, expected ${want}`}`)
}

if (import.meta.main) await main()
