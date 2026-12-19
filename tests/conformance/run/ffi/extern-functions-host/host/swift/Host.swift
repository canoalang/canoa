@MainActor private var listeners: [@MainActor (Int?) -> Void] = []
@MainActor func listen(_ name: String, _ done: @escaping @MainActor (Int?) -> Void) { listeners.append(done) }
@MainActor func fire(_ value: Int?) { for listener in listeners { listener(value) } }
func counter() -> @MainActor () -> Int {
    var count = 0
    return { count += 1; return count }
}
