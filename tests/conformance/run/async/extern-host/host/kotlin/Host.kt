package conformance

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

// The wait grows with `id`, so the tasks resume in the order of their spawns and the probe lines keep one order.
suspend fun loadNote(id: Long): String? = withContext(Dispatchers.Default) {
    delay(5L * id)
    if (id == 1L) "note 1" else null
}
suspend fun storeNote(text: String): Long {
    require(text.isNotEmpty()) { "empty" }
    return text.length.toLong()
}
