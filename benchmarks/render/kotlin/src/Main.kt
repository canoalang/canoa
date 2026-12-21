private class Row(val id: Int, val name: String, val email: String, val score: Int, val active: Boolean)

private fun makeName(i: Int): String = when (i % 10) {
    3 -> "Tom & \"Jerry\" <$i>"
    7 -> "O'Neil $i"
    else -> "User $i"
}

// One scan; the text is copied in pieces between the characters that need an entity.
private fun escape(out: StringBuilder, text: String) {
    var last = 0
    for (i in text.indices) {
        val entity = when (text[i]) {
            '&' -> "&amp;"
            '<' -> "&lt;"
            '>' -> "&gt;"
            '"' -> "&quot;"
            '\'' -> "&#39;"
            else -> continue
        }
        out.append(text, last, i).append(entity)
        last = i + 1
    }
    out.append(text, last, text.length)
}

private fun cell(out: StringBuilder, text: String) {
    out.append("<td>")
    escape(out, text)
    out.append("</td>")
}

private fun renderRow(out: StringBuilder, row: Row) {
    out.append("<tr class=\"").append(if (row.active) "on" else "off").append("\"><td>").append(row.id).append("</td>")
    cell(out, row.name)
    cell(out, row.email)
    out.append("<td>").append(row.score).append("</td></tr>\n")
}

private fun renderPage(out: StringBuilder, title: String, rows: List<Row>) {
    out.append("<h1>")
    escape(out, title)
    out.append("</h1>\n<table data-rows=\"").append(rows.size).append("\">\n")
    for (row in rows) renderRow(out, row)
    out.append("</table>\n")
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..1_000_000)
    val rows = ArrayList<Row>(n)
    for (i in 0 until n) rows.add(Row(i, makeName(i), "user$i@example.com", i % 100, i % 3 == 0))
    val out = StringBuilder()
    renderPage(out, "Users <all>", rows)
    println(out.length)
}
