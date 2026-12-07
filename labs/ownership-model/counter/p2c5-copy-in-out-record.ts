// P2-C5. `MutCopyInOut` for a record. Canoa:
//   type Counter = { n: int }
//   let box: Counter = { n: 0 }
//   fn bumpBox(&c: Counter) { c.n = c.n + 1; box.n = box.n + 10; c.n = c.n + 1 }
//   export fn main() { bumpBox(&box); print(box.n) }
// The pass: `bumpBox` writes `box` by its name -> MutCopyInOut and warning W1. Rust and Swift print 2
// (counter/swift/probes.swift, case q; the variable itself stops the program: case q2).
// VAL6 says "in TypeScript and Kotlin a record is passed itself". Line 1 prints that: 12.
// Line 2 prints copy in, copy out with the generated copy function: 2.
// Fix: `MutCopyInOut` has one meaning on every target: copy the value, pass the copy, assign it back.
type Counter = { n: number }
function Counter_copy(v: Counter): Counter {
  return { n: v.n }
}

let box: Counter = { n: 0 }
function bumpBox(c: Counter): void {
  c.n = c.n + 1
  box.n = box.n + 10
  c.n = c.n + 1
}

bumpBox(box) // the record itself
console.log(box.n)

box = { n: 0 }
const t = Counter_copy(box) // copy in
bumpBox(t)
box = t // copy out
console.log(box.n)
