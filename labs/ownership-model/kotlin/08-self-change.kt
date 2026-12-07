// Hand-written as the Kotlin emitter would print 08-self-change.canoa (draft 1: VAL3..VAL8, TGT5).
// A loop that changes its own list must work on the copy: without it the JVM throws
// `ConcurrentModificationException` (see counter/kotlin/Loop.kt). TypeScript gives a wrong result there.
@file:JvmName("MainKt")

class Job(var id: Long, var retries: Long) {
  fun copy(): Job = Job(id, retries)
  override fun equals(other: Any?): Boolean = other is Job && id == other.id && retries == other.retries
  override fun hashCode(): Int = 31 * id.hashCode() + retries.hashCode()
}

sealed interface Phase {
  object Idle : Phase
  class Running(val job: Job, val step: Long) : Phase
  class Done(val summary: String) : Phase
}

var queue: MutableList<Job> = ArrayList()
var log: MutableList<String> = ArrayList()
var processed = 0L

fun enqueue(id: Long) {
  queue.add(Job(id, 0))
}

fun note(text: String) {
  log.add(text)
}

fun grow(): Long {
  enqueue(99)
  return queue.size.toLong()
}

fun sizeThen(jobs: MutableList<Job>, after: Long): String {
  return "${jobs.size} then $after"
}

// The loop reads `queue`. The body calls `enqueue`, which changes `queue`.
fun drain(): Long {
  var count = 0L
  // the loop works on a COPY taken before (VAL4, VAL8): a deep copy
  val queueCopy = cnCopyList(queue) { it.copy() }
  for (job in queueCopy) {
    count = count + 1
    if (job.id < 3) {
      enqueue(job.id + 10)
    }
  }
  processed = processed + count
  return count
}

fun phaseText(phase: Phase): String {
  return when (phase) {
    is Phase.Idle -> "idle"
    is Phase.Running -> "running ${phase.job.id} step ${phase.step}"
    is Phase.Done -> "done: ${phase.summary}"
  }
}

fun main() {
  // 1. the body changes the root of the place of the loop -> the loop works on a COPY taken before
  val xs: MutableList<Long> = arrayListOf(1L, 2L, 3L)
  val xsCopy = ArrayList(xs)
  for (x in xsCopy) {
    if (x < 3) {
      xs.add(x * 10)
    }
  }
  println(xs.joinToString(","))

  val jobs: MutableList<Job> = arrayListOf(Job(1, 0), Job(2, 0))
  val jobsCopy = cnCopyList(jobs) { it.copy() } // COPY taken before (VAL4): a deep copy
  for (job in jobsCopy) {
    jobs[0].retries = jobs[0].retries + job.id
    jobs.add(Job(job.id + 100, job.retries))
  }
  println("${jobs.size} ${jobs[0].retries} ${jobs[2].id} ${jobs[3].id} ${jobs[2].retries}")

  // 2. the arm changes the root of the matched place -> the match works on a copy taken before.
  // An enum value is shared (VAL3): the copy is the same object.
  var phase: Phase = Phase.Running(Job(7, 1), 1)
  val matched = phase
  when (matched) {
    is Phase.Running -> {
      val job = matched.job
      val step = matched.step
      phase = Phase.Done("job ${job.id}")
      println("${job.id} ${job.retries} $step -> ${phaseText(phase)}")
    }
    else -> {
      println("not running")
    }
  }

  // 3. a top-level `let` read while a called function changes it
  enqueue(1)
  enqueue(2)
  enqueue(5)
  val before = cnCopyList(queue) { it.copy() } // COPY (`drain` may change `queue` while `before` lives)
  val n = drain()
  println("${before.size} $n ${queue.size} $processed")

  val head = queue[0] // ALIAS (`note` writes only `log`)
  note("head ${head.id}")
  println("${head.id} ${log.size}")

  // `grow()` may change `queue`: the first argument is a COPY taken before (VAL8)
  val arg0 = cnCopyList(queue) { it.copy() }
  println(sizeThen(arg0, grow()))
  println("${queue.size} ${queue[5].id}")
}
