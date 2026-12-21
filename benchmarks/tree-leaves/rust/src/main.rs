#![forbid(unsafe_code)]

enum Tree {
    Leaf(i64),
    Node(Box<Tree>, Box<Tree>),
}

fn build(lo: i64, hi: i64) -> Tree {
    if hi - lo == 1 {
        return Tree::Leaf(lo);
    }
    let mid = lo + (hi - lo) / 2;
    Tree::Node(Box::new(build(lo, mid)), Box::new(build(mid, hi)))
}

fn collect(tree: &Tree, out: &mut Vec<i64>) {
    match tree {
        Tree::Leaf(value) => out.push(*value),
        Tree::Node(left, right) => {
            collect(left, out);
            collect(right, out);
        }
    }
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=4_000_000).contains(&n));
    if n == 0 {
        println!("0 0");
        return;
    }
    let tree = build(0, n);
    let mut digest = 0_i64;
    let mut count = 0;
    for round in 0..5 {
        let mut leaves = Vec::new();
        collect(&tree, &mut leaves);
        count += leaves.len();
        for value in leaves {
            digest = (digest * 31 + value + round) % 1_000_000_007;
        }
    }
    println!("{count} {digest}");
}
