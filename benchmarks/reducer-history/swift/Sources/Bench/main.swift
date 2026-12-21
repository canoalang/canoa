guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 10_000 else {
    fatalError("size must be an integer from 0 to 10000")
}

struct Item {
    var id: Int
    var name: String
    var qty: Int
    var tags: [String]
}

struct Meta {
    var owner: String
    var labels: [String]
}

struct State {
    var items: [Item]
    var total: Int
    var version: Int
    var meta: Meta
}

enum Action {
    case add(id: Int, amount: Int)
    case rename(id: Int, name: String)
    case clear
}

func initial() -> State {
    var items: [Item] = []
    items.reserveCapacity(500)
    var total = 0
    for i in 0..<500 {
        let qty = i % 7
        items.append(Item(id: i, name: "item \(i)", qty: qty, tags: ["new", "stock"]))
        total += qty
    }
    return State(items: items, total: total, version: 0, meta: Meta(owner: "bench", labels: ["a", "b"]))
}

func action(_ i: Int) -> Action {
    let id = i * 7919 % 500
    if i % 200 == 199 { return .clear }
    if i % 10 == 9 { return .rename(id: id, name: "renamed \(i)") }
    return .add(id: id, amount: i % 13 + 1)
}

func reduce(_ state: State, _ action: Action) -> State {
    switch action {
    case .add(let id, let amount):
        return State(
            items: state.items.map { $0.id == id ? Item(id: $0.id, name: $0.name, qty: $0.qty + amount, tags: $0.tags) : $0 },
            total: state.total + amount, version: state.version + 1, meta: state.meta)
    case .rename(let id, let name):
        return State(
            items: state.items.map { $0.id == id ? Item(id: $0.id, name: name, qty: $0.qty, tags: $0.tags) : $0 },
            total: state.total, version: state.version + 1, meta: state.meta)
    case .clear:
        return State(
            items: state.items.map { Item(id: $0.id, name: $0.name, qty: 0, tags: $0.tags) },
            total: 0, version: state.version + 1, meta: state.meta)
    }
}

func checksum(_ state: State) -> Int {
    var sum = 0
    for it in state.items {
        sum = (sum * 31 + it.qty + it.id) % 1_000_000_007
        if it.name.hasPrefix("renamed") { sum += 1 }
    }
    return sum + state.total + state.version
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var state = initial()
    var history: [State] = []
    for i in 0..<n {
        history.append(state)
        state = reduce(state, action(i))
    }
    var versions = 0
    var totals = 0
    for old in history {
        versions += old.version
        totals += old.total
    }
    print("\(checksum(state)) \(history.count) \(versions) \(totals)")
}

run()
