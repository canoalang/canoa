// The Kotlin runtime of Canoa (TGT6). `canoa_emit_kotlin::project_files` writes it after the header line
// and the package line, with the parts between `// region <part>` and `// endregion` that the modules need.

import kotlin.coroutines.cancellation.CancellationException
import kotlin.system.exitProcess

// region platform
const val CN_ANDROID: Boolean = false
// endregion
// region core

@JvmName("cnJoinInt")
fun cnJoin(values: List<Long>, separator: String): String = values.joinToString(separator)

fun cnJoinChars(values: List<Int>, separator: String): String {
    val out = StringBuilder()
    for (i in values.indices) {
        if (i != 0) out.append(separator)
        out.appendCodePoint(values[i])
    }
    return out.toString()
}

@JvmName("cnJoinFixed")
fun cnJoin(values: List<Comparable<*>>, separator: String): String = values.joinToString(separator)

@JvmName("cnJoinNothing")
fun cnJoin(values: List<Nothing>, separator: String): String = ""

@JvmName("cnJoinBool")
fun cnJoin(values: List<Boolean>, separator: String): String = values.joinToString(separator)

fun <T> cnArrExtreme(values: List<T>, cmp: (T, T) -> Long, maximum: Boolean): T? {
    if (values.isEmpty()) return null
    var best = values[0]
    for (i in 1 until values.size) {
        val value = values[i]
        val order = cmp(value, best)
        if (if (maximum) order > 0L else order < 0L) best = value
    }
    return best
}

fun <T> cnArrSort(values: MutableList<T>, cmp: (T, T) -> Long) {
    values.sortWith(Comparator { a, b -> cmp(a, b).compareTo(0L) })
}

fun <T> cnArrToSorted(values: List<T>, cmp: (T, T) -> Long): MutableList<T> =
    values.sortedWith(Comparator { a, b -> cmp(a, b).toInt() }).toMutableList()

fun <T> cnArrIncludes(values: List<T>, value: T, eq: (T, T) -> Boolean): Boolean =
    values.any { eq(it, value) }

fun <T> cnArrIndexOf(values: List<T>, value: T, eq: (T, T) -> Boolean): Long? {
    val index = values.indexOfFirst { eq(it, value) }
    return if (index < 0) null else index.toLong()
}

fun <T> cnArrLastIndexOf(values: List<T>, value: T, eq: (T, T) -> Boolean): Long? {
    val index = values.indexOfLast { eq(it, value) }
    return if (index < 0) null else index.toLong()
}

fun <T> cnAt(values: List<T>, index: Long): T? {
    val position = if (index < 0L) index + values.size.toLong() else index
    return if (position >= 0L && position < values.size.toLong()) values[position.toInt()] else null
}

/**
 * An array index is checked as a Long before conversion to a native Int. HotSpot takes `checkIndex` out of a loop, and
 * a test written by hand stays in it.
 */
fun cnIndex(index: Long, count: Int): Int =
    try {
        java.util.Objects.checkIndex(index, count.toLong()).toInt()
    } catch (e: IndexOutOfBoundsException) {
        cnTrap("index out of range")
    }

fun cnIndex(index: Int, count: Int): Int {
    if (index < 0 || index >= count) cnTrap("index out of range")
    return index
}

fun <T> cnIdx(values: List<T>, index: Long): T = values[cnIndex(index, values.size)]

fun <T> cnIdx(values: List<T>, index: Int): T = values[cnIndex(index, values.size)]

/** An empty list with the room for one value for each element of `source`. */
fun <T> cnListFor(source: List<*>): MutableList<T> = ArrayList(source.size)

/** An empty list with the room for `count` values. */
fun <T> cnListFor(count: Int): MutableList<T> = ArrayList(count)

fun <T> cnArrSwap(values: MutableList<T>, i: Long, j: Long) {
    val first = cnIndex(i, values.size)
    val second = cnIndex(j, values.size)
    val old = values[first]
    values[first] = values[second]
    values[second] = old
}

/** Clamp in Long before converting a position to a native Int. */
private fun cnArrayPos(index: Long, count: Int): Int =
    (if (index < 0L) index + count.toLong() else index).coerceIn(0L, count.toLong()).toInt()

fun <T> cnArrSlice(values: MutableList<T>, start: Long, end: Long): MutableList<T> {
    val first = cnArrayPos(start, values.size)
    val last = maxOf(first, cnArrayPos(end, values.size))
    return values.subList(first, last).toMutableList()
}

fun <T> cnArrSplice(values: MutableList<T>, start: Long, count: Long, items: MutableList<T>): MutableList<T> {
    val first = cnArrayPos(start, values.size)
    val removedCount = count.coerceIn(0L, (values.size - first).toLong()).toInt()
    if (values.size.toLong() - removedCount + items.size > Int.MAX_VALUE.toLong()) {
        throw OutOfMemoryError("canoa: array size limit")
    }
    val removed = values.subList(first, first + removedCount).toMutableList()
    val inserted = if (items === values) items.toMutableList() else items
    values.subList(first, first + removedCount).clear()
    values.addAll(first, inserted)
    return removed
}

fun <T> cnArrConcat(values: MutableList<T>, others: MutableList<MutableList<T>>): MutableList<T> {
    var count = values.size.toLong()
    for (part in others) {
        count += part.size.toLong()
        if (count > Int.MAX_VALUE.toLong()) throw OutOfMemoryError("canoa: array size limit")
    }
    val result = ArrayList<T>(count.toInt())
    result.addAll(values)
    for (part in others) result.addAll(part)
    return result
}

fun <T> cnArrEntries(values: MutableList<T>): MutableList<CnTuple2<Long, T>> =
    values.mapIndexed { index, value -> CnTuple2(index.toLong(), value) }.toMutableList()

fun <T> cnArrToReversed(values: MutableList<T>): MutableList<T> =
    values.asReversed().toMutableList()

fun <T> cnArrFilled(count: Long, value: T, copy: (T) -> T): MutableList<T> {
    if (count < 0L) cnTrap("invalid argument")
    if (count > Int.MAX_VALUE.toLong()) throw OutOfMemoryError("canoa: array size limit")
    return MutableList(count.toInt()) { copy(value) }
}

/** The primitive-list growth path caps capacity before native Int arithmetic can wrap. */
fun cnGrow(count: Int): Int {
    if (count == Int.MAX_VALUE) throw OutOfMemoryError("canoa: array size limit")
    return if (count >= 1073741824) Int.MAX_VALUE else count * 2
}

/** The capacity for `m` more elements after `n`. */
fun cnRoom(n: Int, m: Int): Int {
    if (m > 2147483647 - n) throw OutOfMemoryError("canoa: array size limit")
    return maxOf(n + m, if (n >= 1073741824) 2147483647 else n * 2)
}

/** The exception of a trap (ERR3). `line` is the first line: `canoa: trap: <kind>`. */
class CnTrap(val line: String) : RuntimeException(line)

/** Raises the trap whose first line is `canoa: trap: <text>` (ERR2). */
fun cnTrap(text: String): Nothing = throw CnTrap("canoa: trap: $text")

fun <T> cnUnwrap(value: T?): T = value ?: cnTrap("null value")

/** `assert(condition, message)` outside a test: the trap `assertion failed`; the message is not written (MOD4). */
fun cnAssert(condition: Boolean, message: String = "") {
    if (!condition) cnTrap("assertion failed")
}

/** A point that no execution reaches. Reaching it is a bug of the compiler, so it is a foreign exception. */
fun cnUnreachable(): Nothing = throw IllegalStateException("canoa: unreachable code was reached")

/** A dropped value (TGT5). */
fun cnDiscard(value: Any?) {}

/** The thread of the isolate (FFI10): the start function sets it. */
val cnIsolate = java.util.concurrent.atomic.AtomicReference<Thread?>()

/** A use of module state: the first one sets the thread of the isolate, and in a debug build another thread traps. */
fun cnThread(debug: Boolean = true) {
    val thread = Thread.currentThread()
    if (cnIsolate.get() === thread || cnIsolate.compareAndSet(null, thread)) return
    if (debug) cnTrap("wrong thread")
}

/** The most bytes that the buffer of `print` holds (STR7). */
private const val CN_OUT_MAX = 65536

/** The buffer of `print`; it exists only under the start function (execution, section 3.7). */
private var cnOut: ByteArray? = null
private var cnOutLength = 0
private var cnTerminal = false

/** Queues a flush before the program waits (STR7, point 6); set while an async program runs. */
var cnFlushHook: (() -> Unit)? = null

/** A task ended with a trap that nothing waited for (execution, section 7.8). */
var cnUnobserved = false

fun cnUnderMain(): Boolean = cnOut != null

/** `print`: the text that `f` writes, one line feed, in UTF-8 (STR7). */
inline fun cnPrint(f: (StringBuilder) -> Unit) {
    val text = StringBuilder()
    f(text)
    cnPrintLine(text)
}

fun cnPrintLine(text: StringBuilder) {
    text.append('\n')
    val bytes = text.toString().toByteArray(Charsets.UTF_8)
    val out = cnOut
    if (out == null || cnTerminal || Thread.currentThread() !== cnIsolate.get()) return cnWriteOut(bytes, bytes.size)
    if (cnOutLength + bytes.size > CN_OUT_MAX) cnFlush()
    if (bytes.size > CN_OUT_MAX) return cnWriteOut(bytes, bytes.size)
    if (cnOutLength == 0) cnFlushHook?.invoke()
    System.arraycopy(bytes, 0, out, cnOutLength, bytes.size)
    cnOutLength += bytes.size
}

/** Writes the bytes that the buffer holds; only the thread of the isolate owns it (execution, section 3.7). */
fun cnFlush() {
    val out = cnOut ?: return
    if (cnOutLength == 0 || Thread.currentThread() !== cnIsolate.get()) return
    val length = cnOutLength
    cnOutLength = 0
    cnWriteOut(out, length)
}

/** The native write of standard output; an error is ignored (STR7). */
private fun cnWriteOut(bytes: ByteArray, length: Int) {
    System.out.write(bytes, 0, length)
    System.out.flush()
}

/** The native write of a trap line: the line and its line feed in one write (execution, section 3.7). */
fun cnWriteErr(line: String) {
    val bytes = (line + "\n").toByteArray(Charsets.UTF_8)
    System.err.write(bytes, 0, bytes.size)
    System.err.flush()
}

// spec gap: no target chapter gives the Kotlin test of a terminal. From JDK 22 `System.console()` exists also
// when the streams are not a terminal and `Console.isTerminal()` tells; JDK 21 has no `isTerminal` and no console then.
private fun cnStdoutIsTerminal(): Boolean {
    // `System.console()` loads more than 100 classes. On Linux the link of the stream tells first that a pipe or a
    // file is not a terminal; a system without `/proc` asks the console.
    try {
        val stream = java.nio.file.Files.readSymbolicLink(java.nio.file.Path.of("/proc/self/fd/1")).toString()
        if (!stream.startsWith("/dev/") || stream == "/dev/null") return false
    } catch (e: java.io.IOException) {
    }
    val console = System.console() ?: return false
    return try {
        java.io.Console::class.java.getMethod("isTerminal").invoke(console) == true
    } catch (e: ReflectiveOperationException) {
        true
    }
}

