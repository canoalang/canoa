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

**Closed (2026-12-23).** The compiler reports CN2699 for no form, and the code is no longer in `diag.rs`.
[STATUS.md](../../../STATUS.md), "Known limits", lists the forms that 0.1 refuses, with their codes and decisions.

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

## C12 — An alias of module state has no Rust form across a call

[Program 8 of values-and-ownership §12.8](../../../spec/language/values-and-ownership.md)
marks `const head = queue[0]` an alias, because `note` writes only `log`
(stability rule 5 of §9.7), and counts five copies. `queue` is a top-level
`let`, so on Rust it is a `RefCell` ([rust §5.7](../../../spec/targets/rust.md)).
[rust §7.5](../../../spec/targets/rust.md) prints a view of a cell as
`c.borrow()` only when no call follows the borrow in its statement, "so no
borrow is held across a call"; its rule 2 sends every other view to a copy.
`head` lives across `note(...)`, and the `Store(Alias)` row of
[rust §9](../../../spec/targets/rust.md) prints `&x`, which a `RefCell` element cannot give without a
`Ref` that stays alive until the end of its block. A later `grow()` in the same
block then panics "already borrowed".

```canoa
let queue: Job[] = []
let log: string[] = []
fn note(text: string) { log.push(text) }
export fn main() {
  queue.push({ id: 1, retries: 0 })
  const head = queue[0]          // §12.8: alias; rust §7.5: no borrow across `note`
  note(`head ${head.id}`)
  print(`${head.id} ${log.length}`)
  queue.push({ id: 2, retries: 0 })
}
```

Current behavior: the pass aliases no place whose root is shared, so `head` is
a copy with the reason `cannot-move` on four targets and
`run/ownership/08-self-change/copies.txt` lists six copies, not five.
Alternatives: (a) a Rust form that ends the `Ref` after the last use of the
view (an inner block or `drop`), specified in rust §7.5 and §9; (b) a
Rust-only copy, which makes the copy list depend on the target; (c) a §12.8
table that keeps the copy. Recommendation: (a), because the other three targets
already print the alias for free. Owner: the language lead (values-and-ownership
§12.8 and rust §7.5); implementation follows in M2-16 with the lab case as its
regression.

**Decision (2026-12-21).** The owner adopted (a). Rule 6 of rust.md 7.5 (CD-rust-25) holds the borrow of a `const`
alias of a part of a top-level `let` in a guard `cn_g<n>` and drops it after the statement of the alias's block
that holds its last use; values-and-ownership 9.8 (CD-ownership-42) makes the range of such an alias run to the
end of that statement, so a write of the binding there makes it a copy on every target. `const head = queue[0]`
of program 8 is an alias: `run/ownership/08-self-change` has the five copies of 12.8. Tests:
`crates/canoa_project/tests/state_alias.rs` and `run/ownership/state-alias` (an alias across a call then a push,
a chain of aliases, a last use in an `if` with a write after it, a loop, a `match` arm that writes); without the
range check the Rust program traps "already borrowed". Ten other `copies.txt` lose a copy or change its reason;
every run passes on four targets in five modes.

## C13 — A generic declaration with an unused type parameter has no Rust form

[types-and-checking §10.1](../../../spec/language/types-and-checking.md) puts
no rule on a type parameter that no field and no payload names.
[rust §5.1 and §5.2](../../../spec/targets/rust.md) print a generic record or
enum with the same parameters, and rustc 1.100.1 rejects such a type:

```text
struct Tag<T> { name: String }   // error[E0392]: type parameter `T` is never used
enum Id<T> { Some(i64), None }   // error[E0392]: type parameter `T` is never used
```

Swift 6.4.2 compiles `struct Tag<T> { let name: String }`; Kotlin and
TypeScript erase the parameter. No chapter gives the Rust form.

