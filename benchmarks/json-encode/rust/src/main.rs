#![forbid(unsafe_code)]

use serde::Serialize;

#[derive(Serialize)]
struct Rec {
    id: i64,
    name: String,
    score: i64,
    active: bool,
    tags: Vec<String>,
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=1_000_000).contains(&n));
    let recs: Vec<Rec> = (0..n)
        .map(|i| Rec {
            id: i,
            name: if i % 10 == 0 { format!("say \"hi\" {i}") } else { format!("user {i}") },
            score: i * 37 % 1000,
            active: i % 3 == 0,
            tags: vec!["a".into(), format!("t{}", i % 10)],
        })
        .collect();
    let text = serde_json::to_string(&recs).expect("encode");
    println!("{} {}", text.len(), &text[..text.len().min(100)]);
}
