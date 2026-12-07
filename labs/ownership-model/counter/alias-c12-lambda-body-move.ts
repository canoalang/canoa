// C12. The last place where `a` is written in the text is inside a lambda that runs many times.
// Canoa: let a = { n: 1 }; let out = []; [1, 2, 3].forEach((x) => { out.push(a) }); out[0].n = 5; print(out[1].n)
// Expected "1". This code prints "5".
import { idx, print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type P = { n: number }
export function main(): void {
  let a: P = { n: 1 }
  let out: P[] = []
  ;[1, 2, 3].forEach((_x) => {
    out.push(a) // MOVE (last use in the text)
  })
  idx(out, 0).n = 5
  probe("after out[0] changed", { out })
  print(`C12 expected "1", got "${idx(out, 1).n}"`)
}
if (import.meta.main) main()
