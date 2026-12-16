let TRACE = true
nonisolated struct Node {
  var value: Int
  var kids: [Node]
}

@MainActor func tree(_ depth: Int, _ value: Int) -> Node {
  Node(value: value, kids: depth == 0 ? [] : [tree(depth - 1, value * 2 + 1), tree(depth - 1, value * 2 + 2)])
}

@MainActor func chain(_ depth: Int) -> Node {
  var node = Node(value: depth, kids: [])
  for value in (0..<depth).reversed() { node = Node(value: value, kids: [node]) }
  return node
}

nonisolated struct Copies {
  var sites = 0
  var expandedNodes = 0
}

@MainActor func size(_ node: borrowing Node) -> Int {
  var count = 1
  for child in node.kids { count += size(child) }
  return count
}

@MainActor func copyValue(_ node: borrowing Node, _ copies: inout Copies) -> Node {
  if TRACE {
    copies.sites += 1
    // Logical expanded value size, not physical allocations.
    copies.expandedNodes += size(node)
  }
  return copy node
}

// The reference and every-path lowering have the same readonly entry.
@MainActor func readonly(_ node: borrowing Node, _ out: inout [Node], _ copies: inout Copies) {
  if node.kids.isEmpty { out.append(copyValue(node, &copies)) }
  else { visitReadonly(node, &out, &copies) }
}

@MainActor func visitReadonly(_ node: borrowing Node, _ out: inout [Node], _ copies: inout Copies) {
  for child in node.kids { readonly(child, &out, &copies) }
}

// Some-path and the take-over line both produce this owned entry.
@MainActor func owned(_ node: consuming Node, _ out: inout [Node], _ copies: inout Copies) {
  let taken = consume node
  if taken.kids.isEmpty { out.append(consume taken) }
  else { visitOwned(taken, &out, &copies) }
}

@MainActor func visitOwned(_ node: borrowing Node, _ out: inout [Node], _ copies: inout Copies) {
  for child in node.kids { owned(copyValue(child, &copies), &out, &copies) }
}

@MainActor func twoEntries(_ node: consuming Node, _ out: inout [Node], _ copies: inout Copies) {
  if node.kids.isEmpty { out.append(consume node) }
  else { visitTwoOwned(consume node, &out, &copies) }
}

@MainActor func visitTwoOwned(_ node: consuming Node, _ out: inout [Node], _ copies: inout Copies) {
  for child in node.kids { readonly(child, &out, &copies) }
}

@MainActor func observe(_ shape: String, _ depth: Int, _ mode: String) -> (Int, Int, Copies) {
  let root = shape == "tree" ? tree(depth, 0) : chain(depth)
  var out: [Node] = []
  var copies = Copies()
  // root is an owner at its last source-language use.
  switch mode {
  case "reference", "every": readonly(root, &out, &copies)
  case "some", "take": owned(consume root, &out, &copies)
  case "two": twoEntries(consume root, &out, &copies)
  default: preconditionFailure("invalid mode")
  }
  var hash = 0
  for leaf in out {
    precondition(leaf.kids.isEmpty)
    hash = (hash * 31 + leaf.value) % 1_000_000_007
  }
  return (out.count, hash, copies)
}

@main struct Run {
  @MainActor static func main() {
    let shape = CommandLine.arguments[1]
    let depth = Int(CommandLine.arguments[2])!
    let mode = CommandLine.arguments[3]
    precondition(depth >= 0 && ((shape == "tree" && depth <= 16) || (shape == "chain" && depth <= 3000)))
    precondition(["reference", "every", "some", "two", "take"].contains(mode))
    if CommandLine.arguments.count > 4 {
      let n = Int(CommandLine.arguments[4])!
      precondition(n >= 0)
      var digest = 0
      for _ in 0..<n {
        let (count, hash, _) = observe(shape, depth, mode)
        digest = (digest * 31 + hash + count) % 1_000_000_007
      }
      Swift.print(digest)
    } else {
      let (count, hash, copies) = observe(shape, depth, mode)
      Swift.print("\(shape) \(count) \(hash) \(copies.sites) \(copies.expandedNodes)")
    }
  }
}
