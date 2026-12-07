// C01. VAL4 by the letter: `const b = a` is an alias; `let c = a` is the last use of `a`: a move.
// Canoa: const a = {...}; const b = a; let c = a; c.n = 99; c.tags.push("y"); print(b.n, b.tags.length)
// Expected "1 1". This code prints "99 2".
import { print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type P = { n: number; tags: string[] }
export function main(): void {
  const a: P = { n: 1, tags: ["x"] }
  const b = a // ALIAS: `b` is only read, `a` is never changed (it is a const)
  let c = a // MOVE: the last use of `a`
  c.n = 99
  c.tags.push("y")
  probe("after c changed", { b, c })
  print(`C01 expected "1 1", got "${b.n} ${b.tags.length}"`)
}
if (import.meta.main) main()
