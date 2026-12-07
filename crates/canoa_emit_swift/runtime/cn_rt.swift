// The Swift runtime of Canoa (TGT6) for the language of M1. `canoa_emit_swift::project_files` embeds this file
// with `include_str!` and writes it as the one runtime file of the Swift module, which is the module of the
// generated code (TGT4). The standard library and the C library only, no Foundation. Every declaration
// states its isolation, so the file compiles with and without `-default-isolation MainActor` (TEST3, ASY3).
// The number helpers are those of the number lab (`labs/number-tower/swift/rt.swift`).

#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#endif

// An `int` is an `Int` (NUM1), which needs 64 bits (TGT4).
#if _pointerBitWidth(_32)
#error("Canoa output needs a 64-bit Int")
#endif

// MARK: - Standard output, the trap and the start function (`language/execution.md`, sections 3.6, 3.7, 5.5, 5.9)

// The state of the process under the start function. `cnStart` sets the first three. The buffer of `print`
// belongs to the thread of the isolate: every use tests that thread first (CD-execution-11).
nonisolated(unsafe) private var cnUnderMain = false
nonisolated(unsafe) private var cnTerminal = false
nonisolated(unsafe) private var cnIsolate = pthread_self()
nonisolated(unsafe) private var cnOut = UnsafeMutablePointer<UInt8>.allocate(capacity: 65_536)
nonisolated(unsafe) private var cnOutCount = 0

/// Whether the buffer of `print` exists here: under the start function, on the thread of the isolate.
@inline(__always)
nonisolated private func cnOnIsolate() -> Bool {
    cnUnderMain && pthread_equal(pthread_self(), cnIsolate) != 0
}

/// The native write of section 3.7: `write` again until every byte is written, and again after `EINTR`.
/// Another error of the write is ignored (STR7).
nonisolated private func cnWriteAll(_ fd: Int32, _ bytes: UnsafeRawPointer, _ count: Int) {
    var done = 0
    while done < count {
        let n = write(fd, bytes + done, count - done)
        if n > 0 {
            done += n
        } else if n < 0 && errno == EINTR {
            continue
        } else {
            return
        }
    }
}

/// Empties the buffer of `print`. It does nothing on another thread than the one of the isolate.
nonisolated private func cnFlush() {
    if cnOutCount > 0 && cnOnIsolate() {
        cnWriteAll(1, cnOut, cnOutCount)
        cnOutCount = 0
    }
}

/// Passes on one complete line of `print`: into the buffer under the start function, else to the native write.
nonisolated private func cnPutLine(_ line: UnsafePointer<UInt8>, _ count: Int) {
    if !cnOnIsolate() || cnTerminal {
        // No buffer without the start function; on a terminal each `print` is a flush point.
        return cnWriteAll(1, line, count)
    }
    if cnOutCount + count > 65_536 { cnFlush() }
    if count > 65_536 { return cnWriteAll(1, line, count) }
    if cnOutCount == 0 {
        // The buffer is empty whenever the isolate waits (CD-execution-60).
        Task { @MainActor in cnFlush() }
    }
    (cnOut + cnOutCount).update(from: line, count: count)
    cnOutCount += count
}

/// `print(x)` (`language/numbers-and-text.md`, section 13.2): `text` writes the text of `x`, and the line goes
/// on only when it is complete, so a `print` inside `x` comes first and a trap inside `x` leaves no part of it.
nonisolated func cnPrint(_ text: (inout CnWriter) -> Void) {
    var w = CnWriter(capacity: 64)
    text(&w)
    w.write(byte: 10)
    w.withBytes { cnPutLine($0, $1) }
}

/// The trap function (ERR2, ERR3). Under the start function: the flush, the trap line in one write to file
/// descriptor 2, and `exit(70)`. Without it (a library): `fatalError` with the trap line.
@inline(never)
nonisolated func cnTrap(_ text: String) -> Never {
    var line = "canoa: trap: " + text + "\n"
    if cnUnderMain {
        cnFlush()
        line.withUTF8 { cnWriteAll(2, $0.baseAddress!, $0.count) }
        exit(70)
    }
    fatalError(String(line.dropLast()))
}

