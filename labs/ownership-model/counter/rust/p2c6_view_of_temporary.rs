// P2-C6. A projection of a temporary. Section 4.4 defines place(e) for `e[i]`, `e.first()`, `e.f`, and says that
// "every other expression is a temporary". It does not say what `makeList().first()` or `makeList()[1]` is.
// Reading 1: a place -> `const first = makeList().first()!` is a Candidate and becomes a view.
// Reading 2: a temporary -> the store is a Move.
// This file prints both readings. Expected: rustc rejects both lines (E0716, E0507).
// (`&make_list()[0]` alone is accepted: Rust extends the life of the temporary for an index, not for a method.)
// TypeScript, Kotlin and Swift accept every reading.
// Fix: a projection of a temporary is a temporary and the binding is an Owner. A Field or Payload step moves
// the part out. An Index or Entry step needs a consuming form of the prelude, or one copy of the part.
#[derive(Debug, Clone)]
struct Item { name: String }
fn make_list() -> Vec<Item> { vec![Item { name: "a".to_string() }, Item { name: "b".to_string() }] }

fn main() {
    // const first = makeList().first()!; print(first.name)
    let first = make_list().first().unwrap(); // reading 1: a view of a temporary that dies at the end of the statement
    println!("{}", first.name);
    let second = make_list()[1]; // reading 2: a move out of an index
    println!("{}", second.name);
}
