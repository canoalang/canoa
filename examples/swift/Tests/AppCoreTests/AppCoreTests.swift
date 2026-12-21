import AppCore
import Testing

// The public API of `shared` is visible from the host, and `contract` is the one entry of this package.
@MainActor @Test func sharedRequestsAreVisible() {
    let calls = requests()
    #expect(calls.first?.path == "/")
    #expect(calls.count == 27)
}

@MainActor @Test func reportShowsTheCallAndTheReply() {
    let call = Call(method: "GET", path: "/api/none", body: nil)
    let reply = Reply(status: 404, kind: "text/plain", text: "no")
    #expect(report(call, reply) == "> GET /api/none \n< 404 text/plain\nno\n")
}
