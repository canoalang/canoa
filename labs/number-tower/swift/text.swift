// Text lab, Swift target: string operations by scalar position (STR2), the representation of `char` (STR1),
// what the native string functions answer (STR3), and the builder forms for one page of 1,000 rows (STR4).
//   swiftc -parse-as-library -O -wmo swift/rt.swift swift/text.swift -o <build dir>/swift/text
//   text facts | text ops | text page
import Glibc

@_optimize(none) func opaque<T>(_ x: T) -> T { x }
func nowNanos() -> Double {
    var ts = timespec()
    clock_gettime(CLOCK_MONOTONIC, &ts)
    return Double(ts.tv_sec) * 1e9 + Double(ts.tv_nsec)
}
func fixed2(_ x: Double) -> String {
    let v = Int((x * 100).rounded())
    return "\(v / 100)." + (v % 100 < 10 ? "0" : "") + "\(v % 100)"
}
func envInt(_ name: String, _ d: Int) -> Int {
    guard let p = getenv(name), let v = Int(String(cString: p)) else { return d }
    return v
}

struct H {
    var samples = envInt("CN_SAMPLES", 15)
    var sampleNanos = Double(envInt("CN_SAMPLE_MS", 300)) * 1e6
    var warmNanos = Double(envInt("CN_WARM_MS", 200)) * 1e6
    /// `f` does `per` operations and returns a checksum. Prints the best and the median time of one operation, in ns.
    func bench(_ kernel: String, _ variant: String, _ per: Int, _ f: () -> UInt64) {
        let check = f()
        let t0 = nowNanos()
        while nowNanos() - t0 < warmNanos { precondition(f() == check) }
        var times: [Double] = []
        let s0 = nowNanos()
        while times.count < samples || (nowNanos() - s0 < sampleNanos && times.count < 5000) {
            let t = nowNanos()
            let r = f()
            times.append(nowNanos() - t)
            precondition(r == check)
        }
        times.sort()
        print("RESULT\tswift\t\(kernel)\t\(variant)\t\(fixed2(times[0] / Double(per)))\t\(fixed2(times[times.count / 2] / Double(per)))\t\(check)")
    }
}

// ---------------------------------------------------------------- data (the same on every target)
struct Lcg {
    var s: UInt32
    mutating func next() -> UInt32 {
        s = s &* 1664525 &+ 1013904223
        return s >> 8
    }
}
func asciiChar(_ r0: UInt32) -> Unicode.Scalar {
    let r = r0 % 64
    return Unicode.Scalar(UInt8(r < 26 ? 97 + r : r < 52 ? 65 + r - 26 : r < 62 ? 48 + r - 52 : 32))
}
func makeText(_ g: inout Lcg, _ n: Int, _ mixed: Bool) -> String {
    var u = String.UnicodeScalarView()
    for _ in 0..<n {
        let kind = mixed ? g.next() % 16 : 15
        let r = g.next()
        switch kind {
        case 0: u.append(Unicode.Scalar(0x1F600 + r % 80)!)
        case 1: u.append(Unicode.Scalar(0x4E00 + r % 1024)!)
        case 2: u.append(Unicode.Scalar(0xE0 + r % 32)!)
        default: u.append(asciiChar(r))
        }
    }
    return String(u)
}

// ---------------------------------------------------------------- STR2: operations by scalar position
func nativeIndex(_ t: String, _ p: Int) -> String.Index { t.utf8.index(t.utf8.startIndex, offsetBy: p) }

