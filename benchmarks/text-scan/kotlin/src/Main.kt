fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..100_000)
    val text = (0 until 3000).joinToString("\n") { "$it,user$it,${it * 37 % 1000}" }
    var digest = 0L
    for (round in 0 until n) {
        for (line in text.split("\n")) {
            val fields = line.split(",")
            val id = fields[0].toLongOrNull() ?: 0L
            val score = fields[2].toLongOrNull() ?: 0L
            digest = (digest * 31 + id + score + round) % 1_000_000_007
            if (fields[1].startsWith("user1")) digest += 1
        }
    }
    println(digest)
}
