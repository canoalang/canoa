// SSR of a table of 1,000 rows: generated style against hand-written TypeScript.
// Run: bun run bench/ssr-bench.ts   |   node bench/ssr-bench.ts
//   g0 = g1 = ts/04-ssr-table.ts (the refined rules print the same TypeScript)
//   hand    = bench/ssr-hand.ts
import * as g0 from "../ts/04-ssr-table.ts"
import * as hand from "./ssr-hand.ts"

const ROWS = 1000
const REPEAT = 200
const RUNS = 15
const engine = typeof (globalThis as { Bun?: unknown }).Bun !== "undefined" ? "bun " : typeof (globalThis as { Deno?: unknown }).Deno !== "undefined" ? "deno" : "node"
let sink = 0

function measure(f: () => string): [number, number] {
  let best = Infinity
  let len = 0
  for (let run = 0; run < RUNS + 5; run++) {
    const t0 = performance.now()
    for (let i = 0; i < REPEAT; i++) {
      const s = f()
      len = s.length
      sink += s.charCodeAt(s.length >> 1) // forces a flat string: the work a server does when it sends the page
    }
    const dt = ((performance.now() - t0) * 1e3) / REPEAT
    if (run >= 5 && dt < best) best = dt
  }
  return [best, len]
}

function report(variant: string, r: [number, number]): void {
  console.log(`${engine}  SSR 1,000 rows               ${variant.padEnd(26)} ${r[0].toFixed(1).padStart(9)} us/page  ${r[1]} chars`)
}

const page = g0.makePage(ROWS)
report("g0 = g1", measure(() => g0.render(page)))
report("hand (+= and templates)", measure(() => hand.render(page)))
report("hand (map and join)", measure(() => hand.renderJoin(page)))
if (sink === 0) console.log("")
