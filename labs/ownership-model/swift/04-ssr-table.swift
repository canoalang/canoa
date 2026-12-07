// Hand-written as the Swift emitter would print 04-ssr-table.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).

public nonisolated struct Row: Sendable, Equatable {
  public var id: Int
  public var name: String
  public var email: String
  public var score: Double
  public var active: Bool
  public init(id: Int, name: String, email: String, score: Double, active: Bool) {
    self.id = id
    self.name = name
    self.email = email
    self.score = score
    self.active = active
  }
}

public nonisolated struct Page: Sendable, Equatable {
  public var title: String
  public var rows: [Row]
  public init(title: String, rows: [Row]) {
    self.title = title
    self.rows = rows
  }
}

@MainActor public func makePage(_ n: Int) -> Page {
  var rows: [Row] = []
  for i in 0..<n {
    let name = i % 10 == 3 ? "Tom & \"Jerry\" <\(i)>" : "User \(i)"
    rows.append(Row(id: i, name: name, email: "user\(i)@example.com", score: Double(i) * 0.5, active: i % 3 == 0))
  }
  return Page(title: "Users <all>", rows: rows)
}

// &w: `inout`. text: read-only.
@MainActor func writeEscaped(_ w: inout TextWriter, _ text: String) {
  if !(cnIncludesByte(text, 38) || cnIncludesByte(text, 60) || cnIncludesByte(text, 62) || cnIncludesByte(text, 34)) {
    w.write(text)
    return
  }
  w.write(cnReplaceAll(cnReplaceAll(cnReplaceAll(cnReplaceAll(text, "&", "&amp;"), "<", "&lt;"), ">", "&gt;"), "\"", "&quot;"))
}

@MainActor func renderCell(_ w: inout TextWriter, _ text: String) {
  w.write("<td>")
  writeEscaped(&w, text) // an `inout` parameter is passed on with `&`
  w.write("</td>")
}

@MainActor func renderRow(_ w: inout TextWriter, _ row: Row) {
  // By the letter the template is a temporary string and `write` copies it (F4-1).
  w.write("<tr class=\"\(row.active ? "on" : "off")\"><td>\(row.id)</td>")
  renderCell(&w, row.name)
  renderCell(&w, row.email)
  w.write("<td>\(cnFloatText(row.score))</td></tr>\n")
}

@MainActor func renderPage(_ w: inout TextWriter, _ page: Page) {
  w.write("<h1>")
  writeEscaped(&w, page.title)
  w.write("</h1>\n<table data-rows=\"\(page.rows.count)\">\n")
  for row in page.rows {
    renderRow(&w, row)
  }
  w.write("</table>\n")
}

@MainActor public func render(_ page: Page) -> String {
  var w = TextWriter()
  renderPage(&w, page)
  return w.toString() // the bytes are copied into the string (F4-2; no Swift form moves them)
}

@main @MainActor struct Main {
  static func main() {
    let page = makePage(1000)
    let html = render(page)
    let lines = cnSplit(html, "\n")
    print(lines.count)
    print(lines[0])
    print(lines[1])
    print(lines[2])
    print(lines[5])
    print(lines[1001])
    print(cnStrLen(html))
  }
}
