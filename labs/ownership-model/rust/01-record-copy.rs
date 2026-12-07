// Hand-written as the Rust emitter would print 01-record-copy.canoa (draft 1: VAL3..VAL8, TGT3).
// Every store has a comment: MOVE, ALIAS or COPY, and the reason.
#![forbid(unsafe_code)]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;

#[derive(Clone, Debug, PartialEq)]
struct Address {
    city: String,
    zip: String,
}

#[derive(Clone, Debug, PartialEq)]
struct User {
    name: String,
    age: i64,
    address: Address,
    tags: Vec<String>,
}

// u: read-only (the body only reads it) -> &User
fn show(u: &User) -> String {
    // template -> one String with push_str (STR4)
    let mut t = String::new();
    t.push_str(&u.name);
    t.push_str(" ");
    push_int(&mut t, u.age);
    t.push_str(" ");
    t.push_str(&u.address.city);
    t.push_str(" [");
    t.push_str(&u.tags.join(","));
    t.push_str("]");
    t // return: a temporary -> MOVE
}

// u: owned (the body stores it: `let v = u`) -> User
fn older(u: User) -> User {
    let mut v = u; // binding: `u` is a local at its last use -> MOVE
    v.age = v.age + 1;
    v.address.city = "Porto".to_string(); // assignment: a temporary -> MOVE
    v.tags.push("older".to_string()); // owned parameter of push: a temporary -> MOVE
    v // return: a local at its last use -> MOVE
}

fn main() {
    // binding: a literal is a temporary -> MOVE (every field too)
    let mut a = User {
        name: "Ana".to_string(),
        age: 30,
        address: Address { city: "Lisboa".to_string(), zip: "1000".to_string() },
        tags: vec!["admin".to_string()],
    };
    // binding to a `const`: `a` is changed while `b` lives -> COPY
    let b = a.clone();
    a.age = 31;
    a.address.city = "Faro".to_string(); // temporary -> MOVE
    a.tags.push("dev".to_string()); // temporary -> MOVE
    // owned parameter: `a` is read again below, so it is not the last use -> COPY
    // binding `c`: the call result is a temporary -> MOVE
    let c = older(a.clone());
    println!("{}", show(&a)); // read-only argument -> no copy
    println!("{}", show(&b));
    println!("{}", show(&c));
}