Current behavior: the checker refuses the declaration with CN2699 ("A generic
record with an unused type parameter is not supported yet") on all four
targets, so no target prints code that does not compile. Alternatives: (a) a
hidden field `cn_marker: ::std::marker::PhantomData<fn() -> T>` in rust §5,
which holds no data; (b) a language rule in §10.1 that makes an unused type
parameter an error with a fix that removes it. Recommendation: (a), because the
other three targets already accept the declaration. Owner: the language lead
(rust §5.1 and §5.2); implementation follows in M2-10.

**Decision (2026-12-21).** The owner adopted (a). The checker no longer refuses the declaration. A type
parameter is phantom when no field or payload names it outside a function type (`FileIr::phantom_parameters`).
On Rust the type gets `cn_marker: ::std::marker::PhantomData<fn() -> T>` (the first variant of an enum holds it),
derives nothing, and gets `Clone`, `PartialEq`, `Eq`, `Hash`, `PartialOrd`, `Ord` and `Debug` impls whose bounds
name only the parameters it holds (rust.md 5.1 points 5 and 6, 5.2, CD-rust-27). Swift states the conformances
of a unit enum in its head (swift.md 5.3 point 2), TypeScript prefixes an unused parameter with `_`
(typescript.md 5.3), and Kotlin makes a generic enum a sealed interface also without payloads, with `equals` and
`hashCode` on its unit-variant classes (kotlin.md 5.2). Tests: `unused_parameters_have_a_marker_and_impls_without_their_bound`
(Rust), the checker, lowering and TypeScript tests, and `run/types/unused-type-param` on four targets in five
modes; the full run area passes (1,289 cases), with 678 check cases and diagnostic coverage 349 of 349.

## C14 — The derived-list workload cannot fuse under the chain rule

[benchmarks/derived-list](../../../benchmarks/derived-list/main.cn) runs
`items.filter((it) => (it.qty + round) % 3 == 0).reduce((sum, it) => sum + it.id, 0)`
with the time budget 1.5. Both lambdas add `int` values.
[ir §10.2.10](../../../spec/toolchain/ir.md) makes a chain node with the end
`reduce` only when at most one lambda is not quiet, and judges this "before
the interval analysis, so every operation on `int` counts as one that may
trap" (CD-ir-25). So the chain takes the plain form on every target: the
filter builds a list (on TypeScript, Swift and Kotlin with a copy of each kept
record), then the reduce walks it. The hand-written references run one fused
loop.

Local measurement (one run on a 20-core `powersave` machine, not gate
evidence), time ratio to the reference: Node 1.72, Bun 2.09, Rust 2.57,
Swift 1.91, Kotlin 2.82.

The trap line holds only the kind ([execution §1](../../../spec/language/execution.md)),
so when the only operations of the lambdas that may trap are `+`, `-` and `*` on
`int` outside index position ([numbers-and-text §3](../../../spec/language/numbers-and-text.md))
and no lambda assigns a capture or has another effect, both orders of the
printers give the same output and the same trap line
`canoa: trap: integer overflow`.

Alternatives: (a) count such lambdas as one lambda that is not quiet for
rule 1 of ir §10.2.10; (b) judge quietness after the interval
analysis; (c) keep the rule and record derived-list as a known miss of the
budget. Recommendation: (a), because it keeps G1 and needs no new analysis.
Owner: the language lead (ir §10.2.10, CD-ir-25); the M2 benchmark gate waits
for the answer and for the fixed bench host.

**Decision (2026-12-21).** The owner adopted (a). Rule 1 of ir 10.2.10 now counts the lambdas of a chain that
only overflow (their only parts that are not quiet are `+`, `-` and `*` on `int` outside index position, and they
assign no capture) as one lambda that is not quiet; rule 2 (ends that stop) is unchanged. The text above takes
`% 3` as one that cannot trap, so the same paragraph and CD-ir-25 also say that a `%` by an `int` literal other
than 0 is quiet (numbers-and-text 3.4 gives it `NoCheck` and no zero test). `crates/canoa_lower/src/lower/chain.rs`
implements it; its test `chain_node` fuses the derived-list chain and keeps the plain form for an end that stops,
a `%` by a variable, an index, a call and an assigned capture. `run/std/chain-nodes` gains two such chains, and
the new `run/traps/chain-overflow` traps in the fused loop with the same line on four targets. derived-list here:
Node 1.09, Bun 1.08, Rust 1.13, Swift 0.75, Kotlin 1.09 (budget 1.5; not gate evidence).

## C15 — A nested list from generic code has no Kotlin speed form

The Kotlin speed form ([kotlin §15.4](../../../spec/targets/kotlin.md), TGT5)
gives a place of the type `int[]` the class `CnLongList`, also inside another
type: `int[][]` is `MutableList<CnLongList>`, `Box<int[]>` is
`Box<CnLongList>`. TGT5 converts a list that comes from generic code with
`CnLongList.of` "where it is stored into such a place", and
[ir §4.8, rule 5](../../../spec/toolchain/ir.md) gives `ListOf` one operand: the
top-level list. Nothing converts a list one level down. So

```
fn chunks<T>(xs: T[], n: int): T[][]   // the parts are `xs.slice(..)`
const parts: int[][] = chunks(xs, 2)
```

has no Kotlin form. Its generic body returns `MutableList<MutableList<Long>>`.
A hand-written copy of that form (a `CnLongList` with the members of
kotlin §12.5, `chunks` building each part with `ArrayList`, as the runtime
functions of rule 8 of kotlin §13 do) fails with kotlinc 2.4.10:
"initializer type mismatch: expected 'MutableList<CnLongList>', actual
'MutableList<MutableList<Long>>'". With an unchecked cast it compiles, and the JVM
(JDK 25) stops at the first read with `ClassCastException: class
java.util.ArrayList cannot be cast to class CnLongList`. A function value meets
the same gap where `T[]` stands in its parameters: `each<T>(xs: T[], f: (xs: T[]) => void)`
called with `int[]` and a function of `(xs: int[]) => void` passes `(CnLongList) -> Unit`
where `(MutableList<Long>) -> Unit` is wanted, and kotlinc reports "inapplicable
candidate(s): fun show(xs: CnLongList): Unit".

Alternatives: (a) `ListOf` converts at every depth where a list class stands
inside a list, a map, an optional or a generic type, which copies each outer
level at the boundary; (b) every runtime function that builds a `T[]` in
generic code also takes the list factory, so each list made under a type
parameter already is the class, and a nested boundary is an unchecked cast;
native values still take (a) at the entry (FFI9, rule 3); (c) the list class
stands only at the top of a place, and a list inside another type stays
`MutableList<T'>`. Under each alternative a function value whose parameter has a list
class needs a lambda that converts its argument with `of`. Recommendation: (c),
because `matmul` uses flat `float[]` lists (the numeric loops and the map
cache, which testing §3.2 names for this form, hold no list), and it needs no
conversion deeper than today's `ListOf`. Owner: the language lead (TGT5,
kotlin §15.4, ir §4.8); the Kotlin speed form, and with it the `matmul`
budget on Kotlin, waits for the answer.

