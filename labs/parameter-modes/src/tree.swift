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

@MainActor func walk(_ node: borrowing Node, _ out: inout [Node], _ stores: inout Int) {
  if node.kids.isEmpty {
    out.append(copy node)
    stores += 1
  } else { visit(node, &out, &stores) }
}

@MainActor func visit(_ node: borrowing Node, _ out: inout [Node], _ stores: inout Int) {
  for child in node.kids { walk(child, &out, &stores) }
}

@MainActor func first(_ root: borrowing Node) -> Int {
  var node = copy root
  while let child = node.kids.first { node = child }
  return node.value
}

@main struct Run {
  @MainActor static func main() {
    let shape = CommandLine.arguments[1]
    let depth = Int(CommandLine.arguments[2])!
    precondition(depth >= 0 && ((shape == "tree" && depth <= 16) || (shape == "chain" && depth <= 3000)))
    let root = shape == "tree" ? tree(depth, 0) : chain(depth)
    var out: [Node] = []
    var stores = 0
    walk(root, &out, &stores)
    var hash = 0
    for leaf in out { hash = (hash * 31 + leaf.value) % 1_000_000_007 }
    let original = out[0].value
    out[0].value += 7
    precondition(first(root) == original, "leaf aliases input")
    out[0].kids.append(Node(value: -1, kids: []))
    precondition(first(root) == original, "leaf children alias input")
    Swift.print("\(shape) \(out.count) \(hash) \(stores)")
  }
}
