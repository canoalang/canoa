// P2-C1, fixed. overlap(p, q) cuts both paths after their first Index or Entry step.
// (a) the binding is an Owner: COPY. (b) the loop is a Snapshot. (c) is error X1 in Canoa; the fix that the
// message offers is two statements. (d) the read-only argument is CopiedBefore.
// Expected output: "2" then "9 3 8 0", as TypeScript.
#[derive(Clone)]
struct Cell { v: i64 }
struct Row { cells: Vec<Cell>, count: i64, total: i64 }

fn add_into(n: &mut i64, cells: &[Cell]) { for c in cells { *n += c.v } }

fn main() {
    let mut grid = vec![
        Row { cells: vec![Cell { v: 1 }, Cell { v: 2 }], count: 0, total: 0 },
        Row { cells: vec![Cell { v: 5 }], count: 7, total: 9 },
    ];
    let cells = grid[0].cells.clone(); // COPY (SourceChanges)
    grid[1].count = 5;
    println!("{}", cells.len());
    let snapshot = grid[0].cells.clone(); // Snapshot
    for c in &snapshot {
        grid[0].total = grid[0].total + c.v;
    }
    let t = grid[0].count; // (c) after the fix of X1
    grid[0].count = grid[1].total;
    grid[1].total = t;
    let arg = grid[0].cells.clone(); // CopiedBefore
    add_into(&mut grid[1].count, &arg);
    println!("{} {} {} {}", grid[0].count, grid[0].total, grid[1].count, grid[1].total);
}
