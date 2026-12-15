# Diagnostic coverage

Fixed test 8 in `spec/toolchain/testing.md`, section 3.4, requires every non-internal
code in `CODES` to have a check case and `website/errors/CNxxxx.md`. Section 15
lists this fixed test in M1. `spec/language/diagnostics.md`, section 6.4, gives the
same obligation for a new code. CN0xxx codes are explicitly exempt.

Run from the repository root:

```sh
cargo run --release -p canoa_conformance -- check --mode normal --json target/conformance/check-report.json
python3 -m unittest discover -s ci -p test_diagnostic_coverage.py
python3 ci/diagnostic-coverage.py --results target/conformance/check-report.json --json target/conformance/diagnostic-coverage.json
```

The coverage check is deterministic. It checks sorted, unique codes and names
against the normative diagnostic table, resolves both numeric and named marks,
checks nonempty error pages, and reports every missing code in code order.
With `--results`, a code also needs a mark in a case that actually passed the
runner. A mark alone is inventory evidence, not proof that a diagnostic works.
The checker exits 3 for incomplete coverage and nonzero for invalid audit data.
`--audit` only makes missing coverage advisory; it never establishes a passed
gate. Linux and macOS CI reject existing test failures even before M1 is met.
Missing coverage and the timing threshold still become blocking when M1 is met.

The checker has no milestone exemption. ROAD defines a small M1 language and a
five-check-case gate; it introduces ownership and values in M2, the whole syntax
and SYN14 row-case gate in M3, and target code/foreign forms in M5. The diagnostic
table covers these later features too. Its step column names compiler pipeline
steps, not ROAD milestones. No authority provides a per-code M1 exemption from
fixed test 8. We therefore report the full unmet obligation separately from the
passing executable M1 cases. We do not implement later language features, or
mark an unsupported-feature diagnostic as coverage for their actual diagnostics,
to make the inventory green. Decisions continue to win over chapter details.

New M1 cases exercise real scalar/function/loop/module rules and lexer errors.
Their expected diagnostics come from the specification; a missing diagnostic or
an extra cascading error is kept as a regression and coordinated with its owner.
There is no automatic blessing of diagnostic marks.

## M1-03 inventory

