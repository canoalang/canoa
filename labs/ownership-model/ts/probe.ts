// Hook for the adversarial alias test (tools/alias-test.ts). A no-op in a normal run.
// `owners`: live bindings that hold their own value. `views`: live aliases, each with the name of
// the owner it looks into (null: the owner is in the frame of the caller, as for a read-only parameter).
export type Views = Record<string, readonly [value: unknown, root: string | null]>
export type Probe = (label: string, owners: Record<string, unknown>, views?: Views) => void

let active: Probe | undefined

export function setProbe(p: Probe | undefined): void {
  active = p
}

export function probe(label: string, owners: Record<string, unknown>, views?: Views): void {
  if (active !== undefined) active(label, owners, views)
}
