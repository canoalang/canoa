# L6: parameter passing

Status: **M2-01 experiment complete**. Twelve hosted collections support keeping
the current every-path rule with the machine take-over line. See the
[written conclusion](CONCLUSION.md), [all ratios](results/ratios.md) and
[assessment](results/assessment.json). These are handwritten native experiments;
the fixed-host regression baseline remains unverified.

The governing experiment is [ROAD L6](../../spec/decisions/ROAD-scope-and-order.md).
The current rule remains [VAL5](../../spec/decisions/VAL-values.md), with stores
and movable places defined in [values and ownership](../../spec/language/values-and-ownership.md).
Every-path, some-path, two-entry and the explicit take-over line have counted
E9 ports and reducer/state-machine variants below, with release comparisons
against idiomatic native references retained in `results/`. The 1.5 threshold and ROAD's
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

## E9 parameter-mode copies

The separate `copy-modes` ports accept `shape depth mode`, where mode is
`reference`, `every`, `some`, `two` or `take`. Their functions are internal lab
functions. No change to the stable readonly native entry of a public function
is proposed. The root is an owner at its last use; retaining it in the caller
would require an additional caller-side copy before an owned call.

The idiomatic recursive reference and every-path lowering use the same readonly
entry: copy a leaf into the result, otherwise pass a view to `visit`. Under
some-path, `walk` takes ownership because its leaf arm stores its whole parameter.
`visit` still reads its parameter, and each ordinary loop variable is a view;
passing that view to an owned `walk` copies its entire subtree. The take-over
line makes every-path `walk` owned too, giving the same native kernel as
some-path for this example. It cannot repair E9's amplification.

Two-entry `walk` consumes the root at its owning entry, moving a root leaf
directly and otherwise selects the owning `visit`. That entry still calls the
readonly `walk` entry for child views. It
does not move elements out of an ordinary loop. Thus it copies the same leaves
as every-path except for depth zero, where it moves the root and copies nothing.
These are handwritten experimental ports, not emitted compiler output or an
adopted two-entry rule.

The output adds two counters after shape/count/digest: explicit value-copy
sites executed, and the sum of expanded node counts at those sites. At each
copy request the instrumented port traverses the requested value to count its
nodes. The independent oracle sums node depth instead of traversing copies.

| Input | Mode | Copy sites | Expanded nodes at copies |
| --- | --- | ---: | ---: |
| Tree depth 16 | reference / every / two | 65536 | 65536 |
| Tree depth 16 | some / take | 131070 | 1966082 |
| Chain depth 3000 | reference / every / two | 1 | 1 |
| Chain depth 3000 | some / take | 3000 | 4501500 |

Expanded nodes are a **logical value metric**, not physical allocations or
bytes. Rust, TypeScript and Kotlin ports recursively copy the node value; Swift
copies its struct value while arrays retain their native copy-on-write behavior.
Counting the expanded value visits all its nodes even on Swift, so these
instrumented programs must never supply performance ratios. Release measurement
kernels omit this instrumentation and verify the same results.

## Reducer and state-machine modes

`src/workloads.*` / `src/Workloads.kt` accept `workload mode n`. Each repetition
constructs fresh input and folds its result into a rolling digest; `n = 0`
constructs no workload input. Modes are the same five names as E9. The retained
input cases below validate the readonly entry when the caller cannot move its
argument. All these functions are internal experiment functions.

| Workload | One repetition | Result before repetition folding |
| --- | --- | ---: |
| `reducer` | Original program-3 immutable reducer, 10000 items, all 40 actions | 696339265 |
| `reducer-history` | Same actions, retaining all old states; digest also includes versions, totals and endpoint totals | 697155448 |
| `reducer-retained` | Add 5 to item 0 while retaining the input, then independently change result tags and metadata labels | 920258869 |
| `machine` | 10000-line draft, 200 Type events, hash the complete resulting document | 114629221 |
| `machine-cases` | All 20 combinations of five document states and four events, with retained-input mutation checks | 173846303 |

VAL5 explicitly says program 3's reducer is owned under both path rules. Its
consuming `map` receives owned elements. All four candidate modes therefore use
the same owning reducer body for a movable local. The experimental readonly
entry for an already-owned reducer is an adapter that copies its argument.
It does not claim a new partial-copy optimization. The retained-input case
tests that adapter and the ordinary caller-side copies of the other modes.

