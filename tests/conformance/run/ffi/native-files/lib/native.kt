/* The package of this file is its own,
   package not.this.one */
@file:Suppress("unused")

package native.files // and not the one of `canoa.json`

class Counter {
    private var n = 0L

    fun add(): Long = ++n
}

fun twice(x: Long): Long = x * 2

fun half(x: Long): Long {
    require(x % 2 == 0L) { "odd" }
    return x / 2
}
