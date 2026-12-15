export {}
const TRACE = true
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

type Copies = { sites: number; expandedNodes: number }

function size(node: Node): number {
  let count = 1
  for (const child of node.kids) count += size(child)
  return count
}

function clone(node: Node): Node {
  return { value: node.value, kids: node.kids.map(clone) }
}

function copyValue(node: Node, _copies: Copies): Node {
  if (TRACE) { _copies.sites++; _copies.expandedNodes += size(node) }
  return clone(node)
}

// The reference and every-path lowering have the same readonly entry.
function readonly(node: Node, out: Node[], copies: Copies): void {
  if (node.kids.length === 0) out.push(copyValue(node, copies))
  else visitReadonly(node, out, copies)
}

function visitReadonly(node: Node, out: Node[], copies: Copies): void {
  for (const child of node.kids) readonly(child, out, copies)
}

// Some-path and the take-over line both produce this owned entry.
function owned(node: Node, out: Node[], copies: Copies): void {
  const taken = node
  if (taken.kids.length === 0) out.push(taken)
  else visitOwned(taken, out, copies)
}

function visitOwned(node: Node, out: Node[], copies: Copies): void {
  for (const child of node.kids) owned(copyValue(child, copies), out, copies)
}

function twoEntries(node: Node, out: Node[], copies: Copies): void {
  if (node.kids.length === 0) out.push(node)
  else visitTwoOwned(node, out, copies)
}

function visitTwoOwned(node: Node, out: Node[], copies: Copies): void {
  for (const child of node.kids) readonly(child, out, copies)
}

function observe(shape: string, depth: number, mode: string): [number, number, Copies] {
  const root = shape === "tree" ? tree(depth, 0) : chain(depth)
  const out: Node[] = []
  const copies: Copies = { sites: 0, expandedNodes: 0 }
  // root is an owner at its last source-language use.
  switch (mode) {
    case "reference": case "every": readonly(root, out, copies); break
    case "some": case "take": owned(root, out, copies); break
    case "two": twoEntries(root, out, copies); break
    default: throw new Error("invalid mode")
  }
  let hash = 0
  for (const leaf of out) {
    if (leaf.kids.length !== 0) throw new Error("non-leaf result")
    hash = (hash * 31 + leaf.value) % 1_000_000_007
  }
  return [out.length, hash, copies]
}

const shape = process.argv[2]
const depth = Number(process.argv[3])
const mode = process.argv[4]
if (!Number.isInteger(depth) || depth < 0 || !((shape === "tree" && depth <= 16) || (shape === "chain" && depth <= 3000))) throw new Error("invalid shape or depth")
if (!(mode === "reference" || mode === "every" || mode === "some" || mode === "two" || mode === "take")) throw new Error("invalid mode")
if (process.argv[5] !== undefined) {
  const n = Number(process.argv[5])
  if (!Number.isSafeInteger(n) || n < 0) throw new Error("invalid repetitions")
  let digest = 0
  for (let i = 0; i < n; i++) {
    const [count, hash] = observe(shape, depth, mode)
    digest = (digest * 31 + hash + count) % 1_000_000_007
  }
  console.log(digest)
} else {
  const [count, hash, copies] = observe(shape, depth, mode)
  console.log(`${shape} ${count} ${hash} ${copies.sites} ${copies.expandedNodes}`)
}
