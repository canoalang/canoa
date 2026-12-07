// Hand-written as the Swift emitter would print 07-state-machine.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).
// `Result` is the enum of the runtime (`CnResult`): Swift's own `Result` needs an error type that is an `Error`.

nonisolated struct Draft: Sendable, Equatable {
  var title: String
  var lines: [String]
}

nonisolated enum Doc: Sendable, Equatable {
  case empty
  case editing(draft: Draft, dirty: Bool)
  case saved(draft: Draft, revision: Int)
  case failed(reason: String)
}

nonisolated enum Event: Sendable, Equatable {
  case open(title: String)
  case type(line: String)
  case save
  case fail(reason: String)
}

nonisolated enum ParseError: Sendable, Equatable {
  case empty
  case unknown(word: String)
}

@MainActor func parse(_ line: String) -> CnResult<Event, ParseError> {
  let text = cnTrim(line)
  if text.isEmpty {
    return .err(.empty)
  }
  if text.hasPrefix("open ") {
    return .ok(.open(title: cnSliceFrom(text, 5)))
  }
  if text.hasPrefix("type ") {
    return .ok(.type(line: cnSliceFrom(text, 5)))
  }
  if text == "save" {
    return .ok(.save)
  }
  if text.hasPrefix("fail ") {
    return .ok(.fail(reason: cnSliceFrom(text, 5)))
  }
  return .err(.unknown(word: text)) // text -> MOVE
}

// doc: owned (it is returned). event: read-only.
@MainActor func step(_ doc: consuming Doc, _ event: Event) -> Doc {
  switch doc {
  case .empty:
    switch event {
    case .open(let title):
      return .editing(draft: Draft(title: title, lines: []), dirty: false)
    default:
      return doc // MOVE
    }
  case .editing(let draft, let dirty):
    switch event {
    case .type(let line):
      var next = draft // by the letter COPY (F7-1). A plain assignment in Swift: `doc` still holds the lines,
      next.lines.append(line) // so this `append` copies the whole array.
      return .editing(draft: next, dirty: true)
    case .save:
      return dirty ? .saved(draft: draft, revision: 1) : doc
    case .fail(let reason):
      return .failed(reason: reason)
    case .open:
      return doc
    }
  case .saved(let draft, let revision):
    switch event {
    case .type(let line):
      var next = draft // COPY, as above
      next.lines.append(line)
      return .editing(draft: next, dirty: true)
    case .save:
      return .saved(draft: draft, revision: revision + 1)
    default:
      return doc
    }
  case .failed:
    return doc
  }
}

@MainActor func run(_ script: [String]) -> CnResult<Doc, ParseError> {
  var doc = Doc.empty
  for line in script {
    // `try`: return the error at once.
    let event: Event
    switch parse(line) {
    case .ok(let value): event = value
    case .err(let error): return .err(error)
    }
    doc = step(doc, event) // MOVE (A10): the old value of `doc` is dead
  }
  return .ok(doc)
}

@MainActor func title(_ doc: Doc) -> String? {
  switch doc {
  case .editing(let draft, _): return draft.title
  case .saved(let draft, _): return draft.title
  default: return nil
  }
}

@MainActor func describe(_ doc: Doc) -> String {
  let t = title(doc)
  if t == nil {
    return "no title"
  }
  return "\"\(t!)\" (\(cnStrLen(t!)))"
}

@MainActor func show(_ doc: Doc) -> String {
  switch doc {
  case .empty: return "empty"
  case .editing(let draft, let dirty): return "editing \(draft.title): \(draft.lines.joined(separator: "|"))\(dirty ? " *" : "")"
  case .saved(let draft, let revision): return "saved \(draft.title) r\(revision): \(draft.lines.joined(separator: "|"))"
  case .failed(let reason): return "failed: \(reason)"
  }
}

@main @MainActor struct Main {
  static func main() {
    let ok = run(["open notes", "type hello", "type world", "save", "save", "type again"])
    switch ok {
    case .ok(let doc):
      print(describe(doc))
      print(show(doc))
    case .err:
      print("error")
    }

    let bad = run(["open x", "dance", "save"])
    switch bad {
    case .ok:
      print("unexpected")
    case .err(let e):
      switch e {
      case .empty:
        print("empty line")
      case .unknown(let word):
        print("unknown: \(word)")
      }
    }
    let blank = run(["open x", "   "])
    let blankIsErr: Bool
    if case .err = blank { blankIsErr = true } else { blankIsErr = false }
    print(blankIsErr ? "blank line rejected" : "unexpected")

    // An enum value is replaced as a whole. A const keeps the old value.
    var doc = Doc.editing(draft: Draft(title: "a", lines: ["1"]), dirty: false)
    let before = doc // COPY: a plain assignment (by the letter an enum is shared; in Swift both give this text)
    doc = step(doc, .type(line: "2"))
    doc = step(doc, .save)
    print(show(before))
    print(show(doc))

    // Optional values with narrowing. Swift does not narrow: every use after the test is written `current!`.
    var current: Draft? = nil
    print(current == nil ? "no draft" : current!.title)
    current = Draft(title: "b", lines: [])
    if current != nil {
      current!.lines.append("x")
      let kept = current! // COPY
      current!.lines.append("y")
      print("\(kept.lines.count) \(current!.lines.count)")
    }
    print(describe(.failed(reason: "disk")))
    print(describe(doc))
  }
}
