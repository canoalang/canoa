guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 1_000_000 else {
    fatalError("size must be an integer from 0 to 1000000")
}

struct Row {
    var id: Int
    var name: String
    var email: String
    var score: Int
    var active: Bool
}

func makeName(_ i: Int) -> String {
    switch i % 10 {
    case 3: return "Tom & \"Jerry\" <\(i)>"
    case 7: return "O'Neil \(i)"
    default: return "User \(i)"
    }
}

// The page is a byte buffer; one scan of the bytes of each text.
struct Writer {
    var bytes: [UInt8] = []

    mutating func write(_ text: String) {
        bytes.append(contentsOf: text.utf8)
    }

    mutating func escape(_ text: String) {
        for byte in text.utf8 {
            switch byte {
            case 38: write("&amp;")
            case 60: write("&lt;")
            case 62: write("&gt;")
            case 34: write("&quot;")
            case 39: write("&#39;")
            default: bytes.append(byte)
            }
        }
    }

    mutating func cell(_ text: String) {
        write("<td>")
        escape(text)
        write("</td>")
    }

    mutating func renderRow(_ row: Row) {
        write("<tr class=\"\(row.active ? "on" : "off")\"><td>\(row.id)</td>")
        cell(row.name)
        cell(row.email)
        write("<td>\(row.score)</td></tr>\n")
    }

    mutating func renderPage(_ title: String, _ rows: [Row]) {
        write("<h1>")
        escape(title)
        write("</h1>\n<table data-rows=\"\(rows.count)\">\n")
        for row in rows { renderRow(row) }
        write("</table>\n")
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var rows: [Row] = []
    rows.reserveCapacity(n)
    for i in 0..<n {
        rows.append(Row(id: i, name: makeName(i), email: "user\(i)@example.com", score: i % 100, active: i % 3 == 0))
    }
    var writer = Writer()
    writer.renderPage("Users <all>", rows)
    print(writer.bytes.count)
}

run()
