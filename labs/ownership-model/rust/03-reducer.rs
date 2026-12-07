// Hand-written as the Rust emitter would print 03-reducer.canoa (draft 1 read by the letter).
// Reading used here ("A"): a parameter is owned only when the body stores or returns the whole
// parameter. A spread `{ ...state }` stores parts of it, so `state` stays read-only.
#![forbid(unsafe_code)]
#![allow(dead_code)]
#[macro_use]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub qty: i64,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub owner: String,
    pub labels: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub items: Vec<Item>,
    pub total: i64,
    pub version: i64,
    pub meta: Meta,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Add { id: i64, amount: i64 },
    Rename { id: i64, name: String },
    Clear,
}

pub fn initial(n: i64) -> State {
    let mut items: Vec<Item> = Vec::new();
    let mut total: i64 = 0;
    for i in 0..n {
        let qty = i % 7;
        // owned parameter of push: a literal is a temporary -> MOVE. Its fields are temporaries -> MOVE
        items.push(Item {
            id: i,
            name: template!("item ", i),
            qty: qty,
            tags: vec!["new".to_string(), "stock".to_string()],
        });
        total = total + qty;
    }
    // return: a literal -> MOVE. Field `items`: a local at its last use -> MOVE
    State {
        items: items,
        total: total,
        version: 0,
        meta: Meta { owner: "lab".to_string(), labels: vec!["a".to_string(), "b".to_string()] },
    }
}

pub fn script(n: i64, count: i64) -> Vec<Action> {
    let mut out: Vec<Action> = Vec::new();
    for i in 0..count {
        let id = (i * 7919) % n;
        if i % 10 == 9 {
            out.push(Action::Rename { id: id, name: template!("renamed ", i) }); // temporaries -> MOVE
        } else if i == 25 {
            out.push(Action::Clear);
        } else {
            out.push(Action::Add { id: id, amount: i + 1 });
        }
    }
    out // return: a local at its last use -> MOVE
}

// Style 1. &state -> &mut State. action: read-only (the body stores a part of it, not the whole).
pub fn apply(state: &mut State, action: &Action) {
    match action {
        Action::Add { id, amount } => {
            let (id, amount) = (*id, *amount);
            state.items[id as usize].qty = state.items[id as usize].qty + amount;
            state.total = state.total + amount;
        }
        Action::Rename { id, name } => {
            // assignment: `name` is a view of a part of a read-only parameter -> COPY
            state.items[*id as usize].name = name.clone();
        }
        Action::Clear => {
            for it in state.items.iter_mut() {
                it.qty = 0;
            }
            state.total = 0;
        }
    }
    state.version = state.version + 1;
}

// Style 2. state: read-only (reading A). The result is owned by the caller.
pub fn reduce(state: &State, action: &Action) -> State {
    match action {
        Action::Add { id, amount } => {
            let (id, amount) = (*id, *amount);
            // return: a literal -> MOVE
            State {
                // `...state` gives `meta`: a part of a read-only parameter -> COPY
                meta: state.meta.clone(),
                // map: the lambda parameter is read-only (function-value convention, VAL5).
                // `{ ...it, qty }`: `name` and `tags` are parts of a read-only parameter -> COPY
                // `: it`: return of a read-only parameter -> COPY
                items: state
                    .items
                    .iter()
                    .map(|it| {
                        if it.id == id {
                            Item { id: it.id, name: it.name.clone(), qty: it.qty + amount, tags: it.tags.clone() }
                        } else {
                            it.clone()
                        }
                    })
                    .collect(),
                total: state.total + amount,
                version: state.version + 1,
            }
        }
        Action::Rename { id, name } => {
            let id = *id;
            State {
                meta: state.meta.clone(), // COPY (part of a read-only parameter)
                total: state.total,
                items: state
                    .items
                    .iter()
                    .map(|it| {
                        if it.id == id {
                            // `name: name`: a captured view of a part of a read-only parameter -> COPY
                            Item { id: it.id, name: name.clone(), qty: it.qty, tags: it.tags.clone() }
                        } else {
                            it.clone() // COPY
                        }
                    })
                    .collect(),
                version: state.version + 1,
            }
        }
        Action::Clear => State {
            meta: state.meta.clone(), // COPY
            items: state
                .items
                .iter()
                .map(|it| Item { id: it.id, name: it.name.clone(), qty: 0, tags: it.tags.clone() }) // COPY of name, tags
                .collect(),
            total: 0,
            version: state.version + 1,
        },
    }
}

pub fn recount(state: &mut State) {
    state.total = 0;
    // VAL4: "a loop over a place whose root the body changes works on a copy taken before".
    // The place is `state.items`, its root is `state`, the body changes `state.total` -> COPY of the array.
    // FINDING F3-1: rustc accepts the loop without this copy (the two fields are disjoint).
    let items_copy = state.items.clone();
    for it in &items_copy {
        state.total = state.total + it.qty;
    }
}

pub fn checksum(state: &State) -> i64 {
    let mut sum: i64 = 0;
    for it in &state.items {
        sum = (sum * 31 + it.qty + it.id) % 1000000007;
        if it.name.starts_with("renamed") {
            sum = sum + 1;
        }
    }
    sum + state.total + state.version
}

pub fn main() {
    let n: i64 = 10000;
    let actions = script(n, 40); // binding: temporary -> MOVE

    let mut a = initial(n);
    for action in &actions {
        apply(&mut a, action); // read-only argument: no copy
    }
    println!("{}", template!("in place:  total ", a.total, " version ", a.version, " checksum ", checksum(&a)));

    let mut b = initial(n);
    for action in &actions {
        // read-only arguments: no copy. Assignment: temporary -> MOVE.
        // The copy of the 10,000 items happens inside `reduce` (see there).
        b = reduce(&b, action);
    }
    println!("{}", template!("immutable: total ", b.total, " version ", b.version, " checksum ", checksum(&b)));
    println!("{}", template!("same result: ", a == b));

    let mut history: Vec<State> = Vec::new();
    let mut c = initial(n);
    for action in &actions {
        history.push(c.clone()); // owned parameter of push: `c` is read below -> COPY
        c = reduce(&c, action);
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
        log.push(d.clone()); // owned parameter of push: `d` is changed below -> COPY
        apply(&mut d, action);
    }
    println!("{}", template!("log: ", log.len() as i64, " states, same history ", log == history));

    recount(&mut a);
    println!("{}", template!("recount: ", a.total));
}
