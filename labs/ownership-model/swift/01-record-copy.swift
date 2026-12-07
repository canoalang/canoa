// Hand-written as the Swift emitter would print 01-record-copy.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).
// Types are `nonisolated` and `Sendable`. Functions are `@MainActor`.
// A template that gives a string is printed as an interpolation in this lab; program 4 measures the writer.

nonisolated struct Address: Sendable, Equatable {
  var city: String
  var zip: String
}

nonisolated struct User: Sendable, Equatable {
  var name: String
  var age: Int
  var address: Address
  var tags: [String]
}

// u: read-only
@MainActor func show(_ u: User) -> String {
  return "\(u.name) \(u.age) \(u.address.city) [\(u.tags.joined(separator: ","))]"
}

// u: owned (it is stored in `v`). FINDING S1: the mode must be printed as `consuming`, or the caller keeps its
// reference during the call and the first change of `v.tags` copies the buffer.
@MainActor func older(_ u: consuming User) -> User {
  var v = u // MOVE (last use of an owned parameter)
  v.age = v.age + 1
  v.address.city = "Porto"
  v.tags.append("older")
  return v // MOVE
}

@main @MainActor struct Main {
  static func main() {
    var a = User(name: "Ana", age: 30, address: Address(city: "Lisboa", zip: "1000"), tags: ["admin"])
    let b = a // COPY (a changes later). In Swift a copy is a plain assignment: the buffers are shared until a write.
    a.age = 31
    a.address.city = "Faro"
    a.tags.append("dev") // here Swift copies the buffer of `tags`, because `b` holds it too
    let c = older(a) // COPY (a is read later): plain argument
    print(show(a))
    print(show(b))
    print(show(c))
  }
}
