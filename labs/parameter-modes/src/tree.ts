export {}
declare const process: { argv: string[] }

type Node = { value: number; kids: Node[] }

function tree(depth: number, value: number): Node {
  return { value, kids: depth === 0 ? [] : [tree(depth - 1, value * 2 + 1), tree(depth - 1, value * 2 + 2)] }
}

function chain(depth: number): Node {
  let node: Node = { value: depth, kids: [] }
  for (let value = depth - 1; value >= 0; value--) node = { value, kids: [node] }
  return node
}

function walk(node: Node, out: Node[], stores: { count: number }, control: string | undefined): void {
  if (node.kids.length === 0) {
    // The negative control deliberately omits the value copy.
    out.push(control === "--alias-control" ? node : { value: node.value, kids: control === "--shallow-control" ? node.kids : [] })
    stores.count++
  } else visit(node, out, stores, control)
}

function visit(node: Node, out: Node[], stores: { count: number }, control: string | undefined): void {
  for (const child of node.kids) walk(child, out, stores, control)
}

function first(node: Node): number {
  while (node.kids.length !== 0) node = node.kids[0]!
  return node.value
}

const shape = process.argv[2]
const depth = Number(process.argv[3])
if (!Number.isInteger(depth) || depth < 0 || !((shape === "tree" && depth <= 16) || (shape === "chain" && depth <= 3000))) {
  throw new Error("invalid shape or depth")
}
const root = shape === "tree" ? tree(depth, 0) : chain(depth)
const out: Node[] = []
const stores = { count: 0 }
walk(root, out, stores, process.argv[4])
let hash = 0
for (const leaf of out) hash = (hash * 31 + leaf.value) % 1_000_000_007
const original = out[0]!.value
out[0]!.value += 7
if (first(root) !== original) throw new Error("leaf aliases input")
out[0]!.kids.push({ value: -1, kids: [] })
if (first(root) !== original) throw new Error("leaf children alias input")
console.log(`${shape} ${out.length} ${hash} ${stores.count}`)
