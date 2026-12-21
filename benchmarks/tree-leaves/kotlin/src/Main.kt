private sealed interface Tree
private class Leaf(val value: Long) : Tree
private class Node(val left: Tree, val right: Tree) : Tree

private fun build(lo: Long, hi: Long): Tree {
    if (hi - lo == 1L) return Leaf(lo)
    val mid = lo + (hi - lo) / 2
    return Node(build(lo, mid), build(mid, hi))
}

private var leaves = LongArray(16)
private var size = 0

private fun collect(tree: Tree) {
    when (tree) {
        is Leaf -> {
            if (size == leaves.size) leaves = leaves.copyOf(size * 2)
            leaves[size++] = tree.value
        }
        is Node -> {
            collect(tree.left)
            collect(tree.right)
        }
    }
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..4_000_000)
    if (n == 0) {
        println("0 0")
        return
    }
    val tree = build(0, n.toLong())
    var digest = 0L
    var count = 0L
    for (round in 0 until 5) {
        leaves = LongArray(16)
        size = 0
        collect(tree)
        count += size
        for (i in 0 until size) digest = (digest * 31 + leaves[i] + round) % 1_000_000_007
    }
    println("$count $digest")
}
