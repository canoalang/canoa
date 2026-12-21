guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 1_000_000 else {
    fatalError("size must be an integer from 0 to 1000000")
}

struct Item {
    var id: Int
    var qty: Int
}

struct State {
    var items: [Item]
    var total: Int
}

func recount(_ state: inout State) {
    var total = 0
    for it in state.items {
        total += it.qty
    }
    state.total = total
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var state = State(items: (0..<10000).map { Item(id: $0, qty: $0 % 7) }, total: 0)
    var digest = 0
    for round in 0..<n {
        state.items[round * 7919 % 10000].qty += round % 5 + 1
        recount(&state)
        digest = (digest * 31 + state.total) % 1_000_000_007
    }
    print("\(digest) \(state.total)")
}

run()
