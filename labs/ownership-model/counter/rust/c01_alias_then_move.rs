// C01. VAL4 by the letter: `const b = a` is an alias (b is only read, `a` is never changed);
// `let c = a` is the last use of `a`, so it moves. Expect: error[E0505].
#[derive(Clone)]
struct P { n: i64, tags: Vec<String> }
fn main() {
    let a = P { n: 1, tags: vec!["x".to_string()] };
    let b = &a;        // ALIAS
    let mut c = a;     // MOVE (last use of `a`)
    c.n = 99;
    c.tags.push("y".to_string());
    println!("{} {}", b.n, b.tags.len());
}
