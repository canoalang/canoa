// Part 2. The reducer (program 3), the state machine (program 7) and the SSR table (program 4) on Kotlin:
// generated forms against hand-written Kotlin. Same tasks and sizes as the Rust and TypeScript benches.
// Compiled with kotlin/cn_rt.kt. Build and run: tools/bench-p2.sh
@file:JvmName("BenchP2")

const val N = 10_000L
const val STEPS = 200L
const val KEPT = 50L
const val RUNS = 9

// ---- generated types (the text of kotlin/03-reducer.kt)
class Item(var id: Long, var name: String, var qty: Long, var tags: MutableList<String>) {
  fun copy(): Item = Item(id, name, qty, ArrayList(tags))
  override fun equals(other: Any?): Boolean =
    other is Item && id == other.id && name == other.name && qty == other.qty && tags == other.tags
  override fun hashCode(): Int = 31 * (31 * (31 * id.hashCode() + name.hashCode()) + qty.hashCode()) + tags.hashCode()
}

class Meta(var owner: String, var labels: MutableList<String>) {
  fun copy(): Meta = Meta(owner, ArrayList(labels))
}

class State(var items: MutableList<Item>, var total: Long, var version: Long, var meta: Meta) {
  fun copy(): State = State(cnCopyList(items) { it.copy() }, total, version, meta.copy())
}

sealed interface Action {
  class Add(val id: Long, val amount: Long) : Action
  class Rename(val id: Long, val name: String) : Action
  object Clear : Action
}

fun initial(n: Long): State {
  val items: MutableList<Item> = ArrayList()
  var total = 0L
  for (i in 0L until n) {
    val qty = i % 7
    items.add(Item(i, "item $i", qty, arrayListOf("new", "stock")))
    total = total + qty
  }
  return State(items, total, 0, Meta("lab", arrayListOf("a", "b")))
}

fun script(n: Long, count: Long): MutableList<Action> {
  val out: MutableList<Action> = ArrayList()
  for (i in 0L until count) {
    val id = (i * 7919) % n
    if (i % 10 == 9L) out.add(Action.Rename(id, "renamed $i")) else if (i == 25L) out.add(Action.Clear) else out.add(Action.Add(id, i + 1))
  }
  return out
}

// generated: change in place (the same text under the letter and under the refined rules)
fun apply(state: State, action: Action) {
  when (action) {
    is Action.Add -> {
      val item = state.items[cnIndex(action.id)]
      item.qty = item.qty + action.amount
      state.total = state.total + action.amount
    }
    is Action.Rename -> {
      state.items[cnIndex(action.id)].name = action.name
    }
    is Action.Clear -> {
      for (it in state.items) {
        it.qty = 0
      }
      state.total = 0
    }
  }
  state.version = state.version + 1
}

// g0: the immutable style by the letter: `state` read-only, every part copied
fun reduceLetter(state: State, action: Action): State {
  when (action) {
    is Action.Add -> {
      val id = action.id
      val amount = action.amount
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> if (it.id == id) Item(it.id, it.name, it.qty + amount, ArrayList(it.tags)) else it.copy() },
        state.total + amount, state.version + 1, state.meta.copy())
    }
    is Action.Rename -> {
      val id = action.id
      val name = action.name
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> if (it.id == id) Item(it.id, name, it.qty, ArrayList(it.tags)) else it.copy() },
        state.total, state.version + 1, state.meta.copy())
    }
    is Action.Clear -> {
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> Item(it.id, it.name, 0, ArrayList(it.tags)) },
        0, state.version + 1, state.meta.copy())
    }
  }
}

// g1: refined: `state` owned; the spread moves; `state.items` moves into `map`; `{ ...it, qty }` moves `tags`
fun reduceRefined(state: State, action: Action): State {
  when (action) {
    is Action.Add -> {
      val id = action.id
      val amount = action.amount
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> if (it.id == id) Item(it.id, it.name, it.qty + amount, it.tags) else it },
        state.total + amount, state.version + 1, state.meta)
    }
    is Action.Rename -> {
      val id = action.id
      val name = action.name
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> if (it.id == id) Item(it.id, name, it.qty, it.tags) else it },
        state.total, state.version + 1, state.meta)
    }
    is Action.Clear -> {
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> Item(it.id, it.name, 0, it.tags) },
        0, state.version + 1, state.meta)
    }
  }
}

