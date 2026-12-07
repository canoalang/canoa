#!/usr/bin/env bash
# Builds and runs the eight programs (and their refined forms) on Rust and TypeScript and compares
# with the expected output.
# Build output goes outside the repository.
#   tools/run-all.sh [filter]
set -u
LAB="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${CANOA_LAB_BUILD:-/tmp/claude-1000/s/205265643731/scratchpad/labs-build/ownership-model}"
NODE="${NODE:-$HOME/.local/share/fnm/node-versions/v26.14.0/installation/bin/node}"
mkdir -p "$OUT/bin"
fail=0
for src in "$LAB"/programs/*${1:-}*.canoa; do
  name="$(basename "$src" .canoa)"
  exp="$LAB/programs/$name.expected.txt"
  crate="p$(echo "$name" | tr -c 'a-zA-Z0-9\n' '_')"
  if rustc --edition 2024 -O -D warnings --crate-name "$crate" "$LAB/rust/$name.rs" -o "$OUT/bin/$name" 2> "$OUT/$name.rustc.txt"; then
    if "$OUT/bin/$name" | diff -q - "$exp" > /dev/null; then echo "ok    rust  $name"; else echo "DIFF  rust  $name"; fail=1; fi
  else
    echo "FAIL  rustc $name (see $OUT/$name.rustc.txt)"; fail=1
  fi
  if bun run "$LAB/ts/$name.ts" | diff -q - "$exp" > /dev/null; then echo "ok    bun   $name"; else echo "DIFF  bun   $name"; fail=1; fi
  if "$NODE" "$LAB/ts/$name.ts" | diff -q - "$exp" > /dev/null; then echo "ok    node  $name"; else echo "DIFF  node  $name"; fail=1; fi
done
# The programs printed again with the refined rules (README, section 2).
for src in "$LAB"/refined/rust/*${1:-}*.rs; do
  name="$(basename "$src" .rs)"
  exp="$LAB/programs/$name.expected.txt"
  crate="r$(echo "$name" | tr -c 'a-zA-Z0-9\n' '_')"
  if rustc --edition 2024 -O -D warnings --crate-name "$crate" "$src" -o "$OUT/bin/refined-$name" 2> "$OUT/refined-$name.rustc.txt"; then
    if "$OUT/bin/refined-$name" | diff -q - "$exp" > /dev/null; then echo "ok    rust  refined $name"; else echo "DIFF  rust  refined $name"; fail=1; fi
  else
    echo "FAIL  rustc refined $name (see $OUT/refined-$name.rustc.txt)"; fail=1
  fi
done
for src in "$LAB"/refined/ts/*${1:-}*.ts; do
  name="$(basename "$src" .ts)"
  exp="$LAB/programs/$name.expected.txt"
  if bun run "$src" | diff -q - "$exp" > /dev/null; then echo "ok    bun   refined $name"; else echo "DIFF  bun   refined $name"; fail=1; fi
  if "$NODE" "$src" | diff -q - "$exp" > /dev/null; then echo "ok    node  refined $name"; else echo "DIFF  node  refined $name"; fail=1; fi
done
if (cd "$LAB/ts" && deno check --config deno.json ./*.ts ../refined/ts/*.ts ../counter/*.ts ../bench/*.ts ../tools/*.ts > "$OUT/deno-check.txt" 2>&1); then echo "ok    deno check (strict, TGT2 flags)"; else echo "FAIL  deno check (see $OUT/deno-check.txt)"; fail=1; fi
exit $fail
