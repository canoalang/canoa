// P2-C1. Two paths that pass through an index of one array and then name different fields.
// Section 4.4 of the critique: overlap(p, q) = same root and one path is a prefix of the other.
//   grid.Index.cells  and  grid.Index.count  -> no prefix relation -> "no overlap".
// So the pass gives: (a) a view, (b) a View loop, (c) no error X1 and two MutDirect, (d) View + MutDirect.
// This file is the text that the Rust emitter prints from those facts.
// Expected: rustc rejects all four (E0502, E0502, E0499, E0502). `IndexMut` borrows the whole `Vec`.
// TypeScript runs the same facts with the right result (counter/p2c1-index-then-field.ts): the alias is safe
// with a garbage collector and not in Rust. Fix: cut both paths after their first Index or Entry step.
struct Cell { v: i64 }
struct Row { cells: Vec<Cell>, count: i64, total: i64 }

fn swap2(a: &mut i64, b: &mut i64) { std::mem::swap(a, b) }
fn add_into(n: &mut i64, cells: &[Cell]) { for c in cells { *n += c.v } }

fn main() {
    let mut grid = vec![
        Row { cells: vec![Cell { v: 1 }, Cell { v: 2 }], count: 0, total: 0 },
        Row { cells: vec![Cell { v: 5 }], count: 7, total: 9 },
    ];
    // (a) const cells = grid[0].cells; grid[1].count = 5; print(cells.length)
    let cells = &grid[0].cells; // ALIAS: View(grid.Index.cells), "stable"
    grid[1].count = 5;
    println!("{}", cells.len());
    // (b) for (const c of grid[0].cells) { grid[0].total = grid[0].total + c.v }
    for c in &grid[0].cells { // loop = View
        grid[0].total = grid[0].total + c.v;
    }
    // (c) swap2(&grid[0].count, &grid[1].total)
    swap2(&mut grid[0].count, &mut grid[1].total);
    // (d) addInto(&grid[1].count, grid[0].cells)
    add_into(&mut grid[1].count, &grid[0].cells);
    println!("{} {} {} {}", grid[0].count, grid[0].total, grid[1].count, grid[1].total);
}
