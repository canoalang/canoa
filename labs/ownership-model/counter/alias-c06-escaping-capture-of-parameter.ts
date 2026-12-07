// C06. VAL5: a parameter is owned only when the body "stores or returns" it. A capture by an
// escaping lambda is not in that list: `user` is read-only and the caller passes its own object.
// Canoa: fn greeter(user: User): () => string { return () => `hi ${user.name}` }
//        let u = { name: "Ana" }; const greet = greeter(u); u.name = "Bia"; print(greet())
// Expected "hi Ana". This code prints "hi Bia".
import { print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type User = { name: string }
let captured: User | undefined // test hook only: makes the captured object visible to the probe
function greeter(user: User): () => string {
  captured = user
  return () => `hi ${user.name}`
}
export function main(): void {
  let u: User = { name: "Ana" }
  const greet = greeter(u) // read-only argument: no copy
  u.name = "Bia"
  probe("after u changed", { u, capturedByGreet: captured })
  print(`C06 expected "hi Ana", got "${greet()}"`)
}
if (import.meta.main) main()
