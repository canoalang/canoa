// The native tests of the Kotlin runtime (`cn_rt.kt`), run by the target test of `canoa_emit_kotlin`
// (`CANOA_TARGET_TESTS=1`). The fixtures come from the number lab (`labs/number-tower`):
// - `floattext.txt`: the IEEE bits and the text that Node's `Number.prototype.toString` gives, for the 285 chosen
//   values of the lab and 1,000 values of its generator (`tools/gen_cases.ts doubles`);
// - `edges.txt`: the edge cases of design A (`int`) and of the float operations of M1, with the kind of each trap.
//
//   check <floattext.txt> <edges.txt>   prints one line for each group of checks; status 1 when one fails
//   trap <name>                          runs a trap under the start function; the test reads its output
package cnrttest

import canoa.*
import java.io.File

private var failures = 0

private fun expectEq(what: String, got: Any?, want: Any?) {
    if (got != want) {
        failures++
        println("FAIL $what: got $got, want $want")
    }
}

private fun bits(s: String): Double = Double.fromBits(java.lang.Long.parseUnsignedLong(s, 16))

/** The lab writes every NaN as the quiet NaN of JavaScript. */
private fun hex(x: Double): String =
    if (x.isNaN()) "f:7ff8000000000000" else "f:" + java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')

/** The result of one call: its value, or the trap kind. */
private fun result(f: () -> String): String =
    try {
        f()
    } catch (e: CnTrap) {
        "trap: " + e.line.removePrefix("canoa: trap: ")
    }

private fun floatText(path: String): Int {
    val lines = File(path).readLines()
    for (line in lines) {
        val x = bits(line.substringBefore(' '))
        val want = line.substringAfter(' ')
        expectEq("text of $line", cnFloatText(x), want)
        val sb = StringBuilder("[")
        cnAppendFloat(sb, x)
        expectEq("append of $line", sb.toString(), "[$want")
    }
    return lines.size
}

private fun edge(op: String, a: List<String>): String {
    fun i(k: Int) = a[k].toLong()
    fun f(k: Int) = bits(a[k].removePrefix("f:"))
    return when (op) {
        "a.add" -> cnIntAdd(i(0), i(1)).toString()
        "a.sub" -> cnIntSub(i(0), i(1)).toString()
        "a.mul" -> cnIntMul(i(0), i(1)).toString()
        "a.neg" -> (-i(0)).toString()
        "a.div" -> cnIntDiv(i(0), i(1)).toString()
        "a.rem" -> cnIntRem(i(0), i(1)).toString()
        "a.pow" -> cnIntPow(i(0), i(1)).toString()
        "a.fdiv" -> hex(i(0).toDouble() / i(1).toDouble())
        "a.floor" -> cnIntFromFloat(Math.floor(f(0))).toString()
        "a.ceil" -> cnIntFromFloat(Math.ceil(f(0))).toString()
        "a.trunc" -> cnIntFromFloat(f(0)).toString()
        "a.round" -> cnIntFromFloat(cnRoundHalfUp(f(0))).toString()
        "a.text" -> "\"" + StringBuilder().append(i(0)) + "\""
        "tofloat" -> hex(a[1].toLong().toDouble())
        "f.rem" -> hex(f(0) % f(1))
        else -> error("unknown operation $op")
    }
}

private fun edges(path: String): Int {
    val lines = File(path).readLines()
    for (line in lines) {
        val (case, want) = line.split(" => ")
        val parts = case.split(' ')
        expectEq(case, result { edge(parts[0], parts.drop(1)) }, want)
    }
    return lines.size
}

