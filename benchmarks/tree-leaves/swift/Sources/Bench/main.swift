guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 4_000_000 else {
    fatalError("size must be an integer from 0 to 4000000")
}

indirect enum Tree {
    case leaf(Int)
    case node(Tree, Tree)
}

func build(_ lo: Int, _ hi: Int) -> Tree {
    if hi - lo == 1 { return .leaf(lo) }
    let mid = lo + (hi - lo) / 2
    return .node(build(lo, mid), build(mid, hi))
}

func collect(_ tree: Tree, _ out: inout [Int]) {
    switch tree {
    case .leaf(let value):
        out.append(value)
    case .node(let left, let right):
        collect(left, &out)
        collect(right, &out)
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    if n == 0 {
        print("0 0")
    } else {
        let tree = build(0, n)
        var digest = 0
        var count = 0
        for round in 0..<5 {
            var leaves: [Int] = []
            collect(tree, &leaves)
            count += leaves.count
            for value in leaves {
                digest = (digest * 31 + value + round) % 1_000_000_007
            }
        }
        print("\(count) \(digest)")
    }
}

run()