/// Steps 1 and 2 of the start function: the mark that the trap function reads, the test for a terminal, the
/// handlers of `SIGILL`, `SIGTRAP` and `SIGABRT`, which flush and end with 70 (the Swift runtime has written its
/// own text before the signal), and `SIGPIPE` ignored, so a closed pipe is an error that `print` ignores.
nonisolated func cnStart() {
    cnUnderMain = true
    cnIsolate = pthread_self()
    cnTerminal = isatty(1) != 0
    for s in [SIGILL, SIGTRAP, SIGABRT] {
        signal(s) { _ in
            cnFlush()
            _exit(70)
        }
    }
    signal(SIGPIPE, SIG_IGN)
}

/// Steps 8 to 12 of the start function, after `main` returned `status`: a status outside 0 to 255 is the trap
/// `conversion out of range` (MOD3); then the flush and the status. A program of M1 starts no task.
nonisolated func cnEnd(_ status: Int) -> Int32 {
    if status < 0 || status > 255 { cnTrap("conversion out of range") }
    cnFlush()
    return Int32(status)
}

/// `assert(condition, message)` outside a `test` block: the trap `assertion failed`. The caller evaluates the
/// message, which is not written (ERR2).
@inline(__always)
nonisolated func cnAssert(_ condition: Bool, _ message: String = "") {
    if !condition { cnTrap("assertion failed") }
}

/// The entry conversion of an `int` that native code gives to a `public` function (FFI9, rule 5).
@inline(__always)
nonisolated func cnIntIn(_ v: Int) -> Int {
    if v > 9_007_199_254_740_991 || v < -9_007_199_254_740_991 { cnTrap("conversion out of range") }
    return v
}

// MARK: - `int` (`language/numbers-and-text.md`, sections 6.1 and 14.1)

/// Checked `+`: two values of the range add to less than 2^54, so `&+` never wraps and one range test is exact.
@inline(__always)
nonisolated func cnIntAdd(_ a: Int, _ b: Int) -> Int {
    let r = a &+ b
    if r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("integer overflow") }
    return r
}

@inline(__always)
nonisolated func cnIntSub(_ a: Int, _ b: Int) -> Int {
    let r = a &- b
    if r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("integer overflow") }
    return r
}

/// Checked `*`: a product can wrap 64 bits and land in the range, so the overflow of the word is tested first.
@inline(__always)
nonisolated func cnIntMul(_ a: Int, _ b: Int) -> Int {
    let (r, over) = a.multipliedReportingOverflow(by: b)
    if over || r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("integer overflow") }
    return r
}

/// `a.div(b)`: toward zero. The range is symmetric, so only zero traps.
@inline(__always)
nonisolated func cnIntDiv(_ a: Int, _ b: Int) -> Int {
    if b == 0 { cnTrap("division by zero") }
    return a / b
}

/// `a % b`: the sign of `a`.
@inline(__always)
nonisolated func cnIntRem(_ a: Int, _ b: Int) -> Int {
    if b == 0 { cnTrap("division by zero") }
    return a % b
}

/// `a ** b` on two `int`: exact. `base` is squared only when a higher bit of `e` needs it, so the function
/// traps exactly when the result leaves the range.
@inline(__always)
nonisolated func cnIntPow(_ a: Int, _ b: Int) -> Int {
    if b < 0 { cnTrap("negative exponent") }
    var base = a, e = b, r = 1
    while e > 0 {
        if e & 1 == 1 { r = cnIntMul(r, base) }
        e >>= 1
        if e > 0 { base = cnIntMul(base, base) }
    }
    return r
}

/// `+` in index position with the proof `Index`: only the 64-bit word is tested (NUM1).
@inline(__always)
nonisolated func cnIdxAdd(_ a: Int, _ b: Int) -> Int {
    let (r, over) = a.addingReportingOverflow(b)
    if over { cnTrap("index out of range") }
    return r
}

@inline(__always)
nonisolated func cnIdxMul(_ a: Int, _ b: Int) -> Int {
    let (r, over) = a.multipliedReportingOverflow(by: b)
    if over { cnTrap("index out of range") }
    return r
}

/// Checked `+` in index position: `cnIntAdd` with the trap `index out of range`.
@inline(__always)
nonisolated func cnIdxCheckedAdd(_ a: Int, _ b: Int) -> Int {
    let r = a &+ b
    if r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("index out of range") }
    return r
}

