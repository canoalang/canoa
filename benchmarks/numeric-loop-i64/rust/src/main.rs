#![forbid(unsafe_code)]

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!(n <= 10_000_000);
    let mut value = 0_i64;
    let mut hash = -3750763034362895579_i64;
    for _ in 0..n {
        hash = (hash ^ value).wrapping_mul(1099511628211);
        value = value.wrapping_add(1);
    }
    println!("{hash}");
}
