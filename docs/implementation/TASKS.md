# Canoa implementation tasks

Generated from [tasks.json](tasks.json). See the [execution guide](README.md) for assignments. Each card inherits the following rules. Checkboxes describe acceptance criteria.

- Work on this ID only in an isolated checkout of the named repository. Inspect current HEAD, local changes and instructions first. Reconcile drift from the recorded baseline. Preserve user edits. No commits, pushes, publication, remote messages or edits to unrelated projects without authorization.
- Confirm prerequisites against integrated evidence. Treat the task as a proposed work order. If a prerequisite or ruling is missing, report it with the smallest reproduction. Continue independent checks. Never change the specification, budgets or skip rules to obtain a pass.
- Read Canoa spec/README.md §3, spec/decisions/ROAD-scope-and-order.md and spec/toolchain/testing.md §15. Decisions outrank foundation chapters, then remaining chapters. The tour is illustrative. Resolve chapter names under spec/language, spec/toolchain or spec/targets and decision IDs under spec/decisions.
- Write a minimal failing test first for a behavior change. Trace affected code through syntax, checking, IR, lowering, emitters, runtime and build. Modify only the layers required. Implement the plain correct form before optimizing. Every shared feature lands with all four target implementations and conformance cases in the same integrated change. Honor specified platform restrictions.
- Follow crates/README.md. Keep host I/O in canoa_host, stages pure, and Snapshot::build the shared route. Avoid unsafe, placeholders and new dependencies outside the allowed set. Keep diagnostics, formatter, docs and invalidation tests current. No manual edits to generated output.
- Work through numbered steps in order. If a task exceeds one context, split by observable behavior, assign one integrator and report partial progress. Do not mark the parent done until every acceptance item is verified. For a proposal, deliver analysis only.
- Report ID, base and tested revisions, files changed, before/after, commands with exits, targets and variants actually run, artifacts, skipped checks with reasons, blockers, remaining decisions and next IDs. State PASS, PARTIAL or BLOCKED. Never claim a native run from source emission alone.
- An audit assignment can finish with an evidence-backed finding. A feature requires verified behavior. A milestone stays open until its full checklist passes. This plan never authorizes publishing, marking a failing gate green or adopting an unresolved design.

## Verification profiles

