package conformance

import conformance.main.cn_holder_take

fun push(xs: MutableList<Long>, value: Long) { xs.add(value) }
fun bump(n: Long): Long = n + 1
fun take(stock: Long, count: Long): cn_holder_take =
    if (stock < count) cn_holder_take(false, stock) else cn_holder_take(true, stock - count)
fun append(text: StringBuilder, part: String) { text.append(part) }
fun spoil(ids: MutableList<Long>) { ids[0] = 9007199254740992L }
