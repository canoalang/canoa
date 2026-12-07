// C09a. `addLen(&todos[0], todos.length)`. VAL6 says: compile error in Canoa.
// rustc agrees. Expect: error[E0502]. The Canoa error must offer the fix (`const n = todos.length`).
struct Todo { rank: i64 }
fn add_len(t: &mut Todo, n: i64) { t.rank = t.rank + n; }
fn main() {
    let mut todos = vec![Todo { rank: 0 }, Todo { rank: 0 }];
    add_len(&mut todos[0], todos.len() as i64);
    println!("{}", todos[0].rank);
}