private var cnProgramArgs: Array<String> = emptyArray()

fun cnWellFormed(v: String): String {
    var i = 0
    while (i < v.length) {
        if (Character.isSurrogate(v[i])) {
            if (Character.isHighSurrogate(v[i]) && i + 1 < v.length && Character.isLowSurrogate(v[i + 1])) { i += 2; continue }
            val sb = StringBuilder(v.length)
            sb.append(v, 0, i)
            while (i < v.length) {
                val c = v[i]
                if (Character.isHighSurrogate(c) && i + 1 < v.length && Character.isLowSurrogate(v[i + 1])) { sb.append(c).append(v[i + 1]); i += 2 }
                else { sb.append(if (Character.isSurrogate(c)) '�' else c); i += 1 }
            }
            return sb.toString()
        }
        i += 1
    }
    return v
}

/** A fresh owned list of the normalized program arguments. */
fun cnArgs(): MutableList<String> {
    val args = ArrayList<String>(cnProgramArgs.size)
    for (arg in cnProgramArgs) args.add(arg)
    return args
}

/** Steps 1 to 4 of the start function. */
fun cnMark(args: Array<String>) {
    cnIsolate.set(Thread.currentThread())
    cnTerminal = cnStdoutIsTerminal()
    cnOut = ByteArray(CN_OUT_MAX)
    cnProgramArgs = Array(args.size) { cnWellFormed(args[it]) }
}

/** The exit status that `main` gives (step 8). */
fun cnStatus(result: Long): Int {
    if (result < 0L || result > 255L) cnTrap("conversion out of range")
    return result.toInt()
}

/**
 * The start function of MOD3 (execution, sections 3.6 and 5.5). It runs `main` inside the boundary of the main
 * task and gives the exit status; after a trap it flushes, writes the trap line and exits with 70.
 */
inline fun cnStart(args: Array<String>, main: () -> Long): Int {
    cnMark(args)
    val status = try {
        cnStatus(main())
    } catch (e: Throwable) {
        cnStop(e)
    }
    cnFlush()
    return status
}

/** A trap, a limit or a foreign exception that reaches the boundary of the main task (execution, section 5.6). */
fun cnStop(e: Throwable): Nothing {
    if (e is CancellationException) throw e
    val test = cnCurrentTest
    if (test != null) {
        cnPrint { out -> out.append("FAILED ").append(test.name).append(": ").append(cnTrapLine(e).removePrefix("canoa: ").replace("\n", "\\n")).append(" at ").append(test.file).append(':').append(test.line) }
    }
    cnFlush()
    cnWriteErr(cnTrapLine(e))
    exitProcess(70)
}

/** The first line of a trap, a limit or a foreign exception (execution, section 5.5). */
fun cnTrapLine(e: Throwable): String = when (e) {
    is CnTrap -> e.line
    is VirtualMachineError -> e.toString()
    else -> "canoa: trap: foreign exception"
}

private val cnTimeStart: Long = System.nanoTime()

/** `time.monotonic()`: milliseconds with a fraction since the start of the runtime. */
fun cnTimeMonotonic(): Double = (System.nanoTime() - cnTimeStart) / 1_000_000.0

/** `process.exit(code)`. */
fun cnExit(code: Long): Nothing {
    val status = cnStatus(code)
    cnFlush()
    exitProcess(status)
}

/** `env.get(name)` (CD-prelude-33). */
fun cnEnvGet(name: String): String? {
    if (name.isEmpty() || name.indexOf('=') >= 0 || name.indexOf('\u0000') >= 0) return null
    return cnWellFormed(System.getenv(name) ?: return null)
}

/** `html.escape(text)`; the input itself when nothing changes (CD-prelude-35). */
fun cnHtmlEscape(s: String): String =
    if (s.any { cnHtmlEntity(it) != null }) StringBuilder(s.length + 16).cnAppendEscaped(s).toString() else s

private fun cnHtmlEntity(c: Char): String? = when (c) {
    '&' -> "&amp;"
    '<' -> "&lt;"
    '>' -> "&gt;"
    '"' -> "&quot;"
    '\'' -> "&#39;"
    else -> null
}

/** `html.escape(s)` as a part of a text: the pieces between the entities go straight into the buffer. */
fun StringBuilder.cnAppendEscaped(s: String): StringBuilder {
    var from = 0
    for (at in s.indices) {
        val entity = cnHtmlEntity(s[at]) ?: continue
        append(s, from, at).append(entity)
        from = at + 1
    }
    return append(s, from, s.length)
}

/** The buffer of `cnText`: the thread of the isolate builds one text after the other in it. */
private var cnTextBuffer = StringBuilder()

/**
 * The empty builder of a template as a value; `size` is a hint. The caller appends the values of variables only and
 * takes the text at once, so nothing else asks for the buffer before that. The next call drops the buffer of a long text.
 */
fun cnText(size: Int): StringBuilder {
    if (Thread.currentThread() !== cnIsolate.get()) return StringBuilder(size)
    if (cnTextBuffer.capacity() > 1024) cnTextBuffer = StringBuilder(size)
    cnTextBuffer.setLength(0)
    return cnTextBuffer
}

/** A local variable that function values share (VAL7). */
class CnVar<T>(@JvmField var v: T)
// endregion
// region entry

/**
 * The native entry of a `public` function (CD-interop-37): a trap, a limit and a cancellation pass on unchanged;
 * every other exception becomes the trap `foreign exception` (ERR3, point 7).
 */
inline fun <T> cnEntry(body: () -> T): T =
    try {
        body()
    } catch (e: CnTrap) {
        throw e
    } catch (e: VirtualMachineError) {
        throw e
    } catch (e: CancellationException) {
        throw e
    } catch (e: Throwable) {
        throw CnTrap("canoa: trap: foreign exception")
    }

/** The entry conversion of an `int` (FFI9, rule 5). */
fun cnIntIn(x: Long): Long {
    if (x > 9007199254740991L || x < -9007199254740991L) cnTrap("conversion out of range")
    return x
}

/**
 * A native collection as Canoa code holds it: a read-only Kotlin class such as that of `emptyList()` is copied. A list
 * without random access is copied too, because a loop of Canoa reads each element by its index.
 */
fun <T> cnListIn(x: List<T>): MutableList<T> = if (x is MutableList<T> && x is RandomAccess) x else ArrayList(x)

fun <K, V> cnMapIn(x: Map<K, V>): MutableMap<K, V> = if (x is MutableMap<K, V>) x else LinkedHashMap(x)

fun <T> cnSetIn(x: Set<T>): MutableSet<T> = if (x is MutableSet<T>) x else LinkedHashSet(x)

/** Replaces unpaired UTF-16 surrogates at a native string boundary (G10). */
fun cnStringIn(value: String): String {
    val out = StringBuilder(value.length)
    var index = 0
    while (index < value.length) {
        val character = value[index++]
        if (character.code in 0xD800..0xDBFF) {
            if (index < value.length && value[index].code in 0xDC00..0xDFFF) {
                out.append(character)
                out.append(value[index++])
            } else out.append('\uFFFD')
        } else if (character.code in 0xDC00..0xDFFF) out.append('\uFFFD')
        else out.append(character)
    }
    return out.toString()
}

// endregion
// region int

/** The greatest `int`, 2^53 - 1 (NUM1). */
const val CN_MAX_INT = 9007199254740991L

/** Checked `+` of `int` (NUM1): two values in the range add to less than 2^54, so one range test is exact. */
fun cnIntAdd(a: Long, b: Long): Long {
    val r = a + b
    if (r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("integer overflow")
    return r
}

fun cnIntSub(a: Long, b: Long): Long {
    val r = a - b
    if (r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("integer overflow")
    return r
}

/** Checked `*` of `int`: the 64-bit overflow first, then the range (numbers-and-text, section 6.1). */
fun cnIntMul(a: Long, b: Long): Long {
    val r = a * b
    // An `int` times 1,024 fits a `Long`, so with a small constant factor the JIT drops the test of the high word.
    if ((b > 1024L || b < -1024L) && Math.multiplyHigh(a, b) != (r shr 63) || r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("integer overflow")
    return r
}

/** NUM5 excludes non-ASCII digits and the leading plus accepted by toLongOrNull. */
fun cnParseInt(text: String): Long? {
    val start = if (text.startsWith('-')) 1 else 0
    if (start == text.length) return null
    for (i in start until text.length) if (text[i] !in '0'..'9') return null
    return text.toLongOrNull()?.takeIf { it in -CN_MAX_INT..CN_MAX_INT }
}

fun cnIntSign(a: Long): Long = java.lang.Long.signum(a).toLong()

fun cnCharFrom(n: Long): Int {
    if (n < 0 || n > 0x10FFFF || n in 0xD800..0xDFFF) cnTrap("invalid char")
    return n.toInt()
}

fun cnIntDiv(a: Long, b: Long): Long {
    if (b == 0L) cnTrap("division by zero")
    return a / b
}

fun cnIntRem(a: Long, b: Long): Long {
    if (b == 0L) cnTrap("division by zero")
    return a % b
}

/** `a ** b` of `int`: it squares `base` only when a higher bit of `e` needs it (numbers-and-text, section 6.1). */
fun cnIntPow(a: Long, b: Long): Long {
    if (b < 0L) cnTrap("negative exponent")
    var r = 1L
    var base = a
    var e = b
    while (e > 0L) {
        if (e and 1L == 1L) r = cnIntMul(r, base)
        e = e shr 1
        if (e > 0L) base = cnIntMul(base, base)
    }
    return r
}

/**
 * `*` in index position with the proof `Index` (section 3.3.7). No operand is negative. A product above each length
 * becomes 2^31, which the bounds check still rejects, so this function never traps and a `+` above it needs no test.
 */
fun cnIdxMul(a: Long, b: Long): Long {
    val r = a * b
    return if (Math.multiplyHigh(a, b) != 0L || r ushr 31 != 0L) 1L shl 31 else r
}

/** Checked `+` in index position: `cnIntAdd` with the trap `index out of range`. */
fun cnIdxCheckedAdd(a: Long, b: Long): Long {
    val r = a + b
    if (r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("index out of range")
    return r
}

fun cnIdxCheckedMul(a: Long, b: Long): Long {
    val r = a * b
    if (Math.multiplyHigh(a, b) != (r shr 63) || r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("index out of range")
    return r
}

/** A `float` to `int`: the test is false for NaN; the conversion to `Long` rounds toward zero. */
fun cnIntFromFloat(x: Double): Long {
    if (!(x >= -9007199254740991.0 && x <= 9007199254740991.0)) cnTrap("conversion out of range")
    return x.toLong()
}

/** The rounding step of `Math.round`: half up, as ECMAScript (numbers-and-text, section 4.3). */
fun cnRoundHalfUp(x: Double): Double {
    val f = Math.floor(x)
    return if (x - f >= 0.5) f + 1.0 else f
}

// The fixed widths (numbers-and-text, sections 6.3 and 6.5): `.div`, `%` and the conversions with their tests.

fun cnDiv(a: Byte, b: Byte): Byte {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a / b).toByte()
}

fun cnRem(a: Byte, b: Byte): Byte {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a % b).toByte()
}

fun cnDiv(a: Short, b: Short): Short {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a / b).toShort()
}

fun cnRem(a: Short, b: Short): Short {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a % b).toShort()
}

fun cnDiv(a: Int, b: Int): Int {
    if (b == 0) cnTrap("division by zero")
    return a / b
}

fun cnRem(a: Int, b: Int): Int {
    if (b == 0) cnTrap("division by zero")
    return a % b
}

fun cnDiv(a: Long, b: Long): Long {
    if (b == 0L) cnTrap("division by zero")
    return a / b
}

fun cnRem(a: Long, b: Long): Long {
    if (b == 0L) cnTrap("division by zero")
    return a % b
}

fun cnDiv(a: UByte, b: UByte): UByte {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a / b).toUByte()
}

