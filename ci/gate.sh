#!/bin/sh
set -eu
step=${1:-m1}
case "$step" in m1) ;; *) echo "gate $step is not implemented yet"; exit 0;; esac
status=0
cargo build --release -p canoa_conformance || status=$?
run_gate() {
  target/release/canoa_conformance --list tests/gates/m1.txt --mode normal --kotlin-lib "$(pwd)/target/ci/kotlin/kotlinc/lib"
}
# The first run warms native caches; TEST11 measures the second run.
run_gate || status=$?
start=$(date +%s)
run_gate || status=$?
end=$(date +%s)
elapsed=$((end - start))
echo "m1 warm suite: $elapsed seconds"
if [ "$elapsed" -ge 60 ]; then status=1; fi
if grep -qx "$step" tests/gates/met.txt; then exit "$status"; fi
echo "$step is not yet in tests/gates/met.txt (result $status)"
