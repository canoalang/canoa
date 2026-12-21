guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 1_000_000 else {
    fatalError("size must be an integer from 0 to 1000000")
}

struct Rec {
    var id = 0
    var name = ""
    var score = 0
    var active = false
    var tags: [String] = []
}

// A hand-written parser over the UTF-8 bytes; fields may come in any order.
struct Parser {
    let bytes: [UInt8]
    var pos = 0

    mutating func skip() {
        while pos < bytes.count, bytes[pos] == 32 || bytes[pos] == 10 || bytes[pos] == 13 || bytes[pos] == 9 { pos += 1 }
    }

    mutating func expect(_ byte: UInt8) {
        skip()
        precondition(pos < bytes.count && bytes[pos] == byte, "bad json")
        pos += 1
    }

    mutating func peek() -> UInt8 {
        skip()
        return bytes[pos]
    }

    mutating func int() -> Int {
        skip()
        var negative = false
        if bytes[pos] == 45 { negative = true; pos += 1 }
        var value = 0
        while pos < bytes.count, bytes[pos] >= 48, bytes[pos] <= 57 {
            value = value * 10 + Int(bytes[pos] - 48)
            pos += 1
        }
        return negative ? -value : value
    }

    mutating func bool() -> Bool {
        skip()
        if bytes[pos] == 116 { pos += 4; return true }
        pos += 5
        return false
    }

    mutating func string() -> String {
        expect(34)
        var out: [UInt8] = []
        while bytes[pos] != 34 {
            if bytes[pos] == 92 {
                pos += 1
                switch bytes[pos] {
                case 110: out.append(10)
                case 116: out.append(9)
                case 114: out.append(13)
                default: out.append(bytes[pos])
                }
            } else {
                out.append(bytes[pos])
            }
            pos += 1
        }
        pos += 1
        return String(decoding: out, as: UTF8.self)
    }

    mutating func tags() -> [String] {
        expect(91)
        var result: [String] = []
        if peek() == 93 { pos += 1; return result }
        while true {
            result.append(string())
            if peek() == 44 { pos += 1 } else { break }
        }
        expect(93)
        return result
    }

    mutating func rec() -> Rec {
        expect(123)
        var rec = Rec()
        while true {
            let key = string()
            expect(58)
            switch key {
            case "id": rec.id = int()
            case "name": rec.name = string()
            case "score": rec.score = int()
            case "active": rec.active = bool()
            case "tags": rec.tags = tags()
            default: fatalError("unknown field")
            }
            if peek() == 44 { pos += 1 } else { break }
        }
        expect(125)
        return rec
    }

    mutating func recs() -> [Rec] {
        expect(91)
        var result: [Rec] = []
        if peek() == 93 { pos += 1; return result }
        while true {
            result.append(rec())
            if peek() == 44 { pos += 1 } else { break }
        }
        expect(93)
        return result
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var text = "["
    for i in 0..<n {
        if i > 0 { text += "," }
        let name = i % 10 == 0 ? "say \\\"hi\\\" \(i)" : "user \(i)"
        text += "{\"id\":\(i),\"name\":\"\(name)\",\"score\":\(i * 37 % 1000),\"active\":\(i % 3 == 0),\"tags\":[\"a\",\"t\(i % 10)\"]}"
    }
    text += "]"
    var parser = Parser(bytes: Array(text.utf8))
    let recs = parser.recs()
    var digest = 0
    for rec in recs {
        digest = (digest * 31 + rec.id + rec.score + rec.tags.count) % 1_000_000_007
        if rec.active { digest += 1 }
        if rec.name.hasPrefix("say") { digest += 2 }
    }
    print("\(recs.count) \(digest)")
}

run()
