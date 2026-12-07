// What `int[]` costs on the JVM with each representation. TGT5 of draft 1 maps `T[]` to MutableList,
// which boxes every number. The other rows use primitive storage.

/** A growable list of the runtime with primitive storage: what `int[]` needs on the JVM. */
class CnLongList(@JvmField var data: LongArray, @JvmField var size: Int) {
    operator fun get(i: Int): Long {
        if (i >= size) cnTrap("index out of range") // a negative index fails the bounds check of the JVM
        return data[i]
    }

    fun push(v: Long) {
        if (size == data.size) data = data.copyOf(maxOf(8, size * 2))
        data[size++] = v
    }
}

// design A, every operation checked
fun sumBoxedA(xs: MutableList<Long>): Long {
    var s = 0L
    for (x in xs) {
        s = cnAddA(s, x)
    }
    return s
}

fun dotBoxedA(a: MutableList<Long>, b: MutableList<Long>): Long {
    val n = minOf(a.size, b.size)
    var s = 0L
    for (i in 0 until n) {
        s = cnAddA(s, cnMulA(a[i], b[i]))
    }
    return s
}

fun sumCnListA(xs: CnLongList): Long {
    var s = 0L
    for (i in 0 until xs.size) {
        s = cnAddA(s, xs[i])
    }
    return s
}

fun dotCnListA(a: CnLongList, b: CnLongList): Long {
    val n = minOf(a.size, b.size)
    var s = 0L
    for (i in 0 until n) {
        s = cnAddA(s, cnMulA(a[i], b[i]))
    }
    return s
}

// design C (32 bits, wraps) on a boxed list
fun sumBoxedC(xs: MutableList<Int>): Int {
    var s = 0
    for (x in xs) {
        s += x
    }
    return s
}

fun dotBoxedC(a: MutableList<Int>, b: MutableList<Int>): Int {
    val n = minOf(a.size, b.size)
    var s = 0
    for (i in 0 until n) {
        s += a[i] * b[i]
    }
    return s
}

fun usedHeap(): Long {
    val rt = Runtime.getRuntime()
    repeat(3) { System.gc() }
    return rt.totalMemory() - rt.freeMemory()
}

fun runLists(h: H, d: Data) {
    val m0 = usedHeap()
    val boxedXs: MutableList<Long> = ArrayList<Long>(d.xs64.size).also { l -> d.xs64.forEach { l.add(it) } }
    val m1 = usedHeap()
    val cnXs = CnLongList(d.xs64.copyOf(), d.xs64.size)
    val m2 = usedHeap()
    println("NOTE\tkotlin\tbytes per element\tArrayList<Long>\t${(m1 - m0) / d.xs64.size}\tCnLongList\t${(m2 - m1) / d.xs64.size}")
    val boxedA: MutableList<Long> = ArrayList<Long>().also { l -> d.da64.forEach { l.add(it) } }
    val boxedB: MutableList<Long> = ArrayList<Long>().also { l -> d.db64.forEach { l.add(it) } }
    val cnA = CnLongList(d.da64.copyOf(), d.da64.size)
    val cnB = CnLongList(d.db64.copyOf(), d.db64.size)
    val boxedXs32: MutableList<Int> = ArrayList<Int>().also { l -> d.xs32.forEach { l.add(it) } }
    val boxedA32: MutableList<Int> = ArrayList<Int>().also { l -> d.da32.forEach { l.add(it) } }
    val boxedB32: MutableList<Int> = ArrayList<Int>().also { l -> d.db32.forEach { l.add(it) } }
    h.bench("sum", "A-chk MutableList<Long>") { sumBoxedA(boxedXs) }
    h.bench("sum", "A-chk CnLongList") { sumCnListA(cnXs) }
    h.bench("sum", "C MutableList<Int>") { sumBoxedC(boxedXs32).toLong() }
    h.bench("dot", "A-chk MutableList<Long>") { dotBoxedA(boxedA, boxedB) }
    h.bench("dot", "A-chk CnLongList") { dotCnListA(cnA, cnB) }
    h.bench("dot", "C MutableList<Int>") { dotBoxedC(boxedA32, boxedB32).toLong() }
}
