package dev.example.kotlin

import dev.example.kotlin.shared.client.Call
import dev.example.kotlin.shared.client.Reply
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration
import kotlinx.coroutines.future.await

private val client = HttpClient.newHttpClient()

/** The host function of `extern async fn send` in `canoa/contract.cn` (FFI2): one HTTP call.
 *  An answer that the client cannot give is the status 0 and the text of the error. */
suspend fun send(base: String, call: Call): Reply = try {
    val body = call.body?.let { HttpRequest.BodyPublishers.ofString(it) } ?: HttpRequest.BodyPublishers.noBody()
    val request = HttpRequest.newBuilder(URI.create(base + call.path))
        .timeout(Duration.ofSeconds(10))
        .method(call.method, body)
        .build()
    val response = client.sendAsync(request, HttpResponse.BodyHandlers.ofByteArray()).await()
    Reply(
        response.statusCode().toLong(),
        response.headers().firstValue("content-type").orElse(""),
        response.body().toString(Charsets.UTF_8),
    )
} catch (e: Exception) {
    Reply(0, "", e.toString())
}
