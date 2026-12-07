// Edge-equivalence suite, Kotlin target (JVM). Each case runs the code that an emitter prints for the operation,
// with the helpers of Rt.kt. A trap is a CnTrap, or the ArithmeticException of the JVM (division by zero, Math.addExact).
//   java -cp <classes>:<kotlin-stdlib> EdgesKt <cases.in> | --native-parse <parse.in> | --floattext <doubles.bin>
//   --floattext-old <doubles.bin> forces the path for JDK 18 and older.
import java.io.File

fun fbits(x: Double): String = if (x.isNaN()) "f:7ff8000000000000" else "f:" + java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')
fun pf(s: String): Double = Double.fromBits(java.lang.Long.parseUnsignedLong(s.substring(2), 16))
fun q(s: String) = "\"" + s + "\""

// Fixed-width arithmetic (NUM3). The JVM computes on 32 and 64 bits and wraps; the narrow types narrow the result.
// A shift count is taken modulo the width: the JVM does it for 32 and 64 bits, the narrow types need `and 7` or `and 15`.
fun wop(t: String, op: String, a: List<String>): String {
    val two = a.size > 2
    return when (t) {
        "i8" -> { val x = a[1].toByte(); val y = if (two) a[2].toByte() else 0
            when (op) {
                "w.add" -> (x + y).toByte(); "w.sub" -> (x - y).toByte(); "w.mul" -> (x * y).toByte()
                "w.div" -> (x / y).toByte(); "w.rem" -> (x % y).toByte()
                "w.shl" -> (x.toInt() shl (y.toInt() and 7)).toByte(); "w.shr" -> (x.toInt() shr (y.toInt() and 7)).toByte()
                "w.neg" -> (-x).toByte(); "w.not" -> x.toInt().inv().toByte()
                "w.and" -> (x.toInt() and y.toInt()).toByte(); "w.or" -> (x.toInt() or y.toInt()).toByte(); else -> (x.toInt() xor y.toInt()).toByte()
            }.toString() }
        "i16" -> { val x = a[1].toShort(); val y = if (two) a[2].toShort() else 0
            when (op) {
                "w.add" -> (x + y).toShort(); "w.sub" -> (x - y).toShort(); "w.mul" -> (x * y).toShort()
                "w.div" -> (x / y).toShort(); "w.rem" -> (x % y).toShort()
                "w.shl" -> (x.toInt() shl (y.toInt() and 15)).toShort(); "w.shr" -> (x.toInt() shr (y.toInt() and 15)).toShort()
                "w.neg" -> (-x).toShort(); "w.not" -> x.toInt().inv().toShort()
                "w.and" -> (x.toInt() and y.toInt()).toShort(); "w.or" -> (x.toInt() or y.toInt()).toShort(); else -> (x.toInt() xor y.toInt()).toShort()
            }.toString() }
        "i32" -> { val x = a[1].toInt(); val y = if (two) a[2].toInt() else 0
            when (op) {
                "w.add" -> x + y; "w.sub" -> x - y; "w.mul" -> x * y; "w.div" -> x / y; "w.rem" -> x % y
                "w.shl" -> x shl y; "w.shr" -> x shr y; "w.neg" -> -x; "w.not" -> x.inv()
                "w.and" -> x and y; "w.or" -> x or y; else -> x xor y
            }.toString() }
        "i64" -> { val x = a[1].toLong(); val y = if (two) a[2].toLong() else 0L
            when (op) {
                "w.add" -> x + y; "w.sub" -> x - y; "w.mul" -> x * y; "w.div" -> x / y; "w.rem" -> x % y
                "w.shl" -> x shl y.toInt(); "w.shr" -> x shr y.toInt(); "w.neg" -> -x; "w.not" -> x.inv()
                "w.and" -> x and y; "w.or" -> x or y; else -> x xor y
            }.toString() }
        "u8" -> { val x = a[1].toUByte(); val y = if (two) a[2].toUByte() else 0u
            when (op) {
                "w.add" -> (x + y).toUByte(); "w.sub" -> (x - y).toUByte(); "w.mul" -> (x * y).toUByte()
                "w.div" -> (x / y).toUByte(); "w.rem" -> (x % y).toUByte()
                "w.shl" -> (x.toInt() shl (y.toInt() and 7)).toUByte(); "w.shr" -> (x.toInt() ushr (y.toInt() and 7)).toUByte()
                "w.neg" -> (0u - x).toUByte(); "w.not" -> x.inv()
                "w.and" -> x and y; "w.or" -> x or y; else -> x xor y
            }.toString() }
        "u16" -> { val x = a[1].toUShort(); val y = if (two) a[2].toUShort() else 0u
            when (op) {
                "w.add" -> (x + y).toUShort(); "w.sub" -> (x - y).toUShort(); "w.mul" -> (x * y).toUShort()
                "w.div" -> (x / y).toUShort(); "w.rem" -> (x % y).toUShort()
                "w.shl" -> (x.toInt() shl (y.toInt() and 15)).toUShort(); "w.shr" -> (x.toInt() ushr (y.toInt() and 15)).toUShort()
                "w.neg" -> (0u - x).toUShort(); "w.not" -> x.inv()
                "w.and" -> x and y; "w.or" -> x or y; else -> x xor y
            }.toString() }
        "u32" -> { val x = a[1].toUInt(); val y = if (two) a[2].toUInt() else 0u
            when (op) {
                "w.add" -> x + y; "w.sub" -> x - y; "w.mul" -> x * y; "w.div" -> x / y; "w.rem" -> x % y
                "w.shl" -> x shl y.toInt(); "w.shr" -> x shr y.toInt(); "w.neg" -> 0u - x; "w.not" -> x.inv()
                "w.and" -> x and y; "w.or" -> x or y; else -> x xor y
            }.toString() }
        else -> { val x = a[1].toULong(); val y = if (two) a[2].toULong() else 0uL
            when (op) {
                "w.add" -> x + y; "w.sub" -> x - y; "w.mul" -> x * y; "w.div" -> x / y; "w.rem" -> x % y
                "w.shl" -> x shl y.toInt(); "w.shr" -> x shr y.toInt(); "w.neg" -> 0uL - x; "w.not" -> x.inv()
                "w.and" -> x and y; "w.or" -> x or y; else -> x xor y
            }.toString() }
    }
}

