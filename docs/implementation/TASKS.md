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

- [ ] Report per-host evidence, all 13 run and 5 check entries, the float table and trap exit 70.
- [ ] Reproduce every failure with one command. Never infer completion from the advisory job exit.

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

- [ ] A finished fix requires check and build with no edits and zero errors on both extensions. Existing user bytes survive.
- [ ] If approval is pending report blocked, retain the canonical template and assign the permanent regression to M4-03.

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

- [ ] Every required code occurs exactly once. Baseline is 346 required, 50 marked and 296 missing. Explain any drift.
- [ ] Distinguish missing marks, missing pages and failing execution. CN2699 earns no credit for a different code.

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

- [ ] Every claimed code has a passing marked case and substantive page. Publish the before/after set difference and follow-up IDs.
- [ ] No broad snapshots, invented errors or suppression of existing warnings.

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

- [ ] Each open choice has a reproducible example or exact conflicting clauses. No normative edits or waivers without an explicit decision.
- [ ] Route each adopted change to an implementation task and regression.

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

- [ ] Linux and macOS exercise the four targets and Windows the prescribed subset. Each report identifies SHA, variants and elapsed time.
- [ ] Prove a failed test fails CI even before met.txt changes. Keep met.txt unchanged here.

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

- [ ] Attach commands, sources and ratios for all four programs on each target. Apply the 1.5 threshold and documented fallback.
- [ ] A proposed rule change needs a written ruling before compiler work relies on it.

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

- [ ] Goldens preserve scalar distinctions, equal keys hash equally, and Swift ratios meet 1.5 or the specified fallback is resolved in writing.
- [ ] Report boundary cost separately from the chosen 0.1 policy.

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

- [ ] No proof removes a possible trap. Include sum, scaled, put and matrix counterexamples.
- [ ] Numeric-loop results are measured against the required start value. Publish the accepted rules or the unresolved decision.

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

- [ ] Current normal-mode tests stay green. Invalid mode combinations fail with usage errors. Simulated discrepancies fail visibly.
- [ ] The report identifies mode, target, case and first mismatch. Actual probes are verified in M2-15.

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

- [ ] Two identical runs use the same workload and record host, versions, hashes, raw samples and prescribed statistic.
- [ ] A wrong result is rejected before timing. Missing benchmarks remain visibly pending.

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

- [ ] A copy can be mutated without changing its source on any target. Field evaluation runs once in specified order.
- [ ] A cross-module CRM-shaped record builds unchanged and wrong-field errors point at the use.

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

- [ ] A non-null left side skips the fallback, the null path evaluates it once, and invalid unwrap traps at the same span.
- [ ] Check joins, reassignment and nested optional restrictions.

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

- [ ] The index-out-of-range fixture traps identically, at handles absence as specified and the size limit is tested without a huge allocation.
- [ ] Mutating one nested copy preserves the original. The args and coalescing expressions of the starter check.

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

- [ ] A generic collection helper with a record payload behaves identically on four targets. Bad calls fail in Canoa before native compilation.
- [ ] A signature change invalidates importers. Capture emitted size for C-13.

Progress · Partial local implementation: native generic functions, Comparable and Hashable generic constraints (CN2501), user impl blocks (self/&self methods, static impl functions, impl const constant & lazy bindings for generic & non-generic owners), optional/default/rest parameters (CN2602/CN2603/CN2605), and private/exported generic records and enums preserve applied payloads, copies, equality, Display bounds, optional rules and caller dictionary indices across all four targets. Generic Show/Inner templates are emitted per declaration without expanding applied type families. Contextual generic record literal inference, distinct char values and scalar ordering pass focused tests and strict native probes. LSP invalidation, declaration mirrors and real VS Code suggestions pass locally. Non-generic same-file type aliases (`type Score = int`, to arrays, tuples, shapes, maps and optionals) expand where written, with the CN2118 alias cycle, on Rust and Swift. An alias may take type parameters and name types of other modules; each use is replaced by its target before any check, its written arguments keep the count and bound errors, and `T??` through an alias is CN2103 (run/types/aliases-generic, check/types-alias-arguments.cn). A generic record or enum may contain itself, also through another type, with its values, copies, equality, display and matches (run/types/generic-recursive, check/types-generic-recursive.cn); one whose type arguments grow at each step, such as a `Nest<T>` with a `Nest<T[]>`, stays refused, because the specification does not say what it means. A generic record takes field defaults, computed for each literal with its type arguments (run/types/generic-record-defaults), and a type parameter may be a Map key or a Set element of a declaration on every target (run/types/generic-key-fields). A call that comes back to its own function with larger type arguments each time, as in `nest([value])`, is CN2699, also through other functions and modules; recursion with other type arguments that reaches an end runs (run/types/generic-recursion). Generic declarations with an unused type parameter, impl Trait for Type / impl on type aliases, native public generic types, and emitted size capture for C-13 remain open.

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

