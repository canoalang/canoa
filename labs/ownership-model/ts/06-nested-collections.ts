// Hand-written as the TypeScript emitter would print 06-nested-collections.canoa (draft 1, TGT2).
import { idx, nonNull, print } from "./cn_rt.ts"
import { probe } from "./probe.ts"

export type Member = { name: string; roles: Set<string> }
export type Team = { name: string; members: Member[]; scores: Map<string, number> }
export type Org = { teams: Map<string, Team>; tags: Set<string> }

// Generated copy functions (VAL3).
function Member_copy(v: Member): Member {
  return { name: v.name, roles: new Set(v.roles) }
}
function Team_copy(v: Team): Team {
  const members = new Array<Member>(v.members.length)
  for (let i = 0; i < members.length; i++) members[i] = Member_copy(v.members[i] as Member)
  return { name: v.name, members: members, scores: new Map(v.scores) }
}

// xs: read-only
function first(xs: Member[]): Member {
  // return: a part of a read-only parameter; the result is owned by the caller (VAL5) -> COPY
  return Member_copy(idx(xs, 0))
}

// `T` is erased in TypeScript. "A generated copy function of the type" (VAL3) does not exist for
// a type parameter, so it comes as a hidden argument (FINDING F6-1).
function firstOf<T>(xs: T[], T_copy: (v: T) => T): T | undefined {
  return xs.length > 0 ? T_copy(idx(xs, 0)) : undefined
}

// &all: an array is passed itself. m: owned.
function register(all: Member[], m: Member): void {
  all.push(m) // a local at its last use -> MOVE
}

function addTeam(org: Org, team: Team): void {
  org.tags.add(team.name) // a string is shared
  org.teams.set(team.name, team) // value: a local at its last use -> MOVE
}

function teamSize(org: Org, name: string): number {
  const team = org.teams.get(name) // a view of a map entry -> ALIAS (see the Rust file: ambiguous)
  return team === undefined ? 0 : team.members.length
}

function roles(m: Member): string {
  let text = ""
  for (const role of m.roles) {
    if (text.length !== 0) {
      text += "+"
    }
    text += role
  }
  return `${m.name}:${text}`
}

function describe(team: Team): string {
  let parts: string[] = []
  for (const m of team.members) {
    parts.push(roles(m))
  }
  for (const [who, score] of team.scores) {
    parts.push(`${who}=${score}`)
  }
  return `${team.name} [${parts.join(" ")}]`
}

export function main(): void {
  let org: Org = { teams: new Map(), tags: new Set() }

  let ana: Member = { name: "Ana", roles: new Set(["admin"]) }
  const bia: Member = { name: "Bia", roles: new Set(["dev"]) }

  let core: Team = { name: "core", members: [], scores: new Map() }
  register(core.members, Member_copy(ana)) // owned parameter: `ana` is used below -> COPY
  register(core.members, bia) // owned parameter: a local at its last use -> MOVE
  ana.roles.add("owner")
  core.scores.set("ana", 10)
  core.scores.set("bia", 7)
  probe("after register", { org, ana, core })

  addTeam(org, Team_copy(core)) // owned parameter: `core` is changed and used below -> COPY
  core.name = "core-2"
  idx(core.members, 0).roles.add("lead")
  core.scores.set("ana", 11)
  probe("after the first addTeam", { org, ana, core })
  addTeam(org, core) // owned parameter: a local at its last use -> MOVE

  print(roles(ana))
  print(describe(nonNull(org.teams.get("core"))))
  print(describe(nonNull(org.teams.get("core-2"))))

  const f = first(nonNull(org.teams.get("core")).members)
  let g = firstOf(nonNull(org.teams.get("core-2")).members, Member_copy)
  if (g !== undefined) {
    g.roles.add("guest")
    print(roles(g))
  }
  probe("after first and firstOf", { org, ana, f, g })
  print(roles(f))
  print(roles(idx(nonNull(org.teams.get("core-2")).members, 0)))
  print(`${teamSize(org, "core")} ${teamSize(org, "none")} ${org.tags.size} ${org.tags.has("core-2")}`)

  // binding to a `const` that is only read -> ALIAS. `org` changes after the last use of `team`.
  const team = nonNull(org.teams.get("core"))
  const size = team.members.length
  probe("team is a view of org", { org, ana, f, g }, { team: [team, "org"] })
  org.teams.set("empty", { name: "empty", members: [], scores: new Map() })
  print(`${size} ${org.teams.size}`)
}

if (import.meta.main) main()