// `T(x)` and `T.wrap(x)`. Every source but u64 widens to a Long without loss.
fun widen(s: String, v: String): Long = when (s) {
    "i8" -> v.toByte().toLong(); "i16" -> v.toShort().toLong(); "i32" -> v.toInt().toLong()
    "u8" -> v.toUByte().toLong(); "u16" -> v.toUShort().toLong(); "u32" -> v.toUInt().toLong()
    else -> v.toLong() // int, i64
}
fun conv(s: String, t: String, v: String): String {
    if (s == "u64") {
        val x = v.toULong()
        return if (t == "u64") x.toString() else convFrom(cnU64ToI64(x), t)
    }
    return convFrom(widen(s, v), t)
}
fun convFrom(x: Long, t: String): String = when (t) {
    "i8" -> cnToI8(x).toString(); "i16" -> cnToI16(x).toString(); "i32" -> cnToI32(x).toString(); "i64" -> x.toString()
    "u8" -> cnToU8(x).toString(); "u16" -> cnToU16(x).toString(); "u32" -> cnToU32(x).toString(); "u64" -> cnToU64(x).toString()
    else -> cnToInt(x).toString()
}
fun wrap(s: String, t: String, v: String): String {
    val x = if (s == "u64") v.toULong().toLong() else widen(s, v) // the low 64 bits
    return when (t) {
        "i8" -> x.toByte().toString(); "i16" -> x.toShort().toString(); "i32" -> x.toInt().toString(); "i64" -> x.toString()
        "u8" -> x.toUByte().toString(); "u16" -> x.toUShort().toString(); "u32" -> x.toUInt().toString(); else -> x.toULong().toString()
    }
}
fun toFloat(s: String, v: String): Double = if (s == "u64") v.toULong().toDouble() else widen(s, v).toDouble()

