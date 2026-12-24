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
#elseif canImport(Android)
import Android
#endif

// Checked unwrap of an optional (ERR2).
nonisolated func cnUnwrap<T>(_ value: T?) -> T {
    guard let value else { cnTrap("null value") }
    return value
}

extension Optional {
    @inline(__always) nonisolated public var cnPlace: Wrapped {
        get {
            if let value = self { return value }
            cnTrap("null value")
        }
        _modify {
            if self == nil { cnTrap("null value") }
            yield &self!
        }
    }
}

// A recursive record field stays a value. Swift's indirect enum supplies the box.
nonisolated indirect enum CnIndirect<Value> {
    case value(Value)

    var value: Value {
        get {
            switch self {
            case .value(let value): return value
            }
        }
        set { self = .value(newValue) }
    }
}

extension CnIndirect: Sendable where Value: Sendable {}

#if canImport(Darwin)
@inline(__always) nonisolated private func cnCPow(_ a: Double, _ b: Double) -> Double { Darwin.pow(a, b) }
@inline(__always) nonisolated func cnSin(_ x: Double) -> Double { Darwin.sin(x) }
@inline(__always) nonisolated func cnCos(_ x: Double) -> Double { Darwin.cos(x) }
@inline(__always) nonisolated func cnTan(_ x: Double) -> Double { Darwin.tan(x) }
@inline(__always) nonisolated func cnAsin(_ x: Double) -> Double { Darwin.asin(x) }
@inline(__always) nonisolated func cnAcos(_ x: Double) -> Double { Darwin.acos(x) }
@inline(__always) nonisolated func cnAtan(_ x: Double) -> Double { Darwin.atan(x) }
@inline(__always) nonisolated func cnExp(_ x: Double) -> Double { Darwin.exp(x) }
@inline(__always) nonisolated func cnLog(_ x: Double) -> Double { Darwin.log(x) }
@inline(__always) nonisolated func cnLog2(_ x: Double) -> Double { Darwin.log2(x) }
@inline(__always) nonisolated func cnLog10(_ x: Double) -> Double { Darwin.log10(x) }
@inline(__always) nonisolated func cnCbrt(_ x: Double) -> Double { Darwin.cbrt(x) }
@inline(__always) nonisolated func cnAtan2(_ y: Double, _ x: Double) -> Double { Darwin.atan2(y, x) }
@inline(__always) nonisolated func cnHypot(_ a: Double, _ b: Double) -> Double { Darwin.hypot(a, b) }
@inline(__always) nonisolated private func cnCFormatFixed(_ p: UnsafeMutablePointer<Swift.CChar>, _ n: Int, _ a: Swift.CVaListPointer) -> Int32 { Darwin.vsnprintf(p, n, "%.*f", a) }
#elseif canImport(Glibc)
@inline(__always) nonisolated private func cnCPow(_ a: Double, _ b: Double) -> Double { Glibc.pow(a, b) }
@inline(__always) nonisolated func cnSin(_ x: Double) -> Double { Glibc.sin(x) }
@inline(__always) nonisolated func cnCos(_ x: Double) -> Double { Glibc.cos(x) }
@inline(__always) nonisolated func cnTan(_ x: Double) -> Double { Glibc.tan(x) }
@inline(__always) nonisolated func cnAsin(_ x: Double) -> Double { Glibc.asin(x) }
@inline(__always) nonisolated func cnAcos(_ x: Double) -> Double { Glibc.acos(x) }
@inline(__always) nonisolated func cnAtan(_ x: Double) -> Double { Glibc.atan(x) }
@inline(__always) nonisolated func cnExp(_ x: Double) -> Double { Glibc.exp(x) }
@inline(__always) nonisolated func cnLog(_ x: Double) -> Double { Glibc.log(x) }
@inline(__always) nonisolated func cnLog2(_ x: Double) -> Double { Glibc.log2(x) }
@inline(__always) nonisolated func cnLog10(_ x: Double) -> Double { Glibc.log10(x) }
@inline(__always) nonisolated func cnCbrt(_ x: Double) -> Double { Glibc.cbrt(x) }
@inline(__always) nonisolated func cnAtan2(_ y: Double, _ x: Double) -> Double { Glibc.atan2(y, x) }
@inline(__always) nonisolated func cnHypot(_ a: Double, _ b: Double) -> Double { Glibc.hypot(a, b) }
@inline(__always) nonisolated private func cnCFormatFixed(_ p: UnsafeMutablePointer<Swift.CChar>, _ n: Int, _ a: Swift.CVaListPointer) -> Int32 { Glibc.vsnprintf(p, n, "%.*f", a) }
#elseif canImport(Musl)
@inline(__always) nonisolated private func cnCPow(_ a: Double, _ b: Double) -> Double { Musl.pow(a, b) }
@inline(__always) nonisolated func cnSin(_ x: Double) -> Double { Musl.sin(x) }
@inline(__always) nonisolated func cnCos(_ x: Double) -> Double { Musl.cos(x) }
@inline(__always) nonisolated func cnTan(_ x: Double) -> Double { Musl.tan(x) }
@inline(__always) nonisolated func cnAsin(_ x: Double) -> Double { Musl.asin(x) }
@inline(__always) nonisolated func cnAcos(_ x: Double) -> Double { Musl.acos(x) }
@inline(__always) nonisolated func cnAtan(_ x: Double) -> Double { Musl.atan(x) }
@inline(__always) nonisolated func cnExp(_ x: Double) -> Double { Musl.exp(x) }
@inline(__always) nonisolated func cnLog(_ x: Double) -> Double { Musl.log(x) }
@inline(__always) nonisolated func cnLog2(_ x: Double) -> Double { Musl.log2(x) }
@inline(__always) nonisolated func cnLog10(_ x: Double) -> Double { Musl.log10(x) }
@inline(__always) nonisolated func cnCbrt(_ x: Double) -> Double { Musl.cbrt(x) }
@inline(__always) nonisolated func cnAtan2(_ y: Double, _ x: Double) -> Double { Musl.atan2(y, x) }
@inline(__always) nonisolated func cnHypot(_ a: Double, _ b: Double) -> Double { Musl.hypot(a, b) }
@inline(__always) nonisolated private func cnCFormatFixed(_ p: UnsafeMutablePointer<Swift.CChar>, _ n: Int, _ a: Swift.CVaListPointer) -> Int32 { Musl.vsnprintf(p, n, "%.*f", a) }
#elseif canImport(Android)
@inline(__always) nonisolated private func cnCPow(_ a: Double, _ b: Double) -> Double { Android.pow(a, b) }
@inline(__always) nonisolated func cnSin(_ x: Double) -> Double { Android.sin(x) }
@inline(__always) nonisolated func cnCos(_ x: Double) -> Double { Android.cos(x) }
@inline(__always) nonisolated func cnTan(_ x: Double) -> Double { Android.tan(x) }
@inline(__always) nonisolated func cnAsin(_ x: Double) -> Double { Android.asin(x) }
@inline(__always) nonisolated func cnAcos(_ x: Double) -> Double { Android.acos(x) }
@inline(__always) nonisolated func cnAtan(_ x: Double) -> Double { Android.atan(x) }
@inline(__always) nonisolated func cnExp(_ x: Double) -> Double { Android.exp(x) }
@inline(__always) nonisolated func cnLog(_ x: Double) -> Double { Android.log(x) }
@inline(__always) nonisolated func cnLog2(_ x: Double) -> Double { Android.log2(x) }
@inline(__always) nonisolated func cnLog10(_ x: Double) -> Double { Android.log10(x) }
@inline(__always) nonisolated func cnCbrt(_ x: Double) -> Double { Android.cbrt(x) }
@inline(__always) nonisolated func cnAtan2(_ y: Double, _ x: Double) -> Double { Android.atan2(y, x) }
@inline(__always) nonisolated func cnHypot(_ a: Double, _ b: Double) -> Double { Android.hypot(a, b) }
@inline(__always) nonisolated private func cnCFormatFixed(_ p: UnsafeMutablePointer<Swift.CChar>, _ n: Int, _ a: Swift.CVaListPointer) -> Int32 { Android.vsnprintf(p, n, "%.*f", a) }
#endif

// An `int` is an `Int` (NUM1), which needs 64 bits (TGT4).
#if _pointerBitWidth(_32)
#error("Canoa output needs a 64-bit Int")
#endif

// MARK: - Standard output, the trap and the start function (`language/execution.md`, sections 3.6, 3.7, 5.5, 5.9)

