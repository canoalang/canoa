// C09c. `bumpTwice(&counter)` where the callee also changes the top-level `counter` by name.
// VAL6 only looks at the arguments of the call, so Canoa accepts the program.
// rustc accepts too. Expect: a panic at run time ("already borrowed"). TypeScript prints 1 (see ts).
use std::cell::RefCell;
thread_local! { static COUNTER: RefCell<i64> = RefCell::new(0); }
fn bump_twice(n: &mut i64) {
    *n = *n + 1;
    COUNTER.with_borrow_mut(|c| *c = *c + 10);
}
fn main() {
    COUNTER.with_borrow_mut(|c| bump_twice(c));
    println!("{}", COUNTER.with_borrow(|c| *c));
}
