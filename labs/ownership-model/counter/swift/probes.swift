// Part 2. What Swift does at run time with the forms that the Swift emitter prints. One case for each process:
//   probes <case>
// Run: tools/run-counter-p2.sh  (results/counter-swift-kotlin.txt)
// Swift 6 language mode, `@MainActor` state (ASY3). A top-level `let` of Canoa is a `@MainActor var`.

nonisolated struct Item: Sendable { var qty: Int }
nonisolated struct State: Sendable { var items: [Item]; var total: Int; var version: Int }
nonisolated struct Counter: Sendable { var n: Int }

@MainActor var state = State(items: [Item(qty: 1), Item(qty: 2)], total: 0, version: 0)
@MainActor var queue: [Int] = [1, 2, 5]
@MainActor var counter = 0
@MainActor var box = Counter(n: 0)
@MainActor var scores: [Int] = [1, 2, 3]
@MainActor var kept: [@MainActor () -> Void] = []
// A top-level `const` of Canoa is initialized at its first use (VAL8). Swift does the same for a global.
@MainActor let label: String = makeLabel()

@MainActor @inline(never) func makeLabel() -> String { return "c\(counter)" }
@MainActor @inline(never) func bump(_ n: inout Int, _ by: Int) { n += by }
@MainActor @inline(never) func bumpReadsVersion(_ n: inout Int) { n += state.version + 1 }
@MainActor @inline(never) func bumpWritesVersion(_ n: inout Int) { n += 1; state.version += 1 }
@MainActor @inline(never) func bumpTwice(_ n: inout Int) { n += 1; counter += 1 }
@MainActor @inline(never) func readItems(_ n: inout Int) { n += state.items.count }
@MainActor @inline(never) func grow() -> Int { queue.append(99); return queue.count }
@MainActor @inline(never) func sizeThen(_ jobs: [Int], _ after: Int) -> String { return "\(jobs.count) then \(after)" }
@MainActor @inline(never) func setQtyReadsTotal(_ it: inout Item) { it.qty = state.total + 7 }
@MainActor @inline(never) func callWith(_ n: inout Int, _ f: () -> Void) { n += 1; f() }
@MainActor @inline(never) func bumpBox(_ c: inout Counter) { c.n += 1; box.n += 10; c.n += 1 }
// "extern" functions: one keeps a lambda, the other runs the kept lambdas. Their summaries say nothing (4.6).
@MainActor @inline(never) func onTick(_ cb: @escaping @MainActor () -> Void) { kept.append(cb) }
@MainActor @inline(never) func runTicks() { for cb in kept { cb() } }
@MainActor @inline(never) func addAll(_ xs: inout [Int]) { runTicks(); xs.append(0) }
@MainActor @inline(never) func describe(_ n: inout Int) { n += 1; print("label \(label)") }
@MainActor @inline(never) func i() -> Int { print("i", terminator: " "); return 1 }
@MainActor @inline(never) func v() -> Int { print("v", terminator: " "); return 7 }
@MainActor @inline(never) func set(_ slot: inout Int, _ value: Int) { slot = value }
@MainActor @inline(never) func set2(_ value: Int, _ slot: inout Int) { slot = value }
@MainActor @inline(never) func touchQueue() { queue.append(0) }

@main @MainActor struct Main {
  static func main() {
    let which = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ""
    switch which {
    // ---- exclusivity of a top-level variable: by path or by root?
    case "a":  // & on a field of a global; a value argument reads another field of the same global
      bump(&state.total, state.items.count)
      print("a", state.total)
    case "b":  // & on a field of a global; the callee READS another field of the same global by its name
      bumpReadsVersion(&state.total)
      print("b", state.total)
    case "c":  // & on a field of a global; the callee WRITES another field of the same global by its name
      bumpWritesVersion(&state.total)
      print("c", state.total, state.version)
    case "d":  // C09c: & on a global; the callee writes the same global by its name
      bumpTwice(&counter)
      print("d", counter)
    case "d2":  // C09c with copy in, copy out
      var t = counter
      bumpTwice(&t)
      counter = t
      print("d2", counter)
    case "e":  // & on a field of a global; the callee reads a sibling collection of the same global
      readItems(&state.total)
      print("e", state.total)
    case "f":  // a read-only argument that is a global, then an argument that changes the global
      print("f", sizeThen(queue, grow()))
    case "g":  // a method with a borrowed receiver on a global; the lambda changes the global
      queue.forEach { x in if x < 3 { queue.append(x + 10) } }
      print("g", queue)
    case "h":  // for-in over a global; the body changes the global
      for x in queue { if x < 3 { queue.append(x + 10) } }
      print("h", queue)
    case "i":  // & on an element of a global array; the callee reads another field of the global
      setQtyReadsTotal(&state.items[0])
      print("i", state.items[0].qty)
    case "j":  // a captured variable of a lambda value, passed with & while the lambda runs
      var n = 0
      let read: @MainActor () -> Int = { n }
      let touch: @MainActor () -> Void = { n += 10 }
      callWith(&n) { touch() }
      print("j", n, read())
    case "k":  // `map` on a global with a lambda that changes the global
      let ys = queue.map { x in queue.append(x); return x * 2 }
      print("k", ys, queue.count)
    // ---- P2-C5: copy in, copy out of a record
    case "q":
      var t = box
      bumpBox(&t)
      box = t
      print("q", box.n)
    case "q2":  // the variable itself
      bumpBox(&box)
      print("q2", box.n)
    // ---- P2-C2: an extern function runs a kept lambda
    case "o":
      onTick { scores.append(4) }
      addAll(&scores)  // MutDirect by 4.12: the summary of `addAll` has no write of `scores` and no `unknown`
      print("o", scores)
    // ---- P2-C3: the first use of a top-level `const` runs its initializer, which reads `counter`
    case "p":
      describe(&counter)  // MutDirect by 4.12: the summary of `describe` reads `label` only
      print("p", counter)
    // ---- the order of evaluation of `&` arguments
    case "n":
      var xs = [0, 0, 0]
      set(&xs[i()], v()); print("| set(&xs[i()], v())")
      set2(v(), &xs[i()]); print("| set2(v(), &xs[i()])")
      print("n", xs)
    // ---- a `for (&x of P)` loop over a global, the body calls a function that changes the global
    case "r":
      for k in queue.indices { queue[k] *= 2; if k == 0 { touchQueue() } }
      print("r by index", queue)
    case "r2":
      var t = queue
      for k in t.indices { t[k] *= 2; if k == 0 { touchQueue() } }
      queue = t
      print("r2 copy in, copy out", queue)
    default: print("?")
    }
  }
}
