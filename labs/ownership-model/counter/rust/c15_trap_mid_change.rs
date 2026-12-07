// C15. A trap in the middle of a change, in a task that the server survives (ERR3).
// `fn bumpThenTrap(&n: int) { n = n + 1; trap("boom") }` called with the top-level `counter`,
// and `fn fill(&xs: int[]) { xs.push(1); trap("boom") }`.
// Rust (`&mut`): the change is visible after the trap. Expect: prints "1 1".
// TypeScript (store back by the caller): the `int` is NOT changed, the array is: "0 1" (see ts).
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
thread_local! {
    static COUNTER: RefCell<i64> = RefCell::new(0);
    static LIST: RefCell<Vec<i64>> = RefCell::new(Vec::new());
}
fn bump_then_trap(n: &mut i64) { *n = *n + 1; panic!("trap: boom"); }
fn fill(xs: &mut Vec<i64>) { xs.push(1); panic!("trap: boom"); }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let _ = catch_unwind(AssertUnwindSafe(|| COUNTER.with_borrow_mut(|c| bump_then_trap(c))));
    let _ = catch_unwind(AssertUnwindSafe(|| LIST.with_borrow_mut(|l| fill(l))));
    println!("{} {}", COUNTER.with_borrow(|c| *c), LIST.with_borrow(|l| l.len()));
}