**Decision (2026-12-21).** The owner adopted (c). kotlin.md 15.4, TGT5 and ir 4.8 rule 5 put a list class only
at the top of a place: a list inside another type (`int[][]`, `Box<int[]>`, `int[]?`) stays `MutableList<T'>`,
and `ListOf` converts only at the top (`L.of(x)`); a function value with a list parameter is a lambda that
converts with `of`, and an `&` argument from inside another type is stored back. The build turns
`primitive_lists` on, and the Kotlin printer writes `CnLongList` and `CnDoubleList` (part `list`) for locals and
parameters of `int[]`, `i64[]` and `float[]`. Tests: `crates/canoa_project/tests/primitive_lists.rs`, the
runtime group `lists` and `run/types/arrays-primitive-lists` (the chunks example); every Kotlin case passes in
five modes. matmul on Kotlin went from 16.46 to 4.52 here (budget 4.0; the rest is checked `int` arithmetic).
Built since (2026-12-23): the eleven list classes, the factory of generic code, and the classes for fields, top-level
names and results (`run/types/arrays-primitive-types`). `ListOf` is not an IR node: the printer writes the same text.

## C16 — An `&` parameter of function type has no native form

`fn retry(&next: () => int)` is legal Canoa (VAL6 lets a function change any
`&` value). At the native boundary, the table of
[interop §9.2](../../../spec/language/interop.md) gives an `&` row for a
number, `bool`, `char`, `string`, an enum, an optional, a tuple and a value of a
type parameter (the VAL6 form, `&mut T'`, `inout T'`), and other rows for an
array, a map, a set and a record changed in place. No row names a function
value. FFI9 rule 4 adds that "a parameter of function type is kept", so a
changed one would also have to keep its wrapper of interop 9.4 in both
directions. The checker therefore reports CN2699 for an `&` function value in a
`public` function and in an `extern fn`.

