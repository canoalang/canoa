package conformance

fun readSetting(key: String): String {
    if (key == "theme") return "dark"
    throw IllegalStateException("no such key")
}