@inline(__always)
nonisolated func cnIdxCheckedMul(_ a: Int, _ b: Int) -> Int {
    let (r, over) = a.multipliedReportingOverflow(by: b)
    if over || r > 9_007_199_254_740_991 || r < -9_007_199_254_740_991 { cnTrap("index out of range") }
    return r
}

/// A rounded `float` to `int` (`Math.floor`, `Math.ceil`, `Math.trunc`, `Math.round`): traps on NaN and out of range.
@inline(__always)
nonisolated func cnIntFromFloat(_ x: Double) -> Int {
    if !(x >= -9_007_199_254_740_991.0 && x <= 9_007_199_254_740_991.0) { cnTrap("conversion out of range") }
    return Int(x)
}

// MARK: - `float` (`language/numbers-and-text.md`, sections 4.3, 6.2 and 7.2)

/// The step of `Math.round`: the nearest whole number, a half toward +infinity. Swift `rounded()` takes a half
/// away from zero (-2.5 gives -3), so it is not used.
@inline(__always)
nonisolated func cnRoundHalfUp(_ x: Double) -> Double {
    let f = x.rounded(.down)
    return x - f >= 0.5 ? f + 1 : f
}

/// `a ** b` on `float`, with the cases of ECMAScript that C `pow` answers with 1.
@inline(__always)
nonisolated func cnFloatPow(_ a: Double, _ b: Double) -> Double {
    if b.isNaN || (b.isInfinite && a.magnitude == 1) { return .nan }
    return pow(a, b)
}

/// The text of a `float` (NUM5): the shortest digits from `description`, laid out by the rules of ECMAScript
/// `Number::toString` (steps 6 to 9 of section 7.2).
nonisolated func cnWriteFloat(_ w: inout CnWriter, _ x: Double) {
    if x.isNaN { return w.write("NaN") }
    if x == 0 { return w.write(byte: 48) } // also -0
    if x < 0 { w.write(byte: 45) }
    let a = x.magnitude
    if a.isInfinite { return w.write("Infinity") }
    if a < 9_007_199_254_740_992, a == a.rounded(.towardZero) {
        return w.write(UInt64(a)) // a whole number below 2^53 prints all its digits
    }
    // `description` gives the shortest digits that read back as `a`: "123.5", "1e-07", "1.5e+22", "9007199254740992.0".
    var digits: [UInt8] = [] // the significant digits
    digits.reserveCapacity(24)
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
    if k <= n && n <= 21 {
        for d in digits { w.write(byte: d) }
        for _ in 0..<(n - k) { w.write(byte: 48) }
    } else if 0 < n && n <= 21 {
        for d in digits[..<n] { w.write(byte: d) }
        w.write(byte: 46)
        for d in digits[n...] { w.write(byte: d) }
    } else if -6 < n && n <= 0 {
        w.write("0.")
        for _ in 0..<(-n) { w.write(byte: 48) }
        for d in digits { w.write(byte: d) }
    } else {
        w.write(byte: digits[0])
        if k > 1 {
            w.write(byte: 46)
            for d in digits[1...] { w.write(byte: d) }
        }
        w.write(byte: 101)
        w.write(byte: n - 1 < 0 ? 45 : 43)
        w.write(UInt64((n - 1).magnitude))
    }
}

nonisolated func cnFloatText(_ x: Double) -> String {
    var w = CnWriter(capacity: 32)
    cnWriteFloat(&w, x)
    return w.finish()
}

// MARK: - `string` (`language/numbers-and-text.md`, section 8.5)

/// `a == b` on strings (STR5): equal scalars. The native `==` is canonical equivalence, which equal bytes imply,
/// so its `false` is the answer; its `true` is tested again on the bytes.
nonisolated func cnStrEq(_ a: String, _ b: String) -> Bool {
    if a != b { return false }
    var a = a, b = b // `withUTF8` makes a bridged string native on these copies
    return a.withUTF8 { x in
        b.withUTF8 { y in x.count == y.count && (x.isEmpty || memcmp(x.baseAddress!, y.baseAddress!, x.count) == 0) }
    }
}

