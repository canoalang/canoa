// Hand-written as the Swift emitter would print 06-nested-collections.canoa (draft 1: VAL3..VAL8, TGT4, ASY3).
// `Map` and `Set` are the ordered types of the runtime (`CnMap`, `CnSet`). They must be `Sendable` and
// `Equatable` under conditions, or no record that holds one can be.

nonisolated struct Member: Sendable, Equatable {
  var name: String
  var roles: CnSet<String>
}

nonisolated struct Team: Sendable, Equatable {
  var name: String
  var members: [Member]
  var scores: CnMap<String, Int>
}

nonisolated struct Org: Sendable, Equatable {
  var teams: CnMap<String, Team>
  var tags: CnSet<String>
}

// xs: read-only. The result is a COPY of an element: in Swift a plain expression.
@MainActor func first(_ xs: [Member]) -> Member {
  return xs[0]
}

// A type parameter needs no copy function in Swift (F6-1 does not apply): every value can be copied.
@MainActor func firstOf<T>(_ xs: [T]) -> T? {
  return xs.count > 0 ? xs[0] : nil
}

// &all: `inout`. m: owned.
@MainActor func register(_ all: inout [Member], _ m: consuming Member) {
  all.append(m) // MOVE
}

// &org: `inout`. team: owned.
@MainActor func addTeam(_ org: inout Org, _ team: consuming Team) {
  org.tags.add(team.name)
  org.teams.set(team.name, team) // key: a string is shared. team -> MOVE (last use)
}

@MainActor func teamSize(_ org: Org, _ name: String) -> Int {
  let team = org.teams.get(name) // ALIAS. Swift has no view of an entry: the value shares the buffers (retains).
  return team == nil ? 0 : team!.members.count
}

@MainActor func roles(_ m: Member) -> String {
  var text = ""
  for role in m.roles.items {
    if !text.isEmpty {
      text += "+"
    }
    text += role
  }
  return "\(m.name):\(text)"
}

@MainActor func describe(_ team: Team) -> String {
  var parts: [String] = []
  for m in team.members {
    parts.append(roles(m))
  }
  for i in team.scores.keys.indices {
    let who = team.scores.keys[i]
    let score = team.scores.values[i]
    parts.append("\(who)=\(score)")
  }
  return "\(team.name) [\(parts.joined(separator: " "))]"
}

@main @MainActor struct Main {
  static func main() {
    var org = Org(teams: CnMap(), tags: CnSet())

    var ana = Member(name: "Ana", roles: CnSet(["admin"]))
    let bia = Member(name: "Bia", roles: CnSet(["dev"]))

    var core = Team(name: "core", members: [], scores: CnMap())
    register(&core.members, ana) // COPY (ana is used later)
    register(&core.members, bia) // MOVE (last use)
    ana.roles.add("owner")
    core.scores.set("ana", 10)
    core.scores.set("bia", 7)

    addTeam(&org, core) // COPY (core is used later)
    core.name = "core-2"
    core.members[0].roles.add("lead")
    core.scores.set("ana", 11)
    addTeam(&org, core) // MOVE (last use)

    print(roles(ana))
    print(describe(org.teams.get("core")!))
    print(describe(org.teams.get("core-2")!))

    let f = first(org.teams.get("core")!.members)
    var g = firstOf(org.teams.get("core-2")!.members)
    if g != nil {
      g!.roles.add("guest")
      print(roles(g!))
    }
    print(roles(f))
    print(roles(org.teams.get("core-2")!.members[0]))
    print("\(teamSize(org, "core")) \(teamSize(org, "none")) \(org.tags.size) \(org.tags.has("core-2"))")

    // a view of a map entry; the map changes after the last use of the view
    let team = org.teams.get("core")! // ALIAS
    let size = team.members.count
    org.teams.set("empty", Team(name: "empty", members: [], scores: CnMap()))
    print("\(size) \(org.teams.size)")
  }
}
