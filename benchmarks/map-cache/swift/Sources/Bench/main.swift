guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 10_000_000 else {
    fatalError("size must be an integer from 0 to 10000000")
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var counts: [String: Int] = [:]
    var hits = 0
    for i in 0..<n {
        counts["w\(i * 7919 % 127)", default: 0] += 1
        hits += counts["w\(i * 31 % 181)"] ?? 0
    }
    print("\(counts.count) \(hits)")
}

run()
