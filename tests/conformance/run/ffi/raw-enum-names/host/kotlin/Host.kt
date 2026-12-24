package conformance

import conformance.main.*

fun listed(): String =
    "${field.all.joinToString { it.raw }} ${field.from("a") == field.field} ${all.all.joinToString { "${it.raw}" }} ${all.from(3L) == null} " +
        "${Same.all.joinToString { "${it.raw}" }} ${Same.from(2L) == Same.Same}"
