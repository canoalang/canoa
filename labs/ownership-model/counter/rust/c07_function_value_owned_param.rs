// C07. VAL5: "function values use the read-only convention". `keep` has an owned parameter.
// Passing `keep` as a value without an adapter. Expect: a type error (E0631 or E0308).
use std::cell::RefCell;
#[derive(Clone)]
struct Todo { done: bool }
thread_local! { static SAVED: RefCell<Vec<Todo>> = RefCell::new(Vec::new()); }
fn keep(t: Todo) { SAVED.with_borrow_mut(|s| s.push(t)); }
fn each(xs: &[Todo], mut f: impl FnMut(&Todo)) { for x in xs { f(x); } }
fn main() {
    let mut todos = vec![Todo { done: false }];
    each(&todos, keep);
    todos[0].done = true;
    println!("{}", SAVED.with_borrow(|s| s[0].done));
}
