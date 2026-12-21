package dev.example.kotlin.android

import dev.example.kotlin.android.shared.client.Call
import dev.example.kotlin.android.shared.client.Reply
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The host function of `extern async fn send` in `canoa/contract.cn` (FFI2) on the Java library of Android,
 *  which has no `java.net.http`. An answer that the connection cannot give is the status 0 and the text of the error. */
suspend fun send(base: String, call: Call): Reply = withContext(Dispatchers.IO) {
    try {
        val connection = URL(base + call.path).openConnection() as HttpURLConnection
        connection.requestMethod = call.method
        connection.connectTimeout = 10_000
        connection.readTimeout = 10_000
        call.body?.let {
            connection.doOutput = true
            connection.outputStream.use { out -> out.write(it.toByteArray()) }
        }
        val stream = if (connection.responseCode < 400) connection.inputStream else connection.errorStream
        Reply(
            connection.responseCode.toLong(),
            connection.getHeaderField("Content-Type") ?: "",
            stream.use { it.readBytes() }.toString(Charsets.UTF_8),
        )
    } catch (e: Exception) {
        Reply(0, "", e.toString())
    }
}
