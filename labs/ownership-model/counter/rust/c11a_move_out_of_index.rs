// C11a. `return xs[0]` where `xs` is an owner at its last use. If a part of a dead local can
// move, the emitter prints a move out of an index. Expect: error[E0507].
#[derive(Clone)]
struct Todo { title: String }
fn load() -> Vec<Todo> { vec![Todo { title: "a".to_string() }] }
fn take_first() -> Todo {
    let xs = load();
    xs[0] // MOVE of a part of a local at its last use
}
fn main() { println!("{}", take_first().title); }
