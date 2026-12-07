// C02. VAL4 by the letter: `t` is "a local at its last use", so `out.push(t)` moves.
// `t` is a view of an element. Expect: error[E0507].
#[derive(Clone)]
struct Todo { title: String, done: bool }
fn collect(todos: &[Todo]) -> Vec<Todo> {
    let mut out: Vec<Todo> = Vec::new();
    for t in todos {
        out.push(*t); // MOVE of a view
    }
    out
}
fn main() {
    let todos = vec![Todo { title: "a".to_string(), done: false }];
    let mut picked = collect(&todos);
    picked[0].done = true;
    println!("{} {}", todos[0].done, todos[0].title);
}