func ops(_ h: H) {
    var g = Lcg(s: 777)
    for (label, mixed) in [("ascii", false), ("non-BMP", true)] {
        for n in [64, 65536] {
            let texts = (0..<(n == 64 ? 16 : 1)).map { _ in makeText(&g, n, mixed) }
            let pos = n == 64 ? (0..<8).map { $0 * 8 } : (0..<64).map { ($0 * 1021 + 17) % (n - 16) }
            let needles = texts.map { String(cnSlice($0, n - 16, n - 8)) }
            var per = texts.count * pos.count
            func k(_ op: String) -> String { "\(op) \(label) \(n)" }
            h.bench(k("length"), "scalars", per) { var s: UInt64 = 0; for t in texts { for _ in pos { s &+= UInt64(cnLength(opaque(t))) } }; return s }
            h.bench(k("length"), "scalars, standard library: unicodeScalars.count", per) { var s: UInt64 = 0; for t in texts { for _ in pos { s &+= UInt64(opaque(t).unicodeScalars.count) } }; return s }
            h.bench(k("length"), "native: utf8.count", per) { var s: UInt64 = 0; for t in texts { for _ in pos { s &+= UInt64(opaque(t).utf8.count) } }; return s }
            h.bench(k("length"), "native: count (grapheme clusters)", per) { var s: UInt64 = 0; for t in texts { for _ in pos { s &+= UInt64(opaque(t).count) } }; return s }
            h.bench(k("at"), "scalars", per) { var s: UInt64 = 0; for t in texts { for p in pos { s &+= UInt64(cnAt(opaque(t), p).value) } }; return s }
            h.bench(k("at"), "scalars, standard library: unicodeScalars.index(offsetBy:)", per) {
                var s: UInt64 = 0
                for t in texts { for p in pos { let v = opaque(t).unicodeScalars; s &+= UInt64(v[v.index(v.startIndex, offsetBy: p)].value) } }
                return s
            }
            h.bench(k("at"), "native", per) { var s: UInt64 = 0; for t in texts { for p in pos { let u = opaque(t); s &+= UInt64(u.utf8[nativeIndex(u, p)]) } }; return s }
            h.bench(k("slice"), "scalars", per) { var s: UInt64 = 0; for t in texts { for p in pos { s &+= UInt64(opaque(cnSlice(opaque(t), p, p + 8)).unicodeScalars.first!.value) } }; return s }
            h.bench(k("slice"), "native", per) { var s: UInt64 = 0; for t in texts { for p in pos { let u = opaque(t); s &+= UInt64(opaque(u[nativeIndex(u, p)..<nativeIndex(u, p + 8)]).utf8.first!) } }; return s }
            h.bench(k("indexOf"), "scalars", per) { var s: UInt64 = 0; for (t, nd) in zip(texts, needles) { for _ in pos { s &+= UInt64(cnIndexOf(opaque(t), nd)) } }; return s }
            h.bench(k("indexOf"), "native", per) { var s: UInt64 = 0; for (t, nd) in zip(texts, needles) { for _ in pos { s &+= UInt64(cnFind(opaque(t), nd)) } }; return s }
            per = texts.count
            h.bench(k("iterate"), "scalars: for c in s.unicodeScalars", per) { var s: UInt64 = 0; for t in texts { for c in opaque(t).unicodeScalars { s &+= UInt64(c.value) } }; return s }
            h.bench(k("iterate"), "native: utf8", per) { var s: UInt64 = 0; for t in texts { for c in opaque(t).utf8 { s &+= UInt64(c) } }; return s }
            h.bench(k("iterate"), "native: for c in s (grapheme clusters)", per) { var s: UInt64 = 0; for t in texts { for c in opaque(t) { s &+= UInt64(c.unicodeScalars.first!.value) } }; return s }
            h.bench(k("chars()"), "scalars: [Unicode.Scalar]", per) { var s: UInt64 = 0; for t in texts { let v = Array(opaque(t).unicodeScalars); s &+= UInt64(v.count) &+ UInt64(v[v.count - 1].value) }; return s }
            h.bench(k("chars()"), "native: [UInt8]", per) { var s: UInt64 = 0; for t in texts { let v = Array(opaque(t).utf8); s &+= UInt64(v.count) &+ UInt64(v[v.count - 1]) }; return s }
            if n == 65536 {
                // The loop that a TypeScript developer writes: `for (let i = 0; i < s.length; i++) use(s.at(i))`.
                for m in [4096, 16384] {
                    let t = String(cnSlice(texts[0], 0, m))
                    h.bench("index loop \(label) \(m)", "scalars: at(i) for each i", 1) { let u = opaque(t); let c = cnLength(u); var s: UInt64 = 0; for i in 0..<c { s &+= UInt64(cnAt(u, i).value) }; return s }
                    h.bench("index loop \(label) \(m)", "scalars: for c of s", 1) { var s: UInt64 = 0; for c in opaque(t).unicodeScalars { s &+= UInt64(c.value) }; return s }
                    h.bench("index loop \(label) \(m)", "native: byte at i", 1) { let u = opaque(t).utf8; var s: UInt64 = 0; var i = u.startIndex; while i != u.endIndex { s &+= UInt64(u[i]); i = u.index(after: i) }; return s }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- STR1, STR3: facts
func hex4(_ v: UInt32) -> String {
    let h = String(v, radix: 16, uppercase: true)
    return "U+" + String(repeating: "0", count: h.count < 4 ? 4 - h.count : 0) + h
}
func scalars(_ s: String) -> String { s.unicodeScalars.map { hex4($0.value) }.joined(separator: " ") }
func facts() {
    func fact(_ name: String, _ value: String) { print("FACT\tswift\t\(name)\t\(value)") }
    let samples = ["a", "\u{e9}", "e\u{301}", "\u{65e5}", "\u{1F600}", "\u{1F44D}\u{1F3FD}", "\u{1F1E7}\u{1F1F7}", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"]
    fact("01 type of a char", "`Unicode.Scalar`: a scalar value, \(MemoryLayout<Unicode.Scalar>.stride) bytes (`Character` is a grapheme cluster, \(MemoryLayout<Character>.stride) bytes)")
    fact("02 a value that is not a scalar (U+D800)", Unicode.Scalar(UInt32(0xD800)) == nil ? "cannot exist in a `Unicode.Scalar` or in a `String`" : "can exist")
    fact("03 native length", samples.map { String($0.count) }.joined(separator: " ") + " (grapheme clusters)")
    fact("04 length in scalars (helper)", samples.map { String(cnLength($0)) }.joined(separator: " "))
    let composed = "\u{e9}", decomposed = "e\u{301}", e = "e"
    fact("05 native: U+00E9 == U+0065 U+0301", String(composed == decomposed))
    fact("06 native: U+0065 U+0301 starts with U+0065", String(decomposed.hasPrefix(e)))
    fact("07 native: U+0065 U+0301 includes U+0065", String(decomposed.contains(e)))
    fact("08 native: U+FF5E < U+1F600", String("\u{FF5E}" < "\u{1F600}"))
    var keys: Set<String> = []
    keys.insert(composed)
    keys.insert(decomposed)
    fact("09 native map: keys U+00E9 and U+0065 U+0301", "\(keys.count) keys")
    fact("10 native upper case of U+00DF, U+0149", scalars("\u{df}".uppercased()) + " | " + scalars("\u{149}".uppercased()))
    fact("11 native lower case of U+0391 U+03A3, U+0130", scalars("\u{391}\u{3a3}".lowercased()) + " | " + scalars("\u{130}".lowercased()))
    fact("12 native trim removes", "(no trim in the standard library; Foundation has one)")
    fact("13 native split of \"a,b,,c\" by \",\"", "\("a,b,,c".split(separator: ",").count) parts")
    fact("14 native split of \"ab\" by \"\"", "(no split by a text in the standard library without the regex module)")
    let t = "a\u{1F600}b\u{1F600}"
    fact("15 at(1), slice(1, 3), indexOf of U+1F600 in \"a\" U+1F600 \"b\" U+1F600 (helpers)",
        scalars(String(cnAt(t, 1))) + " | " + scalars(String(cnSlice(t, 1, 3))) + " | \(cnIndexOf(t, "\u{1F600}"))")
}

// ---------------------------------------------------------------- STR4: one page of 1,000 rows
struct Row { var id: Int; var name: String; var qty: Int }

func pageWriter(_ rows: [Row], _ cap: Int) -> String {
    var w = CnWriter(capacity: cap)
    w.write("<table>\n")
    for r in rows {
        w.write("<tr><td>")
        w.write(r.id)
        w.write("</td><td>")
        w.write(r.name)
        w.write("</td><td>")
        w.write(r.qty)
        w.write("</td></tr>\n")
    }
    w.write("</table>\n")
    return w.text()
}
func pageRaw(_ rows: [Row], _ cap: Int, _ makeText: Bool) -> Int {
    var w = CnRawWriter(capacity: cap)
    w.write("<table>\n")
    for r in rows {
        w.write("<tr><td>")
        w.write(r.id)
        w.write("</td><td>")
        w.write(r.name)
        w.write("</td><td>")
        w.write(r.qty)
        w.write("</td></tr>\n")
    }
    w.write("</table>\n")
    return makeText ? opaque(w.text()).utf8.count : w.count
}
func pagePlus(_ rows: [Row]) -> String {
    var out = ""
    out += "<table>\n"
    for r in rows {
        out += "<tr><td>"
        out += String(r.id)
        out += "</td><td>"
        out += r.name
        out += "</td><td>"
        out += String(r.qty)
        out += "</td></tr>\n"
    }
    out += "</table>\n"
    return out
}
func pageInterpolation(_ rows: [Row]) -> String {
    var out = "<table>\n"
    for r in rows { out += "<tr><td>\(r.id)</td><td>\(r.name)</td><td>\(r.qty)</td></tr>\n" }
    out += "</table>\n"
    return out
}
func pageJoined(_ rows: [Row]) -> String {
    "<table>\n" + rows.map { "<tr><td>\($0.id)</td><td>\($0.name)</td><td>\($0.qty)</td></tr>\n" }.joined() + "</table>\n"
}
func page(_ h: H) {
    let rows = (1...1000).map { Row(id: $0, name: "Product \($0)", qty: ($0 * 7919) % 1000) }
    h.bench("page", "byte writer over [UInt8], then String (STR4)", 1) { UInt64(opaque(pageWriter(opaque(rows), 65536)).utf8.count) }
    h.bench("page", "byte writer over [UInt8], no capacity", 1) { UInt64(opaque(pageWriter(opaque(rows), 0)).utf8.count) }
    h.bench("page", "byte writer over raw memory, then String", 1) { UInt64(pageRaw(opaque(rows), 65536, true)) }
    h.bench("page", "byte writer over raw memory, bytes only", 1) { UInt64(pageRaw(opaque(rows), 65536, false)) }
    h.bench("page", "`out += piece`, numbers through String(n)", 1) { UInt64(opaque(pagePlus(opaque(rows))).utf8.count) }
    h.bench("page", "one interpolation for each row", 1) { UInt64(opaque(pageInterpolation(opaque(rows))).utf8.count) }
    h.bench("page", "rows.map { .. }.joined()", 1) { UInt64(opaque(pageJoined(opaque(rows))).utf8.count) }
}

@main
struct Main {
    static func main() {
        let h = H()
        switch CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "" {
        case "facts": facts()
        case "ops": ops(h)
        case "page": page(h)
        default: facts(); ops(h); page(h)
        }
    }
}
