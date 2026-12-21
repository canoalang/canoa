#![forbid(unsafe_code)]

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!(n <= 100_000_000);
    let mut value = 0_i64;
    let mut hash = 7_i64;
    for _ in 0..n {
        hash = (hash * 31 + value) % 1_000_000_007;
        value += 1;
    }
    println!("{hash}");
}
