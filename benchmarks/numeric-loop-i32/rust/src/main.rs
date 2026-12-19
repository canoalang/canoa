#![forbid(unsafe_code)]

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!(n <= 100_000_000);
    let mut value = 0_i32;
    let mut hash = -2128831035_i32;
    for _ in 0..n {
        hash = (hash ^ value).wrapping_mul(16777619);
        value = value.wrapping_add(1);
    }
    println!("{hash}");
}
