private class Item(val id: Int, var qty: Int)
private class State(val items: List<Item>, var total: Long)

private fun recount(state: State) {
    var total = 0L
    for (it in state.items) total += it.qty
    state.total = total
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..1_000_000)
    val state = State(List(10000) { Item(it, it % 7) }, 0)
    var digest = 0L
    for (round in 0 until n) {
        state.items[(round.toLong() * 7919 % 10000).toInt()].qty += round % 5 + 1
        recount(state)
        digest = (digest * 31 + state.total) % 1_000_000_007
    }
    println("$digest ${state.total}")
}
