@MainActor func calls() -> String {
    var out: [String] = []
    let item = Item(name: "a", tags: ["x"])
    var pair = twice(item)
    pair[0].tags.append("y")
    var head = first([item])!
    head.name = "b"
    out += [cnShowText(item), text(item, pair), cnShowText(head)]
    out.append("\(first([Int]()) == nil)")
    out.append("\(indexOf([item, head], Item(name: "b", tags: ["x"]))) \(indexOf(["p"], "q"))")
    let shape = Shape.named(name: "s")
    out.append("\(indexOf([.empty, shape], Shape.named(name: "s")))")
    out.append(text(shape, [shape, .empty]))
    let counts = count(["k", "l", "k"])
    out.append(counts.cnKeys().map { "\($0)\(counts[cnPlace: $0])" }.joined(separator: " "))
    out.append("\(largest([3, 9, 4], 0)) \(largest(["b", "a"], ""))")
    out.append("\(largest([1.5, Double.nan, 2.5], 0.5).isNaN ? "NaN" : "number") \(largest([false, true], false))")
    out.append("\(largest([Int64(3), 9], 4)) \(text(Unicode.Scalar("a"), [Unicode.Scalar("b")]))")
    out.append(largest([head, item], item).name)
    out.append(text("s", ["t"]))
    let point = Point(x: 1, y: 2)
    out.append(both(point, 5, [CnTuple2(point, 5), CnTuple2(Point(x: 1, y: 2), 4)]))
    out.append(mapped([1, 2], { "n\($0)" }).joined(separator: " "))
    var box = boxed(item, nil)
    box.value.tags.append("z")
    out.append("\(item.tags.count) \(unboxed(box))")
    out.append("\(indexOf([box], box))")
    return out.joined(separator: "\n")
}
