struct Empty: Error {}
func loadNote(_ id: Int) async -> String? {
    await Task.yield()
    return id == 1 ? "note 1" : nil
}
func storeNote(_ text: String) async throws -> Int {
    await Task.yield()
    if text.isEmpty { throw Empty() }
    return text.count
}
