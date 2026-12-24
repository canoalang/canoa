package conformance

import conformance.api.*

fun calls(): String {
    val out = ArrayList<String>()
    val item = Item("a", arrayListOf("x"))
    val pair = twice(item, ::cn_copy_Item, { ArrayList() })
    pair[0].tags.add("y")
    val head = first(listOf(item), ::cn_copy_Item, { ArrayList() })!!
    head.name = "b"
    out.add(cn_show_Item(item))
    out.add(text(item, pair, ::cn_copy_Item, ::cn_show_Item, ::cn_inner_Item, { ArrayList() }))
    out.add(cn_show_Item(head))
    out.add("${first(listOf<Long>(), ::cnSame, ::CnLongList) == null}")
    val found = indexOf(listOf(item, head), Item("b", arrayListOf("x")), ::cn_copy_Item, ::cn_eq_Item, { ArrayList() })
    out.add("$found ${indexOf(listOf("p"), "q", ::cnSame, ::cnEqSame, { ArrayList() })}")
    val shape = Shape.Named("s")
    out.add("${indexOf<Shape>(listOf(Shape.Empty, shape), Shape.Named("s"), ::cn_copy_Shape, ::cn_eq_Shape, { ArrayList() })}")
    out.add(text<Shape>(shape, listOf(shape, Shape.Empty), ::cn_copy_Shape, ::cn_show_Shape, ::cn_inner_Shape, { ArrayList() }))
    out.add(count(listOf("k", "l", "k"), ::cnSame, ::cnEqSame, { ArrayList() }).entries.joinToString(" ") { "${it.key}${it.value}" })
    val number = largest(listOf(3L, 9L, 4L), 0L, ::cnSame, ::cnEqSame, ::cnCmpSame, ::CnLongList)
    out.add("$number ${largest(listOf("b", "a"), "", ::cnSame, ::cnEqSame, ::cnStrCompare, { ArrayList() })}")
    val float = largest(listOf(1.5, Double.NaN, 2.5), 0.5, ::cnSame, ::cnEqFloat, ::cnFloatCompare, { ArrayList() })
    out.add("$float ${largest(listOf(false, true), false, ::cnSame, ::cnEqSame, ::cnCmpSame, { ArrayList() })}")
    val wide = largest(listOf(3UL, 9UL), 4UL, ::cnSame, ::cnEqSame, ::cnCmpSame, { ArrayList() })
    out.add("$wide ${text('a'.code, listOf('b'.code), ::cnSame, ::cnShowChar, ::cnQuoteChar, { ArrayList() })}")
    out.add(largest(listOf(head, item), item, ::cn_copy_Item, ::cn_eq_Item, ::cn_cmp_Item, { ArrayList() }).name)
    out.add(text("s", listOf("t"), ::cnSame, ::cnSame, ::cnQuote, { ArrayList() }))
    val point = Point(1L, 2L)
    val others = listOf(CnTuple2(point, 5L), CnTuple2(Point(1L, 2L), 4L))
    out.add(
        both(
            point, 5L, others, ::cn_copy_Point, ::cnSame, ::cn_show_Point, ::cn_inner_Point, ::cn_eq_Point,
            ::cnEqSame, ::cnCmpSame, ::cnShowPlain, ::cnShowPlain, { ArrayList() }, { ArrayList() },
        )
    )
    out.add(mapped(listOf(1L, 2L), { "n$it" }, ::cnSame, ::cnSame, { ArrayList() }, { ArrayList() }).joinToString(" "))
    val box = boxed(item, null, ::cn_copy_Item, { ArrayList() })
    box.value.tags.add("z")
    out.add("${item.tags.size} ${unboxed(box, ::cn_copy_Item, ::cn_show_Item, ::cn_inner_Item, { ArrayList() })}")
    val at = indexOf(listOf(box), box, { cn_copy_Box(it, ::cn_copy_Item) }, { a, b -> cn_eq_Box(a, b, ::cn_eq_Item) }, { ArrayList() })
    out.add("$at")
    return out.joinToString("\n")
}
