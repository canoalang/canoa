guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 10_000_000 else {
    fatalError("size must be an integer from 0 to 10000000")
}

struct Draft {
    var title: String
    var lines: [String]
}

enum Doc {
    case empty
    case editing(Draft, Bool)
    case saved(Draft, Int)
}

enum Event {
    case open(String)
    case type(Int, String)
    case save
}

func event(_ i: Int) -> Event {
    if i == 0 { return .open("bench") }
    if i % 100 == 99 { return .save }
    return .type(i % 1000, "line \(i)")
}

// The old document is dropped before the draft changes, so the array of lines is not shared and not copied.
func step(_ doc: inout Doc, _ event: Event) {
    switch event {
    case .open(let title):
        if case .empty = doc {
            doc = .editing(Draft(title: title, lines: [String](repeating: "", count: 1000)), false)
        }
    case .type(let slot, let line):
        switch doc {
        case .editing(var draft, _), .saved(var draft, _):
            doc = .empty
            draft.lines[slot] = line
            doc = .editing(draft, true)
        case .empty:
            break
        }
    case .save:
        switch doc {
        case .editing(let draft, true): doc = .saved(draft, 1)
        case .saved(let draft, let revision): doc = .saved(draft, revision + 1)
        default: break
        }
    }
}

func chars(_ draft: Draft) -> Int {
    draft.lines.reduce(0) { $0 + $1.unicodeScalars.count }
}

func digest(_ doc: Doc) -> String {
    switch doc {
    case .empty: return "empty"
    case .editing(let draft, let dirty): return "editing \(draft.lines.count) \(chars(draft)) \(dirty)"
    case .saved(let draft, let revision): return "saved \(draft.lines.count) \(chars(draft)) \(revision)"
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var doc = Doc.empty
    for i in 0..<n {
        step(&doc, event(i))
    }
    print(digest(doc))
}

run()
