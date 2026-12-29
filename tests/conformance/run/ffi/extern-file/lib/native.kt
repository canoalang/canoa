package extern.file

private var last = 0L

fun halfOf(value: Long): Long {
    check(value % 2 == 0L) { "odd" }
    return value / 2
}

suspend fun loadNote(id: Long): String? = if (id == 0L) null else "note $id"

fun addAll(into: MutableList<Long>, more: List<Long>) {
    into.addAll(more)
}

fun nextId(): Long = ++last

fun twiceHere(value: Long): Long = value * 2
