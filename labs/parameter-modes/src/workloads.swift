let TRACE = true
let MOD = 1_000_000_007
nonisolated struct Copies { var nodes = 0; var elements = 0 }
nonisolated struct Item { var id: Int; var name: String; var qty: Int; var tags: [String] }
nonisolated struct Meta { var owner: String; var labels: [String] }
nonisolated struct State { var items: [Item]; var total: Int; var version: Int; var meta: Meta }
nonisolated enum Action { case add(Int, Int), rename(Int, String), clear }
nonisolated struct Draft { var title: String; var lines: [String] }
nonisolated enum Doc { case empty, editing(Draft, Bool), saved(Draft, Int), failed(String) }
nonisolated enum Event { case open(String), typeLine(String), save, fail(String) }
nonisolated enum Mode: String { case reference; case everyPath = "every"; case somePath = "some"; case twoEntries = "two"; case takeOver = "take" }

@MainActor func copyState(_ state: borrowing State, _ copies: inout Copies) -> State {
  if TRACE {
    copies.nodes += state.items.count + 2
    copies.elements += state.items.count + state.meta.labels.count + state.items.reduce(0) { $0 + $1.tags.count }
  }
  return copy state
}
@MainActor func copyDraft(_ draft: borrowing Draft, _ copies: inout Copies) -> Draft {
  if TRACE { copies.nodes += 1; copies.elements += draft.lines.count }
  return copy draft
}
@MainActor func copyDoc(_ doc: borrowing Doc, _ copies: inout Copies) -> Doc {
  if TRACE {
    copies.nodes += 1
    switch doc {
    case .editing(let draft, _), .saved(let draft, _): copies.nodes += 1; copies.elements += draft.lines.count
    default: break
    }
  }
  return copy doc
}
@MainActor func initial() -> State {
  let items = (0..<10_000).map { Item(id: $0, name: "item \($0)", qty: $0 % 7, tags: ["new", "stock"]) }
  return State(items: items, total: items.reduce(0) { $0 + $1.qty }, version: 0, meta: Meta(owner: "lab", labels: ["a", "b"]))
}
@MainActor func action(_ i: Int) -> Action {
  let id = i * 7919 % 10_000
  if i % 10 == 9 { return .rename(id, "renamed \(i)") }
  if i == 25 { return .clear }
  return .add(id, i + 1)
}
// A native map preserves Swift's value and copy-on-write behavior.
@MainActor func reduceOwned(_ state: consuming State, _ action: Action) -> State {
  let total: Int
  switch action { case .add(_, let amount): total = state.total + amount; case .clear: total = 0; case .rename: total = state.total }
  let items = state.items.map { item in
    var next = item
    switch action {
    case .add(let id, let amount) where item.id == id: next.qty += amount
    case .rename(let id, let name) where item.id == id: next.name = name
    case .clear: next.qty = 0
    default: break
    }
    return next
  }
  return State(items: items, total: total, version: state.version + 1, meta: state.meta)
}
@MainActor func reduceReadonly(_ state: borrowing State, _ action: Action, _ copies: inout Copies) -> State {
  reduceOwned(copyState(state, &copies), action)
}
@MainActor func checksum(_ state: borrowing State) -> Int {
  var hash = 0
  for item in state.items {
    hash = (hash * 31 + item.qty + item.id) % MOD
    if item.name.hasPrefix("renamed") { hash += 1 }
  }
  return hash + state.total + state.version
}
@MainActor func reducer(_ history: Bool, _ copies: inout Copies) -> Int {
  var state = initial()
  var old: [State] = []
  for i in 0..<40 {
    if history { old.append(copyState(state, &copies)) }
    state = reduceOwned(consume state, action(i))
  }
  var digest = checksum(state)
  if history { digest += old.reduce(0) { $0 + $1.version + $1.total } + old[0].total + old[39].total }
  return digest % MOD
}
@MainActor func retainedReducer(_ mode: Mode, _ copies: inout Copies) -> Int {
  let before = initial()
  var after = mode == .twoEntries ? reduceReadonly(before, .add(0, 5), &copies) : reduceOwned(copyState(before, &copies), .add(0, 5))
  let digest = checksum(after)
  after.items[0].tags[0] = "changed"
  precondition(before.items[0].tags[0] == "new", "reducer input aliases result")
  after.meta.labels[0] = "changed"
  precondition(before.meta.labels[0] == "a", "reducer metadata aliases result")
  precondition(before.meta.owner == "lab")
  return digest
}
@MainActor func stepOwned(_ doc: consuming Doc, _ event: Event) -> Doc {
  switch consume doc {
  case .empty:
    if case .open(let title) = event { return .editing(Draft(title: title, lines: []), false) }
    return .empty
  case .editing(var draft, let dirty):
    switch event {
    case .typeLine(let line): draft.lines.append(line); return .editing(draft, true)
    case .save: return dirty ? .saved(draft, 1) : .editing(draft, false)
    case .fail(let reason): return .failed(reason)
    case .open: return .editing(draft, dirty)
    }
  case .saved(var draft, let revision):
    switch event {
    case .typeLine(let line): draft.lines.append(line); return .editing(draft, true)
    case .save: return .saved(draft, revision + 1)
    default: return .saved(draft, revision)
    }
  case .failed(let reason): return .failed(reason)
  }
}
@MainActor func stepReadonly(_ doc: borrowing Doc, _ event: Event, _ copies: inout Copies) -> Doc {
  switch doc {
  case .empty:
    if case .open(let title) = event { return .editing(Draft(title: title, lines: []), false) }
    return copyDoc(doc, &copies)
  case .editing(let draft, let dirty):
    switch event {
    case .typeLine(let line): var next = copyDraft(draft, &copies); next.lines.append(line); return .editing(next, true)
    case .save: return dirty ? .saved(copyDraft(draft, &copies), 1) : copyDoc(doc, &copies)
    case .fail(let reason): return .failed(reason)
    case .open: return copyDoc(doc, &copies)
    }
  case .saved(let draft, let revision):
    switch event {
    case .typeLine(let line): var next = copyDraft(draft, &copies); next.lines.append(line); return .editing(next, true)
    case .save: return .saved(copyDraft(draft, &copies), revision + 1)
    default: return copyDoc(doc, &copies)
    }
  case .failed: return copyDoc(doc, &copies)
  }
}
@MainActor func text(_ doc: borrowing Doc) -> String {
  switch doc {
  case .empty: return "E"
  case .editing(let draft, let dirty): return "D:\(draft.title):\(dirty ? 1 : 0):\(draft.lines.joined(separator: "|"))"
  case .saved(let draft, let revision): return "S:\(draft.title):\(revision):\(draft.lines.joined(separator: "|"))"
  case .failed(let reason): return "F:\(reason)"
  }
}
@MainActor func hash(_ text: String) -> Int { text.unicodeScalars.reduce(0) { ($0 * 31 + Int($1.value)) % MOD } }
@MainActor func machine(_ mode: Mode, _ copies: inout Copies) -> Int {
  var doc = Doc.editing(Draft(title: "notes", lines: (0..<10_000).map { "line \($0)" }), false)
  for _ in 0..<200 { doc = mode == .everyPath ? stepReadonly(doc, .typeLine("x"), &copies) : stepOwned(consume doc, .typeLine("x")) }
  return hash(text(doc))
}
@MainActor func mutateFirst(_ doc: inout Doc) {
  switch doc {
  case .editing(var draft, let dirty): if !draft.lines.isEmpty { draft.lines[0] = "changed" }; doc = .editing(draft, dirty)
  case .saved(var draft, let revision): if !draft.lines.isEmpty { draft.lines[0] = "changed" }; doc = .saved(draft, revision)
  default: break
  }
}
@MainActor func machineCases(_ mode: Mode, _ copies: inout Copies) -> Int {
  let draft = Draft(title: "a", lines: ["1"])
  let states: [Doc] = [.empty, .editing(draft, false), .editing(draft, true), .saved(Draft(title: "a", lines: ["1", "2"]), 2), .failed("bad")]
  let events: [Event] = [.open("next"), .typeLine("x"), .save, .fail("oops")]
  var digest = 0
  for state in states { for event in events {
    let before = text(state)
    var result = mode == .everyPath || mode == .twoEntries ? stepReadonly(state, event, &copies) : stepOwned(copyDoc(state, &copies), event)
    digest = (digest * 31 + hash(text(result))) % MOD
    mutateFirst(&result)
    precondition(text(state) == before, "machine input aliases result")
  } }
  return digest
}
@main struct Run {
  @MainActor static func main() {
    let workload = CommandLine.arguments[1]
    let mode = Mode(rawValue: CommandLine.arguments[2])!
    let n = Int(CommandLine.arguments[3])!
    precondition(n >= 0 && ["reducer", "reducer-history", "reducer-retained", "machine", "machine-cases"].contains(workload))
    var copies = Copies()
    var digest = 0
    for _ in 0..<n {
      let value: Int
      switch workload {
      case "reducer": value = reducer(false, &copies)
      case "reducer-history": value = reducer(true, &copies)
      case "reducer-retained": value = retainedReducer(mode, &copies)
      case "machine": value = machine(mode, &copies)
      case "machine-cases": value = machineCases(mode, &copies)
      default: preconditionFailure("invalid workload")
      }
      digest = (digest * 31 + value) % MOD
    }
    if TRACE { Swift.print("\(digest) \(copies.nodes) \(copies.elements)") }
    else { Swift.print(digest) }
  }
}