#if canImport(Darwin)
private typealias CnCThread = Darwin.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Darwin.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Darwin._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Darwin.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Darwin.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Darwin.errno == Darwin.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Darwin.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCRealloc(_ p: Swift.UnsafeMutableRawPointer?, _ n: Int) -> Swift.UnsafeMutableRawPointer? { Darwin.realloc(p, n) }
@inline(__always) nonisolated private func cnCFree(_ p: Swift.UnsafeMutableRawPointer) { Darwin.free(p) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Darwin.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Darwin.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Darwin.signal(Darwin.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Darwin.signal(Darwin.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Darwin.signal(Darwin.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Darwin.signal(Darwin.SIGPIPE, Darwin.SIG_IGN)
}
#elseif canImport(Glibc)
private typealias CnCThread = Glibc.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Glibc.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Glibc._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Glibc.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Glibc.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Glibc.errno == Glibc.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Glibc.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCRealloc(_ p: Swift.UnsafeMutableRawPointer?, _ n: Int) -> Swift.UnsafeMutableRawPointer? { Glibc.realloc(p, n) }
@inline(__always) nonisolated private func cnCFree(_ p: Swift.UnsafeMutableRawPointer) { Glibc.free(p) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Glibc.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Glibc.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Glibc.signal(Glibc.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Glibc.signal(Glibc.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Glibc.signal(Glibc.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Glibc.signal(Glibc.SIGPIPE, Glibc.SIG_IGN)
}
#elseif canImport(Musl)
private typealias CnCThread = Musl.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Musl.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Musl._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Musl.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Musl.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Musl.errno == Musl.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Musl.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCRealloc(_ p: Swift.UnsafeMutableRawPointer?, _ n: Int) -> Swift.UnsafeMutableRawPointer? { Musl.realloc(p, n) }
@inline(__always) nonisolated private func cnCFree(_ p: Swift.UnsafeMutableRawPointer) { Musl.free(p) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Musl.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Musl.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Musl.signal(Musl.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Musl.signal(Musl.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Musl.signal(Musl.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Musl.signal(Musl.SIGPIPE, Musl.SIG_IGN)
}
#elseif canImport(Android)
private typealias CnCThread = Android.pthread_t
@inline(__always) nonisolated private func cnCExit(_ status: Int32) -> Never { Android.exit(status) }
@inline(__always) nonisolated private func cnCExitNow(_ status: Int32) -> Never { Android._exit(status) }
@inline(__always) nonisolated private func cnCIsatty(_ fd: Int32) -> Int32 { Android.isatty(fd) }
@inline(__always) nonisolated private func cnCWrite(_ fd: Int32, _ p: UnsafeRawPointer, _ n: Int) -> Int { Android.write(fd, p, n) }
@inline(__always) nonisolated private func cnCInterrupted() -> Bool { Android.errno == Android.EINTR }
@inline(__always) nonisolated private func cnCMemcmp(_ a: UnsafeRawPointer, _ b: UnsafeRawPointer, _ n: Int) -> Int32 { Android.memcmp(a, b, n) }
@inline(__always) nonisolated private func cnCRealloc(_ p: Swift.UnsafeMutableRawPointer?, _ n: Int) -> Swift.UnsafeMutableRawPointer? { Android.realloc(p, n) }
@inline(__always) nonisolated private func cnCFree(_ p: Swift.UnsafeMutableRawPointer) { Android.free(p) }
@inline(__always) nonisolated private func cnCThread() -> CnCThread { Android.pthread_self() }
@inline(__always) nonisolated private func cnCSameThread(_ a: CnCThread, _ b: CnCThread) -> Bool { Android.pthread_equal(a, b) != 0 }
nonisolated private func cnCHandleSignals() {
    _ = Android.signal(Android.SIGILL, { (s: Int32) in cnOnSignal(s) })
    _ = Android.signal(Android.SIGTRAP, { (s: Int32) in cnOnSignal(s) })
    _ = Android.signal(Android.SIGABRT, { (s: Int32) in cnOnSignal(s) })
    _ = Android.signal(Android.SIGPIPE, Android.SIG_IGN)
}
#endif

nonisolated(unsafe) var cnUnderMain: Bool = false
nonisolated(unsafe) var cnTerminal: Bool = false
nonisolated(unsafe) private var cnMainThread: CnCThread? = nil
nonisolated(unsafe) var cnOut: CnWriter = CnWriter(capacity: 65536)
nonisolated(unsafe) var cnArgs: [String] = []
nonisolated let cnOutMax: Int = 65536

@inline(__always) nonisolated func cnOnMainThread() -> Bool {
    if let t = cnMainThread {
        return cnCSameThread(cnCThread(), t)
    }
    return false
}

/// On Linux the main actor leaves the first thread at its first wait, so each start and each resumption of a
/// task names the thread that the main actor has now.
@MainActor func cnResumed() {
    if cnUnderMain {
        cnMainThread = cnCThread()
    }
}

nonisolated func cnWriteFd(_ fd: Int32, _ w: borrowing CnWriter) {
    w.withBytes { (p: UnsafeRawBufferPointer) in
        var done: Int = 0
        while done < p.count {
            let n: Int = cnCWrite(fd, p.baseAddress! + done, p.count - done)
            if n > 0 {
                done += n
            } else if n < 0 && cnCInterrupted() {
                continue
            } else {
                return
            }
        }
    }
}

nonisolated public func cnFlush() {
    if cnOut.count > 0 {
        cnWriteFd(1, cnOut)
        cnOut.clear()
    }
}

@inline(__always) nonisolated public func cnFlushOut() {
    if cnOut.count > 0 {
        cnFlush()
    }
}

nonisolated public func cnPrint(_ body: (inout CnWriter) -> Void) {
    var w = CnWriter(capacity: 64)
    body(&w)
    w.writeByte(10)
    if cnUnderMain && cnOnMainThread() {
        if cnOut.count + w.count > cnOutMax { cnFlush() }
        if w.count > cnOutMax { cnWriteFd(1, w) }
        else {
            let wasEmpty = cnOut.count == 0
            cnOut.append(w)
            if cnTerminal { cnFlush() }
            else if wasEmpty { Task { @MainActor in cnFlush() } }
        }
    } else {
        cnWriteFd(1, w)
    }
}

nonisolated public func cnTrap(_ text: String) -> Never {
    let line: String = "canoa: trap: " + text
    if cnUnderMain {
        cnTestTrapLine(line)
        if cnOnMainThread() {
            cnFlush()
        }
        var w = CnWriter()
        w.write(line)
        w.writeByte(10)
        cnWriteFd(2, w)
        cnCExit(70)
    }
    fatalError(line)
}

nonisolated public func cnWriteProtocolText(_ w: inout CnWriter, _ text: String) {
    for c in text.unicodeScalars {
        if c == "\n" {
            w.write("\\n")
        } else {
            w.write(c)
        }
    }
}

/// A value that the diagnostics of swiftc do not compute: a constant condition gives no warning. The optimizer does.
@inline(__always) nonisolated public func cnKnown<T>(_ value: T) -> T { value }

nonisolated public func cnUnreachable() -> Never {
    fatalError("canoa: internal error: unreachable code")
}

nonisolated public func cnLimit(_ text: String) -> Never {
    cnTestTrapLine("canoa: limit: " + text)
    cnCurrentTest = nil
    fatalError("canoa: limit: " + text)
}

nonisolated private func cnOnSignal(_ signal: Int32) {
    cnTestTrapLine("canoa: trap: foreign exception")
    cnWriteFd(1, cnOut)
    cnCExitNow(70)
}

@MainActor public func cnStart(_ args: [String]) {
    cnUnderMain = true
    cnMainThread = cnCThread()
    cnTerminal = cnCIsatty(1) != 0
    cnArgs = args.count > 0 ? Array(args.dropFirst()) : []
    cnCHandleSignals()
}

@MainActor public func cnEnd(_ status: Int32) -> Int32 {
    cnFlush()
    return status
}

nonisolated public func cnStatus(_ n: Int) -> Int32 {
    if n < 0 || n > 255 {
        cnTrap("conversion out of range")
    }
    return Int32(n)
}


/// `process.exit(code)`.
nonisolated public func cnExit(_ code: Int) -> Never {
    let status = cnStatus(code)
    if cnOnMainThread() {
        cnFlush()
    }
    cnCExit(status)
}

/// `env.get(name)`; each invalid sequence of the value becomes U+FFFD (CD-prelude-33).
nonisolated public func cnEnvGet(_ name: String) -> String? {
    if name.isEmpty || name.utf8.contains(where: { $0 == 0x3D || $0 == 0 }) { return nil }
    return getenv(name).map { String(cString: $0) }
}

/// `html.escape(text)`; the input itself when nothing changes (CD-prelude-35).
nonisolated public func cnHtmlEscape(_ text: String) -> String {
    func entity(_ byte: UInt8) -> Swift.StaticString? {
        switch byte {
        case 0x22: return "&quot;"
        case 0x26: return "&amp;"
        case 0x27: return "&#39;"
        case 0x3C: return "&lt;"
        case 0x3E: return "&gt;"
        default: return nil
        }
    }
    let bytes = text.utf8
    guard var at = bytes.firstIndex(where: { entity($0) != nil }) else { return text }
    var out = ""
    var from = bytes.startIndex
    while true {
        out += text[from..<at]
        out += entity(bytes[at])!.description
        from = bytes.index(after: at)
        guard let next = bytes[from...].firstIndex(where: { entity($0) != nil }) else { break }
        at = next
    }
    out += text[from...]
    return out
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
    if cnOutside(v) { cnTrap("conversion out of range") }
    return v
}

// MARK: - `int` (`language/numbers-and-text.md`, sections 6.1 and 14.1)

/// Whether `r` is outside the range of NUM1: one compare, so that a checked operation stays small enough for the
/// early inlining of swiftc.
@inline(__always)
nonisolated private func cnOutside(_ r: Int) -> Bool {
    UInt(bitPattern: r &+ 9_007_199_254_740_991) > 18_014_398_509_481_982
}

/// Checked `+`: two values of the range add to less than 2^54, so `&+` never wraps and one range test is exact.
@inline(__always)
nonisolated func cnIntAdd(_ a: Int, _ b: Int) -> Int {
    let r = a &+ b
    if cnOutside(r) { cnTrap("integer overflow") }
    return r
}

@inline(__always)
nonisolated func cnIntSub(_ a: Int, _ b: Int) -> Int {
    let r = a &- b
    if cnOutside(r) { cnTrap("integer overflow") }
    return r
}

/// Checked `*`: a product can wrap 64 bits and land in the range, so the overflow of the word is tested first.
@inline(__always)
nonisolated func cnIntMul(_ a: Int, _ b: Int) -> Int {
    let (r, over) = a.multipliedReportingOverflow(by: b)
    if over || cnOutside(r) { cnTrap("integer overflow") }
    return r
}

/// Check UTF-8 units so only ASCII digits are accepted (NUM5).
nonisolated func cnParseInt(_ text: String) -> Int? { cnStrBytes(text, cnBytesInt) }

/// One pass over the bytes: an optional `-`, then digits, within the range of NUM1.
@inline(__always)
nonisolated private func cnBytesInt(_ bytes: UnsafeBufferPointer<UInt8>) -> Int? {
    let negative = bytes.first == 45
    var at = negative ? 1 : 0, value = 0
    if at == bytes.count { return nil }
    while at < bytes.count {
        let digit = bytes[at] &- 48
        if digit > 9 { return nil }
        value = value &* 10 &+ Int(digit)
        if value > 9_007_199_254_740_991 { return nil }
        at &+= 1
    }
    return negative ? 0 &- value : value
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
    if cnOutside(r) { cnTrap("index out of range") }
    return r
}

@inline(__always)
nonisolated func cnIdxCheckedMul(_ a: Int, _ b: Int) -> Int {
    let (r, over) = a.multipliedReportingOverflow(by: b)
    if over || cnOutside(r) { cnTrap("index out of range") }
    return r
}

/// A rounded `float` to `int` (`Math.floor`, `Math.ceil`, `Math.trunc`, `Math.round`): traps on NaN and out of range.
@inline(__always)
nonisolated func cnIntFromFloat(_ x: Double) -> Int {
    if !(x >= -9_007_199_254_740_991.0 && x <= 9_007_199_254_740_991.0) { cnTrap("conversion out of range") }
    return Int(x)
}

// MARK: - The fixed widths (`language/numbers-and-text.md`, sections 6.3 and 6.5)

/// `a.div(b)`: toward zero; `MIN.div(-1)` is `MIN`.
@inline(__always)
nonisolated func cnWrapDiv<T: Swift.FixedWidthInteger>(_ a: T, _ b: T) -> T {
    if b == 0 { cnTrap("division by zero") }
    return a.dividedReportingOverflow(by: b).partialValue
}

/// `a % b`: the sign of `a`; `MIN % -1` is 0.
@inline(__always)
nonisolated func cnWrapRem<T: Swift.FixedWidthInteger>(_ a: T, _ b: T) -> T {
    if b == 0 { cnTrap("division by zero") }
    return a.remainderReportingOverflow(dividingBy: b).partialValue
}

@inline(__always)
nonisolated func cnWrapAbs<T: Swift.FixedWidthInteger & Swift.SignedInteger>(_ a: T) -> T { a < 0 ? 0 &- a : a }

/// `T(x)` with `fitTest`.
@inline(__always)
nonisolated func cnFit<T: Swift.FixedWidthInteger, U: Swift.BinaryInteger>(_ x: U, _ type: T.Type) -> T {
    guard let value = T(exactly: x) else { cnTrap("conversion out of range") }
    return value
}

@inline(__always)
nonisolated func cnIntFromI64(_ x: Int64) -> Int { cnIntIn(Int(x)) }

@inline(__always)
nonisolated func cnIntFromU64(_ x: UInt64) -> Int {
    if x > 9_007_199_254_740_991 { cnTrap("conversion out of range") }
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
    return cnCPow(a, b)
}

@inline(__always)
nonisolated func cnFloatSign(_ x: Double) -> Double { x > 0 ? 1 : x < 0 ? -1 : x }

/// `Math.min` of ECMAScript: NaN wins, and `-0.0` is below `0.0`.
@inline(__always)
nonisolated func cnFloatMin(_ a: Double, _ b: Double) -> Double {
    a.isNaN || a < b || (a == b && a.sign == .minus) ? a : b
}

@inline(__always)
nonisolated func cnFloatMax(_ a: Double, _ b: Double) -> Double {
    a.isNaN || a > b || (a == b && a.sign == .plus) ? a : b
}

@inline(__always)
nonisolated func cnCharFrom(_ n: Int) -> Unicode.Scalar {
    guard let code = UInt32(exactly: n), let c = Unicode.Scalar(code) else { cnTrap("invalid char") }
    return c
}

/// The whole text is a decimal number or one of the three names (NUM5).
nonisolated func cnParseFloat(_ text: String) -> Double? {
    if cnStrBytes(text, cnBytesDecimal) { return Double(text) }
    return cnStrEq(text, "NaN") ? .nan : cnStrEq(text, "Infinity") ? .infinity
        : cnStrEq(text, "-Infinity") ? -.infinity : nil
}

nonisolated private func cnBytesDecimal(_ t: UnsafeBufferPointer<UInt8>) -> Bool {
    var i = t.first == 45 ? 1 : 0
    func digits() -> Bool {
        let start = i
        while i < t.count, t[i] &- 48 <= 9 { i += 1 }
        return i > start
    }
    if !digits() { return false }
    if i < t.count, t[i] == 46 {
        i += 1
        if !digits() { return false }
    }
    if i < t.count, t[i] == 101 || t[i] == 69 {
        i += 1
        if i < t.count, t[i] == 43 || t[i] == 45 { i += 1 }
        if !digits() { return false }
    }
    return i == t.count
}

/// The digits of `a` with `d` places, the exact value with a half to even.
nonisolated private func cnFixedDigits(_ a: Double, _ d: Int) -> [UInt8] {
    var buffer = [Swift.CChar](repeating: 0, count: 512)
    let n = Swift.withVaList([Int32(d), a]) { list in
        buffer.withUnsafeMutableBufferPointer { cnCFormatFixed($0.baseAddress!, $0.count, list) }
    }
    return buffer[..<Int(n)].map { UInt8(bitPattern: $0) }
}

/// `x.toFixed(d)` (NUM6; section 7.3).
nonisolated func cnWriteFixed(_ w: inout CnWriter, _ x: Double, _ d: Int) {
    if d < 0 || d > 100 { cnTrap("invalid argument") }
    let a = x.magnitude
    if !a.isFinite || a >= 1e21 { return cnWriteFloat(&w, x) }
    if x < 0 { w.write(byte: 45) }
    // The last bit of `a` is the place `2^-f`, so `a` has `f` decimal digits: at `d + 1` a tie.
    let mantissa = a.significandBitPattern | (a.isNormal ? 1 << 52 : 0)
    if a == 0 || -Int(a.ulp.exponent) - mantissa.trailingZeroBitCount != d + 1 {
        for digit in cnFixedDigits(a, d) { w.write(byte: digit) }
        return
    }
    var text = cnFixedDigits(a, d + 1)
    text.removeLast()
    if d == 0 { text.removeLast() }
    var i = text.count
    while true {
        if i == 0 {
            text.insert(49, at: 0)
            break
        }
        i -= 1
        if text[i] == 46 { continue }
        if text[i] != 57 {
            text[i] += 1
            break
        }
        text[i] = 48
    }
    for digit in text { w.write(byte: digit) }
}

nonisolated func cnToFixed(_ x: Double, _ d: Int) -> String {
    var w = CnWriter(capacity: 32)
    cnWriteFixed(&w, x, d)
    return w.finish()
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

/// `a == b` on strings (STR5): equal scalars. Two values with the same 16 bytes of representation hold the same
/// bytes. The native `==` is canonical equivalence, which equal bytes imply, so its `false` is the answer; its
/// `true` is tested again on the bytes.
nonisolated func cnStrEq(_ a: String, _ b: String) -> Bool {
    if Swift.MemoryLayout<String>.size == 16,
        Swift.unsafeBitCast(a, to: (UInt64, UInt64).self) == Swift.unsafeBitCast(b, to: (UInt64, UInt64).self) { return true }
    if a != b { return false }
    var a = a, b = b // `withUTF8` makes a bridged string native on these copies
    return a.withUTF8 { x in
        b.withUTF8 { y in x.count == y.count && (x.isEmpty || cnCMemcmp(x.baseAddress!, y.baseAddress!, x.count) == 0) }
    }
}

/// The order of strings (STR5): the order of their UTF-8 bytes, a prefix first. `-1`, `0` or `1`.
nonisolated func cnStrCompare(_ a: String, _ b: String) -> Int {
    cnStrBytes(a) { x in cnStrBytes(b) { y in cnBytesCompare(x, y) } }
}

nonisolated private func cnBytesCompare(_ x: UnsafeBufferPointer<UInt8>, _ y: UnsafeBufferPointer<UInt8>) -> Int {
    let n = x.count < y.count ? x.count : y.count
    let c = n == 0 ? 0 : cnCMemcmp(x.baseAddress!, y.baseAddress!, n)
    if c != 0 { return c < 0 ? -1 : 1 }
    return x.count < y.count ? -1 : x.count > y.count ? 1 : 0
}

/// The UTF-8 bytes of `s`. Only a bridged string has none in place; `withUTF8` copies it.
@inline(__always)
nonisolated private func cnStrBytes<R>(_ s: String, _ body: (UnsafeBufferPointer<UInt8>) -> R) -> R {
    if let result = s.utf8.withContiguousStorageIfAvailable(body) { return result }
    return cnBridgedBytes(s, body)
}

@inline(never)
nonisolated private func cnBridgedBytes<R>(_ s: String, _ body: (UnsafeBufferPointer<UInt8>) -> R) -> R {
    var s = s
    return s.withUTF8(body)
}

/// Whether the bytes of `t` stand in `s` at `at`.
@inline(__always)
nonisolated private func cnBytesHold(_ s: UnsafeBufferPointer<UInt8>, _ at: Int, _ t: UnsafeBufferPointer<UInt8>) -> Bool {
    at >= 0 && t.count <= s.count &- at && (t.isEmpty || cnCMemcmp(s.baseAddress! + at, t.baseAddress!, t.count) == 0)
}

/// The first place of `t`, which is not empty, in `s` from `from`, or `nil`.
nonisolated private func cnBytesFind(_ s: UnsafeBufferPointer<UInt8>, _ t: UnsafeBufferPointer<UInt8>, _ from: Int) -> Int? {
    let first = t[0]
    var at = from
    while at &+ t.count <= s.count {
        if s[at] == first, cnBytesHold(s, at, t) { return at }
        at &+= 1
    }
    return nil
}

// MARK: - The methods of `string` (`language/numbers-and-text.md`, sections 9 and 10)

/// The index of the scalar position `p`, at most the end.
nonisolated private func cnStrPosition(_ s: String, _ p: Int) -> String.Index {
    let scalars = s.unicodeScalars
    return scalars.index(scalars.startIndex, offsetBy: p, limitedBy: scalars.endIndex) ?? scalars.endIndex
}

nonisolated func cnStrAt(_ s: String, _ i: Int) -> Unicode.Scalar? {
    let p = i < 0 ? s.unicodeScalars.count + i : i
    if p < 0 { return nil }
    let at = cnStrPosition(s, p)
    return at == s.endIndex ? nil : s.unicodeScalars[at]
}

nonisolated func cnStrSlice(_ s: String, _ a: Int, _ b: Int) -> Substring {
    let n = a < 0 || b < 0 ? s.unicodeScalars.count : 0
    let from = a < 0 ? Swift.max(n + a, 0) : a
    let to = b < 0 ? Swift.max(n + b, 0) : b
    if from >= to { return "" }
    return Substring(s.unicodeScalars[cnStrPosition(s, from)..<cnStrPosition(s, to)])
}

/// The place of `t` in `s` from `start`, by UTF-8 bytes: no canonical equivalence (STR5).
nonisolated private func cnStrFind(_ s: String, _ t: String, _ start: String.Index) -> Swift.Range<String.Index>? {
    let text = s.utf8, search = t.utf8
    guard let first = search.first else { return start..<start }
    var at = start
    while let found = text[at...].firstIndex(of: first) {
        var i = found, j = search.startIndex
        while j != search.endIndex, i != text.endIndex, text[i] == search[j] {
            text.formIndex(after: &i)
            search.formIndex(after: &j)
        }
        if j == search.endIndex { return found..<i }
        if i == text.endIndex { return nil }
        at = text.index(after: found)
    }
    return nil
}

nonisolated private func cnStrFindLast(_ s: String, _ t: String) -> Swift.Range<String.Index>? {
    let text = s.utf8, size = t.utf8.count
    guard var at = text.index(text.endIndex, offsetBy: -size, limitedBy: text.startIndex) else { return nil }
    while true {
        if text[at...].starts(with: t.utf8) { return at..<text.index(at, offsetBy: size) }
        if at == text.startIndex { return nil }
        text.formIndex(before: &at)
    }
}

nonisolated func cnStrIndexOf(_ s: String, _ t: String) -> Int? {
    cnStrFind(s, t, s.startIndex).map { s.unicodeScalars[..<$0.lowerBound].count }
}

nonisolated func cnStrLastIndexOf(_ s: String, _ t: String) -> Int? {
    cnStrFindLast(s, t).map { s.unicodeScalars[..<$0.lowerBound].count }
}

nonisolated func cnStrIncludes(_ s: String, _ t: String) -> Bool {
    cnStrBytes(s) { s in cnStrBytes(t) { t in t.isEmpty || cnBytesFind(s, t, 0) != nil } }
}

nonisolated func cnStrStartsWith(_ s: String, _ t: String) -> Bool {
    cnStrBytes(s) { s in cnStrBytes(t) { t in cnBytesHold(s, 0, t) } }
}

nonisolated func cnStrEndsWith(_ s: String, _ t: String) -> Bool {
    cnStrBytes(s) { s in cnStrBytes(t) { t in cnBytesHold(s, s.count - t.count, t) } }
}

nonisolated func cnStrBefore(_ s: String, _ t: String) -> Substring? {
    cnStrFind(s, t, s.startIndex).map { s[..<$0.lowerBound] }
}

nonisolated func cnStrAfter(_ s: String, _ t: String) -> Substring? {
    cnStrFind(s, t, s.startIndex).map { s[$0.upperBound...] }
}

nonisolated func cnStrBeforeLast(_ s: String, _ t: String) -> Substring? {
    cnStrFindLast(s, t).map { s[..<$0.lowerBound] }
}

nonisolated func cnStrAfterLast(_ s: String, _ t: String) -> Substring? {
    cnStrFindLast(s, t).map { s[$0.upperBound...] }
}

nonisolated func cnStrStripPrefix(_ s: String, _ t: String) -> Substring? {
    cnStrStartsWith(s, t) ? s[s.utf8.index(s.startIndex, offsetBy: t.utf8.count)...] : nil
}

nonisolated func cnStrStripSuffix(_ s: String, _ t: String) -> Substring? {
    cnStrEndsWith(s, t) ? s[..<s.utf8.index(s.endIndex, offsetBy: -t.utf8.count)] : nil
}

nonisolated func cnStrSplitOnce(_ s: String, _ t: String) -> CnTuple2<String, String>? {
    cnStrFind(s, t, s.startIndex).map { CnTuple2(String(s[..<$0.lowerBound]), String(s[$0.upperBound...])) }
}

nonisolated func cnStrSplit(_ s: String, _ t: String) -> [String] {
    if t.isEmpty { cnTrap("invalid argument") }
    return cnStrBytes(s) { bytes in
        cnStrBytes(t) { search in
            // The first pass counts the parts, so the array is allocated once.
            var count = 1, at = 0
            while let end = cnBytesFind(bytes, search, at) {
                count += 1
                at = end &+ search.count
            }
            var parts: [String] = []
            parts.reserveCapacity(count)
            at = 0
            // A match of valid UTF-8 starts and ends on scalar boundaries, so each part is valid UTF-8.
            while let end = cnBytesFind(bytes, search, at) {
                parts.append(String(decoding: UnsafeBufferPointer(rebasing: bytes[at..<end]), as: UTF8.self))
                at = end &+ search.count
            }
            parts.append(String(decoding: UnsafeBufferPointer(rebasing: bytes[at...]), as: UTF8.self))
            return parts
        }
    }
}

/// A part of a `CnText`: the range of its UTF-8 bytes.
nonisolated struct CnPart: Sendable {
    let from: Int
    let to: Int
    var isEmpty: Bool { @inline(__always) get { from == to } }
}

/// The bytes of a text whose `split` keeps ranges (`targets/swift.md`, section 7.8). A read of a part counts no
/// reference and tests no form of `String`.
nonisolated struct CnText: ~Swift.Copyable {
    private let bytes: UnsafeBufferPointer<UInt8>

    init(_ text: String) {
        bytes = cnStrBytes(text) { source in
            let copy = UnsafeMutableBufferPointer<UInt8>.allocate(capacity: source.count)
            _ = copy.initialize(from: source)
            return UnsafeBufferPointer(copy)
        }
    }

    deinit { bytes.deallocate() }

    /// The whole text.
    var all: CnPart { @inline(__always) get { CnPart(from: 0, to: bytes.count) } }

    @inline(__always)
    private borrowing func slice(_ p: CnPart) -> UnsafeBufferPointer<UInt8> {
        UnsafeBufferPointer(rebasing: bytes[p.from..<p.to])
    }

    /// The end of the part of `p` that starts at `from`: the next match of `by`, or the end of `p`.
    @inline(__always)
    fileprivate borrowing func end(_ from: Int, _ to: Int, _ by: String, _ first: UInt8, _ width: Int) -> Int {
        if width != 1 { return find(from, to, by) }
        var at = from
        while at < to, bytes[at] != first { at &+= 1 }
        return at
    }

    @inline(never)
    private borrowing func find(_ from: Int, _ to: Int, _ by: String) -> Int {
        let text = slice(CnPart(from: 0, to: to))
        return cnStrBytes(by) { cnBytesFind(text, $0, from) ?? to }
    }

    borrowing func string(_ p: CnPart) -> String { String(decoding: slice(p), as: UTF8.self) }

    borrowing func int(_ p: CnPart) -> Int? { cnBytesInt(slice(p)) }

    borrowing func float(_ p: CnPart) -> Double? { cnParseFloat(string(p)) }

    /// The number of scalars: a byte `10xxxxxx` starts none.
    borrowing func count(_ p: CnPart) -> Int {
        var count = 0
        for byte in slice(p) where byte & 0xC0 != 0x80 { count &+= 1 }
        return count
    }

    @inline(__always)
    borrowing func startsWith(_ p: CnPart, _ t: String) -> Bool {
        let text = slice(p)
        return cnStrBytes(t) { cnBytesHold(text, 0, $0) }
    }

    @inline(__always)
    borrowing func endsWith(_ p: CnPart, _ t: String) -> Bool {
        let text = slice(p)
        return cnStrBytes(t) { cnBytesHold(text, text.count - $0.count, $0) }
    }

    borrowing func includes(_ p: CnPart, _ t: String) -> Bool {
        let text = slice(p)
        return cnStrBytes(t) { $0.isEmpty || cnBytesFind(text, $0, 0) != nil }
    }

    @inline(__always)
    borrowing func equals(_ p: CnPart, _ t: String) -> Bool {
        let text = slice(p)
        return cnStrBytes(t) { text.count == $0.count && cnBytesHold(text, 0, $0) }
    }

    borrowing func compare(_ p: CnPart, _ t: String) -> Int {
        let text = slice(p)
        return cnStrBytes(t) { cnBytesCompare(text, $0) }
    }
}

/// The parts of a `split`, found one by one.
nonisolated struct CnParts {
    private let by: String
    private let first: UInt8
    fileprivate let width: Int
    private var from: Int
    private let to: Int

    @inline(__always)
    init(_ text: borrowing CnText, _ p: CnPart, _ by: String) {
        guard let first = by.utf8.first else { cnTrap("invalid argument") }
        self.by = by
        self.first = first
        width = by.utf8.count
        from = p.from
        to = p.to
    }

    @inline(__always)
    mutating func next(_ text: borrowing CnText) -> CnPart? {
        if from > to { return nil }
        let part = CnPart(from: from, to: text.end(from, to, by, first, width))
        // The part after the last match ends the text, so the next start is past the end.
        from = part.to &+ (part.to == to ? 1 : width)
        return part
    }
}

/// The parts of a `split` that an index reads. The ends of the first four parts need no allocation.
nonisolated struct CnPartList: ~Swift.Copyable {
    private let from: Int
    private let width: Int
    private(set) var count = 0
    private var end0 = 0, end1 = 0, end2 = 0, end3 = 0
    private var more: UnsafeMutablePointer<Int>? = nil

    @inline(__always)
    init(_ text: borrowing CnText, _ p: CnPart, _ by: String) {
        var parts = CnParts(text, p, by)
        from = p.from
        width = parts.width
        while let part = parts.next(text) { add(part.to) }
    }

    deinit { if let more { more.deallocate() } }

    @inline(__always)
    private mutating func add(_ end: Int) {
        switch count {
        case 0: end0 = end
        case 1: end1 = end
        case 2: end2 = end
        case 3: end3 = end
        default: addMore(end)
        }
        count &+= 1
    }

    /// `more` has room for 8 ends, then for the next power of two.
    @inline(never)
    private mutating func addMore(_ end: Int) {
        let n = count - 4
        if n == 0 || n >= 8 && n & (n - 1) == 0 {
            let room = UnsafeMutablePointer<Int>.allocate(capacity: n == 0 ? 8 : n * 2)
            if let more {
                room.initialize(from: more, count: n)
                more.deallocate()
            }
            more = room
        }
        (more! + n).initialize(to: end)
    }

    @inline(__always)
    private borrowing func end(_ i: Int) -> Int {
        switch i {
        case 0: end0
        case 1: end1
        case 2: end2
        case 3: end3
        default: more![i &- 4]
        }
    }

    /// `i` is an index of the list: the printed text tests it.
    subscript(_ i: Int) -> CnPart {
        @inline(__always) get { CnPart(from: i == 0 ? from : end(i &- 1) &+ width, to: end(i)) }
    }
}

nonisolated func cnStrLines(_ s: String) -> [String] {
    var parts = s.utf8.split(separator: 10, omittingEmptySubsequences: false).map { Substring($0) }
    let last = parts.removeLast()
    var lines = parts.map { String($0.utf8.last == 13 ? Substring($0.utf8.dropLast()) : $0) }
    if !last.isEmpty { lines.append(String(last)) }
    return lines
}

/// The white space of ECMAScript (STR3).
nonisolated private func cnIsSpace(_ c: Unicode.Scalar) -> Bool {
    switch c.value {
    case 0x9...0xD, 0x20, 0xA0, 0x1680, 0x2000...0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF: true
    default: false
    }
}

nonisolated func cnStrTrimStart(_ s: String) -> Substring {
    Substring(s.unicodeScalars.drop(while: cnIsSpace))
}

nonisolated func cnStrTrimEnd(_ s: String) -> Substring { cnTrimEnd(s[...]) }

nonisolated func cnStrTrim(_ s: String) -> Substring { cnTrimEnd(cnStrTrimStart(s)) }

nonisolated private func cnTrimEnd(_ s: Substring) -> Substring {
    let scalars = s.unicodeScalars
    guard let last = scalars.lastIndex(where: { !cnIsSpace($0) }) else { return "" }
    return Substring(scalars[...last])
}

/// `r` is read with the four patterns of `$` (section 10.7).
nonisolated func cnStrReplaceAll(_ s: String, _ t: String, _ r: String) -> String {
    var out = String.UnicodeScalarView()
    let replacement = Array(r.unicodeScalars)
    func insert(_ match: Swift.Range<String.Index>) {
        var i = 0
        while i < replacement.count {
            let next = i + 1 < replacement.count ? replacement[i + 1] : " "
            if replacement[i] == "$", next == "$" || next == "&" || next == "`" || next == "'" {
                switch next {
                case "&": out.append(contentsOf: t.unicodeScalars)
                case "`": out.append(contentsOf: s.unicodeScalars[..<match.lowerBound])
                case "'": out.append(contentsOf: s.unicodeScalars[match.upperBound...])
                default: out.append("$")
                }
                i += 2
            } else {
                out.append(replacement[i])
                i += 1
            }
        }
    }
    if t.isEmpty {
        for at in s.unicodeScalars.indices {
            insert(at..<at)
            out.append(s.unicodeScalars[at])
        }
        insert(s.endIndex..<s.endIndex)
        return String(out)
    }
    var start = s.startIndex
    while let found = cnStrFind(s, t, start) {
        out.append(contentsOf: s.unicodeScalars[start..<found.lowerBound])
        insert(found)
        start = found.upperBound
    }
    out.append(contentsOf: s.unicodeScalars[start...])
    return String(out)
}

/// The native mapping has no `Final_Sigma` (section 10.8).
nonisolated func cnStrLower(_ s: String) -> String {
    guard s.unicodeScalars.contains("\u{3A3}") else { return s.lowercased() }
    let scalars = Array(s.unicodeScalars)
    func cased(_ range: some Sequence<Int>) -> Bool {
        for i in range where !scalars[i].properties.isCaseIgnorable { return scalars[i].properties.isCased }
        return false
    }
    var out = ""
    for (i, c) in scalars.enumerated() {
        if c == "\u{3A3}" {
            let final = cased((0..<i).reversed()) && !cased((i + 1)..<scalars.count)
            out.unicodeScalars.append(final ? "\u{3C2}" : "\u{3C3}")
        } else {
            out.unicodeScalars.append(contentsOf: c.properties.lowercaseMapping.unicodeScalars)
        }
    }
    return out
}

/// The scalars that fill `s` up to `n`.
nonisolated private func cnStrFill(_ s: String, _ n: Int, _ f: String) -> String {
    let m = n - s.unicodeScalars.count
    if m <= 0 || f.isEmpty { return "" }
    let fill = Array(f.unicodeScalars)
    var out = String.UnicodeScalarView()
    for i in 0..<m { out.append(fill[i % fill.count]) }
    return String(out)
}

nonisolated func cnStrPadStart(_ s: String, _ n: Int, _ f: String) -> String { cnStrFill(s, n, f) + s }

nonisolated func cnStrPadEnd(_ s: String, _ n: Int, _ f: String) -> String { s + cnStrFill(s, n, f) }

nonisolated func cnStrRepeat(_ s: String, _ n: Int) -> String {
    if n < 0 { cnTrap("invalid argument") }
    return s.isEmpty ? "" : String(repeating: s, count: n)
}

// MARK: - `CnWriter` (`language/numbers-and-text.md`, section 11.5)

/// The bytes of a `CnWriter`, in raw memory.
nonisolated private final class CnWriterBytes {
    @exclusivity(unchecked) var bytes: UnsafeMutablePointer<UInt8>
    @exclusivity(unchecked) var count = 0
    @exclusivity(unchecked) var capacity: Int

    init(capacity: Int) {
        self.capacity = capacity
        bytes = CnWriterBytes.resized(nil, capacity)
    }

    deinit { cnCFree(bytes) }

    /// Moves the bytes to a block of `capacity` bytes; a large block stays in its place, so no copy of it exists.
    func resize(_ capacity: Int) {
        bytes = CnWriterBytes.resized(bytes, capacity)
        self.capacity = capacity
    }

    private static func resized(_ old: UnsafeMutablePointer<UInt8>?, _ capacity: Int) -> UnsafeMutablePointer<UInt8> {
        guard let new = cnCRealloc(old, capacity) else { fatalError("canoa: out of memory") }
        return new.assumingMemoryBound(to: UInt8.self)
    }
}

/// The byte writer of templates and `print` (STR4): UTF-8 bytes in raw memory, copied on write when the writer
/// is shared. Every write writes whole scalars, so the bytes are valid UTF-8.
nonisolated public struct CnWriter: @unchecked Sendable {
    private var b: CnWriterBytes

    public init() { b = CnWriterBytes(capacity: 16) }

    /// `capacity` is a hint in bytes.
    public init(capacity: Int) { b = CnWriterBytes(capacity: capacity < 16 ? 16 : capacity) }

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
        if isKnownUniquelyReferenced(&b) { return b.resize(capacity) }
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

    public mutating func write(_ s: String) {
        var s = s
        s.withUTF8 { write($0) }
    }

    public mutating func write(_ s: Substring) {
        var s = s
        s.withUTF8 { write($0) }
    }

    public mutating func write(_ c: Unicode.Scalar) {
        UTF8.encode(c) { write(byte: $0) }
    }

    /// The decimal digits of NUM5 (section 7.1), with no `String` in between.
    public mutating func write(_ n: Int) { writeDigits(UInt64(n.magnitude), negative: n < 0) }

    public mutating func write(_ n: Int64) { writeDigits(n.magnitude, negative: n < 0) }

    public mutating func write(_ n: UInt64) { writeDigits(n, negative: false) }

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
    public consuming func finish() -> String {
        let part = 1 << 20, count = b.count
        if count <= part || !isKnownUniquelyReferenced(&b) { return toString() }
        let b = b
        return String(unsafeUninitializedCapacity: count) { out in
            // Part by part from the end, and each part is free again at once: a long text does not stand here twice.
            while b.count > 0 {
                let from = (b.count - 1) / part * part
                (out.baseAddress! + from).initialize(from: b.bytes + from, count: b.count - from)
                b.count = from
                b.resize(from + 1)
            }
            return count
        }
    }

    /// The text; the writer stays as it was.
    public func toString() -> String {
        let count = b.count, bytes = b.bytes
        if count == 0 { return "" }
        return String(unsafeUninitializedCapacity: count) { out in
            out.baseAddress!.initialize(from: bytes, count: count)
            return count
        }
    }

    public var count: Int { b.count }
    public mutating func writeByte(_ byte: UInt8) { write(byte: byte) }
    public mutating func clear() { if !isKnownUniquelyReferenced(&b) { b = CnWriterBytes(capacity: b.capacity) } else { b.count = 0 } }
    public mutating func append(_ other: borrowing CnWriter) { other.withBytes { p in
        guard let start = p.baseAddress, !p.isEmpty else { return }
        room(p.count).initialize(from: start.assumingMemoryBound(to: UInt8.self), count: p.count)
        b.count += p.count
    } }
    public func withBytes<R>(_ body: (UnsafeRawBufferPointer) -> R) -> R {
        Swift.withExtendedLifetime(b) { body(UnsafeRawBufferPointer(start: b.bytes, count: b.count)) }
    }
}

// spec gap: the chapter gives Bool an order but no scalar comparison form for its native Bool.
// A helper evaluates each operand once, including operands with effects.
@inline(__always) nonisolated public func cnBoolCompare(_ a: Bool, _ b: Bool) -> Int {
    a == b ? 0 : a ? 1 : -1
}

nonisolated public struct CnTuple2<A, B> {
    public var p0: A
    public var p1: B
    public init(_ p0: A, _ p1: B) {
        self.p0 = p0
        self.p1 = p1
    }
}
extension CnTuple2: Sendable where A: Sendable, B: Sendable {}

nonisolated public struct CnTuple3<A, B, C> {
    public var p0: A
    public var p1: B
    public var p2: C
    public init(_ p0: A, _ p1: B, _ p2: C) {
        self.p0 = p0
        self.p1 = p1
        self.p2 = p2
    }
}
extension CnTuple3: Sendable where A: Sendable, B: Sendable, C: Sendable {}

nonisolated public struct CnTuple4<A, B, C, D> {
    public var p0: A
    public var p1: B
    public var p2: C
    public var p3: D
    public init(_ p0: A, _ p1: B, _ p2: C, _ p3: D) {
        self.p0 = p0
        self.p1 = p1
        self.p2 = p2
        self.p3 = p3
    }
}
extension CnTuple4: Sendable where A: Sendable, B: Sendable, C: Sendable, D: Sendable {}

nonisolated public struct CnTuple5<A, B, C, D, E> {
    public var p0: A
    public var p1: B
    public var p2: C
    public var p3: D
    public var p4: E
    public init(_ p0: A, _ p1: B, _ p2: C, _ p3: D, _ p4: E) {
        self.p0 = p0
        self.p1 = p1
        self.p2 = p2
        self.p3 = p3
        self.p4 = p4
    }
}
extension CnTuple5: Sendable where A: Sendable, B: Sendable, C: Sendable, D: Sendable, E: Sendable {}

nonisolated public struct CnTuple6<A, B, C, D, E, F> {
    public var p0: A
    public var p1: B
    public var p2: C
    public var p3: D
    public var p4: E
    public var p5: F
    public init(_ p0: A, _ p1: B, _ p2: C, _ p3: D, _ p4: E, _ p5: F) {
        self.p0 = p0
        self.p1 = p1
        self.p2 = p2
        self.p3 = p3
        self.p4 = p4
        self.p5 = p5
    }
}
extension CnTuple6: Sendable where A: Sendable, B: Sendable, C: Sendable, D: Sendable, E: Sendable, F: Sendable {}

// Arrays (TYP5). Growth is checked before allocating or changing a value.
@inline(__always) nonisolated public func cnArraySize(_ count: Int) {
    if count > 2_147_483_647 {
        cnLimit("an array cannot hold more than 2147483647 elements")
    }
}

@inline(__always) nonisolated public func cnIndex(_ index: Int, _ count: Int) -> Int {
    if index < 0 || index >= count { cnTrap("index out of range") }
    return index
}

@inline(__always) nonisolated public func cnAt<T>(_ xs: [T], _ index: Int) -> T? {
    let index = index < 0 ? index + xs.count : index
    return index >= 0 && index < xs.count ? xs[index] : nil
}

@inline(__always) nonisolated public func cnFlat<T>(_ value: T??) -> T? {
    if let value { return value }
    return nil
}

@inline(__always) nonisolated public func cnPush<T>(_ xs: inout [T], _ value: T) {
    cnArraySize(xs.count + 1)
    xs.append(value)
}

nonisolated public func cnPushAll<T>(_ xs: inout [T], _ part: [T]) {
    cnArraySize(xs.count + part.count)
    xs.append(contentsOf: part)
}

nonisolated public func cnSpread<T>(_ parts: [[T]]) -> [T] {
    var count = 0
    for part in parts {
        count += part.count
        cnArraySize(count)
    }
    var result: [T] = []
    result.reserveCapacity(count)
    for part in parts { result.append(contentsOf: part) }
    return result
}

extension Array {
    @inline(__always) nonisolated public subscript(cnPlace index: Int) -> Element {
        get { self[cnIndex(index, count)] }
        _modify {
            let index = cnIndex(index, count)
            yield &self[index]
        }
    }
}

nonisolated public func cnShift<T>(_ xs: inout [T]) -> T? {
    return xs.isEmpty ? nil : xs.removeFirst()
}

@MainActor public func cnSortCmp<T>(_ xs: inout [T], _ order: @MainActor (T, T) -> Int) {
    xs.sort(by: { order($0, $1) < 0 })
}

nonisolated public func cnUnshift<T>(_ xs: inout [T], _ items: [T]) {
    cnArraySize(xs.count + items.count)
    xs.insert(contentsOf: items, at: 0)
}

nonisolated public func cnSwap<T>(_ xs: inout [T], _ i: Int, _ j: Int) {
    _ = cnIndex(i, xs.count)
    _ = cnIndex(j, xs.count)
    xs.swapAt(i, j)
}

@inline(__always) nonisolated private func cnArrayPos(_ index: Int, _ count: Int) -> Int {
    return Swift.min(Swift.max(index < 0 ? index + count : index, 0), count)
}

nonisolated public func cnSlice<T>(_ xs: [T], _ start: Int, _ end: Int) -> [T] {
    let start = cnArrayPos(start, xs.count)
    let end = Swift.max(start, cnArrayPos(end, xs.count))
    return Array(xs[start..<end])
}

nonisolated public func cnBytesSlice(_ b: [UInt8], _ start: Int, _ end: Int) -> [UInt8] {
    return cnSlice(b, start, end)
}

/// The text whose UTF-8 encoding is `b`, or `nil` (numbers-and-text, section 12). The loop serves an Apple
/// system below the floors of TGT4: the runtime compiles under the deployment target of the user.
nonisolated public func cnUtf8Decode(_ b: [UInt8]) -> String? {
    if #available(macOS 15, iOS 18, tvOS 18, watchOS 11, visionOS 2, *) {
        return String(validating: b, as: UTF8.self)
    }
    var decoder = Unicode.UTF8()
    var bytes = b.makeIterator()
    var text = String.UnicodeScalarView()
    while true {
        switch decoder.decode(&bytes) {
        case .scalarValue(let scalar): text.append(scalar)
        case .emptyInput: return String(text)
        case .error: return nil
        }
    }
}

nonisolated public func cnSplice<T>(_ xs: inout [T], _ start: Int, _ count: Int, _ items: [T]) -> [T] {
    let start = cnArrayPos(start, xs.count)
    let count = Swift.min(Swift.max(count, 0), xs.count - start)
    cnArraySize(xs.count - count + items.count)
    let removed = Array(xs[start..<start + count])
    xs.replaceSubrange(start..<start + count, with: items)
    return removed
}

nonisolated public func cnFilled<T>(_ count: Int, _ value: T) -> [T] {
    if count < 0 { cnTrap("invalid argument") }
    cnArraySize(count)
    return Array(repeating: value, count: count)
}

nonisolated public func cnEntries<T>(_ values: [T]) -> [CnTuple2<Int, T>] {
    values.enumerated().map { CnTuple2($0.offset, $0.element) }
}

nonisolated public func cnArrayExtreme<T>(_ values: [T], _ cmp: (T, T) -> Int, _ maximum: Bool) -> T? {
    guard var best = values.first else { return nil }
    for value in values.dropFirst() {
        let order = cmp(value, best)
        if maximum ? order > 0 : order < 0 { best = value }
    }
    return best
}

/// `join` of the fixed widths.
nonisolated public func cnJoin<T: CnShow>(_ values: [T], _ separator: String) -> String {
    var out = CnWriter(capacity: 0)
    for (index, value) in values.enumerated() {
        if index > 0 { out.write(separator) }
        value.cnShow(&out)
    }
    return out.finish()
}

nonisolated public func cnJoin(_ values: [Int], _ separator: String) -> String {
    var out = CnWriter(capacity: 0)
    for (index, value) in values.enumerated() {
        if index != 0 { out.write(separator) }
        out.write(value)
    }
    return out.finish()
}

nonisolated public func cnJoin(_ values: [Bool], _ separator: String) -> String {
    var out = CnWriter(capacity: 0)
    for (index, value) in values.enumerated() {
        if index != 0 { out.write(separator) }
        out.write(String(value))
    }
    return out.finish()
}

nonisolated public func cnJoin(_ values: [Double], _ separator: String) -> String {
    var out = CnWriter(capacity: 0)
    for (index, value) in values.enumerated() {
        if index != 0 { out.write(separator) }
        cnWriteFloat(&out, value)
    }
    return out.finish()
}

// Generic equality preserves Canoa's scalar string and IEEE float semantics.
nonisolated public protocol CnEq {
    func cnEq(_ other: Self) -> Bool
}
extension Int: CnEq {
    nonisolated public func cnEq(_ other: Int) -> Bool { self == other }
}
extension CnEq where Self: Swift.FixedWidthInteger {
    nonisolated public func cnEq(_ other: Self) -> Bool { self == other }
}
extension Int8: CnEq {}
extension Int16: CnEq {}
extension Int32: CnEq {}
extension Int64: CnEq {}
extension UInt8: CnEq {}
extension UInt16: CnEq {}
extension UInt32: CnEq {}
extension UInt64: CnEq {}
extension Float: CnEq {
    nonisolated public func cnEq(_ other: Float) -> Bool { self == other }
}
extension Bool: CnEq {
    nonisolated public func cnEq(_ other: Bool) -> Bool { self == other }
}
extension Double: CnEq {
    nonisolated public func cnEq(_ other: Double) -> Bool { self == other }
}
extension String: CnEq {
    nonisolated public func cnEq(_ other: String) -> Bool { cnStrEq(self, other) }
}
extension Optional: CnEq where Wrapped: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool {
        switch (self, other) {
        case (nil, nil): return true
        case (.some(let a), .some(let b)): return a.cnEq(b)
        default: return false
        }
    }
}
extension Array: CnEq where Element: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool {
        if count != other.count { return false }
        for index in indices { if !self[index].cnEq(other[index]) { return false } }
        return true
    }
}
extension CnTuple2: CnEq where A: CnEq, B: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool { p0.cnEq(other.p0) && p1.cnEq(other.p1) }
}
extension CnTuple3: CnEq where A: CnEq, B: CnEq, C: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool { p0.cnEq(other.p0) && p1.cnEq(other.p1) && p2.cnEq(other.p2) }
}
extension CnTuple4: CnEq where A: CnEq, B: CnEq, C: CnEq, D: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool { p0.cnEq(other.p0) && p1.cnEq(other.p1) && p2.cnEq(other.p2) && p3.cnEq(other.p3) }
}
extension CnTuple5: CnEq where A: CnEq, B: CnEq, C: CnEq, D: CnEq, E: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool { p0.cnEq(other.p0) && p1.cnEq(other.p1) && p2.cnEq(other.p2) && p3.cnEq(other.p3) && p4.cnEq(other.p4) }
}
extension CnTuple6: CnEq where A: CnEq, B: CnEq, C: CnEq, D: CnEq, E: CnEq, F: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool { p0.cnEq(other.p0) && p1.cnEq(other.p1) && p2.cnEq(other.p2) && p3.cnEq(other.p3) && p4.cnEq(other.p4) && p5.cnEq(other.p5) }
}

/// A local variable that function values share (VAL7). Only code of one thread reaches it: a function value
/// runs on the main actor, and the function that made the variable runs where its caller does.
nonisolated public final class CnVar<T>: @unchecked Sendable {
    public var v: T
    public init(_ v: T) { self.v = v }
}

// Four-state module storage, confined to the isolate's main actor (VAL8).
// The cell of a binding with a pattern has no name: the name that started last reads it.
@MainActor private var cnStarting = ""

@MainActor public final class CnCell<T> {
    private let label: String
    private var name: String { label.isEmpty ? cnStarting : label }
    private let initialize: @MainActor () -> T
    private var state: Int = 0
    private var stored: T?
    public init(_ name: String, _ initialize: @escaping @MainActor () -> T) {
        self.label = name
        self.initialize = initialize
    }
    public func use() -> CnCell<T> {
        if state == 2 { return self }
        if state == 1 { cnTrap("\(name) is used while it is being initialized") }
        if state == 3 { cnTrap("initializer of \(name) failed") }
        state = 1
        cnStarting = name
        defer { if state == 1 { state = 3 } }
        stored = initialize()
        state = 2
        return self
    }
    public var value: T {
        get { _ = use(); return stored! }
        set { _ = use(); stored = newValue }
        // A change in place: `get` and `set` would copy a list for each push.
        _modify { _ = use(); yield &stored! }
    }
}

nonisolated public struct CnTestCase {
    public let file: String
    public let name: String
    public let line: Int
    public let run: @MainActor () async -> Void
    public init(file: String, name: String, line: Int, run: @escaping @MainActor () async -> Void) {
        self.file = file; self.name = name; self.line = line; self.run = run
    }
}
nonisolated(unsafe) private var cnCurrentTest: CnTestCase? = nil
nonisolated(unsafe) private var cnTestFailure: String? = nil
nonisolated public func cnFailTest(_ message: String, _ line: Int) {
    guard let test = cnCurrentTest, cnTestFailure == nil else { return }
    var w = CnWriter()
    cnWriteProtocolText(&w, message)
    w.write(" at "); w.write(test.file); w.write(":"); w.write(line)
    cnTestFailure = w.finish()
}
/// The alias probe (TEST7, point 3): one line on standard error (ir, CD-ir-37).
nonisolated(unsafe) private var cnProbed: Int = 0
nonisolated public func cnProbe(_ function: String, _ line: Int, _ name: String, _ text: String) {
    var w = CnWriter()
    w.write("canoa: probe: "); w.write(function); w.write(":"); w.write(line)
    w.write(" "); w.write(name); w.write(" = "); w.write(text)
    w.writeByte(10)
    cnProbed += w.count
    cnWriteFd(2, w)
}
/// Whether the probe still writes: its lines stop after 1 MiB.
nonisolated public func cnProbeOn() -> Bool { cnProbed < 1 << 20 }
nonisolated public func cnFailTestEqual(_ actual: String, _ expected: String, _ line: Int) {
    cnFailTest("expected " + expected + ", got " + actual, line)
}
nonisolated private func cnTestTrapLine(_ line: String) {
    guard let test = cnCurrentTest else { return }
    var w = CnWriter()
    w.write("FAILED "); w.write(test.name); w.write(": ")
    cnWriteProtocolText(&w, line.hasPrefix("canoa: ") ? String(line.dropFirst(7)) : line)
    w.write(" at "); w.write(test.file); w.write(":"); w.write(test.line); w.write("\n")
    cnFlush()
    cnWriteFd(1, w)
}
@MainActor public func cnTestRun(_ args: [String], _ tests: [CnTestCase]) async -> Int32 {
    let selectors = Array(args.dropFirst())
    var start = 0
    if let name = selectors.first {
        guard selectors.count == 1, let found = tests.firstIndex(where: { cnStrEq($0.name, name) }) else {
            var w = CnWriter(); w.write("canoa: unknown test "); w.write(name); w.write("\n"); cnWriteFd(2, w)
            return 2
        }
        start = found
    }
    cnStart([])
    for test in tests.dropFirst(start) {
        cnCurrentTest = test
        cnTestFailure = nil
        await test.run()
        await cnWaitAll()
        let result = cnTestFailure.map { "FAILED " + test.name + ": " + $0 } ?? ("ok " + test.name)
        cnPrint { $0.write(result) }
        cnCurrentTest = nil
    }
    return cnEnd(0)
}
nonisolated public func cnTestQuote(_ text: String) -> String {
    var w = CnWriter(); w.write("\"")
    for c in text.unicodeScalars {
        switch c {
        case "\"": w.write("\\\"")
        case "\\": w.write("\\\\")
        case "\n": w.write("\\n")
        case "\r": w.write("\\r")
        case "\t": w.write("\\t")
        default:
            if c.value < 32 { w.write("\\u{"); w.write(String(c.value, radix: 16)); w.write("}") }
            else { w.write(c) }
        }
    }
    w.write("\""); return w.finish()
}

nonisolated public func cnTestCheck(_ condition: Bool) -> Bool {
    guard cnCurrentTest != nil else { cnTrap("test assertion outside a test") }
    return condition
}

extension Never: CnEq {
    nonisolated public func cnEq(_ other: Never) -> Bool { }
}

nonisolated public enum CnResult<T, E> {
    case ok(T)
    case err(E)
    public var cnIs_Ok: Bool { if case .ok = self { return true }; return false }
    public var cnIs_Err: Bool { if case .err = self { return true }; return false }
    public var cnGet_Ok_value: T {
        get { if case .ok(let value) = self { return value }; cnUnreachable() }
        _modify {
            guard case .ok(var value) = self else { cnUnreachable() }
            defer { self = .ok(value) }
            yield &value
        }
    }
    public var cnGet_Err_error: E {
        get { if case .err(let error) = self { return error }; cnUnreachable() }
        _modify {
            guard case .err(var error) = self else { cnUnreachable() }
            defer { self = .err(error) }
            yield &error
        }
    }
    nonisolated public func ok() -> T? { if case .ok(let value) = self { return value }; return nil }
    nonisolated public func err() -> E? { if case .err(let error) = self { return error }; return nil }
}
extension CnResult: Sendable where T: Sendable, E: Sendable {}
extension CnResult: CnEq where T: CnEq, E: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool {
        switch (self, other) {
        case (.ok(let a), .ok(let b)): return a.cnEq(b)
        case (.err(let a), .err(let b)): return a.cnEq(b)
        default: return false
        }
    }
}

// A physical success value for canonical Result<void, E>.
nonisolated public struct CnVoid: Sendable, CnEq {
    nonisolated public init() {}
    nonisolated public func cnEq(_ other: CnVoid) -> Bool { true }
}

// Opaque immutable failure values (ERR5).
nonisolated public struct CnError: Sendable, CnEq {
    public let name: String
    public let message: String
    nonisolated public init(_ message: String) { self.name = "Error"; self.message = message }
    /// The failure of native code: the simple name of its type and its text.
    public init(_ error: any Swift.Error) {
        let path = String(describing: Swift.type(of: error)).prefix { $0 != "<" }
        self.name = path.split(separator: ".").last.map { String($0) } ?? "Error"
        self.message = String(describing: error)
    }
    nonisolated public init(name: String, message: String) { self.name = name; self.message = message }
    nonisolated public func cnEq(_ other: CnError) -> Bool { cnStrEq(name, other.name) && cnStrEq(message, other.message) }
    nonisolated public func cnShow() -> String { name.isEmpty ? message : message.isEmpty ? name : name + ": " + message }
}

// The outer and nested text operations of STR7.
nonisolated public protocol CnShow {
    func cnShow(_ out: inout CnWriter)
    func cnShowInner(_ out: inout CnWriter)
}
extension CnShow { nonisolated public func cnShowInner(_ out: inout CnWriter) { cnShow(&out) } }
nonisolated public func cnShowText<T: CnShow>(_ value: T) -> String { var out = CnWriter(); value.cnShow(&out); return out.finish() }
nonisolated public func cnInnerText<T: CnShow>(_ value: T) -> String { var out = CnWriter(); value.cnShowInner(&out); return out.finish() }
extension String: CnShow {
    nonisolated public func cnShow(_ out: inout CnWriter) { out.write(self) }
    nonisolated public func cnShowInner(_ out: inout CnWriter) { out.write(cnTestQuote(self)) }
}
extension Bool: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write(self ? "true" : "false") } }
extension Int: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write(self) } }
extension CnShow where Self: Swift.FixedWidthInteger {
    nonisolated public func cnShow(_ out: inout CnWriter) { out.write(String(self)) }
}
extension Int8: CnShow {}
extension Int16: CnShow {}
extension Int32: CnShow {}
extension Int64: CnShow {}
extension UInt8: CnShow {}
extension UInt16: CnShow {}
extension UInt32: CnShow {}
extension UInt64: CnShow {}
extension Float: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { cnWriteFloat(&out, Double(self)) } }
extension Double: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { cnWriteFloat(&out, self) } }
extension Never: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) {} }
extension CnVoid: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) {} }
extension Optional: CnShow where Wrapped: CnShow {
    nonisolated public func cnShow(_ out: inout CnWriter) { if let value = self { value.cnShow(&out) } else { out.write("null") } }
    nonisolated public func cnShowInner(_ out: inout CnWriter) { if let value = self { value.cnShowInner(&out) } else { out.write("null") } }
}
extension Array: CnShow where Element: CnShow {
    nonisolated public func cnShow(_ out: inout CnWriter) { out.write("["); for (index, value) in enumerated() { if index != 0 { out.write(", ") }; value.cnShowInner(&out) }; out.write("]") }
}
extension CnError: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write(cnShow()) } }
extension CnResult: CnShow where T: CnShow, E: CnShow {
    nonisolated public func cnShow(_ out: inout CnWriter) { switch self { case .ok(let value): out.write("Ok("); value.cnShowInner(&out); case .err(let value): out.write("Err("); value.cnShowInner(&out) }; out.write(")") }
}
extension CnTuple2: CnShow where A: CnShow, B: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write("["); p0.cnShowInner(&out); out.write(", "); p1.cnShowInner(&out); out.write("]") } }
extension CnTuple3: CnShow where A: CnShow, B: CnShow, C: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write("["); p0.cnShowInner(&out); out.write(", "); p1.cnShowInner(&out); out.write(", "); p2.cnShowInner(&out); out.write("]") } }
extension CnTuple4: CnShow where A: CnShow, B: CnShow, C: CnShow, D: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write("["); p0.cnShowInner(&out); out.write(", "); p1.cnShowInner(&out); out.write(", "); p2.cnShowInner(&out); out.write(", "); p3.cnShowInner(&out); out.write("]") } }
extension CnTuple5: CnShow where A: CnShow, B: CnShow, C: CnShow, D: CnShow, E: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write("["); p0.cnShowInner(&out); out.write(", "); p1.cnShowInner(&out); out.write(", "); p2.cnShowInner(&out); out.write(", "); p3.cnShowInner(&out); out.write(", "); p4.cnShowInner(&out); out.write("]") } }
extension CnTuple6: CnShow where A: CnShow, B: CnShow, C: CnShow, D: CnShow, E: CnShow, F: CnShow { nonisolated public func cnShow(_ out: inout CnWriter) { out.write("["); p0.cnShowInner(&out); out.write(", "); p1.cnShowInner(&out); out.write(", "); p2.cnShowInner(&out); out.write(", "); p3.cnShowInner(&out); out.write(", "); p4.cnShowInner(&out); out.write(", "); p5.cnShowInner(&out); out.write("]") } }

