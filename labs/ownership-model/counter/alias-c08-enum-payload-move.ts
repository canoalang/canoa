// C08. VAL3: "enums are shared, never copied". If a payload can move out of an owned enum at
// its last use (the reading "a local at its last use" for a pattern binding), the moved record
// is still inside every other holder of the same enum object.
// Canoa: fn addLine(doc: Doc, line: string): Doc { match (doc) { .Editing(draft) => { let next = draft; next.lines.push(line); return .Editing(next) } .Empty => { return doc } } }
//        let doc = Doc.Editing({ title: "a", lines: ["1"] }); const before = doc; doc = addLine(doc, "2"); print(before lines)
// Expected "1". This code prints "1|2".
import { print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type Draft = { title: string; lines: string[] }
type Doc = { readonly kind: "Empty" } | { readonly kind: "Editing"; readonly draft: Draft }
function addLine(doc: Doc, line: string): Doc {
  switch (doc.kind) {
    case "Editing": {
      let next = doc.draft // MOVE: the payload of an owned local at its last use
      next.lines.push(line)
      probe("addLine: next changed", { next }, { doc: [doc, null] })
      return { kind: "Editing", draft: next }
    }
    case "Empty":
      return doc
  }
}
export function main(): void {
  let doc: Doc = { kind: "Editing", draft: { title: "a", lines: ["1"] } }
  const before = doc // an enum value is shared, never copied (VAL3)
  probe("before addLine", { before })
  doc = addLine(doc, "2")
  probe("after addLine", { before, doc })
  print(`C08 expected "1", got "${before.kind === "Editing" ? before.draft.lines.join("|") : ""}"`)
}
if (import.meta.main) main()
