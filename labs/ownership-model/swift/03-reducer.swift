// Hand-written as the Swift emitter would print 03-reducer.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).
// A public type needs a written `init`: Swift gives the memberwise `init` only inside the module.

public nonisolated struct Item: Sendable, Equatable {
  public var id: Int
  public var name: String
  public var qty: Int
  public var tags: [String]
  public init(id: Int, name: String, qty: Int, tags: [String]) {
    self.id = id
    self.name = name
    self.qty = qty
    self.tags = tags
  }
}

public nonisolated struct Meta: Sendable, Equatable {
  public var owner: String
  public var labels: [String]
  public init(owner: String, labels: [String]) {
    self.owner = owner
    self.labels = labels
  }
}

public nonisolated struct State: Sendable, Equatable {
  public var items: [Item]
  public var total: Int
  public var version: Int
  public var meta: Meta
  public init(items: [Item], total: Int, version: Int, meta: Meta) {
    self.items = items
    self.total = total
    self.version = version
    self.meta = meta
  }
}

public nonisolated enum Action: Sendable, Equatable {
  case add(id: Int, amount: Int)
  case rename(id: Int, name: String)
  case clear
}

@MainActor public func initial(_ n: Int) -> State {
  var items: [Item] = []
  var total = 0
  for i in 0..<n {
    let qty = i % 7
    items.append(Item(id: i, name: "item \(i)", qty: qty, tags: ["new", "stock"]))
    total = total + qty
  }
  return State(items: items, total: total, version: 0, meta: Meta(owner: "lab", labels: ["a", "b"])) // items -> MOVE
}

@MainActor public func script(_ n: Int, _ count: Int) -> [Action] {
  var out: [Action] = []
  for i in 0..<count {
    let id = (i * 7919) % n
    if i % 10 == 9 {
      out.append(.rename(id: id, name: "renamed \(i)"))
    } else if i == 25 {
      out.append(.clear)
    } else {
      out.append(.add(id: id, amount: i + 1))
    }
  }
  return out
}

// Style 1: change in place. &state: `inout`. action: read-only.
@MainActor public func apply(_ state: inout State, _ action: Action) {
  switch action {
  case .add(let id, let amount):
    state.items[id].qty = state.items[id].qty + amount
    state.total = state.total + amount
  case .rename(let id, let name):
    state.items[id].name = name // a string is shared: no copy exists
  case .clear:
    for i in state.items.indices {
      state.items[i].qty = 0
    }
    state.total = 0
  }
  state.version = state.version + 1
}

// Style 2: the immutable style. By the letter `state` is read-only. Every copy that the letter asks for
// (`meta`, every item) is a plain expression in Swift: it costs one retain for each buffer, no allocation.
// A spread has no Swift form: the emitter prints every field.
@MainActor public func reduce(_ state: State, _ action: Action) -> State {
  switch action {
  case .add(let id, let amount):
    return State(
      items: state.items.map { it in it.id == id ? Item(id: it.id, name: it.name, qty: it.qty + amount, tags: it.tags) : it },
      total: state.total + amount,
      version: state.version + 1,
      meta: state.meta)
  case .rename(let id, let name):
    return State(
      items: state.items.map { it in it.id == id ? Item(id: it.id, name: name, qty: it.qty, tags: it.tags) : it },
      total: state.total,
      version: state.version + 1,
      meta: state.meta)
  case .clear:
    return State(
      items: state.items.map { it in Item(id: it.id, name: it.name, qty: 0, tags: it.tags) },
      total: 0,
      version: state.version + 1,
      meta: state.meta)
  }
}

// The loop reads `state.items` and the body changes `state.total`. `for it in` takes its own reference of the
// array, so the letter (a copy, by root) and the refined rule (a view, by path) print the same text.
@MainActor public func recount(_ state: inout State) {
  state.total = 0
  for it in state.items {
    state.total = state.total + it.qty
  }
}

@MainActor public func checksum(_ state: State) -> Int {
  var sum = 0
  for it in state.items {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if it.name.hasPrefix("renamed") {
      sum = sum + 1
    }
  }
  return sum + state.total + state.version
}

@main @MainActor struct Main {
  static func main() {
    let n = 10000
    let actions = script(n, 40)

    var a = initial(n)
    for action in actions {
      apply(&a, action)
    }
    print("in place:  total \(a.total) version \(a.version) checksum \(checksum(a))")

    var b = initial(n)
    for action in actions {
      b = reduce(b, action)
    }
    print("immutable: total \(b.total) version \(b.version) checksum \(checksum(b))")
    print("same result: \(a == b)")

    var history: [State] = []
    var c = initial(n)
    for action in actions {
      history.append(c) // COPY: one retain of the array of items; no item is copied
      c = reduce(c, action)
    }
    var versions = 0
    var totals = 0
    for old in history {
      versions = versions + old.version
      totals = totals + old.total
    }
    print("history: \(history.count) states, versions \(versions), totals \(totals), first \(history[0].total), last \(history[39].total)")
    print("current: total \(c.total) version \(c.version) same \(c == a)")

    var log: [State] = []
    var d = initial(n)
    for action in actions {
      log.append(d) // COPY: one retain. The next `apply` then copies the array of items (copy on write).
      apply(&d, action)
    }
    print("log: \(log.count) states, same history \(log == history)")

    recount(&a)
    print("recount: \(a.total)")
  }
}
