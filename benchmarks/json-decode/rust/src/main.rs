#![forbid(unsafe_code)]

use serde::Deserialize;
use std::fmt::Write;

#[derive(Deserialize)]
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
    let mut text = String::from("[");
    for i in 0..n {
        if i > 0 {
            text.push(',');
        }
        let name = if i % 10 == 0 { format!("say \\\"hi\\\" {i}") } else { format!("user {i}") };
        write!(
            text,
            "{{\"id\":{i},\"name\":\"{name}\",\"score\":{},\"active\":{},\"tags\":[\"a\",\"t{}\"]}}",
            i * 37 % 1000,
            i % 3 == 0,
            i % 10
        )
        .unwrap();
    }
    text.push(']');
    let recs: Vec<Rec> = serde_json::from_str(&text).expect("decode");
    let mut digest = 0_i64;
    for rec in &recs {
        digest = (digest * 31 + rec.id + rec.score + rec.tags.len() as i64) % 1_000_000_007;
        if rec.active {
            digest += 1;
        }
        if rec.name.starts_with("say") {
            digest += 2;
        }
    }
    println!("{} {digest}", recs.len());
}
