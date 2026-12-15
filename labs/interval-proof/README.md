# L8: integer interval proofs

Status: interval/native evidence and all eight hosted measurements are recorded.
See [CONCLUSION.md](CONCLUSION.md) for the 13 native-view time misses and the
unresolved numeric scoring decision. No formal fixed-host gate is established.

The executable computes marks from typed integer/control-flow projections of
the eight kernels in `../number-tower/kernels.cn`. The projections preserve
integer evaluation order, branches, loop bounds, reads and stores. They do not
read the legacy `P`/`PA` comments. They reuse the production `OpMark`, `Proof`
and `CounterMark` types; production lowering still emits its plain checks.

## Reproduce

From the repository root:

```sh
cargo +1.98 test --locked --manifest-path labs/interval-proof/Cargo.toml
cargo +stable fmt --manifest-path labs/interval-proof/Cargo.toml --check
cargo +stable clippy --locked --manifest-path labs/interval-proof/Cargo.toml --all-targets -- -D warnings
cargo +1.98 run --locked --manifest-path labs/interval-proof/Cargo.toml
```

`marks.txt` is the deterministic last command's stdout. A test reproduces it.
The nested Cargo workspace keeps this experiment outside production builds.

## Analysis implemented

The domain uses saturating `i128` arithmetic and clamps bounds to ±2^100.
`LEN` and `IDX` retain their different upper bounds. The flow solver refines
comparisons in both directions, follows short-circuit conditions and early
exits, joins branches, and refines a tracked index after a successful access.
Range bounds are captured before the loop. Nonempty-range facts apply inside
the body; the zero-iteration path keeps the original facts on exit.

Loops compute bounded accumulator steps, use at most two accumulator expansions
before widening, widen other growing bounds, and join break/continue edges.
Nested loops reach their own fixpoints before their enclosing loop proceeds.
Only the final pass publishes operation marks. Ineligible binding names are
supplied as binding/ownership metadata; this experiment does not implement the
compiler's ownership or lambda-capture passes.

Index promotion checks nonnegative operands, every monotonic ancestor, and the
closed list of evaluation steps between the operation and the bounds check.
It distinguishes an access checked before its RHS from a store/borrow checked
after remaining expressions. Every access keeps its bounds check. Calls and
the other forbidden effects are represented by a barrier returning `FULL`.
Floating matrix arithmetic creates no integer operation mark.

The projections cover the control-flow forms used by these eight kernels.
They are not a general parser or a complete implementation of every typed IR
node: match/coalesce, lambda bodies, stepped/reversed ranges, conversion
`fitTest` emission and full compiler integration remain outside this foundation.
Sources such as byte-to-int and collection length supply their specified type
interval, rather than a measured input's smaller range.

## Current findings

Across the 27 range/division/remainder operations (including the separately
analysed `bsearchAll` driver), the solver produces nine `Checked`, four `In32`,
seven `In53`, six `Index`, and one `NoCheck` marks.
The matrix's six index arithmetic operations receive `Index`; all three
syntactic accesses retain bounds checks. General integer sums, dot products,
the recursive result sum and potentially overflowing sieve/format expressions
keep their checks. Byte accumulation receives `In53` from the maximum collection
length and byte range. These are computed facts, not timing results.

The tests include exhaustive small interval arithmetic, flow/loop regressions,
and a separate concrete execution oracle. The latter compares the plain and
proved forms on 5,324 boundary input combinations for sum/scaled/put/matrix
indices, including 64-bit machine overflow and effect traces. Two deliberately
incorrect proof mutations must fail: allowing `(MAX + 1) * 0`, and moving the
`put` trap past `f()` for `2^30 * 2^30`. A stale saved length never removes a
current bounds check. This oracle uses exact arithmetic with a separate 64-bit
limit; the native probes below additionally exercise the target arithmetic.

## Native counterexamples

`src/bin/edge-marks.rs` independently analyses seven guarded function bodies
for the native probes. `generate.py` consumes those computed marks and emits
standalone Rust, Swift, Kotlin and TypeScript lab programs from `native/`.
No proof class is supplied by a template. Each program contains separate
checked/proved functions and three deliberately incorrect emission controls.

