private class Rec {
    var id = 0
    var name = ""
    var score = 0
    var active = false
    var tags: List<String> = emptyList()
}

// A hand-written parser over the characters; fields may come in any order.
private class Parser(val text: String) {
    var pos = 0

    fun skip() {
        while (pos < text.length && text[pos].let { it == ' ' || it == '\n' || it == '\r' || it == '\t' }) pos++
    }

    fun expect(c: Char) {
        skip()
        check(pos < text.length && text[pos] == c) { "bad json" }
        pos++
    }

    fun peek(): Char {
        skip()
        return text[pos]
    }

    fun int(): Int {
        skip()
        var negative = false
        if (text[pos] == '-') {
            negative = true
            pos++
        }
        var value = 0
        while (pos < text.length && text[pos] in '0'..'9') {
            value = value * 10 + (text[pos] - '0')
            pos++
        }
        return if (negative) -value else value
    }

    fun bool(): Boolean {
        skip()
        if (text[pos] == 't') {
            pos += 4
            return true
        }
        pos += 5
        return false
    }

    fun string(): String {
        expect('"')
        val out = StringBuilder()
        while (text[pos] != '"') {
            if (text[pos] == '\\') {
                pos++
                when (text[pos]) {
                    'n' -> out.append('\n')
                    't' -> out.append('\t')
                    'r' -> out.append('\r')
                    else -> out.append(text[pos])
                }
            } else {
                out.append(text[pos])
            }
            pos++
        }
        pos++
        return out.toString()
    }

    fun tags(): List<String> {
        expect('[')
        val result = ArrayList<String>()
        if (peek() == ']') {
            pos++
            return result
        }
        do {
            result.add(string())
            val more = peek() == ','
            if (more) pos++
        } while (more)
        expect(']')
        return result
    }

    fun rec(): Rec {
        expect('{')
        val rec = Rec()
        do {
            val key = string()
            expect(':')
            when (key) {
                "id" -> rec.id = int()
                "name" -> rec.name = string()
                "score" -> rec.score = int()
                "active" -> rec.active = bool()
                "tags" -> rec.tags = tags()
                else -> error("unknown field")
            }
            val more = peek() == ','
            if (more) pos++
        } while (more)
        expect('}')
        return rec
    }

    fun recs(): List<Rec> {
        expect('[')
        val result = ArrayList<Rec>()
        if (peek() == ']') {
            pos++
            return result
        }
        do {
            result.add(rec())
            val more = peek() == ','
            if (more) pos++
        } while (more)
        expect(']')
        return result
    }
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..1_000_000)
    val out = StringBuilder("[")
    for (i in 0 until n) {
        if (i > 0) out.append(',')
        val name = if (i % 10 == 0) "say \\\"hi\\\" $i" else "user $i"
        out.append("{\"id\":$i,\"name\":\"$name\",\"score\":${i * 37 % 1000},\"active\":${i % 3 == 0},\"tags\":[\"a\",\"t${i % 10}\"]}")
    }
    out.append(']')
    val recs = Parser(out.toString()).recs()
    var digest = 0L
    for (rec in recs) {
        digest = (digest * 31 + rec.id + rec.score + rec.tags.size) % 1_000_000_007
        if (rec.active) digest += 1
        if (rec.name.startsWith("say")) digest += 2
    }
    println("${recs.size} $digest")
}
