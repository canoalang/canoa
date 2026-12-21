const n = Number(process.argv[2]);
if (process.argv.length !== 3 || !Number.isInteger(n) || n < 0 || n > 4_000_000) {
  throw new Error("size must be an integer from 0 to 4000000");
}
type Tree = { leaf: number } | { left: Tree; right: Tree };

function build(lo: number, hi: number): Tree {
  if (hi - lo === 1) return { leaf: lo };
  const mid = lo + Math.trunc((hi - lo) / 2);
  return { left: build(lo, mid), right: build(mid, hi) };
}

function collect(tree: Tree, out: number[]): void {
  if ("leaf" in tree) {
    out.push(tree.leaf);
  } else {
    collect(tree.left, out);
    collect(tree.right, out);
  }
}

if (n === 0) {
  console.log("0 0");
} else {
  const tree = build(0, n);
  let digest = 0;
  let count = 0;
  for (let round = 0; round < 5; round++) {
    const leaves: number[] = [];
    collect(tree, leaves);
    count += leaves.length;
    for (const value of leaves) digest = (digest * 31 + value + round) % 1000000007;
  }
  console.log(`${count} ${digest}`);
}
