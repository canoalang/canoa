# L7: Swift scalar text and foreign boundaries

Status: **M2-02 experiment complete**. All ten hosted collections pass the
independent audit; the eight budgeted Swift rows meet both 1.5 limits. Keep
native `String` storage with STR5's scalar helpers and key adapter. See the
[written conclusion](CONCLUSION.md), [all ratios](results/ratios.md) and
[assessment](results/assessment.json). The fixed-host regression baseline remains
unverified; these handwritten experiments do not implement the compiler feature.

Authority: [ROAD L7](../../spec/decisions/ROAD-scope-and-order.md),
[STR1, STR2 and STR5](../../spec/decisions/STR-text.md), and the
[measurement method](../../spec/toolchain/testing.md#122-the-harness).

## Swift semantics

`src/Text.swift` keeps native `String` storage. `scalarEqual` first tests native
equality, then compares the exact UTF-8 bytes. Contiguous storage uses `memcmp`;
the fallback compares the UTF-8 view. Pointer use stays inside the storage
closures. `ScalarKey` adapts map keys with this equality and hashes raw UTF-8
bytes through `Hasher`; it does not hash a native `String`. `Record` handles
both string fields explicitly in equality and hashing. Its fields remain plain
strings, rather than a replacement string representation.

The facts check composed U+00E9 against U+0065 U+0301 as distinct string and
record keys. Equal strings reconstructed from UTF-8 have equal hashes within
the same process; raw hash values are never golden outputs because the native
hasher is seeded. Empty strings, embedded NUL, BMP text, supplementary scalars,
skin-tone modifiers and a joined family exercise scalar counts. Map lookup,
record-field changes and revision changes are observed in the result. A native
`Dictionary<String, Int>` deliberately collapses the canonical pair; the
negative control must report that failure and exit 7. Candidate facts must
match the independent Python scalar oracle byte for byte.

`scalarCount` tests `utf8.count == utf16.count` for the ASCII fast path; other
text uses `unicodeScalars.count`. Every Canoa-produced string is valid scalar
text, so equality of these encoding lengths identifies ASCII. The facts also
verify non-ASCII results. This does not give a string a constant-time general
scalar index or change STR2's complexity rule.

## Workloads and references

| Workload | Fixed work per repetition | Reference | Budget |
| --- | --- | --- | --- |
| `map-cache` | 65536 word-count updates and 1024 weighted lookups on 1024 keys, plus map size | Native `[String: Int]`, default-subscript update | Both time and RSS at most 1.5 |
| `text-scan` | About 50000 UTF-8 bytes, cut into lines and comma-separated fields, retaining empty fields and counting scalars | Native `String.split`, materialized field strings and `unicodeScalars.count` | Both time and RSS at most 1.5 |
| `ascii-count` | Count a 65536–65545-byte ASCII string 1000 times | Native `unicodeScalars.count` | Measured, no separate ROAD L7 threshold |

Map words include ASCII, Latin, CJK, emoji and strings longer than Swift's small
string storage. These timed keys have no distinct canonically equivalent pair,
so the native reference has the same answer. The separate semantic facts above
require the candidate to preserve such pairs; a native reference with collapsed
keys would be an invalid performance comparison for that fixture.

The text scan uses ASCII separators, at valid scalar boundaries; its byte-based
split materializes actual strings rather than merely counting separators. It
contains Latin, CJK, emoji and empty fields. This is a lab kernel for these
delimiters, not a full implementation of STR3's general text operations.
Every repetition folds its result into a digest. Zero repetitions construct no
workload input. `oracle.py` computes all digests independently.

These handwritten runtime and lowering experiments do not implement printers.
If native storage is retained after the lab, Swift printers still need explicit
equality/hash code for every string-bearing record or enum and the key adapter
for maps/sets; synthesized string equality is insufficient. String patterns and
search operations still require STR5's separate rewrites. If measurements require
a full string wrapper instead, that representation change needs a written ruling
before dependent compiler work.

## Foreign surrogate cost

`src/boundary.ts` uses native `isWellFormed()` on Node and Bun.
`src/Boundary.kt` walks UTF-16 units and validates high/low pairing. Thirteen
facts include empty input, valid supplementary pairs, lone high/low units,
reversed pairs, repeated high units and NUL. The independent oracle uses Python's
strict UTF-16 decoder. It never silently repairs invalid input.

Cost workloads use ASCII, BMP-only text, valid supplementary pairs and an invalid
unit at the end. A pool of 32 strings varies suffix length; each repetition
performs 128 boundary checks and consumes their verdict, length and first UTF-16
unit. The baseline
consumes the fixture's already-known verdict, doing no validation. Inputs are
built afresh for each repetition, equally for both roles; both roles read a unit
so native string materialization is consumed in the baseline too. The reported
time difference includes validation above that baseline; the ratio is not a
language performance gate and can be noisy when baseline work is small.
All raw times, absolute net times and check counts remain available.

An initial local Node calibration built the pool only once and consumed only
lengths. Its unchecked baseline was smaller than process-startup variation:
median size 0.0480215 seconds minus median zero 0.049334 seconds. Collection
correctly failed with `the size is too small`. The revised workload above adds
fresh foreign-input batches and an actual unit read to both roles. It does not
relax the positive-time requirement or the measurement calculation.

This experiment does **not** alter C-16: foreign TypeScript/Kotlin strings remain
unchecked in 0.1. The cost result and any future boundary policy are separate.

## Run and evidence

Install the repository's pinned tools with `ci/install.sh`, as in
`.github/workflows/l7.yml`. The runner rejects missing/wrong pinned tools.
Swift uses SwiftPM release in ordinary and MainActor-default configurations,
checks the Apple SDK on macOS, and rejects warnings. Both pinned TypeScript
compilers run strict checks; Kotlin uses the same strict pinned JVM setup as L6.

```sh
python3 -B labs/swift-text/test_run.py
python3 -B labs/parameter-modes/test_measure.py
python3 -B labs/swift-text/run.py --variant swift
python3 -B labs/swift-text/run.py --variant swift-mainactor
python3 -B labs/swift-text/run.py --variant node
python3 -B labs/swift-text/run.py --variant bun
python3 -B labs/swift-text/run.py --variant kotlin --kotlin-lib target/ci/kotlin/kotlinc/lib
python3 -B labs/swift-text/run.py --variant swift --measure --size 100
```

Correctness checks all workload/role combinations at one and zero repetitions,
plus facts and Swift's native negative control: 79 command checks across five
variants per host, of which two are expected failures. Builds and tool-version
checks are additional. The four failure-control tests also reject wrong output,
nonzero exits with correct output, and a negative control that fails to fail.

`--measure` adds eleven reference/candidate pairs at size, then eleven at zero.
It retains and discards the first pair in each phase. The shared, tested L6
arithmetic computes median(size) minus median(zero) and size-run median peak RSS.
Nonpositive net times or unavailable RSS fail collection; candidate threshold
failures are retained data for the final review. GNU time supplies RSS through
`-f %M -o`, separate from program stderr. Every timed output and exit is checked.

Builds go under `target/swift-text/`; metadata, separate streams, source hashes,
generated build-input snapshots, binary fingerprints, trial order and host/tool
context go under `target/ci-evidence/l7-<variant>-*`. Reports retain
`taskComplete: false` and `labGate: not-evaluated` until a cross-host review is
written. Collection success alone never changes the language rule or lab gate.

The CI correctness matrix covers Linux and macOS. Manual dispatch runs ten
measurement jobs: five variants on both hosts. Hosted results are one-off lab
evidence; the fixed `canoa-bench`/`canoa-bench-mac` regression baseline from testing
§12.4 remains unverified. The committed raw results, independent threshold
assessment and written representation conclusion supply the M2-02 experiment's
review evidence.

## Independent audit

Keep each downloaded artifact's directory name, then run:

```sh
python3 -B labs/swift-text/test_analyze.py
python3 -B labs/swift-text/analyze.py --input /path/to/downloaded-artifacts
```

The auditor requires all ten host/variant collections at one size. It verifies
every measured repository input against this checkout, every compiled source
snapshot, the complete strict TypeScript configuration, tool/version records,
workflow identities, clean tracked state, native argv, exits, stdout/stderr bytes
and retained GNU-time RSS. It independently recomputes discarded-pair medians,
net times, both ratios and the absolute incremental boundary cost. Bootstrap or
post-processing revisions can differ only where each report's measured inputs
remain byte-identical to the reviewed checkout.

It publishes compact JSON with every trial, actual command metadata, raw stream
bytes and generated build inputs only after complete coverage passes. The ratio
table includes unbudgeted cases; the assessment requires all eight budgeted
Swift rows to pass. Collection alone supplies no representation ruling or
foreign-boundary policy change. Eight controls include changed-source rejection,
missing-variant rejection, failure to publish incomplete evidence, independent
median arithmetic and rejection of the incomplete strict profile caught during
the foundation review.
