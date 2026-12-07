// C03. "Last use" read as the last place in the text: the push inside the loop moves `a`.
// Canoa: let a = { n: 1 }; let out = []; for (const i of 0..<3) { out.push(a) }; out[0].n = 5; print(out[1].n)
// Expected "1". This code prints "5".
import { idx, print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type P = { n: number }
export function main(): void {
  let a: P = { n: 1 }
  let out: P[] = []
  for (let i = 0; i < 3; i++) {
    out.push(a) // MOVE (the last place where `a` is written in the text)
  }
  idx(out, 0).n = 5
  probe("after out[0] changed", { out })
  print(`C03 expected "1", got "${idx(out, 1).n}"`)
}
if (import.meta.main) main()
