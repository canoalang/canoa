# L8 conclusion

Record the interval prototype and its native correctness evidence; leave the
numeric-loop gate unresolved. The eight hosted datasets contain 192 independent
comparisons, 8,448 timed executions and 3,504 oracle checks. Every checked output,
trace and expected trap agrees with its oracle. Thirteen of the 64 proved/native
per-kernel rows exceed their displayed time start. Every RSS row fits its start,
and all eight proved/native matrix rows fit both matrix starts. No NUM1 rule or
start value changes in this result.

## Measured results

Each ratio divides the candidate by its paired reference on the same job.
Numeric starts are 2.0 on TypeScript, Rust and Swift and 2.2 on Kotlin. Matrix
starts are 2.0 except Kotlin's 4.0. The count below is per-kernel diagnostics,
including the byte experiment; it is not an aggregate numeric-loop score.

| Host / profile | Largest proved/native time (kernel) | Largest proved/native RSS | Matrix time / RSS | Native-view time misses out of eight |
| --- | ---: | ---: | ---: | ---: |
| ubuntu-24.04-bun | 2.502800 (dot) | 1.280011 | 1.002839 / 1.051319 | 1 |
| ubuntu-24.04-kotlin | 3.194406 (matmul) | 1.172167 | 3.194406 / 1.034003 | 1 |
| ubuntu-24.04-node | 2.923879 (dot) | 1.248963 | 0.969661 / 1.012362 | 2 |
| ubuntu-24.04-rust | 2.810561 (sum) | 1.805423 | 1.146811 / 1.024808 | 2 |
| ubuntu-24.04-swift-mainactor | 2.011211 (dot) | 1.078707 | 1.259400 / 0.997819 | 1 |
| ubuntu-24.04-swift | 1.755496 (sum) | 1.078869 | 1.331624 / 0.997983 | 0 |
| xcode-27-swift-mainactor | 4.909059 (sum) | 1.140635 | 1.211200 / 1.022002 | 3 |
| xcode-27-swift | 3.782661 (sum) | 1.218999 | 1.266371 / 1.017758 | 3 |

The largest native-view time ratio is 4.909059 for macOS MainActor-default `sum`.
The largest native-view RSS ratio is 1.805423 for Rust `dot`, below 2.0. The
near-boundary Linux MainActor-default `dot` ratio, 2.011211, remains a miss.
The Rust matrix's checked/native control is 3.836235 against 2.0; its
proved/native row is 1.146811. Those ratios have independent paired reference
collections. The checked control is retained alongside the proved result.

[ratios.md](results/ratios.md) gives all 64 per-kernel rows with native and
wrapping32 reference views. [ratios.csv](results/ratios.csv) contains all 192
comparisons, including the checked/native controls and absolute net times and
RSS medians. The adjacent eight packed JSON files preserve every trial,
including the first pairs excluded from calculations. No adverse row was rerolled.

## The scoring decision

On 2026-12-22 the owner answered [O21](../../spec/decisions/O-open-questions.md): the workload `numeric-loop-int`,
against plain 64-bit code, judges the gate. The text below is the state before that answer.

[TEST4](../../spec/decisions/TEST-tests.md) requires idiomatic handwritten
references and cites numeric start values measured against wrapping 32-bit
code. Its matrix reference explicitly uses the target's native index type.
[Testing section 12](../../spec/toolchain/testing.md) lists `numeric-loop-int`
but does not define its kernel set or aggregation. The historical R5-130 review
recommends a geometric mean over the L2 kernels, excluding `sumBytes` at M2 and
updating the format digest. That recommendation is not a benchmark definition
adopted by the current chapter.

This result therefore keeps each measurement and both reference views explicit.
It does not choose an aggregate or switch references to obtain a passing score.
A written definition of the numeric workload, its M2 kernel set and its reference
representation is required before judging that gate. The existing 2.0/2.2
numeric and 2.0/4.0 matrix starts remain in force. The eight-kernel experiment
includes `sumBytes`; its `u8` element type belongs to M3. The current format
program returns scalar count, rather than the legacy byte-length digest.

This is the unresolved decision permitted by task M2-03. It does not establish
the ROAD L8 numeric gate or a milestone gate.

## Proof classes and retained checks

The solver uses the specified length interval 0 through 2^31 - 1 and successful
index interval 0 through 2^31 - 2. Its saturating interval domain, guarded flow,
loop widening and evaluation-step checks compute the following 27 operation
marks; `bsearchAll` is the separate driver of the search kernel.

| Body | Checked | In32 | In53 | Index | NoCheck |
| --- | ---: | ---: | ---: | ---: | ---: |
| sum | 1 | 0 | 0 | 0 | 0 |
| sumBytes | 0 | 0 | 1 | 0 | 0 |
| dot | 2 | 0 | 0 | 0 | 0 |
| fib | 1 | 0 | 2 | 0 | 0 |
| sieve | 3 | 1 | 2 | 0 | 0 |
| format | 2 | 0 | 0 | 0 | 1 |
| bsearch | 0 | 3 | 1 | 0 | 0 |
| matmul | 0 | 0 | 0 | 6 | 0 |
| bsearchAll | 0 | 0 | 1 | 0 | 0 |
| Total | 9 | 4 | 7 | 6 | 1 |

