// A state machine (program 7) with a large payload: a draft of 10,000 lines, 200 `Type` events.
// What one event costs under each rule. Run: bun run bench/machine-bench.ts | node bench/machine-bench.ts
type Draft = { title: string; lines: string[] }
type Doc = { readonly kind: "Empty" } | { readonly kind: "Editing"; readonly draft: Draft; readonly dirty: boolean }
type DocM = { kind: "Empty" } | { kind: "Editing"; draft: Draft; dirty: boolean }
type Editor = { doc: Doc; cursor: number }
type EditorM = { doc: DocM; cursor: number }
const engine = typeof (globalThis as { Bun?: unknown }).Bun !== "undefined" ? "bun " : typeof (globalThis as { Deno?: unknown }).Deno !== "undefined" ? "deno" : "node"

function Draft_copy(v: Draft): Draft {
  return { title: v.title, lines: v.lines.slice() }
}
function Doc_copy(v: Doc): Doc {
  return v.kind === "Editing" ? { kind: "Editing", draft: Draft_copy(v.draft), dirty: v.dirty } : v
}

// Draft 1 by the letter: a pattern binding is a view; a store from a view is a COPY.
function stepLetter(doc: Doc, line: string): Doc {
  switch (doc.kind) {
    case "Editing": {
      let next = Draft_copy(doc.draft)
      next.lines.push(line)
      return { kind: "Editing", draft: next, dirty: true }
    }
    case "Empty":
      return doc
  }
}

// Refined: the payload of an owner at its last use MOVES.
function stepRefined(doc: Doc, line: string): Doc {
  switch (doc.kind) {
    case "Editing": {
      let next = doc.draft
      next.lines.push(line)
      return { kind: "Editing", draft: next, dirty: true }
    }
    case "Empty":
      return doc
  }
}

// The machine is a field of a record passed with `&`: `ed.doc = step(ed.doc, line)`.
// `ed.doc` is not an owner local, so it cannot move: the argument is a COPY under both rule sets.
function onKeyField(ed: Editor, line: string): void {
  ed.doc = stepRefined(Doc_copy(ed.doc), line)
  ed.cursor = ed.cursor + 1
}

// Option for TYP3: a payload field can change in place after narrowing.
function onKeyInPlace(ed: EditorM, line: string): void {
  if (ed.doc.kind === "Editing") {
    ed.doc.draft.lines.push(line)
    ed.doc.dirty = true
  }
  ed.cursor = ed.cursor + 1
}

function linesOf(doc: Doc): number {
  return doc.kind === "Editing" ? doc.draft.lines.length + doc.draft.title.length + (doc.dirty ? 1 : 0) : 0
}

function measure(work: (doc: Doc) => Doc): [number, number] {
  let best = Infinity
  let check = 0
  for (let run = 0; run < 12; run++) {
    const lines: string[] = []
    for (let i = 0; i < 10_000; i++) lines.push(`line ${i}`)
    const d: Doc = { kind: "Editing", draft: { title: "notes", lines }, dirty: false }
    const t0 = performance.now()
    const r = work(d)
    const dt = ((performance.now() - t0) * 1e3) / 200
    check = linesOf(r)
    if (run >= 3 && dt < best) best = dt
  }
  return [best, check]
}

function report(variant: string, r: [number, number]): void {
  console.log(`${engine}  E machine, 10,000 lines      ${variant.padEnd(34)} ${r[0].toFixed(2).padStart(9)} us/event  check ${r[1]}`)
}

report("local, letter (copy the payload)", measure((doc) => { for (let i = 0; i < 200; i++) doc = stepLetter(doc, "x"); return doc }))
report("local, refined (move)", measure((doc) => { for (let i = 0; i < 200; i++) doc = stepRefined(doc, "x"); return doc }))
report("field of an `&` record (copy)", measure((doc) => { const ed: Editor = { doc, cursor: 0 }; for (let i = 0; i < 200; i++) onKeyField(ed, "x"); return ed.doc }))
report("field, payload changed in place", measure((doc) => { const ed: EditorM = { doc: doc as DocM, cursor: 0 }; for (let i = 0; i < 200; i++) onKeyInPlace(ed, "x"); return ed.doc }))
