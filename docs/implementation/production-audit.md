# Production readiness audit

Result: **PARTIAL**. Current integration corrections require a fresh complete
validation run. Earlier passing checkpoints do not establish current production
readiness; the complete 0.1 release gates remain open.

Audited on Linux x86_64 on 2026-12-17, from base revision
`cb9791972a6ed9ee06048c5785d04d0b6f1ad8eb` plus the current uncommitted tooling
changes. This is local working-tree evidence, not a passing hosted platform matrix
or a release revision. The 66 cards in [TASKS.md](TASKS.md) describe work orders;
their checkboxes are not an implementation completion ledger.

## Latest completed integration checkpoint

The entries below supersede older counts in the chronological sections. They
cover generic enums, synchronous same-error Result propagation, the synchronous
test runner and canonical project tooling. Earlier tooling-only evidence is labeled below.

| Check | Local result |
| --- | --- |
| Workspace tests | 996 passed, 22 ignored, zero failures after helper promotion fixes; `target/production-display-workspace-final.log`. |
| Formatting, strict workspace Clippy, minimum Rust 1.98 check and pure-core Wasm build | Passed. |
| Full conformance in normal, ownership-off and facts-conservative modes | 148 programs, 168 diagnostic cases, 2,169 native executions, zero failures; `target/conformance/error-all-modes.json`. |
| Earlier tooling-only checkpoint | All 14 suites passed; commands and compiler digest in `target/tooling-checkpoint-current/results.json`. |
| Test runner and new projects | Four-target test runner and all six template-generation checks passed; 12 native starter test targets and four Swift/Kotlin host builds/tests/release entries passed. |
| Language examples | Eleven examples executed on four targets, 44 native runs; `target/production-error-examples.log`. |
| Strict diagnostic coverage | Latest diagnostic-only checkpoint: exit 3, 230 verified of 346 required codes; 233 pages. Missing 116 cases and 113 pages; `target/conformance/display-coverage-final.json`. |
| Explicit normally ignored native gate | All 22 passed with Node 26.14.0, zero ignored; `target/production-error-ignored.log`. |

The real VS Code extension host additionally passed imported generic `Box<User>`
and `Event<User>`/`Result<User, string>` nested field suggestions, native hovers, signatures, unsaved edits, diagnostics
and restart. The native Zed host passed adapter loading and configured/pnpm compiler
startup. Zed completion popup automation remains outside this host smoke.

Service-produced JavaScript additionally passes 144 Node/Bun executions across nine
fixtures, four JavaScript platforms and debug/release modes. The rich TEST4 fixture
meets all locally measured budgets: cold check 305.15 ms, edit median 12.13 ms /
maximum 12.63 ms, facts 5.12 ms, cold emits 399.37–449.72 ms and peak memory
470,880 KiB. Real stdio edit median is 12.63 ms, maximum 14.16 ms. The report
in `benchmarks/test4-local.json` identifies the measured binaries and source fixture.
Formal hardware/baseline qualification, hosted platforms, release distribution and
outstanding language gates remain open.

## Earlier executable evidence

Commands run from the repository root with Rust, Node, Bun, Swift and Java on PATH.
Local tools: stable Rust 1.100.1, minimum Rust 1.98, Node 24.22.1, Swift 6.4.2,
Java 25.0.5.1, Kotlin compiler 2.4.10 from Gradle 9.8.1.

| Command | Result |
| --- | --- |
| `cargo test --workspace` | Exit 0: 720 passed, 22 ignored, including documentation tests. Ignored native/lab tests remain separate obligations. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Exit 0. |
| `cargo build -p canoa_conformance` | Exit 0. |
| `target/debug/canoa_conformance check --mode normal --json target/conformance/readiness-check.json` | Exit 0: 139 diagnostic cases, zero failures. |
| `target/debug/canoa_conformance --target rust --mode normal --work-dir target/conformance/readiness-rust --json target/conformance/readiness-rust.json` | Exit 0: 132 run cases and 139 diagnostic cases. |
| `target/debug/canoa_conformance --mode normal --work-dir target/conformance/readiness-all --json target/conformance/readiness-all.json` | Exit 0: all 132 run cases and 139 diagnostic cases; 893 native executions across four targets. |
| `python3 ci/diagnostic-coverage.py --results target/conformance/readiness-check.json --json target/conformance/readiness-coverage.json` | Exit 3: incomplete strict diagnostic coverage, detailed below. |
| `python3 ci/test_examples.py target/debug/canoa --native rust --native ts --native swift --native kotlin --kotlin-lib /path/to/gradle-9.8.1/lib` | Exit 0: five projects, all four target emissions, and 20 native executions with the expected output. |
| `git diff --check` | Exit 0 for the audited working tree. |

The full normal-mode run exercised Rust 1.98 and stable, default Swift and
main-actor Swift, Kotlin JVM, and Node/Bun execution where the case selects those
engines. TypeScript compilation checks use the runner's configured version
endpoints. This is the **implemented** corpus, rather than every program still
required by the specification's corpus map. The JSON report records each actual
run and variant. No probe-mode, randomized differential, Android, Xcode or other
host result is inferred from this run.

## Examples and CI

[examples/README.md](../../examples/README.md) links the new hello, records, arrays,
optionals and enum-match projects. They include both source extensions, imported
record/function types, field access, copy isolation, iteration, narrowing and
exhaustive enum matches. Every sample has checked-in expected output.

[ci/test_examples.py](../../ci/test_examples.py) runs `check`, read-only format
validation and emission for all four targets in temporary project copies. It
compiles and executes each explicitly selected native target, checks the output,
and verifies that original project bytes remain unchanged. A requested missing
tool fails clearly. Native compilation uses warnings as errors. Kotlin compiler
jar discovery supports the Gradle distribution and the standalone CI SDK.

The existing CI workflow now records the example smoke command after building the
CLI: four native targets on Linux/macOS, and TypeScript/Rust on Windows. Those
workflow additions have not yet run on hosted macOS or Windows during this audit.

## Remaining release blockers

1. **Diagnostic coverage is incomplete.** Of 346 required noninternal codes,
   230 are verified by passing diagnostic cases and 233 have error pages.
   Therefore 116 required codes lack cases and 113 lack pages. The strict audit
   deliberately exits 3; these gaps cannot be closed by counting unrelated
   diagnostics or adding placeholder pages. The generated coverage report lists
   every missing code and assigns its area.
2. **No milestone gate is recorded as met.** `tests/gates/met.txt` is empty.
   A green advisory M1 workflow is not evidence that M1 or M2–M6 is complete.
   The existing task dependency graph and milestone acceptance criteria remain
   authoritative; examples and a semantic server do not waive those criteria.