fun cnRem(a: UByte, b: UByte): UByte {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a % b).toUByte()
}

fun cnDiv(a: UShort, b: UShort): UShort {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a / b).toUShort()
}

fun cnRem(a: UShort, b: UShort): UShort {
    if (b.toInt() == 0) cnTrap("division by zero")
    return (a % b).toUShort()
}

fun cnDiv(a: UInt, b: UInt): UInt {
    if (b == 0u) cnTrap("division by zero")
    return a / b
}

fun cnRem(a: UInt, b: UInt): UInt {
    if (b == 0u) cnTrap("division by zero")
    return a % b
}

fun cnDiv(a: ULong, b: ULong): ULong {
    if (b == 0uL) cnTrap("division by zero")
    return a / b
}

fun cnRem(a: ULong, b: ULong): ULong {
    if (b == 0uL) cnTrap("division by zero")
    return a % b
}

fun cnToI8(x: Long): Byte {
    if (x < -128L || x > 127L) cnTrap("conversion out of range")
    return x.toByte()
}

fun cnToI8(x: ULong): Byte {
    if (x > 127uL) cnTrap("conversion out of range")
    return x.toByte()
}

fun cnToI16(x: Long): Short {
    if (x < -32768L || x > 32767L) cnTrap("conversion out of range")
    return x.toShort()
}

fun cnToI16(x: ULong): Short {
    if (x > 32767uL) cnTrap("conversion out of range")
    return x.toShort()
}

fun cnToI32(x: Long): Int {
    if (x < -2147483648L || x > 2147483647L) cnTrap("conversion out of range")
    return x.toInt()
}

fun cnToI32(x: ULong): Int {
    if (x > 2147483647uL) cnTrap("conversion out of range")
    return x.toInt()
}

fun cnToI64(x: ULong): Long {
    if (x > 9223372036854775807uL) cnTrap("conversion out of range")
    return x.toLong()
}

fun cnToU8(x: Long): UByte {
    if (x < 0L || x > 255L) cnTrap("conversion out of range")
    return x.toUByte()
}

fun cnToU8(x: ULong): UByte {
    if (x > 255uL) cnTrap("conversion out of range")
    return x.toUByte()
}

fun cnToU16(x: Long): UShort {
    if (x < 0L || x > 65535L) cnTrap("conversion out of range")
    return x.toUShort()
}

fun cnToU16(x: ULong): UShort {
    if (x > 65535uL) cnTrap("conversion out of range")
    return x.toUShort()
}

fun cnToU32(x: Long): UInt {
    if (x < 0L || x > 4294967295L) cnTrap("conversion out of range")
    return x.toUInt()
}

fun cnToU32(x: ULong): UInt {
    if (x > 4294967295uL) cnTrap("conversion out of range")
    return x.toUInt()
}

fun cnToU64(x: Long): ULong {
    if (x < 0L) cnTrap("conversion out of range")
    return x.toULong()
}

fun cnIntFromI64(x: Long): Long {
    if (x > CN_MAX_INT || x < -CN_MAX_INT) cnTrap("conversion out of range")
    return x
}

fun cnIntFromU64(x: ULong): Long {
    if (x > 9007199254740991uL) cnTrap("conversion out of range")
    return x.toLong()
}

/** A range of `int` values (SYN7). */
fun cnRange(a: Long, b: Long, closed: Boolean): LongProgression = if (closed) a..b else a until b

fun cnRangeStep(r: LongProgression, n: Long): LongProgression {
    if (n <= 0L) cnTrap("invalid argument")
    return LongProgression.fromClosedRange(r.first, r.last, cnIntMul(r.step, n))
}

// endregion
// region float

@JvmName("cnJoinF32")
fun cnJoin(values: List<Float>, separator: String): String = cnJoin(values.map { it.toDouble() }, separator)

@JvmName("cnJoinFloat")
fun cnJoin(values: List<Double>, separator: String): String {
    val out = StringBuilder()
    for (i in values.indices) {
        if (i != 0) out.append(separator)
        cnAppendFloat(out, values[i])
    }
    return out.toString()
}

/** The text of a `float` (NUM5): ECMAScript `Number::toString`. */
private val cnFloatForm = Regex("-?[0-9]+(\\.[0-9]+)?([eE][+-]?[0-9]+)?")

/** The whole text is a decimal number or one of the three names (NUM5). */
fun cnParseFloat(text: String): Double? = when {
    text == "NaN" -> Double.NaN
    text == "Infinity" -> Double.POSITIVE_INFINITY
    text == "-Infinity" -> Double.NEGATIVE_INFINITY
    cnFloatForm.matches(text) -> java.lang.Double.parseDouble(text)
    else -> null
}

/** `x.toFixed(d)` (NUM6; numbers-and-text, section 7.3). */
fun cnToFixed(x: Double, d: Long): String {
    if (d < 0 || d > 100) cnTrap("invalid argument")
    val a = Math.abs(x)
    if (!a.isFinite() || a >= 1e21) return cnFloatText(x)
    val text = java.math.BigDecimal(a).setScale(d.toInt(), java.math.RoundingMode.HALF_UP).toPlainString()
    return if (x < 0) "-$text" else text
}

fun cnFloatText(x: Double): String {
    val out = StringBuilder(24)
    cnAppendFloat(out, x)
    return out.toString()
}

/**
 * Appends the text of a `float` (numbers-and-text, section 7.2). The digits come from `Double.toString`, with two
 * repairs: one digit where the JDK writes two, and the shortest digits on a JDK older than 19.
 */
fun cnAppendFloat(sb: StringBuilder, x: Double) {
    if (x != x) {
        sb.append("NaN")
        return
    }
    if (x == 0.0) {
        sb.append('0')
        return
    }
    if (x < 0.0) sb.append('-')
    val a = Math.abs(x)
    if (a == Double.POSITIVE_INFINITY) {
        sb.append("Infinity")
        return
    }
    if (a < 9007199254740992.0 && a == Math.rint(a)) {
        sb.append(a.toLong())
        return
    }
    val j = if (cnExactDigits) cnShortestDigits(a) else a.toString()
    // The value is 0.d1..dk * 10^n.
    val d = CharArray(j.length)
    var k = 0
    var n = 0
    var point = false
    var p = 0
    while (p < j.length) {
        val c = j[p]
        if (c == 'E') {
            n += j.substring(p + 1).toInt()
            break
        }
        if (c == '.') {
            point = true
        } else if (k == 0 && c == '0') {
            if (point) n--
        } else {
            d[k++] = c
            if (!point) n++
        }
        p++
    }
    while (k > 1 && d[k - 1] == '0') k--
    if (k == 2 && n < -300) {
        // `Double.toString` writes two digits at least: take one digit when it reads back, the closer one.
        val exact = java.math.BigDecimal(a)
        var best: java.math.BigDecimal? = null
        var bestDigit = 0
        for (digit in (d[0] - '0')..(d[0] - '0' + 1)) {
            val c = java.math.BigDecimal(java.math.BigInteger.valueOf(digit.toLong()), 1 - n)
            if (c.toDouble() != a) continue
            val distance = c.subtract(exact).abs()
            if (best == null || distance < best) {
                best = distance
                bestDigit = digit
            }
        }
        if (best != null) {
            k = 1
            if (bestDigit == 10) {
                d[0] = '1'
                n++
            } else {
                d[0] = '0' + bestDigit
            }
        }
    }
    if (k <= n && n <= 21) {
        sb.append(d, 0, k)
        for (z in 0 until n - k) sb.append('0')
    } else if (0 < n && n <= 21) {
        sb.append(d, 0, n).append('.').append(d, n, k - n)
    } else if (-6 < n && n <= 0) {
        sb.append("0.")
        for (z in 0 until -n) sb.append('0')
        sb.append(d, 0, k)
    } else {
        sb.append(d[0])
        if (k > 1) sb.append('.').append(d, 1, k - 1)
        sb.append('e').append(if (n - 1 < 0) '-' else '+').append(Math.abs(n - 1))
    }
}

/**
 * True for the platform `android`, whose `Double.toString` does not give the shortest digits (lab L9 on API 34), and on
 * a JDK older than 19. `Math.scalb` keeps kotlinc from folding the test to a constant of the JDK that compiles.
 */
@JvmField val cnExactDigits: Boolean = CN_ANDROID || java.lang.Double.toString(Math.scalb(1.0, -44)).length > 21

/** The shortest digits of `a` by exact arithmetic, in the form `0.<digits>E<n>`. */
fun cnShortestDigits(a: Double): String {
    val exact = java.math.BigDecimal(a)
    for (p in 1..17) {
        val down = exact.round(java.math.MathContext(p, java.math.RoundingMode.DOWN))
        val up = exact.round(java.math.MathContext(p, java.math.RoundingMode.UP))
        val okDown = down.toDouble() == a
        val okUp = up.toDouble() == a
        if (!okDown && !okUp) continue
        val side = if (okDown && okUp) exact.subtract(down).compareTo(up.subtract(exact)) else if (okDown) -1 else 1
        val pick = if (side < 0 || (side == 0 && !down.unscaledValue().testBit(0))) down else up
        val digits = pick.unscaledValue().toString()
        return "0." + digits + "E" + (digits.length - pick.scale())
    }
    return a.toString()
}

// endregion
// region str

