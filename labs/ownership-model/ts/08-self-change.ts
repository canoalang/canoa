// Hand-written as the TypeScript emitter would print 08-self-change.canoa (draft 1: VAL4, VAL8, TGT2).
import { idx, print } from "./cn_rt.ts"
import { probe } from "./probe.ts"

export type Job = { id: number; retries: number }
export type Phase =
  | { readonly kind: "Idle" }
  | { readonly kind: "Running"; readonly job: Job; readonly step: number }
  | { readonly kind: "Done"; readonly summary: string }

function Job_copy(v: Job): Job {
  return { id: v.id, retries: v.retries }
}
function Job_array_copy(xs: Job[]): Job[] {
  const n = xs.length
  const out = new Array<Job>(n)
  for (let i = 0; i < n; i++) out[i] = Job_copy(xs[i] as Job)
  return out
}

// top-level `let`: module variables
let queue: Job[] = []
let log: string[] = []
let processed = 0

function enqueue(id: number): void {
  queue.push({ id: id, retries: 0 })
}

function note(text: string): void {
  log.push(text)
}

function grow(): number {
  enqueue(99)
  return queue.length
}

function sizeThen(jobs: Job[], after: number): string {
  return `${jobs.length} then ${after}`
}

function drain(): number {
  let count = 0
  // A loop over a top-level place. The body calls `enqueue`; its effect summary says "writes
  // queue" -> the loop works on a COPY taken before (VAL4, VAL8).
  const queue_copy = Job_array_copy(queue)
  for (const job of queue_copy) {
    count = count + 1
    if (job.id < 3) {
      enqueue(job.id + 10)
    }
  }
  processed = processed + count
  return count
}

function phaseText(phase: Phase): string {
  switch (phase.kind) {
    case "Idle":
      return "idle"
    case "Running":
      return `running ${phase.job.id} step ${phase.step}`
    case "Done":
      return `done: ${phase.summary}`
  }
}

export function main(): void {
  queue = []
  log = []
  processed = 0

  // 1. the body changes the root of the place of the loop -> the loop works on a COPY taken before
  let xs = [1, 2, 3]
  const xs_copy = xs.slice()
  for (const x of xs_copy) {
    if (x < 3) {
      xs.push(x * 10)
    }
  }
  print(xs.join(","))

  let jobs: Job[] = [
    { id: 1, retries: 0 },
    { id: 2, retries: 0 },
  ]
  const jobs_copy = Job_array_copy(jobs) // COPY taken before (VAL4): a deep copy
  for (const job of jobs_copy) {
    idx(jobs, 0).retries = idx(jobs, 0).retries + job.id
    jobs.push({ id: job.id + 100, retries: job.retries })
    probe("inside the loop over jobs", { jobs, jobs_copy })
  }
  print(`${jobs.length} ${idx(jobs, 0).retries} ${idx(jobs, 2).id} ${idx(jobs, 3).id} ${idx(jobs, 2).retries}`)

  // 2. the arm changes the root of the matched place -> the match works on a copy taken before.
  // An enum value is shared (VAL3): the copy is the same object.
  let phase: Phase = { kind: "Running", job: { id: 7, retries: 1 }, step: 1 }
  const $m: Phase = phase
  switch ($m.kind) {
    case "Running": {
      const job = $m.job
      const step = $m.step
      phase = { kind: "Done", summary: `job ${job.id}` }
      print(`${job.id} ${job.retries} ${step} -> ${phaseText(phase)}`)
      break
    }
    default: {
      print("not running")
      break
    }
  }

  // 3.
  enqueue(1)
  enqueue(2)
  enqueue(5)
  // binding to a `const`: a view of a top-level `let`; `drain` may change it while `before`
  // lives (effect summary) -> COPY (VAL8)
  const before = Job_array_copy(queue)
  const n = drain()
  probe("after drain", { before, queue, jobs })
  print(`${before.length} ${n} ${queue.length} ${processed}`)

  // binding to a `const`: a view of `queue`; `note` writes only `log` -> ALIAS
  const head = idx(queue, 0)
  note(`head ${head.id}`)
  probe("head is a view of queue", { queue, log, before }, { head: [head, "queue"] })
  print(`${head.id} ${log.length}`)

  // The first argument is a view of `queue`. The second argument calls `grow`, which changes
  // `queue` (effect summary) -> the first argument is a COPY taken before (VAL8).
  const arg0 = Job_array_copy(queue)
  print(sizeThen(arg0, grow()))
  print(`${queue.length} ${idx(queue, 5).id}`)
}

if (import.meta.main) main()
