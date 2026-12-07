// C19. `const first = todos[0]; todos.push(x); print(first.title)`.
// VAL4: "the source is not changed while that const lives". If "the source" is the element
// `todos[0]`, a push does not change it: alias. Expect: error[E0502].
// If "the source" is the array, it is changed: copy. Two readings, two programs.
struct Todo { title: String }
fn main() {
    let mut todos = vec![Todo { title: "a".to_string() }];
    let first = &todos[0]; // ALIAS (reading: the element is not changed)
    todos.push(Todo { title: "b".to_string() });
    println!("{}", first.title);
}