/** The order of strings by scalars (STR5) on UTF-16: -1, 0 or 1 (numbers-and-text, section 8.5). */
fun cnStrCompare(a: String, b: String): Long {
    val n = minOf(a.length, b.length)
    var i = 0
    while (i < n && a[i] == b[i]) i++
    if (i == n) return if (a.length < b.length) -1L else if (a.length > b.length) 1L else 0L
    var x = a[i].code
    var y = b[i].code
    if (x >= 0xD800 && y >= 0xD800) {
        x = if (x < 0xE000) x + 0x2000 else x - 0x800
        y = if (y < 0xE000) y + 0x2000 else y - 0x800
    }
    return if (x < y) -1L else 1L
}


/** Counts Unicode scalar values, not UTF-16 units (STR2). */
fun cnStrCount(s: String): Long = s.codePointCount(0, s.length).toLong()

/** The count of the text of a builder, with no copy of the text. */
fun cnStrCount(s: StringBuilder): Long = s.codePointCount(0, s.length).toLong()

// The methods of `string` by scalars (numbers-and-text, sections 9 and 10).

/** The unit position of the scalar position `p >= 0`, at most the length. */
private fun cnStrUnit(s: String, p: Long): Int {
    val n = s.codePointCount(0, s.length)
    return if (p >= n) s.length else if (n == s.length) p.toInt() else s.offsetByCodePoints(0, p.toInt())
}

fun cnBytesFrom(xs: List<UByte>): ByteArray = ByteArray(xs.size) { xs[it].toByte() }

fun cnBytesToArray(b: ByteArray): MutableList<UByte> {
    val out = ArrayList<UByte>(b.size)
    for (x in b) out.add(x.toUByte())
    return out
}

fun cnBytesSlice(b: ByteArray, start: Long, end: Long): ByteArray {
    val first = cnArrayPos(start, b.size)
    return b.copyOfRange(first, maxOf(first, cnArrayPos(end, b.size)))
}

/** The text whose UTF-8 encoding is `b`, with its byte order mark, or `null` (section 12). */
fun cnUtf8Decode(b: ByteArray): String? {
    val decoder = Charsets.UTF_8.newDecoder()
        .onMalformedInput(java.nio.charset.CodingErrorAction.REPORT)
        .onUnmappableCharacter(java.nio.charset.CodingErrorAction.REPORT)
    return try {
        decoder.decode(java.nio.ByteBuffer.wrap(b)).toString()
    } catch (_: java.nio.charset.CharacterCodingException) {
        null
    }
}

fun cnStrChars(s: String): MutableList<Int> {
    val out = ArrayList<Int>(s.length)
    var i = 0
    while (i < s.length) {
        val c = s.codePointAt(i)
        out.add(c)
        i += Character.charCount(c)
    }
    return out
}

fun cnStrAt(s: String, i: Long): Int? {
    val p = if (i < 0) cnStrCount(s) + i else i
    if (p < 0) return null
    val unit = cnStrUnit(s, p)
    return if (unit == s.length) null else s.codePointAt(unit)
}

fun cnStrSlice(s: String, a: Long, b: Long): String {
    val n = if (a < 0 || b < 0) cnStrCount(s) else 0L
    val from = if (a < 0) maxOf(n + a, 0L) else a
    val to = if (b < 0) maxOf(n + b, 0L) else b
    return if (from >= to) "" else s.substring(cnStrUnit(s, from), cnStrUnit(s, to))
}

fun cnStrIndexOf(s: String, t: String): Long? {
    val p = s.indexOf(t)
    return if (p < 0) null else s.codePointCount(0, p).toLong()
}

fun cnStrLastIndexOf(s: String, t: String): Long? {
    val p = s.lastIndexOf(t, s.length) // The default start misses an empty `t` at the end.
    return if (p < 0) null else s.codePointCount(0, p).toLong()
}

fun cnStrBefore(s: String, t: String): String? {
    val p = s.indexOf(t)
    return if (p < 0) null else s.substring(0, p)
}

fun cnStrAfter(s: String, t: String): String? {
    val p = s.indexOf(t)
    return if (p < 0) null else s.substring(p + t.length)
}

fun cnStrBeforeLast(s: String, t: String): String? {
    val p = s.lastIndexOf(t, s.length) // The default start misses an empty `t` at the end.
    return if (p < 0) null else s.substring(0, p)
}

fun cnStrAfterLast(s: String, t: String): String? {
    val p = s.lastIndexOf(t, s.length) // The default start misses an empty `t` at the end.
    return if (p < 0) null else s.substring(p + t.length)
}

fun cnStrStripPrefix(s: String, t: String): String? = if (s.startsWith(t)) s.substring(t.length) else null

fun cnStrStripSuffix(s: String, t: String): String? =
    if (s.endsWith(t)) s.substring(0, s.length - t.length) else null

fun cnStrSplitOnce(s: String, t: String): CnTuple2<String, String>? {
    val p = s.indexOf(t)
    return if (p < 0) null else CnTuple2(s.substring(0, p), s.substring(p + t.length))
}

fun cnStrSplit(s: String, t: String): MutableList<String> {
    if (t.isEmpty()) cnTrap("invalid argument")
    val out = ArrayList<String>()
    var start = 0
    while (true) {
        val p = s.indexOf(t, start)
        if (p < 0) break
        out.add(s.substring(start, p))
        start = p + t.length
    }
    out.add(s.substring(start))
    return out
}

fun cnStrLines(s: String): MutableList<String> {
    val out = ArrayList<String>()
    var start = 0
    while (true) {
        val p = s.indexOf('\n', start)
        if (p < 0) break
        out.add(s.substring(start, if (p > start && s[p - 1] == '\r') p - 1 else p))
        start = p + 1
    }
    if (start < s.length) out.add(s.substring(start))
    return out
}

/** The white space of ECMAScript (STR3), which is not that of `Char.isWhitespace`. */
private fun cnIsSpace(c: Char): Boolean = when (c.code) {
    in 0x9..0xD, 0x20, 0xA0, 0x1680, in 0x2000..0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF -> true
    else -> false
}

fun cnStrTrim(s: String): String = s.trim(::cnIsSpace)

fun cnStrTrimStart(s: String): String = s.trimStart(::cnIsSpace)

fun cnStrTrimEnd(s: String): String = s.trimEnd(::cnIsSpace)

/** `r` is read with the four patterns of `$` (section 10.7). */
fun cnStrReplaceAll(s: String, t: String, r: String): String {
    val out = StringBuilder()
    fun insert(at: Int) {
        var i = 0
        while (i < r.length) {
            val next = if (r[i] == '$' && i + 1 < r.length) r[i + 1] else ' '
            when (next) {
                '$' -> out.append('$')
                '&' -> out.append(t)
                '`' -> out.append(s, 0, at)
                '\'' -> out.append(s, at + t.length, s.length)
                else -> { out.append(r[i]); i-- }
            }
            i += 2
        }
    }
    var start = 0
    if (t.isEmpty()) {
        while (start < s.length) {
            insert(start)
            val c = s.codePointAt(start)
            out.appendCodePoint(c)
            start += Character.charCount(c)
        }
        insert(start)
        return out.toString()
    }
    while (true) {
        val p = s.indexOf(t, start)
        if (p < 0) break
        out.append(s, start, p)
        insert(p)
        start = p + t.length
    }
    return out.append(s, start, s.length).toString()
}

/** `s`, which is not empty, `n` times. A text that the JVM cannot hold is a limit (G10, point 8), never a short text. */
private fun cnTimes(s: String, n: Long): String {
    if (n > Int.MAX_VALUE / s.length) throw OutOfMemoryError("canoa: string size limit")
    return s.repeat(n.toInt())
}

/** The scalars that fill `s` up to `n`. */
private fun cnStrFill(s: String, n: Long, f: String): String {
    val m = n - cnStrCount(s)
    if (m <= 0 || f.isEmpty()) return ""
    val size = cnStrCount(f)
    return cnTimes(f, m / size) + f.substring(0, cnStrUnit(f, m % size))
}

fun cnStrPadStart(s: String, n: Long, f: String): String = cnStrFill(s, n, f) + s

fun cnStrPadEnd(s: String, n: Long, f: String): String = s + cnStrFill(s, n, f)

fun cnStrRepeat(s: String, n: Long): String {
    if (n < 0) cnTrap("invalid argument")
    return if (s.isEmpty()) "" else cnTimes(s, n)
}

// endregion
// region cell

private var cnStarting = ""

/**
 * A lazy cell of module state with its four states (VAL8; execution, section 4.2). `label` is the binding; the
 * cell of a binding with a pattern has none: the name that started last reads it.
 */
class CnCell<T>(private val label: String, private val debug: Boolean = true, private val init: () -> T) {
    /** 0: not initialized, 1: running, 2: done, 3: failed. */
    private var state = 0
    private var stored: Any? = null
    private val name get() = label.ifEmpty { cnStarting }

    /** One use: runs the initializer at the first use, or traps in the states "running" and "failed". */
    fun use(): CnCell<T> {
        cnThread(debug)
        when (state) {
            2 -> return this
            1 -> cnTrap("$name is used while it is being initialized")
            3 -> cnTrap("initializer of $name failed")
        }
        state = 1
        cnStarting = name
        try {
            stored = init()
            state = 2
        } finally {
            if (state == 1) state = 3
        }
        return this
    }

    /** The strings of the value that grow; mostly none. */
    private var texts: Array<CnText> = NO_TEXTS

    /** The value of the cell after `use`. */
    var value: T
        get() {
            for (text in texts) text.settle()
            return raw
        }
        set(v) {
            for (text in texts) text.drop()
            stored = v
        }

    /** The value, for a use of a part that no buffer holds. */
    @Suppress("UNCHECKED_CAST")
    val raw: T
        get() = stored as T

    /** The value, for a use of the string field `part`. */
    fun at(part: String): T {
        for (text in texts) if (text.part == part) text.settle()
        return raw
    }

    /** Writes the string field `part`. The text of its buffer is not used. */
    fun store(part: String, v: String, set: (T, String) -> Unit) {
        for (text in texts) if (text.part == part) text.drop()
        set(raw, v)
    }

    /** The buffer that an append to the value, a string, writes into. */
    fun text(): StringBuilder = find("") ?: grow("", { stored as String }, { stored = it })

    /** The buffer that an append to the string field `part` writes into. */
    fun text(part: String, get: (T) -> String, set: (T, String) -> Unit): StringBuilder =
        find(part) ?: grow(part, { get(raw) }, { set(raw, it) })

    private fun find(part: String): StringBuilder? {
        for (text in texts) if (text.part == part) return text.open()
        return null
    }

    private fun grow(part: String, get: () -> String, set: (String) -> Unit): StringBuilder {
        val text = CnText(part, get, set)
        texts += text
        return text.open()
    }

    private companion object {
        val NO_TEXTS = arrayOf<CnText>()
    }
}

/**
 * A string of a cell that grows (STR4): an append writes into `out`, and the next read of the string stores the
 * whole text with `set`. So `n` appends with no read between them copy each part one time.
 */
private class CnText(val part: String, private val get: () -> String, private val set: (String) -> Unit) {
    private var out = StringBuilder()

