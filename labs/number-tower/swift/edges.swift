// Edge-equivalence suite, Swift target. Each case runs the code that an emitter prints for the operation,
// with the helpers of rt.swift. Swift cannot catch a trap: the cases run in a child process,
// and when the child dies the parent writes `trap` for the case and starts a new child at the next case.
//   swiftc -parse-as-library -O -wmo swift/rt.swift swift/edges.swift -o <build dir>/swift/edges
//   edges <cases.in> | edges --native-parse <parse.in> | edges --floattext <doubles.bin>
import Glibc

@_silgen_name("fork") func cFork() -> Int32

func readFile(_ path: String) -> [UInt8] {
    guard let f = fopen(path, "rb") else { fatalError("cannot open \(path)") }
    defer { fclose(f) }
    var out: [UInt8] = []
    var buf = [UInt8](repeating: 0, count: 1 << 16)
    while true {
        let n = fread(&buf, 1, buf.count, f)
        if n == 0 { break }
        out += buf[..<n]
    }
    return out
}

func fbits(_ x: Double) -> String {
    if x.isNaN { return "f:7ff8000000000000" }
    let h = String(x.bitPattern, radix: 16)
    return "f:" + String(repeating: "0", count: 16 - h.count) + h
}
func pf(_ s: Substring) -> Double { Double(bitPattern: UInt64(s.dropFirst(2), radix: 16)!) }

let types: [Substring: any FixedWidthInteger.Type] = [
    "i8": Int8.self, "i16": Int16.self, "i32": Int32.self, "i64": Int64.self,
    "u8": UInt8.self, "u16": UInt16.self, "u32": UInt32.self, "u64": UInt64.self, "int": Int.self,
]

// Fixed-width arithmetic (NUM3): `&+ &- &*` wrap. A shift count is taken modulo the width: `&<<`, `&>>`.
func wop<T: FixedWidthInteger>(_ t: T.Type, _ op: Substring, _ a: [Substring]) -> String {
    let x = T(a[1])!
    let y = a.count > 2 ? T(a[2]) ?? 0 : 0
    switch op {
    case "w.add": return String(x &+ y)
    case "w.sub": return String(x &- y)
    case "w.mul": return String(x &* y)
    case "w.div": return String(cnDivWrap(x, y))
    case "w.rem": return String(cnRemWrap(x, y))
    case "w.shl": return String(x &<< Int(a[2])!)
    case "w.shr": return String(x &>> Int(a[2])!)
    case "w.neg": return String(0 &- x)
    case "w.not": return String(~x)
    case "w.and": return String(x & y)
    case "w.or": return String(x | y)
    default: return String(x ^ y)
    }
}
// `T(x)`: traps when the value does not fit.  `T.wrap(x)`: keeps the low bits.
func conv<S: FixedWidthInteger, T: FixedWidthInteger>(_ s: S.Type, _ t: T.Type, _ text: Substring, _ toInt: Bool) -> String {
    guard let r = T(exactly: S(text)!) else { cnTrap("the value does not fit") }
    if toInt && (r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991) { cnTrap("the value does not fit") }
    return String(r)
}
func wrap<S: FixedWidthInteger, T: FixedWidthInteger>(_ s: S.Type, _ t: T.Type, _ text: Substring) -> String {
    String(T(truncatingIfNeeded: S(text)!))
}
func toFloat<S: FixedWidthInteger>(_ s: S.Type, _ text: Substring) -> Double { Double(S(text)!) }