The original inventory was reviewed and integrated in [PR #12](https://github.com/canoalang/canoa/pull/12),
merge `59e836c35117b85c44e16220069c2dda46944af2`. At compiler revision
`4efe022e6faa62110afa7c35edf1daa2a47e4801`, 51 passing check cases verified
50 distinct codes. The other 296 required codes lacked both marks and pages.
[baseline-check-results.json](baseline-check-results.json) preserves that run.
The three CN0xxx codes are exempt; the other 346 codes each have one owner.

[owners.json](owners.json) assigns each code to its earliest feature task within
the task plan's declared scope. These are scheduling judgments, not new language
rules or assertions that all assigned features are absent. Source-only syntax
rejections can precede semantic execution of the rejected form. Manifest and
package diagnostics belong to M4-01, public APIs to M4-02, actual native checks
to M5-06, and the remaining semantic rules to their language feature tasks.

## M1-04 scalar diagnostic coverage

**PASS for the assigned reachable scalar diagnostics; the M1 gate remains open.**
Base revision: `ef53657dcc015d48efa58d30ffe8f68dcff30e04`. Before this batch,
[PR #9](https://github.com/canoalang/canoa/pull/9) added real invalid-UTF-8 coverage,
raising verified coverage to 51 codes. This batch adds 35 marked cases and
substantive error pages, with failing source and corrected examples. All 85 codes
assigned to M1-04 now have passing cases and pages. Overall coverage is 86 of 346,
leaving 260 codes without either artifact.

Review corrected two provisional assignments without adding incorrect diagnostics:
CN2313 `whole-division` concerns fixed-width division (M3-01), and CN2503
`property-call` concerns @property members such as array.length (M2-08).
Calling int.MAX is an ordinary not-callable error because MAX is a constant.
These corrections are explicit in owners.json. No missing code was waived.

The cases exposed and fixed bare returns in never functions, void arguments and
other value contexts, duplicate missing-type/return errors after broken syntax,
and missing specific rejections for default imports, star re-exports and named
std imports. Invalid import names bind to the error type, so their uses add no
unknown-name cascade. Valid literal exports remain exempt from type annotations;
a nonliteral constant expression exercises export-needs-type.

[backlog.tsv](backlog.tsv) joins codes, marks, nonempty pages, owning tasks and
[scalar-check-results.json](scalar-check-results.json). Every required code occurs
exactly once. The columns distinguish missing marks, missing pages and execution
that passed, failed, was not run or lacks a matching result. Failed cases remain
listed even if another case verifies the same code. Existing sample paths point
to marked files; proposed paths reserve future fixtures and do not claim a test
exists. Project/native fixtures need their own canoa.json and applicable host files.
CN2699 never earns coverage for another code.

Validation on Linux x86_64:

- All 87 check cases passed, verifying 86 distinct codes. The byte-level CN1001
  fixture and the lone-CR fixture retain their original bytes.
- The complete executable corpus passed on four targets: 22 programs and 135
  native executions, including Node/Bun, Rust 1.98/stable, both Swift isolation
  variants and Kotlin JVM. Total runner time was 10.26 seconds with this work
  folder's first native build. Dependencies were reused from existing caches.
- All 35 pages have a corrected example or an explicitly labeled scalar alternative
  that checks with zero errors. Four canonical corrections need later support:
  function-type aliases, aliases, std namespaces and named re-exports. Their pages
  distinguish the specified form from the supported scalar alternative.
- The CLI regression verifies seven safe rewrites, repeat-run stability, a byte
  span after multibyte text and an unsafe reserved-name suggestion left unchanged.
- All 450 workspace tests passed (one native self-test remains ignored by default),
  along with formatting and strict Clippy. Seven coverage tests and five backlog
  tests passed. The strict audit exited 3
  for the remaining 260 codes, as required; generating an inventory is not a gate.

Run from the repository root with the project toolchains on PATH:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --release -p canoa_conformance -- check --mode normal --json target/conformance/check-report.json
python3 -B -m unittest discover -s ci -p test_diagnostic_coverage.py
python3 -B -m unittest discover -s tests/diagnostics -p test_backlog.py
python3 -B ci/diagnostic-coverage.py --results target/conformance/check-report.json --json target/conformance/diagnostic-coverage.json
python3 -B tests/diagnostics/backlog.py --results target/conformance/check-report.json --output tests/diagnostics/backlog.tsv
cargo run --release -p canoa_conformance -- --mode normal
```

To reproduce the checked-in TSV at this revision, use scalar-check-results.json
as --results. The older baseline report is historical evidence. Fresh compiler
results are required when updating coverage. backlog.py rejects invalid audit
inputs and duplicate, missing or stale owners. Without --results, marked cases
are labeled not-run rather than receiving execution credit.

Fixed test 8 still requires all noninternal codes at M1, while ROAD schedules
many of their features later. Neither task ownership nor these passing checks
resolves that specification conflict. The export-needs-type step-2 versus
syntax-only-summary conflict also remains recorded in STATUS.md; its useful
step-3 fix is retained. No later language feature or milestone is claimed complete.
The remaining diagnostic work follows its feature owners and M6-06 reconciles it.

## M1-05 conflict audit

[The conflict ledger](conflicts/README.md) distinguishes unresolved contracts,
implementation gaps and a stale project-diagnostic finding. It includes minimal
CN2209/CN2699 examples, both untouched starter extensions, observed phase names,
a reproducible equal-summary probe and explicit resolution owners. The two
already adopted M1-06 decisions link to their implementation and regressions.
Every other recommendation remains a proposal; no diagnostic or gate is waived.
