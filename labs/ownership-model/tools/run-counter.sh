#!/usr/bin/env bash
# Compiles and runs the Rust counter-examples. Prints one line for each: the rustc error codes,
# or the output, or the panic. Build output goes outside the repository.
set -u
LAB="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${CANOA_LAB_BUILD:-/tmp/claude-1000/s/205265643731/scratchpad/labs-build/ownership-model}/counter"
mkdir -p "$OUT"
for src in "$LAB"/counter/rust/*.rs; do
  name="$(basename "$src" .rs)"
  if rustc --edition 2024 -O -A warnings --crate-name "$name" "$src" -o "$OUT/$name" 2> "$OUT/$name.err"; then
    res="$("$OUT/$name" 2> "$OUT/$name.run.err")"; code=$?
    if [ $code -eq 0 ]; then echo "$name: compiles; prints: $(echo "$res" | tr '\n' ';')"
    else echo "$name: compiles; prints: $(echo "$res" | tr '\n' ';') then exit $code, panic: $(grep -A1 -m1 'panicked at' "$OUT/$name.run.err" | tail -1)"; fi
  else
    echo "$name: rustc rejects: $(grep -o 'error\[E[0-9]*\][^$]*' "$OUT/$name.err" | sort -u | tr '\n' ';' | cut -c1-230)$(grep -m1 '^error: ' "$OUT/$name.err" | grep -v 'aborting' | cut -c1-160)"
  fi
done
