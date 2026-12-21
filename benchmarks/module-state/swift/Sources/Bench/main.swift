guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 100_000_000 else {
    fatalError("size must be an integer from 0 to 100000000")
}

struct State {
    var counter = 0
    var values = Array(0..<1000)

    mutating func bump(_ step: Int) {
        counter += step
    }

    mutating func record() {
        let slot = counter % 1000
        values[slot] = (values[slot] + counter) % 1_000_003
    }

    func peek() -> Int {
        let slot = counter * 7 % 1000
        return counter + values[slot]
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var state = State()
    var digest = 0
    for i in 0..<n {
        state.bump(i % 7 + 1)
        state.record()
        digest = (digest * 31 + state.peek()) % 1_000_000_007
    }
    print("\(digest) \(state.values.reduce(0, +))")
}

run()
