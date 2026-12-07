// C14a. A pass that misses the effect of `enqueue` (no copy before the loop).
// rustc accepts. Expect: a panic at run time ("already borrowed").
// So for top-level state the borrow checker does NOT check the pass.
use std::cell::RefCell;
thread_local! { static QUEUE: RefCell<Vec<i64>> = RefCell::new(Vec::new()); }
fn enqueue(id: i64) { QUEUE.with_borrow_mut(|q| q.push(id)); }
fn drain() -> i64 {
    let mut count = 0;
    QUEUE.with_borrow(|queue| {
        for job in queue {
            count = count + 1;
            if *job < 3 { enqueue(*job + 10); }
        }
    });
    count
}
fn main() {
    enqueue(1);
    println!("{}", drain());
}
