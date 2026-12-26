# The last complete run

2026-12-26, commit `f5f036da`, on the computer of the owner, which the owner chose for this run: Intel Core
i9-10850K, 20 cores, Linux 7.3.0-23-generic x86_64, power profile `performance`. The programs run on 14 of the cores.

**This is not gate evidence** (testing 12.4): the driver `intel_pstate` kept the governor at `powersave`, and the
profile changes only its energy preference, to `performance`. No other builds or tests ran during the measurements; the
load average at the start of each part was 1.0 to 2.3, and 9 at the start of the TypeScript part. The generated program
and the reference run in alternation, so the ratios suffer less than the times. `ci/gate_steps.py` refuses this host.

```sh
cargo bench -p canoa_project --bench compiler
cargo bench -p canoa_project --bench compiler -- --linear
target/release/canoa_conformance --bench --work-dir <a folder on the disk> --kotlin-lib <the lib folder of Gradle 9.9.1>
CANOA_BINARY=target/release/canoa CPUS_SERVER=2 CPUS_CLIENT=4-9 labs/rust-server/run.sh
./ci/load-test.sh
```

The work folder is on the disk: Bun takes 5 MB more for a program in `tmpfs`.

## Workloads

Each cell is time / memory, as a ratio to the hand-written program. A number above its limit is **bold**. The limit is
that of TypeScript / Rust / Swift / Kotlin. 84 of 85 measurements with a limit are inside it in time and memory; on
2026-12-22 they were 47.

| Workload | Limit | Node | Bun | Rust | Swift | Kotlin |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| cache-hit-part | none | 1.35 / 1.04 | 1.23 / 0.90 | 4.00 / 1.08 | 1.06 / 1.03 | 1.95 / 1.62 |
| derived-list | 1.5 / 1.5 / 1.5 / 1.5 | 1.05 / 1.01 | 1.06 / 1.02 | 1.25 / 1.01 | 0.70 / 1.05 | 0.86 / 1.14 |
| json-decode | 1.5 / 1.5 / 1.5 / 1.5 | 1.31 / 0.98 | 1.19 / 0.96 | 0.70 / 1.00 | 0.66 / 1.20 | 1.29 / 1.03 |
| json-encode | 1.3 / 1.3 / 1.3 / 1.3 | 1.01 / 1.02 | 1.23 / 1.02 | 0.81 / 1.01 | 0.76 / 1.08 | 0.91 / 1.10 |
| map-cache | 1.5 / 1.5 / 1.5 / 1.5 | 0.86 / 1.05 | 1.02 / 1.08 | 0.63 / 0.97 | 1.24 / 1.03 | 1.08 / 0.98 |
| matmul | 2 / 2 / 2 / 4 | 1.78 / 1.01 | 1.54 / 0.95 | 1.06 / 1.06 | 0.83 / 1.00 | 3.34 / 1.53 |
| module-state | 1.2 / 1.5 / 1.5 / 1.2 | 1.02 / 1.06 | 0.76 / 1.13 | 1.25 / 1.03 | 1.46 / 1.03 | 1.10 / 0.96 |
| numeric-loop-float | 1.1 / 1.1 / 1.1 / 1.1 | 0.94 / 1.04 | 1.00 / 1.07 | 1.00 / 1.02 | 1.00 / 0.99 | 0.99 / 1.03 |
| numeric-loop-i32 | 1.1 / 1.1 / 1.1 / 1.1 | 1.01 / 1.04 | 1.00 / 1.10 | 1.00 / 1.01 | 1.00 / 1.01 | 0.99 / 1.03 |
| numeric-loop-i64 | 1.1 / 1.1 / 1.1 / 1.1 | 1.00 / 1.03 | 0.98 / 1.05 | 1.00 / 1.01 | 1.00 / 0.99 | 0.87 / 1.02 |
| numeric-loop-int | 2 / 2 / 2 / 2.2 | 1.11 / 1.07 | 1.02 / 1.12 | 1.00 / 0.95 | 0.97 / 0.99 | 1.01 / 1.03 |
| recount | 1.5 / 1.5 / 1.5 / 1.5 | 1.01 / 1.04 | 1.01 / 1.10 | 1.34 / 1.02 | 0.93 / 1.05 | 1.40 / 1.03 |
| reducer-history | none | 6.05 / 2.32 | 4.64 / 2.43 | 20.49 / 14.95 | 1.05 / 1.02 | 4.15 / 2.52 |
| reducer-immutable | 1.2 / 1.2 / 1.2 / 1.2 | 0.53 / 1.15 | 1.06 / 1.11 | 0.65 / 1.00 | 0.98 / 1.03 | 1.00 / 0.98 |
| reducer-in-place | 1.1 / 1.1 / 1.1 / 1.1 | 0.99 / 1.04 | 0.71 / 1.04 | 0.93 / 1.00 | 1.00 / 1.07 | 0.98 / 0.85 |
| render | 1.4 / 1.2 / 1.4 / 1.1 | 0.54 / 0.81 | 1.10 / 1.04 | 0.75 / 1.00 | 0.94 / 1.07 | **1.27** / **1.33** |
| state-machine | 1.1 / 1.1 / 1.1 / 1.1 | 0.79 / 1.05 | 1.07 / 1.05 | 0.64 / 1.06 | 0.96 / 1.04 | 0.98 / 1.04 |
| text-scan | 1.5 / 1.5 / 1.5 / 1.5 | 0.90 / 1.04 | 1.02 / 1.10 | 1.42 / 1.07 | 0.86 / 1.04 | 1.06 / 0.99 |
| tree-leaves | 1.5 / 1.5 / 1.5 / 1.5 | 1.19 / 1.05 | 1.34 / 1.09 | 0.97 / 1.00 | 1.20 / 0.95 | 1.06 / 1.01 |
| view-model | none | 4.26 / 1.05 | 1.77 / 1.19 | 27.33 / 1.01 | 3.93 / 1.03 | 8.45 / 4.00 |

