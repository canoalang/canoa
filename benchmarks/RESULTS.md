# The last complete run

2026-12-22, commit `3d12120`, on the computer of the owner, which the owner chose for this run: Intel Core
i9-10850K, 20 cores, Linux 7.3.0-15-generic x86_64, power profile `performance`.

**This is not gate evidence** (testing 12.4), for two reasons. The driver `intel_pstate` kept the governor at
`powersave`: the profile changes only its energy preference, to `performance`. And another program used one or two of
the cores (load average 3 to 8). The generated program and the reference run in alternation, so the ratios suffer less
than the times. `ci/gate_steps.py` refuses this host.

```sh
cargo bench -p canoa_project --bench compiler
cargo bench -p canoa_project --bench compiler -- --linear
target/release/canoa_conformance --bench --kotlin-lib <the lib folder of Gradle 9.9.1>
CANOA_BINARY=target/release/canoa CPUS_SERVER=2 CPUS_CLIENT=4-9 labs/rust-server/run.sh
./ci/load-test.sh
```

## Workloads

Each cell is time / memory, as a ratio to the hand-written program. A number above its limit is **bold**. The limit is
that of TypeScript / Rust / Swift / Kotlin. 47 of 85 measurements with a limit are inside it in time and memory, 60 in
time alone.

| Workload | Limit | Node | Bun | Rust | Swift | Kotlin |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| cache-hit-part | none | 1.30 / 1.16 | 1.38 / 0.97 | 12.60 / 1.06 | 1.46 / 1.03 | 2.46 / 2.78 |
| derived-list | 1.5 / 1.5 / 1.5 / 1.5 | 0.99 / 1.05 | 1.08 / 1.06 | 1.21 / 1.01 | 0.69 / 1.04 | 1.09 / 1.20 |
| json-decode | 1.5 / 1.5 / 1.5 / 1.5 | **3.50** / **2.44** | **3.27** / **3.36** | **3.39** / **5.51** | **2.09** / **4.16** | **2.66** / **3.21** |
| json-encode | 1.3 / 1.3 / 1.3 / 1.3 | **4.79** / **2.01** | **5.10** / **2.09** | 1.16 / 1.25 | **1.45** / **1.45** | 1.16 / 1.27 |
| map-cache | 1.5 / 1.5 / 1.5 / 1.5 | 0.91 / 1.17 | 0.94 / 1.12 | 0.96 / 1.13 | 1.24 / 1.02 | 1.29 / 1.25 |
| matmul | 2 / 2 / 2 / 4 | 1.78 / 1.09 | 1.54 / 1.01 | 1.14 / 1.06 | 0.84 / 1.00 | 3.24 / 1.54 |
| module-state | 1.2 / 1.5 / 1.5 / 1.2 | **1.43** / 1.17 | 1.14 / 1.13 | **3.60** / 1.01 | **4.88** / 1.02 | **1.30** / 1.08 |
| numeric-loop-float | 1.1 / 1.1 / 1.1 / 1.1 | 0.95 / **1.17** | 1.01 / **1.14** | 1.00 / 1.04 | 1.00 / 0.99 | 1.00 / **1.13** |
| numeric-loop-i32 | 1.1 / 1.1 / 1.1 / 1.1 | 0.98 / **1.17** | 1.00 / **1.12** | 0.99 / 1.01 | 1.00 / 1.00 | 1.00 / **1.12** |
| numeric-loop-i64 | 1.1 / 1.1 / 1.1 / 1.1 | **1.11** / **1.16** | **1.14** / 1.07 | 1.00 / 1.04 | 1.00 / 0.99 | 1.00 / **1.12** |
| numeric-loop-int | 2 / 2 / 2 / 2.2 | 1.32 / 1.19 | 1.23 / 1.12 | 1.00 / 0.99 | 0.97 / 1.00 | 1.06 / 1.12 |
| recount | 1.5 / 1.5 / 1.5 / 1.5 | 1.00 / 1.15 | 1.02 / 1.12 | 1.35 / 1.04 | 0.94 / 1.04 | 1.46 / 1.11 |
| reducer-history | none | 7.02 / 2.27 | 4.71 / 2.49 | 20.96 / 15.09 | 1.17 / 1.03 | 4.73 / 2.41 |
| reducer-immutable | 1.2 / 1.2 / 1.2 / 1.2 | 0.71 / **1.24** | 1.08 / 1.14 | 0.61 / 1.00 | **1.27** / 1.06 | **1.70** / **1.91** |
| reducer-in-place | 1.1 / 1.1 / 1.1 / 1.1 | **1.19** / **1.10** | 1.04 / 1.07 | 0.97 / 1.00 | **1.23** / 1.06 | 1.00 / **1.39** |
| render | 1.4 / 1.2 / 1.4 / 1.1 | **1.40** / 1.12 | **2.29** / 1.17 | 1.15 / **1.39** | 1.00 / **1.51** | **1.20** / **1.13** |
| state-machine | 1.1 / 1.1 / 1.1 / 1.1 | 0.93 / **1.15** | 1.00 / 1.07 | 0.92 / 0.98 | **1.49** / 1.04 | 0.96 / **1.18** |
| text-scan | 1.5 / 1.5 / 1.5 / 1.5 | 1.13 / 1.12 | **1.78** / 1.12 | 1.38 / 1.03 | **8.42** / 1.04 | 1.02 / 1.00 |
| tree-leaves | 1.5 / 1.5 / 1.5 / 1.5 | 1.20 / 1.13 | **1.63** / 1.14 | 0.96 / 1.00 | 1.22 / 0.94 | 1.35 / 1.19 |
| view-model | none | 4.75 / 1.16 | 2.34 / 1.19 | 29.82 / 0.99 | 4.02 / 1.03 | 11.30 / 8.71 |

