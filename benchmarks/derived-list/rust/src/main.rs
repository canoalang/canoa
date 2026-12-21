#![forbid(unsafe_code)]

struct Item {
    id: i64,
    qty: i64,
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=4_000_000).contains(&n));
    let items: Vec<Item> = (0..n).map(|i| Item { id: i, qty: i * 7 % 100 }).collect();
    let mut digest = 0_i64;
    for round in 0..10 {
        digest += items
            .iter()
            .filter(|it| (it.qty + round) % 3 == 0)
            .map(|it| it.id)
            .sum::<i64>();
    }
    println!("{digest}");
}
