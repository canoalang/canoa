// Runtime helpers that a Canoa runtime for Kotlin (JVM and Android) would hold. Standard library and java.* only.
// Each helper sits between `// region: name` and `// endregion`; tools/sizes.ts counts their lines.

// region: trap
class CnTrap(message: String) : RuntimeException(message)

fun cnTrap(message: String): Nothing = throw CnTrap(message)
// endregion

// region: int-a
/** Design A: `int` is a Long that stays in -(2^53 - 1) .. 2^53 - 1. */
const val CN_MAX_INT = 9007199254740991L

fun cnAddA(a: Long, b: Long): Long {
    val r = a + b // cannot wrap: both operands are below 2^53
    if (r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("int out of range")
    return r
}

fun cnSubA(a: Long, b: Long): Long {
    val r = a - b
    if (r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("int out of range")
    return r
}

fun cnMulA(a: Long, b: Long): Long {
    val r = a * b
    if (Math.multiplyHigh(a, b) != (r shr 63) || r > CN_MAX_INT || r < -CN_MAX_INT) cnTrap("int out of range")
    return r
}

/** `a.div(b)`: rounds toward zero. The range is symmetric, so only zero traps. */
fun cnDivA(a: Long, b: Long): Long {
    if (b == 0L) cnTrap("division by zero")
    return a / b
}

/** `a % b`: sign of the left operand. */
fun cnRemA(a: Long, b: Long): Long {
    if (b == 0L) cnTrap("division by zero")
    return a % b
}

/** `a ** b` on two `int`: exact, traps out of range and for a negative exponent. */
fun cnPowA(a: Long, b: Long): Long {
    if (b < 0) cnTrap("negative exponent")
    var base = a
    var e = b
    var r = 1L
    while (e > 0) {
        if (e and 1L == 1L) r = cnMulA(r, base)
        e = e shr 1
        if (e > 0) base = cnMulA(base, base)
    }
    return r
}

/** An `int` used as an index: the JVM index is 32 bits. A negative value fails the bounds check of the JVM. */
fun cnIdx(i: Long): Int {
    val k = i.toInt()
    if (k.toLong() != i) cnTrap("index out of range")
    return k
}

/** `float` to `int` after `Math.floor`, `Math.round`, `Math.trunc`, `Math.ceil`: traps on NaN and out of range. */
fun cnIntFromFloat(r: Double): Long {
    if (!(r >= -9007199254740991.0 && r <= 9007199254740991.0)) cnTrap("float out of int range")
    return r.toLong()
}
// endregion

// region: float-to-int
/**
 * `Math.round` of ECMAScript: the nearest whole number, a tie goes toward +infinity.
 * `kotlin.math.round` goes to the even neighbour (2.5 gives 2.0), so it cannot be used.
 */
fun cnRoundHalfUp(x: Double): Double {
    val f = Math.floor(x)
    return if (x - f >= 0.5) f + 1.0 else f
}
// endregion

// region: int-32
/** Design B: `a.div(b)` on 32 bits. The JVM throws for zero; minimum / -1 wraps there, so it needs this check. */
fun cnDivB(a: Int, b: Int): Int {
    if (a == Int.MIN_VALUE && b == -1) cnTrap("int overflow")
    return a / b
}
// endregion

// region: convert
/** `T(x)`: traps when the value does not fit (NUM3). Every source but u64 widens to a Long first. */
fun cnToI8(v: Long): Byte { if (v != v.toByte().toLong()) cnTrap("the value does not fit"); return v.toByte() }
fun cnToI16(v: Long): Short { if (v != v.toShort().toLong()) cnTrap("the value does not fit"); return v.toShort() }
fun cnToI32(v: Long): Int { if (v != v.toInt().toLong()) cnTrap("the value does not fit"); return v.toInt() }
fun cnToU8(v: Long): UByte { if (v < 0 || v > 255) cnTrap("the value does not fit"); return v.toUByte() }
fun cnToU16(v: Long): UShort { if (v < 0 || v > 65535) cnTrap("the value does not fit"); return v.toUShort() }
fun cnToU32(v: Long): UInt { if (v < 0 || v > 4294967295L) cnTrap("the value does not fit"); return v.toUInt() }
fun cnToU64(v: Long): ULong { if (v < 0) cnTrap("the value does not fit"); return v.toULong() }
fun cnToInt(v: Long): Long { if (v > CN_MAX_INT || v < -CN_MAX_INT) cnTrap("the value does not fit"); return v }
fun cnU64ToI64(v: ULong): Long { if (v.toLong() < 0) cnTrap("the value does not fit"); return v.toLong() }
// endregion

// region: float-text
/**
 * Text of a `float` by the ECMAScript `Number::toString` rules.
 * `Double.toString` of JDK 19 and later gives the shortest digits. This helper repairs two things:
 *   - the layout ("1.0E21", "1.0E-7", "100.0" are "1e+21", "1e-7", "100" in ECMAScript);
 *   - `Double.toString` never writes fewer than two digits: "4.9E-324" where one digit is enough ("5e-324").
 */
fun cnFloatText(x: Double): String {
    if (x != x) return "NaN"
    if (x == 0.0) return "0" // also -0
    val a = Math.abs(x)
    if (a == Double.POSITIVE_INFINITY) return if (x > 0) "Infinity" else "-Infinity"
    if (a < 9007199254740992.0 && a == Math.rint(a)) return x.toLong().toString() // a whole number below 2^53
    val j = if (cnOldDoubleText) cnShortestDigits(a) else a.toString()
    // Take the digits and the exponent out of "123.456", "0.00123" or "1.234E-7": the value is 0.d1..dk * 10^n.
    val d = CharArray(j.length)
    var k = 0
    var n = 0
    var point = false
    var p = 0
    while (p < j.length) {
        val c = j[p]
        if (c == 'E') { n += j.substring(p + 1).toInt(); break }
        if (c == '.') point = true
        else if (k == 0 && c == '0') { if (point) n-- } // a zero before the first digit
        else { d[k++] = c; if (!point) n++ }
        p++
    }
    while (k > 1 && d[k - 1] == '0') k--
    if (k == 2 && n < -300) { // perhaps one digit is enough (only values with few bits, next to zero)
        val exact = java.math.BigDecimal(a)
        var best: java.math.BigDecimal? = null
        var bestDigit = 0
        for (digit in (d[0] - '0')..(d[0] - '0' + 1)) {
            val c = java.math.BigDecimal(java.math.BigInteger.valueOf(digit.toLong()), 1 - n) // digit * 10^(n - 1)
            if (c.toDouble() != a) continue
            val dist = c.subtract(exact).abs()
            if (best == null || dist < best) { best = dist; bestDigit = digit }
        }
        if (best != null) {
            k = 1
            if (bestDigit == 10) { d[0] = '1'; n++ } else d[0] = '0' + bestDigit
        }
    }
    val sb = StringBuilder(k + 8)
    if (x < 0) sb.append('-')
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
    return sb.toString()
}
// endregion

// region: float-text-old-jdk
/**
 * JDK 18 and older (and Android runtimes with the same code) do not always give the shortest digits:
 * 2^-44 is "5.6843418860808015E-14" there, and "5.684341886080802E-14" from JDK 19 on.
 * This path finds the shortest digits with exact arithmetic. It is slow; a runtime for those platforms would port
 * a shortest-digits algorithm in its place.
 */
var cnOldDoubleText: Boolean = (5.684341886080802E-14).toString().length > 21

fun cnShortestDigits(a: Double): String {
    val exact = java.math.BigDecimal(a)
    for (p in 1..17) {
        val down = exact.round(java.math.MathContext(p, java.math.RoundingMode.DOWN))
        val up = exact.round(java.math.MathContext(p, java.math.RoundingMode.UP))
        val okDown = down.toDouble() == a
        val okUp = up.toDouble() == a
        if (!okDown && !okUp) continue
        // both read back: the closer one; at the same distance the one with the even last digit
        val side = if (okDown && okUp) exact.subtract(down).compareTo(up.subtract(exact)) else if (okDown) -1 else 1
        val pick = if (side < 0 || (side == 0 && !down.unscaledValue().testBit(0))) down else up
        val digits = pick.unscaledValue().toString()
        return "0." + digits + "E" + (digits.length - pick.scale()) // 0.ddd * 10^n
    }
    return a.toString()
}
// endregion

// region: parse
/** `int.parse(text)`: the grammar is `-?[0-9]+`. The whole text or none; none also outside the range of `int`. */
fun cnParseInt(text: String): Long? {
    val n = text.length
    var i = if (n > 0 && text[0] == '-') 1 else 0
    if (i == n) return null
    var v = 0L
    while (i < n) {
        val c = text[i] - '0'
        if (c < 0 || c > 9) return null
        v = v * 10 + c
        if (v > CN_MAX_INT) return null
        i++
    }
    return if (text[0] == '-') -v else v
}

/**
 * `float.parse(text)`: `-?[0-9]+(.[0-9]+)?([eE][+-]?[0-9]+)?`, or `NaN`, `Infinity`, `-Infinity`. The whole text or none.
 * The scan comes first: `Double.parseDouble` also accepts spaces around the text, "1f", "1d", "0x1p3", ".5", "5." and "+5".
 */
fun cnParseFloat(text: String): Double? {
    when (text) {
        "NaN" -> return Double.NaN
        "Infinity" -> return Double.POSITIVE_INFINITY
        "-Infinity" -> return Double.NEGATIVE_INFINITY
    }
    val n = text.length
    var i = if (n > 0 && text[0] == '-') 1 else 0
    var s = i
    while (i < n && text[i] in '0'..'9') i++
    if (i == s) return null
    if (i < n && text[i] == '.') {
        s = ++i
        while (i < n && text[i] in '0'..'9') i++
        if (i == s) return null
    }
    if (i < n && (text[i] == 'e' || text[i] == 'E')) {
        i++
        if (i < n && (text[i] == '+' || text[i] == '-')) i++
        s = i
        while (i < n && text[i] in '0'..'9') i++
        if (i == s) return null
    }
    return if (i == n) java.lang.Double.parseDouble(text) else null
}
// endregion

// region: string-scalars
/** STR2: positions and lengths count Unicode scalars. A JVM string counts UTF-16 code units.
 *  `codePointCount` answers at once for a Latin-1 string (the JDK stores it with one byte for each unit) and is a fast
 *  pass over another string. So the helpers count first and walk only what the count leaves. */
fun cnLength(s: String): Long = s.codePointCount(0, s.length).toLong()

/** The code-unit offset that is `k` scalars after the offset `from`; traps past the end.
 *  The `k` units after `from` hold `c` scalars, so `k - c` scalars are still to walk: none in text with no surrogate pair. */
fun cnAdvance(s: String, from: Int, k: Long): Int {
    val n = s.length
    if (k < 0 || k > n - from) cnTrap("index out of range")
    var o = from + k.toInt()
    val left = k.toInt() - s.codePointCount(from, o)
    // A pair that starts at `o - 1` and ends at `o` is one of the scalars counted: the walk goes on after it.
    if (o > from && o < n && Character.isLowSurrogate(s[o]) && Character.isHighSurrogate(s[o - 1])) o++
    if (left == 0) return o
    try { return s.offsetByCodePoints(o, left) } catch (e: IndexOutOfBoundsException) { cnTrap("index out of range") }
}

/** `s.at(i)`: the scalar at scalar position `i`, as its code point. */
fun cnAt(s: String, i: Long): Int {
    val o = cnAdvance(s, 0, i)
    if (o >= s.length) cnTrap("index out of range")
    return s.codePointAt(o)
}

/** `s.slice(a, b)` with scalar positions. */
fun cnSlice(s: String, a: Long, b: Long): String {
    if (a > b) cnTrap("index out of range")
    val start = cnAdvance(s, 0, a)
    return s.substring(start, cnAdvance(s, start, b - a))
}

/** `s.indexOf(t)`: the scalar position of the first match, or -1. */
fun cnIndexOf(s: String, t: String): Long {
    val u = s.indexOf(t)
    return if (u < 0) -1 else s.codePointCount(0, u).toLong()
}
// endregion
