// Hand-written as the Kotlin emitter would print 01-record-copy.canoa (draft 1: VAL3..VAL8, TGT5).
// A record is a class with `var` fields and generated `copy`, `equals`, `hashCode` (not a `data class`).
@file:JvmName("MainKt")

class Address(var city: String, var zip: String) {
  fun copy(): Address = Address(city, zip)
  override fun equals(other: Any?): Boolean = other is Address && city == other.city && zip == other.zip
  override fun hashCode(): Int = 31 * city.hashCode() + zip.hashCode()
}

class User(var name: String, var age: Long, var address: Address, var tags: MutableList<String>) {
  fun copy(): User = User(name, age, address.copy(), ArrayList(tags))
  override fun equals(other: Any?): Boolean =
    other is User && name == other.name && age == other.age && address == other.address && tags == other.tags
  override fun hashCode(): Int = 31 * (31 * (31 * name.hashCode() + age.hashCode()) + address.hashCode()) + tags.hashCode()
}

// u: read-only
fun show(u: User): String {
  return "${u.name} ${u.age} ${u.address.city} [${u.tags.joinToString(",")}]"
}

// u: owned (it is stored in `v`)
fun older(u: User): User {
  val v = u // MOVE (last use of an owned parameter): the same object
  v.age = v.age + 1
  v.address.city = "Porto"
  v.tags.add("older")
  return v // MOVE
}

fun main() {
  // `let a` is never assigned again: `val`. The object is changed in place.
  val a = User("Ana", 30, Address("Lisboa", "1000"), arrayListOf("admin"))
  val b = a.copy() // COPY (a changes later)
  a.age = 31
  a.address.city = "Faro"
  a.tags.add("dev")
  val c = older(a.copy()) // COPY (a is read later)
  println(show(a))
  println(show(b))
  println(show(c))
}
