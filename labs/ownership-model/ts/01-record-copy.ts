// Hand-written as the TypeScript emitter would print 01-record-copy.canoa (draft 1: VAL3..VAL8, TGT2).
// Every store has a comment: MOVE, ALIAS or COPY, and the reason. `probe(...)` lines are test hooks.
import { print } from "./cn_rt.ts"
import { probe } from "./probe.ts"

export type Address = { city: string; zip: string }
export type User = { name: string; age: number; address: Address; tags: string[] }

// Generated copy functions (VAL3). Strings and numbers are shared.
function Address_copy(v: Address): Address {
  return { city: v.city, zip: v.zip }
}
function User_copy(v: User): User {
  return { name: v.name, age: v.age, address: Address_copy(v.address), tags: v.tags.slice() }
}

// u: read-only
function show(u: User): string {
  return `${u.name} ${u.age} ${u.address.city} [${u.tags.join(",")}]`
}

// u: owned (the body stores it: `let v = u`)
function older(u: User): User {
  let v = u // binding: `u` is a local at its last use -> MOVE
  v.age = v.age + 1
  v.address.city = "Porto"
  v.tags.push("older")
  probe("older: v changed", { v })
  return v // return: a local at its last use -> MOVE
}

export function main(): void {
  // binding: a literal is a temporary -> MOVE
  let a: User = { name: "Ana", age: 30, address: { city: "Lisboa", zip: "1000" }, tags: ["admin"] }
  // binding to a `const`: `a` is changed while `b` lives -> COPY
  const b = User_copy(a)
  probe("after const b = a", { a, b })
  a.age = 31
  a.address.city = "Faro"
  a.tags.push("dev")
  probe("after a changed", { a, b })
  // owned parameter: `a` is read again below -> COPY. binding `c`: a temporary -> MOVE
  const c = older(User_copy(a))
  probe("after older(a)", { a, b, c })
  print(show(a))
  print(show(b))
  print(show(c))
}

if (import.meta.main) main()
