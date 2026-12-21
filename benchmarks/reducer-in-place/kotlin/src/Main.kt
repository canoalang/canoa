private class Item(val id: Int, var name: String, var qty: Int, val tags: List<String>)
private class Meta(val owner: String, val labels: List<String>)
private class State(val items: List<Item>, var total: Int, var version: Int, val meta: Meta)

private sealed interface Action
private class Add(val id: Int, val amount: Int) : Action
private class Rename(val id: Int, val name: String) : Action
private data object Clear : Action

private fun initial(): State {
    val items = ArrayList<Item>(10000)
    var total = 0
    for (i in 0 until 10000) {
        val qty = i % 7
        items.add(Item(i, "item $i", qty, listOf("new", "stock")))
        total += qty
    }
    return State(items, total, 0, Meta("bench", listOf("a", "b")))
}

private fun action(i: Int): Action {
    val id = (i.toLong() * 7919 % 10000).toInt()
    return when {
        i % 2000 == 1999 -> Clear
        i % 10 == 9 -> Rename(id, "renamed $i")
        else -> Add(id, i % 13 + 1)
    }
}

private fun apply(state: State, action: Action) {
    when (action) {
        is Add -> {
            state.items[action.id].qty += action.amount
            state.total += action.amount
        }
        is Rename -> state.items[action.id].name = action.name
        Clear -> {
            for (it in state.items) it.qty = 0
            state.total = 0
        }
    }
    state.version += 1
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
    require(n in 0..10_000_000)
    val state = initial()
    for (i in 0 until n) apply(state, action(i))
    println(checksum(state))
}
