/// The titles of the open todos. `open` and `Todo` are Canoa code of the package `shared`.
public func openTitles(_ todos: [Todo]) -> [String] {
    open(todos).map(\.title)
}
