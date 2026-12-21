private class Rec(val id: Int, val name: String, val score: Int, val active: Boolean, val tags: List<String>)

// A direct writer; only the quote and the backslash need an escape here.
private fun string(out: StringBuilder, text: String) {
    out.append('"')
    for (c in text) {
        if (c == '"' || c == '\\') out.append('\\')
        out.append(c)
    }
    out.append('"')
}

private fun record(out: StringBuilder, rec: Rec) {
    out.append("{\"id\":").append(rec.id).append(",\"name\":")
    string(out, rec.name)
    out.append(",\"score\":").append(rec.score).append(",\"active\":").append(rec.active).append(",\"tags\":[")
    for ((index, tag) in rec.tags.withIndex()) {
        if (index > 0) out.append(',')
        string(out, tag)
    }
    out.append("]}")
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..1_000_000)
    val recs = ArrayList<Rec>(n)
    for (i in 0 until n) {
        val name = if (i % 10 == 0) "say \"hi\" $i" else "user $i"
        recs.add(Rec(i, name, i * 37 % 1000, i % 3 == 0, listOf("a", "t${i % 10}")))
    }
    val out = StringBuilder()
    out.append('[')
    for ((index, rec) in recs.withIndex()) {
        if (index > 0) out.append(',')
        record(out, rec)
    }
    out.append(']')
    println("${out.length} ${out.take(100)}")
}
