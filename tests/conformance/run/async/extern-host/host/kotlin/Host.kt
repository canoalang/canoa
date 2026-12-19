package conformance

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

suspend fun loadNote(id: Long): String? = withContext(Dispatchers.Default) { if (id == 1L) "note 1" else null }
suspend fun storeNote(text: String): Long {
    require(text.isNotEmpty()) { "empty" }
    return text.length.toLong()
}
