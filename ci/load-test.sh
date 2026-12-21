#!/usr/bin/env bash
# The load test of spec/toolchain/testing.md, section 13 (ROAD, the gates of L3 and M5); the job `bench` runs it on
# `canoa-bench`. api/ against the hand-written hyper handler of lab L3, both built with `cargo build --release` and
# the profile of TGT6 in their manifests.
#   CANOA_BINARY=<compiler> ci/load-test.sh
# `lab compare` is the load tool of L3 with the connections and the run length of its written result
# (labs/rust-server/README.md): it checks one request of each kind on both servers, runs eleven pairs of runs for each
# kind and drops the first pair. A request with no answer or another status ends it with an error.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
CANOA_BINARY=$(realpath "${CANOA_BINARY:-$root/target/release/canoa}")
export CANOA_BINARY
unset CARGO_TARGET_DIR
lab=$root/labs/rust-server

(cd "$root/examples/api" && cargo build --release)
(cd "$lab" && cargo build --release --locked --bins)

status=0
"$lab/target/release/lab" compare "$lab/target/release/handler" "$root/examples/api/target/release/api" 2>&1 |
  tee "$lab/target/load-test.txt" || status=$?
problems=()
if [ "$status" != 0 ]; then
  problems+=("the comparison ended with $status")
else
  # A result line: the kind, the two medians, the two ranges and the ratio median(handler) / median(api).
  for kind in page list summary; do
    ratio=$(awk -v kind="$kind" '$1 == kind && NF == 6 { print $6 }' "$lab/target/load-test.txt")
    if [ -z "$ratio" ]; then
      problems+=("no result for $kind")
    elif awk -v ratio="$ratio" 'BEGIN { exit !(ratio > 1.2) }'; then
      problems+=("$kind: the handler is $ratio times api/, above 1.2")
    fi
  done
fi

if [ ${#problems[@]} = 0 ]; then
  echo "load test: every kind is within 1.2"
  exit 0
fi
printf 'load test: %s\n' "${problems[@]}"
# Before the change that adds m5 to the gates that are met, the step prints its result and passes (CD-testing-48).
if grep -qx m5 "$root/tests/gates/met.txt"; then exit 1; fi
echo "load test: m5 is not in tests/gates/met.txt, so the step passes (CD-testing-48)"
