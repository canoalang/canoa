// Hand-written as the Swift emitter would print 02-todo-list.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).

nonisolated struct Todo: Sendable, Equatable {
  var id: Int
  var title: String
  var done: Bool

  // self: read-only. FINDING S2: ASY3 does not say if a method of a `nonisolated` type is `@MainActor`.
  // It must be: a method may read module state.
  @MainActor func label() -> String {
    let mark = done ? "[x]" : "[ ]"
    return "\(mark) \(id). \(title)"
  }

  // &self
  @MainActor mutating func toggle() {
    done = !done
  }
}

// &todos, &nextId: `inout` (VAL6). title: owned.
@MainActor func add(_ todos: inout [Todo], _ nextId: inout Int, _ title: consuming String) {
  todos.append(Todo(id: nextId, title: title, done: false)) // literal -> MOVE; title -> MOVE
  nextId = nextId + 1
}

@MainActor func complete(_ t: inout Todo) {
  t.done = true
}

@MainActor func rename(_ t: inout Todo, _ title: consuming String) {
  t.title = title
}

@main @MainActor struct Main {
  static func main() {
    var todos: [Todo] = []
    var nextId = 1
    add(&todos, &nextId, "write spec")
    add(&todos, &nextId, "build lab")
    add(&todos, &nextId, "measure")
    add(&todos, &nextId, "ship")

    complete(&todos[0])
    todos[1].toggle()
    rename(&todos[3], "ship it")

    // for (&t of todos): Swift has no loop over places. A loop by index.
    for i in todos.indices {
      todos[i].title = todos[i].title.uppercased()
    }

    let first = todos[0] // ALIAS. Swift has no view of an element: this is a value that shares the title (1 retain).
    print(first.label())

    let open = todos.filter { t in !t.done } // the kept elements are copied: 1 retain each
    let titles = open.map { t in t.title }
    print(titles.joined(separator: ", "))

    let doneCount = todos.filter { t in t.done }.count
    print("\(doneCount) of \(todos.count) done")

    var copy = todos[2] // COPY (copy is changed)
    copy.toggle()
    print(copy.label())

    for t in todos {
      print(t.label())
    }

    var scores = [1, 2, 3]
    for i in scores.indices {
      scores[i] = scores[i] * 2
    }
    print("\(cnJoinInts(scores, ",")) next \(nextId)")
  }
}
