package conformance

fun broken(n: Long): Long {
    throw IllegalStateException("host failed $n")
}
