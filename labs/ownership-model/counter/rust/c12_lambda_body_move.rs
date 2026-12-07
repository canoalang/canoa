// C12. The last place where `a` is written in the text is inside a lambda that runs many times.
// Expect: error[E0507] (cannot move out of a captured variable).
#[derive(Clone)]
struct P { n: i64 }
fn main() {
    let a = P { n: 1 };
    let mut out: Vec<P> = Vec::new();
    [1, 2, 3].iter().for_each(|_x| { out.push(a); }); // MOVE (last use in the text)
    out[0].n = 5;
    println!("{}", out[1].n);
}