/** The index functions of section 3.3.7, which the lab did not run. */
private fun indexes(): Int {
    val cases = listOf(
        result { cnIdxCheckedAdd(CN_MAX_INT, 0L).toString() } to "9007199254740991",
        result { cnIdxCheckedAdd(CN_MAX_INT, 1L).toString() } to "trap: index out of range",
        result { cnIdxCheckedAdd(-CN_MAX_INT, -1L).toString() } to "trap: index out of range",
        result { cnIdxCheckedMul(94906265L, 94906265L).toString() } to "9007199136250225",
        result { cnIdxCheckedMul(94906266L, 94906266L).toString() } to "trap: index out of range",
        result { cnIdxCheckedMul(1L shl 53, 1L shl 12).toString() } to "trap: index out of range",
        result { cnIdxMul(46341L, 46341L).toString() } to "2147483648",
        result { cnIdxMul(46340L, 46340L).toString() } to "2147395600",
        result { cnIdxMul(1L shl 53, 1L shl 9).toString() } to "2147483648",
        result { cnIdxMul(1L shl 53, 1L shl 12).toString() } to "2147483648",
        result { cnIdxMul(CN_MAX_INT, 0L).toString() } to "0",
        result { cnIndex(1L, 2).toString() } to "1",
        result { cnIndex(2L, 2).toString() } to "trap: index out of range",
        result { cnIndex(-1L, 2).toString() } to "trap: index out of range",
        result { cnIndex((1L shl 32) + 1L, 2).toString() } to "trap: index out of range",
        result { cnIntMul(1L shl 53, 1L shl 12).toString() } to "trap: integer overflow",
        result { cnIntIn(CN_MAX_INT).toString() } to "9007199254740991",
        result { cnIntIn(-CN_MAX_INT - 1L).toString() } to "trap: conversion out of range",
    )
    cases.forEachIndexed { k, (got, want) -> expectEq("index case $k", got, want) }
    return cases.size
}

/** The order of strings (STR5) and the table of numbers-and-text, section 8.5. */
private fun strings(): Int {
    val cases = listOf(
        Triple("", "", 0L),
        Triple("", "a", -1L),
        Triple("ab", "abc", -1L),
        Triple("abc", "ab", 1L),
        Triple("Z", "a", -1L),
        Triple("é", "é", 1L),
        Triple("～", "😀", -1L),
        Triple("😀", "～", 1L),
        Triple("", "𐀀", -1L),
        Triple("😀", "😁", -1L),
        Triple("퟿", "", -1L),
    )
    for ((a, b, want) in cases) expectEq("compare ${a.toList()} ${b.toList()}", cnStrCompare(a, b), want)
    return cases.size
}

/** The four states of a lazy cell (execution, section 4.2). */
private fun cells(): Int {
    var runs = 0
    val plain = CnCell("plain") {
        runs++
        7L
    }
    expectEq("first use", plain.use().value, 7L)
    plain.use().value = 8L
    expectEq("write and read", plain.use().value, 8L)
    expectEq("one run", runs, 1)
    lateinit var self: CnCell<Long>
    self = CnCell("self") { self.use().value + 1L }
    expectEq("cycle", result { self.use().value.toString() }, "trap: self is used while it is being initialized")
    expectEq("failed", result { self.use().value.toString() }, "trap: initializer of self failed")
    val failing = CnCell<Long>("failing") { cnIntAdd(CN_MAX_INT, 1L) }
    expectEq("trap in the initializer", result { failing.use().value.toString() }, "trap: integer overflow")
    expectEq("after the trap", result { failing.use().value.toString() }, "trap: initializer of failing failed")
    var otherThread = ""
    val thread = Thread { otherThread = result { plain.use().value.toString() } }
    thread.start()
    thread.join()
    expectEq("initialized read on another thread", otherThread, "trap: wrong thread")
    val bare = Thread { otherThread = result { cnThread().toString() } }
    bare.start()
    bare.join()
    expectEq("a plain let on another thread", otherThread, "trap: wrong thread")
    val unchecked = CnCell("unchecked", false) { 9L }
    expectEq("unchecked initialization", unchecked.use().value, 9L)
    val uncheckedThread = Thread { otherThread = result { unchecked.use().value.toString() } }
    uncheckedThread.start()
    uncheckedThread.join()
    expectEq("release has no debug thread guard", otherThread, "9")
    return 10
}

/** `print` without the start function writes through, and `cnAssert` traps only on false. */
private fun printing(): Int {
    val saved = System.out
    val bytes = java.io.ByteArrayOutputStream()
    System.setOut(java.io.PrintStream(bytes))
    val first: String
    val partial: String
    val after: Int
    try {
        cnPrint { cn_o -> cn_o.append("aé😀") }
        first = bytes.toString(Charsets.UTF_8)
        partial = result {
            cnPrint { cn_o ->
                cn_o.append("x")
                cnTrap("in the argument")
            }
            "printed"
        }
        after = bytes.size()
    } finally {
        System.setOut(saved)
    }
    expectEq("print writes through", first, "aé😀\n")
    expectEq("a trap in the argument", partial, "trap: in the argument")
    expectEq("no part of the line", after, 8)
    expectEq("assert true", result { cnAssert(true, "m"); "ok" }, "ok")
    expectEq("assert false", result { cnAssert(false, "m"); "ok" }, "trap: assertion failed")
    expectEq("assert without message", result { cnAssert(false); "ok" }, "trap: assertion failed")
    return 6
}

