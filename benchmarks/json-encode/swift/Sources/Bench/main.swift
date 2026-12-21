guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 1_000_000 else {
    fatalError("size must be an integer from 0 to 1000000")
}

struct Rec {
    var id: Int
    var name: String
    var score: Int
    var active: Bool
    var tags: [String]
}

// A direct writer into a byte buffer; only the quote and the backslash need an escape here.
struct Writer {
    var bytes: [UInt8] = []

    mutating func write(_ text: String) {
        bytes.append(contentsOf: text.utf8)
    }

    mutating func string(_ text: String) {
        bytes.append(34)
        for byte in text.utf8 {
            if byte == 34 || byte == 92 { bytes.append(92) }
            bytes.append(byte)
        }
        bytes.append(34)
    }

    mutating func record(_ rec: Rec) {
        write("{\"id\":\(rec.id),\"name\":")
        string(rec.name)
        write(",\"score\":\(rec.score),\"active\":\(rec.active),\"tags\":[")
        for (index, tag) in rec.tags.enumerated() {
            if index > 0 { bytes.append(44) }
            string(tag)
        }
        write("]}")
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var recs: [Rec] = []
    recs.reserveCapacity(n)
    for i in 0..<n {
        let name = i % 10 == 0 ? "say \"hi\" \(i)" : "user \(i)"
        recs.append(Rec(id: i, name: name, score: i * 37 % 1000, active: i % 3 == 0, tags: ["a", "t\(i % 10)"]))
    }
    var writer = Writer()
    writer.bytes.append(91)
    for (index, rec) in recs.enumerated() {
        if index > 0 { writer.bytes.append(44) }
        writer.record(rec)
    }
    writer.bytes.append(93)
    print("\(writer.bytes.count) \(String(decoding: writer.bytes.prefix(100), as: UTF8.self))")
}

run()
