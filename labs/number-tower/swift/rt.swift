// Runtime helpers that a Canoa runtime for Swift would hold. Standard library and the C library only (no Foundation).
// Each helper sits between `// region: name` and `// endregion`; tools/sizes.ts counts their lines.
#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#endif

// region: trap
@inline(never)
func cnTrap(_ message: StaticString) -> Never {
    fatalError("\(message)")
}
// endregion

// region: int-a
/// Design A: `int` is an Int that stays in -(2^53 - 1) ... 2^53 - 1.
@inline(__always)
func cnAddA(_ a: Int, _ b: Int) -> Int {
    let r = a &+ b  // cannot wrap: both operands are below 2^53
    if r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("int out of range") }
    return r
}
@inline(__always)
func cnSubA(_ a: Int, _ b: Int) -> Int {
    let r = a &- b
    if r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("int out of range") }
    return r
}
@inline(__always)
func cnMulA(_ a: Int, _ b: Int) -> Int {
    let (r, over) = a.multipliedReportingOverflow(by: b)
    if over || r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("int out of range") }
    return r
}
/// `a.div(b)`: rounds toward zero. The range is symmetric, so only zero traps.
@inline(__always)
func cnDivA(_ a: Int, _ b: Int) -> Int {
    if b == 0 { cnTrap("division by zero") }
    return a / b
}
/// `a % b`: sign of the left operand.
@inline(__always)
func cnRemA(_ a: Int, _ b: Int) -> Int {
    if b == 0 { cnTrap("division by zero") }
    return a % b
}
/// `a ** b` on two `int`: exact, traps out of range and for a negative exponent.
func cnPowA(_ a: Int, _ b: Int) -> Int {
    if b < 0 { cnTrap("negative exponent") }
    var base = a, e = b, r = 1
    while e > 0 {
        if e & 1 == 1 { r = cnMulA(r, base) }
        e >>= 1
        if e > 0 { base = cnMulA(base, base) }
    }
    return r
}
/// `float` to `int` after `Math.floor`, `Math.round`, `Math.trunc`, `Math.ceil`: traps on NaN and out of range.
@inline(__always)
func cnIntFromFloat(_ r: Double) -> Int {
    if !(r >= -9_007_199_254_740_991.0 && r <= 9_007_199_254_740_991.0) { cnTrap("float out of int range") }
    return Int(r)
}
// endregion

// region: float-to-int
/// `Math.round` of ECMAScript: the nearest whole number, a tie goes toward +infinity.
/// Swift `rounded()` goes away from zero (-2.5 gives -3), so it cannot be used.
@inline(__always)
func cnRoundHalfUp(_ x: Double) -> Double {
    let f = x.rounded(.down)
    return x - f >= 0.5 ? f + 1 : f
}
// endregion

// region: int-32
/// Designs B and C, and `i32` of NUM3. Swift `+ - *` trap on overflow (design B); `&+ &- &*` wrap (design C, NUM3).
/// Swift `/` and `%` trap for the minimum divided by -1; the wrapping forms and the remainder need a helper.
@inline(__always)
func cnRemB(_ a: Int32, _ b: Int32) -> Int32 {
    if b == -1 { return 0 }
    return a % b // traps for zero
}
@inline(__always)
func cnDivWrap<T: FixedWidthInteger>(_ a: T, _ b: T) -> T {
    if b == 0 { cnTrap("division by zero") }
    return a.dividedReportingOverflow(by: b).partialValue
}
@inline(__always)
func cnRemWrap<T: FixedWidthInteger>(_ a: T, _ b: T) -> T {
    if b == 0 { cnTrap("division by zero") }
    return a.remainderReportingOverflow(dividingBy: b).partialValue
}
// endregion

// region: float-pow
/// `x ** y` on `float`, with the ECMAScript special cases that C `pow` answers with 1.
@inline(__always)
func cnPow(_ x: Double, _ y: Double) -> Double {
    if y.isNaN || (y.isInfinite && x.magnitude == 1) { return .nan }
    return pow(x, y)
}
// endregion

