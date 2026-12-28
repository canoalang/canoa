# Tests

Run the suite from the product repository root:

```sh
cargo run --release -p canoa_conformance -- --list tests/gates/m1.txt --mode normal
```

The M1 gate lists 13 run cases, including the 1,000-float table, and five check cases.
At the audited revision below, the implemented suite has 22 run cases and 87 check cases. Regenerate the float
table with `node ci/float-table.cjs`: it reads the 285 curated lab bit patterns and
expected texts, then adds 715 finite SplitMix64 outputs from seed 1.
A run case lives in `conformance/run/<area>/<name>/`, with `main.cn` or `main.canoa`,
its helper modules and `expected.txt`. `expected.end` names a nonzero exit or trap;
its absence means `exit: 0`. `args.txt` has one argument per line. `engines.txt`
selects `node` and/or `bun`; without it TypeScript runs on Node. A case of the area
`tests` has modules with `test` blocks and no `main`; its `expected.txt` is the text of
`canoa test` for every target. A case with `main.ts` starts at that TypeScript file, and
its `canoa.json` configures `ts` only. A file with any other name is an error of the suite.

Without its own `canoa.json`, a case uses the case folder as its source folder and
all four targets, with Swift module `Conformance`, Kotlin package `conformance`,
and the Node/JVM platforms. The entry module is discovered from `main.cn` or
`main.canoa`. Each selected case gets a namespace `c0001`, `c0002`, and so on.
The runner compiles one project per target, then runs one process per case and
variant with a ten-second limit. Projects stay in `target/conformance/normal/`.

Both TypeScript versions pinned in `conformance/package-lock.json` check the
same output. Rust builds on 1.98 and stable, Swift builds with default isolation
and MainActor isolation, and Kotlin uses language/API 2.2, JVM21 and `-Werror`.
The Kotlin jars can come from Gradle 9.8.1 or a Kotlin compiler distribution:
pass its library folder with `--kotlin-lib`.

A check case is one file `check/<area>-<name>.cn` (or `.canoa`) or a folder
`check/<area>-<name>/`. End-of-line marks such as `//~ division-gives-float`
name exactly the diagnostics expected on that line. Numeric codes also work.
Unknown marks are errors of the suite. Expectations follow the specification.

A row case is a folder `check/syntax-<key>/` (or `-1`, `-2`, ...) for a key of SYN14.
It also holds `expected.message`, each fixed text (`expected.fixed`, `expected.fixed2`)
and `expected.safe`, the number of the fix that is safe (testing, section 4.5).

`--bless` writes the run case golden output and end only when all configured
runs agree. Review these changes as code. `skip.json` is the only way to skip
a target or expect a failure, using `skip.schema.json`. Gate lists reject xfails.

`--json` selects the JSON report (default `target/conformance/report.json`).
Exit codes are 0 for passing cases, 1 for a failed case and 2 for a suite error.

`--self-test` builds 20 namespaced copies of two handmade program templates. It
checks success, output mismatch, traps and timeout on every native variant. The
ignored native unit test runs this check when explicitly requested. L5 separately
requires 20 corpus programs; the self-test does not establish that requirement.

CI definitions are in `.github/workflows/ci.yml`, and in `macos.yml` for macOS; `ci/gate.sh m1` becomes blocking
when the reviewed gate is added to `gates/met.txt`. `ci/gate.sh m2` to `m6` print each
item of their gate with its problems; `ci/gate.sh m2 corpus traps` runs only these items.
An item that needs another machine fails and names it. Linux/macOS run all targets;
Windows runs TypeScript and Rust. A local Linux run does not verify the other hosts.

## M1-01 baseline audit