extension Unicode.Scalar: CnEq { nonisolated public func cnEq(_ other: Unicode.Scalar) -> Bool { value == other.value } }
extension Unicode.Scalar: CnShow {
    nonisolated public func cnShow(_ out: inout CnWriter) { out.write(self) }
    nonisolated public func cnShowInner(_ out: inout CnWriter) { out.write(cnTestQuote(String(self))) }
}

nonisolated public protocol CnCompare: CnEq {
    func cnCmp(_ other: Self) -> Int
}
extension Bool: CnCompare {
    nonisolated public func cnCmp(_ other: Bool) -> Int { self == other ? 0 : (other ? -1 : 1) }
}
extension Int: CnCompare {
    nonisolated public func cnCmp(_ other: Int) -> Int { self < other ? -1 : (self > other ? 1 : 0) }
}
extension CnCompare where Self: Swift.FixedWidthInteger {
    nonisolated public func cnCmp(_ other: Self) -> Int { self < other ? -1 : (self > other ? 1 : 0) }
}
extension Int8: CnCompare {}
extension Int16: CnCompare {}
extension Int32: CnCompare {}
extension Int64: CnCompare {}
extension UInt8: CnCompare {}
extension UInt16: CnCompare {}
extension UInt32: CnCompare {}
extension UInt64: CnCompare {}
extension Float: CnCompare {
    nonisolated public func cnCmp(_ other: Float) -> Int { Double(self).cnCmp(Double(other)) }
}
extension Double: CnCompare {
    nonisolated public func cnCmp(_ other: Double) -> Int {
        if self.isNaN { return other.isNaN ? 0 : 1 }
        if other.isNaN { return -1 }
        return self < other ? -1 : (self > other ? 1 : 0)
    }
}
extension String: CnCompare {
    nonisolated public func cnCmp(_ other: String) -> Int { cnStrCompare(self, other) }
}
extension Unicode.Scalar: CnCompare {
    nonisolated public func cnCmp(_ other: Unicode.Scalar) -> Int { value < other.value ? -1 : (value > other.value ? 1 : 0) }
}
extension Never: CnCompare {
    nonisolated public func cnCmp(_ other: Never) -> Int { cnUnreachable() }
}
extension Array: CnCompare where Element: CnCompare {
    nonisolated public func cnCmp(_ other: Self) -> Int {
        let limit = count < other.count ? count : other.count
        for index in 0..<limit {
            let order = self[index].cnCmp(other[index])
            if order != 0 { return order }
        }
        return count < other.count ? -1 : (count > other.count ? 1 : 0)
    }
}
extension CnVoid: CnCompare {
    nonisolated public func cnCmp(_ other: CnVoid) -> Int { 0 }
}
extension CnResult: CnCompare where T: CnCompare, E: CnCompare {
    nonisolated public func cnCmp(_ other: Self) -> Int {
        switch (self, other) {
        case (.ok(let a), .ok(let b)): return a.cnCmp(b)
        case (.err(let a), .err(let b)): return a.cnCmp(b)
        case (.ok, .err): return -1
        case (.err, .ok): return 1
        }
    }
}
extension CnTuple2: CnCompare where A: CnCompare, B: CnCompare {
    nonisolated public func cnCmp(_ other: Self) -> Int {
        let c0 = p0.cnCmp(other.p0); if c0 != 0 { return c0 }
        return p1.cnCmp(other.p1)
    }
}
extension CnTuple3: CnCompare where A: CnCompare, B: CnCompare, C: CnCompare {
    nonisolated public func cnCmp(_ other: Self) -> Int {
        let c0 = p0.cnCmp(other.p0); if c0 != 0 { return c0 }
        let c1 = p1.cnCmp(other.p1); if c1 != 0 { return c1 }
        return p2.cnCmp(other.p2)
    }
}
extension CnTuple4: CnCompare where A: CnCompare, B: CnCompare, C: CnCompare, D: CnCompare {
    nonisolated public func cnCmp(_ other: Self) -> Int {
        let c0 = p0.cnCmp(other.p0); if c0 != 0 { return c0 }
        let c1 = p1.cnCmp(other.p1); if c1 != 0 { return c1 }
        let c2 = p2.cnCmp(other.p2); if c2 != 0 { return c2 }
        return p3.cnCmp(other.p3)
    }
}
extension CnTuple5: CnCompare where A: CnCompare, B: CnCompare, C: CnCompare, D: CnCompare, E: CnCompare {
    nonisolated public func cnCmp(_ other: Self) -> Int {
        let c0 = p0.cnCmp(other.p0); if c0 != 0 { return c0 }
        let c1 = p1.cnCmp(other.p1); if c1 != 0 { return c1 }
        let c2 = p2.cnCmp(other.p2); if c2 != 0 { return c2 }
        let c3 = p3.cnCmp(other.p3); if c3 != 0 { return c3 }
        return p4.cnCmp(other.p4)
    }
}
extension CnTuple6: CnCompare where A: CnCompare, B: CnCompare, C: CnCompare, D: CnCompare, E: CnCompare, F: CnCompare {
    nonisolated public func cnCmp(_ other: Self) -> Int {
        let c0 = p0.cnCmp(other.p0); if c0 != 0 { return c0 }
        let c1 = p1.cnCmp(other.p1); if c1 != 0 { return c1 }
        let c2 = p2.cnCmp(other.p2); if c2 != 0 { return c2 }
        let c3 = p3.cnCmp(other.p3); if c3 != 0 { return c3 }
        let c4 = p4.cnCmp(other.p4); if c4 != 0 { return c4 }
        return p5.cnCmp(other.p5)
    }
}

