#![forbid(unsafe_code)]

use std::collections::HashMap;

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=10_000_000).contains(&n));
    let mut counts: HashMap<String, i64> = HashMap::new();
    let mut hits = 0_i64;
    for i in 0..n {
        *counts.entry(format!("w{}", i * 7919 % 127)).or_insert(0) += 1;
        hits += counts.get(format!("w{}", i * 31 % 181).as_str()).copied().unwrap_or(0);
    }
    println!("{} {hits}", counts.len());
}
