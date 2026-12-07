// C05a. VAL7: both lambdas are passed straight to a parameter that only calls them, so both
// borrow. One writes `n`, one reads it. Expect: error[E0502].
fn both(mut f: impl FnMut(), g: impl Fn() -> i64) -> i64 { f(); g() }
fn main() {
    let mut n: i64 = 0;
    println!("{}", both(|| { n = n + 1; }, || n));
}
