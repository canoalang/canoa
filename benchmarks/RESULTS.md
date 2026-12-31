# The last complete runs

The workloads ran on 2026-12-31 and the compiler and the server on 2026-12-26, on two computers of the owner. **This is
not gate evidence** (testing 12.4): `ci/gate_steps.py` refuses both hosts.

| Part | Date, commit | Computer |
| --- | --- | --- |
| Workloads | 2026-12-31, `818da6af`; `recount` and `text-scan` on Rust, `e953b1d1`; `cache-hit-part` and `view-model` on Rust, `ead97a65` | Apple M5 Pro, 15 cores, macOS 27.3.1 |
| Compiler, server | 2026-12-26, `f5f036da` | Intel Core i9-10850K, 20 cores, Linux 7.3.0-23-generic x86_64, power profile `performance`; the programs run on 14 of the cores |

On the Mac no other builds or tests ran during the measurements, but the desktop was in use: the load average was 4 to 5.
On the Linux computer the driver `intel_pstate` kept the governor at `powersave`, and the profile changes only its energy
preference, to `performance`; the load average at the start of each part was 1.0 to 2.3. The generated program and the
reference run in alternation, so the ratios suffer less than the times.

```sh
cargo bench -p canoa_project --bench compiler
cargo bench -p canoa_project --bench compiler -- --linear
target/release/canoa_conformance --bench --work-dir <a folder on the disk> --kotlin-lib <the lib folder of Gradle 9.9.1>
CANOA_BINARY=target/release/canoa CPUS_SERVER=2 CPUS_CLIENT=4-9 labs/rust-server/run.sh
./ci/load-test.sh
```

The work folder is on the disk: Bun takes 5 MB more for a program in `tmpfs`. The Mac has no GNU time, so a small program
with the name `gtime` gave the peak memory of `wait4`, the number that `/usr/bin/time -l` prints.

## Workloads

Each cell is time / memory, as a ratio to the hand-written program. A number above its limit is **bold**. The limit is
that of TypeScript / Rust / Swift / Kotlin. 78 of 85 measurements with a limit are inside it in time and memory. The run of
2026-12-26 had 84, on the Linux computer: its ratios do not compare with these.

| Workload | Limit | Node | Bun | Rust | Swift | Kotlin |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| cache-hit-part | none | 0.98 / 1.03 | 1.14 / 0.91 | 0.69 / 1.06 | 1.04 / 1.10 | 2.13 / 2.29 |
| derived-list | 1.5 / 1.5 / 1.5 / 1.5 | 0.88 / 0.98 | 1.13 / 1.01 | **1.67** / 1.12 | 1.23 / **1.83** | 0.96 / 1.03 |
| json-decode | 1.5 / 1.5 / 1.5 / 1.5 | 1.27 / 0.90 | 1.39 / 1.18 | 0.59 / 1.01 | 0.54 / 1.26 | 1.17 / 1.03 |
| json-encode | 1.3 / 1.3 / 1.3 / 1.3 | 1.07 / 1.02 | 1.18 / 1.03 | 0.67 / 1.07 | 0.72 / **1.34** | 1.08 / 1.15 |
| map-cache | 1.5 / 1.5 / 1.5 / 1.5 | 0.79 / 1.04 | 1.11 / 1.09 | 0.82 / 1.03 | 0.97 / 1.12 | 0.92 / 1.03 |
| matmul | 2 / 2 / 2 / 4 | 1.20 / 1.04 | 1.86 / 1.03 | 1.00 / 1.16 | 1.24 / 1.06 | 1.62 / 1.66 |
| module-state | 1.2 / 1.5 / 1.5 / 1.2 | 0.59 / 1.06 | 0.47 / 1.11 | 1.13 / 1.03 | 1.27 / 1.09 | 1.19 / 0.95 |
| numeric-loop-float | 1.1 / 1.1 / 1.1 / 1.1 | 1.01 / 1.04 | 1.01 / 1.09 | 1.00 / 1.03 | 1.00 / 1.03 | 1.01 / 1.06 |
| numeric-loop-i32 | 1.1 / 1.1 / 1.1 / 1.1 | 1.00 / 1.04 | 1.00 / 1.09 | 1.00 / 1.02 | 1.00 / 1.03 | 1.02 / 1.05 |
| numeric-loop-i64 | 1.1 / 1.1 / 1.1 / 1.1 | 1.02 / 1.04 | 1.00 / 1.05 | 1.01 / 1.03 | 1.00 / 1.02 | 1.05 / 1.05 |
| numeric-loop-int | 2 / 2 / 2 / 2.2 | 0.56 / 1.06 | 0.56 / 1.11 | 1.00 / 1.02 | 1.06 / 1.05 | 0.91 / 1.06 |
| recount | 1.5 / 1.5 / 1.5 / 1.5 | 1.00 / 1.04 | 1.01 / 1.08 | 1.19 / 1.06 | 1.16 / 1.18 | 1.28 / 1.04 |
| reducer-history | none | 1.63 / 1.14 | 1.26 / 1.15 | 0.91 / 0.92 | 1.01 / 1.01 | 1.66 / 0.96 |
| reducer-immutable | 1.2 / 1.2 / 1.2 / 1.2 | 0.52 / 1.14 | 1.05 / 1.12 | 0.39 / 1.10 | 1.05 / 1.08 | 0.63 / 0.98 |
| reducer-in-place | 1.1 / 1.1 / 1.1 / 1.1 | 0.49 / 1.03 | 0.48 / 1.04 | 1.06 / 1.10 | 0.99 / **1.14** | 0.72 / 0.69 |
| render | 1.4 / 1.2 / 1.4 / 1.1 | 0.58 / 0.82 | 0.94 / 1.01 | 0.72 / 1.02 | 1.06 / 1.04 | 0.87 / 1.04 |
| state-machine | 1.1 / 1.1 / 1.1 / 1.1 | 0.64 / 1.04 | **1.12** / 1.06 | **1.29** / 1.04 | 0.82 / 1.08 | **1.35** / 1.02 |
| text-scan | 1.5 / 1.5 / 1.5 / 1.5 | 0.79 / 1.04 | 0.84 / 1.09 | 1.20 / 1.11 | 0.83 / 1.12 | 1.11 / 0.99 |
| tree-leaves | 1.5 / 1.5 / 1.5 / 1.5 | 0.90 / 1.09 | 1.04 / 1.10 | 1.02 / 1.01 | 0.91 / 0.89 | 0.64 / 1.00 |
| view-model | none | 0.92 / 1.04 | 0.64 / 1.12 | 1.19 / 1.05 | 1.53 / 1.03 | 0.86 / 0.92 |

