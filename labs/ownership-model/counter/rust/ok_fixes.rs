// Every counter-example with its fix, as the refined rules print it (README, section 4).
// Expect: compiles; every line ends with "ok".
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone)]
struct P { n: i64, tags: Vec<String> }
#[derive(Clone)]
struct Todo { title: String, done: bool }
#[derive(Clone)]
struct User { name: String }
struct State { items: Vec<String> }

// C01: a view keeps its source alive, so `let c = a` is not the last use of `a` -> COPY
fn c01() -> String {
    let a = P { n: 1, tags: vec!["x".into()] };
    let b = &a;
    let mut c = a.clone();
    c.n = 99;
    c.tags.push("y".into());
    format!("{} {}", b.n, b.tags.len())
}
// C02: a view is never the source of a move -> COPY
fn collect(todos: &[Todo]) -> Vec<Todo> {
    let mut out = Vec::new();
    for t in todos { out.push(t.clone()); }
    out
}
fn c02() -> String {
    let todos = vec![Todo { title: "a".into(), done: false }];
    let mut picked = collect(&todos);
    picked[0].done = true;
    format!("{}", todos[0].done)
}
// C03: last use by liveness: `a` is live at the back edge of the loop -> COPY
fn c03() -> String {
    let a = P { n: 1, tags: vec![] };
    let mut out: Vec<P> = Vec::new();
    for _ in 0..3 { out.push(a.clone()); }
    out[0].n = 5;
    format!("{}", out[1].n)
}
// C04: a read-only argument whose variable a lambda argument of the same call changes -> COPY of the argument
fn sum_after(xs: &[i64], mut later: impl FnMut()) -> i64 { later(); xs.iter().sum() }
fn c04() -> String {
    let mut list: Vec<i64> = vec![1, 2, 3];
    let arg0 = list.clone();
    let r = sum_after(&arg0, || { list.push(100); });
    format!("{} {}", r, list.len())
}
// C05: a `let` written by one lambda argument and used by another argument of the same call
//      -> a cell on the stack (no Rc). A function parameter that is only called is `FnMut`.
fn both(mut f: impl FnMut(), mut g: impl FnMut() -> i64) -> i64 { f(); g() }
fn each(xs: &[i64], mut f: impl FnMut(i64)) { for x in xs { f(*x); } }
fn c05() -> String {
    let n = Cell::new(0i64);
    let r = both(|| { n.set(n.get() + 1); }, || n.get());
    let mut total = 0i64;
    each(&[1, 2, 3], |x| { total = total + x; });
    format!("{} {}", r, total)
}
// C06: a capture by an escaping lambda is a store: the parameter is owned, the caller copies
fn greeter(user: User) -> Rc<dyn Fn() -> String> { Rc::new(move || format!("hi {}", user.name)) }
fn c06() -> String {
    let mut u = User { name: "Ana".into() };
    let greet = greeter(u.clone());
    u.name = "Bia".into();
    format!("{} / {}", greet(), u.name)
}
// C07: a named function with an owned parameter, used as a value, gets an adapter that copies
thread_local! { static SAVED: RefCell<Vec<Todo>> = RefCell::new(Vec::new()); }
fn keep(t: Todo) { SAVED.with_borrow_mut(|s| s.push(t)); }
fn each_todo(xs: &[Todo], mut f: impl FnMut(&Todo)) { for x in xs { f(x); } }
fn c07() -> String {
    let mut todos = vec![Todo { title: "a".into(), done: false }];
    each_todo(&todos, |t| keep(t.clone()));
    todos[0].done = true;
    SAVED.with_borrow(|s| format!("{}", s[0].done))
}
// C09c: a top-level `let` passed with `&` to a function that also uses it by name: copy in, copy out.
thread_local! { static TALLY: RefCell<i64> = RefCell::new(0); }
fn bump_twice(n: &mut i64) { *n = *n + 1; TALLY.with_borrow_mut(|c| *c = *c + 10); }
fn c09c() -> String {
    let mut t = TALLY.with_borrow(|c| *c);     // copy in: no borrow is open during the call
    bump_twice(&mut t);
    TALLY.with_borrow_mut(|c| *c = t);         // copy out
    TALLY.with_borrow(|c| format!("{}", *c))
}
// C11a: an index step is never a move path -> COPY
fn c11a() -> String {
    let xs = vec![Todo { title: "a".into(), done: false }];
    let first = xs[0].clone();
    first.title
}
// C11c: nothing moves out of an `&` parameter -> COPY. The prelude `take(&place)` gives the move.
fn take_copy(s: &mut State) -> Vec<String> { let items = s.items.clone(); s.items = Vec::new(); items }
fn take_prelude(s: &mut State) -> Vec<String> { std::mem::take(&mut s.items) }
fn c11c() -> String {
    let mut s = State { items: vec!["a".into()] };
    let a = take_copy(&mut s).len();
    let mut s2 = State { items: vec!["a".into()] };
    let b = take_prelude(&mut s2).len();
    format!("{} {} {} {}", a, s.items.len(), b, s2.items.len())
}
// C12: a use inside a lambda body is never a last use -> COPY
fn c12() -> String {
    let a = P { n: 1, tags: vec![] };
    let mut out: Vec<P> = Vec::new();
    [1, 2, 3].iter().for_each(|_| { out.push(a.clone()); });
    out[0].n = 5;
    format!("{}", out[1].n)
}
// C14: a loop over a top-level `let` while a call (also through a function value) may change it -> a copy before
thread_local! { static QUEUE: RefCell<Vec<i64>> = RefCell::new(Vec::new()); }
fn enqueue(id: i64) { QUEUE.with_borrow_mut(|q| q.push(id)); }
fn each_job(mut f: impl FnMut(i64)) {
    let snapshot = QUEUE.with_borrow(|q| q.clone());
    for job in &snapshot { f(*job); }
}
fn c14() -> String {
    enqueue(1);
    each_job(|job| { if job < 3 { enqueue(job + 10); } });
    QUEUE.with_borrow(|q| format!("{:?}", q))
}
// C19: an index step overlaps every change of the array -> COPY
fn c19() -> String {
    let mut todos = vec![Todo { title: "a".into(), done: false }];
    let first = todos[0].clone();
    todos.push(Todo { title: "b".into(), done: false });
    let i = 0;
    todos[i].done = true;
    format!("{} {}", first.title, first.done)
}
// C09: `&` arguments with index expressions. The values of the other arguments are evaluated
//      first, then the `&` access starts. A read-only argument that overlaps the `&` place is a COPY.
struct Rank { rank: i64, tags: Vec<String> }
fn add_len(t: &mut Rank, n: i64) { t.rank = t.rank + n; }
fn merge(into: &mut Vec<i64>, from: &[i64]) { for x in from { into.push(*x); } }
fn bump(n: &mut i64) { *n = *n + 1; }
struct Stock { items: Vec<i64>, total: i64 }
fn c09() -> String {
    let mut todos = vec![Rank { rank: 0, tags: vec![] }, Rank { rank: 0, tags: vec![] }];
    let n = todos.len() as i64;                 // `addLen(&todos[0], todos.length)`: the value first
    add_len(&mut todos[0], n);
    let i = todos.len() - 1;                    // `addLen(&todos[todos.length - 1], 5)`: the index first
    add_len(&mut todos[i], 5);
    let mut a: Vec<i64> = vec![1, 2];
    let from = a.clone();                       // `merge(&a, a)`: the view overlaps the `&` place -> COPY
    merge(&mut a, &from);
    let mut xs: Vec<i64> = vec![1, 2, 3];
    xs.swap(0, 2);                              // `swap(&xs[0], &xs[2])` is an error; the fix is `xs.swap(0, 2)`
    let last = xs.len() - 1;
    bump(&mut xs[last]);
    let mut s = Stock { items: vec![1, 2, 3], total: 0 };
    for it in &mut s.items { *it = *it * 2; s.total = s.total + *it; } // `for (&it of s.items)` and `s.total`: disjoint paths
    todos[0].tags.push("x".to_string());
    format!("{} {} {:?} {:?} {} {}", todos[0].rank, todos[1].rank, a, xs, s.total, todos[0].tags.len())
}
// Program 8, section 2 under the refined rules: `match (phase) { .Running(job, step) => { phase = .Done(..); use job } }`.
// `phase` is an owner local and its old value is dead when the arm assigns it: the payload MOVES
// into the bindings. No copy of the scrutinee.
#[derive(Clone)]
struct Job { id: i64, retries: i64, notes: Vec<String> }
#[derive(Clone)]
enum Phase { Idle, Running { job: Job, step: i64 }, Done { summary: String } }
fn match_move() -> String {
    let mut phase = Phase::Running { job: Job { id: 7, retries: 1, notes: vec!["n".to_string()] }, step: 1 };
    match phase {
        Phase::Running { job, step } => {
            phase = Phase::Done { summary: format!("job {}", job.id) };
            let text = match &phase { Phase::Done { summary } => summary.clone(), _ => String::new() };
            format!("{} {} {} {} -> {}", job.id, job.retries, job.notes.len(), step, text)
        }
        _ => "not running".to_string(),
    }
}
// A conditional in a read context with a view in one branch and a temporary in the other:
// the temporary gets a slot before the expression. No copy of the view.
fn cond_view_or_temp(role: &str, first: bool) -> usize {
    let tmp;
    let text: &str = if first { role } else { tmp = format!("+{role}"); &tmp };
    text.len()
}

fn main() {
    let cases: Vec<(&str, String, &str)> = vec![
        ("C01", c01(), "1 1"),
        ("C02", c02(), "false"),
        ("C03", c03(), "1"),
        ("C04", c04(), "6 4"),
        ("C05", c05(), "1 6"),
        ("C06", c06(), "hi Ana / Bia"),
        ("C07", c07(), "false"),
        ("C09", c09(), "2 5 [1, 2, 1, 2] [3, 2, 2] 12 1"),
        ("C09c", c09c(), "1"),
        ("P8-match", match_move(), "7 1 1 1 -> job 7"),
        ("C11a", c11a(), "a"),
        ("C11c", c11c(), "1 0 1 0"),
        ("C12", c12(), "1"),
        ("C14", c14(), "[1, 11]"),
        ("C19", c19(), "a false"),
        ("cond", format!("{} {}", cond_view_or_temp("dev", true), cond_view_or_temp("dev", false)), "3 4"),
    ];
    for (name, got, want) in cases {
        println!("{} {}", name, if got == want { "ok".to_string() } else { format!("WRONG: got {got}, expected {want}") });
    }
}
