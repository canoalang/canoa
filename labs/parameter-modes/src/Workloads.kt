@file:JvmName("ParameterWorkloads")

private const val TRACE = true
private const val MOD = 1_000_000_007L
private var control: String? = null
private class Copies(var nodes: Long = 0, var elements: Long = 0)
private data class Item(val id: Long, val name: String, val qty: Long, val tags: MutableList<String>)
private data class Meta(val owner: String, val labels: MutableList<String>)
private data class State(val items: List<Item>, val total: Long, val version: Long, val meta: Meta)
private sealed interface Action {
  data class Add(val id: Long, val amount: Long): Action
  data class Rename(val id: Long, val name: String): Action
  data object Clear: Action
}
private data class Draft(val title: String, val lines: MutableList<String>)
private sealed interface Doc {
  data object Empty: Doc
  data class Editing(val draft: Draft, val dirty: Boolean): Doc
  data class Saved(val draft: Draft, val revision: Long): Doc
  data class Failed(val reason: String): Doc
}
private sealed interface Event {
  data class Open(val title: String): Event
  data class Type(val line: String): Event
  data object Save: Event
  data class Fail(val reason: String): Event
}
private enum class Mode { REFERENCE, EVERY, SOME, TWO, TAKE }

private fun copyState(state: State, _copies: Copies): State {
  if (TRACE) {
    _copies.nodes += state.items.size + 2
    _copies.elements += state.items.size + state.meta.labels.size + state.items.sumOf { it.tags.size }
  }
  return state.copy(items = state.items.map { it.copy(tags = if (TRACE && control == "--shallow-control") it.tags else it.tags.toMutableList()) },
    meta = state.meta.copy(labels = if (TRACE && control == "--meta-control") state.meta.labels else state.meta.labels.toMutableList()))
}
private fun copyDraft(draft: Draft, _copies: Copies): Draft {
  if (TRACE) { _copies.nodes++; _copies.elements += draft.lines.size }
  return draft.copy(lines = draft.lines.toMutableList())
}
private fun copyDoc(doc: Doc, _copies: Copies): Doc {
  if (TRACE) _copies.nodes++
  if (TRACE && control == "--alias-control") return doc
  return when (doc) {
    Doc.Empty -> Doc.Empty
    is Doc.Editing -> doc.copy(draft = copyDraft(doc.draft, _copies))
    is Doc.Saved -> doc.copy(draft = copyDraft(doc.draft, _copies))
    is Doc.Failed -> doc.copy()
  }
}
private fun initial(): State {
  val items = (0 until 10_000).map { Item(it.toLong(), "item $it", (it % 7).toLong(), mutableListOf("new", "stock")) }
  return State(items, items.sumOf { it.qty }, 0, Meta("lab", mutableListOf("a", "b")))
}
private fun action(i: Int): Action {
  val id = i * 7919L % 10_000
  return if (i % 10 == 9) Action.Rename(id, "renamed $i") else if (i == 25) Action.Clear else Action.Add(id, i + 1L)
}
// Owned collection elements can move; unchanged fields need no clone.
private fun reduceOwned(state: State, action: Action): State {
  val total = when (action) { is Action.Add -> state.total + action.amount; Action.Clear -> 0; is Action.Rename -> state.total }
  val items = state.items.map { it -> when (action) {
    is Action.Add -> if (it.id == action.id) it.copy(qty = it.qty + action.amount) else it
    is Action.Rename -> if (it.id == action.id) it.copy(name = action.name) else it
    Action.Clear -> it.copy(qty = 0)
  } }
  return State(items, total, state.version + 1, state.meta)
}
private fun reduceReadonly(state: State, action: Action, copies: Copies): State = reduceOwned(copyState(state, copies), action)
private fun checksum(state: State): Long {
  var hash = 0L
  for (it in state.items) {
    hash = (hash * 31 + it.qty + it.id) % MOD
    if (it.name.startsWith("renamed")) hash++
  }
  return hash + state.total + state.version
}
private fun reducer(history: Boolean, mode: Mode, copies: Copies): Long {
  var state = initial()
  val old = ArrayList<State>()
  for (i in 0 until 40) {
    // Immutable updates let the handwritten reference retain snapshots directly.
    if (history) old.add(if (mode == Mode.REFERENCE) state else copyState(state, copies))
    state = reduceOwned(state, action(i))
  }
  var digest = checksum(state)
  if (history) digest += old.sumOf { it.version + it.total } + old[0].total + old[39].total
  return digest % MOD
}
private fun retainedReducer(mode: Mode, copies: Copies): Long {
  val before = initial()
  val action = Action.Add(0, 5)
  val after = if (mode == Mode.TWO) reduceReadonly(before, action, copies) else reduceOwned(copyState(before, copies), action)
  val digest = checksum(after)
  after.items[0].tags[0] = "changed"
  check(before.items[0].tags[0] == "new") { "reducer input aliases result" }
  after.meta.labels[0] = "changed"
  check(before.meta.labels[0] == "a") { "reducer metadata aliases result" }
  check(before.meta.owner == "lab")
  return digest
}
private fun stepOwned(doc: Doc, event: Event): Doc = when (doc) {
  Doc.Empty -> if (event is Event.Open) Doc.Editing(Draft(event.title, mutableListOf()), false) else doc
  is Doc.Editing -> when (event) {
    is Event.Type -> { doc.draft.lines.add(event.line); Doc.Editing(doc.draft, true) }
    Event.Save -> if (doc.dirty) Doc.Saved(doc.draft, 1) else doc
    is Event.Fail -> Doc.Failed(event.reason)
    is Event.Open -> doc
  }
  is Doc.Saved -> when (event) {
    is Event.Type -> { doc.draft.lines.add(event.line); Doc.Editing(doc.draft, true) }
    Event.Save -> Doc.Saved(doc.draft, doc.revision + 1)
    else -> doc
  }
  is Doc.Failed -> doc
}
private fun stepReadonly(doc: Doc, event: Event, copies: Copies): Doc = when (doc) {
  Doc.Empty -> if (event is Event.Open) Doc.Editing(Draft(event.title, mutableListOf()), false) else copyDoc(doc, copies)
  is Doc.Editing -> when (event) {
    is Event.Type -> { val next = copyDraft(doc.draft, copies); next.lines.add(event.line); Doc.Editing(next, true) }
    Event.Save -> if (doc.dirty) Doc.Saved(copyDraft(doc.draft, copies), 1) else copyDoc(doc, copies)
    is Event.Fail -> Doc.Failed(event.reason)
    is Event.Open -> copyDoc(doc, copies)
  }
  is Doc.Saved -> when (event) {
    is Event.Type -> { val next = copyDraft(doc.draft, copies); next.lines.add(event.line); Doc.Editing(next, true) }
    Event.Save -> Doc.Saved(copyDraft(doc.draft, copies), doc.revision + 1)
    else -> copyDoc(doc, copies)
  }
  is Doc.Failed -> copyDoc(doc, copies)
}
private fun text(doc: Doc): String = when (doc) {
  Doc.Empty -> "E"
  is Doc.Editing -> "D:${doc.draft.title}:${if (doc.dirty) 1 else 0}:${doc.draft.lines.joinToString("|")}"
  is Doc.Saved -> "S:${doc.draft.title}:${doc.revision}:${doc.draft.lines.joinToString("|")}"
  is Doc.Failed -> "F:${doc.reason}"
}
private fun hash(text: String): Long = text.fold(0L) { h, ch -> (h * 31 + ch.code) % MOD }
private fun machine(mode: Mode, copies: Copies): Long {
  var doc: Doc = Doc.Editing(Draft("notes", (0 until 10_000).mapTo(ArrayList()) { "line $it" }), false)
  val event = Event.Type("x")
  repeat(200) { doc = if (mode == Mode.EVERY) stepReadonly(doc, event, copies) else stepOwned(doc, event) }
  return hash(text(doc))
}
private fun machineCases(mode: Mode, copies: Copies): Long {
  val states = listOf(Doc.Empty, Doc.Editing(Draft("a", mutableListOf("1")), false),
    Doc.Editing(Draft("a", mutableListOf("1")), true), Doc.Saved(Draft("a", mutableListOf("1", "2")), 2), Doc.Failed("bad"))
  val events = listOf(Event.Open("next"), Event.Type("x"), Event.Save, Event.Fail("oops"))
  var digest = 0L
  for (state in states) for (event in events) {
    val before = text(state)
    val result = if (mode == Mode.EVERY || mode == Mode.TWO) stepReadonly(state, event, copies) else stepOwned(copyDoc(state, copies), event)
    digest = (digest * 31 + hash(text(result))) % MOD
    val draft = when (result) { is Doc.Editing -> result.draft; is Doc.Saved -> result.draft; else -> null }
    if (draft != null && draft.lines.isNotEmpty()) draft.lines[0] = "changed"
    check(text(state) == before) { "machine input aliases result" }
  }
  return digest
}
fun main(args: Array<String>) {
  val workload = args[0]
  val mode = Mode.valueOf(args[1].uppercase())
  val n = args[2].toInt()
  control = args.getOrNull(3)
  require(n >= 0 && workload in listOf("reducer", "reducer-history", "reducer-retained", "machine", "machine-cases"))
  val copies = Copies()
  var digest = 0L
  repeat(n) {
    val value = when (workload) {
      "reducer" -> reducer(false, mode, copies)
      "reducer-history" -> reducer(true, mode, copies)
      "reducer-retained" -> retainedReducer(mode, copies)
      "machine" -> machine(mode, copies)
      "machine-cases" -> machineCases(mode, copies)
      else -> error("invalid workload")
    }
    digest = (digest * 31 + value) % MOD
  }
  if (TRACE) println("$digest ${copies.nodes} ${copies.elements}") else println(digest)
}
