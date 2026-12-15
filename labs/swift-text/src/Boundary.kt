// Cost experiment only: C-16 leaves foreign strings unchecked in 0.1.
private fun valid(text: String): Boolean {
    var i = 0
    while (i < text.length) {
        val unit = text[i].code
        if (unit in 0xD800..0xDBFF) {
            if (i + 1 == text.length || text[i + 1].code !in 0xDC00..0xDFFF) return false
            i += 2
        } else {
            if (unit in 0xDC00..0xDFFF) return false
            i++
        }
    }
    return true
}

private fun input(kind: String, suffix: Int): String {
    val unit = when (kind) { "ascii" -> "a"; "bmp" -> "\u65e5"; else -> "\uD83D\uDE00" }
    return unit.repeat(32768) + "x".repeat(suffix) + if (kind == "invalid-end") "\uD800" else ""
}

private fun run(kind: String, candidate: Boolean, n: Int): Long {
    require(kind in listOf("ascii", "bmp", "pairs", "invalid-end"))
    if (n == 0) return 0
    var digest = 0L
    repeat(n) { repetition ->
        val texts = Array(32) { input(kind, it) }
        var total = 0L
        repeat(128) { i ->
            val text = texts[(i + repetition) % texts.size]
            // The baseline consumes the known fixture verdict, without a scan.
            val accepted = if (candidate) valid(text) else kind != "invalid-end"
            total += (if (accepted) text.length else -text.length) + text[0].code
        }
        digest = (digest * 31 + total + 1000000007) % 1000000007
    }
    return digest
}

object Boundary {
    @JvmStatic fun main(args: Array<String>) {
        if (args.contentEquals(arrayOf("facts"))) {
            val samples = listOf("", "abc", "\u00e9", "e\u0301", "\uD83D\uDE00", "\uD800", "\uDC00",
                "a\uD800b", "\uDC00a", "\uD800\uD800", "\uDC00\uD800", "\uD800\uDC00", "a\u0000b")
            println(samples.joinToString(" ") { if (valid(it)) "1" else "0" })
            return
        }
        require(args.size == 3 && args[1] in listOf("reference", "candidate"))
        val n = args[2].toInt()
        require(n >= 0)
        println(run(args[0], args[1] == "candidate", n))
    }
}
