# Compiler and editor latency measurement

`crates/canoa_project/benches/compiler.rs` generates the rich TEST4 project with
SplitMix64 seed 1, 500 modules and exactly 100,000 lines. Module `m000.cn` has
2,000 lines; the other modules have 196, plus the prescribed `// pad` in
m001 through m196. The line counts come from declarations and function bodies,
not thousands of filler comments. Each ordinary module has two records, a
payload enum, a unit enum, one module binding, and ten functions containing an
array loop, enum match, call, lambda and template. The first module has ten
copies of these declarations. Imports select one predecessor with SplitMix64;
the root has no predecessor and calls its first local function instead.

The default fixture retains the required module `let` and typed local lambdas.
It now checks and emits on all four targets. The latest local release measurement
records a 305.15 ms cold check, 12.13 ms median / 12.63 ms maximum in-memory edit,
5.12 ms facts solve, and 399.37–449.72 ms cold emits. Peak memory is 470,880 KiB.
Real stdio edits measured 12.63 ms median / 14.16 ms maximum. All measured values
meet their budgets, but the result remains `requires-qualified-machine-and-baseline`
and `formal_pass: false`; this host has no qualified same-CPU baseline. Invalid
code is never timed as a passing compiler or editor budget.

`--admitted-subset` explicitly replaces module `let` with `const` and lambda
application with scalar addition. It retains the richer types, loops, matches,
imports, templates and line counts. Its measurements are supplemental and
cannot satisfy TEST4. Neither this local run nor the older scalar stdio probe
establishes the fixed hardware class, exclusive machine use, same-CPU baseline,
musl/glibc comparison or 10% regression gate required by testing section 12.4–6.

Build and run, after other compiler work and native jobs have stopped:

```sh
cargo build --release -p canoa_cli
cargo build --release -p canoa_project --bench compiler --message-format=json
python3 ci/bench_test4.py target/release/canoa \
  --compiler-bench <executable-from-Cargo-JSON> \
  --output benchmarks/test4-local.json
python3 ci/bench_test4.py target/release/canoa \
  --compiler-bench <executable-from-Cargo-JSON> \
  --admitted-subset --output benchmarks/test4-admitted-local.json
```

Use the executable path emitted by Cargo's JSON build output. The harness fixes
Workspace threads at eight and measures the specified in-memory cold check,
edit/check, facts-only, four cold emits, Vite transform and Linux VmHWM. The
wrapper also records an independently labeled real stdio edit measurement,
CPU/kernel/governor/tool versions, source and binary hashes, release flags, and
raw edit samples. Ten edit rounds are reported; section 12.6 does not prescribe
an aggregation count. Every sample is checked against 50 ms, while median and
maximum remain visible. Missing Linux VmHWM fails the memory budget.
