private class Draft(val title: String, val lines: Array<String>)

private sealed interface Doc
private data object Empty : Doc
private class Editing(val draft: Draft, val dirty: Boolean) : Doc
private class Saved(val draft: Draft, val revision: Int) : Doc

private sealed interface Event
private class Open(val title: String) : Event
private class Type(val slot: Int, val line: String) : Event
private data object Save : Event

private fun event(i: Int): Event = when {
    i == 0 -> Open("bench")
    i % 100 == 99 -> Save
    else -> Type(i % 1000, "line $i")
}

private fun step(doc: Doc, event: Event): Doc = when (doc) {
    Empty -> if (event is Open) Editing(Draft(event.title, Array(1000) { "" }), false) else doc
    is Editing -> when (event) {
        is Type -> {
            doc.draft.lines[event.slot] = event.line
            Editing(doc.draft, true)
        }
        Save -> if (doc.dirty) Saved(doc.draft, 1) else doc
        is Open -> doc
    }
    is Saved -> when (event) {
        is Type -> {
            doc.draft.lines[event.slot] = event.line
            Editing(doc.draft, true)
        }
        Save -> Saved(doc.draft, doc.revision + 1)
        is Open -> doc
    }
}

private fun chars(draft: Draft): Int = draft.lines.sumOf { it.length }

private fun digest(doc: Doc): String = when (doc) {
    Empty -> "empty"
    is Editing -> "editing ${doc.draft.lines.size} ${chars(doc.draft)} ${doc.dirty}"
    is Saved -> "saved ${doc.draft.lines.size} ${chars(doc.draft)} ${doc.revision}"
}

fun main(args: Array<String>) {
    require(args.size == 1)
    val n = args[0].toIntOrNull() ?: error("integer size required")
    require(n in 0..10_000_000)
    var doc: Doc = Empty
    for (i in 0 until n) doc = step(doc, event(i))
    println(digest(doc))
}
