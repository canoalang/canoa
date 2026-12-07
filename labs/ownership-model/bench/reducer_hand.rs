// Idiomatic hand-written Rust for the reducer task (the comparison side of the measurements).
#![allow(dead_code)]
use std::rc::Rc;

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
    let items: Vec<Item> =
        (0..n).map(|i| Item { id: i, name: format!("item {i}"), qty: i % 7, tags: vec!["new".into(), "stock".into()] }).collect();
    let total = items.iter().map(|it| it.qty).sum();
    State { items, total, version: 0, meta: Meta { owner: "lab".into(), labels: vec!["a".into(), "b".into()] } }
}

pub fn script(n: i64, count: i64) -> Vec<Action> {
    (0..count)
        .map(|i| {
            let id = (i * 7919) % n;
            if i % 10 == 9 {
                Action::Rename { id, name: format!("renamed {i}") }
            } else if i == 25 {
                Action::Clear
            } else {
                Action::Add { id, amount: i + 1 }
            }
        })
        .collect()
}

/// In place.
pub fn apply(state: &mut State, action: &Action) {
    match action {
        Action::Add { id, amount } => {
            state.items[*id as usize].qty += amount;
            state.total += amount;
        }
        Action::Rename { id, name } => state.items[*id as usize].name.clone_from(name),
        Action::Clear => {
            for it in &mut state.items {
                it.qty = 0;
            }
            state.total = 0;
        }
    }
    state.version += 1;
}

/// The "pure reducer" a Rust developer writes: take the state by value, change it, give it back.
pub fn reduce(mut state: State, action: &Action) -> State {
    apply(&mut state, action);
    state
}

pub fn recount(state: &mut State) {
    state.total = state.items.iter().map(|it| it.qty).sum();
}

pub fn checksum(state: &State) -> i64 {
    let mut sum: i64 = 0;
    for it in &state.items {
        sum = (sum * 31 + it.qty + it.id) % 1_000_000_007;
        if it.name.starts_with("renamed") {
            sum += 1;
        }
    }
    sum + state.total + state.version
}

/// Structural sharing for the history task: what a Rust developer writes when every old state
/// must be kept and a deep clone per step is too slow.
pub mod shared {
    use super::{Action, Item, Meta};
    use std::rc::Rc;

    #[derive(Clone)]
    pub struct State {
        pub items: Vec<Rc<Item>>,
        pub total: i64,
        pub version: i64,
        pub meta: Rc<Meta>,
    }

    pub fn from(state: &super::State) -> State {
        State {
            items: state.items.iter().cloned().map(Rc::new).collect(),
            total: state.total,
            version: state.version,
            meta: Rc::new(state.meta.clone()),
        }
    }

    pub fn reduce(state: &State, action: &Action) -> State {
        let mut items = state.items.clone();
        let mut total = state.total;
        match action {
            Action::Add { id, amount } => {
                let it = &mut items[*id as usize];
                *it = Rc::new(Item { qty: it.qty + amount, ..(**it).clone() });
                total += amount;
            }
            Action::Rename { id, name } => {
                let it = &mut items[*id as usize];
                *it = Rc::new(Item { name: name.clone(), ..(**it).clone() });
            }
            Action::Clear => {
                for it in &mut items {
                    *it = Rc::new(Item { qty: 0, ..(**it).clone() });
                }
                total = 0;
            }
        }
        State { items, total, version: state.version + 1, meta: state.meta.clone() }
    }

    pub fn checksum(state: &State) -> i64 {
        let mut sum: i64 = 0;
        for it in &state.items {
            sum = (sum * 31 + it.qty + it.id) % 1_000_000_007;
            if it.name.starts_with("renamed") {
                sum += 1;
            }
        }
        sum + state.total + state.version
    }
}

#[allow(unused)]
fn _uses(_: Rc<()>) {}
