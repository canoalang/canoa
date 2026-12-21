#!/bin/sh
set -eu
step=${1:-m1}
case "$step" in
  m1) ;;
  m2|m3|m4|m5|m6) exec python3 ci/gate_steps.py "$@" ;;
  *) echo 'usage: ci/gate.sh m1 [--fail-on-test-error] | ci/gate.sh m2|m3|m4|m5|m6 [item...]' >&2; exit 2 ;;
esac
mode=${2:-}
case "$mode" in
  ''|--fail-on-test-error) ;;
  *) echo 'usage: ci/gate.sh m1 [--fail-on-test-error]' >&2; exit 2 ;;
esac
status=0
gate_started=$(python3 -c 'import time; print(time.monotonic())')
execution_failed() {
  # Existing executable regressions block CI even while the milestone is incomplete.
  if [ "$mode" = --fail-on-test-error ]; then exit "$1"; fi
  status=$1
}
record() { python3 ci/record.py "$@"; }
evidence=target/ci-evidence
mkdir -p "$evidence"
# An unattempted stage must never inherit evidence from an earlier invocation.
for stage in conformance-build m1-cold m1-warm l5-cold l5-warm gate-unit gate-steps checks coverage; do
  rm -f "$evidence/$stage.stdout" "$evidence/$stage.stderr" \
    "$evidence/$stage.metadata.json" "$evidence/$stage.report.json"
done
rm -f "$evidence/gate-result.json"
run_gate() {
  stage=$1
  record "$stage" --report "$evidence/$stage.report.json" -- \
    target/release/canoa_conformance --list tests/gates/m1.txt --mode normal \
    --kotlin-lib "$(pwd)/target/ci/kotlin/kotlinc/lib" --work-dir target/conformance/m1 \
    --json "$evidence/$stage.report.json"
}
run_l5() {
  stage=$1
  record "$stage" --l5 --report "$evidence/$stage.report.json" -- \
    target/release/canoa_conformance --list tests/gates/l5.txt --mode normal \
    --kotlin-lib "$(pwd)/target/ci/kotlin/kotlinc/lib" --work-dir target/conformance/l5 \
    --json "$evidence/$stage.report.json"
}
record conformance-build -- cargo build --release -p canoa_conformance -p canoa_cli || execution_failed "$?"
run_gate m1-cold || execution_failed "$?"
start=$(date +%s)
run_gate m1-warm || execution_failed "$?"
end=$(date +%s)
elapsed=$((end - start))
echo "m1 warm suite: $elapsed seconds"
run_l5 l5-cold || execution_failed "$?"
start=$(date +%s)
run_l5 l5-warm || execution_failed "$?"
end=$(date +%s)
l5_elapsed=$((end - start))
echo "l5 warm suite: $l5_elapsed seconds"
record gate-unit -- python3 -B -m unittest discover -s ci -p test_diagnostic_coverage.py || execution_failed "$?"
record gate-steps -- python3 -B -m unittest discover -s ci -p test_gate_steps.py || execution_failed "$?"
record checks --report "$evidence/checks.report.json" -- \
  target/release/canoa_conformance check --mode normal --kotlin-lib "$(pwd)/target/ci/kotlin/kotlinc/lib" \
    --json "$evidence/checks.report.json" || execution_failed "$?"
audit_status=0
record coverage --report "$evidence/coverage.report.json" -- \
  python3 ci/diagnostic-coverage.py --results "$evidence/checks.report.json" \
  --json "$evidence/coverage.report.json" || audit_status=$?
case "$audit_status" in
  0) ;;
  3) status=1 ;; # Valid audit inputs, incomplete coverage. This is never a passed gate.
  *) execution_failed "$audit_status" ;;
esac
if [ "$elapsed" -ge 60 ] || [ "$l5_elapsed" -ge 60 ]; then status=1; fi
met_status=0
grep -qx "$step" tests/gates/met.txt || met_status=$?
case "$met_status" in
  0) gate_exit=$status ;;
  1) gate_exit=0 ;;
  *) execution_failed "$met_status"; gate_exit=$status ;;
esac
python3 - "$status" "$gate_exit" "$met_status" "$elapsed" "$l5_elapsed" "$gate_started" <<'PY'
import json
from pathlib import Path
import sys
import time
folder = Path('target/ci-evidence')
m1 = json.loads((folder / 'm1-warm.metadata.json').read_text())
l5 = json.loads((folder / 'l5-warm.metadata.json').read_text())
coverage = json.loads((folder / 'coverage.metadata.json').read_text())
result = dict(sha=m1['sha'], milestone='m1', result=int(sys.argv[1]), exit=int(sys.argv[2]),
              met=sys.argv[3] == '0', measuredWarmSeconds=dict(m1=int(sys.argv[4]), l5=int(sys.argv[5])),
              elapsedSeconds=round(time.monotonic() - float(sys.argv[6]), 6),
              casePaths=dict(m1=m1['casePaths'], l5=l5['casePaths']),
              variants=sorted(set(m1['variants'] + l5['variants'])),
              coverageExit=coverage['exit'], coverage=coverage.get('summary'))
(folder / 'gate-result.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
PY
if [ "$met_status" != 0 ]; then echo "$step is not yet in tests/gates/met.txt (result $status)"; fi
exit "$gate_exit"
