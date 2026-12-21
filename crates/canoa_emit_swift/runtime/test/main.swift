// The native tests of the Swift runtime (`cn_rt.swift`), run by the target tests of `canoa_emit_swift`
// (`CANOA_TARGET_TESTS=1`), which compile this file with the runtime and read the output. The fixtures come from
// the number lab (`labs/number-tower`):
// - `float_text.txt`: the IEEE bits and the text of Node's `Number.prototype.toString` (NUM5) for the 285 values of
//   `cases/floattext.in` and the 1,000 values of `tools/gen_cases.ts doubles`;
// - `int_edges.txt`: the cases of design A (`int`), `f.rem` and `tofloat int` of `cases/edges.expected`, and the
//   index functions of section 6.1 of `language/numbers-and-text.md`.
//
//   main floats < float_text.txt   `<bits> <text>` for each line, under the start function
//   main edges < int_edges.txt     `<case> => <result>` for each case, with the forms that the printer writes
//   main trap <case>               `before`, then the case under the start function: it traps
//   main <scenario> [n]            the scenarios at the end of this file
#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#endif

func fbits(_ x: Double) -> String {
    if x.isNaN { return "f:7ff8000000000000" }
    let h = String(x.bitPattern, radix: 16)
    return "f:" + String(repeating: "0", count: 16 - h.count) + h
}

func pf(_ s: Substring) -> Double { Double(bitPattern: UInt64(s.dropFirst(2), radix: 16)!) }

/// One case of `int_edges.txt`, with the Swift forms of `language/numbers-and-text.md`, section 6.1.
func eval(_ op: Substring, _ a: [Substring]) -> String {
    func i(_ k: Int) -> Int { Int(a[k])! }
    func f(_ k: Int) -> Double { pf(a[k]) }
    switch op {
    case "a.add": return String(cnIntAdd(i(0), i(1)))
    case "a.sub": return String(cnIntSub(i(0), i(1)))
    case "a.mul": return String(cnIntMul(i(0), i(1)))
    case "a.neg": return String((-i(0)))
    case "a.div": return String(cnIntDiv(i(0), i(1)))
    case "a.rem": return String(cnIntRem(i(0), i(1)))
    case "a.pow": return String(cnIntPow(i(0), i(1)))
    case "a.fdiv": return fbits((Double(i(0)) / Double(i(1))))
    case "a.floor": return String(cnIntFromFloat(f(0).rounded(.down)))
    case "a.ceil": return String(cnIntFromFloat(f(0).rounded(.up)))
    case "a.trunc": return String(cnIntFromFloat(f(0).rounded(.towardZero)))
    case "a.round": return String(cnIntFromFloat(cnRoundHalfUp(f(0))))
    case "a.text":
        var w = CnWriter()
        w.write(i(0))
        return "\"" + w.finish() + "\""
    case "f.rem": return fbits(f(0).truncatingRemainder(dividingBy: f(1)))
    case "tofloat": return fbits(Double(i(1))) // `tofloat int <n>`
    case "idx.add": return String(cnIdxAdd(i(0), i(1)))
    case "idx.mul": return String(cnIdxMul(i(0), i(1)))
    case "idx.cadd": return String(cnIdxCheckedAdd(i(0), i(1)))
    case "idx.cmul": return String(cnIdxCheckedMul(i(0), i(1)))
    default: fatalError("unknown operation \(op)")
    }
}

/// `op arg arg # comment` without the comment, as the operation and its arguments.
func parse(_ text: Substring) -> (Substring, [Substring]) {
    let words = (text.split(separator: "#").first ?? "").split(separator: " ")
    return (words[0], Array(words.dropFirst()))
}

func printLine(_ text: String) { cnPrint { cn_o in cn_o.write(text) } }

