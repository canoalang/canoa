// Hand-written as the Kotlin emitter would print 06-nested-collections.canoa (draft 1: VAL3..VAL8, TGT5).
@file:JvmName("MainKt")

class Member(var name: String, var roles: LinkedHashSet<String>) {
  fun copy(): Member = Member(name, LinkedHashSet(roles))
  override fun equals(other: Any?): Boolean = other is Member && name == other.name && roles == other.roles
  override fun hashCode(): Int = 31 * name.hashCode() + roles.hashCode()
}

class Team(var name: String, var members: MutableList<Member>, var scores: LinkedHashMap<String, Long>) {
  fun copy(): Team = Team(name, cnCopyList(members) { it.copy() }, LinkedHashMap(scores))
  override fun equals(other: Any?): Boolean =
    other is Team && name == other.name && members == other.members && scores == other.scores
  override fun hashCode(): Int = 31 * (31 * name.hashCode() + members.hashCode()) + scores.hashCode()
}

class Org(var teams: LinkedHashMap<String, Team>, var tags: LinkedHashSet<String>) {
  fun copy(): Org = Org(cnCopyMap(teams) { it.copy() }, LinkedHashSet(tags))
  override fun equals(other: Any?): Boolean = other is Org && teams == other.teams && tags == other.tags
  override fun hashCode(): Int = 31 * teams.hashCode() + tags.hashCode()
}

// xs: read-only. return: a part of a read-only parameter; the result is owned by the caller (VAL5) -> COPY
fun first(xs: MutableList<Member>): Member {
  return xs[0].copy()
}

// `T` is erased on the JVM. A type parameter has no generated copy function (VAL3), so it comes as a hidden
// argument (FINDING F6-1). The caller passes `Member::copy`.
fun <T> firstOf(xs: MutableList<T>, copyT: (T) -> T): T? {
  return if (xs.size > 0) copyT(xs[0]) else null
}

// &all: a list is passed itself. m: owned.
fun register(all: MutableList<Member>, m: Member) {
  all.add(m) // a local at its last use -> MOVE
}

// &org: a record is passed itself. team: owned.
fun addTeam(org: Org, team: Team) {
  org.tags.add(team.name)
  org.teams.put(team.name, team) // value: a local at its last use -> MOVE
}

fun teamSize(org: Org, name: String): Long {
  val team = org.teams[name] // a view of a map entry -> ALIAS
  return if (team == null) 0 else team.members.size.toLong()
}

fun roles(m: Member): String {
  var text = ""
  for (role in m.roles) {
    if (!text.isEmpty()) {
      text += "+"
    }
    text += role
  }
  return "${m.name}:$text"
}

fun describe(team: Team): String {
  val parts: MutableList<String> = ArrayList()
  for (m in team.members) {
    parts.add(roles(m))
  }
  for (entry in team.scores.entries) {
    val who = entry.key
    val score = entry.value
    parts.add("$who=$score")
  }
  return "${team.name} [${parts.joinToString(" ")}]"
}

fun main() {
  val org = Org(LinkedHashMap(), LinkedHashSet())

  val ana = Member("Ana", linkedSetOf("admin"))
  val bia = Member("Bia", linkedSetOf("dev"))

  val core = Team("core", ArrayList(), LinkedHashMap())
  register(core.members, ana.copy()) // owned parameter: `ana` is used below -> COPY
  register(core.members, bia) // owned parameter: a local at its last use -> MOVE
  ana.roles.add("owner")
  core.scores.put("ana", 10L)
  core.scores.put("bia", 7L)

  addTeam(org, core.copy()) // owned parameter: `core` is changed and used below -> COPY
  core.name = "core-2"
  core.members[0].roles.add("lead")
  core.scores.put("ana", 11L)
  addTeam(org, core) // owned parameter: a local at its last use -> MOVE

  println(roles(ana))
  println(describe(org.teams["core"]!!))
  println(describe(org.teams["core-2"]!!))

  val f = first(org.teams["core"]!!.members)
  val g = firstOf(org.teams["core-2"]!!.members, Member::copy)
  if (g != null) {
    g.roles.add("guest")
    println(roles(g))
  }
  println(roles(f))
  println(roles(org.teams["core-2"]!!.members[0]))
  println("${teamSize(org, "core")} ${teamSize(org, "none")} ${org.tags.size} ${org.tags.contains("core-2")}")

  // a view of a map entry; the map changes after the last use of the view
  val team = org.teams["core"]!! // ALIAS
  val size = team.members.size
  org.teams.put("empty", Team("empty", ArrayList(), LinkedHashMap()))
  println("$size ${org.teams.size}")
}