Only the proved Kotlin dot range receives Counter32. The other five tracked
ranges remain Counter64. The matrix's six integer index operations receive
Index, including the hoisted destination index; floating arithmetic receives
no integer proof mark. Every element access retains its bounds check.

The correctness suite preserves the original evaluation points. The separate
guarded `sum` index example may defer its 53-bit test until the bounds check.
The inner addition of `scaled` stays checked when a zero multiplier could bring an overflowing
value back into range. The multiplication in `put` stays checked before the
RHS call. Compound stores capture and check their left slot before the RHS;
bounds checks for borrowed elements run after the remaining arguments.
Side-effecting index expressions and stale saved lengths retain the required checks.

Compiled Index helpers retain the 64-bit word-overflow test and canonical index
trap; wrapping an overflowing offset to a valid element is forbidden.
TypeScript Index arithmetic uses Number addition/multiplication and retains the
bounds check. Three deliberately incorrect native emissions expose illegal
scaled promotion, delayed put trapping and omitted word-overflow checks.

The reviewed foundation's two-host suite verified 4,032 native cases and 36
incorrect-emission controls across 12 profiles, plus 3,960 real-kernel checks.
The Rust analysis suite has 33 tests, including 5,324 concrete boundary
combinations and exhaustive small interval arithmetic. Its proof snapshot is
reproduced on both hosts. The actual measurement run adds 2,640 kernel/stress
checks and 864 preflight checks before its timed comparisons.

## Missed optimizations and costs

- General integer sums and dot products retain their overflow checks because
  the elements have the full integer interval. The fixture's small values are
  not interprocedural facts. Dot retains both multiplication and accumulation
  checks; Counter32 does not prove either arithmetic operation safe.
- Recursive result values remain FULL, so Fibonacci keeps its result addition
  check even though both recursive decrements are proved. The analysis does
  not import facts from a callee.
- Sieve widening leaves the condition multiplication and initial square
  checked. Format retains its multiplication and base addition checks; only
  its literal-divisor remainder gets NoCheck. Relational correlations beyond
  the specified interval domain are not invented from the timed datasets.
- The candidate format digest counts scalars. Native references know their
  integer/comma output is ASCII and use native byte/code-unit or writer length.
  The scalar-count cost remains in the result. No implicit ASCII fact or cache
  is added to Canoa to remove it.

These retained checks explain which transformations were unavailable; the
measurements do not isolate the cost of one check from representation,
allocation, host-compiler optimization or process noise.

## Provenance, protocol and limits

All eight datasets succeeded on their original attempt in
[run 49546589712](https://github.com/canoalang/canoa/actions/runs/49546589712),
using integrated revision `3132e8ec4546a63bd2641226f1d5a5f23f741dcd`.
The source tree is identical to reviewed head
`c7fa72a9769d46b63060522baac0dee87be5101f` from
[PR #26](https://github.com/canoalang/canoa/pull/26). Its 16 CI checks passed,
and both downloaded push-host artifacts from
[run 49542706394](https://github.com/canoalang/canoa/actions/runs/49542706394)
were independently audited. Post-merge analysis tests and the exact proof
snapshot also passed on the integrated revision.

Each comparison has eleven ordered reference-then-candidate pairs at the fixed
work size, followed by eleven at zero; the first pair of each phase is excluded.
Net time subtracts the two ten-trial medians. Peak RSS uses the ten retained
size-run peaks. Every net time is positive. Each timed output matches the
independent oracle. The eight datasets cover six Linux profiles and the two
macOS Swift profiles; all tool pins and strict release profiles are audited.

The full-set exporter checks every raw metadata/stream/source/RSS file against
its packed copy before writing results. All eight CI audit-control records
verify 15 passing mutation controls each. Five publication controls pass,
including an actual seven-dataset refusal and altered raw metadata, stdout,
RSS and source snapshots. The packed archive can be audited and its three
summary files reproduced without the expiring workflow artifacts.

Linux jobs report four logical cores and several AMD/Intel CPU models; macOS
reports three logical cores on Apple M1 virtual machines. The raw reports keep
those exact models, kernel/image context, tools and flags. References and
candidates are paired within one job; absolute measurements are not pooled
across CPU models. These hosted runs supply one-off lab evidence. Testing
section 12.4's fixed self-hosted, eight-core, exclusive-machine baseline and
10% regression comparison remain unestablished.

The ports consume real computed marks and production arithmetic runtimes.
They are a standalone interval experiment over typed projections, not the
production frontend's collection implementation. Production lowering still
uses its plain checks. General IR/ownership integration and the formal numeric
gate remain subsequent implementation work. No `met.txt` claim changes here.
