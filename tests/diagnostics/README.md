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
