private class Item(val id: Int, val name: String, val qty: Int, val tags: List<String>)
private class State(val items: List<Item>, val owner: String, val labels: List<String>)
private class View(val owner: String, val labels: List<String>, val count: Int, val first: Item)

private fun viewOf(state: State, i: Int) =
    View(state.owner, state.labels, state.items.size, state.items[i % state.items.size])

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..10_000_000)
    val items = List(10) { Item(it, "item $it", it % 7, listOf("new", "stock")) }
    val state = State(items, "bench", List(10) { "label $it" })
    var digest = 0L
    for (i in 0 until n) {
        val view = viewOf(state, i)
        digest = (digest * 31 + view.labels.size + view.count + view.first.qty + view.first.id + view.owner.length) % 1_000_000_007
    }
    println(digest)
}
