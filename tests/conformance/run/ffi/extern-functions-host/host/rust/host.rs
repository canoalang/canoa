use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Listener = Rc<dyn Fn(Option<i64>)>;
thread_local! {
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
}

pub fn listen(_name: &str, done: Listener) { LISTENERS.with_borrow_mut(|all| all.push(done)); }
pub fn fire(value: Option<i64>) {
    let all = LISTENERS.with_borrow(|all| all.clone());
    for listener in all { listener(value); }
}
pub fn counter() -> Rc<dyn Fn() -> i64> {
    let count = Cell::new(0);
    Rc::new(move || { count.set(count.get() + 1); count.get() })
}
