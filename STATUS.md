# Implementation status

Updated 2026-12-13.

## R5 specification

Complete: all 47 chapter batches and 27 index items are applied. The index matches
920 chapter decisions in 20 chapter tables. The link check reports only the two
known false positives. The 113 issues without rulings remain undecided.

## M1

The source pipeline now checks, lowers, legalizes and emits the M1 language for
TypeScript, Rust, Swift and Kotlin. The command-line check/build path, project
model, output ownership checks, JSON diagnostics and conformance runner are
integrated. M1 uses plain forms and retains arithmetic overflow checks.

The required local Linux suite passed: 13 run cases and five check cases across
all four targets, including identical output for 1,000 floats. The suite tests
two TypeScript versions, Rust 1.98 and stable, two Swift isolation settings and
Kotlin/JVM21. The required gate took 10.03 s cold and 6.73 s warm. The expanded suite of
20 run cases and nine check cases also passed in 10.90 s from a fresh work folder.
Both are below the 60 s limit. The runner self-test passed 168 native executions.

The gate is not marked met. Linux/macOS/Windows CI definitions exist, but this
session has not executed the remote jobs. TEST8 also requires a check case and
an error page for every non-internal diagnostic; that complete corpus is absent.
M2 has not started because ROAD requires the M1 gate first.

## Validation and remaining M1 details

- `cargo build --workspace` passed.
- `cargo test --workspace` passed: 347 tests, zero failures and one native
  self-test ignored by default (executed separately).
- `cargo clippy --workspace --all-targets -- -D warnings` passed.
- `cargo fmt --all -- --check` and `git diff --check` passed.
- The CLI smoke check/build passed for four targets and a named `.canoa` import;
  all 15 output headers, manifest owners and hashes were verified.
- The full diagnostic audit remains incomplete: private top-level/import unused
  warnings are absent. `export-needs-type` currently runs in step 3 rather than
  the specified step 2, to supply its inferred-type fix.
- CLI emit timings cover a cumulative build request because the pure API has
  no individual internal-stage clocks.

## Remaining scope

M2–M7 remain pending. Public API recording, target-tool error mapping, foreign
interop, ownership optimization, watcher, language server, editor extensions and
release packaging belong to those steps. They are not claimed as implemented.

## Specification gaps recorded during M1

- CN2699 temporarily reports parsed constructs outside M1; the normative table
  has no diagnostic for this transition.
- Cross-module lowering needs source/module lookup in Signatures and original
  source paths on imports.
- SourceInfo stores line starts without byte length; IR validation cannot check
  the final-line upper bound.
- The command-line client needs access to project-model diagnostics before
  compiler stages, supplied through Snapshot.project_diagnostics.
- Native ecosystem source-folder defaults are not discovered yet; M1 uses src.
- TypeScript equality sometimes needs an erasable type widening to avoid a
  native literal-narrowing warning; boolean ordering uses numeric conversion
  because the target table gives no form.
- Swift needs bit-pattern forms for some subnormal floats and String(Bool) for
  constant boolean text under warnings-as-errors.

Detailed evidence and per-area limitations are in the handoff progress reports
in the containing workspace. No commit, push or pull request was made.
