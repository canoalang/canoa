// A way to hold a view of a top-level `let` without a closure: the thread_local keeps a leaked
// `&'static RefCell<T>`. A view is a `Ref` guard. Expect: compiles, prints "1 1", no `unsafe`.
// Cost: one leaked allocation per top-level `let` per isolate; the check is still at run time.
use std::cell::RefCell;
struct Job { id: i64 }
thread_local! {
    static QUEUE: &'static RefCell<Vec<Job>> = Box::leak(Box::new(RefCell::new(Vec::new())));
    static LOG: &'static RefCell<Vec<String>> = Box::leak(Box::new(RefCell::new(Vec::new())));
}
fn queue() -> &'static RefCell<Vec<Job>> { QUEUE.with(|q| *q) }
fn log() -> &'static RefCell<Vec<String>> { LOG.with(|q| *q) }
fn note(text: String) { log().borrow_mut().push(text); }
fn main() {
    queue().borrow_mut().push(Job { id: 1 });
    let guard = queue().borrow();
    let head = &guard[0];                 // a view that lives across statements, early `return` is possible
    note(format!("head {}", head.id));
    if head.id > 5 { return; }
    println!("{} {}", head.id, log().borrow().len());
}
