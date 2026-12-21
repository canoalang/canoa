#![forbid(unsafe_code)]

struct Item {
    id: i64,
    #[allow(dead_code)]
    name: String,
    qty: i64,
    #[allow(dead_code)]
    tags: Vec<String>,
}

struct State {
    items: Vec<Item>,
    owner: String,
    labels: Vec<String>,
}

// The view borrows the parts of the state.
struct View<'a> {
    owner: &'a str,
    labels: &'a [String],
    count: usize,
    first: &'a Item,
}

fn view_of(state: &State, i: usize) -> View<'_> {
    View {
        owner: &state.owner,
        labels: &state.labels,
        count: state.items.len(),
        first: &state.items[i % state.items.len()],
    }
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!(n <= 10_000_000);
    let items = (0..10)
        .map(|i| Item { id: i, name: format!("item {i}"), qty: i % 7, tags: vec!["new".into(), "stock".into()] })
        .collect();
    let labels = (0..10).map(|j| format!("label {j}")).collect();
    let state = State { items, owner: "bench".into(), labels };
    let mut digest = 0_i64;
    for i in 0..n {
        let view = view_of(&state, i);
        digest = (digest * 31
            + view.labels.len() as i64
            + view.count as i64
            + view.first.qty
            + view.first.id
            + view.owner.len() as i64)
            % 1_000_000_007;
    }
    println!("{digest}");
}
