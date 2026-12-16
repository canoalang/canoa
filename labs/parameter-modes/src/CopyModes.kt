@file:JvmName("ParameterCopies")

private const val TRACE = true

private class Node(var value: Long, val kids: MutableList<Node>)
private class Copies(var sites: Long = 0, var expandedNodes: Long = 0)

private fun tree(depth: Int, value: Long): Node = Node(value,
  if (depth == 0) arrayListOf() else arrayListOf(tree(depth - 1, value * 2 + 1), tree(depth - 1, value * 2 + 2)))

private fun chain(depth: Int): Node {
  var node = Node(depth.toLong(), arrayListOf())
  for (value in depth - 1 downTo 0) node = Node(value.toLong(), arrayListOf(node))
  return node
}

private fun size(node: Node): Long {
  var count = 1L
  for (child in node.kids) count += size(child)
  return count
}

private fun clone(node: Node): Node = Node(node.value, node.kids.mapTo(ArrayList(node.kids.size)) { clone(it) })

private fun copyValue(node: Node, _copies: Copies): Node {
  if (TRACE) { _copies.sites++; _copies.expandedNodes += size(node) }
  return clone(node)
}

// The reference and every-path lowering have the same readonly entry.
private fun readonly(node: Node, out: MutableList<Node>, copies: Copies) {
  if (node.kids.isEmpty()) out.add(copyValue(node, copies))
  else visitReadonly(node, out, copies)
}

private fun visitReadonly(node: Node, out: MutableList<Node>, copies: Copies) {
  for (child in node.kids) readonly(child, out, copies)
}

// Some-path and the take-over line both produce this owned entry.
private fun owned(node: Node, out: MutableList<Node>, copies: Copies) {
  val taken = node
  if (taken.kids.isEmpty()) out.add(taken)
  else visitOwned(taken, out, copies)
}

private fun visitOwned(node: Node, out: MutableList<Node>, copies: Copies) {
  for (child in node.kids) owned(copyValue(child, copies), out, copies)
}

private fun twoEntries(node: Node, out: MutableList<Node>, copies: Copies) {
  if (node.kids.isEmpty()) out.add(node)
  else visitTwoOwned(node, out, copies)
}

private fun visitTwoOwned(node: Node, out: MutableList<Node>, copies: Copies) {
  for (child in node.kids) readonly(child, out, copies)
}

private data class Observation(val count: Int, val hash: Long, val copies: Copies)

private fun observe(shape: String, depth: Int, mode: String): Observation {
  val root = if (shape == "tree") tree(depth, 0) else chain(depth)
  val out: MutableList<Node> = ArrayList()
  val copies = Copies()
  // root is an owner at its last source-language use.
  when (mode) {
    "reference", "every" -> readonly(root, out, copies)
    "some", "take" -> owned(root, out, copies)
    "two" -> twoEntries(root, out, copies)
    else -> error("invalid mode")
  }
  var hash = 0L
  for (leaf in out) {
    check(leaf.kids.isEmpty())
    hash = (hash * 31 + leaf.value) % 1_000_000_007
  }
  return Observation(out.size, hash, copies)
}

fun main(args: Array<String>) {
  val shape = args[0]
  val depth = args[1].toInt()
  val mode = args[2]
  require(depth >= 0 && ((shape == "tree" && depth <= 16) || (shape == "chain" && depth <= 3000)))
  require(mode in listOf("reference", "every", "some", "two", "take"))
  if (args.size > 3) {
    val n = args[3].toInt()
    require(n >= 0)
    var digest = 0L
    repeat(n) {
      val result = observe(shape, depth, mode)
      digest = (digest * 31 + result.hash + result.count) % 1_000_000_007
    }
    println(digest)
  } else {
    val result = observe(shape, depth, mode)
    println("$shape ${result.count} ${result.hash} ${result.copies.sites} ${result.copies.expandedNodes}")
  }
}
