struct Failure: Error, CustomStringConvertible {
    let description: String
}
func readSetting(_ key: String) throws -> String {
    if key.isEmpty { throw Failure(description: "no such key") }
    return "<\(key)>"
}
func readCount(_ key: String) throws -> Int { try readSetting(key).count - 2 }
func save(_ key: String) throws { _ = try readSetting(key) }
func lookupText(_ key: String) throws -> Int { try readCount(key) }
func parseText(_ text: String) throws -> Int {
    guard let value = Int(text) else { throw Failure(description: "not a number") }
    return value
}