/// The order of strings (STR5): the order of their UTF-8 bytes, a prefix first. `-1`, `0` or `1`.
nonisolated func cnStrCompare(_ a: String, _ b: String) -> Int {
    var a = a, b = b
    return a.withUTF8 { x in
        b.withUTF8 { y in
            let n = x.count < y.count ? x.count : y.count
            let c = n == 0 ? 0 : memcmp(x.baseAddress!, y.baseAddress!, n)
            if c != 0 { return c < 0 ? -1 : 1 }
            return x.count < y.count ? -1 : x.count > y.count ? 1 : 0
        }
    }
}

// MARK: - `CnWriter` (`language/numbers-and-text.md`, section 11.5)

/// The bytes of a `CnWriter`, in raw memory.
nonisolated private final class CnWriterBytes {
    var bytes: UnsafeMutablePointer<UInt8>
    var count = 0
    let capacity: Int

    init(capacity: Int) {
        self.capacity = capacity
        bytes = .allocate(capacity: capacity)
    }

    deinit { bytes.deallocate() }
}

/// The byte writer of templates and `print` (STR4): UTF-8 bytes in raw memory, copied on write when the writer
/// is shared. Every write writes whole scalars, so the bytes are valid UTF-8.
nonisolated struct CnWriter {
    private var b: CnWriterBytes

    init() { b = CnWriterBytes(capacity: 16) }

    /// `capacity` is a hint in bytes.
    init(capacity: Int) { b = CnWriterBytes(capacity: capacity < 16 ? 16 : capacity) }

    /// Where `n` more bytes go, in bytes that only this writer holds.
    @inline(__always)
    private mutating func room(_ n: Int) -> UnsafeMutablePointer<UInt8> {
        if !isKnownUniquelyReferenced(&b) || b.count &+ n > b.capacity { grow(n) }
        return b.bytes + b.count
    }

    @inline(never)
    private mutating func grow(_ n: Int) {
        var capacity = b.capacity
        while capacity < b.count + n { capacity *= 2 }
        let new = CnWriterBytes(capacity: capacity)
        new.bytes.initialize(from: b.bytes, count: b.count)
        new.count = b.count
        b = new
    }

    fileprivate mutating func write(byte: UInt8) {
        room(1).initialize(to: byte)
        b.count &+= 1
    }

    private mutating func write(_ bytes: UnsafeBufferPointer<UInt8>) {
        guard let start = bytes.baseAddress, !bytes.isEmpty else { return }
        room(bytes.count).initialize(from: start, count: bytes.count)
        b.count &+= bytes.count
    }

    mutating func write(_ s: String) {
        var s = s
        s.withUTF8 { write($0) }
    }

    mutating func write(_ s: Substring) {
        var s = s
        s.withUTF8 { write($0) }
    }

    mutating func write(_ c: Unicode.Scalar) {
        UTF8.encode(c) { write(byte: $0) }
    }

    /// The decimal digits of NUM5 (section 7.1), with no `String` in between.
    mutating func write(_ n: Int) { writeDigits(UInt64(n.magnitude), negative: n < 0) }

    mutating func write(_ n: Int64) { writeDigits(n.magnitude, negative: n < 0) }

    mutating func write(_ n: UInt64) { writeDigits(n, negative: false) }

    private mutating func writeDigits(_ m: UInt64, negative: Bool) {
        var count = negative ? 2 : 1
        var q = m
        while q >= 10 {
            q /= 10
            count += 1
        }
        let out = room(count)
        if negative { out.initialize(to: 45) }
        var i = count, v = m
        repeat {
            i -= 1
            (out + i).initialize(to: UInt8(truncatingIfNeeded: 48 &+ v % 10))
            v /= 10
        } while v != 0
        b.count &+= count
    }

    /// The text; ends the writer. A template as a value calls it one time, at its end.
    consuming func finish() -> String { toString() }

    /// The text; the writer stays as it was.
    func toString() -> String {
        let count = b.count, bytes = b.bytes
        if count == 0 { return "" }
        return String(unsafeUninitializedCapacity: count) { out in
            out.baseAddress!.initialize(from: bytes, count: count)
            return count
        }
    }

    fileprivate func withBytes<R>(_ body: (UnsafePointer<UInt8>, Int) -> R) -> R {
        withExtendedLifetime(b) { body(b.bytes, b.count) }
    }
}