extension CnTuple2: Equatable where A: Equatable, B: Equatable {
    nonisolated public static func == (lhs: Self, rhs: Self) -> Bool { lhs.p0 == rhs.p0 && lhs.p1 == rhs.p1 }
}
extension CnTuple3: Equatable where A: Equatable, B: Equatable, C: Equatable {
    nonisolated public static func == (lhs: Self, rhs: Self) -> Bool { lhs.p0 == rhs.p0 && lhs.p1 == rhs.p1 && lhs.p2 == rhs.p2 }
}
extension CnTuple4: Equatable where A: Equatable, B: Equatable, C: Equatable, D: Equatable {
    nonisolated public static func == (lhs: Self, rhs: Self) -> Bool { lhs.p0 == rhs.p0 && lhs.p1 == rhs.p1 && lhs.p2 == rhs.p2 && lhs.p3 == rhs.p3 }
}
extension CnTuple5: Equatable where A: Equatable, B: Equatable, C: Equatable, D: Equatable, E: Equatable {
    nonisolated public static func == (lhs: Self, rhs: Self) -> Bool { lhs.p0 == rhs.p0 && lhs.p1 == rhs.p1 && lhs.p2 == rhs.p2 && lhs.p3 == rhs.p3 && lhs.p4 == rhs.p4 }
}
extension CnTuple6: Equatable where A: Equatable, B: Equatable, C: Equatable, D: Equatable, E: Equatable, F: Equatable {
    nonisolated public static func == (lhs: Self, rhs: Self) -> Bool { lhs.p0 == rhs.p0 && lhs.p1 == rhs.p1 && lhs.p2 == rhs.p2 && lhs.p3 == rhs.p3 && lhs.p4 == rhs.p4 && lhs.p5 == rhs.p5 }
}