Alternatives: (a) put the function type into the VAL6 row: TypeScript and
Kotlin return the new function value (or the holder), Rust takes
`&mut Rc<dyn Fn(A') -> R'>`, Swift `inout @escaping @MainActor (A') -> R'`,
and the new value gets the wrapper of a result; (b) make it an error rule of
interop §10.1, with its own code, since no program of 0.1 needs it.
Recommendation: (b), because (a) adds a wrapper that composes with VAL6 on four
targets for a form that no case uses. Owner: the language lead (FFI9,
interop §9.2); until then the refusal stays.

**Decision (2026-12-21).** The owner adopted (b): rule 12 of interop 10.1 (CD-interop-48) makes an `&` parameter
of function type in a `public` function, an `impl` of a `public` type or an `extern fn` the error CN4014
`boundary-amp-function`, with its page and `tests/check/boundary-amp-function.cn`.

## C17 — A native caller cannot reach the codec of a Canoa type

A `public fn save<T extends Json>(value: T)` takes, on TypeScript and Kotlin,
the hidden parameters `cn_p0_jsonw` and `cn_p0_jsonr` (FFI9;
[interop §9.2, note 4](../../../spec/language/interop.md);
typescript.md 5.5, kotlin.md 5.6). Note 4 says that a native caller passes "the
generated derived functions of the type for the constraints", so for a
`public type Todo` it passes `cn_jsonw_Todo` and `cn_jsonr_Todo`. But
[ir §8.1, rule 7](../../../spec/toolchain/ir.md) and CD-ir-39 make every JSON
item `Private`, and rule 3 there emits it only in the modules that encode or
decode the type, on these two targets. So native code has no codec of a Canoa
type to pass, and only the runtime codecs of the prelude types (`cn_jsonw_int`
and the like, typescript.md 5.5, rule 4) can reach such a function. On Rust and
Swift the trait and the protocol reach the codec, but the build does not emit
them yet (M5-08 records it). The checker keeps CN2699 for a `Json` constraint
of a `public` function or an `extern fn`.

Alternatives: (a) on TypeScript and Kotlin the JSON items of a `public` named
type are `Export` in its declaring module, like its other derived items, so a
native caller can pass them; (b) a native caller of such a function may only
use prelude types on TypeScript and Kotlin, which leaves the four targets
unequal (G1); (c) a `Json` constraint stays out of `public` signatures and
`extern fn` signatures in 0.1, as an error rule of interop §10.1, and (a) is
[next]. Recommendation: (c), because (a) also needs the writer and reader of
prelude §17.8 in the four runtimes, with the trait and the protocol on Rust and
Swift, before any native caller can use it. Owner: the language lead (FFI9,
CD-ir-39, interop §9.2); M4-02 waits for the answer.

**Decision (2026-12-21).** The owner adopted (c): rule 13 of interop 10.1 (CD-interop-49) makes a `Json`
constraint of a `public` function or an `extern fn` the error CN4015 `boundary-json-constraint` in 0.1, and section
14 marks (a) [next]. Page and `tests/check/boundary-json-constraint.cn`. Still accepted, as before: a function
with `<T extends Json>` in the `impl` of a `public` type; rule 13 names only functions and `extern fn`, and closing
it needs a rule for the `Json` parameters that such a function inherits from its type.

## C18 — `try` cannot name an error whose type is a type parameter

```canoa
fn lift<E extends Display>(r: Result<int, E>): Result<int, Error> {
  const v = try r // CN2699 today
  return .Ok(v + 1)
}
```

[ERR1](../../../spec/decisions/ERR-errors.md) lets `try` convert any `Display`
error to the prelude `Error`, and the `Error` that it makes has "the Canoa type
name of the error value" as its `name`. In a generic function that name belongs
to the type argument of the caller, so it is known only at run time. The hidden
parameters that carry what a type argument needs (TYP13;
[interop §9.2, note 4](../../../spec/language/interop.md); ir §12.5) have the
kinds `copy`, `eq`, `cmp`, `show`, `inner`, `jsonw`, `jsonr` and `list`, and
none of them gives a type name. The checker therefore reports CN2699 for such a
`try`, and for an error type that is a structural type holding a type
parameter.

Alternatives: (a) a new hidden kind `name`, passed for a type parameter whose
values reach a converting `try`; it changes the native signature of `public`
generic functions (FFI9), so it also needs a row there; (b) the `name` of such
an `Error` is fixed text, such as the name of the bound, which makes the same
value give different names in generic and plain code; (c) an error rule of
ERR1 with its own code: a converting `try` needs a known error type, and the
fix inserts ``.mapErr((e) => Error(`${e}`))``. Recommendation: (c), because
(a) widens every generic native signature for a rare form and (b) breaks the
rule that a value has one name. Owner: the language lead (ERR1, TYP13).

