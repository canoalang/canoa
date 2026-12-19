package conformance

fun readSetting(key: String): String {
    require(key.isNotEmpty()) { "no such key" }
    return "<$key>"
}
fun readCount(key: String): Long = readSetting(key).length - 2L
fun save(key: String) { readSetting(key) }
fun lookupText(key: String): Long = readCount(key)