- [ ] A failing expression skips later effects exactly once and returns the expected payload. An actual trap retains its specified exit.
- [ ] Measure the ordinary enum representation for C-12.

Progress · Partial local implementation: canonical Result constructors, copies, equality, matching, synchronous same-error try (including void success), and Result.ok()/Result.err() with TYP4 and void-value diagnostics pass on all four targets in three modes. Opaque Error construction, read-only properties and equality/display pass native, service, mirror and real editor checks. Closed primitive and aggregate error conversion, including char, pass strict native probes on all four targets. Result.map()/mapErr() run their callback at most once, change one type argument and copy the carried payload; a `map` callback that returns nothing gives a `Result<void, E>` (run/types/result-map-void), and one of an array is `void-value`. `try` converts a declared generic error type to Error by its declared name (run/errors/try-generic-error). An error type that is a bare type parameter, or a structural type that holds one, still has no conversion: its name is known only at run time. These forms, remaining backlog diagnostics and native/JSON boundaries remain gated. Rust borrowed-string argument and escaping getter materialization retain documented linear costs; full M2-11 and production acceptance remain open.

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

- [ ] Goldens verify order and lookup across all runtimes with Unicode edge cases. No source alias leaks after a value leaves the map.
- [ ] Compare map-cache results with its reference.

Progress · Partial local implementation: ordered Map<K, V> and Set<T> with Hashable key/element constraints, insertion-order preserving update/delete+reinsert, Optional value collapse, structural Copy, order-independent Eq, Display formatting, for..of snapshot iteration, and constraint-not-met/map-index diagnostics pass across all four targets in three modes. Map.forEach/Set.forEach execute with lambda and named-function callbacks. `m.get(k)!` is a place (run/types/map-entries, run/traps/map-entry-absent, check/map-entries.cn): a change reads the entry into a variable and moves it back; Rust and Swift copy the value at the read. An `&` loop over an entry and an optional chain that changes one work the same way, and each exit of the loop stores the entry (run/types/map-entry-changes). Swift keys are CnKey and compare strings by scalars; Map and Set nest in every compared and displayed type (run/types/map-nested). The 2^31 size trap and the map-cache benchmark comparison remain open.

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

- [ ] Observe one initialization and the prescribed capture behavior on every target. Cycles produce the specified error or trap.
- [ ] No Rust borrow panic or Swift exclusivity failure. Capture tests cover independent copies and shared variables.

