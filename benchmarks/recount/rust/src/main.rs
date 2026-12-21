#![forbid(unsafe_code)]

struct Item {
    #[allow(dead_code)]
    id: i64,
    qty: i64,
}

struct State {
    items: Vec<Item>,
    total: i64,
}

fn recount(state: &mut State) {
    state.total = 0;
    for it in &state.items {
        state.total += it.qty;
    }
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=1_000_000).contains(&n));
    let items = (0..10000).map(|i| Item { id: i, qty: i % 7 }).collect();
    let mut state = State { items, total: 0 };
    let mut digest = 0_i64;
    for round in 0..n {
        state.items[(round * 7919 % 10000) as usize].qty += round % 5 + 1;
        recount(&mut state);
        digest = (digest * 31 + state.total) % 1_000_000_007;
    }
    println!("{digest} {}", state.total);
}
