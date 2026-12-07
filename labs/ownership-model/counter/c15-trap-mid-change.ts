// C15. A trap in the middle of a change, in a task that the server survives (ERR3).
// Canoa: let counter = 0; let list: int[] = []
//        fn bumpThenTrap(&n: int) { n = n + 1; trap("boom") }; fn fill(&xs: int[]) { xs.push(1); trap("boom") }
// Rust prints "1 1" (both changes are visible after the trap). This code prints "0 1":
// the `int` is stored back only after a normal return, the array is changed in place.
let counter = 0
let list: number[] = []
function bumpThenTrap(n: number): number {
  n = n + 1
  throw new Error("trap: boom")
}
function fill(xs: number[]): void {
  xs.push(1)
  throw new Error("trap: boom")
}
try {
  counter = bumpThenTrap(counter)
} catch {}
try {
  fill(list)
} catch {}
console.log(`C15 Rust prints "1 1", TypeScript prints "${counter} ${list.length}"`)
