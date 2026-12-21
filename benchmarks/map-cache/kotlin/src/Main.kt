fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..10_000_000)
    val counts = HashMap<String, Int>()
    var hits = 0L
    for (i in 0 until n) {
        counts.merge("w${i.toLong() * 7919 % 127}", 1, Int::plus)
        hits += counts["w${i.toLong() * 31 % 181}"] ?: 0
    }
    println("${counts.size} $hits")
}
