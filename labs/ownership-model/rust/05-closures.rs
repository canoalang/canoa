// Hand-written as the Rust emitter would print 05-closures.canoa (draft 1: VAL7, TGT3).
#![forbid(unsafe_code)]
#[macro_use]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// A record of functions: `Rc<dyn Fn>` fields (TGT3). No PartialEq (TYP6). Not `Send` (FINDING F5-3).
#[derive(Clone)]
struct Counter {
    next: Rc<dyn Fn() -> i64>,
    reset: Rc<dyn Fn()>,
}

#[derive(Clone)]
struct Ops {
    inc: Rc<dyn Fn(i64) -> i64>,
    label: Rc<dyn Fn(i64) -> String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Visitor {
    name: String,
    visits: i64,
}

fn make_counter(start: i64) -> Rc<dyn Fn() -> i64> {
    // `n`: a `let` captured by an escaping lambda -> a shared cell (VAL7)
    let n = Rc::new(Cell::new(start));
    // return: the lambda is a temporary -> MOVE. It takes a share of the cell.
    Rc::new({
        let n = n.clone();
        move || {
            n.set(n.get() + 1);
            n.get()
        }
    })
}

fn make_counter_record(start: i64) -> Counter {
    let n = Rc::new(Cell::new(start));
    Counter {
        next: Rc::new({
            let n = n.clone();
            move || {
                n.set(n.get() + 1);
                n.get()
            }
        }),
        // `start`: a captured `const` of a shared type (`int`): the lambda takes the value
        reset: Rc::new({
            let n = n.clone();
            move || {
                n.set(start);
            }
        }),
    }
}

// f: a parameter that the body only calls -> `impl Fn` (TGT3)
fn apply_twice(f: impl Fn(i64) -> i64, x: i64) -> i64 {
    f(f(x))
}

fn main() {
    // 1.
    let a = make_counter(0);
    let b = make_counter(10);
    println!("{}", template!(a(), " ", a(), " ", b(), " ", a()));

    // 2. `add` and `get` are bound to locals. VAL7 defines "does not escape" as "passed straight
    // to a parameter that only calls it", so by the letter both escape: `total` is a shared cell.
    let total = Rc::new(Cell::new(0i64));
    let add: Rc<dyn Fn(i64)> = Rc::new({
        let total = total.clone();
        move |x: i64| {
            total.set(total.get() + x);
        }
    });
    let get: Rc<dyn Fn() -> i64> = Rc::new({
        let total = total.clone();
        move || total.get()
    });
    add(5);
    add(7);
    total.set(total.get() + 100);
    println!("{}", template!(get(), " ", total.get()));

    // 3. lambdas passed straight to a parameter that only calls them: they borrow.
    let limit: i64 = 3;
    let mut seen: Vec<i64> = Vec::new();
    let xs: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let big: Vec<i64> = xs.iter().filter(|x| **x > limit).cloned().collect();
    let scaled: Vec<i64> = big.iter().map(|x| *x * limit).collect();
    // the lambda changes a captured `let`: it needs `FnMut`, not `Fn` (FINDING F5-1)
    xs.iter().for_each(|x| {
        seen.push(*x * 2);
    });
    println!(
        "{}",
        template!(
            big.iter().map(|v| v.to_string()).collect::<Vec<String>>().join(","),
            " | ",
            scaled.iter().map(|v| v.to_string()).collect::<Vec<String>>().join(","),
            " | ",
            seen.len() as i64
        )
    );

    // 4. lambdas stored in a record escape. `limit` is a captured `const` of a shared type.
    let ops = Ops { inc: Rc::new(move |n: i64| n + limit), label: Rc::new(|n: i64| template!("#", n)) };
    println!("{}", (ops.label)(apply_twice(&*ops.inc, 1)));
    let c = make_counter_record(5);
    // binding to a `const` that is only read; `c` is not changed while `d` lives -> ALIAS
    let d = &c;
    println!("{}", template!((c.next)(), " ", (d.next)(), " ", (c.next)()));
    (c.reset)();
    println!("{}", template!((d.next)()));

    // 5. `user`: a `let` captured by a lambda that is bound to a local -> a shared cell
    let user = Rc::new(RefCell::new(Visitor { name: "Ana".to_string(), visits: 0 }));
    let visit: Rc<dyn Fn()> = Rc::new({
        let user = user.clone();
        move || {
            // The read ends before the write starts. In one statement
            // (`user.borrow_mut().visits = user.borrow().visits + 1`) rustc accepts the code
            // and the program panics: "already borrowed" (FINDING F5-2).
            let v = user.borrow().visits + 1;
            user.borrow_mut().visits = v;
        }
    });
    visit();
    visit();
    user.borrow_mut().name = "Bia".to_string();
    // binding to a `const`: `user` is a captured `let`, and a call (`visit`) can change it while
    // `snapshot` lives -> COPY. (An alias would hold the cell borrowed across the call.)
    let snapshot = user.borrow().clone();
    visit();
    println!("{}", template!(user.borrow().name, " ", user.borrow().visits, " ", snapshot.visits));
}
