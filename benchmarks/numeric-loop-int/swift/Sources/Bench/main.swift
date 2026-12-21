guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 100_000_000 else {
    fatalError("size must be an integer from 0 to 100000000")
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var value = 0
    var hash = 7
    for _ in 0..<n {
        hash = (hash &* 31 &+ value) % 1_000_000_007
        value &+= 1
    }
    print(hash)
}

run()
