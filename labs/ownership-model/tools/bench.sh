#!/usr/bin/env bash
# Measurements for programs 3 and 4: generated style against hand-written, best of several runs.
# Build output goes outside the repository. Raw results: results/bench.txt
#   tools/bench.sh
set -eu
LAB="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${CANOA_LAB_BUILD:-/tmp/claude-1000/s/205265643731/scratchpad/labs-build/ownership-model}"
NODE="${NODE:-$HOME/.local/share/fnm/node-versions/v26.14.0/installation/bin/node}"
mkdir -p "$OUT/bin"
RUSTFLAGS_LAB="--edition 2024 -C opt-level=3 -C codegen-units=1 -C panic=unwind"
rustc $RUSTFLAGS_LAB --crate-name reducer_bench "$LAB/bench/reducer_bench.rs" -o "$OUT/bin/reducer_bench" 2> "$OUT/reducer_bench.rustc.txt"
rustc $RUSTFLAGS_LAB --crate-name machine_bench "$LAB/bench/machine_bench.rs" -o "$OUT/bin/machine_bench" 2> "$OUT/machine_bench.rustc.txt"
rustc $RUSTFLAGS_LAB --crate-name ssr_bench "$LAB/bench/ssr_bench.rs" -o "$OUT/bin/ssr_bench" 2> "$OUT/ssr_bench.rustc.txt"
{
  echo "# $(date -u +%Y-%m-%dT%H:%MZ)  $(rustc --version)  bun $(bun --version)  node $("$NODE" --version)"
  echo "# $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | xargs), governor $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2>/dev/null || echo unknown)"
  echo "# rustc flags: $RUSTFLAGS_LAB"
  echo "# Rust runs with MALLOC_TRIM_THRESHOLD_ and MALLOC_TOP_PAD_ set, so that glibc keeps freed memory"
  echo "# (without them the history tasks pay page faults in every run and vary by 40%)."
  echo "# best of 9 runs (reducer), best of 15 runs of 200 pages (SSR)"
  MALLOC_TRIM_THRESHOLD_=4000000000 MALLOC_TOP_PAD_=536870912 MALLOC_MMAP_THRESHOLD_=4000000000 "$OUT/bin/reducer_bench"
  (cd "$LAB" && bun run bench/reducer-bench.ts)
  (cd "$LAB" && "$NODE" bench/reducer-bench.ts)
  MALLOC_TRIM_THRESHOLD_=4000000000 MALLOC_TOP_PAD_=536870912 MALLOC_MMAP_THRESHOLD_=4000000000 "$OUT/bin/machine_bench"
  (cd "$LAB" && bun run bench/machine-bench.ts)
  (cd "$LAB" && "$NODE" bench/machine-bench.ts)
  "$OUT/bin/ssr_bench"
  (cd "$LAB" && bun run bench/ssr-bench.ts)
  (cd "$LAB" && "$NODE" bench/ssr-bench.ts)
  echo "# TypeScript SSR taken apart (us per page): writer shape against escape check"
  (cd "$LAB" && bun run bench/ssr-writer-variants.ts | sed 's/^/bun   /')
  (cd "$LAB" && "$NODE" bench/ssr-writer-variants.ts | sed 's/^/node  /')
} | tee "$LAB/results/bench.txt"
