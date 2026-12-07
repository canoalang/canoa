// The adversarial alias test for the generated TypeScript.
// Run:  bun run tools/alias-test.ts        (or node, or deno run -A)
//
// Each program calls `probe(label, owners, views)` at the points where bindings are alive after a
// change. This test checks at every point:
//   1. Identity: no mutable object (record, array, Map, Set) can be reached from two owners.
//      An enum value (an object with `kind`) is immutable and may be shared (VAL3), but an object
//      inside it must not be reachable in a changeable way from any owner.
//   2. Poison: every object reachable from one owner is overwritten (and restored afterwards);
//      no other owner and no view of another owner may show a difference.
//   3. Views: a view shares only with its declared owner, and its content never changes while it
//      is listed ("the source is not changed while that const lives", VAL4).
//   4. Tree shape: inside one owner no mutable object is reached by two paths.
//   5. Frozen content: an object inside an enum value never changes between two points.
// It also compares the output of each program with programs/NN.expected.txt, and it runs the
// negative controls in counter/ (programs with a known alias bug): the test must catch each one.
import { readFileSync, readdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { captureOutput, out } from "../ts/cn_rt.ts"
import { setProbe, type Views } from "../ts/probe.ts"

const lab = join(dirname(fileURLToPath(import.meta.url)), "..")

type Sets = { direct: Set<object>; frozen: Set<object>; twice: object[] }

// Draft 1: an enum value is shared (VAL3). Refined rules: an enum with changeable parts is copied
// like a record, so for the files in refined/ an enum value is checked like a record.
let enumsShared = true

function isEnum(o: object): boolean {
  return enumsShared && typeof (o as { kind?: unknown }).kind === "string"
}

// direct: reachable without passing through an enum value. frozen: reachable only through one.
function walk(v: unknown, sets: Sets, underEnum: boolean): void {
  if (v === null || typeof v !== "object") return
  const target = underEnum ? sets.frozen : sets.direct
  if (target.has(v)) {
    if (!underEnum) sets.twice.push(v)
    return
  }
  const inEnum = underEnum || isEnum(v)
  if (!isEnum(v)) target.add(v)
  if (Array.isArray(v)) for (const e of v) walk(e, sets, inEnum)
  else if (v instanceof Map) for (const [k, e] of v) (walk(k, sets, inEnum), walk(e, sets, inEnum))
  else if (v instanceof Set) for (const e of v) walk(e, sets, inEnum)
  else for (const k of Object.keys(v)) walk((v as Record<string, unknown>)[k], sets, inEnum)
}

function reach(v: unknown): Sets {
  const sets: Sets = { direct: new Set(), frozen: new Set(), twice: [] }
  walk(v, sets, false)
  return sets
}

function show(v: unknown, seen: Set<object> = new Set()): string {
  if (typeof v === "symbol") return "<poison>"
  if (typeof v === "function") return "<fn>"
  if (v === null || typeof v !== "object") return String(v)
  if (seen.has(v)) return "<cycle>"
  seen.add(v)
  let s: string
  if (Array.isArray(v)) s = `[${v.map((e) => show(e, seen)).join(",")}]`
  else if (v instanceof Map) s = `Map{${[...v].map(([k, e]) => `${show(k, seen)}=>${show(e, seen)}`).join(",")}}`
  else if (v instanceof Set) s = `Set{${[...v].map((e) => show(e, seen)).join(",")}}`
  else s = `{${Object.keys(v).map((k) => `${k}:${show((v as Record<string, unknown>)[k], seen)}`).join(",")}}`
  seen.delete(v)
  return s
}

const POISON = Symbol("poison")

// Overwrites every changeable slot of `o`. Returns the function that restores it.
function poison(o: object): () => void {
  if (Array.isArray(o)) {
    const old = o.slice()
    o.length = 0
    o.push(POISON)
    return () => {
      o.length = 0
      o.push(...old)
    }
  }
  if (o instanceof Map) {
    const old = [...o]
    o.clear()
    o.set(POISON, POISON)
    return () => {
      o.clear()
      for (const [k, e] of old) o.set(k, e)
    }
  }
  if (o instanceof Set) {
    const old = [...o]
    o.clear()
    o.add(POISON)
    return () => {
      o.clear()
      for (const e of old) o.add(e)
    }
  }
  const rec = o as Record<string, unknown>
  const old = Object.keys(rec).map((k) => [k, rec[k]] as const)
  for (const [k] of old) rec[k] = POISON
  return () => {
    for (const [k, e] of old) rec[k] = e
  }
}

let problems: string[] = []
let points = 0
let firstSeen = new Map<string, { value: unknown; text: string }>()
let frozenSeen = new WeakMap<object, string>()

function check(label: string, owners: Record<string, unknown>, views: Views = {}): void {
  points++
  const names = Object.keys(owners)
  const sets = new Map(names.map((n) => [n, reach(owners[n])]))
  // 5. frozen content
  const allSets = [...sets.values(), ...Object.values(views).map(([v]) => reach(v))]
  for (const st of allSets) {
    for (const o of st.frozen) {
      const text = show(o)
      const before = frozenSeen.get(o)
      if (before === undefined) frozenSeen.set(o, text)
      else if (before !== text) {
        problems.push(`${label}: an object inside an enum value changed: ${before} -> ${text}`)
        frozenSeen.set(o, text)
      }
    }
  }
  // 1. identity, 4. tree shape
  for (const a of names) {
    const sa = sets.get(a) as Sets
    for (const o of sa.twice) problems.push(`${label}: \`${a}\` holds one object at two places: ${show(o)}`)
    for (const o of sa.direct) {
      if (sa.frozen.has(o)) problems.push(`${label}: \`${a}\` can change an object that is also inside one of its enum values: ${show(o)}`)
    }
    for (const b of names) {
      if (a === b) continue
      const sb = sets.get(b) as Sets
      for (const o of sa.direct) {
        if (a < b && sb.direct.has(o)) problems.push(`${label}: \`${a}\` and \`${b}\` share ${show(o)}`)
        if (sb.frozen.has(o)) problems.push(`${label}: \`${a}\` can change an object inside an enum value of \`${b}\`: ${show(o)}`)
      }
    }
  }
  // 3. views
  for (const [name, [value, root]] of Object.entries(views)) {
    const sv = reach(value)
    for (const b of names) {
      if (b === root) continue
      const sb = sets.get(b) as Sets
      for (const o of [...sv.direct, ...sv.frozen]) {
        if (sb.direct.has(o)) problems.push(`${label}: view \`${name}\` (of ${root ?? "the caller"}) shares ${show(o)} with owner \`${b}\``)
      }
    }
    // The same view (same name, same object) must show the same content at every later point.
    const text = show(value)
    const before = firstSeen.get(name)
    if (before === undefined || before.value !== value) firstSeen.set(name, { value, text })
    else if (before.text !== text) problems.push(`${label}: view \`${name}\` changed while it lives: ${before.text} -> ${text}`)
  }
  for (const name of [...firstSeen.keys()]) if (!(name in views)) firstSeen.delete(name)
  // 2. poison
  for (const a of names) {
    const others = names.filter((b) => b !== a)
    const otherViews = Object.entries(views).filter(([, [, root]]) => root !== a)
    const before = [...others.map((b) => show(owners[b])), ...otherViews.map(([, [v]]) => show(v))]
    const undo = [...(sets.get(a) as Sets).direct].map(poison)
    const after = [...others.map((b) => show(owners[b])), ...otherViews.map(([, [v]]) => show(v))]
    for (const u of undo.reverse()) u()
    const seenNames = [...others, ...otherViews.map(([n]) => n)]
    after.forEach((text, i) => {
      if (text !== before[i]) problems.push(`${label}: a change of \`${a}\` is visible through \`${seenNames[i]}\``)
    })
  }
}

async function run(file: string, shared = true): Promise<{ lines: string[]; problems: string[]; points: number }> {
  enumsShared = shared
  problems = []
  points = 0
  firstSeen = new Map()
  frozenSeen = new WeakMap()
  captureOutput(true)
  setProbe(check)
  const mod = (await import(file)) as { main: () => void | Promise<void> }
  await mod.main()
  setProbe(undefined)
  const lines = out.slice()
  captureOutput(false)
  return { lines, problems, points }
}

let failed = false
for (const name of readdirSync(join(lab, "programs")).filter((f) => f.endsWith(".canoa")).map((f) => f.slice(0, -6)).sort()) {
  const expected = readFileSync(join(lab, "programs", `${name}.expected.txt`), "utf8")
  const r = await run(join(lab, "ts", `${name}.ts`))
  const same = r.lines.join("\n") + "\n" === expected
  const ok = same && r.problems.length === 0
  if (!ok) failed = true
  console.log(`${ok ? "ok  " : "FAIL"} ${name}: ${r.points} probe points, ${r.problems.length} alias problems, output ${same ? "equal" : "DIFFERENT"}`)
  for (const p of [...new Set(r.problems)].slice(0, 8)) console.log(`       ${p}`)
}

// The programs under the refined rules (only the ones whose TypeScript changes).
for (const f of readdirSync(join(lab, "refined", "ts")).filter((f) => f.endsWith(".ts")).sort()) {
  const name = f.slice(0, -3)
  const expected = readFileSync(join(lab, "programs", `${name}.expected.txt`), "utf8")
  const r = await run(join(lab, "refined", "ts", f), false)
  const same = r.lines.join("\n") + "\n" === expected
  const ok = same && r.problems.length === 0
  if (!ok) failed = true
  console.log(`${ok ? "ok  " : "FAIL"} refined ${name}: ${r.points} probe points, ${r.problems.length} alias problems, output ${same ? "equal" : "DIFFERENT"}`)
  for (const p of [...new Set(r.problems)].slice(0, 8)) console.log(`       ${p}`)
}

// The fixes of the counter-examples: clean, and every line ends with "ok".
{
  const r = await run(join(lab, "counter", "fixes.ts"), false)
  const allOk = r.lines.length > 0 && r.lines.every((l) => l.endsWith(" ok"))
  const ok = allOk && r.problems.length === 0
  if (!ok) failed = true
  console.log(`${ok ? "ok  " : "FAIL"} counter/fixes.ts: ${r.points} probe points, ${r.problems.length} alias problems, ${r.lines.filter((l) => l.endsWith(" ok")).length} of ${r.lines.length} cases ok`)
  for (const p of [...new Set(r.problems)].slice(0, 8)) console.log(`       ${p}`)
  for (const l of r.lines.filter((l) => !l.endsWith(" ok"))) console.log(`       ${l}`)
}

// Negative controls: each must be caught.
const controls = readdirSync(join(lab, "counter")).filter((f) => /^alias-.*\.ts$/.test(f)).sort()
for (const f of controls) {
  const r = await run(join(lab, "counter", f))
  const caught = r.problems.length > 0
  if (!caught) failed = true
  console.log(`${caught ? "ok  " : "FAIL"} control ${f}: ${caught ? "caught" : "NOT caught"} (${r.problems.length} problems)`)
  for (const p of [...new Set(r.problems)].slice(0, 2)) console.log(`       ${p}`)
}
process.exit(failed ? 1 : 0)
