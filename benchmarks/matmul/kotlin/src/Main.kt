private const val SIZE = 160

private fun matmul(a: DoubleArray, b: DoubleArray, c: DoubleArray, n: Int) {
    for (i in 0 until n) {
        for (k in 0 until n) {
            val aik = a[i * n + k]
            for (j in 0 until n) {
                c[i * n + j] += aik * b[k * n + j]
            }
        }
    }
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..10_000)
    val a = DoubleArray(SIZE * SIZE)
    val b = DoubleArray(SIZE * SIZE)
    for (i in 0 until SIZE) {
        for (j in 0 until SIZE) {
            a[i * SIZE + j] = ((i * 3 + j * 7) % 10).toDouble()
            b[i * SIZE + j] = ((i * 5 + j * 2) % 10).toDouble()
        }
    }
    var digest = 0L
    for (round in 0 until n) {
        val c = DoubleArray(SIZE * SIZE)
        matmul(a, b, c, SIZE)
        var total = 0.0
        for (value in c) total += value
        digest += Math.floor(total).toLong()
        a[round * 17 % (SIZE * SIZE)] = (Math.floor(c[round * 131 % (SIZE * SIZE)]).toLong() % 10).toDouble()
    }
    println(digest)
}
