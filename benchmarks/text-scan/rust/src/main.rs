#![forbid(unsafe_code)]

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=100_000).contains(&n));
    let rows: Vec<String> = (0..3000_i64).map(|i| format!("{i},user{i},{}", i * 37 % 1000)).collect();
    let text = rows.join("\n");
    let mut digest = 0_i64;
    for round in 0..n {
        for line in text.split('\n') {
            let mut fields = line.split(',');
            let id: i64 = fields.next().unwrap().parse().unwrap_or(0);
            let name = fields.next().unwrap();
            let score: i64 = fields.next().unwrap().parse().unwrap_or(0);
            digest = (digest * 31 + id + score + round) % 1_000_000_007;
            if name.starts_with("user1") {
                digest += 1;
            }
        }
    }
    println!("{digest}");
}
