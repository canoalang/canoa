// Hand-written as the Kotlin emitter would print 03-reducer.canoa (draft 1: VAL3..VAL8, TGT5).
@file:JvmName("MainKt")

class Item(var id: Long, var name: String, var qty: Long, var tags: MutableList<String>) {
  fun copy(): Item = Item(id, name, qty, ArrayList(tags))
  override fun equals(other: Any?): Boolean =
    other is Item && id == other.id && name == other.name && qty == other.qty && tags == other.tags
  override fun hashCode(): Int = 31 * (31 * (31 * id.hashCode() + name.hashCode()) + qty.hashCode()) + tags.hashCode()
}

class Meta(var owner: String, var labels: MutableList<String>) {
  fun copy(): Meta = Meta(owner, ArrayList(labels))
  override fun equals(other: Any?): Boolean = other is Meta && owner == other.owner && labels == other.labels
  override fun hashCode(): Int = 31 * owner.hashCode() + labels.hashCode()
}

class State(var items: MutableList<Item>, var total: Long, var version: Long, var meta: Meta) {
  fun copy(): State = State(cnCopyList(items) { it.copy() }, total, version, meta.copy())
  override fun equals(other: Any?): Boolean =
    other is State && items == other.items && total == other.total && version == other.version && meta == other.meta
  override fun hashCode(): Int = 31 * (31 * (31 * items.hashCode() + total.hashCode()) + version.hashCode()) + meta.hashCode()
}

// An enum with payloads is a sealed interface. Every payload here is a shared value: no copy function.
sealed interface Action {
  class Add(val id: Long, val amount: Long) : Action {
    override fun equals(other: Any?): Boolean = other is Add && id == other.id && amount == other.amount
    override fun hashCode(): Int = 31 * id.hashCode() + amount.hashCode()
  }
  class Rename(val id: Long, val name: String) : Action {
    override fun equals(other: Any?): Boolean = other is Rename && id == other.id && name == other.name
    override fun hashCode(): Int = 31 * id.hashCode() + name.hashCode()
  }
  object Clear : Action
}

fun initial(n: Long): State {
  val items: MutableList<Item> = ArrayList()
  var total = 0L
  for (i in 0L until n) {
    val qty = i % 7
    items.add(Item(i, "item $i", qty, arrayListOf("new", "stock"))) // literal -> MOVE
    total = total + qty
  }
  return State(items, total, 0, Meta("lab", arrayListOf("a", "b"))) // items -> MOVE
}

fun script(n: Long, count: Long): MutableList<Action> {
  val out: MutableList<Action> = ArrayList()
  for (i in 0L until count) {
    val id = (i * 7919) % n
    if (i % 10 == 9L) {
      out.add(Action.Rename(id, "renamed $i"))
    } else if (i == 25L) {
      out.add(Action.Clear)
    } else {
      out.add(Action.Add(id, i + 1))
    }
  }
  return out
}

// Style 1: change in place. &state: a record is passed itself. action: read-only.
fun apply(state: State, action: Action) {
  when (action) {
    is Action.Add -> {
      val item = state.items[cnIndex(action.id)]
      item.qty = item.qty + action.amount
      state.total = state.total + action.amount
    }
    is Action.Rename -> {
      state.items[cnIndex(action.id)].name = action.name // a string is shared: no copy exists
    }
    is Action.Clear -> {
      for (it in state.items) { // for (&it of state.items)
        it.qty = 0
      }
      state.total = 0
    }
  }
  state.version = state.version + 1
}

// Style 2: the immutable style. By the letter `state` is read-only.
fun reduce(state: State, action: Action): State {
  when (action) {
    is Action.Add -> {
      val id = action.id
      val amount = action.amount
      return State(
        // `{ ...it, qty }`: `tags` is a part of a read-only parameter -> COPY. `: it` -> COPY
        state.items.mapTo(ArrayList(state.items.size)) { it -> if (it.id == id) Item(it.id, it.name, it.qty + amount, ArrayList(it.tags)) else it.copy() },
        state.total + amount,
        state.version + 1,
        state.meta.copy(), // `...state`: a part of a read-only parameter -> COPY
      )
    }
    is Action.Rename -> {
      val id = action.id
      val name = action.name
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> if (it.id == id) Item(it.id, name, it.qty, ArrayList(it.tags)) else it.copy() },
        state.total,
        state.version + 1,
        state.meta.copy(), // COPY
      )
    }
    is Action.Clear -> {
      return State(
        state.items.mapTo(ArrayList(state.items.size)) { it -> Item(it.id, it.name, 0, ArrayList(it.tags)) },
        0,
        state.version + 1,
        state.meta.copy(), // COPY
      )
    }
  }
}

// The loop reads `state.items` and the body changes `state.total`: two parts of one root.
fun recount(state: State) {
  state.total = 0
  // VAL4 by the letter: the body changes the root of the place of the loop -> COPY of the array taken before.
  val itemsCopy = cnCopyList(state.items) { it.copy() }
  for (it in itemsCopy) {
    state.total = state.total + it.qty
  }
}

fun checksum(state: State): Long {
  var sum = 0L
  for (it in state.items) {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if (it.name.startsWith("renamed")) {
      sum = sum + 1
    }
  }
  return sum + state.total + state.version
}

fun main() {
  val n = 10000L
  val actions = script(n, 40)

  val a = initial(n)
  for (action in actions) {
    apply(a, action)
  }
  println("in place:  total ${a.total} version ${a.version} checksum ${checksum(a)}")

  var b = initial(n)
  for (action in actions) {
    b = reduce(b, action) // read-only arguments: no copy here; the copies are inside `reduce`
  }
  println("immutable: total ${b.total} version ${b.version} checksum ${checksum(b)}")
  println("same result: ${a == b}")

  val history: MutableList<State> = ArrayList()
  var c = initial(n)
  for (action in actions) {
    history.add(c.copy()) // owned parameter of push: `c` is read below -> COPY
    c = reduce(c, action)
  }
  var versions = 0L
  var totals = 0L
  for (old in history) {
    versions = versions + old.version
    totals = totals + old.total
  }
  println("history: ${history.size} states, versions $versions, totals $totals, first ${history[0].total}, last ${history[39].total}")
  println("current: total ${c.total} version ${c.version} same ${c == a}")

  val log: MutableList<State> = ArrayList()
  val d = initial(n)
  for (action in actions) {
    log.add(d.copy()) // owned parameter of push: `d` is changed below -> COPY
    apply(d, action)
  }
  println("log: ${log.size} states, same history ${log == history}")

  recount(a)
  println("recount: ${a.total}")
}