private fun arrays(): Int {
    val cases = listOf(
        result { cnIndex(0L, 3).toString() } to "0",
        result { cnIndex(2L, 3).toString() } to "2",
        result { cnIndex(-1L, 3).toString() } to "trap: index out of range",
        result { cnIndex(3L, 3).toString() } to "trap: index out of range",
        result { cnIndex(4294967296L, 3).toString() } to "trap: index out of range",
        result { cnIndex(-9007199254740991L, 3).toString() } to "trap: index out of range",
        result { cnIndex(9007199254740991L, 3).toString() } to "trap: index out of range",
        result { cnIndex(0, 0).toString() } to "trap: index out of range",
        result { cnIndex(-1, 3).toString() } to "trap: index out of range",
        result { cnIndex(2, 3).toString() } to "2",
        result { cnIndex(3, 3).toString() } to "trap: index out of range",
        cnGrow(8).toString() to "16",
        cnGrow(1073741823).toString() to "2147483646",
        cnGrow(1073741824).toString() to "2147483647",
        cnGrow(Int.MAX_VALUE - 1).toString() to "2147483647",
    )
    for ((got, want) in cases) expectEq("array boundary", got, want)
    return cases.size
}

/** The list classes of the speed form (targets/kotlin.md, section 12.5). */
private fun lists(): Int {
    val longs = CnLongList.lit(1L, 2L)
    for (k in 3L..20L) longs.push(k)
    longs.setAt(0, 7L)
    longs.add(1, 9L)
    val boxed = mutableListOf(1.5, 2.5)
    val doubles = CnDoubleList.of(boxed)
    boxed[0] = 4.0
    val copied = CnDoubleList(doubles)
    copied.setAt(1, 0.5)
    val cases = listOf(
        longs.size.toString() to "21",
        longs.getAt(0).toString() to "7",
        longs[1].toString() to "9",
        longs.removeAt(1).toString() to "9",
        longs.joinToString(",") to (listOf(7L) + (2L..20L)).joinToString(","),
        (CnLongList.of(longs) === longs).toString() to "true",
        (longs == (listOf(7L) + (2L..20L))).toString() to "true",
        doubles.joinToString(",") to "1.5,2.5",
        copied.joinToString(",") to "1.5,0.5",
        doubles.getAt(1).toString() to "2.5",
        CnDoubleList().size.toString() to "0",
        result { longs[21].toString() } to "trap: index out of range",
        result { longs[-1].toString() } to "trap: index out of range",
        result { longs.set(20, 1L).toString() } to "trap: index out of range",
        result { longs.add(22, 1L).toString() } to "trap: index out of range",
        result { CnDoubleList().removeAt(0).toString() } to "trap: index out of range",
    )
    for ((got, want) in cases) expectEq("list class", got, want)
    return cases.size
}

