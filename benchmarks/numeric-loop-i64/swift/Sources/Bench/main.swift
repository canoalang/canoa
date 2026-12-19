guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 10_000_000 else {
    fatalError("size must be an integer from 0 to 10000000")
}
var value: Int64 = 0
var hash: Int64 = -3750763034362895579
for _ in 0..<n {
    hash = (hash ^ value) &* 1099511628211
    value &+= 1
}
print(hash)