3. **Later language and tool gates require independent evidence.** The full
   specified corpus ports, probe instrumentation and seeded differential checks,
   remaining standard-library/async/native interop features, full native interop, host integrations and application proofs must be reconciled against
   the M2–M6 cards. Existing passing tests verify only behavior they actually run.
4. **Release platform proof remains outstanding.** This audit ran on Linux only.
   macOS/Windows, six binary platform pairs, Swift/Xcode, Android runtime floor,
   package installation and release-host checks need the prescribed native hosts.
   No package publication, release tag, pushed commit or remote message was made
   by this audit.
5. **Editor release acceptance remains incomplete.** Live VS Code and Zed
   sessions now pass the typed suggestions and lifecycle checks described below.
   The exact TEST4 rich latency fixture now passes local measured budgets, as
   recorded below. Qualified hardware, a same-CPU baseline and the prescribed
   hardware/platform matrix remain unverified.

Do not mark the production goal or M6 gate complete from this local audit.

## Raw-value enum increment

SYN5 raw-value enums now check and execute on four targets. The implementation
validates raw types, unique decoded values (including integer spelling aliases),
missing values, payloads, generic parameters and integer bounds. The compiler
provides `.raw`, `.from(raw)` and fresh `.all` arrays with Canoa types, prints raw
values, and preserves declaration-order comparisons. Literal conversion errors
suggest the matching variant only where an enum is expected; other operators
explain how to read `.raw`.

Native output now provides Rust `raw`/`from`/`all`, Swift raw enums with
`CaseIterable` and scalar-exact string initialization, Kotlin raw fields and
companion members, and TypeScript unions of raw values. A private shared-IR helper
for source `.from` calls preserves single argument evaluation and avoids native
Swift constant-condition warnings without disabling warnings.

Validation on the candidate working tree:

- `cargo test --workspace`: exit 0, 734 passed, 22 ignored at this validation point.
- `target/debug/canoa_conformance --list tests/gates/enums.txt --work-dir target/conformance/raw-enum-final --json target/conformance/raw-enum-final.json`:
  exit 0, two programs, four diagnostic fixtures, 29 native executions across all
  four targets and normal/ownership-off/facts-conservative modes.
- `python3 ci/test_raw_enums.py target/debug/canoa --kotlin-lib /path/to/gradle-9.8.1/lib`:
  exit 0, four native consumer programs. Checks cover API names, raw values,
  missing lookups, Unicode normalization distinctions, fresh collections and
  positive/negative TypeScript type assignments.
- `python3 ci/test_error_examples.py target/debug/canoa`: exit 0, 50 runnable
  examples in 25 diagnostic pages, including the new CN2108 page.

The enum gate and native consumer checks are wired into CI. This increment does
not establish generic function values, JSON encoding or other pending language
and standard-library features.

## Additional local tooling work

The working tree now includes semantic IDE and LSP crates, typed VS Code/Zed
clients, native package discovery, and complete local extension artifacts.
Independent host checks exercised actual VS Code under Xvfb: imported record
completion, inferred parameters, imported signature help, unsaved buffers,
diagnostics and server restart. Real Zed startup was checked both with a configured
compiler and through a pnpm platform-package symlink. The adapter uses a WASI
component (`wasm32-wasip2`); a core `wasm32-wasip1` module failed the real host and
was replaced. The reproducible checks live under `editors/tests/`.

`ci/test_lsp.py` covers real framed stdio, imported/unsaved types, lexical scope,
versioning, Unicode, multiple package roots and loose files. LSP unit tests cover
cancellation, request snapshots, pull result IDs, signature help, symbols and safe
fixes. Protocol/session work follows the shared compiler; foreign TypeScript
engine support remains a separate obligation. The native TypeScript save stage
now runs through the shared host pipeline with stale-snapshot guards.

`ci/bench_lsp.py` records supplemental real-process latency on 500 modules and
100,000 lines with a 2,000-line edited module. Ten release edits measured a median
4.231 ms and maximum 4.713 ms, below 50 ms. The binary hash and host are recorded
in `benchmarks/lsp-supplemental.json`. This scalar fixture does **not** establish
the formal TEST4 rich-feature fixture or its hardware/thread matrix; rerun it
when the binary changes.

`npm/test_packages.py` passed offline packing and fresh consumer installation,
exact dependency pins, executable permissions, missing-package/override paths,
literal arguments, exit forwarding and the real compiler version. Preparation
validates native binary versions. These private local packages export only the
implemented launcher/binary resolver; Vite/Bun clients now pass real integration tests, detailed below; release
publication remains pending.

Twenty-four missing diagnostic pages were added with 48 runnable failing/corrected
programs. Raw enums added a further diagnostic page and pair of examples. All 50
programs pass `ci/test_error_examples.py`: the failing program must emit its named
code, and the corrected program must check successfully with all targets configured.
Sixteen project-error pages and fixtures cover manifest syntax/schema/paths,
entries, dependency graphs, names and promised targets. Current static coverage
is 148 marked codes and 148 pages; marks are not executable sign-off. Rerun strict
coverage with the final passing conformance report after integration.

The package graph now resolves dependency manifests breadth-first, preserves
package identity, checks cycles/names/promised targets, and restricts imports to
each package's direct contract. Five project regression tests passed. Independent
`ci/test_packages.py` passed sibling-package compilation and exact output on all
four targets, LSP dependency type changes/restoration, filesystem watch error and
recovery, and root-only `fmt`/`fix` protection including nested dependencies.
Dependency TypeScript output stays under `cn_deps/<name>/`, with one root runtime.
Conformance fixture loading now includes dependency manifests and missing source
folders; its final integrated rerun remains required while generic language work
is in progress.

`canoa_emit_ts::source_map` now implements the normative Source Map v3 encoder.
Tests match the chapter's exact nested-span example and cover Unicode, CRLF,
unmapped boundaries and the UTF-16 column changes caused by blanked type bytes.
The service now uses this encoder for actual transformed modules.

## Generic function execution increment

Source generic functions now retain their type binders through checker, IR,
lowering and all four native targets. Explicit/inferred arguments and caller
parameter forwarding use native generics; TypeScript/Kotlin also receive copy
and equality dictionaries. Rust and Swift preserve value semantics with native
copies and scalar-correct equality. IR validation checks binders, instantiated
argument/result types and hidden capability arguments.

