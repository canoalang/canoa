// C10. A copy inside a generic function. VAL3: a copy is "a generated copy function of the
// type". For a type parameter no such function exists at run time in TypeScript.
// Canoa: fn pair<T>(x: T): T[] { return [x, x] }      // first store: copy, second store: move
//        let ps = pair({ n: 1 }); ps[0].n = 5; print(ps[1].n)
// Expected "1". An emitter with no rule for `T` prints a share: this code prints "5".
// The fix in ts/06-nested-collections.ts: a hidden parameter `T_copy`.
import { idx, print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type P = { n: number }
function pair<T>(x: T): T[] {
  return [x, x] // no copy function for `T`
}
export function main(): void {
  let ps: P[] = pair({ n: 1 })
  idx(ps, 0).n = 5
  probe("after ps[0] changed", { ps })
  print(`C10 expected "1", got "${idx(ps, 1).n}"`)
}
if (import.meta.main) main()
