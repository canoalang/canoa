// P2-C4. "A `let` that a lambda value captures and that changes after the capture is a shared variable" (VAL7,
// 4.14). Canoa:
//   let n = 0
//   let fs: (() => int)[] = []
//   for (const k of 0..<3) { n = n + 1; fs.push(() => n) }
//   print(fs[0]())
// The change `n = n + 1` is written BEFORE the lambda. Read as "later in the text", `n` is no cell and the
// capture is a store (a copy of an `int`). This file prints that reading: it prints 1.
// TypeScript, Kotlin and Swift capture the variable itself and print 3 (counter/p2c4-cell-in-loop.ts).
// Fix: "after" means "at a node that the creation of the lambda can reach in the control-flow graph".
fn main() {
    let mut n: i64 = 0;
    let mut fs: Vec<Box<dyn Fn() -> i64>> = Vec::new();
    for _k in 0..3 {
        n = n + 1;
        let captured = n; // capture by store
        fs.push(Box::new(move || captured));
    }
    println!("{}", fs[0]());
}
