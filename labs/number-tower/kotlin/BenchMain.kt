// Number kernels, Kotlin target (JVM). Build and run: see ../README.md (run.sh does it).

fun envNum(name: String, fallback: Long): Long = System.getenv(name)?.toLongOrNull() ?: fallback

class H {
    private val samples = envNum("CN_SAMPLES", 15).toInt()
    private val sampleNanos = envNum("CN_SAMPLE_MS", 500) * 1_000_000
    private val warmNanos = envNum("CN_WARM_MS", 2000) * 1_000_000
    private val minWarmRuns = envNum("CN_WARM_RUNS", 30).toInt()
    private val only: List<String> = System.getenv("CN_ONLY")?.split(",") ?: emptyList()

    /**
     * Runs `f` until the warm-up is over (the JIT compiles in that time), then takes timed runs:
     * `samples` at least, and for `sampleNanos` at least. Prints the best and the median.
     */
    fun bench(kernel: String, variant: String, f: () -> Long) {
        if (only.isNotEmpty() && kernel !in only) return
        val t0 = System.nanoTime()
        val check = f()
        var runs = 1
        while (runs < minWarmRuns || System.nanoTime() - t0 < warmNanos) {
            check(f() == check) { "$kernel $variant: the result changed between runs" }
            runs++
        }
        var times = LongArray(5000)
        var count = 0
        val s0 = System.nanoTime()
        while (count < samples || (System.nanoTime() - s0 < sampleNanos && count < 5000)) {
            val t = System.nanoTime()
            val r = f()
            times[count++] = System.nanoTime() - t
            check(r == check) { "$kernel $variant: the result changed between runs" }
        }
        times = times.copyOf(count)
        times.sort()
        println("RESULT\tkotlin\t$kernel\t$variant\t${times[0]}\t${times[count / 2]}\t$check")
    }
}

/** The same pseudo-random data on every target: a 32-bit LCG, values from bits 8..32. */
class Data {
    private var seed = 12345
    private fun next(): Long {
        seed = seed * 1664525 + 1013904223
        return (seed ushr 8).toLong()
    }

    private val n = 1_000_000
    val fibN = envNum("CN_FIB_N", 35)
    val sieveN = envNum("CN_SIEVE_N", 5_000_000)
    val formatN = envNum("CN_FORMAT_N", 200_000)
    val matN = envNum("CN_MAT_N", 160)
    val bigBase = envNum("CN_BIG_BASE", 1_700_000_000_000)
    val xs64 = LongArray(n) { next() % 1000 }
    val da64 = LongArray(n) { next() % 41 - 20 }
    val db64 = LongArray(n) { next() % 41 - 20 }
    val big64 = LongArray(n) { 5_000_000_000 + next() % 1_000_000 }
    val bytes = ByteArray(n) { (next() shr 16).toByte() }
    val sorted64 = LongArray(n) { 2L * it }
    val keys64 = LongArray(200_000) { next() % 2_000_000 }
    val ma = DoubleArray((matN * matN).toInt()) { (next() % 1000).toDouble() / 1000.0 }
    val mb = DoubleArray((matN * matN).toInt()) { (next() % 1000).toDouble() / 1000.0 }
    val xs32 = IntArray(n) { xs64[it].toInt() }
    val da32 = IntArray(n) { da64[it].toInt() }
    val db32 = IntArray(n) { db64[it].toInt() }
    val sorted32 = IntArray(n) { sorted64[it].toInt() }
    val keys32 = IntArray(keys64.size) { keys64[it].toInt() }
}

fun matChecksum(c: DoubleArray): Long {
    var s = 0.0
    for (x in c) {
        s += x
    }
    return (s * 1000.0).toLong()
}

// K4: fixed-width wrapping types (NUM3). The same code in designs A, B and C.
// `u8[]` is a ByteArray here (signed bytes, widened with a mask); `u32` is an Int with the same bits.
fun fnv1a32(data: ByteArray): Int {
    var h = 0x811c9dc5.toInt()
    for (b in data) {
        h = (h xor (b.toInt() and 0xff)) * 0x01000193
    }
    return h
}

fun fnv1a64(data: ByteArray): Long {
    var h = -0x340d631b7bdddcdbL // 0xcbf29ce484222325
    for (b in data) {
        h = (h xor (b.toLong() and 0xff)) * 0x100000001b3L
    }
    return h
}

// The same loop with the unsigned types of Kotlin (value classes over Int and Long).
@OptIn(ExperimentalUnsignedTypes::class)
fun fnv1a32Unsigned(data: UByteArray): UInt {
    var h = 0x811c9dc5u
    for (b in data) {
        h = (h xor b.toUInt()) * 0x01000193u
    }
    return h
}

@OptIn(ExperimentalUnsignedTypes::class)
fun main() {
    val h = H()
    val d = Data()
    val ubytes = d.bytes.asUByteArray()
    h.bench("fnv1a32", "NUM3") { fnv1a32(d.bytes).toLong() and 0xffffffffL }
    h.bench("fnv1a32", "NUM3-UInt") { fnv1a32Unsigned(ubytes).toLong() }
    h.bench("fnv1a64", "NUM3") { fnv1a64(d.bytes) }
    runSmall(h, d)
    runBig(h, d)
    runLists(h, d)
}