    /** The text of `out` as the cell got it. Another string in the cell means that `out` is old. */
    private var seen: String? = null
    private var waits = false

    fun open(): StringBuilder {
        if (!waits) {
            val now = get()
            if (now !== seen) out = StringBuilder(now)
            seen = null
            waits = true
        }
        return out
    }

    fun settle() {
        if (!waits) return
        waits = false
        val now = out.toString()
        seen = now
        set(now)
    }

    /** The cell gets another value, so the text of `out` is not used. */
    fun drop() {
        waits = false
        // The same text may come back to the cell, and the new `out` does not hold it.
        seen = null
        out = StringBuilder()
    }
}

// endregion

class CnTuple2<A, B>(@JvmField val v0: A, @JvmField val v1: B)
class CnTuple3<A, B, C>(@JvmField val v0: A, @JvmField val v1: B, @JvmField val v2: C)
class CnTuple4<A, B, C, D>(@JvmField val v0: A, @JvmField val v1: B, @JvmField val v2: C, @JvmField val v3: D)
class CnTuple5<A, B, C, D, E>(@JvmField val v0: A, @JvmField val v1: B, @JvmField val v2: C, @JvmField val v3: D, @JvmField val v4: E)
class CnTuple6<A, B, C, D, E, F>(@JvmField val v0: A, @JvmField val v1: B, @JvmField val v2: C, @JvmField val v3: D, @JvmField val v4: E, @JvmField val v5: F)

data class CnTest(val name: String, val file: String, val line: Int, val run: () -> Unit)
var cnCurrentTest: CnTest? = null
private var cnTestFailure: String? = null
fun cnFailTest(message: String, line: Long) {
    val test = cnCurrentTest ?: return
    if (cnTestFailure == null) cnTestFailure = message.replace("\n", "\\n") + " at " + test.file + ":" + line
}
fun cnFailTestEqual(actual: String, expected: String, line: Long) {
    cnFailTest("expected $expected, got $actual", line)
}
/** The first test to run; -1 when the arguments name no test. */
fun cnTestStart(args: Array<String>, names: List<String>): Int {
    val start = if (args.isEmpty()) 0 else names.indexOf(args[0])
    if (args.size <= 1 && start >= 0) return start
    cnWriteErr("canoa: unknown test " + args[0])
    return -1
}
fun cnTestBegin(test: CnTest) {
    cnCurrentTest = test
    cnTestFailure = null
}
fun cnTestEnd(test: CnTest) {
    val failure = cnTestFailure
    cnPrint { out -> out.append(if (failure == null) "ok " + test.name else "FAILED " + test.name + ": " + failure) }
    cnCurrentTest = null
}
fun cnTestRun(args: Array<String>, tests: Array<CnTest>): Int {
    val start = cnTestStart(args, tests.map { it.name })
    if (start < 0) return 2
    return cnStart(emptyArray()) {
        for (i in start until tests.size) {
            cnTestBegin(tests[i])
            try { tests[i].run() } catch (error: Throwable) { cnStop(error) }
            cnTestEnd(tests[i])
        }
        0L
    }
}
private val cnProbes = StringBuilder()
private var cnProbing = false
@Volatile private var cnProbed = 0L

/** Whether the probe still writes: its lines stop after 1 MiB of text. */
fun cnProbeOn(): Boolean = cnProbed < 1L shl 20

/** The alias probe (TEST7, point 3): one line on standard error (ir, CD-ir-37). The lines wait in a buffer of
 *  64 KiB, which the end of the process writes out. */
fun cnProbe(func: String, line: Long, name: String, text: String) {
    synchronized(cnProbes) {
        if (!cnProbing) {
            cnProbing = true
            Runtime.getRuntime().addShutdownHook(Thread { cnProbeFlush() })
        }
        val start = cnProbes.length
        cnProbes.append("canoa: probe: ").append(func).append(':').append(line).append(' ')
            .append(name).append(" = ").append(text).append('\n')
        cnProbed += cnProbes.length - start
        if (cnProbes.length > 65536) cnProbeFlush()
    }
}

private fun cnProbeFlush() = synchronized(cnProbes) {
    val bytes = cnProbes.toString().toByteArray(Charsets.UTF_8)
    cnProbes.setLength(0)
    System.err.write(bytes, 0, bytes.size)
    System.err.flush()
}

fun cnTestQuote(text: String): String = buildString {
    append('"')
    for (c in text) when (c) {
        '"' -> append("\\\"")
        '\\' -> append("\\\\")
        '\n' -> append("\\n")
        '\r' -> append("\\r")
        '\t' -> append("\\t")
        else -> if (c.code < 32) append("\\u{").append(c.code.toString(16)).append('}') else append(c)
    }
    append('"')
}

fun cnTestCheck(condition: Boolean): Boolean {
    if (cnCurrentTest == null) cnTrap("test assertion outside a test")
    return condition
}

sealed interface Result<T, E> {
    class Ok<T, E>(@JvmField var value: T) : Result<T, E>
    class Err<T, E>(@JvmField var error: E) : Result<T, E>
}

fun <T, E> cnResultOk(result: Result<T, E>): T? = if (result is Result.Ok) result.value else null
fun <T, E> cnResultErr(result: Result<T, E>): E? = if (result is Result.Err) result.error else null

// Opaque immutable failure values (ERR5).
class CnError(@JvmField val name: String, @JvmField val message: String)
/** The `Error` of a native failure; a trap and a cancellation go on. */
fun cnError(e: Exception): CnError {
    if (e is CnTrap || e is kotlin.coroutines.cancellation.CancellationException) throw e
    return CnError(e::class.simpleName ?: "Error", e.message ?: "")
}
fun cnErrorEq(left: CnError, right: CnError): Boolean = left.name == right.name && left.message == right.message
fun cnShowError(value: CnError): String = if (value.name.isEmpty()) value.message else if (value.message.isEmpty()) value.name else value.name + ": " + value.message

fun <K, V> cnMapFrom(entries: List<CnTuple2<K, V>>): MutableMap<K, V> {
    val map = LinkedHashMap<K, V>()
    for (entry in entries) map[entry.v0] = entry.v1
    return map
}
fun <K, V> cnMapEntries(map: MutableMap<K, V>): MutableList<CnTuple2<K, V>> {
    val out = ArrayList<CnTuple2<K, V>>(map.size)
    for ((k, v) in map) out.add(CnTuple2(k, v))
    return out
}
fun <K, V> cnMapDelete(map: MutableMap<K, V>, key: K): Boolean =
    if (map.containsKey(key)) { map.remove(key); true } else false
fun <T> cnSetFrom(values: List<T>): MutableSet<T> = LinkedHashSet(values)

// region json

/** `json.JsonError`. */
class CnJsonError(@JvmField var message: String, @JvmField var path: String)

/** `json.Value`. */
sealed interface CnJsonValue {
    object Null : CnJsonValue
    class Bool(@JvmField var value: Boolean) : CnJsonValue
    class Number(@JvmField var value: Double) : CnJsonValue
    class cn_String(@JvmField var value: String) : CnJsonValue
    class cn_Array(@JvmField var items: MutableList<CnJsonValue>) : CnJsonValue
    class Object(@JvmField var fields: MutableMap<String, CnJsonValue>) : CnJsonValue
}

/** A string as JSON text (prelude 17.3). */
fun cnJsonQuote(text: String): String = StringBuilder(text.length + 2).cnAppendJsonQuoted(text).toString()

/** `cnJsonQuote(text)` as a part of a text: the pieces between the escapes go straight into the buffer. */
fun StringBuilder.cnAppendJsonQuoted(text: String): StringBuilder {
    append('"')
    var from = 0
    for (at in text.indices) {
        val c = text[at]
        if (c >= ' ' && c != '"' && c != '\\') continue
        append(text, from, at)
        from = at + 1
        when (c) {
            '"' -> append("\\\"")
            '\\' -> append("\\\\")
            '\b' -> append("\\b")
            '\t' -> append("\\t")
            '\n' -> append("\\n")
            '\u000c' -> append("\\f")
            '\r' -> append("\\r")
            else -> append("\\u00").append(c.code.toString(16).padStart(2, '0'))
        }
    }
    return append(text, from, text.length).append('"')
}

private const val cnJsonDigits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"

/** `Bytes` as JSON text: Base64 with padding. */
fun cnJsonBase64(bytes: ByteArray): String {
    val out = StringBuilder((bytes.size + 2) / 3 * 4 + 2).append('"')
    for (from in bytes.indices step 3) {
        fun byte(at: Int): Int = if (from + at < bytes.size) bytes[from + at].toInt() and 255 else 0
        val bits = (byte(0) shl 16) or (byte(1) shl 8) or byte(2)
        for (at in 0..3) {
            out.append(if (at > bytes.size - from) '=' else cnJsonDigits[(bits shr (18 - 6 * at)) and 63])
        }
    }
    return out.append('"').toString()
}

private fun cnJsonBase64Bytes(text: String): ByteArray? {
    if (text.length % 4 != 0) return null
    val body = text.removeSuffix("=").removeSuffix("=")
    val out = ByteArray(body.length * 6 / 8)
    var bits = 0
    var count = 0
    var size = 0
    for (c in body) {
        val digit = cnJsonDigits.indexOf(c)
        if (digit < 0) return null
        bits = (bits shl 6) or digit
        count += 6
        if (count >= 8) {
            count -= 8
            out[size++] = (bits shr count).toByte()
            bits = bits and ((1 shl count) - 1)
        }
    }
    return if (bits == 0) out else null
}

private class CnJsonSyntax : Exception() {
    override fun fillInStackTrace(): Throwable = this
}

private const val CN_JSON_MARK = Int.MIN_VALUE

