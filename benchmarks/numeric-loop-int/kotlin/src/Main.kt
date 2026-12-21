fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..100_000_000)
    var value = 0L
    var hash = 7L
    repeat(n) {
        hash = (hash * 31 + value) % 1_000_000_007
        value++
    }
    println(hash)
}
