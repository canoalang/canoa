// C09c. `bumpTwice(&counter)` where the callee also changes the top-level `counter` by name.
// Canoa: let counter = 0; fn bumpTwice(&n: int) { n = n + 1; counter = counter + 10 }; bumpTwice(&counter); print(counter)
// `&n` is the variable of the caller, so the result is 11. An `int` is returned and stored back
// (VAL6): the write by name is lost. This code prints "1". Rust panics ("already borrowed").
let counter = 0
function bumpTwice(n: number): number {
  n = n + 1
  counter = counter + 10
  return n
}
counter = bumpTwice(counter)
console.log(`C09c expected "11", got "${counter}"`)
