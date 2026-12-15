#![forbid(unsafe_code)]

const TRACE: bool = true;

#[derive(Clone)]
struct Node {
    value: i64,
    kids: Vec<Node>,
}

fn tree(depth: usize, value: i64) -> Node {
    Node {
        value,
        kids: if depth == 0 {
            Vec::new()
        } else {
            vec![
                tree(depth - 1, value * 2 + 1),
                tree(depth - 1, value * 2 + 2),
            ]
        },
    }
}

fn chain(depth: usize) -> Node {
    let mut node = Node {
        value: depth as i64,
        kids: Vec::new(),
    };
    for value in (0..depth).rev() {
        node = Node {
            value: value as i64,
            kids: vec![node],
        };
    }
    node
}

#[derive(Default)]
struct Copies {
    sites: usize,
    expanded_nodes: usize,
}

fn size(node: &Node) -> usize {
    1 + node.kids.iter().map(size).sum::<usize>()
}

fn copy_value(node: &Node, _copies: &mut Copies) -> Node {
    if TRACE {
        _copies.sites += 1;
        _copies.expanded_nodes += size(node);
    }
    node.clone()
}

// The idiomatic reference and every-path lowering have the same readonly entry.
fn readonly(node: &Node, out: &mut Vec<Node>, copies: &mut Copies) {
    if node.kids.is_empty() {
        out.push(copy_value(node, copies));
    } else {
        visit_readonly(node, out, copies);
    }
}

fn visit_readonly(node: &Node, out: &mut Vec<Node>, copies: &mut Copies) {
    for child in &node.kids {
        readonly(child, out, copies);
    }
}

// Some-path and every-path with the take-over line both lower to this owned entry.
fn owned(node: Node, out: &mut Vec<Node>, copies: &mut Copies) {
    let taken = node;
    if taken.kids.is_empty() {
        out.push(taken);
    } else {
        visit_owned(&taken, out, copies);
    }
}

fn visit_owned(node: &Node, out: &mut Vec<Node>, copies: &mut Copies) {
    // An ordinary loop variable is a view, even inside an owning entry.
    for child in &node.kids {
        owned(copy_value(child, copies), out, copies);
    }
}

fn two_entries(node: Node, out: &mut Vec<Node>, copies: &mut Copies) {
    if node.kids.is_empty() {
        out.push(node);
    } else {
        visit_two_owned(node, out, copies);
    }
}

fn visit_two_owned(node: Node, out: &mut Vec<Node>, copies: &mut Copies) {
    for child in &node.kids {
        readonly(child, out, copies);
    }
}

fn observe(shape: &str, depth: usize, mode: &str) -> (usize, i64, Copies) {
    let root = if shape == "tree" {
        tree(depth, 0)
    } else {
        chain(depth)
    };
    let mut out = Vec::new();
    let mut copies = Copies::default();
    // root is an owner at its last use; no caller-side root copy is required.
    match mode {
        "reference" | "every" => readonly(&root, &mut out, &mut copies),
        "some" | "take" => owned(root, &mut out, &mut copies),
        "two" => two_entries(root, &mut out, &mut copies),
        _ => panic!("invalid mode"),
    }
    assert!(out.iter().all(|leaf| leaf.kids.is_empty()));
    let hash = out
        .iter()
        .fold(0, |hash, leaf| (hash * 31 + leaf.value) % 1_000_000_007);
    (out.len(), hash, copies)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let shape = &args[1];
    let depth: usize = args[2].parse().expect("integer depth");
    let mode = args[3].as_str();
    assert!((shape == "tree" && depth <= 16) || (shape == "chain" && depth <= 3000));
    assert!(matches!(
        mode,
        "reference" | "every" | "some" | "two" | "take"
    ));
    if let Some(n) = args.get(4) {
        let n: usize = n.parse().expect("nonnegative repetitions");
        let mut digest = 0;
        for _ in 0..n {
            let (count, hash, _) = observe(shape, depth, mode);
            digest = (digest * 31 + hash + count as i64) % 1_000_000_007;
        }
        println!("{digest}");
    } else {
        let (count, hash, copies) = observe(shape, depth, mode);
        println!(
            "{shape} {count} {hash} {} {}",
            copies.sites, copies.expanded_nodes
        );
    }
}