Progress · Partial local implementation: private scalar module variables with literal initializers and local lambdas execute across all four targets in all three modes. Lambdas take expression or block bodies, infer their result from the expected type or the returned values, nest, and capture read-only locals of any copyable type by value. Function types work as parameters, locals, results, record fields, array elements, optionals and module variables. A lambda value is its lifted function with its captures applied (TypeScript, Swift and Kotlin closures, Rust `Rc<dyn Fn>`). Each local `let` that a lambda value shares is an explicit cell of the IR (`Type::Cell`, `Step::Cell`): `{ v }` in TypeScript, `CnVar` in Swift and Kotlin, `Rc<RefCell<T>>` in Rust, where every borrow ends before other code runs (cases run/types/closure-cells, closure-values and closure-nested, check/lambda-values.cn). CN3008 forbids a function in a shared variable. A function that takes or calls a function value is not free, so Swift prints it on the main actor; the facts keep every function parameter as kept, so an only-called parameter also allocates. The @called prelude parameters (array, map, set and Result callbacks) also take capturing lambdas and function parameters. LSP lambda scope/types and public isolation witnesses pass. A lambda that is only called (bound to a const, or a @called argument) reads and changes captured `let` variables, calls other local lambdas and function parameters, and works in generic functions: the lowering inlines it at each call. Lambdas read and write module state; a call ends the narrowing of a shared local (VAL1). Function values are arguments of generic functions: lambdas are typed in the rounds of types 6.4, step 7 (check/generic-lambdas.cn, with the page of CN2307), and Rust adapts the views that a `T` has there (run/functions/generic-function-values and generic-function-views). A lambda value in a generic function is lifted with the type parameters of that function and takes its dictionaries, and a function result converts its views in Rust (run/functions/generic-lambda-values). A `try` in a lambda that is written in place leaves that lambda only, also when it names an `&` place (run/functions/lambda-try-places). `map`, `flatMap`, `reduce` and `mapErr` take their type argument from the call or from the expected type (run/functions/callback-type-arguments). A function value inside a type that has a type parameter remains outstanding. Module state takes every supported type and initializer: lazy cells run once at the first use, cycles and failed initializers trap, exported `let` bindings are written from other modules (`cn_set_<x>` on TypeScript), and parts of state change in place. CN3104 follows the three rules of execution 4.5. A parameter of a lambda may be a pattern (run/functions/lambda-patterns). In Rust a module binding has its `UPPER_SNAKE` name (CD-rust-3), so a parameter, a local or a pattern may have its Canoa name; before this, rustc refused such a program (run/modules/state-names). `rust-name-collision`, `rust-local-name` and `rust-child-module-name` have cases and pages. `public-binding` has its case and page (check/public-binding.cn); a valid `public const` waits for the native names of M4. A top-level binding with a pattern is one lazy cell with one reader for each name (run/modules/state-patterns, run/traps/state-pattern-cycle, check/modules-state-patterns.cn). The spawn-in-initializer error remains outstanding; a projected read of non-plain Rust state still copies the root value.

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

- [ ] Paired positive and negative cases cover siblings, repeated indices, nested stores, capture and reentry.
- [ ] The plain path matches expected output and trap points across targets. Every VAL13 error has a fixture and page.

Progress · Partial local implementation: `&` parameters, `&self` methods and `&` arguments run on all four targets in three modes (cases run/functions/mut-params and mut-places): nested places, two places of one call, generic and cross-module callees, narrowed optionals, `&` loop variables and module state. A module variable that the callee can reach by name is copied in and out; every other place is changed in place. An `&` loop over a shared variable that its body can reach walks a copy, which every exit of the loop stores back (run/functions/mut-loop-shared). A `try` in a function with an `&` parameter returns the changed values with the error on TypeScript and Kotlin (run/functions/mut-try). TypeScript and Kotlin return the values that do not pass themselves (ir 11.4, row 7) in a tuple instead of the named record cn_holder_<f>, and Kotlin strings use the same path instead of a StringBuilder, so a loop of appends through `&` is linear in the text for each call. X1, X2, X5, amp-missing and amp-function-value have a fixture (check/mut-arguments.cn) and a page. Open: `&` parameters of public functions (FFI9 entries), X4 (waits for async) and the ownership lab replay. A local that a lambda value shares is a shared root for X1 to X3 (check/lambda-values.cn). dead-change and W3 read the liveness of the flow graph (check/dead-changes.cn). W3 gives no hint when the source of the copy is read-only, because the `let` is then the way to change the value.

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

- [ ] The same seed reproduces identical source. Probe pairs agree line by line and ordinary builds contain no probe output.
- [ ] Report any portion of §8.3 pending async instead of silently weakening the corpus.

Progress · The random programs run: SplitMix64, one text for each seed, the seeds 1 to 200 in CI and the nightly search (`crates/canoa_conformance/src/random/`). They found that a variable which changes only through a computed index inside a lambda was not shared; run/functions/lambda-shared holds that case. The probe modes, `check --copies` and the copies.txt data remain outstanding.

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

Progress · Partial local implementation: a separate call-graph isolation/free proof now drives Swift isolation and recorded [free] signatures, including generated defaults. Ownership/copy facts remain conservative. The lint `filter-length` is reported with its safe fix (check/filter-length.cn). Full MOD7 optimization, probes and solver performance acceptance remain outstanding.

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

Progress · `int.parse` and its edge table run on the four targets. L8, the proofs and the benchmarks remain.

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

