func listed() -> String {
  let fields = field.allCases.map(\.rawValue).joined(separator: ", ")
  let alls = all.allCases.map { "\($0.rawValue)" }.joined(separator: ", ")
  let sames = Same.allCases.map { "\($0.rawValue)" }.joined(separator: ", ")
  return "\(fields) \(field(rawValue: "a") == .field) \(alls) \(all(rawValue: 3) == nil) \(sames) \(Same(rawValue: 2) == .same)"
}