The imported `functions/generic-functions` program exercises `first<User>`,
explicit primitive arguments, generic forwarding, nullable type arguments,
written optional parameters, scalar Unicode equality, nominal/array/shape
Equatable behavior, and independent copies through arrays, inline records,
tuples and nested generic dictionaries. Generic array search receives the caller's
equality operation; generic `Array.filled` receives the caller's copy operation,
including arrays of generic elements. A second generic parameter verifies
that helper binders preserve parameter numbering without requiring unrelated
capabilities. It passed all four native targets under normal, ownership-off and
facts-conservative modes, including the normal release probes (14 executions).

Validation commands:

- `cargo test -p canoa_lower -p canoa_emit_rust -p canoa_emit_ts -p canoa_emit_swift -p canoa_emit_kotlin -p canoa_ir`: exit 0.
- `cargo clippy -p canoa_lower -p canoa_emit_rust -p canoa_emit_ts -p canoa_emit_swift -p canoa_emit_kotlin -p canoa_ir --all-targets -- -D warnings`: exit 0.
- `target/debug/canoa_conformance --case conformance/run/functions/generic-functions --jobs 4`: exit 0, all four targets, all three modes.

Generic enums, public/defaulted/recursive generic records, executable non-Equatable
capability bounds, generic function values and custom impls remain separate obligations.
Private/exported generic records are covered by the later increment below. Unsupported source
forms remain explicitly gated; this increment does not complete M2-10.

The full normal corpus passed 136 programs and 157 diagnostic fixtures after
this increment. Final integrated workspace validation must run after all agents
finish shared compiler/service changes; concurrent rebuilding invalidated one
intermediate LSP doctest artifact despite all unit/property tests passing.

## Native TypeScript stage evidence

The shared host check stage now discovers and executes the project's native
TypeScript compiler. Six host integration tests passed against the installed
TypeScript 6.0.3 and 7.0.2 packages. They exercise missing-compiler diagnostics
without creating `.canoa`, handwritten TypeScript errors with the native source
and byte position preserved after an inline non-BMP comment, successful recovery,
unchanged generated/native/runtime timestamps, stale copied and generated source
removal, JSONC solution references, excluded test files, standalone projects
without a package manifest, and serialization of the check-folder lock.

Nested selected configurations retain the original meaning of `include` and
`exclude`: their patterns are rebased into the copied source layout. The test
requires a bad handwritten file to report an error while an excluded test file
remains ignored, so silently omitting both files cannot satisfy it. Standalone
checks stage a reserved ESM package manifest without changing the user's project.

- `CANOA_NATIVE_TS_TESTS=1 cargo test -p canoa_host typescript::tests -- --test-threads=1`: exit 0, six tests, both installed compiler versions exercised.
- `cargo clippy -p canoa_host --all-targets -- -D warnings`: exit 0.

The native integration gate runs explicitly on Linux, macOS and Windows CI and
fails if the pinned compiler packages are missing. Service and declaration-mirror
black-box checks are wired after the CLI build on the same platforms. These host
checks do not themselves establish CLI or editor save-stage behavior; those
integrations require their own final validation.

## Compile-check coordination

`canoa_host::check_native` shares plain TypeScript checks and strict multi-target
checks. A compile check resolves the nearest Cargo, SwiftPM or Gradle host,
refreshes explicit Rust/Swift generated sources in debug mode, and leaves hook
outputs to Cargo and Gradle. It executes the commands of FFI11, maps native
positions through the existing output maps, and reports CN5201 when a host or
executable is unavailable or a native build fails before checking the host code.
Cargo messages are filtered by the opaque package identifier selected from
`cargo metadata`; dependency errors therefore cannot become errors in the host's
Canoa source.

Six coordinator tests passed with actual Cargo and SwiftPM executions. They
cover explicit Rust output freshness, unchanged timestamps and stale deletion,
handwritten Rust/Swift errors and recovery, Cargo hook ownership, dependency
failure filtering, missing configured hosts, and an invalid Swift package
manifest. A controlled Gradle wrapper verifies root/subproject JVM/Android task
selection, native Kotlin diagnostic mapping, execution failure and hook output
ownership. The separate real JVM hook proof below provides end-to-end evidence;
Android remains command-selection evidence only.

- `CANOA_NATIVE_CHECK_TESTS=1 cargo test -p canoa_host native::tests -- --test-threads=1`: exit 0, six tests.
- `cargo clippy -p canoa_host -p canoa_project --all-targets -- -D warnings`: exit 0.

The explicit native coordinator gate is wired on Linux, macOS and Windows;
Windows runs the supported Cargo and missing-host cases. Final CLI exit priority
and shared workspace validation remain integration checks.

No release gate or production completion is inferred from these increments.

## Integrated tooling checkpoint

Real VS Code and Zed checks passed again after generic function support. The
VS Code extension host verifies imported record fields, generic signatures and
inferred result fields, unsaved buffers and restart; Zed verifies configured and
pnpm executable discovery. The framed stdio regression also passes.

`npm/test_plugins.py` passes a real Vite production SSR build whose bundle executes
in Node, a development SSR session with edits, comment-only updates, type errors
and recovery, and Bun preload plus test execution in debug and release modes.
The shared client rejects malformed replies and rejects every pending request
when the service crashes; fragmented Unicode frames and out-of-order replies
also pass. These are Linux execution results, not a hosted release matrix.

`npm/build.py` verifies checked-in JavaScript and declarations against both
TypeScript 6.0.3 and 7.0.2. Packages ship no install script. CLI native TypeScript
checks pass human/JSON source positions, status, missing-compiler warnings and
watch recovery after native file or configuration changes. Source builds remain
separate from native checks. Final `--compile` and public native API integration
are still in progress at this checkpoint.

Two checked-in [tooling examples](../../examples/tools/README.md) now pass real
Vite server bundling, Node execution, Bun runtime/tests, native TypeScript checks
and source-format validation in temporary copies. They exercise both source
extensions, typed record imports and an internal generic function behind a
monomorphic native wrapper. This caught and fixed missing type-only ranges in
generic JavaScript emission; the examples execute the emitted JavaScript rather
than relying on source emission alone.

## Real Gradle JVM hook and CI provisioning

The Linux JVM proof now runs the exact hook printed by `canoa init` through
Gradle 9.8.1 and KGP 2.4.10, using Java 25.0.5.1 and Java 21 class-file output.
It preserves the original host build bytes, merges only the printed hook,
generates a real checksum-pinned wrapper, and runs the untouched scalar starter
in debug, repeated debug and release modes with exact `Hello, world!` output.
Unchanged debug generated files retain their timestamps. Real
`canoa check --compile` succeeds; a handwritten Kotlin `String = 42` produces
one CN4601 at the native path/source and exit 1, then succeeds after repair.
No init or JVM hook template change was needed.