**Decision (2026-12-21).** The owner adopted (c): ERR1 and execution 6.1, check 6 make a converting `try` whose
error type is a type parameter, or a type without a declared name that holds one (`E[]`, `[E, string]?`), the
error CN2625 `try-generic-error`; its fix (not safe) inserts ``.mapErr((e) => Error(`${e}`))``. A named type such
as `Box<E>` still converts, because the name of ERR1 drops type arguments. Page and `tests/check/try-generic-error.cn`.

## C19 — The specified `split` misses the text-scan budget on Rust and Swift

`benchmarks/text-scan` cuts 50 kB into lines and fields 2,000 times. Its budget
is 1.5 on every target (`benchmarks/budgets.toml`). The Rust reference is
idiomatic: `text.split('\n')` and `line.split(',')` iterate over `&str`
views and allocate nothing. The Canoa program must use the forms of the target
chapters: [rust.md](../../../spec/targets/rust.md) row 131 prints
`s.split(t).map(String::from).collect::<Vec<String>>()`, and swift.md row 128
prints `cnStrSplit(s', t')`, a `[String]`. Each line and each field is then a
new string, and each line a new array.

Measured on 2026-12-21 on the shared powersave desktop (not gate evidence; the
harness marks fixed-host qualification unverified): Node 1.14, Bun 1.46,
Kotlin 1.07, Rust 3.42 and Swift 17.81 times the reference. Scanning bytes in
`cnStrSplit` and `cnParseInt` brought Swift to 10.83 with the same forms; the
rest is the allocation of the parts. No form that the chapters allow comes
near 1.5 on Rust or Swift.

Alternatives: (a) a view form for `split` whose parts do not escape (a `for`
over it, indexing, reads), as rust.md already gives for the `&str` results of
`trim`, `before` and `splitOnce`: Rust iterates or collects `&str`, Swift
uses `Substring`; (b) a budget for text-scan on Rust and Swift that the
materialized form can meet, with a ruling; (c) a reference that materializes
its fields as the Canoa program does, which TEST4 does not allow, because a
reference is idiomatic for its ecosystem. Recommendation: (a), specified in
rust.md row 131 and swift.md row 128 with the store rule of rust.md section
4.4 for a `&str` result. Owner: the language lead (TGT, TEST4); the M5 budget item for
text-scan stays open until then.

**Decision (2026-12-21).** The owner adopted (a). On Rust it holds: row 131 (CD-rust-26) gives a `split` whose list
is held by a local that is never assigned, and is only iterated, indexed and measured, `&str` parts (the iterator
`s.split(t)` for one consuming `for`, else `Vec<&str>`), converted to `String` where a part is stored, returned,
captured or passed owned (section 4.4). text-scan on Rust went from 3.46 to 1.39 here. On Swift the `Substring`
form of (a) was built and measured slower: 13.0 against 11.0 at n = 2,000 (1.05 s against 0.89 s at n = 1,000),
because a `Substring` part checks its scalar boundaries and holds a counted reference, while a part of up to 15
bytes is a small `String` with neither. So swift.md row 128 keeps `[String]`, now built by one byte scan
(`cnSplitParts`): 8.54 here. **Open for the owner:** the Swift form or budget of text-scan. Tests:
`split_parts_stay_views_until_they_escape` (Rust), `run/text/split-views`, `run/traps/text-split-view-empty` and
`run/traps/text-split-view-index`; every `text`, `std` and `traps` case passes on four targets in five modes.

## C20 — Two restarts of Vite do not keep or end the service as section 5.7 says

The code of `canoa/vite` in [npm-and-vite.md](../../../spec/toolchain/npm-and-vite.md) section 6.2 is
normative, and `npm/canoa/src/vite.ts` is that code line for line. Two cases of it break rule 4 of section
5.7 and CD-npm-44, as the tests of `npm/canoa/test/vite.test.ts` found on 2026-12-21:

