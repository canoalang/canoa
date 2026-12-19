fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..100_000_000)
    var value = 0
    var hash = -2128831035
    repeat(n) {
        hash = (hash xor value) * 16777619
        value += 1
    }
    println(hash)
}
