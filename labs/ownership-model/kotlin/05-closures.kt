// Hand-written as the Kotlin emitter would print 05-closures.canoa (draft 1: VAL3..VAL8, TGT5).
// A Kotlin lambda captures a `var` itself (the compiler makes a `Ref` object), so a "shared cell" (VAL7)
// needs no text here. A record with a function field has no `==` (F5-3).
@file:JvmName("MainKt")

class Counter(var next: () -> Long, var reset: () -> Unit) {
  fun copy(): Counter = Counter(next, reset) // a function value is shared
}

class Ops(var inc: (Long) -> Long, var label: (Long) -> String) {
  fun copy(): Ops = Ops(inc, label)
}

class Visitor(var name: String, var visits: Long) {
  fun copy(): Visitor = Visitor(name, visits)
  override fun equals(other: Any?): Boolean = other is Visitor && name == other.name && visits == other.visits
  override fun hashCode(): Int = 31 * name.hashCode() + visits.hashCode()
}

fun makeCounter(start: Long): () -> Long {
  var n = start // a cell: Kotlin makes a `Ref.LongRef`
  return {
    n = n + 1
    n
  }
}

fun makeCounterRecord(start: Long): Counter {
  var n = start // one cell for the two lambdas
  return Counter(
    {
      n = n + 1
      n
    },
    {
      n = start
    },
  )
}

// f: read-only and only called. FINDING K3: `(Long) -> Long` is `Function1<Long, Long>`: every call boxes.
fun applyTwice(f: (Long) -> Long, x: Long): Long {
  return f(f(x))
}

fun main() {
  // 1. a counter factory
  val a = makeCounter(0)
  val b = makeCounter(10)
  println("${a()} ${a()} ${b()} ${a()}")

  // 2. two lambdas share one `let`
  var total = 0L
  val add = { x: Long ->
    total = total + x
  }
  val get = { total }
  add(5)
  add(7)
  total = total + 100
  println("${get()} $total")

  // 3. lambdas passed to `filter`, `map`, `forEach` read and change locals
  val limit = 3L
  val seen: MutableList<Long> = ArrayList()
  val xs: MutableList<Long> = arrayListOf(1L, 2L, 3L, 4L, 5L, 6L)
  val big = xs.filterTo(ArrayList()) { x -> x > limit } // elements are `int`: shared, no copy exists
  val scaled = big.mapTo(ArrayList()) { x -> x * limit }
  xs.forEach { x ->
    seen.add(x * 2)
  }
  println("${big.joinToString(",")} | ${scaled.joinToString(",")} | ${seen.size}")

  // 4. a record of functions
  val ops = Ops({ n -> n + limit }, { n -> "#$n" })
  println(ops.label(applyTwice(ops.inc, 1)))
  val c = makeCounterRecord(5)
  val d = c // ALIAS (c is not changed while d lives)
  println("${c.next()} ${d.next()} ${c.next()}")
  c.reset()
  println("${d.next()}")

  // 5. a captured record: a call of the lambda changes the variable
  val user = Visitor("Ana", 0)
  val visit = {
    user.visits = user.visits + 1
  }
  visit()
  visit()
  user.name = "Bia"
  val snapshot = user.copy() // COPY (C20): `visit()` changes `user` while `snapshot` lives
  visit()
  println("${user.name} ${user.visits} ${snapshot.visits}")
}