// g2: refined, and `map` on an owned list with the same element type printed as a loop in place
fun reduceRefinedInPlace(state: State, action: Action): State {
  val items = state.items
  when (action) {
    is Action.Add -> {
      val id = action.id
      val amount = action.amount
      for (i in 0 until items.size) {
        val it = items[i]
        if (it.id == id) items[i] = Item(it.id, it.name, it.qty + amount, it.tags)
      }
      return State(items, state.total + amount, state.version + 1, state.meta)
    }
    is Action.Rename -> {
      val id = action.id
      val name = action.name
      for (i in 0 until items.size) {
        val it = items[i]
        if (it.id == id) items[i] = Item(it.id, name, it.qty, it.tags)
      }
      return State(items, state.total, state.version + 1, state.meta)
    }
    is Action.Clear -> {
      for (i in 0 until items.size) {
        val it = items[i]
        items[i] = Item(it.id, it.name, 0, it.tags)
      }
      return State(items, 0, state.version + 1, state.meta)
    }
  }
}

fun recountLetter(state: State) {
  state.total = 0
  val itemsCopy = cnCopyList(state.items) { it.copy() }
  for (it in itemsCopy) {
    state.total = state.total + it.qty
  }
}

fun recountRefined(state: State) {
  state.total = 0
  for (it in state.items) {
    state.total = state.total + it.qty
  }
}

fun checksum(state: State): Long {
  var sum = 0L
  for (it in state.items) {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if (it.name.startsWith("renamed")) sum = sum + 1
  }
  return sum + state.total + state.version
}

// ---- hand-written Kotlin: immutable data classes, `copy(...)`, `List.map`. Old states share what did not change.
data class HItem(val id: Long, val name: String, val qty: Long, val tags: List<String>)
data class HMeta(val owner: String, val labels: List<String>)
data class HState(val items: List<HItem>, val total: Long, val version: Long, val meta: HMeta)

fun hInitial(n: Long): HState {
  val items = ArrayList<HItem>()
  var total = 0L
  for (i in 0L until n) {
    val qty = i % 7
    items.add(HItem(i, "item $i", qty, listOf("new", "stock")))
    total += qty
  }
  return HState(items, total, 0, HMeta("lab", listOf("a", "b")))
}

fun hReduceMap(state: HState, action: Action): HState = when (action) {
  is Action.Add -> state.copy(
    items = state.items.map { if (it.id == action.id) it.copy(qty = it.qty + action.amount) else it },
    total = state.total + action.amount, version = state.version + 1)
  is Action.Rename -> state.copy(items = state.items.map { if (it.id == action.id) it.copy(name = action.name) else it }, version = state.version + 1)
  is Action.Clear -> state.copy(items = state.items.map { it.copy(qty = 0) }, total = 0, version = state.version + 1)
}

// hand: copy the list (one array copy), replace one element
fun hReduceSlice(state: HState, action: Action): HState = when (action) {
  is Action.Add -> {
    val items = ArrayList(state.items)
    val i = action.id.toInt()
    items[i] = items[i].copy(qty = items[i].qty + action.amount)
    state.copy(items = items, total = state.total + action.amount, version = state.version + 1)
  }
  is Action.Rename -> {
    val items = ArrayList(state.items)
    val i = action.id.toInt()
    items[i] = items[i].copy(name = action.name)
    state.copy(items = items, version = state.version + 1)
  }
  is Action.Clear -> state.copy(items = state.items.map { it.copy(qty = 0) }, total = 0, version = state.version + 1)
}

fun hChecksum(state: HState): Long {
  var sum = 0L
  for (it in state.items) {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if (it.name.startsWith("renamed")) sum += 1
  }
  return sum + state.total + state.version
}

// ---- the state machine
class Draft(var title: String, var lines: MutableList<String>) {
  fun copy(): Draft = Draft(title, ArrayList(lines))
}

sealed interface Doc {
  object Empty : Doc
  // `var` payload fields: needed for the option of TYP3 (a change in place after narrowing)
  class Editing(var draft: Draft, var dirty: Boolean) : Doc
}