// region: float-text
/// Text of a `float` by the ECMAScript `Number::toString` rules.
func cnFloatText(_ x: Double) -> String {
    if x.isNaN { return "NaN" }
    if x == 0 { return "0" } // also -0
    if x.isInfinite { return x > 0 ? "Infinity" : "-Infinity" }
    let a = x.magnitude
    if a < 9_007_199_254_740_992, a == a.rounded(.towardZero) {
        return x < 0 ? "-" + String(UInt64(a)) : String(UInt64(a)) // a whole number below 2^53 prints all its digits
    }
    // `description` gives the shortest digits that read back as `a`: "123.5", "1e-07", "1.5e+22", "9007199254740992.0".
    var digits: [UInt8] = [] // the significant digits
    var n = 0 // the value is 0.d1d2..dk * 10^n
    var e = 0
    var seenPoint = false, inExponent = false, negativeExponent = false
    for c in a.description.utf8 {
        if inExponent {
            if c == 45 { negativeExponent = true } else if c != 43 { e = e * 10 + Int(c) - 48 }
        } else if c == 101 {
            inExponent = true
        } else if c == 46 {
            seenPoint = true
        } else {
            if !seenPoint { n += 1 }
            if digits.isEmpty && c == 48 { n -= 1 } else { digits.append(c) } // a leading zero is not a digit
        }
    }
    n += negativeExponent ? -e : e
    while digits.last == 48 { digits.removeLast() }
    let k = digits.count
    var out: [UInt8] = []
    out.reserveCapacity(26)
    if x < 0 { out.append(45) }
    if k <= n && n <= 21 {
        out += digits
        out += repeatElement(48, count: n - k)
    } else if 0 < n && n <= 21 {
        out += digits[..<n]
        out.append(46)
        out += digits[n...]
    } else if -6 < n && n <= 0 {
        out += [48, 46]
        out += repeatElement(48, count: -n)
        out += digits
    } else {
        out.append(digits[0])
        if k > 1 {
            out.append(46)
            out += digits[1...]
        }
        out.append(101)
        out.append(n - 1 < 0 ? 45 : 43)
        out += String((n - 1).magnitude).utf8
    }
    return String(decoding: out, as: UTF8.self)
}
// endregion

// region: parse
/// `int.parse(text)`: the grammar is `-?[0-9]+`. The whole text or none; none also outside the range of `int`.
func cnParseInt(_ text: String) -> Int? {
    var digits = 0, first = true
    for c in text.utf8 {
        if first && c == 45 { first = false; continue }
        first = false
        if c < 48 || c > 57 { return nil }
        digits += 1
    }
    guard digits > 0, let v = Int(text), v >= -9_007_199_254_740_991, v <= 9_007_199_254_740_991 else { return nil }
    return v
}
/// `float.parse(text)`: `-?[0-9]+(.[0-9]+)?([eE][+-]?[0-9]+)?`, or `NaN`, `Infinity`, `-Infinity`. The whole text or none.
/// The scan comes first because `Double(text)` also accepts "inf", "nan", "0x1p3", ".5", "5." and "+5".
func cnParseFloat(_ text: String) -> Double? {
    if text == "NaN" { return .nan }
    if text == "Infinity" { return .infinity }
    if text == "-Infinity" { return -.infinity }
    var i = 0, state = 0 // 0 sign, 1 whole digits, 2 point, 3 fraction digits, 4 e, 5 exponent sign, 6 exponent digits
    var ok = false
    for c in text.utf8 {
        let digit = c >= 48 && c <= 57
        switch state {
        case 0: if digit { state = 1; ok = true } else if c == 45 && i == 0 { state = 0 } else { return nil }
        case 1: if digit { } else if c == 46 { state = 2; ok = false } else if c == 101 || c == 69 { state = 4; ok = false } else { return nil }
        case 2: if digit { state = 3; ok = true } else { return nil }
        case 3: if digit { } else if c == 101 || c == 69 { state = 4; ok = false } else { return nil }
        case 4: if digit { state = 6; ok = true } else if c == 43 || c == 45 { state = 5 } else { return nil }
        case 5: if digit { state = 6; ok = true } else { return nil }
        default: if !digit { return nil }
        }
        i += 1
    }
    return ok ? Double(text) : nil
}
// endregion