private fun arrayRanges(): Int {
    val bounds = listOf(-9007199254740991L, -5L, -4L, -1L, 0L, 2L, 4L, 9007199254740991L)
    val source = mutableListOf(1, 2, 3, 4)
    for (start in bounds) {
        for (end in bounds) {
            val first = (if (start < 0L) 4L + start else start).coerceIn(0L, 4L).toInt()
            val last = (if (end < 0L) 4L + end else end).coerceIn(0L, 4L).toInt()
            expectEq("slice bounds", cnArrSlice(source, start, end), source.drop(first).take(maxOf(0, last - first)))
            val count = end.coerceIn(0L, (4 - first).toLong()).toInt()
            val values = source.toMutableList()
            val removed = cnArrSplice(values, start, end, mutableListOf(8, 9))
            expectEq("splice removed", removed, source.drop(first).take(count))
            expectEq("splice remaining", values, source.take(first) + listOf(8, 9) + source.drop(first + count))
        }
    }
    val copied = cnArrSlice(source, 0L, 9007199254740991L)
    copied[0] = 9
    expectEq("slice independent container", source, listOf(1, 2, 3, 4))
    expectEq("empty slice", cnArrSlice(mutableListOf<Int>(), -1L, 1L), emptyList<Int>())
    val aliased = mutableListOf(1, 2, 3)
    expectEq("splice alias removed", cnArrSplice(aliased, 1L, 1L, aliased), listOf(2))
    expectEq("splice alias remaining", aliased, listOf(1, 1, 2, 3, 3))
    val empty = mutableListOf<Int?>()
    expectEq("splice empty", cnArrSplice(empty, -1L, 9007199254740991L, mutableListOf(null, 7)), emptyList<Int?>())
    expectEq("splice no-op", cnArrSplice(empty, 0L, -1L, mutableListOf()), emptyList<Int?>())
    expectEq("splice remove all", cnArrSplice(empty, 0L, 9007199254740991L, mutableListOf()), listOf(null, 7))
    expectEq("splice emptied", empty, emptyList<Int?>())
    val full = object : AbstractMutableList<Int>() {
        override val size: Int get() = Int.MAX_VALUE
        override fun get(index: Int): Int = error("size check must precede reading")
        override fun set(index: Int, element: Int): Int = error("size check must precede mutation")
        override fun add(index: Int, element: Int) = error("size check must precede mutation")
        override fun removeAt(index: Int): Int = error("size check must precede mutation")
    }
    val joined = cnArrConcat(source, mutableListOf(mutableListOf(), source))
    expectEq("concat ordered", joined, listOf(1, 2, 3, 4, 1, 2, 3, 4))
    joined[0] = 9
    expectEq("concat independent container", source, listOf(1, 2, 3, 4))
    expectEq("concat empty", cnArrConcat(mutableListOf<Int>(), mutableListOf()), emptyList<Int>())
    var concatLimited = false
    try {
        cnArrConcat(full, mutableListOf(mutableListOf(1)))
    } catch (error: OutOfMemoryError) {
        concatLimited = error.message == "canoa: array size limit"
    }
    expectEq("concat size before access", concatLimited, true)
    var limited = false
    try {
        cnArrSplice(full, 0L, 1L, mutableListOf(1, 2))
    } catch (error: OutOfMemoryError) {
        limited = error.message == "canoa: array size limit"
    }
    expectEq("splice size before access", limited, true)
    return 205
}

private fun filledArrays(): Int {
    var copies = 0
    val source = mutableListOf(1)
    val values = cnArrFilled(3L, source) { copies++; it.toMutableList() }
    expectEq("filled copy count", copies, 3)
    values[0].add(2)
    expectEq("filled source independent", source, listOf(1))
    expectEq("filled second independent", values[1], listOf(1))
    expectEq("filled third independent", values[2], listOf(1))
    copies = 0
    expectEq("filled empty", cnArrFilled(0L, source) { copies++; it.toMutableList() }, emptyList<Int>())
    expectEq("empty has no copies", copies, 0)
    for (count in listOf(-1L, -9007199254740991L)) {
        expectEq("filled negative", result { cnArrFilled(count, source) { copies++; it.toMutableList() }; "ok" }, "trap: invalid argument")
    }
    expectEq("negative has no copies", copies, 0)
    for (count in listOf(2147483648L, 9007199254740991L)) {
        var limited = false
        try {
            cnArrFilled(count, source) { copies++; it.toMutableList() }
        } catch (error: OutOfMemoryError) {
            limited = error.message == "canoa: array size limit"
        }
        expectEq("filled size limit", limited, true)
    }
    expectEq("limit has no copies", copies, 0)
    expectEq("filled optional", cnArrFilled(2L, null as Long?) { it }, listOf(null, null))
    expectEq("filled plain", cnArrFilled(3L, 7L) { it }, listOf(7L, 7L, 7L))
    return 14
}

