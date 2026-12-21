guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 10_000_000 else {
    fatalError("size must be an integer from 0 to 10000000")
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
    items.reserveCapacity(10000)
    var total = 0
    for i in 0..<10000 {
        let qty = i % 7
        items.append(Item(id: i, name: "item \(i)", qty: qty, tags: ["new", "stock"]))
        total += qty
    }
    return State(items: items, total: total, version: 0, meta: Meta(owner: "bench", labels: ["a", "b"]))
}

func action(_ i: Int) -> Action {
    let id = i * 7919 % 10000
    if i % 2000 == 1999 { return .clear }
    if i % 10 == 9 { return .rename(id: id, name: "renamed \(i)") }
    return .add(id: id, amount: i % 13 + 1)
}

func apply(_ state: inout State, _ action: Action) {
    switch action {
    case .add(let id, let amount):
        state.items[id].qty += amount
        state.total += amount
    case .rename(let id, let name):
        state.items[id].name = name
    case .clear:
        for index in state.items.indices {
            state.items[index].qty = 0
        }
        state.total = 0
    }
    state.version += 1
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
    for i in 0..<n {
        apply(&state, action(i))
    }
    print(checksum(state))
}

run()
