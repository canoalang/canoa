package conformance

private val listeners = mutableListOf<(Long?) -> Unit>()
fun listen(name: String, done: (Long?) -> Unit) { if (name.isNotEmpty()) listeners.add(done) }
fun fire(value: Long?) { for (listener in listeners) listener(value) }
fun counter(): () -> Long {
    var count = 0L
    return { count += 1L; count }
}
