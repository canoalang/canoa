guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 1_000_000 else {
    fatalError("size must be an integer from 0 to 1000000")
}

struct Entry {
    var key: String
    var lines: [String]
}

struct Cache {
    var entries: [String: Entry] = [:]
    var hits = 0

    mutating func lookup(_ key: String) -> [String]? {
        guard let entry = entries[key] else { return nil }
        hits += 1
        return entry.lines
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var cache = Cache()
    for k in 0..<20 {
        let lines = (0..<20).map { "line \(k).\($0)" }
        cache.entries["k\(k)"] = Entry(key: "k\(k)", lines: lines)
    }
    var digest = 0
    for i in 0..<n {
        if let lines = cache.lookup("k\(i % 24)") {
            digest = (digest * 31 + lines.count + (lines[i % 20].hasSuffix("7") ? 1 : 0)) % 1_000_000_007
        }
    }
    print("\(digest) \(cache.hits)")
}

run()