`ci/install-gradle.sh` downloads the official distribution through the existing
verified-fetch helper, using the published SHA-256
`dce76f55f8e251a3a1f130eb120f30b3d271de2b76c9b0729d316b5a1b6dc01f`.
Only the archive is cached. Its digest is checked on every install, and the
extracted tree is rebuilt, so stale or altered extracted files cannot become a
trusted cache hit. The generated test wrapper uses that same checksum and,
when present, the already verified local archive. Redirects still require the
pinned digest; the Gradle download has an explicit 120-second transfer bound.

Validation on Linux:

- `bash ci/install-gradle.sh`: cold verified download and warm verified-cache extraction passed; the version probe reported Gradle 9.8.1.
- `python3 -B ci/test_install_gradle.py`: four tests passed, covering cold/warm installation, corrupt archive replacement, altered extracted files, wrong digests/versions and a missing Gradle executable.
- `python3 -B ci/test_fetch_verified.py`: eight tests passed, including redirect digest enforcement.
- `python3 -u ci/test_gradle_host.py target/debug/canoa --gradle target/ci/gradle/gradle-9.8.1/bin/gradle --offline-only`: passed against the verified CI installation and a real wrapper.

Linux and macOS CI now provision this distribution, run the normal proof with
permission to resolve the exact pinned KGP dependencies, then run the proof
with `--offline-only` after that successful cache population. No cache-hit flag
is treated as proof that KGP dependencies exist. Hosted macOS execution remains
pending; Windows and Android are not covered by this JVM proof.

## Native runtime boundary checkpoint

The standalone Kotlin compiler is now provisioned separately by
`ci/install-kotlin.sh`. The Kotlin 2.4.10 release ZIP uses the official release
SHA-256 `473dd66c7a3ef4b182065b3da670466c1bf2773a9dbb0ed8b33a39fe9d4f876d`.
The compiler archive and coroutines jar are verified on every install; extracted
tools are rebuilt from the verified archive. Linux/macOS CI caches only those
verified download inputs and runs three loopback installer regression tests.
Cold and warm real installations passed. The full CI Python unit suite passed
all 36 tests after the installer split.

With `CANOA_TARGET_TESTS=1`, explicit Kotlin compiler/stdlib paths and independent
output directories, the four emitter suites and native loop-view suite passed
123 tests: Rust 37, Swift 31, TypeScript 30, Kotlin 22, loop views 3. These include
the executable runtime boundaries rather than their default early-return paths.
Evidence is in `target/production-boundary-{rust,swift,ts,kotlin,loop-views}.log`.

All 22 normally ignored conformance tests were then executed serially, with all
required `CANOA_*_OUT` directories set. The initial checkpoint passed 21 and
failed one (`payload_layout_tests::derived::payload_derived_operations_run_on_all_native_profiles`).
Swift 6.4.2 rejects a generated `CnEq` forwarding method on the empty recursive
`Loop` enum under warnings-as-errors: forwarding its uninhabited `other` argument
is diagnosed as unreachable. The Swift emitter now uses an empty method body for uninhabited arguments,
which Swift accepts without executing a statement; even an empty switch triggers
the warning during SIL generation. The focused native fixture now passes all
seven profiles with Node 26.14.0, and 32 Swift unit tests plus strict Swift emitter
Clippy pass. Initial failure evidence remains in `target/production-ignored.log`;
the corrected focused run is in `target/production-swift-fix-native.log`.

The local runtime versions for this checkpoint were Node 24.22.1, Bun 1.4.5,
Swift 6.4.2, Rust 1.98/stable, Java 25.0.5.1 and Kotlin 2.4.10. The workflow pins
Node 26.14.0; local Node 26 execution is not claimed by this checkpoint.

The TypeScript boundary suite was repeated with the pinned Node 26.14.0 and
passed all 30 tests (`target/production-boundary-ts-node26.log`). Linux CI now
runs `ci/test_ignored_native.py` explicitly through `ci/record.py`; the gate
requires Linux GNU time, discovers at least 22 ignored native tests, assigns
every required native output directory and runs all discovered tests serially.
It does not count default early returns or unavailable-tool skips as evidence.

The exact Linux CI gate subsequently passed all 22 ignored native tests with
Node 26.14.0: zero failures and zero ignored tests, in 202.07 seconds. This full
rerun includes the repaired Swift recursive-enum derived operations and the
native reference benchmark digests. Evidence: `target/production-ignored-node26.log`.

## Pure local lambda lifting

Immutable local bindings may hold noncapturing scalar lambdas with explicitly
typed parameters and inferred scalar expression results. Lowering reserves
stable private function slots, erases the runtime lambda binding and emits
ordinary direct calls. Each lifted function has an independent compact local
table; lambda parameters do not leak into the containing function. Existing
scalar conversion, arithmetic checks, string equality and evaluation order are
shared with ordinary function lowering.

This increment supports int, float, bool and string parameters/results and pure
literal/parameter, unary, binary and conditional bodies. Captures, aliases,
passing/returning/storing function values, higher-order calls, async/generic
lambdas, block bodies and calls/global references inside a lambda remain gated.
Function types and parameter scopes remain available to frontend/IDE queries.

All 55 lowerer unit tests and strict IR/lowerer Clippy pass. New regressions
validate raw and all four legalized IR forms, including lexical shadowing,
six independently typed lifted functions and interaction with record derived
operations, generic calls and raw-enum generated helpers. Evidence:
`target/production-lambda-lower-unit.log` and `target/production-lambda-clippy.log`.
The focused `tests/conformance/run/functions/local-lambdas` native fixture passed
all four targets in all three available modes through the current debug runner.
This is evidence for the stated subset, rather than full lambda language support.

## Private state, typed local functions and full rich latency fixture

Private scalar module variables with literal initializers now execute on all four
targets. Reads, writes, compound assignments and increments preserve evaluation
order. Rust/Swift cells, Kotlin initialized-cell thread guards and TypeScript
reserved backing names cover the native differences. Dynamic initializers,
exported mutable variables and non-scalar module state remain gated.

Local immutable bindings can hold explicitly typed, noncapturing scalar lambdas
whose scalar result is inferred from a pure expression. Direct calls use ordinary
private lifted functions; no runtime function-value representation is claimed.
Captures, aliases, escaping values, callbacks, generic/async functions and block
lambda bodies remain gated. Negative checker tests enforce these limits. The
read-only adversarial audit found no additional bug in the admitted subset.

