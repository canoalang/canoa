#!/bin/sh
set -eu
step=${1:-m1}
case "$step" in m1) ;; *) echo "gate $step is not implemented yet"; exit 0;; esac
mode=${2:-}
case "$mode" in
  ''|--fail-on-test-error) ;;
  *) echo 'usage: ci/gate.sh m1 [--fail-on-test-error]' >&2; exit 2 ;;
esac
status=0
execution_failed() {
  # The milestone remains advisory until met; CI can still reject regressions in existing tests.
  if [ "$mode" = --fail-on-test-error ]; then exit "$1"; fi
  status=$1
}
run_gate() {
  target/release/canoa_conformance --list tests/gates/m1.txt --mode normal --kotlin-lib "$(pwd)/target/ci/kotlin/kotlinc/lib"
}
cargo build --release -p canoa_conformance || execution_failed "$?"
# The first run warms native caches; TEST11 measures the second run.
run_gate || execution_failed "$?"
start=$(date +%s)
run_gate || execution_failed "$?"
end=$(date +%s)
elapsed=$((end - start))
echo "m1 warm suite: $elapsed seconds"
python3 -B -m unittest discover -s ci -p test_diagnostic_coverage.py || execution_failed "$?"
report=target/conformance/check-report.json
rm -f "$report" || execution_failed "$?"
target/release/canoa_conformance check --mode normal --json "$report" || execution_failed "$?"
# Exit 3 denotes verified audit inputs with an incomplete inventory, not an execution error.
audit_status=0
python3 ci/diagnostic-coverage.py --results "$report" --json target/conformance/diagnostic-coverage.json || audit_status=$?
case "$audit_status" in
  0) ;;
  3) status=1 ;;
  *) execution_failed "$audit_status" ;;
esac
if [ "$elapsed" -ge 60 ]; then status=1; fi
met_status=0
grep -qx "$step" tests/gates/met.txt || met_status=$?
case "$met_status" in
  0) exit "$status" ;;
  1) ;;
  *) execution_failed "$met_status" ;;
esac
echo "$step is not yet in tests/gates/met.txt (result $status)"