/// The key of a map and the element of a set (TYP5, TYP7). A string is compared and hashed by its scalars (STR5).
nonisolated public protocol CnKey: CnEq {
    associatedtype CnHashKey: Hashable & Sendable
    var cnHashKey: CnHashKey { get }
}
extension CnKey where Self: Hashable & Sendable {
    nonisolated public var cnHashKey: Self { self }
}
extension CnKey where Self: Equatable {
    nonisolated public func cnEq(_ other: Self) -> Bool { self == other }
}
nonisolated public struct CnStr: Hashable, Sendable {
    let s: String
    public static func == (a: CnStr, b: CnStr) -> Bool { cnStrEq(a.s, b.s) }
    public func hash(into h: inout Hasher) {
        var t = s
        t.withUTF8 { h.combine(bytes: UnsafeRawBufferPointer($0)) }
    }
}
extension String: CnKey { nonisolated public var cnHashKey: CnStr { CnStr(s: self) } }
extension Int: CnKey {}
extension Int8: CnKey {}
extension Int16: CnKey {}
extension Int32: CnKey {}
extension Int64: CnKey {}
extension UInt8: CnKey {}
extension UInt16: CnKey {}
extension UInt32: CnKey {}
extension UInt64: CnKey {}
extension Bool: CnKey {}
extension Never: CnKey {}
extension Unicode.Scalar: CnKey {}

