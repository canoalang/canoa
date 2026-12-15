# L6: parameter passing

Status: **partial M2-01, correctness baseline only**. No timing ratio, passing L6
gate, new parameter rule or compiler implementation is claimed here.

The governing experiment is [ROAD L6](../../spec/decisions/ROAD-scope-and-order.md).
The current rule remains [VAL5](../../spec/decisions/VAL-values.md), with stores
and movable places defined in [values and ownership](../../spec/language/values-and-ownership.md).
Every-path, some-path, two-entry and the explicit take-over line still need their
comparisons against idiomatic native references. The 1.5 threshold and ROAD's
documented fallback remain unchanged.

## Sources and observations

The runner uses the unchanged native ports of ownership-model programs
[3](../ownership-model/programs/03-reducer.canoa) and
[7](../ownership-model/programs/07-state-machine.canoa), including their full
golden outputs. These are legacy correctness oracles. Their historical ownership
comments are not a derivation of the current VAL5 rule.

The new `src/` ports reproduce the E9 mutually recursive traversal from the
original architecture survey (`survey/critique-compiler-architecture.md`, E9,
in the parent research workspace). The experiment is self-contained here:

```text
walk(node, &out):
  if node.kids is empty: out.push(value-copy(node))
  else: visit(node, &out)
visit(node, &out):
  for child in node.kids: walk(child, &out)
```

These ports model the readonly, every-path baseline. A binary tree has heap-style
IDs (root 0, children `2*v+1` and `2*v+2`); a chain has IDs 0 through depth.
The tree depths are 0, 4 and 16; chain depths are 0, 10 and 3000. Construction
of the chain is iterative; traversal remains mutually recursive. The largest
tree contains 131071 nodes and 65536 leaves. The largest chain contains 3001
nodes and one leaf. Each output contains shape, leaf count, the rolling leaf-ID
digest (multiply by 31, modulo 1000000007), and logical leaf-store count.
The Python oracle computes these independently.

After computing the digest, each port changes a returned leaf's value and adds
a child to it, then checks the original input still has its original first leaf.
TypeScript and Kotlin also run deliberately broken variants that share either
the leaf object or its child array. All six negative controls must fail with
the corresponding alias assertion. A checksum alone would miss these bugs.
The counter measures logical leaf stores; it does not measure physical heap
allocations, Swift copy-on-write work or reference-count operations.

## Rerun

Use the pinned tools installed by `ci/install.sh` (Linux or macOS), with Node,
Bun and Java installed first as in `.github/workflows/l6.yml`:

```sh
bash ci/install.sh linux # use macos on the Apple host
python3 labs/parameter-modes/verify.py --kotlin-lib target/ci/kotlin/kotlinc/lib
python3 labs/parameter-modes/verify.py --node-stack-kib 4096 --jvm-stack-kib 4096 --kotlin-lib target/ci/kotlin/kotlinc/lib
```

The first command uses the default Node stack. On the development Linux host,
the depth-3000 Node chain fails with `Maximum call stack size exceeded`, so that
profile exits 1. Kotlin's default JVM stack also overflowed on that case in one
local run after passing in another. Depth and expected output are unchanged.
The second profile explicitly requests 4096 KiB stacks for Node and the JVM
and independently records additional default-stack probes for both. It does not
turn default failures into passing cases. Other targets retain their default
launches. CI runs the explicit profile on both hosts and retains both
default-stack observations, whose outcomes can depend on the host and runtime.

Each profile checks 56 executions: eight cases on Node, Bun, Rust 1.98, Rust
stable, Swift default isolation, Swift MainActor default isolation and Kotlin
JVM. Both pinned TypeScript compilers check the ports under the strict flags;
Rust, Swift and Kotlin builds reject warnings. Outputs must match byte for byte.
The runner exits 0 only when all 56 executions and six negative controls pass.

Build products go under `target/parameter-modes/`. Separate stdout, stderr,
exit status and command metadata go under `target/ci-evidence/`, along with
`l6-sem-default-report.json` or `l6-sem-node4096-jvm4096-report.json`. Each report records
the revision, source hashes, CPU model, logical CPU count, kernel, hosted image,
actual tool versions and commands/flags. The recorder's elapsed command times
are correctness-run metadata, **not benchmark measurements**. Reports explicitly
retain `taskComplete: false` and `labGate: "not-evaluated"`. A missing tool or
wrong pinned version is a failure. CI always uploads the retained evidence.

## Measurement hosts and remaining work

On 2026-12-15 the owner delegated host selection. Use the existing
`ubuntu-24.04` and `xcode-27` hosted runners for the one-off L6 experiment, with
host identity and raw trials retained. This does not establish the fixed-host
regression baseline required by [testing §12.4](../../spec/toolchain/testing.md).
No dedicated benchmark runner has been provisioned or verified.

Before closing M2-01, add all parameter-mode/reference variants for the four
programs, validate equivalent outputs and ownership behavior, then collect
copy observations and release measurements following testing §12. The paired
size/zero trials, raw outputs, ratios, unchanged 1.5 calculation and any required
take-over line must be reviewable for every target. Any proposed rule change
requires a written ruling before the compiler depends on it.
