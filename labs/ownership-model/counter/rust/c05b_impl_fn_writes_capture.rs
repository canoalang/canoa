// C05b. TGT3: "`impl Fn` for lambdas that do not escape". A lambda that changes a captured
// `let` is not `Fn`. Expect: error[E0594].
fn each(xs: &[i64], f: impl Fn(i64)) { for x in xs { f(*x); } }
fn main() {
    let mut total: i64 = 0;
    each(&[1, 2, 3], |x| { total = total + x; });
    println!("{}", total);
}