nonisolated public struct CnMap<K: CnKey, V> {
    fileprivate struct Slot {
        var key: K
        var value: V
        var prev: Int?
        var next: Int?
    }
    private var slots: [Slot?] = []
    private var free: [Int] = []
    private var index: [K.CnHashKey: Int] = [:]
    private var head: Int? = nil
    private var tail: Int? = nil
    public private(set) var cnSize: Int = 0

    public init() {}

    public init(entries: [CnTuple2<K, V>]) {
        for entry in entries {
            cnSet(entry.p0, entry.p1)
        }
    }

    public func cnHas(_ key: K) -> Bool {
        index[key.cnHashKey] != nil
    }

    public func cnGet(_ key: K) -> V? {
        guard let i = index[key.cnHashKey], let slot = slots[i] else { return nil }
        return slot.value
    }

    public mutating func cnSet(_ key: K, _ value: V) {
        cnSetWith(key) { _ in value }
    }

    /// `m.get(k)!` as a place that changes (TYP5).
    @inline(__always) public subscript(cnPlace key: K) -> V {
        get {
            guard let i = index[key.cnHashKey] else { cnTrap("null value") }
            return slots[i]!.value
        }
        _modify {
            guard let i = index[key.cnHashKey] else { cnTrap("null value") }
            yield &slots[i]!.value
        }
    }

    /// One hash lookup for `m.set(k, E[m.get(k)])` (TGT3, CD-swift-29): `f` gets the value of `key`, or nil.
    public mutating func cnSetWith(_ key: K, _ f: (V?) -> V) {
        let fresh = free.last ?? slots.count
        if let i = Self.cnClaim(&index[key.cnHashKey, default: -1], fresh) {
            slots[i]!.value = f(slots[i]!.value)
            return
        }
        // A new entry grows the map: its size stays at most 2^31 - 1 (TYP5).
        if cnSize >= 2_147_483_647 {
            cnLimit("a Map or a Set cannot hold more than 2147483647 entries")
        }
        let slot = Slot(key: key, value: f(nil), prev: tail, next: nil)
        if fresh == slots.count {
            slots.append(slot)
        } else {
            free.removeLast()
            slots[fresh] = slot
        }
        if let prevIdx = tail {
            slots[prevIdx]?.next = fresh
        } else {
            head = fresh
        }
        tail = fresh
        cnSize += 1
    }

    /// The slot of a key, or nil after giving a new key the slot `fresh`. It is static: a method would hold a copy of
    /// the map during the change, and a debug build would then copy the index for each new key.
    @inline(__always) private static func cnClaim(_ slot: inout Int, _ fresh: Int) -> Int? {
        if slot < 0 {
            slot = fresh
            return nil
        }
        return slot
    }

    @discardableResult
    public mutating func cnDelete(_ key: K) -> Bool {
        guard let i = index.removeValue(forKey: key.cnHashKey), let slot = slots[i] else {
            return false
        }
        slots[i] = nil
        if let prevIdx = slot.prev {
            slots[prevIdx]?.next = slot.next
        } else {
            head = slot.next
        }
        if let nextIdx = slot.next {
            slots[nextIdx]?.prev = slot.prev
        } else {
            tail = slot.prev
        }
        free.append(i)
        cnSize -= 1
        return true
    }

    public mutating func cnClear() {
        slots.removeAll()
        free.removeAll()
        index.removeAll()
        head = nil
        tail = nil
        cnSize = 0
    }

    public func cnKeys() -> [K] {
        var out: [K] = []
        out.reserveCapacity(cnSize)
        var cur = head
        while let i = cur, let slot = slots[i] {
            out.append(slot.key)
            cur = slot.next
        }
        return out
    }

    public func cnValues() -> [V] {
        var out: [V] = []
        out.reserveCapacity(cnSize)
        var cur = head
        while let i = cur, let slot = slots[i] {
            out.append(slot.value)
            cur = slot.next
        }
        return out
    }

    public func cnEntries() -> [CnTuple2<K, V>] {
        var out: [CnTuple2<K, V>] = []
        out.reserveCapacity(cnSize)
        var cur = head
        while let i = cur, let slot = slots[i] {
            out.append(CnTuple2(slot.key, slot.value))
            cur = slot.next
        }
        return out
    }
}

extension CnMap.Slot: Sendable where K: Sendable, V: Sendable {}
extension CnMap: Sendable where K: Sendable, V: Sendable {}

nonisolated public struct CnSet<T: CnKey> {
    private var inner: CnMap<T, CnVoid> = CnMap()

    public init() {}

    public init(values: [T]) {
        for v in values {
            cnAdd(v)
        }
    }

    public var cnSize: Int { inner.cnSize }
    public func cnHas(_ value: T) -> Bool { inner.cnHas(value) }
    public mutating func cnAdd(_ value: T) { inner.cnSet(value, CnVoid()) }
    @discardableResult
    public mutating func cnDelete(_ value: T) -> Bool { inner.cnDelete(value) }
    public mutating func cnClear() { inner.cnClear() }
    public func cnValues() -> [T] { inner.cnKeys() }
}
extension CnSet: Sendable where T: Sendable {}
extension CnMap: CnEq where V: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool {
        cnSize == other.cnSize && cnEntries().allSatisfy { entry in other.cnGet(entry.p0).map { $0.cnEq(entry.p1) } ?? false }
    }
}
extension CnMap: CnShow where K: CnShow, V: CnShow {
    nonisolated public func cnShow(_ out: inout CnWriter) {
        out.write("Map {")
        for (index, entry) in cnEntries().enumerated() {
            out.write(index == 0 ? " " : ", ")
            entry.p0.cnShowInner(&out)
            out.write(": ")
            entry.p1.cnShowInner(&out)
        }
        out.write(cnSize == 0 ? "}" : " }")
    }
}
extension CnSet: CnEq {
    nonisolated public func cnEq(_ other: Self) -> Bool { cnSize == other.cnSize && cnValues().allSatisfy { other.cnHas($0) } }
}
extension CnSet: CnShow where T: CnShow {
    nonisolated public func cnShow(_ out: inout CnWriter) { out.write("Set "); cnValues().cnShow(&out) }
}

// ----- Tasks (ASY1, ASY3, ASY6; `language/execution.md`, section 7.8) -----

@MainActor public final class CnTask<T> {
    @exclusivity(unchecked) @usableFromInline var result: T? = nil
    @exclusivity(unchecked) @usableFromInline var handle: _Concurrency.Task<Void, Never>? = nil
    @usableFromInline init() {}
}

@MainActor var cnLive: [ObjectIdentifier: _Concurrency.Task<Void, Never>] = [:]

@MainActor public func cnSpawn<T>(_ body: @escaping @MainActor () async -> T) -> CnTask<T> {
    let t = CnTask<T>()
    let id = ObjectIdentifier(t)
    let h = _Concurrency.Task { @MainActor in
        cnResumed()
        let v: T = await body()
        cnResumed()
        t.result = v
        cnLive[id] = nil
    }
    t.handle = h
    cnLive[id] = h
    return t
}

// The result is a value of its own, so a free function takes it also when `T` is not known to be `Sendable`.
@MainActor public func cnAwait<T>(_ t: CnTask<T>) async -> sending T {
    if t.result == nil {
        await t.handle!.value
        cnResumed()
    }
    nonisolated(unsafe) let v = t.result!
    return v
}

@MainActor public func cnAll<T>(_ ts: [CnTask<T>]) async -> sending [T] {
    nonisolated(unsafe) var out: [T] = []
    for t in ts {
        out.append(await cnAwait(t))
    }
    return out
}

// `time.sleep`; a wait of 0 or less is still an await, and a long wait runs in steps (CD-prelude-32).
@MainActor public func cnSleep(_ ms: Int) async {
    if ms <= 0 {
        await _Concurrency.Task.yield()
        return cnResumed()
    }
    var left = ms
    while left > 0 {
        let step = Swift.min(left, 1_000_000_000)
        try? await _Concurrency.Task.sleep(nanoseconds: UInt64(step) * 1_000_000)
        left -= step
    }
    cnResumed()
}

nonisolated private func cnClock(_ clock: clockid_t) -> timespec {
    var time = timespec()
    clock_gettime(clock, &time)
    return time
}

// `time.now()`: whole milliseconds since 1970, rounded down.
nonisolated public func cnNow() -> Int {
    let time = cnClock(CLOCK_REALTIME)
    return Int(time.tv_sec) * 1000 + Int(time.tv_nsec) / 1_000_000
}

// `time.monotonic()`: milliseconds with a fraction.
nonisolated public func cnMonotonic() -> Double {
    let time = cnClock(CLOCK_MONOTONIC)
    return Double(time.tv_sec) * 1000 + Double(time.tv_nsec) / 1_000_000
}

@MainActor public func cnWaitAll() async {
    while let h = cnLive.values.first {
        await h.value
        cnResumed()
    }
}

// ----- std:json -----

