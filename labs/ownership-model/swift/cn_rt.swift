// Lab runtime for the hand-written "generated" Swift. Stands for the Canoa runtime (TGT4).
// Swift 6 language mode. Every declaration states its isolation (ASY3). No Foundation.
// Runtime types and their methods are `nonisolated`: they hold no module state.

/// Float text by the ECMAScript rules (NUM5). Enough for the lab: a whole value prints without ".0".
nonisolated func cnFloatText(_ d: Double) -> String {
  // No call of `round` or `trunc`: on Linux they need libm, and the lab links no C library by name.
  if abs(d) < 1e15 && Double(Int(d)) == d { return String(Int(d)) }
  return "\(d)"
}

/// `s.length`: the number of scalars (STR2).
nonisolated func cnStrLen(_ s: String) -> Int {
  return s.unicodeScalars.count
}

/// `s.slice(from)`: counts scalars.
nonisolated func cnSliceFrom(_ s: String, _ from: Int) -> String {
  let u = s.unicodeScalars
  guard let i = u.index(u.startIndex, offsetBy: from, limitedBy: u.endIndex) else { return "" }
  return String(u[i...])
}

/// `s.trim()`.
nonisolated func cnTrim(_ s: String) -> String {
  let u = s.unicodeScalars
  var a = u.startIndex
  var b = u.endIndex
  while a < b && u[a].properties.isWhitespace { a = u.index(after: a) }
  while a < b && u[u.index(before: b)].properties.isWhitespace { b = u.index(before: b) }
  return String(u[a..<b])
}

/// `s.includes(part)` for a part of one ASCII byte: a scan of the UTF-8 bytes.
nonisolated func cnIncludesByte(_ s: String, _ byte: UInt8) -> Bool {
  if let found = s.utf8.withContiguousStorageIfAvailable({ bytes in bytes.contains(byte) }) { return found }
  return s.utf8.contains(byte)
}

/// `s.replaceAll(from, to)` on the UTF-8 bytes. The `replacing` of the Swift library is far slower:
/// bench/ssr_bench.swift measures both.
nonisolated func cnReplaceAll(_ s: String, _ from: String, _ to: String) -> String {
  let f = Array(from.utf8)
  let src = Array(s.utf8)
  let n = src.count
  let m = f.count
  if m == 0 || m > n { return s }
  var out: [UInt8] = []
  out.reserveCapacity(n + 16)
  var found = false
  var i = 0
  while i < n {
    var hit = src[i] == f[0] && i + m <= n
    var k = 1
    while hit && k < m {
      hit = src[i + k] == f[k]
      k += 1
    }
    if hit {
      out.append(contentsOf: to.utf8)
      i += m
      found = true
    } else {
      out.append(src[i])
      i += 1
    }
  }
  return found ? String(decoding: out, as: UTF8.self) : s
}

/// `s.split(sep)`: keeps empty parts, as TypeScript does.
nonisolated func cnSplit(_ s: String, _ sep: Character) -> [String] {
  return s.split(separator: sep, omittingEmptySubsequences: false).map { part in String(part) }
}

/// `xs.join(sep)` for an `int[]`.
nonisolated func cnJoinInts(_ xs: [Int], _ sep: String) -> String {
  return xs.map { x in String(x) }.joined(separator: sep)
}

/// `TextWriter` of the prelude (STR4): a byte writer. `write` appends UTF-8 bytes.
nonisolated struct TextWriter: Sendable {
  var buf: [UInt8] = []

  init() {}

  // `buf.append(contentsOf: s.utf8)` walks the view byte by byte. With the storage as a buffer it is one copy.
  mutating func write(_ s: String) {
    let done: Void? = s.utf8.withContiguousStorageIfAvailable { bytes in buf.append(contentsOf: bytes) }
    if done == nil { buf.append(contentsOf: s.utf8) }
  }

  mutating func writeInt(_ n: Int) {
    if n == 0 {
      buf.append(48)
      return
    }
    if n < 0 { buf.append(45) }
    let start = buf.count
    var v = n.magnitude
    while v > 0 {
      buf.append(UInt8(48 + v % 10))
      v /= 10
    }
    buf[start...].reverse()
  }

  mutating func writeFloat(_ d: Double) {
    if abs(d) < 1e15 && Double(Int(d)) == d {
      writeInt(Int(d))
    } else {
      write("\(d)")
    }
  }

  /// `w.toString()`. A Swift `String` cannot take over a `[UInt8]`: the bytes are validated and copied.
  consuming func toString() -> String {
    return String(decoding: buf, as: UTF8.self)
  }
}

/// `Result<T, E>` of the prelude. Swift's own `Result` needs `E: Error`.
nonisolated enum CnResult<T: Sendable, E: Sendable>: Sendable {
  case ok(T)
  case err(E)
}

extension CnResult: Equatable where T: Equatable, E: Equatable {}

/// `Map<K, V>` of the prelude: keeps the order of insertion.
nonisolated struct CnMap<K: Hashable & Sendable, V: Sendable>: Sendable {
  var index: [K: Int] = [:]
  var keys: [K] = []
  var values: [V] = []

  init() {}

  var size: Int { return keys.count }

  func has(_ key: K) -> Bool {
    return index[key] != nil
  }

  func get(_ key: K) -> V? {
    if let i = index[key] { return values[i] }
    return nil
  }

  mutating func set(_ key: K, _ value: consuming V) {
    if let i = index[key] {
      values[i] = value
    } else {
      index[key] = keys.count
      keys.append(key)
      values.append(value)
    }
  }

  /// A place for `&` and for a change in place: `m[key]!.field = x`. `_modify` yields the stored value itself.
  subscript(key: K) -> V? {
    get { return get(key) }
    _modify {
      if let i = index[key] {
        var slot: V? = .some(values[i])
        // The array keeps its own reference while `slot` lives, so a change of a buffer inside `slot` would copy it.
        // The runtime of the product must move the value out and back. The lab does not need it.
        yield &slot
        if let v = slot { values[i] = v }
      } else {
        var slot: V? = nil
        yield &slot
        if let v = slot { set(key, v) }
      }
    }
  }
}

extension CnMap: Equatable where V: Equatable {}

/// `Set<T>` of the prelude: keeps the order of insertion.
nonisolated struct CnSet<T: Hashable & Sendable>: Sendable, Equatable {
  var index: Set<T> = []
  var items: [T] = []

  init() {}

  init(_ xs: [T]) {
    for x in xs { add(x) }
  }

  var size: Int { return items.count }

  func has(_ x: T) -> Bool {
    return index.contains(x)
  }

  mutating func add(_ x: T) {
    if index.insert(x).inserted { items.append(x) }
  }
}