private class CnJsonParser(private val text: String, private var at: Int = 0) {
    private fun fail(): Nothing = throw CnJsonSyntax()
    private fun peek(): Char = if (at < text.length) text[at] else '\u0000'
    private fun space() {
        while (at < text.length && (text[at] == ' ' || text[at] == '\t' || text[at] == '\n' || text[at] == '\r')) at += 1
    }
    private fun eat(c: Char): Boolean {
        if (at >= text.length || text[at] != c) return false
        at += 1
        return true
    }
    private fun digits() {
        val from = at
        while (peek() in '0'..'9') at += 1
        if (at == from) fail()
    }
    private fun number() {
        eat('-')
        if (!eat('0')) digits()
        if (eat('.')) digits()
        if (eat('e') || eat('E')) {
            if (!eat('+')) eat('-')
            digits()
        }
    }
    private fun word(word: String) {
        if (!text.startsWith(word, at)) fail()
        at += word.length
    }
    private fun plain() {
        while (at < text.length && text[at] >= ' ' && text[at] != '"' && text[at] != '\\') at += 1
    }
    private fun unit(): Int {
        if (at + 4 > text.length) fail()
        var unit = 0
        repeat(4) {
            val c = text[at++]
            unit = unit * 16 + when (c) {
                in '0'..'9' -> c - '0'
                in 'a'..'f' -> c - 'a' + 10
                in 'A'..'F' -> c - 'A' + 10
                else -> fail()
            }
        }
        return unit
    }
    /** Passes a string after its first quote, and tells whether it holds an escape. */
    private fun skip(): Boolean {
        var escaped = false
        while (true) {
            plain()
            if (eat('"')) return escaped
            if (!eat('\\') || at >= text.length) fail()
            escaped = true
            when (text[at++]) {
                '"', '\\', '/', 'b', 'f', 'n', 'r', 't' -> {}
                'u' -> unit()
                else -> fail()
            }
        }
    }
    /** Passes the space and the colon after a key, and gives the place of the value. */
    fun colon(): Int {
        space()
        if (!eat(':')) fail()
        space()
        return at
    }
    /** Passes the key of a member, and gives the place of the value. */
    fun member(): Int {
        at += 1
        skip()
        return colon()
    }
    /** The text of a valid string after its first quote. */
    fun string(): String {
        val out = StringBuilder()
        while (true) {
            val from = at
            plain()
            out.append(text, from, at)
            if (eat('"')) return out.toString()
            at += 1
            when (val escape = text[at++]) {
                'b' -> out.append('\b')
                'f' -> out.append('\u000c')
                'n' -> out.append('\n')
                'r' -> out.append('\r')
                't' -> out.append('\t')
                'u' -> out.append(unit().toChar())
                else -> out.append(escape)
            }
        }
    }

    /**
     * The values in the order of the text. `from` holds the first place of a value, or of the key before it, with
     * the mark for an array or an object. `next` holds the value after the parts of an array or an object; for
     * another value, the place after its last one, with the mark for a string with an escape.
     */
    @JvmField var from: IntArray = IntArray(16)
    @JvmField var next: IntArray = IntArray(16)
    @JvmField var size: Int = 0
    /** Whether a key holds an escape. */
    @JvmField var escaped: Boolean = false

    private fun add(first: Int, end: Int) {
        if (size == from.size) {
            from = from.copyOf(cnGrow(size))
            next = next.copyOf(cnGrow(size))
        }
        from[size] = first
        next[size++] = end
    }
    /** Reads the whole text without recursion, so no depth is a problem. */
    fun nodes() {
        // The arrays and the objects that hold the next value; an object has the mark.
        var open = IntArray(16)
        var depth = 0
        space()
        while (true) {
            val first = at
            if (depth > 0 && open[depth - 1] < 0) {
                if (!eat('"')) fail()
                if (skip()) escaped = true
                colon()
            }
            val c = peek()
            if (c == '{' || c == '[') {
                at += 1
                space()
                add(first or CN_JSON_MARK, size + 1)
                if (!eat(if (c == '{') '}' else ']')) {
                    if (depth == open.size) open = open.copyOf(cnGrow(depth))
                    open[depth++] = if (c == '{') (size - 1) or CN_JSON_MARK else size - 1
                    continue
                }
            } else {
                var mark = 0
                when (c) {
                    '"' -> { at += 1; if (skip()) mark = CN_JSON_MARK }
                    'n' -> word("null")
                    't' -> word("true")
                    'f' -> word("false")
                    else -> number()
                }
                add(first, at or mark)
            }
            // Closes each array and object that ends here.
            while (true) {
                space()
                if (depth == 0) {
                    if (at != text.length) fail()
                    return
                }
                if (eat(',')) {
                    space()
                    break
                }
                val last = open[depth - 1]
                if (!eat(if (last < 0) '}' else ']')) fail()
                next[last and CN_JSON_MARK.inv()] = size
                depth -= 1
            }
        }
    }
}

/** A value that the program reads now. */
private class CnJsonPlace {
    @JvmField var node: Int = 0
    /** The first place of the value in the text. */
    @JvmField var from: Int = 0
    /** The place in the array or in the map that holds the value. */
    @JvmField var index: Int = 0
    /** The place and the node of the next part to read. */
    @JvmField var next: Int = 0
    @JvmField var part: Int = 1
    /** The members in the order of a map, once the value is read as one. */
    @JvmField var entries: IntArray? = null
}

/**
 * The parsed text of `json.decode`; it keeps the first error. The number of a value is its depth, so its parent has
 * the number before it.
 */
class CnJsonReader(private val text: String) {
    private val from: IntArray
    private val next: IntArray
    private val valid: Boolean
    private val escaped: Boolean
    private val places: ArrayList<CnJsonPlace> = arrayListOf(CnJsonPlace())
    private var failure: CnJsonError? = null

    init {
        val parser = CnJsonParser(text)
        valid = try {
            parser.nodes()
            true
        } catch (_: CnJsonSyntax) {
            false
        }
        from = parser.from
        next = parser.next
        escaped = parser.escaped
        if (valid) places[0].from = start(0)
    }

    private fun start(node: Int): Int = from[node] and CN_JSON_MARK.inv()
    /** The node after this one and its parts. */
    private fun after(node: Int): Int = if (from[node] < 0) next[node] else node + 1
    private fun key(node: Int): String = CnJsonParser(text, start(node) + 1).string()
    /** Makes a part of `parent` the value with the next number. */
    private fun enter(parent: Int, node: Int, from: Int, index: Int): Long {
        if (parent + 1 == places.size) places.add(CnJsonPlace())
        val place = places[parent + 1]
        place.node = node
        place.from = from
        place.index = index
        place.next = 0
        place.part = node + 1
        place.entries = null
        return parent + 1L
    }
    private fun kindOf(at: Int): Int {
        if (!valid) return -1
        return when (text[places[at].from]) {
            'n' -> 0
            't', 'f' -> 1
            '"' -> 3
            '[' -> 4
            '{' -> 5
            else -> 2
        }
    }
    /** The text of a value that is not a string, an array or an object. */
    private fun leaf(at: Int): String = text.substring(places[at].from, next[places[at].node])
    private fun path(at: Int): String {
        val path = StringBuilder("$")
        for (step in 0 until at) {
            val parent = places[step]
            val place = places[step + 1]
            if (text[parent.from] == '[') path.append('[').append(place.index).append(']')
            else if (parent.entries != null) path.append('[').append(cnJsonQuote(key(place.node))).append(']')
            else path.append('.').append(key(place.node))
        }
        return path.toString()
    }
    private fun fail(at: Long, message: String): Nothing? {
        if (failure == null) failure = CnJsonError(message, path(at.toInt()))
        return null
    }
    private fun expected(at: Long, expected: String): Nothing? = when (kindOf(at.toInt())) {
        0 -> "null"
        1 -> "a boolean"
        2 -> "a number"
        3 -> "a string"
        4 -> "an array"
        5 -> "an object"
        else -> null
    }.let { found -> fail(at, if (found == null) "invalid JSON" else "expected $expected, found $found") }
    private fun broken(text: String): Boolean {
        var at = 0
        while (at < text.length) {
            val c = text[at]
            if (c.isSurrogate()) {
                if (!c.isHighSurrogate() || at + 1 == text.length || !text[at + 1].isLowSurrogate()) return true
                at += 1
            }
            at += 1
        }
        return false
    }

    fun string(at: Long): String? {
        if (kindOf(at.toInt()) != 3) return expected(at, "a string")
        val place = places[at.toInt()]
        val end = next[place.node]
        if (end >= 0) return text.substring(place.from + 1, end - 1)
        val held = CnJsonParser(text, place.from + 1).string()
        return if (broken(held)) fail(at, "half of a surrogate pair") else held
    }
    fun float(at: Long, expected: String = "a number"): Double? =
        if (kindOf(at.toInt()) == 2) leaf(at.toInt()).toDouble() else expected(at, expected)
    fun whole(at: Long, low: Long, high: Long, name: String): Long? {
        if (kindOf(at.toInt()) != 2) return expected(at, "a number")
        val place = places[at.toInt()]
        val end = next[place.node]
        val first = if (text[place.from] == '-') place.from + 1 else place.from
        var value = 0L
        var index = first
        while (index < end && text[index] in '0'..'9' && index - first < 16) value = value * 10 + (text[index++] - '0')
        if (index == end && index - first < 16) {
            // At most 15 digits and no other part, the usual form of a whole number.
            if (first != place.from) value = -value
            return if (value < low || value > high) fail(at, "out of range for $name") else value
        }
        val wide = leaf(at.toInt()).toDouble()
        if (wide.isInfinite() || wide % 1.0 != 0.0) return fail(at, "not a whole number")
        if (wide < low.toDouble() || wide > high.toDouble()) return fail(at, "out of range for $name")
        return wide.toLong()
    }
    fun wide(at: Long, name: String): java.math.BigInteger? {
        val value = if (kindOf(at.toInt()) == 3) {
            val text = string(at) ?: return null
            val digits = text.removePrefix("-")
            if (digits.isEmpty() || digits.any { it !in '0'..'9' } || digits.length > 1 && digits[0] == '0') {
                return fail(at, "invalid digits")
            }
            // The range has 20 digits at most.
            java.math.BigInteger(if (digits.length > 20) text.take(22) else text)
        } else {
            val value = float(at, "a number or a string") ?: return null
            if (value.isInfinite() || value % 1.0 != 0.0) return fail(at, "not a whole number")
            java.math.BigDecimal(value).toBigInteger()
        }
        val fits = if (name == "i64") value.bitLength() < 64 else value.signum() >= 0 && value.bitLength() <= 64
        return if (fits) value else fail(at, "out of range for $name")
    }
    fun bool(at: Long): Boolean? =
        if (kindOf(at.toInt()) == 1) text[places[at.toInt()].from] == 't' else expected(at, "a boolean")
    fun char(at: Long): Int? {
        val text = string(at) ?: return null
        if (text.isEmpty() || text.codePointCount(0, text.length) != 1) return fail(at, "expected one character")
        return text.codePointAt(0)
    }
    fun bytes(at: Long): ByteArray? {
        val text = string(at) ?: return null
        return cnJsonBase64Bytes(text) ?: fail(at, "invalid Base64")
    }

