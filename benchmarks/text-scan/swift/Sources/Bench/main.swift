guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 100_000 else {
    fatalError("size must be an integer from 0 to 100000")
}

// A number from the digits in bytes[from..<to]; 0 when the field is not a number.
func number(_ bytes: [UInt8], _ from: Int, _ to: Int) -> Int {
    guard from < to else { return 0 }
    var value = 0
    for index in from..<to {
        let byte = bytes[index]
        guard byte >= 48, byte <= 57 else { return 0 }
        value = value * 10 + Int(byte - 48)
    }
    return value
}

// The text is scanned as UTF-8 bytes: the end of the line, then the two commas of its fields.
func run() {
    let text = Array((0..<3000).map { "\($0),user\($0),\($0 * 37 % 1000)" }.joined(separator: "\n").utf8)
    let prefix = Array("user1".utf8)
    var digest = 0
    for round in 0..<n {
        var start = 0
        while start <= text.count {
            var end = start
            while end < text.count && text[end] != 10 { end += 1 }
            var comma1 = start
            while comma1 < end && text[comma1] != 44 { comma1 += 1 }
            var comma2 = comma1 + 1
            while comma2 < end && text[comma2] != 44 { comma2 += 1 }
            let id = number(text, start, comma1)
            let score = number(text, comma2 + 1, end)
            digest = (digest * 31 + id + score + round) % 1_000_000_007
            if comma2 - comma1 - 1 >= prefix.count && text[(comma1 + 1)..<(comma1 + 1 + prefix.count)].elementsEqual(prefix) {
                digest += 1
            }
            start = end + 1
        }
    }
    print(digest)
}

run()
