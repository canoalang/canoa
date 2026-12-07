// Moves that the refined rules predict, and rustc accepts with no clone. Expect: compiles and runs.
#[derive(Clone, Debug, PartialEq)]
struct Item { id: i64, name: String, qty: i64 }
#[derive(Clone, Debug, PartialEq)]
struct Meta { owner: String }
#[derive(Clone, Debug, PartialEq)]
struct State { items: Vec<Item>, total: i64, meta: Meta }
#[derive(Clone, Debug, PartialEq)]
struct Draft { lines: Vec<String> }
#[derive(Clone, Debug, PartialEq)]
enum Doc { Empty, Editing { draft: Draft, dirty: bool }, Saved { draft: Draft, revision: i64 } }
#[derive(Clone, Debug, PartialEq)]
struct Tree { key: i64, left: Option<Box<Tree>>, right: Option<Box<Tree>> }
#[derive(Clone, Debug, PartialEq)]
struct Node { value: i64, next: Option<Box<Node>> }

// 1. spread of an owned parameter: `{ ...state, items: state.items.map(f), total: state.total + 1 }`
//    partial move of `items`, the rest moves with the spread.
fn reduce(state: State, id: i64) -> State {
    State {
        items: state.items.into_iter().map(|it| if it.id == id { Item { qty: it.qty + 1, ..it } } else { it }).collect(),
        total: state.total + 1,
        ..state
    }
}
// 2. an owned enum: the payload moves out in the arms that do not use `doc` again; the other
//    arms return `doc` whole. The pattern binds by reference; the moving arm destructures again.
fn step(doc: Doc, line: Option<&str>) -> Doc {
    match &doc {
        Doc::Empty => doc,
        Doc::Editing { dirty, .. } => match line {
            Some(line) => {
                let Doc::Editing { draft, .. } = doc else { unreachable!() }; // MOVE of the payload
                let mut next = draft;
                next.lines.push(line.to_string());
                Doc::Editing { draft: next, dirty: true }
            }
            None => {
                if *dirty {
                    let Doc::Editing { draft, .. } = doc else { unreachable!() };
                    Doc::Saved { draft: draft, revision: 1 }
                } else {
                    doc
                }
            }
        },
        Doc::Saved { .. } => doc,
    }
}
// 3. immutable insert into a tree: O(depth), no clone: `{ ...t, left: insert(t.left, k) }`
fn insert(t: Option<Box<Tree>>, k: i64) -> Tree {
    match t {
        None => Tree { key: k, left: None, right: None },
        Some(t) => {
            let t = *t;
            if k < t.key { Tree { left: Some(Box::new(insert(t.left, k))), ..t } } else { Tree { right: Some(Box::new(insert(t.right, k))), ..t } }
        }
    }
}
// 4. read-only recursion over a boxed record: no clone
fn sum(n: Option<&Node>) -> i64 {
    match n { None => 0, Some(n) => n.value + sum(n.next.as_deref()) }
}
fn make() -> State { State { items: vec![Item { id: 1, name: "a".to_string(), qty: 0 }], total: 0, meta: Meta { owner: "o".to_string() } } }
fn sink(s: State) -> i64 { s.total }

fn main() {
    // 5. moves in branches and loops, decided by liveness
    let c = std::env::args().count() > 5;
    let a = make();
    let r1 = if c { sink(a) } else { a.total + 1 };            // move in one branch, read in the other
    let mut b = make();
    if c { sink(b); b = make(); }                               // conditional move, then assigned on that path
    let mut s = make();
    for _ in 0..3 { s = reduce(s, 1); }                         // `s = f(s)` in a loop: a move each time
    let e = make();
    let other = make();
    let r2 = if c { e } else { other };                         // move in an expression branch
    // 6. partial moves from an owner local: two fields move, a third is read after
    let p = make();
    let items = p.items;
    let meta = p.meta;
    let total = p.total;
    let mut doc = Doc::Empty;
    doc = step(doc, None);
    doc = step(Doc::Editing { draft: Draft { lines: vec![] }, dirty: false }, Some("x"));
    doc = step(doc, None);
    let mut t = insert(None, 5);
    for k in [3, 8, 1, 4] { t = insert(Some(Box::new(t)), k); }
    let list = Node { value: 1, next: Some(Box::new(Node { value: 2, next: None })) };
    println!("{} {} {} {} {} {} {} {:?} {} {}", r1, b.total, s.total, s.items[0].qty, r2.total, items.len(), meta.owner.len() + total as usize, doc, t.left.as_ref().unwrap().key, sum(Some(&list)));
}