    /** The members in the order of a decoded map (prelude 17.5, rule 4). */
    private fun entries(members: Map<String, Int>): IntArray {
        fun index(key: String): Long? = key.toLongOrNull()?.takeIf { it in 0 until 4294967295L && it.toString() == key }
        val (indexed, named) = members.entries.partition { index(it.key) != null }
        return (indexed.sortedBy { index(it.key) } + named).map { it.value }.toIntArray()
    }
    private fun members(node: Int): Map<String, Int> {
        val members = LinkedHashMap<String, Int>()
        var part = node + 1
        while (part < next[node]) {
            members[key(part)] = part
            part = after(part)
        }
        return members
    }
    private fun count(node: Int): Int {
        var count = 0
        var part = node + 1
        while (part < next[node]) {
            count += 1
            part = after(part)
        }
        return count
    }
    fun open(at: Long, expected: Long): Long {
        val kind = if (expected < -1) 5 else 4
        if (kindOf(at.toInt()) != kind) {
            expected(at, if (kind == 5) "an object" else "an array")
            return -1
        }
        val place = places[at.toInt()]
        val members = if (expected == -2L) members(place.node) else null
        val count = if (members != null) members.size else if (kind == 5) 0 else count(place.node)
        if (escaped && members != null && members.keys.any { broken(it) }) {
            fail(at, "half of a surrogate pair")
        } else if (at >= 512) {
            fail(at, "nesting deeper than 512")
        } else if (expected >= 0 && count.toLong() != expected) {
            fail(at, "expected $expected elements, found $count")
        } else {
            if (members != null) place.entries = entries(members)
            return count.toLong()
        }
        return -1
    }
    fun item(at: Long, index: Long): Long {
        val place = places[at.toInt()]
        val wanted = index.toInt()
        val entries = place.entries
        if (entries != null) {
            val node = entries[wanted]
            return enter(at.toInt(), node, CnJsonParser(text, start(node)).member(), wanted)
        }
        if (wanted < place.next) {
            place.next = 0
            place.part = place.node + 1
        }
        while (place.next < wanted) {
            place.next += 1
            place.part = after(place.part)
        }
        val node = place.part
        place.next = wanted + 1
        place.part = after(node)
        return enter(at.toInt(), node, start(node), wanted)
    }
    fun key(part: Long): String = key(places[part.toInt()].node)
    fun field(at: Long, name: String): Long {
        val node = places[at.toInt()].node
        var found = -1
        var part = node + 1
        while (part < next[node]) {
            val key = start(part) + 1
            val same = if (escaped) key(part) == name else text.startsWith(name, key) && text[key + name.length] == '"'
            if (same) found = part
            part = after(part)
        }
        if (found < 0) return -1
        val key = start(found)
        val value = if (escaped) CnJsonParser(text, key).member() else CnJsonParser(text, key + name.length + 2).colon()
        return enter(at.toInt(), found, value, 0)
    }
    fun kind(at: Long): Long = if (at < 0) 0 else kindOf(at.toInt()).toLong()
    fun error(): CnJsonError = failure ?: CnJsonError("invalid JSON", "$")
    fun missing(at: Long, name: String): CnJsonError = CnJsonError("missing field", path(at.toInt()) + "." + name)
    fun unknown(at: Long): CnJsonError {
        val place = places[at.toInt()]
        val found = if (kindOf(at.toInt()) == 3) cnJsonQuote(CnJsonParser(text, place.from + 1).string())
        else buildString { cnAppendFloat(this, leaf(at.toInt()).toDouble()) }
        return CnJsonError("unknown variant $found", path(at.toInt()))
    }
}

fun cnJsonParse(text: String): CnJsonReader = CnJsonReader(text)
/**
 * Opens an array (`expected` is -1, or the number of elements), a map (-2) or a record (-3), and gives its count (0
 * for a record); -1 after an error.
 */
fun cnJsonOpen(r: CnJsonReader, at: Long, expected: Long): Long = r.open(at, expected)
fun cnJsonItem(r: CnJsonReader, at: Long, index: Long): Long = r.item(at, index)
fun cnJsonKey(r: CnJsonReader, @Suppress("UNUSED_PARAMETER") at: Long, part: Long): String = r.key(part)
/** The member with this name, or -1; the last one wins. */
fun cnJsonField(r: CnJsonReader, at: Long, name: String): Long = r.field(at, name)
/** The kind of a value; a missing one is `null`. */
fun cnJsonKind(r: CnJsonReader, at: Long): Long = r.kind(at)
fun cnJsonError(r: CnJsonReader): CnJsonError = r.error()
fun cnJsonMissing(r: CnJsonReader, at: Long, name: String): CnJsonError = r.missing(at, name)
fun cnJsonUnknown(r: CnJsonReader, at: Long): CnJsonError = r.unknown(at)
fun cnJsonInt(r: CnJsonReader, at: Long): Long? = r.whole(at, -9007199254740991L, 9007199254740991L, "int")
fun cnJsonI8(r: CnJsonReader, at: Long): Byte? = r.whole(at, -128, 127, "i8")?.toByte()
fun cnJsonI16(r: CnJsonReader, at: Long): Short? = r.whole(at, -32768, 32767, "i16")?.toShort()
fun cnJsonI32(r: CnJsonReader, at: Long): Int? = r.whole(at, -2147483648L, 2147483647L, "i32")?.toInt()
fun cnJsonI64(r: CnJsonReader, at: Long): Long? = r.wide(at, "i64")?.toLong()
fun cnJsonU8(r: CnJsonReader, at: Long): UByte? = r.whole(at, 0, 255, "u8")?.toUByte()
fun cnJsonU16(r: CnJsonReader, at: Long): UShort? = r.whole(at, 0, 65535, "u16")?.toUShort()
fun cnJsonU32(r: CnJsonReader, at: Long): UInt? = r.whole(at, 0, 4294967295L, "u32")?.toUInt()
fun cnJsonU64(r: CnJsonReader, at: Long): ULong? = r.wide(at, "u64")?.toLong()?.toULong()
fun cnJsonF32(r: CnJsonReader, at: Long): Float? = r.float(at)?.toFloat()
fun cnJsonFloat(r: CnJsonReader, at: Long): Double? = r.float(at)
fun cnJsonBool(r: CnJsonReader, at: Long): Boolean? = r.bool(at)
fun cnJsonString(r: CnJsonReader, at: Long): String? = r.string(at)
fun cnJsonChar(r: CnJsonReader, at: Long): Int? = r.char(at)
fun cnJsonBytes(r: CnJsonReader, at: Long): ByteArray? = r.bytes(at)

// endregion

// region http

/** `http.Headers`: the entries in the order of their first `set`; names compare without ASCII case (prelude 19.2). */
class CnHeaders(@JvmField var cn_entries: MutableList<CnTuple2<String, String>>)

private fun cnHttpLower(c: Char): Char = if (c in 'A'..'Z') c + 32 else c
private fun cnHttpSame(a: String, b: String): Boolean =
    a.length == b.length && a.indices.all { cnHttpLower(a[it]) == cnHttpLower(b[it]) }

fun cnHttpHeaders(entries: MutableList<CnTuple2<String, String>>): CnHeaders {
    val headers = CnHeaders(mutableListOf())
    // The places by name, so a long list costs no search for each entry.
    val places = HashMap<String, Int>()
    for (entry in entries) {
        val at = places.getOrPut(String(CharArray(entry.v0.length) { cnHttpLower(entry.v0[it]) })) { places.size }
        if (at == headers.cn_entries.size) headers.cn_entries.add(entry)
        else headers.cn_entries[at] = CnTuple2(headers.cn_entries[at].v0, entry.v1)
    }
    return headers
}
fun cnHttpGet(headers: CnHeaders, name: String): String? = headers.cn_entries.find { cnHttpSame(it.v0, name) }?.v1
fun cnHttpSet(headers: CnHeaders, name: String, value: String) {
    val entries = headers.cn_entries
    val at = entries.indexOfFirst { cnHttpSame(it.v0, name) }
    if (at < 0) entries.add(CnTuple2(name, value)) else entries[at] = CnTuple2(entries[at].v0, value)
}
fun cnHttpEq(a: CnHeaders, b: CnHeaders): Boolean =
    a.cn_entries.size == b.cn_entries.size &&
        a.cn_entries.all { x -> b.cn_entries.any { cnHttpSame(it.v0, x.v0) && it.v1 == x.v1 } }
fun cnHttpShow(headers: CnHeaders): String =
    if (headers.cn_entries.isEmpty()) "Headers {}"
    else headers.cn_entries.joinToString(", ", "Headers { ", " }") { cnTestQuote(it.v0) + ": " + cnTestQuote(it.v1) }

/** `http.Request`. */
class CnRequest(
    @JvmField var method: String,
    @JvmField var path: String,
    @JvmField var query: String,
    @JvmField var headers: CnHeaders,
    @JvmField var body: ByteArray,
)

/** `http.Response`. */
class CnResponse(@JvmField var status: Long, @JvmField var headers: CnHeaders, @JvmField var body: ByteArray)

/** `http.HttpErrorKind`. */
enum class CnHttpErrorKind { Network, Timeout, InvalidUrl }

/** `http.HttpError`. */
class CnHttpError(@JvmField var kind: CnHttpErrorKind, @JvmField var message: String)

/** `http.FetchOptions`. */
class CnFetchOptions(
    @JvmField var url: String,
    @JvmField var method: String?,
    @JvmField var headers: CnHeaders?,
    @JvmField var body: ByteArray?,
    @JvmField var timeoutMs: Long?,
)

/** `http.ServeOptions`. */
class CnServeOptions(@JvmField var port: Long, @JvmField var host: String?, @JvmField var maxBodyBytes: Long?)

// endregion

// region list

// The list classes of the speed form of TGT5 (targets/kotlin.md, section 12.5) over primitive arrays. `getAt` and
// `setAt` test nothing: the printer writes them only after `cnIndex` or in a loop over `size`.
class CnLongList private constructor(@JvmField var a: LongArray, @JvmField var n: Int) : AbstractMutableList<Long>(), RandomAccess {
    constructor() : this(LongArray(8), 0)

