# M1-05 specification conflict audit

Result: **PASS for the audit; unresolved choices and implementation gaps remain.**
Base and observed compiler revision: `36f1d84e716228451a93a1a2066d0a34f2122074`.
This report changes no language rule, diagnostic table, dependency permission or
milestone gate. Task IDs below assign follow-up work; they grant no exemption.

[The authority order](../../../spec/README.md#3-the-rule-of-authority) puts
decisions first, foundation chapters second and other chapters third. An
implementation comment saying “spec gap” establishes neither a ruling nor
permission to change a contract. Recommendations below remain proposals unless
the adopted-decision table explicitly says otherwise.

## Reproduce the observations

From the repository root, with the project Rust toolchain on PATH:

```sh
cargo build -p canoa_cli
python3 -B tests/diagnostics/conflicts/reproduce.py
```

The collector creates temporary projects and writes separate command stdout,
stderr and exits under `target/diagnostic-conflicts/`, with the checked-out SHA,
binary hash, elapsed times, source inputs and parsed messages in observed.json.
It never blesses diagnostics, modifies a source project or sets a gate green.
Its zero exit means the collection and helper commands completed, not that the
programs or a milestone passed. Inspect each recorded exit independently.
[baseline.json](baseline.json) is a compact snapshot of the observations below;
fresh output is required when resolving a row. The summary helper builds only
against this checkout's three local crates, offline, in a separate target folder.

## C1 — CN2209: the diagnostic is detectable before its useful fix

These two files have equal step-1 summaries, proven by [summary.rs](summary.rs):

```canoa
export const value = 40 + 2
```

```canoa
export const value = "a" + "b"
```

Each check exits 1 with CN2209. The first safe edit inserts `: int`; the second
inserts `: string`. Both explicitly typed corrections check with exit 0.

**Authority and conflict.** [TYP8](../../../spec/decisions/TYP-types.md#typ8--inference)
requires syntax-only summaries, unchanged by body edits. TOOL2 gives resolve
summaries and gives checking bodies. The foundation
[types chapter §12.6](../../../spec/language/types-and-checking.md#126-top-level-const-and-let)
requires a fix writing the inferred type, while its diagnostic table and the
[code table](../../../spec/language/diagnostics.md) assign export-needs-type to
step 2. Equal resolve inputs cannot select these different inferred edits.
The missing annotation itself is known from syntax; its inferred edit is not.

**Impact and alternatives.** Moving body typing into resolve breaks the higher
authority and body-edit invalidation. A step-2 error with a later attached fix
needs an explicit ownership/merge contract. Moving this diagnostic to step 3
keeps one error with the useful fix and matches current behavior in
[check.rs](../../../crates/canoa_check/src/check.rs).

**Recommendation and owner.** Prefer the step-3 assignment. The specification
owner must reconcile both chapter tables; M1-04 owns the diagnostic regression
and M4-04 its editor presentation. Until adopted, the useful current fix remains
an explicit stage deviation. This audit does not move the code or its table row.

## C2 — CN2699 is an implementation transition, not a specified code

```canoa
export fn count(xs: int[]): int { return 1 }
```

The check exits 1 with CN2699 on `int[]`. Arrays are valid language syntax but
their implementation belongs to M2-08. The declaration test in
[build.rs](../../../crates/canoa_check/src/build.rs) covers more parsed forms
that use this fallback. [diag.rs](../../../crates/canoa_check/src/diag.rs)
defines CN2699 separately from CODES; the normative diagnostic table has no row
for it. It is not one of the 346 required codes and cannot cover any of them.

**Authority and alternatives.** ROAD deliberately stages features; TOOL5 and
diagnostics §6 require codes and their documented meaning to come from the
table. Implementing every feature before M1 defeats ROAD. Reusing a real code
for “unsupported yet” would misreport the mistake. Formally specifying a
temporary diagnostic, or explicitly limiting early compiler distribution, needs
an owner decision; neither has been adopted here.

**Recommendation and owner.** Keep the transition visible, with no coverage
credit or release-completeness claim. The specification owner decides its
temporary status; each feature task removes its own reachable uses (arrays:
M2-08, records: M2-06, test blocks: M3-04). M6-06 must verify no valid 0.1 form
still relies on it. Existing CN2699 behavior is an observation, not a new rule.

## C3 — Source length is absent from the validator's input contract

The foundation [IR chapter §4.2](../../../spec/toolchain/ir.md#42-the-file)
declares SourceInfo with only `file` and `line_starts`. Its
[V13 rule](../../../spec/toolchain/ir.md#13-the-validator) requires every span
to lie inside the source file. Texts `"a"` and `"abcdef"` both have line starts
`[0]`; span `0..6` is valid only in the latter. No function of that record alone
can distinguish them. [SourceInfo](../../../crates/canoa_ir/src/nodes.rs) matches
the chapter, and [check_origin](../../../crates/canoa_ir/src/validate.rs) checks
ordering but not the upper bound. The present limitation also affects earlier
lines: the validator currently receives no source record at that helper.

**Recommendation and owner.** Preserve V13. Propose an explicit byte length in
source metadata, carried by the pure lowering input and validator. Passing
source text is an alternative with a larger contract; filesystem lookup would
violate TOOL2/TOOL3. The specification owner must approve the record change;
the IR maintainer owns the implementation after approval and M3-06 verifies
a regression corrupting an otherwise valid origin to `0..6` for the one-byte source. No validator waiver is adopted.

## C4 — Cross-module path data exceeds the listed shared records

The foundation [architecture §8](../../../spec/toolchain/architecture.md#8-step-2-the-signatures)
lists Signatures without a FileId-to-module/source map. Step 5 receives
Signatures; the IR chapter requires imported item heads and source paths, and
TOOL2 forbids looking at files or calling another file's check from a pass.
Two programs importing `./helper.cn` and `./helper.canoa` can resolve the same
declaration name but require different generated source paths. The current
[Signatures::modules](../../../crates/canoa_check/src/resolve.rs) supplies that
map, and [lowering](../../../crates/canoa_lower/src/lower.rs) reads it when making
an imported item. This is a contract extension already in the implementation.

**Recommendation and owner.** Document the explicit immutable path map and its
cache key rather than add hidden lookup or host I/O. Retaining enough original
import information in a declared input is an alternative. The specification
owner reconciles the foundation records; M4-01 owns package/path invalidation
and M2-06 the cross-module feature regression. Existing extension fixtures
`tests/conformance/run/syntax/{canoa-extension,both-extensions}` guard both source
extensions; they do not prove all future dependency-package invalidation.

## C5 — Ecosystem source defaults are prescribed; discovery is incomplete

[PRJ1](../../../spec/decisions/PRJ-projects.md#prj1--the-project-file-canoajson)
says omitted src depends on PRJ2's ecosystem table: src for Cargo/Node,
Sources/Target/canoa for SwiftPM and src/main/canoa for Gradle. The current
[project reader](../../../crates/canoa_project/src/project.rs) always uses src.
For a Swift package with sources only at Sources/App/canoa and an omitted src,
it selects the wrong folder. Explicit `"src":"Sources/App/canoa"` avoids that
gap; it does not implement the default.

**Recommendation and owner.** Implement the prescribed ecosystem defaults in
M4-01, coordinated with M4-03. Host discovery must supply immutable inputs to
the pure project model. The existing init path already writes explicit src.
The specification owner still needs to settle ambiguous/no-host or mixed-host
selection when the prescribed table alone cannot choose a row; reuse the
existing init precedence (CD-cli-23) is a proposal, not an implicit ruling for
every client. Keep SwiftPM/Gradle omitted-src regressions separate from init.

## C6 — Project diagnostics before compiler stages are already specified

STATUS previously listed Snapshot.project_diagnostics as a specification
conflict. [TOOL2](../../../spec/decisions/TOOL-toolchain.md#tool2--pipeline-seven-steps)
explicitly describes errors from the project model before the seven steps;
TOOL7 also includes those errors in tier 1. These higher-authority rules already
explain the additional query. **Closed as a stale conflict classification.**
M4-01 still owns completeness of project diagnostics, and M4-04 must preserve
their tier; no new exception or normative edit is needed.

## C7 — Emit timing currently measures a larger request

The collector's tiny Rust build exits 0 and reports project, read, snapshot,
emit rust and write. It has no separate check/facts/lower measurements.
[CLI §3.7, CD-cli-7](../../../spec/toolchain/cli-and-projects.md#37-the-json-form)
defines lower as step 5 and emit target as steps 6 and 7. The current
[CLI build loop](../../../crates/canoa_cli/src/main.rs) times Snapshot::build
as emit rust, so the number can include earlier demanded work.

**Recommendation and owner.** Have the CLI/project maintainers instrument the named phases at their real
boundaries, with M3-06 verifying the result and clocks kept in the host layer
per TOOL3. A new contract
for request-level timings is an alternative requiring an explicit chapter
change. Do not compare the current number with a printer-only budget. The
emission itself is not disproved by the measurement-label gap.

## C8 — Host lifecycle dependencies need policy reconciliation

[TOOL4](../../../spec/decisions/TOOL-toolchain.md#tool4--dependencies-of-the-compiler)
lists allowed dependencies and also says a crate is added when a measured need
or feature asks for it. The host currently uses ctrlc 3.5.4 and chrono 0.4.46,
which its [manifest](../../../crates/canoa_host/Cargo.toml) and crates/README.md
list but TOOL4's inventory does not. The feature needs are graceful Ctrl-C
and local timestamps for watch. Neither inventory drift nor the open-ended
sentence should silently be treated as approval of an expanded allowed set.

**Recommendation and owner.** The specification owner should reconcile the
allowed list with the narrowly scoped lifecycle need, or select a permitted
replacement. Removing the dependencies without replacement loses specified
watch behavior. M4-01 owns the implementation follow-up and
`ci/test_watch.py` its signal/timestamp regression. The core remains free of
these host dependencies. This report approves neither addition nor removal.

## C9 — Native spelling exceptions need a target chapter review

STATUS also records TypeScript boolean widening/equality and numeric boolean
ordering, Swift subnormal bit patterns, and Swift constant-bool text. These
preserve specified scalar behavior but are not all spelled out in the target
tables. For example, `false < true` prints numeric operands in TypeScript;
`5e-324` uses `Double(bitPattern: 0x1)` on Swift to avoid a native underflow
diagnostic. [The Swift printer](../../../crates/canoa_emit_swift/src/text.rs)
records that limitation for Swift 6.4.2. The TypeScript printer's
`bool_ordering_prints_without_native_boolean_operators` regression and the
four-target `syntax/bool-order`, `numbers/forms`, `numbers/float-text-1000` and
`text/print-bools` cases are current implementation evidence, not new rulings.

**Recommendation and owner.** Preserve the higher-authority NUM/STR semantics
and warning-free TEST3 requirement. M3-06's emitter review should reconcile
each spelling with the precise native table, retaining behavior fixtures and
negative-zero/subnormal cases; M3-02 owns the wider text implementation.
Choosing a different spelling with identical specified behavior is an
alternative to amending a table. No semantic exception or unmeasured native
compiler claim is adopted by this audit.

## C10 — Canonical starters and all-code coverage exceed M1's feature set

**Starter.** On both extensions, the collector runs init successfully and
checks its untouched Node starter. Each check exits 1 with four CN2699 errors
(public, test, array type, null coalescing) and one CN2212 main-form error.
The generated files are retained in baseline.json. PRJ3's canonical starter
and ROAD's M1 feature set therefore cannot both describe a working untouched
M1 starter. The earlier Node scalar preview is explicit, not canonical success.
M1-02 owns the immediate compatibility work; M4-03 must build the original
canonical starter. Alternatives are an explicitly approved temporary starter
or bringing its prerequisites forward. The specification owner decides any
temporary contract; this audit grants no waiver or template change.

**Coverage.** Testing §3.4 fixed test 8 requires every noninternal code and
testing §15 includes it in M1. ROAD, a higher authority, schedules many covered
features in M2–M5. The strict baseline is 86/346 verified and exit 3, with 260
missing cases and pages. ROAD staging does not itself exempt codes from the
stated M1 gate. [The inventory](../README.md) gives each code a feature owner.
Recommend preserving the strict report while the specification owner decides
whether to stage this gate obligation. Full implementation before sign-off is
the alternative. M6-06 owns final reconciliation. No fake CN2699 coverage,
budget change or met.txt entry is allowed by this report.

## C11 — Imported aliases lose their binding in native output

The M2-06 review reproduced this scalar failure on unchanged main
`4b1a3d0e70a2cf66d56790f6ade8c4b03f576b83`, after building its CLI:

```canoa
// value.cn
export fn make(): int { return 1 }

// main.cn
import { make as remote } from "./value"
export fn main() { const make = 7; print(make); print(remote()) }
```

With a Node target, `canoa build --target ts --out-dir baseline` exits 0.
The generated file imports `make` and emits `make()` inside `main`, where the
local `make` is an integer. A Node 26.14.0 entry that imports and calls `cn_main`
therefore prints `7` and traps with `foreign exception` (exit 70), instead of
printing `7` and `1`. No record feature is involved.

This is an implementation defect against the import-binding rule in
[types §3.5](../../../spec/language/types-and-checking.md#35-imports-and-re-exports), not an
unresolved language choice. M4-02's native-name implementation owns preserving
local import bindings, including multiple aliases and lexical shadowing;
M4-01 owns package/watch invalidation coverage. Retain both a scalar fixture
and an aliased record fixture when resolving it. The M2-06 non-conflicting
record-alias case proves type and field identity only; it does not establish
general alias-shadowing correctness or waive this requirement.

## Adopted decisions, implementation and regression

| Explicit decision | Implemented by | Evidence / regression |
| --- | --- | --- |
| L5 uses 20 distinct current conformance programs, not 20 legacy ports | M1-06, PR #15 | tests/gates/l5.txt; recorder checks selection, 20 distinct source hashes, each target and trap coverage |
| macOS host changes from macos-15 to xcode-27 with Swift 6.4.2/SDK and budgets retained | M1-06, PR #15 | CD-testing-47 and index updated; failed old-host artifact retained; final Linux/macOS/Windows and core-Wasm jobs passed |

Both decisions were explicitly supplied by the owner during M1-06. The
[M1-06 evidence procedure](../../README.md#m1-06-ci-evidence) links the host
probe. The integrated source is the base revision of this audit. No C1–C5 or
C7–C10 recommendation has been adopted in this change.

## Verification and remaining handoff

- The summary probe exits 0 and prints equal summaries; both CN2209 inferred
  fixes differ and both corrected inputs check with exit 0.
- The array probe exits 1 with CN2699; both untouched generated starter
  extensions exit 1 with the independently recorded diagnostics above.
- The timing build exits 0; its phase names confirm the recorded labeling gap.
- A fresh 87-case check run passed; the strict coverage checker exited 3 with
  86/346 verified, matching baseline.json. No coverage exemption was added.
- The source-length and path-map findings cite the foundation records and the
  implemented helpers directly. The source-default and dependency rows cite
  decisions before implementation comments.
- C6 is closed by an existing higher-authority rule. The two adopted choices
  route to M1-06 and named regressions; all other proposals stay explicitly open.
- Historical handoff/*.json paths previously named in STATUS are absent from
  the tracked checkout. They are not evidence for closing any row here. Current
  checked-in inventory/baseline files and linked CI artifacts replace reliance
  on those unavailable reports.

No generated Canoa program was newly executed for this documentation audit. Existing
four-target evidence comes from M1-06 at the same base revision. This report
requires follow-up owners to run fresh feature/host regressions before closure.
