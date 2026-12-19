fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..10_000_000)
    var value = 0L
    var hash = -3750763034362895579L
    repeat(n) {
        hash = (hash xor value) * 1099511628211L
        value += 1
    }
    println(hash)
}
