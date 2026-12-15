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

## Developer tooling

`canoa fix [files...]` now applies safe fixes from steps 1 to 3, in memory between
checks, with the conflict ordering and 16-round limit of CD-tsforms-8. It supports
both source extensions, root-package selection, JSON diagnostics and timings.
Writes use a temporary file and rename, preserve permissions, and refuse stale
or nonregular source files. Parser edit and label file ids are bound when the
build publishes diagnostics, keeping cached syntax independent of file identity.

`canoa_fmt` and `canoa fmt [--check] [files...]` implement canonical formatting
from the lossless syntax tree: 100 scalar columns, two-space indentation,
width-sensitive groups, lists and argument hugging, binary/conditional/member
chains, comment attachment, semicolon removal, and preserved opaque target text.
Formatting uses cached syntax without type checking. Invalid UTF-8 and syntax
failures produce diagnostics and leave the affected file unchanged. Check mode
writes no files and exits with 1 for changes; JSON and timing output are supported.

The 52 golden cases required by testing section 3.5 are in `tests/format/`.
Additional checks cover the grammar chapter's canonical sample, long expressions,
Unicode widths, raw CRLF bytes, comments beside commas, syntax errors and CLI
read-only behavior. All 167 currently valid source files in `tests/` and `examples/`
keep their significant tokens and tree shape and format idempotently.

`canoa init [--ext cn|canoa]` detects Cargo, SwiftPM, Gradle JVM/Android, Vite
and Node by the fixed precedence of CD-cli-23. It creates missing setup files
without overwriting an existing path, uses explicit source folders, selects
Swift library targets and Kotlin package names, and prints integration snippets.
TypeScript solution configs are selected with include/files/exclude wildcard
rules; JSONC and trailing commas in host TypeScript configs are accepted. The
configuration is written after the source and hooks. JSON and timings work as
for the other commands, and setup starts no build or package manager.

The canonical starter files intentionally follow the later language specification:
arrays and test blocks are not implemented in M1. Vite also needs the pending
plugin. `ci/test_init.py` instead proves the generated Cargo hook with M1 scalar
source: offline debug, unchanged debug and release builds pass with warnings
as errors and separate output folders. SwiftPM and Gradle snippets are covered
by setup tests; their real native integration is still part of the M4 gate.

`canoa watch` now shares the one-shot build path and retains a mutable workspace
between rounds. The host registers nonrecursive watches on each selected folder,
adds new source subfolders, skips ignored and linked subfolders, deduplicates
paths and waits for 30 ms of quiet. Lost events trigger a complete source rescan.
Equal input bytes preserve slots and skip builds. Source and manifest changes,
deletions, moved directories, missing sources and changed source roots recover
without restarting the process. Output files do not trigger build loops. Human
rounds have local timestamps; JSON rounds end in a watch summary. Ctrl-C requests
a graceful stop after the active round and returns 130; compiler-internal errors
stop with 3. No native build tool runs.

`ci/test_watch.py` passed on Linux with actual filesystem events: atomic saves,
errors and repairs, source additions/removals, new and recreated folders, ignored
folders, source-root changes, JSON/timing output, human summaries and SIGINT.
Portable unit checks also cover lost/pathless events and directory selection.
The Linux workflow now runs both watch and Cargo-setup smoke scripts after the
workspace tests; this workflow change has not run remotely.
The API records, mirror and TypeScript stage are not yet part of the existing
build pipeline, so the full watch gate is still pending, with the other M4/M5 work.

Watch uses the prescribed notify 9.0.0. The host uses ctrlc 3.5.4 for safe
Ctrl-C handling and chrono 0.4.46 for local timestamps.
TOOL4 lists neither lifecycle dependency. Their addition is recorded here as a
specification gap pending a dependency-policy update.
`deps.txt` now includes every locked transitive package for this feature.

These are early M3/M4 tools, not a claim that their gates are complete. The commands
`test`, `run`/`sync`, `new`, native compiler diagnostic mapping,
npm distribution and semantic editor/LSP support remain pending. The editor extensions provide
syntax support only. The README documents the implemented setup, format, fix and watch commands.

Local validation of this change: 449 workspace tests passed, with the native
self-test still ignored by default; workspace Clippy passed with warnings denied.
The new checks cover nested rounds, repeat-run stability, selected files, JSON
output, unsafe suggestions, conflicting edits, UTF-8 boundaries and guarded writes.

## Diagnostic coverage and gate blockers

Fixed test 8 of testing section 3.4 requires a case and error page for every
noninternal code. The table has 349 codes, including three internal exemptions.
86 of the 346 required codes now have passing check cases and substantive pages
in website/errors/. The other 260 lack both. The deterministic coverage checker
reports this gap and fails its strict check; audit mode never claims a passed gate.

The complete corpus and successful cross-host CI remain required. The current
walking-skeleton tests do not claim later features implemented. Current per-code task ownership, 87 passing check results and scalar-batch
evidence are in [tests/diagnostics/](tests/diagnostics/README.md). The earlier
handoff diagnostic coverage report preserves the prior baseline.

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