The state machine uses a readonly `step` under every-path. Only some paths
return the whole document; on Type, it copies the stored draft payload. Some-path
and the take-over line make `step` owned, allowing payload moves. Two-entry
selects its owning entry for a movable local and its readonly entry for a view
of a retained input. The handwritten native machine reference also owns its
movable document. The 20-case oracle is a table of expected document values,
separate from the native branch implementations.

The two output counters are expanded record/enum value nodes and array element
values at explicit aggregate-clone helpers. They exclude string-only stores,
new literals and appends; zero does not mean zero native copies or allocations.
For one `machine` repetition, every-path requests 200 draft copies containing
2019900 line elements; the other modes move their drafts. On retained machine
inputs, every-path/two-entry request 22 value nodes and 14 elements at the
selected stores; some-path/take-over copy the arguments, requesting 32 and 16.
Every reducer snapshot requests 10002 value nodes and 30002 array elements.
Swift retains native copy-on-write arrays; expanded logical counts are not
physical allocation or ARC counts.

The TypeScript and Kotlin history references keep states directly and use
immutable `map` updates, sharing unchanged records. Rust and Swift keep their
native value snapshots. Candidate history ports preserve independent mutable
record values. This distinction is intentional: `reducer-history` is measured
without a formal budget under C-10, and its reference must keep the idiomatic
immutable style prescribed in testing §12.1.

The source constant `TRACE` is true for the counted observations. The runner
also materializes a second copy of each workload source with that single
constant set to false, retains and hashes it in the evidence folder, and builds
it under the same strict flags. Those clone helpers skip all metric updates
and expanded-value traversal, and output only the digest. Both versions must
match the independent oracle at `n = 0` and `n = 1`. These release-mode
correctness checks are not the paired benchmark harness; no elapsed time from
this profile is a performance ratio.

Three additional negative controls run on Node, Bun and Kotlin: omit a required
machine argument copy, share reducer tag arrays after an outer copy, and share
metadata label arrays after copying the items. Each must fail with its specific
retained-input assertion, independently of its checksum and counters.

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

Each profile checks 1386 executions: eight baseline cases, 30 E9 mode cases,
60 counter-disabled E9 repetition cases, 50 counted workload cases and 50
counter-disabled workload cases
on each of Node, Bun, Rust 1.98, Rust
stable, Swift default isolation, Swift MainActor default isolation and Kotlin
JVM. Both pinned TypeScript compilers check the ports under the strict flags;
Rust, Swift and Kotlin builds reject warnings. Outputs must match byte for byte.
The E9 mode cases cover all five modes at all six shape/depth combinations,
including the zero-depth move boundary. Each workload/mode runs with 0 and 1
repetitions. The runner exits 0 only when all 1386 executions and 15 negative
controls pass, with recognized outcomes for both
additional default-stack probes.

Build products go under `target/parameter-modes/`. Separate stdout, stderr,
exit status and command metadata go under `target/ci-evidence/`, along with
`l6-sem-default-report.json` or `l6-sem-node4096-jvm4096-report.json`. Each report records
the revision, source hashes, CPU model, logical CPU count, kernel, hosted image,
actual tool versions and commands/flags. The recorder's elapsed command times
are correctness-run metadata, **not benchmark measurements**. Reports explicitly
retain `taskComplete: false` and `labGate: "not-evaluated"`. A missing tool or
wrong pinned version is a failure. CI always uploads the retained evidence.

## Measurement hosts

On 2026-12-15 the owner delegated host selection. Use the existing
`ubuntu-24.04` and `xcode-27` hosted runners for the one-off L6 experiment, with
host identity and raw trials retained. This does not establish the fixed-host
regression baseline required by [testing §12.4](../../spec/toolchain/testing.md).
No dedicated benchmark runner has been provisioned or verified.

## Paired measurement collector

`measure.py` builds only the selected variant's counter-disabled sources. Rust
uses Cargo stable with opt-level 3, fat LTO and one codegen unit. Swift uses
SwiftPM release builds, including a distinct MainActor-default configuration,
and queries the actual product directory. Kotlin keeps the pinned strict JVM
compiler flags. Both TypeScript compilers check the Node/Bun inputs. Node and
the JVM use the same explicit 4096 KiB stack capacity for both roles.

```sh
python3 -B labs/parameter-modes/test_measure.py
python3 -B labs/parameter-modes/measure.py --variant swift --check-only
python3 -B labs/parameter-modes/measure.py --variant node --size 100
```