// R8: an enum with a changeable part is copied like a record
fun docCopy(doc: Doc): Doc = when (doc) {
  is Doc.Editing -> Doc.Editing(doc.draft.copy(), doc.dirty)
  is Doc.Empty -> doc
}

class Editor(var doc: Doc, var cursor: Long)

fun stepLetter(doc: Doc, line: String): Doc {
  when (doc) {
    is Doc.Editing -> {
      val next = doc.draft.copy() // a pattern binding is a view; a store from a view is a COPY
      next.lines.add(line)
      return Doc.Editing(next, true)
    }
    is Doc.Empty -> return doc
  }
}

fun stepRefined(doc: Doc, line: String): Doc {
  when (doc) {
    is Doc.Editing -> {
      val next = doc.draft // the payload of an owner at its last use MOVES: the same object
      next.lines.add(line)
      return Doc.Editing(next, true)
    }
    is Doc.Empty -> return doc
  }
}

fun onKeyField(ed: Editor, line: String) {
  ed.doc = stepRefined(docCopy(ed.doc), line) // `ed.doc` is not an owner local: COPY
  ed.cursor += 1
}

fun onKeyInPlace(ed: Editor, line: String) {
  val doc = ed.doc
  if (doc is Doc.Editing) {
    doc.draft.lines.add(line)
    doc.dirty = true
  }
  ed.cursor += 1
}

fun linesOf(doc: Doc): Long = when (doc) {
  is Doc.Editing -> doc.draft.lines.size + cnStrLen(doc.draft.title) + (if (doc.dirty) 1 else 0)
  is Doc.Empty -> 0
}

fun newDoc(): Doc {
  val lines: MutableList<String> = ArrayList()
  for (i in 0 until 10_000) lines.add("line $i")
  return Doc.Editing(Draft("notes", lines), false)
}

// ---- SSR
class Row(var id: Long, var name: String, var email: String, var score: Double, var active: Boolean)
class Page(var title: String, var rows: MutableList<Row>)

fun makePage(n: Long): Page {
  val rows: MutableList<Row> = ArrayList()
  for (i in 0L until n) {
    val name = if (i % 10 == 3L) "Tom & \"Jerry\" <$i>" else "User $i"
    rows.add(Row(i, name, "user$i@example.com", i * 0.5, i % 3 == 0L))
  }
  return Page("Users <all>", rows)
}

