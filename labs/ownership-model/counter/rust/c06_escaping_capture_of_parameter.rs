// C06. VAL5: a parameter is owned only when the body "stores or returns" it. A capture by an
// escaping lambda is not in that list, so `user` is read-only: &User. Expect: a lifetime error.
use std::rc::Rc;
#[derive(Clone)]
struct User { name: String }
fn greeter(user: &User) -> Rc<dyn Fn() -> String> {
    Rc::new(move || format!("hi {}", user.name))
}
fn main() {
    let mut u = User { name: "Ana".to_string() };
    let greet = greeter(&u);
    u.name = "Bia".to_string();
    println!("{}", greet());
}
