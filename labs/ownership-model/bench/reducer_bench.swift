// Part 2. The reducer (program 3) and the state machine (program 7) on Swift: generated forms against
// hand-written Swift. Same tasks and sizes as bench/reducer_bench.rs and bench/machine_bench.rs.
// Build and run: tools/bench-p2.sh
// Swift 6 language mode, isolation on every declaration (ASY3).

nonisolated let N = 10_000
nonisolated let STEPS = 200
nonisolated let KEPT = 50
nonisolated let RUNS = 9

nonisolated struct Item: Sendable, Equatable {
  var id: Int
  var name: String
  var qty: Int
  var tags: [String]
}

nonisolated struct Meta: Sendable, Equatable {
  var owner: String
  var labels: [String]
}

nonisolated struct State: Sendable, Equatable {
  var items: [Item]
  var total: Int
  var version: Int
  var meta: Meta
}

nonisolated enum Action: Sendable, Equatable {
  case add(id: Int, amount: Int)
  case rename(id: Int, name: String)
  case clear
}

@MainActor func initial(_ n: Int) -> State {
  var items: [Item] = []
  var total = 0
  for i in 0..<n {
    let qty = i % 7
    items.append(Item(id: i, name: "item \(i)", qty: qty, tags: ["new", "stock"]))
    total = total + qty
  }
  return State(items: items, total: total, version: 0, meta: Meta(owner: "lab", labels: ["a", "b"]))
}

