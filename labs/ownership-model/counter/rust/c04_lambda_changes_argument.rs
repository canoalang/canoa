// C04. VAL4: "arguments of read-only parameters never copy". VAL7: a lambda passed straight
// to a parameter borrows. The lambda changes the variable that is also an argument.
// Expect: error[E0502].
fn sum_after(xs: &[i64], mut later: impl FnMut()) -> i64 {
    later();
    let mut s = 0;
    for x in xs { s = s + *x; }
    s
}
fn main() {
    let mut list: Vec<i64> = vec![1, 2, 3];
    let r = sum_after(&list, || { list.push(100); });
    println!("{}", r);
}