1. With inline plugins (`createServer({ configFile: false, plugins: [canoa()] })`) Vite keeps the same plugin
   object across `server.restart()`. The `closeBundle` of the old server releases the service that the new
   server uses, so `shutdown` is sent and a second service starts. CD-npm-44 says that the restart reuses
   the service. With a config file, as section 6.1 writes it, the restart keeps it (the test uses this form).
2. A change of `canoa.json` that gives a CN5xxx error makes the new `config` acquire the service and throw;
   Vite logs that the restart failed, and a later `server.close()` sends no `shutdown`. The service then
   ends only when Node exits (standard input closes). Rule 4 says that a client sends `shutdown` when Vite
   closes the server.

No process is left after Node exits in either case (`npm/test_plugins.py` checks `/proc` after each run).
Alternatives: (a) `acquire` in `configResolved` and `release` in the `close` hook of the server, keyed by the
server, so a plugin object that Vite reuses holds one reference per server; (b) a `release` before the throw
of `config`; (c) state the inline form as unsupported for restarts. Recommendation: (a) with (b). Owner: the
tooling lead (TOOL10); the code of section 6.2 changes with it.

**Decision (2026-12-21).** The owner adopted (a) with (b). `configResolved` acquires the service for each dev
server and the Vite hook `closeServer` (Vite 8.3 and later, so the peer range of `canoa` is now `>=8.3.0`)
releases it; `closeBundle` still releases the reference of `use()`; `config` releases before it throws. Section 6.2
and `npm/canoa/src/vite.ts` stay line for line; sections 3.3, 5.7 (rule 4), 6.3, 11 and CD-npm-44 follow.
`npm/canoa/test/vite.test.ts` runs the restart for a config file and for inline plugins (no `shutdown` between the
two servers) and a restart that fails on a CN5xxx error, then `close` sends one `shutdown`; 4 of its tests failed
before the change, 12 of 12 pass, and `npm/test_plugins.py` finds no service left. Still open, older than this
change: with inline plugins a failed restart keeps the CN5xxx answer in `project`, so fixing `canoa.json` does not
restart the server again (a config file does).

## C21 — A `while` counter is a `Long` on Kotlin, which misses the numeric-loop-float budget

`benchmarks/numeric-loop-float/main.cn` counts with `let i = 0 ... while (i < n) { ...; i += 1 }`. Only a range
loop carries a counter mark ([numbers-and-text.md](../../../spec/language/numbers-and-text.md) section 3.4,
CD-numtext-14; [kotlin.md](../../../spec/targets/kotlin.md) section 7.4, CD-kotlin-27), so this counter is an
`int`, a `Long` on Kotlin (TGT5), while the reference counts with `repeat(n)` on an `Int`. On this host
(OpenJDK 25.0.5.1, 2026-12-21) `canoa_conformance --bench numeric-loop-float --target kotlin` gave 2.17 times
the reference against the budget 1.1 (net 0.190 s against 0.088 s at n = 100,000,000). A scratch program with
the four forms of the loop isolates the cause: the generated loop and a plain `while (i < n)` on a `Long` take
185 ms, the same loop on an `Int` and `repeat(n)` take 84 ms; the temporaries of the printed form cost nothing.
So the cost is the `Long` counter itself (how the JIT compiles it was not examined). numeric-loop-int keeps its
budget because its `%` per step hides the cost.

Alternatives: (a) give the counter mark to a `while` counter that the interval analysis bounds inside int32 and
that the loop changes only by steps of 1 (the loops that CD-numtext-23 already names); (b) write the workload
with `for (const i of 0..<n)`, which takes `Counter32` today, as its reference takes `repeat(n)`; (c) a Kotlin
budget above 1.1 for this workload. Recommendation: (b), because the workload measures the float additions,
not the counter. Owner: the testing lead (TEST4) for the workload, the language lead for (a).

**Decision (2026-12-21).** The owner adopted (b). A range loop alone kept the `Long` counter (2.20 times): `n` comes
from `int.parse` and an `assert` call refines nothing (numbers-and-text 3.3.5, rule 4). So the workload bounds `n`
with a branch that ends in `trap` and counts with `for (const _ of 0..<n)`, which takes `Counter32`. Here: Kotlin
0.99, Node 0.93, Bun 1.01, Rust 1.00, Swift 1.00 times the reference (not gate evidence); the digests of
`numeric_references_match_the_independent_exact_digest` pass on the five engines.

## C22 — The Swift template writer costs a large part of two budget misses