@MainActor func script(_ n: Int, _ count: Int) -> [Action] {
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

// ---- generated: change in place (the same text under the letter and under the refined rules)
@MainActor @inline(never) func apply(_ state: inout State, _ action: Action) {
  switch action {
  case .add(let id, let amount):
    state.items[id].qty = state.items[id].qty + amount
    state.total = state.total + amount
  case .rename(let id, let name):
    state.items[id].name = name
  case .clear:
    for i in state.items.indices {
      state.items[i].qty = 0
    }
    state.total = 0
  }
  state.version = state.version + 1
}

// ---- generated: the immutable style, `state` read-only. The letter and the refined rules print this text:
// every copy is a plain expression (a retain).
@MainActor @inline(never) func reduce(_ state: State, _ action: Action) -> State {
  switch action {
  case .add(let id, let amount):
    return State(
      items: state.items.map { it in it.id == id ? Item(id: it.id, name: it.name, qty: it.qty + amount, tags: it.tags) : it },
      total: state.total + amount, version: state.version + 1, meta: state.meta)
  case .rename(let id, let name):
    return State(
      items: state.items.map { it in it.id == id ? Item(id: it.id, name: name, qty: it.qty, tags: it.tags) : it },
      total: state.total, version: state.version + 1, meta: state.meta)
  case .clear:
    return State(
      items: state.items.map { it in Item(id: it.id, name: it.name, qty: 0, tags: it.tags) },
      total: 0, version: state.version + 1, meta: state.meta)
  }
}

// ---- generated, refined, with the facts printed: `state` is owned -> `consuming`; `state.items.map(f)` on
// an owned array with the same element type -> a loop in place; the spread keeps the other fields.
@MainActor @inline(never) func reduceOwned(_ state: consuming State, _ action: Action) -> State {
  switch action {
  case .add(let id, let amount):
    for i in state.items.indices where state.items[i].id == id {
      state.items[i].qty = state.items[i].qty + amount
    }
    state.total = state.total + amount
  case .rename(let id, let name):
    for i in state.items.indices where state.items[i].id == id {
      state.items[i].name = name
    }
  case .clear:
    for i in state.items.indices {
      state.items[i].qty = 0
    }
    state.total = 0
  }
  state.version = state.version + 1
  return state
}

// ---- hand-written Swift, immutable style: copy the value, change the copy.
@MainActor @inline(never) func reduceHand(_ state: State, _ action: Action) -> State {
  var next = state
  switch action {
  case .add(let id, let amount):
    next.items[id].qty += amount
    next.total += amount
  case .rename(let id, let name):
    next.items[id].name = name
  case .clear:
    for i in next.items.indices { next.items[i].qty = 0 }
    next.total = 0
  }
  next.version += 1
  return next
}

// ---- hand-written Swift by someone who knows `consuming`: the caller gives the value away.
@MainActor @inline(never) func reduceHandOwned(_ state: consuming State, _ action: Action) -> State {
  switch action {
  case .add(let id, let amount):
    state.items[id].qty += amount
    state.total += amount
  case .rename(let id, let name):
    state.items[id].name = name
  case .clear:
    for i in state.items.indices { state.items[i].qty = 0 }
    state.total = 0
  }
  state.version += 1
  return state
}

@MainActor @inline(never) func recount(_ state: inout State) {
  state.total = 0
  for it in state.items {
    state.total = state.total + it.qty
  }
}

@MainActor @inline(never) func recountHand(_ state: inout State) {
  var sum = 0
  for it in state.items { sum += it.qty }
  state.total = sum
}

@MainActor func checksum(_ state: State) -> Int {
  var sum = 0
  for it in state.items {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if it.name.hasPrefix("renamed") {
      sum = sum + 1
    }
  }
  return sum + state.total + state.version
}

// ---- R10, the Swift form: an immutable record type as a `final class` with `let` fields. A copy of the array
// is then one retain for each item, and a change of an item builds a new object.
nonisolated final class ItemR: Sendable {
  let id: Int
  let name: String
  let qty: Int
  let tags: [String]
  init(id: Int, name: String, qty: Int, tags: [String]) {
    self.id = id
    self.name = name
    self.qty = qty
    self.tags = tags
  }
}

nonisolated struct StateR: Sendable {
  var items: [ItemR]
  var total: Int
  var version: Int
  var meta: Meta
}

@MainActor func initialR(_ n: Int) -> StateR {
  var items: [ItemR] = []
  var total = 0
  for i in 0..<n {
    let qty = i % 7
    items.append(ItemR(id: i, name: "item \(i)", qty: qty, tags: ["new", "stock"]))
    total = total + qty
  }
  return StateR(items: items, total: total, version: 0, meta: Meta(owner: "lab", labels: ["a", "b"]))
}

@MainActor @inline(never) func applyR(_ state: inout StateR, _ action: Action) {
  switch action {
  case .add(let id, let amount):
    let it = state.items[id]
    state.items[id] = ItemR(id: it.id, name: it.name, qty: it.qty + amount, tags: it.tags)
    state.total = state.total + amount
  case .rename(let id, let name):
    let it = state.items[id]
    state.items[id] = ItemR(id: it.id, name: name, qty: it.qty, tags: it.tags)
  case .clear:
    for i in state.items.indices {
      let it = state.items[i]
      state.items[i] = ItemR(id: it.id, name: it.name, qty: 0, tags: it.tags)
    }
    state.total = 0
  }
  state.version = state.version + 1
}

@MainActor func checksumR(_ state: StateR) -> Int {
  var sum = 0
  for it in state.items {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if it.name.hasPrefix("renamed") {
      sum = sum + 1
    }
  }
  return sum + state.total + state.version
}

// ---- the state machine
nonisolated struct Draft: Sendable, Equatable {
  var title: String
  var lines: [String]
}

nonisolated enum Doc: Sendable, Equatable {
  case empty
  case editing(draft: Draft, dirty: Bool)
}

nonisolated struct Editor: Sendable {
  var doc: Doc
  var cursor: Int
}

// The text of swift/07-state-machine.swift without `consuming`.
@MainActor @inline(never) func stepBorrowed(_ doc: Doc, _ line: String) -> Doc {
  switch doc {
  case .editing(let draft, _):
    var next = draft
    next.lines.append(line)
    return .editing(draft: next, dirty: true)
  case .empty:
    return doc
  }
}

// The text of swift/07-state-machine.swift: the owned mode printed as `consuming`.
@MainActor @inline(never) func stepConsuming(_ doc: consuming Doc, _ line: String) -> Doc {
  switch doc {
  case .editing(let draft, _):
    var next = draft
    next.lines.append(line)
    return .editing(draft: next, dirty: true)
  case .empty:
    return doc
  }
}

// Refined: the payload of an owner at its last use MOVES. Printed as `switch consume doc`.
@MainActor @inline(never) func stepMoved(_ doc: consuming Doc, _ line: String) -> Doc {
  switch consume doc {
  case .editing(var next, _):
    next.lines.append(line)
    return .editing(draft: next, dirty: true)
  case .empty:
    return .empty
  }
}

// The form of the Rust emitter of part 1: match without a move, then a second destructuring that moves, in
// the arm that needs it. The first binding `draft` is still in scope.
@MainActor @inline(never) func stepSecond(_ doc: consuming Doc, _ line: String) -> Doc {
  switch doc {
  case .editing(let draft, let dirty):
    if line.isEmpty {
      return dirty ? .editing(draft: draft, dirty: false) : doc
    }
    guard case .editing(var next, _) = consume doc else { fatalError("unreachable") }
    next.lines.append(line)
    return .editing(draft: next, dirty: true)
  case .empty:
    return doc
  }
}

// The machine is a field of a record passed with `&`: `ed.doc = step(ed.doc, line)`. Not an owner local: COPY.
@MainActor @inline(never) func onKeyField(_ ed: inout Editor, _ line: String) {
  ed.doc = stepMoved(ed.doc, line)
  ed.cursor += 1
}

// Option for TYP3, a payload field changes in place after narrowing. Swift has no place inside an enum
// payload. Form 1: bind, change, store back.
@MainActor @inline(never) func onKeyRewrap(_ ed: inout Editor, _ line: String) {
  if case .editing(var draft, _) = ed.doc {
    draft.lines.append(line)
    ed.doc = .editing(draft: draft, dirty: true)
  }
  ed.cursor += 1
}

// Form 2: bind, empty the field, change, store back. The binding is then the only owner of the buffer.
@MainActor @inline(never) func onKeyTake(_ ed: inout Editor, _ line: String) {
  if case .editing(var draft, _) = ed.doc {
    ed.doc = .empty
    draft.lines.append(line)
    ed.doc = .editing(draft: draft, dirty: true)
  }
  ed.cursor += 1
}

@MainActor func linesOf(_ doc: Doc) -> Int {
  switch doc {
  case .editing(let draft, let dirty): return draft.lines.count + draft.title.unicodeScalars.count + (dirty ? 1 : 0)
  case .empty: return 0
  }
}

@MainActor func newDoc() -> Doc {
  var lines: [String] = []
  for i in 0..<10_000 { lines.append("line \(i)") }
  return .editing(draft: Draft(title: "notes", lines: lines), dirty: false)
}

// ---- measuring
@MainActor func msSince(_ t0: ContinuousClock.Instant) -> Double {
  let d = ContinuousClock.now - t0
  return Double(d.components.seconds) * 1e3 + Double(d.components.attoseconds) / 1e15
}

@MainActor func fixed(_ x: Double, _ digits: Int) -> String {
  var p = 1.0
  for _ in 0..<digits { p *= 10 }
  let scaled = Int(x * p + 0.5)
  let whole = scaled / Int(p)
  var frac = String(scaled % Int(p))
  while frac.count < digits { frac = "0" + frac }
  return "\(whole).\(frac)"
}

@MainActor func pad(_ s: String, _ width: Int) -> String {
  return s.count >= width ? s : s + String(repeating: " ", count: width - s.count)
}

@MainActor func padLeft(_ s: String, _ width: Int) -> String {
  return s.count >= width ? s : String(repeating: " ", count: width - s.count) + s
}

@MainActor func report(_ task: String, _ variant: String, _ steps: Int, _ unit: String, _ body: () -> (Double, Int)) {
  var best = Double.infinity
  var check = 0
  for _ in 0..<RUNS {
    let (ms, c) = body()
    if ms < best { best = ms }
    check = c
  }
  let per = fixed(best * 1000 / Double(steps), 2)
  print("swift \(pad(task, 30)) \(pad(variant, 40)) \(padLeft(fixed(best, 3), 9)) ms \(padLeft(per, 9)) us/\(unit)  check \(check)")
}

@main @MainActor struct Main {
  static func main() {
    let acts = script(N, STEPS)
    let kept = script(N, KEPT)

    // ---- task A: apply 200 actions, keep only the current state
    report("A no history, in place", "generated = hand", STEPS, "action") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for a in acts { apply(&s, a) }
      return (msSince(t0), checksum(s))
    }
    report("A no history, immutable", "generated (map; letter = refined)", STEPS, "action") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for a in acts { s = reduce(s, a) }
      return (msSince(t0), checksum(s))
    }
    report("A no history, immutable", "generated (consuming, loop in place)", STEPS, "action") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for a in acts { s = reduceOwned(s, a) }
      return (msSince(t0), checksum(s))
    }
    report("A no history, immutable", "the same, `consume s` at the call", STEPS, "action") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for a in acts { s = reduceOwned(consume s, a) }
      return (msSince(t0), checksum(s))
    }
    report("A no history, immutable", "hand (copy, then change)", STEPS, "action") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for a in acts { s = reduceHand(s, a) }
      return (msSince(t0), checksum(s))
    }

    report("A no history, immutable", "hand (`consuming`, change in place)", STEPS, "action") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for a in acts { s = reduceHandOwned(s, a) }
      return (msSince(t0), checksum(s))
    }

    // ---- task B: apply 50 actions, keep every old state
    report("B history, in place", "generated = hand", KEPT, "action") {
      var s = initial(N)
      var h: [State] = []
      let t0 = ContinuousClock.now
      for a in kept {
        h.append(s)
        apply(&s, a)
      }
      let ms = msSince(t0)
      var sum = checksum(s)
      for old in h { sum += old.total }
      return (ms, sum)
    }
    report("B history, immutable", "generated (map; letter = refined)", KEPT, "action") {
      var s = initial(N)
      var h: [State] = []
      let t0 = ContinuousClock.now
      for a in kept {
        h.append(s)
        s = reduce(s, a)
      }
      let ms = msSince(t0)
      var sum = checksum(s)
      for old in h { sum += old.total }
      return (ms, sum)
    }
    report("B history, immutable", "generated (consuming, loop in place)", KEPT, "action") {
      var s = initial(N)
      var h: [State] = []
      let t0 = ContinuousClock.now
      for a in kept {
        h.append(s)
        s = reduceOwned(consume s, a)
      }
      let ms = msSince(t0)
      var sum = checksum(s)
      for old in h { sum += old.total }
      return (ms, sum)
    }
    report("B history, immutable", "hand (copy, then change)", KEPT, "action") {
      var s = initial(N)
      var h: [State] = []
      let t0 = ContinuousClock.now
      for a in kept {
        h.append(s)
        s = reduceHand(s, a)
      }
      let ms = msSince(t0)
      var sum = checksum(s)
      for old in h { sum += old.total }
      return (ms, sum)
    }

    report("B history, in place", "R10: Item is an immutable final class", KEPT, "action") {
      var s = initialR(N)
      var h: [StateR] = []
      let t0 = ContinuousClock.now
      for a in kept {
        h.append(s)
        applyR(&s, a)
      }
      let ms = msSince(t0)
      var sum = checksumR(s)
      for old in h { sum += old.total }
      return (ms, sum)
    }
    report("A no history, in place", "R10: Item is an immutable final class", STEPS, "action") {
      var s = initialR(N)
      let t0 = ContinuousClock.now
      for a in acts { applyR(&s, a) }
      return (msSince(t0), checksumR(s))
    }
    report("D one copy of 10,000 items", "R10: [ItemR], copy on write", 1, "copy") {
      let s = initialR(N)
      let t0 = ContinuousClock.now
      var c = s.items
      c[0] = ItemR(id: 0, name: "x", qty: 1, tags: [])
      return (msSince(t0), c.count + s.items.count)
    }

    // ---- task D: one copy of the array of 10,000 items (copy on write, forced by one change)
    report("D one copy of 10,000 items", "[Item]: copy on write", 1, "copy") {
      let s = initial(N)
      let t0 = ContinuousClock.now
      var c = s.items
      c[0].qty += 1
      return (msSince(t0), c.count + s.items.count)
    }

    // ---- task C: recount, 100 times
    report("C recount x100", "generated (letter = refined)", 100, "call") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for _ in 0..<100 { recount(&s) }
      return (msSince(t0), s.total)
    }
    report("C recount x100", "hand", 100, "call") {
      var s = initial(N)
      let t0 = ContinuousClock.now
      for _ in 0..<100 { recountHand(&s) }
      return (msSince(t0), s.total)
    }

    // ---- task E: the state machine, a draft of 10,000 lines, 200 `Type` events
    report("E machine, 10,000 lines", "local, borrowed parameter", 200, "event") {
      var doc = newDoc()
      let t0 = ContinuousClock.now
      for _ in 0..<200 { doc = stepBorrowed(doc, "x") }
      return (msSince(t0), linesOf(doc))
    }
    report("E machine, 10,000 lines", "local, `consuming` (text of program 7)", 200, "event") {
      var doc = newDoc()
      let t0 = ContinuousClock.now
      for _ in 0..<200 { doc = stepConsuming(doc, "x") }
      return (msSince(t0), linesOf(doc))
    }
    report("E machine, 10,000 lines", "local, `consuming` + `consume doc`", 200, "event") {
      var doc = newDoc()
      let t0 = ContinuousClock.now
      for _ in 0..<200 { doc = stepConsuming(consume doc, "x") }
      return (msSince(t0), linesOf(doc))
    }
    report("E machine, 10,000 lines", "local, refined (`switch consume doc`)", 200, "event") {
      var doc = newDoc()
      let t0 = ContinuousClock.now
      for _ in 0..<200 { doc = stepMoved(doc, "x") }
      return (msSince(t0), linesOf(doc))
    }
    report("E machine, 10,000 lines", "the same, `consume doc` at the call", 200, "event") {
      var doc = newDoc()
      let t0 = ContinuousClock.now
      for _ in 0..<200 { doc = stepMoved(consume doc, "x") }
      return (msSince(t0), linesOf(doc))
    }
    report("E machine, 10,000 lines", "local, second destructuring (as Rust)", 200, "event") {
      var doc = newDoc()
      let t0 = ContinuousClock.now
      for _ in 0..<200 { doc = stepSecond(doc, "x") }
      return (msSince(t0), linesOf(doc))
    }
    report("E machine, 10,000 lines", "field of an `&` record (copy)", 200, "event") {
      var ed = Editor(doc: newDoc(), cursor: 0)
      let t0 = ContinuousClock.now
      for _ in 0..<200 { onKeyField(&ed, "x") }
      return (msSince(t0), linesOf(ed.doc))
    }
    report("E machine, 10,000 lines", "field, in place: bind and store back", 200, "event") {
      var ed = Editor(doc: newDoc(), cursor: 0)
      let t0 = ContinuousClock.now
      for _ in 0..<200 { onKeyRewrap(&ed, "x") }
      return (msSince(t0), linesOf(ed.doc))
    }
    report("E machine, 10,000 lines", "field, in place: empty the field first", 200, "event") {
      var ed = Editor(doc: newDoc(), cursor: 0)
      let t0 = ContinuousClock.now
      for _ in 0..<200 { onKeyTake(&ed, "x") }
      return (msSince(t0), linesOf(ed.doc))
    }
  }
}
