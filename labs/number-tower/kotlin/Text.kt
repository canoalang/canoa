// Text lab, Kotlin target (JVM): string operations by scalar position (STR2), the representation of `char` (STR1),
// what the native string functions answer (STR3), and the builder forms for one page of 1,000 rows (STR4).
//   java -cp <classes>:<kotlin-stdlib> TextKt facts|ops|page

class TextH {
    val samples = (System.getenv("CN_SAMPLES") ?: "15").toInt()
    val sampleNanos = (System.getenv("CN_SAMPLE_MS") ?: "300").toLong() * 1_000_000
    val warmNanos = (System.getenv("CN_WARM_MS") ?: "1000").toLong() * 1_000_000

    /** `f` does `per` operations and returns a checksum. Prints the best and the median time of one operation, in ns. */
    fun bench(kernel: String, variant: String, per: Int, f: () -> Long) {
        val check = f()
        val t0 = System.nanoTime()
        var runs = 1
        while (runs < 30 || System.nanoTime() - t0 < warmNanos) { check(f() == check); runs++ }
        val times = ArrayList<Long>()
        val s0 = System.nanoTime()
        while (times.size < samples || (System.nanoTime() - s0 < sampleNanos && times.size < 5000)) {
            val t = System.nanoTime()
            val r = f()
            times.add(System.nanoTime() - t)
            check(r == check)
        }
        times.sort()
        fun ns(v: Long) = String.format(java.util.Locale.ROOT, "%.2f", v.toDouble() / per)
        println("RESULT\tkotlin\t$kernel\t$variant\t${ns(times[0])}\t${ns(times[times.size / 2])}\t$check")
    }
}

// ---------------------------------------------------------------- data (the same on every target)
class Lcg(var s: Int) {
    fun next(): Int {
        s = s * 1664525 + 1013904223
        return s ushr 8
    }
}

fun asciiChar(r0: Int): Int {
    val r = r0 % 64
    return if (r < 26) 97 + r else if (r < 52) 65 + r - 26 else if (r < 62) 48 + r - 52 else 32
}

fun makeText(g: Lcg, n: Int, mixed: Boolean): String {
    val sb = StringBuilder()
    for (i in 0 until n) {
        val kind = if (mixed) g.next() % 16 else 15
        val r = g.next()
        sb.appendCodePoint(when (kind) { 0 -> 0x1F600 + r % 80; 1 -> 0x4E00 + r % 1024; 2 -> 0xE0 + r % 32; else -> asciiChar(r) })
    }
    return sb.toString()
}

// ---------------------------------------------------------------- STR2: operations by scalar position
fun sumScalars(t: String): Long {
    var s = 0L
    var i = 0
    while (i < t.length) {
        val c = t.codePointAt(i)
        s += c
        i += Character.charCount(c)
    }
    return s
}

/** `s.chars()`: a Canoa `char` is an Int code point on the JVM. */
fun charsOf(t: String): IntArray {
    val v = IntArray(t.codePointCount(0, t.length))
    var i = 0
    var k = 0
    while (i < t.length) {
        val c = t.codePointAt(i)
        v[k++] = c
        i += Character.charCount(c)
    }
    return v
}