// region: text-writer
/// The byte writer behind templates and `TextWriter` (STR4). Generated code calls only safe methods.
struct CnWriter {
    private(set) var bytes: [UInt8] = []
    init() {}
    init(capacity: Int) { bytes.reserveCapacity(capacity) }
    var count: Int { bytes.count }
    @inline(__always)
    mutating func write(byte: UInt8) { bytes.append(byte) }
    /// A literal piece of a template.
    @inline(__always)
    mutating func write(_ s: StaticString) {
        bytes.append(contentsOf: UnsafeBufferPointer(start: s.utf8Start, count: s.utf8CodeUnitCount))
    }
    @inline(__always)
    mutating func write(_ s: String) {
        var s = s
        s.withUTF8 { bytes.append(contentsOf: $0) }
    }
    mutating func write(_ v: Int) {
        withUnsafeTemporaryAllocation(of: UInt8.self, capacity: 20) { buf in
            var n = v.magnitude
            var i = 20
            repeat {
                i -= 1
                buf[i] = UInt8(truncatingIfNeeded: 48 &+ n % 10)
                n /= 10
            } while n != 0
            if v < 0 {
                i -= 1
                buf[i] = 45
            }
            bytes.append(contentsOf: UnsafeBufferPointer(rebasing: buf[i..<20]))
        }
    }
    @inline(__always)
    mutating func write(_ v: Int32) { write(Int(v)) }
    /// The text. One copy, with UTF-8 validation.
    func text() -> String { String(decoding: bytes, as: UTF8.self) }
}
// endregion

// region: string-scalars
/// STR2: positions and lengths count Unicode scalars. A Swift `String` holds UTF-8; its `count` counts grapheme clusters.
/// The helpers walk the UTF-8 bytes: the first byte of a scalar gives its length.
@inline(__always)
func cnScalarWidth(_ lead: UInt8) -> Int { lead < 0x80 ? 1 : lead < 0xE0 ? 2 : lead < 0xF0 ? 3 : 4 }

