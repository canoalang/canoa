#![forbid(unsafe_code)]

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

fn walk(node: &Node, out: &mut Vec<Node>, stores: &mut usize) {
    if node.kids.is_empty() {
        out.push(node.clone());
        *stores += 1;
    } else {
        visit(node, out, stores);
    }
}

fn visit(node: &Node, out: &mut Vec<Node>, stores: &mut usize) {
    for child in &node.kids {
        walk(child, out, stores);
    }
}

fn first(mut node: &Node) -> i64 {
    while let Some(child) = node.kids.first() {
        node = child;
    }
    node.value
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let shape = &args[1];
    let depth: usize = args[2].parse().expect("integer depth");
    assert!((shape == "tree" && depth <= 16) || (shape == "chain" && depth <= 3000));
    let root = if shape == "tree" {
        tree(depth, 0)
    } else {
        chain(depth)
    };
    let mut out = Vec::new();
    let mut stores = 0;
    walk(&root, &mut out, &mut stores);
    let hash = out
        .iter()
        .fold(0, |hash, leaf| (hash * 31 + leaf.value) % 1_000_000_007);
    let original = out[0].value;
    out[0].value += 7;
    assert_eq!(first(&root), original, "leaf aliases input");
    out[0].kids.push(Node {
        value: -1,
        kids: Vec::new(),
    });
    assert_eq!(first(&root), original, "leaf children alias input");
    println!("{shape} {} {hash} {stores}", out.len());
}
