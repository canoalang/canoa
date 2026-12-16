guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 100_000_000 else {
    fatalError("size must be an integer from 0 to 100000000")
}
var value = 0.0
var sum = 0.0
for _ in 0..<n {
    sum += value
    value += 1.0
}
print(Int64(sum))