let args = CommandLine.arguments
switch args.count > 1 ? args[1] : "" {
case "arrays":
    cnStart(args)
    var values = [1]
    cnPush(&values, 2)
    cnPushAll(&values, [3, 4])
    printLine(values.map(String.init).joined(separator: ","))
    for index in [0, 3, -1, -4, -5, 4, -9_007_199_254_740_991, 9_007_199_254_740_991] {
        printLine(String(cnAt(values, index) ?? -1))
    }
    printLine(String(cnAt([Int](), -1) ?? -1))
    printLine(cnSpread([[1, 2], [], [3]]).map(String.init).joined(separator: ","))
    var nested = [[1], [2]]
    let original = nested
    cnPush(&nested[cnPlace: 0], 3)
    printLine(String(original[0].count) + " " + String(nested[0].count))
    let optional: [Int?] = [nil, 5]
    printLine(String(cnFlat(cnAt(optional, 0)) ?? -1))
    printLine(String(cnFlat(cnAt(optional, -1)) ?? -1))
    cnArraySize(2_147_483_647)
    exit(cnEnd(0))
case "array-ranges":
    for (name, message, text) in [("", "", ""), ("Name", "", "Name"), ("", "message", "message"), ("Name", "message", "Name: message")] {
        let value = CnError(name: name, message: message)
        precondition(value.cnShow() == text)
        precondition(value.cnEq(CnError(name: name, message: message)))
    }
    precondition(!CnError(name: "é", message: "same").cnEq(CnError(name: "e\u{301}", message: "same")))
    precondition(!CnError(name: "same", message: "é").cnEq(CnError(name: "same", message: "e\u{301}")))
    let bounds = [-9_007_199_254_740_991, -5, -4, -1, 0, 2, 4, 9_007_199_254_740_991]
    let source = [1, 2, 3, 4]
    for start in bounds {
        for end in bounds {
            let first = min(max(start < 0 ? 4 + start : start, 0), 4)
            let last = min(max(end < 0 ? 4 + end : end, 0), 4)
            precondition(cnSlice(source, start, end) == Array(source.dropFirst(first).prefix(max(0, last - first))))
            let count = min(max(end, 0), 4 - first)
            var values = source
            let removed = cnSplice(&values, start, end, [8, 9])
            precondition(removed == Array(source.dropFirst(first).prefix(count)))
            precondition(values == Array(source.prefix(first)) + [8, 9] + Array(source.dropFirst(first + count)))
        }
    }
    var copied = cnSlice([[1], [2]], 0, 9_007_199_254_740_991)
    let original = copied
    copied[0].append(3)
    precondition(original == [[1], [2]])
    precondition(cnSlice([Int](), -1, 1).isEmpty)
    var aliased = [1, 2, 3]
    let inserted = aliased
    precondition(cnSplice(&aliased, 1, 1, inserted) == [2])
    precondition(aliased == [1, 1, 2, 3, 3])
    var empty: [Int?] = []
    precondition(cnSplice(&empty, -1, 9_007_199_254_740_991, [nil, 7]).isEmpty)
    precondition(cnSplice(&empty, 0, -1, []).isEmpty)
    precondition(cnSplice(&empty, 0, 9_007_199_254_740_991, []) == [nil, 7])
    precondition(empty.isEmpty)
    precondition(cnFilled(3, 7) == [7, 7, 7])
    precondition(cnFilled(0, [1]).isEmpty)
    let fillSource = [1]
    var filled = cnFilled(2, fillSource)
    filled[0].append(2)
    precondition(filled[1] == [1] && fillSource == [1])
    precondition(cnFilled(2, Optional<Int>.none) == [nil, nil])
    print("ok array ranges")
    exit(0)
case "array-index":
    cnStart(args)
    printLine("before")
    let values = [1]
    let index = args.count > 2 ? Int(args[2])! : -1
    printLine(String(values[cnIndex(index, values.count)]))
case "array-place":
    cnStart(args)
    printLine("before")
    func index() -> Int { printLine("index"); return -1 }
    func value() -> Int { printLine("value"); return 1 }
    func set(_ place: inout Int, _ value: Int) { place = value }
    var values = [0]
    set(&values[cnPlace: index()], value())
    printLine("continued past the index trap")
case "array-filled-negative":
    cnStart(args)
    printLine("before")
    let count = args.count > 2 ? Int(args[2])! : -1
    _ = cnFilled(count, 1)
case "array-filled-limit":
    cnStart(args)
    printLine("before")
    _ = cnFilled(2_147_483_648, 1)
case "array-limit":
    cnStart(args)
    printLine("before")
    cnArraySize(2_147_483_648)
    printLine("continued past the limit")
case "floats":
    cnStart(args)
    while let line = readLine() {
        let bits = line.prefix(16)
        let x = Double(bitPattern: UInt64(bits, radix: 16)!)
        cnPrint { cn_o in
            cn_o.write(bits)
            cn_o.write(" ")
            cnWriteFloat(&cn_o, x)
        }
        if cnFloatText(x) != line.dropFirst(17) { printLine("cnFloatText differs from cnWriteFloat") }
    }
    exit(cnEnd(0))
case "edges":
    while let line = readLine() {
        let left = line[..<line.firstRange(of: " => ")!.lowerBound]
        let (op, a) = parse(left)
        printLine(left + " => " + eval(op, a))
    }
case "trap":
    cnStart(args)
    printLine("before")
    let (op, a) = parse(Substring(args.dropFirst(2).joined(separator: " ")))
    printLine("after " + eval(op, a))
    exit(cnEnd(0))
case "message":
    cnStart(args)
    printLine("before")
    cnTrap("the message")
case "assert":
    cnStart(args)
    cnAssert(true)
    printLine("before")
    cnAssert(false, "this text is not written")
    exit(cnEnd(0))
case "int-in":
    cnStart(args)
    printLine("before")
    printLine(String(cnIntIn(9_007_199_254_740_991)))
    printLine(String(cnIntIn(-9_007_199_254_740_992)))
    exit(cnEnd(0))
case "no-start":
    printLine("before")
    cnTrap("outside the start function")
case "native":
    // A failure of Swift itself under the start function: the handler of SIGILL and SIGTRAP flushes and ends with 70.
    cnStart(args)
    printLine("before")
    let xs = [1, 2, 3]
    printLine(String(xs[args.count + 5]))
    exit(cnEnd(0))
case "end":
    cnStart(args)
    printLine("before")
    exit(cnEnd(cnStatus(Int(args[2])!)))
case "big":
    // More than the 65,536 bytes of the buffer, then one line longer than the buffer: the order stays.
    cnStart(args)
    for i in 0..<2_000 { cnPrint { cn_o in cn_o.write(i); cn_o.write(String(repeating: "-", count: 95)) } }
    printLine(String(repeating: "x", count: 70_000))
    printLine("end")
    exit(cnEnd(0))
case "strings":
    let pairs: [(String, String)] = [
        ("", ""), ("", "a"), ("a", "b"), ("ab", "abc"), ("Z", "a"), ("\u{E9}", "e\u{301}"), ("e\u{301}", "e\u{301}"),
        ("\u{FF5E}", "\u{1F600}"), ("\u{1F600}", "\u{1F600}"), ("a\u{0}", "a"), ("\u{7F}", "\u{80}"),
    ]
    for (a, b) in pairs { printLine("\(cnStrEq(a, b)) \(cnStrCompare(a, b))") }
    // Long strings (more than 15 UTF-8 bytes) built at run time: equal with their own storage, canonically equal with
    // other scalars, and one value with itself.
    let long = String(repeating: "\u{E9}", count: 12)
    let same = String(repeating: "\u{E9}", count: 12)
    let decomposed = String(repeating: "e\u{301}", count: 12)
    printLine("\(cnStrEq(long, same)) \(cnStrEq(long, decomposed)) \(cnStrEq(long, long))")
case "writer":
    var w = CnWriter(capacity: 1)
    w.write("ab")
    w.write("xcdx".dropFirst().dropLast())
    w.write(Unicode.Scalar(0x1F600)!)
    w.write(-42)
    w.write(Int64.min)
    w.write(UInt64.max)
    w.write(0)
    let copy = w
    w.write("!")
    printLine(w.toString())
    printLine(copy.toString())
    var long = CnWriter()
    for _ in 0..<1_000 { long.write("0123456789") }
    printLine(String(long.toString().utf8.count) + " " + String(CnWriter().finish().isEmpty))
    printLine(w.finish())
case "float":
    for (a, b) in [(2.0, 0.5), (1.0, Double.infinity), (-1.0, -Double.infinity), (1.0, Double.nan), (Double.nan, 0.0),
                   (0.0, -1.0), (-8.0, 1.0 / 3.0), (10.0, 21.0)] {
        printLine(cnFloatText(cnFloatPow(a, b)))
    }
    for x in [2.5, -2.5, 0.49999999999999994, -0.5, 1.5, -1.5] { printLine(cnFloatText(cnRoundHalfUp(x))) }
default:
    fatalError("unknown mode")
}
