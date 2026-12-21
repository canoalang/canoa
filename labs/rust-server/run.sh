#!/usr/bin/env bash
# Lab L3: builds both servers and the load tool in release mode, then runs the check, the comparison and the trap check.
#   CANOA_BINARY=<compiler> labs/rust-server/run.sh [--seconds N] [--pairs N] [--connections N]
# CPUS_SERVER and CPUS_CLIENT (lists of `taskset`, for example 2 and 4-7) pin the servers and the load tool.
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
: "${CANOA_BINARY:?set CANOA_BINARY to the compiler}"
export CANOA_BINARY=$(realpath "$CANOA_BINARY")
unset CARGO_TARGET_DIR

(cd "$lab/../../examples/api" && cargo build --release)
(cd "$lab/trap" && cargo build --release)
(cd "$lab" && cargo build --release --locked --bins && cargo test --release --locked)

pin() { if [ -n "${CPUS_CLIENT:-}" ]; then taskset -c "$CPUS_CLIENT" "$@"; else "$@"; fi; }
{
  echo "# $(date -u +%FT%TZ) $(uname -srm), $(nproc) cores"
  cargo --version; rustc --version
  grep -A1 -E '^name = "(tokio|hyper|hyper-util|http-body-util)"$' "$lab/Cargo.lock" | grep -v '^--' | paste - - | sed 's/name = //; s/version = //'
  echo "CPUS_SERVER=${CPUS_SERVER:-} CPUS_CLIENT=${CPUS_CLIENT:-}"
  echo
  echo "## trap"
  pin "$lab/target/release/lab" trap "$lab/trap/target/release/trap"
  echo
  echo "## compare"
  pin "$lab/target/release/lab" compare "$lab/target/release/handler" "$lab/../../examples/api/target/release/api" "$@"
} | tee "$lab/results/run.txt"
