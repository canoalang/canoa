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

struct State {
    var items: [Item]
    var owner: String
    var labels: [String]
}

struct View {
    var owner: String
    var labels: [String]
    var count: Int
    var first: Item
}

func viewOf(_ state: State, _ i: Int) -> View {
    View(owner: state.owner, labels: state.labels, count: state.items.count, first: state.items[i % state.items.count])
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    let items = (0..<10).map { Item(id: $0, name: "item \($0)", qty: $0 % 7, tags: ["new", "stock"]) }
    let labels = (0..<10).map { "label \($0)" }
    let state = State(items: items, owner: "bench", labels: labels)
    var digest = 0
    for i in 0..<n {
        let view = viewOf(state, i)
        digest = (digest * 31 + view.labels.count + view.count + view.first.qty + view.first.id + view.owner.utf8.count) % 1_000_000_007
    }
    print(digest)
}

run()
