// 07-state-machine.canoa under the REFINED rules (labs/ownership-model/README.md, section 2).
//   R8: an enum with changeable parts is copied like a record (`Doc_copy`), never shared.
//   R3: the payload of an owner at its last use moves (`let next = draft`).
// Result: no copy of the draft in `step`. The one copy is `const before = doc` in `main`.
import { print, strLen } from "../../ts/cn_rt.ts"
import { probe } from "../../ts/probe.ts"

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
// R8: `Doc` has changeable parts (`draft`), so it has a copy function. A variant with only shared parts is shared.
function Doc_copy(v: Doc): Doc {
  switch (v.kind) {
    case "Editing":
      return { kind: "Editing", draft: Draft_copy(v.draft), dirty: v.dirty }
    case "Saved":
      return { kind: "Saved", draft: Draft_copy(v.draft), revision: v.revision }
    default:
      return v
  }
}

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
          // binding to a `let`: the payload of an owner (`doc`) at its last use -> MOVE
          let next = draft
          next.lines.push(event.line)
          probe("step: next changed", { next })
          return { kind: "Editing", draft: next, dirty: true }
        }
        case "Save":
          // first branch: the payload of an owner at its last use -> MOVE; second: `doc` -> MOVE
          return dirty ? { kind: "Saved", draft: draft, revision: 1 } : doc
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
          let next = draft // MOVE
          next.lines.push(event.line)
          return { kind: "Editing", draft: next, dirty: true }
        }
        case "Save":
          return { kind: "Saved", draft: draft, revision: revision + 1 } // MOVE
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
  // binding to a `const`: `doc` is assigned while `before` lives -> COPY (a real copy: R8)
  const before = Doc_copy(doc)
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
