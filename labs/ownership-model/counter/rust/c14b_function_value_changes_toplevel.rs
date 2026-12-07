// C14b. `each(f)` loops over the top-level `queue` and calls a function value. The summary of
// `each` has no write of `queue`; the write comes through `f`. Without the rule "a call of a
// function value may change every top-level let", no copy. Expect: a panic at run time.
use std::cell::RefCell;
thread_local! { static QUEUE: RefCell<Vec<i64>> = RefCell::new(Vec::new()); }
fn enqueue(id: i64) { QUEUE.with_borrow_mut(|q| q.push(id)); }
fn each(mut f: impl FnMut(i64)) {
    QUEUE.with_borrow(|queue| { for job in queue { f(*job); } });
}
fn main() {
    enqueue(1);
    each(|job| { if job < 3 { enqueue(job + 10); } });
    println!("{}", QUEUE.with_borrow(|q| q.len()));
}