- [ ] Missing cases, modes or measurements are explicit failures. Unsupported gate invocations cannot count as evidence.
- [ ] Record remaining cross-milestone obligations separately and leave met.txt for sign-off.
- [ ] This card closes the audit when all currently executable checks pass and every cross-stage exception has an explicit owner. Only M6-06 can close those exceptions after full evidence.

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

Progress · `Math`, the members of `float` with `toFixed` and `float.parse`, and the conversions `int(x)`, `float(x)` and `char(n)` run on the four targets with the tables of numbers-and-text 7.3 and 7.4 as cases (run/numbers/float-parse, to-fixed, math, conversions; check/number-calls.cn). The eight whole fixed widths and `f32` run on the four targets with their literals, operators, conversions, `T.wrap`, `T.MIN`, `T.MAX`, patterns and traps (run/numbers/fixed-width-forms, fixed-width-values, run/traps/fixed-width-*, check/numbers-*). `ci/fixed-width-table.py` writes run/numbers/fixed-width-table, 200 pairs for each operator and type, with its output from exact integers. The `i32` and `i64` loops have programs, references and an exact digest test. On a host that is not qualified, Rust and Swift stay at 1.00 of the time of the reference and Kotlin at 1.07; Node takes 2.5 on `i32`, where the `int` counter with its overflow test is the cost (M2-17, L8), and Bun 1.14 on `i64`, where the `K_T` of `^` in numbers-and-text 5.2 is a second `asIntN`. The start memory of the TypeScript and Kotlin runtimes is up to 1.17. A fixed width stands in a public function with the range test of interop 9.3 (ci/test_public.py), and `Math.min(a, b, ...more)` takes its spreads (run/numbers/math-spread). These functions as values and the runs on a qualified host remain.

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

- [ ] The same samples produce the specified bytes or errors everywhere. Copied buffers remain independent.
- [ ] Record text-scan and builder results against the reference.

Progress · The 28 methods of `string` run on the four targets by scalars, with the tables of numbers-and-text 9 and 10 as their case (run/text/string-methods), the traps of `split` and `repeat`, and `ts-string-split-empty` and the position and limit rows of SYN14 (check/string-calls.cn). A text result is an owned string on every target: the view of `trim` and the borrowed append forms remain. `for (const c of s)` runs on the four targets over the list of `chars()` (run/text/string-loop); the loops that decode in place, as numbers-and-text 8.6 writes them, remain. The lint `text-index-loop` and the rows `ts-index-of` and `ts-index-of-compare` with their fixes are checked (check/text-index-loops.cn, check/index-of-compare.cn). A `char` is its code point in TypeScript and stands in a public function with the test for a scalar value (run/text/char-values, ci/test_public.py). `Bytes` with `string.bytes` and `string.fromUtf8` runs on the four targets, public functions included (run/text/bytes-values, run/text/bytes-utf8, run/traps/bytes-index, check/bytes.cn); Rust copies at the last use where the table moves, and its JSON form waits for `std:json`. `TextWriter` runs on the four targets and writes the parts of a template straight into its buffer (run/text/text-writer, check/text-writer.cn); like a map, an `&` writer is returned and stored back on TypeScript and Kotlin, and `toString` always copies on Rust. A public function replaces an unpaired surrogate of its caller (ci/test_public.py). L7 and the benchmarks remain.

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

- [ ] All row keys have their required examples. Formatting keeps the 52 goldens and every valid input is idempotent.
- [ ] Rechecking after a safe fix removes its intended problem without changing unrelated source.

