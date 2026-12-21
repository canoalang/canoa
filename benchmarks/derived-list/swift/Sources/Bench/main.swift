guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 4_000_000 else {
    fatalError("size must be an integer from 0 to 4000000")
}
struct Item {
    let id: Int
    let qty: Int
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var items: [Item] = []
    items.reserveCapacity(n)
    for i in 0..<n {
        items.append(Item(id: i, qty: i * 7 % 100))
    }
    var digest = 0
    for round in 0..<10 {
        var sum = 0
        for it in items where (it.qty + round) % 3 == 0 {
            sum += it.id
        }
        digest += sum
    }
    print(digest)
}

run()
