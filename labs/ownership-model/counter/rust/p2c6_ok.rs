// P2-C6, fixed: the binding is an Owner. Field step: a move. Index step: a consuming form, with the trap of `xs[i]`.
#[derive(Debug, Clone)]
struct Item { name: String }
struct Team { lead: Item, size: i64 }
fn make_list() -> Vec<Item> { vec![Item { name: "a".to_string() }, Item { name: "b".to_string() }] }
fn make_team() -> Team { Team { lead: Item { name: "c".to_string() }, size: 1 } }

fn take_at<T>(xs: Vec<T>, i: usize) -> T {
    let n = xs.len();
    xs.into_iter().nth(i).unwrap_or_else(|| panic!("index {i} out of range (length {n})"))
}

fn main() {
    let first = take_at(make_list(), 0);
    println!("{}", first.name);
    let lead = make_team().lead; // Field step: a move out of the temporary
    println!("{} {}", lead.name, make_team().size);
}