Progress · Every prelude operation of appendix A runs on the four targets. `Range` is a value with `reversed` and `step` (run/syntax/range-values, run/traps/range-step-*, check/range-values.cn); a loop over `(a..<b).reversed()` or over a literal step is a native counted loop. The runtime of TypeScript takes the last value from remainders, because `last - first` of the text in targets/typescript.md, section 12.9, is not exact beyond 2^53. A named function is a value in every form of types 10.6: static, generic, of the prelude, with a default or a rest parameter, `async`, and `from` of an enum (run/functions/named-values, check/functions-named-values.cn). `always-traps` covers the literal arguments of diagnostics 7.2 (check/literal-traps.cn). `sort(comparator)`, `toSorted(comparator)`, `sortBy`, `findLast`, `findLastIndex` and `compare` are in run/functions/array-sort-by and check/array-sort-by.cn, with the row `ts-sort-float`. A comparison of the declarations with appendix A found two wrong signatures, now right: `findIndex` gives `int?`, and `reduce` takes the function first and gives it the index. A comparator that names an `&` parameter stays CN2699. Every key of SYN14 has its row cases (267 folders check/syntax-ts-* and the like, with the message, the fixed text and the mark of the safe fix), and the runner does the steps of testing 4.5 on them: the first diagnostic, the code, the template of the message, the sample, each fixed text, and a second check after a safe fix. Each row of SYN15 has a case check/rejected-*.cn, and each error of VAL13 a case check/ownership-x*.cn; two cases with no mark hold what is legal. `gates/met.txt` does not name `m3`, so a new key with no case is skipped, not failed. Open: the formatter comparison of step 3 on every valid input, and the forms of 0.1 that still give CN2699.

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

- [ ] One command yields one result list across four targets. A failed test exits as specified, diagnostics point to source and state does not leak.
- [ ] Ordinary builds exclude tests. Defer await-in-test only to M5-04.

Progress · Local synchronous test runner implemented: all four real scratch hosts pass debug/release, direct assertion continuation, helper traps/restart/state, copy isolation, exact aggregate/Unicode/NaN formatting, canonical target comparison and both alternate checking modes. Library/empty/dependency/host-required cases, real source-error preservation, JSON and normal-build omission pass. Strict Rust/Swift/Kotlin regressions pass; await-in-test remains with M5-04. Full milestone acceptance remains open.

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

- [ ] Map bytes are deterministic across directories as specified. Known locations round-trip correctly without mapping synthetic code to a misleading user token.
- [ ] Supply reusable position fixtures for M5-06.

Progress · Partial local implementation: deterministic Source Map v3 encoding handles Unicode, CRLF, synthetic unmapped ranges and type erasure. Real service and Vite/Bun regression tests verify source contents and trivia-only map updates. Full prescribed position and host matrix remains outstanding.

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

- [ ] List each passing gate item with evidence. Verify intentional failures fail the check and no gate case is xfailed.
- [ ] A pending clause prevents a freeze claim. A documented M5-only feature dependency can remain open in this audit, with final verification in M6-06.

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

- [ ] A root package imports a shared package, invalid graphs report the correct path and rebuilding unchanged input writes nothing.
- [ ] No user file is overwritten or removed. Record invalidation counts and byte parity.

Progress · Partial local implementation: dependency graph resolution, safe target layouts, root-only fmt/fix, native execution on four targets, editor dependency invalidation and watch recovery pass regression tests. `export { a, b } from` leads each importer to the module that declares the name, also through other re-exports and packages; TypeScript and its mirror print the line (run/modules/reexports, check/modules-reexports, ci/test_mirror.py), with CN2206 and CN4202. A module that reaches one with an error is not lowered, so the error is reported one time. `import * as m` gives `m.x` in expressions, types and patterns, with editor completion, hover and definition (run/modules/module-alias, check/modules-alias-errors); repeated import names are CN2001 and a pattern is a use of an import (check/modules-duplicate-import). `std` and foreign modules remain. Remaining package/incremental acceptance and prerequisite integration are not signed off.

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

- [ ] Native callers compile across all four targets. Pure body changes preserve signatures except specified effects.
- [ ] check warns without writing records. build updates deterministically. sync verification continues in M5-07.

Progress · Partial local implementation: nongeneric public functions, native names, body-independent recorded signatures, sync, API-change diagnostics and C11 import-alias-shadow regression pass TypeScript, Rust and Kotlin (Swift skips conflicting same-module symbols under MOD5). Isolation-only body changes are tracked. Public records, enums and generic types with their functions cross the boundary on all four targets, with arrays, maps, sets, tuples, optionals, Result, Error, function values and changed parameters: native callers compile, run and trap on a value out of range at any depth, also when it crosses through a function value. A changed scalar comes back as the new value or in a holder on TypeScript and Kotlin (VAL6). A generic public function takes its hidden parameters, with the list factory on Kotlin; a public constant is a native constant; the fields of a public type and the constants have the native names of MOD5. A public alias and a public extern type are native aliases; Swift writes the native text of an extern type that is not public. Records of types, fields, variants and functions and the reserved or colliding native names of each are checked. A Json constraint, a changed function value and a non-public extern type of another module in a public signature are still refused (CN2699), and full milestone acceptance remains outstanding.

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

