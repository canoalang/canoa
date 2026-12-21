// Lab L9: the runtime of Canoa (`crates/canoa_emit_kotlin/runtime/cn_rt.kt`, package `canoa`) on a JVM and on Android.
//   info                               what runs this program
//   floats <floats.txt> <out> [old]    the text of each float, one on each line; `old` forces the routine for a JDK older than 19
//   tables <tables.txt> <out>          the result of each case of the tables of NUM5, NUM6 and STR3
// The text of an output is ASCII (see `cases.mjs`), so the bytes do not depend on the default charset of the system.
package labprobe

import canoa.*
import java.io.File
import java.security.MessageDigest

private fun bits(s: String): Double = Double.fromBits(java.lang.Long.parseUnsignedLong(s, 16))

/** The one NaN that a runtime may write. */
private fun hex(x: Double): String = if (x.isNaN()) "7ff8000000000000" else java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')

private fun esc(s: String): String {
    val out = StringBuilder()
    var i = 0
    while (i < s.length) {
        val p = s.codePointAt(i)
        i += Character.charCount(p)
        when {
            p == '\\'.code -> out.append("\\\\")
            p in 0x20..0x7e && p != '"'.code -> out.append(p.toChar())
            else -> out.append("\\u{").append(Integer.toHexString(p)).append('}')
        }
    }
    return out.toString()
}

private fun unesc(s: String): String {
    val out = StringBuilder()
    var i = 0
    while (i < s.length) {
        if (s[i] != '\\') {
            out.append(s[i++])
        } else if (s[i + 1] == '\\') {
            out.append('\\')
            i += 2
        } else {
            val end = s.indexOf('}', i)
            out.appendCodePoint(s.substring(i + 3, end).toInt(16))
            i = end + 1
        }
    }
    return out.toString()
}

private fun list(values: List<String>): String = values.joinToString(",", "[", "]") { "\"" + it + "\"" }

private fun result(f: () -> String): String =
    try {
        f()
    } catch (e: CnTrap) {
        "trap: " + e.line.removePrefix("canoa: trap: ")
    }

private fun case(f: List<String>): String = when (f[0]) {
    "float.text" -> cnFloatText(bits(f[1]))
    "int.parse" -> cnParseInt(unesc(f[1]))?.toString() ?: "none"
    "float.parse" -> cnParseFloat(unesc(f[1]))?.let(::hex) ?: "none"
    "toFixed" -> cnToFixed(bits(f[1]), f[2].toLong())
    "includes" -> unesc(f[1]).contains(unesc(f[2])).toString()
    "startsWith" -> unesc(f[1]).startsWith(unesc(f[2])).toString()
    "endsWith" -> unesc(f[1]).endsWith(unesc(f[2])).toString()
    "split" -> list(cnStrSplit(unesc(f[1]), unesc(f[2])))
    "trim" -> cnStrTrim(unesc(f[1]))
    "trimStart" -> cnStrTrimStart(unesc(f[1]))
    "trimEnd" -> cnStrTrimEnd(unesc(f[1]))
    "upper" -> unesc(f[1]).uppercase()
    "lower" -> unesc(f[1]).lowercase()
    "count" -> cnStrCount(unesc(f[1])).toString()
    "replaceAll" -> cnStrReplaceAll(unesc(f[1]), unesc(f[2]), unesc(f[3]))
    "padStart" -> cnStrPadStart(unesc(f[1]), f[2].toLong(), unesc(f[3]))
    "padEnd" -> cnStrPadEnd(unesc(f[1]), f[2].toLong(), unesc(f[3]))
    "repeat" -> cnStrRepeat(unesc(f[1]), f[2].toLong())
    "join" -> cnJoin(f[1].split('\u0001').filter { it.isNotEmpty() || f[1].isNotEmpty() }.map(::unesc), unesc(f[2]))
    else -> error("unknown case ${f[0]}")
}

private fun sha256(file: File): String =
    MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }

private fun info() {
    fun prop(name: String) = System.getProperty(name) ?: "?"
    println("java.vm.name=${prop("java.vm.name")} java.vm.version=${prop("java.vm.version")} java.version=${prop("java.version")} os.arch=${prop("os.arch")}")
    runCatching {
        val v = Class.forName("android.os.Build\$VERSION")
        val build = Class.forName("android.os.Build")
        println("android release=${v.getField("RELEASE").get(null)} sdk=${v.getField("SDK_INT").get(null)} sdk_full=${runCatching { v.getField("SDK_INT_FULL").get(null) }.getOrNull()} " +
            "model=${build.getField("MODEL").get(null)} cpu_abi=${build.getField("SUPPORTED_ABIS").get(null).let { (it as Array<*>).joinToString() }}")
    }
    println("cnOldDoubleText=$cnOldDoubleText Double.toString(5.684341886080802E-14)=${(5.684341886080802E-14)}")
    println("Double.toString(2.0E-3)=${2.0E-3} Double.toString(1.0E23)=${1.0E23} Double.toString(2.0E-323)=${2.0E-323}")
}

private fun floats(input: File, output: File, old: Boolean) {
    if (old) cnOldDoubleText = true
    val lines = input.readLines()
    val start = System.nanoTime()
    val sb = StringBuilder(lines.size * 24)
    for (line in lines) {
        cnAppendFloat(sb, bits(line))
        sb.append('\n')
    }
    val ms = (System.nanoTime() - start) / 1_000_000
    output.writeText(sb.toString())
    println("floats ${lines.size} old=$old cnOldDoubleText=$cnOldDoubleText ${ms} ms sha256=${sha256(output)}")
}

private fun tables(input: File, output: File) {
    val lines = input.readLines()
    val sb = StringBuilder()
    for (line in lines) {
        val f = line.split('\t')
        sb.append(esc(result { case(f) })).append('\n')
    }
    output.writeText(sb.toString())
    println("tables ${lines.size} cases sha256=${sha256(output)}")
}

fun main(args: Array<String>) {
    when (args[0]) {
        "info" -> info()
        "floats" -> floats(File(args[1]), File(args[2]), args.getOrNull(3) == "old")
        "tables" -> tables(File(args[1]), File(args[2]))
        else -> error("usage: info | floats <in> <out> [old] | tables <in> <out>")
    }
}
