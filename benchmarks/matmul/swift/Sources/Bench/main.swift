guard CommandLine.arguments.count == 2,
      let n = Int(CommandLine.arguments[1]),
      n >= 0, n <= 10_000 else {
    fatalError("size must be an integer from 0 to 10000")
}
let size = 160

func matmul(_ a: [Double], _ b: [Double], _ c: inout [Double], _ n: Int) {
    for i in 0..<n {
        for k in 0..<n {
            let aik = a[i * n + k]
            for j in 0..<n {
                c[i * n + j] += aik * b[k * n + j]
            }
        }
    }
}

// The work is in a function: top-level variables of `main.swift` are globals with access checks.
func run() {
    var a = [Double](repeating: 0, count: size * size)
    var b = [Double](repeating: 0, count: size * size)
    for i in 0..<size {
        for j in 0..<size {
            a[i * size + j] = Double((i * 3 + j * 7) % 10)
            b[i * size + j] = Double((i * 5 + j * 2) % 10)
        }
    }
    var digest = 0
    for round in 0..<n {
        var c = [Double](repeating: 0, count: size * size)
        matmul(a, b, &c, size)
        var total = 0.0
        for value in c { total += value }
        digest += Int(total)
        a[round * 17 % (size * size)] = Double(Int(c[round * 131 % (size * size)]) % 10)
    }
    print(digest)
}

run()