/// `json.JsonError`.
nonisolated public struct CnJsonError: Sendable, CnCompare, CnShow {
    public var message: String
    public var path: String
    public init(message: String, path: String) { self.message = message; self.path = path }
    nonisolated public func cnEq(_ other: CnJsonError) -> Bool { cnStrEq(message, other.message) && cnStrEq(path, other.path) }
    nonisolated public func cnCmp(_ other: CnJsonError) -> Int {
        let order = cnStrCompare(message, other.message)
        return order != 0 ? order : cnStrCompare(path, other.path)
    }
    nonisolated public func cnShow(_ out: inout CnWriter) {
        out.write("{ message: "); out.write(cnTestQuote(message)); out.write(", path: "); out.write(cnTestQuote(path)); out.write(" }")
    }
}
/// `json.Value`.
nonisolated public enum CnJsonValue: Sendable, CnEq, CnShow {
    case null
    case bool(value: Bool)
    case number(value: Double)
    case string(value: String)
    case array(items: [CnJsonValue])
    case object(fields: CnMap<String, CnJsonValue>)
    public var cnIs_Null: Bool { if case .null = self { return true }; return false }
    public var cnIs_Bool: Bool { if case .bool = self { return true }; return false }
    public var cnIs_Number: Bool { if case .number = self { return true }; return false }
    public var cnIs_String: Bool { if case .string = self { return true }; return false }
    public var cnIs_Array: Bool { if case .array = self { return true }; return false }
    public var cnIs_Object: Bool { if case .object = self { return true }; return false }
    public var cnGet_Bool_value: Bool {
        get { if case .bool(let value) = self { return value }; cnUnreachable() }
        _modify {
            guard case .bool(var value) = self else { cnUnreachable() }
            self = .null
            defer { self = .bool(value: value) }
            yield &value
        }
    }
    public var cnGet_Number_value: Double {
        get { if case .number(let value) = self { return value }; cnUnreachable() }
        _modify {
            guard case .number(var value) = self else { cnUnreachable() }
            self = .null
            defer { self = .number(value: value) }
            yield &value
        }
    }
    public var cnGet_String_value: String {
        get { if case .string(let value) = self { return value }; cnUnreachable() }
        _modify {
            guard case .string(var value) = self else { cnUnreachable() }
            self = .null
            defer { self = .string(value: value) }
            yield &value
        }
    }
    public var cnGet_Array_items: [CnJsonValue] {
        get { if case .array(let items) = self { return items }; cnUnreachable() }
        _modify {
            guard case .array(var items) = self else { cnUnreachable() }
            self = .null
            defer { self = .array(items: items) }
            yield &items
        }
    }
    public var cnGet_Object_fields: CnMap<String, CnJsonValue> {
        get { if case .object(let fields) = self { return fields }; cnUnreachable() }
        _modify {
            guard case .object(var fields) = self else { cnUnreachable() }
            self = .null
            defer { self = .object(fields: fields) }
            yield &fields
        }
    }
    nonisolated public func cnEq(_ other: CnJsonValue) -> Bool {
        switch (self, other) {
        case (.null, .null): return true
        case (.bool(let a), .bool(let b)): return a == b
        case (.number(let a), .number(let b)): return a == b
        case (.string(let a), .string(let b)): return cnStrEq(a, b)
        case (.array(let a), .array(let b)): return a.cnEq(b)
        case (.object(let a), .object(let b)): return a.cnEq(b)
        default: return false
        }
    }
    nonisolated public func cnShow(_ out: inout CnWriter) {
        switch self {
        case .null: return out.write("Null")
        case .bool(let value): out.write("Bool("); value.cnShowInner(&out)
        case .number(let value): out.write("Number("); value.cnShowInner(&out)
        case .string(let value): out.write("String("); value.cnShowInner(&out)
        case .array(let items): out.write("Array("); items.cnShowInner(&out)
        case .object(let fields): out.write("Object("); fields.cnShowInner(&out)
        }
        out.write(")")
    }
}
extension CnWriter {
    /// A string as JSON text (prelude 17.3).
    nonisolated public mutating func writeJson(_ text: String) {
        var text = text
        write(byte: 0x22)
        text.withUTF8 { text in
            var from = 0
            for (at, byte) in text.enumerated() where byte < 0x20 || byte == 0x22 || byte == 0x5C {
                write(UnsafeBufferPointer(rebasing: text[from..<at]))
                from = at + 1
                switch byte {
                case 0x22: write("\\\"")
                case 0x5C: write("\\\\")
                case 8: write("\\b")
                case 9: write("\\t")
                case 10: write("\\n")
                case 12: write("\\f")
                case 13: write("\\r")
                default:
                    write(byte < 16 ? "\\u000" : "\\u00")
                    write(String(byte, radix: 16))
                }
            }
            write(UnsafeBufferPointer(rebasing: text[from...]))
        }
        write(byte: 0x22)
    }
}
nonisolated public func cnJsonQuote(_ text: String) -> String {
    var out = CnWriter(capacity: text.utf8.count + 2)
    out.writeJson(text)
    return out.finish()
}
/// `Bytes` as JSON text: Base64 with padding.
nonisolated public func cnJsonBase64(_ bytes: [UInt8]) -> String {
    let digits = Array("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".utf8)
    var out: [UInt8] = [0x22]
    out.reserveCapacity((bytes.count + 2) / 3 * 4 + 2)
    var from = 0
    while from < bytes.count {
        let left = bytes.count - from
        let b0 = Int(bytes[from])
        let b1 = left > 1 ? Int(bytes[from + 1]) : 0
        let b2 = left > 2 ? Int(bytes[from + 2]) : 0
        out.append(digits[b0 >> 2])
        out.append(digits[(b0 & 3) << 4 | b1 >> 4])
        out.append(left > 1 ? digits[(b1 & 15) << 2 | b2 >> 6] : 0x3D)
        out.append(left > 2 ? digits[b2 & 63] : 0x3D)
        from += 3
    }
    out.append(0x22)
    return String(decoding: out, as: UTF8.self)
}
nonisolated func cnJsonBytes(_ text: String) -> [UInt8]? {
    var body = Array(text.utf8)
    if body.count % 4 != 0 { return nil }
    if body.last == 0x3D { body.removeLast() }
    if body.last == 0x3D { body.removeLast() }
    var out: [UInt8] = []
    out.reserveCapacity(body.count / 4 * 3 + 2)
    var bits = 0, count = 0
    for byte in body {
        let digit: Int
        switch byte {
        case 0x41...0x5A: digit = Int(byte) - 0x41
        case 0x61...0x7A: digit = Int(byte) - 0x61 + 26
        case 0x30...0x39: digit = Int(byte) - 0x30 + 52
        case 0x2B: digit = 62
        case 0x2F: digit = 63
        default: return nil
        }
        bits = bits << 6 | digit
        count += 6
        if count >= 8 {
            count -= 8
            out.append(UInt8(bits >> count))
            bits &= (1 << count) - 1
        }
    }
    return bits == 0 ? out : nil
}
/// One value of a text in 8 bytes. The values stand in the order of the text.
nonisolated struct CnJsonNode {
    static let mark: UInt32 = 1 << 31
    /// The first byte of the value, or of the key before it; `mark` for an array or an object.
    var from: UInt32
    /// The value after the parts of an array or an object. For another value, the byte after its last one, with
    /// `mark` for a string with an escape.
    var next: UInt32
    var isOpen: Bool { from & CnJsonNode.mark != 0 }
    var start: Int { Int(from & ~CnJsonNode.mark) }
    var end: Int { Int(next & ~CnJsonNode.mark) }
}
/// A value that the program reads now. The number of a value is its depth, so its parent has the number before it.
nonisolated struct CnJsonPlace {
    var node: Int
    /// The first byte of the value.
    var from: Int
    /// The place in the array or in the map that holds the value.
    var index = 0
    /// The place and the node of the next part to read.
    var next = 0
    var part: Int
    /// The members in the order of a map, once the value is read as one.
    var entries: [Int]?
}
nonisolated struct CnJsonParser {
    let text: UnsafeBufferPointer<UInt8>
    var at = 0
    /// The next byte, or 0 at the end; no valid text has a 0 here.
    func peek() -> UInt8 { at < text.count ? text[at] : 0 }
    mutating func space() {
        while true {
            let byte = peek()
            if byte != 0x20 && byte != 9 && byte != 10 && byte != 13 { return }
            at += 1
        }
    }
    mutating func eat(_ byte: UInt8) -> Bool {
        if peek() != byte { return false }
        at += 1
        return true
    }
    mutating func digits() -> Bool {
        let from = at
        while peek() >= 0x30 && peek() <= 0x39 { at += 1 }
        return at > from
    }
    mutating func number() -> Bool {
        _ = eat(0x2D)
        if !eat(0x30) && !digits() { return false }
        if eat(0x2E) && !digits() { return false }
        if eat(0x65) || eat(0x45) {
            if !eat(0x2B) { _ = eat(0x2D) }
            return digits()
        }
        return true
    }
    mutating func word(_ word: Swift.StaticString) -> Bool {
        let length = word.utf8CodeUnitCount
        if at + length > text.count { return false }
        for index in 0..<length where text[at + index] != word.utf8Start[index] { return false }
        at += length
        return true
    }
    mutating func unit() -> UInt32? {
        if at + 4 > text.count { return nil }
        var value: UInt32 = 0
        for _ in 0..<4 {
            let byte = text[at]
            switch byte {
            case 0x30...0x39: value = value << 4 | UInt32(byte - 0x30)
            case 0x41...0x46: value = value << 4 | UInt32(byte - 0x41 + 10)
            case 0x61...0x66: value = value << 4 | UInt32(byte - 0x61 + 10)
            default: return nil
            }
            at += 1
        }
        return value
    }
    /// Passes the part of a string without an escape from here on.
    mutating func plain() {
        while true {
            let byte = peek()
            if byte < 0x20 || byte == 0x22 || byte == 0x5C { return }
            at += 1
        }
    }
    /// Passes a string after its first quote, and tells whether it holds an escape.
    mutating func skip() -> Bool? {
        var escaped = false
        while true {
            plain()
            if eat(0x22) { return escaped }
            if !eat(0x5C) { return nil }
            escaped = true
            let escape = peek()
            at += 1
            switch escape {
            case 0x22, 0x5C, 0x2F, 0x62, 0x66, 0x6E, 0x72, 0x74: break
            case 0x75: if unit() == nil { return nil }
            default: return nil
            }
        }
    }
    /// Passes the space and the colon after a key.
    mutating func colon() -> Bool {
        space()
        if !eat(0x3A) { return false }
        space()
        return true
    }
    /// The text of a valid string after its first quote, and whether it holds half of a surrogate pair.
    mutating func string() -> (String, Bool) {
        var out: [UInt8] = [], half = false
        while true {
            let from = at
            plain()
            out += text[from..<at]
            if !eat(0x5C) { return (String(decoding: out, as: UTF8.self), half) }
            let escape = peek()
            at += 1
            switch escape {
            case 0x62: out.append(8)
            case 0x66: out.append(12)
            case 0x6E: out.append(10)
            case 0x72: out.append(13)
            case 0x74: out.append(9)
            case 0x75:
                var unit = unit() ?? 0
                if unit >= 0xD800 && unit < 0xDC00 {
                    let after = at
                    if eat(0x5C), eat(0x75), let low = self.unit(), low >= 0xDC00 && low < 0xE000 {
                        unit = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00)
                    } else {
                        at = after
                    }
                }
                if let scalar = Unicode.Scalar(unit) {
                    out += UTF8.encode(scalar)!
                } else {
                    half = true
                }
            default: out.append(escape)
            }
        }
    }
    /// Reads the whole text without recursion, so no depth is a problem; tells also whether a key holds an escape.
    mutating func nodes() -> ([CnJsonNode], Bool)? {
        var nodes: [CnJsonNode] = [], escaped = false
        // The arrays and the objects that hold the next value; whether each one is an object.
        var open: [(Int, Bool)] = []
        space()
        while true {
            let from = UInt32(at)
            if let last = open.last, last.1 {
                guard eat(0x22), let escape = skip(), colon() else { return nil }
                if escape { escaped = true }
            }
            let first = peek()
            if first == 0x5B || first == 0x7B {
                at += 1
                space()
                nodes.append(CnJsonNode(from: from | CnJsonNode.mark, next: UInt32(nodes.count + 1)))
                if !eat(first + 2) {
                    open.append((nodes.count - 1, first == 0x7B))
                    continue
                }
            } else {
                var mark: UInt32 = 0
                switch first {
                case 0x22:
                    at += 1
                    guard let escape = skip() else { return nil }
                    if escape { mark = CnJsonNode.mark }
                case 0x6E: if !word("null") { return nil }
                case 0x74: if !word("true") { return nil }
                case 0x66: if !word("false") { return nil }
                default: if !number() { return nil }
                }
                nodes.append(CnJsonNode(from: from, next: UInt32(at) | mark))
            }
            // Closes each array and object that ends here.
            while true {
                space()
                guard let (last, object) = open.last else { return at == text.count ? (nodes, escaped) : nil }
                if eat(0x2C) {
                    space()
                    break
                }
                if !eat(object ? 0x7D : 0x5D) { return nil }
                nodes[last].next = UInt32(nodes.count)
                open.removeLast()
            }
        }
    }
}
/// The parsed text of `json.decode`; it keeps the first error.
nonisolated public final class CnJsonReader {
    let text: UnsafeBufferPointer<UInt8>
    /// Empty for an invalid text.
    let nodes: [CnJsonNode]
    /// Whether a key holds an escape.
    let escaped: Bool
    @exclusivity(unchecked) var places: [CnJsonPlace]
    @exclusivity(unchecked) var error: CnJsonError?
    init(_ text: String) {
        let bytes = UnsafeMutableBufferPointer<UInt8>.allocate(capacity: text.utf8.count)
        cnArraySize(bytes.count)
        _ = bytes.initialize(from: text.utf8)
        self.text = UnsafeBufferPointer(bytes)
        var parser = CnJsonParser(text: self.text)
        (nodes, escaped) = parser.nodes() ?? ([], false)
        places = [CnJsonPlace(node: 0, from: nodes.first?.start ?? 0, part: 1)]
    }
    deinit { text.deallocate() }
    func after(_ node: Int) -> Int { nodes[node].isOpen ? nodes[node].end : node + 1 }
    func parts(_ node: Int, _ each: (Int) -> Void) {
        var part = node + 1
        while part < nodes[node].end {
            each(part)
            part = after(part)
        }
    }
    func key(_ node: Int) -> (String, Bool) {
        var parser = CnJsonParser(text: text, at: nodes[node].start + 1)
        return parser.string()
    }
    /// Makes a part of `parent` the value with the next number.
    func enter(_ parent: Int, _ node: Int, _ from: Int, _ index: Int) -> Int {
        let place = CnJsonPlace(node: node, from: from, index: index, part: node + 1)
        if parent + 1 == places.count { places.append(place) } else { places[parent + 1] = place }
        return parent + 1
    }
    func member(_ parent: Int, _ node: Int, _ index: Int) -> Int {
        var parser = CnJsonParser(text: text, at: nodes[node].start + 1)
        _ = parser.skip()
        _ = parser.colon()
        return enter(parent, node, parser.at, index)
    }
    /// 0 `null`, 1 a boolean, 2 a number, 3 a string, 4 an array, 5 an object, -1 an invalid text.
    func kind(_ at: Int) -> Int {
        if nodes.isEmpty { return -1 }
        switch text[places[at].from] {
        case 0x6E: return 0
        case 0x74, 0x66: return 1
        case 0x22: return 3
        case 0x5B: return 4
        case 0x7B: return 5
        default: return 2
        }
    }
    /// The bytes of a value that is not an array or an object.
    func leaf(_ at: Int) -> Swift.Slice<UnsafeBufferPointer<UInt8>> { text[places[at].from..<nodes[places[at].node].end] }
    func path(_ at: Int) -> String {
        var path = "$"
        for step in 0..<at {
            let parent = places[step], place = places[step + 1]
            if text[parent.from] == 0x5B {
                path += "[\(place.index)]"
            } else if parent.entries != nil {
                path += "[\(cnJsonQuote(key(place.node).0))]"
            } else {
                path += ".\(key(place.node).0)"
            }
        }
        return path
    }
    func fail(_ at: Int, _ message: String) {
        if error == nil { error = CnJsonError(message: message, path: path(at)) }
    }
    func expected(_ at: Int, _ expected: String) {
        let found: String
        switch kind(at) {
        case 0: found = "null"
        case 1: found = "a boolean"
        case 2: found = "a number"
        case 3: found = "a string"
        case 4: found = "an array"
        case 5: found = "an object"
        default: return fail(at, "invalid JSON")
        }
        fail(at, "expected \(expected), found \(found)")
    }
    func string(_ at: Int) -> String? {
        if kind(at) != 3 { expected(at, "a string"); return nil }
        if nodes[places[at].node].next & CnJsonNode.mark == 0 {
            return String(decoding: UnsafeBufferPointer(rebasing: leaf(at).dropFirst().dropLast()), as: UTF8.self)
        }
        var parser = CnJsonParser(text: text, at: places[at].from + 1)
        let (held, half) = parser.string()
        if half { fail(at, "half of a surrogate pair"); return nil }
        return held
    }
    func number(_ at: Int, _ name: String = "a number") -> Double? {
        if kind(at) != 2 { expected(at, name); return nil }
        return Double(String(decoding: leaf(at), as: UTF8.self)) ?? 0
    }
    /// A number of at most 15 digits and no other part, the usual form of a whole number.
    func short(_ at: Int) -> Int? {
        if kind(at) != 2 { return nil }
        var index = places[at].from, value = 0
        let end = nodes[places[at].node].end, negative = text[index] == 0x2D
        if negative { index += 1 }
        if end - index > 15 { return nil }
        while index < end {
            let digit = Int(text[index]) - 0x30
            if digit < 0 || digit > 9 { return nil }
            value = value &* 10 &+ digit
            index += 1
        }
        return negative ? -value : value
    }
    /// A whole number; its range is the range of the type.
    func whole<T: Swift.FixedWidthInteger>(_ at: Int, _ name: String) -> T? {
        if let value = short(at) {
            if let whole = T(exactly: value) { return whole }
            fail(at, "out of range for \(name)")
            return nil
        }
        if T.bitWidth == 64 && T.self != Int.self && kind(at) == 3 {
            guard let text = string(at) else { return nil }
            let digits = text.utf8.first == 0x2D ? text.utf8.dropFirst() : text.utf8[...]
            if digits.isEmpty || digits.contains(where: { $0 < 0x30 || $0 > 0x39 }) || (digits.count > 1 && digits.first == 0x30) {
                fail(at, "invalid digits")
                return nil
            }
            if let value = T(text) { return value }
            fail(at, "out of range for \(name)")
            return nil
        }
        guard let value = number(at, T.bitWidth == 64 && T.self != Int.self ? "a number or a string" : "a number") else { return nil }
        if !value.isFinite || value.rounded(.towardZero) != value { fail(at, "not a whole number"); return nil }
        if let whole = T(exactly: value), T.self != Int.self || value.magnitude <= 9_007_199_254_740_991 { return whole }
        fail(at, "out of range for \(name)")
        return nil
    }
    /// The members in the order of a decoded map (prelude 17.5, rule 4).
    func entries(_ node: Int) -> [Int] {
        var places: [[UInt8]: Int] = [:], members: [(String, Int)] = []
        parts(node) { part in
            let key = key(part).0, bytes = Array(key.utf8)
            if let place = places[bytes] {
                members[place].1 = part
            } else {
                places[bytes] = members.count
                members.append((key, part))
            }
        }
        var indexed: [(UInt32, Int)] = [], named: [Int] = []
        for (key, part) in members {
            if let number = UInt32(key), number != UInt32.max, cnStrEq(String(number), key) {
                indexed.append((number, part))
            } else {
                named.append(part)
            }
        }
        indexed.sort { $0.0 < $1.0 }
        return indexed.map { $0.1 } + named
    }
}
nonisolated public func cnJsonParse(_ text: String) -> CnJsonReader { CnJsonReader(text) }
/// Opens an array (`expected` is -1, or the number of elements), a map (-2) or a record (-3), and gives its count (0
/// for a record); -1 after an error.
nonisolated public func cnJsonOpen(_ r: CnJsonReader, _ at: Int, _ expected: Int) -> Int {
    let kind = expected < -1 ? 5 : 4
    if r.kind(at) != kind {
        r.expected(at, kind == 5 ? "an object" : "an array")
        return -1
    }
    let node = r.places[at].node
    var count = 0, half = false
    if expected == -2 && r.escaped { r.parts(node) { half = half || r.key($0).1 } }
    if expected >= -1 { r.parts(node) { _ in count += 1 } }
    if half {
        r.fail(at, "half of a surrogate pair")
    } else if at >= 512 {
        r.fail(at, "nesting deeper than 512")
    } else if expected >= 0 && count != expected {
        r.fail(at, "expected \(expected) elements, found \(count)")
    } else {
        if expected != -2 { return count }
        let entries = r.entries(node)
        r.places[at].entries = entries
        return entries.count
    }
    return -1
}
nonisolated public func cnJsonItem(_ r: CnJsonReader, _ at: Int, _ index: Int) -> Int {
    if let entries = r.places[at].entries { return r.member(at, entries[index], index) }
    if index < r.places[at].next {
        r.places[at].next = 0
        r.places[at].part = r.places[at].node + 1
    }
    var node = r.places[at].part
    for _ in r.places[at].next..<index { node = r.after(node) }
    r.places[at].next = index + 1
    r.places[at].part = r.after(node)
    return r.enter(at, node, r.nodes[node].start, index)
}
nonisolated public func cnJsonKey(_ r: CnJsonReader, _ at: Int, _ part: Int) -> String { r.key(r.places[part].node).0 }
/// The member with this name, or -1; the last one wins.
nonisolated public func cnJsonField(_ r: CnJsonReader, _ at: Int, _ name: String) -> Int {
    var found = -1, after = 0, name = name
    let node = r.places[at].node
    if r.escaped {
        r.parts(node) { part in
            let (key, half) = r.key(part)
            if cnStrEq(key, name) && !half { found = part }
        }
        return found < 0 ? -1 : r.member(at, found, 0)
    }
    name.withUTF8 { name in
        let end = r.nodes[node].end
        var part = node + 1
        while part < end {
            let from = r.nodes[part].start + 1, quote = from + name.count
            // The quote after the name first: most other keys have another length.
            if quote < r.text.count && r.text[quote] == 0x22 {
                var index = 0
                while index < name.count && r.text[from + index] == name[index] { index += 1 }
                if index == name.count { (found, after) = (part, quote + 1) }
            }
            part = r.after(part)
        }
    }
    if found < 0 { return -1 }
    var parser = CnJsonParser(text: r.text, at: after)
    _ = parser.colon()
    return r.enter(at, found, parser.at, 0)
}
/// The kind of a value; a missing one is `null`.
nonisolated public func cnJsonKind(_ r: CnJsonReader, _ at: Int) -> Int { at < 0 ? 0 : r.kind(at) }
nonisolated public func cnJsonError(_ r: CnJsonReader) -> CnJsonError {
    r.error ?? CnJsonError(message: "invalid JSON", path: "$")
}
nonisolated public func cnJsonMissing(_ r: CnJsonReader, _ at: Int, _ name: String) -> CnJsonError {
    CnJsonError(message: "missing field", path: r.path(at) + "." + name)
}
nonisolated public func cnJsonUnknown(_ r: CnJsonReader, _ at: Int) -> CnJsonError {
    var parser = CnJsonParser(text: r.text, at: r.places[at].from + 1)
    let found = r.kind(at) == 3 ? cnJsonQuote(parser.string().0) : cnShowText(r.number(at) ?? 0)
    return CnJsonError(message: "unknown variant " + found, path: r.path(at))
}
/// A type that the reader reads as a whole.
nonisolated public protocol CnJsonLeaf {
    static func cnJson(_ r: CnJsonReader, _ at: Int) -> Self?
}
nonisolated public func cnJsonRead<T: CnJsonLeaf>(_ r: CnJsonReader, _ at: Int) -> T? { T.cnJson(r, at) }
extension Int: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Int? { r.whole(at, "int") } }
extension Int8: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Int8? { r.whole(at, "i8") } }
extension Int16: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Int16? { r.whole(at, "i16") } }
extension Int32: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Int32? { r.whole(at, "i32") } }
extension Int64: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Int64? { r.whole(at, "i64") } }
extension UInt8: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> UInt8? { r.whole(at, "u8") } }
extension UInt16: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> UInt16? { r.whole(at, "u16") } }
extension UInt32: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> UInt32? { r.whole(at, "u32") } }
extension UInt64: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> UInt64? { r.whole(at, "u64") } }
extension Double: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Double? { r.number(at) } }
extension Float: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Float? { r.number(at).map { Float($0) } } }
extension String: CnJsonLeaf { nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> String? { r.string(at) } }
extension Bool: CnJsonLeaf {
    nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Bool? {
        if r.kind(at) == 1 { return r.text[r.places[at].from] == 0x74 }
        r.expected(at, "a boolean")
        return nil
    }
}
extension Unicode.Scalar: CnJsonLeaf {
    nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> Unicode.Scalar? {
        guard let scalars = r.string(at)?.unicodeScalars else { return nil }
        if let only = scalars.first, scalars.count == 1 { return only }
        r.fail(at, "expected one character")
        return nil
    }
}
extension Array: CnJsonLeaf where Element == UInt8 {
    nonisolated public static func cnJson(_ r: CnJsonReader, _ at: Int) -> [UInt8]? {
        guard let text = r.string(at) else { return nil }
        let bytes = cnJsonBytes(text)
        if bytes == nil { r.fail(at, "invalid Base64") }
        return bytes
    }
}

