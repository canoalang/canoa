# L8: integer interval proofs

Status: analysis foundation in progress for M2-03. This is not a completed lab,
a production compiler feature, or evidence that a performance gate passed.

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
limit; it does not replace native TypeScript/Node/Bun tests.

## Work remaining before the L8 conclusion

- Produce and run native checked/proved/reference ports for all four targets,
  with Node and Bun separate and both Swift isolation profiles.
- Compare values, trap lines, stdout/stderr and effect traces, including the
  counterexamples and side-effectful index evaluation.
- Retain pinned tool/profile evidence and paired time/peak-RSS measurements
  for each kernel and the 160 × 160 matrix product on both supported hosts.
- Publish proof classes, missed optimizations, budget comparisons and a written
  conclusion. No numeric-loop start value or rule has been changed here.

The existing numeric-loop-int starts remain 2.0 on TypeScript/Rust/Swift and
2.2 on Kotlin; matrix starts remain 2.0 and 4.0 respectively. TEST4 permits a
lab to change a start once in writing, but no such change is proposed yet.
The historical survey recommendation R5-130 describes an aggregate over L2
kernels; the adopted TEST4 text does not define that aggregate. Report individual
measurements and preserve this unresolved scoring decision until it is settled.
The legacy byte kernel belongs to M3 and the format byte-length digest needs a
current 0.1 form before these can become M2 conformance benchmarks.

Hosted Linux/macOS runs may supply experiment evidence. The formal fixed-machine
regression baseline of testing §12.4 remains unverified, as recorded for L6/L7.
