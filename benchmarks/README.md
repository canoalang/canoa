# Benchmarks

`budgets.toml` copies the unchanged start values of testing §12.3. One ratio
bounds both generated/native time and peak RSS. The benchmark runner is under
construction in M2-05; this registry does not claim measured results or a met gate.

The measurement core checks both outputs at `size / 100`, then records eleven
reference/generated pairs at `size` and eleven at zero. Pair zero of each timed
phase is retained as raw evidence and excluded from the statistic. Net time is
the median of ten size runs minus the median of ten zero runs; peak RSS uses the
median of ten size runs. Nonpositive net time fails as “the size is too small”.
A wrong preflight digest stops before any timed trial. Every attempt is retained,
including failures. Native release builds and whole-process capture have fixture
checks. The CLI and JSON report now expose pending workloads and diagnostic
measurements; canonical workload programs, fixed-host qualification and baseline
comparison remain unfinished.

Run a selection from the repository root:

```sh
cargo run --release -p canoa_conformance -- --bench numeric-loop-float --target rust
```

`--bench` without workload names selects all 20 workloads. Its default projects
and report are `target/bench/` and `target/bench/report.json`; explicit `--work-dir`
and `--json` override those paths. A missing workload remains `pending` and the
command returns 1. Invalid names or incompatible case/mode options return 2.
Every workload has a canonical Canoa program and the four native references; the
`float`, `i32` and `i64` loops also share an exact digest test between the
generated and reference programs. Reports retain raw attempts, derived statistics, build
commands and streams, input hashes and detected input changes. Fixed-host and
same-CPU baseline checks are explicitly unverified, even if diagnostic ratios
fit a budget. A changed input fails the result while preserving its initial hash.
Reports also hash compiler, runtime and harness sources and record selected build
environment settings. Copied `input/` trees include hidden and binary files;
symbolic links in data are unsupported. A subsequent run replaces only its
marked input cache, removing stale files and refusing unowned destinations.

## Workload ownership

Official measurements remain pending. The [`float`](numeric-loop-float/),
[`i32`](numeric-loop-i32/) and [`i64`](numeric-loop-i64/) loops
check the generated code and native references on all four targets. The owner column names
the implementation cards needed for the feature; M2-05 owns the harness and
M2-18 owns the M2 performance audit. TS means each of Node and Bun; Swift must
also be measured on macOS. Limits are time and memory ratios, not milliseconds.

| Workload | Gate | TS / Rust / Swift / Kotlin limit | Feature owner |
| --- | --- | --- | --- |
| reducer-in-place | M2 | 1.1 / 1.1 / 1.1 / 1.1 | M2-06, M2-08, M2-14, M2-16 |
| reducer-immutable | M2 | 1.2 / 1.2 / 1.2 / 1.2 | M2-06, M2-08, M2-16 |
| recount | M2 | 1.5 / 1.5 / 1.5 / 1.5 | M2-06, M2-08, M2-16 |
| state-machine | M2 | 1.1 / 1.1 / 1.1 / 1.1 | M2-09, M2-16 |
| numeric-loop-int | M2 | 2.0 / 2.0 / 2.0 / 2.2 | M2-17; it judges L8 (O21) |
| numeric-loop-float | M2 | 1.1 / 1.1 / 1.1 / 1.1 | M2-07, M2-08, M2-17 for the canonical argument reader |
| numeric-loop-i32 | M3 | 1.1 / 1.1 / 1.1 / 1.1 | M3-01 |
| numeric-loop-i64 | M3 | 1.1 / 1.1 / 1.1 / 1.1 | M3-01 |
| matmul | M2 | 2.0 / 2.0 / 2.0 / 4.0 | M2-08, M2-17 |
| map-cache | M2 | 1.5 / 1.5 / 1.5 / 1.5 | M2-12 |
| derived-list | M2 | 1.5 / 1.5 / 1.5 / 1.5 | M2-13, M2-16 |
| tree-leaves | M2 | 1.5 / 1.5 / 1.5 / 1.5 | M2-09, M2-14, M2-16 |
| render | M5 | 1.4 / 1.2 / 1.4 / 1.1 | M3-02, M5-09 |
| json-encode | M5 | 1.3 / 1.3 / 1.3 / 1.3 | M5-08 |
| json-decode | M5 | 1.5 / 1.5 / 1.5 / 1.5 | M5-08 |
| text-scan | M5 | 1.5 / 1.5 / 1.5 / 1.5 | M3-02, M5-09 |
| module-state | M5 | 1.2 / 1.5 / 1.5 / 1.2 | M2-13 |
| reducer-history | measured only | none | M2-08, M2-16; M2-18 records the VAL11 limitation |
| cache-hit-part | measured only | none | M2-14, M2-16; M2-18 records the VAL11 limitation |
| view-model | measured only | none | M2-14, M2-16; M2-18 records the VAL11 limitation |

Each active workload must use the layout and release commands of testing §12.1–12.2:
`workload.toml` (`size`, `step`), canonical Canoa `main.cn`, deterministic inputs
and idiomatic references for all four targets. The generated program must come
through the production compiler with no conformance namespace and with debug
off. The reference project convention is a Rust binary named `bench-reference`,
a Swift executable product `Bench`, an unqualified Kotlin `MainKt`, and
TypeScript `main.ts`, following the directory layout of §12.1. Native fixtures used to test the harness do not establish that a Canoa
workload compiles or meets its budget.

The formal machine and baseline rules remain those of testing §12.4: exclusive
fixed machines, at least eight cores, performance governor, recorded CPU/kernel/
tool versions/flags, and comparison only with the same CPU model. The fixed
runner baseline remains unverified. The workload `numeric-loop-int` judges the L8
integer loop with its budgets unchanged (open question O21, answered by the
owner on 2026-12-22); the per-kernel lab evidence remains in
`labs/interval-proof/results/`. [RESULTS.md](RESULTS.md) holds the last complete
run and what misses its budget.

The [corpus map](corpus-map.json) and [reproduction guide](../tests/conformance/README.md)
account for the original conformance programs independently of benchmark status.
