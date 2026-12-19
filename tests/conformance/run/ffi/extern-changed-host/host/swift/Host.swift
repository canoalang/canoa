func push(_ xs: inout [Int], _ value: Int) { xs.append(value) }
func bump(_ n: inout Int) { n += 1 }
func take(_ stock: inout Int, _ count: Int) -> Bool {
    if stock < count { return false }
    stock -= count
    return true
}
func append(_ text: inout String, _ part: String) { text += part }
func spoil(_ ids: inout [Int]) { ids[0] = 9007199254740992 }