Eight scenarios cover sum, scaled, put, compound store, borrowed element,
matrix offset, a side-effecting index and a stale saved length. The last one
has no arithmetic mark. The 21 input triples include valid accesses, negative
guards, both collection maxima, `MAX + 1`, `2^30 * 2^30`, a product wrapping to
zero at 64 bits, and a subsequent addition crossing the 64-bit limit.
Each native profile executes 336 checked/proved probes. A separate Python
exact-integer oracle compares the complete stdout, stderr and exit status.
The three incorrect controls must expose the intended changed result or trace.
The word-product control deliberately wraps on the compiled targets and uses
`Math.imul` on JavaScript. The correct JavaScript index form uses plain Number
arithmetic, whose large result still fails the bounds check.

`run_native.py` builds Rust with the release profile (`opt-level=3`, fat LTO,
one codegen unit), Swift 6.4.2 with SwiftPM release/warnings as errors in both
default isolation settings, Kotlin 2.4.10 on Java 25 with language/API 2.2,
JVM target 21 and `-Werror`, and TypeScript with the full strict profile under
both pinned compilers. Node 26.14.0 and Bun 1.4 execute separately. Every command
retains its argv, revision, exits and separate streams through `ci/record.py`;
generated inputs, configurations and source/binary hashes are retained too.

The `native` job of `.github/workflows/l8.yml` runs all six profiles on each
supported host. `audit_native.py` checks the complete case matrix, expected
streams, control failures, source snapshots, tool versions and compiler profiles
independently. Its eight mutation tests reject incomplete or altered evidence.
The collector has five failure/cleanup regressions; the generator/oracle have
five tests. The Rust analysis suite has 33 tests.

With the pinned tools, TypeScript dependencies and Kotlin jars installed:

```sh
python3 -B labs/interval-proof/test_generate.py
python3 -B labs/interval-proof/test_native.py
for variant in rust swift swift-mainactor node bun kotlin; do
  python3 -B labs/interval-proof/run_native.py --variant "$variant" || exit
done
python3 -B labs/interval-proof/audit_native.py --evidence target/ci-evidence --sha "$(git rev-parse HEAD)"
python3 -B labs/interval-proof/test_audit_native.py --evidence target/ci-evidence --sha "$(git rev-parse HEAD)"
```

The audit rejects modified tracked sources by default. Its `--allow-dirty`
option is for local development only. Native probe success is correctness
evidence; the eight L2 benchmark ports and their timings are described below.

## Eight-kernel benchmark prototype

`kernels.cn` normalizes the eight L2 programs to current 0.1 syntax. The native
ports in `kernels/` contain operation identities, not manually chosen proofs.
`generate_kernels.py` consumes the solver's 27 operation and six counter marks
and emits checked/proved functions alongside native and historical wrapping32
reference functions. Kotlin's proved dot loop uses its computed Counter32 mark.
All bounds checks remain, including the captured left slot of compound stores.
The production arithmetic runtimes are reused; Kotlin selects core/int regions
as production project generation does. This is a standalone lab generator;
the current production frontend cannot yet compile these collection programs.

The drivers construct only the active form's input representation and keep its
construction observable even at zero repetitions. Integer datasets use the
same seeded 32-bit LCG on every target. The 160 × 160 matrix uses exact
integer-valued doubles and a position-weighted checksum, avoiding cross-target
rounding ambiguity and exposing transposed output. Repeated kernel calls and
inputs pass through opaque boundaries on compiled targets. The oracle uses
independent algorithms for prime counting, Fibonacci, search membership and
matrix checksums. Each profile checks 320 small/full outcomes across four forms
and ten candidate overflow/wide-byte probes, including a byte sum above int32.

The format candidate returns scalar count, as current Canoa requires. Its
reference knows the formatted text is ASCII and uses native byte/code-unit or
writer length. This retains the faster native baseline and exposes the extra
scalar-count cost. Rust writes directly to a String; Swift uses the production
CnWriter. No legacy proof-based unchecked array access is carried over.

