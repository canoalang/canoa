#![forbid(unsafe_code)]

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!(n <= 100_000_000);
    let mut value = 0.0_f64;
    let mut sum = 0.0_f64;
    for _ in 0..n {
        sum += value;
        value += 1.0;
    }
    println!("{sum:.0}");
}
