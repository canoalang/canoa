// C13. Parameter modes in a recursive function: VAL5 has two consistent answers.
// Canoa: fn depth(x: Big, n: int): int { if (n == 0) { return x.items.length } return depth(x, n - 1) }
// "The compiler infers owned for a parameter that the body stores". The call `depth(x, n - 1)`
// is a store only if the parameter of `depth` is owned: the rule refers to its own result.
//   Start from read-only: `x` stays read-only. No copy anywhere.
//   Start from owned: passing `x` to an owned parameter is a store, so `x` is owned. A caller
//   that keeps its value copies it at every call.
// Both programs compile. Expect: prints "3 3 clones: 0 1".
use std::cell::Cell;
thread_local! { static CLONES: Cell<i64> = Cell::new(0); }
struct Big { items: Vec<i64> }
impl Clone for Big {
    fn clone(&self) -> Big { CLONES.set(CLONES.get() + 1); Big { items: self.items.clone() } }
}
fn depth_read(x: &Big, n: i64) -> i64 { if n == 0 { return x.items.len() as i64; } depth_read(x, n - 1) }
fn depth_own(x: Big, n: i64) -> i64 { if n == 0 { return x.items.len() as i64; } depth_own(x, n - 1) }
// The same question with a real store: the least answer makes `acc` owned, and the recursion moves.
fn build(acc: Vec<i64>, n: i64) -> Vec<i64> { if n == 0 { return acc; } let mut next = acc; next.push(n); build(next, n - 1) }
fn main() {
    let big = Big { items: build(Vec::new(), 3) };
    let a = depth_read(&big, 10);
    let before = CLONES.get();
    let b = depth_own(big.clone(), 10); // the caller keeps `big`: a copy
    println!("{} {} clones: {} {}", a, b, before, CLONES.get());
    let _ = big.items.len();
}