fun ops(h: TextH) {
    val g = Lcg(777)
    for ((label, mixed) in listOf("ascii" to false, "non-BMP" to true)) {
        for (n in intArrayOf(64, 65536)) {
            val texts = Array(if (n == 64) 16 else 1) { makeText(g, n, mixed) }
            val pos = if (n == 64) IntArray(8) { it * 8 } else IntArray(64) { (it * 1021 + 17) % (n - 16) }
            val needles = Array(texts.size) { cnSlice(texts[it], (n - 16).toLong(), (n - 8).toLong()) }
            var per = texts.size * pos.size
            fun k(op: String) = "$op $label $n"
            h.bench(k("length"), "scalars", per) { var s = 0L; for (t in texts) for (p in pos) s += cnLength(t); s }
            h.bench(k("length"), "native", per) { var s = 0L; for (t in texts) for (p in pos) s += t.length; s }
            h.bench(k("at"), "scalars", per) { var s = 0L; for (t in texts) for (p in pos) s += cnAt(t, p.toLong()); s }
            h.bench(k("at"), "native", per) { var s = 0L; for (t in texts) for (p in pos) s += t[p].code; s }
            h.bench(k("slice"), "scalars", per) { var s = 0L; for (t in texts) for (p in pos) s += cnSlice(t, p.toLong(), p + 8L).codePointAt(0); s }
            h.bench(k("slice"), "native", per) { var s = 0L; for (t in texts) for (p in pos) s += t.substring(p, p + 8)[0].code; s }
            // `zero` holds zeros that the JIT reads again in every round: it cannot move the call out of the loop over the positions.
            val zero = IntArray(pos.size)
            h.bench(k("indexOf"), "scalars", per) { var s = 0L; for (i in texts.indices) for (z in zero) s += cnIndexOf(texts[i + z], needles[i]); s }
            h.bench(k("indexOf"), "native", per) { var s = 0L; for (i in texts.indices) for (z in zero) s += texts[i + z].indexOf(needles[i]); s }
            per = texts.size
            h.bench(k("iterate"), "scalars: codePointAt loop (an Int for each char)", per) { var s = 0L; for (t in texts) s += sumScalars(t); s }
            h.bench(k("iterate"), "native: for (c in s) (UTF-16 units)", per) { var s = 0L; for (t in texts) for (c in t) s += c.code; s }
            h.bench(k("chars()"), "scalars: IntArray", per) { var s = 0L; for (t in texts) { val v = charsOf(t); s += v.size + v[v.size - 1] }; s }
            h.bench(k("chars()"), "scalars: s.codePoints().toArray()", per) { var s = 0L; for (t in texts) { val v = t.codePoints().toArray(); s += v.size + v[v.size - 1] }; s }
            h.bench(k("chars()"), "native: CharArray", per) { var s = 0L; for (t in texts) { val v = t.toCharArray(); s += v.size + v[v.size - 1].code }; s }
            if (n == 65536) {
                // The loop that a TypeScript developer writes: `for (let i = 0; i < s.length; i++) use(s.at(i))`.
                for (m in intArrayOf(4096, 16384)) {
                    val t = cnSlice(texts[0], 0, m.toLong())
                    h.bench("index loop $label $m", "scalars: at(i) for each i", 1) { val c = cnLength(t); var s = 0L; var i = 0L; while (i < c) { s += cnAt(t, i); i++ }; s }
                    h.bench("index loop $label $m", "scalars: for c of s", 1) { sumScalars(t) }
                    h.bench("index loop $label $m", "native: UTF-16 unit at i", 1) { var s = 0L; for (i in 0 until t.length) s += t[i].code; s }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- STR1, STR3: facts
fun scalars(s: String): String = charsOf(s).joinToString(" ") { "U+" + it.toString(16).uppercase().padStart(4, '0') }

fun facts() {
    fun fact(name: String, value: String) = println("FACT\tkotlin\t$name\t$value")
    val samples = listOf("a", "é", "é", "日", "😀", "👍🏽", "🇧🇷", "👨‍👩‍👧")
    fact("01 type of a char", "`Char` is one UTF-16 code unit (2 bytes) and cannot hold U+1F600; a Canoa `char` must be an `Int` code point (4 bytes)")
    fact("02 a value that is not a scalar (U+D800)", if ("\uD800".length == 1) "can exist in a `String` (a lone surrogate) and in an `Int`" else "cannot exist")
    fact("03 native length", samples.joinToString(" ") { it.length.toString() } + " (UTF-16 code units)")
    fact("04 length in scalars (helper)", samples.joinToString(" ") { cnLength(it).toString() })
    fact("05 native: U+00E9 == U+0065 U+0301", ("é" == "é").toString())
    fact("06 native: U+0065 U+0301 starts with U+0065", "é".startsWith("e").toString())
    fact("07 native: U+0065 U+0301 includes U+0065", "é".contains("e").toString())
    fact("08 native: U+FF5E < U+1F600", ("～" < "😀").toString())
    fact("09 native map: keys U+00E9 and U+0065 U+0301", "${hashSetOf("é", "é").size} keys")
    fact("10 native upper case of U+00DF, U+0149", scalars("ß".uppercase()) + " | " + scalars("ŉ".uppercase()))
    fact("11 native lower case of U+0391 U+03A3, U+0130", scalars("ΑΣ".lowercase()) + " | " + scalars("İ".lowercase()))
    val ws = intArrayOf(0x09, 0x0B, 0x1C, 0x1F, 0x85, 0xA0, 0x1680, 0x180E, 0x2028, 0x202F, 0x3000, 0xFEFF)
    fact("12 native trim removes", ws.filter { (it.toChar() + "x").trim() == "x" }.joinToString(" ") { "U+" + it.toString(16).uppercase().padStart(4, '0') })
    fact("13 native split of \"a,b,,c\" by \",\"", "${"a,b,,c".split(",").size} parts")
    fact("14 native split of \"ab\" by \"\"", "${"ab".split("").size} parts")
    val t = "a😀b😀"
    fact("15 at(1), slice(1, 3), indexOf of U+1F600 in \"a\" U+1F600 \"b\" U+1F600 (helpers)",
        scalars(String(Character.toChars(cnAt(t, 1)))) + " | " + scalars(cnSlice(t, 1, 3)) + " | " + cnIndexOf(t, "😀"))
}

// ---------------------------------------------------------------- STR4: one page of 1,000 rows
class Row(val id: Long, val name: String, val qty: Long)

fun pageBuilder(rows: List<Row>, cap: Int): String {
    val out = StringBuilder(cap)
    out.append("<table>\n")
    for (r in rows) {
        out.append("<tr><td>").append(r.id).append("</td><td>").append(r.name).append("</td><td>").append(r.qty).append("</td></tr>\n")
    }
    out.append("</table>\n")
    return out.toString()
}

fun pageBuilderTemplate(rows: List<Row>): String {
    val out = StringBuilder(65536)
    out.append("<table>\n")
    for (r in rows) out.append("<tr><td>${r.id}</td><td>${r.name}</td><td>${r.qty}</td></tr>\n")
    out.append("</table>\n")
    return out.toString()
}

fun pageJoin(rows: List<Row>): String =
    "<table>\n" + rows.joinToString("") { "<tr><td>${it.id}</td><td>${it.name}</td><td>${it.qty}</td></tr>\n" } + "</table>\n"

fun pagePlus(rows: List<Row>): String {
    var out = "<table>\n"
    for (r in rows) out += "<tr><td>${r.id}</td><td>${r.name}</td><td>${r.qty}</td></tr>\n"
    out += "</table>\n"
    return out
}

fun pagePlusPieces(rows: List<Row>): String {
    var out = ""
    out += "<table>\n"
    for (r in rows) {
        out += "<tr><td>"
        out += r.id
        out += "</td><td>"
        out += r.name
        out += "</td><td>"
        out += r.qty
        out += "</td></tr>\n"
    }
    out += "</table>\n"
    return out
}

fun page(h: TextH) {
    val rows = List(1000) { Row(it + 1L, "Product ${it + 1}", ((it + 1L) * 7919) % 1000) }
    h.bench("page", "StringBuilder, chained append, capacity 64 kB (STR4)", 1) { pageBuilder(rows, 65536).length.toLong() }
    h.bench("page", "StringBuilder, chained append, no capacity", 1) { pageBuilder(rows, 16).length.toLong() }
    h.bench("page", "StringBuilder, one template for each row", 1) { pageBuilderTemplate(rows).length.toLong() }
    h.bench("page", "rows.joinToString", 1) { pageJoin(rows).length.toLong() }
    h.bench("page", "`out += template` on a String, for each row", 1) { pagePlus(rows).length.toLong() }
    h.bench("page", "`out += piece` on a String, for each piece", 1) { pagePlusPieces(rows).length.toLong() }
}

fun main(args: Array<String>) {
    val h = TextH()
    when (args.firstOrNull()) {
        "facts" -> facts()
        "ops" -> ops(h)
        "page" -> page(h)
        else -> { facts(); ops(h); page(h) }
    }
}
