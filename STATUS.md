# Implementation status

Updated 2026-12-13.

## R5 specification

Complete: all 47 chapter batches and 27 index items are applied. The index matches
920 chapter decisions in 20 chapter tables. The link check has only the two known
false positives. The 113 issues without rulings remain undecided.

## M1 local implementation and validation

The scalar pipeline, four emitters/runtimes, check/build commands, project model,
JSON diagnostics and runner work together. Lowering retains arithmetic checks and
uses plain forms. M2 has not started; the gate is not marked met.

The latest Linux validation passed:

- `cargo build --workspace`.
- `cargo test --workspace`: 364 tests, zero failures, one native self-test ignored
  by default. Its earlier explicit run passed 168 native executions.
- `cargo clippy --workspace --all-targets -- -D warnings`.
- `cargo fmt --all -- --check` and `git diff --check`.
- Eight offline Python checks of the Swift installer and diagnostic inventory.
- The required 13 run cases and five check cases on four targets: 12.09 seconds
  with the native work folder reused, below the 60-second gate budget.
- The expanded 21 run cases and 51 check cases: 129 native executions, all passing
  in 13.34 seconds. The 1,000 floats match on all targets and on Node/Bun.
- Fixed checks 4, 5 and 7: 1,520 byte/token mutants of 76 source files with seed 1,
  no panic/internal diagnostic; deterministic diagnostics and output for the 21
  run cases with one/all threads and forward/reverse installation order; plain
  IR and legalized IR validation on all four targets.

The new coverage found and fixed missing reserved-prefix diagnostics, unused
private declaration/import warnings, invalid-number cascades, for-head recovery,
unused-local native warnings, and temporary numbering after lazy expressions.
Unused cleanup preserves calls and trapping operations. Removed local table
entries remain valid after legalization as the specification requires.

## CI and portability

The baseline commit's [CI run](https://github.com/canoalang/canoa/actions/runs/49125672272)
failed. Linux/macOS stopped in the old Swift action's version check; Windows
stopped at a CLI snapshot of native paths.

Local patches replace the Linux installer with Swiftly, select an installed
Xcode with exactly Swift 6.4.2 and the Apple SDK on macOS, and test both branches
offline. Missing pinned tools still fail. Path tests now compare native paths.
Git text attributes retain LF source/golden bytes: an isolated autocrlf checkout
preserved seven representative files exactly and passed the real comparator.

The modified workflow has not run remotely. Actual Xcode/Apple SDK selection and
Windows execution must still be verified on their hosts. No commit or push was
made in this continuation.

## Diagnostic coverage and gate blockers

Fixed test 8 of testing section 3.4 requires a case and error page for every
noninternal code. The table has 349 codes, including three internal exemptions.
50 of the 346 required codes now have passing check cases and substantive pages
in website/errors/. The other 296 lack both. The deterministic coverage checker
reports this gap and fails its strict check; audit mode never claims a passed gate.

The complete corpus and successful cross-host CI remain required. The current
walking-skeleton tests do not claim later features implemented. Full category
counts and execution evidence are in the handoff diagnostic coverage report.

## Specification conflicts and limits

- `export-needs-type` (CN2209) is listed as step 2, but TYP8 makes Summary
  syntax-only and resolve receives no bodies. Equal summaries can require
  different inferred fixes. The useful step-3 fix remains; the report records
  exact examples and authority references. No new ruling was invented.
- CN2699 temporarily reports parsed constructs outside M1; the normative table
  has no diagnostic for this transition.
- Cross-module lowering needs source/module lookup and original import paths
  beyond the listed shared records.
- SourceInfo has line starts without byte length, so validation cannot check
  the final-line upper bound.
- Snapshot.project_diagnostics exposes project failures before compiler stages.
- Native ecosystem source-folder defaults are not discovered; M1 uses src.
- CLI emit timings measure a cumulative build request, not each internal stage.
- TypeScript equality needs widening for some literal types; boolean ordering
  uses numeric conversion because the target table has no form. Swift needs bit
  patterns for some subnormal literals and String(Bool) for constant bool text.

M2–M7 remain pending. Evidence and exact commands are in handoff/m1-integration.json,
handoff/m1-ci-progress.json, handoff/m1-diagnostic-coverage.json and the per-area
reports in the containing workspace.
