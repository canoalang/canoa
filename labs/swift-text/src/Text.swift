#if canImport(Darwin)
import Darwin
#else
import Glibc
#endif

// STR5 keeps String storage, using byte semantics at comparisons and map keys.
nonisolated func scalarEqual(_ a: String, _ b: String) -> Bool {
  guard a == b else { return false }
  return a.utf8.withContiguousStorageIfAvailable { left in
    b.utf8.withContiguousStorageIfAvailable { right in
      guard left.count == right.count else { return false }
      guard !left.isEmpty else { return true }
      return memcmp(left.baseAddress!, right.baseAddress!, left.count) == 0
    }
  }.flatMap { $0 } ?? a.utf8.elementsEqual(b.utf8)
}

nonisolated struct ScalarKey: Hashable {
  let text: String
  static func == (a: Self, b: Self) -> Bool { scalarEqual(a.text, b.text) }
  func hash(into hasher: inout Hasher) {
    var text = text
    text.withUTF8 { hasher.combine(bytes: UnsafeRawBufferPointer($0)) }
  }
}

// Generated record equality and hashing must handle every string field explicitly.
nonisolated struct Record: Hashable {
  let name: String
  let group: String
  let revision: Int
  static func == (a: Self, b: Self) -> Bool {
    a.revision == b.revision && scalarEqual(a.name, b.name) && scalarEqual(a.group, b.group)
  }
  func hash(into hasher: inout Hasher) {
    hasher.combine(ScalarKey(text: name))
    hasher.combine(ScalarKey(text: group))
    hasher.combine(revision)
  }
}

nonisolated func scalarCount(_ text: String) -> Int {
  let bytes = text.utf8.count
  return bytes == text.utf16.count ? bytes : text.unicodeScalars.count
}

// The scan workload cuts only at ASCII delimiters, which are scalar boundaries.
nonisolated func byteFields(_ text: String, _ separator: UInt8) -> [String] {
  text.utf8.split(separator: separator, omittingEmptySubsequences: false)
    .map { String(decoding: $0, as: UTF8.self) }
}

@MainActor func facts(_ nativeControl: Bool) {
  let composed = "\u{e9}", decomposed = "e\u{301}"
  if nativeControl {
    var broken: [String: Int] = [:]
    broken[composed] = 1
    broken[decomposed] = 2
    if broken.count != 2 {
      Swift.print("native canonical map collapsed keys")
      exit(7)
    }
  }
  let samples = ["", "a", composed, decomposed, "\u{65e5}", "\u{1f600}",
                 "\u{1f44d}\u{1f3fd}", "a\0b", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"]
  var equalHashes = true
  for text in samples {
    let reconstructed = String(decoding: Array(text.utf8), as: UTF8.self)
    let a = ScalarKey(text: text), b = ScalarKey(text: reconstructed)
    equalHashes = equalHashes && a == b && a.hashValue == b.hashValue
  }
  var map: [ScalarKey: Int] = [:]
  map[ScalarKey(text: composed)] = 11
  map[ScalarKey(text: decomposed)] = 22
  let first = Record(name: composed, group: "x\0y", revision: 7)
  let second = Record(name: decomposed, group: "x\0y", revision: 7)
  let equal = Record(name: String(decoding: [0xc3, 0xa9], as: UTF8.self), group: "x\0y", revision: 7)
  let groupChanged = Record(name: composed, group: "x\0z", revision: 7)
  let revisionChanged = Record(name: composed, group: "x\0y", revision: 8)
  let records = [first: 31, second: 47, groupChanged: 59, revisionChanged: 61]
  Swift.print("scalar-equal \(scalarEqual(composed, decomposed))")
  Swift.print("equal-hashes \(equalHashes)")
  Swift.print("map \(map.count) \(map[ScalarKey(text: composed)]!) \(map[ScalarKey(text: decomposed)]!)")
  Swift.print("record \(first == second) \(first == equal) \(first.hashValue == equal.hashValue) \(records.count) \(records[equal]!)")
  Swift.print("counts " + samples.map { String(scalarCount($0)) }.joined(separator: " "))
  Swift.print("fields " + byteFields("a,,\u{e9},e\u{301},\u{1f600},", 44).map { String(scalarCount($0)) }.joined(separator: " "))
}

@MainActor @inline(never) func mapCache(_ candidate: Bool, _ n: Int) -> Int {
  var digest = 0
  for repetition in 0..<n {
    let suffixes = ["plain", "caf\u{e9}", "\u{65e5}\u{672c}", "\u{1f600}", "a-longer-word-with-a-longer-tail"]
    let words = (0..<1024).map { "key-\($0)-" + suffixes[$0 % suffixes.count] }
    var total = 0
    if candidate {
      var cache: [ScalarKey: Int] = [:]
      for i in 0..<65536 {
        let key = ScalarKey(text: words[(i * 17 + repetition) % words.count])
        cache[key, default: 0] += 1
      }
      for (i, word) in words.enumerated() { total += (i + 1) * cache[ScalarKey(text: word), default: 0] }
      total += cache.count
    } else {
      var cache: [String: Int] = [:]
      for i in 0..<65536 { cache[words[(i * 17 + repetition) % words.count], default: 0] += 1 }
      for (i, word) in words.enumerated() { total += (i + 1) * cache[word, default: 0] }
      total += cache.count
    }
    digest = (digest * 31 + total) % 1_000_000_007
  }
  return digest
}

@MainActor @inline(never) func textScan(_ candidate: Bool, _ n: Int) -> Int {
  var digest = 0
  for repetition in 0..<n {
    let row = "42,alpha,beta,,\u{e9},\u{65e5},\u{1f600}\n"
    let corpus = String(repeating: row, count: 50000 / row.utf8.count) + String(repetition % 10)
    let lines = candidate ? byteFields(corpus, 10) : corpus.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
    var total = 0
    for line in lines {
      let fields = candidate ? byteFields(line, 44) : line.split(separator: ",", omittingEmptySubsequences: false).map(String.init)
      for field in fields { total = (total * 31 + (candidate ? scalarCount(field) : field.unicodeScalars.count)) % 1_000_000_007 }
    }
    digest = (digest * 31 + total) % 1_000_000_007
  }
  return digest
}

@MainActor @inline(never) func asciiCount(_ candidate: Bool, _ n: Int) -> Int {
  var digest = 0
  for repetition in 0..<n {
    let text = String(repeating: "a", count: 65536 + repetition % 10)
    var total = 0
    for _ in 0..<1000 { total += candidate ? scalarCount(text) : text.unicodeScalars.count }
    digest = (digest * 31 + total) % 1_000_000_007
  }
  return digest
}

@main struct Run {
  @MainActor static func main() {
    let args = CommandLine.arguments
    if args.count == 2 && args[1] == "facts" { facts(false); return }
    if args.count == 2 && args[1] == "native-control" { facts(true); return }
    precondition(args.count == 4, "workload reference|candidate repetitions")
    let candidate = args[2] == "candidate"
    precondition(candidate || args[2] == "reference")
    let n = Int(args[3])!
    precondition(n >= 0)
    switch args[1] {
    case "map-cache": Swift.print(mapCache(candidate, n))
    case "text-scan": Swift.print(textScan(candidate, n))
    case "ascii-count": Swift.print(asciiCount(candidate, n))
    default: preconditionFailure("unknown workload")
    }
  }
}
