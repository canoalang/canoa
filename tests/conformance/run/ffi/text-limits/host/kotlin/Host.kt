package conformance

fun isLimit(make: () -> String): Boolean = try {
    make()
    false
} catch (error: Throwable) {
    error is VirtualMachineError
}
