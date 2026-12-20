# Implementation status

## Current local tooling audit (2026-12-17)

The sections below preserve historical milestone evidence. The current local
[production audit](docs/implementation/production-audit.md) supersedes their
old feature and test counts. The current compiler includes records, arrays, optionals, raw/payload enums,
generic functions, records and enums, generic Display, distinct character values,
typed pure local lambdas, private scalar module variables
and scalar public native functions. Recorded APIs and `sync`
share native signature generation with editor hovers. `canoa run` now builds and
executes a native scratch host on each target, with program arguments and status.
Synchronous `canoa test` runs private test blocks with assertion continuation,
trap restarts, shared state within a process, exact cross-target comparisons and
JSON results. `canoa new` generates all six canonical templates offline; Swift,
Kotlin and library starters pass their native tests. Swift/Kotlin host build,
test, release entries and Unicode arguments pass in both source extensions.
Web/API template language gates, async tests and the wider release work remain.

Canonical Result supports synchronous same-error propagation, void success, and `Result.ok()`/`Result.err()` across all four targets in all three checking modes.
Opaque Error construction, read-only properties, equality/display, and closed
primitive or aggregate error conversion pass strict native probes on all four
targets. Generic error conversion, `Result.map`/`mapErr`, callbacks and native/JSON boundaries remain gated.
Rust borrowed-string argument and escaping getter materialization retain documented linear costs, and full production qualification remains open
in the audit. Also added the C11 `import-alias-shadow` regression (passing TS/Rust/Kotlin, Swift skipped under `MOD5`), fixed Kotlin single-overload linear indexing (`cnIdx`), and fixed Rust `generic_argument` plain tuple/shape view borrowing (`enum-values` passing all 3 modes).
Upstream `kotlinc 2.4.10` exhibits exponential `O(2^depth)` K2 `AbstractTypeChecker` type-check time on nested mutable containers. `conformance/run/types/generic-display-depth` therefore nests `16` layers, which runs on all four targets; a unit test of `canoa_lower` keeps the check of `32` layers in Canoa itself.

Semantic editor tooling is now implemented in `canoa_ide` and `canoa_lsp`, exposed
through `canoa lsp` and `canoa lsp --stdio`. VS Code and Zed packages now launch
the server; suggestions use compiler types and unsaved buffers. See
[the editor guide](editors/README.md) for installation and verification details.
Full LSP/editor milestone acceptance remains open.

Twelve [runnable example projects](examples/README.md) execute across all four native targets. The [local npm launcher](npm/README.md) passes offline tarball
installation and failure-path checks. It provides Vite/Bun clients for the build
service and remains private; six-platform release distribution is outstanding.

One hundred eighteen diagnostic pages include 236 executable bad/corrected examples,
checked by `python3 -B ci/test_error_examples.py target/release/canoa`.
Documented codes now total 243 pages, and 241 of 346 required codes have passing diagnostic cases;
105 cases and 103 pages remain open for unimplemented M2–M5 features.
No new Canoa milestone is marked met (`M2-09` stays met in `canoa`; `CRM-01` pre-migration capture is now complete in `canoa-crm`).

M1 baseline audited at revision `4c36a1d17007f0713644e14d495a44f356f9f057`.

## R5 specification

Complete: all 47 chapter batches and 27 index items are applied. The index matches
920 chapter decisions in 20 chapter tables. The link check has only the two known
false positives. The 113 issues without rulings remain undecided.

## M1 local implementation and validation

The scalar pipeline, four emitters/runtimes, check/build commands, project model,
JSON diagnostics and runner work together. Lowering retains arithmetic checks and
uses plain forms. The historical M1 gate is not marked met.