fun eval(op: String, a: List<String>): String {
    fun i(k: Int) = a[k].toLong()
    fun j(k: Int) = a[k].toInt()
    fun f(k: Int) = pf(a[k])
    return when (op) {
        // design A
        "a.add" -> cnAddA(i(0), i(1)).toString()
        "a.sub" -> cnSubA(i(0), i(1)).toString()
        "a.mul" -> cnMulA(i(0), i(1)).toString()
        "a.neg" -> (-i(0)).toString() // the range is symmetric: no check
        "a.div" -> cnDivA(i(0), i(1)).toString()
        "a.rem" -> cnRemA(i(0), i(1)).toString()
        "a.pow" -> cnPowA(i(0), i(1)).toString()
        "a.fdiv" -> fbits(i(0).toDouble() / i(1).toDouble())
        "a.floor" -> cnIntFromFloat(Math.floor(f(0))).toString()
        "a.round" -> cnIntFromFloat(cnRoundHalfUp(f(0))).toString()
        "a.trunc" -> cnIntFromFloat(f(0)).toString() // the conversion to Long rounds toward zero
        "a.ceil" -> cnIntFromFloat(Math.ceil(f(0))).toString()
        "a.text" -> q(i(0).toString())
        // design B
        "b.add" -> Math.addExact(j(0), j(1)).toString()
        "b.sub" -> Math.subtractExact(j(0), j(1)).toString()
        "b.mul" -> Math.multiplyExact(j(0), j(1)).toString()
        "b.neg" -> Math.negateExact(j(0)).toString()
        "b.div" -> cnDivB(j(0), j(1)).toString()
        "b.rem" -> (j(0) % j(1)).toString()
        // design C: the JVM wraps, and throws for a division by zero
        "c.add" -> (j(0) + j(1)).toString()
        "c.sub" -> (j(0) - j(1)).toString()
        "c.mul" -> (j(0) * j(1)).toString()
        "c.neg" -> (-j(0)).toString()
        "c.div" -> (j(0) / j(1)).toString()
        "c.rem" -> (j(0) % j(1)).toString()
        // conversions
        "conv" -> conv(a[0], a[1], a[2])
        "wrap" -> wrap(a[0], a[1], a[2])
        "tofloat" -> fbits(toFloat(a[0], a[1]))
        "tof32" -> fbits(toFloat(a[0], a[1]).toFloat().toDouble()) // `f32(float(x))`
        "f32.of" -> fbits(f(0).toFloat().toDouble())
        "f32.add" -> fbits((f(0).toFloat() + f(1).toFloat()).toDouble())
        "f32.mul" -> fbits((f(0).toFloat() * f(1).toFloat()).toDouble())
        "f32.div" -> fbits((f(0).toFloat() / f(1).toFloat()).toDouble())
        // float
        "f.text" -> q(cnFloatText(f(0)))
        "f.rem" -> fbits(f(0) % f(1))
        "f.pow" -> fbits(Math.pow(f(0), f(1))) // Math.pow has the ECMAScript special cases
        "f.exp" -> fbits(Math.exp(f(0)))
        "f.log" -> fbits(Math.log(f(0)))
        "f.sin" -> fbits(Math.sin(f(0)))
        "f.sqrt" -> fbits(Math.sqrt(f(0)))
        // what the standard library answers without a helper (the README shows these side by side)
        "n.round" -> q(cnFloatText(kotlin.math.round(f(0)))) + " Math.round: " + Math.round(f(0))
        "n.toint" -> f(0).toLong().toString()
        "n.text" -> q(f(0).toString())
        "n.div32" -> (j(0) / j(1)).toString()
        "n.rem32" -> (j(0) % j(1)).toString()
        "n.shl32" -> (j(0) shl j(1)).toString()
        "n.i2f32" -> fbits(i(0).toFloat().toDouble())
        "n.pow" -> q(cnFloatText(Math.pow(f(0), f(1))))
        else -> if (op.startsWith("w.")) wop(a[0], op, a) else error("unknown operation $op")
    }
}

fun evalLine(line: String, native: Boolean): String {
    if (line.startsWith("p.")) {
        val text = line.substring(line.indexOf('|') + 1, line.lastIndexOf('|'))
        return if (line.startsWith("p.int")) (if (native) text.toLongOrNull() else cnParseInt(text))?.toString() ?: "none"
        else (if (native) text.toDoubleOrNull() else cnParseFloat(text))?.let { fbits(it) } ?: "none"
    }
    val parts = line.substringBefore(" # ").split(' ')
    return try { eval(parts[0], parts.subList(1, parts.size)) } catch (e: CnTrap) { "trap" } catch (e: ArithmeticException) { "trap" }
}

fun floatTextMode(path: String) {
    val bytes = java.nio.ByteBuffer.wrap(File(path).readBytes()).order(java.nio.ByteOrder.LITTLE_ENDIAN)
    val xs = DoubleArray(bytes.remaining() / 8) { bytes.getDouble() }
    val out = java.io.PrintStream(java.io.BufferedOutputStream(System.out, 1 shl 16), false, "UTF-8")
    for (x in xs) { out.print(cnFloatText(x)); out.print('\n') }
    out.flush()
    var total = 0L
    var helper = Double.MAX_VALUE
    var native = Double.MAX_VALUE
    repeat(5) {
        var t = System.nanoTime()
        for (x in xs) total += cnFloatText(x).length
        helper = minOf(helper, (System.nanoTime() - t).toDouble() / xs.size)
        t = System.nanoTime()
        for (x in xs) total += x.toString().length
        native = minOf(native, (System.nanoTime() - t).toDouble() / xs.size)
    }
    System.err.println("TIME\tkotlin\tfloat text\thelper ${helper.toInt()} ns\tstandard library `toString` ${native.toInt()} ns\t($total)" +
        if (cnOldDoubleText) "\t(path for JDK 18 and older)" else "")
}

fun main(args: Array<String>) {
    if (args[0] == "--floattext-old") cnOldDoubleText = true
    if (args[0].startsWith("--floattext")) return floatTextMode(args[1])
    val native = args[0] == "--native-parse"
    val out = java.io.PrintStream(java.io.BufferedOutputStream(System.out, 1 shl 16), false, "UTF-8")
    for (line in File(args[if (native) 1 else 0]).readLines()) out.println("$line => ${evalLine(line, native)}")
    out.flush()
}
