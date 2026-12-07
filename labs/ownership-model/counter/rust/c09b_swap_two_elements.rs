// C09b. `swap(&xs[i], &xs[j])`. VAL6 says: compile error in Canoa. Expect: error[E0499].
// A TypeScript developer needs `xs.swap(i, j)` in the prelude, and the error must name it.
fn swap(a: &mut i64, b: &mut i64) { let t = *a; *a = *b; *b = t; }
fn main() {
    let mut xs: Vec<i64> = vec![1, 2, 3];
    swap(&mut xs[0], &mut xs[2]);
    println!("{:?}", xs);
}
