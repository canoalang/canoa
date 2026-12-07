// P2-C4 on TypeScript: a lambda captures the variable itself. Expected: 3. See counter/rust/p2c4_cell_in_loop.rs.
let n = 0
const fs: (() => number)[] = []
for (let k = 0; k < 3; k++) {
  n = n + 1
  fs.push(() => n)
}
console.log(fs[0]!())
