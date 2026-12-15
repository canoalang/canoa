# L6 conclusion

Keep VAL5's current every-path rule, using ROAD L6's permitted take-over-line
fallback for program 7. No language rule changes. Two-entry remains experimental.

## Threshold result

All four parameter-sensitive programs pass both unchanged 1.5 limits under
this selection on all twelve host/variant combinations. Variants are Node, Bun,
Rust stable, Swift release, Swift MainActor-default release and Kotlin JVM,
on `ubuntu-24.04` and `xcode-27`. The table shows separate maxima across those
combinations; the time and memory maxima need not come from the same host.

| Program | Selected mode | Worst net-time ratio | Worst peak-RSS ratio |
| --- | --- | ---: | ---: |
| 3: immutable reducer | every | 1.085941 | 1.007442 |
| 7: machine | take | 1.097334 | 1.006407 |
| E9 tree | every | 1.050483 | 1.114752 |
| E9 chain | every | 1.200915 | 1.025434 |

No uniform rule passes all rows without a developer line. For example, on
Linux Node every-path machine time is 1.848571; some-path E9 tree time is
9.351718 and chain time is 352.986394. Two-entry tree time on Linux Rust is
1.610261, despite its comparable logical-copy count. That observed failure is
retained, with no rerun selected to replace it. These measurements establish
this experiment's result, not an explanation for every timing difference.

All 120 comparison groups, including failures, appear in
[ratios.md](results/ratios.md). Reducer history is also measured against its
idiomatic immutable reference and can exceed 1.5. C-10 assigns it no budget;
its results are retained rather than folded into the four budgeted rows.

## Required take-over line

Apply this patch to the original program-7 `step`; its remaining body stays
identical:

```diff
-fn step(doc: Doc, event: Event): Doc {
+fn step(input: Doc, event: Event): Doc {
+  const doc = input
   match (doc) {
```

The unconditional whole-value store makes `input` owned under every-path.
The local `doc` can then supply movable payloads at last use. This is the
`take` selector in the handwritten native machine ports. The caller in the
original loop passes `doc` at its last use before replacing it; callers retaining
an input still need the normal caller-side copy. The 20 state/event cases and
retained-input mutation controls check that distinction. E9 stays readonly;
adding an ownership line there amplifies subtree copies and is not the fallback.

## Evidence and reproduction

The twelve adjacent JSON files preserve every trial, including the first pairs
excluded from calculations, raw stdout/stderr bytes, exit statuses, source and
build-input hashes, generated release inputs, build/tool commands, host context
and binary fingerprints where applicable. There are 5280 timed executions and
480 preflight checks. Every result matches the independent oracle. The audit
recomputes time as median(size) minus median(zero), after discarding the first
of eleven pairs in each phase. It divides candidate net time by reference net
time and candidate median size-run RSS by reference median size-run RSS.
Both must be at most 1.5; nonpositive net times fail collection.

Sources and exact run commands are described in [README.md](README.md).
The source-to-workload mapping there identifies the original programs and the
isolated parameter-sensitive loops; full legacy programs remain correctness
oracles. The correctness profile checks 1386 cases plus 15 alias controls on
each host, including Rust minimum/stable and both Swift configurations.
The seven collector tests and six audit controls check failure rejection and
threshold handling independently of benchmark outcomes.

Eleven datasets come from [run 49488652380](https://github.com/canoalang/canoa/actions/runs/49488652380)
at revision `3a6d8a5afa8a0742df4eedd2ef81853ebbb93322`.
Linux Node failed during tool bootstrap on both attempts, before producing
measurements, because Maven Central returned HTTP 429. Its completed dataset
comes from [run 49495172431](https://github.com/canoalang/canoa/actions/runs/49495172431)
at revision `fc32d8efd5c984bf6f8b8051a4dc79a66641a62a`. The recovery adds a
verified mirror for the same pinned dependency and selects only the missing
job. Every measured kernel, collector, oracle and recorder input is byte-identical
across these revisions; the auditor checks each against this checkout. The
recovery's temporary single-job workflow is not part of the merged change.

To reproduce the audit, download the eleven successful first-run artifacts and
the recovery artifact, retaining their workflow artifact directory names, then:

```sh
python3 -B labs/parameter-modes/analyze.py --input /path/to/downloaded-artifacts
python3 -B labs/parameter-modes/test_measure.py
python3 -B labs/parameter-modes/test_analyze.py
```

The owner delegated host selection on 2026-12-15. These hosted measurements
complete the one-off M2-01 experiment. Testing §12.4's fixed `canoa-bench` and
`canoa-bench-mac` regression baseline remains unverified. No fixed-host gate,
compiler implementation, milestone, or `met.txt` status is inferred from this
result. The collectors' `taskComplete: false` fields describe their collection-only
scope; this written cross-target assessment supplies the separate lab review.
