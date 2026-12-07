// Hand-written as the TypeScript emitter would print 05-closures.canoa (draft 1: VAL7, TGT2).
import { print } from "./cn_rt.ts"
import { probe } from "./probe.ts"

export type Counter = { next: () => number; reset: () => void }
export type Ops = { inc: (n: number) => number; label: (n: number) => string }
export type Visitor = { name: string; visits: number }

function Visitor_copy(v: Visitor): Visitor {
  return { name: v.name, visits: v.visits }
}

function makeCounter(start: number): () => number {
  let n = start // a captured `let`: a native shared variable (VAL7)
  return () => {
    n = n + 1
    return n
  }
}

function makeCounterRecord(start: number): Counter {
  let n = start
  return {
    next: () => {
      n = n + 1
      return n
    },
    reset: () => {
      n = start
    },
  }
}

function applyTwice(f: (n: number) => number, x: number): number {
  return f(f(x))
}

export function main(): void {
  // 1.
  const a = makeCounter(0)
  const b = makeCounter(10)
  print(`${a()} ${a()} ${b()} ${a()}`)

  // 2.
  let total = 0
  const add = (x: number): void => {
    total = total + x
  }
  const get = (): number => total
  add(5)
  add(7)
  total = total + 100
  print(`${get()} ${total}`)

  // 3.
  const limit = 3
  let seen: number[] = []
  const xs = [1, 2, 3, 4, 5, 6]
  const big = xs.filter((x) => x > limit) // elements are `int`: shared, no copy exists
  const scaled = big.map((x) => x * limit)
  xs.forEach((x) => {
    seen.push(x * 2)
  })
  probe("after the lambdas", { xs, big, scaled, seen })
  print(`${big.join(",")} | ${scaled.join(",")} | ${seen.length}`)

  // 4.
  const ops: Ops = { inc: (n) => n + limit, label: (n) => `#${n}` }
  print(ops.label(applyTwice(ops.inc, 1)))
  const c = makeCounterRecord(5)
  // binding to a `const` that is only read; `c` is not changed while `d` lives -> ALIAS
  const d = c
  print(`${c.next()} ${d.next()} ${c.next()}`)
  c.reset()
  print(`${d.next()}`)

  // 5.
  let user: Visitor = { name: "Ana", visits: 0 }
  const visit = (): void => {
    user.visits = user.visits + 1
  }
  visit()
  visit()
  user.name = "Bia"
  // binding to a `const`: `user` is a captured `let`, and a call (`visit`) can change it while
  // `snapshot` lives -> COPY
  const snapshot = Visitor_copy(user)
  visit()
  probe("after visit()", { user, snapshot })
  print(`${user.name} ${user.visits} ${snapshot.visits}`)
}

if (import.meta.main) main()