**PASS as an audit; M1 remains NOT MET.** Audited compiler revision:
`4c36a1d17007f0713644e14d495a44f356f9f057`. Its complete Git tree equals
`577e79f3ca7b23483a8fd941ddb3832fa62c0a35`, the head of the passing
[three-host CI run](https://github.com/canoalang/canoa/actions/runs/49452466555).
[The machine-readable snapshot](m1-baseline.json) records the revisions, exact
commands, exit codes, separate stdout/stderr paths, versions, counts and timings.
The local command artifacts are under `target/m1-audit/` in the isolated checkout.
The checked-in JSON is historical evidence for this revision, not a live gate.

### Actual corpus and host evidence

Discovery found 22 run cases and 87 check cases. The gate list selects 13 run
cases and five check cases. There are no skips or expected failures. The complete
Linux run passed 135 native executions: 22 on Node, three on Bun, 22 on each Rust
toolchain, 22 on each Swift isolation variant and 22 on Kotlin JVM. TypeScript is
checked with both pinned compilers before execution.

| Host | Native targets | Workspace tests | Gate evidence |
| --- | --- | ---: | --- |
| Local Linux x64 | ts, rust, swift, kotlin | 450 passed, 1 ignored | 13 run + 5 check passed; full 22 run + 87 check passed |
| [CI Linux x64](https://github.com/canoalang/canoa/actions/runs/49452466555/job/152229058588) | ts, rust, swift, kotlin | 450 passed, 1 ignored | 13 run + 5 check passed; all 87 check cases passed |
| [CI macOS arm64](https://github.com/canoalang/canoa/actions/runs/49452466555/job/152229058874) | ts, rust, swift, kotlin | 450 passed, 1 ignored | 13 run + 5 check passed; all 87 check cases passed |
| [CI Windows x64](https://github.com/canoalang/canoa/actions/runs/49452466555/job/152229058234) | ts, rust | 449 passed, 1 ignored | prescribed 13 run + 5 check subset passed |

The Windows count differs because `canoa_host::tests::run_reads_both_pipes_and_stops_at_the_limit`
is guarded by `cfg(unix)`. Comparing the job test-name lists found that single difference. The ignored test is the native runner self-test. Its explicit local run
passed 168 native executions on all seven launch variants.

The following table accounts for every gate-list entry. Check cases compare
compiler diagnostics and have no native process of their own. The run cases
passed on all four targets on Linux/macOS and on the Windows target subset.

| Kind | Path relative to tests/ | Expected end or diagnostic |
| --- | --- | --- |
| run | `conformance/run/corpus/legacy-e01` | `exit: 0` |
| run | `conformance/run/corpus/legacy-e02` | `exit: 0` |
| run | `conformance/run/numbers/print-numbers` | `exit: 0` |
| run | `conformance/run/text/print-bool-string` | `exit: 0` |
| run | `conformance/run/traps/integer-overflow` | `trap: integer overflow` |
| run | `conformance/run/traps/division-by-zero` | `trap: division by zero` |
| run | `conformance/run/traps/assert` | `trap: assertion failed` |
| run | `conformance/run/traps/trap-message` | `trap: ratio with b = 0` |
| run | `conformance/run/syntax/canoa-extension` | `exit: 0` |
| run | `conformance/run/syntax/both-extensions` | `exit: 0` |
| run | `conformance/run/syntax/control-flow` | `exit: 0` |
| run | `conformance/run/text/templates-calls` | `exit: 0` |
| run | `conformance/run/numbers/float-text-1000` | `exit: 0` |
| check | `check/syntax-expected-expression.cn` | `CN1111 expected-expression` |
| check | `check/types-unknown-name.cn` | `CN2003 unknown-name` |
| check | `check/types-type-mismatch.cn` | `CN2121 type-mismatch` |
| check | `check/numbers-division-gives-float.cn` | `CN2122 division-gives-float` |
| check | `check/modules-same-name` | `CN2200 same-module-name` |

The float case compares exactly 1,000 golden lines on every selected native
variant, including Node and Bun. The runner compares the complete output,
including line endings, and the end state. A `trap:` result is produced only for
exit status 70 with the required stderr prefix; another exit or missing prefix
fails the expectation. This was checked against `native::end_of` and the output
comparator, not inferred from a green workflow alone.

### Versions, caches and timing

The local tools reported Rust 1.98.1 and stable 1.100.1, TypeScript 6.0.3/7.0.2,
Node 26.14.0, Bun 1.4.5, Swift 6.4.2, Kotlin 2.4.10 and JDK 25.0.5.1. Coroutines
is 1.10.2. Native Rust uses both toolchains with warnings denied; Swift uses both
default and MainActor isolation; Kotlin uses language/API 2.2, JVM target 21 and
warnings denied. JDK 21 execution and Android were not part of this run.

CI logs confirm the same Rust and Node/Bun versions. CI uses the pinned
TypeScript package versions, Kotlin 2.4.10/coroutines 1.10.2 and Temurin JDK
25.0.5; macOS reports Apple Swift 6.4.2 with its Apple SDK. The Windows job does
not select Swift, Kotlin or a JDK. The actual macOS workflow label is `xcode-27`,
which differs from `macos-15` in testing section 14.1. M1-06 must reconcile the
runner-image requirement; these results apply to the reported image.

| Measurement | Runner seconds |
| --- | ---: |
| Local gate, fresh native work folder | 9.83 |
| Local gate, same folder reused | 6.39 |
| Local full corpus, fresh native work folder | 10.01 |
| Local runner self-test, native work folder reused | 5.63 |
| CI Linux gate, warmed folder | 12 |
| CI macOS gate, warmed folder | 14 |

Cold here means a fresh native work folder, not empty global tool caches. The
isolated checkout reused npm dependencies with an identical lockfile and the
Kotlin jars of Gradle 9.8.1. The latter were linked at the path expected by
gate.sh. Compiler build time and tool installation are separate from the runner
measurements. The recorded gate script also passed its executable checks, printed
its incomplete milestone result, and exited 0 as specified for an unmet gate.

### Fixed checks and remaining obligations

| Required check | Evidence and boundary |
| --- | --- |
| 1, token tiling; 2, byte-for-byte tree text | Parser properties pass on specification samples, declaration files and 10,000 sample mutations. The formatter corpus test skips syntax-error and non-UTF-8 fixtures. Full coverage of all source fixtures is not established. |
| 4, mutation resilience | All 220 discovered source files under tests/ and examples/ receive 20 byte/token edits: 4,400 mutants, SplitMix64 seed 1, no panic/internal code and a two-second limit per build. |
| 5, determinism | All 22 implemented run cases agree across one/all threads and forward/reverse installation order for every configured target. |
| 7, legalized IR | The same run-case test validates plain IR and legalized IR for every target. |
| 8, diagnostic table | Strict audit exits 3: 86/346 required codes verified, 260 missing cases and pages, three internal exemptions. |
| L5 | The self-test uses two templates repeated into 20 namespaces. The 22 distinct implemented run cases batch successfully, but only two are legacy corpus rewrites. No separately identified 20-corpus-program L5 selection/result was found, so the exact lab obligation remains unproven. |

The source of the scope findings is
[syntax properties](https://github.com/canoalang/canoa/blob/4c36a1d17007f0713644e14d495a44f356f9f057/crates/canoa_syntax/tests/properties.rs),
[corpus formatting](https://github.com/canoalang/canoa/blob/4c36a1d17007f0713644e14d495a44f356f9f057/crates/canoa_cli/tests/cli.rs),
[M1 properties](https://github.com/canoalang/canoa/blob/4c36a1d17007f0713644e14d495a44f356f9f057/crates/canoa_project/tests/m1_properties.rs) and
[runner self-test](https://github.com/canoalang/canoa/blob/4c36a1d17007f0713644e14d495a44f356f9f057/crates/canoa_conformance/src/selftest.rs).
Passing the existing tests does not fill an absent test or replace a distinct
corpus program with a repeated template.

Reproduce the coverage failure with this one command after running the check
suite; its required exit is 3:

```sh
python3 -B ci/diagnostic-coverage.py --results tests/diagnostics/scalar-check-results.json
```

The commands in m1-baseline.json reproduce the gate selection, full corpus,
self-test and compiler checks. They record stdout, stderr and exit status
separately. For fresh timings, choose unused --work-dir paths for the cold and
full runs and reuse only the cold path for the warm run. The canonical
`./ci/gate.sh m1 --fail-on-test-error` requires its installed Kotlin library
folder; use ci/install.sh or the documented Gradle library setup first.

M1-06 owns the missing corpus-wide fixed checks, distinct-program L5 evidence,
runner-image reconciliation, core Wasm validation and durable CI report artifacts.
Later feature tasks own the remaining diagnostic codes, with M6-06 reconciling
coverage. M1-02 still needs untouched canonical starters to compile; the working
Node preview preserves user source and does not close that task. No gate was
added to met.txt, and M2-M7 are not claimed complete by this audit.

## M1-06 CI evidence

The baseline above remains a historical audit. CI now retains
`target/ci-evidence/` as a separate artifact for each host and workflow attempt,
including failed jobs. Each recorded command has separate stdout/stderr files
and JSON metadata with the checked-out SHA, tracked-change flag, command exit,
validated exit, elapsed seconds and host image. Conformance stages retain the
actual case results and selected variants; stale reports are removed first.
Missing compilers, failed commands, malformed reports and selection mismatches
fail the recorded stage. An incomplete diagnostic audit keeps its distinct exit
3 and cannot be mistaken for passed coverage.

`tests/gates/l5.txt` selects 20 distinct programs from the current conformance
suite, as agreed for this lab. This is not a claim of 20 legacy ports. The
selection includes output and trap expectations. Both cold and warm batch runs
use all four targets. The recorder checks the exact selection, hashes each
program's relative source filenames, lengths and bytes (including canoa.json),
and rejects duplicate inputs, missing targets or absent trap coverage. M1 and
L5 reuse separate native work folders; each warmed suite retains its own
unchanged 60-second limit. Cold means a fresh native work folder, with global
dependency caches retained.

Corpus parser properties now check token tiling and byte-for-byte tree text for
every UTF-8 source under tests/ and examples/, including syntax-error fixtures.
The marked invalid-UTF-8 fixture verifies the prescribed empty-module behavior:
a declaration before the invalid byte cannot be imported, while an independent
sibling diagnostic is still reported. Dependency/generated folders and symlinks
are excluded from traversal. The core Wasm job builds canoa_project and canoa_fmt
with minimum Rust for wasm32-unknown-unknown.

Before the first CI run of this change, local validation passed 451 workspace
tests (one native self-test ignored), formatting, strict Clippy, minimum-Rust
Wasm, seven recorder tests and eight gate-policy tests. The four-target M1 and
L5 cold/warm runs and all 87 check cases passed. Warm runner times were 6.37 and
7.23 seconds respectively. These measurements used an edited checkout based on
b39c628; their metadata explicitly records tracked changes. Coverage remained
86/346, so the milestone result remained incomplete. met.txt is unchanged.

The macOS host transition to xcode-27 was explicitly approved after the
[macos-15 probe](https://github.com/canoalang/canoa/actions/runs/49460017209/job/152254478046)
failed with the pinned compiler unavailable. Its
[failed-install artifact](https://github.com/canoalang/canoa/actions/runs/49460017209/artifacts/16841679436)
retains the SHA, host, streams, elapsed time and exit 1. The specification host
table, workflow outline and CD-testing-47 index now agree with the selected
image. Swift remains 6.4.2 with the Apple SDK.
[Apple's compatibility table](https://developer.apple.com/xcode/system-requirements/)
requires macOS 26.6 or later for Xcode 27; the
[probed macos-15 image](https://github.com/actions/runner-images/blob/macos-15-arm64/20261207.0585/images/macos/macos-15-arm64-Readme.md)
has Xcode 26.3 at most. No missing-toolchain failure is made advisory.
