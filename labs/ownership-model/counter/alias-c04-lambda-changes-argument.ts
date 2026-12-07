// C04. VAL4: "arguments of read-only parameters never copy". The lambda changes the variable
// that is also the first argument.
// Canoa: fn sumAfter(xs: int[], later: () => void): int { later(); let s = 0; for (const x of xs) { s = s + x }; return s }
//        let list = [1, 2, 3]; print(sumAfter(list, () => { list.push(100) }))
// Expected "6" (`xs` is the value of `list` at the call). This code prints "106".
import { print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
function sumAfter(xs: number[], later: () => void): number {
  probe("sumAfter: before later()", {}, { xs: [xs, null] })
  later()
  probe("sumAfter: after later()", {}, { xs: [xs, null] })
  let s = 0
  for (const x of xs) {
    s = s + x
  }
  return s
}
export function main(): void {
  let list = [1, 2, 3]
  const r = sumAfter(list, () => {
    list.push(100)
  })
  print(`C04 expected "6", got "${r}"`)
}
if (import.meta.main) main()
