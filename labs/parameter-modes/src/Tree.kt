@file:JvmName("ParameterTree")

private class Node(var value: Long, val kids: MutableList<Node>)
private class Stores(var count: Long = 0)

private fun tree(depth: Int, value: Long): Node = Node(value,
  if (depth == 0) arrayListOf() else arrayListOf(tree(depth - 1, value * 2 + 1), tree(depth - 1, value * 2 + 2)))

private fun chain(depth: Int): Node {
  var node = Node(depth.toLong(), arrayListOf())
  for (value in depth - 1 downTo 0) node = Node(value.toLong(), arrayListOf(node))
  return node
}

private fun walk(node: Node, out: MutableList<Node>, stores: Stores, control: String?) {
  if (node.kids.isEmpty()) {
    out.add(when (control) {
      "--alias-control" -> node
      "--shallow-control" -> Node(node.value, node.kids)
      else -> Node(node.value, arrayListOf())
    })
    stores.count++
  } else visit(node, out, stores, control)
}

private fun visit(node: Node, out: MutableList<Node>, stores: Stores, control: String?) {
  for (child in node.kids) walk(child, out, stores, control)
}

private fun first(root: Node): Long {
  var node = root
  while (node.kids.isNotEmpty()) node = node.kids[0]
  return node.value
}

fun main(args: Array<String>) {
  val shape = args[0]
  val depth = args[1].toInt()
  require(depth >= 0 && ((shape == "tree" && depth <= 16) || (shape == "chain" && depth <= 3000)))
  val root = if (shape == "tree") tree(depth, 0) else chain(depth)
  val out: MutableList<Node> = ArrayList()
  val stores = Stores()
  walk(root, out, stores, args.getOrNull(2))
  var hash = 0L
  for (leaf in out) hash = (hash * 31 + leaf.value) % 1_000_000_007
  val original = out[0].value
  out[0].value += 7
  check(first(root) == original) { "leaf aliases input" }
  out[0].kids.add(Node(-1, arrayListOf()))
  check(first(root) == original) { "leaf children alias input" }
  println("$shape ${out.size} $hash ${stores.count}")
}
