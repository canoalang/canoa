#![forbid(unsafe_code)]

use std::rc::Rc;

// Old states stay alive, so the records are shared between them with `Rc`.
struct Item {
    id: i64,
    name: String,
    qty: i64,
    #[allow(dead_code)]
    tags: Vec<String>,
}

#[allow(dead_code)]
#[derive(Clone)]
struct Meta {
    owner: String,
    labels: Vec<String>,
}

struct State {
    items: Vec<Rc<Item>>,
    total: i64,
    version: i64,
    meta: Meta,
}

enum Action {
    Add { id: i64, amount: i64 },
    Rename { id: i64, name: String },
    Clear,
}

fn initial() -> State {
    let mut items = Vec::with_capacity(500);
    let mut total = 0;
    for i in 0..500 {
        let qty = i % 7;
        items.push(Rc::new(Item {
            id: i,
            name: format!("item {i}"),
            qty,
            tags: vec!["new".into(), "stock".into()],
        }));
        total += qty;
    }
    let meta = Meta { owner: "bench".into(), labels: vec!["a".into(), "b".into()] };
    State { items, total, version: 0, meta }
}

fn action(i: i64) -> Action {
    let id = i * 7919 % 500;
    if i % 200 == 199 {
        Action::Clear
    } else if i % 10 == 9 {
        Action::Rename { id, name: format!("renamed {i}") }
    } else {
        Action::Add { id, amount: i % 13 + 1 }
    }
}

fn reduce(state: &State, action: Action) -> State {
    let version = state.version + 1;
    let meta = state.meta.clone();
    match action {
        Action::Add { id, amount } => {
            let items = state
                .items
                .iter()
                .map(|it| {
                    if it.id == id {
                        Rc::new(Item { id: it.id, name: it.name.clone(), qty: it.qty + amount, tags: it.tags.clone() })
                    } else {
                        Rc::clone(it)
                    }
                })
                .collect();
            State { items, total: state.total + amount, version, meta }
        }
        Action::Rename { id, name } => {
            let items = state
                .items
                .iter()
                .map(|it| {
                    if it.id == id {
                        Rc::new(Item { id: it.id, name: name.clone(), qty: it.qty, tags: it.tags.clone() })
                    } else {
                        Rc::clone(it)
                    }
                })
                .collect();
            State { items, total: state.total, version, meta }
        }
        Action::Clear => {
            let items = state
                .items
                .iter()
                .map(|it| Rc::new(Item { id: it.id, name: it.name.clone(), qty: 0, tags: it.tags.clone() }))
                .collect();
            State { items, total: 0, version, meta }
        }
    }
}

fn checksum(state: &State) -> i64 {
    let mut sum = 0;
    for it in &state.items {
        sum = (sum * 31 + it.qty + it.id) % 1_000_000_007;
        if it.name.starts_with("renamed") {
            sum += 1;
        }
    }
    sum + state.total + state.version
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=10_000).contains(&n));
    let mut state = Rc::new(initial());
    let mut history: Vec<Rc<State>> = Vec::new();
    for i in 0..n {
        let next = Rc::new(reduce(&state, action(i)));
        history.push(std::mem::replace(&mut state, next));
    }
    let versions: i64 = history.iter().map(|old| old.version).sum();
    let totals: i64 = history.iter().map(|old| old.total).sum();
    println!("{} {} {versions} {totals}", checksum(&state), history.len());
}