`run_kernels.py --variant PROFILE` collects correctness evidence. Add `--measure`
for all eight kernels, or `--calibrate` for a development sizing run. Calibration
never marks a published collection complete. Fixed repetitions are sum 500,
bytes 1000, dot 100, fib 2, sieve 2, format 5, search 5 and matrix 40; dataset
sizes remain the L2 sizes. Three independent comparisons per kernel measure
proved/native, checked/native and proved/wrapping32. Each comparison records
11 ordered reference-then-candidate pairs at the fixed repetition count,
then 11 at zero, excluding the first pair of each phase. Net time subtracts
the two ten-trial medians; memory uses the ten retained full-size RSS peaks.
A nonpositive net time fails with “the size is too small”. Every trial must
match the oracle. Measurements include CPU models, logical core count, kernel,
image, pinned tools, source snapshots, release profiles and raw GNU time RSS.

`audit_kernels.py` independently checks the packed commands, streams, hashes,
case inventory, strict profiles and ordered trials, then recomputes all medians
and budget comparisons. It rejects calibration/incomplete evidence. Its mutation
controls alter cases, outputs, exits, sources, compiler settings, trials, RSS
and summaries. Commands must share the recorded host/workflow and built executable.
Packed JSON retains raw metadata, deduplicated streams and input
snapshots after temporary workflow artifacts expire. For example:

```sh
python3 -B labs/interval-proof/test_kernel_tools.py
python3 -B labs/interval-proof/run_kernels.py --variant rust --measure
python3 -B labs/interval-proof/audit_kernels.py --report target/ci-evidence/l8-rust-kernels-report.json --sha "$(git rev-parse HEAD)" --measurements
python3 -B labs/interval-proof/test_audit_kernels.py --report target/ci-evidence/l8-rust-kernels-report.json --sha "$(git rev-parse HEAD)" --measurements
```

Push/PR correctness runs all six native and benchmark profiles on both hosts.
Manual workflow dispatch measures all six profiles on Linux and both Swift
profiles on macOS, matching testing §12.4's target/host split. The completed
collection and its unchanged-start comparisons are in [results/](results/).

## Reproduce the published results

The producer is revision `3132e8ec4546a63bd2641226f1d5a5f23f741dcd`.
Use this results revision, whose producer files remain byte-identical, or supply
those exact producer sources when auditing a later checkout. The compact archive
retains raw command metadata, streams, generated inputs, RSS and all trials:

```sh
python3 -B labs/interval-proof/analyze_kernels.py --verify labs/interval-proof/results --sha 3132e8ec4546a63bd2641226f1d5a5f23f741dcd
```

To verify the original sidecars too, download the artifacts while they remain
available. The exporter refuses a missing, repeated or mixed-run dataset before
writing output. Its five publication controls use copies of the actual data:

```sh
gh run download 49546589712 --pattern 'l8-measurements-*' --dir target/l8-measurements
python3 -B labs/interval-proof/analyze_kernels.py --input target/l8-measurements --sha 3132e8ec4546a63bd2641226f1d5a5f23f741dcd --output target/l8-reproduced-results
python3 -B labs/interval-proof/test_analyze_kernels.py --input target/l8-measurements --sha 3132e8ec4546a63bd2641226f1d5a5f23f741dcd
```

The existing numeric-loop-int starts remain 2.0 on TypeScript/Rust/Swift and
2.2 on Kotlin; matrix starts remain 2.0 and 4.0 respectively. TEST4 permits a
lab to change a start once in writing; this lab adopts no start-value change.
The historical survey recommendation R5-130 describes an aggregate over L2
kernels; the adopted TEST4 text does not define that aggregate. Report individual
measurements and preserve this unresolved scoring decision until it is settled.
The byte kernel belongs to M3; the current format digest uses scalar count.
These standalone lab ports do not establish production M2 conformance.

Hosted Linux/macOS runs may supply experiment evidence. The formal fixed-machine
regression baseline of testing §12.4 remains unverified, as recorded for L6/L7.
