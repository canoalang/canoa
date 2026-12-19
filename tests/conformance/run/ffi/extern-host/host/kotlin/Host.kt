package conformance

import conformance.main.Point

fun deviceName(): String = "device"
fun nextOf(value: Long): Long = value + 1
fun share(title: String, tags: List<String>): Boolean = title.isNotEmpty() && tags.isNotEmpty()
fun say(line: String) { println(line) }
fun find(text: String, by: Long): Long? = if (text.isEmpty()) null else by
fun note(text: String?): String? = text?.let { "$it." }
fun shift(point: Point, by: Long): String = "${point.label}${point.x + by}"
fun half(value: Double): Double = value / 2
fun initial(text: String): Int = text.codePointAt(0)
fun side(firstValue: Long): Long = firstValue + 1
fun large(): Long = 9007199254740992
