// Hand-written as the Kotlin emitter would print 04-ssr-table.canoa (draft 1: VAL3..VAL8, TGT5).
// `TextWriter` is the `StringBuilder` itself (STR4): `w.write(x)` is `w.append(x)`.
@file:JvmName("MainKt")

class Row(var id: Long, var name: String, var email: String, var score: Double, var active: Boolean) {
  fun copy(): Row = Row(id, name, email, score, active)
  override fun equals(other: Any?): Boolean =
    other is Row && id == other.id && name == other.name && email == other.email && score == other.score && active == other.active
  override fun hashCode(): Int =
    31 * (31 * (31 * (31 * id.hashCode() + name.hashCode()) + email.hashCode()) + score.hashCode()) + active.hashCode()
}

class Page(var title: String, var rows: MutableList<Row>) {
  fun copy(): Page = Page(title, cnCopyList(rows) { it.copy() })
  override fun equals(other: Any?): Boolean = other is Page && title == other.title && rows == other.rows
  override fun hashCode(): Int = 31 * title.hashCode() + rows.hashCode()
}

fun makePage(n: Long): Page {
  val rows: MutableList<Row> = ArrayList()
  for (i in 0L until n) {
    val name = if (i % 10 == 3L) "Tom & \"Jerry\" <$i>" else "User $i"
    rows.add(Row(i, name, "user$i@example.com", i * 0.5, i % 3 == 0L))
  }
  return Page("Users <all>", rows)
}

// &w: the writer is passed itself. text: read-only.
fun writeEscaped(w: TextWriter, text: String) {
  if (!(text.contains("&") || text.contains("<") || text.contains(">") || text.contains("\""))) {
    w.append(text)
    return
  }
  w.append(text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;"))
}

fun renderCell(w: TextWriter, text: String) {
  w.append("<td>")
  writeEscaped(w, text)
  w.append("</td>")
}

fun renderRow(w: TextWriter, row: Row) {
  // By the letter the template is a temporary string and `write` copies it (F4-1).
  w.append("<tr class=\"${if (row.active) "on" else "off"}\"><td>${row.id}</td>")
  renderCell(w, row.name)
  renderCell(w, row.email)
  w.append("<td>${cnFloatText(row.score)}</td></tr>\n")
}

fun renderPage(w: TextWriter, page: Page) {
  w.append("<h1>")
  writeEscaped(w, page.title)
  w.append("</h1>\n<table data-rows=\"${page.rows.size}\">\n")
  for (row in page.rows) {
    renderRow(w, row)
  }
  w.append("</table>\n")
}

fun render(page: Page): String {
  val w = TextWriter()
  renderPage(w, page)
  return w.toString() // the characters are copied into the string (F4-2; the JVM has no form that moves them)
}

fun main() {
  val page = makePage(1000)
  val html = render(page)
  val lines = html.split("\n")
  println(lines.size)
  println(lines[0])
  println(lines[1])
  println(lines[2])
  println(lines[5])
  println(lines[1001])
  println(cnStrLen(html))
}
