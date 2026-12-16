fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..100_000_000)
    var value = 0.0
    var sum = 0.0
    repeat(n) {
        sum += value
        value += 1.0
    }
    println(sum.toLong())
}
