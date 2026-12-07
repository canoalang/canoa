// The order of evaluation of a call with an `&` argument, as TypeScript prints it (store back for a number).
// Expected: "i v" for `set(&xs[i()], v())` and "v i" for `set2(v(), &xs[i()])`: strict left to right.
const log: string[] = []
function i(): number {
  log.push("i")
  return 1
}
function v(): number {
  log.push("v")
  return 7
}
function set(_slot: number, value: number): number {
  return value
}
function set2(value: number, _slot: number): number {
  return value
}
const xs = [0, 0, 0]
{
  const i0 = i()
  xs[i0] = set(xs[i0]!, v())
}
console.log(log.join(" "), "| set(&xs[i()], v())")
log.length = 0
{
  const v0 = v()
  const i0 = i()
  xs[i0] = set2(v0, xs[i0]!)
}
console.log(log.join(" "), "| set2(v(), &xs[i()])")
