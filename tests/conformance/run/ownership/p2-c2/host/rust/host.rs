use std::cell::RefCell;
use std::rc::Rc;

type Tick = Rc<dyn Fn()>;
thread_local! {
    static TICKS: RefCell<Vec<Tick>> = const { RefCell::new(Vec::new()) };
}

pub fn on_tick(callback: Tick) { TICKS.with_borrow_mut(|all| all.push(callback)); }
pub fn run_ticks() {
    let all = TICKS.with_borrow(|all| all.clone());
    for tick in all { tick(); }
}
