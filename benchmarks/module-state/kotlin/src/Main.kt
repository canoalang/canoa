private var counter = 0L
private val values = LongArray(1000) { it.toLong() }

private fun bump(step: Long) {
    counter += step
}

private fun record() {
    val slot = (counter % 1000).toInt()
    values[slot] = (values[slot] + counter) % 1_000_003
}

private fun peek(): Long {
    val slot = (counter * 7 % 1000).toInt()
    return counter + values[slot]
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..100_000_000)
    var digest = 0L
    for (i in 0 until n) {
        bump(i % 7 + 1L)
        record()
        digest = (digest * 31 + peek()) % 1_000_000_007
    }
    println("$digest ${values.sum()}")
}
