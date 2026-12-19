package conformance

fun <T> last(xs: List<T>, copy: (T) -> T, list: () -> MutableList<T>): T? = 
    list().also { it.addAll(xs) }.lastOrNull()?.let(copy)
fun <T> larger(a: T, b: T, copy: (T) -> T, eq: (T, T) -> Boolean, cmp: (T, T) -> Long, list: () -> MutableList<T>): T =
    if (!eq(a, b) && cmp(a, b) < 0) copy(b) else list().also { it.add(copy(a)) }[0]
fun <T> keep(value: T, log: StringBuilder, copy: (T) -> T, show: (T) -> String, inner: (T) -> String, list: () -> MutableList<T>): T {
    log.append("kept ").append(show(value))
    return if (inner(value).isEmpty()) list()[0] else copy(value)
}
fun <A, B> pick(
    a: A, b: B, seen: MutableList<A>,
    copyA: (A) -> A, copyB: (B) -> B,
    showA: (A) -> String, innerA: (A) -> String, eqA: (A, A) -> Boolean,
    eqB: (B, B) -> Boolean,
    listA: () -> MutableList<A>, listB: () -> MutableList<B>,
): B {
    val fresh = listA()
    if (showA(a) != "" && innerA(a) != "" && seen.none { eqA(it, a) }) fresh.add(copyA(a))
    seen.addAll(fresh)
    val one = listB()
    one.add(copyB(b))
    return if (eqB(b, one[0])) one[0] else b
}
