// Hand-written as the TypeScript emitter would print 07-state-machine.canoa (draft 1, TGT2).
// Reading used here: a binding of a `match` pattern is a view of the matched value. A view is
// never the source of a move, so a store from it is a COPY.
import { print, strLen } from "./cn_rt.ts"
import { probe } from "./probe.ts"

export type Draft = { title: string; lines: string[] }
export type Doc =
  | { readonly kind: "Empty" }
  | { readonly kind: "Editing"; readonly draft: Draft; readonly dirty: boolean }
  | { readonly kind: "Saved"; readonly draft: Draft; readonly revision: number }
  | { readonly kind: "Failed"; readonly reason: string }
export type Event =
  | { readonly kind: "Open"; readonly title: string }
  | { readonly kind: "Type"; readonly line: string }
  | { readonly kind: "Save" }
  | { readonly kind: "Fail"; readonly reason: string }
export type ParseError = { readonly kind: "Empty" } | { readonly kind: "Unknown"; readonly word: string }
export type Result<T, E> = { readonly kind: "Ok"; readonly value: T } | { readonly kind: "Err"; readonly error: E }

function Draft_copy(v: Draft): Draft {
  return { title: v.title, lines: v.lines.slice() }
}
// VAL3: an enum value is shared, never copied. There is no `Doc_copy`.

function parse(line: string): Result<Event, ParseError> {
  const text = line.trim()
  if (text.length === 0) {
    return { kind: "Err", error: { kind: "Empty" } }
  }
  if (text.startsWith("open ")) {
    return { kind: "Ok", value: { kind: "Open", title: text.slice(5) } }
  }
  if (text.startsWith("type ")) {
    return { kind: "Ok", value: { kind: "Type", line: text.slice(5) } }
  }
  if (text === "save") {
    return { kind: "Ok", value: { kind: "Save" } }
  }
  if (text.startsWith("fail ")) {
    return { kind: "Ok", value: { kind: "Fail", reason: text.slice(5) } }
  }
  return { kind: "Err", error: { kind: "Unknown", word: text } }
}

// doc: owned (the body returns it). event: read-only.
function step(doc: Doc, event: Event): Doc {
  switch (doc.kind) {
    case "Empty": {
      switch (event.kind) {
        case "Open":
          return { kind: "Editing", draft: { title: event.title, lines: [] }, dirty: false }
        default:
          return doc // a local at its last use -> MOVE
      }
    }
    case "Editing": {
      const draft = doc.draft
      const dirty = doc.dirty
      switch (event.kind) {
        case "Type": {
          // binding to a `let`: `draft` is a view of the payload of `doc` -> COPY
          let next = Draft_copy(draft)
          next.lines.push(event.line)
          probe("step: next changed", { next }, { doc: [doc, null] })
          return { kind: "Editing", draft: next, dirty: true }
        }
        case "Save":
          // first branch stores a view -> COPY; second: `doc` at its last use -> MOVE
          return dirty ? { kind: "Saved", draft: Draft_copy(draft), revision: 1 } : doc
        case "Fail":
          return { kind: "Failed", reason: event.reason }
        case "Open":
          return doc
      }
    }
    case "Saved": {
      const draft = doc.draft
      const revision = doc.revision
      switch (event.kind) {
        case "Type": {
          let next = Draft_copy(draft) // COPY (a view of the payload)
          next.lines.push(event.line)
          return { kind: "Editing", draft: next, dirty: true }
        }
        case "Save":
          return { kind: "Saved", draft: Draft_copy(draft), revision: revision + 1 } // COPY (a view)
        default:
          return doc
      }
    }
    case "Failed":
      return doc
  }
}

function run(script: string[]): Result<Doc, ParseError> {
  let doc: Doc = { kind: "Empty" }
  for (const line of script) {
    const $r = parse(line) // `try`
    if ($r.kind === "Err") return { kind: "Err", error: $r.error }
    const event = $r.value
    doc = step(doc, event) // owned parameter: MOVE
  }
  return { kind: "Ok", value: doc }
}

function title(doc: Doc): string | undefined {
  switch (doc.kind) {
    case "Editing":
      return doc.draft.title
    case "Saved":
      return doc.draft.title
    default:
      return undefined
  }
}

function describe(doc: Doc): string {
  const t = title(doc)
  if (t === undefined) {
    return "no title"
  }
  return `"${t}" (${strLen(t)})`
}

function show(doc: Doc): string {
  switch (doc.kind) {
    case "Empty":
      return "empty"
    case "Editing":
      return `editing ${doc.draft.title}: ${doc.draft.lines.join("|")}${doc.dirty ? " *" : ""}`
    case "Saved":
      return `saved ${doc.draft.title} r${doc.revision}: ${doc.draft.lines.join("|")}`
    case "Failed":
      return `failed: ${doc.reason}`
  }
}

export function main(): void {
  const ok = run(["open notes", "type hello", "type world", "save", "save", "type again"])
  switch (ok.kind) {
    case "Ok": {
      const doc = ok.value
      print(describe(doc))
      print(show(doc))
      break
    }
    case "Err": {
      print("error")
      break
    }
  }

  const bad = run(["open x", "dance", "save"])
  switch (bad.kind) {
    case "Ok": {
      print("unexpected")
      break
    }
    case "Err": {
      const e = bad.error
      switch (e.kind) {
        case "Empty": {
          print("empty line")
          break
        }
        case "Unknown": {
          print(`unknown: ${e.word}`)
          break
        }
      }
      break
    }
  }
  const blank = run(["open x", "   "])
  print(blank.kind === "Err" ? "blank line rejected" : "unexpected")

  let doc: Doc = { kind: "Editing", draft: { title: "a", lines: ["1"] }, dirty: false }
  // binding to a `const`: `doc` is assigned while `before` lives -> COPY. An enum value is
  // shared, never copied (VAL3): the copy is the same object.
  const before = doc
  doc = step(doc, { kind: "Type", line: "2" }) // `doc`: MOVE
  probe("after the first step", { before, doc })
  doc = step(doc, { kind: "Save" })
  probe("after the second step", { before, doc })
  print(show(before))
  print(show(doc))

  let current: Draft | undefined = undefined as Draft | undefined
  print(current === undefined ? "no draft" : current.title)
  current = { title: "b", lines: [] }
  if (current !== undefined) {
    current.lines.push("x")
    // binding to a `const`: `current` is changed while `kept` lives -> COPY
    const kept = Draft_copy(current)
    current.lines.push("y")
    probe("kept and current", { kept, current, before, doc })
    print(`${kept.lines.length} ${current.lines.length}`)
  }
  print(describe({ kind: "Failed", reason: "disk" }))
  print(describe(doc))
}

if (import.meta.main) main()
