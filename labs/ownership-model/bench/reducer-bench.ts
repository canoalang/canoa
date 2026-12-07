// Reducer over 10,000 records: generated style against hand-written TypeScript.
// Run: bun run bench/reducer-bench.ts   |   node bench/reducer-bench.ts
//   g0   = ts/03-reducer.ts            (draft 1 read by the letter)
//   g1   = refined/ts/03-reducer.ts    (refined rules)
//   g2   = bench/reducer-g2.ts         (proposal: `Item` is an immutable record type, shared like an enum)
//   hand = bench/reducer-hand.ts       (idiomatic TypeScript)
import * as g0 from "../ts/03-reducer.ts"
import * as g1 from "../refined/ts/03-reducer.ts"
import * as g2 from "./reducer-g2.ts"
import * as hand from "./reducer-hand.ts"

const N = 10_000
const STEPS = 200 // actions for the tasks without a history
const KEPT = 50 // actions for the tasks that keep every old state
const RUNS = 9
const engine = typeof (globalThis as { Bun?: unknown }).Bun !== "undefined" ? "bun " : typeof (globalThis as { Deno?: unknown }).Deno !== "undefined" ? "deno" : "node"

type State = g0.State
type Action = g0.Action
let sink = 0

function measure<R>(setup: () => State, work: (s: State) => R, check: (r: R) => number): [number, number] {
  let best = Infinity
  let sum = 0
  for (let run = 0; run < RUNS + 3; run++) {
    const s = setup()
    const t0 = performance.now()
    const r = work(s)
    const dt = performance.now() - t0
    sum = check(r)
    sink += sum
    if (run >= 3 && dt < best) best = dt // the first 3 runs warm the engine up
  }
  return [best, sum]
}

function report(task: string, variant: string, per: number, r: [number, number]): void {
  console.log(`${engine}  ${task.padEnd(28)} ${variant.padEnd(22)} ${r[0].toFixed(3).padStart(10)} ms ${((r[0] * 1e3) / per).toFixed(2).padStart(10)} us/action  check ${r[1]}`)
}

const s0 = g0.initial(N)
const fresh = (): State => g0.State_copy(s0)
const acts: Action[] = g0.script(N, STEPS)
const kept: Action[] = g0.script(N, KEPT)
const histCheck = (r: [State[], State]): number => g0.checksum(r[1]) + r[0].reduce((a, h) => a + h.total, 0)

// ---- task A: apply 200 actions, keep only the current state
report("A no history, in place", "g0 = g1", STEPS, measure(fresh, (s) => { for (const a of acts) g0.apply(s, a); return s }, g0.checksum))
report("A no history, in place", "hand", STEPS, measure(fresh, (s) => { for (const a of acts) hand.apply(s, a); return s }, g0.checksum))
report("A no history, immutable", "g0 (letter)", STEPS, measure(fresh, (s) => { for (const a of acts) s = g0.reduce(s, a); return s }, g0.checksum))
report("A no history, immutable", "g1 (refined)", STEPS, measure(fresh, (s) => { for (const a of acts) s = g1.reduce(s, a); return s }, g0.checksum))
report("A no history, in place", "g2 (immutable Item)", STEPS, measure(fresh, (s) => { for (const a of acts) g2.apply(s, a); return s }, g0.checksum))
report("A no history, immutable", "g2 (immutable Item)", STEPS, measure(fresh, (s) => { for (const a of acts) s = g2.reduce(s, a); return s }, g0.checksum))
report("A no history, immutable", "hand (map)", STEPS, measure(fresh, (s) => { for (const a of acts) s = hand.reduce(s, a); return s }, g0.checksum))
report("A no history, immutable", "hand (slice)", STEPS, measure(fresh, (s) => { for (const a of acts) s = hand.reduceSlice(s, a); return s }, g0.checksum))

// ---- task B: apply 50 actions, keep every old state
report("B history, in place", "g0 = g1", KEPT, measure(fresh, (s): [State[], State] => { const h: State[] = []; for (const a of kept) { h.push(g0.State_copy(s)); g0.apply(s, a) } return [h, s] }, histCheck))
report("B history, immutable", "g0 (letter)", KEPT, measure(fresh, (s): [State[], State] => { const h: State[] = []; for (const a of kept) { h.push(g0.State_copy(s)); s = g0.reduce(s, a) } return [h, s] }, histCheck))
report("B history, immutable", "g1 (refined)", KEPT, measure(fresh, (s): [State[], State] => { const h: State[] = []; for (const a of kept) { h.push(g0.State_copy(s)); s = g1.reduce(s, a) } return [h, s] }, histCheck))
report("B history, in place", "g2 (immutable Item)", KEPT, measure(fresh, (s): [State[], State] => { const h: State[] = []; for (const a of kept) { h.push(g2.State_copy(s)); g2.apply(s, a) } return [h, s] }, histCheck))
report("B history, immutable", "g2 (immutable Item)", KEPT, measure(fresh, (s): [State[], State] => { const h: State[] = []; for (const a of kept) { h.push(g2.State_copy(s)); s = g2.reduce(s, a) } return [h, s] }, histCheck))
report("B history, immutable", "hand (map)", KEPT, measure(fresh, (s): [State[], State] => { const h: State[] = []; for (const a of kept) { h.push(s); s = hand.reduce(s, a) } return [h, s] }, histCheck))
report("B history, immutable", "hand (slice)", KEPT, measure(fresh, (s): [State[], State] => { const h: State[] = []; for (const a of kept) { h.push(s); s = hand.reduceSlice(s, a) } return [h, s] }, histCheck))

// ---- task C: recount (a loop over one field, a change of another field), 100 times
report("C recount x100", "g0 (letter: copy)", 100, measure(fresh, (s) => { for (let i = 0; i < 100; i++) g0.recount(s); return s }, (s) => s.total))
report("C recount x100", "g1 (refined)", 100, measure(fresh, (s) => { for (let i = 0; i < 100; i++) g1.recount(s); return s }, (s) => s.total))
report("C recount x100", "hand", 100, measure(fresh, (s) => { for (let i = 0; i < 100; i++) hand.recount(s); return s }, (s) => s.total))
if (sink === 0) console.log("")
