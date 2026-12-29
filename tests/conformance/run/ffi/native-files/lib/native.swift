import Foundation

final class Counter {
    private var n = 0

    func add() -> Int {
        n += 1
        return n
    }
}

func twice(_ x: Int) -> Int { x * 2 }

func nativeHalf(_ x: Int) throws -> Int {
    guard x % 2 == 0 else { throw CocoaError(.formatting) }
    return x / 2
}