**The miss is `render` on Kotlin** (limit 1.1). Two more runs of it on the same day gave 1.30 / 1.33 and 1.29 / 1.33; on
2026-12-24 it was 1.21 / 1.15 with the same generated program. The memory is the heap that the JVM takes: that of the
reference went from 189 to 176 MB between the two days, and that of the program from 218 to 233 MB. The limit is a
question to the owner.

`numeric-loop-i32` on Bun is at its memory limit: it took 1.087 to 1.102 in the runs of this week.

The three workloads with no limit show what immutable data costs (VAL11): `reducer-history` and `view-model` copy where the
reference shares.

## Compiler

A generated project of 100,000 lines in 500 modules, 8 threads (testing 12.6). Each value is inside its limit.

| Measure | Result | Limit |
| --- | ---: | ---: |
| cold `canoa check` | 323 ms | 500 ms |
| cold `canoa build`, TypeScript / Rust / Swift / Kotlin | 496 / 546 / 494 / 491 ms | 1000 ms |
| an edit to its diagnostics, median and highest of 10 | 13.3 and 13.8 ms | 50 ms |
| the facts step | 8.1 ms | 10 ms |
| peak memory | 355 MB | 500 MB |

On a computer that runs other work the facts step can pass its 10 ms.

**The linear-time contract (testing 12.7) does not hold in every run.** Two runs held 28 and 29 of 35 series; on 2026-12-24
three runs held 34, 32 and 33. The limit is 1.10. The largest miss is input 1 for `canoa check`, 1.25 in both runs: the
step from 4,000 to 8,000 reads takes 2.5 times the time, and the next step, to 16,000 reads, 1.8 times. The cause
is the allocator of the C library: it gave memory back to the kernel before each of the five runs of 8,000 reads, and each
run paid 2,200 to 3,000 page faults to get it again. The work of the compiler doubles in that step, and the time takes 2.1
to 2.2 times when the allocator keeps its memory. The other misses are 1.10 to 1.14. The rest of the growth is the size of
the data (testing 12.7, the measured note; O25).

## Server

The median throughput of the hand-written handler divided by that of the Canoa server. The limit is 1.2.

| Kind | L3 (`labs/rust-server/results/run-4.txt`) | Load test, two runs |
| --- | ---: | ---: |
| page | 1.153 | 1.198 and **1.224** |
| list | 1.085 | **1.205** and 1.162 |
| summary | 1.169 | **1.257** |

L3 pins the server and the client to their own cores. `ci/load-test.sh` does not, and the throughput of one server changes
by up to 11% there between the pairs. The second run of the load test was cut before `summary`. After a trap the server
answers 500, and the next request gets its answer.