/// `s.length`: every byte that is not a continuation byte starts a scalar.
func cnLength(_ s: String) -> Int {
    s.utf8.withContiguousStorageIfAvailable { b in
        var n = 0
        for c in b where c & 0xC0 != 0x80 { n &+= 1 }
        return n
    } ?? s.unicodeScalars.count
}
/// The byte offset that is `i` scalars after the byte offset `from`; traps past the end.
@inline(__always)
func cnOffset(_ b: UnsafeBufferPointer<UInt8>, _ i: Int, from: Int) -> Int {
    if i < 0 { cnTrap("index out of range") }
    var o = from, left = i
    while left > 0 {
        if o >= b.count { cnTrap("index out of range") }
        o &+= cnScalarWidth(b[o])
        left &-= 1
    }
    return o
}
@inline(__always)
func cnDecode(_ b: UnsafeBufferPointer<UInt8>, _ o: Int) -> Unicode.Scalar {
    let c = UInt32(b[o])
    if c < 0x80 { return Unicode.Scalar(UInt8(truncatingIfNeeded: c)) }
    var v: UInt32
    if c < 0xE0 {
        v = (c & 0x1F) << 6 | (UInt32(b[o + 1]) & 0x3F)
    } else if c < 0xF0 {
        v = (c & 0x0F) << 12 | (UInt32(b[o + 1]) & 0x3F) << 6 | (UInt32(b[o + 2]) & 0x3F)
    } else {
        v = (c & 0x07) << 18 | (UInt32(b[o + 1]) & 0x3F) << 12
        v |= (UInt32(b[o + 2]) & 0x3F) << 6 | (UInt32(b[o + 3]) & 0x3F)
    }
    return Unicode.Scalar(v).unsafelyUnwrapped // a String holds valid UTF-8
}
/// `s.at(i)`: the scalar at the scalar position `i`.
func cnAt(_ s: String, _ i: Int) -> Unicode.Scalar {
    s.utf8.withContiguousStorageIfAvailable { b in
        let o = cnOffset(b, i, from: 0)
        if o >= b.count { cnTrap("index out of range") }
        return cnDecode(b, o)
    } ?? s.unicodeScalars[s.unicodeScalars.index(s.unicodeScalars.startIndex, offsetBy: i)]
}
/// `s.slice(a, b)` with scalar positions. A `Substring` shares the storage; `String(_:)` makes the copy when one is needed.
func cnSlice(_ s: String, _ a: Int, _ b: Int) -> Substring {
    if b < a { cnTrap("index out of range") }
    let u = s.utf8
    if let r = u.withContiguousStorageIfAvailable({ p -> (Int, Int) in
        let start = cnOffset(p, a, from: 0)
        return (start, cnOffset(p, b - a, from: start))
    }) {
        return s[u.index(u.startIndex, offsetBy: r.0)..<u.index(u.startIndex, offsetBy: r.1)] // O(1) on UTF-8 storage
    }
    let v = s.unicodeScalars
    let i = v.index(v.startIndex, offsetBy: a)
    return s[i..<v.index(i, offsetBy: b - a)]
}
/// The byte offset of the first match of `t` in `s`, or -1. The match is exact on scalars (bytes),
/// not the grapheme match with canonical equivalence of the Swift `String` functions.
func cnFind(_ s: String, _ t: String) -> Int {
    var s = s, t = t
    return s.withUTF8 { h in
        t.withUTF8 { n in
            guard let needle = n.baseAddress, n.count > 0 else { return 0 }
            guard let base = h.baseAddress, let hit = memmem(base, h.count, needle, n.count) else { return -1 }
            return UnsafeRawPointer(base).distance(to: UnsafeRawPointer(hit))
        }
    }
}
/// `s.indexOf(t)`: the scalar position of the first match, or -1.
func cnIndexOf(_ s: String, _ t: String) -> Int {
    let o = cnFind(s, t)
    if o <= 0 { return o }
    return s.utf8.withContiguousStorageIfAvailable { b in
        var n = 0
        for c in b[..<o] where c & 0xC0 != 0x80 { n &+= 1 }
        return n
    } ?? -1
}
// endregion

// region: text-writer-raw
/// The same writer over memory that it manages itself (the fastest form in the survey). It grows by doubling.
struct CnRawWriter: ~Copyable {
    private var p: UnsafeMutablePointer<UInt8>
    private var n = 0
    private var cap: Int
    init(capacity: Int) {
        cap = capacity < 64 ? 64 : capacity
        p = .allocate(capacity: cap)
    }
    deinit { p.deallocate() }
    var count: Int { n }
    @inline(never)
    private mutating func grow(_ k: Int) {
        var c = cap * 2
        while c < n + k { c *= 2 }
        let q = UnsafeMutablePointer<UInt8>.allocate(capacity: c)
        q.initialize(from: p, count: n)
        p.deallocate()
        p = q
        cap = c
    }
    @inline(__always)
    mutating func write(_ s: StaticString) {
        let k = s.utf8CodeUnitCount
        if n &+ k > cap { grow(k) }
        (p + n).initialize(from: s.utf8Start, count: k)
        n &+= k
    }
    @inline(__always)
    mutating func write(_ s: String) {
        var s = s
        s.withUTF8 { b in
            guard let base = b.baseAddress else { return }
            if n &+ b.count > cap { grow(b.count) }
            (p + n).initialize(from: base, count: b.count)
            n &+= b.count
        }
    }
    mutating func write(_ v: Int) {
        if n &+ 20 > cap { grow(20) }
        var m = v.magnitude
        var digits = 1
        var q = m
        while q >= 10 { q /= 10; digits &+= 1 }
        if v < 0 { p[n] = 45; n &+= 1 }
        var i = n &+ digits
        repeat {
            i &-= 1
            p[i] = UInt8(truncatingIfNeeded: 48 &+ m % 10)
            m /= 10
        } while m != 0
        n &+= digits
    }
    /// The text. One copy, with UTF-8 validation.
    func text() -> String { String(decoding: UnsafeBufferPointer(start: p, count: n), as: UTF8.self) }
}
// endregion