The combined fixtures in `tests/gates/state-functions.txt` pass on all four targets
in normal, ownership-off and facts-conservative modes. They check scalar types,
shadowing, exact string equality and compound assignment whose right-hand side
mutates the same state. The LSP black-box test verifies lambda parameter types,
inferred call results, module-variable types and parameter scope boundaries.
Source-derived public API tests cover loss of `[free]`, Swift isolation and
CN4501 notes identifying the helper and module state, without writing output.
Workspace validation passes 835 tests with 22 normally ignored tests; the ignored
native checkpoint remains separate. Six language examples pass 24 native runs,
including the new [functions example](../../examples/functions/src/main.cn).

The actual rich TEST4 fixture is now accepted: all 500 modules, 100,000 lines,
509 module variables and 5,090 lambdas are present. The local release measurement
passes every measured budget: cold check 289.50 ms, facts 5.60 ms, in-memory edits
12.13 ms median / 12.63 ms maximum, cold emits 386.99–429.54 ms and peak memory
463,444 KiB. Real stdio edit latency is 12.42 ms median / 13.32 ms maximum.
`benchmarks/test4-local.json` records exact hashes and raw samples. It deliberately
keeps `formal_pass: false`: the qualified hardware, exclusive-use, same-CPU main
baseline and prescribed platform comparison are still unverified. Older admitted
subset and scalar reports remain supplemental historical evidence.

## Scratch run planning and full JDK proof

The pure scratch planner validates target/entry selection and traverses the
reachable Canoa import graph in workspace path order. Standard-library
declarations and unrelated modules are excluded from emission; whole-unit
checking remains in `Snapshot::build`. Needs-host analysis reads declarations
and foreign imports, including transitive modules, without inspecting raw native
text. Gated extern declarations retain this metadata without enabling execution.
Fixed host files follow CLI section 11; native module names reuse emitter naming.
`Built.runtime_needs` aggregates selected emitted module metadata. Admitted
synchronous runtime parts need no additional native dependencies.

All 68 project unit tests, both shared native-name regressions and strict
project/Rust-emitter/Kotlin-emitter Clippy pass. Evidence:
`target/production-scratch-project-unit.log`, `target/production-scratch-clippy.log`.

The Kotlin run proof exposed a local JRE without javac. A full Temurin JDK was
installed only in `target/ci/jdk/jdk-25.0.5.1+2`; java and javac report 25.0.5.1,
with runtime build Temurin 25.0.5.1+2-LTS. The official Adoptium archive was
verified before extraction with SHA-256
`760f91b22c3efc9bd1b64ff950598231be82928cc807e30691a0e7a2995a62c0`.
Source: [official Adoptium release archive](https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jdk_x64_linux_hotspot_25.0.5.1_2.tar.gz).

With JAVA_HOME/PATH pointed to that JDK, real Kotlin scratch runs pass
debug/repeated-debug/release, Unicode arguments, status 7, source/cache
preservation, whole-unit errors, missing tools and trap status 70. Evidence:
`target/production-run-kotlin-jdk.log`. Global Java settings and the normative
scratch template were preserved. CI setup-java already installs a full Temurin
JDK, so an extra CI installer was unnecessary.

The integrated `ci/test_run.py` now passes all four real native scratch hosts in
one project (`target/production-run-all4.log`). Besides debug/repeat/release and
program status/arguments/traps, it verifies an ancestor Cargo workspace, an
explicit target directory overriding `CARGO_TARGET_DIR`, unchanged generated
mtimes, preserved native caches and original bytes, and whole-unit error priority.
Moving the entry to `type/when.cn` proves native keyword escaping and stale-file
removal. JSON compiler reports remain on stderr before program execution.

The proof is wired on Linux/macOS for all four targets and on Windows for
TypeScript/Rust; hosted execution remains outstanding. The CI installer now
checks `javac` as well as `java`, with all six installer regressions passing.
A review also reproduced and fixed a non-executable Unix PATH entry hiding a
valid later tool: discovery shares the existing native TypeScript eligibility
helper. The Rust init instructions and smoke entries no longer remove argv[0]
twice. Untouched Node/Cargo starters and offline debug/repeat/release hook tests
pass again (`target/production-run-init.log`).

Formatting, strict workspace Clippy and the minimum Rust 1.98 all-target check
pass after scratch integration. `canoa test`, full template creation and canonical
starters remain separate obligations; this increment does not complete M4-03.

The integrated scratch-runner workspace test run passes 853 tests, with 22 native
tests still separately accounted for (`target/production-run-workspace.log`).
The pure compiler/project and formatter also build successfully for
`wasm32-unknown-unknown` with minimum Rust 1.98, locked dependencies and offline
resolution (`target/production-run-wasm.log`). This verifies the core build;
it does not imply a browser transport or a WebAssembly language runtime.

## Generic nominal records

Private/exported generic records now retain native declaration binders and
applied type arguments. Shared IR substitution gives field reads, writes,
patterns, projections and analyses the applied field type, including a record
parameter bound to a different caller parameter ordinal. The lowerer materializes
the finite field-type closure before immutable analyses.

Each record has one generic copy helper and one generic equality helper.
Applications carry explicit type arguments and recursively bound dictionaries,
including closed record types and collection copy callbacks. This uses native
generics rather than generating a helper per record application. Equality
requirements follow the instantiated fields; constructing a record does not add
an Equatable requirement. Public/native generic types, defaults, unused binders,
recursive generic declarations, generic enums and unsupported capabilities
remain gated.

Validation: 79 IR tests and 56 lowerer tests pass, including nested applied field
substitution, single-template helper counts, Box<B> in a function with <A,B>,
record spread/destructuring, implicit collection-copy dictionary use, all four
legalized IR forms and rejection of an incorrect helper instantiation. Strict
IR/lowerer Clippy passes. Evidence:
`target/production-generic-records-ir-lower.log`,
`target/production-generic-records-clippy.log`.

The integrated generic-record fixture passed all four native targets in all
three available modes. It covers cross-file records, copies and field/root
stores, nested arrays/dictionaries, optional fields/arguments, spreads and
patterns, Unicode-distinct string equality and NaN equality. Broader workspace
and corpus checkpoints remain separate integration evidence.

## Import hygiene and generic signature scaling

Imported types and items now retain canonical producer names and carry separate
consumer binding names. Source aliases are used when hygienic; generated
helpers receive reserved, distinct bindings. The lowerer allocation is
deterministic across source installation order. TS/Rust/Kotlin use these
bindings; Swift follows MOD5 and reports collisions instead of renaming exported
names. An exported signature exposing a private type reports CN2207 rather than
exposing a private native helper. The alias regression validates canonical names,
First/Second bindings, unique helper imports, reversed installation order and
all three applicable legalized IR forms.

