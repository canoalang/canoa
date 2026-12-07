// C20. VAL4: "the source is not changed while that const lives". A pass that looks only at the
// statements of the scope sees no change of `user` between the binding and the last use of
// `snapshot`; the change comes through the call of a lambda that captured `user`.
// Canoa: let user = { visits: 0 }; const visit = () => { user.visits = user.visits + 1 }
//        const snapshot = user; visit(); print(snapshot.visits)
// Expected "0". This code prints "1".
import { print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type Visitor = { visits: number }
export function main(): void {
  let user: Visitor = { visits: 0 }
  const visit = (): void => {
    user.visits = user.visits + 1
  }
  const snapshot = user // ALIAS: no statement between here and the last use changes `user`
  probe("snapshot taken", { user }, { snapshot: [snapshot, "user"] })
  visit()
  probe("after visit()", { user }, { snapshot: [snapshot, "user"] })
  print(`C20 expected "0", got "${snapshot.visits}"`)
}
if (import.meta.main) main()
