package conformance

import conformance.main.*

fun readRows(xs: List<Row>, n: Long): String = "${touch(n)}"
fun changeRows(xs: MutableList<Row>, n: Long): Long { xs.add(Row(n, mutableListOf())); xs[0].tags.add("host"); return touch(n) }
fun changeMap(m: MutableMap<String, MutableList<Long>>, n: Long) { m["host"] = mutableListOf(n); touch(n); m["host"]!!.add(n) }
fun changeNum(t: Long, n: Long): cn_holder_changeNum { val r = touch(n); return cn_holder_changeNum(r, t + 100) }
fun changeText(t: StringBuilder) { touch(1); t.append("!") }
fun eachRow(xs: List<Row>, f: (Row) -> Long): Long { var s = 0L; for (x in xs) s += f(x); return s }
fun boundary(): String {
  val r = Row(10, mutableListOf("r")); keepRow(r); r.tags.add("later")
  val l = list(); l[0].tags.add("mine"); l.add(r)
  val m = linkedMapOf("m" to mutableListOf(1L)); setIndex(m); m["m"]!!.add(2); m["n"] = mutableListOf()
  val o = mapOf(); o["m"]!!.add(3); o["q"] = mutableListOf()
  hook { xs -> xs.size + 1L }; hook { xs -> touch(7); xs[0] }
  val a = mutableListOf(1L); val c = addTo(a, 5)
  return "${l.size} ${o.size} ${m.size} $c ${a.size}"
}
fun give(m: Map<String, List<Long>>): MutableMap<String, MutableList<Long>> = m.entries.associateTo(linkedMapOf()) { it.key to it.value.toMutableList() }
