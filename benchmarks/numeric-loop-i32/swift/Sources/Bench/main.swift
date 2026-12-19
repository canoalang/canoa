guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 100_000_000 else {
    fatalError("size must be an integer from 0 to 100000000")
}
var value: Int32 = 0
var hash: Int32 = -2128831035
for _ in 0..<n {
    hash = (hash ^ value) &* 16777619
    value &+= 1
}
print(hash)
