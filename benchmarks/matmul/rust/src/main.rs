#![forbid(unsafe_code)]

const SIZE: usize = 160;

fn matmul(a: &[f64], b: &[f64], c: &mut [f64], n: usize) {
    for (a_row, c_row) in a.chunks_exact(n).zip(c.chunks_exact_mut(n)) {
        for (&aik, b_row) in a_row.iter().zip(b.chunks_exact(n)) {
            for (cj, &bj) in c_row.iter_mut().zip(b_row) {
                *cj += aik * bj;
            }
        }
    }
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!(n <= 10_000);
    let mut a = vec![0.0; SIZE * SIZE];
    let mut b = vec![0.0; SIZE * SIZE];
    for i in 0..SIZE {
        for j in 0..SIZE {
            a[i * SIZE + j] = ((i * 3 + j * 7) % 10) as f64;
            b[i * SIZE + j] = ((i * 5 + j * 2) % 10) as f64;
        }
    }
    let mut digest = 0_i64;
    for round in 0..n {
        let mut c = vec![0.0; SIZE * SIZE];
        matmul(&a, &b, &mut c, SIZE);
        let total: f64 = c.iter().sum();
        digest += total.floor() as i64;
        a[round * 17 % (SIZE * SIZE)] = (c[round * 131 % (SIZE * SIZE)].floor() as i64 % 10) as f64;
    }
    println!("{digest}");
}
