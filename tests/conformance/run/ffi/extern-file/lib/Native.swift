struct Odd: Error, CustomStringConvertible {
    let description = "odd"
}

@MainActor private var last = 0

func halfOf(_ value: Int) throws -> Int {
    guard value % 2 == 0 else { throw Odd() }
    return value / 2
}

func loadNote(_ id: Int) async -> String? { id == 0 ? nil : "note \(id)" }

func addAll(_ into: inout [Int], _ more: [Int]) { into += more }

@MainActor func nextId() -> Int {
    last += 1
    return last
}