Other variants are `bun`, `rust`, `swift-mainactor` and `kotlin`; Kotlin accepts
`--kotlin-lib` as in the correctness runner. Install GNU time first if absent;
on macOS, [Homebrew's gnu-time](https://formulae.brew.sh/formula/gnu-time) supplies
`gtime`. The collector records the actual version and uses its `%M` peak RSS
field in kilobytes, with `-o` keeping the memory report separate from program
stderr. Wall time comes from the recorder's internal native-command interval,
not the surrounding Python recorder startup or Git metadata queries.

Each timed workload has the original fixed input described above, repeated
100 times. The E9 counted interface remains `shape depth mode`; its extra
repetition argument enables a one-line digest and constructs no tree at zero.
Before timing, the collector checks `size/100`, an explicit nonzero repetition
and zero against the independent oracle. Every timed stdout and exit is checked
too. It then runs eleven reference/candidate pairs at size, followed by eleven
pairs at zero, retaining but discarding the first pair of each phase from the
calculation. Net time is median size minus median zero. A nonpositive net time
or unavailable size-run memory fails collection. Peak-memory ratio uses the
size-run medians. Both ratios must be at most 1.5 for a budgeted lab row.
`reducer-history` is recorded with no budget, as prescribed by C-10.

The four source programs map to these comparisons:

| Source | Timed comparisons | Correctness controls |
| --- | --- | --- |
| Program 3 | Immutable reducer and retained history | Full original program, retained tags/metadata; its apply/recount/log blocks use fixed `&` modes |
| Program 7 | The large-payload `step` loop from the ownership research | Full original program and all 20 state/event combinations with retained inputs |
| E9 tree | Depth-16 walk | Depths 0/4/16 and value/child-array independence |
| E9 chain | Depth-3000 walk | Depths 0/10/3000 and default-stack observations |

This isolates the parameter-sensitive work rather than diluting it with the
programs' unchanged parsing, printing or fixed `&` operations. The full legacy
programs remain byte-exact semantic oracles. References retain their native
idioms; a history reference never adds an unnecessary deep clone merely to
match a candidate's cost.

Some selectors share exactly one kernel: reducer candidates all own their
movable local; machine some/two/take own the document; E9 some/take own `walk`.
Each alias group has one measured row, with its aliases explicit in the report.
Every-path and the reference share the E9 readonly kernel but still receive
separate paired executions.

Reports and all command streams go under `target/ci-evidence/l6-bench-<variant>-*`.
They retain trial order, discarded samples, exits, time, RSS, source hashes,
build-input snapshots, compiled Rust/Swift binary fingerprints and deduplicated raw stdout/stderr
bytes. `--check-only` records successful preflight checks with no timing ratios
and `collectionComplete: false`. A complete measurement collection still leaves
`taskComplete: false` and `labGate: "not-evaluated"`: candidate failures are data,
and the cross-target threshold/fallback assessment is a separate review.

The existing L6 workflow runs correctness on pushes/PRs and the twelve hosted
measurement jobs only on manual dispatch. Run the reviewed branch before merge,
or rerun the integrated version with:

```sh
gh workflow run l6.yml --repo canoalang/canoa --ref main
```

After all twelve jobs complete, download the artifacts into one directory and
run `analyze.py --input <directory>`. Keep their workflow artifact directory
names. The auditor requires every host/variant, checks source hashes and the
one-constant source transformation, verifies each native argv/exit/output/time
and RSS against the retained files, and independently recomputes both ratios.
It rejects incomplete collections before writing results. Its compact JSON
retains every sample (including discarded first pairs), raw stream bytes,
generated inputs, tool/build commands and context; `ratios.md` presents all
candidate groups, and `assessment.json` evaluates uniform rules and the existing
every-path/machine-take-over fallback. The [written conclusion](CONCLUSION.md)
records the cross-target review. Six audit controls include incomplete-evidence
rejection and
a single failed variant invalidating the fallback.

Bootstrap-only recovery commits or workflow runs may differ between reports;
each report retains its own provenance, and every measured source and collector
input must still match the audited checkout byte for byte. This permits recovery
from a failed tool download without repeating valid measurements. The pinned
coroutines download now has Google's [documented Maven Central mirror](https://docs.cloud.google.com/docs/buildpacks/java#google_cloud_hosted_maven_central_mirror)
as a fallback after repeated primary HTTP 429 responses; every source must match
the same existing SHA-256. No tool version changes.

The committed results retain all 5280 timed executions and 480 preflight
checks. The conclusion records the unchanged 1.5 calculation and required
take-over line. The current rule stays; any later proposed rule change requires
a written ruling before the compiler depends on it.
