// Part 2. What Kotlin does with the forms that the Kotlin emitter prints. Compiled with kotlin/cn_rt.kt.
// Run: tools/run-counter-p2.sh  (results/counter-swift-kotlin.txt)
@file:JvmName("Probes")

class Job(var id: Long, var retries: Long) {
  fun copy(): Job = Job(id, retries)
}

class Counter(var n: Long) {
  fun copy(): Counter = Counter(n)
}

// ---- 1. a loop that changes its own list
fun loopNoSnapshot(): String {
  val xs: MutableList<Long> = arrayListOf(1L, 2L, 3L)
  return try {
    for (x in xs) { // loop = View: wrong, the body changes `xs`
      if (x < 3) xs.add(x * 10)
    }
    xs.joinToString(",")
  } catch (e: ConcurrentModificationException) {
    "ConcurrentModificationException"
  }
}

fun loopSnapshot(): String {
  val xs: MutableList<Long> = arrayListOf(1L, 2L, 3L)
  val xsCopy = ArrayList(xs) // loop = Snapshot
  for (x in xsCopy) {
    if (x < 3) xs.add(x * 10)
  }
  return xs.joinToString(",")
}

// A change of an element in place is no structural change: no exception, a wrong result.
fun loopElementChange(snapshot: Boolean): String {
  val jobs: MutableList<Job> = arrayListOf(Job(1, 0), Job(2, 0))
  val source = if (snapshot) cnCopyList(jobs) { it.copy() } else jobs
  var seen = 0L
  for (job in source) {
    jobs[1].retries = jobs[1].retries + 5 // the body changes an element that the loop reads later
    seen = seen + job.retries
  }
  return "$seen"
}

// ---- 2. P2-C2: an extern function runs a kept lambda
val kept: MutableList<() -> Unit> = ArrayList()
fun onTick(cb: () -> Unit) { kept.add(cb) }
fun runTicks() { for (cb in kept) cb() }
var scores: MutableList<Long> = arrayListOf(1L, 2L, 3L)

fun externView(): String {
  onTick { scores.add(4) }
  val before = scores // ALIAS by 4.10: `runTicks()` has an empty summary
  runTicks()
  return "${before.size} ${scores.size}"
}

// ---- 3. P2-C5: copy in, copy out of a record
var box = Counter(0)
fun bumpBox(c: Counter) {
  c.n = c.n + 1
  box.n = box.n + 10
  c.n = c.n + 1
}

// ---- 4. `&` on a value of an immutable representation, when the function also has a result.
// fn take(&n: int, by: int): bool { if (n < by) { return false }  n = n - by  return true }
// Form A: one holder object for the two values.
class TakeResult(val result: Boolean, val n: Long)
fun takeA(n0: Long, by: Long): TakeResult {
  var n = n0
  if (n < by) return TakeResult(false, n)
  n = n - by
  return TakeResult(true, n)
}

// Form B: a generic `Pair`: the `Long` and the `Boolean` are boxed.
fun takeB(n0: Long, by: Long): Pair<Boolean, Long> {
  var n = n0
  if (n < by) return Pair(false, n)
  n = n - by
  return Pair(true, n)
}

// Form C: the caller passes a cell for the `&` value (the POC form, without the write-back lambda).
class LongCell(@JvmField var value: Long)
fun takeC(n: LongCell, by: Long): Boolean {
  if (n.value < by) return false
  n.value = n.value - by
  return true
}

// Form D: hand-written Kotlin: the caller owns a field.
class Wallet(@JvmField var n: Long) {
  fun take(by: Long): Boolean {
    if (n < by) return false
    n = n - by
    return true
  }
}

inline fun bestOf(runs: Int, work: () -> Long): Pair<Double, Long> {
  var best = Double.MAX_VALUE
  var check = 0L
  for (r in 0 until runs) {
    val t0 = System.nanoTime()
    check = work()
    val ns = (System.nanoTime() - t0).toDouble()
    if (ns < best) best = ns
  }
  return Pair(best, check)
}

// ---- 5. the order of evaluation
val order = StringBuilder()
fun i(): Int { order.append("i "); return 1 }
fun v(): Long { order.append("v "); return 7 }
fun set(slot: Long, value: Long): Long = value + slot * 0
fun set2(value: Long, slot: Long): Long = value + slot * 0
class P(var n: Long)
val p = P(1)
fun bumpP(): Long { p.n = 10; return 1 }
fun rd(q: P, b: Long): Long = q.n + b

fun main() {
  println("kotlin loop over a list that the body changes, View:      ${loopNoSnapshot()}")
  println("kotlin loop over a list that the body changes, Snapshot:  ${loopSnapshot()}")
  println("kotlin loop, the body changes an element, View:           ${loopElementChange(false)}   (reference 0)")
  println("kotlin loop, the body changes an element, Snapshot:       ${loopElementChange(true)}")
  println("kotlin P2-C2 extern runs a kept lambda, view:             ${externView()}   (reference 3 4)")
  bumpBox(box)
  println("kotlin P2-C5 `&` record, the object itself:               ${box.n}   (Rust and Swift: 2)")
  box = Counter(0)
  val t = box.copy()
  bumpBox(t)
  box = t
  println("kotlin P2-C5 `&` record, copy in and copy out:            ${box.n}")

  val rounds = 20_000_000
  val a = bestOf(7) { var n = 1L shl 40; var hits = 0L; for (k in 0 until rounds) { val r = takeA(n, 3); n = r.n; if (r.result) hits++ }; hits + n }
  val b = bestOf(7) { var n = 1L shl 40; var hits = 0L; for (k in 0 until rounds) { val r = takeB(n, 3); n = r.second; if (r.first) hits++ }; hits + n }
  val c = bestOf(7) { var n = 1L shl 40; var hits = 0L; for (k in 0 until rounds) { val cell = LongCell(n); val r = takeC(cell, 3); n = cell.value; if (r) hits++ }; hits + n }
  val d = bestOf(7) { val w = Wallet(1L shl 40); var hits = 0L; for (k in 0 until rounds) { if (w.take(3)) hits++ }; hits + w.n }
  println("kotlin `&n: int` with a result, holder class:             ${"%.2f".format(a.first / rounds)} ns/call  check ${a.second}")
  println("kotlin `&n: int` with a result, Pair (boxed):             ${"%.2f".format(b.first / rounds)} ns/call  check ${b.second}")
  println("kotlin `&n: int` with a result, cell from the caller:     ${"%.2f".format(c.first / rounds)} ns/call  check ${c.second}")
  println("kotlin the same by hand (a field of the owner):           ${"%.2f".format(d.first / rounds)} ns/call  check ${d.second}")

  val xs: MutableList<Long> = arrayListOf(0L, 0L, 0L)
  run { val i0 = i(); xs[i0] = set(xs[i0], v()) }
  println("kotlin order: ${order}| set(&xs[i()], v())")
  order.setLength(0)
  run { val v0 = v(); val i0 = i(); xs[i0] = set2(v0, xs[i0]) }
  println("kotlin order: ${order}| set2(v(), &xs[i()])")
  println("kotlin rd(p, bump()) with the object itself:              ${rd(p, bumpP())}   (reference 2)")
}
