package conformance

suspend fun loadNote(id: Long): String? = if (id == 0L) null else "note $id"
