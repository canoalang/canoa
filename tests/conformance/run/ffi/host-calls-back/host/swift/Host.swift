@MainActor func readRows(_ xs: [Row], _ n: Int) -> String { "\(touch(n))" }
@MainActor func changeRows(_ xs: inout [Row], _ n: Int) -> Int { xs.append(Row(id: n, tags: [])); xs[0].tags.append("host"); return touch(n) }
@MainActor func changeMap(_ m: inout CnMap<String, [Int]>, _ n: Int) { m.cnSet("host", [n]); _ = touch(n); m.cnSet("host", [n, n]) }
@MainActor func changeNum(_ t: inout Int, _ n: Int) -> Int { let r = touch(n); t += 100; return r }
@MainActor func changeText(_ t: inout String) { _ = touch(1); t += "!" }
@MainActor func eachRow(_ xs: [Row], _ f: @escaping @MainActor (Row) -> Int) -> Int { var s = 0; for x in xs { s += f(x) }; return s }
@MainActor func boundary() -> String {
  var r = Row(id: 10, tags: ["r"]); keepRow(r); r.tags.append("later")
  var l = list(); l[0].tags.append("mine"); l.append(r)
  var m = CnMap<String, [Int]>(); m.cnSet("m", [1]); setIndex(m); m.cnSet("m", [1, 2]); m.cnSet("n", [])
  var o = mapOf(); o.cnSet("q", [])
  hook({ xs in xs.count + 1 }); hook({ xs in _ = touch(7); return xs[0] })
  var a = [1]; let c = addTo(&a, 5)
  return "\(l.count) \(o.cnSize) \(m.cnSize) \(c) \(a.count)"
}
func give(_ m: CnMap<String, [Int]>) -> CnMap<String, [Int]> { m }
