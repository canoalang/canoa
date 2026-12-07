// C11c. `fn take(&s: State): Item[] { const items = s.items; s.items = []; return items }`.
// By liveness `s.items` is dead after the read (it is assigned next), so it moves.
// Expect: error[E0507] (behind a mutable reference).
struct State { items: Vec<String> }
fn take(s: &mut State) -> Vec<String> {
    let items = s.items; // MOVE
    s.items = Vec::new();
    items
}
fn main() {
    let mut s = State { items: vec!["a".to_string()] };
    println!("{} {}", take(&mut s).len(), s.items.len());
}
