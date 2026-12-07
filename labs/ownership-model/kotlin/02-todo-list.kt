// Hand-written as the Kotlin emitter would print 02-todo-list.canoa (draft 1: VAL3..VAL8, TGT5).
@file:JvmName("MainKt")

class Todo(var id: Long, var title: String, var done: Boolean) {
  fun copy(): Todo = Todo(id, title, done)
  override fun equals(other: Any?): Boolean = other is Todo && id == other.id && title == other.title && done == other.done
  override fun hashCode(): Int = 31 * (31 * id.hashCode() + title.hashCode()) + done.hashCode()

  // self: read-only
  fun label(): String {
    val mark = if (done) "[x]" else "[ ]"
    return "$mark $id. $title"
  }

  // &self: a record is passed itself (VAL6)
  fun toggle() {
    done = !done
  }
}

// &todos: a list is passed itself. &nextId: an `int` has an immutable representation, so the new value is
// returned and the caller stores it back (VAL6). FINDING K1: a Kotlin parameter is a `val`. The emitter must
// rename the parameter and open a local `var`; a second `&` of this kind, or a result, needs a holder object.
fun add(todos: MutableList<Todo>, nextId0: Long, title: String): Long {
  var nextId = nextId0
  todos.add(Todo(nextId, title, false)) // literal -> MOVE; title -> MOVE (a string)
  nextId = nextId + 1
  return nextId
}

fun complete(t: Todo) {
  t.done = true
}

fun rename(t: Todo, title: String) {
  t.title = title
}

fun main() {
  val todos: MutableList<Todo> = ArrayList()
  var nextId = 1L
  nextId = add(todos, nextId, "write spec")
  nextId = add(todos, nextId, "build lab")
  nextId = add(todos, nextId, "measure")
  nextId = add(todos, nextId, "ship")

  complete(todos[0]) // `&` argument with an index: the element record is passed itself
  todos[1].toggle()
  rename(todos[3], "ship it")

  // for (&t of todos): the elements are records, changed in place
  for (t in todos) {
    t.title = t.title.uppercase()
  }

  val first = todos[0] // ALIAS (first is only read; todos does not change while it lives)
  println(first.label())

  // `filter` gives a new array: the kept elements are copied
  val open = todos.filter { t -> !t.done }.mapTo(ArrayList()) { t -> t.copy() }
  val titles = open.mapTo(ArrayList()) { t -> t.title }
  println(titles.joinToString(", "))

  val doneCount = todos.filter { t -> t.done }.mapTo(ArrayList()) { t -> t.copy() }.size // F2-2: copies to count
  println("$doneCount of ${todos.size} done")

  val copy = todos[2].copy() // COPY (copy is changed)
  copy.toggle()
  println(copy.label())

  for (t in todos) {
    println(t.label())
  }

  // FINDING K2: an `int[]` is a `MutableList<Long>`: every element is a boxed `java.lang.Long`.
  val scores: MutableList<Long> = arrayListOf(1L, 2L, 3L)
  // for (&s of scores): an `int` has an immutable representation: a loop by index with a store back
  for (i in 0 until scores.size) {
    var s = scores[i]
    s = s * 2
    scores[i] = s
  }
  println("${scores.joinToString(",")} next $nextId")
}