**No change of the compiler since 2026-12-26 made these misses.** The compiler of that day gives them on the Mac too, so
the computer and its tools make the difference to the Linux run. The six workloads with a miss ran again on the
same day, with this compiler and with that of the run of 2026-12-26 (`f5f036da`). Each cell is time / memory in the run of
`818da6af`, in the second run and with the older compiler:

| Miss | First run | Again | Older compiler |
| --- | ---: | ---: | ---: |
| derived-list, Rust | 1.67 / 1.12 | 1.91 / 1.12 | 1.84 / 1.13 |
| derived-list, Swift | 1.23 / 1.83 | 1.32 / 1.83 | 1.26 / 1.83 |
| json-encode, Swift | 0.72 / 1.34 | 0.74 / 1.34 | 0.70 / 1.34 |
| recount, Rust | 2.50 / 1.06 | 2.48 / 1.06 | 2.51 / 1.06 |
| reducer-in-place, Swift | 0.99 / 1.14 | 1.00 / 1.13 | 1.00 / 1.13 |
| state-machine, Bun | 1.12 / 1.06 | 1.06 / 1.06 | 1.16 / 1.06 |
| state-machine, Kotlin | 1.35 / 1.02 | 1.56 / 1.05 | 1.54 / 1.04 |
| state-machine, Rust | 1.29 / 1.04 | 1.16 / 1.04 | 1.11 / 1.04 |
| text-scan, Rust | 2.22 / 1.10 | 2.27 / 1.11 | 2.22 / 1.11 |

- `recount` and `text-scan` on Rust are inside the limit since `e953b1d1` (CD-rust-47, CD-rust-48): 14 against 11 ms and
  102 against 85 ms. The table holds these runs.
- `derived-list` on Rust still needs work: 8 against 5 ms.
- `state-machine` on Kotlin takes 21 against 15 ms, in each run. On the native targets and Bun it takes 1 to 3 ms, too
  little for a limit of 1.1 on this computer. The second run on Node gave no ratio.
- `derived-list` and `json-encode` on Swift are above the limit in memory only: 36 against 19 MB and 76 against 57 MB.
- `reducer-in-place` on Swift is 0.6 MB above its reference of 4.6 MB.

`render` on Kotlin, the miss of 2026-12-26 (1.27 / 1.33 on the Linux computer), is inside its limit here.

The three workloads with no limit show what immutable data costs (VAL11). The highest is
`cache-hit-part` on the JVM, with 2.13 times the time. On Rust `cache-hit-part` took 6.95 times the time and `view-model`
4.27 times, because the program copied what the reference shares; since `ead97a65` a count stands for the copy
(CD-ir-62).

## Compiler

The run of 2026-12-26 on the Linux computer. A generated project of 100,000 lines in 500 modules, 8 threads (testing
12.6). Each value is inside its limit.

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

The run of 2026-12-26 on the Linux computer. The median throughput of the hand-written handler divided by that of the Canoa server. The limit is 1.2.

| Kind | L3 (`labs/rust-server/results/run-4.txt`) | Load test, two runs |
| --- | ---: | ---: |
| page | 1.153 | 1.198 and **1.224** |
| list | 1.085 | **1.205** and 1.162 |
| summary | 1.169 | **1.257** |

L3 pins the server and the client to their own cores. `ci/load-test.sh` does not, and the throughput of one server changes
by up to 11% there between the pairs. The second run of the load test was cut before `summary`. After a trap the server
answers 500, and the next request gets its answer.