    constructor(xs: CnLongList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Long = a[i]

    fun setAt(i: Int, v: Long) {
        a[i] = v
    }

    fun push(v: Long) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Long = a[cnIndex(index, n)]

    override fun set(index: Int, element: Long): Long {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Long) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Long>): Boolean {
        if (elements !is CnLongList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Long>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnLongList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Long {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Long>): CnLongList {
            if (xs is CnLongList) return xs
            val r = CnLongList(LongArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Long): CnLongList {
            val r = CnLongList(LongArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnDoubleList private constructor(@JvmField var a: DoubleArray, @JvmField var n: Int) : AbstractMutableList<Double>(), RandomAccess {
    constructor() : this(DoubleArray(8), 0)

    constructor(xs: CnDoubleList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Double = a[i]

    fun setAt(i: Int, v: Double) {
        a[i] = v
    }

    fun push(v: Double) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Double = a[cnIndex(index, n)]

    override fun set(index: Int, element: Double): Double {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Double) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Double>): Boolean {
        if (elements !is CnDoubleList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Double>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnDoubleList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Double {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Double>): CnDoubleList {
            if (xs is CnDoubleList) return xs
            val r = CnDoubleList(DoubleArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Double): CnDoubleList {
            val r = CnDoubleList(DoubleArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnBoolList private constructor(@JvmField var a: BooleanArray, @JvmField var n: Int) : AbstractMutableList<Boolean>(), RandomAccess {
    constructor() : this(BooleanArray(8), 0)

    constructor(xs: CnBoolList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Boolean = a[i]

    fun setAt(i: Int, v: Boolean) {
        a[i] = v
    }

    fun push(v: Boolean) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Boolean = a[cnIndex(index, n)]

    override fun set(index: Int, element: Boolean): Boolean {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Boolean) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Boolean>): Boolean {
        if (elements !is CnBoolList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Boolean>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnBoolList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Boolean {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Boolean>): CnBoolList {
            if (xs is CnBoolList) return xs
            val r = CnBoolList(BooleanArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Boolean): CnBoolList {
            val r = CnBoolList(BooleanArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnIntList private constructor(@JvmField var a: IntArray, @JvmField var n: Int) : AbstractMutableList<Int>(), RandomAccess {
    constructor() : this(IntArray(8), 0)

    constructor(xs: CnIntList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Int = a[i]

    fun setAt(i: Int, v: Int) {
        a[i] = v
    }

    fun push(v: Int) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Int = a[cnIndex(index, n)]

    override fun set(index: Int, element: Int): Int {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Int) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Int>): Boolean {
        if (elements !is CnIntList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Int>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnIntList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Int {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Int>): CnIntList {
            if (xs is CnIntList) return xs
            val r = CnIntList(IntArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Int): CnIntList {
            val r = CnIntList(IntArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnByteList private constructor(@JvmField var a: ByteArray, @JvmField var n: Int) : AbstractMutableList<Byte>(), RandomAccess {
    constructor() : this(ByteArray(8), 0)

    constructor(xs: CnByteList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Byte = a[i]

    fun setAt(i: Int, v: Byte) {
        a[i] = v
    }

    fun push(v: Byte) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Byte = a[cnIndex(index, n)]

    override fun set(index: Int, element: Byte): Byte {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Byte) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Byte>): Boolean {
        if (elements !is CnByteList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Byte>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnByteList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Byte {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Byte>): CnByteList {
            if (xs is CnByteList) return xs
            val r = CnByteList(ByteArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Byte): CnByteList {
            val r = CnByteList(ByteArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnShortList private constructor(@JvmField var a: ShortArray, @JvmField var n: Int) : AbstractMutableList<Short>(), RandomAccess {
    constructor() : this(ShortArray(8), 0)

    constructor(xs: CnShortList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Short = a[i]

    fun setAt(i: Int, v: Short) {
        a[i] = v
    }

    fun push(v: Short) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Short = a[cnIndex(index, n)]

    override fun set(index: Int, element: Short): Short {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Short) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Short>): Boolean {
        if (elements !is CnShortList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Short>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnShortList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Short {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Short>): CnShortList {
            if (xs is CnShortList) return xs
            val r = CnShortList(ShortArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Short): CnShortList {
            val r = CnShortList(ShortArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnFloatList private constructor(@JvmField var a: FloatArray, @JvmField var n: Int) : AbstractMutableList<Float>(), RandomAccess {
    constructor() : this(FloatArray(8), 0)

    constructor(xs: CnFloatList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): Float = a[i]

    fun setAt(i: Int, v: Float) {
        a[i] = v
    }

    fun push(v: Float) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v
        n += 1
    }

    override fun get(index: Int): Float = a[cnIndex(index, n)]

    override fun set(index: Int, element: Float): Float {
        val old = a[cnIndex(index, n)]
        a[index] = element
        return old
    }

    override fun add(index: Int, element: Float) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element
        n += 1
    }

    override fun addAll(elements: Collection<Float>): Boolean {
        if (elements !is CnFloatList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<Float>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnFloatList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): Float {
        val old = a[cnIndex(index, n)]
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<Float>): CnFloatList {
            if (xs is CnFloatList) return xs
            val r = CnFloatList(FloatArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }

        @JvmStatic
        fun lit(vararg xs: Float): CnFloatList {
            val r = CnFloatList(FloatArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnUByteList private constructor(@JvmField var a: ByteArray, @JvmField var n: Int) : AbstractMutableList<UByte>(), RandomAccess {
    constructor() : this(ByteArray(8), 0)

    constructor(xs: CnUByteList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): UByte = a[i].toUByte()

    fun setAt(i: Int, v: UByte) {
        a[i] = v.toByte()
    }

    fun push(v: UByte) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v.toByte()
        n += 1
    }

    override fun get(index: Int): UByte = a[cnIndex(index, n)].toUByte()

    override fun set(index: Int, element: UByte): UByte {
        val old = a[cnIndex(index, n)].toUByte()
        a[index] = element.toByte()
        return old
    }

    override fun add(index: Int, element: UByte) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element.toByte()
        n += 1
    }

    override fun addAll(elements: Collection<UByte>): Boolean {
        if (elements !is CnUByteList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<UByte>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnUByteList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x.toByte()
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): UByte {
        val old = a[cnIndex(index, n)].toUByte()
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<UByte>): CnUByteList {
            if (xs is CnUByteList) return xs
            val r = CnUByteList(ByteArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnUShortList private constructor(@JvmField var a: ShortArray, @JvmField var n: Int) : AbstractMutableList<UShort>(), RandomAccess {
    constructor() : this(ShortArray(8), 0)

    constructor(xs: CnUShortList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): UShort = a[i].toUShort()

    fun setAt(i: Int, v: UShort) {
        a[i] = v.toShort()
    }

    fun push(v: UShort) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v.toShort()
        n += 1
    }

    override fun get(index: Int): UShort = a[cnIndex(index, n)].toUShort()

    override fun set(index: Int, element: UShort): UShort {
        val old = a[cnIndex(index, n)].toUShort()
        a[index] = element.toShort()
        return old
    }

    override fun add(index: Int, element: UShort) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element.toShort()
        n += 1
    }

    override fun addAll(elements: Collection<UShort>): Boolean {
        if (elements !is CnUShortList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<UShort>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnUShortList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x.toShort()
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): UShort {
        val old = a[cnIndex(index, n)].toUShort()
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<UShort>): CnUShortList {
            if (xs is CnUShortList) return xs
            val r = CnUShortList(ShortArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnUIntList private constructor(@JvmField var a: IntArray, @JvmField var n: Int) : AbstractMutableList<UInt>(), RandomAccess {
    constructor() : this(IntArray(8), 0)

    constructor(xs: CnUIntList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): UInt = a[i].toUInt()

    fun setAt(i: Int, v: UInt) {
        a[i] = v.toInt()
    }

    fun push(v: UInt) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v.toInt()
        n += 1
    }

    override fun get(index: Int): UInt = a[cnIndex(index, n)].toUInt()

    override fun set(index: Int, element: UInt): UInt {
        val old = a[cnIndex(index, n)].toUInt()
        a[index] = element.toInt()
        return old
    }

    override fun add(index: Int, element: UInt) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element.toInt()
        n += 1
    }

    override fun addAll(elements: Collection<UInt>): Boolean {
        if (elements !is CnUIntList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<UInt>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnUIntList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x.toInt()
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): UInt {
        val old = a[cnIndex(index, n)].toUInt()
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<UInt>): CnUIntList {
            if (xs is CnUIntList) return xs
            val r = CnUIntList(IntArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

class CnULongList private constructor(@JvmField var a: LongArray, @JvmField var n: Int) : AbstractMutableList<ULong>(), RandomAccess {
    constructor() : this(LongArray(8), 0)

    constructor(xs: CnULongList) : this(xs.a.copyOf(maxOf(xs.n, 8)), xs.n)

    override val size: Int
        get() = n

    fun getAt(i: Int): ULong = a[i].toULong()

    fun setAt(i: Int, v: ULong) {
        a[i] = v.toLong()
    }

    fun push(v: ULong) {
        if (n == a.size) a = a.copyOf(cnGrow(n))
        a[n] = v.toLong()
        n += 1
    }

    override fun get(index: Int): ULong = a[cnIndex(index, n)].toULong()

    override fun set(index: Int, element: ULong): ULong {
        val old = a[cnIndex(index, n)].toULong()
        a[index] = element.toLong()
        return old
    }

    override fun add(index: Int, element: ULong) {
        if (index < 0 || index > n) cnTrap("index out of range")
        if (n == a.size) a = a.copyOf(cnGrow(n))
        System.arraycopy(a, index, a, index + 1, n - index)
        a[index] = element.toLong()
        n += 1
    }

    override fun addAll(elements: Collection<ULong>): Boolean {
        if (elements !is CnULongList) return super.addAll(elements)
        val m = elements.n
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(elements.a, 0, a, n, m)
        n += m
        return m > 0
    }

    override fun addAll(index: Int, elements: Collection<ULong>): Boolean {
        if (index < 0 || index > n) cnTrap("index out of range")
        val xs = if (elements === this) CnULongList(this) else elements
        val m = xs.size
        if (m > a.size - n) a = a.copyOf(cnRoom(n, m))
        System.arraycopy(a, index, a, index + m, n - index)
        var i = index
        for (x in xs) a[i++] = x.toLong()
        n += m
        return m > 0
    }

    override fun removeRange(fromIndex: Int, toIndex: Int) {
        System.arraycopy(a, toIndex, a, fromIndex, n - toIndex)
        n -= toIndex - fromIndex
    }

    override fun removeAt(index: Int): ULong {
        val old = a[cnIndex(index, n)].toULong()
        System.arraycopy(a, index + 1, a, index, n - index - 1)
        n -= 1
        return old
    }

    companion object {
        @JvmStatic
        fun of(xs: MutableList<ULong>): CnULongList {
            if (xs is CnULongList) return xs
            val r = CnULongList(LongArray(maxOf(xs.size, 8)), 0)
            for (x in xs) r.push(x)
            return r
        }
    }
}

// endregion

// region show
// What a native caller of a generic `public` function passes for a type with no derived item (section 5.6).

fun <T> cnSame(x: T): T = x

fun <T> cnEqSame(a: T, b: T): Boolean = a == b

/** IEEE equality (VAL10). */
fun cnEqFloat(a: Double, b: Double): Boolean = a == b

fun cnEqF32(a: Float, b: Float): Boolean = a == b

fun <T : Comparable<T>> cnCmpSame(a: T, b: T): Long = a.compareTo(b).toLong()

/** NaN equals NaN and stands after every other number. */
fun cnFloatCompare(a: Double, b: Double): Long =
    if (a < b) -1L else if (a > b) 1L else if (a == b) 0L else if (a == a) -1L else if (b == b) 1L else 0L

fun cnF32Compare(a: Float, b: Float): Long = cnFloatCompare(a.toDouble(), b.toDouble())

fun cnShowPlain(x: Any): String = x.toString()

fun cnShowFloat(x: Double): String = cnFloatText(x)

fun cnShowF32(x: Float): String = cnFloatText(x.toDouble())

fun cnShowChar(x: Int): String = String(Character.toChars(x))

fun cnQuote(x: String): String = cnTestQuote(x)

fun cnQuoteChar(x: Int): String = cnTestQuote(cnShowChar(x))
// endregion
