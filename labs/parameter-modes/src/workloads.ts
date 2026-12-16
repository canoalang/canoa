export {}
declare const process: { argv: string[] }
const TRACE = true
const MOD = 1_000_000_007
const control = process.argv[5]
type Copies = { nodes: number; elements: number }
type Item = { id: number; name: string; qty: number; tags: string[] }
type Meta = { owner: string; labels: string[] }
type State = { items: Item[]; total: number; version: number; meta: Meta }
type Action = { kind: "add"; id: number; amount: number } | { kind: "rename"; id: number; name: string } | { kind: "clear" }
type Draft = { title: string; lines: string[] }
type Doc = { kind: "empty" } | { kind: "editing"; draft: Draft; dirty: boolean } | { kind: "saved"; draft: Draft; revision: number } | { kind: "failed"; reason: string }
type Event = { kind: "open"; title: string } | { kind: "type"; line: string } | { kind: "save" } | { kind: "fail"; reason: string }
type Mode = "reference" | "every" | "some" | "two" | "take"

function copyState(state: State, _copies: Copies): State {
  if (TRACE) {
    _copies.nodes += state.items.length + 2
    _copies.elements += state.items.length + state.meta.labels.length + state.items.reduce((n, it) => n + it.tags.length, 0)
  }
  return { ...state,
    items: state.items.map(it => ({ ...it, tags: TRACE && control === "--shallow-control" ? it.tags : [...it.tags] })),
    meta: { ...state.meta, labels: TRACE && control === "--meta-control" ? state.meta.labels : [...state.meta.labels] } }
}
function copyDraft(draft: Draft, _copies: Copies): Draft {
  if (TRACE) { _copies.nodes++; _copies.elements += draft.lines.length }
  return { ...draft, lines: [...draft.lines] }
}
function copyDoc(doc: Doc, _copies: Copies): Doc {
  if (TRACE) _copies.nodes++
  if (TRACE && control === "--alias-control") return doc
  return doc.kind === "editing" || doc.kind === "saved" ? { ...doc, draft: copyDraft(doc.draft, _copies) } : { ...doc }
}
function initial(): State {
  const items = Array.from({ length: 10_000 }, (_, id) => ({ id, name: `item ${id}`, qty: id % 7, tags: ["new", "stock"] }))
  return { items, total: items.reduce((n, it) => n + it.qty, 0), version: 0, meta: { owner: "lab", labels: ["a", "b"] } }
}
function action(i: number): Action {
  const id = i * 7919 % 10_000
  return i % 10 === 9 ? { kind: "rename", id, name: `renamed ${i}` } : i === 25 ? { kind: "clear" } : { kind: "add", id, amount: i + 1 }
}
// A consuming map: untouched owned items and their fields can move to the result.
function reduceOwned(state: State, action: Action): State {
  const total = action.kind === "add" ? state.total + action.amount : action.kind === "clear" ? 0 : state.total
  const items = state.items.map(it => {
    switch (action.kind) {
      case "add": return it.id === action.id ? { ...it, qty: it.qty + action.amount } : it
      case "rename": return it.id === action.id ? { ...it, name: action.name } : it
      case "clear": return { ...it, qty: 0 }
    }
  })
  return { items, total, version: state.version + 1, meta: state.meta }
}
function reduceReadonly(state: State, action: Action, copies: Copies): State {
  return reduceOwned(copyState(state, copies), action)
}
function checksum(state: State): number {
  let hash = 0
  for (const it of state.items) {
    hash = (hash * 31 + it.qty + it.id) % MOD
    if (it.name.startsWith("renamed")) hash++
  }
  return hash + state.total + state.version
}
function reducer(history: boolean, mode: Mode, copies: Copies): number {
  let state = initial()
  const old: State[] = []
  for (let i = 0; i < 40; i++) {
    // The reference uses immutable updates: keeping a snapshot needs no clone.
    if (history) old.push(mode === "reference" ? state : copyState(state, copies))
    state = reduceOwned(state, action(i))
  }
  let digest = checksum(state)
  if (history) digest += old.reduce((n, s) => n + s.version + s.total, 0) + old[0]!.total + old[39]!.total
  return digest % MOD
}
function retainedReducer(mode: Mode, copies: Copies): number {
  const before = initial()
  const action: Action = { kind: "add", id: 0, amount: 5 }
  const after = mode === "two" ? reduceReadonly(before, action, copies) : reduceOwned(copyState(before, copies), action)
  const digest = checksum(after)
  after.items[0]!.tags[0] = "changed"
  if (before.items[0]!.tags[0] !== "new") throw new Error("reducer input aliases result")
  after.meta.labels[0] = "changed"
  if (before.meta.labels[0] !== "a") throw new Error("reducer metadata aliases result")
  if (before.meta.owner !== "lab") throw new Error("metadata changed")
  return digest
}
function stepOwned(doc: Doc, event: Event): Doc {
  switch (doc.kind) {
    case "empty": return event.kind === "open" ? { kind: "editing", draft: { title: event.title, lines: [] }, dirty: false } : doc
    case "editing":
      switch (event.kind) {
        case "type": doc.draft.lines.push(event.line); return { kind: "editing", draft: doc.draft, dirty: true }
        case "save": return doc.dirty ? { kind: "saved", draft: doc.draft, revision: 1 } : doc
        case "fail": return { kind: "failed", reason: event.reason }
        case "open": return doc
      }
    case "saved":
      switch (event.kind) {
        case "type": doc.draft.lines.push(event.line); return { kind: "editing", draft: doc.draft, dirty: true }
        case "save": return { kind: "saved", draft: doc.draft, revision: doc.revision + 1 }
        default: return doc
      }
    case "failed": return doc
  }
}
function stepReadonly(doc: Doc, event: Event, copies: Copies): Doc {
  switch (doc.kind) {
    case "empty": return event.kind === "open" ? { kind: "editing", draft: { title: event.title, lines: [] }, dirty: false } : copyDoc(doc, copies)
    case "editing":
      switch (event.kind) {
        case "type": { const next = copyDraft(doc.draft, copies); next.lines.push(event.line); return { kind: "editing", draft: next, dirty: true } }
        case "save": return doc.dirty ? { kind: "saved", draft: copyDraft(doc.draft, copies), revision: 1 } : copyDoc(doc, copies)
        case "fail": return { kind: "failed", reason: event.reason }
        case "open": return copyDoc(doc, copies)
      }
    case "saved":
      switch (event.kind) {
        case "type": { const next = copyDraft(doc.draft, copies); next.lines.push(event.line); return { kind: "editing", draft: next, dirty: true } }
        case "save": return { kind: "saved", draft: copyDraft(doc.draft, copies), revision: doc.revision + 1 }
        default: return copyDoc(doc, copies)
      }
    case "failed": return copyDoc(doc, copies)
  }
}
function text(doc: Doc): string {
  switch (doc.kind) {
    case "empty": return "E"
    case "editing": return `D:${doc.draft.title}:${doc.dirty ? 1 : 0}:${doc.draft.lines.join("|")}`
    case "saved": return `S:${doc.draft.title}:${doc.revision}:${doc.draft.lines.join("|")}`
    case "failed": return `F:${doc.reason}`
  }
}
function hash(text: string): number {
  let digest = 0
  for (const ch of text) digest = (digest * 31 + ch.codePointAt(0)!) % MOD
  return digest
}
function machine(mode: Mode, copies: Copies): number {
  let doc: Doc = { kind: "editing", draft: { title: "notes", lines: Array.from({ length: 10_000 }, (_, i) => `line ${i}`) }, dirty: false }
  const event: Event = { kind: "type", line: "x" }
  for (let i = 0; i < 200; i++) doc = mode === "every" ? stepReadonly(doc, event, copies) : stepOwned(doc, event)
  return hash(text(doc))
}
function machineCases(mode: Mode, copies: Copies): number {
  const states: Doc[] = [{ kind: "empty" }, { kind: "editing", draft: { title: "a", lines: ["1"] }, dirty: false },
    { kind: "editing", draft: { title: "a", lines: ["1"] }, dirty: true },
    { kind: "saved", draft: { title: "a", lines: ["1", "2"] }, revision: 2 }, { kind: "failed", reason: "bad" }]
  const events: Event[] = [{ kind: "open", title: "next" }, { kind: "type", line: "x" }, { kind: "save" }, { kind: "fail", reason: "oops" }]
  let digest = 0
  for (const state of states) for (const event of events) {
    const before = text(state)
    const result = mode === "every" || mode === "two" ? stepReadonly(state, event, copies) : stepOwned(copyDoc(state, copies), event)
    digest = (digest * 31 + hash(text(result))) % MOD
    if ((result.kind === "editing" || result.kind === "saved") && result.draft.lines.length !== 0) result.draft.lines[0] = "changed"
    if (text(state) !== before) throw new Error("machine input aliases result")
  }
  return digest
}
const workload = process.argv[2]
const mode = process.argv[3]
const n = Number(process.argv[4])
if (!Number.isSafeInteger(n) || n < 0 || !(mode === "reference" || mode === "every" || mode === "some" || mode === "two" || mode === "take")) throw new Error("invalid mode or repetitions")
if (!(["reducer", "reducer-history", "reducer-retained", "machine", "machine-cases"] as const).some(name => name === workload)) throw new Error("invalid workload")
const copies: Copies = { nodes: 0, elements: 0 }
let digest = 0
for (let i = 0; i < n; i++) {
  let value: number
  switch (workload) {
    case "reducer": value = reducer(false, mode, copies); break
    case "reducer-history": value = reducer(true, mode, copies); break
    case "reducer-retained": value = retainedReducer(mode, copies); break
    case "machine": value = machine(mode, copies); break
    case "machine-cases": value = machineCases(mode, copies); break
    default: throw new Error("invalid workload")
  }
  digest = (digest * 31 + value) % MOD
}
console.log(TRACE ? `${digest} ${copies.nodes} ${copies.elements}` : String(digest))