The [M1-01 baseline audit](tests/README.md#m1-01-baseline-audit) replaces the
historical counts with evidence for the audited revision:

- 450 workspace tests passed on Linux and macOS; Windows passed 449. Each host
  ignored the native self-test by default; its explicit local run passed 168
  native executions. Formatting, strict Clippy and the CLI build passed locally.
- The gate list has 13 run cases, including the 1,000-float table, and five check
  cases. All pass on four targets on Linux/macOS and on ts/rust on Windows.
- The full implemented suite has 22 run cases and 87 check cases: 135 native
  executions passed on Linux. This is the implemented corpus, not the full
  language corpus scheduled by ROAD.
- In a fresh native work folder the local gate took 9.83 seconds; the same folder
  reused took 6.39 seconds. CI warmed-gate times were 12 seconds on Linux and
  14 seconds on macOS. Global dependency caches were retained.
- Fixed checks 4, 5 and 7 passed: 4,400 mutants of 220 source files with seed 1;
  deterministic diagnostics/output across threads and installation order for all
  22 run cases; plain and legalized IR validation on every target.

The audit found missing evidence for corpus-wide fixed checks 1 and 2 and for
L5's 20 distinct corpus programs. The runner self-test repeats two handmade
programs into 20 namespaces. Its success establishes runner behavior. Fixed test
8 also remains incomplete: 260 codes lack cases and pages. met.txt remains empty.

## Shared records (M2-06)

Private and exported nongeneric records now compile across all four targets,
including inferred and written inline record types. Field identities survive
imports, nested projections and stores. Conservative copies isolate mutations;
spreads and defaults retain their evaluation order, including trapping values.
Recursive layouts and native field-name escaping have executable fixtures.

`tests/gates/records.txt` selects seven native programs and seven diagnostic
fixtures. CI runs the programs in all three available modes on Linux/macOS and
on the supported Windows targets. Diagnostics cover record fields, nominality,
field order and spreads; inferred-record fixes edit the original literal.

Optional fields, generic source declarations and native public APIs remain with
M2-07, M2-10 and M4-02. The existing scalar import-shadowing defect is recorded
in [C11](tests/diagnostics/conflicts/README.md#c11--imported-aliases-lose-their-binding-in-native-output)
for M4-02. These feature checks do not mark the full M2 milestone met.

## CI and portability

The historical [failed CI run](https://github.com/canoalang/canoa/actions/runs/49125672272)
was superseded by a [passing three-host run](https://github.com/canoalang/canoa/actions/runs/49452466555)
whose complete source tree equals this audit's revision. Linux/macOS exercised
all four native targets; Windows exercised the prescribed ts/rust subset. The
macOS run selected Apple Swift 6.4.2 and its SDK, and Windows path tests ran on
Windows. Installer, guarded-download, native-byte, watch and setup checks ran in
their configured jobs.

At the audited revision, the macOS workflow label was xcode-27 while testing
section 14.1 named macos-15. M1-06 addresses that image drift, corpus-wide fixed
checks, the distinct-program L5 lab, core Wasm validation and durable CI
artifacts; its evidence procedure is linked below. Executable
regressions are blocking. The gate script still exits 0 with an incomplete-result
message while m1 is absent from met.txt; a green workflow is not a met M1 gate.
Exact commands, exits, variants and timing evidence are in
[tests/m1-baseline.json](tests/m1-baseline.json) and the linked CI jobs.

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
read-only behavior. The corpus check covers syntactically valid source files in `tests/` and `examples/`,
keeping their significant tokens and tree shape and formatting idempotently.
Syntax-error and malformed-byte fixtures have separate diagnostic tests.

`canoa init [--ext cn|canoa]` detects Cargo, SwiftPM, Gradle JVM/Android, Vite
and Node by the fixed precedence of CD-cli-23. It creates missing setup files
without overwriting an existing path, uses explicit source folders, selects
Swift library targets and Kotlin package names, and prints integration snippets.
TypeScript solution configs are selected with include/files/exclude wildcard
rules; JSONC and trailing commas in host TypeScript configs are accepted. The
configuration is written after the source and hooks. JSON and timings work as
for the other commands, and setup starts no build or package manager.

Init now creates the canonical starter modules, including command-line array
arguments, a public native greeting and a test block. `ci/test_init.py` checks
untouched Node/Cargo sources in both extensions, runs their generated greeting
tests and native public functions, verifies default/Unicode arguments, and checks
byte preservation and repeated init. The Cargo hook also passes offline debug,
unchanged debug and release builds with warnings as errors and separate output
folders. Vite integration and the full new-project/template matrix remain part
of the M4 gate.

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
workspace tests; both checks passed in the linked Linux CI run.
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

The current audit passed 450 local workspace tests, with the native self-test
ignored by default and also run explicitly. Workspace Clippy passed with warnings denied.
The new checks cover nested rounds, repeat-run stability, selected files, JSON
output, unsafe suggestions, conflicting edits, UTF-8 boundaries and guarded writes.

## Diagnostic coverage and gate blockers

Fixed test 8 of testing section 3.4 requires a case and error page for every
noninternal code. The table has 349 codes, including three internal exemptions.
86 of the 346 required codes now have passing check cases and substantive pages
in website/errors/. The other 260 lack both. The deterministic coverage checker
reports this gap and fails its strict check; audit mode never claims a passed gate.

The complete diagnostic corpus and remaining fixed checks are still required.
Walking-skeleton tests do not claim later features implemented. Per-code task
ownership, 87 passing check results and scalar-batch
evidence are in [tests/diagnostics/](tests/diagnostics/README.md). The earlier
handoff diagnostic coverage report preserves the prior baseline.

## Specification conflicts and limits

The [M1-05 conflict audit](tests/diagnostics/conflicts/README.md) records exact
clauses, minimal examples, current behavior, alternatives, recommendations and
resolution owners at revision 36f1d84. Its collector reproduces equal summaries
with different CN2209 fixes, CN2699 on a valid later-feature array type, failed
untouched starters for both extensions, and the cumulative emit timing label.

Open items are the CN2209 stage/fix contract, transitional CN2699 status, missing
source-length and imported-path contracts, ambiguous ecosystem-default discovery,
phase timing, host lifecycle dependency policy, native spelling exceptions,
starter compatibility and the all-code M1 gate. Recommendations remain proposals.
Project-model diagnostics before compiler stages are already permitted by TOOL2;
that earlier conflict classification was stale. The explicitly approved L5
selection and macOS host transition are implemented by M1-06, with regressions
linked in the audit. No other rule, dependency permission or gate is changed.

M2–M7 remain pending. Earlier handoff/*.json reports named here are not tracked
in this checkout; the conflict audit does not rely on them to close an item.
Current evidence is in tests/diagnostics/, tests/m1-baseline.json and linked CI
artifacts. Missing diagnostic coverage continues to be reported independently
from passing executable checks.

## M1-06 CI evidence

CI records command evidence, validates a distinct 20-program current-corpus L5
selection, runs corpus-wide parser properties and builds the core for Wasm with
minimum Rust. Local checks passed 451 workspace tests and both four-target native
batches; strict coverage remains incomplete at 86/346. See
[the evidence procedure](tests/README.md#m1-06-ci-evidence). The approved host transition
updates CD-testing-47 to xcode-27, retaining Swift 6.4.2 and the Apple SDK.
Each host uploads reports with the actual source SHA, variants and elapsed
time, including on failure. The
[implementation PR](https://github.com/canoalang/canoa/pull/15) links hosted runs.
No milestone is newly marked met.
