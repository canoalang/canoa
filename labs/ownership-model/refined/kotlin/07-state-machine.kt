// Hand-written as the Kotlin emitter would print 07-state-machine.canoa with the refined rules (README, section 2).
// R3: the payload of an owner at its last use MOVES. R8: an enum with a changeable part is copied like a record,
// so `Doc` has a generated copy function.
// FINDING K4: Kotlin warns "condition is always 'true'" for a test that Canoa allows (`current != null`
// after an assignment). Generated files need a file-level `@Suppress` list.
@file:JvmName("MainKt")
@file:Suppress("SENSELESS_COMPARISON")

class Draft(var title: String, var lines: MutableList<String>) {
  fun copy(): Draft = Draft(title, ArrayList(lines))
  override fun equals(other: Any?): Boolean = other is Draft && title == other.title && lines == other.lines
  override fun hashCode(): Int = 31 * title.hashCode() + lines.hashCode()
}

sealed interface Doc {
  object Empty : Doc
  class Editing(val draft: Draft, val dirty: Boolean) : Doc {
    override fun equals(other: Any?): Boolean = other is Editing && draft == other.draft && dirty == other.dirty
    override fun hashCode(): Int = 31 * draft.hashCode() + dirty.hashCode()
  }
  class Saved(val draft: Draft, val revision: Long) : Doc {
    override fun equals(other: Any?): Boolean = other is Saved && draft == other.draft && revision == other.revision
    override fun hashCode(): Int = 31 * draft.hashCode() + revision.hashCode()
  }
  class Failed(val reason: String) : Doc {
    override fun equals(other: Any?): Boolean = other is Failed && reason == other.reason
    override fun hashCode(): Int = reason.hashCode()
  }
}

fun docCopy(doc: Doc): Doc = when (doc) {
  is Doc.Editing -> Doc.Editing(doc.draft.copy(), doc.dirty)
  is Doc.Saved -> Doc.Saved(doc.draft.copy(), doc.revision)
  is Doc.Empty -> doc
  is Doc.Failed -> doc
}

sealed interface Event {
  class Open(val title: String) : Event
  class Type(val line: String) : Event
  object Save : Event
  class Fail(val reason: String) : Event
}

sealed interface ParseError {
  object Empty : ParseError
  class Unknown(val word: String) : ParseError
}

fun parse(line: String): CnResult<Event, ParseError> {
  val text = line.trim()
  if (text.isEmpty()) {
    return CnResult.Err(ParseError.Empty)
  }
  if (text.startsWith("open ")) {
    return CnResult.Ok(Event.Open(cnSliceFrom(text, 5)))
  }
  if (text.startsWith("type ")) {
    return CnResult.Ok(Event.Type(cnSliceFrom(text, 5)))
  }
  if (text == "save") {
    return CnResult.Ok(Event.Save)
  }
  if (text.startsWith("fail ")) {
    return CnResult.Ok(Event.Fail(cnSliceFrom(text, 5)))
  }
  return CnResult.Err(ParseError.Unknown(text))
}

// doc: owned (it is returned). event: read-only.
fun step(doc: Doc, event: Event): Doc {
  when (doc) {
    is Doc.Empty -> {
      when (event) {
        is Event.Open -> {
          return Doc.Editing(Draft(event.title, ArrayList()), false)
        }
        else -> {
          return doc // MOVE
        }
      }
    }
    is Doc.Editing -> {
      val draft = doc.draft
      val dirty = doc.dirty
      when (event) {
        is Event.Type -> {
          val next = draft // MOVE (R3): `doc` is an owner and it is dead after this arm
          next.lines.add(event.line)
          return Doc.Editing(next, true)
        }
        is Event.Save -> {
          return if (dirty) Doc.Saved(draft, 1) else doc // MOVE in both branches
        }
        is Event.Fail -> {
          return Doc.Failed(event.reason)
        }
        is Event.Open -> {
          return doc
        }
      }
    }
    is Doc.Saved -> {
      val draft = doc.draft
      val revision = doc.revision
      when (event) {
        is Event.Type -> {
          val next = draft // MOVE
          next.lines.add(event.line)
          return Doc.Editing(next, true)
        }
        is Event.Save -> {
          return Doc.Saved(draft, revision + 1) // MOVE
        }
        else -> {
          return doc
        }
      }
    }
    is Doc.Failed -> {
      return doc
    }
  }
}

fun run(script: MutableList<String>): CnResult<Doc, ParseError> {
  var doc: Doc = Doc.Empty
  for (line in script) {
    // `try`: return the error at once.
    val r = parse(line)
    if (r is CnResult.Err) return CnResult.Err(r.error)
    val event = (r as CnResult.Ok).value
    doc = step(doc, event) // owned parameter: MOVE
  }
  return CnResult.Ok(doc)
}

fun title(doc: Doc): String? {
  return when (doc) {
    is Doc.Editing -> doc.draft.title
    is Doc.Saved -> doc.draft.title
    else -> null
  }
}

fun describe(doc: Doc): String {
  val t = title(doc)
  if (t == null) {
    return "no title"
  }
  return "\"$t\" (${cnStrLen(t)})"
}

fun show(doc: Doc): String {
  return when (doc) {
    is Doc.Empty -> "empty"
    is Doc.Editing -> "editing ${doc.draft.title}: ${doc.draft.lines.joinToString("|")}${if (doc.dirty) " *" else ""}"
    is Doc.Saved -> "saved ${doc.draft.title} r${doc.revision}: ${doc.draft.lines.joinToString("|")}"
    is Doc.Failed -> "failed: ${doc.reason}"
  }
}

fun main() {
  val ok = run(arrayListOf("open notes", "type hello", "type world", "save", "save", "type again"))
  when (ok) {
    is CnResult.Ok -> {
      val doc = ok.value
      println(describe(doc))
      println(show(doc))
    }
    is CnResult.Err -> {
      println("error")
    }
  }

  val bad = run(arrayListOf("open x", "dance", "save"))
  when (bad) {
    is CnResult.Ok -> {
      println("unexpected")
    }
    is CnResult.Err -> {
      val e = bad.error
      when (e) {
        is ParseError.Empty -> {
          println("empty line")
        }
        is ParseError.Unknown -> {
          println("unknown: ${e.word}")
        }
      }
    }
  }
  val blank = run(arrayListOf("open x", "   "))
  println(if (blank is CnResult.Err) "blank line rejected" else "unexpected")

  // An enum value is replaced as a whole. A const keeps the old value.
  var doc: Doc = Doc.Editing(Draft("a", arrayListOf("1")), false)
  val before = docCopy(doc) // COPY (R8). With the shared object `before` would show the line "2" (C08).
  doc = step(doc, Event.Type("2"))
  doc = step(doc, Event.Save)
  println(show(before))
  println(show(doc))

  // Optional values with narrowing. A local `var` is narrowed by the Kotlin compiler.
  var current: Draft? = null
  println(if (current == null) "no draft" else current.title)
  current = Draft("b", ArrayList())
  if (current != null) {
    current.lines.add("x")
    val kept = current.copy() // COPY (current changes while kept lives)
    current.lines.add("y")
    println("${kept.lines.size} ${current.lines.size}")
  }
  println(describe(Doc.Failed("disk")))
  println(describe(doc))
}
