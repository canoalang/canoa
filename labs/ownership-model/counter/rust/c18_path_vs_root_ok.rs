// C18. Things that VAL4 / VAL6 by the letter copy or reject ("same root", "same variable"), and
// that rustc accepts because the places are disjoint. Expect: compiles, prints "6 3 7 2 1".
struct Item { qty: i64 }
struct State { items: Vec<Item>, total: i64, name: String }
fn bump(n: &mut i64, by: i64) { *n = *n + by; }
fn swap_parts(a: &mut i64, b: &mut i64) { let t = *a; *a = *b; *b = t; }
struct Pair { x: i64, y: i64 }
fn recount(state: &mut State) {
    state.total = 0;
    for it in &state.items { state.total = state.total + it.qty; } // no copy of `items`
}
fn main() {
    let mut state = State { items: vec![Item { qty: 1 }, Item { qty: 2 }, Item { qty: 3 }], total: 0, name: "s".to_string() };
    recount(&mut state);
    let name = &state.name;                              // a view of one field
    bump(&mut state.total, state.items.len() as i64);    // `&` to one field, read of another: accepted
    state.items.push(Item { qty: 9 });                   // change of another field while `name` lives
    let mut p = Pair { x: 1, y: 2 };
    swap_parts(&mut p.x, &mut p.y);                      // two `&` arguments, same variable, disjoint fields
    println!("{} {} {} {} {}", state.total - 3, state.items.len() - 1, name.len() + 6, p.x, p.y);
}
