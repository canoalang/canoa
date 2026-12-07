// C03. "Last use" read as the last place in the text: the push inside the loop moves `a`.
// Expect: error[E0382] (value moved in a previous iteration).
#[derive(Clone)]
struct P { n: i64 }
fn main() {
    let a = P { n: 1 };
    let mut out: Vec<P> = Vec::new();
    for _i in 0..3 {
        out.push(a); // MOVE (the last place where `a` is written in the text)
    }
    out[0].n = 5;
    println!("{}", out[1].n);
}