func eval(_ op: Substring, _ a: [Substring]) -> String {
    func i(_ k: Int) -> Int { Int(a[k])! }
    func j(_ k: Int) -> Int32 { Int32(a[k])! }
    func f(_ k: Int) -> Double { pf(a[k]) }
    switch op {
    // design A
    case "a.add": return String(cnAddA(i(0), i(1)))
    case "a.sub": return String(cnSubA(i(0), i(1)))
    case "a.mul": return String(cnMulA(i(0), i(1)))
    case "a.neg": return String(0 &- i(0)) // the range is symmetric: no check
    case "a.div": return String(cnDivA(i(0), i(1)))
    case "a.rem": return String(cnRemA(i(0), i(1)))
    case "a.pow": return String(cnPowA(i(0), i(1)))
    case "a.fdiv": return fbits(Double(i(0)) / Double(i(1)))
    case "a.floor": return String(cnIntFromFloat(f(0).rounded(.down)))
    case "a.round": return String(cnIntFromFloat(cnRoundHalfUp(f(0))))
    case "a.trunc": return String(cnIntFromFloat(f(0).rounded(.towardZero)))
    case "a.ceil": return String(cnIntFromFloat(f(0).rounded(.up)))
    case "a.text": return "\"\(i(0))\""
    // design B: the Swift operators trap on overflow
    case "b.add": return String(j(0) + j(1))
    case "b.sub": return String(j(0) - j(1))
    case "b.mul": return String(j(0) * j(1))
    case "b.neg": return String(0 - j(0))
    case "b.div": return String(j(0) / j(1))
    case "b.rem": return String(cnRemB(j(0), j(1)))
    // design C
    case "c.add": return String(j(0) &+ j(1))
    case "c.sub": return String(j(0) &- j(1))
    case "c.mul": return String(j(0) &* j(1))
    case "c.neg": return String(0 &- j(0))
    case "c.div": return String(cnDivWrap(j(0), j(1)))
    case "c.rem": return String(cnRemWrap(j(0), j(1)))
    // conversions
    case "conv": return conv(types[a[0]]!, types[a[1]]!, a[2], a[1] == "int")
    case "wrap": return wrap(types[a[0]]!, types[a[1]]!, a[2])
    case "tofloat": return fbits(toFloat(types[a[0]]!, a[1]))
    case "tof32": return fbits(Double(Float(toFloat(types[a[0]]!, a[1])))) // `f32(float(x))`
    case "f32.of": return fbits(Double(Float(f(0))))
    case "f32.add": return fbits(Double(Float(f(0)) + Float(f(1))))
    case "f32.mul": return fbits(Double(Float(f(0)) * Float(f(1))))
    case "f32.div": return fbits(Double(Float(f(0)) / Float(f(1))))
    // float
    case "f.text": return "\"" + cnFloatText(f(0)) + "\""
    case "f.rem": return fbits(f(0).truncatingRemainder(dividingBy: f(1)))
    case "f.pow": return fbits(cnPow(f(0), f(1)))
    case "f.exp": return fbits(exp(f(0)))
    case "f.log": return fbits(log(f(0)))
    case "f.sin": return fbits(sin(f(0)))
    case "f.sqrt": return fbits(f(0).squareRoot())
    // what the standard library answers without a helper (the README shows these side by side)
    case "n.round": return "\"" + cnFloatText(f(0).rounded()) + "\""
    case "n.toint": return String(Int(f(0)))
    case "n.text": return "\"" + f(0).description + "\""
    case "n.div32": return String(j(0) / j(1))
    case "n.rem32": return String(j(0) % j(1))
    case "n.shl32": return String(j(0) << j(1))
    case "n.i2f32": return fbits(Double(Float(i(0))))
    case "n.pow": return "\"" + cnFloatText(pow(f(0), f(1))) + "\""
    default:
        if op.hasPrefix("w.") { return wop(types[a[0]]!, op, a) }
        fatalError("unknown operation \(op)")
    }
}

func evalLine(_ line: Substring, _ native: Bool) -> String {
    if line.hasPrefix("p.") {
        let text = String(line[line.index(after: line.firstIndex(of: "|")!)..<line.lastIndex(of: "|")!])
        if line.hasPrefix("p.int") {
            guard let v = native ? Int(text) : cnParseInt(text) else { return "none" }
            return String(v)
        }
        guard let v = native ? Double(text) : cnParseFloat(text) else { return "none" }
        return fbits(v)
    }
    var body = line
    if let r = line.range(of: " # ") { body = line[..<r.lowerBound] }
    let parts = body.split(separator: " ", omittingEmptySubsequences: false)
    return eval(parts[0], Array(parts[1...]))
}

