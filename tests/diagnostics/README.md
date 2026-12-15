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

## M1-03 inventory (2026-12-14)

**PASS for the inventory assignment; fixed test 8 remains unmet.** Base and tested
compiler revision: `4efe022e6faa62110afa7c35edf1daa2a47e4801`. The inventory was
prepared in an isolated checkout on Linux x86_64, using Rust 1.100.1 and
Python 3.14.8. No compiler behavior or milestone exemption changed.

[backlog.tsv](backlog.tsv) has exactly one row for each of the 346 required codes.
It joins the authoritative `CODES` table, check marks, nonempty error pages,
execution results and [owners.json](owners.json). The three CN0xxx codes remain
exempt and have no backlog rows. The baseline has 349 total codes, 50 marked
codes, 50 pages and 50 verified codes. All 51 check cases passed; the extra case
shares a code. The other 296 codes lack both marks and pages. There is no drift
from the planning baseline and no failed marked case in this run.
[baseline-check-results.json](baseline-check-results.json) preserves the runner's
actual report; these are compiler checks, with no native target execution.

Each row includes an owning task, the feature needed to expose the diagnostic,
and a sample path. `sampleStatus=existing` identifies a marked source file;
`proposed` reserves a location for a future fixture and does not claim a test
exists. Project and native-tool cases need a directory with `canoa.json`, source
files and, where required, host files. Native-tool cases must configure the
applicable target and invoke its tool according to testing section 10. Source
paths alone are planning aids, not runnable reproductions of unimplemented rules.
CN1001 additionally needs byte-level fixture support: the current coverage audit
rejects non-UTF-8 check sources. M1-04 must address that harness limitation before
claiming coverage for it.

The ownership choices follow the task plan in `docs/implementation/TASKS.md`.
They assign work to the earliest feature card within its declared scope, rather
than routing every diagnostic to the final M6-06 coverage audit. They are scheduling
judgments, not new language rules or assertions that every assigned feature is
absent. M1-04 covers scalar rejection, lookup and flow. M3-03 owns the remaining
syntax-only rejection cases; those tests need no execution of the rejected
feature. Semantic cases follow their feature: optionals, arrays, enums, ownership,
public APIs, conditional configurations, async, foreign values and JSON.
M4-01 owns manifest/package/output-root coverage, including already implemented
project diagnostics. M5-06 owns actual tool invocation and mapped host errors.

Remaining cases and pages by task:

| Task | Missing codes |
| --- | ---: |
| M1-04 | 38 |
| M2-06 | 11 |
| M2-07 | 9 |
| M2-08 | 9 |
| M2-09 | 15 |
| M2-10 | 20 |
| M2-11 | 4 |
| M2-12 | 2 |
| M2-13 | 8 |
| M2-14 | 12 |
| M2-16 | 4 |
| M3-01 | 4 |
| M3-02 | 5 |
| M3-03 | 81 |
| M3-04 | 1 |
| M4-01 | 18 |
| M4-02 | 17 |
| M5-03 | 3 |
| M5-04 | 8 |
| M5-05 | 11 |
| M5-06 | 7 |
| M5-07 | 8 |
| M5-08 | 1 |
| **Total** | **296** |

Reproduce from the repository root (create `target/conformance` first on a fresh
checkout). Use fresh execution results when updating the checked-in backlog:

```sh
mkdir -p target/conformance
cargo run --release -p canoa_conformance -- check --mode normal --json target/conformance/check-report.json
python3 -B -m unittest discover -s ci -p test_diagnostic_coverage.py
python3 -B -m unittest discover -s tests/diagnostics -p test_backlog.py
python3 -B ci/diagnostic-coverage.py --results target/conformance/check-report.json --json target/conformance/diagnostic-coverage.json
python3 -B tests/diagnostics/backlog.py --results target/conformance/check-report.json --output tests/diagnostics/backlog.tsv
```

The runner, six existing audit tests, five backlog tests and generation command
exited 0. The strict coverage command exited 3 as expected: 296 missing tests and
pages remain. `git diff --check` passed. The saved baseline can reproduce the TSV
by substituting `tests/diagnostics/baseline-check-results.json` for `--results`;
it is historical evidence, not a replacement for running the current compiler.

`backlog.py` reuses the strict audit and rejects invalid audit inputs, duplicate
owners, missing owners and stale owners (including any attempt to substitute
CN2699 for a normative code). Omitting `--results` labels marked cases `not-run`;
a supplied report distinguishes `passed`, `failed` and `missing-result`. The
`marks` and `page` columns stay independent. `failedCases` retains failing cases
even if a second case verifies the same code. Inventory generation exiting 0
means the join is valid; only the separate strict audit judges coverage.

No native execution, macOS/Windows run, Rust workspace-wide retest or remote CI
run was required or claimed for this inventory-only change. The next diagnostic
assignment is M1-04. The specification conflict described above remains open:
fixed test 8 demands all codes at M1 while ROAD schedules their features later.
Neither the mapping nor a passing inventory test resolves that conflict.