fun writeEscaped(w: TextWriter, text: String) {
  if (!(text.contains("&") || text.contains("<") || text.contains(">") || text.contains("\""))) {
    w.append(text)
    return
  }
  w.append(text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;"))
}

fun renderCell(w: TextWriter, text: String) {
  w.append("<td>")
  writeEscaped(w, text)
  w.append("</td>")
}

// g0: by the letter: a template is a temporary string, then `write` copies it
fun render0(page: Page): String {
  val w = TextWriter()
  w.append("<h1>")
  writeEscaped(w, page.title)
  w.append("</h1>\n<table data-rows=\"${page.rows.size}\">\n")
  for (row in page.rows) {
    w.append("<tr class=\"${if (row.active) "on" else "off"}\"><td>${row.id}</td>")
    renderCell(w, row.name)
    renderCell(w, row.email)
    w.append("<td>${cnFloatText(row.score)}</td></tr>\n")
  }
  w.append("</table>\n")
  return w.toString()
}

// g1: refined (R9): the parts of a template go into the writer one by one
fun render1(page: Page): String {
  val w = TextWriter()
  w.append("<h1>")
  writeEscaped(w, page.title)
  w.append("</h1>\n<table data-rows=\"").append(page.rows.size).append("\">\n")
  for (row in page.rows) {
    w.append("<tr class=\"").append(if (row.active) "on" else "off").append("\"><td>").append(row.id).append("</td>")
    renderCell(w, row.name)
    renderCell(w, row.email)
    w.append("<td>").append(cnFloatText(row.score)).append("</td></tr>\n")
  }
  w.append("</table>\n")
  return w.toString()
}

// hand 1: what a Kotlin programmer writes first
fun escapeHand(text: String): String =
  if (text.none { it == '&' || it == '<' || it == '>' || it == '"' }) text
  else text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")

fun renderHand1(page: Page): String = buildString {
  append("<h1>${escapeHand(page.title)}</h1>\n<table data-rows=\"${page.rows.size}\">\n")
  for (row in page.rows) {
    append("<tr class=\"${if (row.active) "on" else "off"}\"><td>${row.id}</td><td>${escapeHand(row.name)}</td><td>${escapeHand(row.email)}</td><td>${cnFloatText(row.score)}</td></tr>\n")
  }
  append("</table>\n")
}

// hand 2: tuned: a sized builder, the escape in one pass
fun appendEscaped(sb: StringBuilder, text: String) {
  for (i in 0 until text.length) {
    when (val c = text[i]) {
      '&' -> sb.append("&amp;")
      '<' -> sb.append("&lt;")
      '>' -> sb.append("&gt;")
      '"' -> sb.append("&quot;")
      else -> sb.append(c)
    }
  }
}

fun renderHand2(page: Page): String {
  val sb = StringBuilder(page.rows.size * 100 + 64)
  sb.append("<h1>")
  appendEscaped(sb, page.title)
  sb.append("</h1>\n<table data-rows=\"").append(page.rows.size).append("\">\n")
  for (row in page.rows) {
    sb.append(if (row.active) "<tr class=\"on\"><td>" else "<tr class=\"off\"><td>").append(row.id).append("</td><td>")
    appendEscaped(sb, row.name)
    sb.append("</td><td>")
    appendEscaped(sb, row.email)
    sb.append("</td><td>").append(cnFloatText(row.score)).append("</td></tr>\n")
  }
  sb.append("</table>\n")
  return sb.toString()
}

// ---- measuring: 3 runs to warm up, then the best of RUNS
var sink = 0L

inline fun report(task: String, variant: String, steps: Long, unit: String, body: () -> Pair<Double, Long>) {
  var best = Double.MAX_VALUE
  var check = 0L
  for (run in 0 until RUNS + 3) {
    val (ms, c) = body()
    if (run >= 3 && ms < best) best = ms
    check = c
  }
  println("kotlin ${task.padEnd(30)} ${variant.padEnd(40)} ${"%9.3f".format(best)} ms ${"%9.2f".format(best * 1000 / steps)} us/$unit  check $check")
}

inline fun timed(work: () -> Unit): Double {
  val t0 = System.nanoTime()
  work()
  return (System.nanoTime() - t0) / 1e6
}

fun main() {
  val acts = script(N, STEPS)
  val kept = script(N, KEPT)

  report("A no history, in place", "generated = hand", STEPS, "action") {
    val s = initial(N)
    val ms = timed { for (a in acts) apply(s, a) }
    Pair(ms, checksum(s))
  }
  report("A no history, immutable", "g0 (letter)", STEPS, "action") {
    var s = initial(N)
    val ms = timed { for (a in acts) s = reduceLetter(s, a) }
    Pair(ms, checksum(s))
  }
  report("A no history, immutable", "g1 (refined, mapTo)", STEPS, "action") {
    var s = initial(N)
    val ms = timed { for (a in acts) s = reduceRefined(s, a) }
    Pair(ms, checksum(s))
  }
  report("A no history, immutable", "g2 (refined, loop in place)", STEPS, "action") {
    var s = initial(N)
    val ms = timed { for (a in acts) s = reduceRefinedInPlace(s, a) }
    Pair(ms, checksum(s))
  }
  report("A no history, immutable", "hand (data class, map)", STEPS, "action") {
    var s = hInitial(N)
    val ms = timed { for (a in acts) s = hReduceMap(s, a) }
    Pair(ms, hChecksum(s))
  }
  report("A no history, immutable", "hand (data class, list copy)", STEPS, "action") {
    var s = hInitial(N)
    val ms = timed { for (a in acts) s = hReduceSlice(s, a) }
    Pair(ms, hChecksum(s))
  }

  report("B history, in place", "generated (copy, then apply)", KEPT, "action") {
    val s = initial(N)
    val h: MutableList<State> = ArrayList()
    val ms = timed { for (a in kept) { h.add(s.copy()); apply(s, a) } }
    var sum = checksum(s)
    for (old in h) sum += old.total
    Pair(ms, sum)
  }
  report("B history, immutable", "g0 (letter)", KEPT, "action") {
    var s = initial(N)
    val h: MutableList<State> = ArrayList()
    val ms = timed { for (a in kept) { h.add(s.copy()); s = reduceLetter(s, a) } }
    var sum = checksum(s)
    for (old in h) sum += old.total
    Pair(ms, sum)
  }
  report("B history, immutable", "g1 (refined, mapTo)", KEPT, "action") {
    var s = initial(N)
    val h: MutableList<State> = ArrayList()
    val ms = timed { for (a in kept) { h.add(s.copy()); s = reduceRefined(s, a) } }
    var sum = checksum(s)
    for (old in h) sum += old.total
    Pair(ms, sum)
  }
  report("B history", "hand (data class, map, sharing)", KEPT, "action") {
    var s = hInitial(N)
    val h: MutableList<HState> = ArrayList()
    val ms = timed { for (a in kept) { h.add(s); s = hReduceMap(s, a) } }
    var sum = hChecksum(s)
    for (old in h) sum += old.total
    Pair(ms, sum)
  }
  report("B history", "hand (data class, list copy, sharing)", KEPT, "action") {
    var s = hInitial(N)
    val h: MutableList<HState> = ArrayList()
    val ms = timed { for (a in kept) { h.add(s); s = hReduceSlice(s, a) } }
    var sum = hChecksum(s)
    for (old in h) sum += old.total
    Pair(ms, sum)
  }

  report("D one copy of 10,000 items", "State.copy() (deep)", 1, "copy") {
    val s = initial(N)
    var c = s
    val ms = timed { c = s.copy() }
    Pair(ms, c.items.size.toLong() + s.items.size)
  }

  report("C recount x100", "g0 (letter: copy)", 100, "call") {
    val s = initial(N)
    val ms = timed { for (i in 0 until 100) recountLetter(s) }
    Pair(ms, s.total)
  }
  report("C recount x100", "g1 (refined) = hand", 100, "call") {
    val s = initial(N)
    val ms = timed { for (i in 0 until 100) recountRefined(s) }
    Pair(ms, s.total)
  }

  report("E machine, 10,000 lines", "local, letter (copy the payload)", 200, "event") {
    var doc = newDoc()
    val ms = timed { for (i in 0 until 200) doc = stepLetter(doc, "x") }
    Pair(ms, linesOf(doc))
  }
  report("E machine, 10,000 lines", "local, refined (move)", 200, "event") {
    var doc = newDoc()
    val ms = timed { for (i in 0 until 200) doc = stepRefined(doc, "x") }
    Pair(ms, linesOf(doc))
  }
  report("E machine, 10,000 lines", "field of an `&` record (copy)", 200, "event") {
    val ed = Editor(newDoc(), 0)
    val ms = timed { for (i in 0 until 200) onKeyField(ed, "x") }
    sink += ed.cursor
    Pair(ms, linesOf(ed.doc))
  }
  report("E machine, 10,000 lines", "field, payload changed in place", 200, "event") {
    val ed = Editor(newDoc(), 0)
    val ms = timed { for (i in 0 until 200) onKeyInPlace(ed, "x") }
    sink += ed.cursor
    Pair(ms, linesOf(ed.doc))
  }

  // ---- SSR: 1000 rows, 200 pages for each run, best of 15 runs after 5 runs to warm up
  val page = makePage(1000)
  val same = render0(page) == render1(page) && render1(page) == renderHand1(page) && renderHand1(page) == renderHand2(page)
  println("kotlin SSR all forms give the same page: $same, scalars ${cnStrLen(render1(page))}")
  val forms: List<Pair<String, (Page) -> String>> = listOf(
    Pair("g0 letter (template string, then append)", ::render0),
    Pair("g1 refined (parts into the StringBuilder)", ::render1),
    Pair("hand 1 (buildString, templates)", ::renderHand1),
    Pair("hand 2 (sized builder, one-pass escape)", ::renderHand2),
  )
  for ((name, render) in forms) {
    var best = Double.MAX_VALUE
    var size = 0
    for (run in 0 until 20) {
      val t0 = System.nanoTime()
      for (i in 0 until 200) size = render(page).length
      val us = (System.nanoTime() - t0) / 1e3 / 200
      if (run >= 5 && us < best) best = us
    }
    println("kotlin SSR 1000 rows  ${name.padEnd(52)} ${"%.1f".format(best)} us/page  chars $size")
  }
}
