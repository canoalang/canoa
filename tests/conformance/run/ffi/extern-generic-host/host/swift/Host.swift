func last<T>(_ xs: [T]) -> T? { xs.last }
func larger<T: CnCompare>(_ a: T, _ b: T) -> T { a.cnCmp(b) < 0 ? b : a }
func keep<T: CnShow>(_ value: T, _ log: inout String) -> T {
    log += "kept \(cnShowText(value))"
    return value
}
func pick<A: CnShow & CnEq, B: CnEq>(_ a: A, _ b: B, _ seen: inout [A]) -> B {
    if !seen.contains(where: { $0.cnEq(a) }) { seen.append(a) }
    return b
}
