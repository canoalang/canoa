@MainActor func louder(_ text: (@MainActor () -> String)?) -> (@MainActor () -> String)? {
    guard let text else { return nil }
    return { text() + "!" }
}