A branching, acyclic generic-record signature previously caused eager expansion
of every concrete descendant application, even for an unused function. Finite
value and layout analyses now cache symbolic parameter/constant dependencies.
Only accessed record applications and declaration templates materialize their
immediate field types. No valid-type gate or budget changed. Two IR regressions
cover optional/array/uninhabited/indirect layouts and a 31-level branching graph
without transitive type-table growth.

On the same machine, three fresh debug CLI builds per depth gave these medians:

| Branching depth | Before | After |
| --- | ---: | ---: |
| 4 | 0.01105 s | 0.00595 s |
| 8 | 0.33030 s | 0.00664 s |
| 10 | 4.33351 s | 0.00719 s |
| 20 | not measured | 0.00963 s |
| 30 | not measured | 0.01259 s |

Generated output trees at depths 4 and 10 were byte-identical before and after.
These are debug regression measurements, not a release SLO result. Evidence:
`target/production-generic-materialization.json`,
`target/production-symbolic-records-core.log`,
`target/production-symbolic-records-clippy.log`.

## Generic source records and review corrections

Private/exported generic records now preserve applied fields through construction,
mutation, destructuring, spread, copy and equality. One generic helper template
per declaration receives complete type arguments and dictionaries, including
caller B inside `<A,B>` and nested arrays, tuples, records and optionals.
Construction does not require equality. Defaults, unused binders, recursive
generic records, generic enums, other capabilities/ordering and native public
generic types remain explicitly gated.

The complete corpus passes 141 programs, 162 diagnostic cases and 2,071 native
executions across normal, ownership-off and facts-conservative modes
(`target/conformance/generic-records-all-modes.json`). The generic-record fixture
passes all four targets, including Unicode/NaN equality, whole-tuple replacement,
copy isolation, slices and closed filled-array callbacks. The alias fixture runs
on TS/Rust/Kotlin; Swift rejects its duplicate exported names under MOD5, verified
by a separate CN4705 case and the explicit unsupported entry. This is a language
restriction, not a waived native regression.

Independent review fixed imported type/helper alias collisions, missing nested
copier retention and dictionary-use tracking, the Rust comparator callback alias
route, Swift's `Self` binder hygiene, private types exposed through exports
(CN2207), reserved/duplicate binders and invalid `void` type arguments (CN2120).
Producer names remain canonical; consumers receive hygienic local bindings.
Exact prelude identity controls the special Task/Result void positions; this does
not enable those still-gated language/runtime features.

All 14 black-box tooling suites pass (`target/generic-records-tools/results.json`).
The service executes 80 JavaScript runs in Node/Bun across five fixtures. Native
TypeScript 6/7 mirrors validate applied records and reject incorrect assignments;
real stdio completions infer `Box<User>` fields and follow unsaved dependency
changes. Seven example projects pass 28 native executions. Error pages now have
74 executable programs in 37 pages. Strict coverage verifies 163 of 346 required
codes and 162 pages, leaving 183 cases and 184 pages missing; it still exits 3.

A small unused branching generic signature exposed eager exponential type
materialization. Cached symbolic dependencies and operation-driven field
materialization reduced the debug n10 median from 4.3335 seconds to 0.00719
seconds; n30 takes 0.01259 seconds. Before/after outputs are byte-identical at
n4/n10. This is a local debug regression probe, not a release SLO measurement.
The source pattern, samples and provenance limits are saved in
`benchmarks/generic-record-materialization.json`.

### Canonical new-project file plans

The pure project planner embeds all six templates from CLI sections 10–12 and
the normative ten-file web template from npm-and-vite section 10.2. Canonical
sources are generated even where their language/runtime features remain gated;
file generation alone does not establish that those features execute. Gradle
9.8.1 wrapper scripts, jar and license are embedded; the license is distributed
as `gradle/wrapper/LICENSE.txt`. The official jar SHA-256 is
`3b8a25775a69158b5ad2b1d17a80a88dc7b40a352a73eb27d06c612a7ce68e98`.

For the workspace variant, CLI section 12.7 is applied by removing duplicate
member greeting modules and importing `shared/greet` directly. Its web member
calls `greet("web")` and drops the standalone click counter, because the shared
library greeting has one parameter. Standalone web bytes stay canonical. No
forwarding wrappers or source reexports are invented. Pure build regressions
verify the actual Swift public greeting head and Kotlin dependency package used
by native host tests. Six planner regressions cover canonical bytes, every file
set and mobile option, name/extension conversion, version pins, executable modes,
binary wrapper preservation and deterministic plans. Native host and mobile
build proofs remain separate from these file-generation checks.


## Synchronous test runner and canonical project tools

`canoa test` now checks real test bodies, records independent test facts, and
builds a library-aware native test program on every configured target. Direct
assertion failures record a source location and return from the test; helper
assertions remain traps. A trap prints and flushes the failure before status 70, and
the coordinator restarts the next test with fresh module state. State otherwise
persists within a process. Dependency tests are omitted. Host-required modules
are classified from declarations/imports; only the exact deferred host-extern
emission gate is waived for an excluded module. Actual name/type errors remain
visible and keep their source-error exit status.

The condition crosses an active-test runtime boundary before the explicit IR
failure branch. This preserves eager operands and lazy nested-value formatting
while compiling cleanly on Swift for local/mutable/conditional assertions. An
initial scalar-proof optimizer was removed. Raw IR declarations remain intact;
existing legalized flow/local cleanup removes dead continuations without
weakening V4/V5 validation. All supported closed scalar, optional, array, tuple,
record and raw/payload enum types have shared nested STR7 formatting, including
imported generic records. Generic Display functions remain separately gated.

The four real scratch hosts pass `ci/test_test.py`: normal-mode debug/release, both alternate
checking modes, exact failure messages, Unicode/NaN/copy semantics, direct
continuation, trap restart/state reset, source-order comparison, host exclusions,
empty/library/dependency projects, JSON and normal-build omission. Controlled
Node output injection verifies byte differences and one G10 report. A separate
31-case native review across four targets and two modes gives 248 expected
outcomes with zero diagnostics, including strict Rust/Kotlin builds and Swift
in both isolation modes. NFC/NFD restart names use scalar-exact matching.
Evidence: `target/production-test-all-hosts.log` and
`target/test-check-boundary-native.log`.

Canonical init now uses the unchanged specified main/greet sources. Fresh
Node/Cargo projects in both extensions pass checks, builds, greeting tests,
public native calls, default/Unicode arguments and repeated setup. The old
transition templates are unused. New-project creation writes all six canonical
sets offline, including mobile variants, binary wrapper/license, version pins,
name conversion, exact extension selection and executable modes under a
restrictive umask. Nonempty destinations and user files are preserved. Every
asset is embedded and included in the Cargo source-package list.