- [ ] Untouched supported starters pass check, build and test. Run prints the expected greeting with and without an argument.
- [ ] A second init preserves existing projects. A missing tool has a useful remedy.

Progress · Local run/new/init tooling implemented. Run passes all four native scratch hosts. Canonical init sources pass untouched Node/Cargo cn/canoa checks/builds/tests/public calls/default and Unicode arguments. New generates all six canonical templates offline, with mobile options, embedded verified Gradle wrapper/license, safe preservation, exact versions/names/extensions and JSON/human output. Swift/Kotlin/library greeting tests and real Swift/Kotlin host build/test/release/Unicode entries pass both extensions. Web/API/workspace language and full hosted-platform acceptance remain outstanding.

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

- [ ] Query tests assert exact ranges and symbol identities in both extensions. No editor-only type checker or filesystem access.
- [ ] Measure cache hits and invalidate after edits to a dependency.

Progress · Partial local implementation: pure snapshot IDE queries provide typed completions, hover, definitions, formatting, signatures, symbols and safe fixes. Imported nominal and generic function types and all four native API hovers pass tests. Full prescribed query/cache acceptance remains outstanding.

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

- [ ] All prescribed scenes pass and stale diagnostics never replace newer edits. Measure edit-to-diagnostics against 50 ms under §12.6.
- [ ] Report any host limitations and exclude foreign engine features until M7.

Progress · Partial local implementation: stdio lifecycle, cancellation, unsaved multi-root snapshots, Unicode, safe fixes and save-only native TypeScript checks pass, with real VS Code and Zed host evidence. The full TEST4 rich fixture now checks/emits: in-memory edit max 12.63 ms, stdio max 13.32 ms on the local machine. Qualified hardware, same-CPU baseline and full prescribed scenes remain outstanding.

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

- [ ] Local package installs run check and preserve the underlying exit status on both hosts. Include packed-file listings and version evidence.
- [ ] No registry publication, tag or unapproved license choice.

Progress · Partial local implementation: private launcher/platform tarballs pass offline packing, fresh Linux consumer installation, exact pins, executable selection, argument/signal/exit forwarding and version checks. Actual darwin-arm64 consumer proof and release ownership decisions remain outstanding. No publication or license choice was made.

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

- [ ] Every host consumes the same shared logic successfully. One canoa test invocation reports all four targets.
- [ ] Archive commands and outputs per host and include a clean regeneration check.

Progress · Partial local implementation: real local Cargo, SwiftPM, Gradle JVM and Vite/Bun integration checks pass. Gradle uses the exact printed hook and proves debug/repeat/release output plus native-error recovery. Android, required hosted platforms and unified language-test command remain outstanding.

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

Progress · Lab L4 ran in `labs/typescript-check` on TypeScript 6.0.3, 7.0.2 and a development build of 7.1. A wrong `extern` gets its Canoa place on all three, the conversion rejects `any` and `unknown` for 15 of 15 types, and the 71-line client of the editor API answers hover in raw text, completion and edits on both wire forms. The check of one page with `dom` takes 251 ms on 7.0.2 and 1009 ms on 6.0.3, over the budget of 1 second: question O19 asks the owner about 6.0. No fallback is used. A stable 7.1 was not on this host, so its row of TOOL9 waits for a run on it.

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

- [ ] The nine target-code fixtures pass including triple fences and out-of-configuration errors. Host and inline variants compile against actual native code.
- [ ] No stub that traps replaces a supported binding.

