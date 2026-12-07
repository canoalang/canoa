// Number kernels, Swift target. Build and run: see ../README.md (run.sh does it).
//   swiftc -parse-as-library -O -wmo swift/rt.swift swift/bench_main.swift <build dir>/swift/kernels_gen.swift -o <build dir>/swift/bench
import Glibc

func nowNanos() -> UInt64 {
    var ts = timespec()
    clock_gettime(CLOCK_MONOTONIC, &ts)
    return UInt64(ts.tv_sec) &* 1_000_000_000 &+ UInt64(ts.tv_nsec)
}

/// Hides a value from the optimizer. Without it, a pure kernel (fib without checks) is moved out of the timing loop.
@_optimize(none)
func opaque<T>(_ x: T) -> T { x }

func envNum(_ name: String, _ fallback: Int) -> Int {
    if let p = getenv(name), let v = Int(String(cString: p)) { return v }
    return fallback
}

struct H {
    var samples = envNum("CN_SAMPLES", 15)
    var sampleNanos = UInt64(envNum("CN_SAMPLE_MS", 500)) * 1_000_000
    var warmNanos = UInt64(envNum("CN_WARM_MS", 300)) * 1_000_000
    var only: [String] = {
        if let p = getenv("CN_ONLY") { return String(cString: p).split(separator: ",").map(String.init) }
        return []
    }()

    /// Runs `f` until the warm-up time is over, then takes timed runs: `samples` at least, and for `sampleNanos` at least.
    /// Prints the best and the median.
    mutating func bench(_ kernel: String, _ variant: String, _ f: () -> Int) {
        if !only.isEmpty && !only.contains(kernel) { return }
        let t0 = nowNanos()
        var check = f()
        var runs = 1
        while runs < 3 || nowNanos() - t0 < warmNanos {
            check = f()
            runs += 1
        }
        var times: [UInt64] = []
        let s0 = nowNanos()
        while times.count < samples || (nowNanos() - s0 < sampleNanos && times.count < 5000) {
            let t = nowNanos()
            let r = f()
            times.append(nowNanos() - t)
            precondition(r == check, "the result changed between runs")
        }
        times.sort()
        print("RESULT\tswift\t\(kernel)\t\(variant)\t\(times[0])\t\(times[times.count / 2])\t\(check)")
    }
}

/// The same pseudo-random data on every target: a 32-bit LCG, values from bits 8..32.
final class Data {
    var xs64: [Int] = [], xs32: [Int32] = []
    var da64: [Int] = [], da32: [Int32] = []
    var db64: [Int] = [], db32: [Int32] = []
    var big64: [Int] = []
    var bytes: [UInt8] = []
    var sorted64: [Int] = [], sorted32: [Int32] = []
    var keys64: [Int] = [], keys32: [Int32] = []
    var ma: [Double] = [], mb: [Double] = []
    let fibN = envNum("CN_FIB_N", 35)
    let sieveN = envNum("CN_SIEVE_N", 5_000_000)
    let formatN = envNum("CN_FORMAT_N", 200_000)
    let matN = envNum("CN_MAT_N", 160)
    let bigBase = envNum("CN_BIG_BASE", 1_700_000_000_000)

    init() {
        var seed: UInt32 = 12345
        func next() -> Int {
            seed = seed &* 1664525 &+ 1013904223
            return Int(seed >> 8)
        }
        let n = 1_000_000
        for _ in 0..<n { xs64.append(next() % 1000) }
        for _ in 0..<n { da64.append(next() % 41 - 20) }
        for _ in 0..<n { db64.append(next() % 41 - 20) }
        for _ in 0..<n { big64.append(5_000_000_000 + next() % 1_000_000) }
        for _ in 0..<n { bytes.append(UInt8(truncatingIfNeeded: next() >> 16)) }
        for i in 0..<n { sorted64.append(2 * i) }
        for _ in 0..<200_000 { keys64.append(next() % 2_000_000) }
        for _ in 0..<(matN * matN) { ma.append(Double(next() % 1000) / 1000.0) }
        for _ in 0..<(matN * matN) { mb.append(Double(next() % 1000) / 1000.0) }
        xs32 = xs64.map { Int32($0) }
        da32 = da64.map { Int32($0) }
        db32 = db64.map { Int32($0) }
        sorted32 = sorted64.map { Int32($0) }
        keys32 = keys64.map { Int32($0) }
    }
}

func matChecksum(_ c: [Double]) -> Int {
    var s = 0.0
    for x in c {
        s += x
    }
    return Int(s * 1000.0)
}

// K4: fixed-width wrapping types (NUM3). The same code in designs A, B and C.
func fnv1a32(_ data: [UInt8]) -> UInt32 {
    var h: UInt32 = 0x811c9dc5
    for b in data {
        h = (h ^ UInt32(b)) &* 0x01000193
    }
    return h
}

func fnv1a64(_ data: [UInt8]) -> UInt64 {
    var h: UInt64 = 0xcbf29ce484222325
    for b in data {
        h = (h ^ UInt64(b)) &* 0x100000001b3
    }
    return h
}

@main
struct Main {
    static func main() {
        var h = H()
        let d = Data()
        h.bench("fnv1a32", "NUM3") { Int(fnv1a32(opaque(d.bytes))) }
        h.bench("fnv1a64", "NUM3") { Int(Int64(bitPattern: fnv1a64(opaque(d.bytes)))) }
        runSmall(&h, d)
        runBig(&h, d)
    }
}
