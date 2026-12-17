import Testing
import AppCore

@MainActor @Test func greetsByName() {
    #expect(greet("Ann") == "Hello, Ann!")
}