`derived-list`, `map-cache`, `matmul`, `numeric-loop-int` and `recount` are inside their limits on every target.

What is known of the rest:

- **Start memory** (the three simple numeric loops, `state-machine`, `reducer-immutable` on Node). The time is inside
  the limit of the `float` and `i32` loops; the memory is that of a program that only starts. On TypeScript it is the
  runtime, a file of 44 KB that a build writes whole (CD-ts-40): with only the items that the program uses,
  `numeric-loop-i32` takes 1.00 of the memory of its reference on Node and 1.08 on Bun.
- **json-encode and json-decode.** The references call `JSON.stringify` and `JSON.parse` on TypeScript and serde on
  Rust, and are written by hand on Swift and Kotlin. Canoa reads and writes with its own checked code. The cost of its
  parts is not studied.
- **module-state.** A private `let` with a literal initializer is now a native variable on TypeScript, Swift and
  Kotlin; before, Swift took 43.2 and Kotlin 10.8 times the reference. Rust still reads each `let` through the cell of
  the runtime, with a thread check and a borrow. The rest on Swift is not studied.
- **text-scan** on Swift builds each part of `split` as a `String` (conflict C19, a question to the owner).
- **render** on Bun, **reducer-in-place** and **state-machine** on Swift: STATUS.md names the causes that are known.

## Compiler

A generated project of 100,000 lines in 500 modules, 8 threads (testing 12.6). Each value is inside its limit.

| Measure | Result | Limit |
| --- | ---: | ---: |
| cold `canoa check` | 329 ms | 500 ms |
| cold `canoa build`, TypeScript / Rust / Swift / Kotlin | 504 / 548 / 494 / 617 ms | 1000 ms |
| an edit to its diagnostics, median and highest of 10 | 14.3 and 14.8 ms | 50 ms |
| the facts step | 8.1 ms | 10 ms |
| peak memory | 437 MB | 500 MB |

**The linear-time contract (testing 12.7) does not hold.** 19 of 35 series have a step above the factor 1.10. The
steps are 1.10 to 1.21, with one of 1.33. A quadratic step gives about 2 in this measure, and none is near it. For
input 1, the check phase of `canoa check --timings` takes 45, 110, 200 and 425 ms for 16,000, 32,000, 64,000 and 128,000 reads: the growth rises
once, then falls back to that of the size. That looks like the data leaving a cache; no counter of the processor
confirms it. The number of instructions is linear (testing 12.7, the measured note). Later runs on this computer beside
other work miss 25 to 27 series, with steps from 0.60 to 2.05 for one binary, so they do not judge the compiler (O25).

## Server

The median throughput of the hand-written handler divided by that of the Canoa server. The limit is 1.2.

| Kind | L3 (`labs/rust-server/results/run-3.txt`) | Load test |
| --- | ---: | ---: |
| page | 1.196 | 1.126 |
| list | 1.061 | 1.124 |
| summary | 1.146 | 1.074 |

After a trap the server answers 500, and the next request gets its answer.
