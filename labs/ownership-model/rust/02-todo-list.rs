// Hand-written as the Rust emitter would print 02-todo-list.canoa (draft 1: VAL3..VAL8, TGT3).
#![forbid(unsafe_code)]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;

#[derive(Clone, Debug, PartialEq)]
struct Todo {
    id: i64,
    title: String,
    done: bool,
}

impl Todo {
    // self: read-only -> &self
    fn label(&self) -> String {
        // binding: the conditional is a temporary -> MOVE. A `string` binding is a `String`:
        // FINDING F2-1: one allocation for a text that is a literal on both sides.
        let mark = if self.done { "[x]".to_string() } else { "[ ]".to_string() };
        let mut t = String::new();
        t.push_str(&mark);
        t.push_str(" ");
        push_int(&mut t, self.id);
        t.push_str(". ");
        t.push_str(&self.title);
        t // return: temporary -> MOVE
    }

    // &self -> &mut self
    fn toggle(&mut self) {
        self.done = !self.done;
    }
}

// &todos -> &mut Vec<Todo>; &nextId -> &mut i64; title: owned (the body stores it in a literal)
fn add(todos: &mut Vec<Todo>, next_id: &mut i64, title: String) {
    // owned parameter of push: a literal is a temporary -> MOVE
    // field `title`: `title` is a local at its last use -> MOVE
    todos.push(Todo { id: *next_id, title: title, done: false });
    *next_id = *next_id + 1;
}

fn complete(t: &mut Todo) {
    t.done = true;
}

// title: owned (the body stores it with an assignment)
fn rename(t: &mut Todo, title: String) {
    t.title = title; // assignment: local at its last use -> MOVE
}

fn main() {
    let mut todos: Vec<Todo> = Vec::new();
    let mut next_id: i64 = 1;
    // owned parameter `title`: a literal is a temporary -> MOVE
    add(&mut todos, &mut next_id, "write spec".to_string());
    add(&mut todos, &mut next_id, "build lab".to_string());
    add(&mut todos, &mut next_id, "measure".to_string());
    add(&mut todos, &mut next_id, "ship".to_string());

    complete(&mut todos[0]); // `&` argument with an index
    todos[1].toggle(); // `&self` method on an element
    rename(&mut todos[3], "ship it".to_string());

    // for (&t of todos) -> iter_mut
    for t in todos.iter_mut() {
        t.title = t.title.to_uppercase(); // assignment: temporary -> MOVE
    }

    // binding to a `const` that is only read; `todos` is not changed while `first` lives -> ALIAS
    let first = &todos[0];
    println!("{}", first.label());

    // filter: the result is owned by the caller (VAL5), so every kept element -> COPY
    // binding `open`: temporary -> MOVE
    let open: Vec<Todo> = todos.iter().filter(|t| !t.done).cloned().collect();
    // the lambda returns a part of its read-only parameter -> COPY (a String clone)
    let titles: Vec<String> = open.iter().map(|t| t.title.clone()).collect();
    println!("{}", titles.join(", "));

    // FINDING F2-2: by the letter the temporary array owns copies of the elements, only to be counted.
    let done_count = todos.iter().filter(|t| t.done).cloned().collect::<Vec<Todo>>().len() as i64;
    let mut t0 = String::new();
    push_int(&mut t0, done_count);
    t0.push_str(" of ");
    push_int(&mut t0, todos.len() as i64);
    t0.push_str(" done");
    println!("{}", t0);

    // binding to a `let` -> COPY
    let mut copy = todos[2].clone();
    copy.toggle();
    println!("{}", copy.label());

    // for (const t of todos): a read -> no copy
    for t in &todos {
        println!("{}", t.label());
    }

    let mut scores: Vec<i64> = vec![1, 2, 3];
    for s in scores.iter_mut() {
        *s = *s * 2;
    }
    let mut t1 = String::new();
    t1.push_str(&scores.iter().map(|v| v.to_string()).collect::<Vec<String>>().join(","));
    t1.push_str(" next ");
    push_int(&mut t1, next_id);
    println!("{}", t1);
}
