package conformance

import conformance.api.*

private fun told(result: Result<String, LoadError>): String = when (result) {
    is Result.Ok -> result.value
    is Result.Err -> when (val error = result.error) {
        is LoadError.NotFound -> "${error.missing.key}: ${error.missing.tried.joinToString("+")}"
        is LoadError.Denied -> "code ${error.code}"
        LoadError.Busy -> "is busy"
    }
}
fun calls(): String {
    val out = ArrayList<String>()
    for (key in listOf("a", "xy", "door", "")) {
        val result = load(key)
        out.add(told(result))
        if (result is Result.Err) out.add("${describe(result.error)}; ${cn_show_LoadError(result.error)}")
    }
    out.add(listOf(save("k"), save("")).joinToString(" ") { if (it is Result.Err) cn_show_Missing(it.error) else "saved" })
    out.add(listOf(check("abc"), check(""), check("abcd")).joinToString(" ") {
        when (it) {
            is Result.Ok -> it.value.toString()
            is Result.Err -> it.error.raw
        }
    })
    out.add(listOf(parse("7"), parse("x")).joinToString(" ") {
        when (it) {
            is Result.Ok -> it.value.toString()
            is Result.Err -> it.error.message
        }
    })
    val made = LoadError.NotFound(Missing("k", arrayListOf("here")))
    out.add(describe(made))
    out.add(settle(Result.Ok(3L)))
    out.add(settle(Result.Err(made)))
    val more = traced<Long, LoadError>(
        Result.Err(made), 5L, ::cnSame, ::cn_copy_LoadError, ::cn_show_LoadError, ::cn_inner_LoadError, ::CnLongList, { ArrayList() },
    )
    if (more is Result.Err) {
        (more.error.error as LoadError.NotFound).missing.tried.add("there")
        out.add("${more.error.at} ${describe(more.error.error)} ${describe(made)}")
    }
    out.add(settle(retry { Result.Ok(it) }))
    out.add(settle(retry { if (it == 1L) Result.Err(made) else Result.Ok(it) }))
    out.add(settle(retry { Result.Err(LoadError.Denied(it)) }))
    return out.joinToString("\n")
}
