#![forbid(unsafe_code)]

struct Item {
    id: i64,
    name: String,
    qty: i64,
    #[allow(dead_code)]
    tags: Vec<String>,
}

struct Meta {
    #[allow(dead_code)]
    owner: String,
    #[allow(dead_code)]
    labels: Vec<String>,
}

struct State {
    items: Vec<Item>,
    total: i64,
    version: i64,
    #[allow(dead_code)]
    meta: Meta,
}

enum Action {
    Add { id: usize, amount: i64 },
    Rename { id: usize, name: String },
    Clear,
}

fn initial() -> State {
    let mut items = Vec::with_capacity(10000);
    let mut total = 0;
    for i in 0..10000 {
        let qty = i % 7;
        items.push(Item {
            id: i,
            name: format!("item {i}"),
            qty,
            tags: vec!["new".into(), "stock".into()],
        });
        total += qty;
    }
    let meta = Meta { owner: "bench".into(), labels: vec!["a".into(), "b".into()] };
    State { items, total, version: 0, meta }
}

fn action(i: i64) -> Action {
    let id = (i * 7919 % 10000) as usize;
    if i % 2000 == 1999 {
        Action::Clear
    } else if i % 10 == 9 {
        Action::Rename { id, name: format!("renamed {i}") }
    } else {
        Action::Add { id, amount: i % 13 + 1 }
    }
}

fn apply(state: &mut State, action: Action) {
    match action {
        Action::Add { id, amount } => {
            state.items[id].qty += amount;
            state.total += amount;
        }
        Action::Rename { id, name } => state.items[id].name = name,
        Action::Clear => {
            for it in &mut state.items {
                it.qty = 0;
            }
            state.total = 0;
        }
    }
    state.version += 1;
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
    assert!((0..=10_000_000).contains(&n));
    let mut state = initial();
    for i in 0..n {
        apply(&mut state, action(i));
    }
    println!("{}", checksum(&state));
}
