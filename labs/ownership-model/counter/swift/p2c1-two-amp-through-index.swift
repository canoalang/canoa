// P2-C1 (c). Two `&` arguments that pass through an index of one array. By 4.4 of the critique the paths
// `grid.Index.count` and `grid.Index.total` do not overlap, so the pass gives no error X1 and two MutDirect facts.
// Expected: swiftc rejects the text ("overlapping accesses to 'grid'").
nonisolated struct Row: Sendable { var cells: [Int]; var count: Int; var total: Int }
@MainActor func swap2(_ a: inout Int, _ b: inout Int) { let t = a; a = b; b = t }
@main @MainActor struct Main {
  static func main() {
    var grid = [Row(cells: [1, 2], count: 0, total: 0), Row(cells: [5], count: 7, total: 9)]
    swap2(&grid[0].count, &grid[1].total)
    print(grid[0].count, grid[1].total)
  }
}