Progress · Partial local implementation: a synchronous `extern fn` in the inline form, in the host form or in one form for each target, and top-level raw blocks, run on four targets. The text is printed byte for byte with its source position; an `int`, a fixed-width number or a `char` in a result has its entry check at every depth, one private `cn_in<n>` for each concrete type with a part to check (run/ffi/extern-checks, run/ffi/extern-checks-result); a signature without a native form is CN4005, and CN4001 to CN4004, CN4101 and CN9001 have cases and pages (run/ffi/extern-inline, run/ffi/extern-host with one project for each case on Rust, Swift and Kotlin, check/ffi-extern-*). A failure of native code is the `Err` of a `Result<T, Error>` result, and a trap passes the catch (run/ffi/extern-result). An `extern type` is a native alias whose value is a handle without copy, equality, order, text or hash; it exists only on the targets with an entry, and a Swift type that holds one does not say `Sendable` (run/ffi/extern-type, check/ffi-extern-type.cn). The host form is one generated function for each `extern fn` that calls `host.ts`, `crate::host`, or the host function of the Swift module or the Kotlin package; that function has the typed call of the check line, so there is no second check line, and a wrong TypeScript host function is reported at the `extern` line. The flush of `print` stands at the start of the generated function, not as a `$Flush()` statement before each call as ir 10.2.6 says; the order of output is the same. An `&` parameter has the form of interop 9.2: an array, a map, a set or a record changes in place, and on TypeScript and Kotlin another type is given back, alone or in the holder `{ result, p<i> }` (`cn_holder_<f>` on Kotlin, where a string is a `StringBuilder`); the new value is checked as a result is (run/ffi/extern-changed, run/ffi/extern-changed-host). A function value crosses in both directions; when a value that goes through it needs work, the `extern fn` wraps it in `cn_call<n>` around a call of `cn_n_<name>`, which holds the native text (run/ffi/extern-functions, run/ffi/extern-functions-host). A generic extern gets its hidden parameters after the declared ones, and its made checks and wrappers share its type parameters (run/ffi/extern-generic, run/ffi/extern-generic-host). `@ts(...)`, `@rust(...)`, `@swift(...)` and `@kotlin(...)` print before the native declaration, and CN4012 is live (run/ffi/target-attributes). The foreign imports of the four prefixes serve native texts and `extern type` entries: each file gets the names that it uses, and CN4201, CN4203, CN4204 and CN4205 are live (run/ffi/foreign-imports). A `ts:` name in Canoa code (M5-07) waits. An `extern async fn` has the inline and the host form, with the awaited value checked as a result and a rejection as the `Err` of a `Result<T, Error>` (run/async/extern, run/async/extern-host). An extern in an `impl` (the open question O16), an `&` function value and a function value in the `Result` of an extern remain outstanding.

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

- [ ] A clean dev session and production build use the same semantics. Failed edits recover without a restart.
- [ ] Type checking sees the current declarations and shutdown leaves no child service behind.

Progress · Partial local implementation: real framed service tests execute JavaScript for all eight platform/mode pairs, declaration mirrors pass TypeScript consumers, Vite production/dev recovery and Bun preload/test pass. Client crash/framing tests reject pending requests correctly. Native interop prerequisite and full host/release acceptance remain outstanding.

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

- [ ] The same tables match the JVM byte for byte. Any fallback has written rationale, a regression and measurements on the emulator.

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

- [ ] Swift responses match the TypeScript contract byte for byte. Supply both build logs, Xcode first-build evidence and a successful incremental change.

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

- [ ] Gradle build and test pass, the Android module builds, and Kotlin output equals the TS response fixture. Cross-check Swift in M6-06.
- [ ] Capture JDK and emulator versions and generated-file ownership.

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

- [ ] Run existing editor tests and record live .cn and .canoa smoke sessions. Build every quick-start snippet.
- [ ] No unsupported feature appears as shipped and no license is assumed.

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

- [ ] Matrix covers Darwin, Linux and Windows on x64 and arm64. Missing binary or wrong version fails clearly.
- [ ] Supply artifacts and rehearsal evidence only. A rehearsal cannot substitute for required published-package checks.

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

- [ ] A scripted stdio session returns completion after document. and hover at the Canoa position. Stale and unavailable engines degrade cleanly.
- [ ] This task never blocks 0.1.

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

- [ ] Each proposal has alternatives, one invalid example, four-target test cases and measurable graduation criteria. No changes to 0.1.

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

- [ ] Include a deterministic timeout and cancellation test plan, ownership across isolates and an availability table. No unapproved public APIs.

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

- [ ] Provide one end-to-end Deal example, a malformed request, a backward-compatibility scenario and a measurement plan for boilerplate and bundle size.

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

- [ ] Present separate go or defer recommendations for the playground and output target. Neither changes the four-target release promise.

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

- [ ] Provide independent decision records, compatibility constraints, reproducibility tests and data needed before funding either change.

Verification · docs
