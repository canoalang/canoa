const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 10_000_000) {
  throw new Error("size must be an integer from 0 to 10000000");
}
type Draft = { title: string; lines: string[] };
type Doc =
  | { kind: "empty" }
  | { kind: "editing"; draft: Draft; dirty: boolean }
  | { kind: "saved"; draft: Draft; revision: number };
type Event = { kind: "open"; title: string } | { kind: "type"; slot: number; line: string } | { kind: "save" };

function event(i: number): Event {
  if (i === 0) return { kind: "open", title: "bench" };
  if (i % 100 === 99) return { kind: "save" };
  return { kind: "type", slot: i % 1000, line: `line ${i}` };
}

function step(doc: Doc, event: Event): Doc {
  switch (doc.kind) {
    case "empty":
      return event.kind === "open" ? { kind: "editing", draft: { title: event.title, lines: new Array<string>(1000).fill("") }, dirty: false } : doc;
    case "editing":
      if (event.kind === "type") {
        doc.draft.lines[event.slot] = event.line;
        return { kind: "editing", draft: doc.draft, dirty: true };
      }
      return event.kind === "save" && doc.dirty ? { kind: "saved", draft: doc.draft, revision: 1 } : doc;
    case "saved":
      if (event.kind === "type") {
        doc.draft.lines[event.slot] = event.line;
        return { kind: "editing", draft: doc.draft, dirty: true };
      }
      return event.kind === "save" ? { kind: "saved", draft: doc.draft, revision: doc.revision + 1 } : doc;
  }
}

function chars(draft: Draft): number {
  let total = 0;
  for (const line of draft.lines) total += line.length;
  return total;
}

function digest(doc: Doc): string {
  switch (doc.kind) {
    case "empty":
      return "empty";
    case "editing":
      return `editing ${doc.draft.lines.length} ${chars(doc.draft)} ${doc.dirty}`;
    case "saved":
      return `saved ${doc.draft.lines.length} ${chars(doc.draft)} ${doc.revision}`;
  }
}

let doc: Doc = { kind: "empty" };
for (let i = 0; i < n; i++) doc = step(doc, event(i));
console.log(digest(doc));
