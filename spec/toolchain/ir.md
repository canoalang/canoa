# The IR, lowering, legalize and the printers

This chapter defines the typed intermediate representation (IR) of the Canoa compiler. It gives the data model, the marks, the intrinsics, the derived functions, the lowering of each source form, the capability table, `legalize`, the contract of the printers, the validator and a text form with a complete sample. It is written for the people who write `canoa_ir`, `canoa_lower` and the four emitter crates.

The chapter is about **[0.1]**. A part marked **[next]** comes in the first releases after 0.1; a part marked **[later]** comes after them.

The decisions in `../decisions/` win. A decision is cited by its id in parentheses, for example (TGT7). A sentence marked "(CD-ir-n)" is a chapter decision: the decisions do not fix the point, and this chapter fixes it with the simplest rule that fits the goals G1 to G11. Section 15 lists all chapter decisions, the problems in the decisions and the differences with other chapters.

Other chapters hold the details of some parts:

- `architecture.md`: the pipeline, the crates, the step functions and the span map readers.
- `../language/values-and-ownership.md`: the control-flow graph, the facts and the algorithm of the ownership pass. This chapter gives the marks that the pass writes.
- `../language/numbers-and-text.md`: the interval analysis, the operator tables, templates, builders and append forms.
- `../language/prelude-and-std.md`: the list of intrinsic keys (Appendix A and Appendix B).
- `../language/execution.md` and `../language/interop.md`: traps, tests, `try`, `extern`, `#if` and foreign values.
- The target chapters (`../targets/*.md`): the native spelling of each IR node and the name tables (MOD5).

## Contents

1. [Terms](#1-terms)
2. [Purpose and invariants](#2-purpose-and-invariants)
3. [The IR in the pipeline](#3-the-ir-in-the-pipeline)
4. [The data model](#4-the-data-model)
5. [The text form](#5-the-text-form)
6. [Marks](#6-marks)
7. [Intrinsics and operations of the compiler](#7-intrinsics-and-operations-of-the-compiler)
8. [Derived functions](#8-derived-functions)
9. [Temporaries and hoisting](#9-temporaries-and-hoisting)
10. [Lowering](#10-lowering)
11. [The capability table and `legalize`](#11-the-capability-table-and-legalize)
12. [Printers](#12-printers)
13. [The validator](#13-the-validator)
14. [A complete sample](#14-a-complete-sample)
15. [Index of the chapter decisions](#15-index-of-the-chapter-decisions)

## 1. Terms

- **IR.** The data of `canoa_ir` that step 5 builds for one file (TOOL2). Its root is `FileIr` (section 4.2).
- **Node.** One value of an IR type: an item, a statement, an expression, a place, a pattern.
- **Item.** A top-level node of a file: a function, a type, a cell of module state, an `extern`, a raw block, a test, a derived function, an append form, a `native_if` of items, the start function.
- **Form.** A kind of node, or a node with given marks, that one row of the capability table names.
- **High-level form.** A form that stays in the IR after step 5 although it is not part of the core: `match`, ranges, labels, templates, default parameters, `try`, combinator chains and `native_if` (TGT7).
- **Core.** Every other form of the IR.
- **Mark.** A field of a node that records a decision of step 5 or of `legalize` for the printers (TGT7).
- **Lowering.** Step 5 of TOOL2: HIR, types, control-flow graphs and facts become the IR with ownership.
- **Row.** The column of one target in the capability table (TGT7). In code, a value of `Caps` (section 11.2).
- **`legalize`.** The function `canoa_lower::legalize(ir, caps)` of step 6. It rewrites exactly the forms that the row cannot print (TGT7).
- **Printer.** The function `emit` of an emitter crate. It turns a legalized IR into text and a span map (TGT7).
- **Spelling.** The native text that a printer writes for one node. The target chapters give the spellings.
- **IR order.** The order of a pre-order walk of a function body: statements in block order, and inside a node its children in the order of section 4.
- **Order of evaluation.** The order in which the parts of a node run. Section 4 gives it for every node. It is VAL12 written as data.
- **Native order.** The order in which the spelling of a node runs its parts on one target.
- **Temporary.** A local that lowering or `legalize` makes to hold one value. Section 9 gives its name.
- **Made code.** A node that the compiler wrote and that no source text wrote. Its origin is `Origin::Made` (section 4.1).
- **Shared type.** A type of VAL3: numbers, `bool`, `char`, `string`, `Bytes`, function values, and enums, tuples and optionals whose parts are all shared.
- **Named type.** A record, an enum or an opaque type with a declaration. **Structural type.** An array, a map, a set, an optional, a tuple or an inline record type (TYP2).
- **Place, root, store, view, move, alias, copy.** The terms of VAL4. A place is a root (a local or a cell of module state) and a path of steps.
- **Cell.** A local whose representation is a Rust cell (VAL7), or a top-level `const` or `let` that is a lazy cell (VAL8; section 4.3, rule 2).
- **Plain binding, lazy cell.** A top-level `const` or `let` whose initializer is a constant initializer is a plain binding: a native constant or a native variable with no state and no guard. Every other top-level binding is a lazy cell with four states (VAL8; `../language/execution.md`, sections 4.1 and 4.2).
- **Intrinsic.** A prelude or `std` function with a key (STD2; `../language/prelude-and-std.md`, section 2.3).
- **Derived function.** Copy, equality, order, text, or a JSON codec of a type, as an IR item with a body (TOOL2).

Section 9.1 defines the terms of hoisting: simple, active, may trap, quiet, conflict, part, hoist.

## 2. Purpose and invariants

One typed IR serves four printers. Step 5 builds it one time for each different branch list of a file, so targets with an equal branch list share one IR (CD-architecture-22). Step 6 legalizes it for one target and prints it (TGT7, TOOL2). These invariants hold for every IR.

1. **Typed.** Every expression has a type. Every local has a type. A type is an index into the table `FileIr::types`.
2. **Order fixed.** The order of evaluation of every node is fixed by section 4 and by nothing else (VAL12). After `legalize` for a target, the native order of every node of the IR is its order of evaluation.
3. **High-level forms stay.** `match`, ranges, labels, templates, default parameters, `try`, combinator chains and `native_if` stay in the IR after step 5. `legalize` rewrites them only where the row says "no" (TGT7).
4. **The printer derives nothing.** A printer derives no type, no ownership, no order, no check and no name (TGT7; CD-ir-1). It has no rewriting code and cannot fail.
5. **Every mark is in the IR.** The IR carries every mark of TGT7 (section 6).
6. **Self-contained.** An emitter crate depends on `canoa_base` and `canoa_ir` only (TGT7, TOOL3). The IR holds every fact of other modules that a printer needs: the heads of the items of other modules that the file names (`FileIr::others`), the declarations of imported types (`FileIr::decls`), and their names.
7. **Immutable.** `legalize` returns a new `FileIr` and never changes its input. An IR is shared by the targets with an equal branch list and by the threads of step 6 (TOOL13; `architecture.md`, section 2).
8. **Deterministic.** The same inputs give the same IR, the same names and the same bytes (TOOL12).
9. **Mapped.** Every node has an origin. Made code maps to the source span that caused it (TOOL11).
10. **No error.** Steps 5 and 6 report no error of the program (G6). A broken invariant is an internal error, CN0001 (section 13).

## 3. The IR in the pipeline

### 3.1 Steps 5 and 6

The step functions are in `architecture.md`, section 3.1:

```rust
// Step 5
pub fn lower(file: FileId, module: &str, hir: &FileHir, types: &FileTypes, signatures: &Signatures,
    facts: &FactsView, branches: &[Branch], options: &LowerOptions) -> FileIr;     // canoa_lower
// Step 6
pub fn caps(target: Target) -> &'static Caps;                                       // canoa_lower
pub fn legalize(ir: &FileIr, caps: &Caps) -> FileIr;                                // canoa_lower
pub fn emit(ir: &FileIr, options: &EmitOptions) -> Output;                          // canoa_emit_*
```

Step 5 runs on a file only when steps 1 to 3 gave no error for that file (CD-architecture-32). Its sub-steps are in section 10.1. Its result has `legal_for == None`.

`lower_api` (`architecture.md`, section 11.2) is a second entry of step 5. It builds an IR with the `public` declarations of a module and no bodies, for the recorded API (MOD2). Section 12.7 gives its printing. With `ApiDecls::One` it builds the IR of one declaration that is `public` or `extern`, for the hover (`architecture.md`, section 11.5).

Step 6 runs for one file and one target. It calls `legalize(ir, caps(target))` and then the `emit` of the target. The result of `legalize` has `legal_for == Some(target)`. `emit` accepts no other IR.

`canoa check --copies` reads `FileIr::copies` after step 5 (VAL9). It gets each different IR of a file from `Built::irs`, with the lowering configurations that share that IR, because the IR records no configuration (section 3.2; `architecture.md`, section 12.4; CD-architecture-31). No other command reads the IR of step 5 directly.

### 3.2 Branch lists and `native_if`

A **lowering configuration** (`LowerConfig`, `architecture.md`, section 11.1) is what lowering resolves: on TypeScript the target, the platform and `debug`; on Kotlin the target, the platform and `debug`; on Swift and Rust the target only (TOOL2, FFI4). The function `branches` turns it into a **branch list**: one `Branch` for each import, item and statement under `#if`, in source order.

`lower` reads the branch list and not the configuration. So one IR serves every configuration with an equal branch list (CD-architecture-22), and the IR records no target, no platform and no value of `debug`. It names its target only through `legal_for`, which `legalize` sets (section 3.1). A file without `#if` has an empty branch list and one IR for all targets.

Lowering uses each entry of the branch list in this way (FFI4):

1. `Branch::First`: only the first branch is lowered.
2. `Branch::Second`: only the `#else` branch is lowered, or nothing when there is none.
3. `Branch::Native(c)`: both branches are lowered, each one alone. They become one `native_if` node with the condition `c`: an item `ItemKind::NativeIf` around declarations, or a statement `StmtKind::NativeIf` around statements. `c` holds only system names and `debug`.
4. In a block, the statements of a lowered branch that declares a name in its own scope become one statement `StmtKind::Scope(Block)` (FFI4, SYN13). Such a branch has a `const` or a `let` directly in it, not only in a block inside it. A kept branch stands in the block around it as that one statement. A branch of a `StmtKind::NativeIf` holds it as its only statement. The statements of any other branch stand directly in the block around the `#if`, or directly in the branch of the `NativeIf`. So no printer derives whether a branch declares a name (CD-ir-26). `legalize` never replaces a `Scope` by its body.
5. Lowering lowers a statement only when a path of the control-flow graph of step 3 reaches it under the branch list. Under the branch list an `#if` keeps only the edges of its entry: the edge into the first branch for `First`; the edge into the `#else` branch, or past the `#if` when it has none, for `Second`; both edges for `Native`. The checker joins both edges of every `#if` (`../language/types-and-checking.md`, section 8.6), so a statement that no configuration of this IR runs can use a narrowing that only a dropped branch made. For `#if (debug) { if (y == null) { return 0 } } #else { return 1 }` followed by `return y + 5`, the IR of TypeScript and Kotlin with `--release` would hold `return 1` and then a proved `Unwrap` that no test proves, which V5 rejects. tsc 7.0.2 and kotlinc 2.2.21 and 2.4.10 also type-check such code without the narrowing: TS18047, and 'operator call is prohibited on a nullable receiver' (run for R2-001).

`Branch::Native` occurs only on Swift and Rust (`architecture.md`, section 11.1, rule 2). So a `native_if` node exists only in an IR that Swift or Rust prints (TGT7, row 10). The validator checks this after `legalize` (section 13, V10).

```canoa
// device.cn
export fn deviceName(): string {
  #if (swift && ios) {
    return "phone"
  } #else {
    return "computer"
  }
}
```

On Swift the branch list is `[Native(ios)]`, and the body is one `native_if(ios)` statement with both branches. On TypeScript, Kotlin and Rust `swift && ios` is `false`, the branch list is `[Second]`, and the body is `return "computer"`. These three targets share one IR.

### 3.3 Plain forms and speed forms

A rule that exists only for speed has a plain form that is always correct (ROAD, rule 4). `LowerOptions` holds one switch for each such rule. `FileIr::options` records the switches that step 5 used, so a printer follows them without a parameter of its own (CD-ir-2).

| Field | On (speed form) | Off (plain form) | Decision |
| --- | --- | --- | --- |
| `ownership` | the ownership pass sets its marks | the plain form of `../language/values-and-ownership.md`, section 4.6: every copy site copies with the reason `Unproved` (`--ownership=off`) | VAL3, TEST1 |
| `conservative_facts` | every fact has its conservative value (`--facts=conservative`) | the solved facts | MOD7, TEST1 |
| `interval_proof` | the interval analysis sets the proof marks | every operation is `Checked` | NUM1 |
| `chain_nodes` | chain nodes (section 10.2) | one call for each method | STD1 |
| `builders` | builder locals | plain strings | STR4 |
| `append_forms` | append forms and append positions | a call, and its result is appended | STR4 |
| `primitive_lists` | Kotlin primitive lists | `MutableList<T>`; a `public` generic function and a generic `extern fn` still take the list factory of every type parameter, as an `unused` parameter, so their native signature does not depend on the switch | TGT5, FFI9 |
| `kotlin_inline` | Kotlin `inline fun` | a plain function | TGT5 |
| `tests` | `test` items are lowered | `test` items are dropped | MOD4 |
| `probe` | the alias probe after each statement (section 10.1, sub-step 2) | no probe | TEST7 (3) |

`conservative_facts` is the one field whose "on" value is the plain form. `tests` and `probe` are neither a speed form nor a plain form: they choose what the build holds, and `probe` is on only in the probe builds of TEST7, point 3. The plain form of every switch lands first. While the speed form of a switch is not yet written, the switch has no effect and lowering writes the plain form. Each speed form has a unit test against its plain form (ROAD, rule 4).

## 4. The data model

The Rust text of this section, of section 7 and of section 11.2 compiles as one library with rustc 1.100.1 in edition 2024, together with `FileId`, `Idx`, `ids!` and `IdVec` of `architecture.md`, section 5.2, `Platform` of section 5.4, and `Diagnostic` of section 5.5. Each block starts with a comment that names its module. The `use` lines are left out: `canoa_ir` uses `Span`, `Target`, `CfgExpr`, `Idx`, `ids!`, `IdVec` and `Diagnostic` of `canoa_base`, and `canoa_lower` uses `Target` and `FileIr`. `canoa_base` holds more than the part shown here (`architecture.md`, section 5). The origins, the code writer, the span maps and the types of the result of `emit` (`Output`, `OutputFile`, `ModuleMeta`, `EmitOptions`) are part of `canoa_ir` too; `architecture.md` gives them (sections 11.3 and 14.1), and this chapter repeats only `Origin`.

### 4.1 Ids, names and origins

```rust
// canoa_base: the part that the IR uses (architecture.md, sections 5.1 and 5.4)
/// A range of UTF-8 bytes in the text of one file: `start..end`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Span { pub start: u32, pub end: u32 }

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Target { Ts, Rust, Swift, Kotlin }

// `Platform` is the one enum of architecture.md, section 5.4, with the system `OtherSystem` (CD-interop-28).
// This chapter does not repeat it.

/// One name of an `#if` condition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum CfgName { Target(Target), Platform(Platform), Debug }

/// An `#if` condition as written: names, not configurations.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum CfgExpr {
    True,
    False,
    Name(CfgName),
    Not(Box<CfgExpr>),
    And(Box<CfgExpr>, Box<CfgExpr>),
    Or(Box<CfgExpr>, Box<CfgExpr>),
}
```

```rust
// canoa_ir
/// One bit for each target: bit 0 Ts, bit 1 Rust, bit 2 Swift, bit 3 Kotlin.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct TargetSet(pub u8);

// ItemId, DeclId, TypeId, ShapeId, OtherId: indexes into tables of the file.
// LocalId, LabelId: indexes into tables of one item.
ids!(ItemId, DeclId, TypeId, ShapeId, OtherId, LocalId, LabelId);

/// Where a piece of IR comes from (architecture.md, section 14.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// A construct of the source, at this span.
    Source(Span),
    /// Made by the compiler for the construct at this span.
    Made(Span),
    /// Raw target text, printed byte for byte from this span (FFI3).
    Raw(Span),
    /// A host reference (TOOL11): a check line or check function, the name of a host function in an import,
    /// the specifier of the TypeScript import of `host.ts`, the whole wrapper `cn_x_<name>`, or a TypeScript
    /// export line of a host-form `extern fn`: `export { deviceName } from "./host.ts"` or
    /// `export { cn_x_readSetting as readSetting }`.
    Host(Span),
}

/// A name. The printer spells it with the name table of its target (section 12.5).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Name {
    /// A name written in the source, as written.
    User(Box<str>),
    /// A temporary or a scratch local: `cn_<prefix><n>`, for example `cn_t3` (section 9.4).
    Temp { prefix: TempPrefix, n: u32 },
    /// A label that the compiler makes: `cn_l<n>`.
    Label(u32),
    /// A name that the compiler makes for a declaration or a parameter.
    Made(MadeName),
}

/// The prefix of a temporary (`language/numbers-and-text.md`, section 1.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TempPrefix {
    /// `cn_t`: a temporary of section 9, and a TypeScript scratch local of type `number`.
    T,
    /// `cn_b`: a TypeScript scratch local of type `bigint`.
    B,
    /// `cn_s`: the buffer of a Rust template value, or the string of a loop over code points.
    S,
    /// `cn_i`: the index of a loop over code points or of a join into a buffer.
    I,
    /// `cn_w`: the writer of a Swift template value.
    W,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum MadeName {
    /// A derived function of a named type or of a structural type (section 8.2).
    Derived { kind: DerivedKind, of: DerivedOf },
    /// The hidden function that computes the default of parameter `index` (SYN11).
    DefaultParam { owner: Option<Box<str>>, func: Box<str>, index: u32 },
    /// The hidden function that computes the default of a record field (VAL12, point 5).
    DefaultField { ty: Box<str>, field: Box<str> },
    /// The append form of a function that returns `string` (STR4). `func` is the name of that function:
    /// a user name, or the name of a derived text item or inner text item (section 8.3.3).
    AppendForm { owner: Option<Box<str>>, func: Box<Name> },
    /// The holder record of a function with stored-back parameters (VAL6).
    Holder { owner: Option<Box<str>>, func: Box<str> },
    /// A field of a holder: `None` is `result`, `Some(i)` is `p<i>`.
    HolderField(Option<u32>),
    /// The `out` parameter of an append form.
    Out,
    /// A parameter whose source binding lowering writes at the top of the body: a parameter that the source
    /// writes as a pattern, or a typed lambda parameter in a foreign argument position
    /// (`../language/interop.md`, CD-interop-25). `index` is its position.
    PatternParam { index: u32 },
    /// The cell of a top-level binding with a pattern, named after the first name of the pattern (section 4.3).
    StatePattern { first: Box<str> },
    /// The conversion function `cn_from<n>` of a foreign value to one type (`../language/interop.md`, section 6.4).
    From(u32),
    /// The function of a `test` block (MOD4); `index` is `Test::index`.
    Test { index: u32 },
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum DerivedOf { Named(Box<str>), Numbered(u32) }
```

Rules:

1. An `ItemId` is the position of an item in a pre-order walk of `FileIr::items`. The items inside a `NativeIf` item follow that item.
2. A `DeclId`, `TypeId`, `ShapeId` and `OtherId` index `FileIr::decls`, `FileIr::types`, `FileIr::shapes` and `FileIr::others`. Equal types have one `TypeId`.
3. A `LocalId` indexes the local table of its item: `Func::locals`, `StateCell::locals` or `ExternFn::locals`. The parameters and locals of every lambda inside an item are in the table of the item. A `LabelId` indexes `Func::labels` in the same way.
4. `Name::User` is the name as the source writes it. The printer converts it by MOD5.
5. `Name::Temp`, `Name::Label` and `Name::Made` are compiler-made names. Lowering and `legalize` decide which made names exist and their numbers. The target tables spell them (section 12.5; CD-ir-1). Some made names are not values of `Name`, because no node holds them: the hidden parameters of TYP13, the names of inline record types, the start function, the check lines, the check function of an `EntryCheck` item, and the names that a printed form adds in its own scope (section 12.5, point 2). Section 12.5 gives their spelling from the data of the IR.
6. A node that source text wrote has `Origin::Source` with the span of that text. Made code has `Origin::Made` with the span of the source that caused it: the expression that a temporary holds, the declaration of the type of a derived function, the call that a default argument completes. A made item that no single node of this file causes has the span of the node of this file that first needs it, in the walk of rule 1, which also numbers the structural items (section 8.2). These items are: the derived items of a structural type; the JSON items of a named type of another module (TypeScript and Kotlin; STD3); on Rust and Swift, the JSON items of a named type with its type arguments put in, which step 11 of section 11.3 adds (section 8.4, rule 5), also when the type is declared in this file; and the `FromForeign` items, whose first need is the first `ToCanoa` to their type (section 4.3, rule 10). A need inside another made item takes the span of that item. Every node of such an item has the span of the item. So every span of a `FileIr` is a range of the text of `FileIr::source` (TOOL11). The text of an inline `extern fn`, the entries of an `extern type` and a raw block have `Origin::Raw`. A host reference has `Origin::Host` with the span of the name of an `extern fn` of the host form of FFI2: a check line or check function, the name of a host function in a generated import, the whole wrapper `cn_x_<name>`, and on TypeScript the line `export { deviceName } from "./host.ts"` and the line `export { cn_x_readSetting as readSetting }` (`../language/interop.md`, section 3.2, rule 6). In a module that does not declare the `extern fn`, the name of the host function in a generated import has the span of the first use of that `extern fn` in the file, in source order. The specifier of the TypeScript import of `host.ts` has `Origin::Host` with the span of the name of the first host-form `extern fn` of the module (`../language/interop.md`, section 12.3). When the module declares no host-form `extern fn`, the specifier has the span of the first use, in source order, of a host function that the import names. The generated function around inline text, outside the text, has `Origin::Source` with the span of the name of the `extern fn`. No node holds the entry conversion of a host-form result. The printer writes it inside the `mapped` entry of the call, or of its `Await` for an `extern async fn` (section 12.3). So it has the origin of that node: `Origin::Source` with the span of the call or of the `await` expression (FFI11, TOOL11).

### 4.2 The file

```rust
// canoa_ir
pub struct FileIr {
    /// The module path (MOD5), for example `app/todo`.
    pub module: Box<str>,
    pub source: SourceInfo,
    /// The plain and speed forms that step 5 used (section 3.3).
    pub options: LowerOptions,
    /// Interned types.
    pub types: IdVec<TypeId, Type>,
    /// The class of each type (`language/values-and-ownership.md`, section 3.1).
    pub classes: IdVec<TypeId, TypeClass>,
    /// Every named type that the file mentions: its own and the imported ones.
    pub decls: IdVec<DeclId, TypeDecl>,
    /// Every inline record type that the file mentions (PRJ7).
    pub shapes: IdVec<ShapeId, ShapeDecl>,
    /// The items of other modules that the nodes name, in the order of their first occurrence (rule 6).
    pub others: IdVec<OtherId, OtherItem>,
    pub imports: Vec<Import>,
    pub foreign_imports: Vec<ForeignImport>,
    /// The names that the file exports from other modules (rule 7).
    pub reexports: Vec<ReExport>,
    /// Items in source order; a made item follows the item that caused it.
    pub items: Vec<Item>,
    /// The items hold a `Spawn` node, also in the body of a lambda (ASY6).
    /// Lowering sets it, and `legalize` keeps it.
    pub spawns: bool,
    /// The copy function of each type that a copy of the IR copies, sorted by `of` (section 8.2).
    pub copy_fns: Vec<CopyFn>,
    /// One entry for each copy with a reason other than `Unproved`; step 5 writes every entry, also the entry
    /// of a copy that `legalize` makes later (VAL9; section 6.2, point 7).
    pub copies: Vec<CopySite>,
    /// The spans of the uses of module state or of a shared variable that stand for a tested name, after a call that
    /// ends the proof: by the facts of step 4, nothing changes the place between (V5).
    pub proved_by_facts: FxHashSet<Span>,
    /// The spans of the assignments whose value has to run before the target reads the object of the place, where the
    /// ownership pass can tell: the value may change the variable of the place, by the facts of step 4, or the pass
    /// names the place of the value again and the program can see the order (rows 14 and 26 of
    /// section 11.4).
    pub place_changes: FxHashSet<Span>,
    /// The own types of which `legalize` proved, for TypeScript and Kotlin, that no code changes a part of a value (section 11.3,
    /// step 18). Their class is shared heap.
    pub unchanged: FxHashSet<DeclId>,
    /// The functions that give their list in an `Rc` on Rust (section 11.3, step 20). Only `legalize` for Rust writes it.
    pub counted_results: FxHashSet<ItemId>,
    /// W1 and W2 of VAL13 and the lints and hints of VAL9 (TOOL2). Never an error.
    pub warnings: Vec<Diagnostic>,
    /// The target that `legalize` prepared this IR for; `None` after step 5.
    pub legal_for: Option<Target>,
}

pub struct SourceInfo {
    /// The workspace path of the source file.
    pub file: Box<str>,
    /// The byte offset of the start of each line (TOOL11).
    pub line_starts: Vec<u32>,
}

/// Each field is on for the speed form and off for the plain form (ROAD, rule 4),
/// except `conservative_facts`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct LowerOptions {
    /// Off is `--ownership=off`: the plain form of the ownership marks (TEST1).
    pub ownership: bool,
    /// On is `--facts=conservative` (MOD7).
    pub conservative_facts: bool,
    /// The interval proof of NUM1; off: every operation is `Checked`.
    pub interval_proof: bool,
    /// The chain nodes of STD1; off: one call for each method.
    pub chain_nodes: bool,
    /// The builders of STR4; off: a plain string.
    pub builders: bool,
    /// The append forms of STR4; off: a call, and its result is appended.
    pub append_forms: bool,
    /// The Kotlin primitive lists of TGT5; off: `MutableList<T>`.
    pub primitive_lists: bool,
    /// Kotlin `inline fun` (TGT5); off: a plain function.
    pub kotlin_inline: bool,
    /// A test build: `test` items are lowered (MOD4).
    pub tests: bool,
    /// The probe build of TEST7, point 3: probe calls after each statement (section 10.1, sub-step 2).
    pub probe: bool,
}

/// The class of a type (`language/values-and-ownership.md`, section 3.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeClass { Plain, Handle, SharedHeap, Owned }

/// How TypeScript and Kotlin copy a value of the type `of` (section 8.2).
pub struct CopyFn {
    pub of: TypeId,
    /// A derived copy item, a hidden parameter of the function around the copy, or an operation of the runtime.
    pub callee: Callee,
    /// The copy functions of the type arguments of a generic derived copy function (TYP13).
    pub hidden: Vec<HiddenArg>,
}

/// The names that the file uses from one Canoa module (section 11.3, step 12).
pub struct Import { pub module: Box<str>, pub names: Vec<ImportName> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportName { Item(OtherId), Type(DeclId) }

/// An item of another module that a node of this file names (rule 6).
pub struct OtherItem {
    /// The module that declares the item (MOD5).
    pub module: Box<str>,
    pub kind: OtherKind,
}

pub enum OtherKind {
    /// A function, a method or a hidden default function: its head. `Func::locals` holds the parameters
    /// only, `Param::default` is `None`, and the body is empty.
    Fn(Func),
    /// An `extern fn`: its head with `texts` all `None`; `inline` holds the targets where it has inline text (FFI2).
    Extern { head: ExternFn, inline: TargetSet },
    /// A derived function of a named type of that module (section 8.1); `native` as `Derived::native`.
    Derived { name: Name, kind: DerivedKind, of: TypeId, native: bool },
    /// A top-level `const` or `let`, or one name of a binding with a pattern; `constant` when it is a plain binding
    /// (VAL8). When `constant` is false, the item is a lazy cell or a name of a pattern over a lazy cell, and this
    /// module reaches it through the access function `cn_get_<x>` of the declaring module (section 12.5).
    /// `literal` when the initializer has the form that runs no code (TYP9, point 4; from the summary, TYP8).
    State { name: Name, vis: Vis, ty: TypeId, is_let: bool, constant: bool, literal: bool },
}

pub struct ForeignImport {
    pub target: Target,
    /// The specifier after the prefix: `zod`, `node:fs`, `./host.ts`, `Foundation`.
    pub spec: Box<str>,
    /// The native name, the name in Canoa, and the kind of the TypeScript import.
    pub names: Vec<(Box<str>, Name, ImportKind)>,
    pub default_name: Option<(Name, ImportKind)>,
    pub star_name: Option<(Name, ImportKind)>,
    pub origin: Origin,
}

/// The kind of a TypeScript import of a foreign name (FFI4), and of a re-exported name (FFI8). `Value` after step 5.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportKind { Value, TypeOnly }

/// A name that the file exports from another module: `export { a, b } from "./m"` (rule 7).
pub struct ReExport {
    /// The exported name. A re-export has no `as`, so it is also the name of the item in the module that declares it.
    pub name: Name,
    /// The module that declares the item (MOD5).
    pub module: Box<str>,
    /// The item is a type: a record, an enum, an alias or an `extern type`.
    pub is_type: bool,
    /// The TypeScript kind of the name; set by `legalize` (section 11.3, step 12).
    pub kind: ImportKind,
}
```

Rules:

1. `decls` holds the declarations of the file and of every named type that it uses from another module. An imported declaration carries what a printer needs: the name, the declaring module, the visibility, the fields or variants, the marks `swift_moved_case` and `clone_method`, and the indirect fields.
2. `items` holds the items in source order. A made item follows the item that caused it: a hidden default function and an append form follow their function, the derived functions of a named type follow the type, the append form of a derived text item or inner text item follows that item, and the parts of a top-level binding with a pattern follow its cell (section 4.3, rule 2). The derived functions of structural types follow those items, in the order of their numbers; the JSON items of named types of other modules follow them (section 8.2), then the `FromForeign` items, and the `EntryCheck` items come last (section 4.3, rules 10 and 11).
3. `imports` holds the Canoa imports: lowering writes them by the rule of section 11.3, step 12, and `legalize` computes them again. An `ImportName::Item` can name an entry `OtherKind::Extern` that has the host form on the target of the printer (`inline` does not hold that target). When `head.fails` is true, it names the wrapper `cn_x_<name>` of `module`. When `head.fails` is false, it names the host function, which does not come from `module`. TypeScript writes the name in the import of the host file, with the specifier of `../targets/typescript.md`, section 3.2. Rust writes `crate::host::<name>` at each use. Swift writes the plain name. Kotlin writes `import <package>.<name>` (`../language/interop.md`, section 3.2). An `Import` that has no name left prints no line. `foreign_imports` holds the foreign imports of FFI4. One IR can serve several targets (section 3.2), so it can hold foreign imports of several targets. A printer writes only the foreign imports of its own target. `legalize` removes the foreign names that the file does not use, and on TypeScript it sets each `ImportKind` (section 11.3, step 12).
4. `classes` has one entry for each entry of `types`. Lowering sets it with the rules of `../language/values-and-ownership.md`, section 3.1. A printer reads it to spell a copy and a share (section 12.4).
5. `copy_fns` has one entry for each type of the class owned that a `Copy` store or a `MutPass::CopyInOut` of the IR copies (section 4.9). Sub-step 3 of lowering writes it (sections 8.2 and 10.1). `legalize` makes no copy of a type outside this table, because the only copies that it makes come from `MutPass::CopyInOut` (section 11.4, row 17).
6. `others` holds one entry for each item of another module that a node, an entry of `copy_fns` or a field default of `decls` names through `ItemRef::Other`: a function or a method, a hidden default function of a parameter or of a field, an `extern fn`, a derived function of a named type, or a top-level binding (CD-ir-36). A re-exported name names the item of the module that declares it (CD-types-10 of `../language/types-and-checking.md`). Lowering writes each entry from `Signatures` and from the facts of step 4, with the same rules that the declaring module uses for its own item: the parameter modes, the type parameters with their `needs`, `is_async`, `isolation`, `kotlin_inline`, `recursive`, and `constant` (`../language/types-and-checking.md`, section 16, point 4). So the caller and the declaring module print one signature. A head has no body and no default; a call names the hidden function of a left-out argument in its `Arg::Default` (section 10.2.6). `legalize` reads the head and the entry of that hidden function to decide whether the row prints the native default (section 11.4, row 8). No two entries name one item. The entries are in the order of their first occurrence in a walk of `items` in vector order, each body in IR order; the entries that no node names follow, in the order of `copy_fns` and then of `decls`; the end of step 5 and step 12 of `legalize` remove the entries that nothing names and give the rest this order again.
7. `reexports` holds one entry for each name of an `export { ... } from` declaration of the file, in source order (MOD1, FFI8). A re-export has no `as` (`../language/grammar.md`, section 5.4, rule 15: the error `reexport-rename`), so `name` is also the name of the item in the module that declares it. `name` and `module` name the declaration that the name denotes, also when the module after `from` only re-exports it (CD-types-10). Lowering writes the kind `Value`, and `legalize` gives each name its TypeScript kind in step 12 (section 11.3): `TypeOnly` when `is_type` holds, else `Value` (FFI4; the kinds of R2-043). Only the TypeScript printer prints the list, in the module file and in its declaration mirror: `export { a, b } from "./m.cn.ts";`, and `export type { T } from "./m.cn.ts";` for the names of the kind `TypeOnly` (FFI8). The specifier names `module`, the module that declares the item, in the form of TGT2: `./m.cn` under Vite, under the Bun loader and in the declaration mirror, `./m.cn.ts` for a file on disk (FFI8; lead decision L12). So for a chain of re-exports, `from` names the declaring module and not the module that the source names. This is valid TypeScript, because the name is the same in every module of the chain. The Rust, Swift and Kotlin printers print nothing for it, so the native API does not change. A re-export of a host-form `extern fn` also names its declaring module, because that module exports the host function, or the wrapper, by the Canoa name (`../language/interop.md`, section 3.2, rule 6).

### 4.3 Items

```rust
// canoa_ir
pub struct Item {
    pub kind: ItemKind,
    /// `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)` (SYN13).
    pub attrs: Vec<TargetAttr>,
    pub origin: Origin,
}

pub struct TargetAttr { pub target: Target, pub text: Box<str> }

pub enum ItemKind {
    Fn(Func),
    /// A record or an enum that this file declares; its data is in `FileIr::decls`.
    Type(DeclId),
    Alias { name: Name, vis: Vis, ty: TypeId },
    State(StateCell),
    Extern(ExternFn),
    ExternType(ExternType),
    Raw(RawBlock),
    Test(Test),
    Derived(Derived),
    /// The append form of the function `of` (STR4).
    AppendForm { of: ItemId, func: Func },
    /// The private conversion function `cn_from<n>` of a foreign value to `ty` (FFI5a). It has no IR body:
    /// the TypeScript printer writes the form of `../language/interop.md`, section 6.4, for `ty`.
    FromForeign { n: u32, ty: TypeId },
    /// The private check function `cn_in<n>` of the entry conversion of a record or an enum `decl` that
    /// holds itself (`../language/interop.md`, section 9.4, rule 6). It has no IR body: the printer writes
    /// the visit of that rule.
    EntryCheck { n: u32, decl: DeclId },
    NativeIf { cond: NativeCond, then: Vec<Item>, els: Vec<Item> },
    /// The start function `cn_main` of a program (MOD3).
    Main(MainFn),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vis { Private, Export, Public }

pub struct MainFn { pub main: ItemId, pub takes_args: bool, pub returns_int: bool, pub is_async: bool }

/// A top-level `const` or `let` (VAL8).
pub struct StateCell {
    pub name: Name,
    pub vis: Vis,
    pub ty: TypeId,
    pub is_let: bool,
    pub init: StateInit,
    /// The locals of a lazy initializer.
    pub locals: IdVec<LocalId, Local>,
}

pub enum StateInit {
    /// A constant initializer: a plain binding with no state and no guard (VAL8).
    Constant(Expr),
    /// A lazy cell with four states; the block ends with `return value`.
    Lazy(Block),
    /// One name of a top-level binding with a pattern: the part at `steps` of the cell `of` (CD-execution-62).
    /// `steps` holds `Field` and `Elem` steps only.
    Part { of: ItemId, steps: Vec<Step> },
}

pub struct ExternFn {
    pub name: Name,
    pub vis: Vis,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub locals: IdVec<LocalId, Local>,
    pub result: TypeId,
    pub is_async: bool,
    /// The declared result is exactly `Result<T, Error>` (ERR5).
    pub fails: bool,
    /// The inline text of each target (index `Target as usize`); `None` is the host form (FFI2).
    pub texts: [Option<RawText>; 4],
    pub isolation: Isolation,
}

pub struct ExternType { pub name: Name, pub vis: Vis, pub natives: [Option<RawText>; 4] }

/// A top-level raw block (FFI3).
pub struct RawBlock { pub target: Target, pub text: RawText }

pub struct RawText { pub text: Box<str>, pub origin: Origin }

pub struct Test {
    pub name: Box<str>,
    /// The position of the test in its file, from 0, in source order.
    pub index: u32,
    pub func: Func,
}

pub struct Derived {
    pub kind: DerivedKind,
    pub of: TypeId,
    pub func: Func,
    /// The native form of the target replaces this item (section 8.4). False after step 5; set by `legalize`.
    pub native: bool,
}

/// `Show` is the text of STR7 at the top level. `Inner` is the text of a value inside another value (STR7).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DerivedKind { Copy, Eq, Compare, Show, Inner, JsonWrite, JsonRead }
```

Rules:

1. `Fn` is a function of the source, a method of an `impl` (SYN12), or a made function: a hidden default function (section 10.2, default parameters) or a hidden field default (section 10.2, record literals).
2. `State` is a top-level binding (VAL8; `../language/execution.md`, section 4). A binding whose initializer is a constant initializer (`../language/execution.md`, section 4.1: literals, a template with no hole, the operators of SYN8, and record, array, tuple and enum literals of them, when the evaluation at compile time does not trap) is a plain binding: `StateInit::Constant`, printed as a native constant for a `const` and as a native variable with that first value for a `let`. Every other binding is a lazy cell: `StateInit::Lazy`. 0.1 builds no binding before `main` (CD-ir-3). A binding with a pattern (`const [low, high] = bounds()`) is one cell with one state (CD-execution-62): a `State` item named `Made(StatePattern { first })` after the first name of the pattern, with `Vis::Private` and the type of the initializer, followed by one `State` item for each name of the pattern, in pattern order, with the visibility of the binding and `StateInit::Part`. A use of a part is a use of its part of the cell, so the first use of any name runs the one initializer, and a trap names the name whose use found the state. A part is plain or lazy as its cell is (CD-ir-35). When the cell is lazy, each name of the pattern that is not `Private` has its own access function `cn_get_<x>` in the declaring module, so another module reaches every exported lazy name in one way (section 12.5; lead decision L12).
3. `Extern` holds both forms of FFI2. `texts[t]` is `Some` for the inline form on target `t` and `None` for the host form. Its parameters never use a native default (CD-interop-8 of `../language/interop.md`).
4. `Raw` is a top-level raw block of FFI3. A printer writes only the blocks of its own target, after the imports.
5. `Test` exists only when `options.tests` is on (MOD4). Its function has no parameter and the result `void`, and it is `async` when its body holds `await` (CD-execution-43). Its function has the name `Made(Test { index })`, with the `index` of the item.
6. `Derived` is a derived function (section 8). `native` says that the native form of the target of a legalized IR replaces the item; the printer then writes no function for it.
7. `AppendForm` is the append form of the function `of` (section 10.2, templates and text).
8. `NativeIf` holds items of the branches of a native condition (section 3.2). It can hold functions of a type (`Func::owner` is `Some`), from an `#if` inside an `impl` or around one.
9. `Main` is the start function `cn_main` of the entry module (MOD3). Its fields record the form of the user's `main`.
10. `FromForeign` exists only in an IR that only TypeScript prints. Lowering makes one for each type `T` of the third row of the printed conversions of `../language/interop.md`, section 6.4, at the first `ToCanoa` to `T` in IR order. The items of a file are numbered from 1 in that order (TOOL12, MOD6), and they follow the derived items (section 8.2).
11. `EntryCheck` is the check function of the entry conversion of a record or an enum that holds itself. A type holds itself when its fields or payload fields reach the type again, through optionals, arrays, maps, sets, tuples and other named types. Lowering makes one item for each such type `decl` that the visit of an entry conversion of the file reaches with type arguments under which the visit of `decl` needs work on some target. The entry conversions are those of `../language/interop.md`, section 9.4: a parameter of a `public` function, the result of an `extern fn`, and a parameter or result of a boundary wrapper. Lowering makes the item at the first such entry conversion in IR order. The items of a file are numbered from 1 in that order (TOOL12, MOD6), and they follow the `FromForeign` items. `legalize` removes every `EntryCheck` item on Kotlin, where the member `cnIn` does this work (`../targets/kotlin.md`, section 5.10). On the other targets it removes an `EntryCheck` item that no entry conversion of a kept item calls; row 22 counts such a call as a name. The printer writes the item as a private function: its value parameter is `cn_v`, it has one parameter `cn_f<i>` for each type parameter `i` of `decl`, and its body is the visit of `decl`.

### 4.4 Type declarations

```rust
// canoa_ir
pub struct TypeDecl {
    pub name: Name,
    /// The module that declares the type.
    pub module: Box<str>,
    pub vis: Vis,
    pub type_params: Vec<Name>,
    pub kind: DeclKind,
    /// The names in the source of the fields of `kind`, those of each variant in turn, when `legalize` gave the
    /// fields of a `public` type their native names (MOD5). The one-pass reader of Rust writes them.
    pub source_fields: Vec<Name>,
    /// The capabilities of TYP7 that the type has.
    pub caps: CapSet,
    /// The type has a function of an `impl` whose name in small letters is `clone` (MOD5). The Rust printer then
    /// writes a copy of a value of the type as `Clone::clone(r)` (`../targets/rust.md`, section 3.5).
    pub clone_method: bool,
    /// The native derives of the target (section 8.4); set by `legalize`.
    pub native: NativeDerives,
}

pub enum DeclKind {
    Record { fields: Vec<FieldDecl> },
    Enum {
        variants: Vec<VariantDecl>,
        raw: Option<RawKind>,
        /// The hidden case `cnMoved` of TGT4, decided by the declaring module.
        swift_moved_case: bool,
    },
    /// A prelude type with a key (`type.Error`), or an `extern type` (`key` is `None`).
    Opaque { key: Option<Intrinsic> },
}

pub struct FieldDecl {
    pub name: Name,
    pub ty: TypeId,
    pub optional: bool,
    pub default: Option<FieldDefault>,
    /// On a cycle of types held by value (VAL10, MOD8); set by step 2.
    pub indirect: bool,
}

pub enum FieldDefault {
    /// A constant initializer (VAL8) of a field of a record type of this file: copied into each literal that leaves
    /// the field out.
    Constant(Expr),
    /// Any other default, and every default of a record type of another module: a call of the hidden function
    /// of the declaring module (section 10.2.7).
    Hidden(ItemRef),
}

pub struct VariantDecl { pub name: Name, pub fields: Vec<FieldDecl>, pub raw: Option<Lit> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RawKind { String, Int }

pub struct ShapeDecl { pub fields: Vec<Name> }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct NativeDerives {
    pub rust_clone: bool,
    pub rust_copy: bool,
    pub rust_partial_eq: bool,
    pub rust_eq_hash: bool,
    /// The record is an `Rc` of its fields (section 11.3, step 20).
    pub rust_shared: bool,
    /// Each list field of the record is an `Rc` of the list (section 11.3, step 20).
    pub rust_lists: bool,
    /// The `string` fields that are an `Rc` of the text: bit `i` is for the field `i` (section 11.3, step 20).
    pub rust_texts: u64,
    pub swift_equatable: bool,
    pub swift_hashable: bool,
}
```

Rules:

1. Fields and variants keep the order of the declaration. An inline record type keeps the order of its fields (TYP2).
2. `swift_moved_case` is true when the declaring module adds the hidden case `cnMoved`: the enum is not `public`, it has a payload, and every variant has a payload (TGT4). Lowering of the declaring module sets it. A module that imports the enum copies it.
3. `indirect` comes from step 2 (VAL10). The printers box such a field (`Box` in Rust, `indirect` in Swift).
4. `native` is all false after step 5. `legalize` sets the bits of its target (section 8.4).
5. `clone_method` comes from the signatures: `DefSig::owner` names the type of each function of an `impl`. Step 5 sets it for every type of `decls`, its own and the imported ones, as an importer copies `swift_moved_case` (rule 2). Only the Rust printer reads it.

### 4.5 Functions and parameters

```rust
// canoa_ir
pub struct Func {
    pub name: Name,
    pub vis: Vis,
    /// The type of the `impl` that holds the function (SYN12).
    pub owner: Option<DeclId>,
    /// `params[0]` is `self`.
    pub method: bool,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub result: TypeId,
    pub is_async: bool,
    pub isolation: Isolation,
    /// The fact `recursive` of MOD7.
    pub recursive: bool,
    /// Kotlin `inline fun` (TGT5).
    pub kotlin_inline: bool,
    /// Parameters first, then the other locals of the item in IR order.
    pub locals: IdVec<LocalId, Local>,
    pub labels: IdVec<LabelId, Name>,
    pub body: Block,
}

pub struct TypeParam {
    pub name: Name,
    pub constraints: CapSet,
    /// The hidden parameters that the function takes for this type parameter (TYP13).
    pub needs: Vec<HiddenParam>,
}

pub struct HiddenParam {
    pub kind: HiddenKind,
    /// No node of the body uses it: TypeScript writes its name with the prefix `_` (section 11.3, step 12).
    pub unused: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct CapSet { pub equatable: bool, pub hashable: bool, pub comparable: bool, pub display: bool, pub json: bool }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HiddenKind { Derived(DerivedKind), ListFactory }

pub struct Param {
    pub local: LocalId,
    pub mode: ParamMode,
    pub default: Option<ParamDefault>,
    /// A rest parameter `...xs: T[]` (SYN11): the call passes one array.
    pub rest: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParamMode {
    /// Read-only: a view (VAL5).
    Read,
    /// Stored on every path (VAL5).
    Owned,
    /// `&` (VAL6). `repr` is `Native` after step 5; `legalize` sets it (section 11.4, row 7).
    Mut { repr: MutRepr },
    /// A parameter of function type that is kept (VAL7).
    Kept,
    /// A parameter of function type that is only called (VAL7).
    OnlyCalled,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MutRepr { Native, StoreBack, Builder }

pub struct ParamDefault {
    /// The hidden function that computes the default (SYN11).
    pub func: ItemRef,
    /// The default when it is a literal: a native default prints it in place of the call.
    pub lit: Option<Lit>,
    /// Printed as a native default; false after `legalize` on a "no" cell.
    pub native: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Isolation { Nonisolated, MainActor }
```

Rules:

1. `params[0]` is `self` when `method` is true. Its mode is `Read` for `self`, `Owned` when the body stores `self` on every path, and `Mut` for `&self`. A method has the visibility of its type (SYN12), so a method of a `public` type takes `self` as `Read` (rule 3; VAL5). The Swift printer writes `consuming func` for an owned `self` (TGT4: `consuming` for an owned parameter), and the Rust printer writes `self`.
2. `TypeParam::needs` lists the hidden parameters of TYP13. For every generic function, TypeScript and Kotlin print one hidden parameter for each entry, after the written parameters, in the order of FFI9: grouped by kind across the type parameters (section 8.5, rule 4). Rust and Swift print the native bound or protocol and no parameter. A `public` function takes the copy function of every type parameter, used or not (TYP13), and on Kotlin the list factory also when `options.primitive_lists` is off (section 8.5, rule 3). So a hidden parameter can be unused; `unused` records it.
3. The mode of a parameter comes from the facts (VAL5, MOD7). A `public` function, an `extern fn` and a function used as a value take data `Read` and function parameters `Kept`, always (VAL5, C-2).
4. `ParamDefault::native` is true after step 5, except on the parameters of an `extern fn` and of a `public` function (section 10.2.6). `legalize` sets it to false where its row cannot print the native default (section 11.4, row 8): on Rust always, on TypeScript for a parameter of an optional type or of a type parameter, and on Swift for a parameter whose default function is `MainActor` while its function is `Nonisolated`.
5. `isolation` is the Swift isolation of ASY3. Step 5 sets it from the facts. The other printers ignore it.
6. An inline parameter is a parameter whose `mode` is `OnlyCalled`, whose type is `Type::Fn` (not `Type::Optional`) and whose `default` is `None`, and each `Use` of which, in the body and in its lambdas, is the whole callee (`Callee::Value`) of a `Call` or a whole argument (`Arg::Value`). So `Drop(k)`, a `Cond` or a `Coalesce` with `k` as an operand, and a `Match` arm with the value `k` make `k` no inline parameter. `kotlin_inline` is true when `options.kotlin_inline` is on and six things hold. The function is `Private`. It is not a method (`method` is true) whose `owner` is an enum with a payload. It has `recursive` false (MOD7). No chain of calls (`Callee::Fn`) and references (`FnRef`) in the bodies of the functions of its module, their lambdas included, leads from it back to it. It has an inline parameter. It passes an inline parameter as an argument only to an inline parameter of a function whose `kotlin_inline` is true, or to a parameter without `noinline` of a prelude function whose Kotlin form is an `inline fun` (TGT5). Lowering decides the callees first. An item of another module is never `Private`, so its head in `others` has `kotlin_inline` false.
7. `recursive` is the fact of MOD7: the function lies on a cycle of the call graph (`../language/values-and-ownership.md`, section 7.4). Step 5 sets it from the facts; with `options.conservative_facts` it is true. The Rust printer reads it for an only-called parameter (`&mut dyn FnMut`) and for an `await` of a call of the function (`Box::pin`) (section 12.4).

### 4.6 Locals

```rust
// canoa_ir
pub struct Local {
    pub name: Name,
    pub ty: TypeId,
    pub kind: LocalKind,
    pub repr: LocalRepr,
    /// Assigned or changed in place after its first value (Rust `mut`, TypeScript `let`).
    pub changed: bool,
    /// Never read (section 10.3): TypeScript writes an unused parameter or loop variable with the prefix `_`,
    /// and Swift writes an unused loop variable as `_`.
    pub unused: bool,
    /// The counter of a range loop: its counter mark (NUM1).
    pub counter: Option<CounterMark>,
    pub origin: Origin,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalKind { Param, Const, Let, LoopVar, PatternBind, Temp, Scratch }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalRepr {
    Plain,
    /// A shared variable that a lambda value captures without a borrow (VAL7): a Rust cell.
    Cell,
    /// A cell for one call (VAL7): a Rust `Cell` or `RefCell` on the stack.
    StackCell,
    /// A local string that is only appended to (STR4), or a Kotlin `&string` parameter (VAL6).
    Builder,
    /// A `const` or a temporary that names an entry of a map, or the result of a `??` of a place (VAL4), and that
    /// nothing takes: a Rust reference.
    View,
    /// A variable whose parts below an optional or in a payload Rust borrows with patterns.
    Parts,
    /// A name, or the variable of a loop, whose part Rust copies because it stands in a `Box`.
    Copied,
    /// An index of the list, which the declaration checks: a Kotlin `Int`.
    Position(LocalId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CounterMark { Counter32, Counter64 }
```

Rules:

1. `kind` is `Temp` for a temporary of section 9 and `Scratch` for a scratch local of a form (section 9.4). Every other kind follows the source.
2. `repr` is `Cell` or `StackCell` only on a local that the ownership pass made a cell (VAL7). Only the Rust printer prints a cell. The other printers print the variable itself.
3. `repr` is `Builder` on a local that step 5 made a builder (STR4; CD-numtext-29), on the writer of the Swift template rewrite (section 11.4, row 18), and on a Kotlin `&string` parameter after `legalize` (row 7). `legalize` for TypeScript sets every `Builder` to `Plain` (row 19).
4. `counter` is set on the counter of a range loop by the interval analysis (NUM1; `../language/numbers-and-text.md`, section 3.4).
5. `changed` is false on a local that no statement assigns or changes after its first value. The printer then writes the immutable form: `const`, `let` in Rust and Swift, `val` in Kotlin (`../language/types-and-checking.md`, warning-free output). A `Let` with no initializer is written with the mutable form on TypeScript, because TypeScript cannot declare a `const` without a value.
6. `repr` is `View` on a local whose value the ownership pass made a view (`../language/values-and-ownership.md`, section 9.8) and whose value is `m.get(k)`, `m.get(k)!` or `x ?? d` with `x` an alias. Only the Rust printer reads it: the local holds a reference (`../targets/rust.md`, row 192 of section 13), and a reference into module state has the guard of section 7.5, rule 6, there. A local that names an entry of a shared local has `Plain`, because Rust holds no borrow of a cell in a name.
7. `repr` is `Parts` on the root of a view, and `Copied` on a view, on a name of a `match` arm or on the variable of a loop, by CD-ownership-49 (`../language/values-and-ownership.md`, section 9.8). Only the Rust printer reads them. The dump prints them as `parts` and `copied`.
8. `repr` is `Position` only on a local that step 21 of section 11.3 makes for Kotlin. The dump prints it as `position`.

### 4.7 Statements

```rust
// canoa_ir
pub struct Block { pub stmts: Vec<Stmt> }

pub struct Stmt {
    pub kind: StmtKind,
    /// The statement reads and writes one shared variable (CD-ownership-7); set by lowering.
    pub split: bool,
    pub origin: Origin,
}

pub enum StmtKind {
    /// `init` is `None` only for a temporary that every path assigns before a read.
    Let { local: LocalId, init: Option<Expr> },
    /// `mark` and `scratch` belong to the operation of a compound assignment (`op` is `Some`).
    Assign { place: Place, op: Option<AssignOp>, value: Expr, mark: OpMark, scratch: Scratch },
    /// A call, an `await`, a `spawn` or a foreign assignment used as a statement.
    Expr(Expr),
    /// `_ = expr` (SYN16).
    Drop(Expr),
    If { cond: Expr, then: Block, els: Block },
    While { label: Option<LabelId>, cond: Expr, body: Block },
    ForRange { label: Option<LabelId>, counter: LocalId, range: RangeExpr, body: Block },
    /// `scratch.i` holds the index of a loop over the code points of a string (section 9.4).
    ForEach { label: Option<LabelId>, binding: LoopBinding, over: Expr, kind: LoopKind, body: Block, scratch: Scratch },
    Match { subject: Expr, arms: Vec<Arm>, consumed: bool },
    /// A block with a label; `break label` leaves it.
    Labeled { label: LabelId, body: Block },
    /// A block that keeps its names: a branch of `#if` in a block that declares a name in its own scope
    /// (section 3.2), or a block of the rewrite of rows 3, 9 and 24 (section 11.4).
    Scope(Block),
    Return(Option<Expr>),
    Break(Option<LabelId>),
    Continue(Option<LabelId>),
    /// A failed `assert` or `assertEqual` directly in a `test` block (MOD4).
    FailTest { message: Expr, line: u32 },
    NativeIf { cond: NativeCond, then: Block, els: Block },
    /// A point that no execution reaches.
    Unreachable,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AssignOp { Add, Sub, Mul, Rem, Div, BitAnd, BitOr, BitXor, Shl, Shr }

pub enum LoopBinding {
    One(LocalId),
    /// `for (const [k, v] of map)`.
    KeyValue(LocalId, LocalId),
    /// `for (const [i, x] of xs.entries())`.
    IndexElem(LocalId, LocalId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoopKind {
    /// The loop variable is a view of each element (VAL4).
    View,
    /// The collection is a temporary or dead: each element moves into the loop variable.
    Consume,
    /// `for (&x of xs)` (VAL6).
    Mut(MutPass),
}

/// The condition that stays for the native build of Swift and Rust: the names
/// `Platform(Ios | Macos | Linux | Windows)` and `Debug` only (FFI4).
pub type NativeCond = CfgExpr;
```

The order of evaluation of each statement (VAL12):

| Statement | Order |
| --- | --- |
| `Let` | the initializer, then the store into the local |
| `Assign`, `op` is `None` | the index and key expressions of the place, in step order; the value; the checks of every step of the place, in step order; the store |
| `Assign`, `op` is `Some` | the index and key expressions of the place, in step order; the read of the old value with the checks of the place; the value; the operation with its checks; the store |
| `Expr`, `Drop` | the expression |
| `If` | the condition, then one branch |
| `While` | the condition before each iteration, then the body |
| `ForRange` | `from`, `to`, then the operand of each `Step` of `range.ops` in order, one time before the first iteration; then the body for each value |
| `ForEach` | `over`, one time; then the body for each element, in the order of the collection |
| `Match` | the subject, one time; then the arms in order: the pattern test, then the bindings, then the guard; the body of the first arm whose pattern matches and whose guard is true |
| `Labeled` | the body |
| `Scope` | the body |
| `Return` | the value, then the return |
| `FailTest` | the message, then the end of the test as failed (MOD4) |
| `NativeIf` | the branch that the native condition chooses when the target compiles |

Rules:

1. A `Match` statement is exhaustive. An `If` with no `else` has an empty `els` block.
2. `Labeled` exists only in made code. A source label stands on the loop that it names (`label: Some(..)`).
3. A statement **completes** when execution can reach the point after it. These statements do not complete: `Return`, `Break`, `Continue`, `FailTest` and `Unreachable`; a `Let`, `Assign`, `Expr` or `Drop` whose value has the type `never`; an `If` or a `NativeIf` whose two branches do not complete; a `Match` none of whose arms completes; a `While` whose condition is the literal `true` and that no `break` leaves; a `Labeled` whose body does not complete and that no `break` leaves; a `Scope` whose block does not complete. Every other statement completes. A block completes when all its statements complete. An expression whose operand never completes, such as `number(trap("")) + 1`, has a value of its own type in the IR: lowering binds the `never` value to a temporary of that type. When lowering makes such a temporary, or a condition, a subject or a call without a result with such an operand, it leaves out the statements that no execution reaches, for every target. `legalize` uses this to leave out a `break` that no execution reaches, to leave out code after `never` (section 11.4, row 21), and to move the statements after a `NativeIf` with one branch that does not complete into the other branch (row 21, rule 4; section 10.3, point 4).

### 4.8 Expressions

```rust
// canoa_ir
pub struct Expr { pub kind: ExprKind, pub ty: TypeId, pub origin: Origin }

pub enum ExprKind {
    Lit(Lit),
    /// The only read of a place. `how` is the context and the store decision.
    Use { place: Place, how: Use },
    Call(Box<Call>),
    Unary { op: UnOp, operand: Box<Expr>, mark: OpMark, scratch: Scratch },
    Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr>, mark: OpMark, scratch: Scratch },
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// `a ?? b`: `b` runs only when `a` is `null`.
    Coalesce(Box<Expr>, Box<Expr>),
    Cond { cond: Box<Expr>, then: Box<Expr>, els: Box<Expr> },
    /// `value is .Variant` (SYN6).
    Is { operand: Box<Expr>, variant: u32 },
    /// `x!` on a value that is not a place; `proved` when a narrowing fact holds.
    Unwrap { operand: Box<Expr>, proved: bool },
    /// Fields in the order of evaluation (section 10.2, record literals).
    Record { ty: TypeId, fields: Vec<FieldInit> },
    Variant { ty: TypeId, variant: u32, payload: Vec<Expr> },
    Array(Vec<ArrayPart>),
    Tuple(Vec<Expr>),
    Range(RangeExpr),
    Lambda(Lambda),
    /// A named function used as a value with its exact type.
    FnRef { item: ItemRef, type_args: Vec<TypeId> },
    Match { subject: Box<Expr>, arms: Vec<ValueArm>, consumed: bool },
    Template(Box<Template>),
    Chain(Chain),
    /// `try e` (ERR1); a conversion of the error is already part of `e` (section 10.2).
    Try(Box<Expr>),
    /// `return`, `break` or `continue` as the right side of `??`. Type `never`.
    Exit(Exit),
    Await(Box<Expr>),
    Spawn(Box<Call>),
    /// Kotlin `CnLongList.of(x)` (TGT5); the other printers print `x`.
    ListOf(Box<Expr>),
    /// An operation on a foreign value (FFI5a). Only in an IR for TypeScript.
    Foreign(Box<ForeignOp>),
    /// A foreign value where a Canoa type is written (FFI5a, point 3).
    ToCanoa {
        operand: Box<Expr>,
        optional: bool,
        /// The `FromForeign` item of the conversion; `None` for the rows of `cn_known`.
        from: Option<ItemId>,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub enum Lit { Null, Bool(bool), Int(i64), Float(f64), Char(char), Str(Box<str>), Big(i128) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnOp { Neg, Not, BitNot }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp { Add, Sub, Mul, Div, Rem, Pow, Eq, Ne, Lt, Le, Gt, Ge, BitAnd, BitOr, BitXor, Shl, Shr }

/// The marks of an operation (NUM1; section 6.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OpMark {
    pub proof: Proof,
    pub zero_test: bool,
    pub non_negative: bool,
    /// A `+` or `*` on `int` in index position (NUM1; section 6.4, point 2).
    pub in_index: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Proof { NoCheck, In32, In53, Index, Checked }

/// The scratch locals of one form (section 9.4). Every field is `None` after step 5; `legalize` sets them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Scratch {
    /// `cn_t` (or `cn_b`) of the TypeScript tables: the result of a checked form.
    pub t: ScratchLocal,
    /// `cn_p` of the TypeScript tables: the exact product of a checked `*`.
    pub p: ScratchLocal,
    /// `cn_x` and `cn_y`: the number operands of a TypeScript form that reads an operand twice.
    pub x: ScratchLocal,
    pub y: ScratchLocal,
    /// The buffer `cn_s` of a Rust template value.
    pub s: ScratchLocal,
    /// The index of a loop over code points or of a join into a buffer.
    pub i: ScratchLocal,
}

/// An `Option<LocalId>` in four bytes.
pub struct ScratchLocal(/* private */);

pub struct Call {
    pub callee: Callee,
    pub type_args: Vec<TypeId>,
    /// The receiver of a method is argument 0.
    pub args: Vec<Arg>,
    /// For a call with `IntrinsicInfo::view_result`, whose result is a view of a place (VAL4): the context and the
    /// store decision of that view, as `how` of a `Use` (section 4.9). `Read` for every other call.
    pub how: Use,
    /// The derived functions and list factories of the type arguments, in the order of FFI9 (TYP13; section 8.5, rule 4).
    pub hidden: Vec<HiddenArg>,
    /// The call stands in an append position and uses the append form (STR4).
    pub append: bool,
    /// The consuming form of a prelude method (VAL4, C-9).
    pub consuming: bool,
    /// The marks of an intrinsic with a check of NUM1: `int.div`, `%` of `math`, a conversion (section 6.4).
    pub mark: OpMark,
    /// `fitTest` of a conversion (NUM1).
    pub fit_test: bool,
    pub scratch: Scratch,
    /// The TypeScript path of a call of `json.encode` or `Response.json` (section 8.3.4); `NotEncode` for every
    /// other call. Set by lowering.
    pub ts_json: TsJson,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TsJson { NotEncode, Stringify, Text, Value }

pub enum Callee {
    Fn(ItemRef),
    Intrinsic(Intrinsic),
    /// An operation that only the compiler writes (section 7.4).
    Rt(RtOp),
    /// A derived function of a type parameter of the enclosing function (TYP13).
    Hidden { kind: DerivedKind, param: u32 },
    /// A call of a function value.
    Value(Box<Expr>),
}

/// An item of this file, or an item of another module by its entry in `FileIr::others`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemRef { Own(ItemId), Other(OtherId) }

pub enum Arg {
    Value(Expr),
    /// An `&` argument or a `&self` receiver: the place is not read here (VAL12, point 4).
    Mut(Place, MutPass),
    /// A parameter that the call leaves out (SYN11). `func` is the hidden function of its default,
    /// `ty` the type of the parameter. `legalize` drops it or replaces it (section 11.4, row 8).
    Default { param: u32, func: ItemRef, ty: TypeId },
}

/// How an `&` access of a place runs (`language/values-and-ownership.md`, section 4.6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MutPass {
    /// The callee or the loop changes the place itself.
    InPlace,
    /// Copy in, copy out: the access works on a copy, and the copy is stored back after it.
    CopyInOut,
}

/// `item` names the derived item of a concrete type. It is `None` for a type parameter of the caller
/// (its own hidden parameter is passed on), for a list factory, and for a type whose function is in
/// the runtime: a type with no derived item (a primitive type) and a type of section 8.1, rule 4.
/// `hidden` holds the hidden arguments of the function that `item` or the runtime names (section 8.5, rule 4).
pub struct HiddenArg { pub kind: HiddenKind, pub of: TypeId, pub item: Option<ItemRef>, pub hidden: Vec<HiddenArg> }

pub struct FieldInit { pub field: u32, pub value: Expr, pub from: FieldFrom }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldFrom { Written, Default, Absent, Spread }

pub enum ArrayPart { Elem(Expr), Spread(Expr) }

pub struct RangeExpr {
    pub from: Box<Expr>,
    pub to: Box<Expr>,
    pub closed: bool,
    /// `.reversed()` and `.step(n)` in the order written (SYN7).
    pub ops: Vec<RangeOp>,
}

pub enum RangeOp { Reversed, Step(Expr) }

pub struct Lambda {
    pub params: Vec<LocalId>,
    /// Trailing parameters of the expected type that the lambda leaves out (TYP6).
    pub ignored: Vec<TypeId>,
    pub result: TypeId,
    pub is_async: bool,
    pub class: LambdaClass,
    /// The wrap of TYP6, the wrap of a function value given to foreign code, or an adapter of VAL5 and TYP13
    /// (section 10.2.8).
    /// For the call class of MOD7 it stands for the function value that its body calls.
    pub wrap: bool,
    pub repr: LambdaRepr,
    pub captures: Vec<Capture>,
    /// The body writes a capture (Rust `FnMut`).
    pub changes_captures: bool,
    pub body: Block,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LambdaClass { Direct, Value }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LambdaRepr { Borrowing, Keeping }

pub struct Capture { pub local: LocalId, pub mode: CaptureMode }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaptureMode { Ref, MutRef, Cell, Store(StoreMark) }

pub struct ValueArm { pub pattern: Pattern, pub guard: Option<Expr>, pub value: ArmValue }

pub enum ArmValue {
    Expr(Expr),
    /// A block arm of a `match` value: it leaves (`return`, `break`, `continue`, a trap).
    Leave(Block),
}

pub struct Template {
    pub parts: Vec<TemplatePart>,
    /// The template stands in an append position (STR4).
    pub append: bool,
    pub scratch: Scratch,
}

pub enum TemplatePart { Text(Box<str>), Hole(Expr) }

pub struct Chain {
    pub source: Box<Expr>,
    /// The source is a temporary or dead after the node: the elements move (VAL4).
    pub consuming: bool,
    pub steps: Vec<ChainStep>,
    pub end: ChainEnd,
}

pub enum ChainStep { Filter(Lambda), Map(Lambda), FlatMap(Lambda), Entries }

pub enum ChainEnd {
    /// The chain builds an array.
    Collect,
    /// A reducer of STD1; `args` are its arguments after the receiver.
    Reduce { key: Intrinsic, args: Vec<Arg> },
    /// The chain is the collection of a `for`: no array is built.
    Iterate,
}

pub enum Exit { Return(Option<Box<Expr>>), Break(Option<LabelId>), Continue(Option<LabelId>) }

pub enum ForeignOp {
    Member { object: Box<Expr>, name: Box<str>, optional: bool },
    Index { object: Box<Expr>, index: Box<Expr> },
    Call { callee: Box<Expr>, args: Vec<Expr> },
    New { class: Box<Expr>, args: Vec<Expr> },
    As { operand: Box<Expr>, name: Box<str> },
    Assign { target: Box<Expr>, value: Box<Expr> },
    Object(Vec<(Box<str>, Expr)>),
    Array(Vec<Expr>),
    /// A name of a `ts:` import, by its name in Canoa. A name from `ts:global` is never renamed (FFI4),
    /// so here it holds the native name, which is also its Canoa name.
    Name(Name),
}
```

The order of evaluation of each expression (VAL12, points 1, 3, 4 and 5):

| Expression | Order |
| --- | --- |
| `Lit`, `FnRef` | nothing |
| `Use` | the read of the place (section 4.9) |
| `Call` | the callee of `Callee::Value`; the arguments in order: a `Value` argument is evaluated, a `Mut` argument evaluates the index and key expressions of its place in step order, a `Default` argument is evaluated after every written argument; then the access of each `Mut` place starts with its checks, in argument order; then the call. `hidden` evaluates nothing |
| `Unary`, `Binary` | the operands from left to right, then the operation with its checks |
| `And`, `Or` | the left side; the right side only when it decides the value |
| `Coalesce` | the left side; the right side only when the left side is `null` |
| `Cond` | the condition, then one branch |
| `Is` | the operand, then the test |
| `Unwrap` | the operand, then the test (none when `proved`) |
| `Record` | the values of `fields` in vector order |
| `Variant`, `Tuple` | the parts in order |
| `Array` | the parts in order; a `Spread` evaluates its array, then stores each element |
| `Range` | `from`, `to`, then the operand of each `Step` in `ops` order |
| `Lambda` | the function value is made; each capture with a `Store` mode is stored, in capture order; the body does not run |
| `Match` | as the `Match` statement; its value is the value of the chosen arm |
| `Template` | the holes from left to right |
| `Chain` | the source, one time; then the steps and the end (section 10.2, chain nodes) |
| `Try` | the operand; on `.Err` the nearest function or lambda returns the error (ERR1) |
| `Exit` | the value of a `return`, then the exit |
| `Await` | the operand, then the wait |
| `Spawn` | the callee and the arguments of the call; the body starts later (ASY5) |
| `ListOf`, `ToCanoa` | the operand |
| `Foreign` | the operands from left to right, as written (FFI5a) |

Rules:

1. `Is` and `Unwrap` narrow. Inside the branch that a test proves, a payload field of the narrowed value is a `Payload` step, and the non-null value is an `Unwrap` step with `proved` (TYP3, TYP9).
2. `Exit` stands only as the right side of `Coalesce` (ERR1). `Try` and `Exit` leave the nearest enclosing function or lambda.
3. A `Template` part list never holds two `Text` parts in a row, and never an empty `Text`.
4. Step 3 accepts a foreign value only in code that exists for TypeScript alone (FFI4, FFI5a). Such code has its own branch list, so an IR that holds `Foreign` or `ToCanoa` is printed only by TypeScript. The validator checks this after `legalize` (section 13, V9).
5. `ListOf` is printed `CnLongList.of(x)` (or the list class of the element type) by the Kotlin printer, and `x` by the others (TGT5). It converts only a list stored at the top of a place of a list class: a list inside another type (`int[][]`, `Box<int[]>`, `int[]?`) stays `MutableList<T'>` and takes no `ListOf` (conflict C15, answer (c); `../targets/kotlin.md`, section 15.4).

### 4.9 Places and uses

```rust
// canoa_ir
pub struct Place { pub root: Root, pub steps: Vec<Step> }

pub enum Root { Local(LocalId), State(ItemRef) }

pub enum Step {
    Field(u32),
    /// An element of a tuple.
    Elem(u32),
    /// A payload field; legal only where the value is narrowed to the variant (TYP3).
    Payload { variant: u32, field: u32 },
    Index { index: Box<Expr>, check: IndexCheck },
    /// `m.get(k)!` as a place that can change (TYP5); traps `null value` for an absent key.
    Entry { key: Box<Expr> },
    /// `x!`: traps `null value` unless `proved`.
    Unwrap { proved: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct IndexCheck {
    /// The element type is optional or a type parameter: TypeScript tests the length (ERR4).
    pub elem_may_be_null: bool,
    /// The same index of the same list passed its check just before (section 11.3, step 21).
    pub passed: bool,
}

/// The context of a read and the decision of a store (section 6.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use { Read, Store(StoreMark) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StoreMark {
    /// A value of a plain type (values-and-ownership.md, section 3.1): no mark.
    Plain,
    Move,
    Alias,
    /// A second reference to a handle (a function value, a `Task`, a foreign type): not a copy.
    Share,
    Copy(CopyReason),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyReason {
    /// The copy that lowering writes; only `--ownership=off` keeps it (section 6.2). With `--ownership=off`
    /// the copy that `legalize` makes for copy in, copy out has it too (section 11.4, row 17).
    Unproved,
    UsedLater,
    CannotMove,
    ChangesWhileViewed,
    ParamStored,
    SharedAcrossCall,
    CopyInOut,
    Capture,
    FrozenCapture,
    SwiftPayload,
    Boundary,
}

pub struct CopySite {
    pub origin: Origin,
    pub ty: TypeId,
    pub reason: CopyReason,
    /// The `<what>` of `language/values-and-ownership.md`, section 11.1 (`one Item`, `a list of T`,
    /// `each element: T`), written by the writer of the entry (section 6.2, point 7).
    pub what: Box<str>,
    pub in_loop: bool,
    /// The targets where the copy exists (all, or the one target of its reason).
    pub targets: TargetSet,
}
```

A **read of a place** evaluates the root, then each step in order. A `Field`, `Elem` or `Payload` step evaluates nothing and cannot trap. An `Index` step evaluates its index and then tests it against the length (ERR4). An `Entry` step evaluates its key and then tests that the key is present (TYP5). An `Entry` step stands only in a place that changes; its key is a literal or a local. Lowering writes `let e = m.get(k)`, the change of `e` and `m.set(k, e)` instead where the change calls code of the program that could name the map (a top-level `let`, a shared variable), where it gives the entry a whole new value, and in the head of an `&` loop. An `Unwrap` step tests that the value is not `null`, unless it is `proved`. The first use of a lazy cell, a read or a write, runs its initializer first (VAL8).

A place of an assignment, or of an `&` argument, evaluates all its index and key expressions first, and tests its steps later (section 4.7, `Assign`; section 4.8, `Call`).

`Use` is the only node that reads a place. `how` is `Read` where the context reads or views the value: an operand, a read-only argument, a receiver, a subject, a condition. `how` is `Store` where the context stores the value (VAL4): a binding, an assignment, a field or element of a literal, an owned argument, `return`, a spread, a capture with a `Store` mode, a value given to foreign code.

A call with `view_result` (`at`, `first`, `last`, `find`, `map.get`, `trim`) gives a view of a place of its receiver (`../language/values-and-ownership.md`, section 4.1). Its `Call::how` follows the rules of `how` of a `Use`, in this section and in section 6.2, where the call is the value of its context: alone, under `!`, or as a result operand of a conditional (VAL4).

### 4.10 Patterns

```rust
// canoa_ir
pub struct Arm { pub pattern: Pattern, pub guard: Option<Expr>, pub body: Block }

pub enum Pattern {
    Wild,
    Bind { local: LocalId, mark: BindMark },
    Lit(Lit),
    Null,
    /// `.V` (any payload) when `payload` is `None`; `.V(p, ...)` otherwise.
    Variant { variant: u32, payload: Option<Vec<Pattern>> },
    Tuple(Vec<Pattern>),
    Record(Vec<(u32, Pattern)>),
    Or(Vec<Pattern>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BindMark { View, Moved, Copied(CopyReason) }
```

The patterns are those of SYN6. A pattern test has no effect and cannot trap. The test of a nested pattern runs its sub-patterns from left to right, depth first.

A pattern is **flat** when it is one of these:

1. `_`, a binding, a literal, or `null`;
2. `.V`, or `.V(p1, ..., pn)` where each `pi` is `_` or a binding;
3. a tuple or record pattern whose parts are `_` or bindings;
4. `p | q | ...` where each alternative is a literal, `null`, or `.V` with no payload pattern.

Every other pattern is **nested**. Rows 3 and 9 of the capability table use these terms (section 11.1).

### 4.11 Types

```rust
// canoa_ir
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    Void,
    Never,
    Bool,
    Int,
    Float,
    Fixed(Fixed),
    Char,
    String,
    Bytes,
    TextWriter,
    Optional(TypeId),
    Array(TypeId),
    Map(TypeId, TypeId),
    Set(TypeId),
    Tuple(Vec<TypeId>),
    Shape { shape: ShapeId, args: Vec<TypeId> },
    Named { decl: DeclId, args: Vec<TypeId> },
    Fn(FnType),
    Task(TypeId),
    Range,
    /// The JSON writer and reader of the runtime; only derived items name them (section 8.3.4).
    JsonWriter,
    JsonReader,
    /// A type parameter of the enclosing declaration, by position.
    Param(u32),
    /// A value of a `ts:` import (FFI5a).
    ForeignValue,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fixed { I8, I16, I32, I64, U8, U16, U32, U64, F32 }

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FnType {
    pub params: Vec<TypeId>,
    pub result: TypeId,
    pub is_async: bool,
    /// Kept: Swift `@escaping @MainActor`, Rust `Rc<dyn Fn>`. Not kept: a plain function type.
    pub kept: bool,
}
```

Rules:

1. `Int` is `int` and `Float` is `float` (NUM1, NUM2). `Fixed` holds the fixed-width types of NUM3.
2. `Optional(t)` never holds an optional `t` (TYP4). In an item that lowering makes from a source body, an expression whose value is used never has the type `Optional(Param(i))` when the type parameter `i` can be bound to an optional type (TYP4; `../language/types-and-checking.md`, sections 4.6 and 10.4). Only an expression whose value is dropped can have that type, and no printer reads a dropped value. A derived JSON reader is the one other place: the local `vi` of a field whose type is a type parameter has the type `Optional(Param(i))` (section 8.3.4). The reader stores a value of `Param(i)` in it, never compares it with `null`, and reads it only with the proved unwrap of step 5. So no printer writes a flatten in generic code. In an item that lowering makes from a source body, no `Coalesce` has a left operand of the type `Param(i)`, no `Unwrap` has an operand of that type, no `Step::Unwrap` stands on a place of that type, no `Binary(Eq)` or `Binary(Ne)` compares a value of that type with the literal `null`, and no `Pattern::Null` has that matched type. When `i` can be bound to an optional type, each such test is an error of the checker (`../language/types-and-checking.md`, section 4.6, point 7). When `i` cannot be bound to an optional type, a test with `==` or `!=` is the error `never-null`, the pattern `null` is the error `pattern-type`, `??=` is the error `never-null` too (`../language/types-and-checking.md`, section 7.4; lead decision L10), and lowering writes a redundant `??` or `!` as its operand (section 10.3, item 1). On TypeScript a parameter of the type `Param(i)` has no native default (section 11.4, row 8). So no printer writes a test of `null` on a value of a type parameter, except the `IsNull` of a derived JSON writer (section 8.3.4; TYP4).
3. `Shape` is an inline record type: the field names are in `FileIr::shapes`, and `args` holds the field types in the order of the fields. PRJ7 declares one generic type for each shape.
4. An alias (TYP11) is replaced by its target. No `Type` is an alias.
5. `FnType::kept` is true for the type of a kept parameter and for a function type that is stored, returned or bound to a name (ASY3, VAL7). Step 5 sets it.
6. `ForeignValue` exists only in an IR that only TypeScript prints (section 4.8, rule 4).

## 5. The text form

The text form shows an IR as text. One function writes it: `canoa_ir::dump(ir: &FileIr) -> String`. The unit tests of `canoa_lower` compare it with inline snapshots (`expect-test`, TEST2), and this chapter uses it in its samples. Nothing parses it, and no command of 0.1 prints it (CD-ir-4).

**Layout.**

1. Items follow each other with one empty line between two items.
2. A block indents its statements by two spaces.
3. A statement stands on one line, unless it holds a block. A statement with `split` ends with `#split`.
4. `//` starts a comment that runs to the end of the line.

**Names.** A user name is written as the source writes it. A temporary or a scratch local is `cn_<prefix><n>`, for example `cn_t1`, `cn_b2`, `cn_s3`, `cn_i4`, `cn_w5`. A made label is `cn_l<n>`. A made name has the canonical spelling of section 12.5. A name of another module is `<module>::<name>`.

**Types** use the Canoa syntax: `int`, `string?`, `Entry[]`, `Map<string, int>`, `[int, string]` for a tuple, `(int) => int`, `Task<int>`, `Range`. A type parameter is written by its name. A foreign value is `foreign`.

**Marks.** A mark is written after its node as `#` and one word, for example `a + b #In32` or `xs[i #len]`. A mark is left out when it has its default value. The defaults are: `Read` and `Store(Plain)` for a use and for `Call::how`, `Plain` for a local, `false` for every bit, `View` for a loop, `InPlace` for an `&` access, `Nonisolated`, `Private`, `NotEncode` for `Call::ts_json`, and `None` for each scratch local. A proof is written only on an operation that has a check (section 6.4), and only when it is not `Checked`.

The marks of a local stand after its type where the local is declared: `#cell`, `#stack-cell`, `#builder`, `#unused`, `#counter32`, `#counter64`. Scratch locals are written as `#scratch(<role>: <name>, ...)` with the roles `t`, `p`, `x`, `y`, `s` and `i` of `Scratch`, for example `#scratch(t: cn_t1, p: cn_t2)`. An `&` access with copy in, copy out is marked `#copy-in-out`.

**Items.**

| Item | Text |
| --- | --- |
| `Fn` | `[export\|public] fn <name><<type params>>(<params>): <type> [#async] [#MainActor] [#inline] { ... }` |
| a parameter | `<mode> <name>: <type> [<marks>] [= default <func> [#lit <literal>] [#native]]`; the modes are `read`, `owned`, `&`, `&store-back`, `&builder`, `kept`, `called`; `&` stands right before the name (`&n: int`); a rest parameter starts with `...` |
| `Type` | `type <Name> = { <field>: <type>, ... }` or `enum <Name> { <V>(<field>: <type>, ...), ... }`; marks `#indirect` on a field and `#cn-moved` on an enum |
| `Alias` | `alias <Name> = <type>` |
| `State` | `[export\|public] state const\|let <name>: <type> = ` followed by `<expr>` for `Constant`, `lazy { ... }` for `Lazy`, and `part <cell><steps>` for `Part` (`state const low: int = part cn_state_low.0`) |
| `Extern` | `extern fn <name>(<params>): <type> host` or `... inline <target> "<text>"` for each target with a text |
| `ExternType` | `extern type <Name>` |
| `Raw` | `raw <target> "<text>"` |
| `Test` | `test #<index> "<name>" { ... }` |
| `Derived` | `derived <kind> <function head> [#native] { ... }`, with the kinds `copy`, `eq`, `cmp`, `show`, `inner`, `jsonw`, `jsonr` |
| `AppendForm` | `[export] append_form of <fn> fn <name>(<params>) { ... }` |
| `FromForeign` | `from_foreign cn_from<n> -> <type>` |
| `EntryCheck` | `entry_check cn_in<n> <the name of decl>` |
| `NativeIf` | `native_if <cond> { <items> } else { <items> }` |
| `Main` | `main cn_main -> <fn> [#args] [#int] [#async]` |
| a re-export (an entry of `FileIr::reexports`) | `export [type] { <name> } from <module> [#type-only]`: `type` when `is_type` holds, and the mark `#type-only` when the kind is `TypeOnly`; one line for each entry, before the first item |

**Statements.**

| Statement | Text |
| --- | --- |
| `Let` | `const <name>: <type> [<marks>] = <expr>` when `changed` is false; `let ...` when it is true; `let <name>: <type>` with no initializer |
| `Assign` | `<place> = <expr>`, `<place> += <expr>` and the other operators of `AssignOp`; the marks of the operation follow: `n -= k #In32 #scratch(t: cn_t1)` |
| `Expr` | `<expr>` |
| `Drop` | `_ = <expr>` |
| `If` | `if <expr> {` ... `} else {` ... `}`; an empty `else` is left out |
| `While` | `[<label>:] while <expr> { ... }` |
| `ForRange` | `[<label>:] for <counter> in <range> { ... }` |
| `ForEach` | `[<label>:] for <x> of <expr> [#consume\|#mut [#copy-in-out]] [#scratch(...)] { ... }`; `for <k>, <v> of <map>`; `for <i>, <x> of <array> #entries` |
| `Match` | `match <expr> [#consumed] {` then one arm on each line: `<pattern> [if <expr>] => { ... }` |
| `Labeled` | `<label>: { ... }` |
| `Scope` | `scope { ... }` |
| `Return`, `Break`, `Continue` | `return [<expr>]`, `break [<label>]`, `continue [<label>]` |
| `FailTest` | `fail_test(<expr>, line <n>)` |
| `NativeIf` | `native_if <cond> { ... } else { ... }`, with `ios`, `macos`, `linux`, `windows`, `debug`, `!`, `&&`, `\|\|` |
| `Unreachable` | `unreachable` |

**Expressions.**

| Expression | Text |
| --- | --- |
| `Lit` | the Canoa literal; a `float` always holds `.` or an exponent; a `bigint` ends with `n`; a negative value keeps its sign (`-7`, `-0.0`) |
| `Use` | the place; `move <place>`, `alias <place>`, `share <place>`, `copy(<reason>) <place>` for a store; the reasons are the codes of `../language/values-and-ownership.md`, section 11.2 (`used-later`, `cannot-move`, `changes-while-viewed`, `param-stored`, `shared-across-call`, `copy-in-out`, `capture`, `frozen-capture`, `swift-payload`, `boundary`) and `unproved` |
| a place | the root, then each step: `.<field>`, `.<n>` for a tuple element, `.<V>.<field>` for a payload field, `[<expr>]` (`[<expr> #len]` when `elem_may_be_null`, `#passed` when `passed`), `.entry(<expr>)`, `!` (`!#proved`) |
| `Call` | `<fn>(<args>)` for an item; `@<key>(<args>)` for an intrinsic; `$<op>(<args>)` for an operation of the compiler; `<kind>[<T>](<args>)` for a hidden derived function; `call(<expr>)(<args>)` for a function value; type arguments in `<...>` after the callee; hidden arguments after `;`: `f(x; copy: cn_copy_Entry)`; an `&` argument is `&<place>`, followed by `#copy-in-out` when it has that pass; a left-out argument is `default(<func>)`; the marks `#append`, `#consuming`, `#fit`, the marks of `mark`, `#scratch(...)` and `#ts-json(<path>)` after the call; a call whose `how` is `Store(..)` starts with its store mark, as a `Use` does: `alias @array.at(items, 0)`, `copy(param-stored) @array.at(items, 0)` |
| `Unary`, `Binary` | the Canoa operator, with the marks after the node: `a * b #In32 #non-negative #scratch(t: cn_t1)`; `in_index` is `#in-index` when it is true |
| `And`, `Or`, `Coalesce`, `Cond` | `a && b`, `a \|\| b`, `a ?? b`, `c ? a : b` |
| `Is`, `Unwrap` | `<expr> is .<V>`; `(<expr>)!`, `(<expr>)!#proved` |
| `Record` | `<Type> { <field>: <expr>, ... }` in vector order; a field from a default is marked `#default`, an absent one `#absent`, one from a spread `#spread` |
| `Variant` | `<Type>.<V>(<exprs>)` or `<Type>.<V>` |
| `Array`, `Tuple` | `[a, ...b]`, `tuple(a, b)` |
| `Range` | the Canoa range: `a..<b`, `a..=b`, with `.reversed()` and `.step(<expr>)` |
| `Lambda` | `lambda #direct\|#value [#wrap] #borrowing\|#keeping (<params>): <type> captures(<captures>) { ... }`; `#wrap` follows the class when `wrap` is set; a capture is `<name>` (`Ref`), `&<name>` (`MutRef`), `<name> #cell`, or a store `move <name>`, `share <name>` or `copy(<reason>) <name>`; a left-out parameter adds `ignored(<types>)` |
| `FnRef` | `fnref <fn>` |
| `Match` | `match <expr> [#consumed] { <pattern> => <expr>, <pattern> => leave { ... } }` |
| `Template` | a template literal with `${<expr>}`, then `#append` and `#scratch(...)` when they are set |
| `Chain` | `chain(<expr> [#consuming])`, then `.filter(<lambda>)`, `.map(<lambda>)`, `.flatMap(<lambda>)`, `.entries()`, then `.collect()`, `.reduce(@<key>, <args>)` or `.iterate()` |
| `Try`, `Exit`, `Await`, `Spawn` | `try <expr>`, `return <expr>`, `break <label>`, `continue`, `await <expr>`, `spawn <call>` |
| `ListOf`, `ToCanoa` | `list_of(<expr>)`, `to_canoa(<expr>)`, `to_canoa?(<expr>)` for an optional position |
| `Foreign` | `foreign(<the TypeScript text with the operands in place>)` |

Parentheses stand where the Canoa precedence (SYN8) needs them.

## 6. Marks

### 6.1 The table of marks

The IR carries every mark that a printer needs (TGT7). Each mark has one writer. A later sub-step never changes a mark of an earlier one, except where this table says so.

| Mark | Fields | Set by | Decisions |
| --- | --- | --- | --- |
| store decisions with the reason | `Use::Store`, `Call::how`, `CaptureMode::Store`, `BindMark::Copied`, `FileIr::copies` | lowering writes the plain form (section 6.2) and the entries of `FileIr::copies` for the `Boundary` and `SwiftPayload` copies; the ownership pass decides `Move`, `Alias`, `Share` or `Copy(reason)` and adds the other entries (section 6.2, point 3) | VAL3, VAL4, VAL9 |
| views | `Use::Read`, `StoreMark::Alias`, `BindMark::View`, `LoopKind::View`, `ParamMode::Read` | lowering; the ownership pass | VAL4, VAL5 |
| `consumed` and consuming forms | `Match::consumed`, `BindMark::Moved`, `Call::consuming`, `Chain::consuming`, `LoopKind::Consume` | lowering writes the plain form (section 6.2, point 1); the ownership pass | VAL4, C-9, TGT4 |
| `frozen` | `CopyReason::FrozenCapture` on a capture | the ownership pass | VAL7 |
| cells | `LocalRepr::Cell`, `LocalRepr::StackCell`, `ItemKind::State` with `StateInit` | the ownership pass; lowering for module state | VAL7, VAL8, TGT3 |
| copy in, copy out | `MutPass` of `Arg::Mut` and `LoopKind::Mut`; the `CopySite` of each `&` access that keeps `CopyInOut` and whose place has a type that is neither plain nor a handle; the store mark of the temporary that `legalize` makes | lowering writes `CopyInOut` on each `&` access of a shared root; the ownership pass sets `InPlace` where it may, and adds the `CopySite` of each `&` access that keeps `CopyInOut` when the type of its place is neither plain nor a handle, with the reason `CopyInOut` (section 6.2, point 7); `legalize` expands `CopyInOut` and makes the store later (section 11.4, row 17): `Plain` for a plain type and `Share` for a handle, which are not copies and have no `CopySite`; for every other type, `Copy(CopyInOut)` when the pass ran, and `Copy(Unproved)` with no `CopySite` when `options.ownership` is off | VAL3, VAL6, VAL9, TEST1; lead decisions L14 and L15 |
| `split` | `Stmt::split` | lowering | CD-ownership-7, TGT3 |
| parameter modes | `ParamMode` | lowering, from the facts | VAL5, VAL6, VAL7, MOD7 |
| lambdas | `Lambda::class`, `wrap`, `repr`, `captures`, `changes_captures`; `FnType::kept` | lowering writes the class (syntax), `wrap`, `kept` (facts), `changes_captures` and the plain form of `repr` and of the captures (section 6.2); the ownership pass sets `repr` and the capture modes | VAL7, ASY3 |
| chain nodes | `ExprKind::Chain` | lowering | STD1 |
| the TypeScript path of `json.encode` | `Call::ts_json` | lowering, at each call (section 8.3.4) | STD3; lead decision L11 |
| check bits of NUM1 | `OpMark::proof`, `zero_test`, `non_negative`; `Call::fit_test` | the interval analysis | NUM1 |
| index position | `OpMark::in_index` | lowering, from the syntax, before it hoists an index (section 10.2.2) | NUM1 |
| counter types | `Local::counter` | the interval analysis | NUM1 |
| index checks | `IndexCheck::elem_may_be_null` | lowering | ERR4, TGT2 |
| narrowing | `Unwrap::proved`, `Step::Unwrap::proved`, `Step::Payload` | lowering | TYP3, TYP9 |
| append positions | `Call::append`, `Template::append`, `ItemKind::AppendForm` | lowering (text marks); `legalize` clears them on TypeScript | STR4 |
| builders | `LocalRepr::Builder` | lowering; `legalize` sets `Plain` on TypeScript (row 19), and `Builder` on the writer of a Swift template value (row 18) and on a Kotlin `&string` parameter (row 7) | STR4, VAL6 |
| indirect fields | `FieldDecl::indirect` | step 2; lowering copies it | VAL10, MOD8 |
| the hidden case `cnMoved` | `DeclKind::Enum::swift_moved_case` | lowering of the declaring module | TGT4, TYP3 |
| `native_if` | `ItemKind::NativeIf`, `StmtKind::NativeIf` | lowering | FFI4 |
| Swift isolation | `Func::isolation`, `ExternFn::isolation` | lowering, from the facts | ASY3 |
| Kotlin `inline` | `Func::kotlin_inline` | lowering | TGT5 |
| recursion | `Func::recursive`, also in the heads of `FileIr::others` | lowering, from the facts | MOD7, TGT3, TGT5 |
| native derives | `TypeDecl::native`, `Derived::native`, `native` of `OtherKind::Derived` | `legalize` | TGT7, row 12 |
| `&` representation | `ParamMode::Mut::repr`, also in the heads of `FileIr::others` | `legalize` | VAL6, TGT7 row 7 |
| the heads of other modules | `FileIr::others` | lowering, from `Signatures` and the facts (section 4.2, rule 6) | MOD7, TGT7 |
| native defaults | `ParamDefault::native` | `legalize` | SYN11, TGT7 row 8 |
| scratch locals | `Scratch` of `Unary`, `Binary`, `Call`, `Assign`, `ForEach` and `Template` | `legalize` | NUM1, STR4, CD-numtext-33 |
| unused locals and immutable spelling | `Local::unused`, `Local::changed` | lowering (section 10.3) | TEST3 |

### 6.2 Store decisions and copy reasons

1. Lowering writes the **plain form** of `../language/values-and-ownership.md`, sections 4.6 and 9.2:
   - a store of a plain value is `Store(Plain)`, a store of a handle is `Store(Share)`, and every other store is `Store(Copy(Unproved))`; a store whose source is a call with `view_result` writes this mark into `Call::how`;
   - a read-only argument, a read-only receiver, the callee of a call of a function value and an operand view at a copy site of that chapter is a `Use` with `Store(Copy(Unproved))` in a read context (rule 4), or `Store(Share)` for a handle; a temporary and a plain value stay `Read`;
   - an `&` argument, a `&self` receiver and a `for (&x of P)` have `MutPass::CopyInOut` when the root of the place is a shared root, and `InPlace` otherwise;
   - a `for (const x of P)` is `Consume` when `P` is a temporary, and iterates a snapshot (rule 4) at the other copy sites;
   - a pattern binding is `Copied(Unproved)`, and `Moved` when the subject is a temporary;
   - a `match` is not `consumed`, and no call of a prelude method and no chain node is consuming;
   - a direct lambda is `Borrowing`, and every lambda value is `Keeping`; a capture of a `Keeping` lambda is `Cell` for a cell, `Store(Share)` for a handle, `Store(Plain)` for a plain value and `Store(Copy(Unproved))` otherwise; a capture of a `Borrowing` lambda is `Ref`, or `MutRef` when the body writes it;
   - every local shared variable has `repr` `Cell`, and no local is a `StackCell`.

   "Copy" is always correct (VAL3).
2. The ownership pass replaces each `Copy(Unproved)` with `Move`, `Alias` or `Copy(reason)`, by VAL4 and `../language/values-and-ownership.md`, and sets the other marks of its section 9.2. It reports no error. The pass also replaces the plain-form `Store(Share)` of a handle with `Move` where step 6 of `decideStore` gives `move` (VAL3, VAL4; lead decision L16).
3. With `options.ownership` off, the pass does not run, and the plain form stays (TEST1). The reason `Unproved` exists only then (CD-ir-5). Lowering writes the `CopySite` of each copy that follows from the types and the declarations alone: each `Boundary` copy (the `ToCanoa` and `ListOf` nodes) and each `SwiftPayload` copy (point 8). The ownership pass adds the `CopySite` of each copy that it decides. With `options.ownership` off, `FileIr::copies` holds only the entries that lowering wrote (VAL9, TEST1; lead decision L13).
4. A `Use` with `Store(Copy(reason))` in a read context (a read-only argument, a receiver, an operand, a hole of a template) is the `copy-before` of `../language/values-and-ownership.md`, section 9.11: the value is copied, and the callee or the operator reads the copy. A `for` whose collection is such a `Use` iterates a snapshot; its loop kind is `Consume`. A `Use` with `Store(Share)` in a read context (a read-only argument, a read-only receiver or the callee of a call of a function value, of a handle type) is the `share` of that section: a second reference taken before the later arguments, which is not a copy (CD-ownership-37).
5. A copy of a shared heap value stays a copy in the IR on every target, because Rust needs `.clone()` of a `String` and the count of copies is equal on four targets (VAL9). The printer spells each copy by the class of its type in `FileIr::classes` and, on TypeScript and Kotlin, with the copy function of `FileIr::copy_fns` (section 12.4; `../language/values-and-ownership.md`, section 3.2). `legalize` rewrites no copy (TGT7, row 11).
6. The reasons map to the closed list of VAL9; the text form writes the codes of `../language/values-and-ownership.md`, section 11.2:

| `CopyReason` | VAL9 |
| --- | --- |
| `UsedLater` | the source is used later |
| `CannotMove` | the source cannot move |
| `ChangesWhileViewed` | the source can change while the view lives |
| `ParamStored` | a read-only parameter, or a part of it, is stored |
| `SharedAcrossCall` | a shared variable across a call or an `await` |
| `CopyInOut` | copy in, copy out |
| `Capture` | a capture |
| `FrozenCapture` | a `frozen` capture |
| `SwiftPayload` | on Swift only, a payload change in place of a `public` enum |
| `Boundary` | a foreign value becomes a Canoa record, array, map or set; on Kotlin only, a list from generic or native code, or from inside another type, is stored into a primitive list class; on Rust only, an argument for a type parameter is a new value: the whole value of a text or a list of which only a view stands there, or a new optional with the value in it (point 7) |

7. `FileIr::copies` holds one `CopySite` for each copy with a reason other than `Unproved`. Each entry holds its `<what>`, by the first row of `../language/values-and-ownership.md`, section 11.1, that holds. Lowering writes the entries with the reasons `Boundary` and `SwiftPayload`, and the ownership pass adds the entries with the other reasons (point 3). After the marks are set the pass also writes a `Boundary` entry with the target Rust for each argument that Rust copies for a type parameter (CD-ownership-46); it has no node of its own, and `in_loop` says whether each round of a loop runs it. It writes a `ChangesWhileViewed` entry with the target Rust for each local with `LocalRepr::Copied`, in the same way (CD-ownership-49), and a `CopyInOut` entry with the target Swift for each value that row 27 copies (section 11.4, CD-ir-56). A `Boundary` or `SwiftPayload` entry gives no W2 (`../language/values-and-ownership.md`, section 10.2). Among the entries with the other reasons, the pass adds the `CopySite` of each `&` access that keeps `CopyInOut` when the type of its place is neither plain nor a handle, with the reason `CopyInOut` and the origin of the access (the source of the copy in `../language/values-and-ownership.md`, section 11.1). `legalize` makes the copy of such an access later, as a `Copy` store (section 11.4, row 17). For an `&` access that keeps `CopyInOut` and whose place has a plain type, `legalize` stores `Plain`, and for a handle it stores `Share`. Neither store is a copy, and `../language/values-and-ownership.md`, sections 3.1 and 11.1, lists no such store, so the pass adds no `CopySite` for such an access (VAL3, VAL9; lead decision L15). W1 reads the mark `CopyInOut` and not `FileIr::copies`, so it still reports a lost write at such an access (`../language/values-and-ownership.md`, section 10.1). With `options.ownership` off, the copy that `legalize` makes for an `&` access with `CopyInOut` has the reason `Unproved`, because the pass did not decide the access, and the access has no `CopySite` (point 3; lead decision L14). `targets` is the target of the reason for `SwiftPayload` ({Swift}) and for `Boundary` on a list ({Kotlin}), on a foreign value ({TypeScript}) or on an argument of a generic function ({Rust}), is {Rust} for a local with `LocalRepr::Copied`, is {Swift} for a value of row 27, and is every target otherwise. `in_loop` is true inside the body of a `for` or a `while`, in the condition of a `while`, and inside the body of a direct lambda of an array, map or set method. It is false inside a direct lambda of `Result.map` or `Result.mapErr`, which runs at most one time (W2 of VAL9 and VAL13; `../language/values-and-ownership.md`, section 10.2, CD-ownership-25).
8. A `SwiftPayload` copy has no node of its own. The Swift printer prints a payload change in place (TYP3) in one of three forms, by the declaration of the enum in `FileIr::decls` (TGT4; lead decision L12):
   - `swift_moved_case` is true: "bind, empty the place with `cnMoved`, change, store back";
   - the enum is not `public` and has a variant without payload: "bind, empty the place with its first variant without payload, in declaration order, change, store back", with no copy (TGT4; lead decision L13);
   - the enum is `public`, so its `swift_moved_case` is false: "copy, change, store back".

   Only the third form copies, with the reason `SwiftPayload`. The `origin` of its `CopySite` (point 7) holds the span of the place of the enum value whose payload changes, the source of the copy in `../language/values-and-ownership.md`, section 11.1.


### 6.3 Views, loops, matches, lambdas and cells

1. A `Use` with `Read` is a view of its place for the life of its context (VAL4). A `Let` whose initializer is `alias <place>` binds a view: Rust prints a reference.
2. `LoopKind::View` binds the loop variable as a view of each element. Its `over` is a place, or the listing of a map or a set that lowering makes for a loop (`MapEntries`, `MapKeys`, `MapValues` or `SetValues` with an `Origin::Made`): the loop then reads the entries in place, and a target that prints the listing gives the same output (`../language/values-and-ownership.md`, section 9.8). `Consume` moves each element into it; the collection is a temporary or dead. `Mut(pass)` is `for (&x of xs)` (VAL6), with the pass of section 6.2.
3. `BindMark::View` binds a view; `Moved` moves the part out of a subject that the match takes over (`consumed`); `Copied` copies the part, with its reason.
4. A `match` with `consumed` takes its subject over (Swift `switch consume x` with `var` bindings, TGT4).
5. `LambdaClass` is syntax: `Direct` only for a lambda written as an argument of a prelude parameter declared `@called` (VAL7, STD1). A wrap that lowering writes as such an argument is `Direct` too (section 10.2.8). `LambdaRepr::Borrowing` is set for a direct lambda, and by the ownership pass for a lambda value written as the argument of a parameter that the facts show is only called, except in the call of a `Spawn`, whose arguments the task stores (VAL7; `../language/values-and-ownership.md`, section 9.4). Such a lambda in a `Spawn` is `Keeping`: Rust stores it in the task as `Rc<dyn Fn>` and passes `&*a` to the `impl FnMut` parameter inside the task (section 12.4, row `FnType::kept`). Every other lambda is `Keeping` too.
6. A capture of a `Borrowing` lambda is `Ref` or `MutRef`. A capture of a `Keeping` lambda is `Cell` for a shared variable (VAL1, VAL7), and a `Store` otherwise: `Plain` for a plain type, `Share` for a handle, `Move` at the last use, `Copy(ParamStored)` when the root of the captured place is a read-only parameter (VAL9), `Copy(Capture)`, or `Copy(FrozenCapture)` by the test of `../language/values-and-ownership.md`, section 9.13. A top-level `let` or `const` is not captured: the lambda names it.
7. A local with `repr` `Cell` is a Rust `Rc<Cell<T>>` or `Rc<RefCell<T>>`; `StackCell` is a Rust `Cell` or `RefCell` for one call (VAL7). Every other printer prints the variable itself.
8. A cell of module state is an item `State` (VAL8). A read of it is a place with `Root::State`.

### 6.4 Number and index marks

1. Each operation on `int` that has a check of NUM1 has an `OpMark` from the interval analysis (NUM1; `../language/numbers-and-text.md`, section 3.4): a `Unary` or `Binary`, the operation of an `Assign` with `op`, and the `mark` of a `Call` of an intrinsic with a check, such as `int.div`. Before that sub-step every mark is `Checked`, with `zero_test` and `non_negative` false. With `options.interval_proof` off, every mark stays `Checked`.
2. `in_index` is true on a `Binary` `+` or `*` on `int` in index position (NUM1; `../language/numbers-and-text.md`, section 3.3.7). Lowering sets it from the syntax before it hoists an index, so a hoisted operation keeps it. It does not depend on `options.interval_proof`. Only an operation with `in_index` can get `Index`. A printer prints a `Checked` operation with `in_index` with the trap `index out of range`.
3. An operation on another type has the mark `NoCheck`, except `zero_test` on a division or remainder of a fixed-width whole number.
4. `Call::fit_test` is the bit `fitTest` of a conversion.
5. `Local::counter` holds the counter mark of a range loop.
6. `IndexCheck::elem_may_be_null` is true when the element type is optional or a type parameter (ERR4, TGT2 `null` rule 5). It chooses the TypeScript test against the length.
7. `Scratch` names the scratch locals that the printed form of a node uses (section 9.4). Only `legalize` sets it.

### 6.5 Text marks

1. A value in an **append position** is a `Template` with `append` (STR4): the right side of `+=` on a builder, the argument of `textwriter.write`, the value that an append form appends. Lowering writes a value there that is not a template as a template with one hole.
2. Inside such a template, a hole that calls a Canoa function that returns `string`, that is not `async` and that is not a function value or an `extern fn` has `Call::append` (STR4). The printer prints the call of the append form.
3. `LocalRepr::Builder` marks a builder (CD-numtext-29).
4. Lowering sets these marks only when `options.append_forms` (points 1 and 2) or `options.builders` (point 3) is on.

### 6.6 Declaration and function marks

1. `Func::isolation` and `ExternFn::isolation` are `MainActor` exactly when ASY3 says so. A function is `MainActor` when it, or a function that it calls (the least fixpoint, MOD7), does one of these things: it reads or writes module state (every top-level `let`, and every top-level `const` that is a lazy cell); it contains `spawn`; it calls an `extern fn` of either form; it calls a function value that is not one of its own only-called parameters; it passes, to a parameter that is only called and whose `FnType` is not `is_async`, a function value whose `FnType` is kept, a `FnRef` of a `MainActor` function, or the wrap of an `extern fn` (section 10.2.8). The function that such a `FnRef` names takes part in the same least fixpoint. The body of a direct or borrowing lambda counts for the function around it. A `public` function with a parameter of function type, the function around inline Swift text and `cn_main` are `MainActor` too. Every other function is `Nonisolated`; the Swift printer writes `nonisolated(nonsending)` for an `async` one. Step 4 computes these facts, and lowering copies the result.
2. `FnType::kept` decides the Swift spelling `@escaping @MainActor (...) -> T` and the Rust spelling `Rc<dyn Fn>` (VAL7, ASY3).
3. `swift_moved_case`, `indirect`, `kotlin_inline` and `recursive`: sections 4.4 and 4.5.

## 7. Intrinsics and operations of the compiler

### 7.1 The enum `Intrinsic`

A prelude or `std` function is an intrinsic: each printer maps it to a native function (STD2). The list of keys is in `../language/prelude-and-std.md` (section 2.3, Appendix A and Appendix B). This chapter gives the enum and the rule for its variant names.

```rust
// canoa_ir
/// One variant for each key of `language/prelude-and-std.md`, in the order of its appendices.
/// Six variants are shown here.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u16)]
pub enum Intrinsic { CorePrint, ArrayPush, ArraySortCmp, MapGet, HttpResponseTextRead, HttpResponseJsonRead }

/// What lowering, the ownership pass and `legalize` know about one key.
pub struct IntrinsicInfo {
    pub key: &'static str,
    /// A method: argument 0 of the call is the receiver.
    pub receiver: bool,
    /// The receiver is `&self`: the call changes it.
    pub changes_receiver: bool,
    pub params: &'static [ParamInfo],
    pub effect: Effect,
    /// The result is a view of the receiver (`@view`, VAL4).
    pub view_result: bool,
    /// The method has a consuming form (`@consuming`, VAL4, C-9).
    pub consuming: bool,
    /// The key has a native append form (CD-prelude-6).
    pub append_native: bool,
    pub chain: ChainRole,
    /// The targets where the key exists (STD4).
    pub targets: TargetSet,
}

/// The marks of a parameter in the prelude text.
pub struct ParamInfo {
    /// `@called`: a parameter of function type that is only called (VAL7).
    pub called: bool,
    /// `@stored`: the whole argument is stored (VAL5).
    pub stored: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    /// No change of a place, no trap, no input from outside.
    Pure,
    /// As `Pure`, but the call may trap.
    MayTrap,
    /// Any other key.
    Effect,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChainRole { None, Combinator, Reducer }

/// One `match` with no `_` arm.
pub fn info(key: Intrinsic) -> &'static IntrinsicInfo { let _ = key; todo!() }
```

Rules:

1. `Intrinsic` has exactly one variant for each key: functions, methods, constants and types (STD2; `../language/prelude-and-std.md`, section 2.3). No variant exists without a key.
2. Every `match` on `Intrinsic` in `canoa_lower` and in the four emitter crates lists every variant and has no `_` arm (STD2). So a new key does not compile until the four printers print it.
3. A key that does not exist on a target (`targets`, STD4) never stands in an IR for that target: step 3 rejects such a use (`../language/prelude-and-std.md`, section 2.4). The validator checks it (section 13, V7).
4. A `const` key with a number literal in the prelude text (`int.MAX`) is lowered to that literal. A `const` key with no initializer (`float.NaN`) is a `Call` of the key with no argument. A `type` key is the key of an opaque declaration (`DeclKind::Opaque`) or of a built-in `Type` (`Map`, `Set`, `Bytes`, `TextWriter`, `Task`, `Range`).

### 7.2 Variant names

The variant name of a key is made in two steps (CD-ir-6):

1. Split the key at each `.`.
2. Write the first character of each part in upper case, keep the other characters, and join the parts with nothing between them.

| Key | Variant |
| --- | --- |
| `core.print` | `CorePrint` |
| `array.sort` | `ArraySort` |
| `array.sort.cmp` | `ArraySortCmp` |
| `map.get` | `MapGet` |
| `float.NaN` | `FloatNaN` |
| `int.MAX` | `IntMAX` |
| `type.Map` | `TypeMap` |
| `textwriter.write` | `TextwriterWrite` |
| `http.request.text` | `HttpRequestText` |
| `http.response.text.read` | `HttpResponseTextRead` |
| `http.response.json.read` | `HttpResponseJsonRead` |

A unit test of `canoa_ir` asserts that no two keys give one variant name. A new key whose name would repeat a variant name is not a legal key (CD-ir-6).

### 7.3 The table of `info`

`info` is written by hand. A unit test parses the declaration files of `../language/prelude-and-std.md` and checks every field that the prelude text states (CD-ir-7):

| Field | The source in the prelude text |
| --- | --- |
| `key` | `@intrinsic("key")` |
| `receiver`, `changes_receiver` | a member of an `impl` with `self`; `&self` |
| `params` | `@called`, `@stored` |
| `view_result` | `@view` |
| `consuming` | `@consuming` |
| `append_native` | the list of CD-prelude-6 (`../language/prelude-and-std.md`, section 2.5) |
| `chain` | `Combinator` for `array.filter`, `array.map`, `array.flatMap`, `array.entries`; `Reducer` for `array.length`, `array.join`, `array.includes`, `array.some`, `array.every`, `array.find`, `array.reduce`, `array.count` (STD1) |
| `targets` | the `#if` around the declaration in its `std` file (STD4) |

`effect` is not in the prelude text. It describes the key alone, without the calls of its function arguments (section 9.1 adds them). The rule (CD-ir-7):

- `Effect` when the key changes its receiver or an `&` argument, writes output, reads input from outside (G10, point 11), waits, or starts a task.
- Else `MayTrap` when the meaning of the key in `../language/prelude-and-std.md` lists a trap.
- Else `Pure`.

The unit test also asserts that every key with `changes_receiver`, or with an `&` parameter, is `Effect`.

### 7.4 Operations of the compiler

Some made code needs an operation that no key names. These operations are the closed enum `RtOp` (CD-ir-8). Only lowering and `legalize` write them. The runtime of each target holds them, and the target chapters spell them.

```rust
// canoa_ir
/// Operations that only the compiler writes. The list is closed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RtOp {
    /// `ErrorFrom(name, message)`: an `Error` with this `name` and this `message` (ERR1).
    ErrorFrom,
    /// `Quote(x)`: the text of a `string` or a `char` inside another value (STR7).
    Quote,
    /// The derived function of this kind of a type that a declaration file declares (section 8.1, rule 4).
    Builtin(DerivedKind),
    /// An operation of the JSON writer or reader of the runtime (STD3; section 8.3).
    Json(JsonOp),
    /// `Probe(func, line, name, text)`: one line of the alias probe (TEST7, point 3; section 10.1).
    Probe,
    /// `Flush()`: writes the buffer of `print` out when it holds bytes, before a call of an `extern fn` (STR7; section 10.2.6).
    Flush,
}

/// Argument 0 is the writer or the reader, except for `IsNull` and `Unknown`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum JsonOp {
    WriteNull, WriteBool, WriteWhole, WriteWholeText, WriteFloat, WriteChar, WriteString,
    BeginObject, Key, EndObject, BeginArray, EndArray, IsNull,
    ReadNull, ReadBool, ReadWhole, ReadWholeText, ReadFloat, ReadChar, ReadString,
    ReadObject, NextKey, NextMapKey, Skip, ReadArray, NextElem, FindKind, Fail, FailMember, TakeError, PutError, Absent, Unknown,
}
```

| Operation | Arguments after the first | Result | Meaning | Effect |
| --- | --- | --- | --- | --- |
| `ErrorFrom` | `name: string`, `message: string` | `Error` | the error of the conversion of `try` (ERR1; CD-execution-31) | `Pure` |
| `Quote` (no first argument: `x` is argument 0) | | `string` | `x` in double quotes with the escapes of STR7; a `char` as a string of one scalar | `Pure` |
| `Builtin(kind)` | the arguments of the derived function; for `Result<T, E>` also the hidden arguments of `Call::hidden` | as the derived function | the runtime form of the derived function | `Pure`; `Effect` for `JsonWrite` and `JsonRead` |
| `Probe` (no first argument) | `func: string`, `line: int`, `name: string`, `text: string` | `void` | writes the line `canoa: probe: <func>:<line> <name> = <text>` to standard error (CD-ir-37) | `Effect` |
| `Flush` (no argument) | | `void` | writes out the bytes of `print` that the runtime holds, when it holds any; with an empty buffer it is one test (STR7; `../language/execution.md`, section 3.7, flush point 6; CD-ir-43) | `Effect` |
| `WriteNull`, `WriteBool`, `WriteWhole`, `WriteWholeText`, `WriteFloat`, `WriteChar`, `WriteString` | the value | `void` | writes one value: `WriteWhole` a number without fraction (`int`, `i8` to `u32`), `WriteWholeText` a string of decimal digits (`i64`, `u64`), `WriteFloat` a number by NUM5 or `null` for a NaN and the infinities | `Effect` |
| `BeginObject`, `EndObject`, `BeginArray`, `EndArray` | | `void` | writes `{`, `}`, `[`, `]`; the writer writes each `,` | `Effect` |
| `Key` | `name: string` | `void` | writes the key and `:` | `Effect` |
| `IsNull` (no first argument: `x` is argument 0) | | `bool` | `true` when `x` is `null`. `x` has the type of a type parameter, and only a derived JSON writer uses it (section 8.3.4). TypeScript spells it `x === undefined` and Kotlin `x == null`. Rust spells it `x.cn_is_null()` and Swift `x.cnIsNull`: a member of the runtime trait and of the runtime protocol of the `Json` bound, which gives `false` except for an optional type (STD3) | `Pure` |
| `ReadNull` | | `bool` | when the next value is `null`, reads it and gives `true`; else reads nothing and gives `false` | `Effect` |
| `ReadBool`, `ReadFloat`, `ReadChar`, `ReadString` | | the value | reads one value | `Effect` |
| `ReadWhole` | `lo: int`, `hi: int` | `int` | reads a whole number by rule 2 of STD3 in `lo..=hi` | `Effect` |
| `ReadWholeText` | `unsigned: bool` | `i64` or `u64` | reads the string form or the number form of rule 2 of STD3 | `Effect` |
| `ReadObject`, `ReadArray` | | `bool` | reads `{` or `[` and gives `true`. It gives `false` only when it does not read the value: the value is of another kind, or it is an array or an object at a depth above 512 (STD3, rule 6). Then it keeps the error and skips the value as `Skip` does | `Effect` |
| `NextKey` | | `string?` | the next key and its `:`, or `null` after `}`. The member path of the key is the current path followed by `.key`. A key that holds half of a surrogate pair names no field, so its member is unknown (STD3, rules 1 and 5) | `Effect` |
| `NextMapKey` | | `string?` | as `NextKey`, in the reader of a `Map<string, V>`. The member path is the current path followed by `["key"]`, with the key written as `encode` writes a string (`../language/prelude-and-std.md`, section 17.6). A key that holds half of a surrogate pair is an error of the object, not of its member. The reader keeps `half of a surrogate pair`, with the path of the object, apart from the errors of the members. It makes this error its own error when `NextMapKey` gives `null` after `}`. `TakeError` does not give it before then, and `PutError` does not replace it. So it comes before every error of a member, and no later member replaces it (STD3, rule 8: on one value, rule 5 comes before the other checks). The runtime readers of `Headers` and of the `Object` of `json.Value` read their keys by the same rule | `Effect` |
| `NextElem` | | `bool` | `true` when an element follows; `false` after `]` | `Effect` |
| `Skip` | | `void` | reads one value and drops it, with the grammar check only: no check of STD3 rules 5 and 6, no recursion and no limit of depth | `Effect` |
| `FindKind` | | `string?` | the value of the last member `kind` of the object that starts here (STD3, rules 1 and 7). It reads the object in one pass, with the grammar check, and skips every member that is not `kind`. A member `kind` before the last gives no error of any kind, also when it is not a string or holds half of a surrogate pair (STD3, rules 1 and 5). When it gives a `string`, the reader stands again at the start of the object, and the next `ReadObject` or `Skip` reads the object. Otherwise it keeps one error, leaves the reader after the value as `Skip` does, and gives `null`. The error is the first that applies, in this order: the value is not an object (`expected an object, found <F>`, at the current path); the object is at a depth above 512 (`nesting deeper than 512`, at the current path); the object has no member `kind` (`missing field`); the last `kind` is not a string (`expected a string, found <F>`); that string holds half of a surrogate pair (`half of a surrogate pair`). The last three have the path of `kind`: the current path followed by `.kind`. A grammar error keeps `invalid JSON`, as in every operation. On a reader of `Absent` it keeps `missing field`, as every read does there | `Effect` |
| `Fail` | `message: string` | `void` | keeps the error, with the current path, as the error of the part that is being read, unless that part has an error already | `Effect` |
| `FailMember` | `name: string`, `message: string` | `void` | as `Fail`, with the path of the member `name` of the object at the current path: the current path followed by `.name`. The reader of a record calls it after `}` for a missing field. The reader of an enum with payload calls it for a `kind` that names no variant (section 8.3.4) | `Effect` |
| `TakeError` | | `JsonError?` | the error of the part just read, or `null` when it has none. The reader keeps no error after it, so it is free for the next part | `Effect` |
| `PutError` | `error: JsonError` | `void` | makes a kept error the error of the reader again. It does not replace an error that the reader has already: `invalid JSON`, or the error of an object from `NextMapKey` | `Effect` |
| `Absent` | `name: string` | `JsonReader` | a reader of the member `name` of the object that `r` reads, when the text has no such member. It reads no text. On it `ReadNull` gives `true`. Every other read operation, and the runtime readers of the types of section 8.1, rule 4, keep the error `missing field` with the path of the member and give a plain value. Its error reaches `r` only through `TakeError` and `PutError` (section 8.3.4). The plain value of a type parameter uses it too, with the name `""` for a part that is not a field | `Effect` |
| `Unknown` (no first argument: `t` is argument 0, a `string` or an `int`) | | `string` | the message `unknown variant <V>`, where `<V>` is `t` as `encode` writes it: a string in double quotes with the escapes of the wire format, an `int` in decimal digits (`../language/prelude-and-std.md`, sections 17.3 and 17.6). It is not `Quote`, whose escapes are those of STR7 (`\u{1b}` against `\u001b`) | `Pure` |

A reader operation never traps and never leaves the function. A grammar error (STD3, rule 6) ends the read: the reader keeps `invalid JSON`, and every later operation gives a plain value (`false`, `0`, `""`, `null`). Any other error belongs to the part that is being read: the operation gives a plain value, and the reader goes on with the next part. The derived readers keep these errors and give the first in the order of STD3 rule 8 (section 8.3.4). After a grammar error `TakeError` gives `null`, and `PutError` does not replace `invalid JSON`. The path and the messages of the errors are in `../language/prelude-and-std.md`, sections 17.4 and 17.5.

## 8. Derived functions

A derived function is copy, equality, order, text, or a JSON writer or reader of a type, as an IR item with a body (TOOL2). Lowering writes it in step 5, after the ownership pass, because only then the copies that stay are known.

### 8.1 Which derived functions exist

| Kind | `DerivedKind` | For which types | In which module |
| --- | --- | --- | --- |
| copy | `Copy` | every type that is not shared (VAL3) | named: the declaring module; structural: the using file; a type of a declaration file: the runtime (rule 4) |
| equality | `Eq` | every `Equatable` type (TYP7) | as copy |
| order | `Compare` | every `Comparable` type (TYP7) | as copy |
| text | `Show` | every `Display` type (TYP7) that is not a number, `bool`, `char` or `string` | as copy |
| inner text | `Inner` | a raw-value enum with `string` raw values; an optional `U?` whose `U` is `string`, `char`, such an enum or a type parameter, when a hidden argument needs it (section 8.5, rule 4) | named: next to the type, used or not (rule 1); structural: the using file (rule 2) |
| JSON writer | `JsonWrite` | every named `Json` type that the module declares; every `Json` type that the module encodes, and every type inside it | a named type of the module: next to the type, used or not; every other type: the using module (rule 3; TOOL2); a type of a declaration file: the runtime, except the case of rule 4 |
| JSON reader | `JsonRead` | every named `Json` type that the module declares; every `Json` type that the module decodes, and every type inside it | as the JSON writer |

Rules:

1. **Named types.** A record or an enum that a module declares has its copy, equality, order and text items, and the inner text item of a raw-value enum with `string` raw values, in that module, next to the type, used or not (C-13, TOOL2). On TypeScript, `legalize` removes such an item when it is `Private` and nothing names it (section 11.3, step 12; TOOL2). A generic type has generic items (section 8.5).
2. **Structural types.** An array, a map, a set, a tuple, an optional or an inline record type has no declaring module. A file that needs a derived function of such a type has its own private item for it. The item is made only when a node of the file needs it (CD-ir-9).
3. **JSON.** On TypeScript and Kotlin a JSON codec is a private item of the module that uses it: a file that encodes or decodes a type `T` has a private writer or reader for `T` and for every type inside `T`, also for named types of other modules (TOOL2). On Rust and Swift the codec of a named type is its impl of the runtime trait (Rust) or its conformance to the runtime protocol (Swift), which the `Json` bound of TYP13 reaches, and such an impl cannot be private to a module. So on these two targets a named `Json` type has its writer and reader in its declaring module, next to the type, used or not, as rule 1 gives for the copy and the equality. The runtime holds the codecs of optionals, arrays, maps, sets and tuples, and the project file of PRJ7 holds those of the shape types that need one (TOOL2). `ModuleMeta::json_shapes` gives step 7 these shapes (section 12.3; lead decision L12). One IR can serve both kinds of target (section 3.2), so lowering makes the items of both rules: the writer and the reader of each named `Json` type of the file, used or not, and the items of the other types that the file encodes or decodes. A named type of the file has one writer and one reader for both uses. `legalize` keeps what its target prints (CD-ir-44). On Rust and Swift it gives `native` to the JSON items of structural types and of named types of other modules, except the items of section 8.4, rule 5. On TypeScript and Kotlin it removes a JSON item that nothing names (section 11.3, step 12). A record or an enum that has no finite value (section 8.3.4) is not `Json` (TYP7, STD3). So lowering makes no JSON item for it, on any target, also not by the rule "used or not" of Rust and Swift (lead decision L12).
4. **Types of the declaration files.** A type that a declaration file declares has no derived item in any file, with the one exception at the end of this rule (TGT6, TOOL2). These types are `Result`, `Error`, `Bytes`, `TextWriter`, `json.JsonError`, `json.Value`, `http.Headers`, `http.Request`, `http.Response`, `http.HttpErrorKind`, `http.HttpError`, `http.FetchOptions` and `http.ServeOptions`. Rules 1 to 3 make no item for such a type, also when it stands inside another type, and `FileIr::others` has no `Derived` entry for it. The runtime of each target holds each derived function that TYP7 and VAL3 give it, the JSON writer and reader included. Each function gives the results of the bodies of section 8.3 for a type of the same shape (a record, an enum). For `Bytes`, `Error`, `Headers` and `json.Value` it gives the results of `../language/prelude-and-std.md`, sections 7 and 17; the codec of `json.Value` reads any JSON (CD-prelude-31). A call names such a function with `Callee::Rt(RtOp::Builtin(kind))`. For `Result<T, E>`, the call has `T` and `E` in `Call::type_args`, and in `Call::hidden` the functions of that kind of `T` and `E` (section 8.5, rule 4). TypeScript and Kotlin pass them after the arguments. On Rust and Swift the impl or the conformance is conditional on the parts (section 8.5, rule 5). The copy of a `TextWriter` copies its buffer (`../language/prelude-and-std.md`, section 7) (CD-ir-10). Arrays, `Map` and `Set` are structural types with items of their own (rule 2). `Task` and a range have no derived function. The exception: on Rust and Swift, a `Result` whose type arguments hold `i64` or `Bytes` (Rust), or `Bytes` (Swift), at a generic place has the private JSON items of section 8.4, rule 5, in the file that uses it. They have the bodies of section 8.3.4 for the enum `Result`, with its type arguments put in. There the runtime impl or conformance would reach the codec of `int` or of `u8[]` (TYP7).
5. **Foreign types.** A value of an `extern type` is a handle (TYP12). It has no derived function. A store that is not a move is printed as the value itself on TypeScript, Swift and Kotlin and as `.clone()` on Rust (TYP12).
6. **Shared types** have no copy item: TypeScript and Kotlin never copy them (VAL3).
7. **Visibility.** A derived item of a named type, and its append form, is `Export` when the type is `Export` or `Public`, and `Private` otherwise, so every module that can name the type can call it. A derived item is never part of the native API, and no recorded line names it (MOD2). Native code may still reach it. On TypeScript and Kotlin a native caller passes the derived functions of a type as hidden arguments (`../language/interop.md`, section 9.2, note 4). On Swift the member that a derived item of a `public` type gives to a protocol conformance (`==`, `cnCmp`, `cnShow`, `cnJsonW`, `cnJsonR`) is `public`, because Swift requires it (`../targets/swift.md`, section 3.3, CD-swift-30). The items of structural types and the JSON items are `Private` (CD-ir-39). On Rust and Swift another module reaches the JSON items of a named type through the trait or the protocol of the `Json` bound, not by name (rule 3; section 8.4, rule 3).

### 8.2 Names and order

| Item | `Name` | Text form |
| --- | --- | --- |
| a derived function of a named type `T` | `Made(Derived { kind, of: Named("T") })` | `cn_<kind>_T` |
| a derived function of a structural type | `Made(Derived { kind, of: Numbered(n) })` | `cn_<kind>_<n>` |

The kind words of the text form are `copy`, `eq`, `cmp`, `show`, `inner`, `jsonw` and `jsonr`. The target chapters give the native names (section 12.5).

Lowering numbers the structural items of a file from 1, in the order of the first need. It walks the items of the source and the items made for them, in vector order (section 4.2, rule 2), each body in IR order. A node needs an item when it calls the item, when one of its hidden arguments names the item (section 8.5, rule 4), or, for a copy item, when it copies a value of that type (a `Copy` store other than a `frozen` capture, or a `MutPass::CopyInOut`, as in the table of copy functions below). When a node needs a structural item, or a JSON item of a named type of another module (section 8.1, rule 3), that the file does not have yet, lowering makes the item and puts it at the end of a queue. A new structural item takes the next number. Then lowering walks the items of the queue in queue order, each body in IR order, and an item that they need joins the end of the queue in the same way. The walk ends when the queue is empty. The structural items follow the items of the source and the items made for them, in the order of their numbers (CD-ir-9). The writer and the reader of a named type of the file follow the type, after its other derived items, used or not (section 8.1, rule 3). The JSON items of named types of other modules follow the structural items, in queue order. The `FromForeign` items follow the derived items, and the `EntryCheck` items follow them (section 4.3, rules 10 and 11).

Lowering numbers every structural item that it makes, also an item that `legalize` later removes (section 11.3, step 12) or makes `native` (section 8.4). `legalize` keeps the number of every item of lowering (TOOL12), so a printed file can skip numbers. Step 11 of `legalize` gives the items that it adds (section 8.4, rule 5) the numbers after the last number of lowering, in the order of the first need, by the walk and the queue of the first paragraph. The numbers of lowering depend only on the IR of the file, so the output of a module does not depend on its users (MOD6), and the targets that share one IR (section 3.2) give an item of lowering one name.

In `shapes.cn`, the shared sample of the target chapters, the derived items of `Item` need the copy of `string[]` (1), the equality of `string[]` (2) and of `string?` (3), the text of `string[]` (4), the JSON writer of `string[]` (5), and the JSON readers of `string[]` (6) and of `string?` (7). `print(byTag)` in `main` needs the text of `Map<string, int>` (8). On TypeScript and Kotlin, `legalize` removes the JSON items of `Shape` and `Item` and the items 5 to 7, because no item that stays names them. On Rust and Swift the items 5 to 7 are `native`. So every target prints `cn_show_8`, and no target prints the numbers 5 to 7.

The text items of this section are those of `../language/numbers-and-text.md`, section 11.1 (CD-numtext-28).

**The table of copy functions.** After the derived items exist, lowering writes `FileIr::copy_fns`. It has one entry for each type `T` of the class owned that a `Copy` store other than a `frozen` capture, or a `MutPass::CopyInOut`, of the IR copies, derived items included, sorted by `TypeId` (CD-ir-11):

1. `T` is the type parameter at position `i`: `Callee::Hidden { kind: Copy, param: i }`, with no hidden argument. The function around the copy has this hidden parameter, because the fact "needs the copy function" holds (`../language/values-and-ownership.md`, CD-ownership-11).
2. `T` is a type of section 8.1, rule 4 that is not shared (VAL3): `TextWriter`, `http.Headers`, `json.Value`, `json.JsonError`, a record of `std:http`, or a `Result` that is not shared. Its copy is `Callee::Rt(RtOp::Builtin(DerivedKind::Copy))`. For `Result<T, E>`, `hidden` holds the copy functions of `T` and `E` (section 8.5, rule 4).
3. Every other `T`: `Callee::Fn` of the copy item of `T` (an item of the file, or of the module that declares `T`), with the hidden arguments of its type arguments (section 8.5, rule 4).

The TypeScript and Kotlin printers spell a copy of a value of type `T` as a call of this entry. A `frozen` capture is not copied there: they print the variable (VAL7; section 12.4). The Rust and Swift printers do not read the table.

### 8.3 Bodies

Each body is plain IR, so the printers print it as any other function. The bodies below use the text form (section 5). `part(k, e)` is the derived operation of kind `k` on a part `e` of type `P`:

- a call of the item of `P` when `P` has items: `Callee::Fn` for a concrete type, `Callee::Hidden` for a type parameter of the item;
- `Callee::Rt(RtOp::Builtin(k))` for a type of section 8.1, rule 4 (`Result`, `Bytes`, `Error`, `TextWriter`, and the types of `std:json` and `std:http`), with the hidden arguments of the type arguments of `Result`;
- the plain operation for a number, `bool`, `char` and `string`: `==` for `Eq`, `@core.compare(a, b)` for `Compare`, the value itself for `Copy`;
- for `Show`, the inner text of section 8.3.3.

Every parameter of a derived function has the mode `read`. A derived function has no `&` parameter.

#### 8.3.1 Copy

`fn cn_copy_T(read x: T): T`. Only TypeScript and Kotlin print copy items. On Rust and Swift `legalize` marks them native (section 8.4).

| Type | Body |
| --- | --- |
| record or inline record `{ f1, ..., fn }` | `return T { f1: part(copy, x.f1), ..., fn: part(copy, x.fn) }` |
| enum with payload | `match x { .V(a1, ..., an) => { return T.V(part(copy, a1), ..., part(copy, an)) }, .W => { return T.W }, ... }` |
| tuple | `return tuple(part(copy, x.0), ..., part(copy, x.n))` |
| `E[]`, `E` shared | `return [...x]` |
| `E[]`, `E` not shared | `return @array.map(x, lambda #direct (e: E): E { return part(copy, e) })` |
| `Map<K, V>` | `let m: Map<K, V> = @map.construct(); for k, v of x { @map.set(&m, k, part(copy, v)) }; return m` |
| `Set<E>` | `let s: Set<E> = @set.construct(); for e of x { @set.add(&s, e) }; return s` |
| `E?` | `return x == null ? null : part(copy, x!#proved)` |

#### 8.3.2 Equality and order

`fn cn_eq_T(read a: T, read b: T): bool` and `fn cn_cmp_T(read a: T, read b: T): int`. `compare` returns -1, 0 or 1 and is total (VAL10).

| Type | `Eq` body | `Compare` body |
| --- | --- | --- |
| record, inline record, tuple | `return part(eq, a.f1, b.f1) && ... && part(eq, a.fn, b.fn)`; `return true` with no part | for each part in order: `const c<i> = part(cmp, a.fi, b.fi); if (c<i> != 0) { return c<i> }`; then `return 0` |
| enum without payload | `return a == b` | `return @core.compare(index(a), index(b))` |
| enum with payload | `match a { .V(x1, ..., xn) => { return b is .V && part(eq, x1, b.V.f1) && ... }, ... }` | `const i = index(a); const j = index(b); if (i != j) { return i < j ? -1 : 1 }`; then `match a { .V(x1, ..., xn) => { match b { .V(y1, ..., yn) => { <the parts in order, as for a record> }, _ => { unreachable } } }, ... }` |
| `E[]` | `if (a.length != b.length) { return false }; for i in 0..<a.length { if (!part(eq, a[i], b[i])) { return false } }; return true` | `const n = a.length < b.length ? a.length : b.length; for i in 0..<n { const c = part(cmp, a[i], b[i]); if (c != 0) { return c } }; return @core.compare(a.length, b.length)` |
| `Map<K, V>` | `if (a.size != b.size) { return false }; for k, v of a { if (!@map.has(b, k)) { return false }; if (!part(eq, v, b.entry(k))) { return false } }; return true` | (not `Comparable`) |
| `Set<E>` | `if (a.size != b.size) { return false }; for e of a { if (!@set.has(b, e)) { return false } }; return true` | (not `Comparable`) |
| `E?` | `if (a == null) { return b == null }; if (b == null) { return false }; return part(eq, a!#proved, b!#proved)` | (not `Comparable`) |

`index(v)` is a `match` value with one arm for each variant, in declaration order: `match v { .V1 => 0, .V2 => 1, ... }`. The order of an enum is the order of declaration, then the payload fields in order (TYP7). The equality of a map and a set ignores the order of the entries (TYP7).

#### 8.3.3 Text

`fn cn_show_T(read x: T): string` writes the text of STR7 at the top level. The **inner text** of a part `e` of type `P` is the text of `e` inside another value (STR7):

- `$Quote(e)` for a `string` and a `char`;
- `e == null ? "null" : <the inner text of e!#proved>` for `P?`, with `e` simple (section 9.1);
- `part(inner, e)` for a raw-value enum with `string` raw values (a call of its `Inner` item) and for a type parameter (`Callee::Hidden { kind: Inner, param }`);
- the text of `e` at the top level for every other type: a template hole `${e}` for a number and a `bool`, and `part(show, e)` otherwise.

| Type | Body |
| --- | --- |
| record, inline record | ``return `{ f1: ${inner(x.f1)}, ..., fn: ${inner(x.fn)} }` ``; `return "{}"` with no field |
| enum without payload | `match x { .V => { return "V" }, ... }`; a raw-value enum returns the text of its raw value |
| enum with payload | `match x { .V(a1, ..., an) => { return `V(${inner(a1)}, ..., ${inner(an)})` }, .W => { return "W" }, ... }` |
| tuple | ``return `[${inner(x.0)}, ..., ${inner(x.n)}]` `` |
| `E[]` | `let s = "["; for i, e of x #entries { if (i > 0) { s += ", " }; s += inner(e) }; s += "]"; return s` |
| `Set<E>` | `let s = "Set ["; let n = 0; for e of x { if (n > 0) { s += ", " }; n += 1; s += inner(e) }; s += "]"; return s` |
| `Map<K, V>` | `let s = "Map {"; let n = 0; for k, v of x { s += n == 0 ? " " : ", "; n += 1; s += `${inner(k)}: ${inner(v)}` }; s += n == 0 ? "}" : " }"; return s` |
| `E?` | `return x == null ? "null" : <the text of x!#proved at the top level>` |

The local `s` of these bodies is a builder (CD-numtext-29) when `options.builders` is on. A text item returns `string`, so sub-step 3 gives it an append form when `options.append_forms` is on (STR4; section 10.2.9, rule 6): an item `AppendForm` right after the text item, named `Made(AppendForm { owner: None, func })` where `func` is the name of the text item, and spelled `cn_show_<T>_into` or `cn_show_<n>_into` (section 12.5; CD-ir-38). A template hole on Rust, Swift and Kotlin calls the append form, and TypeScript calls the item itself. This gives the forms of `../language/numbers-and-text.md`, section 11.1; the function that appends to the buffer of its caller is the append form, not the text item (CD-numtext-28).

`fn cn_inner_T(read x: T): string` writes the inner text. For a raw-value enum with `string` raw values its body is `match x { .V => { return "<the raw value of V in double quotes, with the escapes of STR7>" }, ... }`: the compiler writes the quotes and the escapes, so each arm returns a literal. For `U?` its body is `return x == null ? "null" : <the inner text of x!#proved>`. An `Inner` item returns `string`, so it has an append form, as a text item has: `cn_inner_<T>_into`, `cn_inner_<n>_into`. The append form of the item of an enum is form A, case 1, of section 10.2.9, rule 6, so it appends a literal.

#### 8.3.4 JSON writer and reader

`fn cn_jsonw_T(read w: JsonWriter, read x: T)` and `fn cn_jsonr_T(read r: JsonReader): T`. `JsonWriter` and `JsonReader` are opaque types of the runtime that only made code names (CD-ir-12). The reader gives a plain value after an error (STD3); `json.decode` reads the kept error at the end.

| Type | Writer body | Reader body |
| --- | --- | --- |
| `bool`, `char`, `string`, `float`, `f32` | `$WriteBool(w, x)` and the like | `return $ReadBool(r)` and the like |
| `int`, `i8` to `u32` | `$WriteWhole(w, x)` | `return $ReadWhole(r, lo, hi)` with the range of the type, converted |
| `i64`, `u64` | `$WriteWholeText(w, x)` | `return $ReadWholeText(r, unsigned)` |
| record `{ f1, ..., fn }` | `$BeginObject(w)`; for each field: `$Key(w, "fi"); part(jsonw, x.fi)`; an optional field: `if (x.fi != null) { $Key(w, "fi"); part(jsonw, x.fi!#proved) }`, except a field with a default other than `null`, which takes the first form, so its `null` is written (STD3, rule 1); a field whose type is a type parameter: `if (!$IsNull(x.fi)) { $Key(w, "fi"); part(jsonw, x.fi) }`; `$EndObject(w)` | see below |
| enum without payload | `match x { .V => { $WriteString(w, "V") }, ... }`; the raw value for a raw-value enum | `const t = $ReadString(r); match t { "V" => { return T.V }, ..., _ => { $Fail(r, $Unknown(t)); return <the first variant> } }`. A raw-value enum matches its raw values: the strings for `enum E: string`; for `enum E: int` the numbers, with `const t = $ReadWhole(r, lo, hi)` and the range of `int`. A value of another kind keeps the error of `ReadString` or `ReadWhole`, and `Fail` keeps that first error.
| enum with payload | `match x { .V(a1, ..., an) => { $BeginObject(w); $Key(w, "kind"); $WriteString(w, "V"); <the fields as for a record>; $EndObject(w) }, ... }` | `const k = $FindKind(r); if (k == null) { return <the plain value of T> }`; then `match k!#proved { "V" => { <the reader of a record, steps 1 to 5, for the payload fields of V, which returns T.V(...)> }, ..., _ => { $FailMember(r, "kind", $Unknown(k!#proved)); $Skip(r); return <the plain value of T> } }`. When `FindKind` gives `null`, it has already kept the error and passed the value. A variant without payload reads its object as a record with no field.
| `E[]`, `Set<E>`, tuple | `$BeginArray(w); for e of x { part(jsonw, e) }; $EndArray(w)` | `let xs: E[] = []; if ($ReadArray(r)) { while ($NextElem(r)) { @array.push(&xs, part(jsonr, E)) } }; return xs`; a set adds each element; a tuple reads each element in order |
| `Map<string, V>` | `$BeginObject(w); for k, v of x { $Key(w, k); part(jsonw, v) }; $EndObject(w)` | as a record, with `$NextMapKey(r)` in place of `$NextKey(r)` and each key read into the map; the last value of a key wins (STD3, rule 1) |
| `Map<K, V>`, other `K` | an array of pairs: `$BeginArray(w); for k, v of x { $BeginArray(w); part(jsonw, k); part(jsonw, v); $EndArray(w) }; $EndArray(w)` | the reverse |
| `E?` | `if (x == null) { $WriteNull(w) } else { part(jsonw, x!#proved) }` | `if ($ReadNull(r)) { return null }; return part(jsonr, E)` |
| a type of section 8.1, rule 4 (`Result`, `Bytes`, `Error`, the types of `std:json` and `std:http`) | `$Builtin(jsonw)(w, x)` | `return $Builtin(jsonr)(r)` |

The reader of a record:

1. Declare, for each field, one `let` `vi` with the type `Fi?` and one `let` `ei` with the type `JsonError?`, both with the value `null`. A field whose type is a type parameter also gets one `let` `ki` with the type `bool` and the value `false`: a value of `Fi` can be `null`, so `vi == null` does not say that the key is missing. An optional field with a default other than `null` gets a `ki` for the same reason (CD-ir-45).
2. `if (!$ReadObject(r)) { return <a plain value of T> }`.
3. `while (true) { const k = $NextKey(r); if (k == null) { break }; match k!#proved { "f1" => { v1 = part(jsonr, F1); e1 = $TakeError(r) }, ..., _ => { $Skip(r) } } }`. A later member with the same key replaces both the value and the error of an earlier one (STD3, rule 1). The arm of a field that has a `ki` also sets `ki = true`.
4. Go through the fields in declaration order. When `ei` is not `null`, call `$PutError(r, ei!#proved)` and return a plain value of `T`. Else a field with no value takes its default when it has one, also when it is optional (`x: int? = 5`, as at a literal), and `null` when it is optional and has no default (STD3, rule 1). An optional field with a default other than `null` has no value when `ki` is `false`, so a `null` that the text gives stays `null`. A field whose type is a type parameter has no value when `ki` is `false`. With no default, it reads the absent member: `const ai = $Absent(r, "fi")`, then `vi = part(jsonr, Fi)` with the reader `ai`, then `ei = $TakeError(ai)`; when `ei` is not `null`, it calls `$PutError(r, ei!#proved)` and returns a plain value of `T`. So the field is `null` when the type argument is optional, and `missing field` otherwise (STD3, generic types). Any other field with no value calls `$FailMember(r, "fi", "missing field")` and returns a plain value of `T`, so the error has the path of the field (STD3, rule 7). So the reader gives the first kept error or missing field in that order (STD3, rule 8).
5. `return T { f1: v1!, ... }` with the fields of the type, in the order of the type. An optional field takes `vi` itself, with no `!`. For a field whose type is a type parameter, `vi!` is a proved unwrap: the key or the absent member of step 4 gave `vi` a value, and that value can itself be `null`. TypeScript prints `vi!`, Rust `vi.unwrap()` and Swift `vi!`. Kotlin prints `vi as Fi`, with the name of the type parameter, because `vi!!` throws on a `null` value of `int?` (section 12.4).

The reader of a `Map<string, V>` and the runtime readers of `Headers` and of the `Object` of `json.Value` keep the error of each member. A later member with the same key replaces it. They give the first error in the order of STD3 rule 4. A key that holds half of a surrogate pair is an error of the object, and it comes first (section 7.4, `NextMapKey`). The reader of a tuple and of a pair of a `Map<K, V>` keeps the error of an element until `]`; a wrong number of elements replaces it. An array reader may `Skip` the elements after the first element with an error, and it still counts them. The plain value of a type parameter is the value that its reader gives on an absent reader: `$Absent(r, "fi")` for a field `fi`, and `$Absent(r, "")` for an element of a tuple or of a pair. The error of that reader is dropped, so its path is never read. Rust and Swift have no other way to make a value of a type parameter. A plain value of a record, a payload or a tuple holds the plain values of its parts, so the plain value of `Box<T>` reads `T` from an absent member too. The plain value of a type of section 8.1, rule 4 is the value that its runtime reader gives on an absent reader, `$Absent(r, "")`, with the error dropped, as for a type parameter. A `Result` of the exception of that rule has the plain value of an enum with payload.

The plain value of an enum without payload is its first variant. The plain value of an enum with payload is its first variant, in declaration order, whose payload fields all have a plain value that does not need that enum again. Lowering finds it one time for each type (lead decision L11). A record whose plain value needs the record again, or an enum with no such variant, has no finite value. Such a type is not `Json` (TYP7, STD3; lead decision L12); `../language/types-and-checking.md`, section 10.2, gives the exact rule. The checker rejects each use of such a type that needs `Json`, such as `json.decode`, with the error of a missing capability, and lowering makes no writer and no reader for it (section 8.1, rule 3). So the plain value of every type that a reader reads is finite.

The order of the checks and the text of each error are those of `../language/prelude-and-std.md`, sections 17.4 and 17.5.

**TypeScript.** `json.encode` on TypeScript takes one of three paths (STD3). Lowering decides the path at each call of `json.encode`, from the type of the value with its type arguments put in, and writes it into `Call::ts_json` (lead decision L11). A call of `Response.json`, whose body is `json.encode(value)` (`../language/prelude-and-std.md`, section 19.3), gets its path in the same way. A generic writer item serves every type argument, so the path is not a mark of the writer item. A type that holds a type parameter of the enclosing declaration takes `Text`, because the call cannot know the type argument. Every path writes the same text (STD3), so the choice changes only the speed:

| `TsJson` | When | The TypeScript text of `json.encode(x)` |
| --- | --- | --- |
| `Stringify` | the type holds no type parameter of the enclosing declaration, and its memory shape is its wire shape: it holds no `Map`, `Set`, `i64`, `u64`, `char`, `Bytes`, `Error`, `Headers`, `json.Value`, field of an optional type with a default other than `null`, `public` record type with an optional field, or `public` type with a field whose native name is not its Canoa name (MOD5) (STD3) | `JSON.stringify(x)` |
| `Text` | the type holds a type parameter of the enclosing declaration, a `Map`, `Headers` or `json.Value` | the derived writer with the text writer of the runtime |
| `Value` | every other type | the derived writer with a value writer of the runtime, which builds a plain value; then `JSON.stringify` of that value |

The compiler of 0.1 implements the path `Stringify` in `legalize` for TypeScript, and not in the field `ts_json`: the body of an encoder without a type parameter becomes the intrinsic `JsonStringify` when the type of its value passes the test of the table, and so does each call of such an encoder. V3 rejects this intrinsic on every other target.

On the path `Stringify` the printed text names no writer. So on TypeScript `legalize` removes the hidden argument of the call (section 11.3, step 12), and row 22 then removes each writer that nothing else names. A module prints a writer only for a type that it encodes on the path `Text` or `Value`, and for each type that such a writer needs (`../targets/typescript.md`, section 6.1).

`json.decode` on TypeScript is `JSON.parse` and then the derived reader, with a reader of the runtime that walks the parsed value (STD3; `../language/prelude-and-std.md`, section 17.8). So one reader body serves the four targets.

### 8.4 Native derives

`legalize` sets the native derives of its row (TGT7, row 12; section 11.4). The `TypeDecl::native` bits say what the printer writes on the declaration. `Derived::native` says that the native form of the target replaces the item; the printer then does not print the item.

| Row | `TypeDecl::native` | Items with `native` on this target |
| --- | --- | --- |
| TypeScript | none | none |
| Rust | `rust_clone` on every declaration; `rust_copy` on a plain enum, and on a generic enum that is plain with `int` put for each type parameter (TGT3); `rust_partial_eq` on every `Equatable` type; `rust_eq_hash` on an enum without payload; `rust_shared`, `rust_lists` and `rust_texts` by step 20 of section 11.3 | every `Copy` item (`.clone()`) and every `Eq` item (`==` of `PartialEq`); every JSON item of a structural type or of a named type of another module, except the items of rule 5 (section 8.1, rule 3) |
| Swift | `swift_equatable` on an `Equatable` type with no `string` and no `float` or `f32` inside, at any depth; `swift_hashable` on an enum without payload | every `Copy` item (Swift copies a value); every `Eq` item of a type with `swift_equatable`, and of a structural type with no `string` and no float inside; every JSON item of a structural type or of a named type of another module, except the items of rule 5 (section 8.1, rule 3) |
| Kotlin | none | none |

Rules:

1. The derived `==` of TYP7 is IEEE on floats and by scalars on strings (VAL10, STR5). The Rust `PartialEq` derive has this meaning, so Rust never prints an `Eq` item.
2. On Swift, the `Eq` item of a named type without `swift_equatable` is printed as the `==` of an `Equatable` conformance (TGT4). A call of an `Eq` item of a named type is spelled `a == b` on Swift. A call of a structural `Eq` item that is not native is a call of a function.
3. On Rust and Swift a call of a native item is spelled as the native operation: `a.clone()`, `a == b`. Order and text items are never native (TGT3). A native JSON item is not a native derive: its codec is still a generated function, in the runtime, in the project file of PRJ7 or in the declaring module, and the runtime trait or protocol of the `Json` bound reaches it (TGT3, TOOL2). A call of a native JSON item is spelled as a call of that trait or protocol (CD-ir-44).
4. A generated `==` and `switch` on Swift have an arm for `cnMoved` when the enum has `swift_moved_case` (TGT4). The printer adds that arm; it is not in the IR.
5. **One native type for two Canoa types.** On Rust, `int` and `i64` share the native type `i64`, and `u8[]` and `Bytes` share `Vec<u8>`. On Swift, `u8[]` and `Bytes` share `[UInt8]` (NUM6, STR6). The runtime trait or protocol of such a native type is the codec of `int` or of `u8[]`, but STD3 writes an `i64` as a string of decimal digits and `Bytes` as Base64. So on that target a JSON item is not native when its type, with its type arguments put in, holds `i64` or `Bytes` (Rust) or `Bytes` (Swift) at a generic place. The generic places of a type are the element of an array or a set, the key and the value of a map, the parts of a tuple, the type inside an optional, the type arguments of a named type, the fields of an inline record type (the codec of a shape is generic over its field types, section 12.3), and the generic places of each of them. A field of a named type is not a generic place: the item of that type writes the field with the operation of the field type (section 8.3.4). So on Rust the items of `i64[]`, `Map<string, i64>`, `(i64, int)`, `{ id: i64 }` and `Bytes?` are not native, on Swift the item of `Bytes?` is not native, and a named record `type Batch = { ids: i64[] }` keeps its native item, which calls the item of `i64[]`. The printer prints an item that is not native as a private function of the file that uses it, as on TypeScript and Kotlin, and a call of it is a call of that function (STD3). One generic item of a named type serves all its type arguments (section 8.5). So for a named type with type arguments, such as `Box<i64>` or `Result<i64, string>` (section 8.1, rule 4), step 11 of section 11.3 adds the writer and the reader that the file needs for the type with its type arguments put in: the bodies of section 8.3.4 for that type, named and numbered as structural items, after those of lowering (section 8.2). Each call of the JSON item of that type names them. A type parameter of the enclosing declaration is not put in, so this rule does not reach the type argument of a call of a generic function; `../language/types-and-checking.md`, section 10.3, rules on such type arguments.

### 8.5 Generic code

1. A derived item of a generic named type has the type parameters of the type. Each type parameter `needs` the derived functions that the body calls on it (TYP13).
2. A generic function lists in `TypeParam::needs` the derived functions that its constraints name, and the copy function when the facts ask for it. `Display` names `Show` and then `Inner`, and `Json` names `JsonWrite` and then `JsonRead` (TYP13, FFI9). A `public` generic function, an `extern fn` and a generic function used as a value need the copy function of every type parameter (TYP13).
3. On Kotlin every type parameter also needs the list factory (`HiddenKind::ListFactory`, TYP13), when `options.primitive_lists` is on. A `public` generic function and a generic `extern fn` need the list factory of every type parameter also when `options.primitive_lists` is off. So their native signature does not depend on the switch (FFI9; ROAD, rule 4; section 3.3). With the switch off, the parameter is `unused`.
4. A call of a generic function passes one `HiddenArg` for each entry of `needs`, in the order of FFI9. The copy functions come first, then the constraint functions, then on Kotlin the list factories. Each group takes the type parameters in their order, and the constraint functions of one type parameter follow the order of its constraints. `item` names the derived item of a concrete type argument. It is `None` when the type argument is a type parameter of the caller (the caller passes its own hidden parameter on), and when the function is in the runtime: for a type with no derived item and for a type of section 8.1, rule 4. When that function has hidden parameters of its own, `hidden` holds one `HiddenArg` for each, by this rule, as `CopyFn::hidden` does: for example the reader `cn_jsonr_Box` of `Box<int>` with the reader of `int`, and the equality of `Result<int, E>` with the equalities of `int` and `E`. Rust and Swift print none of them (rule 5). TypeScript prints an arrow function and Kotlin a lambda that passes them. Their parameters are `cn_v` for a function of one parameter, and `cn_a0` and `cn_a1` for two: `(cn_v: CnJsonReader): Box<number> => cn_jsonr_Box(cn_v, cn_jsonr_int)`. `Inner` comes right after `Show` among the hidden arguments of one type parameter. The hidden argument of kind `Inner` for a type argument `X` is the `Inner` item of `X` when `X` has one (section 8.1). For a type parameter of the caller it is the caller's own hidden parameter (`item` is `None`). For `string`, `char`, a number or `bool` it is the runtime function of the target table (`item` is `None`). For every other `X` it is what the hidden argument of kind `Show` passes, because the inner text of `X` is its top-level text.
5. TypeScript and Kotlin print each hidden argument after the written arguments. Rust and Swift print no argument: they print the native bound or protocol on the type parameter (TYP13).
6. A field whose type is a type parameter adds no entry to `needs` (section 8.3.4). `IsNull` tests the value on TypeScript and Kotlin, and calls a member of the bound or the protocol that `jsonw` already needs on Rust and Swift. `Absent` is an operation of the runtime (STD3).

### 8.6 Marks inside derived items

A derived item gets its marks when it is made; the ownership pass does not run on it. Every parameter is `read`. A store of a part of a parameter is `Store(Plain)` for a plain type, `Store(Share)` for a handle, and `Store(Copy(ParamStored))` for every other type; a store of a temporary or of a local of the body is `Store(Move)` at its last use. Derived items add no `CopySite` to `FileIr::copies`: they are the copies (CD-ir-13). The interval analysis marks their operations as it marks every other body.

## 9. Temporaries and hoisting

Lowering and `legalize` move a part of an expression into a temporary when the part must run at another point than its native position. This section gives the terms, the one algorithm that both use, and the names of temporaries.

### 9.1 Terms

- **Simple.** An expression is simple when it is a literal, or a `Use` whose place is a local with `repr` `Plain` and no step, and whose `how` is `Read` or `Store(Plain)`. This is the "simple operand" of `../language/numbers-and-text.md`, section 6.
- **Active.** An expression is active when it holds one of these, outside the body of a lambda:
  - a `Call` of a function item, of a hidden function, of a function value, or of an intrinsic or an operation of the compiler whose effect is `Effect` (a call of a `Copy`, `Eq`, `Compare`, `Show` or `Inner` item is not active);
  - a `Call` with a `Mut` argument, or with an argument of function type that is not a `Lambda` whose body is quiet;
  - `Await`, `Spawn`, `Try`, `Exit`, `Foreign` or `ToCanoa`;
  - a place whose root is a lazy cell (a `State` item with `Lazy`, a `Part` of such a cell, or an entry of `others` whose `constant` is false): its first use runs the initializer (VAL8).
- **May trap.** An expression may trap when it holds one of these, outside the body of a lambda: a `Call` of an intrinsic whose effect is `MayTrap`; a `Call` with `fit_test`; a place with an `Index` or `Entry` step, or an `Unwrap` step that is not `proved`; an `Unwrap` that is not `proved`; a `Unary` or `Binary` with the proof `Checked` or `Index`, or with `zero_test`. Before the interval analysis every operation on `int` has the proof `Checked`.
- **Quiet.** An expression is quiet when it is not active and cannot trap.
- **Stable.** A quiet `Use` with `how` `Read` whose steps are `Field`, `Elem`, `Payload` and proved `Unwrap` only. Two reads of a stable expression with no active part between them give the same value.
- **Writes and reads.** `writes(e)` is the set of roots of the `Mut` arguments in `e`; when `e` is active, it also holds every local with `repr` `Cell` or `StackCell`, every local that a `Keeping` lambda captures, and every `State` root. `reads(e)` is the set of roots of the places that `e` reads.
- **Conflict.** Two expressions `a` and `b` conflict when neither is quiet, or `writes(a)` meets `reads(b)`, or `writes(b)` meets `reads(a)`. Two expressions that do not conflict give the same results in either order.
- **Conditional part.** The right side of `And`, `Or` and `Coalesce`, a branch of `Cond`, and an arm of a `Match` value. A conditional part runs only when its parent needs it.
- **Before.** `before(p, s)` is the list of the sub-expressions of the statement `s` that complete before `p` begins: the earlier siblings of `p` and of every ancestor of `p` inside `s`, in the order of evaluation of section 4.
- **Hoist.** To hoist `p` is to evaluate it into a temporary before its statement and to read the temporary in its place (section 9.2).

### 9.2 The algorithm

`hoist(p, s)` hoists the expression `p` out of the statement `s` that holds it. `s` is the innermost statement around `p`; the body of a lambda has its own statements.

1. When `s` is a `While` and `p` lies in its condition, rewrite `s` by the last row of section 9.3, and continue with the new `If` statement as `s`.
2. When `p` lies inside a conditional part of `s`, split the outermost conditional part of `s` that holds `p` (section 9.3). `p` then lies in a new statement `s2`. Run `hoist(p, s2)` and stop.
3. For each expression `q` of `before(p, s)`, in the order of evaluation: when `q` conflicts with `p`, run `hoist(q, s)`. This holds for a simple `q` too. A simple `q` conflicts with `p` only when `writes(p)` holds its root: `xs[i] = f(&i)`, `bump(&counts[i], g(&i))`.
4. Make a temporary `t` with the type of `p` (section 9.4). Insert `const t = p` before `s`, after the statements that step 3 inserted.
5. Replace `p` in `s` with `Use { place: t, how }`. `how` is `Read` when the context of `p` reads, and `Store(Move)` (`Store(Plain)` for a plain type) when it stores.
6. The new statement and the new `Use` have the origin `Made` with the span of `p`.

The algorithm keeps VAL12. `p`, and every part before it that conflicts with it, run in their old order. A part that stays in `s` does not conflict with `p`, so it gives the same result after `p` as before it. The algorithm hoists only the parts that conflict with `p`, simple or not, so the other parts keep their place and no temporary is made for them (CD-ir-40).

### 9.3 Conditional splits

When a part inside a conditional part must move, the conditional part becomes statements first. `x` is the expression that stands in `s`, `T` its type, and `t` a new temporary.

| `x` | Statements before `s` | `x` becomes |
| --- | --- | --- |
| `a && b` | `let t: bool = a; if (t) { t = b }` | `t` |
| `a \|\| b` | `let t: bool = a; if (!t) { t = b }` | `t` |
| `a ?? b` | `let t: T? = a; if (t == null) { t = b }` | `t!#proved` |
| `a ?? <exit>` | `const t: T? = a; if (t == null) { <the exit as a statement> }` | `t!#proved` |
| `c ? a : b` | `let t: T; if (c) { t = a } else { t = b }` | `t` |
| `match e { p1 => v1, p2 => leave { ... } }` | `let t: T; match e { p1 => { t = v1 }, p2 => { ... } }` | `t` |
| `while (c) { body }` (this is `s` itself) | | `while (true) { if (!c) { break }; body }` |

A `continue` in `body` reaches the test of `c` again, so the last row keeps the meaning of the loop. A temporary with no initializer is assigned on every path that reaches its read (section 4.7).

### 9.4 Names of temporaries

1. Each item has one counter for temporaries and one for made labels. The body of a lambda belongs to its item.
2. Lowering and `legalize` may give a temporary any number while they work. At the end of step 5 and at the end of `legalize`, the numbers are given again: 1, 2, 3, ... in the order of the first occurrence of each temporary in IR order; labels in the same way (CD-ir-14).
3. A temporary is `Name::Temp { prefix, n }`. A temporary of section 9 has the prefix `T`, except the writer of a Swift template value (`W`, section 11.4, row 18) and the string of a loop over code points (`S`, row 20, point 3). A scratch local has the prefix of its role (below). All prefixes share the counter of the item, so each number is unique in the function (CD-numtext-33). A made label is `Name::Label(n)`.
4. The text form writes `cn_<prefix><n>` and `cn_l<n>`. The target tables spell them and keep the number (section 12.5).
5. IR order is the source order of TOOL12: the IR keeps the written order of evaluation (VAL12, point 1), and made code stands at the place of the code that caused it (CD-ir-14).
6. In TypeScript a `const` holds its name in its whole block, and also in its own initializer. So `legalize` for TypeScript renames an inner local to a temporary with the prefix `T` when the block that declares it, its initializer, the collection of its loop or the subject of its `match` names another local with the same user name. Examples are `for (const xs of xs)` and the arm `name => ...` of `match (name)`. On the other targets a name hides an outer one from its declaration on, so there the inner local is renamed only when a later statement of its block names the other one: the arm `.Pair(view, other) => ...` of `match (view)`, whose second name reads the subject after the first. (CD-ir-48)

**Scratch locals.** A scratch local is a local of kind `Scratch` that the printed form of one node uses (`../language/numbers-and-text.md`, sections 1.1, 6, 8.6 and 11). Only `legalize` makes them, for the forms of its own target, and it names them in the `Scratch` of the node (CD-ir-15):

| Role | Target | Use in the form | Prefix | Declared by |
| --- | --- | --- | --- | --- |
| `t` | TypeScript | the result of a checked form: `cn_t` of the tables, `cn_b` for a `bigint` | `T` or `B` | a `Let` at the start of the body |
| `p` | TypeScript | `cn_p` of the checked `*` | `T` | a `Let` at the start of the body |
| `x`, `y` | TypeScript | the number operands of a form that reads an operand two times, when they are not simple | `T` or `B` | a `Let` at the start of the body |
| `s` | Rust | the buffer `cn_s` of a template value | `S` | the spelling of the template |
| `i` | TypeScript, Kotlin | the index `cn_i` of a loop over the code points of a string | `I` | the spelling of the loop |
| `i` | Rust, Swift, Kotlin | the index `cn_i` of a join into a buffer | `I` | the spelling of the call |

1. Each occurrence of a form gets its own scratch locals. A form inside an operand of another form gets other locals, so it never writes a local that the outer form still needs (CD-numtext-33).
2. "The start of the body" is the start of the body of the innermost function or lambda that holds the form. `legalize` inserts there one `Let` for each such scratch local, in the order of the numbers, with the initializer `0` or `0n` and `changed` true. So a lambda never shares a scratch local with the function around it.
3. A scratch local of the roles `s` and `i` has no `Let`: the spelling of its form declares it.

### 9.5 Where temporaries are made

| By | Where | Rule |
| --- | --- | --- |
| lowering | the receiver of `?.` when it is not stable | VAL12 (1); section 10.2.1 |
| lowering | the index and key expressions of the place of `op=`, `++`, `--` and `??=` when they are not simple | VAL12 (2); `../language/numbers-and-text.md`, section 6, rule 5 |
| lowering | the bounds and the step of a range in a `for`, unless each is a literal or a local that the loop does not change | VAL12 (1); section 10.2.4 |
| lowering | the value of a destructuring binding or of a pattern parameter when it is not simple | section 10.2.3 |
| lowering | the value of a spread in a record literal when it is not stable | section 10.2.7 |
| lowering | a function value that gets the wrap of TYP6, unless it is a named function (`FnRef`), an `extern fn`, or a function of the prelude or of `std` (CD-ir-52) | VAL12 (1); section 10.2.8 |
| lowering | both values of `assertEqual` directly in a `test` | section 10.2.11 |
| lowering | each `?? return` in the copy of an append form; each part that leaves in a template in append position; each part that leaves or waits in the argument of `print` | section 10.2.9, rules 3, 6 and 9 |
| lowering | each part that runs before a call of an `extern fn` and is not quiet | STR7; section 10.2.6 |
| lowering | in each `Spawn`, on every target: the callee when it is a function value (`Callee::Value`), then each argument of the call, the receiver (argument 0) included, in the order of section 4.8. A literal (`ExprKind::Lit`) and a `FnRef` evaluate nothing (section 4.8), and a read of a temporary that another row made reads a value that no later code changes, so these stay in the call. Lowering first replaces each `Arg::Default` of the call, also of an `extern fn` or a `public` function: with `ParamDefault::lit` when it is set, which stays in the call; else with a call of `func`, which is hoisted after the written arguments. When a part that this row hoists lies in a guard, lowering first rewrites the `match` as rule 3 of the flush says (section 10.2.6). The body of a task reads a variable only when the task starts, so after this row it reads only literals, declared functions and temporaries that no code changes. The use of each temporary in the `Spawn` is a store (step 5 of section 9.2), and its initializer is a store of VAL4, which the ownership pass decides. The hidden arguments of TYP13 stay in the call | ASY1, ASY5; VAL4; VAL12 (5); `../language/execution.md`, sections 7.3 and 7.9 |
| `legalize` | a `match` value, an exit inside an expression, `try` | rows 1, 2 and 6, and rows 3, 9 and 24 for a `match` value on Kotlin and Swift; section 11.4 |
| `legalize` | the subject of a `match` that becomes a labeled block of `if` statements | rows 3, 9 and 24 |
| `legalize` | the index and key expressions and the value of an assignment; the old value of a compound assignment | rows 4, 13, 14 and 26 |
| `legalize` | the field values of a record literal | row 5 |
| `legalize` | the result of a call with stored-back `&` arguments, and the index and key expressions of their places | row 7 |
| `legalize` | the index and key expressions of an `&` argument, and the later arguments that are not quiet | row 15 |
| `legalize` | the reads of a cell in a statement with `split` | row 16 |
| `legalize` | the value of the place of an `&` access with copy in, copy out | row 17 |
| `legalize` | the writer of a template value on Swift (prefix `W`) | row 18 |
| `legalize` | an operand that a form reads two times, on Rust, Swift and Kotlin; the string of a loop over code points when it is not simple (prefix `S`); the scratch locals | row 20; section 9.4 |
| `legalize` | on Rust, the later arguments of a call that read a place overlapping an `&` argument or a `&self` receiver of the call, or hold an `&` access of such a place | row 23 |

## 10. Lowering

### 10.1 The sub-steps of step 5

`lower` runs five sub-steps on one file, in this order (TOOL2, step 5; CD-ir-16). Each sub-step reads the results of the sub-steps before it and nothing after it.

1. **Lowering proper.** The rules of section 10.2 turn the HIR, the types and the branch list into IR. Lowering writes the plain form of section 6.2, the entries of `FileIr::copies` for the `Boundary` and `SwiftPayload` copies (section 6.2, point 3), and the warning-free forms of section 10.3. It sets the marks of its rows in section 6.1, among them `split`, `changed`, the adapters of VAL5 and TYP13 and the hidden copy arguments (`../language/values-and-ownership.md`, section 4.6). It writes the calls of the derived functions, makes the temporaries of section 9.5, and writes the entries of `FileIr::others` (section 4.2, rule 6). The high-level forms stay.
2. **The ownership pass** of `../language/values-and-ownership.md`, section 9. It decides the stores, the views, the cells, the lambda representations and the captures, `consumed` and the consuming forms, and which `&` accesses run in place. It adds to `FileIr::copies` the entries of the copies that it decides (section 6.2, point 3). It writes the warnings of TOOL2 into `FileIr::warnings`. It does not run when `options.ownership` is off. Then, when `options.probe` is on, lowering inserts the **alias probe** (TEST7, point 3; CD-ownership-31), with or without the pass (CD-ir-37):
   1. After each statement that completes (section 4.7, rule 3), in every body of a function, a test or a lambda, lowering inserts one statement ``$Probe("<func>", <line>, "<name>", `${<name>}`)`` for each local of the kinds `Param`, `Const`, `Let`, `LoopVar` and `PatternBind` that is live after the statement and whose type has a text (STR7), in the order of the local table. Derived items get no probe.
   2. The liveness is the binding liveness of `../language/values-and-ownership.md`, section 9.6. When the pass does not run, lowering computes it for the probe alone, so both builds of TEST7 probe the same bindings.
   3. `<func>` is the name of the function as written, and `test <name>` for a test; a lambda body uses the name of the function around it. `<line>` is the line of the statement, from 1. The read of `<name>` is a `Use` with `Read`. The probe runs after the pass, so it changes no decision of the pass.
   4. A point leaves out a binding when the code stores a part of its value and no later code reads that part: after `let xs = state.xs` the pass can move the list, and the new owner changes it while other code still reads `state.n`. Lowering finds these parts in the plain IR with the parts of section 9.6, never in the decisions of the pass, so both builds leave out the same bindings and a part that moves too early still changes a line. At every other point a live binding still holds its value.
3. **Derived items** (section 8): the items of the named types of the file, the structural and JSON items that the nodes need, a copy item for every type that a copy needs on TypeScript or Kotlin, and the append form of each text item and inner text item (section 8.3.3). Then the table `FileIr::copy_fns` (section 8.2).
4. **The interval analysis** of `../language/numbers-and-text.md`, section 3 (CD-numtext-7). It does not run when `options.interval_proof` is off.
5. **Numbers and checks.** Temporaries and labels get their final numbers (section 9.4), and `others` gets its final order (section 4.2, rule 6). The validator checks V1 to V18 (section 13).

### 10.2 The lowering table

Each table gives a form of the source, the IR that lowering writes, and the rule. Each subsection ends with a sample and its IR in the text form (section 5), after sub-step 1 unless it says otherwise. `cn_t<n>` is a temporary (section 9.4).

#### 10.2.1 Expressions

| Source | IR | Rule |
| --- | --- | --- |
| `a?.f`, `a?.m(x)`, `a?.[i]`, `a?.(x)` | `a == null ? null : <a!#proved>.f`, and the same with the call, the index or the call of the value | `a` is evaluated one time (VAL12, point 1): when `a` is not stable it is hoisted first (section 9.2). `a?.b?.c` applies the rule two times. The result is optional; it is never an optional of an optional (TYP4). |
| `a ?? b` | `Coalesce(a, b)` | core form |
| `a ?? return v`, `a ?? break`, `a ?? continue` | `Coalesce(a, Exit(..))` | ERR1; section 11.1, row 2 |
| `x!` | `Step::Unwrap` when `x` is a place, else `Unwrap`; `proved` when a narrowing fact of TYP9 holds. When the type of `x` is not optional, the `!` is redundant (the warning `redundant-null-check`): lowering writes `x`, a place with no `Step::Unwrap` or a value with no `Unwrap`, also when the place is the target of `=` or an `&` argument (section 10.3, item 1) | ERR2 |
| `x is .V` | `Is { operand: x, variant }` | SYN6 |
| `a == b`, `a != b` | `Binary(Eq)` and `Binary(Ne)` when the type is a number, `bool`, `char`, `string` or an enum without payload, or when one side is the literal `null`; else `cn_eq_T(a, b)` and `!cn_eq_T(a, b)` | VAL10; CD-ir-17 |
| `a < b`, `a <= b`, `a > b`, `a >= b` | `Binary` on a number, `bool`, `char` or `string`; else `cn_cmp_T(a, b) < 0` and the like | VAL10; CD-ir-17 |
| `a + b` on two strings, `string(x)` | one `Template` (CD-numtext-27): `` `${a}${b}` ``, `` `${x}` `` | STR7 |
| a hole `${x}` whose type is not a number, `bool`, `char`, `string`, or an optional of one of them | `${cn_show_T(x)}` | section 8.3.3 |
| a prefix `-` before a number literal, with or without spaces and with no parenthesis between them (NUM4; `../language/numbers-and-text.md`, section 2.3) | one `Lit` with the negated value; for `float` and `f32` the negation is IEEE, so `-0.0` is `Lit::Float(-0.0)` | NUM4; CD-numtext-4 |
| `int(x)`, `u8(x)`, `float(x)` | a `Call` of the conversion key; sub-step 4 sets `fit_test` | NUM6 |
| `x.m(a)` on a user type | a `Call` of the method item, with `x` as argument 0: `Arg::Mut(x, pass)` for `&self` (section 6.2), else a `Value` | SYN12 |
| `x.m(a)` on a prelude type, a prelude function, a function of a `std` module | a `Call` of `Callee::Intrinsic(key)`; a receiver is argument 0, an `Arg::Mut` when `info(key).changes_receiver` (section 7.1) | STD2 |
| a name, `a.f`, `a[i]`, `m.get(k)!` as a place that changes, a payload field | a `Use` of a place with the steps `Field`, `Index`, `Entry`, `Payload` and `Unwrap` (section 4.9); `a[k]` on a tuple, with `k` an `int` literal, is the step `Elem(k)`, which never traps (TYP5); a tuple pattern also gives `Elem` (section 10.2.3); the context gives `how` (section 6.2) | VAL4, TYP3, TYP5 |
| `T.V(a, b)`, `.V(a, b)`, `.V` | `Variant { ty, variant, payload }` | SYN5, TYP3 |
| `try e` | `Try(e)`. When the error type `E` of `e` converts to `Error` (ERR1): `Try(@result.mapErr(e, lambda #direct (x: E): Error { return $ErrorFrom("E", `${x}`) }))` | ERR1; CD-execution-31 |
| `await e`, `spawn f(x)` | `Await(e)`, `Spawn(call)`; when `f` is an `extern fn`, the callee of the call is the wrap of `f` (section 10.2.6, rule 5); lowering hoists the stored parts of the call (section 9.5) | ASY1, ASY5; CD-ir-43 |
| `[a, ...b]` | `Array([Elem(a), Spread(b)])` | SYN1 |
| `[a, b]` where the type is a tuple | `Tuple([a, b])` | SYN6 |
| `c ? a : b`, `a && b`, `a \|\| b` | `Cond`, `And`, `Or` | SYN9 |
| a prelude constant | its literal, or a `Call` with no argument | section 7.1, rule 4 |
| an operation on a foreign value; a foreign value where a Canoa type is written | `Foreign`; `ToCanoa`. An optional chain on a foreign value that holds a postfix `!` after its `?.` is lowered as the first row of this table lowers `?.`: `a == null ? null : <rest>` | FFI5a; CD-types-39. `a` is hoisted when it is not stable (section 9.2). The `!` inside the rest is printed `(x ?? cn_trapNull())` (FFI5a, point 1). Every other foreign operation stays one `Foreign` node, printed as written, with the other exceptions of FFI5a, point 1 |

```canoa
// boss.cn
type User = { name: string, boss?: User }

fn bossName(u: User): string {
  return u.boss?.name ?? "none"
}

fn same(a: User, b: User): bool {
  return a == b
}
```

```text
fn bossName(read u: User): string {
  return (u.boss == null ? null : copy(unproved) u.boss!#proved.name) ?? "none"
}

fn same(read a: User, read b: User): bool {
  return cn_eq_User(a, b)
}
```

`u.boss` is stable, so it is read two times and needs no temporary.

#### 10.2.2 Assignments and other statements

| Source | IR | Rule |
| --- | --- | --- |
| `p = v` | `Assign { place: p, op: None, value: v }` | VAL12 (2) |
| `p op= v` | `Assign { place: p, op: Some(op), value: v }`. Each index and key expression of `p` that is not simple is hoisted first | VAL12 (2); `../language/numbers-and-text.md`, section 6, rule 5 |
| `p ??= v` | `if (p == null) { p = v }`, after the hoists of the row above | VAL12 (2) |
| `x++`, `x--` | `x += 1`, `x -= 1` | SYN3 |
| `_ = e` | `Drop(e)` | SYN16 |
| a call as a statement that prints its operand `x` alone: a conversion whose operand already has the result type (`../language/numbers-and-text.md`, section 6.5), and `string(x)` with `x: string` | `Drop(x)` | SYN16; TEST2 (R5-075) |
| every other call, and `await`, `spawn` or `try`, as a statement | `Expr(e)` | SYN16 |
| a statement that reads and writes one shared variable | the statement with `split` | CD-ownership-7 |
| `if (c) { ... } else if (d) { ... } else { ... }` | `If { cond: c, then, els }`; an `else if` is an `If` that stands alone in `els`; with no `else`, `els` is empty | SYN3 |
| `return e`, `return`, `break`, `continue` | `Return`, `Break`, `Continue` | SYN3 |

```canoa
// grid.cn
fn next(): int {
  return 1
}

export fn step(cells: int[], at: int[]): int[] {
  let out = cells
  out[at[0]] += next()
  out[0]++
  return out
}
```

```text
export fn step(read cells: int[], read at: int[]): int[] {
  let out: int[] = copy(unproved) cells
  const cn_t1: int = at[0]
  out[cn_t1] += next()
  out[0] += 1
  return copy(unproved) out
}
```

#### 10.2.3 Bindings and destructuring

| Source | IR | Rule |
| --- | --- | --- |
| `const x = e`, `let x = e` | `Let { local: x, init: e }`; the kind is `Const` or `Let`; `changed` when the local is assigned or changed in place later | VAL2 |
| `const [a, b] = e` | `const t = e` when `e` is not simple; then `const a = t.0; const b = t.1` | SYN1 |
| `const { x, y: w } = e` | `const t = e` when `e` is not simple; then `const x = t.x; const w = t.y` | SYN1 |
| a pattern parameter `fn f([a, b]: Pair)` | a parameter named `Made(PatternParam { index })`, then the bindings of the rows above at the top of the body | SYN1; `../language/interop.md`, CD-interop-47 |
| a typed lambda parameter in a foreign argument position, `(t: Todo) => ...` | a parameter named `Made(PatternParam { index })` with the type `ForeignValue`, then `const t: Todo = to_canoa(<the parameter>)` at the top of the body | `../language/interop.md`, CD-interop-25 |
| a pattern in the head of a `for` | the bindings at the top of the body, from the loop variable | SYN7 |

Each binding from a part is a store (section 6.2). The pass makes the store from a dead temporary a move.

```canoa
// pairs.cn
fn split(): [int, string] {
  return [1, "one"]
}

export fn label(): string {
  const [n, name] = split()
  return `${n}: ${name}`
}
```

```text
export fn label(): string {
  const cn_t1: [int, string] = split()
  const n: int = cn_t1.0
  const name: string = copy(unproved) cn_t1.1
  return `${n}: ${name}`
}
```

#### 10.2.4 Loops

| Source | IR | Rule |
| --- | --- | --- |
| `for (const x of xs)` | `ForEach { binding: One(x), over: xs, kind: Consume }`: the plain form of section 6.2, point 1, where `over` is the temporary itself, or, for a place whose type is neither plain nor a handle, a `Use` of it with `Store(Copy(Unproved))` (a snapshot, point 4). The pass sets `View`, or keeps `Consume` with an `over` that moves or copies with its reason | SYN7, VAL4 |
| `for (const [k, v] of m)` | `ForEach { binding: KeyValue(k, v), over: m }` | SYN7 |
| `for (const [i, x] of xs.entries())` | `ForEach { binding: IndexElem(i, x), over: xs }`. The compiler gives `ForEach { binding: One(x), over: xs }` today, with a counter before the loop that the body reads into `i` and steps first: no list of pairs, and no copy of an element (CD-ir-53) | SYN7, STD1 rule 6 |
| `for (&x of xs)` | `ForEach { binding: One(x), over: xs, kind: Mut(pass) }`; `pass` as for an `&` argument (section 6.2) | VAL6 |
| `for (const c of s)` where `s` is a `string` | `ForEach { binding: One(c), over: s }`: the code points in order | SYN7; `../language/numbers-and-text.md`, section 8.6 |
| `for (const i of a..<b)`, `a..=b`, with `.reversed()` and `.step(s)` | `ForRange { counter: i, range }`. A bound or a step that is not a literal and not a local that the loop does not change is hoisted before the loop | SYN7; VAL12 (1) |
| `for (const x of r)` where `r` is a value of type `Range` | `ForEach { binding: One(x), over: r }` | SYN7 |
| a `for` over a chain of combinators | `ForEach` over a `Chain` with the end `Iterate` (section 10.2.10) | STD1 |
| `while (c) { ... }` | `While` | SYN7 |
| `outer: for ...`, `break outer`, `continue outer` | `label: Some(id)` on the loop; `Break(Some(id))`, `Continue(Some(id))` | SYN7 |

```canoa
// sums.cn
export fn total(rows: int[][], limit: int): int {
  let sum = 0
  outer: for (const row of rows) {
    for (const i of 0..<row.length) {
      if (sum > limit) {
        break outer
      }
      sum += row[i]
    }
  }
  return sum
}
```

```text
export fn total(read rows: int[][], read limit: int): int {
  let sum: int = 0
  outer: for row of copy(unproved) rows #consume {
    const cn_t1: int = @array.length(row)
    for i in 0..<cn_t1 {
      if sum > limit {
        break outer
      }
      sum += row[i]
    }
  }
  return sum
}
```

#### 10.2.5 Match

| Source | IR | Rule |
| --- | --- | --- |
| `match (e) { p => { ... } }` as a statement | `StmtKind::Match` with one `Arm` for each arm | SYN6 |
| `match (e) { p => v, q => { ... } }` as a value | `ExprKind::Match`; an expression arm is `ArmValue::Expr`, a block arm is `ArmValue::Leave` | SYN6 |
| `p if (c) => ...` | `guard: Some(c)` | SYN6 |
| `[a, b]` written as the subject | a `Tuple` subject | SYN6 |
| `p \| q`, `{ x, y }`, `[a, b]`, `.V(a, b)`, `.V`, `null`, `_`, a literal, a name | `Or`, `Record`, `Tuple`, `Variant`, `Variant` with no payload, `Null`, `Wild`, `Lit`, `Bind` | SYN6 |
| a payload field of the subject read inside an arm that narrows it | `Step::Payload { variant, field }` | TYP3 |

```canoa
// shapes.cn
export enum Shape {
  Circle(radius: float),
  Rect(w: float, h: float),
  Empty,
}

export fn area(s: Shape): float {
  return match (s) {
    .Circle(r) => 3.14 * r * r,
    .Rect(w, h) if (w > 0.0) => w * h,
    _ => 0.0,
  }
}
```

```text
export fn area(read s: Shape): float {
  return match s {
    .Circle(r) => 3.14 * r * r,
    .Rect(w, h) if w > 0.0 => w * h,
    _ => 0.0,
  }
}
```

#### 10.2.6 Calls, `&` arguments and default parameters

| Source | IR | Rule |
| --- | --- | --- |
| `f(a, b)` | `Call { callee: Fn(f), args: [Value(a), Value(b)] }`; the argument of an owned parameter is a store | VAL5 |
| `g(x)` where `g` is a function value | `Callee::Value(g)` | TYP6 |
| `f(&p)` | `Arg::Mut(p, pass)`; the index and key expressions of `p` stay in the argument; `pass` is `CopyInOut` when the root of `p` is a shared root (section 6.2) | VAL6; VAL12 (4); section 11.4, rows 15 and 23 |
| a call that leaves out parameters with defaults | `Arg::Default { param, func, ty }` for each left-out parameter, at the position of its parameter: after the written arguments, in parameter order, and before the array of a rest parameter, which every call passes | SYN11; VAL12 (5) |
| `f(1, 2, 3)` with a rest parameter `...xs: int[]` | one `Array` argument `[1, 2, 3]`; a spread argument `...ys` is a `Spread` part of that array. Each part is a temporary, as in an array literal, so the temporaries of a later argument never run before a call in an earlier one | SYN11; VAL12 (1) |
| a call of a generic function | `type_args` and the hidden arguments of section 8.5 | TYP13 |

**Default parameters** (SYN11):

1. Each parameter with a default has a hidden function in the module of the callee, named `Made(DefaultParam { owner, func, index })`. It has no parameter, returns the default value, and its body is the default expression lowered in the file of the callee. It exists for every default, also when every target prints a native default (CD-ir-18). It has the visibility of its function, with `Export` in place of `Public`, so every caller that can name the function can name it, and it is never part of the native API (MOD2; CD-ir-19).
2. `ParamDefault { func, lit, native }`: `lit` is the default when the default is a literal (a number, `bool`, `char`, `string` or `null`). A native default prints `lit`, or a call of `func` when `lit` is `None`.
3. `native` is true after lowering, except for the parameters of an `extern fn` (CD-interop-8) and of a `public` function (CD-interop-47): there the default is always passed at the call, and lowering replaces each `Arg::Default` of a call of such a function by a call of `func`. In the call of a `Spawn`, lowering replaces each `Arg::Default`, also of such a function: with `lit` when it is set, else with a call of `func`, which it hoists after the written arguments (section 9.5).
4. `name?: T` is `name: T? = null` (SYN11): `lit` is `null`.
5. On every target, `legalize` drops an `Arg::Default` when its row prints the native default of that parameter and every later argument of the call is an `Arg::Default` that it drops too (section 11.3, step 2). On TypeScript a hidden argument of the call (section 8.5) counts as a later argument that is not dropped, because TypeScript passes it by position. Kotlin names a hidden argument after a dropped argument, so it does not count there. `legalize` replaces every other `Arg::Default` with a call of `func`. So a native default runs only for a trailing run of left-out arguments, and an argument before the array of a rest parameter is always passed. No `Arg::Default` reaches a printer (section 11.4, row 8; CD-ir-20; V18).

```canoa
// tags.cn
let calls = 0

fn nextId(): int {
  calls += 1
  return calls
}

fn tag(name: string, prefix: string = "id", n: int = nextId()): string {
  return `${prefix}-${n}: ${name}`
}

export fn first(): string {
  return tag("box")
}
```

```text
fn tag(read name: string, read prefix: string = default cn_default_tag_1 #lit "id" #native, read n: int = default cn_default_tag_2 #native): string {
  return `${prefix}-${n}: ${name}`
}

fn cn_default_tag_1(): string {
  return "id"
}

fn cn_default_tag_2(): int {
  return nextId()
}

export fn first(): string {
  return tag("box", default(cn_default_tag_1), default(cn_default_tag_2))
}
```

After `legalize` for Rust the call is `tag("box", cn_default_tag_1(), cn_default_tag_2())`. After `legalize` for TypeScript it is `tag("box")`, and `tag` prints the native defaults `prefix = "id"` and `n = cn_default_tag_2()`. No node then names `cn_default_tag_1`, so `legalize` removes it (section 11.3, step 12). After `legalize` for Kotlin it is `tag("box")` too. After `legalize` for Swift it is the Rust form. `cn_default_tag_2` calls `nextId`, which writes module state, so it is `MainActor`, while `tag` is `Nonisolated`. So `n` gets no native default (section 11.4, row 8), and then `prefix` is not in a trailing run either. `tag` prints `_ prefix: String = "id"` and `_ n: Int`.

**The flush before an `extern fn`** (STR7). Under `cn_main`, the runtime writes the buffer of `print` out before each call of an `extern fn`, when the buffer holds bytes (`../language/execution.md`, section 3.7, flush point 6). A printer derives nothing (TGT7), so lowering writes this flush into the IR: the statement `$Flush()`, a call of `RtOp::Flush` (section 7.4). It stands at the call and not in a wrapper, because a host-form `extern fn` whose result is not `Result<T, Error>` has no wrapper: the call names the host function itself (`../language/interop.md`, sections 3.4 and 3.7). The rules (CD-ir-43):

1. Let `c` be a call of an `extern fn`: a `Call` whose callee names an `Extern` item or an entry `OtherKind::Extern`. Let `s` be the statement that holds `c`. Lowering hoists out of `s`, in the order of evaluation, each part that runs before the call and is not quiet: a part of `before(c, s)`, a `Value` argument of `c`, and an index or key expression of an `&` argument of `c` (section 9.2).
2. Then lowering inserts `$Flush()` right before the statement that holds `c` after these hoists. So the parts run in their order (VAL12), then the flush, then the call. A part that stays between the flush and the call is quiet, and a quiet part writes no bytes. Lowering takes the calls of an item in IR order.
3. When `c` lies in the condition of a `While`, lowering first rewrites the loop by the last row of section 9.3, so the flush runs before each call. When a part that rule 1 hoists lies in a guard, lowering first rewrites the `match` into `if` statements as the rewrite of rows 3, 9 and 24 does (section 11.4); a `match` value is first split by section 9.3.
4. When `c` lies in a conditional part and no hoist splits it, the flush runs also when `c` does not run. Such a flush only writes bytes earlier, so it changes no result (`../language/execution.md`, section 3.7).
5. An `extern fn` used as a value is always the wrap of section 10.2.8. In `spawn f(a)`, where `f` is an `extern fn`, the callee is the wrap of `f`, with the same arguments. So every call of an `extern fn` is a `Call` that names it, and rules 1 to 4 apply to it. In a `spawn` the flush then runs when the task starts (ASY5).
6. In a library the runtime keeps no buffer, so the flush finds no bytes (STR7). `legalize` keeps the order of evaluation (section 11.3), so after it every part between the flush and the call is still quiet.

```canoa
// report.cn
extern fn writeCount(n: int)

fn count(xs: string[]): int {
  print("counting")
  return xs.length
}

export fn report(xs: string[]) {
  writeCount(count(xs))
}
```

```text
extern fn writeCount(read n: int): void host

fn count(read xs: string[]): int {
  @core.print("counting")
  return @array.length(xs)
}

export fn report(read xs: string[]): void {
  const cn_t1: int = count(xs)
  $Flush()
  writeCount(cn_t1)
}
```

`count` calls `print`, so the argument `count(xs)` is not quiet. Lowering hoists it, so the flush writes the line `counting` out before `writeCount` runs.

#### 10.2.7 Record literals and variants

A record literal `{ ... }` with the expected type `T` becomes `Record { ty: T, fields }`. The vector `fields` is in the order of evaluation (VAL12, points 1 and 5; CD-ir-21):

1. the written fields and the spread fields, in the order written;
2. the fields with a default that the literal leaves out, in the order of the type;
3. the optional fields with no default that the literal leaves out, with the value `null`.

| Source | `FieldInit` | Rule |
| --- | --- | --- |
| `name: e` | `value: e`, `from: Written` | VAL12 (1) |
| `{ title }` | `value: title`, `from: Written` | SYN1 |
| `...e` | one field for each field of the type of the literal that the type of `e` has and that no later entry gives, in the order of the type of the literal, at the position of the spread: `value: e.f`, `from: Spread`. When `e` is not stable it is hoisted first, and the fields read the temporary | TYP2; `../language/values-and-ownership.md`, section 9.10 |
| a left-out field with a constant default (VAL8), of a record type of this file | a copy of the constant expression, `from: Default` | VAL12 (5), SYN11 |
| a left-out field with another default, or with any default of a record type of another module | a call of the hidden function `Made(DefaultField { ty, field })` of the declaring module, `from: Default` | VAL12 (5), SYN11; lead decision L9 |
| a left-out optional field | `null`, `from: Absent` | TYP2 |

Step 5 cannot see the default expression of a record type of another module, because the summary holds no default value (`architecture.md`, section 7.3, rule 3). So a literal of such a type calls the hidden function also for a constant default, and only a literal of a record type of the same module copies the constant (`FieldDefault::Constant`; lead decision L9). For this reason every field default has a hidden function in the declaring module, also a constant one. The hidden function of a field default has the visibility of its type, with `Export` in place of `Public`, so every module that writes a literal of the type can call it (CD-ir-19). The hidden function also serves a JSON reader of the type in another module, which TypeScript and Kotlin print (section 8.1, rule 3): a reader gives a missing field its default in the same way as a literal (section 8.3.4, step 4; SYN11). An inline record type is a record with a `Shape` type (PRJ7). `T.V(a, b)` is `Variant { ty: T, variant, payload: [a, b] }`; `.V` with no payload has an empty `payload`.

```canoa
// todo.cn
let lastId = 0

fn nextId(): int {
  lastId += 1
  return lastId
}

export type Todo = { id: int = nextId(), title: string, done: bool = false, note?: string }

export fn make(title: string): Todo {
  return { title }
}

export fn rename(t: Todo, title: string): Todo {
  return { ...t, title }
}
```

```text
export fn cn_default_Todo_id(): int {
  return nextId()
}

export fn cn_default_Todo_done(): bool {
  return false
}

export fn make(read title: string): Todo {
  return Todo { title: copy(unproved) title, id: cn_default_Todo_id() #default, done: false #default, note: null #absent }
}

export fn rename(read t: Todo, read title: string): Todo {
  return Todo { id: t.id #spread, done: t.done #spread, note: copy(unproved) t.note #spread, title: copy(unproved) title }
}
```

The derived items of `Todo` are left out of the sample. `make` copies the constant `false`, because `Todo` is a type of this file. A literal of `Todo` in another module that leaves out `done` calls `cn_default_Todo_done()`.

#### 10.2.8 Lambdas and captures

| Source | IR | Rule |
| --- | --- | --- |
| `(x) => e`, `(x: T): R => { ... }`, `async (x) => ...` | `Lambda`; an expression body is `return e`. When the result type of the lambda is `void`, the expression body is the statement of section 10.2.2 for its form (`Expr(e)` for a call), because `../language/types-and-checking.md`, section 6.5, point 3 drops its value | TYP6 |
| a lambda written as the argument of a `@called` prelude parameter | `class: Direct`; every other lambda is `Value` | VAL7, STD1 |
| a lambda that leaves out trailing parameters of the expected type | `ignored` holds their types | TYP6 |
| the locals of enclosing bodies that the body names | `captures`, in the order of the first use, with the plain form of section 6.2; the pass sets `repr` and each mode | VAL7; `../language/values-and-ownership.md`, section 9.13 |
| a named function `f` as a value | `FnRef { item: f, type_args }` | TYP6 |
| a function value that is not a lambda (a named function, an `extern fn`, a function of the prelude or of `std`, a local, a parameter, a field, a call, a `? :`), as the argument of a `@called` prelude parameter, whatever its count, and at every other place whose expected function type has more parameters (rule 3 of section 5.1 of `../language/types-and-checking.md`: an argument, a binding, an assignment, a `return`, a field, an element, a payload) | the wrap: a `Lambda` with `wrap` set, the parameters that the value takes, `ignored` for the rest, and the result and the `async` mark of the expected type. Its body returns the call of the value with its parameters, under `await` for an `async` value: `Callee::Fn` for a named function or an `extern fn`, `Callee::Intrinsic` for a function of the prelude or of `std`, `Callee::Value` otherwise. Its class is `Direct` when the wrap is itself the argument of a `@called` prelude parameter, and `Value` elsewhere, also inside a `? :`, because two capturing direct closures as the branches of a Rust `if` are E0308. A value that the row of the wrap in section 9.5 names is hoisted first (section 9.2), and the wrap captures the temporary, because a lambda captures variables (VAL7) | TYP6, STD1 rule 5; CD-ir-22 |
| a function of the prelude or of `std`, or an `extern fn`, as a value, at every other place | the wrap, with `ignored` empty. A function of the prelude or of `std` gets it because `FnRef` names only items. An `extern fn` gets it because the flush of section 10.2.6 stands only before a `Call` that names the `extern fn`, so no `FnRef` names an `extern fn` | TYP6; STR7, CD-ir-43 |
| a named function with an owned parameter, or a generic function, as a value | an adapter lambda with `wrap` set; lowering writes it from the facts (`../language/values-and-ownership.md`, section 9.2). Where the wrap is due too, the adapter has the parameters of the expected type, with `ignored` for the rest, and lowering makes no second lambda | VAL5, TYP13, TYP6 |
| a Canoa function value `f` given to foreign code that `../language/interop.md`, section 6.5, rule 4 wraps (only in an IR for TypeScript) | the wrap: a `Lambda` with `wrap` set, the class `Value`, one parameter of the type `ForeignValue` for each parameter of `f`, and the result type of `f`. Its body returns the call of `f`, with the callee of the rows above. The argument for each parameter is a `ToCanoa` of it to the type of that parameter of `f` (a conversion position, `../language/interop.md`, section 6.4, position 3). The value of that `return` is a value given to foreign code, so this row applies to it again. A value that is not stable is hoisted first (section 9.2). At the top of a value of type `F?`, the wrap stands in the branch of a `Cond` that tests the hoisted value against `null`. Where a wrap of the rows above or an adapter is also due for `f`, lowering makes one lambda, with the body of that row and these arguments | `../language/interop.md`, CD-interop-24; FFI5a |

rustc rejects `return e` with a value in a closure whose result is `()` (E0308). swiftc rejects it in a closure whose result is `Void`. So `xs.forEach((x) => stack.pop())` and `xs.forEach((x) => m.delete(x))` take the statement form.

The wrap is written on every target (TYP6; CD-ir-22). Rust, Swift and Kotlin reject a function with fewer parameters where a function type with more is expected. Their native callbacks with an index take one tuple (Rust, Swift) or the index first (Kotlin), so a printer needs a `Lambda` at every `@called` parameter, and it cannot make one (TGT7). A native TypeScript callback passes more arguments than the Canoa callback type. A direct lambda costs nothing on Rust and Swift. After lowering, the argument of a `@called` prelude parameter is always a `Lambda`, so the steps of a chain node always get one (section 10.2.10). A wrap of a computed function value (a local, a parameter, a field, an element, a call or a choice) at a place that is not `@called` is a made function of the file, `cn_adapt<n>`: its parameters are those of the value, then the value itself. One function serves every wrap of the same function type, type parameters and native condition. The value is always read into a temporary, where it stands, and the wrap captures that temporary (CD-ir-52). For the call class of MOD7, the ownership pass reads a `Lambda` with `wrap` as the function value that its body calls (`../language/values-and-ownership.md`, sections 6.2, 9.11 and 9.12). The parameters of a lambda that lowering writes (a wrap, also the wrap of a function value given to foreign code, or an adapter) are locals of the kind `Param` named as temporaries of the item, `Name::Temp` with the prefix `T` (section 9.4), so they never shadow a name of the source.

```canoa
// scores.cn
fn half(n: int): float {
  return float(n) / 2.0
}

export fn halves(xs: int[]): float[] {
  return xs.map(half)
}

export fn counter(): () => int {
  let n = 0
  return () => {
    n += 1
    return n
  }
}
```

After the ownership pass:

```text
export fn halves(read xs: int[]): float[] {
  return @array.map(xs, lambda #direct #wrap #borrowing (cn_t1: int): float ignored(int) captures() {
    return half(cn_t1)
  })
}

export fn counter(): () => int {
  let n: int #cell = 0
  return lambda #value #keeping (): int captures(n #cell) {
    n += 1
    return n
  }
}
```

#### 10.2.9 Templates and text

1. A template becomes `Template { parts }`. Two texts in a row become one text, and an empty text is dropped. Outside an append position, a template with no hole is the literal `Lit::Str` (`../language/numbers-and-text.md`, section 11.1).
2. A hole of a type that is not a number, `bool`, `char`, `string`, or an optional of one of them, holds a call of the text item of its type (section 8.3.3). A hole `float(n)` of an `int` holds `n`, which has the same text, and so does the argument of `print` and of `string`.
3. **Append positions** (STR4): the right side of `+=` on a builder, the argument of `w.write` on a `TextWriter`, and the value that an append form appends. A value there that is not a template becomes a template with one hole. The template gets `append`. A template in append position holds no part that leaves. Lowering hoists out of it each `Coalesce(a, Exit(..))`, each `Try` and each `Match` with an `ArmValue::Leave` arm that is not inside a lambda (section 9.2; a `Coalesce` with an exit and a `Match` use the rows `a ?? <exit>` and `match` of section 9.3, and CD-ir-29 when `a` is simple). So no part leaves after an earlier part is in the buffer (CD-ir-42).
4. **Holes that append.** In every template, a hole that is a call of a Canoa function that returns `string` and that is not `async`, not an `extern fn` and not a call of a function value gets `Call::append`, and so does a call of a text item and of a key with `append_native` (CD-prelude-6). On Rust, Swift and Kotlin every template is written into a buffer, so these calls use the append form (`../language/numbers-and-text.md`, section 11.3). `legalize` clears the marks for TypeScript (row 19).
5. **Builders.** A `let` string with the five conditions of CD-numtext-29 gets `repr: Builder`.
6. **Append-form items** (STR4; CD-numtext-30). For each emitted function that returns `string`, that is not `async` and that is not an `extern fn`, lowering writes an item `AppendForm { of, func }` right after the function; sub-step 3 does the same for each derived text item and each inner text item (section 8.3.3). `func` is named `Made(AppendForm { owner, func })`, where `owner` is the type of a method and `func` the name of `of`; its first parameter is `&cn_out: string` (`Made(Out)`, mode `Mut { repr: Native }`, and its local has `repr` `Builder`), followed by the parameters of `of`; its result is `void`. Its body is form A or form B of CD-numtext-30:
   - Form A, case 1: every `return e` returns a template or a string literal. The body is copied; each `return e` becomes `cn_out += e #append` and `return`.
   - Form A, case 2: every `return` is `return s` for one builder `s` declared outside a loop, with no other read. The body is copied, `s` becomes `cn_out`, `let s = init` becomes `cn_out += init #append`, and `return s` becomes `return`.
   - Form B: `cn_out += `${of(<the parameters>)}` #append` and `return`. The call of `of` has no `append`.
   - An `Exit` with `return` counts for case 1 and case 2 as a `return` statement. In the copy, lowering first hoists each `Coalesce(a, Exit(Return(..)))` that is not inside a lambda (section 9.2). It uses the split of section 9.3 (the row `a ?? <exit>`, and CD-ir-29 when `a` is simple), so the `return` is a statement when the case changes it. Then the case changes each `return`. The new appends are append positions, so rule 3 hoists out of them every other part that leaves, a `match` value whose block arm returns included. The function `of` keeps its `Exit` where rule 3 does not hoist it (CD-ir-23).
7. The append form of a method is a method of the same type. Its visibility is `Export` when `of` is `Export` or `Public`, and `Private` otherwise: a `public` function exports the first form only (STR4; CD-ir-24).
8. Rules 3 to 7 apply when `options.append_forms` is on, and rule 5 when `options.builders` is on. Off, a template in append position is an ordinary value (STR4, ROAD rule 4).
9. **The argument of `print`.** Rust, Swift and Kotlin write the text of the argument of `core.print` inside a closure (`../language/numbers-and-text.md`, section 13.2). Lowering hoists out of that argument each `Coalesce(a, Exit(..))`, each `Try`, each `Match` with an `ArmValue::Leave` arm and each `Await` that is not inside a lambda, as in rule 3. Rule 8 does not turn this rule off (CD-ir-42).

```canoa
// page.cn
fn item(name: string): string {
  return `<li>${name}</li>`
}

export fn page(names: string[]): string {
  let out = "<ul>"
  for (const name of names) {
    out += item(name)
  }
  out += "</ul>"
  return out
}
```

After the ownership pass:

```text
fn item(read name: string): string {
  return `<li>${name}</li>`
}

append_form of item fn cn_item_into(&cn_out: string #builder, read name: string) {
  cn_out += `<li>${name}</li>` #append
  return
}

export fn page(read names: string[]): string {
  let out: string #builder = "<ul>"
  for name of names {
    out += `${item(name) #append}` #append
  }
  out += `</ul>` #append
  return move out
}

export append_form of page fn cn_page_into(&cn_out: string #builder, read names: string[]) {
  cn_out += `<ul>` #append
  for name of names {
    cn_out += `${item(name) #append}` #append
  }
  cn_out += `</ul>` #append
  return
}
```

#### 10.2.10 Chain nodes

With `options.chain_nodes` on, lowering makes one `Chain` node of a receiver, one or more combinators (`filter`, `map`, `flatMap`, `entries` of an array) and an optional end: a reducer (`length`, `join`, `includes`, `some`, `every`, `find`, `reduce`, `count`) or a `for` over the chain (STD1). With no reducer and no `for`, the end is `Collect`.

The printers run the lambdas of a chain in two orders: Rust and Swift run all steps for one element before the next element, and stop at the first result of `find`, `some`, `every`, `includes` or a `break`; TypeScript and Kotlin run each step over the whole array before the next step (STD1). So lowering makes the node only where the two orders give the same result (G1; CD-ir-25):

1. the end is `Collect`, `length`, `join`, `reduce` or `count`, and at most one lambda of the chain, the reducer included, is not quiet, where all the lambdas of the chain that only overflow count together as one lambda that is not quiet; or
2. the end is `includes`, `some`, `every`, `find` or `Iterate`, and every lambda of the chain is quiet.

A lambda is quiet when every expression of its body is quiet (section 9.1) and its body assigns no capture. Lowering judges this before the interval analysis, so every operation on `int` counts as one that may trap, except a `%` whose right operand is an `int` literal other than 0, which cannot trap (`../language/numbers-and-text.md`, section 3.2). A lambda **only overflows** when it is not quiet, its body assigns no capture, and it would be quiet if no `+`, `-` or `*` on `int` outside index position (`../language/numbers-and-text.md`, section 3.3.7) could trap. So its only parts that are not quiet are these operations, and each of them can only trap with `integer overflow`. The trap line holds only the kind (`../language/execution.md`, section 1). So when every other lambda of the chain is quiet, the lambdas write no output and change nothing, and the two orders either both complete with the same result or both trap with `canoa: trap: integer overflow`, whichever operation traps first (CD-ir-25). Every other chain is one call for each method, the plain form (STD1, ROAD rule 4).

```canoa
// stats.cn
export type Todo = { title: string, done: bool }

export fn openCount(todos: Todo[]): int {
  return todos.filter((t) => !t.done).map((t) => t.title).length
}
```

```text
export fn openCount(read todos: Todo[]): int {
  return chain(todos).filter(lambda #direct (t: Todo): bool { return !t.done }).map(lambda #direct (t: Todo): string { return copy(unproved) t.title }).reduce(@array.length)
}
```

Both lambdas are quiet, so the node is legal by point 1 and by point 2.

In `items.filter((it) => (it.qty + round) % 3 == 0).reduce((sum, it) => sum + it.id, 0)`, with `round` a constant, both lambdas only overflow: `% 3` cannot trap, and each `+` on `int` may trap with `integer overflow`. They count as one lambda that is not quiet, so the node is legal by point 1, and `filter` runs in the loop of `reduce`.

#### 10.2.11 Module state, `main`, tests and target forms

| Source | IR | Rule |
| --- | --- | --- |
| a top-level `const x = e` or `let x = e` | an item `State`: `Constant(e)` for a constant initializer, else `Lazy` with the block `{ return e }` | VAL8 |
| a top-level `const [a, b] = e` or `let { x, y: w } = e` | the cell: a private item `State` named `Made(StatePattern { first: "a" })` with the type of `e` and `Constant(e)` or `Lazy`; then one item `State` for each name, in pattern order, with `Part { of: <the cell>, steps }` (`[Elem(0)]`, `[Field(y)]`) | CD-execution-62; CD-ir-35 |
| a read or a write of module state | a place with `Root::State` | VAL8 |
| `export fn main()` of the entry module | the function `main`, and an item `Main` named `cn_main` | MOD3 |
| `test "name" { ... }` | an item `Test` when `options.tests` is on; nothing otherwise | MOD4 |
| `assert(c)`, `assert(c, m)` directly in a `test` block | `if (!c) { fail_test(m, line n) }`; with no message, `m` is `"assertion failed"`; an optional `m` is `m ?? "assertion failed"`. When `m` is not quiet, `c` and `m` are hoisted first, in order | MOD4; CD-execution-45, CD-execution-46, CD-prelude-9 |
| `assertEqual(a, e)` directly in a `test` block | `const t1 = a; const t2 = e; if (!(t1 == t2)) { fail_test(`expected ${inner(t2)}, got ${inner(t1)}`, line n) }`, with the `==` of section 10.2.1 and the inner text of section 8.3.3 | MOD4; CD-prelude-9 |
| `assert` and `assertEqual` anywhere else | the intrinsic call; a failure is the trap `assertion failed` | ERR2, MOD4; CD-prelude-9 |
| `impl T { fn m(self) ... }` | a `Fn` item with `owner: Some(T)` and `method: true`; `self` is parameter 0 | SYN12 |
| `extern fn` (host and inline forms), `extern type` | `Extern`, `ExternType`; the text of each target in `texts` and `natives` | FFI2 |
| a top-level raw block | `Raw` | FFI3 |
| `import`; `import ... from "ts:..."` and the other foreign prefixes | `FileIr::imports`; `FileIr::foreign_imports` | MOD1, FFI4 |
| `export { a, b } from "./m"` | one entry of `FileIr::reexports` for each name (section 4.2, rule 7). A use of `a` in another file names the item of the module that declares it (section 4.2, rule 6) | MOD1, FFI8; CD-types-10 |
| `#if (c) { ... } #else { ... }` | the chosen branch, or `native_if`; in a block, a branch that declares a name in its own scope is one `Scope`; a statement that no path reaches under the branch list is left out | section 3.2 |
| `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)` | `Item::attrs` | SYN13 |

`line n` is the line of the call in its file, from 1. A test is `async` when its body holds `await` (CD-execution-43). The sample shows the IR after the ownership pass: in the plain form the receiver `hits` of `push` would be `#copy-in-out`, because a top-level `let` is a shared root, and the reads of `hits` would be copies before the call.

```canoa
// hits.cn
const limit = 10
let hits: int[] = []

fn count(xs: int[]): int {
  return xs.length
}

export fn hit(n: int): bool {
  if (hits.length >= limit) {
    return false
  }
  hits.push(n)
  return true
}

test "one hit" {
  assert(hit(4), "the first hit")
  assertEqual(count(hits), 1)
}
```

```text
state const limit: int = 10

state let hits: int[] = []

fn count(read xs: int[]): int {
  return @array.length(xs)
}

export fn hit(read n: int): bool {
  if @array.length(hits) >= limit {
    return false
  }
  @array.push(&hits, n)
  return true
}

test #0 "one hit" {
  if !hit(4) {
    fail_test("the first hit", line 18)
  }
  const cn_t1: int = count(hits)
  const cn_t2: int = 1
  if !(cn_t1 == cn_t2) {
    fail_test(`expected ${cn_t2}, got ${cn_t1}`, line 19)
  }
}
```

````canoa
// opacity.cn
extern fn deviceName(): string

ts```
function clamp01(x: number): number {
  return Math.min(1, Math.max(0, x));
}
```

extern fn opacity(level: float): float { ts`clamp01(level)` }
````

```text
extern fn deviceName(): string host

raw ts "function clamp01(x: number): number {\n  return Math.min(1, Math.max(0, x));\n}"

extern fn opacity(read level: float): float inline ts "clamp01(level)"
```

### 10.3 Warning-free forms

The generated code compiles with no warning under the settings of TEST3: TypeScript with `noUnusedLocals` and `noUnusedParameters`, Swift with `-warnings-as-errors`, Kotlin with `-Werror`, and Rust with `-D warnings`. On Rust the root module carries the attributes of TGT3, `#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]` and `#[forbid(unsafe_code)]`, and a module whose output holds a `native_if` also carries `#[allow(unused_mut, unused_imports)]` on its `mod` (TGT3). A program with a warning of `../language/types-and-checking.md`, section 15, builds, and its code must still compile with no warning (TEST2).

TEST2 gives three ways for a form that a target warns about: an error of `canoa check` with a safe fix; a form that lowering (step 5) or `legalize` (step 6) writes; an attribute of the generated file that turns that one warning off. A first value that no path reads takes the third way: on Rust the root attribute allows `unused_assignments` (TGT3), and the other targets do not warn about it. So does `match e {}` around a call whose Rust result type is `Infallible`: below Rust 1.100 rustc reports it as unreachable, and the root attribute allows `unreachable_code` (TGT3). So does a `mut` or an import that only the dropped branch of a `native_if` uses, through the `allow` of its module. The forms below take the second way. The IR carries the warning-free form, so a printer derives nothing (CD-ir-26). Each item names the step that writes the form:

1. **Redundant tests** (step 5). Lowering writes a redundant `a?.b`, `a ?? b` or `a!` (the warning `redundant-null-check`) as `a.b`, `a` or `a`. `a` is never `null`, so the meaning is the same. A value of a type parameter is such an `a` only when the type parameter cannot be bound to an optional type. On a type parameter that can be bound to an optional type, `??` and `!` are errors (`../language/types-and-checking.md`, section 4.6, point 7). A redundant `p!` on a place is the place `p`, with no `Step::Unwrap`, also as the target of `=` or as an `&` argument (section 10.2.1; lead decision L10).
2. **Immutable bindings** (steps 5 and 6). `Local::changed` gives the spelling of a binding (section 4.6, rule 5). Lowering sets it from the source. `legalize` computes it again at its end (section 11.3, step 12), because its rewrites add and remove assignments.
3. **Unused locals, parameters and imports** (step 6). `legalize` finds them at its end and writes the forms of section 11.3, step 12. The root attribute of Rust allows `unused_variables`, but these forms stay, because the other targets need them.
4. **Code after `never`** (step 6). Swift warns about code that no run reaches after an expression of type `never`, and so does rustc without the `allow` of `unreachable_code`; Kotlin and TypeScript do not, and TypeScript needs the code as written (TS2355). `tsc` knows that a call of a declared function of type `never` leaves, and no other expression of that type: an `await`, a call of a function value or the read of an element of a `never[]`. The TypeScript printer writes a statement with such an expression as a `return` of it (TS2366, TS2454). `legalize` rewrites it for Rust and Swift (section 11.4, row 21), so the two targets print the same statements. `legalize` also moves the code after a `NativeIf` with one branch that does not complete (row 21, rule 4).

A conversion whose operand already has, on the target, the native type that the conversion gives needs no form of this list. The rows of `../language/numbers-and-text.md`, section 6 print the operand alone (its rule 8). The printer chooses that row from the types that the node holds (section 12.2, point 5), the counter mark of a range loop and the type table of its target, as it chooses every row, so it rewrites nothing and CD-ir-26 holds. Lowering cannot make the choice: one IR serves every target, and Swift prints `Int64(truncatingIfNeeded: x)` for the node `i64(x)` with `x: int`, where Rust and Kotlin print `x`.

5. **A call statement that prints its operand alone** (step 5). Such a statement is `Drop(x)`, where `x` is the operand (section 10.2.2). kotlinc 2.4.10 reports a statement that is a name or a literal ("expression is unused"). rustc reports the statement `x;` (`path_statements`) and the statement `(x + 1);` ("unused arithmetic operation").

## 11. The capability table and `legalize`

### 11.1 The table

A cell says whether the printer of the target prints the form as it stands in the IR. "No" means that `legalize` rewrites the form for that target (section 11.4). Rows 1 to 15 are rows of TGT7; the numbers are those of this chapter. Rows 16 to 25 are the rows of other forms that TGT7 leaves to this section, row 26 is a row of TGT7 again, and row 27 follows from the exclusivity rule of Swift; the note of each row names the decision that it follows (CD-ir-27). Rows 13 to 15 come from the native orders of `../language/values-and-ownership.md`, section 5.2, and from measurements for this chapter.

| Row | Form | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| 1 | a `match` as a value | no | anywhere | only as the whole value of `return`, of a `Let` or of an `Assign` with no `op`, and only when every arm is `ArmValue::Expr` | anywhere |
| 2 | `return`, `break`, `continue` inside an expression (`Exit`) | no | yes | no | yes |
| 3 | nested patterns | no | yes | yes | no |
| 4 | the place evaluated before the value in `a[i] = v` and `a[i] op= v` | yes | no | yes | yes |
| 5 | literal fields in the order written | no: a fixed key order | yes | no: the order of the declaration | yes |
| 6 | the native pass of an error for `try` | no | yes (`?`) | no | no |
| 7 | `&` on a number, a string, an enum, an optional or a tuple | no | yes | yes | no |
| 8 | a default parameter | yes, but no for a parameter of an optional type or of a type parameter | no | yes, but no for a parameter whose default function is `MainActor` while its function is `Nonisolated` | yes |
| 9 | a string literal as a pattern | yes | yes | no | yes |
| 10 | `native_if` | not in the IR | yes | yes | not in the IR |
| 11 | copy | a generated function | `.clone()` | implicit | a generated function |
| 12 | native derives | none | `Clone`; `Copy` for a plain enum; `PartialEq` for `Equatable`; `Eq` and `Hash` only for an enum without payload | `Equatable` only with no `string` and no float inside; `Hashable` only for an enum without payload | none |
| 13 | the old value read before the value in `p op= v` | yes | no | no | yes |
| 14 | the checks of the place after the value in `a[i] = v` | no | yes | no | no |
| 15 | the checks of an `&` argument after the later arguments | no | no | yes | no |
| 16 | a read of a cell in a statement that writes it (`split`) | yes | no | yes | yes |
| 17 | copy in, copy out (`MutPass::CopyInOut`) | no | no | no | no |
| 18 | a template as a value | yes | yes, with the scratch local `s` | only when every hole is a `string` or an `int` that is not a call with `Call::append` or of an `RtOp` and holds no `Lambda` | yes |
| 19 | append forms and builders | no | yes | yes | yes |
| 20 | a form that reads an operand two times, with an operand that is not simple | no: the scratch locals `x` and `y` | no | no | no |
| 21 | code after an expression of type `never` | yes | no | no | yes |
| 22 | a `Private` item that nothing names | no | yes | yes | yes |
| 23 | a later argument that reads a place overlapping an `&` argument or a `&self` receiver of the same call, or holds an `&` access of such a place | yes | no | yes | yes |
| 24 | a guard in an arm whose pattern binds a name | no | yes | yes | no |
| 25 | a `break` without a label in an arm of a `match` statement leaves the loop | yes | yes | no | yes |
| 26 | the object that `p.f = v` changes read after the value | no | yes | yes | no |
| 27 | two `&` places of one call that are apart below one `!`, in one payload, below a field that the type holds itself, or in one element | yes | yes, with a pattern (CD-ownership-49) | no | yes |

Notes on the rows:

- Row 1 on Swift: a Swift `switch` expression has one expression in each case, so an arm that leaves (`ArmValue::Leave`) needs the statement form (TGT7).
- Row 4 is VAL12, point 2, and the E1 sample of VAL12. Rust evaluates the value of `=` and of `op=` before the place.
- Row 7 holds every type whose `&` parameter is `MutRepr::StoreBack`: every type except a record (an inline record included), an array, a map, a set and a `TextWriter`, which pass themselves on every target (VAL6). So it holds a number, `bool`, `char`, `string` (TypeScript; Kotlin uses `Builder`), an enum, an optional, a tuple, a value of a type parameter, `Bytes`, and every other opaque or foreign type.
- Row 8: TypeScript runs a native default only for `undefined`, and a Canoa caller can pass `null` to an optional parameter and to a parameter whose type is a type parameter bound to an optional type (TGT2, `null` rule 4; TGT7).
- Row 13: Swift and Rust evaluate the value of `p op= v` before they read `p` (`../language/values-and-ownership.md`, section 5.2).
- Row 14: the TypeScript store form `xs[i] ?? cn_indexTrap(); xs[i] = v;` tests before it evaluates `v`. The Swift form `xs[cnIndex(i, xs.count)] = v` and the Kotlin form `xs.set(i, v)` with its check run the test before `v` too (measured for this chapter with Swift 6.4.2: the order of the output was `i`, the check, `v`). Rust evaluates `v` first (row 4) and then indexes.
- Row 15: TypeScript, Rust and Kotlin test the place of an `&` argument where the argument stands; Swift tests it when the access starts, after the later arguments, through the runtime accessors of `../targets/swift.md`, section 7.6, whose `_modify` runs there (`../language/values-and-ownership.md`, section 5.2; R5-070).
- Row 16 follows VAL7 and TGT3 (CD-ownership-7): a Rust cell is borrowed for the whole statement. rustc 1.100.1 panicked with "RefCell already mutably borrowed" on `c.borrow_mut().push(c.borrow()[0])`, and with "RefCell already borrowed" on `*c.borrow_mut() = vec![c.borrow()[0] + 10]`.
- Row 17 follows VAL6: no target has copy in, copy out; every `CopyInOut` becomes a store into a temporary, an access in place and a store back. The first store is a copy only when the type of the place is neither plain nor a handle (lead decision L15).
- Rows 18 and 19 follow STR4 (`../language/numbers-and-text.md`, sections 11.1 to 11.3): TypeScript keeps a template literal and `+=` on strings, Swift writes a template value with statements unless row 18 leaves it a value, and only Rust, Swift and Kotlin have append forms.
- Row 18 on Swift: a `string` hole and an `int` hole have the same text in a Swift interpolation `\(e)` as in Canoa. A `float` hole does not, because its `description` is not the text of NUM5, and every other hole keeps the writer too. A hole with `Call::append` writes into a buffer, and so does a call of an `RtOp` (`Quote` and `Builtin` print a call that takes the writer); the body of a `Lambda` may take more than one line, which an interpolation does not allow (swiftc: "cannot find ')' to match opening '(' in string interpolation"). With the templates of two benchmarks as interpolation in place of the writer, `reducer-in-place` took 0.043 s in place of 0.049 s at size 3,000,000, and `map-cache` 0.65 s in place of 0.79 s at n = 3,000,000 (measured on 2026-12-21). The owner chose the interpolation of `string` and `int` holes on 2026-12-21 (conflict C22 of `../../tests/diagnostics/conflicts/README.md`; CD-ir-47); the other exclusions follow from the forms above.
- Row 20 follows VAL12, point 1: rule 6 of `../language/numbers-and-text.md`, section 6, and its section 1.1.
- Row 21 follows TEST2, its second way (R1-072): the rule for code after `never` of `../language/types-and-checking.md`, section 15, and the move of the code after a `NativeIf` (rule 4 of the row).
- Row 22 follows TEST2, TEST3 and TOOL2: `tsc` with `noUnusedLocals` rejects an unused declaration that is not exported. `tsc` 7.0.2 gave TS6133 for an unused derived function of a private type, and TS6196 for the private type that only that function named. The other targets accept such a declaration under TEST3. Kotlin prints such an item, but step 12 of `legalize` still removes a JSON item that nothing names on Kotlin, because TOOL2 gives a JSON codec only to the module that uses it there (section 8.1, rule 3; CD-ir-44).
- Row 23 follows VAL13 (`addLen(&todos[0], todos.length)` is legal) and VAL12, point 4. rustc takes the `&mut` borrow of an `&` argument, and of an indexed receiver, where it stands, and holds it to the end of the call. So a later argument that reads an overlapping place is E0502 (rustc 1.100.1: `add_len(&mut todos[0], todos.len() as i64)`, `cn_rt::push(&mut xs, xs.len() as i64)`, `v[0].push(v.len())`), and a later `&mut` borrow of it is E0499 (`bump(&mut s.n, g(&mut s))`, `xs.push(h(&mut xs))`). A `&self` receiver with no `Index`, `Entry` or `Unwrap` step of a method of the source is a method call with autoref (`c.add(k)`). Rust takes a two-phase borrow there, so a later read of the receiver needs nothing (`c.add(c.n)` compiles), but a later `&mut` borrow is still E0499 (`c.add(g(&mut c))`). Places that do not overlap need nothing either (`bump(&mut s.n, s.m)` compiles).

- Row 24 follows SYN3 and SYN6: the bindings of a pattern belong to its guard, and a guard is any `bool` expression. Section 4.7 makes the bindings of an arm before its guard. TypeScript prints a `match` statement as an `if` chain (`../targets/typescript.md`, section 7.5; CD-ts-23). There a guard stands in the test of its arm and runs before the bindings of the arm exist. A guard that reads a binding then reads a name of the scope around the `match`. `tsc` 7.0.2 gives TS2304 ("Cannot find name 'w'") when no such name exists, and with a parameter `w` the output compiles and takes the wrong arm. A guard that changes the matched value then changes a binding that Canoa copies before the guard (`../language/values-and-ownership.md`, section 9.9). With `fn bump(&b: Box): bool`, which adds 10 to `b.n`, `match (b) { { n, tag } if (bump(&b)) => n, _ => 0 }` gives 1 in Canoa and on Swift, and 11 in the chain (R5-047). Kotlin declares no pattern name before a guard condition, so a Kotlin 2.2 guard condition also runs before the bindings: the same sample gives 11 with the guard condition and 1 with the labeled block (kotlinc 2.4.10). A printer does not put the binding expressions into the guard (TGT7). Rust and Swift make the bindings of a pattern before its guard (`if` in a Rust arm, `where` in a Swift `case`).

- Row 25 follows TGT7: the printer makes no label. In Swift an unlabeled `break` in a `case` ends the `switch`, and the loop goes on. swiftc 6.4.2 compiled `for x in xs { switch x { case .a: n = n &+ 1; case .b: break; case .c: n = n &+ 100 } }` with no warning. Over `[.a, .b, .c, .a]` it gave 102, where Canoa gives 1. With `cn_l1: for` and `break cn_l1` it gave 1, with and without `-default-isolation MainActor`. A `continue` in a `case` continues the loop. An unlabeled `break` inside `cn_l1: do { ... }` leaves the loop when no `case` encloses the block, and ends the `switch` when a `case` does (102). TypeScript is yes because it prints a `match` as an `if` chain (`../targets/typescript.md`, CD-ts-23). rustc 1.100.1 (`match`), Kotlin 2.4.10 (`when`) and Node 26.14.0 (the `if` chain) leave the loop. All were measured for R5-064.

- Row 26 is VAL12, point 2: the store comes after the value. JavaScript and the JVM evaluate `state` in `state.n = f()` first and keep the object. When `f` gives `state` a new value, the store goes into the old object and is lost (measured with Node 26.14.0 and Kotlin 2.4: `state` kept the 5 that `f` wrote, where Canoa gives 7). Rust evaluates the value first, and Swift starts the access after the value.
- Row 27: Swift reaches a part of an optional, of a payload, of an `indirect` field and of an array element through an accessor, and an access through an accessor is an access of the whole value. swiftc 6.4.2 rejects two of them in one call: "overlapping accesses to 'r.q'", and "inout writeback to computed property 'next' occurs in multiple arguments to call". Two stored fields of a struct are apart (`swap(&r.a.v, &r.a.u)` compiles).

- Row 8 on Swift follows ASY3. swiftc 6.4.2 rejects a native default that calls a `@MainActor` function on a `nonisolated` function and on a `nonisolated static` one ("main actor-isolated default value in a nonisolated context"). It also rejects one on a `nonisolated(nonsending)` function ("main actor-isolated default value in a caller isolation inheriting-isolated context"). It accepts the same default on a `@MainActor` function, and the same call written at the call (measured for R5-065, both isolation modes). The caller of such a function is `MainActor`, because a left-out argument is a call of the default function (`../language/types-and-checking.md`, section 16, point 1).

### 11.2 The rows in code

```rust
// canoa_lower
/// One row of the capability table (section 11.1). A `bool` is true where the target prints the form.
pub struct Caps {
    pub target: Target,
    pub match_value: MatchValue,         // row 1
    pub exit_in_expr: bool,              // row 2
    pub nested_patterns: bool,           // row 3
    pub place_before_value: bool,        // row 4
    pub fields_in_written_order: bool,   // row 5
    pub native_try: bool,                // row 6
    pub mut_value: MutValue,             // row 7
    pub default_params: DefaultParams,   // row 8
    pub string_patterns: bool,           // row 9
    pub native_if: bool,                 // row 10
    pub copy: CopyForm,                  // row 11
    pub derives: Derives,                // row 12
    pub old_value_first: bool,           // row 13
    pub store_check_after_value: bool,   // row 14
    pub mut_check_after_args: bool,      // row 15
    pub cell_reads_in_writes: bool,      // row 16
    pub copy_in_out: bool,               // row 17
    pub template_value: TemplateValue,   // row 18
    pub append_forms: bool,              // row 19
    pub reads_operand_twice: bool,       // row 20
    pub code_after_never: bool,          // row 21
    pub unused_private_items: bool,      // row 22
    pub mut_reads_after: bool,           // row 23
    pub bound_guards: bool,              // row 24
    pub break_in_match_arm: bool,        // row 25
    pub object_after_value: bool,        // row 26
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MatchValue { Nowhere, WholeValue, Anywhere }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MutValue { Native, StoreBack, StoreBackStringBuilder }

/// Row 8. `NotOptional` (TypeScript): a native default, except for a parameter whose type is optional or is a type parameter.
/// `NotMainActor` (Swift): a native default, except for a parameter whose default function is `MainActor`
/// while its function is `Nonisolated` (ASY3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DefaultParams { None, NotOptional, NotMainActor, All }

/// Row 18. `StringAndIntHoles` (Swift): a template value only when every hole is a `string` or an `int` that is not a
/// call with `Call::append` or of an `RtOp` and holds no `Lambda` (section 11.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TemplateValue { StringAndIntHoles, All }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyForm { Function, Clone, Implicit }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Derives { None, Rust, Swift }

pub static TS: Caps = Caps {
    target: Target::Ts, match_value: MatchValue::Nowhere, exit_in_expr: false, nested_patterns: false,
    place_before_value: true, fields_in_written_order: false, native_try: false,
    mut_value: MutValue::StoreBack, default_params: DefaultParams::NotOptional, string_patterns: true,
    native_if: false, copy: CopyForm::Function, derives: Derives::None, old_value_first: true,
    store_check_after_value: false, mut_check_after_args: false, cell_reads_in_writes: true,
    copy_in_out: false, template_value: TemplateValue::All, append_forms: false, reads_operand_twice: false,
    code_after_never: true, unused_private_items: false, mut_reads_after: true,
    bound_guards: false, break_in_match_arm: true, object_after_value: false,
};

pub static RUST: Caps = Caps {
    target: Target::Rust, match_value: MatchValue::Anywhere, exit_in_expr: true, nested_patterns: true,
    place_before_value: false, fields_in_written_order: true, native_try: true,
    mut_value: MutValue::Native, default_params: DefaultParams::None, string_patterns: true,
    native_if: true, copy: CopyForm::Clone, derives: Derives::Rust, old_value_first: false,
    store_check_after_value: true, mut_check_after_args: false, cell_reads_in_writes: false,
    copy_in_out: false, template_value: TemplateValue::All, append_forms: true, reads_operand_twice: false,
    code_after_never: false, unused_private_items: true, mut_reads_after: false,
    bound_guards: true, break_in_match_arm: true, object_after_value: true,
};

pub static SWIFT: Caps = Caps {
    target: Target::Swift, match_value: MatchValue::WholeValue, exit_in_expr: false, nested_patterns: true,
    place_before_value: true, fields_in_written_order: false, native_try: false,
    mut_value: MutValue::Native, default_params: DefaultParams::NotMainActor, string_patterns: false,
    native_if: true, copy: CopyForm::Implicit, derives: Derives::Swift, old_value_first: false,
    store_check_after_value: false, mut_check_after_args: true, cell_reads_in_writes: true, copy_in_out: false,
    template_value: TemplateValue::StringAndIntHoles, append_forms: true, reads_operand_twice: false,
    code_after_never: false, unused_private_items: true, mut_reads_after: true,
    bound_guards: true, break_in_match_arm: false, object_after_value: true,
};

pub static KOTLIN: Caps = Caps {
    target: Target::Kotlin, match_value: MatchValue::Anywhere, exit_in_expr: true, nested_patterns: false,
    place_before_value: true, fields_in_written_order: true, native_try: false,
    mut_value: MutValue::StoreBackStringBuilder, default_params: DefaultParams::All, string_patterns: true,
    native_if: false, copy: CopyForm::Function, derives: Derives::None, old_value_first: true,
    store_check_after_value: false, mut_check_after_args: false, cell_reads_in_writes: true,
    copy_in_out: false, template_value: TemplateValue::All, append_forms: true, reads_operand_twice: false,
    code_after_never: true, unused_private_items: true, mut_reads_after: true,
    bound_guards: false, break_in_match_arm: true, object_after_value: false,
};

/// The row of a target.
pub fn caps(target: Target) -> &'static Caps {
    match target {
        Target::Ts => &TS,
        Target::Rust => &RUST,
        Target::Swift => &SWIFT,
        Target::Kotlin => &KOTLIN,
    }
}

/// Step 6: rewrites exactly the forms that the row cannot print (section 11.3).
pub fn legalize(ir: &FileIr, caps: &Caps) -> FileIr { let _ = (ir, caps); todo!() }
```

A unit test asserts that `caps(t).target == t` for each target, and that each field equals its cell in the table of section 11.1.

### 11.3 The steps of `legalize`

`legalize` copies its input and rewrites the copy in these steps, in this order (CD-ir-28). Steps 1 to 10 run only for the rows whose cell in `caps` is "no", except step 2. Its call part (section 10.2.6, rule 5) runs on every target, because no printer prints an `Arg::Default`. Step 11 sets the native derives of the row, step 12 runs on every target, and step 13 runs on Rust and Swift. Each rewrite keeps the order of evaluation of section 4 (VAL12). Each made node has the origin `Made` with the span of the node that caused it. A temporary has the prefix `T` unless the rewrite names another one, and it gets its final number in step 12.

1. Row 17: copy in, copy out.
2. Row 8: left-out arguments.
3. Rows 2 and 6: exits and `try` inside expressions.
4. Row 1: `match` values.
5. Rows 3, 9 and 24: `match` statements. A `match` value that one of these rows rewrites is first hoisted by the rule of row 1. On TypeScript, step 4 has already hoisted every `match` value. Then row 25 rewrites a `break` without a label in an arm of a `match` statement.
6. Rows 13, 4, 14, 26, 5, 15, 23 and 16, in this order: the native orders.
7. Row 7: `&` parameters.
8. Rows 19 and 18: append forms, builders and template values.
9. Row 20 and the scratch locals of section 9.4.
10. Row 21: code after `never`.
11. Row 12: native derives (section 8.4), on the declarations, on the derived items and on the entries `OtherKind::Derived`. On Rust and Swift the JSON items of structural types and of named types of other modules get `native` too (section 8.1, rule 3), except the items of section 8.4, rule 5. For a named type with type arguments whose JSON items are not native by that rule, the step adds the writer and the reader that the rule gives, and each call of the JSON item of the type then names them.
12. **Clean-up**, on every target:
    1. `changed` and `unused` are computed again for every local and every hidden parameter.
    2. The forms of unused locals are written.
    3. Row 22: unused private items are removed. On TypeScript the hidden arguments of a call whose `ts_json` is `Stringify` are removed first, because `JSON.stringify(x)` takes no writer (section 8.3.4). On Kotlin only JSON items are removed (section 8.1, rule 3). The `EntryCheck` items follow section 4.3, rule 11 instead: on Kotlin `legalize` removes every one, and on TypeScript, Rust and Swift row 22 removes each one that no entry conversion of a kept item calls.
    4. The entries of `others` that nothing names are removed, and the rest get their order again (section 4.2, rule 6). The Canoa imports are computed again, and the unused names of foreign imports are removed. On TypeScript each foreign name and each re-exported name gets its kind.
    5. Temporaries and labels get their numbers (section 9.4).
    6. `legal_for` becomes `Some(caps.target)`.
    7. The validator runs (section 13).
13. **Long blocks**, on Rust and Swift, after the clean-up and before the validator (CD-ir-49). In a block that holds 100 or more `Let` statements, each shortest run of statements that starts with a `Let` and holds every read and every write of the locals that it declares goes into a `Scope`. A run has at most 64 statements. A local with a longer life stays in the block, and the next run starts after it. On Swift, a run may end with such a `Let` when its value is a call of a declared function and the local is a constant of the program with no representation of its own (no cell, no counter, no function type): the `Let` then stands before the scope with no value, and the last statement of the scope assigns it, so the temporaries of the value end with the scope (`let x: T; do { ...; x = f(t) }`). An alias of a part of module state that stays in the block keeps a guard on Rust to the last statement that names it, or an alias of it (`../targets/rust.md`, section 7.5, rule 6). No run holds that statement and a statement after it, because the guard would then live to the end of the scope and a write of the state in the scope would trap. The order of the statements and the numbers of the temporaries stay as they are.

    The step exists for the time of swiftc and rustc. swiftc 6.4.2 needs time that grows with the cube of the number of locals that live to the end of one block: 100 calls with 4 temporaries each took 5.5 s with `-Onone`, 200 took 45.6 s. Measured on one module of small functions and a `main` that calls each of them (user seconds, before and after the step):

    | Functions | swiftc `-typecheck` | swiftc `-Onone -g` | swiftc `-O` | rustc `-O` |
    | --- | --- | --- | --- | --- |
    | 224 | 1.6, 1.3 | 62, 4.8 | 18, 18 | 11, 11 |
    | 448 | | | | 45, 25 |
    | 700 | 12, 2.1 | more than 580, 14 | 75, 50 | 145, 47 |

    Kotlin and TypeScript do not need the step: kotlinc and tsc take time in proportion to the number of functions.
14. **One read of an element**, on TypeScript, before the other steps, with ownership on (CD-ir-50). A run of statements that starts with a `Let` whose value reads the place `xs[i].f` first and that ends with an `Assign` to the same place, with only literals, locals, operators and reads of that place in between, is the form of `xs[i].f op= v`. A `Let` of `alias xs[i]` goes before the run, and the reads and the store name its field: `const t = xs[i]`, `t.f = t.f + v`. The run executes no other code, so `xs[i]` is the same object at the store.
15. **A new value in a new optional**, on Rust, before the other steps, with ownership on (CD-ownership-46). An argument of the type `V` for a read-only parameter of a type parameter whose type argument is `V?` stands in a new optional. When it is a temporary with a value of its own, which the body names only there and in the block of its `Let`, it gets the mark `Store(Move)`; the printer copies each other one.
16. **Row 27**, on Swift, before the other steps (CD-ir-56).
17. **Temporaries with one use**, on every target, before step 12, with ownership on (CD-ir-57). The value of a temporary of the prefix `t` goes back to the one place that reads it, in a later statement of the same block, when the move cannot be seen:
    - A value of only literals, reads of locals of a shared type that never change, and operators and constructors that cannot trap may go to any such place, also into a part that runs only on some paths. A read of the cell of a shared variable is not such a value. On Rust and Swift the type of the local is plain, because a later store can move any other value out of it.
    - Any other value goes only into the next statement that is left, only into a part that always runs, and only when no part that runs before it conflicts with it (section 9.1).
    - On every target the value can be a number, a `bool`, or a new record, variant or tuple of the first kind. On Swift and Kotlin it can also be any value of a shared type, a call of a Canoa function with only read-only arguments included. TypeScript takes each type, and also a template and a new array. Rust takes no call, because an argument can hold a borrow.
    - A form that can read an operand two times takes only a literal or a whole local. A value with a `<` or a `>` does not go into a list with commas, because TypeScript and Kotlin read `f(a < b, c > (d))` as type arguments. A native argument of a generic function stays a temporary. An expression that goes back has at most 16 levels, and 6 on Swift.
18. **Records that no code changes**, on TypeScript and Kotlin, before step 17, with ownership on (CD-ir-58). A `Private` record or enum with no type parameters, of the class owned, becomes shared heap, with an entry in `FileIr::unchanged`, when the file proves that no part of a value of it changes. Then no store of a whole value is a copy, and a new value of such a type takes a list of an old one as a second name. A type stays owned when one of these holds:
    - The type can be reached from an item that is not `Private`, or the file has native code (a raw block, a foreign import, an `extern fn` of its own or from another file).
    - An `Assign`, an `&` argument, an `&` parameter or an `&` loop goes to a value of the type or through one.
    - A part of an owned type leaves a value of the type without a copy, and does not go into a value of another such type: a result, an argument that the function keeps, an element, a capture. A local that holds such a part follows the same rules, and so does a binding of a pattern or of a loop.
    A type that stays owned can take the proof away from another type, so the rules repeat until nothing changes. The list of copies does not change (V8, VAL9): it is a list of the program, not of a target.
19. **The last form of a labeled `match`**, on every target, after step 17, with ownership on (CD-ir-59). Where the statement after the block is the `return` of its result, each arm returns its value, and the temporary, the label and the jumps go away. The name of the subject goes away when the subject is a whole local of an enum type and neither of the two changes. On Rust and Swift the enum must also be plain.
20. **Records that stand in an `Rc`**, on Rust, before step 17, with ownership on (CD-ir-60). A `Private` record with no type parameters, of the class shared heap or owned, with no function value inside, gets `rust_shared` when the program copies it and the file changes no part of a value of it. The marks stay as they are: a `copy` of such a record is one increment. The conditions are:
    - No `Assign`, `&` argument or `&` loop goes through a field of the type, no item that is not `Private` reaches the type, the file has no native code, and no constant of the module makes a value of it.
    - A copy reaches the type: a `copy` mark or a spread of a list, a map or a set with the type inside, or a `copy` of one value of the type or around it when the class is owned. A part that moves out of a record with `rust_shared` counts as such a copy.
    - That copy can run many times. It stands in a loop, or in a function that a loop, a function value or another module calls, directly or through other functions. A body that ends with a `return` leaves its loop, so it runs one time for each call. A count costs one allocation for each new value, and a program that makes many values and copies one of them would lose.
    A record gets `rust_lists` when a list field of it goes by a `copy` into a list field of another such record, or comes from one. The temporary between the two fields goes away. By the same rule one `string` field gets its bit in `rust_texts`, and the other `string` fields of the record stay as they are, because each count is one more allocation.

    A text or the result of a function gets its count only when no value of the records is made with more loops around it than the copy, those around the calls of the function too. A loop that makes many records for each copy would lose.

    A `Private` function that is not `async`, has no type parameters and gives a `T[]` or a `T[]?` is in `counted_results` (CD-ir-62) when a `return` of it is the `copy` of a list field of such a record, reached from a local, and repeated code has a call of it whose list the caller only reads. That is a `Let` of the call where no use of the local changes, moves or captures the list, matches on it, or gives it to a generic function. The records that the lists come from get `rust_lists`. A function that the file uses as a value is not in the set. A temporary between the call and the name goes away.
21. **The index work of a loop**, on TypeScript and Kotlin, after step 17, with ownership on (CD-ir-61). LLVM does the same by itself for Rust and Swift.
    - **One check for `c[i] += v`.** An `Assign` stores to `c[i]`, where `c` is a whole local and `i` is a local or a literal. The same place is the first thing that the value reads, or the first thing that a `Let` before the `Assign` reads. Between that read and the store stand only `Let` statements, and nothing there calls a function, changes a value or has an effect; it may trap. So `c` has the same length at the store, and the store does not check `i` again (`IndexCheck::passed`). TypeScript checks in the read. Kotlin checks before it, in the `Let` of a new local with `LocalRepr::Position(c)`, which the read and the store use.
    - **A product that a loop does not change.** A `*` on `int` with a mark other than `Checked`, whose operands are literals or whole locals that never change and that stand before the loop, goes into a temporary before the loop. It never traps, so a loop with no round only computes it for nothing. Equal products of one loop share the temporary. The inner loop comes first, so a product goes out of each loop that does not change it.

The rules of step 12:

- **`changed`.** A local is changed when a node assigns it or changes it in place (an `Assign` to its root, an `&` access of its root, a `&self` receiver of its root) at a point where it can already hold a value: after a `Let` with an initializer, after another assignment on some path, or inside a loop whose body does not hold its `Let`. A local whose `Let` has no initializer and that every path assigns at most one time is not changed. A parameter is changed when the body assigns it or changes it in place.
- **`unused`.** A local is unused when no node reads it. An `Assign` with no `op` to the whole local is not a read; an `Assign` with an `op` is one (Swift counts it as a read too; measured). A parameter, a loop variable and a hidden parameter that no node reads get `unused`, and the printers write the forms of section 4.6.
- **The forms of unused locals.** The `Let` of an unused local becomes `Drop(init)` when the initializer is not quiet, and is removed otherwise. Each `Assign` with no `op` to it is rewritten in the same way with its value. An unused pattern binding becomes `Pattern::Wild`. A local that no node declares any more stays in the table of its item; no printer writes it.
- **Copies.** A copy that goes with an unused item, an unused local or code that cannot run has no entry in `FileIr::copies` any more (V8). `canoa check --copies` reads the entries of step 5, so its list still shows the copy. The entry of an argument that only Rust copies has no mark (section 6.2, point 7), so it stays, and it is never taken for the entry of a copy around it.
- **Row 22.** On TypeScript, an item of visibility `Private` is removed when no kept item names it (TEST2, TEST3, TOOL2). The kept items are the items that are not `Private`, `Main`, the tests and the raw blocks, and every item that a kept item names: through an `ItemRef`, a `Root::State`, a `StateInit::Part`, a `Type::Named` of its declaration, or a derived item of section 8. An item that the source wrote is also kept when its name occurs in a raw text of TypeScript as a maximal run of the characters `[A-Za-z0-9_$]` (the rule of FFI4; `../language/interop.md`, section 5.3, rule 4). The removal repeats until no item is removed. On Kotlin the same walk removes only JSON items: the kept items are every item that is not a JSON item, and every JSON item that a kept item names. So Kotlin, like TypeScript, prints only the JSON items that the module uses, and not the unused writer and reader of a named type of the file (TOOL2; section 8.1, rule 3).
- **Imports.** `FileIr::imports` holds, for each Canoa module, one `ImportName` for each entry of `others` of that module and for each declaration of that module whose name the printed text writes, in the order of their first occurrence in IR order; the modules follow the order of their first name. A module with no name has no import. A type that a declaration file declares has no module in the output (TGT6; section 8.1, rule 4), so `imports` holds no name of the prelude or of a `std` module. The printer writes the runtime name of such a type, and imports it as its target chapter says. The printed text writes the name of an entry where a node names it as a callee, a `FnRef`, a `Root::State` or the function of an `Arg::Default`, except a derived item with `native` (section 8.4); on TypeScript and Kotlin also where a `HiddenArg`, also one inside the `hidden` of another, or an entry of `copy_fns` names it (TYP13; section 8.2). It writes the name of a declaration in the type of a local, a parameter, a result and a type argument, and in the other places that its target chapter lists (a record or variant literal on Rust, Swift and Kotlin). The set must be exact, because an import that the printed text does not use is a warning on TypeScript and Rust under TEST3. A name of a foreign import of the target is used when a `ForeignOp::Name` names it, when it is the first part of the name of a `ForeignOp::As`, or when an `extern type` entry or a raw text of the target names it; a raw text or an entry names a name when the name occurs in it as a maximal run of the characters `[A-Za-z0-9_$]` (FFI4; `../language/interop.md`, section 5.3, rule 4). A name that nothing uses is removed. An import whose names were all removed is removed on every target, TypeScript included (FFI4). An import that never had names (`import Foundation`) stays. An import from `ts:global` is removed, because it is never written (FFI4). A name from `ts:global` is never renamed (FFI4: `as` there is the error `global-rename`), so its `ForeignOp::Name` holds the native name, which is also its Canoa name, and the printer needs no import to write it. On TypeScript each name gets its kind (FFI4): `TypeOnly` when only the names of `ForeignOp::As` nodes and `extern type` entries use it, else `Value`; the printer writes the two kinds as two declarations (section 12.4). On TypeScript each entry of `reexports` gets its kind too: `TypeOnly` when `is_type` holds, else `Value` (section 4.2, rule 7; FFI8).

### 11.4 The rewrites

Each rewrite below names its row, its target cells, the rule, and a sample in the text form (section 5), before and after.

#### Row 1: a `match` as a value

Targets: TypeScript; Swift where the match is not the whole value of `return`, of a `Let` or of an `Assign` with no `op`, or where an arm is `ArmValue::Leave`.

Rule: hoist the `Match` (section 9.2). Step 4 of the hoist writes the split of section 9.3 (the `match` row) instead of `const t = x`: an `ArmValue::Expr` arm `v` becomes the block `{ t = v }`, and an `ArmValue::Leave` arm keeps its block. The new `Match` is a statement, and rows 3, 9 and 24 apply to it.

```text
// before
const label: string = describe(match n { 0 => "none", _ => "some" })
// after
let cn_t1: string
match n {
  0 => { cn_t1 = "none" }
  _ => { cn_t1 = "some" }
}
const label: string = describe(cn_t1)
```

#### Row 2: `return`, `break` and `continue` inside an expression

Targets: TypeScript, Swift.

Rule: hoist each `Coalesce(a, Exit(..))` (section 9.2). Step 4 of the hoist writes the split of section 9.3 (the row `a ?? <exit>`), and the node becomes `t!#proved`. When `a` is simple, the split uses `a` itself and no temporary: `if (a == null) { <exit> }`, and the node becomes `a!#proved` (CD-ir-29).

```text
// before
const i: int = at ?? return "no item"
// after
if at == null {
  return "no item"
}
const i: int = at!#proved
```

#### Rows 3, 9 and 24: patterns and guards that the row cannot print

Targets: row 3 on TypeScript and Kotlin, when an arm has a nested pattern (section 4.10); row 9 on Swift, when a pattern holds a string literal at any depth; row 24 on TypeScript and Kotlin, when an arm has a guard and its pattern binds a name. A `match` value that this rewrite takes on Kotlin or Swift is first hoisted by the rule of row 1 (section 11.3, step 5). The whole `match` statement is rewritten (CD-ir-30):

```text
const t = <subject>                        // left out when the subject is simple and every guard is quiet
cn_l: {
  if <test(p1, t)> {                       // an arm with no guard
    <binds(p1, t)>
    <B1>
    break cn_l                             // left out when B1 does not complete
  }
  if <test(p2, t)> && <g2> {               // a guard; p2 binds no name
    <B2>
    break cn_l                             // left out when B2 does not complete
  }
  if <test(p3, t)> {                       // a guard; p3 binds a name
    <binds(p3, t)>
    if <g3> {
      <B3>
      break cn_l                           // left out when B3 does not complete
    }
  }
  ...
  unreachable
}
```

1. When the subject is a `Use` with `Read`, the `Let` of `t` holds the same place with `Store(Alias)`: `t` is a view of the subject for the block.
2. `test(p, e)` is the test of pattern `p` on the stable expression `e`, and `binds(p, e)` the bindings, by this table. An optional subject whose pattern is not `null`, `_` or a binding is tested with `e != null` first, and its parts read `e!#proved`.

   | Pattern `p` | `test(p, e)` | `binds(p, e)` |
   | --- | --- | --- |
   | `_` | `true` | none |
   | a binding `x` | `true` | `const x = e`, with the mark of the binding |
   | a literal `l` | `e == l`; a string compares by `==` (STR5) | none |
   | `null` | `e == null` | none |
   | `.V` | `e is .V` | none |
   | `.V(p1, ..., pn)` | `e is .V && test(p1, e.V.f1) && ... && test(pn, e.V.fn)` | the binds of each part, in order |
   | a tuple or a record pattern | the `&&` of the tests of the parts, on `e.0`, `e.1`, or `e.f` | the binds of each part, in order |
   | `p1 \| ... \| pn` | `test(p1, e) \|\| ... \|\| test(pn, e)` | for each name `x`: `const x = test(p1, e) ? <x in p1> : ... : <x in pn>` (CD-types-52: each alternative binds the same names) |

   A `true` operand of `&&` is left out.
3. The guard of an arm whose pattern binds no name is the last operand of the test (the arm of `p2` above). The guard of an arm whose pattern binds a name is the condition of an inner `if` after the bindings, and the inner `if` holds the body and the `break` (the arm of `p3` above). When the test of such an arm is `true`, its bindings and the inner `if` stand in a `Scope`, so that a later arm can bind the same name. Both forms keep the order of section 4.7: the test, the bindings, the guard. So the guard reads its bindings as written, also inside a lambda, and a binding that the guard may change is copied before the guard runs (`../language/values-and-ownership.md`, section 9.9). An arm with no guard has no guard operand and no inner `if`.
4. The last arm whose test is `true` and that has no guard is written with no `if`: its bindings and its body end the block, and the arms after it are dropped. Then no `unreachable` follows. On TypeScript the last arm has this form also when it has no guard, its test is only `e is .V` (or an `||` of such tests), and the arms with no guard, whose tests are of the same kind, name every variant of the enum (CD-ir-51).
5. A `Moved` binding becomes `View`, and `consumed` is dropped: `t` holds the subject for the whole block, so a view of a part of it is valid.
6. A `Labeled` block that no `break` names is replaced by its body when no `Let` of a local whose name is a `Name::User` stands directly in it, and by a `Scope` with that body otherwise (CD-ir-30). By rule 4 the bindings of the last arm and the declarations of its body stand directly in the block. Spliced, they join the block around the `match`, also out of a branch that was written into its block. A later declaration of the same name in that block is legal Canoa, because an arm is a scope, and the output fails: tsc 7.0.2 gives TS2451 and swiftc 6.4.2 gives 'invalid redeclaration' (run for R2-001). A loop loses its label, a written one included, when no `break` or `continue` names it: rustc gives the warning `unused label`, an error under `-D warnings`.

```text
// before (Swift, row 9)
match cmd {
  "stop" => { halt() }
  s if s.startsWith("go ") => { run(s) }
  _ => { }
}
// after
cn_l1: {
  if cmd == "stop" {
    halt()
    break cn_l1
  }
  scope {
    const s: string = cmd
    if @string.startsWith(s, "go ") {
      run(s)
      break cn_l1
    }
  }
}
```

The last arm `_` has an empty body and ends the block. `cmd` is simple and the guard is quiet, so there is no `t`. The arm `s` binds a name and has a guard, and its test is `true`, so its binding and the inner `if` stand in a `scope` (rule 3). Swift prints the `scope` as `do { }`. swiftc 6.4.2 with `-warnings-as-errors` compiled this form and ran it. A TypeScript sample for row 24, the `area` function of section 10.2.5 after row 1:


```text
// before (TypeScript, row 24)
let cn_t1: float
match s {
  .Circle(r) => { cn_t1 = 3.14 * r * r }
  .Rect(w, h) if w > 0.0 => { cn_t1 = w * h }
  _ => { cn_t1 = 0.0 }
}
return cn_t1
// after
let cn_t1: float
cn_l1: {
  if s is .Circle {
    const r: float = s.Circle.radius
    cn_t1 = 3.14 * r * r
    break cn_l1
  }
  if s is .Rect {
    const w: float = s.Rect.w
    const h: float = s.Rect.h
    if w > 0.0 {
      cn_t1 = w * h
      break cn_l1
    }
  }
  cn_t1 = 0.0
}
return cn_t1
```

The TypeScript printer gives the second arm as `if (s.kind === "Rect") { const w: number = s.w; const h: number = s.h; if (w > 0) { cn_t1 = w * h; break cn_l1; } }`. The printed function passes `tsc` 7.0.2 and 6.0.3 under the settings of `../targets/typescript.md`, section 2.3. It returns 3.14, 6, 0 and 0 for a circle of radius 1, a 2 by 3 rectangle, a -2 by 3 rectangle and `.Empty`, on Node 26.14.0, Node 24.22.1 and Bun 1.4.5 (R5-047).


#### Row 25: a `break` in an arm of a `match`

Target: Swift. Rule: take each `Break(None)` that stands at any depth of the block of an arm of a `Match` statement, when that `Match` stands inside the loop that the `break` leaves (the innermost loop around the `break`, V6). A `break` inside a loop that stands in the arm leaves that inner loop. So it counts only for a `Match` inside that inner loop. When the loop has no label, it gets a new made label `Name::Label` (section 9.4), which step 12 numbers. The `Break` names the label of the loop; a source label is kept and named. A `Continue` needs nothing, because a Swift `continue` in a `case` continues the loop. A `break` inside a `Labeled` block that replaces its own `match` (rows 3 and 9, or flush rule 3 of section 10.2.6) needs nothing for that `match`, because no `switch` is printed for it. It still counts when that block stands at any depth of an arm of another `Match` statement inside the loop. Row 2 has run before (step 3), so this row sees the `if (a == null) { break }` of row 2. Rows 1, 3 and 9 have run too, so every `Match` that is left prints as a `switch`.

```text
// before
for x of xs {
  match x {
    .A => { n += 1 }
    .B => { break }
    _ => { }
  }
}

// after (Swift)
cn_l1: for x of xs {
  match x {
    .A => { n += 1 }
    .B => { break cn_l1 }
    _ => { }
  }
}
```


#### Row 4: the place before the value

Target: Rust.

Rule: in an `Assign`, with or without `op`, hoist each index and key expression of the place that conflicts with the value (section 9.1), simple or not. A simple one conflicts with the value only when the value writes its root, as in `xs[i] = f(&i)`. Rust then evaluates the value, and the place reads only parts that the value does not change.

```text
// before
grid[next()] = f()
// after
const cn_t1: int = next()
grid[cn_t1] = f()
```

#### Row 5: literal fields in the order written

Targets: TypeScript, Swift.

Rule: for each field `k` of a `Record`, in vector order: when a later field `m` of the vector comes earlier in the declaration of the type and the values of `k` and `m` conflict, hoist the value of `k` (section 9.2). After this every pair of fields whose native order differs from the vector order is free of conflicts.

```text
// before: the type declares `id` before `title`
Todo { title: askTitle(), id: nextId() }
// after
const cn_t1: string = askTitle()
Todo { title: move cn_t1, id: nextId() }
```

#### Row 6: `try`

Targets: TypeScript, Swift, Kotlin.

Rule: hoist each `Try(e)` (section 9.2). Step 4 of the hoist writes `const t: R = e; if (t is .Err) { return R'.Err(move t.Err.error) }`, where `R` is the type of `e` and `R'` the result type of the nearest function or lambda. The node becomes `t.Ok.value`: the `if` leaves on `.Err`, so `t` is narrowed to `.Ok` after it (TYP9).

```text
// before
const n: int = try parse(s)
// after
const cn_t1: Result<int, Error> = parse(s)
if cn_t1 is .Err {
  return Result<string, Error>.Err(move cn_t1.Err.error)
}
const n: int = cn_t1.Ok.value
```

#### Row 7: `&` parameters

Targets: TypeScript, Kotlin.

The callee:

1. Each `ParamMode::Mut` parameter whose type is in row 7 gets `repr: StoreBack`. On Kotlin a parameter of type `string` gets `repr: Builder` instead, and its local gets `LocalRepr::Builder` (VAL6).
2. A function with a result that is not `void`, or with two or more `StoreBack` parameters, returns a **holder** (VAL6): a record named `Made(Holder { owner, func })`, with the type parameters of the function, the field `Made(HolderField(None))` (`result`) for a result that is not `void`, and one field `Made(HolderField(Some(i)))` (`p<i>`) for each `StoreBack` parameter at position `i`. `legalize` adds its declaration to `FileIr::decls` of the file that declares the function and of every file that calls it. In the file that declares the function, a `Type` item for it follows the function, with the visibility of the function (CD-ir-31).
3. A function with the result `void` and one `StoreBack` parameter returns the value of that parameter, and its result type becomes the type of the parameter.
4. Each `return e` of the function becomes `return H { result: e, p<i>: <the parameter> ... }`, or `return <the parameter>` by point 3. When the body completes, such a `return` is added at its end.

Points 1 to 3 apply to the heads of `FileIr::others` too, so the caller of a function of another module knows its store-back parameters, its holder and its result. The holder of such a function is named after the head: `owner` is the type of a method, `func` its name.

The caller, for a call `c` with `StoreBack` arguments, in statement `s`:

1. Hoist each index and key expression of the places of these arguments that is not simple (section 9.2).
2. Hoist `c` (section 9.2), unless it is the whole expression of an `Expr` statement; then the statement becomes `const h = c`.
3. Each such argument becomes a `Value` argument that reads its place.
4. After the statement of `c`: `<place_i> = h.p<i>` for each such argument in argument order, or `<place> = h` by point 3. Each of these stores moves the value, or is `Plain` for a plain type. The value of `c` in `s` becomes a `Use` of `h.result`.
5. On Kotlin, an `&` argument of type `string` whose place is not a builder becomes a builder temporary first: `let t: string #builder = <place>`, the call takes `&t`, and `<place> = move t` follows.

Section 14 shows this rewrite on `take` and `sell`.

#### Row 8: default parameters

Targets: point 1 on Rust, on TypeScript for a parameter of an optional type or of a type parameter, and on Swift for a parameter whose default function is `MainActor` while its function is `Nonisolated`; point 2 on every target.

1. The declaration: `ParamDefault::native` becomes false for each parameter whose default the row cannot print.
2. The call: section 10.2.6, rule 5. An `Arg::Default` that is not dropped becomes `Value(Call { callee: Fn(func) })`.

```text
// before
tag("box", default(cn_default_tag_1), default(cn_default_tag_2))
// after, Swift (`cn_default_tag_2` is `MainActor`, `tag` is `Nonisolated`)
tag("box", cn_default_tag_1(), cn_default_tag_2())
// after, Kotlin
tag("box")
// after, Rust
tag("box", cn_default_tag_1(), cn_default_tag_2())
// after, TypeScript
tag("box")
```

A conformance case (TEST1) prints `string(keep<int?>(null))` with `fn keep<U>(u: U = trap("no value")): U { return u }`. It prints `null` on the four targets. A native TypeScript default trapped there (Node 26.14.0, Bun 1.4.5).

For a callee of another module, whose head in `others` holds no default, `legalize` decides whether the row prints the native default from the head and from the `others` entry of `func`, which carry the types and `isolation` (section 4.2, rule 6).


#### Row 13: the old value before the value

Targets: Rust, Swift.

Rule: when the read of the old value of the place of `p op= v` (with the checks of the place) and the value `v` conflict (section 9.1), the statement becomes `const t = <place>; <place> = t <op> v`. The `Binary` takes the `mark` and the `scratch` of the `Assign`. The index and key expressions of the place are simple (section 10.2.2), so the place can be read again. Rows 4 and 14 then apply to the new `Assign`.

```text
// before (f changes xs)
xs[i] += f()
// after
const cn_t1: int = xs[i]
xs[i] = cn_t1 + f()
```

#### Row 14: the checks of the place after the value

Targets: TypeScript, Swift, Kotlin.

Rule: when the place of an `Assign` with no `op` has an `Index`, an `Entry` or an `Unwrap` step that is not `proved`, and the value is not quiet, hoist the value (section 9.2).

```text
// before
xs[i] = f()
// after
const cn_t1: int = f()
xs[i] = cn_t1
```

#### Row 26: the object that a store changes

Targets: TypeScript, Kotlin.

Rule: when the place of an `Assign` is a part of a variable that other code can assign (a `State` root with a step, or a step after the `Cell` of a local), and the value may change that variable, hoist the value (section 9.2). The value may change it when it runs a function, a function value or an initializer that may write the variable by the facts of step 4 (MOD7). The ownership pass writes the spans of these assignments into `FileIr::place_changes`; without the pass, each value that runs code of the program is hoisted. No other name of the variable needs the rule: an `&` parameter whose variable the callee can reach by its name goes in and out through a copy (VAL6). (CD-ir-54)

The value of a store is often the use of a temporary: lowering makes it for a place with an `Index`, an `Entry` or an `Unwrap` step (row 14). The ownership pass can put the place of the temporary back into the store (a forwarded view, `../language/values-and-ownership.md`, section 9.8), and then `st[0] = K[0]` reads `st` before the first use of `K` again. So the pass also writes the span into `place_changes` when the program can see that order: (CD-ir-55)

- the initializer of a lazy binding that the value uses may change the variable of the place;
- the place has a check that may trap, and that initializer may write output, read input or trap;
- the place and the value both have a check that may trap, and the two traps have different texts (`xs[9] = none!`).

In every other case the value stays in the store, with no temporary.

```text
// before (`renew` assigns `state`)
state.n = renew()
// after
const cn_t1: int = renew()
state.n = cn_t1
```

#### Row 27: two `&` places below one accessor

Target: Swift.

Rule: two `&` places of one call, `&self` receiver included, conflict when they have one root and a step on the way that both share is an `Unwrap`, a `Payload`, an `Index`, an `Entry` or an `indirect` field, or when the step where they part is a `Payload` or an `indirect` field. The root of the variable of a `for (&x of P)` is the root of `P`, and its way starts with the steps of `P` and an `Index`. (CD-ir-56)

1. The places are taken in the order of the arguments, first those whose type is not plain. A place that conflicts with none of the places taken before stays. Each other place `p` goes out and in: `let t = alias p` before the call, `&t` as the argument, `p = move t` after it. The first store is no `Move`, because `p` is read again: the Swift printer ends a local with a `move` out of its payload. For a plain type both stores are `Plain`, and for a handle the first one is `Share`.
2. When the type of `p` is an array, `p = []` follows the first store. So `t` is the only owner of the list, and a change of it copies no element.
3. A value of another type that is neither plain nor a handle stays in `p` during the call, so its first change copies it. The ownership pass writes a `CopySite` for it, with the reason `CopyInOut` and the target Swift. It has no mark (section 6.2, point 7).
4. When a place that goes out has a check that may trap, the checks of the arguments and of the places before it run first, as `_ = <place>`. So the traps keep their order (`../language/values-and-ownership.md`, section 5.2).

```text
// before
swap(&r.q!.a, &r.q!.b)
// after
let cn_t1: int = r.q!.b
swap(&r.q!.a, &cn_t1)
r.q!.b = cn_t1
```

#### Row 15: the checks of an `&` argument

Targets: TypeScript, Rust, Kotlin.

Rule: for each `Arg::Mut` whose place has an `Index`, an `Entry` or an `Unwrap` step that is not `proved`, hoist each later argument of the call that is not quiet (section 9.2).

```text
// before
bump(&counts[i], next())
// after
const cn_t1: int = next()
bump(&counts[i], cn_t1)
```

#### Row 23: later uses of the place of an `&` access

Target: Rust.

Rule: for each `Arg::Mut` of a call, with the place `p`:

1. Hoist each later argument of the call that holds an `&` access of a place that overlaps `p` (VAL4, Overlap; section 9.2).
2. When Rust borrows `p` before the later arguments, also hoist each later argument that reads a place that overlaps `p`, quiet or not. Rust borrows `p` first for an `&` argument, for a `&self` receiver whose place has an `Index`, an `Entry` or an `Unwrap` step, and for the receiver of an intrinsic (`changes_receiver`), because the Rust form of some intrinsics passes `&mut xs` to a function of the runtime, as `cn_rt::push(&mut xs, v)` does. Any other `&self` receiver takes a two-phase borrow (section 11.1, note on row 23). An argument that the function keeps, and the key of an entry on the way to a place that a statement changes, may read `p` through a view: `cut(&xs, x.name)` with `const x = xs[0]`, and `m.get(v.name)!.tags.push(t)` with a `v` of `m`. For the ownership pass, the temporary of such a value lives up to and with the call or the assignment. So it is no other name of a part of `p`, and it gets a value of its own (`../language/values-and-ownership.md`, section 9.11, point 2).

```text
// before
addLen(&todos[0], @array.length(todos))
// after
const cn_t1: int = @array.length(todos)
addLen(&todos[0], cn_t1)
```

#### Row 16: reads of a cell in a statement that writes it

Target: Rust.

Rule: in a statement with `split`, hoist each value child of a node that writes a root, when the child reads that root: the value of an `Assign`, the index and key expressions of its place, and the other arguments of a call with an `Arg::Mut` or a `&self` receiver. Then `split` becomes false. The child is a new value, so the temporary owns it, and no borrow of the cell lives across the write (CD-ownership-7).

```text
// before: `visits` is a cell
visits = visits + 1 #split
// after
const cn_t1: int = visits + 1
visits = cn_t1
```

#### Row 17: copy in, copy out

Targets: all.

For an `Arg::Mut(p, CopyInOut)` of a call `c` in statement `s`, in argument order:

1. Hoist `c` (section 9.2), unless it is the whole expression of an `Expr` statement or the whole initializer of a `Let`. Call `s1` the statement that now holds `c`.
2. In `s1`, hoist each index and key expression of `p` that is not simple, then each later argument of `c` that is not quiet.
3. Insert before `s1`: `let t: T = <p as a store>`, where `T` is the type of `p`. The store is `Plain` for a plain type and `Share` for a handle. For every other type it is `Copy(CopyInOut)` when the ownership pass ran, and `Copy(Unproved)` when `options.ownership` is off: the pass did not decide the access, so its copy keeps the reason of the plain form (section 6.2, point 3; `../language/values-and-ownership.md`, section 9.2). `legalize` adds no `CopySite`. When the pass ran, it wrote the entry of each `&` access with `CopyInOut` whose place has a type that is neither plain nor a handle (section 6.2, point 7). A `Plain` or `Share` store is not a copy, so it has no entry (lead decision L15). With `options.ownership` off, the access has no entry.
4. The argument becomes `Arg::Mut(t, InPlace)`.
5. Insert after `s1`: `<p> = move t`. For a plain type this store is `Plain`: `<p> = t`, as in the sample below.

For a loop `for (&x of P)` with `Mut(CopyInOut)`:

1. Hoist each index and key expression of `P` that is not a literal. A simple local can change in the body, so it is hoisted too.
2. The exits and `try` inside expressions of the body that leave the loop become statements by the rewrites of rows 2 and 6, on every target.
3. The loop becomes `let t: T = <P as a store>`, then the loop over `t` with `Mut(InPlace)`, then `<P> = move t`. `T` is the type of `P`, and the store follows step 3 of the call form: `Copy(CopyInOut)` when the ownership pass ran, and `Copy(Unproved)` when `options.ownership` is off.
4. In the body, `<P> = move t` is inserted before each `Return`, and before each `Break` and `Continue` that names a loop around this one. The value of such a `Return` is hoisted before the store back, so it is evaluated while the loop still holds `t`.

```text
// before: `stock` is a top-level `let`, a shared root
const ok: bool = take(&stock.count #copy-in-out, k)
// after
let cn_t1: int = stock.count
const ok: bool = take(&cn_t1, k)
stock.count = cn_t1
```

#### Row 18: a template as a value

Target: Swift. On Rust the template keeps its place, and `legalize` sets `Template::scratch.s` to a new scratch local with the prefix `S`.

Rule: hoist each `Template` that has no `append` and a hole that is not a `string` or an `int`, a hole that is a call with `Call::append` or a call of an `RtOp`, or a hole that holds a `Lambda` (section 9.2). Step 4 of the hoist writes `let w: string #builder = ""` and `w += <the template, with append>`, where `w` has the prefix `W`, and the node becomes `move w`. The Swift printer writes the `Let` of a builder as `var cn_w1 = CnWriter(capacity: c)` and `move` of a builder as `cn_w1.finish()` (`../language/numbers-and-text.md`, section 11.1). Every other `Template` keeps its place: its holes have the same text in a Swift interpolation as in Canoa, so the Swift printer writes it as a string literal with its text parts escaped as in a literal and `\(e')` for each hole, where a hole that is a template gives its parts (`../targets/swift.md`, section 7.7). A template with no hole is a plain string literal (CD-ir-47).

```text
// before: `k` is an `int`, `name` a `string`, `price` a `float`
const line: string = `sold ${k} of ${name} at ${price}`
const label: string = `sold ${k} of ${name}`
// after
let cn_w1: string #builder = ""
cn_w1 += `sold ${k} of ${name} at ${price}` #append
const line: string = move cn_w1
const label: string = `sold ${k} of ${name}`
```

The Swift printer writes the last line as `let label: String = "sold \(k) of \(name)"`.

#### Row 19: append forms and builders

Target: TypeScript.

Rule: remove every `AppendForm` item; set every `Call::append` and `Template::append` to false; set every `LocalRepr::Builder` to `Plain`. The TypeScript printer then prints a template with one hole and no text as the expression of the hole when that expression has the TypeScript type `string`: a `string`, a `char` through `String.fromCodePoint`, the optional of one of them, or a call that returns `string`. A hole of a number, a `bool`, or the optional of one of them keeps the template literal (`../targets/typescript.md`, section 7.9, rule 1; CD-ts-18).

```text
// before
out += `${item(name) #append}` #append
// after
out += item(name)
```

#### Row 20: forms that read an operand two times

Targets: all.

Rule: for each node whose printed form (the tables of `../language/numbers-and-text.md`) reads an operand two times, when the operand is not simple:

1. On TypeScript, a number or `bigint` operand gets the scratch local `x` (the first operand) or `y` (the second): the form stores it there first, left to right. When only one operand of the form is not simple, the other one gets its scratch local too, so that both are read in order.
2. Every other such operand is hoisted (section 9.2). An operand that is the place prefix of an index form is not hoisted: its index and key expressions that are not simple are hoisted, and the prefix is then read again with the same value.
3. On TypeScript and Kotlin a loop over the code points of a string reads the string in each step. When the string is not simple, it is hoisted first into a temporary with the prefix `S` (`../language/numbers-and-text.md`, section 8.6; CD-numtext-33).

Then `legalize` sets the other scratch locals of section 9.4 that the printed form names (`t`, `p`, and `i` and `s`), and inserts the `Let` statements of TypeScript.

```text
// before (TypeScript)
total = a * price(i)
// after (TypeScript)
let cn_t1: int = 0
let cn_t2: int = 0
let cn_t3: int = 0
let cn_t4: int = 0
total = a * price(i) #scratch(t: cn_t1, p: cn_t2, x: cn_t3, y: cn_t4)
```

The four `Let` statements stand at the start of the body.

#### Row 21: code after `never`

Targets: Rust, Swift.

1. `Return(Some(e))` where `e` has the type `never` becomes `Expr(e)`.
2. The statements of a block after a statement that does not complete (section 4.7, rule 3) are removed.
3. A statement `s` that holds an expression `n` of type `never` outside every conditional part becomes: `Drop(q)` for each expression `q` of `before(n, s)` that is not quiet, in order, then `Expr(n)`. The rest of `s` is removed.
4. When one branch of a `NativeIf` does not complete and the other completes, the statements after the `NativeIf` in its block move to the end of the branch that completes.

In rule 3, the call of an `Await` or a `Spawn` is not `n`: the `Await` is (`await stop()`), and a `Spawn` completes. Rules 1 to 3 are the forms that `../language/types-and-checking.md`, section 15, leaves to this chapter. Rule 4 is the form of TEST2 for code after a branch of `#if` that does not complete (CD-ir-41).

```text
// before
log(describe(x), q.fail())
cleanup()
// after
_ = describe(x)
q.fail()
```

A branch that declares a name holds it inside its `Scope` (section 3.2, rule 4), so the statements that rule 4 moves meet no name of the branch. Without rule 4, `#if (debug) { return 1 } return 2` fails TEST3 in a debug build: swiftc 6.4.2 gives 'code after 'return' will never be executed', and rustc 1.100.1 gives 'unreachable statement' when the root `allow` does not hold `unreachable_code`. The moved form compiles with no warning in both build modes (run for R2-001). Temporaries get their numbers in step 12, after this rule, so V12 holds.

#### Row 22: unused private items

Target: TypeScript. The rule is in section 11.3, step 12.

```text
// before: `tag` prints the native default "id" (section 10.2.6), so no node names the hidden function
fn cn_default_tag_1(): string {
  return "id"
}
// after: the item is removed
```

#### Rows 10, 11 and 12

Rows 10 and 11 need no rewrite: `native_if` is never in an IR that TypeScript or Kotlin prints (section 3.2), and the printer spells each copy by section 12.4. Row 12 sets the bits of section 8.4.

### 11.5 What holds after `legalize`

The validator checks these conditions after `legalize` (section 13, V14). A unit test of `canoa_lower` builds, for each row and each "no" cell, an IR with the form, runs `legalize`, asserts that the condition holds, and compares the text form of the result with an inline snapshot (TEST2). There is no interpreter of the IR (TEST7, point 1): that the rewrite keeps the meaning is shown by the conformance cases of the native orders, which run the printed programs on the four targets (VAL12, point 6; TEST1).

| Row | Condition after `legalize` for a "no" cell |
| --- | --- |
| 1 | no `ExprKind::Match`; on Swift, only as the whole value of `return`, of a `Let` or of an `Assign` with no `op`, with only `ArmValue::Expr` arms |
| 2 | no `ExprKind::Exit` |
| 3 | every pattern is flat; on Swift a `consumed` `match` also has flat patterns, with no guard and no or-pattern, and each of its new locals is a pattern binding |
| 4 | no index or key expression of the place of an `Assign` conflicts with its value |
| 5 | no two fields of a `Record` whose vector order differs from the order of the declaration have values that conflict |
| 6 | no `ExprKind::Try` |
| 7 | no `ParamMode::Mut` of a row-7 type with `repr: Native`; no call passes such a parameter as `Arg::Mut` |
| 8 | no `Arg::Default`, on every target (V18); `native` is false on every default that the row cannot print |
| 9 | no `Pattern::Lit(Lit::Str(_))` |
| 13 | no `Assign` with an `op` whose old value read and value conflict |
| 14 | no `Assign` with a checked place and a value that is not quiet |
| 15 | no argument after a checked `Arg::Mut` that is not quiet |
| 16 | no `split` |
| 17 | no `MutPass::CopyInOut` |
| 18 | no `Template` with no `append`, outside an append position, with a hole that is not a `string` or an `int`, a hole that is a call with `Call::append` or a call of an `RtOp`, or a hole that holds a `Lambda` |
| 19 | no `AppendForm` item, no `append` mark, no `Builder` |
| 20 | every operand that a printed form reads two times is simple or has its scratch local; when one operand of a form is not simple, both have one, so that the operands keep their order |
| 21 | no statement after a statement that does not complete; no `Return(Some(e))` with `e` of type `never`; no statement after a `NativeIf` one of whose branches does not complete |
| 22 | no `Private` item that no kept item names |
| 23 | no argument after an `Arg::Mut` holds an `&` access of a place that overlaps its place; no argument after an `&` argument, a `&self` receiver of an intrinsic or a `&self` receiver with an `Index`, `Entry` or `Unwrap` step reads a place that overlaps its place |
| 24 | no arm of a `Match` has both a guard and a pattern that binds a name |
| 25 | no `Break(None)` at any depth of an arm of a `Match` statement that stands inside the loop that the `break` leaves |
| 26 | no `Assign` to a part of a variable whose value may change the variable |
| 27 | no two `Arg::Mut` of one call conflict |

## 12. Printers

### 12.1 What a printer gets

A printer is the function `emit(ir: &FileIr, options: &EmitOptions) -> Output` of its emitter crate (`architecture.md`, section 11.3). It gets:

1. An IR that `legalize` prepared for its target: `ir.legal_for == Some(target)`. `emit` asserts this first. Any other IR is an internal error (CN0001).
2. `EmitOptions` (`architecture.md`, section 11.3; TOOL2): the name space of a conformance case, the test build, the Vite switch, the layout of the check folder of stage B, the build mode, which only the Kotlin printer reads, for the debug check of FFI10, and, in the emit of the entry module of a program on Rust, Swift and Kotlin, whether the program uses async (`EmitOptions::uses_async`; ASY6). The build mode is an input of step 6 and never of the IR (section 3.2). A printer reads the switches of step 5 only from `FileIr::options` (CD-ir-2). `EmitOptions::tests` equals `FileIr::options.tests`, because the client sets the second from the first (`architecture.md`, section 12.4, step 10).

It reads nothing else: no HIR, no types of step 3, no facts, no other file (TGT7, TOOL3, invariant 6).

### 12.2 What a printer may assume

The validator checks each of these after `legalize` (section 13), so a printer tests none of them:

1. **Rows.** Every node is a form that its row prints (section 11.5).
2. **Order.** The native order of every node is its order of evaluation. The printer writes the children of a node in IR order and adds no temporary.
3. **Names.** Every local, label, temporary and made item has its name and number. The name tables of the target give the text (section 12.5).
4. **Marks.** Every mark of section 6 has its final value for the target: the stores, the cells, the `&` representations, the native defaults and derives, the scratch locals, the isolation, `changed`, `unused` and the import kinds.
5. **Types.** Every expression and local has a type in `FileIr::types`, `FileIr::classes` gives its class, and `FileIr::copy_fns` holds every copy function that a copy needs.
6. **Keys.** Every intrinsic exists on the target. Every `match` on `Intrinsic`, `RtOp` and `JsonOp` in the printer lists every variant and has no `_` arm (STD2).

A printer has no rewriting code and reports no diagnostic. When an assumption does not hold, the printer panics; the panic is CN0001 (`architecture.md`, section 16).

### 12.3 What a printer writes

`emit` returns `Output { files, meta }` (`architecture.md`, section 11.3). The files of one module start with the header line of PRJ6. Every printer writes a position comment `// <path>:<line>` before the attributes of each top-level item, made items included, and of each function or method inside a type (CD-architecture-45). `meta` (`ModuleMeta`) records what step 7 needs: the module, the source path, the runtime parts that the file uses, the field names of its shapes, on Rust and Swift the shapes that need a JSON codec, whether it has `main`, for each test its name, the line of the keyword `test` and whether it is `async` (`TestMeta`), whether the file holds a `spawn` (`spawns`, a copy of `FileIr::spawns`), whether it holds `native_if`, and on TypeScript the declaration form of the module for the mirror of FFI8.

**The shapes that need a JSON codec.** On Rust and Swift the JSON codec of an inline record type is in the project file of PRJ7, one time for the build unit (TOOL2; section 8.1, rule 3; lead decision L12). A shape needs a codec when the legalized IR holds a JSON item of it: an item `Derived` of the kind `JsonWrite` or `JsonRead` whose type `of` is a `Type::Shape` of that shape. Such an item is `native` (section 8.4), so the printer does not print it, except an item of section 8.4, rule 5, which the printer prints as a private function. The Rust and Swift printers write the field names of each such shape into `ModuleMeta::json_shapes`, one time each, in the order of `FileIr::shapes`. The TypeScript and Kotlin printers leave `json_shapes` empty, because there the codec of a shape is a private item of the module that uses it. Step 7 writes one codec for each list of field names in the `json_shapes` of all modules. The codec is generic over the field types, as the declaration of the shape is (PRJ7; `architecture.md`, section 11.4). (CD-ir-46)

For each function with `Vis::Public` the printer writes two native functions (CD-interop-37 of `../language/interop.md`, section 10.1): the native entry, with the `public` name, the native signature and the entry conversions, and the body, the function itself with the name `cn_b_<name>`. The body has the visibility of `Vis::Export` (`../language/interop.md`, section 10.1, rule 4). A call of a `public` function from Canoa code calls the body: an `ItemRef::Own` of the item, or an `ItemRef::Other` whose head has `Vis::Public`. A `FnRef` of a `public` function is the body too.

The printer also writes the entry conversion of the result of a host-form `extern fn` (`../language/interop.md`, section 9.4) at each call that needs it. A call needs it when three things hold: its callee is an `Extern` item whose `texts` holds no text for the target, or an entry `OtherKind::Extern` whose `inline` does not hold the target; `fails` is false; and the conversion of `ExternFn::result` is not empty on the target. The printer writes the conversion around the call, or around the `Await` of the call for an `extern async fn`, inside the `mapped` entry of that node, so it has the origin of that node. When `fails` is true, the call names the wrapper `cn_x_<name>`, and the printer writes the conversion of `T` inside the wrapper, on the value that becomes `Ok`. The conversion stands inside the `try` in TypeScript, Swift and Kotlin, and it is `.map(...)` before `.map_err(cn_rt::error_in)` in Rust (`../language/interop.md`, section 3.7, rule 7). The generated function of the inline form converts its text in the same way. No node holds these conversions, as no node holds the conversions of a native entry. In the same way the printer writes some wrappers from the types of the head: the wrapper of a Canoa function value at the top of an argument of an `extern fn` or of the result of a `public` function, and the wrapper of a native function value at the top of a parameter of a `public` function or of the result of an `extern fn`. It also writes the wrappers that they compose (`../language/interop.md`, section 9.4, "The wrappers compose"). The wrapper of a Canoa function value given to foreign code is a `Lambda` that lowering writes (section 10.2.8).

An `EntryCheck` item is printed at its place in the items, as the private check function of `../language/interop.md`, section 9.4, rule 6. The native entries, the calls of host-form `extern fn`s, the inline functions and the boundary wrappers call it where their visit reaches its type.

### 12.4 From marks to spellings

The target chapters give the text. This table gives what each mark selects.

| Mark | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `Use` or `Call` with `Read`, `Store(Plain)`, `Store(Move)` | the value | the value; a move | the value; `consume` where TGT4 says | the value |
| `Use` or `Call` with `Store(Alias)` | the value | a reference | the value | the value |
| `Use` or `Call` with `Store(Share)` | the value | `Rc::clone` for a function value; `.clone()` for a foreign value and a `Task` (CD-ownership-3) | the value | the value |
| `Use` or `Call` with `Store(Copy(_))`, class owned | a call of the entry of `copy_fns` | `.clone()` | the value | a call of the entry of `copy_fns` |
| `Use` or `Call` with `Store(Copy(_))`, class shared heap | the value | `.clone()` | the value | the value |
| `CaptureMode::Store(Copy(FrozenCapture))` (`frozen`) | the variable | `.clone()` | the capture list `[x]` | the variable |
| `MutRepr::Native` | the object itself | `&mut` | `inout` and `&` | the object itself |
| `MutRepr::StoreBack` | a value parameter (row 7) | | | a value parameter (row 7) |
| `MutRepr::Builder` | | | | a `StringBuilder` parameter |
| `LocalRepr::Cell`, `StackCell` | the variable | `Rc<Cell>` or `Rc<RefCell>`; `Cell` or `RefCell` | the variable | the variable |
| `LocalRepr::Builder` | | a `String` written with `push_str` | a `CnWriter` | a `StringBuilder` |
| `OpMark`, `Call::fit_test`, `Scratch` | the forms of `../language/numbers-and-text.md`, section 6, with the scratch locals | the same forms | the same forms | the same forms |
| `IndexCheck::elem_may_be_null` | the test against the length (ERR4) | | | |
| `IndexCheck::passed` | no test in the store | | | the `Int` of the `Position` local |
| `Call::append`, `Template::append` | | a call of the append form with the buffer | the same | the same |
| `Func::isolation` | | | `@MainActor`, `nonisolated`, `nonisolated(nonsending)` | |
| `FnType::kept` | | `Rc<dyn Fn>`; an argument whose `FnType` is kept, at a parameter whose `FnType` is not kept, prints `&*e`, for a place and for a temporary, and `&mut &*e` at a `&mut dyn FnMut` parameter; a place whose `FnType` is not kept (an own only-called parameter) prints `&mut x`, and `&mut *x` when its own function has `recursive` true, at both kinds of parameter | `@escaping @MainActor` | |
| `Lambda::repr` | | for `Borrowing`, the closure at an `impl FnMut` parameter, and `&mut` before the closure at a `&mut dyn FnMut` parameter (an only-called parameter of a function whose `recursive` is true); `Rc<dyn Fn>` for `Keeping` | the plain or the `@escaping` type | |
| `swift_moved_case` | | | the hidden case `cnMoved` and its arms | |
| `FieldDecl::indirect` | | `Box` | `indirect` | |
| `TypeDecl::native`, `Derived::native` | | the derives; no item; a call of a native JSON item calls the runtime trait (section 8.4, rule 3) | the conformances; no item; a call of a native JSON item calls the runtime protocol | |
| `ParamDefault::native` | the native default: `lit`, or a call of `func` | | the same | the same |
| `TypeParam::needs` | hidden parameters | bounds | protocols | hidden parameters |
| `Local::changed` | `let` or `const` | `let mut` or `let` | `var` or `let` | `var` or `val` |
| `Local::unused`, `HiddenParam::unused` | the prefix `_` on a parameter and a loop variable | | `_` for a loop variable | |
| `Func::kotlin_inline` | `inline fun`; `crossinline` on each inline parameter (section 4.5, rule 6); `noinline` on every other parameter whose type is a function type or an optional function type, hidden parameters included | | `inline fun`, and `crossinline` on each parameter whose mode is `OnlyCalled` |
| `Func::recursive` | | each parameter whose mode is `OnlyCalled` is `&mut dyn FnMut` in place of `impl FnMut`; a lambda at such a parameter prints `&mut` before the closure, and a `FnRef` prints `&mut f`; an `await` of a call of the function prints `Box::pin(call).await`, and a `spawn` of it takes no box | | |
| `ExprKind::ListOf` | the operand | the operand | the operand | the list class (TGT5) |
| `NativeIf` | | `#[cfg(P)]` and `#[cfg(not(P))]` on each item, also on each function in an `impl` and on the native entry and the body of a `public` function; `#[cfg(P)] { ... }` and `#[cfg(not(P))] { ... }` for statements, where a branch that holds only a `Scope` is that one block (`../language/interop.md`, section 7.2) | `#if` around items, functions in a type body or extension, and statements | |
| `Scope` | `{ }` | `{ }` | `do { }` | `when { else -> { } }` |
| `ImportKind` | the `Value` names of one foreign import in one `import { x }` declaration (`import x`, `import * as x`), then its `TypeOnly` names in one `import type { x }` declaration (`import type x`, `import type * as x`); never `import { type x }`. A Canoa import of `FileIr::imports` is printed the same way: its `Item` names are values and its `Type` names are type-only (TGT2, FFI4). The entries of `FileIr::reexports` are printed the same way, with `export` and `export type` (section 4.2, rule 7; FFI8) | | | |

A capture whose mode is `Store(..)` and not `frozen` takes the row of its store mark.

An empty cell is a mark that cannot occur on that target after `legalize`, or that the printer does not read.

On Kotlin a proved unwrap (`Unwrap` or `Step::Unwrap` with `proved`) of a value of the type `Optional(Param(i))` is `x as T`, with the name of the type parameter. In a derived JSON reader that value can itself be `null` (section 8.3.4), and `x!!` throws on it. Anywhere else the value is proved not `null`, and the type parameter cannot be bound to an optional type (section 4.11, rule 2), so the cast gives the value that `x!!` gives. The printer reads only the type of the value (TGT7). The file-level `@Suppress` list of TGT5 holds `UNCHECKED_CAST` and `USELESS_CAST`, so the cast gives no warning under TEST3.

The Rust form of a function value at a parameter reads two types of the IR, the `FnType` of the argument and the `FnType` of the parameter, so the printer derives nothing (TGT7). At a parameter of a function whose `recursive` is true, it also reads that bit, and for an own only-called parameter it reads the bit of its own function. The Rust form of a `NativeIf` statement is not `if cfg!(...)`: `if cfg!` compiles both branches, so a branch that calls a function that exists only under the condition fails (rustc 1.100.1: E0425 'cannot find function `tap`', run for R2-001).

The capacity hint `c` of the buffer of a template value (`String::with_capacity(c)` on Rust, `CnWriter(capacity: c)` on Swift, `StringBuilder(c)` on Kotlin) is part of the spelling. The printer counts it from the text parts and the holes of the `Template`, by the rule of `../language/numbers-and-text.md`, section 11.1. On Swift that template is the value of the `Assign` that follows the `Let` of the writer (section 11.4, row 18). The hint is not normative and changes no result, so the IR has no mark for it.

On Rust an expression of type `never` whose Rust type is `Infallible` prints `match e {}` (TGT3). The printer reads only the type of the expression and its kind. `Return`, `Break`, `Continue`, a call of an intrinsic or a runtime operation whose Rust result is `!` (`trap`, `process.exit`), and a conditional or a `match` whose parts all have the type `!` keep their text (TGT7).

### 12.5 Names

The printer derives no name: it decides no name and no number (TGT7; CD-ir-1). Every name that it writes is one of these:

1. A `Name` of the IR. MOD5 converts a `Name::User` by the name table of the target. The target tables spell the made names below and keep each number.
2. A fixed spelling whose inputs are data of the IR: the hidden parameters of TYP13, the names of inline record types, the start function, the body of a `public` function, the check lines and wrappers of host functions, the check function of an `EntryCheck` item, the hidden case `cnMoved`, the one-pass JSON reader of Rust, the storage and the access function of a lazy cell, the access function of an exported name of a pattern over a lazy cell, and on TypeScript the function through which another module writes an exported top-level `let` (`../language/execution.md`, section 4.7; CD-execution-21); and the names that a printed form adds in its own scope (TGT7): `cn_v` and `cn_o` (`../language/numbers-and-text.md`, sections 1.1, 11.1 and 13.2), and `CnV`, `cn_v`, `cn_e`, `cn_k`, `cn_a`, `cn_a<i>` and `cn_f<i>` (`../language/interop.md`, sections 3.4 and 6.4, and the wrappers of section 9.4), and `cn_0`, `cn_1`, ..., the parameters of the Swift check function (`../language/interop.md`, section 3.4; CD-interop-4), and `cn_v`, `cn_a0` and `cn_a1`, the parameters of the arrow function or lambda of a hidden argument (section 8.5, rule 4).

Lowering and `legalize` decide which made names exist and their numbers (section 9.4). The canonical spellings, which the text form uses and which the target tables convert (CD-ir-32):

| Name | Canonical spelling | Inputs |
| --- | --- | --- |
| `Temp { prefix, n }` | `cn_t<n>`, `cn_b<n>`, `cn_s<n>`, `cn_i<n>`, `cn_w<n>` | the prefix, the number |
| `Label(n)` | `cn_l<n>` | the number |
| `Derived { kind, of: Named(T) }` | `cn_<kind>_<T>`: `cn_show_Todo`, `cn_inner_Align` | the kind words of section 8.2 |
| `Derived { kind, of: Numbered(n) }` | `cn_<kind>_<n>`: `cn_show_3`, `cn_inner_4` | |
| `DefaultParam { owner, func, index }` | `cn_default_<func>_<index>`; `cn_default_<Owner>_<func>_<index>` for a method | |
| `DefaultField { ty, field }` | `cn_default_<Ty>_<field>` | |
| `AppendForm { owner, func }` | `cn_<func>_into` for a user name `func`; `<the spelling of func>_into` for a derived text item or inner text item (`cn_show_Todo_into`, `cn_show_3_into`, `cn_inner_Align_into`, `cn_inner_4_into`); a method of `Owner` for a method | |
| `Holder { owner, func }` | `cn_holder_<func>`; `cn_holder_<Owner>_<func>` for a method | |
| `HolderField(None)`, `HolderField(Some(i))` | `result`, `p<i>` | |
| `Out` | `cn_out` | |
| `PatternParam { index }` | `cn_arg<index>` | |
| `StatePattern { first }` | `cn_state_<first>` | |
| `From(n)` | `cn_from<n>` | the number |
| `Test { index }` | `cn_test_<index>` | `Test::index`; on Swift also `FileIr::module` (`../targets/swift.md`, section 5.11) |
| the hidden parameter of kind `k` of the type parameter at position `i` | `cn_p<i>_<k>`, with `copy`, `eq`, `cmp`, `show`, `inner`, `jsonw`, `jsonr` and `list` for `k`. The position `i` counts from 0, like every other position of the IR (`p0`, `cn_arg0`, `Type::Param(u32)`): the first type parameter gives `cn_p0_<k>` | `TypeParam::needs` |
| an inline record type | the name of PRJ7, from the field names | `ShapeDecl::fields` |
| the start function | `cn_main` | `ItemKind::Main` |
| the body of a `public` function `name` | `cn_b_<name>` (CD-interop-37) | `Func::vis`, the head of `others` |
| the storage and the access function of a lazy cell `x`; the access function of a name `x` of a pattern over a lazy cell | `cn_cell_<x>`, `cn_get_<x>` (`../language/execution.md`, section 4.7). A binding that is a lazy cell (`StateCell::init` is `StateInit::Lazy`) has both. A name `x` of a pattern over a lazy cell (`StateInit::Part` whose cell has `StateInit::Lazy`) has no storage. When it is not `Private`, it has its own `cn_get_<x>` in the declaring module, which runs the table of the cell (`../language/execution.md`, section 4.2) and then reaches the part of `x` (lead decision L12). No other binding has either name. So another module reaches every lazy name in one way: it uses `cn_get_<x>` for each entry `OtherKind::State` whose `constant` is false | the `State` item: `name`, `is_let`, `vis`, `init`, and for a part the `init` of its cell; the entry `OtherKind::State`: `constant` |
| on TypeScript, the function through which another module writes an exported top-level `let` `x` | `cn_set_<x>` (`../language/execution.md`, section 4.7; CD-execution-21) | the `State` item: `name`, `is_let`, `vis` |
| a check line, a wrapper of a host function | `cn_check`, `cn_check_<name>`, `cn_x_<name>` (`../language/interop.md`, section 12.3; CD-interop-6) | the `extern fn` |
| the check function of a type that holds itself (TypeScript, Swift, Rust) | `cn_in<n>` (`../language/interop.md`, section 9.4, rule 6) | `ItemKind::EntryCheck`: the number |
| on Swift and Kotlin, a top-level name that a member of a type of the module hides | `cn_u_<name>` (`../targets/swift.md` and `../targets/kotlin.md`, section 3.6) | the names of the members of `decls` |
| on Swift, the argument for a type parameter that only the body of a function names | `cn_m<i>` (`../targets/swift.md`, section 3.6) | the position in `Func::type_params` |
| on Rust, the one-pass reader next to a JSON reader | `cn_jsonq<n>` (`../targets/rust.md`, section 6.4) | the item of the reader `cn_jsonr<n>`: its number and its type |
| the hidden case of TGT4 | `cnMoved` | `swift_moved_case` |
| a name that a printed form adds in its own scope | `cn_v`, `cn_o`, `cn_e`, `cn_k`, `cn_a`, `cn_a<i>`, `cn_f<i>`, `CnV`, `cn_size` and `cn_fn` on Rust, and `cn_0`, `cn_1`, ... of the Swift check function | the chapter of the form |

Swift adds the module path to the name of a test, because all its files share one name space (`../targets/swift.md`, sections 3.5 and 3.6).

A user name cannot start with the reserved prefix of ID3, so no user name meets these names. A user name that is a keyword of the target is escaped by the name table of the target (MOD5).

### 12.6 The code writer and the span map

Every printer writes through `CodeWriter` of `canoa_ir` (`architecture.md`, section 14.1). The printer calls `mapped(origin, ...)` around the text of each node that has an origin, so every byte of output maps to a span of the source, with the kind of its origin: `Source`, `Made`, `Raw` or `Host` (TOOL11). Raw text goes through `text` byte for byte. The printer maps the generated function around inline text with its `Source` entry (section 4.1, rule 6) and the text inside it with a `Raw` entry. It writes no `Made` entry between them. The text of a type goes through `type_text`. `finish` returns the text and the span map of the file.

### 12.7 `print_api`

`print_api(api: &FileIr) -> String` of each emitter prints the recorded API of a module (MOD2; `architecture.md`, section 11.5). Its IR comes from `lower_api`, and the client runs `legalize(api, caps(target))` on it before `print_api` (CD-ir-33). The head of a function depends on marks that `legalize` sets: a holder result and a store-back parameter (row 7), and the native defaults (row 8). So the recorded line and the head in the module file come from the same legalized marks, and `print_api` prints each head with the function that prints the head in the module file.

An `extern` declaration that is not `public` comes only from `ApiDecls::One`. `print_api` prints its line by the same rules, with the native text of `../language/interop.md`, section 10.2, rule 6.

## 13. The validator

`canoa_ir::validate(ir: &FileIr)` checks the invariants of the IR. It runs at the end of step 5 and at the end of `legalize`, in every compiler that is built with debug assertions; a release compiler does not run it (CD-ir-34). It does not run on the IR of `lower_api` (section 12.7), which holds heads with no body. A failed check is a panic with the number of the check and the origin of the node. `canoa_project` calls the validator inside the catch of the step, so the client reports CN0001 and writes no output (`architecture.md`, section 16). A program error is never found here: steps 1 to 3 found every one (G6).

A release compiler leaves the validator out because of its cost. Both runs together, as a part of the processor time of a cold build of one target (one thread, median of 5 or 9 rounds, a loaded machine):

| Program | Both runs | Both runs without V5 |
| --- | --- | --- |
| the generated project of `testing.md`, section 12.6 (100,000 lines) | 17% to 20% | 4.3% to 5.4% |
| the same project after an edit of one function body of the module of 2,000 lines | 8% to 17% | 3.1% to 6.2% |
| `examples/shared` (284 lines) | 10% to 13% | 4.6% to 5.9% |

The limit for a check that finds only bugs of the compiler is 3%, and even without its most expensive check the validator is above it. The tests take its place: a test of `canoa_project` runs the validator on the IR of every program of the repository, in the normal mode, without the ownership pass, with conservative facts and with the probe.

| Check | What holds | When |
| --- | --- | --- |
| V1 | Every id indexes an entry of its table: `ItemId`, `DeclId`, `TypeId`, `ShapeId`, `OtherId`, and `LocalId` and `LabelId` in the tables of their item. `others` holds no two entries for one item and no entry that nothing names, in the order of section 4.2, rule 6. | both |
| V2 | `types` holds no two equal entries, no `Optional` of an optional, and no alias. `classes` has one entry for each type, by the rules of `../language/values-and-ownership.md`, section 3.1; a type of `unchanged`, and an optional of one, is shared heap. | both |
| V3 | Every node has the type that its rules give: the operands of an operation, the arguments of a call of an item or of a key against its parameters, the initializer of a `Let` against its local, the value of an `Assign` against its place, the value of a `return` against the result. A function value that is not a `Lambda` has exactly the function type that its place expects, and the argument of a `@called` prelude parameter is a `Lambda` (TYP6). A `StateInit::Part` names a `State` item of the file with `Constant` or `Lazy`, and its steps give its type. A store mark fits the class of the type: `Plain` only on a plain type; `Share` only on a handle; `Move` on a handle, a shared heap type or an owned type; `Alias` and `Copy` only on shared heap and owned types. | both |
| V4 | Every local is declared one time: as a parameter, by a `Let`, by a loop binding or by a pattern binding. No node uses it before its declaration in IR order. A `Let` with no initializer is assigned on every path before a read. Two locals declared in one block have different names (SYN15). | both |
| V5 | Every `Step::Payload`, `Unwrap` with `proved` and `Step::Unwrap` with `proved` stands where a test proves it: inside the branch of an `Is` or `!= null` test of the same stable place, in an arm whose pattern names the variant, or after an `if` whose branch for the other case does not complete (TYP3, TYP9). A place proved at the end of the block of a `Scope` is proved after the `Scope`. A place is proved after a `NativeIf` when it is proved at the end of each of its branches that completes. A call and a use of a lazy cell whose initializer can run code end each proof of module state and of a shared variable, as TYP9, point 4, has it. These calls do not count: a `Copy`, `Eq`, `Compare`, `Show` or `Inner` item, the probe of a test, and a prelude function that gets no function and whose effect is `Pure` or `MayTrap` (section 7.3) or only changes its `&` argument. The ownership pass can put a shared place in the place of a tested name although one of these ends stands between, when the facts of step 4 prove that nothing changes the place. It writes the span of each such use into `FileIr::proved_by_facts`, and V5 accepts these uses of a shared place with no proof. A test never ends an older proof: where the two contradict, the branch never runs. Code that never runs needs no proof: the code after such a branch, and the code after a call of a function value whose result is `never`, which the checker keeps (CD-types-76). In a derived JSON reader, step 4 of section 8.3.4 proves the unwrap of the local `vi` of a field whose type is a type parameter; no test stands there. | both |
| V6 | `Exit` stands only as the right side of `Coalesce`. A `Break` or `Continue` names a loop or a `Labeled` block around it, or the innermost loop. `Labeled` has the origin `Made`. A `Try` and an `Exit` with `return` stand in a function or lambda whose result takes their value. | both |
| V7 | Every intrinsic exists on the target: `info(key).targets` holds `legal_for` (STD4). | after `legalize` |
| V8 | The marks agree with section 6: `Copy(Unproved)` only when `options.ownership` is off; `FileIr::copies` has one entry for each copy with another reason outside derived items (section 8.6); an entry `Boundary` or `ChangesWhileViewed` with the target Rust alone, or an entry `CopyInOut` with the target Swift alone, has no mark (section 6.2, point 7); and, when the ownership pass ran, at the end of step 5, one entry for each `MutPass::CopyInOut` whose place has a type that is neither plain nor a handle, for the copy that `legalize` makes later, and no entry for a `MutPass::CopyInOut` whose place has a plain type or a handle (section 6.2, point 7; lead decision L15); `consuming` only on a key with `consuming`; `Cell` and `StackCell` only on shared variables; `split` only on a statement that reads and writes one shared variable; the list of a `for (&x of ...)` in a place that can change, which after row 7 is also an `&` parameter that the function gives back; `RtOp::Probe` only when `options.probe` is on. After step 5: `MutRepr::Native` on every `&` parameter, every `Scratch` empty, `ParamDefault::native` true except on `extern fn` and `public` functions, and no native derive. | both |
| V9 | `Foreign`, `ToCanoa`, `ForeignValue` and `FromForeign` occur only when `legal_for` is TypeScript. | after `legalize` |
| V10 | `NativeIf` occurs only when `legal_for` is Rust or Swift. | after `legalize` |
| V11 | Every derived item that a call names exists; `copy_fns` is sorted, without repeats, and has an entry for each owned type that a `Copy` store other than a `frozen` capture, or a `CopyInOut`, copies; every `Callee::Hidden` names an entry of `TypeParam::needs` of its function. | both |
| V12 | The temporaries and the labels of each item have the numbers 1, 2, 3, ... in IR order, with no gap (section 9.4). | both |
| V13 | Every node has an origin. A span lies inside the source file. `Raw` stands only on raw text, and `Host` only on a host reference. | both |
| V14 | The conditions of section 11.5 hold for each "no" cell of the row of `legal_for`. | after `legalize` |
| V15 | Every scratch local that a printed form names is set, and belongs to one node. Each TypeScript scratch local of the roles `t`, `p`, `x` and `y` has its `Let` at the start of the innermost function or lambda body. | after `legalize` |
| V16 | `changed` and `unused` have the values of section 11.3, step 12, and no unused local has a `Let` with a quiet initializer. | after `legalize` |
| V17 | The imports hold exactly the names that the printed text of the target writes, by the rules of section 11.3, step 12. | after `legalize` |
| V18 | `legal_for` is set. No `Arg::Default` and no `MutPass::CopyInOut` is left. | after `legalize` |

"Both" means at the end of step 5 and at the end of `legalize`.

V5 runs at the end of step 5, before row 21 moves the code after a `NativeIf` (section 11.4, row 21, rule 4). A rule that asks both branches of a `NativeIf` to prove a place would reject a legal program whose other branch returns.

## 14. A complete sample

This section follows one small file through step 5 and step 6.

```canoa
// stock.cn
export type Item = { name: string, count: int }

fn take(&n: int, k: int): bool {
  if (n < k) {
    return false
  }
  n -= k
  return true
}

export fn sell(&items: Item[], at: int?, k: int): string {
  const i = at ?? return "no item"
  const name = items[i].name
  if (!take(&items[i].count, k)) {
    return "too few"
  }
  return `sold ${k} of ${name}`
}
```

The dumps leave out the derived items of `Item` (section 8) and the append form of `sell` (section 10.2.9, form A: its copy first splits `at ?? return "no item"`).

### 14.1 After lowering

```text
export type Item = { name: string, count: int }

fn take(&n: int, read k: int): bool {
  if n < k {
    return false
  }
  n -= k
  return true
}

export fn sell(&items: Item[], read at: int?, read k: int): string {
  const i: int = at ?? return "no item"
  const name: string = copy(unproved) items[i].name
  if !take(&items[i].count, k) {
    return "too few"
  }
  return `sold ${k} of ${copy(unproved) name}`
}
```

1. Every operation on `int` has the proof `Checked` until sub-step 4. The interval analysis then cannot prove that `n - k` stays in range, because `k` has no bound, so `n -= k` stays `Checked`.
2. The plain form copies at both copy sites: the store into `name`, and the hole, which is an operand view of `name` (section 6.2, rule 1). The `&` arguments have the root `items`, an `&` parameter and not a shared root, so they run in place.
3. `?? return` stays as an `Exit`, and `match`, labels and templates stay: they are high-level forms.

### 14.2 After the ownership pass

```text
export fn sell(&items: Item[], read at: int?, read k: int): string {
  const i: int = at ?? return "no item"
  const name: string = copy(changes-while-viewed) items[i].name
  if !take(&items[i].count, k) {
    return "too few"
  }
  return `sold ${k} of ${name}`
}
```

`take` does not change. In `sell` the pass keeps the first copy: `take(&items[i].count, k)` changes `items` while a view of `items[i].name` would still live, so the reason is `changes-while-viewed` (VAL9), and `FileIr::copies` holds one entry. The hole reads `name`, an owner that nothing changes, so its copy goes.

### 14.3 After `legalize` for TypeScript

```text
export type Item = { name: string, count: int }

fn take(&store-back n: int, read k: int): cn_holder_take {
  let cn_t1: int = 0
  if n < k {
    return cn_holder_take { result: false, p0: n }
  }
  n -= k #scratch(t: cn_t1)
  return cn_holder_take { result: true, p0: n }
}

type cn_holder_take = { result: bool, p0: int }

export fn sell(&items: Item[], read at: int?, read k: int): string {
  if at == null {
    return "no item"
  }
  const i: int = at!#proved
  const name: string = copy(changes-while-viewed) items[i].name
  const cn_t1: cn_holder_take = take(items[i].count, k)
  items[i].count = cn_t1.p0
  if !cn_t1.result {
    return "too few"
  }
  return `sold ${k} of ${name}`
}
```

1. Row 2: `at` is simple, so the split tests `at` itself (CD-ir-29).
2. Row 7: `n` is an `int`, so `take` gets a store-back parameter. It has a result, so it returns the holder `cn_holder_take`. In `sell` the call is hoisted out of the condition, its argument reads the place, and `items[i].count` gets the field `p0` back. `items` is an array: it passes itself, so its `&` stays native.
3. Row 20: the checked `n - k` names `cn_t`, so `n -= k` gets the scratch local `cn_t1`, declared at the start of the body of `take`. The TypeScript printer writes `n = (cn_t1 = n - k, ...)` (`../language/numbers-and-text.md`, section 6, rule 5).
4. Row 19 removes the append form of `sell`. Row 11: the copy of a `string` (shared heap) is the value itself on TypeScript.
5. The temporaries of each function are numbered from 1.

### 14.4 After `legalize` for Rust

```text
export type Item = { name: string, count: int }

fn take(&n: int, read k: int): bool {
  if n < k {
    return false
  }
  n -= k
  return true
}

export fn sell(&items: Item[], read at: int?, read k: int): string {
  const i: int = at ?? return "no item"
  const name: string = copy(changes-while-viewed) items[i].name
  if !take(&items[i].count, k) {
    return "too few"
  }
  return `sold ${k} of ${name}` #scratch(s: cn_s1)
}
```

1. Rows 2 and 7 are "yes" on Rust: the `Exit` and the native `&` stay.
2. Rows 15 and 23: the `&` argument `items[i].count` is followed by `k`, which is quiet and reads no place that overlaps `items[i].count`, so nothing moves.
3. Row 18: the template is a value, so it gets the scratch buffer `cn_s1`. The Rust printer writes `{ let mut cn_s1 = String::with_capacity(c); ...; cn_s1 }`.
4. Row 11: the copy of a `String` is `.clone()`. Row 12 gives `Item` the derive `Clone`, and `PartialEq` when it is `Equatable` (TYP7).
5. The append form of `sell` stays (form A).

## 15. Index of the chapter decisions

### 15.1 The chapter decisions

| Id | Rule | Sections |
| --- | --- | --- |
| CD-ir-1 | A printer derives no name: lowering and `legalize` decide which made names exist and their numbers, the target tables spell them, and a name that a printed form adds carries the reserved prefix (TGT7). | 2, 4.1, 8.2, 12.5 |
| CD-ir-2 | `FileIr::options` records the switches of step 5, so a printer follows them without a parameter of its own. | 3.3 |
| CD-ir-3 | A top-level binding with a constant initializer is a plain binding: a native constant for a `const`, a native variable with its first value for a `let`. Every other binding is a lazy cell. 0.1 builds no binding before `main`. | 4.3 |
| CD-ir-4 | `canoa_ir::dump` writes the text form for the snapshot tests of TEST2 and for samples; nothing parses it, and no command of 0.1 prints it. | 5 |
| CD-ir-5 | The copy reason `Unproved` exists only with `--ownership=off`. | 6.2 |
| CD-ir-6 | The variant name of a key: split it at `.`, write the first character of each part in upper case, join the parts; no two keys give one name. | 7.2 |
| CD-ir-7 | `info` is written by hand and tested against the prelude text; `effect` follows the rule of section 7.3. | 7.3 |
| CD-ir-8 | The closed enum `RtOp` holds the operations that only the compiler writes. | 7.4 |
| CD-ir-9 | A structural derived item is made only when a node needs it. Lowering numbers the items from 1 in the order of the first need, by the walk and the queue of section 8.2, on the IR that the targets share; `legalize` keeps every number, and an item that it adds takes a number after those of lowering (TOOL12). The items follow the source items and the items made for them, and only the JSON items of named types of other modules, the `FromForeign` items and the `EntryCheck` items come after them (section 4.2, rule 2). | 8.1, 8.2 |
| CD-ir-10 | The copy of a `TextWriter` is the runtime operation `RtOp::Builtin(DerivedKind::Copy)`. | 8.1 |
| CD-ir-11 | `FileIr::copy_fns` gives the copy function of each owned type that a copy copies: a hidden parameter, the runtime, or a derived item. | 8.2 |
| CD-ir-12 | `JsonWriter` and `JsonReader` are opaque types of the runtime. | 8.3.4 |
| CD-ir-13 | A derived item gets its marks when it is made and adds no `CopySite`. | 8.6 |
| CD-ir-14 | Temporaries and labels are numbered again at the end of step 5 and of `legalize`: 1, 2, 3, ... in IR order; made code stands at the place of the code that caused it. | 9.4 |
| CD-ir-15 | Only `legalize` makes scratch locals, for the forms of its target; TypeScript declares the roles `t`, `p`, `x` and `y` with a `Let` at the start of the innermost function or lambda body. | 9.4 |
| CD-ir-16 | Step 5 runs five sub-steps in a fixed order. | 10.1 |
| CD-ir-17 | `==` and the order operators on a type that is not a number, `bool`, `char`, `string` or an enum without payload call the derived `Eq` and `Compare` items. | 10.2.1 |
| CD-ir-18 | Every parameter default has a hidden function, also when every target prints a native default. | 10.2.6 |
| CD-ir-19 | A hidden default function has the visibility of its function or of its type, with `Export` in place of `Public`: it is never part of the native API. | 10.2.6, 10.2.7 |
| CD-ir-20 | On every target `legalize` drops an `Arg::Default` only inside a trailing run of left-out arguments whose native defaults the row prints. On TypeScript a hidden argument ends the run. | 10.2.6, 11.4 |
| CD-ir-21 | The fields of a record literal are in the order of evaluation: written and spread fields as written, then the defaults in the order of the type, then the absent optional fields. | 10.2.7 |
| CD-ir-22 | Lowering wraps a function value that is not a lambda at a `@called` prelude parameter, whatever its count, and where a function type with more parameters is expected, on every target (TYP6); a wrap and an adapter carry `Lambda::wrap`. | 4.8, 10.2.8 |
| CD-ir-23 | In the copy of an append form, each `Exit` with `return` is first split into an `if` statement (section 9.3). It does not force form B. | 10.2.9 |
| CD-ir-24 | The append form of a method is a method; it is `Export` when its function is `Export` or `Public`, and `Private` otherwise. | 10.2.9 |
| CD-ir-25 | Lowering makes a chain node only where the two orders of the printers give the same result. The lambdas of a chain that only overflow (their only parts that are not quiet are `+`, `-` and `*` on `int` outside index position, and they assign no capture) count together as one lambda that is not quiet, and a `%` by an `int` literal other than 0 cannot trap (C14). | 10.2.10 |
| CD-ir-26 | The IR carries the warning-free forms of TEST2: lowering writes redundant tests as plain forms, and `legalize` computes `changed`, `unused`, the unused private items and the imports at its end. | 10.3 |
| CD-ir-27 | The capability table has the rows 16 to 25 in addition to the rows of TGT7 (R1-097; row 24: R5-047; row 25: R5-064). | 11.1 |
| CD-ir-28 | `legalize` runs its rewrites in the order of section 11.3 and ends with the clean-up step. | 11.3 |
| CD-ir-29 | The split of `a ?? <exit>` with a simple `a` tests `a` itself and makes no temporary. | 11.4, 14.3 |
| CD-ir-30 | Rows 3, 9 and 24 rewrite the whole `match` into a labeled block of `if` statements; a guard is the last operand of the test when its arm binds no name, and the condition of an inner `if` after the bindings when its arm binds one; a moved binding becomes a view; a label that no `break` names is dropped, or becomes a `Scope` when a user name is declared directly in its block; a loop loses a label that no jump names. | 11.4 |
| CD-ir-31 | The holder of row 7 has the type parameters of its function, and its declaration is in every file that declares or calls the function. | 11.4 |
| CD-ir-32 | The canonical spellings of made names, with `cn_p<i>_<kind>` for the hidden parameters of TYP13. | 12.5 |
| CD-ir-33 | `print_api` prints the IR of `lower_api` after `legalize` for its target. | 12.7 |
| CD-ir-34 | The validator runs at the end of step 5 and at the end of `legalize` in each compiler with debug assertions, and in the tests; a release compiler does not run it, because both runs cost 10% to 20% of a cold build. | 13 |
| CD-ir-35 | A top-level binding with a pattern is one private cell `cn_state_<first>` and one `State` item with `StateInit::Part` for each name; a part is plain or lazy as its cell is. | 4.3, 10.2.11 |
| CD-ir-36 | `FileIr::others` holds the heads of the items of other modules that the nodes name, written from `Signatures` and the facts; `ItemRef::Other` and the Canoa imports point into it. | 2, 4.2, 11.3 |
| CD-ir-37 | With `options.probe` on, lowering inserts the alias probe after the ownership pass: one `$Probe` call after each statement that completes, for each live local whose type has a text; the liveness is computed also when the pass does not run. | 3.3, 7.4, 10.1 |
| CD-ir-38 | Sub-step 3 gives each derived text item an append form, spelled `<the spelling of the item>_into`. | 8.3.3, 10.2.9, 12.5 |
| CD-ir-39 | A derived item of a named type, and its append form, is `Export` when the type is `Export` or `Public`, and `Private` otherwise; the items of structural types and the JSON items are `Private`. | 8.1 |
| CD-ir-40 | The hoist algorithm moves only the parts before `p` that conflict with `p`, simple or not; every other part keeps its place. | 9.2 |
| CD-ir-41 | On Rust and Swift, `return e` with `e` of type `never` becomes `e`, the statements after a statement that does not complete are removed, the parts before an operand of type `never` that are not quiet become `_ = q` statements, and the statements after a `NativeIf` with one branch that does not complete move into the other branch (R2-001). | 11.4 |
| CD-ir-42 | A template in append position holds no `Exit`, no `Try` and no `Match` with an `ArmValue::Leave` arm. The argument of `core.print` holds none of these and no `Await`. Lowering hoists them first. | 9.5, 10.2.9 |
| CD-ir-43 | Before each call of an `extern fn`, lowering hoists the parts that run before the call and are not quiet, and then inserts the statement `$Flush()` (`RtOp::Flush`) right before the statement of the call. An `extern fn` used as a value is the wrap, and `spawn` of an `extern fn` calls its wrap (STR7). | 6.6, 7.4, 9.5, 10.2.1, 10.2.6, 10.2.8 |
| CD-ir-44 | One IR serves both rules of TOOL2 for JSON codecs: lowering makes the writer and the reader of each named `Json` type of the file, used or not, and the items of the other types that the file encodes or decodes. On Rust and Swift `legalize` gives `native` to the JSON items of structural types and of named types of other modules, except the items of section 8.4, rule 5, and a call of such an item calls the runtime trait or protocol. On TypeScript and Kotlin it removes a JSON item that nothing names. | 8.1, 8.4, 11.1, 11.3 |
| CD-ir-45 | The reader of a record keeps the flag `ki` "the key was read" also for an optional field with a default other than `null`, so a `null` in the text is not taken for a missing key. | 8.3.4 |
| CD-ir-46 | On Rust and Swift a shape needs a JSON codec when the legalized IR of a module holds a JSON item of it; the printer lists such shapes in `ModuleMeta::json_shapes`, and step 7 writes one generic codec for each list of field names. | 8.1, 12.3 |
| CD-ir-47 | On Swift, row 18 hoists only a template value with a hole that is not a `string` or an `int`, a hole that is a call with `Call::append` or a call of an `RtOp`, or a hole that holds a `Lambda`; every other template value stays, and the printer writes it as a string literal with interpolation. The owner chose the interpolation of `string` and `int` holes on 2026-12-21 (conflict C22 of `../../tests/diagnostics/conflicts/README.md`). | 11.1, 11.4 |
| CD-ir-48 | `legalize` gives a made name to an inner local whose scope still names an outer local with the same user name; that scope is the whole block on TypeScript, and the statements below the declaration on the other targets. | 9.4 |
| CD-ir-49 | On Rust and Swift, `legalize` puts the statements of a block with 100 or more `Let` statements in scopes, each with every use of the locals it declares; the time of swiftc and rustc grows faster than the number of locals that live to the end of one block. | 11.3 |
| CD-ir-50 | On TypeScript, `legalize` reads the element of `xs[i].f op= v` one time for the old value and for the store, when no other code runs between them; a second read repeats the bounds test, and a shorter function stays below the size that V8 inlines. | 11.3 |
| CD-ir-51 | On TypeScript, the last arm of a `match` that became a labeled block has no test when the arms name every variant of the enum; the test is always true there; V5 proves the variant by the exclusion of the others. | 11.4 |
| CD-ir-52 | The wrap of a computed function value is a made function `cn_adapt<n>` that takes the parameters of the value and then the value; the wraps of one function type share it. The value is read into a temporary where it stands, also when it is a `const`, as the captures of a lambda value are. | 10.2.8 |
| CD-ir-53 | `for (const [i, x] of xs.entries())` over an array is a `ForEach` over `xs` with a counter, on every target. The list of pairs copied every element. The loop reads `xs` one time, before the first round, as a call of `entries()` does. | 10.2 |
| CD-ir-54 | On TypeScript and Kotlin the value of `p.f = v` goes into a temporary when `v` may change the variable of `p` by the facts of step 4. Every other assignment keeps its value in place. | 11.4 |
| CD-ir-55 | On TypeScript and Kotlin a value that the ownership pass puts back into a store goes into a temporary when the program can see that it runs after the object or the checks of the place: a first use whose initializer changes the variable or acts before a check, or two checks that trap with different texts. | 11.4 |
| CD-ir-56 | On Swift one of two `&` places of a call goes in and out through a variable when both are below one `!`, in one payload, below one `indirect` field or in one element. A list moves out and in, and only a value of another type is a copy, listed as `copy-in-out` with the target Swift. | 11.4 |
| CD-ir-57 | `legalize` puts the value of a temporary with one use back into its expression when no effect, trap or changed value can show the move; `--ownership=off` keeps the plain form. Lowering names an operand before it knows what runs beside it, and most of those names have no reason in the final statement | 11.3 |
| CD-ir-58 | On TypeScript and Kotlin a private record type that no code in the file changes has the class shared heap after `legalize`; `--ownership=off` keeps the copies. A program with a state and a view of it spent most of its time and memory on copies of lists that nothing writes | 11.3 |
| CD-ir-59 | The arms of a labeled `match` return the result where the function returns it, and a subject that is a variable that never changes has no second name | 11.3 |
| CD-ir-60 | A private record that repeated code copies and that no code changes is an `Rc` of its fields on Rust, and its list fields can be an `Rc` too. A copy was a deep clone: `reducer-history` took 28.8 ms and 80 MB, and takes 0.9 ms and 6 MB. A count for each copied record made a program that builds a million records and copies one of them 37% slower, so only a copy in repeated code counts | 11.3 |
| CD-ir-61 | On TypeScript and Kotlin, `c[i] += v` checks its index one time, and a product that a loop does not change stands before the loop. No JIT did either: `matmul` takes 0.6 of the time on Node, 0.8 on Bun and, with the index functions of Kotlin (CD-numtext-12 stays), 0.46 on the JVM. Two forms of each loop, one with no check, gave nothing more on Node and little on the JVM, for twice the code | 11.3 |
| CD-ir-62 | A text field that repeated code puts from one record into another, and a list that a function copies out of a record for a caller that only reads it, have a count on Rust. The copies were most of the time: `cache-hit-part` took 252 ms and takes 25 ms, `view-model` took 42 ms and takes 12 ms. A result that is a reference would need no count, but it would hold the `&` parameter of `lookup` while the caller has the list. A program that makes 100 records for each call of such a function was 46% slower, so the loops around the two are compared. A text that a function gives stays a `String`: its copy is short | 11.3 |

### 15.2 Problems in the decisions

This chapter follows each decision below as far as it can. Each item names the problem and a proposal, or says that a ruling settled it.

1. **Who wraps a function value with another parameter count** (TYP6, STD1 rule 5). **Settled.** TYP6 and STD1 rule 5 now say that lowering writes the wrap, on every target.

### 15.3 Differences with other chapters

No rule of another chapter differs from this chapter.

<!-- end -->
