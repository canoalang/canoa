// P2-C1 on TypeScript: the facts of section 4.4 (views through an index, no overlap of sibling fields).
// The aliases are safe with a garbage collector. Expected output, the same as an interpreter that copies:
//   2
//   9 3 8 0
// (c) `swap2(&grid[0].count, &grid[1].total)`: two numbers are returned and stored back.
type Cell = { v: number }
type Row = { cells: Cell[]; count: number; total: number }

function swap2(a: number, b: number): [number, number] {
  return [b, a]
}
function addInto(n: number, cells: Cell[]): number {
  for (const c of cells) n = n + c.v
  return n
}

const grid: Row[] = [
  { cells: [{ v: 1 }, { v: 2 }], count: 0, total: 0 },
  { cells: [{ v: 5 }], count: 7, total: 9 },
]
const cells = grid[0]!.cells // ALIAS
grid[1]!.count = 5
console.log(cells.length)
for (const c of grid[0]!.cells) {
  grid[0]!.total = grid[0]!.total + c.v
}
;[grid[0]!.count, grid[1]!.total] = swap2(grid[0]!.count, grid[1]!.total)
grid[1]!.count = addInto(grid[1]!.count, grid[0]!.cells)
console.log(`${grid[0]!.count} ${grid[0]!.total} ${grid[1]!.count} ${grid[1]!.total}`)