// ----- std:http -----

/// `http.Headers`: the entries in the order of their first `set`; names compare without ASCII case (prelude 19.2).
nonisolated public struct CnHeaders: Sendable, CnEq, CnShow {
    public var cn_entries: [CnTuple2<String, String>] = []
    nonisolated public func cnEq(_ other: CnHeaders) -> Bool { cnHttpEq(self, other) }
    nonisolated public func cnShow(_ out: inout CnWriter) { out.write(cnHttpShow(self)) }
}
nonisolated private func cnHttpLower(_ unit: UInt8) -> UInt8 { unit >= 65 && unit <= 90 ? unit + 32 : unit }
nonisolated private func cnHttpSame(_ left: String, _ right: String) -> Bool {
    left.utf8.elementsEqual(right.utf8) { cnHttpLower($0) == cnHttpLower($1) }
}
nonisolated public func cnHttpHeaders(_ entries: [CnTuple2<String, String>]) -> CnHeaders {
    var headers = CnHeaders()
    // The places by name, so a long list costs no search for each entry.
    var places: [[UInt8]: Int] = [:]
    for entry in entries {
        let name = entry.p0.utf8.map(cnHttpLower)
        if let at = places[name] {
            headers.cn_entries[at] = CnTuple2(headers.cn_entries[at].p0, entry.p1)
        } else {
            places[name] = headers.cn_entries.count
            headers.cn_entries.append(entry)
        }
    }
    return headers
}
nonisolated public func cnHttpGet(_ headers: CnHeaders, _ name: String) -> String? {
    headers.cn_entries.first { cnHttpSame($0.p0, name) }?.p1
}
nonisolated public func cnHttpSet(_ headers: inout CnHeaders, _ name: String, _ value: String) {
    if let at = headers.cn_entries.firstIndex(where: { cnHttpSame($0.p0, name) }) {
        headers.cn_entries[at] = CnTuple2(headers.cn_entries[at].p0, value)
    } else {
        headers.cn_entries.append(CnTuple2(name, value))
    }
}
nonisolated public func cnHttpEq(_ left: CnHeaders, _ right: CnHeaders) -> Bool {
    left.cn_entries.count == right.cn_entries.count
        && left.cn_entries.allSatisfy { entry in
            right.cn_entries.contains { cnHttpSame($0.p0, entry.p0) && cnStrEq($0.p1, entry.p1) }
        }
}
nonisolated public func cnHttpShow(_ headers: CnHeaders) -> String {
    let parts = headers.cn_entries.map { cnTestQuote($0.p0) + ": " + cnTestQuote($0.p1) }
    return parts.isEmpty ? "Headers {}" : "Headers { " + parts.joined(separator: ", ") + " }"
}
/// `http.Request`.
nonisolated public struct CnHttpRequest: Sendable, CnEq {
    public var method: String
    public var path: String
    public var query: String
    public var headers: CnHeaders
    public var body: [UInt8]
    public init(method: String, path: String, query: String, headers: CnHeaders, body: [UInt8]) {
        self.method = method; self.path = path; self.query = query; self.headers = headers; self.body = body
    }
    nonisolated public func cnEq(_ other: CnHttpRequest) -> Bool {
        cnStrEq(method, other.method) && cnStrEq(path, other.path) && cnStrEq(query, other.query)
            && headers.cnEq(other.headers) && body == other.body
    }
}
/// `http.Response`.
nonisolated public struct CnHttpResponse: Sendable, CnEq {
    public var status: Int
    public var headers: CnHeaders
    public var body: [UInt8]
    public init(status: Int, headers: CnHeaders, body: [UInt8]) {
        self.status = status; self.headers = headers; self.body = body
    }
    nonisolated public func cnEq(_ other: CnHttpResponse) -> Bool {
        status == other.status && headers.cnEq(other.headers) && body == other.body
    }
}
/// `http.HttpErrorKind`.
nonisolated public enum CnHttpErrorKind: Int, Sendable, CnKey, CnCompare, CnShow {
    case network, timeout, invalidUrl
    nonisolated public func cnCmp(_ other: CnHttpErrorKind) -> Int {
        rawValue < other.rawValue ? -1 : rawValue > other.rawValue ? 1 : 0
    }
    nonisolated public func cnShow(_ out: inout CnWriter) {
        out.write(self == .network ? "Network" : self == .timeout ? "Timeout" : "InvalidUrl")
    }
}
/// `http.HttpError`.
nonisolated public struct CnHttpError: Sendable, CnEq, CnCompare, CnShow {
    public var kind: CnHttpErrorKind
    public var message: String
    public init(kind: CnHttpErrorKind, message: String) { self.kind = kind; self.message = message }
    nonisolated public func cnEq(_ other: CnHttpError) -> Bool { kind == other.kind && cnStrEq(message, other.message) }
    nonisolated public func cnCmp(_ other: CnHttpError) -> Int {
        let order = kind.cnCmp(other.kind)
        return order != 0 ? order : cnStrCompare(message, other.message)
    }
    nonisolated public func cnShow(_ out: inout CnWriter) {
        out.write("{ kind: "); kind.cnShow(&out); out.write(", message: "); out.write(cnTestQuote(message)); out.write(" }")
    }
}
/// `http.FetchOptions`.
nonisolated public struct CnFetchOptions: Sendable, CnEq {
    public var url: String
    public var method: String?
    public var headers: CnHeaders?
    public var body: [UInt8]?
    public var timeoutMs: Int?
    public init(url: String, method: String?, headers: CnHeaders?, body: [UInt8]?, timeoutMs: Int?) {
        self.url = url; self.method = method; self.headers = headers; self.body = body; self.timeoutMs = timeoutMs
    }
    nonisolated public func cnEq(_ other: CnFetchOptions) -> Bool {
        let same = headers == nil || other.headers == nil
            ? headers == nil && other.headers == nil : cnHttpEq(headers!, other.headers!)
        return cnStrEq(url, other.url) && cnHttpText(method, other.method) && same && body == other.body
            && timeoutMs == other.timeoutMs
    }
}
nonisolated private func cnHttpText(_ left: String?, _ right: String?) -> Bool {
    guard let left, let right else { return left == nil && right == nil }
    return cnStrEq(left, right)
}
/// `http.ServeOptions`.
nonisolated public struct CnServeOptions: Sendable, CnEq, CnShow {
    public var port: Int
    public var host: String?
    public var maxBodyBytes: Int?
    public init(port: Int, host: String?, maxBodyBytes: Int?) {
        self.port = port; self.host = host; self.maxBodyBytes = maxBodyBytes
    }
    nonisolated public func cnEq(_ other: CnServeOptions) -> Bool {
        port == other.port && cnHttpText(host, other.host) && maxBodyBytes == other.maxBodyBytes
    }
    nonisolated public func cnShow(_ out: inout CnWriter) {
        let limit = maxBodyBytes.map { "\($0)" } ?? "null"
        out.write("{ port: \(port), host: \(host.map(cnTestQuote) ?? "null"), maxBodyBytes: \(limit) }")
    }
}

/// A range of `int` values (SYN7): the first value, the last one and the stride.
nonisolated public struct CnRange: Sendable, Sequence {
    let first: Int
    let last: Int
    let stride: Int

    init(first: Int, last: Int, stride: Int) {
        self.first = first
        self.last = last
        self.stride = stride
    }

    public init(start: Int, end: Int, closed: Bool) {
        self.init(first: start, last: closed ? end : end - 1, stride: 1)
    }

    public func reversed() -> CnRange {
        CnRange(first: last, last: first, stride: -stride)
    }

    public func step(_ n: Int) -> CnRange {
        if n <= 0 { cnTrap("invalid argument") }
        let wide = cnIntMul(stride, n)
        let empty = stride > 0 ? first > last : first < last
        return CnRange(first: first, last: empty ? last : first + (last - first) / wide * wide, stride: wide)
    }

    public func makeIterator() -> Swift.StrideThrough<Int>.Iterator {
        Swift.stride(from: first, through: last, by: stride).makeIterator()
    }
}
