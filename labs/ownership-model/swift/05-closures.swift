// Hand-written as the Swift emitter would print 05-closures.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).
// A Swift closure captures a variable itself, so a "shared cell" (VAL7) needs no text here.
// FINDING S3: ASY3 says "types are nonisolated and Sendable". A function type is `Sendable` only when it is
// written `@MainActor (...) -> T` (or `@Sendable`, which cannot change a captured `var`). So every function
// type that is stored, returned or held in a record is printed with `@MainActor`.
// A record with a function field has no `==` (F5-3): it is not `Equatable`.

nonisolated struct Counter: Sendable {
  var next: @MainActor () -> Int
  var reset: @MainActor () -> Void
}

nonisolated struct Ops: Sendable {
  var inc: @MainActor (Int) -> Int
  var label: @MainActor (Int) -> String
}

nonisolated struct Visitor: Sendable, Equatable {
  var name: String
  var visits: Int
}

@MainActor func makeCounter(_ start: Int) -> @MainActor () -> Int {
  var n = start // a cell: Swift makes the box
  return {
    n = n + 1
    return n
  }
}

@MainActor func makeCounterRecord(_ start: Int) -> Counter {
  var n = start // one cell for the two lambdas
  return Counter(
    next: {
      n = n + 1
      return n
    },
    reset: {
      n = start
    })
}

// f: read-only and only called. A parameter that does not escape needs no `@MainActor`.
@MainActor func applyTwice(_ f: (Int) -> Int, _ x: Int) -> Int {
  return f(f(x))
}

@main @MainActor struct Main {
  static func main() {
    // 1. a counter factory
    let a = makeCounter(0)
    let b = makeCounter(10)
    print("\(a()) \(a()) \(b()) \(a())")

    // 2. two lambdas share one `let`
    var total = 0
    let add: @MainActor (Int) -> Void = { x in
      total = total + x
    }
    let get: @MainActor () -> Int = { total }
    add(5)
    add(7)
    total = total + 100
    print("\(get()) \(total)")

    // 3. lambdas passed to `filter`, `map`, `forEach` read and change locals
    let limit = 3
    var seen: [Int] = []
    let xs = [1, 2, 3, 4, 5, 6]
    let big = xs.filter { x in x > limit }
    let scaled = big.map { x in x * limit }
    xs.forEach { x in
      seen.append(x * 2)
    }
    print("\(cnJoinInts(big, ",")) | \(cnJoinInts(scaled, ",")) | \(seen.count)")

    // 4. a record of functions
    let ops = Ops(inc: { n in n + limit }, label: { n in "#\(n)" })
    print(ops.label(applyTwice(ops.inc, 1)))
    let c = makeCounterRecord(5)
    let d = c // ALIAS: the two records hold the same lambdas (2 retains)
    print("\(c.next()) \(d.next()) \(c.next())")
    c.reset()
    print("\(d.next())")

    // 5. a captured record: a call of the lambda changes the variable
    var user = Visitor(name: "Ana", visits: 0)
    let visit: @MainActor () -> Void = {
      user.visits = user.visits + 1
    }
    visit()
    visit()
    user.name = "Bia"
    let snapshot = user // COPY (C20): a plain assignment is a copy in Swift
    visit()
    print("\(user.name) \(user.visits) \(snapshot.visits)")
  }
}
