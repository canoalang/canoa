// Hand-written as the Swift emitter would print 08-self-change.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).
// A top-level `let` is a `@MainActor var` (ASY3). Swift checks every access to it at run time, by the whole
// variable: see counter/swift/excl-globals.swift.

nonisolated struct Job: Sendable, Equatable {
  var id: Int
  var retries: Int
}

nonisolated enum Phase: Sendable, Equatable {
  case idle
  case running(job: Job, step: Int)
  case done(summary: String)
}

@MainActor var queue: [Job] = []
@MainActor var log: [String] = []
@MainActor var processed = 0

@MainActor func enqueue(_ id: Int) {
  queue.append(Job(id: id, retries: 0))
}

@MainActor func note(_ text: consuming String) {
  log.append(text)
}

@MainActor func grow() -> Int {
  enqueue(99)
  return queue.count
}

@MainActor func sizeThen(_ jobs: [Job], _ after: Int) -> String {
  return "\(jobs.count) then \(after)"
}

// The loop reads `queue`. The body calls `enqueue`, which changes `queue`.
@MainActor func drain() -> Int {
  var count = 0
  // Snapshot (COPY): `for job in` takes its own reference of the array and ends the access to `queue` at once.
  // The first `enqueue` then copies the buffer. A loop that changes nothing pays one retain.
  for job in queue {
    count = count + 1
    if job.id < 3 {
      enqueue(job.id + 10)
    }
  }
  processed = processed + count
  return count
}

@MainActor func phaseText(_ phase: Phase) -> String {
  switch phase {
  case .idle: return "idle"
  case .running(let job, let step): return "running \(job.id) step \(step)"
  case .done(let summary): return "done: \(summary)"
  }
}

@main @MainActor struct Main {
  static func main() {
    // 1. a loop that changes the array it iterates
    var xs = [1, 2, 3]
    for x in xs { // Snapshot: the same text as a view
      if x < 3 {
        xs.append(x * 10)
      }
    }
    print(cnJoinInts(xs, ","))

    var jobs = [Job(id: 1, retries: 0), Job(id: 2, retries: 0)]
    for job in jobs { // Snapshot
      jobs[0].retries = jobs[0].retries + job.id
      jobs.append(Job(id: job.id + 100, retries: job.retries))
    }
    print("\(jobs.count) \(jobs[0].retries) \(jobs[2].id) \(jobs[3].id) \(jobs[2].retries)")

    // 2. a match on a value that the arm changes
    var phase = Phase.running(job: Job(id: 7, retries: 1), step: 1)
    switch phase { // the bindings are values: COPY by the letter, the same text when the payload moves
    case .running(let job, let step):
      phase = .done(summary: "job \(job.id)")
      print("\(job.id) \(job.retries) \(step) -> \(phaseText(phase))")
    default:
      print("not running")
    }

    // 3. a top-level `let` read while a called function changes it
    enqueue(1)
    enqueue(2)
    enqueue(5)
    let before = queue // COPY (`drain` may change `queue`)
    let n = drain()
    print("\(before.count) \(n) \(queue.count) \(processed)")

    let head = queue[0] // ALIAS (`note` writes only `log`): a value in Swift, so F8-1 does not apply
    note("head \(head.id)")
    print("\(head.id) \(log.count)")

    print(sizeThen(queue, grow())) // the first argument is copied before `grow()` runs: Swift's own order
    print("\(queue.count) \(queue[5].id)")
  }
}