[ir.md](../../../spec/toolchain/ir.md) section 12 sets `template_value: false` for Swift, so every template in a
value place is a builder ([swift.md](../../../spec/targets/swift.md) section 7.6, IR row 18):
`var cn_w1 = CnWriter(capacity: c)`, its parts, then `finish()`. The references write string interpolation. Scratch
copies of the generated programs, changed by hand, measured on this host on 2026-12-21:

1. reducer-in-place (Swift 1.36 times the reference, budget 1.1): the one template of `action` as
   `"renamed \(i)"` brings the net time at size 3,000,000 from 0.049 s to 0.043 s (median of 15 runs; the
   reference takes 0.036 s). Printing the variant tests as a `switch` instead of `cnIs_V` and `cnGet_V_f`
   (CD-swift-8) saves only 0.001 s.
2. map-cache (Swift 1.99, budget 1.5, after the one-lookup update of TGT3): the two key templates as
   interpolation bring 0.79 s to 0.65 s at n = 3,000,000 before `cnSetWith`, and 0.62 s to 0.49 s with it; a
   `CnWriter` over a `ManagedBuffer` (one allocation) was slower than the current one.

3. The rest of the map-cache gap (same scratch copy, n = 10,000,000, medians of 3 or 4 runs, 2026-12-21; the
   generated program takes 2.37 s and the reference 1.15 to 1.21 s): the two templates as interpolation take
   1.68 s. Of the rest, the string equality of the map key costs about 0.4 s: `CnStr.==` as the native `==`
   (not exact, so only a bound) takes 1.96 s. The exact `cnStrEq` of
   [numbers-and-text.md](../../../spec/language/numbers-and-text.md), the paragraph **`cnStrEq`** after the
   table of section 8.5, spends it on `withUTF8` over two copies after a native `==` that is already `true`:
   `memcmp` alone, without the native `==`, takes 2.4 s; `utf8.withContiguousStorageIfAvailable` in place of
   the copies 2.25 s; a first test that the two `String` values have the same 16 bytes of representation
   (then they hold the same bytes, so the answer is `true`) 2.1 s. The hash of `CnStr` over the bytes costs
   nothing measurable (the native hash, which [swift.md](../../../spec/targets/swift.md) section 2, item 2
   forbids anyway, gives the same time), and the layout of TGT3 costs at most 0.1 s (`[String: Int]` in place
   of `CnMap` takes 1.75 s). With the templates as interpolation and the first test of representation, the
   program takes 1.45 s against 1.19 s for the reference (1.22 times, budget 1.5).
4. The rest of the reducer-in-place gap (n = 10,000,000, medians of 9 interleaved runs net of the run at size 0,
   2026-12-21): the generated program takes 167 ms and the reference 123 ms; the template as interpolation
   147 ms; with also the native `+` and `*` in place of `cnIntAdd` and `cnIntMul` in `action` and `apply` (they
   leave out the range test of `int`, which the reference does not make, so only a bound) 136 ms. One access
   `state.items[cnPlace: id].qty += amount` in place of the read and the write, a plain subscript for the
   rename, and a `switch` change nothing measurable. So the specified range tests cost about 14 ms, as on Node
   (M2-18), and leaving them out needs the interval proof of L8 (M2-03); about 12 ms stay unattributed.

Alternatives: (a) `template_value: true` on Swift
for a template whose holes all have the same text in Swift interpolation as in Canoa (`string`, `int`; not
`float`, whose `description` differs); (b) keep the builder and accept the budgets as measured on
`canoa-bench`; (c) a runtime writer with one allocation, which this host found slower; (d) in addition to (a),
let `cnStrEq` answer `true` first when the two values have the same representation, before the steps of the
paragraph **`cnStrEq`**: the result is the same, the paragraph lists no such step. Recommendation: (a) and (d),
measured on `canoa-bench` first. Owner: the Swift target lead, with the testing lead (TEST4) for the budgets
and the language lead for the paragraph **`cnStrEq`**.

