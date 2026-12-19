enum Failure: Error { case empty }
func numbersOrThrow(_ x: Int) throws -> [Int] {
    if x == 0 { throw Failure.empty }
    return [x]
}