private fun arguments(): Int {
    val cases = listOf(
        "" to "",
        "plain café" to "plain café",
        "\uD800\uDC00" to "\uD800\uDC00",
        "\uDBFF\uDFFF" to "\uDBFF\uDFFF",
        "a\uD800b" to "a\uFFFDb",
        "a\uDC00b" to "a\uFFFDb",
        "\uD800" to "\uFFFD",
        "\uDC00" to "\uFFFD",
        "\uD800\uD800" to "\uFFFD\uFFFD",
        "\uDC00\uDC00" to "\uFFFD\uFFFD",
        "\uD800\uD800\uDC00" to "\uFFFD\uD800\uDC00",
        "\uDC00\uD800\uDC00" to "\uFFFD\uD800\uDC00"
    )
    for ((value, expected) in cases) expectEq("well formed", cnWellFormed(value), expected)
    val valid = "a\uD800\uDC00z"
    expectEq("valid string identity", cnWellFormed(valid) === valid, true)
    expectEq("library args empty", cnArgs(), emptyList<String>())
    val host = arrayOf("a\uD800b", "\uD800\uDC00", "")
    val status = cnStart(host) {
        host[0] = "host changed"
        val first = cnArgs()
        expectEq("normalized args snapshot", first, listOf("a\uFFFDb", "\uD800\uDC00", ""))
        first[0] = "local changed"
        first.add("extra")
        expectEq("argument list copy", cnArgs(), listOf("a\uFFFDb", "\uD800\uDC00", ""))
        0L
    }
    expectEq("args start status", status, 0)
    return cases.size + 5
}

private fun check(floatPath: String, edgePath: String) {
    for ((name, message, text) in listOf(Triple("", "", ""), Triple("Name", "", "Name"), Triple("", "message", "message"), Triple("Name", "message", "Name: message"))) {
        val value = CnError(name, message)
        expectEq("error display", cnShowError(value), text)
        expectEq("error equality", cnErrorEq(value, CnError(name, message)), true)
    }
    expectEq("error name scalars", cnErrorEq(CnError("é", "same"), CnError("e\u0301", "same")), false)
    expectEq("error message scalars", cnErrorEq(CnError("same", "é"), CnError("same", "e\u0301")), false)
    println("ok float text ${floatText(floatPath)} with exact digits $cnExactDigits")
    println("ok edges ${edges(edgePath)}")
    println("ok indexes ${indexes()}")
    println("ok arrays ${arrays()}")
    println("ok array ranges ${arrayRanges()}")
    println("ok lists ${lists()}")
    println("ok filled arrays ${filledArrays()}")
    println("ok strings ${strings()}")
    println("ok cells ${cells()}")
    println("ok printing ${printing()}")
    println("ok arguments ${arguments()}")
    if (failures > 0) {
        println("$failures failures")
        System.exit(1)
    }
}

/** Each run prints `before` and then traps or ends; the target test compares the output, the first line of standard error and the status. */
private fun trap(name: String): Int =
    cnStart(emptyArray()) {
        cnPrint { cn_o -> cn_o.append("before") }
        when (name) {
            "overflow" -> cnIntAdd(CN_MAX_INT, 1L)
            "division" -> cnIntDiv(1L, 0L)
            "rem" -> cnIntRem(1L, 0L)
            "exponent" -> cnIntPow(2L, -1L)
            "conversion" -> cnIntFromFloat(Double.NaN)
            "index" -> cnIndex(Long.MAX_VALUE, 1).toLong()
            "assert" -> {
                cnAssert(false, "not written")
                0L
            }
            "message" -> cnTrap("custom message\nsecond line")
            "status" -> 256L
            "negative" -> -1L
            "exit" -> 3L
            "foreign" -> throw IllegalStateException("not a trap")
            "limit" -> throw StackOverflowError()
            "array-index" -> cnIndex(-1L, 1).toLong()
            "array-limit" -> cnGrow(Int.MAX_VALUE).toLong()
            "array-filled-negative" -> { cnArrFilled(-1L, 1L) { it }; 0L }
            "array-filled-limit" -> {
                cnArrFilled(2147483648L, 1L) { cnPrint { out -> out.append("copied") }; it }
                0L
            }
            "big" -> {
                // More than the buffer: earlier lines first, then the big line at once, then a trap.
                val big = "x".repeat(70000)
                cnPrint { cn_o -> cn_o.append(big) }
                cnPrint { cn_o -> cn_o.append("after") }
                cnTrap("late")
            }
            else -> error("unknown trap $name")
        }
    }

fun main(args: Array<String>) {
    when (args[0]) {
        "check" -> check(args[1], args[2])
        "trap" -> System.exit(trap(args[1]))
        else -> error("unknown mode ${args[0]}")
    }
}
