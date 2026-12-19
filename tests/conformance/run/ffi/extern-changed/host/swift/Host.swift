enum Failure: Error { case number }

@MainActor func fillAll(_ xs: inout [Int], _ at: inout Point, _ names: inout CnMap<String, Int>) -> Int {
    xs.append(3)
    at.x += 1
    names.cnSet("z", 9)
    return xs.count
}
func takeFrom(_ stock: inout Int, _ count: Int) -> Bool {
    if stock < count { return false }
    stock -= count
    return true
}
func appendTo(_ text: inout String, _ part: String) -> Int {
    let old = text.utf8.count
    text += part
    return old
}
@MainActor func changeAll(_ light: inout Light, _ maybe: inout Int?, _ pair: inout CnTuple2<Int, String>) {
    light = .green
    maybe = maybe == nil ? 5 : nil
    pair = CnTuple2(pair.p0 * 2, "new")
}
func parseInt(_ count: inout Int, _ text: String) throws -> Int {
    guard let value = Int(text) else { throw Failure.number }
    count += 1
    return value
}
