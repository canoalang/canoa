private func told(_ result: CnResult<String, LoadError>) -> String {
    switch result {
    case .ok(let value): return value
    case .err(.notFound(let missing)): return "\(missing.key): \(missing.tried.joined(separator: "+"))"
    case .err(.denied(let code)): return "code \(code)"
    case .err(.busy): return "is busy"
    }
}
@MainActor func calls() -> String {
    var out: [String] = []
    for key in ["a", "xy", "door", ""] {
        let result = load(key)
        out.append(told(result))
        if case .err(let error) = result { out.append("\(describe(error)); \(cnShowText(error))") }
    }
    out.append([save("k"), save("")].map { one in
        if case .err(let error) = one { return cnShowText(error) }
        return "saved"
    }.joined(separator: " "))
    out.append([check("abc"), check(""), check("abcd")].map { one in
        switch one {
        case .ok(let value): return "\(value)"
        case .err(let error): return error.rawValue
        }
    }.joined(separator: " "))
    out.append([parse("7"), parse("x")].map { one in
        switch one {
        case .ok(let value): return "\(value)"
        case .err(let error): return error.message
        }
    }.joined(separator: " "))
    let made = LoadError.notFound(missing: Missing(key: "k", tried: ["here"]))
    out += [describe(made), settle(.ok(3)), settle(.err(made))]
    if case .err(let more) = traced(CnResult<Int, LoadError>.err(made), 5), case .notFound(var missing) = more.error {
        missing.tried.append("there")
        out.append("\(more.at) \(describe(.notFound(missing: missing))) \(describe(made))")
    }
    out.append(settle(retry { .ok($0) }))
    out.append(settle(retry { $0 == 1 ? .err(made) : .ok($0) }))
    out.append(settle(retry { .err(.denied(code: $0)) }))
    return out.joined(separator: "\n")
}
