# L7 conclusion

Keep native Swift `String` storage with STR5's scalar comparison helpers,
byte-hashed map keys and explicit record equality/hash code. All eight budgeted
Swift comparisons pass both unchanged 1.5 limits. The largest time ratio is
0.769824 and the largest peak-RSS ratio is 1.016647. ROAD L7's full string
wrapper fallback is not required by these results. No language rule changes.

## Swift results

Ratios are candidate divided by idiomatic native reference, measured separately
for each host and isolation configuration. The time and RSS columns are distinct
requirements; every cell in the four budgeted columns is at most 1.5.

| Host / configuration | Map time | Map RSS | Scan time | Scan RSS | ASCII-count time |
| --- | ---: | ---: | ---: | ---: | ---: |
| ubuntu-24.04 / default | 0.744510 | 0.999214 | 0.453189 | 0.997987 | 0.012706 |
| ubuntu-24.04 / MainActor default | 0.769824 | 0.995932 | 0.460320 | 0.998406 | 0.011464 |
| xcode-27 / default | 0.768773 | 1.016647 | 0.511712 | 0.998858 | 0.002357 |
| xcode-27 / MainActor default | 0.768593 | 1.013033 | 0.551858 | 0.994369 | 0.003335 |

The ASCII-count row is measured without a separate ROAD L7 budget. Its complete
time/RSS results are in [ratios.md](results/ratios.md). This row measures repeated
counts on ASCII strings; scanning supplies the mixed-text measurement. First-count
cache costs for large non-ASCII strings remain outside that isolated row.

The sources and fixed workload shapes are in [README.md](README.md): word-count
updates and lookups on a real map, and about 50 kB cut into materialized fields.
The reference map's timed keys have no canonical collisions, so native Swift
equality gives the same result for that fixture. Separate semantic facts require
the candidate to retain composed and decomposed keys independently, both as string
keys and inside a real record. Equal reconstructed keys have equal hashes within
the process. NUL, supplementary scalars, combining sequences and changed record
fields are observed too. The native map deliberately fails this distinction;
its control must exit 7 with the recognized diagnostic.

## Printer implications

- Keep ordinary string fields and function signatures as native `String`.
- Emit scalar equality calls and structural hash code for string-bearing records
  and enums, including nested string-bearing fields. Swift's synthesized string
  equality/hash witnesses do not supply Canoa's scalar semantics.
- Use the byte-hashed key adapter for dictionary/set keys. Its `String` storage
  preserves the original scalar sequence; equality and hashing inspect UTF-8.
- Preserve STR5's runtime comparisons for string patterns and searches. The lab's
  ASCII-delimiter scan is a measured kernel; general text operations still follow
  their specified scalar definitions.
- Keep helper specialization available under ordinary TGT6 release builds. These
  ports compile helpers and call sites in the same executable module; separate
  runtime-package placement needs its own specialization check.

These are implications for subsequent compiler work. The handwritten ports do
not establish implementation of string emitters or the complete collection runtime.

## Foreign surrogate cost and the 0.1 policy

Keep C-16 unchanged: foreign TypeScript/Kotlin strings are unchecked in 0.1.
The experimental validators are separate from that policy. Thirteen fixtures
verify empty input, valid pairs, lone high/low units, reversed/repeated units
and embedded NUL against the independent strict UTF-16 decoder oracle.

The table gives added net milliseconds for 12800 checks, comparing validation
with the same fixture consumer using its already-known verdict. Both roles
construct fresh input batches and consume length plus a UTF-16 unit. The
difference includes variation in whole-process allocation and execution; it is
not an isolated per-call latency. Raw reference/candidate times, ratios, RSS and
every sample are retained in the adjacent JSON files.

| Host / engine | ASCII | BMP | Supplementary pairs | Invalid end |
| --- | ---: | ---: | ---: | ---: |
| ubuntu-24.04 / Node | 1.9355 | 14.9360 | 230.3235 | 235.6470 |
| ubuntu-24.04 / Bun | 2.3935 | 30.3620 | 128.2150 | 127.8625 |
| ubuntu-24.04 / Kotlin JVM | 8.7680 | 174.6015 | 600.3200 | 734.4120 |
| xcode-27 / Node | -1.3435 | 44.3445 | 150.4280 | 193.9880 |
| xcode-27 / Bun | -0.3050 | 47.8895 | 184.5525 | 123.0170 |
| xcode-27 / Kotlin JVM | 1.6610 | 162.4260 | 957.4745 | 1357.2840 |

Negative ASCII differences remain as measured noise; they provide no evidence of
a negative physical validation cost. These boundary rows have no 1.5 gate. Their
costs are recorded without turning the existing unchecked policy into a check,
replacement operation or new trap.

## Provenance and review

All ten collections succeeded in [run 49505672031](https://github.com/canoalang/canoa/actions/runs/49505672031),
using integrated revision `c8da1386888169d8cfaaee3224e8de57f77d069d`.
All measured inputs remain byte-identical in the results change. The independent
audit verifies 1584 timed executions, 144 workload preflight checks and 14
fact/control executions. All output checks match the scalar/UTF-16 oracle;
the four native-map controls fail exactly as required. The archive includes
every first pair discarded from calculations.

The calculation is median(size) minus median(zero) for each role, after dropping
the first of eleven pairs in each phase. Time ratio divides candidate net time
by reference net time; memory ratio divides median size-run peak RSS. Nonpositive
net time fails collection. Source/config snapshots, pinned tool records, binary
fingerprints, host/CPU/image context, native commands, separate raw streams,
exits, RSS and all samples are committed in the ten result files. The auditor
recomputes absolute medians and ratios, verifies complete coverage and checks
source hashes against the reviewed checkout before publishing.

The eight audit controls, four collector failure controls and seven shared
measurement-protocol tests pass. A test with the actual nine-dataset collection
also refused publication before the last macOS result arrived. The foundation's
Linux and macOS artifacts verified all 79 checks per host under the full pinned
profiles; the strict TypeScript omission caught during review was corrected
before integration and measurement.

Reproduction commands and the initial local baseline calibration failure are
documented in README.md. These hosted jobs supply one-off L7 evidence. Testing
§12.4's fixed `canoa-bench`/`canoa-bench-mac` regression baseline remains unverified;
each job's actual host context is preserved. No milestone or `met.txt` gate is
inferred. The collectors leave rule adoption to this separate written review.
