// C21. No second reading is needed here: VAL3 ("an enum value is shared, never copied") and
// VAL4 ("a store moves when the source is a temporary") together give an alias bug with `try`.
// Canoa: type State = { items: int[] }
//        let cached: Result<State, string> = .Ok({ items: [1] })
//        fn load(): Result<State, string> { return cached }   // return of a top-level: COPY; an enum: shared
//        fn bump(): Result<int, string> { let s = try load(); s.items.push(2); return .Ok(s.items.length) }
//        bump(); bump(); print(lengths)
// `s` has its own value: expected "2 2". This code prints "2 3" and changes `cached`.
// Rust clones in `load` and prints "2 2": the two targets differ under the same rules.
import { print } from "../ts/cn_rt.ts"
import { probe } from "../ts/probe.ts"
type State = { items: number[] }
type Result<T, E> = { readonly kind: "Ok"; readonly value: T } | { readonly kind: "Err"; readonly error: E }
let cached: Result<State, string> = { kind: "Ok", value: { items: [1] } }
function load(): Result<State, string> {
  return cached // COPY of an enum value: the same object (VAL3)
}
function bump(): Result<number, string> {
  const $r = load() // `try`
  if ($r.kind === "Err") return { kind: "Err", error: $r.error }
  let s = $r.value // MOVE: the payload of a temporary
  s.items.push(2)
  probe("bump: s changed", { s, cached })
  return { kind: "Ok", value: s.items.length }
}
export function main(): void {
  cached = { kind: "Ok", value: { items: [1] } }
  const a = bump()
  const b = bump()
  print(`C21 expected "2 2", got "${a.kind === "Ok" ? a.value : -1} ${b.kind === "Ok" ? b.value : -1}"`)
}
if (import.meta.main) main()
