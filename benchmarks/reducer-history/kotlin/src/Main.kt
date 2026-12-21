private data class Item(val id: Int, val name: String, val qty: Int, val tags: List<String>)
private data class Meta(val owner: String, val labels: List<String>)
private data class State(val items: List<Item>, val total: Int, val version: Int, val meta: Meta)

private sealed interface Action
private class Add(val id: Int, val amount: Int) : Action
private class Rename(val id: Int, val name: String) : Action
private data object Clear : Action

private fun initial(): State {
    val items = ArrayList<Item>(500)
    var total = 0
    for (i in 0 until 500) {
        val qty = i % 7
        items.add(Item(i, "item $i", qty, listOf("new", "stock")))
        total += qty
    }
    return State(items, total, 0, Meta("bench", listOf("a", "b")))
}

private fun action(i: Int): Action {
    val id = (i.toLong() * 7919 % 500).toInt()
    return when {
        i % 200 == 199 -> Clear
        i % 10 == 9 -> Rename(id, "renamed $i")
        else -> Add(id, i % 13 + 1)
    }
}

private fun reduce(state: State, action: Action): State = when (action) {
    is Add -> state.copy(
        items = state.items.map { if (it.id == action.id) it.copy(qty = it.qty + action.amount) else it },
        total = state.total + action.amount,
        version = state.version + 1,
    )
    is Rename -> state.copy(
        items = state.items.map { if (it.id == action.id) it.copy(name = action.name) else it },
        version = state.version + 1,
    )
    Clear -> state.copy(
        items = state.items.map { it.copy(qty = 0) },
        total = 0,
        version = state.version + 1,
    )
}

private fun checksum(state: State): Long {
    var sum = 0L
    for (it in state.items) {
        sum = (sum * 31 + it.qty + it.id) % 1_000_000_007
        if (it.name.startsWith("renamed")) sum += 1
    }
    return sum + state.total + state.version
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..10_000)
    var state = initial()
    val history = ArrayList<State>()
    for (i in 0 until n) {
        history.add(state)
        state = reduce(state, action(i))
    }
    var versions = 0L
    var totals = 0L
    for (old in history) {
        versions += old.version
        totals += old.total
    }
    println("${checksum(state)} ${history.size} $versions $totals")
}