`ci/test_new.py` passes all generation checks, 12 native greeting-test target
runs, and real Swift/Kotlin host build/test/release-entry/Unicode checks in both
extensions. Host testing caught and fixed a global filename rewrite that had
changed Kotlin's `main.cnMain` symbol when selecting `.canoa`; only quoted source
filenames now change. Web/API/workspace scaffolding is canonical, but their
remaining foreign-value/callback/async/standard-library gates are not waived.
iOS/Android native builds and hosted platform/release qualification remain open.
Evidence: `target/production-new-all.log`,
`target/production-template-package-list.log`.

Real stdio editor regressions now cover test-body inferred generic fields,
separate test scopes, typed `assertEqual` suggestions and test-name outline
selection for quoted/plain-template names. Outline navigation previously
selected a body-local declaration; it now selects the actual name token.

## Generic enum integration

Private and exported generic enums now preserve applied payload types through
checking, lowering, copies, equality, matching, declaration mirrors and editor
completion. Explicit and inferred constructors, nullary variants, imported
aliases, optional payloads, `never` arguments, nested mutable copies and mutable
array iteration have real source regressions. Symbolic finite-value analysis
handles branching generic enums without expanding every applied family.

The complete three-mode corpus passes 143 programs and 164 diagnostic fixtures,
with 2,099 native executions. The generic enum gate also runs independently on
all four targets. The service executes 96 JavaScript cases across Node/Bun;
TypeScript 6/7 consumers accept correct generic enum payloads and reject wrong
ones. The stdio LSP suite and actual VS Code extension host verify payload
suggestions with substituted `User` fields. Unsaved imported type changes are
covered by the LSP suite. The actual Zed adapter starts the same server using
both configured and pnpm-discovered binaries; popup interaction is not automated.
All nine examples pass strict native execution on four targets. Test-runner
failure messages include a generic enum containing a generic record payload.

Evidence: `target/production-generic-enums-integration.log`,
`target/conformance/generic-enums-all-modes.json`,
`target/production-generic-enums-service.log`,
`target/production-generic-enums-mirror-first.log`,
`target/production-generic-enums-mirror-newest.log`,
`target/production-generic-enums-lsp.log`,
`target/production-generic-enums-vscode.log`,
`target/production-generic-enums-zed.log`,
`target/production-generic-enums-examples.log`,
`target/production-generic-enums-test-runner.log`.

Generic raw enums, native public generic enums, recursive/phantom generic
declarations and other capabilities remain gated. This work does not complete
M2-10 or establish full production readiness. The broad workspace property test found an invalid generic constructor namespace
type in raw IR. Lowering now maps it to the valid declaration template, and the
full corpus determinism property passes with the original validator intact.

## Synchronous same-error Result checkpoint

The ordinary prelude `Result<T, E>` has explicit compiler identity. User enums
named `Result` retain ordinary enum behavior and cannot enable `try`. The
checker infers inline `.Ok` and `.Err` constructors under a partial Result
context, requires an actual enclosing Result-returning function, rejects
optional operands and mismatched error types, and reports dropped Results.
Its symbolic occupancy analysis removes impossible variants without expanding
concrete generic families; the 32-level branching regression completes in
about 0.01 seconds.

Raw IR retains `Try`. Rust uses standard-library Result and native `?`; the
other targets capture the operand once and return a reconstructed Err with the
enclosing function's success type. Native source fixtures cover call arguments,
arrays, short-circuit expressions, conditional branches, repeated while
conditions, early failure in a for loop, generic forwarding, copied record
errors, NaN, scalar-exact strings, `never`, and traps that retain status 70.
Native integration found and fixed TypeScript's statically narrowed alternate
variant casts and Rust's bottom-type handling for inline Err propagation.

All four targets pass both Result programs in normal, ownership-off and
facts-conservative modes. The complete corpus passes 145 programs, 165 diagnostic
fixtures and 2,127 native executions. The stdio LSP and actual VS Code host
verify fields inferred from `try` and narrowed Ok payloads; cross-file unsaved
type changes are covered. TypeScript 6/7 consumers validate canonical Result
mirrors and reject incorrect payloads. Service JavaScript passes 112 Node/Bun
executions. Ten examples pass 40 native runs, and the test runner formats closed
Result failures consistently on all four targets. Four new diagnostic pages
bring the runnable page checks to 84 programs on 42 pages.

Evidence: `target/production-result-workspace.log`,
`target/conformance/result-integration.json`,
`target/conformance/result-all-modes.json`,
`target/production-result-service.log`,
`target/production-result-mirror-first.log`,
`target/production-result-mirror-newest.log`,
`target/production-result-lsp.log`, `target/production-result-vscode.log`,
`target/production-result-test-runner.log`,
`target/production-result-error-pages.log`,
`target/production-result-examples.log`,
`target/production-result-core-checks.json`,
`target/production-result-ignored.log`, `target/production-result-test4.log`.

Void success, conversion to Error, Result methods and higher-order callback
support remain explicit follow-up work. This checkpoint does not complete
M2-11 or the production-readiness goal.

## Void-success Result checkpoint

`Result<void, E>` now has a zero-argument source `Ok()` constructor. Both `.Ok`
and `.Ok(_)` patterns work; source bindings and member reads cannot expose a
void value. Statement-only `try` propagates failure without creating a void
local or reading the successful unit payload. Native generic Result retains
its unit payload: Rust `()`, Swift `CnVoid`, Kotlin `Unit`, and TypeScript
`undefined`. TypeScript declaration mirrors use the same unit type while
ordinary function returns remain `void`.

The complete corpus passes 146 programs, 166 diagnostic fixtures and 2,141
native executions in three modes. Workspace tests pass 954 cases; all 22
opt-in native tests also pass. Service JavaScript passes 128 Node/Bun executions.
The real VS Code host and stdio LSP check zero-argument signature help and hide
void payload fields. The test runner prints `Ok()` consistently in assertion
failures. All ten examples execute on four targets; the Result example now
uses void validation before returning a value.

Integration found and fixed a Kotlin unit-copy callback warning, a TypeScript
mirror unit mismatch, and a shared-enum mutable-loop compiler panic. Enum and
tuple replacements now receive an index scratch slot and use existing array
aliases for immediate writes; record mutation retains its previous path.
Permanent tests cover copied Result arrays and string-payload user enums.
A separate runtime-name audit rejects 26 reserved-name probes before emission
and runs a user-exported type named Result beside canonical Result on all four
targets. No collision defect was found.

