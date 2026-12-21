private class Item(val id: Long, val qty: Long)

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..4_000_000)
    val items = ArrayList<Item>(n)
    for (i in 0 until n) items.add(Item(i.toLong(), i.toLong() * 7 % 100))
    var digest = 0L
    for (round in 0 until 10) {
        var sum = 0L
        for (it in items) {
            if ((it.qty + round) % 3 == 0L) sum += it.id
        }
        digest += sum
    }
    println(digest)
}
