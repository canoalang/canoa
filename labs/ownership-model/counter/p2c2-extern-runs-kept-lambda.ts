// P2-C2. Section 4.6: "An `extern fn`: modes as declared; every function parameter is called and kept; no `reads`
// and no `writes`." So `runTicks()` has an empty summary with `unknown` false, and a view of a shared variable
// lives across it. But `runTicks` runs a lambda that `onTick` kept.
// Canoa:
//   extern fn onTick(cb: () => void)
//   extern fn runTicks()
//   let scores: int[] = [1, 2, 3]
//   export fn main() {
//     onTick(() => { scores.push(4) })
//     const before = scores      // Candidate; stable over `runTicks()` by 4.10 -> ALIAS
//     runTicks()
//     print(`${before.length} ${scores.length}`)
//   }
// Reference: "3 4". This file prints the facts of the pass. Expected: "4 4" (alias bug).
// Swift: `addAll(&scores)` over the same extern stops with "Simultaneous accesses" (counter/swift/probes.swift, case o).
// Fix: the summary of an `extern fn` has `unknown` true, unless the declaration says that it runs no Canoa code.
const kept: (() => void)[] = []
function onTick(cb: () => void): void {
  kept.push(cb)
}
function runTicks(): void {
  for (const cb of kept) cb()
}

let scores: number[] = [1, 2, 3]
onTick(() => {
  scores.push(4)
})
const before = scores // ALIAS
runTicks()
console.log(`${before.length} ${scores.length}`)
