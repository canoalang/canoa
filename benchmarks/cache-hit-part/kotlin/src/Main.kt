private class Entry(val key: String, val lines: List<String>)
private class Cache(val entries: HashMap<String, Entry>, var hits: Int)

private fun lookup(cache: Cache, key: String): List<String>? {
    val entry = cache.entries[key] ?: return null
    cache.hits += 1
    return entry.lines
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..1_000_000)
    val cache = Cache(HashMap(), 0)
    for (k in 0 until 20) {
        cache.entries["k$k"] = Entry("k$k", List(20) { j -> "line $k.$j" })
    }
    var digest = 0L
    for (i in 0 until n) {
        val lines = lookup(cache, "k${i % 24}")
        if (lines != null) {
            digest = (digest * 31 + lines.size + (if (lines[i % 20].endsWith("7")) 1 else 0)) % 1_000_000_007
        }
    }
    println("$digest ${cache.hits}")
}
