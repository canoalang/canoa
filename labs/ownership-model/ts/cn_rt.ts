// Lab runtime for the hand-written "generated" TypeScript. Stands for the Canoa runtime (TGT2).
// Erasable syntax only.

export const out: string[] = []
let capture = false

/** `print(x)` of the prelude. The alias test captures the lines. */
export function print(value: unknown): void {
  if (capture) out.push(String(value))
  else console.log(String(value))
}

export function captureOutput(on: boolean): void {
  capture = on
  out.length = 0
}

/** A trap (ERR2): an exception of the runtime. */
export function trap(message: string): never {
  throw new Error(`trap: ${message}`)
}

/** `xs[i]` (ERR4): traps out of range. */
export function idx<T>(xs: readonly T[], i: number): T {
  if (i < 0 || i >= xs.length) trap(`index ${i} out of range (length ${xs.length})`)
  return xs[i] as T
}

/** `s.length`: the number of scalars (STR2). */
export function strLen(s: string): number {
  let n = 0
  for (const _ of s) n++
  return n
}

/** `TextWriter` of the prelude (STR4). A mutable object: it is passed itself to an `&` parameter (VAL6). */
export type TextWriter = { buf: string }

export function TextWriter_new(): TextWriter {
  return { buf: "" }
}

/** `x!` (ERR2): traps on `null`. */
export function nonNull<T>(v: T | undefined): T {
  if (v === undefined) trap("null value")
  return v as T
}