Evidence: `target/production-result-void-workspace.log`,
`target/conformance/result-void-all-modes.json`,
`target/production-result-void-service.log`,
`target/production-result-void-lsp.log`, `target/production-result-void-vscode.log`,
`target/production-result-void-mirror-first.log`,
`target/production-result-void-mirror-newest.log`,
`target/production-result-void-test-runner.log`,
`target/production-result-void-examples.log`,
`target/production-result-void-core-checks.json`,
`target/production-result-void-ignored.log`,
`target/production-result-void-test4.log`,
`target/result-runtime-names-audit.log`, `target/result-runtime-names-positive.log`.

Error construction/conversion, generic display, Result methods, async and the
wider production gates remain open. No milestone has been marked met.

## Opaque Error and primitive conversion checkpoint

The canonical prelude Error is a genuine opaque shared type, with a constructor
and read-only name/message properties. It cannot be constructed from a record,
mutated through properties, hashed or ordered. A user record also named Error
retains its own identity and mutable fields. Equality compares name and message
without Unicode normalization. Display follows ERR5, including empty-name and
empty-message cases, and works in print, templates, explicit string conversion
and nested assertion output.

Closed bool/int/float/string errors convert to canonical Error before raw Try.
The actual source error type is inferred before the destination Error fallback;
inline Err literals retain their primitive type. Shared typed IR captures the
operand once, converts the Err branch and preserves Ok values, including void
and never. Generic success types are supported; generic or aggregate error
conversion remains gated pending broader display support.

The complete corpus passes 148 programs, 168 diagnostic cases and 2,169 native
executions. Both TypeScript versions reject forged structural Errors and writes
to readonly properties. The actual VS Code host and stdio LSP verify properties
and constructor hints, including independent invalidation of a user Error type.
Service JavaScript passes 144 Node/Bun executions. Eleven examples pass 44 native
runs. Test-runner failure text includes opaque Errors and arrays of Errors.

Additional review found an existing crash when formatting arrays of
uninhabited elements, followed by a Swift warning from their equality helpers.
Both helpers now use finite-value information; necessarily empty arrays format
as [] and compare equal. Caller operands still execute once in order. Strong
IR validation now permits empty never arrays already admitted by the checker;
void arrays remain invalid. Permanent test-runner and lowering regressions cover
never, impossible payload enums and tuples with impossible fields.

Rust uses an internal Arc over the normative native Error data, preserving
constant-time shared Error copies. The runtime wrapping of already owned name
and message strings moves them; borrowed/literal string argument materialization
can take linear time before wrapping. Immediate borrowed property reads are
constant-time; an escaping owned-string getter result can require a linear
copy. These are explicit open cost-contract concerns, not fulfilled O(1) claims.
The normative native data shape is retained; native Error boundaries remain gated.

Evidence: target/production-error-workspace.log,
target/conformance/error-integration.json,
target/conformance/error-all-modes.json,
target/production-error-service.log, target/production-error-lsp.log,
target/production-error-vscode.log, target/production-error-mirror-first.log,
target/production-error-mirror-newest.log,
target/production-error-test-runner.log, target/production-error-examples.log,
target/production-error-error-pages.log and target/production-error-core-checks.json.
The broader release, cost, generic display, callback/method, JSON, foreign/native
and async gates remain open. No milestone has been marked met.

## Syntax diagnostic coverage follow-up

The complete check-only corpus passes 229 cases, verifying 230 distinct codes
(`target/conformance/display-check-final.json`). The page runner passes 216
programs in 108 pages (`target/production-display-error-pages.log`). Strict
coverage exits 3: 116 codes lack cases and 113 lack pages. All 48 TypeScript-form
diagnostic codes have verified cases and pages. These results do not qualify
unfinished language features or replace native integration evidence.

Regex literals now produce CN1546 without unrelated unknown-member diagnostics.
Malformed local function/lambda diagnostics preserve independent body errors
while suppressing unsupported-implementation errors where syntax is invalid.
An `as` cast still reports CN2699 instead of CN4303 (`as-on-canoa-value`),
recorded in `target/diagnostic-ts-probes.json`.

## Current integration rerun

The full check-only corpus passes 229 cases and verifies 230 distinct codes.
There are 233 error pages; 216 runnable examples in 108 pages pass. All 48
TypeScript-form diagnostic codes have verified cases and pages. Regex and
malformed lambda diagnostics now have focused regressions.

The broad native run exposed helper application-shape panics in five existing
programs. Closed helper calls now retain valid optional/numeric promotions;
generic helpers handle optional argument promotion. The test-helper return
match is complete, and all 996 workspace tests pass. Full native validation is
being repeated; earlier passing checkpoints do not
establish current readiness. The strict three-fixture native matrix, stdio LSP,
real VS Code host, both TypeScript mirrors and 192 service JavaScript runs pass.

A 31-layer generic stress input exposed slow native Swift shorthand array type
resolution. Explicit nested Array types fix the issue; the full Swift debug
program now passes exact output and copy/evaluation assertions. Final strict
profiles and permanent corpus inclusion are being checked.
Reproduction: `target/display-scaling-probe`; logs:
`target/display-scaling-native.log`, `target/display-scaling-swift-typecheck.log`.

## Requested weekly pause (2026-12-17)

Work is paused at the user's request after closing the helper-promotion and
Swift nested-array corrections. No release readiness or milestone completion is
claimed. The full 152-program/all-mode native rerun, twelve-example rerun and
four-target test-runner rerun were interrupted before terminal results. Their
partial logs must not be counted as passes. Do not restart a job without first
checking for a live handle/process.

Completed local evidence before this pause: 996 workspace tests passed with
22 ignored; the updated Swift emitter's 39 tests and the explicit native
31-array signature regression passed. Minimum Rust 1.98 workspace checking,
pure-core Wasm build, strict workspace Clippy and formatting passed. The scoped
Display pause gate was also interrupted before a terminal native result; its
two diagnostic cases passed, but the native gate remains unverified.
Semantic stdio LSP, the actual VS Code host, TS6/TS7 declaration mirrors,
192 service JavaScript runs and 216 diagnostic-page programs passed before the
last lower/Swift corrections. These are scoped results, not full production
qualification. Zed's real host startup passed; its completion popup has no
native UI automation proof.

Resume by reading this audit and tasks.json, checking clean main and rerunning
unfinished broad validation against the committed compiler. Rebuild and rerun
TEST4 after other native jobs stop. The next language slice identified is
Result.ok()/err(), then callback-dependent map/mapErr and generic Error
conversion. Standard library, async/native interop, the complete prescribed
corpus, 116 missing diagnostic cases/113 pages, release platforms and editor
acceptance still prevent production completion. No push or publication requested.

Saved locally on main in separate compiler/tests, editor/package/tools and
documentation commits. No work is scheduled to continue during the pause.
