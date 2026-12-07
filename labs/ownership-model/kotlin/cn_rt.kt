// Lab runtime for the hand-written "generated" Kotlin. Stands for the Canoa runtime (TGT5).
// Kotlin 2.2 language subset: no `val _ =`, no context parameters, no collection literals.

/** Float text by the ECMAScript rules (NUM5). Enough for the lab: a whole value prints without ".0". */
fun cnFloatText(d: Double): String = if (d == Math.rint(d) && Math.abs(d) < 1e15) d.toLong().toString() else d.toString()

/** `s.length`: the number of scalars (STR2). */
fun cnStrLen(s: String): Long = s.codePointCount(0, s.length).toLong()

/** `s.slice(from)`: counts scalars. */
fun cnSliceFrom(s: String, from: Long): String = s.substring(s.offsetByCodePoints(0, from.toInt()))

/** An index is an `int` (`Long`). A JVM list takes an `Int`: the conversion must check, or 2^32 becomes 0. */
fun cnIndex(i: Long): Int = Math.toIntExact(i)

/** The copy of a list whose elements need a copy (VAL3). A list of shared values is copied with `ArrayList(xs)`. */
inline fun <T> cnCopyList(xs: List<T>, copy: (T) -> T): MutableList<T> {
  val out = ArrayList<T>(xs.size)
  for (x in xs) out.add(copy(x))
  return out
}

/** The copy of a map whose values need a copy. Keys are shared values. */
inline fun <K, V> cnCopyMap(m: Map<K, V>, copy: (V) -> V): LinkedHashMap<K, V> {
  val out = LinkedHashMap<K, V>(m.size * 2)
  for (e in m.entries) out.put(e.key, copy(e.value))
  return out
}

/** `TextWriter` of the prelude (STR4): the `StringBuilder` itself. A mutable object: it is passed itself (VAL6). */
typealias TextWriter = StringBuilder

/** `Result<T, E>` of the prelude. */
sealed interface CnResult<out T, out E> {
  class Ok<T>(val value: T) : CnResult<T, Nothing>
  class Err<E>(val error: E) : CnResult<Nothing, E>
}
