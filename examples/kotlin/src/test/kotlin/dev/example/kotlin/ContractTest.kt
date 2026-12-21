package dev.example.kotlin

import dev.example.kotlin.shared.client.Call
import dev.example.kotlin.shared.client.Reply
import dev.example.kotlin.shared.contract.report
import dev.example.kotlin.shared.contract.requests
import kotlin.test.Test
import kotlin.test.assertEquals

// The public API of `shared` is visible from the host.
class ContractTest {
    @Test fun sharedRequestsAreVisible() {
        val calls = requests()
        assertEquals("/", calls.first().path)
        assertEquals(27, calls.size)
    }

    @Test fun reportShowsTheCallAndTheReply() {
        val text = report(Call("GET", "/api/none", null), Reply(404, "text/plain", "no"))
        assertEquals("> GET /api/none \n< 404 text/plain\nno\n", text)
    }
}