**Decision (2026-12-21).** The owner adopted (a) and (d). On Swift, row 18 of ir 11.4 (CD-ir-47) keeps a
template value whose holes are all `string` and `int` (not a call with `Call::append` or of an `RtOp`, and with
no `Lambda`, which have no value form or may span lines); the printer writes it as a string literal with `\(e')`
for each hole (swift.md 7.7, CD-swift-42; `TemplateValue::StringAndIntHoles` in the caps). `cnStrEq` first
answers `true` when the two values have the same 16 bytes of representation (numbers-and-text, the paragraph
**`cnStrEq`**). Tests: `swift_template_values_keep_only_string_and_int_holes`,
`templates_with_string_and_int_holes_interpolate` and the runtime case "strings" with long strings; every Swift
run case passes; the swiftpm example is regenerated. Here, medians of three runs (not gate evidence): map-cache
1.98 to 1.22 (budget 1.5), reducer-in-place 1.40 to 1.23 (budget 1.1), state-machine 1.83 to 1.52 (budget 1.1).

## Adopted decisions, implementation and regression

| Explicit decision | Implemented by | Evidence / regression |
| --- | --- | --- |
| L5 uses 20 distinct current conformance programs, not 20 legacy ports | M1-06, PR #15 | tests/gates/l5.txt; recorder checks selection, 20 distinct source hashes, each target and trap coverage |
| macOS host changes from macos-15 to xcode-27 with Swift 6.4.2/SDK and budgets retained | M1-06, PR #15 | CD-testing-47 and index updated; failed old-host artifact retained; final Linux/macOS/Windows and core-Wasm jobs passed |
| C16 (b), C17 (c), C18 (c): the errors CN4014 `boundary-amp-function`, CN4015 `boundary-json-constraint` and CN2625 `try-generic-error` | M4-02, M2-11, 2026-12-21 | interop 10.1 rules 12 and 13, ERR1; pages and `tests/check/` cases; 678 check cases pass; diagnostic coverage 349 of 349 |
| C13 (a): a phantom type parameter gets the Rust field `cn_marker: PhantomData<fn() -> T>` and impls without its bound; the other targets say it in the type head | M2-10, 2026-12-21 | rust.md 5.1 points 5 and 6, 5.2 (CD-rust-27), swift.md 5.3, typescript.md 5.3, kotlin.md 5.2; `run/types/unused-type-param` on four targets in five modes |
| C19 (a) on Rust: `&str` parts of a `split` that does not escape; Swift keeps `[String]` (the `Substring` form measured slower) | M3-02, 2026-12-21 | rust.md row 131 and 4.4 (CD-rust-26); `split-views` and two trap cases; text-scan Rust 1.39, Swift 8.54 here |
| C15 (c): the Kotlin list class only at the top of a place; `primitive_lists` on for `int[]`, `i64[]` and `float[]` locals and parameters | M2-16, M3-01, 2026-12-21 | kotlin.md 15.4 (CD-kotlin-32), TGT5, ir 4.8; `primitive_lists.rs`, `run/types/arrays-primitive-lists`; matmul on Kotlin 4.52 here |
| C12 (a): a Rust guard for an alias of a top-level `let`, dropped after the statement of its last use | M2-16, 2026-12-21 | rust.md 7.5 rule 6 (CD-rust-25), values-and-ownership 9.8 (CD-ownership-42); `state_alias.rs`, `run/ownership/state-alias`, `08-self-change` with five copies |
| C22 (a) and (d): Swift template values with `string` and `int` holes as interpolation; `cnStrEq` answers `true` for the same representation | M2-12, M2-18, 2026-12-21 | ir 11.4 row 18 (CD-ir-47), swift.md 7.7 (CD-swift-42), numbers-and-text **`cnStrEq`**; emitter, lowering and runtime tests; map-cache 1.22 here |
| C14 (a): the lambdas of a chain that only overflow count as one lambda that is not quiet; a `%` by a literal other than 0 is quiet | M2-16, 2026-12-21 | ir 10.2.10 and CD-ir-25; `chain_node` in `canoa_lower`; `run/std/chain-nodes`, `run/traps/chain-overflow` |
| C20 (a) with (b): a service reference per dev server from `configResolved` to `closeServer`; `config` releases before it throws | M4-07, 2026-12-21 | npm-and-vite 6.2 and `npm/canoa/src/vite.ts`; `npm/canoa/test/vite.test.ts` (12 tests); `npm/test_plugins.py` |
| C21 (b): numeric-loop-float bounds `n` with a `trap` branch and counts with a range loop | M2-18, 2026-12-21 | `benchmarks/numeric-loop-float/main.cn`; Kotlin 0.99 here; the digest test of the loop references |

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