### rust

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo build -p canoa_cli`
- `git diff --check`

### gate

- `cargo run --release -p canoa_conformance -- --self-test`
- `cargo run --release -p canoa_conformance -- --list tests/gates/m1.txt --mode normal`
- ./ci/gate.sh m1 --fail-on-test-error
- Inspect timing, strict audit and tests/gates/met.txt independently of the advisory exit.

### audit

- `mkdir -p target/conformance`
- `python3 -m unittest discover -s ci -p test_diagnostic_coverage.py`
- `cargo run --release -p canoa_conformance -- check --mode normal --json target/conformance/check-report.json`
- `python3 ci/diagnostic-coverage.py --results target/conformance/check-report.json --json target/conformance/diagnostic-coverage.json`
- Exit 3 means incomplete coverage. Compare code sets with the baseline. Only the full coverage task requires zero outstanding codes, and no new gap is acceptable.

### init

- `cargo build -p canoa_cli`
- `python3 ci/test_init.py target/debug/canoa`
- `python3 ci/test_watch.py target/debug/canoa`
- From fresh temporary host directories run the built binary with init, check and build. Exercise --ext cn and --ext canoa separately.

### feature

- `cargo run --release -p canoa_conformance -- --mode normal`
- Run new cases alone with --case and their paths relative to tests/. Then run the full list. Compare stdout, end, diagnostics and native compiler warnings across applicable targets. Review every changed golden.

### differential

- After M2-04 and M2-15, run all modes together for trace comparisons, followed by replay. Fail on missing modes and verify copies.txt separately.
- `cargo run --release -p canoa_conformance -- --mode normal --mode ownership-off --mode facts-conservative --mode probe --mode probe-off`
- `cargo run --release -p canoa_conformance -- --random tests/random/seeds.txt`
- Run the seeded comparisons of testing §8.3. Preserve failing seed and minimized case. Check §15 for the exact applicable Rust output audit.

### lab

- Create a rerunnable command in the assigned lab or benchmark folder and run it from a clean checkout. Include exact inputs, reference implementation, tool versions, flags, host, raw results, hashes, gate calculation and written conclusion. Verify expected outputs before timing. Run the negative control.
- `git diff --check`

### docs

- Check every referenced path, code, decision and test against the candidate revision. Report a checklist with evidence, exceptions and unresolved choices.
- `git diff --check`

### package

- In each prepared package folder run npm pack --dry-run, then npm pack. Install local artifacts including the matching binary in an isolated consumer. Verify launcher behavior, startup, missing binary and version mismatch. Run prescribed host smoke tests. No public publication.
- `git diff --check`

### hosts

- Use fresh hosts under examples/hosts with no build cache. Run npm install and npm run build in vite, cargo build in cargo, swift build in swiftpm and ./gradlew build in gradle. Run canoa test in examples/shared.

### web

- In examples/web run npm install, canoa test, npx vite build and npx tsc --noEmit. In examples/api run canoa test, cargo build and cargo test. Run the shared contract test and testing §13 load test with teardown.

### mobile

- Run canoa test in the assigned examples project. For Swift run swift build and swift test on Linux and macOS. For Kotlin run ./gradlew build test and build the Android module. Compare response bytes against the shared contract on a disposable local server.

### editor

- `node editors/tests/textmate.cjs`
- `python3 editors/tests/tree_sitter.py "$(command -v tree-sitter)"`
- Exercise both extensions in clean test editor profiles. Record server startup and completion evidence.

### crmBase

- In a disposable CRM copy install frozen dependencies. Run bun run test, bun run test:db and bun run test:http against temporary local stores. Use a separate source-only copy for the known failing check and builds. Record the compiler path and version. Never access live data or include credentials.

### crmBuild

- Work in an isolated CRM migration checkout. Use the candidate compiler on PATH. Run canoa check and canoa build --target ts or canoa build --target rust for the assigned sources. Run both for shared code. Test against the captured fixtures and report any expected whole-app failure until integration.
- `git diff --check`

### crmFinal

- Use a fresh source-only CRM checkout with no gen, dist or .build files and a pinned candidate compiler on PATH. Use disposable stores only.
- `bun install --frozen-lockfile`
- `canoa check`
- `canoa build`
- `canoa build --target ts`
- `canoa build --target rust`
- `canoa build`
- `bun run test`
- `bun run test:db`
- `bun run test:http`
- `git diff --check`
- Compare relative output paths and content hashes between runs. Confirm no generation adapter ran and all processes were stopped.

## M1

### M1-01 · Reproduce the baseline and classify failures

- Repository **canoa**
- Prerequisites **None**
- Reserve **baseline**
- Read testing §§3, 11, 14–15 · ROAD M1/L5
- Work area `STATUS.md`, `tests/README.md`

1. Record the compiler revision, toolchain versions, native caches and host. Count cases from discovery and the M1 list separately.
2. Run the 20-program runner self-test and independently verify L5 corpus batching, fixed tests 1, 2, 4, 5, 7 and the full diagnostic audit. Save cold and warm times separately.
3. Reconcile stale counts and CI statements against the exact revision. Separate red tests, missing tools and incomplete milestones.

**Acceptance**

- [x] Report per-host evidence, all 13 run and 5 check entries, the float table and trap exit 70.
- [x] Reproduce every failure with one command. Never infer completion from the advisory job exit.

Progress · Acceptance verified on 2026-12-21 against tests/README.md (M1-01 baseline audit) and tests/m1-baseline.json: per-host evidence for local Linux and hosted Linux, macOS and Windows, all 13 run and 5 check entries of the gate list, the 1,000-line float table and the trap end only on exit 70 with the stderr prefix; each command is recorded with its exit and streams, and completion is never read from an advisory exit.

Verification · rust, gate, audit

### M1-02 · Give new projects a working starter

- Repository **canoa**
- Prerequisites **None**
- Reserve **init, cli, ci, guides**
- Read cli-and-projects CD-cli-23 · architecture §20.1
- Work area `crates/canoa_cli/src/init.rs`, `crates/canoa_cli/src/templates/`, `ci/test_init.py`, `README.md`

1. Reproduce init then check in empty Node and Cargo hosts for both extensions. Record the five current Node errors.
2. Preserve the specified full templates. Propose a temporary scalar starter using export fn greet and parameterless export fn main. Use it only under an approved transition rule, otherwise deliver a red reproduction outside the blocking suite with a proposed diff.
3. Exercise the unedited generated sources. Cover existing files, repeated init, JSON reporting and native entry instructions.

**Acceptance**

- [x] A finished fix requires check and build with no edits and zero errors on both extensions. Existing user bytes survive.
- [x] If approval is pending report blocked, retain the canonical template and assign the permanent regression to M4-03.

Progress · Acceptance verified on 2026-12-21 with the current compiler: `canoa new` with each template (library, swift, kotlin, web, api, workspace) and each extension (cn, canoa) gives a project whose untouched `canoa check` and `canoa build` end with 0 errors (the warnings are the CN4502 and CN5202 notices that a fresh project must give, and a browser target has no output folder by typescript.md, section 3.1, rule 2); `canoa test` passes on every configured target, and `canoa run` prints `Hello, world!` and `Hello, Ana!`. `canoa new` into a folder that is not empty and a second `canoa init` refuse and leave the user's bytes unchanged.

Verification · rust, init

### M1-03 · Inventory uncovered diagnostics by owning feature

- Repository **canoa**
- Prerequisites **None**
- Reserve **inventory**
- Read diagnostics §6 · testing §§3.4, 4 · tests/diagnostics/README.md
- Work area `tests/diagnostics/`

1. Join CODES, marked check cases, error pages and actual passing results by code. Separate CN0xxx exemptions.
2. Assign each uncovered code to the earliest task that can really emit it, including tool and interop errors. Give each row a sample path and responsible task ID.
3. Produce a reproducible backlog and document the discrepancy between fixed test 8 and later milestones.

**Acceptance**

- [x] Every required code occurs exactly once. Baseline is 346 required, 50 marked and 296 missing. Explain any drift.
- [x] Distinguish missing marks, missing pages and failing execution. CN2699 earns no credit for a different code.

Progress · Acceptance verified on 2026-12-21. The inventory of tests/diagnostics (owners.json, backlog.tsv, backlog.py; integrated in PR #12) lists each of the 346 required codes once with its owner, from the baseline of 50 marked codes, and its columns separate missing marks, missing pages and execution; CN2699 earns no credit for another code. Today `ci/diagnostic-coverage.py --results target/agents/check23.json` reports 346 required, 346 marked, 346 pages and 346 codes verified by passing check cases.

Verification · audit

### M1-04 · Close reachable scalar diagnostic gaps

- Repository **canoa**
- Prerequisites **M1-03**
- Reserve **core**
- Read diagnostics §§5–6 · testing §4
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `tests/check/`, `website/errors/`

1. Take the M1 rows from the inventory in small batches grouped by lexer, parser, resolution and checking.
2. Reproduce each error with a minimal marked case. Fix missing or cascading messages at the earliest correct stage. Add a page with failing and corrected source.
3. Check UTF-8 spans, labels, applicable safe fixes and one nearby valid example.
4. For a missing scalar rule write a minimal failing case first. If no reachable codes remain, provide an empty diff with evidence.

**Acceptance**

- [x] Every claimed code has a passing marked case and substantive page. Publish the before/after set difference and follow-up IDs.
- [x] No broad snapshots, invented errors or suppression of existing warnings.

Progress · Acceptance verified on 2026-12-21 against tests/diagnostics/README.md (M1-04 scalar diagnostic coverage): the 85 assigned codes have passing marked cases and substantive pages, the before and after sets (51 to 86 verified codes) and the owners of the rest are published in backlog.tsv, with no snapshot, invented error or removed warning. Coverage has since reached 346 of 346.

Verification · rust, audit

### M1-05 · Document unresolved specification conflicts

- Repository **canoa**
- Prerequisites **M1-01, M1-03**
- Reserve **rulings, baseline**
- Read spec/README.md §3 · TOOL4 · TYP8 · testing §15
- Work area `tests/diagnostics/`, `STATUS.md`

1. Write minimal examples for CN2209 inference versus a syntax-only summary and the transitional CN2699 rule.
2. Track source length, cross-module lookup, default roots, timing and runtime dependency exceptions from STATUS.md. Include the M1 starter and all-code audit conflicts.
3. For each conflict record the higher authority, impact, alternatives, recommendation and owner of the resolution. Link existing rulings first.

**Acceptance**

- [x] Each open choice has a reproducible example or exact conflicting clauses. No normative edits or waivers without an explicit decision.
- [x] Route each adopted change to an implementation task and regression.

Progress · Acceptance verified on 2026-12-21: tests/diagnostics/conflicts/README.md gives each open choice (now C1 to C17) a minimal example or the exact conflicting clauses, current behavior, alternatives, a recommendation and an owner, with no normative edit or waiver; its section on adopted decisions routes each adopted change to its implementation and regression.

Verification · docs

### M1-06 · Make CI evidence reproducible

- Repository **canoa**
- Prerequisites **M1-01**
- Reserve **ci**
- Read testing §§3.4, 11, 14 · TOOL3
- Work area `ci/`, `.github/workflows/ci.yml`, `tests/gates/`

1. Compare required jobs with the current workflow. Fill missing host, core wasm build, L5 and fixed-test checks.
2. Archive reports for timing, selected cases and diagnostics even on failure. Keep executable regressions blocking and incomplete gate results visible.
3. Exercise exit handling using failing test, missing compiler, incomplete coverage and slow-suite scenarios.

**Acceptance**

- [x] Linux and macOS exercise the four targets and Windows the prescribed subset. Each report identifies SHA, variants and elapsed time.
- [x] Prove a failed test fails CI even before met.txt changes. Keep met.txt unchanged here.

Progress · Acceptance verified on 2026-12-21 against tests/README.md (M1-06 CI evidence) and the hosted runs: Linux and macOS (xcode-27, approved transition) run the four targets and Windows the prescribed subset; each host keeps target/ci-evidence/ with the SHA, variants and elapsed time, also for failed jobs; CI rejects a failed test before met.txt changes, and met.txt is unchanged. The latest M1 workflow on main passed on 2026-12-20 (run 50651329859).

Verification · rust, gate

## M2

### M2-01 · Run L6 on parameter passing

- Repository **canoa**
- Prerequisites **M1-01**
- Reserve **lab6**
- Read ROAD L6 · VAL5 · values-and-ownership §§4–5
- Work area `labs/parameter-modes/`

1. Port ownership lab programs 3 and 7 plus the E9 tree and chain. Locate the original research in the surrounding survey/critique-compiler-architecture.md if absent from this clone.
2. Compare every-path, some-path and two-entry choices against idiomatic handwritten references on four targets.
3. Measure time and copies with identical inputs and output checks. Record the take-over line when needed.

**Acceptance**

- [x] Attach commands, sources and ratios for all four programs on each target. Apply the 1.5 threshold and documented fallback.
- [x] A proposed rule change needs a written ruling before compiler work relies on it.

Progress · Acceptance verified on 2026-12-21 against labs/parameter-modes (CONCLUSION.md, README.md, results/ratios.md): the four parameter-sensitive programs have commands, sources and ratios on every variant of the ubuntu-24.04 and xcode-27 hosts; with the take-over-line fallback that ROAD L6 permits for program 7, all pass both 1.5 limits, and no language rule changes, so no ruling is needed.

Verification · lab

### M2-02 · Run L7 on Swift string semantics

- Repository **canoa**
- Prerequisites **M1-01**
- Reserve **lab7**
- Read ROAD L7 · STR1, STR2, STR5
- Work area `labs/swift-text/`

1. Compare scalar equality and hashing in a real record and map, including canonically equivalent but scalar-distinct keys.
2. Benchmark an ASCII count path, map cache and text scan. Measure foreign surrogate checks on TypeScript and Kotlin separately.
3. Record the native string versus wrapper decision and implications for the printers.

**Acceptance**

- [x] Goldens preserve scalar distinctions, equal keys hash equally, and Swift ratios meet 1.5 or the specified fallback is resolved in writing.
- [x] Report boundary cost separately from the chosen 0.1 policy.

Progress · Acceptance verified on 2026-12-21 against labs/swift-text (CONCLUSION.md, results/ratios.md): the goldens keep scalar distinctions, equal reconstructed keys hash equally, and the eight budgeted Swift comparisons pass both 1.5 limits on ubuntu-24.04 and xcode-27 (largest time 0.769824, largest RSS 1.016647), so the wrapper fallback is not needed; the boundary rows are reported separately with no gate.

Verification · lab

### M2-03 · Run L8 on integer bounds proofs

- Repository **canoa**
- Prerequisites **M1-01**
- Reserve **lab8**
- Read ROAD L8 · numbers-and-text §3 · testing §3.3
- Work area `labs/interval-proof/`

1. Implement an interval prototype over the eight L2 kernels. Use the specified length and checked-index bounds.
2. Compare checked arithmetic against proofs at the same evaluation points. Include overflow, stale lengths and side-effecting indices.
3. Document proof classes, missed optimizations and four-target timings.

**Acceptance**

- [x] No proof removes a possible trap. Include sum, scaled, put and matrix counterexamples.
- [x] Numeric-loop results are measured against the required start value. Publish the accepted rules or the unresolved decision.

Progress · Acceptance verified on 2026-12-21 against labs/interval-proof (CONCLUSION.md, README.md, results/): no proof removes a possible trap, the native counterexamples cover sum, scaled, put and the matrix, and the numeric-loop rows are measured against their start values on eight hosted datasets. The lab publishes the scoring decision as unresolved (TEST4 references against the wrapping 32-bit starts); that decision belongs to the language lead, and the numeric-loop gate stays open until it is made.

Verification · lab

### M2-04 · Prepare the differential test runner

- Repository **canoa**
- Prerequisites **M1-01**
- Reserve **runner**
- Read testing §§5–8, 10 · TEST7
- Work area `crates/canoa_conformance/`, `tests/random/`

1. Extend options, case selection, per-mode output folders and JSON reporting for ownership-off, facts-conservative, probe and probe-off.
2. Add self-tests with deliberately mismatched output, end status, probe lines and missing copy files. Keep probe modes limited to TS and Kotlin.
3. Define the interface for lowerer instrumentation and deterministic seed replay. Reject requests for unavailable modes until wired.

**Acceptance**

- [x] Current normal-mode tests stay green. Invalid mode combinations fail with usage errors. Simulated discrepancies fail visibly.
- [x] The report identifies mode, target, case and first mismatch. Actual probes are verified in M2-15.

Progress · Acceptance verified on 2026-12-21. (a) The run area passes in the five modes. (b) Mixed and legacy mode flags and `--mode` with bench, random or self-test are usage errors with exit 2 (options.rs tests); a probe mode whose selected targets have no probe lines is now a usage error too, where it passed with no run (`a_probe_mode_needs_a_target_with_probe_lines`), and the usage text names the five modes. (c) `--self-test` feeds a wrong output, a wrong end, wrong or missing probe lines and a missing copies file through `differential_controls` (selftest.rs), and they fail. (d) Each run is labelled with target, variant, mode and engine, `FAILED <case>` lists the problems with the first mismatch (report.rs), and the JSON report holds path, target, mode and failure.

Verification · rust, gate

### M2-05 · Build the benchmark harness and corpus map

- Repository **canoa**
- Prerequisites **M1-01**
- Reserve **bench, corpus, runner**
- Read testing §§10, 12 · TEST4
- Work area `benchmarks/`, `tests/conformance/README.md`, `crates/canoa_conformance/`

1. Map each original case to section 10.3, destination, milestone and expected oracle. Flag absent source material explicitly.
2. Add deterministic input generation, release settings, reference programs, warmups, output checks and raw measurement capture per §12. Wire --bench into the existing runner.
3. Start with numeric and scalar workloads. Give each remaining workload a feature owner and explicit budget.

**Acceptance**

- [x] Two identical runs use the same workload and record host, versions, hashes, raw samples and prescribed statistic.
- [x] A wrong result is rejected before timing. Missing benchmarks remain visibly pending.

Progress · Acceptance verified on 2026-12-21. (a) Two identical runs of `canoa_conformance --bench numeric-loop-int --target rust` in separate work folders recorded the same host, revision, toolchain commands and input hashes (the 405 shared inputs equal, and the generated programs byte for byte), 46 raw samples each and the prescribed statistic; both end with exit 1 because fixed-host qualification and the same-CPU baseline are unverified on this powersave machine, so they are not gate evidence. (b) A wrong result is rejected before timing (bench_measure.rs tests). (c) A workload with no workload.toml, no main.cn or no reference stays `pending` with its reason and fails the run (`a_missing_part_of_a_workload_stays_pending_and_fails_the_run`, new); all 20 workloads now have their programs, and benchmarks/README.md says so.

Verification · lab

### M2-06 · Compile a shared record end to end

- Repository **canoa**
- Prerequisites **M2-01, M2-02, M2-03, M1-04**
- Reserve **core**
- Read types-and-checking §§4, 7, 12–13 · values-and-ownership §§3–5 · ir · architecture §§7–11 · targets/typescript, rust, swift and kotlin
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Start with an exported Deal containing string, int and bool fields imported from another module. Add construction, projection, nested value stores and assignment checks. Use synthetic fields without importing the CRM repo into the compiler.
2. Preserve field identities across summaries, substitution, lowering, validation and generated target names. Implement the conservative copy form first.
3. Test missing, unknown and duplicate fields, recursive layouts, immutable writes and side-effecting initializers.

**Acceptance**

- [x] A copy can be mutated without changing its source on any target. Field evaluation runs once in specified order.
- [x] A cross-module CRM-shaped record builds unchanged and wrong-field errors point at the use.

Progress · Acceptance verified on 2026-12-21. A copy of an imported record changes without changing its source on the four targets (run/types/record-shared); field initializers run once in order, and a trapping default stops the later ones (run/order/record-initializers, run/traps/record-default); the cross-module record builds unchanged, and wrong, missing, mistyped and read-only fields of an imported record are reported at the use in the importing file (check/types-record-imported-fields, new). The labs M2-01 to M2-03 that this card names as prerequisites are tracked on their own cards.

Verification · rust, feature

### M2-07 · Implement optionals and narrowing

- Repository **canoa**
- Prerequisites **M2-06**
- Reserve **core**
- Read types-and-checking §§5, 8 · TYP4 · execution §5
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Add null, contextual optional types, branch refinement, coalescing, optional access and checked unwrap.
2. Invalidate facts on assignments and shared-state effects. Lower short-circuit paths with single evaluation.
3. Add the null-value trap and invalid dereference and narrowing regressions.

**Acceptance**

- [x] A non-null left side skips the fallback, the null path evaluates it once, and invalid unwrap traps at the same span.
- [x] Check joins, reassignment and nested optional restrictions.

Progress · Acceptance verified on 2026-12-21. `??` skips the fallback on a value and evaluates it once on null (run/types/optional-coalesce); an unwrap of null traps after the same output on every target (run/traps/null-value; the trap text carries no position). Joins, reassignment and nested optionals: run/types/optional-narrowing, check/types-narrow-loop-inference.cn, check/types-narrow-invalidated.cn, check/types-nested-optional-field.cn, check/types-alias-arguments.cn.

Verification · rust, feature

### M2-08 · Implement arrays and tuples

- Repository **canoa**
- Prerequisites **M2-07**
- Reserve **core**
- Read TYP5 · values-and-ownership §§4–5 · prelude-and-std
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Add typed literals, contextual empty arrays, tuple fields, destructuring, indexing, at, length, push, iteration and the remaining specified operations.
2. Enforce collection-size limits, bounds and nested write-back in each runtime. Preserve receiver and index order.
3. Add entry arguments and tests for invalid tuple arity, out-of-range access, negative indices and copy isolation.

**Acceptance**

- [x] The index-out-of-range fixture traps identically, at handles absence as specified and the size limit is tested without a huge allocation.
- [x] Mutating one nested copy preserves the original. The args and coalescing expressions of the starter check.

Progress · Acceptance verified on 2026-12-21. run/traps/index-out-of-range traps the same way on every target; `at` gives null outside the array (run/types/arrays-methods); the size limit is tested with no large allocation in each runtime (Rust runtime_tests with zero-sized elements, Kotlin target tests, Swift target_tests, the TypeScript Proxy test in cn_rt.test.ts). A change of one nested copy keeps the original (run/types/arrays-writes); the starter's `args.at(0) ?? "world"` checks and runs with and without an argument (canoa_cli tests, ci/test_init.py).

Verification · rust, feature

### M2-09 · Implement enums and exhaustive matching

- Repository **canoa**
- Prerequisites **M2-08**
- Reserve **core**
- Read types-and-checking §9 · SYN5 · TYP
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Resolve payload and empty variants, contextual leading dots, pattern bindings and match result joins.
2. Validate exhaustiveness and unreachable arms. Lower the scrutinee once and confine bindings to their arm.
3. Exercise nested records, tuple patterns, ambiguity and missing cases.

**Acceptance**

- [x] Use a sales-stage state machine with payloads. Compare branch values and evaluation counts on all targets.
- [x] Missing cases get precise diagnostics, and payloads cannot escape their scope.

Progress · Canonical IR supports variant tests and proof-checked payload reads, including branch exclusions, copies, joins and loop invalidation. Native emitters support read-only projections and Swift case accessors. Payload patterns now prepare as ordered variant tests, nested projections and scoped bindings before guards, including optional/recursive values and alternatives. Source payload declarations now preserve fields and type classes; derived copy/equality/order support payloads. Native checks include deep copy independence and recursive enums with and without finite values. Source constructors and nested payload matching now execute the sales-stage state machine and imported recursive enums across targets. Constructor/scope/exhaustiveness diagnostics and three-mode execution are covered. Source `is` tests and payload field reads now use stable-path variant facts, including optional chains, constructor tags, copied descendants, branch exclusions and invalidation. Canonical snapshot equivalence preserves original-subject proofs through matching until either value changes. Narrowed payload writes now preserve value independence through scalar, nested, indexed, optional and imported enum places. Rust uses mutable projections, TypeScript/Kotlin rebuild shared enums, and Swift accessors empty private enums and restore their case; canonical public enums retain the required Swift-only copy sites. Raw-value enums from SYN5 now execute `.raw`, typed `from` and fresh declaration-ordered `all`, with declaration diagnostics, literal-to-variant fixes, raw text output and native Rust/Swift/Kotlin accessor APIs plus TypeScript raw unions. The enum gate covers all three modes on four targets; direct native consumer checks are in `ci/test_raw_enums.py`. Source `public` admission and user mutable calls remain assigned to their later task cards; optimized ownership remains with M2-14–M2-16.

Verification · rust, feature

### M2-10 · Implement generics, capabilities and methods

- Repository **canoa**
- Prerequisites **M2-09**
- Reserve **core**
- Read types-and-checking §§6, 10–13 · TYP7 · SYN12
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Resolve scoped type parameters, explicit arguments and inference across modules. Check capability requirements and generic bodies.
2. Implement impl lookup, self methods, derived functions and Display. Preserve type arguments through lowering and target-specific bounds.
3. Exercise generic records and enums, ambiguous calls, unsatisfied capabilities and incompatible method receivers.

**Acceptance**

- [x] A generic collection helper with a record payload behaves identically on four targets. Bad calls fail in Canoa before native compilation.
- [x] A signature change invalidates importers. Capture emitted size for C-13.

Progress · Partial local implementation: native generic functions, Comparable and Hashable generic constraints (CN2501), user impl blocks (self/&self methods, static impl functions, impl const constant & lazy bindings for generic & non-generic owners), optional/default/rest parameters (CN2602/CN2603/CN2605), and private/exported generic records and enums preserve applied payloads, copies, equality, Display bounds, optional rules and caller dictionary indices across all four targets. Generic Show/Inner templates are emitted per declaration without expanding applied type families. Contextual generic record literal inference, distinct char values and scalar ordering pass focused tests and strict native probes. LSP invalidation, declaration mirrors and real VS Code suggestions pass locally. Non-generic same-file type aliases (`type Score = int`, to arrays, tuples, shapes, maps and optionals) expand where written, with the CN2118 alias cycle, on Rust and Swift. An alias may take type parameters and name types of other modules; each use is replaced by its target before any check, its written arguments keep the count and bound errors, and `T??` through an alias is CN2103 (run/types/aliases-generic, check/types-alias-arguments.cn). A generic record or enum may contain itself, also through another type, with its values, copies, equality, display and matches (run/types/generic-recursive, check/types-generic-recursive.cn); one whose type arguments grow at each step, such as a `Nest<T>` with a `Nest<T[]>`, stays refused, because the specification does not say what it means. A generic record takes field defaults, computed for each literal with its type arguments (run/types/generic-record-defaults), and a type parameter may be a Map key or a Set element of a declaration on every target (run/types/generic-key-fields). A call that comes back to its own function with larger type arguments each time, as in `nest([value])`, is CN2699, also through other functions and modules; recursion with other type arguments that reaches an end runs (run/types/generic-recursion). A generic record or enum with an unused type parameter stays CN2699: rustc rejects it (E0392) and rust.md gives no form, so it waits on conflict C13 (tests/diagnostics/conflicts). `impl Interface for Type` is [next] (TYP7). An `impl` that names an alias is the error `impl-on-alias` (check/types-impl-on-alias.cn). A `public` generic record or enum and a `public` generic function run on four targets in five modes (run/ffi/public-types, run/ffi/public-generic-enum). The emitted size for C-13 is captured in labs/decided-forms. C-13 is measured on the output of the compiler (labs/decided-forms): with 400 record types that no code compares, orders or prints, emitting every derived function makes the native compile 1.65 (kotlinc) to 5.73 (rustc -O) times slower and the module 5.2 to 8.5 times larger; in canoa-crm and examples/shared the unused derived functions are 2 to 18 percent of the module bytes. TGT3 stays. Acceptance verified on 2026-12-21. Generic helpers with record payloads give the same output on the four targets in five modes (run/types/generic-records, generic-enums, generic-comparable, generic-key-fields, generic-record-defaults); wrong calls are Canoa errors before any native build (check/types-generic-*.cn and the bound errors of CN2501); a change of a generic signature rechecks the importing module, and a later change of the body alone leaves it clean (canoa_project test generic_importers, new); the emitted size for C-13 is in labs/decided-forms. On 2026-12-21 the owner adopted conflict C13 (a): a record or enum with an unused type parameter compiles on the four targets (Rust `cn_marker: PhantomData<fn() -> T>` and impls without its bound, rust.md 5.1 and 5.2, CD-rust-27; run/types/unused-type-param in five modes), and `impl Interface for Type` is [next].

Verification · rust, feature

### M2-11 · Implement Result and propagation

- Repository **canoa**
- Prerequisites **M2-10**
- Reserve **core**
- Read execution §§5–6 · ERR · prelude-and-std
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Connect the ordinary generic Result enum and its prelude constructors. Implement try typing, early return and matching.
2. Preserve evaluation order, cleanup and the distinction between expected failure and traps.
3. Cover Ok, Err, a void success, nested calls, illegal propagation and mismatched error types.

**Acceptance**

- [x] A failing expression skips later effects exactly once and returns the expected payload. An actual trap retains its specified exit.
- [x] Measure the ordinary enum representation for C-12.

Progress · Partial local implementation: canonical Result constructors, copies, equality, matching, synchronous same-error try (including void success), and Result.ok()/Result.err() with TYP4 and void-value diagnostics pass on all four targets in three modes. Opaque Error construction, read-only properties and equality/display pass native, service, mirror and real editor checks. Closed primitive and aggregate error conversion, including char, pass strict native probes on all four targets. Result.map()/mapErr() run their callback at most once, change one type argument and copy the carried payload; a `map` callback that returns nothing gives a `Result<void, E>` (run/types/result-map-void), and one of an array is `void-value`. `try` converts a declared generic error type to Error by its declared name (run/errors/try-generic-error). An error type that is a bare type parameter, or a structural type that holds one, still has no conversion: its name is known only at run time, and no hidden parameter of TYP13 carries a type name (conflict C18, tests/diagnostics/conflicts). These forms, remaining backlog diagnostics and native/JSON boundaries remain gated. Rust borrowed-string argument and escaping getter materialization retain documented linear costs; full M2-11 and production acceptance remain open. C-12 is measured on the output of the compiler (labs/decided-forms): the ordinary enum costs 1.28 times the bare form on Node and on the JVM with the callee out of line, and 0.99 to 1.05 times on Bun and on the inlined JVM path. ERR1 stays. Acceptance verified on 2026-12-21. A failing `try` skips the later effects once and returns its payload, in lists, loops and conditions (run/errors/result-propagation), and a real trap keeps its exit 70 and message (run/errors/result-trap); C-12 is measured in labs/decided-forms. A converting `try` on an error type that is a type parameter waits on conflict C18.

Verification · rust, feature

### M2-12 · Implement ordered maps and sets

- Repository **canoa**
- Prerequisites **M2-10**
- Reserve **core**
- Read TYP5 · STR5 · prelude-and-std
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Enforce key eligibility, optional lookup, ordered iteration, insertion, update and deletion. Implement the complete specified method set.
2. Use scalar string equality and compatible hashing including L7 findings. Enforce size limits and value copies.
3. Cover duplicate keys, delete then reinsert, invalid bracket access, nested payloads and unsupported keys.

**Acceptance**

- [x] Goldens verify order and lookup across all runtimes with Unicode edge cases. No source alias leaks after a value leaves the map.
- [x] Compare map-cache results with its reference.

Progress · Partial local implementation: ordered Map<K, V> and Set<T> with Hashable key/element constraints, insertion-order preserving update/delete+reinsert, Optional value collapse, structural Copy, order-independent Eq, Display formatting, for..of snapshot iteration, and constraint-not-met/map-index diagnostics pass across all four targets in three modes. Map.forEach/Set.forEach execute with lambda and named-function callbacks. `m.get(k)!` is a place (run/types/map-entries, run/traps/map-entry-absent, check/map-entries.cn): a change reads the entry into a variable and moves it back; Rust and Swift copy the value at the read. An `&` loop over an entry and an optional chain that changes one work the same way, and each exit of the loop stores the entry (run/types/map-entry-changes). Swift keys are CnKey and compare strings by scalars; Map and Set nest in every compared and displayed type (run/types/map-nested). A new entry of a `Map` or a `Set` tests the size limit 2^31 - 1 on TypeScript (`m.set(k, v).size > 2147483647 && cn_sizeLimit()`, typescript.md 7.12), Rust and Swift; the JVM bounds Kotlin itself (TYP5; `canoa_project` test `size_limit`). The map-cache benchmark comparison remains open: on this powersave host (not gate evidence) it is within budget except Swift (2.15 times). On 2026-12-21 the Swift gap is attributed (conflict C22, item 3; scratch copies at n = 10,000,000, not gate evidence): the generated program takes 2.37 s against 1.15 to 1.21 s for the reference; the two key templates as interpolation take 1.68 s, and with a first test of representation in `cnStrEq` 1.45 s (1.22 times, budget 1.5); the layout of TGT3 costs at most 0.1 s. Both changes wait on the Swift target lead (C22). On 2026-12-21 run/types/map-unicode-keys (new, four targets, five modes) checks keys by scalars: composed and decomposed `é` are two keys, an astral key and U+FFFF, insertion order after delete and reinsert, a Set with duplicates, `char` keys and the display of each; a record read with `rows.get(k)!` and changed stays apart from the map. **Bug found and fixed the same day:** `let list = rows.values()` with `rows` used later, then `list[0].name = "Cid"`, changed the record inside the map on TypeScript and Kotlin. Rule **Stores** of values-and-ownership 7.7 (CD-ownership-38) makes the kept parts one copy of the call. Now `map.keys`, `map.values`, `map.entries` and `set.values` carry `consuming` in `canoa_ir` intrinsic.rs, as the table of 7.7 lists them; the listing that lowering makes for a `for ... of` or a `forEach` over a map or a set has a made origin and records no copy, because each round gets a view (4.1, rule **Callbacks**); and `FileIr::listing_copy` tells the TS and Kotlin printers, the cleanup step and the hidden-parameter step that a written listing prints a copy of its result when a part needs a value copy (a list of strings is new already and is not copied again). run/types/map-unicode-keys checks the alias again, and run/types/map-listing-copies (new) covers a generic `Set<T>`, a parameter, a loop, `forEach`, display and equality on four targets in five modes. Fourteen corpus and std cases gained the copy lines of their written listings (each checked: a `keys()`, `values()` or `entries()` call of the source with a receiver used later or a read-only parameter). The IR validator (V5) rejected a consuming listing of a payload that `is` narrows through a view binding of `match` (`.Ok(value) => if (value is .Many) { for (... of value.items.entries()) }`), already for array `entries` before this change: the pass moves the forwarded place `subject.Ok.value.Many.items`, and the proof checker did not know that the view names that place. canoa_ir validate/proofs.rs now records an equivalence for each view binding of a pattern, valid from the match on, so the narrowing proves the moved place; run/types/narrowed-view-listing (new) covers arrays and maps on four targets in five modes, and m1_properties validates its IR. TGT3 on Swift (CD-swift-29, swift.md 7.6): the printer writes `m.set(k, E[m.get(k)])` with one whole map, one whole key, a value that is not optional and pure bindings as `m.cnSetWith(k) { (cn_v: V?) -> V in ... }`, and the runtime `CnMap.cnSetWith` claims the slot with one hash lookup; `cnSet` uses it, so every write of a key is one lookup (canoa_emit_swift test a_map_update_with_one_key_is_one_lookup; the run area passes on Swift in five modes with the form in its word counts). map-cache on Swift went from 2.21 to 1.97 times its reference on this powersave host (not gate evidence); most of the rest is the byte writer of the two key templates (spec row 18, about 0.13 s of 0.62 s at n = 3,000,000, against string interpolation), and a writer with one allocation through `ManagedBuffer` was slower. TGT3 on Rust (rust.md row 193): the same statements print as `{ let mut cn_e = m.entry(&k); let got = cn_e.get(); ...; cn_e.set(v); }`, and the runtime `CnMap::entry` finds the slot once and clones the key only when it is new; a key that is a string parameter or alias stays a read and a write on Rust, because it may be a `&str` and `entry` takes `&String` (found by run/functions/mut-params in the facts-conservative mode). Both printers take the statements from one matcher, `canoa_ir::map_update` (up to two copies of the key, the read, pure bindings that read neither the map nor an alias and do not move the key, and the write, with no binding named after it). run/types/map-update-one-lookup passes on the four targets in five modes: three of its updates take the form, and two stay a read and a write because the value reads the map again or the keys differ. map-cache on this host: Rust 0.95, Swift 1.99 times the reference (not gate evidence). On 2026-12-21 the owner adopted conflict C22 (a) and (d) (commit e23cf3e): a Swift template value with `string` and `int` holes is interpolation and `cnStrEq` answers `true` for the same representation; map-cache on Swift is 1.22 here (budget 1.5; not gate evidence). The budget item still counts only on canoa-bench. On 2026-12-22 a map has the text of STR7, `Map { "a": 1 }`, on the four targets (it had no inner spaces), and an empty `Map` or `Set` as an argument of generic code compiles on Swift (run/types/empty-map-argument). On 2026-12-22 map-cache was compared with its reference in two complete runs on the computer that the owner chose: 0.78 to 1.29 times in time on Node, Bun, Rust, Swift and Kotlin, limit 1.5 (benchmarks/RESULTS.md). Acceptance verified; the gate still counts the budget only on the machine of testing 12.4.

Verification · rust, feature

### M2-13 · Implement closures and module state

- Repository **canoa**
- Prerequisites **M2-11, M2-12**
- Reserve **core**
- Read values-and-ownership §§6, 13 · execution §4 · MOD · TYP
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Type function values, lambda parameters, captures and callbacks. Implement lexical binding, shared mutable cells and escaping lifetimes.
2. Add module state initialization, cycles, lazy access and isolation per target. Propagate effects to invalidate refinements.
3. Cover loop captures, two closures sharing a variable, cross-module reads, recursion and callbacks that reenter state.

**Acceptance**

- [x] Observe one initialization and the prescribed capture behavior on every target. Cycles produce the specified error or trap.
- [x] No Rust borrow panic or Swift exclusivity failure. Capture tests cover independent copies and shared variables.

Progress · Partial local implementation: private scalar module variables with literal initializers and local lambdas execute across all four targets in all three modes. Lambdas take expression or block bodies, infer their result from the expected type or the returned values, nest, and capture read-only locals of any copyable type by value. Function types work as parameters, locals, results, record fields, array elements, optionals and module variables. A lambda value is its lifted function with its captures applied (TypeScript, Swift and Kotlin closures, Rust `Rc<dyn Fn>`). Each local `let` that a lambda value shares is an explicit cell of the IR (`Type::Cell`, `Step::Cell`): `{ v }` in TypeScript, `CnVar` in Swift and Kotlin, `Rc<RefCell<T>>` in Rust, where every borrow ends before other code runs (cases run/types/closure-cells, closure-values and closure-nested, check/lambda-values.cn). CN3008 forbids a function in a shared variable. A function that takes or calls a function value is not free, so Swift prints it on the main actor; the facts keep every function parameter as kept, so an only-called parameter also allocates. The @called prelude parameters (array, map, set and Result callbacks) also take capturing lambdas and function parameters. LSP lambda scope/types and public isolation witnesses pass. A lambda written at a @called argument reads and changes captured `let` variables, calls other local lambdas and function parameters, and works in generic functions: the lowering inlines it at its call. A lambda bound to a name is a lambda value (VAL7), so a `let` that it changes is a cell and its call is a wild point: program 5 of values-and-ownership 12.5 gives `const snapshot = user` the reason `shared-across-call`. Lambdas read and write module state; a call ends the narrowing of a shared local (VAL1). Function values are arguments of generic functions: lambdas are typed in the rounds of types 6.4, step 7 (check/generic-lambdas.cn, with the page of CN2307), and Rust adapts the views that a `T` has there (run/functions/generic-function-values and generic-function-views). A lambda value in a generic function is lifted with the type parameters of that function and takes its dictionaries, and a function result converts its views in Rust (run/functions/generic-lambda-values). A `try` in a lambda that is written in place leaves that lambda only, also when it names an `&` place (run/functions/lambda-try-places). `map`, `flatMap`, `reduce` and `mapErr` take their type argument from the call or from the expected type (run/functions/callback-type-arguments). A function value inside a type that has a type parameter remains outstanding. Module state takes every supported type and initializer: lazy cells run once at the first use, cycles and failed initializers trap, exported `let` bindings are written from other modules (`cn_set_<x>` on TypeScript), and parts of state change in place. CN3104 follows the three rules of execution 4.5. A parameter of a lambda may be a pattern (run/functions/lambda-patterns). In Rust a module binding has its `UPPER_SNAKE` name (CD-rust-3), so a parameter, a local or a pattern may have its Canoa name; before this, rustc refused such a program (run/modules/state-names). `rust-name-collision`, `rust-local-name` and `rust-child-module-name` have cases and pages. `public-binding` has its case and page (check/public-binding.cn); a valid `public const` waits for the native names of M4. A top-level binding with a pattern is one lazy cell with one reader for each name (run/modules/state-patterns, run/traps/state-pattern-cycle, check/modules-state-patterns.cn). `spawn` in the text of a top-level initializer is CN3010 also in the body of a direct lambda, and not in the body of a lambda value (VAL8; check/initializer-spawn-lambda.cn). A projected read of non-plain Rust state borrows its cell in a statement that runs no user code, no function value and no wait (rust.md 7.5, rule 2): `store.items.length` reads through `cn_view_store()` with no copy of the root, and a statement that calls user code keeps the copy of rule 1 (canoa_project test state_borrow). A lifted lambda takes a cell that its body only reads and writes as `&RefCell<T>`, with no `Rc` (TGT3, "Reference counts"); a cell that the body captures again takes the clone that the capture binds, `Rc<RefCell<T>>` by value (run/types/closure-nested, run/async/lambda-shared). The output of every run case in three modes now holds `Rc` only in the forms of TGT3; the check reads a parameter of a function head as a local and skips the raw text of the cases (ci/gate_steps.py). Acceptance verified on 2026-12-21. Module state initializes once (run/modules/module-state); captures keep independent copies and share variables as specified (run/types/closure-cells, run/types/closure-values); cycles trap or are errors (run/traps/state-cycle, run/traps/state-pattern-cycle, check/inference-cycle.cn). Re-entry into state passes on Rust and Swift without a borrow panic or an exclusivity failure, which would end the case another way (run/modules/module-state, run/functions/lambda-state, canoa_project test state_borrow).

Verification · rust, feature

### M2-14 · Enforce places, views and mutation rules

- Repository **canoa**
- Prerequisites **M2-13**
- Reserve **core**
- Read VAL3–VAL13 · values-and-ownership §§4–9 · ir
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Model roots, projections, overlapping views, temporary lifetimes and left-to-right evaluation. Implement & parameters, calls and mutable traversal.
2. Reject unsafe overlap and dead changes. Emit W3 and other specified messages with exact spans.
3. Start with copy-at-store semantics and conservative call effects. Replay the ownership lab counterexamples.

**Acceptance**

- [x] Paired positive and negative cases cover siblings, repeated indices, nested stores, capture and reentry.
- [x] The plain path matches expected output and trap points across targets. Every VAL13 error has a fixture and page.

Progress · Partial local implementation: `&` parameters, `&self` methods and `&` arguments run on all four targets in three modes (cases run/functions/mut-params and mut-places): nested places, two places of one call, generic and cross-module callees, narrowed optionals, `&` loop variables and module state. A module variable that the callee can reach by name is copied in and out; every other place is changed in place. An `&` loop over a shared variable that its body can reach walks a copy, which every exit of the loop stores back (run/functions/mut-loop-shared). A `try` in a function with an `&` parameter returns the changed values with the error on TypeScript and Kotlin (run/functions/mut-try). TypeScript and Kotlin return the values that do not pass themselves (ir 11.4, row 7) in a tuple instead of the named record cn_holder_<f>, and Kotlin strings use the same path instead of a StringBuilder, so a loop of appends through `&` is linear in the text for each call. X1, X2, X5, amp-missing and amp-function-value have a fixture (check/mut-arguments.cn) and a page. `&` parameters of public functions have the native entries of the FFI9 table on four targets: `&mut T`, `inout T`, the VAL6 holder on TypeScript and Kotlin (canoa_project native_api heads of take_first and refill; run/ffi/public-types push, shift, trade, tail). X4 is reported for an `&` argument of `spawn` (check/async-tasks.cn). The ownership lab replay runs as run/ownership: seven of the eight programs give the copies of values-and-ownership section 12; program 8 waits on conflict C12. A local that a lambda value shares is a shared root for X1 to X3 (check/lambda-values.cn). dead-change and W3 read the liveness of the flow graph (check/dead-changes.cn). W3 gives no hint when the source of the copy is read-only, because the `let` is then the way to change the value. Acceptance verified on 2026-12-21. Paired allowed and refused cases cover siblings (check/mut-arguments.cn), repeated indices (check/ownership-x1.cn, check/ownership-x3.cn, run/ownership/c09a), nested stores (check/mut-arguments.cn against run/functions/mut-places), capture (check/ownership-x5.cn, check/ownership-x2.cn) and re-entry (check/mut-arguments.cn, run/functions/mut-places, check/ownership-w1-*). The ownership-off mode, a copy at every store, gives the same output and traps on every target; each VAL13 error X1 to X6 (CN3001 to CN3006) and W1 to W3 (CN3101 to CN3103) has a case and a page under website/errors/.

Verification · rust, feature

### M2-15 · Wire ownership probes and copy reporting

- Repository **canoa**
- Prerequisites **M2-04, M2-14**
- Reserve **core, runner, cli**
- Read testing §§6.6, 8 · ir CD-ir-37 · VAL9
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `crates/canoa_conformance/`, `crates/canoa_cli/`, `tests/random/`

1. Implement check --copies, stable copy-site ordering and reviewed copies.txt data. Instrument TS and Kotlin only in runner probe builds.
2. Implement bounded SplitMix64 random programs and deterministic replay with minimized failures. Record the §8.3 async dependency for M5-04. Use seeds 1–200 in CI and the 10,000-seed nightly search of §8.3.
3. Connect real modes to the runner. Add a negative self-test proving an illegal alias changes the trace.

**Acceptance**

- [x] The same seed reproduces identical source. Probe pairs agree line by line and ordinary builds contain no probe output.
- [x] Report any portion of §8.3 pending async instead of silently weakening the corpus.

Progress · The random programs run: SplitMix64, one text for each seed, the seeds 1 to 200 in CI and the nightly search (`crates/canoa_conformance/src/random/`). They found that a variable which changes only through a computed index inside a lambda was not shared; run/functions/lambda-shared holds that case. The modes `probe` and `probe-off` run every case on TypeScript and Kotlin, and an ordinary build holds no probe (`canoa_lower` unit test `an_ordinary_build_has_no_probe`); the Kotlin host of run/async/extern-host now waits longer for a later id, so the probe lines of its two tasks keep one order. `canoa check --copies` lists each copy with its reason, its note and the take-over fix. Every run case outside the area `tests` has a blessed copies.txt (591 cases) and the runner requires it (`COPIES_REQUIRED`). `--self-test` proves that an illegal alias changes the probe lines of a TypeScript build. The lab copies were reviewed against values-and-ownership section 12: seven of the eight programs match; program 8 lists six copies, not five, because `const head = queue[0]` of module state has no Rust alias form across a call (conflict C12 of tests/diagnostics/conflicts/README.md). The hosted nightly search waits for the local fix of its tokio fetch and seed growth to be pushed.

Verification · rust, feature

### M2-16 · Solve effects and optimize safe copies

- Repository **canoa**
- Prerequisites **M2-15, M2-05**
- Reserve **core**
- Read values-and-ownership §§7–13 · architecture §§10, 17 · TEST7
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Implement local and transitive facts, recursion convergence, cache invalidation and conservative fallback.
2. Enable one proven move, alias, capture or consuming-call optimization at a time. Keep a unit test and benchmark for each.
3. Audit generated Rust reference counts, reentrant state and last-use decisions. Compare copy deltas against reviewed goldens.

**Acceptance**

- [ ] Optimized and oracle runs agree on results, traps and probes. Measure solver time against 10 ms and run the four linear-time inputs.
- [ ] Report copy improvements and any remaining slow paths without changing budgets.

Progress · Partial local implementation: a separate call-graph isolation/free proof now drives Swift isolation and recorded [free] signatures, including generated defaults. Ownership/copy facts remain conservative. The lint `filter-length` is reported with its safe fix (check/filter-length.cn). Full MOD7 optimization, probes and solver performance acceptance remain outstanding. Chain nodes (STD1, CD-ir-25) are on in every build: `filter`, `map` and `flatMap` steps with quiet lambdas, or with one loud lambda before an end that does not stop, run in the loop of `length`, `count`, `some`, `every`, `find`, `reduce` or of a collecting step, with no list between steps (`canoa_lower` unit test `chain_node`, run/std/chain-nodes). Program 2 of section 12 now has its two copies. The ends `join` and `includes` and a `for` over a chain keep one loop per step. The validator matches the copy calls of a type parameter with their entries (V8), so the pass keeps the entry of `firstOf` in program 6. A value moves out of a payload (values-and-ownership 4.8 and 9.9): a store from a pattern binding moves when the subject is a temporary, or an owner local that nothing reads after the store. Rust takes the part out with a by-value `match`; Swift prints `(consume x)` before the payload accessor and `consume p` for a whole `consuming` parameter that moves (TGT4); TypeScript and Kotlin keep the reference. Program 7 with the take-over line (run/ownership/07-state-machine-take) has the nine copies of section 12.7, and 14 run cases lost a copy out of a temporary payload (copies.txt blessed again; every mode passes). The benchmark `state-machine` now starts `step` with the take-over line that lab L6 chose. Local runs on this powersave host (not gate evidence) moved its time ratios from 3.9/25.4/536.6/135.3/8.9 (Node/Bun/Rust/Swift/Kotlin) to 0.83/1.32/0.93/2.0/0.91. The Swift writer storage and the JSON reader fields are `@exclusivity(unchecked)` (CD-swift-17). Rust prints a loop that moves each element of a dead list into one push on a new list as the consuming chain form of rust.md section 9 (`xs.into_iter().map(...).collect()`, canoa_project test consuming_map); reducer-immutable at n = 5000 goes from 0.31 s to 0.09 s against 0.11 s for its reference (scratch timing, not gate evidence). derived-list stays above budget because of CD-ir-25 (conflict C14). A user `xs.push(v)` passes its values to the push as a list literal, as `@array.push(&xs, v)` of ir.md section 10.2, so every printer writes one push with no list in between; before, lowering put the values in a temporary list and every push allocated one (canoa_project test push_form). The Kotlin speed form of TGT5 (kotlin.md 15.4), which matmul on Kotlin needs, waits for conflict C15: a list that generic code makes one level down (`int[][]` from `T[][]`, `Box<int[]>`) or a function value with a list parameter has no form; kotlinc rejects the first without a cast, and with one the JVM throws ClassCastException (tests/diagnostics/conflicts, C15). On 2026-12-21 the owner adopted conflict C14 (a) (commit 443f76c): the lambdas of a chain that only overflow count as one lambda that is not quiet, and a `%` by a literal other than 0 is quiet (ir 10.2.10, CD-ir-25); derived-list fuses on every target, 0.75 to 1.13 here (budget 1.5). The owner also adopted C12 (a) and C15 (c), implemented in commits e1ec500 (a Rust guard for an alias of a top-level `let`, rust.md 7.5 rule 6) and efcf4f5 (the Kotlin list class only at the top of a place; matmul on Kotlin 4.52 here, budget 4.0). On 2026-12-22 the five modes agree on results, traps and probes on four targets (628 run cases each, none failed). Blocks, lambdas and form rows check and lower in linear time, with a benchmark of each pass (911a5c2). `s += e` on a string writes into the text on Rust, Swift and Kotlin (453f937), and a loop that reads or changes a top-level `let` is linear on Rust and Swift (581cf76). A slow path that remains: an append to a string in module state builds the text again on Rust and Swift. Open: the 10 ms of the solver, which counts only on canoa-bench. On 2026-12-22, on the computer that the owner chose: the facts step takes 8.1 ms (limit 10). The four linear-time inputs ran and 19 of 35 series miss the factor 1.10, by steps of 1.10 to 1.33; none is near quadratic (benchmarks/RESULTS.md). A private `let` with a literal initializer is now a plain binding (execution 4.1). Open: the linear-time contract. On 2026-12-26 the facts step takes 8.1 ms of its 10 ms, and 28 and 29 of the 35 series of the linear-time contract hold (benchmarks/RESULTS.md). Open: the other series (O25).

Verification · rust, feature, differential

### M2-17 · Implement integer parsing and interval optimizations

- Repository **canoa**
- Prerequisites **M2-16**
- Reserve **core**
- Read NUM1, NUM5 · numbers-and-text §3 · testing §§3.3, 5.10
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Implement int.parse and its edge table. Apply the accepted L8 proof classes to checked operations.
2. Keep the unchecked fast path behind proof, with the original operation as fallback. Test invalidation on effects and length changes.
3. Add interval_proof_marks snapshots with proof on and off, including matrix indices.

**Acceptance**

- [ ] All four targets pass the three index-rule cases and parsing limits. Scaled and side-effecting counterexamples retain checks.
- [ ] Numeric kernels match the references and meet the specified budgets.

Progress · `int.parse` and its edge table run on the four targets (run/numbers/int-parse). The interval analysis of numbers-and-text 3.3 is in the compiler (`canoa_lower` intervals.rs), and an operation without a proof keeps its check. The snapshot `interval_proof_marks` holds the marks with the proof on and off. The index-rule cases (`sum`, `scaled`, `put`, `matmul`) and the trap cases of a changed variable, an index range and a word overflow pass on the four targets in five modes; `scaled` and `put` keep their checks. An earlier note that the proofs remain was out of date. On 2026-12-22 the owner answered O21: `numeric-loop-int` judges L8, with its budgets unchanged. Open: the time budgets of `numeric-loop-int` and `matmul` on canoa-bench. On 2026-12-22 `numeric-loop-int` (0.97 to 1.32 times, limits 2.0 and 2.2) and `matmul` (0.84 to 1.78, Kotlin 3.24 of 4.0) are inside their limits on the five engines (benchmarks/RESULTS.md). matmul on Kotlin was 4.37: the overflow test of an index sum is now one sign test. Open: the same on a host that `ci/gate_steps.py` accepts, with the governor `performance`. On 2026-12-26 both are inside their limits on the five engines. Open: the same on a host that `ci/gate_steps.py` accepts.

Verification · rust, feature, differential

### M2-18 · Audit M2 parity and performance

- Repository **canoa**
- Prerequisites **M2-17, M1-06**
- Reserve **ci, runner, bench**
- Read testing §§8, 10, 12, 15 · ROAD M2
- Work area `ci/`, `tests/gates/m2.txt`, `tests/conformance/`, `benchmarks/`

1. Complete the 99 M1–M2 corpus entries plus index, ownership and trap fixtures. Add a real m2 branch to the gate script and CI.
2. Check every required mode and Rust Rc and Arc forms exactly as §15 specifies. Run all ten workloads, C-12, C-13 and solver budgets.
3. Publish a clause-by-clause evidence table. Assign uncovered behavior to its feature owner.

**Acceptance**

- [x] Missing cases, modes or measurements are explicit failures. Unsupported gate invocations cannot count as evidence.
- [x] Record remaining cross-milestone obligations separately and leave met.txt for sign-off.
- [x] This card closes the audit when all currently executable checks pass and every cross-stage exception has an explicit owner. Only M6-06 can close those exceptions after full evidence.

Progress · Audit run on 2026-12-21: survey/audit-m2-parity.md in canoa-specs. Of the ten M2 gate items that run on this host, labs fails (L8 not evaluated) and the other nine hold, with the new map case blessed since; benchmarks and the facts step need canoa-bench. The reference-counts step now reads only the Rust projects written by the current invocation, so stale folders of earlier runs cannot fail or pass it. The audit found one M2 behavior bug, a map listing that kept aliases on TypeScript and Kotlin, fixed the same day (M2-12). The card stays open for L8 and the fixed-host items. numeric-loop-float on Kotlin (2.17 times against 1.1 on this host) misses because its `while` counter is a `Long`: only range loops take the `Int` counter mark (conflict C21, which isolates the cost at 185 against 84 ms). recount on Kotlin measured 1.45 against 1.5 here. Reran on this host: tree-leaves passes on Node 1.10, Bun 1.39, Rust 1.01 and Swift 1.18 (budget 1.5), Kotlin 1.57; reducer-in-place passes on Bun 1.03, Rust 0.97 and Kotlin 1.00 (budget 1.1), Node 1.15 and Swift 1.36 do not. The Swift template writer (IR row 18) is a large part of the Swift misses of reducer-in-place and map-cache (conflict C22). The Node miss of reducer-in-place (1.15 and 1.19 in two bench runs here) is at the edge of the budget: scratch copies of the generated program, run interleaved with the reference (median of 15 at size 3,000,000, Node 26.14, this powersave host, not gate evidence), gave 1.11 as generated, 1.02 with the overflow checks of `int` removed and 0.99 with the index checks removed. So the gap is the traps that the language specifies, and only a proof can drop them (the interval proof of L8, whose scoring waits for the language lead, M2-03); the budget is judged on canoa-bench. Swift attribution of reducer-in-place on 2026-12-21 (conflict C22, item 4; n = 10,000,000, interleaved medians, not gate evidence): generated 167 ms against 123 ms for the reference; the template as interpolation takes 147 ms, and native `+` and `*` in place of the range tests of `int` 136 ms; about 12 ms stay unattributed. The template waits on the Swift target lead (C22) and the range tests on the L8 interval proof (M2-03). On 2026-12-21 the owner adopted C21 (b) (commit 4a50de1): numeric-loop-float bounds `n` with a `trap` branch and counts with a range loop, Kotlin 0.99 here; and C22 (commit e23cf3e): reducer-in-place on Swift 1.23 and state-machine 1.52 here (budget 1.1); the rest of reducer-in-place is the specified range tests of `int` (L8, M2-03). On 2026-12-22 the run area passes in five modes and the check area passes with strict coverage by results. The labs item (L8), the benchmarks and the facts step stay open for the language lead and for canoa-bench. On 2026-12-22 the owner answered O21: `numeric-loop-int` judges L8. The card stays open for the items of the fixed host only. Acceptance verified on 2026-12-22 at 527d6aa. `ci/gate_steps.py m2` holds corpus, traps, copies, random, ownership, index-rule and forms; the item `modes` ran as one command for each mode, 628 cases in each of the five with no failure, and `reference-counts` holds on fresh Rust projects of three modes. The items `labs` (L8), `benchmarks` and `compiler` fail and name canoa-bench. Their owners: M2-17 for `numeric-loop-int` and `matmul`, M2-12 for `map-cache`, M2-16 for the other workloads and the facts step, and the owner of the project for the machine. `tests/gates/met.txt` stays empty; the M2 gate is not met.

Verification · rust, differential, audit

## M3

### M3-01 · Complete fixed-width numbers and conversions

- Repository **canoa**
- Prerequisites **M2-18**
- Reserve **core**
- Read NUM · numbers-and-text · testing §15
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `benchmarks/numeric-loop-i32/`, `benchmarks/numeric-loop-i64/`

1. Implement remaining numeric types, literals, overflow, conversions, shifts and operators from the target tables.
2. Include TS bigint boundaries, signed extrema, float conversion failures and division corner cases. Generate deterministic operator fixtures from an independent oracle.
3. Measure i32 and i64 loops with equal work and release flags.

**Acceptance**

- [ ] The fixed-width-table case covers 200 pairs per operator and type plus boundaries. Results and traps agree across targets.
- [ ] Both numeric benchmark ratios meet their budgets.

Progress · `Math`, the members of `float` with `toFixed` and `float.parse`, and the conversions `int(x)`, `float(x)` and `char(n)` run on the four targets with the tables of numbers-and-text 7.3 and 7.4 as cases (run/numbers/float-parse, to-fixed, math, conversions; check/number-calls.cn). The eight whole fixed widths and `f32` run on the four targets with their literals, operators, conversions, `T.wrap`, `T.MIN`, `T.MAX`, patterns and traps (run/numbers/fixed-width-forms, fixed-width-values, run/traps/fixed-width-*, check/numbers-*). `ci/fixed-width-table.py` writes run/numbers/fixed-width-table, 200 pairs for each operator and type, with its output from exact integers. The `i32` and `i64` loops have programs, references and an exact digest test. On a host that is not qualified, Rust and Swift stay at 1.00 of the time of the reference and Kotlin at 1.07; Node takes 2.5 on `i32`, where the `int` counter with its overflow test is the cost (M2-17, L8), and Bun 1.14 on `i64`, where the `K_T` of `^` in numbers-and-text 5.2 is a second `asIntN`. The start memory of the TypeScript and Kotlin runtimes is up to 1.17. A fixed width stands in a public function with the range test of interop 9.3 (ci/test_public.py), and `Math.min(a, b, ...more)` takes its spreads (run/numbers/math-spread). These functions as values and the runs on a qualified host remain. On 2026-12-22 nothing changed: both budgets wait for canoa-bench. On 2026-12-22 both loops are inside 1.1 in time on Rust, Swift and Kotlin, and `i32` also on Node and Bun; `i64` takes 1.11 on Node and 1.14 on Bun. The start memory misses 1.1 on Node, Bun (`i32`) and Kotlin (benchmarks/RESULTS.md). Open: these misses. On 2026-12-26 both loops are inside 1.1 in time and memory on the five engines; `i32` on Bun is at the memory limit (benchmarks/RESULTS.md). Open: the same on a host that `ci/gate_steps.py` accepts.

Verification · rust, feature

### M3-02 · Complete Unicode text, char and Bytes

- Repository **canoa**
- Prerequisites **M3-01**
- Reserve **core**
- Read STR · numbers-and-text · prelude-and-std
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Fill remaining prelude declarations and implementations for char, scalar traversal, slicing, builders, conversions and Bytes.
2. Use L7 results for scalar identity and native boundaries. Test composed and decomposed text, astral values, empty buffers, invalid input and index bounds.
3. Verify formatting and parsing against NUM5 and STR tables.

**Acceptance**

- [x] The same samples produce the specified bytes or errors everywhere. Copied buffers remain independent.
- [x] Record text-scan and builder results against the reference.

Progress · The 28 methods of `string` run on the four targets by scalars, with the tables of numbers-and-text 9 and 10 as their case (run/text/string-methods), the traps of `split` and `repeat`, and `ts-string-split-empty` and the position and limit rows of SYN14 (check/string-calls.cn). On Rust the result of `slice`, the `trim` functions, `before`, `after`, `beforeLast`, `afterLast`, `stripPrefix` and `stripSuffix` is a `&str` in an append, a read-only argument, a receiver and the `const` of a `trim`, and so are the parts of a temporary `splitOnce`; it becomes a `String` where it is stored, returned, captured, passed owned or used as a key, and where its text changes or moves while it is read (rust.md 4.4, run/text/cut-views, crates/canoa_project/tests/cut_views.rs). A `const` of another cut than `trim` stores a new value (R5-017), and a cut of module state is owned. The other targets give owned strings. Two forms remain, each only for speed: the `Substring` of a cut in append position on Swift (swift.md rows 122 and 130 to 132) and the append forms `cn_<name>_into` of numbers-and-text 11.3. The builders of 11.2 are on: `canoa_lower` builders.rs makes a local that nothing reads before its last `+=` a writer on Swift and Kotlin, and an append to another local, to its field or to an `&` parameter grows the string in place on Rust and Swift (CD-numtext-37); TypeScript keeps `+=` (run/text/string-append, crates/canoa_project/tests/string_append.rs). 200,000 appends in a loop took 0.5 s on Rust, 1.0 s on Kotlin, 1.1 s on Node and 3.1 s on Swift with the start of the scratch build here (not gate evidence). `for (const c of s)` decodes the string in place on the four targets, as numbers-and-text 8.6 writes it (run/text/string-loop, run/text/string-loop-decode, crates/canoa_project/tests/string_loops.rs). No timing was taken for these loops or for the views of a cut; the timings below are older, local and not gate evidence. The lint `text-index-loop` and the rows `ts-index-of` and `ts-index-of-compare` with their fixes are checked (check/text-index-loops.cn, check/index-of-compare.cn). A `char` is its code point in TypeScript and stands in a public function with the test for a scalar value (run/text/char-values, ci/test_public.py). `Bytes` with `string.bytes` and `string.fromUtf8` runs on the four targets, public functions included (run/text/bytes-values, run/text/bytes-utf8, run/traps/bytes-index, check/bytes.cn); Rust copies at the last use where the table moves, and its JSON form is the base64 text of STD3 on the four targets (run/std/json). `TextWriter` runs on the four targets and writes the parts of a template straight into its buffer (run/text/text-writer, check/text-writer.cn); like a map, an `&` writer is returned and stored back on TypeScript and Kotlin, and `toString` always copies on Rust. A public function replaces an unpaired surrogate of its caller (ci/test_public.py). L7 and the benchmarks remain. text-scan recorded on 2026-12-21 against its references on the shared powersave desktop (diagnostic, not gate evidence): Node 1.14, Bun 1.46, Kotlin 1.07, Rust 3.42 and Swift 17.81 times the reference; `cnStrSplit` and `cnParseInt` on Swift now scan the UTF-8 bytes once and allocate the array once, which brings Swift to 10.83 with the same results (run/text, run/numbers, run/traps and run/std on Swift in five modes). The rest is the allocation of the parts that rust.md row 131 and swift.md row 128 specify, so the budget waits on conflict C19. The builder workload `render` (testing 12, the builder and append forms of STR4) recorded on 2026-12-21 on the same host, time ratio against the reference and budget: Node 1.35 (1.4), Bun 2.23 (1.4), Rust 1.14 (1.2), Swift 0.98 (1.4), Kotlin 1.25 (1.1); memory ratios 1.09, 1.17, 1.39, 1.51 and 1.14. Bun and Kotlin are over budget on this host; the gate needs the qualified host. On 2026-12-21 the owner adopted conflict C19 (a): on Rust a `split` that does not escape gives `&str` parts (rust.md row 131, CD-rust-26), text-scan 1.39 here (budget 1.5). On Swift the `Substring` parts measured slower (13.0 against 11.0), so Swift keeps `[String]` built by one scan (cnSplitParts), 8.54 here; the Swift form of text-scan is a question to the owner. On 2026-12-22 nothing changed: text-scan and builder count only on canoa-bench, and the Swift form of text-scan is a question to the owner (C19). On 2026-12-22 text-scan and render were recorded again against their references on the five engines, with what misses its limit (benchmarks/RESULTS.md). Acceptance verified, because it asks for the record; the budgets stay with the gates, and C19 with the owner.

Verification · rust, feature

### M3-03 · Complete grammar, diagnostics and safe fixes

- Repository **canoa**
- Prerequisites **M3-02**
- Reserve **core**
- Read SYN · grammar · typescript-forms · diagnostics
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `crates/canoa_fmt/`, `tests/format/`

1. Inventory each remaining 0.1 syntax rule and prelude operation by actual support. Implement remaining M3 forms in fixture-led batches, including TextWriter and remaining numeric, text and collection operations and preserve later-stage diagnostics.
2. Add SYN14 row tests, SYN15 cases and VAL13 coverage including both unary exponentiation examples. Test safe fixes, manual suggestions and formatter recovery.
3. Compare full tree text, significant tokens and a second format pass.

**Acceptance**

- [x] All row keys have their required examples. Formatting keeps the 52 goldens and every valid input is idempotent.
- [x] Rechecking after a safe fix removes its intended problem without changing unrelated source.

Progress · Every prelude operation of appendix A runs on the four targets. `Range` is a value with `reversed` and `step` (run/syntax/range-values, run/traps/range-step-*, check/range-values.cn); a loop over `(a..<b).reversed()` or over a literal step is a native counted loop. The runtime of TypeScript takes the last value from remainders, because `last - first` of the text in targets/typescript.md, section 12.9, is not exact beyond 2^53. A named function is a value in every form of types 10.6: static, generic, of the prelude, with a default or a rest parameter, `async`, and `from` of an enum (run/functions/named-values, check/functions-named-values.cn). `always-traps` covers the literal arguments of diagnostics 7.2 (check/literal-traps.cn). `sort(comparator)`, `toSorted(comparator)`, `sortBy`, `findLast`, `findLastIndex` and `compare` are in run/functions/array-sort-by and check/array-sort-by.cn, with the row `ts-sort-float`. A comparison of the declarations with appendix A found two wrong signatures, now right: `findIndex` gives `int?`, and `reduce` takes the function first and gives it the index. A comparator that names an `&` parameter stays CN2699. Every key of SYN14 has its row cases (267 folders check/syntax-ts-* and the like, with the message, the fixed text and the mark of the safe fix), and the runner does the steps of testing 4.5 on them: the first diagnostic, the code, the template of the message, the sample, each fixed text, and a second check after a safe fix. Each row of SYN15 has a case check/rejected-*.cn, and each error of VAL13 a case check/ownership-x*.cn; two cases with no mark hold what is legal. `gates/met.txt` does not name `m3`, so a new key with no case is skipped, not failed. Open: the formatter comparison of step 3 on every valid input, and the forms of 0.1 that still give CN2699. Acceptance verified on 2026-12-21. The rows of SYN14 have their cases, and the runner rechecks after each safe fix (testing 4.5). Test 3 of testing 3.4 holds: the 52 goldens of tests/format keep their output and format again to themselves (the `golden!` tests of canoa_fmt), and every valid `.cn` and `.canoa` file under tests/ and examples/ formats to the same significant tokens and tree shape and is idempotent (`formatter_preserves_the_valid_corpus_and_is_idempotent` in canoa_cli, which needs the workspace of canoa_project and so does not live in canoa_fmt; it runs in the formatter step of ci/gate_steps.py). The forms that still give CN2699 are outside the specified surface or wait for a decision: a Json constraint and an `&` function value at the boundary (C17, C16), an extern in an impl (O16), a `match` on a generic type with no end of applications (open question O15), and an import with no names of a Canoa module, which no rule of the spec defines; the other `later` calls of the checker are reached only from broken syntax.

Verification · rust, feature, audit

### M3-04 · Run test blocks from the CLI

- Repository **canoa**
- Prerequisites **M3-03**
- Reserve **core, cli, host, project**
- Read execution §8 · testing §9 · MOD4 · cli-and-projects §§4, 11
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `crates/canoa_cli/`, `crates/canoa_project/`, `crates/canoa_host/`

1. Implement discovery, filtering, test-only lowering, isolated execution, source locations and stable aggregation across targets.
2. Preserve stdout, traps and human and JSON reports. Reuse the existing build path and host boundary. Exercise the six cases with private declarations before public API support lands in M4.
3. Add pass, fail-message, trap-in-test, compare-targets, module-state and canoa-extension examples.

**Acceptance**

- [x] One command yields one result list across four targets. A failed test exits as specified, diagnostics point to source and state does not leak.
- [x] Ordinary builds exclude tests. Defer await-in-test only to M5-04.

Progress · Local synchronous test runner implemented: all four real scratch hosts pass debug/release, direct assertion continuation, helper traps/restart/state, copy isolation, exact aggregate/Unicode/NaN formatting, canonical target comparison and both alternate checking modes. Library/empty/dependency/host-required cases, real source-error preservation, JSON and normal-build omission pass. Strict Rust/Swift/Kotlin regressions pass; await-in-test remains with M5-04. Full milestone acceptance remains open. Acceptance verified on 2026-12-21. One `canoa test` lists every test with its four targets, and the human list equals the rendered report (ci/test_test.py; the cases of run/tests and the gate list tests/gates/m3.txt). A failed test exits 1, a source error keeps its code and points at the source line, each test starts from fresh module state after a trap, copies stay apart, user files are unchanged and dependency tests are left out (ci/test_test.py). An ordinary build leaves tests out: the IR of a normal build holds none (canoa_lower testing.rs), `canoa run` does not run them (run/modules/test-omission), and `canoa build` on each target now writes no name or body of a test (ci/test_test.py, new check; passed on the four targets). `await` in a test runs (run/tests/await).

Verification · rust, feature

### M3-05 · Emit source maps for generated TypeScript

- Repository **canoa**
- Prerequisites **M2-18**
- Reserve **core, project**
- Read architecture §14 · TOOL11 · targets/typescript
- Work area `crates/canoa_ir/src/writer.rs`, `crates/canoa_emit_ts/`, `crates/canoa_project/`

1. Trace spans from the typed tree through temporaries, legalize and printing. Implement Source Map v3 and link maps to outputs per spec.
2. Test UTF-8 offsets, UTF-16 columns, CRLF, empty final lines, synthetic helpers and multiple source files.
3. Exercise a real generated failure and map its position back to Canoa.

**Acceptance**

- [x] Map bytes are deterministic across directories as specified. Known locations round-trip correctly without mapping synthetic code to a misleading user token.
- [x] Supply reusable position fixtures for M5-06.

Progress · Partial local implementation: deterministic Source Map v3 encoding handles Unicode, CRLF, synthetic unmapped ranges and type erasure. Real service and Vite/Bun regression tests verify source contents and trivia-only map updates. Full prescribed position and host matrix remains outstanding. On 2026-12-21 canoa_project test source_maps (new) builds a real module with `é`, an emoji and a CJK character before the code: the map has the same bytes when the project root is another folder, every mapped segment lands inside its source line, a parameter, a template and an argument decode back to their source positions, and the function name, which has no entry of its own, maps to the start of its declaration and never to another token. M5-06 made its own position fixtures (ci/test_native_errors.py), so item (c) is covered there. These tests have run on Linux only; the macOS and Windows runs of testing 3.4 need the hosted CI after a push. Acceptance verified on 2026-12-21: (a) the same bytes from two folders (source_maps); (b) known positions decode back, and code with no entry of its own maps to the start of its construct, never to another token (source_maps, the service and Vite tests); (c) M5-06 reuses position fixtures (ci/test_native_errors.py). The snapshot tests that npm-and-vite section 11 names (the sample of section 5.8 and a character outside ASCII inside a type) ran on Linux, macOS and Windows in the green hosted CI of 6a82859 (`cargo test --workspace` on the three hosts); source_maps ran there too, in `cargo test --workspace` on Linux, macOS and Windows of the green hosted run 50806299415 (e89d5d1).

Verification · rust, feature

### M3-06 · Audit the full core before syntax freeze

- Repository **canoa**
- Prerequisites **M3-04, M3-05**
- Reserve **ci, runner**
- Read testing §§3–4, 10, 15 · ROAD M3
- Work area `ci/`, `tests/gates/m3.txt`, `tests/check/`, `tests/conformance/`

1. Wire M3 checks and add the 25 rewritten programs, 13 corpus negatives and six test scenarios.
2. Verify fixed-width coverage, formatter goldens, diagnostics and performance. Reconcile every normative syntax row with a test or later milestone. Track the syntax accepted by the parser for M5 separately from its availability in the checker.
3. Report remaining exceptions to the coordinator before declaring a syntax freeze.

**Acceptance**

- [x] List each passing gate item with evidence. Verify intentional failures fail the check and no gate case is xfailed.
- [x] A pending clause prevents a freeze claim. A documented M5-only feature dependency can remain open in this audit, with final verification in M6-06.

Progress · Audit done on 2026-12-21: survey/audit-m3-core.md in canoa-specs. `ci/gate_steps.py m3` holds 8 of its 9 items with 0 failed (run cases 70 passed, 0 xfail; check cases 675 passed, 0 xfail); the ninth, numeric-loop-i32 and numeric-loop-i64 inside budget, needs the fixed host. Intentional failures fail (ci/test_gate_steps.py, the bench pending test). Each content item of ROAD M3 has its evidence. The open items, each with its owner, prevent a freeze claim, and none is claimed: the two budgets (M3-01), the Rust `&str` view forms and in-place decoding loops (M3-02), text-scan (C19), `try` with a type-parameter error (C18), and the fixed-host baseline of L7. met.txt is unchanged.

Verification · rust, differential, audit

## M4

### M4-01 · Finish packages and incremental project builds

- Repository **canoa**
- Prerequisites **M2-18**
- Reserve **project, host, ci**
- Read cli-and-projects §§5–10 · architecture §§12–13 · PRJ4
- Work area `crates/canoa_project/`, `crates/canoa_host/`, `ci/test_watch.py`

1. Audit existing manifests, source discovery, dependency lookup and hooks. Implement missing package resolution, duplicate and cycle checks and native folder defaults.
2. Exercise changed signatures, body-only edits, stale outputs, source moves and config changes. Keep writes confined to owned outputs.
3. Compare watch rounds with one-shot builds on all targets.

**Acceptance**

- [x] A root package imports a shared package, invalid graphs report the correct path and rebuilding unchanged input writes nothing.
- [x] No user file is overwritten or removed. Record invalidation counts and byte parity.

Progress · Partial local implementation: dependency graph resolution, safe target layouts, root-only fmt/fix, native execution on four targets, editor dependency invalidation and watch recovery pass regression tests. `export { a, b } from` leads each importer to the module that declares the name, also through other re-exports and packages; TypeScript and its mirror print the line (run/modules/reexports, check/modules-reexports, ci/test_mirror.py), with CN2206 and CN4202. A module that reaches one with an error is not lowered, so the error is reported one time. `import * as m` gives `m.x` in expressions, types and patterns, with editor completion, hover and definition (run/modules/module-alias, check/modules-alias-errors); repeated import names are CN2001 and a pattern is a use of an import (check/modules-duplicate-import). A re-export from `std` is CN2204 (check/modules-std-reexport.cn, new), and foreign modules are covered (check/ffi-foreign-imports.cn, run/corpus/ts-import-forms, check/modules-foreign-reexport.cn). Remaining package/incremental acceptance and prerequisite integration are not signed off. Acceptance verified on 2026-12-21. A root package imports a shared package (run/modules/shared-package, canoa_project packages.rs, ci/test_packages.py); an invalid graph reports its path, such as `app -> a -> c -> app` (packages.rs, check/project-dependency-*); a second build of the unchanged root and shared package writes and removes nothing and keeps every byte, on the four targets (ci/test_packages.py, new check), as for one package (canoa_cli tests, ci/test_watch.py); no user file is overwritten or removed (canoa_cli tests, ci/test_packages.py). The memos now count what they make and what they keep (`Snapshot::memo_counts`, `Snapshot::facts_counts`), and canoa_project test recompute checks the rows of architecture 12.5: a body edit makes again only the edited file, a summary edit also checks its importer and not the other file, a second target prints each module once, a change of `debug` on Kotlin prints each module again, and a build with no edit makes nothing. Byte parity of watch and clean builds on four targets: ci/test_watch.py.

Verification · rust, init

### M4-02 · Expose public APIs and record signatures

- Repository **canoa**
- Prerequisites **M4-01**
- Reserve **core, project, cli**
- Read MOD2 · FFI9–10 · architecture §11.5
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `crates/canoa_project/`, `crates/canoa_cli/`

1. Distinguish private, export and public declarations. Implement native names, visibility, entry conversions, stable generic signatures and isolation.
2. Implement stage A and .canoa/api records for each target. Compare only after successful checks and report additions, changes, deletions and effect chains.
3. Add native callers and body-only edit regressions.

**Acceptance**

- [x] Native callers compile across all four targets. Pure body changes preserve signatures except specified effects.
- [x] check warns without writing records. build updates deterministically. sync verification continues in M5-07.

Progress · Partial local implementation: nongeneric public functions, native names, body-independent recorded signatures, sync, API-change diagnostics and C11 import-alias-shadow regression pass TypeScript, Rust and Kotlin (Swift skips conflicting same-module symbols under MOD5). Isolation-only body changes are tracked. Public records, enums and generic types with their functions cross the boundary on all four targets, with arrays, maps, sets, tuples, optionals, Result, Error, function values and changed parameters: native callers compile, run and trap on a value out of range at any depth, also when it crosses through a function value. A changed scalar comes back as the new value or in a holder on TypeScript and Kotlin (VAL6). A generic public function takes its hidden parameters, with the list factory on Kotlin; a public constant is a native constant; the fields of a public type and the constants have the native names of MOD5. A public alias and a public extern type are native aliases; Swift writes the native text of an extern type that is not public. Records of types, fields, variants and functions and the reserved or colliding native names of each are checked. A Json constraint and a changed function value (conflict C16) in a public signature are still refused (CN2699). A non-public extern type of another module crosses: Swift prints its native text there, with the Swift imports of its module (run/ffi/public-extern-other-module), and full milestone acceptance remains outstanding. Lifting the refusal of the Json constraint runs, but the entry then takes the writer and the reader as function values on every target, where the FFI9 row of a type parameter asks for a bound of the runtime on Rust and a protocol of the runtime on Swift, and puts them before the copy function on TypeScript; so the refusal stays until those forms exist. Those forms are missing inside the build too, as M5-08 records: a private generic function with a `Json` bound takes its codecs as `Rc<dyn Fn>` values on Rust, where rust.md gives the trait `cn_rt::CnJson` with `cn_jsonw` and `cn_jsonr`. A native caller meets the codec protocol of prelude-and-std 17.2 and 17.8 itself: on TypeScript and Kotlin it passes `cn_p<i>_jsonw: (w: CnJsonWriter, v: T)` and `cn_p<i>_jsonr: (r: CnJsonReader) => T` (typescript.md 5.5, kotlin.md 5.6), so lifting the refusal needs the writer and reader of section 17.8 in the four runtimes, with the runtime codecs of the prelude types, before any entry can adapt them. A changed function value has no row in interop 9.2 (conflict C16). The spec itself leaves that boundary open on TypeScript and Kotlin: interop 9.2, note 4 has a native caller pass the generated codec of its type, while ir 8.1, rule 7 and CD-ir-39 make every JSON item private to the modules that use it, so native code has no codec of a Canoa type to pass (conflict C17, tests/diagnostics/conflicts); the refusal stays until the language lead answers. On 2026-12-21 the owner adopted conflicts C16 (b) and C17 (c) (commit f6c8557): an `&` parameter of function type and a `Json` constraint at the boundary are the errors CN4014 `boundary-amp-function` and CN4015 `boundary-json-constraint` (interop 10.1, rules 12 and 13; CD-interop-48, 49), in place of CN2699; the JSON items of a `public` type for native callers are [next]. A function with `<T extends Json>` in the `impl` of a `public` type is still accepted, as before. On 2026-12-22 the acceptance is checked item by item. Native callers in TypeScript, Rust, Swift and Kotlin compile and run against the public functions (`ci/test_public.py`). `ci/test_sync.py` shows that a body edit changes no recorded signature, that `check` reports CN4501 and CN4502 and writes nothing, and that a second `sync` writes 0 files with the same bytes and times; `ci/examples.sh` rebuilds every example and compares the recorded APIs with git. The recorded `[free]` mark is the specified effect that a body can change (interop 10.2), and `api_check.rs` tests the text of its call chain.

Verification · rust, feature

### M4-03 · Deliver new, run and canonical starters

- Repository **canoa**
- Prerequisites **M4-02, M3-04**
- Reserve **init, cli, host, project, ci**
- Read cli-and-projects §§4, 9–12 · MOD3–4
- Work area `crates/canoa_cli/`, `crates/canoa_project/`, `crates/canoa_host/`, `ci/test_init.py`

1. Implement new and run for the current stage, selecting host toolchains and forwarding arguments and exit codes.
2. Exercise the exact canonical templates including public greet, string array args, ?? and test. Retire any interim M1 starter. Re-evaluate M1-02 against these results and close it as superseded only if the same regression passes.
3. Test both extensions, spaces in paths, occupied destinations, missing tools and read-only setup.

**Acceptance**

- [x] Untouched supported starters pass check, build and test. Run prints the expected greeting with and without an argument.
- [x] A second init preserves existing projects. A missing tool has a useful remedy.

Progress · Local run/new/init tooling implemented. Run passes all four native scratch hosts. Canonical init sources pass untouched Node/Cargo cn/canoa checks/builds/tests/public calls/default and Unicode arguments. New generates all six canonical templates offline, with mobile options, embedded verified Gradle wrapper/license, safe preservation, exact versions/names/extensions and JSON/human output. Swift/Kotlin/library greeting tests and real Swift/Kotlin host build/test/release/Unicode entries pass both extensions. Web/API/workspace language and full hosted-platform acceptance remain outstanding. Acceptance verified on 2026-12-21 with the current compiler, both extensions each: the untouched library, swift, kotlin, web and api starters and the shared, api, web, swift and kotlin members of the workspace starter pass `canoa check` and `canoa build` with 0 errors and `canoa test` with no failure (the library and shared tests run on Kotlin with Gradle 9.9.1 on PATH; without it the target is listed as not run with the remedy "`canoa test` needs Gradle for the target `kotlin`: a `gradlew` in the project, or `gradle` on `PATH`"); `canoa run` prints `Hello, world!` and, with `Ana`, `Hello, Ana!`, and a library gets the remedy to add `export fn main()`. `canoa new` into a folder that is not empty and a second `canoa init` refuse and keep the user's bytes. The hosted macOS and Windows runs of these starters belong to M4-07.

Verification · rust, init, feature

### M4-04 · Build the semantic editor service

- Repository **canoa**
- Prerequisites **M4-01**
- Reserve **ide, workspace**
- Read editors-and-lsp · architecture §§4, 12–13
- Work area `crates/canoa_ide/`, `Cargo.toml`, `Cargo.lock`, `deps.txt`

1. Add the allowed crate and snapshot-based queries for diagnostics, hover, completion, definitions and formatting.
2. Reuse parser recovery and type data. Keep open document buffers independent of disk.
3. Exercise incomplete expressions, shadowed names, renamed modules, imports and Unicode offsets.

**Acceptance**

- [x] Query tests assert exact ranges and symbol identities in both extensions. No editor-only type checker or filesystem access.
- [x] Measure cache hits and invalidate after edits to a dependency.

Progress · Partial local implementation: pure snapshot IDE queries provide typed completions, hover, definitions, formatting, signatures, symbols and safe fixes. Imported nominal and generic function types and all four native API hovers pass tests. Full prescribed query/cache acceptance remains outstanding. On 2026-12-21: `canoa_project` `Snapshot::memo_counts` and `facts_counts` count made and kept values; the recompute tests check hits on a repeated build and that an edit of a dependency package rechecks only its importers (body edit: only its file; signature edit: the importer, not the other file). `canoa_ide` `expected_enum` now covers context 5 (an operand of `==` or `!=`). Later on 2026-12-21, per editors-and-lsp 3 (`canoa_ide` rewritten around one `resolve` of a position and the head of a declaration taken from its source text, CD-editors-13; completion in `canoa_ide/src/completion.rs`): completion takes its context from the tree by rows 1 to 9, offers each row's groups in the spec's order with duplicates of label and kind left out, finds the expected enum by all nine contexts, and the server sends `sortText`, `filterText`, `textEdit`, `insertTextFormat` and `data`, with resolve taking the item at its index; hover answers an `impl` method (`impl Name` line, then the head) and a type parameter; definition is a list of `Location` (twins included; a shorthand field goes to its local; `null` when empty); signature help holds a call with no `)` and sends the doc comment; symbol ranges start at the doc comment, and a `test` named by a template keeps that name, its selection on the template; a lambda or a `match` arm with an expression body ends with its expression, so its names leave row 9 after it. Scenes in `crates/canoa_lsp/tests/scenes.rs` (47 now) pin each row, with unit tests in `canoa_ide`; `ci/test_lsp.py` and `ci/test_packages.py` now expect the head lines of sections 3.3 and 3.4 (`User.name: string`, `const count: int`) and pass against the new server. Spec gaps taken at their smallest reading: the left token of a completion is the token before the word being typed (read at the position, typing `user.na` would lose row 4); field and payload heads show the declared type; `raw`, `from`, `all` and shape fields have no head; a call of a type shows the head of its `construct`; a call of a variant (`.Ok(`) has no signature help, because step 2 of 3.6 names a declaration or a local; a method marked `@property`, offered as a field, keeps the head of its method with its `impl Name` line; row 2 writes module specifiers without the extension, as the example `./days`. The hover of a declaration that is `extern` and not `public` now has its native lines (interop 10.2, rule 6): `lower_api` with `ApiDecls::One` keeps such an `extern fn` with its own visibility and its native texts, `Snapshot::native_head` accepts it (and an `extern type`), and each `print_api` prints the head of the generated function for inline text, with the function the module file uses, or the head of the host function for the host form (`func deviceName() -> String`, `pub fn read_setting(key: &str) -> ::std::result::Result<String, impl ::std::fmt::Display>`, `func readSetting(_ key: String) throws -> String`), or for an `extern type` its alias or its entry (`UIView`); never `[free]`, and to no file. Tests: `canoa_project` `a_non_public_extern_shows_its_host_head_its_inline_head_or_its_alias` and the scenes `hover_on_a_non_public_extern_fn` and `hover_on_an_inline_extern_fn_and_an_extern_type`. The Rust head of a `public` host-form `extern fn` with a result `Result<T, Error>` now writes the error type `impl ::std::fmt::Display`, as the host function of interop 3.7 has it. More spec gaps at their smallest reading: on TypeScript the hover legalizes with `unused_private_items` so the private declaration survives cleanup (cleanup now reads that caps row, the same on every target); a Swift `extern type` shows its entry although the module file declares a private alias; the TypeScript alias has no final `;` and the Kotlin one keeps `private`, as their module files print them; a non-public inline Rust function keeps its Canoa name, as the module file prints it; Rust writes full paths. On 2026-12-21 the `[if <condition>]` marks of interop 10.2 rule 4 are written on the four targets, after `[free]`, for the recorded API and the hover entries of rule 6: `lower_api` takes the target and the configurations, replaces each name with one value in every configuration of the target by that value and simplifies by step 2 of 7.2 (`false` gives no entry, `true` no mark), and `api_check` reads them back, so a change of the condition alone is the warning CN4501 (tests in canoa_lower, the four emitters, canoa_project `native_api` and `api_check`, the LSP scene `hover_on_a_public_declaration_under_if_shows_its_mark`, check/project-api-changed and ci/test_sync.py). Two readings: `lower_api` of architecture 11.2 has no target or configurations (marked `spec gap` in the code); and the checker builds the `#else` of `!C` as `C` and a repeated nested condition once, where the literal rule gives `!!C` and `C && C`. All steps and acceptance items now have tests; the `met` mark is left to the owner of `tests/gates/met.txt`.

Verification · rust

### M4-05 · Connect LSP and VS Code

- Repository **canoa**
- Prerequisites **M4-04, M3-03**
- Reserve **ide, workspace, cli, host, editors**
- Read editors-and-lsp · testing §§3.4, 12.6 · TOOL7
- Work area `crates/canoa_lsp/`, `crates/canoa_ide/`, `crates/canoa_cli/`, `crates/canoa_host/`, `editors/vscode/`, `Cargo.toml`, `Cargo.lock`, `deps.txt`

1. Implement stdio lifecycle, incremental document changes, diagnostics, cancellation, completion, hover, definition and formatting.
2. Adapt existing syntax support and executable discovery. Test stale responses and multi-file edits.
3. Script both memory and real stdio scenes on both extensions. Build the specified 500-module latency fixture.

**Acceptance**

- [x] All prescribed scenes pass and stale diagnostics never replace newer edits. Measure edit-to-diagnostics against 50 ms under §12.6.
- [x] Report any host limitations and exclude foreign engine features until M7.

Progress · Partial local implementation: stdio lifecycle, cancellation, unsaved multi-root snapshots, Unicode, safe fixes and save-only native TypeScript checks pass, with real VS Code and Zed host evidence. The full TEST4 rich fixture now checks/emits: in-memory edit max 12.63 ms, stdio max 13.32 ms on the local machine. Qualified hardware, same-CPU baseline and full prescribed scenes remain outstanding. On 2026-12-21 crates/canoa_lsp/tests/scenes.rs (new) runs 34 in-memory scenes of editors-and-lsp 5.1 with `Idle::Manual` and inline `expect-test` snapshots, each checked against the spec: process 6, sync 3, queue 4, tiers 1 (both extensions), project 2, root packages 3, positions 1, completion 4, hover 3, signature help 1, formatting 1, code actions 2, stage B 3. Open, close and change no longer send `workspace/diagnostic/refresh`; only the end of a job does (2.4, 2.6 rule 7). Rows not covered, with the observed answer, are listed under M4-04; the error rows need a way to make a handler panic, and an argument other than `--stdio` is outside `serve`. `ci/test_lsp.py` now runs in the Linux CI job. Later on 2026-12-21 the row `errors` of 5.1 has its scenes, in `crates/canoa_lsp/tests/faults.rs` (its own process): a feature `fault` of `canoa_base`, which only the dev-dependencies of `canoa_lsp` turn on (a normal `canoa_cli` build holds none of it), arms a fault point; a panic in a request handler answers -32603 with the message of architecture 16, rule 4, and the next request is answered; a panic in step 2 gives CN0001 in the pull of the root `canoa.json` and, while it is closed, the `showMessage` of 2.6 rule 8, which the server did not send before (it read only the CN5xxx project diagnostics); a panic in a tier-2 job leaves tier 1 only and starts no second job for the same text; a panic while the server applies `didChange` ends `serve` with exit code 3. The scene helpers moved to `tests/common/mod.rs`. CN0001 now follows the template of diagnostics 7.9 ("The compiler failed in step <n>: <panic text>", `no text` for a panic that is not a string, and the note "This is a bug of Canoa. Report it with the version `<version>` of `canoa`."), with the step numbers of TOOL2 at each catch. The argument check of 2.1 rule 2 is tested in `canoa_cli` (`canoa lsp --x`). The `showMessage` of rule 8 also reads a CN0001 of step 4 or 7 from the results of the tier-2 and stage-B jobs (scene `a_panic_in_step_4`). Still open: the 50 ms of section 12.6 on qualified hardware. On 2026-12-22 the scenes and the stdio sessions pass (`ci/test_lsp.py`, `ci/test_lsp_engine.py`). Open: the 50 ms on canoa-bench. On 2026-12-22 an edit gives its diagnostics in 14.3 ms (median) and 14.8 ms (highest of 10) on the project of section 12.6, limit 50 ms. The limits of the host are in benchmarks/RESULTS.md: the governor read `powersave` under the power profile `performance`, and other programs ran. Acceptance verified.

Verification · rust

### M4-06 · Prepare two local npm binary packages

- Repository **canoa**
- Prerequisites **M2-18**
- Reserve **npm**
- Read npm-and-vite §§3–4 · O1, O2, O7
- Work area `npm/`

1. Inspect existing name and license decisions. Flag unresolved ownership before distribution.
2. Build the launcher plus linux-x64 and darwin-arm64 package layouts with exact version matching. Test local tarballs in clean consumers.
3. Test missing optional platform binaries, path quoting, executable selection and exit forwarding.

**Acceptance**

- [x] Local package installs run check and preserve the underlying exit status on both hosts. Include packed-file listings and version evidence.
- [x] No registry publication, tag or unapproved license choice.

Progress · Partial local implementation: private launcher/platform tarballs pass offline packing, fresh Linux consumer installation, exact pins, executable selection, argument/signal/exit forwarding and version checks. No publication or license choice was made. On 2026-12-21 npm/test_packages.py also runs `canoa check` through the installed launcher with the real executable: a valid project exits 0 and a project with a type error exits 1 with its CN code (passed on Linux x64). The hosted run 50806299415 (e89d5d1) passed it on the Linux x64 job and on the macOS arm64 runner (image xcode-27-arm64): that is the darwin-arm64 consumer proof, with `canoa check` ending 0 and 1 through the installed launcher. The test now prints the packed files and the version of each package (commit 55b3baa). The hosted run 50826395042 (c51c5ad) passed it on both hosts and its log and archived evidence (m1-linux and m1-macos) carry the listings: `@canoa/cli-linux-x64@0.1.0` and `@canoa/cli-darwin-arm64@0.1.0` pack `canoa` and `package.json`, and `canoa@0.1.0` packs `bin/canoa.js`, `lib/{binary,bun,service,vite}.{js,d.ts}` and `package.json`, with `canoa check` ending 0 and 1 through the installed launcher on each host. Acceptance is met. The name, the license and the release owner stay with the user; nothing was published or tagged.

Verification · package

### M4-07 · Exercise four clean host integrations

- Repository **canoa**
- Prerequisites **M4-03, M4-05, M4-06, M3-06**
- Reserve **examples, ci**
- Read testing §§13–15 · cli-and-projects §13 · ROAD M4
- Work area `examples/shared/`, `examples/hosts/`, `ci/`, `tests/gates/m4.txt`

1. Create one shared package and Vite, Cargo, SwiftPM and Gradle consumers. Build each in a fresh uncached checkout.
2. Use files on disk for Vite at this stage. Verify a public change propagates and a deleted generated module does not linger.
3. Wire the M4 checklist including shared test aggregation, editor scenes and latency.

**Acceptance**

- [x] Every host consumes the same shared logic successfully. One canoa test invocation reports all four targets.
- [x] Archive commands and outputs per host and include a clean regeneration check.

Progress · Partial local implementation: real local Cargo, SwiftPM, Gradle JVM and Vite/Bun integration checks pass. Gradle uses the exact printed hook and proves debug/repeat/release output plus native-error recovery. On 2026-12-21 `ci/gate_steps.py m4 shared scenes` holds both items here: one `canoa test` in examples/shared lists 11 tests on four targets with 0 failed, and the language-server scenes pass. The item `hosts` builds hosts/vite, cargo, swiftpm and gradle from a fresh copy with `npm install` and Gradle, which download here, so it runs in the Linux CI job (`ci/examples.sh`, a new step of ci.yml that also fails on any changed or unignored file). The hosted run 50806299415 (e89d5d1) passed it: shared, the four hosts, web, api, swift, kotlin and contract built from a fresh copy on Linux with no changed or unignored file. The new item `changes` of ci/examples.sh (commit 99f8bf3) adds, changes and deletes a module of examples/shared and, after each build of each host with its own tool, checks that the change reaches the generated output and that the deleted module leaves no file; it passed here on hosts/cargo and hosts/swiftpm. The hosted run 50826395042 (c51c5ad) passed it on all four hosts in the Linux job (`changes: "probe 1" reaches the four hosts`, the same for "probe 2", `changes: no host keeps the deleted module`, `example-projects: exit 0`), with the commands and outputs of each host archived in the m1-linux evidence. Acceptance is met. Outside this task stay the 50 ms edit item on qualified hardware (M4-05) and the Android module (M6-03). The Android module belongs to M6-03.

Verification · rust, init, hosts, audit

## M5

### M5-01 · Run L3 on Rust HTTP throughput

- Repository **canoa**
- Prerequisites **M4-07**
- Reserve **lab3**
- Read ROAD L3 · testing §13 · STD4
- Work area `labs/rust-server/`

1. Create equivalent rendered-page and JSON handlers on a single current-thread runtime using pinned dependencies.
2. Check status and body first, then alternate release builds under identical load. Record machine, load tool, versions, concurrency and duration.
3. Send a trapping request and a valid follow-up. Evaluate the runtime versus template fallback.

**Acceptance**

- [ ] Every request kind has a reference-to-Canoa median throughput ratio at most 1.2 or a documented fallback decision.
- [ ] Trap returns 500 and the next request succeeds. Retain the reference and reproduction commands.

Progress · On 2026-12-22 the generated server answers 500 after a trap and then the next request (`ci/test_http.py`, website/learn/27-http.md), and the reference and the commands are in the lab. Open: the median ratios on canoa-bench. On 2026-12-22 the third run gives 1.196 (page), 1.061 (list) and 1.146 (summary), limit 1.2, and the trap check passes (labs/rust-server/results/run-3.txt). Open: the same on a host that `ci/gate_steps.py` accepts. On 2026-12-26 the fourth run, on a quiet machine with pinned cores, gives 1.153 (page), 1.085 (list) and 1.169 (summary) (labs/rust-server/results/run-4.txt). Open: the same on a host that `ci/gate_steps.py` accepts.

Verification · lab

### M5-02 · Run L4 on typed TypeScript interop

- Repository **canoa**
- Prerequisites **M4-07**
- Reserve **lab4**
- Read ROAD L4 · FFI5a, FFI11 · TOOL9
- Work area `labs/ts-engine/`

1. Measure no-emit checking of generated web files with span mapping on supported compiler versions.
2. Exercise a wrong extern, a foreign any conversion and hover inside a raw TS block on 7.0 and 7.1 as specified.
3. Record elapsed time, client size and compatibility. Document the prescribed fallback for each failed experiment.

**Acceptance**

- [x] A wrong signature resolves to its original Canoa token. Report the sub-second check target, any rejection matrix and engine feasibility.
- [x] Record the decision before downstream agents assume support.

Progress · Lab L4 ran in `labs/typescript-check` on TypeScript 6.0.3, 7.0.2 and a development build of 7.1. A wrong `extern` gets its Canoa place on all three, the conversion rejects `any` and `unknown` for 15 of 15 types, and the 71-line client of the editor API answers hover in raw text, completion and edits on both wire forms. The check of one page with `dom` takes 251 ms on 7.0.2 and 1009 ms on 6.0.3, over the budget of 1 second: question O19 asks the owner about 6.0. No fallback is used. On 2026-12-21 the lab ran on the stable 7.1.2 (it replaces the development build): the check takes 141 ms (one module) and 152 ms (20 modules), the conversion rejects all 30 cases, and the engine answers on the wire form of 7.1.

Verification · lab

### M5-03 · Compile target guards and platform-specific modules

- Repository **canoa**
- Prerequisites **M5-01, M5-02**
- Reserve **core, project**
- Read interop · SYN13 · MOD · architecture §12
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `crates/canoa_project/`

1. Resolve #if over target, platform and mode using the specified configuration sets. Filter declarations and imports at the correct stage.
2. Check availability across configurations and invalidate affected caches on target changes.
3. Add a CRM-shaped TS-only client, Rust-only server and shared model, plus Swift and Kotlin branches.

**Acceptance**

- [x] Each native output contains only selected code. An unavailable symbol has a Canoa diagnostic and correct configuration.
- [x] Compare separate builds, a combined build and a target switch in watch.

Progress · Local implementation: `#if` works in a block, around imports and declarations, and inside `impl`, over targets, platforms and `debug`. Each output holds only the code of its build; Swift and Rust keep conditions over systems and `debug` as `#if` and `#[cfg(...)]` on statements and on every native item. One name in disjoint branches is one declaration with one signature (CN4403), and a use outside the configurations of its declaration is CN4402 with the targets, systems and modes that lack it (run/syntax/conditional-blocks, run/syntax/conditional-items, check/syntax-conditional-*). A client for TypeScript and a server for Rust over one shared model build the same files alone, together and after a change of target, mode or manifest in one workspace (canoa_project/tests/configurations.rs). The IR keeps items flat with their native condition instead of a nested `ItemKind::NativeIf`. A `test` under `#if` runs only in the builds of its branch (`ci/test_test.py`), and a name that comes through a re-export under `#if` exists only where every branch on its way exists (run/modules/conditional-reexports, check/modules-conditional-reexports). Foreign imports, `extern` and raw blocks stand under `#if` too.

Verification · rust, feature

### M5-04 · Implement native async and tasks

- Repository **canoa**
- Prerequisites **M5-03**
- Reserve **core, runner**
- Read ASY · execution §§7–9 · testing §§8.3, 10.5
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `crates/canoa_conformance/`, `tests/random/`

1. Type async functions, await, spawn, Task.all and async entries. Lower native task start, failure and shutdown semantics per target.
2. Invalidate shared state facts across suspension. Preserve allowed scheduling differences only.
3. Add eight async cases plus await in tests. Complete the seeded generator, cases 1–200 and nightly replay contract.

**Acceptance**

- [x] Check observable output and termination, including failure at await, unobserved traps and Task.all. All seed runs agree across eight executions.
- [x] Verify Swift render loops have no unintended actor hop and report any remaining M2 dependency.

Progress · The core is in place on the four targets. `async fn` and async methods, `await`, an async `main`, `spawn`, `Task<T>` (also in records, arrays and results) and `Task.all` are checked, lowered and printed. An async call is a statement of its own; a task holds each argument as a value of its own; the result of a task is copied at each `await` on TypeScript and Kotlin (run/async/await-order, main-status, trap-after-await, spawn-order, spawn-kept-argument, spawn-lambda, task-all, task-result-copy, task-trap-later, unobserved-trap, shared-state). CN2604, CN2622, CN2623, CN2701, CN2702, CN2703, CN3004 and CN3010 are live, and an `await` ends the narrowing of a shared variable (check/async-tasks.cn, check/async-narrowing.cn). The Swift runtime names the thread of the main actor again after each wait (the open question O17). A `test` block can wait: the test program waits for the body and for every task before the next test, and an unobserved trap fails the test that runs (ci/test_test.py on the four targets). Async lambdas and async function types work as values, parameters, fields, generic arguments and callbacks of an `extern fn` (run/async/lambda, lambda-shared, function-types, function-generic, function-extern; check/async-functions.cn), and CN2117 is live; the Rust form with captures is the open question O18. A `public async fn` is an async native entry: it checks its arguments as the sync entry does, a trap passes it, and the Kotlin entry makes the scope of the tasks from the dispatcher of its first caller (ci/test_public.py on the four targets). `time.sleep` exists (run/std/time). `canoa_conformance --random tests/random/seeds.txt` writes one program for each of the seeds 1 to 200 with the forms and limits of testing 8.3, `spawn` and `await` included, and the eight runs of each agree; CI runs the list and `.github/workflows/nightly.yml` searches 10,000 new seeds each night. The Swift output of a render loop holds no `await` (canoa_project/tests/render_loop.rs). No M2 part is missing for these cases; the facts stay conservative (M2-16). The hosted runs of the two workflows are not recorded yet.

Verification · rust, feature, differential

### M5-05 · Compile extern declarations and raw blocks

- Repository **canoa**
- Prerequisites **M5-04**
- Reserve **core**
- Read interop §§3–5 · FFI1–4, FFI9–10
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Implement host and inline extern functions, extern types, extern async functions, imports and fenced target blocks.
2. Apply availability, effects, thread and boundary rules. Preserve raw bytes and native positions while formatting surrounding syntax.
3. Cover foreign errors as Result, thrown exceptions as traps and opaque handle lifetimes.

**Acceptance**

- [x] The nine target-code fixtures pass including triple fences and out-of-configuration errors. Host and inline variants compile against actual native code.
- [x] No stub that traps replaces a supported binding.

Progress · Partial local implementation: a synchronous `extern fn` in the inline form, in the host form or in one form for each target, and top-level raw blocks, run on four targets. The text is printed byte for byte with its source position; an `int`, a fixed-width number or a `char` in a result has its entry check at every depth, one private `cn_in<n>` for each concrete type with a part to check (run/ffi/extern-checks, run/ffi/extern-checks-result); a signature without a native form is CN4005, and CN4001 to CN4004, CN4101 and CN9001 have cases and pages (run/ffi/extern-inline, run/ffi/extern-host with one project for each case on Rust, Swift and Kotlin, check/ffi-extern-*). A failure of native code is the `Err` of a `Result<T, Error>` result, and a trap passes the catch (run/ffi/extern-result). An `extern type` is a native alias whose value is a handle without copy, equality, order, text or hash; it exists only on the targets with an entry, and a Swift type that holds one does not say `Sendable` (run/ffi/extern-type, check/ffi-extern-type.cn). The host form is one generated function for each `extern fn` that calls `host.ts`, `crate::host`, or the host function of the Swift module or the Kotlin package; that function has the typed call of the check line, so there is no second check line, and a wrong TypeScript host function is reported at the `extern` line. The flush of `print` stands at the start of the generated function, not as a `$Flush()` statement before each call as ir 10.2.6 says; the order of output is the same. An `&` parameter has the form of interop 9.2: an array, a map, a set or a record changes in place, and on TypeScript and Kotlin another type is given back, alone or in the holder `{ result, p<i> }` (`cn_holder_<f>` on Kotlin, where a string is a `StringBuilder`); the new value is checked as a result is (run/ffi/extern-changed, run/ffi/extern-changed-host). A function value crosses in both directions; when a value that goes through it needs work, the `extern fn` wraps it in `cn_call<n>` around a call of `cn_n_<name>`, which holds the native text (run/ffi/extern-functions, run/ffi/extern-functions-host). A generic extern gets its hidden parameters after the declared ones, and its made checks and wrappers share its type parameters (run/ffi/extern-generic, run/ffi/extern-generic-host). `@ts(...)`, `@rust(...)`, `@swift(...)` and `@kotlin(...)` print before the native declaration, and CN4012 is live (run/ffi/target-attributes). The foreign imports of the four prefixes serve native texts and `extern type` entries: each file gets the names that it uses, and CN4201, CN4203, CN4204 and CN4205 are live (run/ffi/foreign-imports). A `ts:` name in Canoa code (M5-07) waits. An `extern async fn` has the inline and the host form, with the awaited value checked as a result and a rejection as the `Err` of a `Result<T, Error>` (run/async/extern, run/async/extern-host). A function value in the `Result<T, Error>` of an extern gets the wrapper of interop 9.4 on its `Ok` (run/ffi/extern-function-result). An extern in an `impl` (the open question O16) remains outstanding, and an `&` function value stays CN2699: interop 9.2 has no row for it (conflict C16). Acceptance verified on 2026-12-21: the target-code cases of testing 10.5 (run/ffi/extern-host, extern-inline, extern-async, extern-type, foreign-failure, foreign-exception, raw-block, raw-fence with the triple fence, ts-imports-canoa; check/ffi-extern-outside-configuration.cn and the four check/ffi-wrong-host-function-<target>/) pass, the host and inline forms compile against native code on the four targets, and no binding is a stub that traps: the two forms outside the spec (O16 and conflict C16) are refused by the checker with CN2699 and wait for the language lead.

Verification · rust, feature

### M5-06 · Report native errors at the Canoa call site

- Repository **canoa**
- Prerequisites **M5-05, M3-05**
- Reserve **project, host, cli**
- Read interop §12 · architecture §14 · FFI11
- Work area `crates/canoa_project/`, `crates/canoa_host/`, `crates/canoa_cli/`, `tests/check/`

1. Implement check --compile and stage B with pinned native tools launched by the host.
2. Parse diagnostics and map primary and related spans, retaining native context if mapping is impossible.
3. Add one wrong-host-function fixture per target, Unicode before the error, tool absence and malformed tool output.

**Acceptance**

- [x] All four signature errors land on the correct extern line and column with stable human and JSON output.
- [x] Tool failures remain distinguishable from source errors. A valid sibling project still passes.

Progress · Pure mappings cover Cargo JSON and TypeScript/Swift/Kotlin positions, source versus native diagnostics and tool failures. Real Cargo, SwiftPM, Gradle JVM and TypeScript CLI checks pass locally. The code around an inline text and the wrapper and import of a host function map to the name of the `extern fn` on the four targets, as a `Source` and as a `Host` entry. `ci/test_native_errors.py` runs `check --compile` with the real tsc, Cargo, SwiftPM and Gradle: a wrong inline text, a host function of another type and a missing one, each with astral Unicode before the name, land on the exact columns, and the other targets stay clean. The run on hosted macOS and Windows machines belongs to the CI matrix.

Verification · rust, feature

### M5-07 · Support typed TS libraries and sync

- Repository **canoa**
- Prerequisites **M5-06**
- Reserve **core, project, cli, host**
- Read interop §§5–6, 10, 12 · npm-and-vite · FFI5a
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`, `crates/canoa_project/`, `crates/canoa_cli/`, `crates/canoa_host/`

1. Implement ts imports, foreign members, constructors, callbacks and typed conversions per L4. Handle reentrant getters and invalidated facts.
2. Implement declaration mirrors, sync and watch parity for recorded APIs and TypeScript stages.
3. Test real project checking with the supported TypeScript versions, including a typed Nuclo callback and on-disk .cn.ts import.

**Acceptance**

- [x] Pass the foreign-value cases under the recorded L4 decision. Wrong arguments point to Canoa.
- [x] A repeated sync is stable and deletions clear owned stale mirror files. Node executes the generated import fixture.

Progress · Local implementation: names of a `ts:` import, `ts:global` included, are foreign values. Member access, `?.`, calls with type arguments, `new`, `await`, indexing, member assignment, `as`, `!`, conditions, `!f`, a test for `null`, object and array literals and `? :` print the forms of interop 6.2 and keep the order of the source, also when an operand needs statements. A written Canoa type converts and checks the value at every depth (interop 6.4): numbers, char, Bytes, optionals, arrays, maps, sets, tuples, records, enums with payload and Error, and `any` is a TypeScript error. CN4301 to CN4307 and the CN4402 form for other targets have pages and check cases; the generated code passes both supported `tsc` versions (run/foreign, check/foreign-values). A private top-level binding can hold a foreign value: its cell takes its type from the function that makes it. A run case may configure fewer targets. A lambda given to TypeScript stands in the text, so `tsc` types its parameters; a parameter with a Canoa type is converted at the start of the body. A Canoa function value whose arguments need a conversion gets a wrapper, a TypeScript function becomes a Canoa function that copies its arguments and checks its result, and a lambda may capture a foreign value (run/foreign/callbacks). A getter, setter or constructor may run Canoa code, and no fact or view of shared state lives across it (run/foreign/reentrant). `ci/test_foreign.py` checks a project with a library of the shape of Nuclo under both supported `tsc` versions: typed callbacks, wrong uses at their Canoa places, and Node running the generated `.cn.ts`. The sample of interop 6.10 also type-checks against the published Nuclo 0.3 types when the project has a `tsconfig.json` with `dom` and the resolution `bundler`. Mirrors, sync and watch pass `ci/test_mirror.py`, `ci/test_sync.py` and `ci/test_watch.py`. Lab L4 (`labs/typescript-check`) records the decision that these cases run under.

Verification · rust, feature, init

### M5-08 · Generate JSON codecs for shared records

- Repository **canoa**
- Prerequisites **M5-04**
- Reserve **core**
- Read STD3 · prelude-and-std §17 · ir
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Implement std:json and derive wire encoders and decoders per the full 0.1 table. Preserve key handling, number policy, enum tags and nested error paths.
2. Add shared fixtures for Deal, optionals, arrays, Result, numeric limits, invalid fields, malformed JSON and unsupported types.
3. Cross-decode outputs from every producer on every consumer.

**Acceptance**

- [x] One fixture per wire row and decode rule passes. Include exact output where required and reject invalid values according to the spec.
- [x] A valid CRM response round-trips without a custom generated validator.

Progress · `std:json` runs on the four targets: `json.encode`, `json.decode`, `json.JsonError` and `json.Value`, with every wire row and decode rule of prelude §17 in run/std/json, json-errors, json-generic, json-value and json-deals, and the capability messages in check/std-json.cn. All targets write the same text and read the same texts. The codecs are private functions that the lowering makes in each module that encodes or decodes a type; only the reader of the text, the quoting and Base64 are in the runtimes. So Rust and Swift do not have the trait or protocol codec in the declaring module that §17.2 describes, TypeScript has no `JSON.stringify` fast path (§17.8), and on Rust, Swift and Kotlin `decode` reads the whole text into a list of nodes before the walk, where §17.8 describes one pass. On TypeScript and Kotlin a decoded aggregate is copied once for each level that holds it, because `try` copies its value. A function with `T extends Json` (run/std/json-bound) takes two more parameters for each such `T`, a function that encodes a value and one that reads one, on every target; so Swift runs it on the main actor, and inside a codec of a type with `T` the part of type `T` is encoded into a string of its own before the writer gets it. `T extends Json` on an `extern fn` stays CN2699.

Verification · rust, feature

### M5-09 · Complete standard modules and HTTP

- Repository **canoa**
- Prerequisites **M5-08, M5-05**
- Reserve **core**
- Read STD4 · prelude-and-std §§15–19 · ROAD L3
- Work area `crates/canoa_syntax/`, `crates/canoa_check/`, `crates/canoa_ir/`, `crates/canoa_lower/`, `crates/canoa_emit_{ts,rust,swift,kotlin}/`, `tests/conformance/run/`, `tests/check/`, `website/errors/`

1. Implement time, env, process and html with deterministic fixtures for permitted platforms.
2. Add shared HTTP types, Rust serve under the L3 ruling and TS fetch. Enforce platform availability elsewhere.
3. Exercise escaping, status, body, headers, invalid payloads, expected failures and trap isolation against a loopback server.

**Acceptance**

- [x] Supported configurations work and unsupported calls fail with the intended diagnostic. A trapping route returns 500 without stopping the server.
- [x] No new cross-platform API is implied beyond STD4.

Progress · `std:time`, `std:env`, `std:process` and `std:html` run on the four targets (run/std/time, env, process-exit, process-exit-range, html). A use of `std:env` or `std:process` in a browser build is CN4402, and an initializer that calls a clock, the environment or the arguments gets CN3104 (check/std-platform, check/std-time.cn, check/std-initializer.cn). `html.escape` makes a string also in an append position, where STD4 asks for a write into the buffer of the caller. `std:http` has its shared types on the four targets (run/std/http), `http.fetch` on `ts` and `http.serve` on `rust`; another target is CN4402 (check/std-http.cn). ci/test_http.py runs both against a loopback peer: methods, header order and repeated headers, bodies, the time limit, the error kinds, a port in use, and a trap in a handler that answers 500 while the server goes on. `http.Headers` is opaque and has no order. Known differences from the runtime text: `get` and `set` of `Headers` are linear, and the Rust runtime names are flat (`cn_rt::CnHeaders`). CI has the test in its Linux and macOS jobs, not on Windows, and no hosted run is recorded yet.

Verification · rust, feature

### M5-10 · Integrate Vite, build service and Bun

- Repository **canoa**
- Prerequisites **M5-07**
- Reserve **npm, core, host, project, cli**
- Read npm-and-vite §§5–12 · architecture §§11.6, 13.5
- Work area `npm/`, `crates/canoa_cli/`, `crates/canoa_host/`, `crates/canoa_project/`, `crates/canoa_emit_ts/`

1. Implement service framing and shutdown, JS output, Vite resolution, updates and the Bun loader.
2. Reuse incremental snapshots and declaration mirrors. Exercise .cn and .canoa imports, switching modes, invalid files and recovery.
3. Check source maps, production output and stale module removal on rename.

**Acceptance**

- [x] A clean dev session and production build use the same semantics. Failed edits recover without a restart.
- [x] Type checking sees the current declarations and shutdown leaves no child service behind.

Progress · Partial local implementation: real framed service tests execute JavaScript for all eight platform/mode pairs, declaration mirrors pass TypeScript consumers, Vite production/dev recovery and Bun preload/test pass. Client crash/framing tests reject pending requests correctly. Native interop prerequisite and full host/release acceptance remain outstanding. Acceptance verified on 2026-12-21. Every row of npm-and-vite 11 for the plugin and Bun passes with the real executable: npm/canoa/test/vite.test.ts (9 tests: platforms of `client` and `ssr`, `virtual:canoa/runtime`, one `update` for two environments with one `full-reload`, no reload for a comment, `loc` and `frame`, a program error lets the server start and a CN5xxx error stops it, a `canoa.json` change restarts once with one service, `close` sends `shutdown` and the service ends with 0, a dependency package outside the root with `host.ts` run once; `vite build` in release with a worker chunk, all errors in `config`, no `dist/`) and npm/canoa/test/bun/loader.test.ts (3 tests: `bun src/entry.ts` and `bun test` with the dependency and `host.ts`, the error text of section 7, Bun exits). npm/test_plugins.py runs both and checks after each run that no `canoa service` process is left (Linux `/proc`). Dev and production share semantics, failed edits recover without a restart, type checking sees current declarations (ci/test_mirror.py), and shutdown leaves no child. The plugin code is the normative code of section 6.2; two restart cases of that code break section 5.7 rule 4 and CD-npm-44 and are recorded as conflict C20 for the tooling lead.

Verification · rust, package

### M5-11 · Prove the web and API contract

- Repository **canoa**
- Prerequisites **M5-09, M5-10**
- Reserve **examples, ci, bench**
- Read testing §§10.5, 12–15 · ROAD M5
- Work area `examples/shared/`, `examples/web/`, `examples/api/`, `ci/`, `tests/gates/m5.txt`, `benchmarks/`

1. Build the specified web and API examples. Use shared request fixtures, a free loopback port, readiness checks and guaranteed teardown.
2. Complete the 16 M5 corpus entries, interop groups and wire cases. Wire M5 CI and run render, both JSON workloads, text scan and module state.
3. On the benchmark host run 11 alternating load pairs per request kind and discard the first pair.

**Acceptance**

- [ ] The TS client verifies exact responses. No wrong status or body enters timing. The reference/API median ratio is at most 1.2 per kind.
- [ ] Report all budgets, Swift actor-hop inspection and unresolved coverage by code.

Progress · Partial on 2026-12-21; acceptance not claimed. Step 1: the item `contract` of ci/examples.sh starts api/ on a free loopback port, waits until it answers, sends the requests of examples/shared from the TypeScript, Swift and Kotlin clients, compares each output with shared/contract.txt byte for byte and stops the server on every exit; it passed with web and api in the Linux job of the hosted run 50806299415 (e89d5d1). Step 2: `ci/gate_steps.py m5` here at c51c5ad holds corpus (16 cases), async, test-await, target-code, foreign, ts-import, json (25), wrong-host-function and render-loop (no actor hop in the Swift render loop). Step 3: ci/load-test.sh (new, with ci/test_load_test.py) is the load test of testing.md 13 on `lab compare` of L3, and the job `bench` of ci.yml runs it on canoa-bench once the repository variable CANOA_BENCH is true; one run on this shared desktop gave page 1.096, list 1.042 and summary 1.173 (not gate evidence). Open: the five M5 workloads and the load test on canoa-bench (the budgets), L3 on that machine, and L4: TypeScript 6.0.3 takes 1174 ms here against the gate of 1000 ms and there is no result of a stable TypeScript 7.1. On 2026-12-21 L4 ran on the stable TypeScript 7.1.2 (141 and 152 ms, no conversion accepted, the engine on the wire form of 7.1); `ci/gate_steps.py m5 labs` now names only TypeScript 6.0.3 (1174 ms) for L4, which is question O19 to the owner, and L3 on canoa-bench. On 2026-12-22 the TypeScript, Swift and Kotlin clients and the server give the bytes of `examples/shared/contract.txt` again (`ci/examples.sh`). Open: the five workloads, the load test and L3 on canoa-bench, and O19 for TypeScript 6.0.3. On 2026-12-22 the owner answered O19: the budget of L4 holds from TypeScript 7.0, so `ci/gate_steps.py m5 labs` names only L3. The card stays open for the items of canoa-bench. On 2026-12-22 the load test gives 1.126, 1.124 and 1.074 (limit 1.2). Of the five M5 workloads none is inside its limits on every target (benchmarks/RESULTS.md). Open: these budgets. On 2026-12-26, 84 of 85 limits hold; `render` on Kotlin misses (1.27 in time, 1.33 in memory, limit 1.1). The load test without pinned cores gives 1.198 and 1.224 (page), 1.205 and 1.162 (list) and 1.257 (summary). Open: these misses and C19.

Verification · web, differential, audit, rust

## CRM

### CRM-01 · Capture Orla CRM behavior before migration

- Repository **canoa-crm**
- Prerequisites **None**
- Reserve **crm-tests**
- Read CRM README.md · scripts/generate.ts · tests/http.ts · Canoa interop
- Work area `tests/`, `README.md`

1. Use an isolated CRM copy and inspect the current server.cn diff without overwriting it. Inventory every adapter transformation, generated path, platform file, entry and consumer.
2. Verify the existing generated application and archive fixtures for validation, cents rounding, stage totals, date handling and stale revisions.
3. Generate source from pipeline.cn by itself on all four targets. Reproduce both full build failures against an isolated copy.

**Acceptance**

- [x] Record current outputs and the exact failing Canoa diagnostics. Include empty list, create, update, stale update 409, delete and invalid input.
- [x] Tests use synthetic data and the existing disposable DB and HTTP test modes only.

Progress · Baseline captured in canoa-crm README.md and tests/http.ts: isolated disposable runs pass bun run test, bun run test:db (SurrealKV via CLI), and bun run test:http (loopback Axum + in-memory SurrealDB covering empty GET, 422 invalid JSON/negative cents, POST rev 1, PUT rev 2, 409 stale PUT/DELETE, DELETE rev 2, and final empty GET). Source-only root canoa check / ts & rust builds reproduce both CN2699 (#if) errors on app/client.cn and app/server.cn, while isolated app/pipeline.cn builds as a library on all four targets.

Verification · crmBase

### CRM-02 · Move shared Deal and validation into typed Canoa

- Repository **canoa-crm**
- Prerequisites **CRM-01, M5-08, M5-03**
- Reserve **crm-core**
- Read Canoa STD3 · app/model.cn · app/pipeline.cn · scripts/generate.ts
- Work area `app/model.cn`, `app/pipeline.cn`, `canoa.json`, `tests/`

1. Work on a migration branch with isolated output roots. Replace the flat-record parser and copied field checks in the candidate path with compiler-generated types and JSON.
2. Pass Deal to validation where appropriate. Preserve safe integer cents, dates, revision keys, required fields and error messages.
3. Test the shared module in a minimal two-target project before replacing application entries.

**Acceptance**

- [x] Identical fixtures pass in TS and Rust. Invalid or incomplete responses fail deterministically.
- [x] Document the generated public names and expected wire shape for both integration agents. Keep the working application available until CRM-05.

Progress · `app/model.cn` holds `Deal` and its JSON, and `validate(deal)` in `app/pipeline.cn` takes the record and now checks the date too, which only the server did before. `app/pipeline_test.cn` runs the same fixtures in TypeScript and Rust: the exact wire text, incomplete and wrong responses with their paths, limits, required fields and dates. The README of the CRM lists the generated names and the wire shape.

Verification · crmBuild

### CRM-03 · Compile the Nuclo frontend directly

- Repository **canoa-crm**
- Prerequisites **CRM-02, M5-07**
- Reserve **crm-web**
- Read Canoa interop §§3–6 · platform/ui.cn · platform/nuclo.cn
- Work area `app/client.cn`, `app/ui.cn`, `platform/ui.cn`, `platform/browser.cn`, `platform/nuclo.cn`, `web/`, `tests/ui.test.ts`

1. Consolidate binding sources under a configured source root with the TS guard. Replace generated field accessors and the fabricated ui module with typed imports and explicit bindings. Move the TS bindings under app/ or another valid source root and update module imports.
2. Keep UI behavior in Canoa. Use genuine Nuclo and DOM bindings only for host integration. Wire browser entry, generated types, async HTTP and response validation.
3. Test create, edit, search, stage changes, agenda, conflict and failed request recovery.

**Acceptance**

- [x] In a clean isolated TS build the bundle, strict checks and UI tests pass without fabricated externs or reads from previous gen output.
- [x] No database credentials or Rust implementation appears in the client.

Progress · `app/client.cn` is the whole interface, typed against the real types of Nuclo 0.3.39 and of the DOM, with three small `extern fn`. It needs two things that the compiler did not do: a spread argument of a TypeScript call (O20) and a relative address of `http.fetch` in a host that has a document and a process. The UI test covers create, edit, search, stage changes, agenda, conflict, a lost connection, an invalid response and the recovery. The bundle holds no SQL and no credentials. `tsc` 6.0.3 replaces 5.9.3, which the compiler does not support.

Verification · crmBuild

### CRM-04 · Compile the Rust server directly

- Repository **canoa-crm**
- Prerequisites **CRM-02, M5-09, M5-06**
- Reserve **crm-server**
- Read Canoa interop §§3–4 · platform/http.cn · app/server.cn
- Work area `app/server.cn`, `platform/http.cn`, `Cargo.toml`, `Cargo.lock`, `tests/native/`

1. Preserve the existing server edits. Bring Rust integration into the configured source tree behind the Rust guard. Replace concatenation and include rewriting with supported compiler output and host entry conventions. Update the current gen/rust/server.rs binary path as needed.
2. Keep routes, validation, revision logic and queries in Canoa. Isolate native SurrealDB and HTTP calls in explicit bindings.
3. Keep parameterized queries, atomic revision checks, loopback defaults and existing status behavior.

**Acceptance**

- [x] A fresh Rust build has no dependency on generated TS glue. Rust unit and disposable DB tests pass.
- [x] Reject stale update and delete without mutating the row. Confirm secrets remain server-side.

Progress · `app/server.cn` serves the page and the API on `std:http`, and `app/store.cn` holds the statements, the revision rule and the reading of the answers, with their tests. `src/host.rs` has the authenticated call of SurrealDB and the files of the page; axum, serde and chrono are gone. The HTTP test runs with SurrealDB in memory and with a SurrealKV store in a temporary folder: statuses, headers, a wrong host, a missing `x-crm`, an injection text, and stale updates and deletes that leave the row as it is.

Verification · crmBuild

### CRM-05 · Remove the custom generator and verify full CRUD

- Repository **canoa-crm**
- Prerequisites **CRM-03, CRM-04**
- Reserve **crm-core, crm-web, crm-server, crm-tests**
- Read CRM README.md · scripts/local.sh · package.json
- Work area `scripts/`, `package.json`, `canoa.json`, `tsconfig.json`, `tsconfig.tests.json`, `tests/`, `README.md`, `gen/`

1. Integrate the two branches. Update scripts and consumers to use compiler-owned output names. Remove scripts/generate.ts only after both direct builds pass.
2. In a fresh disposable checkout omit generated artifacts, run check, combined and separate builds twice, then all application suites.
3. Replace generated files only through the compiler according to repository policy. Document exact tool versions and a fresh-clone workflow. Keep all shared and target-specific application logic in .cn sources. Restrict handwritten host code to required native interfaces.

**Acceptance**

- [x] No source preprocessing, regex extraction, concatenation, post-build patching or stale output is required. Searches find no dependency on the deleted adapter.
- [x] Verify deterministic builds, UI, real local HTTP, transient SurrealDB and conflict handling, including the CRM-01 fixture set.

Progress · The generator and the folder `platform/` are gone. In a fresh checkout with no `gen/`, `canoa build` writes the committed files byte for byte, separate builds of the two targets give the same files as a combined one, and the four suites pass. The page also ran in a real browser against a disposable store: create, move, finish an activity, a conflict of two windows, delete. `bun install` with the new lock entry of TypeScript 6.0.3 was not run, because it needs the network.

Verification · crmFinal

## M6

### M6-01 · Run L9 on the Android runtime floor

- Repository **canoa**
- Prerequisites **M5-11**
- Reserve **lab9**
- Read ROAD L9 · NUM5–6 · STR3 · TGT5
- Work area `labs/android-text/`

1. Run the text of one million floats plus integer and float parsing, toFixed and STR3 tables on the oldest supported Android emulator and the JVM.
2. Record platform images, versions, seeds and hashes. Minimize every mismatch.
3. If needed specify the Android-only fallback and rerun through the real runtime before closing.

**Acceptance**

- [x] The same tables match the JVM byte for byte. Any fallback has written rationale, a regression and measurements on the emulator.

Progress · On 2026-12-21 lab L9 ran on Android 14 (API 34), the floor of TGT5: image system-images;android-34;google_apis;x86_64 r14, emulator 37.1.11.0, AVD Canoa_API34, fingerprint google/sdk_gphone64_x86_64/emu64xa:14/UE1A.230829.050/12077443, JDK 25.0.5.1, Kotlin 2.4.10, D8 9.2.4-dev; the seeds, inputs and output hashes are in labs/android-text/results. The first run differed on 27 of 1,285 float.text cases and on 1,541 of 1,000,000 floats: the Double.toString of Android 14 does not give the shortest digits (2^-44 is 5.6843418860808015E-14), and the start test of the runtime said false because kotlinc had folded `(5.684341886080802E-14).toString()` on its own JDK. The runtime now follows kotlin.md 12.6, which already specified the fallback: the part `platform` with `CN_ANDROID` from targets.kotlin.platform, `cnExactDigits = CN_ANDROID || Double.toString(Math.scalb(1.0, -44)).length > 21`, and the exact routine cnShortestDigits for Android. Through the real runtime, written for each platform, every table matches the JVM byte for byte (tables 10,462, floats 1,000,000, floats with the other runtime 1,000,000) and the floats equal Node. Regressions: the unit test the_part_platform_says_whether_the_build_is_for_android and the target test of canoa_emit_kotlin, which runs the native runtime test with the runtime for jvm (exact digits false) and for android (exact digits true). Measured on the emulator: the exact routine takes 45.8 s for 1,000,000 floats, against 1.5 s for Double.toString (wrong on 1,541). `ci/gate_steps.py m6 labs` holds.

Verification · lab

### M6-02 · Validate Swift, SwiftPM and Xcode

- Repository **canoa**
- Prerequisites **M6-01**
- Reserve **swift-host, init**
- Read PRJ2 · TGT4 · testing §13
- Work area `examples/swift/`, `crates/canoa_cli/src/templates/`

1. Implement the Swift consumer and remaining Swift template hooks. Reuse shared requests from M5.
2. Build and test on Linux and macOS. In Xcode check script order, a first build with no output and an incompatible edit requiring regeneration.
3. Test main-actor isolation and generated native API visibility.

**Acceptance**

- [x] Swift responses match the TypeScript contract byte for byte. Supply both build logs, Xcode first-build evidence and a successful incremental change.

Progress · On 2026-12-22, on Linux with Swift 6.4.2: `ci/examples.sh` builds and tests `examples/swift` from a fresh copy with `swift build` and `swift test`, and its answers equal the contract byte for byte. `canoa` finds `Sources/<module>/canoa` by the Package.swift. The check for macOS is written: `.github/workflows/xcode.yml` runs `ci/examples.sh swift contract` on the runner `xcode-27`, and `ci/test_xcode.py` builds the app of `canoa new --ios` with the six steps that the command prints. It covers the first build of a fresh clone, the order of the script and of the package, a change of a body, and two incompatible changes. Open: its first run, which needs a push. On 2026-12-22 the hosted run 51059230494 of `.github/workflows/xcode.yml` passed on Xcode 27.2: `ci/examples.sh swift contract`, then the app of `canoa new --ios`. The first build of a fresh clone stops with status 74 and names the command, as cli-and-projects 12.4 says; after `canoa build` it builds AppCore, the script and the app in this order; a build with no change, a changed body (one stop with "Build again", then a pass), a changed signature, a changed package file and a clean build behave as specified. Acceptance verified.

Verification · mobile

### M6-03 · Validate Kotlin, Gradle and Android

- Repository **canoa**
- Prerequisites **M6-01**
- Reserve **kotlin-host, init**
- Read PRJ2 · TGT5 · testing §13
- Work area `examples/kotlin/`, `crates/canoa_cli/src/templates/`

1. Implement the JVM consumer, Android module and remaining Gradle template hooks using the accepted L9 behavior.
2. Exercise clean builds, invalid inputs, source renames and Gradle rebuilds.
3. Run the shared client fixtures against the same API and verify the target package names.

**Acceptance**

- [x] Gradle build and test pass, the Android module builds, and Kotlin output equals the TS response fixture. Cross-check Swift in M6-06.
- [x] Capture JDK and emulator versions and generated-file ownership.

Progress · On 2026-12-21: ci/test_gradle.py (new; the CI step gradle-example) builds a copy of examples/kotlin and the `kotlin --android` template with Gradle and checks a clean build (2 JVM tests, debug and release APK, no Canoa warning), the ownership of every output folder (manifest owner, files, header, hash), the package names and CN_ANDROID (true on Android, false on the JVM), the installed JVM client against a server that replays the API with stdout equal to the TypeScript fixture examples/shared/contract.txt, an unchanged rebuild (UP-TO-DATE, same bytes), a new module and an edit, a rename (the old file leaves both outputs and manifests), a Canoa error (CN2121, `canoa build failed`, nothing written), the PRJ5 messages, and `--device` runs the APK on an emulator. Run here with --offline --device on the AVD Canoa_API34 (Android 14, API 34, image android-34 google_apis x86_64 r14, emulator 37.1.11.0): every step passes. Against the real API, the JVM client and the APK both give contract.txt (27 replies). Versions: Temurin 25.0.5.1, Gradle 9.8.1, Kotlin 2.4.10, AGP 9.5.1, compileSdk 36, minSdk 34. Fixed: examples/kotlin/android lacked kotlinx-coroutines-core (CN5112); the `--android` template stopped with OutOfMemoryError: Metaspace under the daemon defaults, so it writes gradle.properties (cli-and-projects 12.5), the .gitkeep and the `android` script; `canoa build` now passes the platform of canoa.json to step 7 (commit ce88b21). The manifest is now written in the form of cli-and-projects 8.4 (a list of {path, hash} sorted by bytes, one file on each line, `[]` with no file; ci/test_gradle.py, ci/test_packages.py and the owner fixtures read that form). Open, outside this task: the default source folder by ecosystem (5.4 rule 3, CD-cli-27) is not implemented. The CI step has not run on GitHub.

Verification · mobile

### M6-04 · Complete editor packaging and user guides

- Repository **canoa**
- Prerequisites **M6-01**
- Reserve **editors, guides**
- Read TOOL8 · editors-and-lsp · O13 · SYN14
- Work area `editors/`, `grammars/`, `website/`, `README.md`

1. Audit current generated syntax assets for both extensions before adding missing tree-sitter and Zed integration.
2. Verify real editor diagnostics, completion, formatting and executable discovery.
3. Write a tested quick start, language guide, TypeScript differences, performance costs and native boundary limitations. Reconcile all error-page links.

**Acceptance**

- [x] Run existing editor tests and record live .cn and .canoa smoke sessions. Build every quick-start snippet.
- [x] No unsupported feature appears as shipped and no license is assumed.

Progress · On 2026-12-21. Syntax assets: the audit found that both grammars read the text of a target attribute (`@rust(#[inline])`, `@ts(/** ... */)`) as code, so `tree-sitter parse` failed on two conformance sources and a backtick in `@ts(...)` opened a TextMate template; the tree-sitter grammar now has `target_attribute` and TextMate an `attribute` rule, opaque with nested parentheses (grammar 3.9), with tests in editors/tests/tree_sitter.py (649 run sources) and textmate.cjs (commit 1462313). Editors, run here: client.cjs, binary.cjs, textmate.cjs, tree_sitter.py, ci/test_lsp.py (diagnostics, completion, hover, definition and formatting in .cn and .canoa), the Zed adapter crate, build.py (VSIX and Zed extension with its Wasm grammar, offline), the VS Code extension host on VS Code under Xvfb (completion details follow editors-and-lsp 3.4 and 3.6, signature help, native hover, unsaved buffers, restart, formatting and pull diagnostics), and Zed under Xvfb with a recorded LSP session: Zed opens a .cn and a .canoa file as Canoa and receives CN2003 from the pull of diagnostics. Zed's completion popup is not automated; the shared protocol tests cover completion. Guides: website/guide (quick start, language, TypeScript differences from SYN14, the costs of O13, the native boundary) with ci/test_guides.py, which checks 49 Canoa blocks, runs 25 programs on the four targets and 10 shell sessions, and resolves every link of website/ (CI step `guides`); the guides say that the npm package and the extensions are not published and assume no license; website/errors/CN1510 had a broken link. Open: the page website/coming-from-typescript.md that typescript-forms 20 prints from canoa_base, which does not exist yet; Windows editor hosts.

Verification · docs, editor

### M6-05 · Rehearse packaging on all six platforms

- Repository **canoa**
- Prerequisites **M6-01, M4-06, M6-02, M6-03**
- Reserve **npm, ci**
- Read npm-and-vite §4.4 · O1, O2, O14 · TEST6
- Work area `npm/`, `.github/workflows/`, `ci/`

1. Build remaining binary pairs and templates. Check archive contents, executable bits, version matching, checksum verification and platform selection.
2. Rehearse with local tarballs or an isolated test registry on six native hosts. Capture install, new and check output under the intended package names.
3. Identify any name, license, signing or release-host decision that needs the owner.

**Acceptance**

- [x] Matrix covers Darwin, Linux and Windows on x64 and arm64. Missing binary or wrong version fails clearly.
- [x] Supply artifacts and rehearsal evidence only. A rehearsal cannot substitute for required published-package checks.

Progress · On 2026-12-22, rehearsal on linux-x64 only: `npm/prepare.py` packs the main package and the platform package, an offline install from the two tarballs gives `canoa --version`, `canoa new` and a passing `canoa test`. A missing platform package ends with status 2 and the repair steps. A platform package of another version was run without a word; now the lookup names both versions and the launcher ends with status 2 (`npm/test_packages.py`; npm-and-vite 3.5, rule 7). `create-canoa` exists (npm-and-vite 3.8; `npm/create-canoa/test/test_create.py` on a pseudo-terminal). `npm/rehearse.py pack` makes the eight tarballs and `SHA256SUMS` and checks content, versions and modes. `npm/rehearse.py install` serves them from a registry on 127.0.0.1: npm chooses the package of the machine, and `npm create canoa` and `canoa check` work; it passes on linux-x64. Acceptance verified on 2026-12-22 by the hosted run 51044588271 of `packages.yml` (527d6aa): it builds the six executables, both Linux ones static, and packs eight tarballs with the two license files. On linux-x64, linux-arm64, darwin-arm64, darwin-x64 (Rosetta 2), win32-x64 and win32-arm64 the install checks the sums, npm chooses the package of the machine, and `canoa --version`, `npm create canoa` and `canoa check` pass. A platform package of another version and a missing one stop with status 2 and name the package. For the owner: the npm names (O1) and signing; the license is decided (O2). A rehearsal is no check of a published package (M6-07).

Verification · package

### M6-06 · Reconcile diagnostic coverage and earlier gates

- Repository **canoa**
- Prerequisites **M5-11, M1-05, M6-02, M6-03, M6-04, M6-05**
- Reserve **ci, inventory, core**
- Read testing §§3.4, 14–15 · diagnostics §6 · tests/diagnostics/README.md
- Work area `ci/`, `tests/diagnostics/`, `tests/check/`, `website/errors/`, `tests/gates/`, `STATUS.md`

1. Regenerate the M1-03 inventory. Assign remaining codes to owners in small batches and integrate only real fixes with passing cases and pages.
2. Rerun strict coverage including all later-stage features. Resolve outstanding L5, random-async and other cross-stage evidence. Recheck the unedited starter even if M1-02 was superseded. Compare the TS, Swift and Kotlin response bytes together.
3. Recheck each M1–M5 requirement on the required machines against the same revision. Record each gate independently.

**Acceptance**

- [ ] No missing required codes or pages and strict result-backed coverage exits zero. Each claimed gate has every item evidenced.
- [ ] Update met.txt only for independently met gates with enforced CI. Otherwise provide the exact outstanding list.

Progress · On 2026-12-22 strict coverage by results exits with 0: no code of 0.1 lacks a case or a page (`ci/diagnostic-coverage.py --results`), and 390 examples of the 195 error pages give their code (`ci/test_error_examples.py`). TypeScript, Swift and Kotlin give the same response bytes. `tests/gates/met.txt` stays empty: the outstanding list is in STATUS.md. On 2026-12-26 the outstanding list in STATUS.md is current; `met.txt` stays empty.

Verification · rust, audit, differential

### M6-07 · Prepare the 0.1 release decision

- Repository **canoa**
- Prerequisites **M6-06**
- Reserve **ci, release**
- Read ROAD M6 · testing §§13–15 · npm-and-vite §4.4
- Work area `STATUS.md`, `tests/gates/m6.txt`, `ci/`

1. Assemble a candidate report for a single revision with all prior gate proofs, examples, editor checks, platform matrix, performance, license decision and rollback procedure.
2. Verify which checks require an actual authorized release. Keep publication, tagging and registry changes outside the assignment.
3. Record residual risk and assign an owner for each missing item.

**Acceptance**

- [ ] A reviewer can reproduce each green item from a command and artifact. Clearly label blocked or pending public-install tests.
- [ ] No release or M6-complete claim based on rehearsals alone.

Progress · On 2026-12-22 STATUS.md has the candidate report of this revision: each check with its command, and each missing item with its owner. No release is claimed; the public-install tests are blocked until a publication is authorized. On 2026-12-26 the candidate report has the numbers of the new complete run.

Verification · docs, audit

## M7

### M7-01 · Add foreign TypeScript editor intelligence

- Repository **canoa**
- Prerequisites **M5-02, M5-07, M4-05**
- Reserve **ide, host**
- Read ROAD M7 · editors-and-lsp · FFI5a
- Work area `crates/canoa_ide/`, `crates/canoa_lsp/`, `crates/canoa_host/`

1. Proceed only if L4 confirms the engine interface. Otherwise document the deferral to next.
2. Map virtual and raw TypeScript positions in both directions. Add hover, completion and signature help with cancellation and restart handling.
3. Test document member access and an npm type at both supported version endpoints.

**Acceptance**

- [x] A scripted stdio session returns completion after document. and hover at the Canoa position. Stale and unavailable engines degrade cleanly.
- [x] This task never blocks 0.1.

Progress · On 2026-12-22 the language server has the TypeScript engine of editors-and-lsp 4: `crates/canoa_lsp/src/engine.rs` is the client of `tsc --api` for the wire forms 7.0 and 7.1, `foreign.rs` holds the questions, their fallback and the check folder, and `canoa_host::Child` runs the process. `ci/test_lsp_engine.py` (new, CI step `lsp-engine` on the pinned 7.0.2) passes over stdio with the real `typescript` 7.0.2 and 7.1.2: completion after `document.` in an unsaved text, hover and completion on members of an npm package, signature help with overloads and a rest parameter, the same in raw `ts` text, a module added by a later save, and positions after `é` and an emoji. It also stops the engine for more than 2 seconds, kills it, and ends the server in three ways; no engine is left. `crates/canoa_lsp/tests/engine.rs` (7 scenes with a scripted `tsc`) covers the messages of an engine that is off, a failed start, an error answer, bytes that are no frame, a frame that is not JSON-RPC, an unknown id, a dead engine, a cancel and a change while a question waits, and a file with an error. Unit tests hold the calls of both wires with recorded results. CI has no 7.1 package, so 7.1.2 ran only by hand. The session uses its own small project, not the example web project of 5.2. Places where the code departs from the text are marked `spec gap`: the probe is `x()` where `document.x` as a statement gives CN2614 (4.4), the reverse lookup of architecture 14.3 finds the end of `cn_get_page().append`, entries have no `replacementSpan`, and the error type gives no hover. The client uses the 7.1 forms that L4 measured, by 4.1 rule 2: the project handle is `handle` and a change names `openProjects`; the table of 4.7 still has the old ones. Known limits, all answered by Canoa: the names in a `ts:` import line (the generated import has no span map), a completion in a place that needs a Canoa type such as `print(node.)`, a member name typed in part as a statement of its own, and a global name in raw text with 7.0.2, which answers an error. Found outside this task: a member call on a foreign value imported from another Canoa module, and some uses of an exported foreign binding, make the compiler fail with CN0001 (`crates/canoa_lower/src/lower.rs`, lines 3890 and 2784).

Verification · rust

## Backlog

### B-01 · Specify the next value and interop features

- Repository **canoa**
- Prerequisites **M6-07**
- Reserve **proposal**
- Read ROAD next items 1–3 · FFI5b · VAL11 · TYP7
- Work area `proposal-only`

1. Write independent proposals for imported foreign signatures, immutable records and interface dispatch in ROAD order.
2. Include history workload, ABI compatibility, copy counts, Swift constraints and TypeScript user examples.
3. Deliver a design note for review only. Scheduling this research does not authorize implementing a new feature.

**Acceptance**

- [x] Each proposal has alternatives, one invalid example, four-target test cases and measurable graduation criteria. No changes to 0.1.

Progress · On 2026-12-22 the proposal is `spec/proposals/B-01-value-and-interop.md`, reviewed against each acceptance item. It is a proposal for after 0.1: it changes no rule of 0.1, and the owner decides on it.

Verification · docs

### B-02 · Design structured concurrency and library expansion

- Repository **canoa**
- Prerequisites **M6-07**
- Reserve **proposal**
- Read ROAD next items 4–7 · ASY4 · STD4
- Work area `proposal-only`

1. Specify cancellation propagation, race, timeouts and channels before multi-isolate workers.
2. Map HTTP parity and filesystem, regex, bytes, crypto, async, random and IO modules to host capabilities. Keep decimal and bigint in later.
3. Deliver a design note for review only. Scheduling this research does not authorize implementing a new feature.

**Acceptance**

- [x] Include a deterministic timeout and cancellation test plan, ownership across isolates and an availability table. No unapproved public APIs.

Progress · On 2026-12-22 the proposal is `spec/proposals/B-02-concurrency-and-std.md`, reviewed against each acceptance item. It is a proposal for after 0.1: it changes no rule of 0.1, and the owner decides on it.

Verification · docs

### B-03 · Evaluate shared API contracts and Nuclo ergonomics

- Repository **canoa**
- Prerequisites **CRM-05**
- Reserve **proposal**
- Read STD3 · FFI5a · TEST5
- Work area `proposal-only`

1. Compare the working CRM with a typed endpoint declaration and Nuclo bindings. Separate possible library helpers from required language changes.
2. Specify wire compatibility, schema evolution, error handling and an optional binary codec experiment.
3. Deliver a design note for review only. Scheduling this research does not authorize implementing a new feature.

**Acceptance**

- [x] Provide one end-to-end Deal example, a malformed request, a backward-compatibility scenario and a measurement plan for boilerplate and bundle size.

Progress · On 2026-12-22 the proposal is `spec/proposals/B-03-api-contracts-and-nuclo.md`, reviewed against each acceptance item. It is a proposal for after 0.1: it changes no rule of 0.1, and the owner decides on it.

Verification · docs

### B-04 · Evaluate a browser playground and Wasm output separately

- Repository **canoa**
- Prerequisites **M6-07**
- Reserve **proposal**
- Read ROAD later · TOOL3 · TGT
- Work area `proposal-only`

1. Scope a browser-hosted compiler using the existing portable core. Separately assess a new output target, runtime dependencies and conformance cost.
2. Define isolated execution, time and memory budgets and test inputs without running arbitrary user code on a server.
3. Deliver a design note for review only. Scheduling this research does not authorize implementing a new feature.

**Acceptance**

- [x] Present separate go or defer recommendations for the playground and output target. Neither changes the four-target release promise.

Progress · On 2026-12-22 the proposal is `spec/proposals/B-04-playground-and-wasm.md`, reviewed against each acceptance item. It is a proposal for after 0.1: it changes no rule of 0.1, and the owner decides on it.

Verification · docs

### B-05 · Scope package distribution and performance tooling

- Repository **canoa**
- Prerequisites **M6-07**
- Reserve **proposal**
- Read PRJ4 · VAL9 · ROAD later
- Work area `proposal-only`

1. Compare local package paths and host dependency managers with a possible registry, version solver and lockfile.
2. Design a separate report for measured allocations versus compiler-inferred copies. Include source links and reproducible benchmark examples.
3. Deliver a design note for review only. Scheduling this research does not authorize implementing a new feature.

**Acceptance**

- [x] Provide independent decision records, compatibility constraints, reproducibility tests and data needed before funding either change.

Progress · On 2026-12-22 the proposal is `spec/proposals/B-05-packages-and-performance-tools.md`, reviewed against each acceptance item. It is a proposal for after 0.1: it changes no rule of 0.1, and the owner decides on it.

Verification · docs

### B-06 · Design server functions

- Repository **canoa**
- Prerequisites **B-03**
- Reserve **proposal**
- Read PRJ1 · PRJ4 · MOD2 · ERR2 · ERR3
- Work area `proposal-only`

1. Design a function that is written once, runs on a named backend and is called as an ordinary async function from a page, a native application and another backend.
2. Say how a project declares several backends and how a function finds its backend, by name and by folder.
3. Deliver a design note for review only. Scheduling this research does not authorize implementing a new feature.

**Acceptance**

- [x] Provide the form, the rules with their diagnostics, the handling of failures, the difference from B-03 and the open questions for the owner.

Progress · On 2026-12-28 the proposal is `spec/proposals/B-06-server-functions.md`. The owner asked for it, saw three forms and chose the one of the note on that day: the language knows where a function lives, and a library such as Remo makes the endpoint and the call. The owner then chose a `Result` for failures, one error type for every transport and the same rules for a call inside a backend, and accepted the names and the other recommendations of the note. It is a proposal for after 0.1: it changes no rule of 0.1, and the owner decides on it. On the same day the owner asked for a first implementation, to try the form in practice: section 14 of the note says what it holds and what it does not hold yet.

Verification · docs
