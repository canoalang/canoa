// 03-reducer.canoa under the REFINED rules (labs/ownership-model/README.md, section 2).
// Only the functions whose code changes are here; the rest comes from rust/03-reducer.rs.
//   R2: a spread of a parameter stores the whole parameter, so `state` is owned.
//   R3: a field of an owner local at its last use moves (`state.items`, and the rest by the spread).
//   R6: `map` on an array that moves in is the consuming form; its lambda gets each element owned.
//   R4: a loop over `state.items` and a change of `state.total` do not overlap: no copy.
#![forbid(unsafe_code)]
#![allow(dead_code)]
#[macro_use]
#[path = "../../rust/cn_rt.rs"]
mod cn_rt;
#[path = "../../rust/03-reducer.rs"]
mod base;
pub use base::{Action, Item, Meta, State, apply, checksum, initial, script};
use cn_rt::*;

// state: owned (the body spreads it). action: read-only.
pub fn reduce(state: State, action: &Action) -> State {
    match action {
        Action::Add { id, amount } => {
            let (id, amount) = (*id, *amount);
            State {
                // `state.items`: a field of an owner at its last use -> MOVE into the consuming `map`.
                // `{ ...it, qty }`: `it` is owned and at its last use -> its other fields MOVE.
                // `: it` -> MOVE.
                items: state.items.into_iter().map(|it| if it.id == id { Item { qty: it.qty + amount, ..it } } else { it }).collect(),
                total: state.total + amount,
                version: state.version + 1,
                ..state // `...state`: the fields that are left (`meta`) -> MOVE
            }
        }
        Action::Rename { id, name } => {
            let id = *id;
            State {
                // `name`: a view of a part of a read-only parameter -> COPY (one String)
                items: state.items.into_iter().map(|it| if it.id == id { Item { name: name.clone(), ..it } } else { it }).collect(),
                version: state.version + 1,
                ..state
            }
        }
        Action::Clear => State {
            items: state.items.into_iter().map(|it| Item { qty: 0, ..it }).collect(),
            total: 0,
            version: state.version + 1,
            ..state
        },
    }
}

pub fn recount(state: &mut State) {
    state.total = 0;
    // The loop reads `state.items`; the body writes `state.total`. The two places do not overlap -> no copy.
    for it in &state.items {
        state.total = state.total + it.qty;
    }
}

pub fn main() {
    let n: i64 = 10000;
    let actions = script(n, 40);

    let mut a = initial(n);
    for action in &actions {
        apply(&mut a, action);
    }
    println!("{}", template!("in place:  total ", a.total, " version ", a.version, " checksum ", checksum(&a)));

    let mut b = initial(n);
    for action in &actions {
        b = reduce(b, action); // owned parameter: the value of `b` is dead after the call -> MOVE
    }
    println!("{}", template!("immutable: total ", b.total, " version ", b.version, " checksum ", checksum(&b)));
    println!("{}", template!("same result: ", a == b));

    let mut history: Vec<State> = Vec::new();
    let mut c = initial(n);
    for action in &actions {
        history.push(c.clone()); // `c` is used below -> COPY (the one deep copy of each step)
        c = reduce(c, action); // MOVE
    }
    let mut versions: i64 = 0;
    let mut totals: i64 = 0;
    for old in &history {
        versions = versions + old.version;
        totals = totals + old.total;
    }
    println!(
        "{}",
        template!(
            "history: ", history.len() as i64, " states, versions ", versions, ", totals ", totals,
            ", first ", history[0].total, ", last ", history[39].total
        )
    );
    println!("{}", template!("current: total ", c.total, " version ", c.version, " same ", c == a));

    let mut log: Vec<State> = Vec::new();
    let mut d = initial(n);
    for action in &actions {
        log.push(d.clone()); // COPY
        apply(&mut d, action);
    }
    println!("{}", template!("log: ", log.len() as i64, " states, same history ", log == history));

    recount(&mut a);
    println!("{}", template!("recount: ", a.total));
}