extension Substring {
    // `range(of:)` without Foundation, for the comment marker only.
    func range(of needle: String) -> Range<Index>? {
        let n = Array(needle.utf8), h = Array(self.utf8)
        if h.count < n.count { return nil }
        for s in 0...(h.count - n.count) where h[s..<(s + n.count)].elementsEqual(n) {
            let lo = self.utf8.index(self.utf8.startIndex, offsetBy: s)
            return lo..<self.utf8.index(lo, offsetBy: n.count)
        }
        return nil
    }
}

func floatTextMode(_ path: String) {
    let bytes = readFile(path)
    var xs: [Double] = []
    xs.reserveCapacity(bytes.count / 8)
    var k = 0
    while k + 8 <= bytes.count {
        var b: UInt64 = 0
        for q in 0..<8 { b |= UInt64(bytes[k + q]) << UInt64(8 * q) }
        xs.append(Double(bitPattern: b))
        k += 8
    }
    var out: [UInt8] = []
    for x in xs {
        out += cnFloatText(x).utf8
        out.append(10)
        if out.count > 1 << 16 { fwrite(out, 1, out.count, stdout); out.removeAll(keepingCapacity: true) }
    }
    fwrite(out, 1, out.count, stdout)
    fflush(stdout)
    func now() -> Double { var ts = timespec(); clock_gettime(CLOCK_MONOTONIC, &ts); return Double(ts.tv_sec) * 1e9 + Double(ts.tv_nsec) }
    var total = 0
    var t = now()
    for x in xs { total &+= cnFloatText(x).utf8.count }
    let helper = (now() - t) / Double(xs.count)
    t = now()
    for x in xs { total &+= x.description.utf8.count }
    let native = (now() - t) / Double(xs.count)
    fputs("TIME\tswift\tfloat text\thelper \(Int(helper)) ns\tstandard library `description` \(Int(native)) ns\t(\(total))\n", stderr)
}

@main
struct Main {
    static func main() {
        let args = CommandLine.arguments
        if args[1] == "--floattext" { floatTextMode(args[2]); return }
        let native = args[1] == "--native-parse"
        let text = String(decoding: readFile(args[native ? 2 : 1]), as: UTF8.self)
        var lines = text.split(separator: "\n", omittingEmptySubsequences: false)
        if lines.last == "" { lines.removeLast() }
        var start = 0
        var buf = [UInt8](repeating: 0, count: 1 << 16)
        while start < lines.count {
            fflush(stdout)
            var fds: [Int32] = [0, 0]
            pipe(&fds)
            let pid = cFork()
            if pid == 0 {
                close(fds[0])
                dup2(fds[1], 1)
                freopen("/dev/null", "w", stderr)
                for sig in [SIGILL, SIGTRAP, SIGABRT, SIGFPE, SIGSEGV, SIGBUS] { signal(sig) { _ in _exit(99) } }
                for k in start..<lines.count {
                    let r = evalLine(lines[k], native)
                    print("\(lines[k]) => \(r)")
                    fflush(stdout)
                }
                _exit(0)
            }
            close(fds[1])
            var done = 0
            while true {
                let n = read(fds[0], &buf, buf.count)
                if n <= 0 { break }
                for q in 0..<n where buf[q] == 10 { done += 1 }
                fwrite(buf, 1, n, stdout)
            }
            close(fds[0])
            var status: Int32 = 0
            waitpid(pid, &status, 0)
            start += done
            if start < lines.count {
                print("\(lines[start]) => trap")
                start += 1
            }
        }
        fflush(stdout)
    }
}
