//! Step 2: the signatures of the build unit (architecture, section 8).

pub(crate) mod configurations;
mod display;
mod externs;
mod generic_records;
pub use display::closed_error_type_name;
pub(crate) use display::displayable;
pub use externs::{NativePath, check_extern_files};
mod visibility;
pub use generic_records::substitute_ty;
pub(crate) use generic_records::{
    application_errors, argument_count, argument_errors, invalid_void_type, named_parameters,
    parameters, parts, shared_json, shared_json_message,
};

use canoa_base::{CfgExpr, CfgSet, Configs, Diagnostic, FileId, FxHashMap, Span, Target};

use crate::PatStep;
use crate::diag::{diag, fix};
use crate::{
    DeclIndex, DeclKind, DeclSig, DefId, FileHir, ImportNames, ItemKind, Lit, Marks, Role, Summary,
    TypeExprId, TypeParamText, TypeText, Vis, Written,
};

/// Where each import of a file leads. `canoa_project` finds it from the module paths and packages.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ImportTarget {
    Module(FileId),
    Foreign { target: Target, spec: Box<str> },
    Missing,
    LeavesSource,
    Ambiguous { cn: FileId, canoa: FileId },
}

pub struct ResolveInput<'a> {
    pub file: FileId,
    pub path: &'a str,
    pub entry: bool,
    pub twin: Option<FileId>,
    pub summary: &'a Summary,
    /// One entry for each import of `summary`, in order.
    pub imports: &'a [ImportTarget],
}

/// A type with every name resolved. A tree, so that no step-3 output holds an id into `Signatures`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    Error,
    Never,
    Void,
    Bool,
    Int,
    Float,
    Fixed(Fixed),
    Char,
    String,
    Bytes,
    TextWriter,
    Range,
    Optional(Box<Ty>),
    Array(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Set(Box<Ty>),
    Tuple(Box<[Ty]>),
    Shape(Box<[(Box<str>, Ty)]>),
    Named(DefId, Box<[Ty]>),
    Fn {
        params: Box<[Ty]>,
        result: Box<Ty>,
        is_async: bool,
    },
    Param(u32),
    /// A value of a foreign module (FFI5a).
    Foreign,
}

pub use canoa_base::Fixed;

/// One bit for each capability of TYP7, then one bit for each prelude constraint
/// (`AnyNumber`, `AnyWhole`, `Joinable`: `language/prelude-and-std.md`, section 2.2, point 8).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Capabilities(pub u8);

#[derive(Debug, Default)]
pub struct Signatures {
    /// Trusted core declaration carrying `@intrinsic("type.Result")`.
    pub prelude_result: Option<DefId>,
    /// Trusted opaque core declaration carrying `@intrinsic("type.Error")`.
    pub prelude_error: Option<DefId>,
    /// Trusted opaque core declaration carrying `@intrinsic("type.Task")`.
    pub prelude_task: Option<DefId>,
    /// Syntax-only initializer classification from exported/public summaries (TYP9).
    pub initializers_run_no_code: canoa_base::FxHashSet<DefId>,
    /// Generic types with no end of different applications, such as a `Nest<T>` that holds a `Nest<T[]>`: each has
    /// its error, so no rule reports a use of it again.
    pub growing: canoa_base::FxHashSet<DefId>,
    /// The declarations behind the names that each file re-exports, in source order, with the condition of the
    /// re-exports on the way.
    pub reexports: FxHashMap<FileId, Vec<(DefId, CfgExpr)>>,
    /// Where each imported name of a file exists, by the `#if` around its imports, around the re-exports on the way
    /// and around its declarations. A name that is not here exists where its declaration does.
    pub bound_under: FxHashMap<(FileId, Box<str>), CfgExpr>,
    /// The declarations behind each name that has another declaration in each `#if` branch, with the condition of
    /// each. The name has an entry of its own in `defs`, which stands in no file (`language/interop.md`, section
    /// 7.3, rule 2).
    pub choices: FxHashMap<DefId, Vec<(DefId, CfgExpr)>>,
    pub defs: FxHashMap<DefId, DefSig>,
    /// Each later declaration of one name in disjoint `#if` branches, with the first one: every use resolves to
    /// the first (`language/interop.md`, section 7.3, rule 2).
    pub twins: FxHashMap<DefId, DefId>,
    /// Where a declaration under `#if` exists, its twins included. A name that is not here exists everywhere.
    pub conditions: FxHashMap<DefId, canoa_base::CfgExpr>,
    /// The condition of each declaration under `#if` alone, without its twins: the mark `[if]` of its entry in the
    /// recorded API (`language/interop.md`, section 10.2, rule 4).
    pub own_conditions: FxHashMap<DefId, canoa_base::CfgExpr>,
    /// The top-level names that each file sees: its own declarations, its imports, the prelude.
    pub scopes: FxHashMap<FileId, FxHashMap<Box<str>, Vec<Binding>>>,
    /// The errors of step 2, in input order (CD-types-1 of `language/types-and-checking.md`).
    pub errors: Vec<SigError>,
    pub entry: Option<FileId>,
    /// The target whose native types cannot hold a separate JSON codec of every type (TYP7): `rust` when the build
    /// unit has it, else `swift`.
    pub shared_json: Option<Target>,
    // spec gap: lowering needs imported module paths and source extensions, absent from DefSig.
    /// File id to (module path, source path), filled by the project driver.
    pub modules: FxHashMap<FileId, (Box<str>, Box<str>)>,
    /// The Swift modules that each file imports outside `#if`, filled by the project driver: Swift prints the
    /// native text of an `extern type` of another module, which can name them (`targets/swift.md`, section 5.9).
    pub swift_imports: FxHashMap<FileId, Vec<Box<str>>>,
}
impl Signatures {
    /// The declaration behind a name: the first one when each `#if` branch has another.
    pub fn declaration(&self, def: DefId) -> DefId {
        self.choices.get(&def).map_or(def, |list| list[0].0)
    }

    /// `http.Headers` is opaque to a program, and it has no order (prelude 19.2).
    pub(crate) fn is_headers(&self, def: DefId) -> bool {
        def.file == HTTP_FILE && &*self.defs[&def].name == "Headers"
    }

    /// A type that `file` declares or imports hides the prelude type of the same name (types 3.3).
    pub(crate) fn hides_type(&self, file: FileId, name: &str) -> bool {
        let bindings = self.scopes.get(&file).and_then(|scope| scope.get(name));
        bindings.into_iter().flatten().any(|binding| {
            matches!(binding, Binding::Def(def) if !def.file.is_declaration()
            && matches!(
                self.defs.get(def).map(|sig| &sig.kind),
                Some(
                    DefKind::Alias { .. }
                        | DefKind::Opaque { .. }
                        | DefKind::Record { .. }
                        | DefKind::Enum { .. }
                        | DefKind::ExternType { .. }
                )
            ))
        })
    }
}

/// An error of step 2. The summary holds no span, so the spans of `diagnostic` are empty and its files unset:
/// `at` names the place of the primary span, `label_at` the place of each label, and `edit_at` the place
/// of each edit of each fix, in order.
#[derive(Clone, PartialEq, Debug)]
pub struct SigError {
    pub diagnostic: Diagnostic,
    pub at: SigPlace,
    pub label_at: Vec<SigPlace>,
    pub edit_at: Vec<Vec<SigPlace>>,
}

/// A place that a summary can name: an import or a test of a file by its index, or a part of a declaration.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SigPlace {
    File(FileId),
    Import(FileId, u32),
    ImportName(FileId, u32, u32),
    ImportLocal(FileId, u32, u32),
    Test(FileId, u32),
    Decl(DefId, DeclPart),
}

/// A part of a declaration by its position (`language/types-and-checking.md`, section 13.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DeclPart {
    Whole,
    Name,
    TypeParam(u32),
    Param(u32),
    ParamName(u32),
    ParamType(u32),
    Result,
    /// The path after `from` of an `extern fn`.
    File,
    Field(u32),
    FieldType(u32),
    Variant(u32),
    VariantField(u32, u32),
    VariantFieldType(u32, u32),
    Type,
}

/// The diagnostic of one error of step 2: each place gets its file and the span that the HIR of that file gives it.
/// An edit at the place `Whole` of a declaration inserts its text at the start of the declaration.
pub fn sig_diagnostic<'a>(error: &SigError, hir_of: impl Fn(FileId) -> &'a FileHir) -> Diagnostic {
    let mut diagnostic = error.diagnostic.clone();
    diagnostic.span = place_span(error.at, &hir_of);
    for (label, &at) in diagnostic.labels.iter_mut().zip(&error.label_at) {
        label.file = place_file(at);
        label.span = place_span(at, &hir_of);
    }
    for (fix, places) in diagnostic.fixes.iter_mut().zip(&error.edit_at) {
        for (edit, &at) in fix.edits.iter_mut().zip(places) {
            edit.file = place_file(at);
            let span = place_span(at, &hir_of);
            edit.span = match at {
                SigPlace::Decl(_, DeclPart::Whole) => Span::new(span.start, span.start),
                _ => span,
            };
        }
    }
    if diagnostic.code == canoa_base::Code(2001)
        && let Some(label) = diagnostic.labels.first()
    {
        let line = hir_of(label.file).lines.line(label.span.start) + 1;
        diagnostic.message = diagnostic.message.replace("<line>", &line.to_string());
    }
    diagnostic
}

fn place_file(at: SigPlace) -> FileId {
    match at {
        SigPlace::Import(file, _)
        | SigPlace::ImportName(file, _, _)
        | SigPlace::ImportLocal(file, _, _)
        | SigPlace::Test(file, _)
        | SigPlace::File(file) => file,
        SigPlace::Decl(def, _) => def.file,
    }
}

fn place_span<'a>(at: SigPlace, hir_of: &impl Fn(FileId) -> &'a FileHir) -> Span {
    let hir = hir_of(place_file(at));
    match at {
        SigPlace::File(_) => Span::default(),
        SigPlace::Import(_, i) => hir
            .index
            .imports
            .get(i as usize)
            .map(|site| site.specifier)
            .unwrap_or_default(),
        SigPlace::ImportName(_, i, n) => hir
            .index
            .imports
            .get(i as usize)
            .and_then(|site| site.names.get(n as usize))
            .copied()
            .unwrap_or_default(),
        SigPlace::ImportLocal(_, i, n) => {
            let Some(entry) = hir
                .index
                .imports
                .get(i as usize)
                .and_then(|site| site.entries.get(n as usize))
            else {
                return Span::default();
            };
            hir.summary
                .imports
                .get(i as usize)
                .and_then(|import| import.names.locals().nth(n as usize))
                .map(|local| Span::new(entry.whole.end - local.len() as u32, entry.whole.end))
                .unwrap_or(entry.whole)
        }
        SigPlace::Test(_, i) => hir
            .items
            .iter()
            .filter(|(_, item)| matches!(item.kind, ItemKind::Test { .. }))
            .nth(i as usize)
            .map_or(Span::default(), |(id, _)| hir.index.items[id]),
        SigPlace::Decl(def, part) => decl_span(hir, def.decl, part),
    }
}

/// The span of a part of a declaration in the HIR of its file.
pub(crate) fn decl_span(hir: &FileHir, decl: DeclIndex, part: DeclPart) -> Span {
    let Some((id, item)) = hir.items.iter().find(|(_, item)| item.decl == Some(decl)) else {
        return Span::default();
    };
    let whole = hir.index.items[id];
    let name = || name_span(hir, whole);
    if let ItemKind::Record {
        type_params,
        fields,
    } = &item.kind
    {
        if let DeclPart::FieldType(index) = part {
            return fields
                .get(index as usize)
                .map_or(whole, |field| hir.index.types[field.ty]);
        }
        if let DeclPart::TypeParam(index) = part {
            return hir
                .index
                .occurrences
                .iter()
                .filter(|occ| {
                    occ.role == Role::Decl
                        && whole.start <= occ.span.start
                        && occ.span.end <= whole.end
                })
                .nth(index as usize + 1)
                .map_or(whole, |occ| occ.span);
        }
        if let DeclPart::Field(index) = part {
            return hir
                .index
                .occurrences
                .iter()
                .filter(|occ| {
                    occ.role == Role::Decl
                        && whole.start <= occ.span.start
                        && occ.span.end <= whole.end
                })
                .nth(index as usize + 1 + type_params.len())
                .map_or(whole, |occ| occ.span);
        }
    }
    if let ItemKind::Enum {
        type_params,
        raw,
        variants,
    } = &item.kind
    {
        if part == DeclPart::Type {
            return raw.map_or(whole, |ty| hir.index.types[ty]);
        }
        if let DeclPart::VariantFieldType(variant, field) = part {
            return variants
                .get(variant as usize)
                .and_then(|variant| variant.fields.get(field as usize))
                .map_or(whole, |field| hir.index.types[field.ty]);
        }
        let offset = match part {
            DeclPart::TypeParam(index) => Some(index as usize + 1),
            DeclPart::Variant(index) | DeclPart::VariantField(index, _) => {
                variants.get(index as usize).and_then(|variant| {
                    let field = match part {
                        DeclPart::VariantField(_, field)
                            if (field as usize) < variant.fields.len() =>
                        {
                            field as usize + 1
                        }
                        DeclPart::VariantField(_, _) => return None,
                        _ => 0,
                    };
                    Some(
                        1 + type_params.len()
                            + variants[..index as usize]
                                .iter()
                                .map(|variant| 1 + variant.fields.len())
                                .sum::<usize>()
                            + field,
                    )
                })
            }
            _ => None,
        };
        if let Some(offset) = offset {
            return hir
                .index
                .occurrences
                .iter()
                .filter(|occ| {
                    occ.role == Role::Decl
                        && whole.start <= occ.span.start
                        && occ.span.end <= whole.end
                })
                .nth(offset)
                .map_or(whole, |occ| occ.span);
        }
    }
    if let ItemKind::Impl { .. } = &item.kind {
        let name_span = name();
        return match part {
            DeclPart::Whole => whole,
            DeclPart::Name => name_span,
            DeclPart::TypeParam(index) => hir
                .index
                .occurrences
                .iter()
                .filter(|occ| {
                    occ.role == Role::Decl
                        && whole.start <= occ.span.start
                        && occ.span.end <= whole.end
                })
                .nth(index as usize + 1)
                .map_or(name_span, |occ| occ.span),
            DeclPart::Type => {
                let tail_start = name_span.end as usize;
                let brace = hir.text[tail_start..whole.end as usize]
                    .find('{')
                    .map_or(whole.end as usize, |offset| tail_start + offset);
                let trimmed = hir.text[tail_start..brace].trim_end();
                if trimmed.is_empty() {
                    Span::new(name_span.end, name_span.end)
                } else {
                    Span::new(name_span.end, (tail_start + trimmed.len()) as u32)
                }
            }
            _ => whole,
        };
    }
    let ItemKind::Fn { sig, body } = &item.kind else {
        return match part {
            DeclPart::Name => name(),
            _ => whole,
        };
    };
    let type_span = |ty: TypeExprId| hir.index.types[ty];
    match part {
        DeclPart::Whole => whole,
        DeclPart::Name => name(),
        DeclPart::ParamName(i) => hir.bodies[*body]
            .params
            .get(i as usize)
            .map_or_else(name, |pat| hir.index.bodies[*body].pats[*pat]),
        DeclPart::Param(i) | DeclPart::ParamType(i) => sig
            .params
            .get(i as usize)
            .map_or_else(name, |param| type_span(param.ty)),
        DeclPart::Result => sig.result.map_or_else(name, type_span),
        DeclPart::File => sig.file.as_ref().map_or_else(name, |(_, span)| *span),
        _ => whole,
    }
}

/// The span of the name of the item at `whole`: its first declaring occurrence.
pub fn name_span(hir: &FileHir, whole: Span) -> Span {
    let occurrences = &hir.index.occurrences;
    let first = occurrences.partition_point(|o| o.span.start < whole.start);
    occurrences[first..]
        .iter()
        .take_while(|o| o.span.end <= whole.end)
        .find(|o| o.role == Role::Decl)
        .map_or(whole, |o| o.span)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Binding {
    Error,
    Def(DefId),
    Module(FileId),
    Foreign {
        target: Target,
        spec: Box<str>,
        name: Box<str>,
    },
}

/// `owner`: the `impl` that holds a function or a constant.
#[derive(Clone, PartialEq, Debug)]
pub struct DefSig {
    pub name: Box<str>,
    pub vis: Vis,
    pub cfg: CfgSet,
    pub caps: Capabilities,
    pub owner: Option<DefId>,
    pub kind: DefKind,
}

#[derive(Clone, PartialEq, Debug)]
pub enum DefKind {
    Opaque {
        intrinsic: Box<str>,
        type_params: Vec<TypeParamTy>,
    },
    /// The type parameters of a member of an `impl` are those of the `impl`, then its own: `Ty::Param` counts them in that order.
    Fn {
        type_params: Vec<TypeParamTy>,
        receiver: Option<Written>,
        params: Vec<ParamTy>,
        result: Ty,
        is_async: bool,
        intrinsic: Option<Box<str>>,
        marks: Marks,
        /// The targets with an inline text of an `extern fn`; the others use the host form (FFI2).
        native: Option<Box<[Target]>>,
    },
    Record {
        type_params: Vec<TypeParamTy>,
        fields: Vec<FieldTy>,
    },
    Enum {
        type_params: Vec<TypeParamTy>,
        raw: Option<Ty>,
        variants: Vec<VariantTy>,
    },
    Alias {
        type_params: Vec<TypeParamTy>,
        ty: Ty,
    },
    /// `target`: the type whose members the `impl` declares, with its type parameters as `Ty::Param`;
    /// `None` for a name space (`language/prelude-and-std.md`, section 2.2, point 5).
    Impl {
        target: Option<Ty>,
        type_params: Vec<TypeParamTy>,
    },
    /// The type of the name. `None`: a private binding with no written type; step 3 infers it.
    Const(Option<Ty>),
    Let(Option<Ty>),
    ExternType {
        entries: Vec<(Target, Box<str>)>,
    },
}

/// `no_optional`: the parameter is in the set `Q` of its declaration, so it cannot be bound to an optional type
/// (TYP4; `language/types-and-checking.md`, section 10.4). A type parameter can be bound to an optional type
/// when `no_optional` is false and `bounds` holds neither `Hashable` nor `Comparable` (TYP4). Step 3 reads both
/// for the errors of `language/types-and-checking.md`, sections 4.6, 5.3, 6.6 and 10.4.
#[derive(Clone, PartialEq, Debug)]
pub struct TypeParamTy {
    pub name: Box<str>,
    pub bounds: Capabilities,
    /// The bits of `bounds` in the order in which the constraints are written (FFI9).
    pub order: Box<[u8]>,
    pub no_optional: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ParamTy {
    pub name: Box<str>,
    pub ty: Ty,
    pub written: Written,
    pub optional: bool,
    pub has_default: bool,
    pub rest: bool,
    pub marks: Marks,
}

/// `indirect`: the field lies on a cycle of types held by value (VAL10, MOD8).
#[derive(Clone, PartialEq, Debug)]
pub struct FieldTy {
    pub name: Box<str>,
    pub ty: Ty,
    pub optional: bool,
    pub has_default: bool,
    pub indirect: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct VariantTy {
    pub name: Box<str>,
    /// The mark `from`: the variant takes its value without its name (SYN5).
    pub from: bool,
    pub fields: Vec<FieldTy>,
    pub raw: Option<Lit>,
}

/// The bit of each capability and prelude constraint in `Capabilities`, by its name.
const CAPABILITIES: [&str; 8] = [
    "Equatable",
    "Hashable",
    "Comparable",
    "Display",
    "Json",
    "AnyNumber",
    "AnyWhole",
    "Joinable",
];

/// The prelude files whose top-level names every file sees (`language/prelude-and-std.md`, section 2.1).
const PRELUDE_FILES: u32 = 4;

/// The declaration file of `std:json`.
pub const JSON_FILE: FileId = FileId(4);
/// The declaration file of `std:http`.
pub const HTTP_FILE: FileId = FileId(9);

/// Validate names together for exactly one package, including modules not emitted on a target.
pub fn check_test_names(files: &[(FileId, &Summary)]) -> Vec<SigError> {
    let mut seen = FxHashMap::default();
    let mut errors = Vec::new();
    for &(file, summary) in files {
        for (index, name) in summary.tests.iter().enumerate() {
            if name.is_empty() || name.chars().any(|ch| ch <= '\u{1f}' || ch == '\u{7f}') {
                continue;
            }
            let at = SigPlace::Test(file, index as u32);
            if let Some(first) = seen.get(name) {
                let mut diagnostic = diag(
                    "test-name",
                    Span::default(),
                    "A test name is a plain, unique string literal.",
                );
                diagnostic.labels.push(crate::diag::label(
                    file,
                    Span::default(),
                    "First test with this name.",
                ));
                errors.push(SigError {
                    diagnostic,
                    at,
                    label_at: vec![*first],
                    edit_at: vec![],
                });
            } else {
                seen.insert(name.clone(), at);
            }
        }
    }
    errors
}

/// Step 2. Small and sequential: it sees all summaries at one time, so import cycles are legal (MOD8).
pub fn resolve(files: &[ResolveInput<'_>], configs: &Configs) -> Signatures {
    let by_file: FxHashMap<FileId, &ResolveInput<'_>> =
        files.iter().map(|input| (input.file, input)).collect();
    let mut sigs = Signatures {
        entry: files
            .iter()
            .find(|input| {
                input.entry
                    && input.summary.decls.iter().any(|d| {
                        d.name.as_ref() == "main"
                            && d.owner.is_none()
                            && matches!(d.kind, DeclKind::Fn(_))
                    })
            })
            .map(|input| input.file),
        shared_json: [Target::Rust, Target::Swift]
            .into_iter()
            .find(|&target| configs.list.iter().any(|config| config.target == target)),
        ..Signatures::default()
    };
    for input in files {
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            if input.file == FileId(0) && declaration.intrinsic.as_deref() == Some("type.Result") {
                sigs.prelude_result = Some(DefId {
                    file: input.file,
                    decl: DeclIndex(index as u32),
                });
            }

            if input.file == FileId(0)
                && matches!(declaration.kind, DeclKind::Opaque { .. })
                && declaration.intrinsic.as_deref() == Some("type.Error")
            {
                sigs.prelude_error = Some(DefId {
                    file: input.file,
                    decl: DeclIndex(index as u32),
                });
            }

            if input.file == FileId(0) && declaration.intrinsic.as_deref() == Some("type.Task") {
                sigs.prelude_task = Some(DefId {
                    file: input.file,
                    decl: DeclIndex(index as u32),
                });
            }

            if matches!(&declaration.kind, DeclKind::Const(binding) | DeclKind::Let(binding) if binding.literal)
            {
                sigs.initializers_run_no_code.insert(DefId {
                    file: input.file,
                    decl: DeclIndex(index as u32),
                });
            }
        }
    }
    let mut choices = Vec::new();
    for input in files {
        if let Some(twin) = input.twin {
            let other = by_file.get(&twin).map(|i| i.path).unwrap_or("module.canoa");
            let mut diagnostic = diag(
                "same-module-name",
                Span::default(),
                format!("`{}` and `{other}` name one module.", input.path),
            );
            diagnostic.labels.push(crate::diag::label(
                twin,
                Span::default(),
                "The other source file.",
            ));
            sigs.errors.push(SigError {
                diagnostic,
                at: SigPlace::File(input.file),
                label_at: vec![SigPlace::File(twin)],
                edit_at: Vec::new(),
            });
        }
        for (n, (import, target)) in input.summary.imports.iter().zip(input.imports).enumerate() {
            let (key, message) = match target {
                ImportTarget::Missing => (
                    "module-not-found",
                    format!("Cannot find the module `{}`.", import.spec),
                ),
                ImportTarget::LeavesSource => (
                    "import-leaves-source",
                    format!("`{}` leaves the source folder of the package.", import.spec),
                ),
                _ => continue,
            };
            sigs.errors.push(SigError {
                diagnostic: diag(key, Span::default(), message),
                at: SigPlace::Import(input.file, n as u32),
                label_at: Vec::new(),
                edit_at: Vec::new(),
            });
        }
        let mut names: FxHashMap<&str, Vec<Bound<'_>>> = FxHashMap::default();
        for (index, import) in input.summary.imports.iter().enumerate() {
            for (n, local) in import.names.locals().enumerate() {
                let at = SigPlace::ImportLocal(input.file, index as u32, n as u32);
                if crate::diag::reserved_prefix(local) {
                    sigs.errors.push(SigError {
                        diagnostic: crate::diag::reserved_name(local, Span::default()),
                        at,
                        label_at: Vec::new(),
                        edit_at: Vec::new(),
                    });
                }
                // A foreign name exists only for its target (types, section 2.4).
                let target = match input.imports.get(index) {
                    Some(ImportTarget::Foreign { target, spec }) => {
                        if *target == Target::Ts
                            && **spec == *"global"
                            && let ImportNames::Names(names) = &import.names
                            && *names[n].0 != *local
                        {
                            sigs.errors.push(SigError {
                                diagnostic: diag(
                                    "global-rename",
                                    Span::default(),
                                    "A global cannot be renamed. Import it under its own name, or read it as a member of `globalThis`.",
                                ),
                                at,
                                label_at: Vec::new(),
                                edit_at: Vec::new(),
                            });
                        }
                        Some(*target)
                    }
                    _ => None,
                };
                let bound = Bound {
                    at,
                    cfg: &import.cfg,
                    target,
                };
                let list = names.entry(local).or_default();
                if let Some(first) = list.iter().rev().find(|first| first.meets(&bound, configs)) {
                    let mut error = duplicate_name(local, at, first.at);
                    configurations::overlap(configs, first.cfg, bound.cfg, local, &mut error);
                    sigs.errors.push(error);
                }
                list.push(bound);
            }
        }
        for (n, decl) in input.summary.decls.iter().enumerate() {
            if !names_a_decl(decl) {
                continue;
            }
            let def = DefId {
                file: input.file,
                decl: DeclIndex(n as u32),
            };
            if !input.file.is_declaration() && crate::diag::reserved_prefix(&decl.name) {
                sigs.errors.push(SigError {
                    diagnostic: crate::diag::reserved_name(&decl.name, Span::default()),
                    at: SigPlace::Decl(def, DeclPart::Name),
                    label_at: Vec::new(),
                    edit_at: Vec::new(),
                });
            }
            let at = SigPlace::Decl(def, DeclPart::Name);
            if decl.cfg != CfgExpr::True {
                sigs.conditions.insert(def, decl.cfg.clone());
                sigs.own_conditions.insert(def, decl.cfg.clone());
            }
            if crate::diag::pattern_cell(&decl.name) {
                continue;
            }
            let bound = Bound {
                at,
                cfg: &decl.cfg,
                target: None,
            };
            let list = names.entry(&decl.name).or_default();
            let mut first = list.iter().rev().find(|first| first.meets(&bound, configs));
            let declared = |bound: &&Bound<'_>| matches!(bound.at, SigPlace::Decl(..));
            if let Some(other) = list.iter().rev().find(declared)
                && let SigPlace::Decl(other_def, _) = other.at
            {
                if first.is_none() && sigs.twin(configs, other_def, def, decl) {
                    continue;
                }
                first = first.or(Some(other));
            }
            if let Some(first) = first {
                let mut error = duplicate_name(&decl.name, at, first.at);
                let cfg = match first.at {
                    SigPlace::Decl(def, _) => sigs.conditions.get(&def).unwrap_or(first.cfg),
                    _ => first.cfg,
                };
                configurations::overlap(configs, cfg, &decl.cfg, &decl.name, &mut error);
                sigs.errors.push(error);
            }
            list.push(bound);
        }
        let scope = scope(input, &by_file, configs, &mut sigs, &mut choices);
        sigs.scopes.insert(input.file, scope);
    }
    let found = reexports(files, &by_file, configs, &mut choices);
    sigs.errors.extend(found);
    for input in files {
        let names = input
            .summary
            .imports
            .iter()
            .filter_map(|import| match &import.names {
                ImportNames::ReExport(names) => Some(names),
                _ => None,
            });
        let mut seen = canoa_base::FxHashSet::default();
        let found: Vec<_> = names
            .flatten()
            .filter(|name| seen.insert(&***name))
            .flat_map(|name| match exported(&by_file, configs, input.file, name) {
                Exported::Defs(defs) => defs,
                _ => Vec::new(),
            })
            .filter(|(def, _)| def.file != input.file)
            .collect();
        if !found.is_empty() {
            sigs.reexports.insert(input.file, found);
        }
    }
    let expanding = std::cell::RefCell::default();
    let alias_uses = std::cell::RefCell::default();
    for input in files {
        for (i, decl) in input.summary.decls.iter().enumerate() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(i as u32),
            };
            let types = Types {
                file: input.file,
                summary: input.summary,
                scope: &sigs.scopes[&input.file],
                by_file: &by_file,
                scopes: &sigs.scopes,
                expanding: &expanding,
                aliases: &alias_uses,
            };
            let mut errors = Vec::new();
            let kind = types.def_kind(def, decl, &mut errors);
            sigs.errors.extend(errors);
            let sig = DefSig {
                name: decl.name.clone(),
                vis: decl.vis,
                cfg: configs.eval(&decl.cfg),
                caps: Capabilities::default(),
                owner: decl.owner.map(|decl| DefId {
                    file: input.file,
                    decl,
                }),
                kind,
            };
            if sigs.entry == Some(input.file)
                && decl.name.as_ref() == "main"
                && decl.owner.is_none()
            {
                // The start of the program uses `main` in every configuration.
                let has = sigs.available(configs, def);
                if !sigs.twins.contains_key(&def) && !configs.all().is_subset(has) {
                    let missing = configurations::missing(configs, configs.all(), has);
                    sigs.errors.push(SigError {
                        diagnostic: diag(
                            "missing-in-configuration",
                            Span::default(),
                            format!("`main` does not exist {missing}. Declare it there also."),
                        ),
                        at: SigPlace::Decl(def, DeclPart::Name),
                        label_at: Vec::new(),
                        edit_at: Vec::new(),
                    });
                }
                let valid = match &sig.kind {
                    DefKind::Fn {
                        type_params,
                        params,
                        result,
                        ..
                    } => {
                        decl.vis == Vis::Export
                            && type_params.is_empty()
                            && matches!(result, Ty::Void | Ty::Int)
                            && (params.is_empty()
                                || (params.len() == 1
                                    && params[0].ty == Ty::Array(Box::new(Ty::String))
                                    && params[0].written == Written::Plain
                                    && !params[0].has_default
                                    && !params[0].rest))
                    }
                    _ => false,
                };
                if !valid {
                    sigs.errors.push(SigError{diagnostic:diag("main-form",Span::default(),"`main` of the entry module has one of eight forms: `export fn main()`, with `async` or not, with the parameter `args: string[]` or not, and with the result type `int` or none."),at:SigPlace::Decl(def,DeclPart::Name),label_at:Vec::new(),edit_at:Vec::new()});
                }
            }
            if !input.file.is_declaration()
                && let DefKind::Enum { raw, variants, .. } = &sig.kind
            {
                let swift = configs
                    .list
                    .iter()
                    .any(|config| config.target == Target::Swift);
                let mut names = FxHashMap::default();
                for (index, variant) in variants.iter().enumerate() {
                    let at = SigPlace::Decl(def, DeclPart::Variant(index as u32));
                    if crate::diag::reserved_prefix(&variant.name) {
                        sigs.errors.push(SigError {
                            diagnostic: crate::diag::reserved_name(&variant.name, Span::default()),
                            at,
                            label_at: Vec::new(),
                            edit_at: Vec::new(),
                        });
                    }
                    let converted = canoa_base::swift_variant_name(&variant.name);
                    if swift && raw.is_some() && converted == "allCases" {
                        sigs.errors.push(SigError {
                            diagnostic: diag("allcases-variant", Span::default(), "A raw-value enum cannot have the variant `AllCases` when the build unit has the Swift target."),
                            at, label_at: Vec::new(), edit_at: Vec::new(),
                        });
                    }
                    let first = *names.entry(converted.clone()).or_insert(index);
                    if swift && first != index && variants[first].name != variant.name {
                        let mut diagnostic = diag(
                            if sig.vis == Vis::Public {
                                "public-name-collision"
                            } else {
                                "swift-variant-collision"
                            },
                            Span::default(),
                            format!(
                                "`{}` and `{}` have the same Swift variant name `{converted}`.",
                                variants[first].name, variant.name
                            ),
                        );
                        diagnostic.labels.push(crate::diag::label(
                            def.file,
                            Span::default(),
                            "First variant with this Swift name.",
                        ));
                        sigs.errors.push(SigError {
                            diagnostic,
                            at,
                            label_at: vec![SigPlace::Decl(def, DeclPart::Variant(first as u32))],
                            edit_at: Vec::new(),
                        });
                    }
                }
            }
            sigs.defs.insert(def, sig);
        }
    }
    let order: Vec<_> = files
        .iter()
        .flat_map(|input| {
            input
                .summary
                .decls
                .iter()
                .enumerate()
                .filter_map(|(index, declaration)| {
                    matches!(
                        declaration.kind,
                        DeclKind::Record { .. } | DeclKind::Enum { .. }
                    )
                    .then_some(DefId {
                        file: input.file,
                        decl: DeclIndex(index as u32),
                    })
                })
        })
        .collect();
    configurations::signatures(files, &mut sigs);
    generic_records::validate(&mut sigs, &alias_uses.into_inner());
    resolve_impls(files, configs, &mut sigs);
    public_signatures(files, &mut sigs);
    externs::signatures(files, configs, &mut sigs);
    public_names(files, configs, &mut sigs);
    visibility::exports(files, configs, &mut sigs);
    visibility::swift_names(files, configs, &mut sigs);
    visibility::rust_names(files, configs, &mut sigs);
    mark_indirect(&mut sigs, &order);
    crate::from_variants::validate(files, &mut sigs);
    configurations::choices(configs, choices, &mut sigs);
    sigs
}

/// One binding of a top-level name while step 2 looks for two that meet.
struct Bound<'a> {
    at: SigPlace,
    cfg: &'a CfgExpr,
    /// The target of a foreign name.
    target: Option<Target>,
}

impl Bound<'_> {
    /// Whether one build can have both; two bindings of one branch meet also where no configuration has the branch.
    fn meets(&self, other: &Bound<'_>, configs: &Configs) -> bool {
        (self.target.is_none() || other.target.is_none() || self.target == other.target)
            && configurations::meet(configs, self.cfg, other.cfg)
    }
}

/// A name that more than one import or declaration binds, for step 2 to compare them.
struct Choice {
    /// The file and the name that gets the choice; `None` for a re-export, which binds no name here.
    file: Option<FileId>,
    name: Box<str>,
    parts: Vec<Part>,
}

/// One declaration behind such a name, with the condition of the import and of the re-exports on the way.
#[derive(Clone)]
struct Part {
    binding: Binding,
    cfg: CfgExpr,
    at: SigPlace,
}

fn resolve_impls(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    // Inherit owner visibility onto impl members across all files first.
    let mut impl_targets: FxHashMap<DefId, DefId> = FxHashMap::default();
    for input in files {
        let mut decls_by_name: FxHashMap<&str, DefId> = FxHashMap::default();
        for (index, decl) in input.summary.decls.iter().enumerate() {
            if names_a_decl(decl)
                && matches!(decl.kind, DeclKind::Record { .. } | DeclKind::Enum { .. })
            {
                decls_by_name.entry(&decl.name).or_insert(DefId {
                    file: input.file,
                    decl: DeclIndex(index as u32),
                });
            }
        }
        for (index, decl) in input.summary.decls.iter().enumerate() {
            if matches!(decl.kind, DeclKind::Impl { .. })
                && let Some(&target_def) = decls_by_name.get(decl.name.as_ref())
            {
                let impl_def = DefId {
                    file: input.file,
                    decl: DeclIndex(index as u32),
                };
                impl_targets.insert(impl_def, target_def);
            }
        }
        if !input.file.is_declaration() {
            for (index, decl) in input.summary.decls.iter().enumerate() {
                if let Some(owner_idx) = decl.owner {
                    let owner_def = DefId {
                        file: input.file,
                        decl: owner_idx,
                    };
                    if let Some(&target_def) = impl_targets.get(&owner_def) {
                        let target_vis = sigs.defs[&target_def].vis;
                        let member_def = DefId {
                            file: input.file,
                            decl: DeclIndex(index as u32),
                        };
                        if let Some(member) = sigs.defs.get_mut(&member_def) {
                            member.vis = target_vis;
                        }
                    }
                }
            }
        }
    }

    // Validate user impl headers and member collisions.
    type MemberEntries = Vec<(DefId, DeclPart, bool)>;
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        let mut type_members: FxHashMap<DefId, FxHashMap<String, MemberEntries>> =
            FxHashMap::default();

        for (index, decl) in input.summary.decls.iter().enumerate() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            match &decl.kind {
                DeclKind::Record { fields, .. } => {
                    let entries = type_members.entry(def).or_default();
                    for (i, field) in fields.iter().enumerate() {
                        entries.entry(field.name.to_string()).or_default().push((
                            def,
                            DeclPart::Field(i as u32),
                            false,
                        ));
                    }
                }
                DeclKind::Enum { raw, variants, .. } => {
                    let entries = type_members.entry(def).or_default();
                    if raw.is_some() {
                        for reserved in ["raw", "from", "all"] {
                            entries.entry(reserved.to_string()).or_default().push((
                                def,
                                DeclPart::Name,
                                false,
                            ));
                        }
                    }
                    for (vi, variant) in variants.iter().enumerate() {
                        if raw.is_some() && matches!(&*variant.name, "raw" | "from" | "all") {
                            sigs.errors.push(SigError {
                                diagnostic: diag(
                                    "duplicate-member",
                                    Span::default(),
                                    format!(
                                        "`{}` has two members named `{}`: every enum with raw values has its own.",
                                        decl.name, variant.name
                                    ),
                                ),
                                at: SigPlace::Decl(def, DeclPart::Variant(vi as u32)),
                                label_at: Vec::new(),
                                edit_at: Vec::new(),
                            });
                        }
                        entries.entry(variant.name.to_string()).or_default().push((
                            def,
                            DeclPart::Variant(vi as u32),
                            false,
                        ));
                        for (fi, field) in variant.fields.iter().enumerate() {
                            entries.entry(field.name.to_string()).or_default().push((
                                def,
                                DeclPart::VariantField(vi as u32, fi as u32),
                                false,
                            ));
                        }
                    }
                }
                _ => {}
            }
        }

        for (index, decl) in input.summary.decls.iter().enumerate() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            if let DeclKind::Impl { type_params } = &decl.kind {
                let binding = sigs.scopes[&input.file]
                    .get(decl.name.as_ref())
                    .and_then(|list| list.first())
                    .cloned();
                if crate::build::is_prelude_impl_name(&decl.name)
                    && !matches!(binding, Some(Binding::Def(def)) if def.file == input.file)
                {
                    continue;
                }
                match binding {
                    Some(Binding::Def(target_def)) => {
                        let target_sig = &sigs.defs[&target_def];
                        if target_def.file != input.file
                            || matches!(
                                target_sig.kind,
                                DefKind::ExternType { .. } | DefKind::Opaque { .. }
                            )
                        {
                            let error = diag(
                                "impl-foreign-type",
                                Span::default(),
                                format!(
                                    "`impl` stands in the module that declares `{}`. Write a plain function.",
                                    decl.name
                                ),
                            );
                            sigs.errors.push(SigError {
                                diagnostic: error,
                                at: SigPlace::Decl(def, DeclPart::Name),
                                label_at: Vec::new(),
                                edit_at: Vec::new(),
                            });
                        } else if let DefKind::Alias { ty, .. } = &target_sig.kind {
                            let target_name = match ty {
                                Ty::Named(inner, _) => sigs.defs[inner].name.to_string(),
                                _ => decl.name.to_string(),
                            };
                            let mut error = diag(
                                "impl-on-alias",
                                Span::default(),
                                format!("`{}` is an alias. Write `impl {target_name}`.", decl.name),
                            );
                            error.fixes.push(fix(
                                input.file,
                                format!("Write `impl {target_name}`"),
                                false,
                                vec![(Span::default(), target_name)],
                            ));
                            sigs.errors.push(SigError {
                                diagnostic: error,
                                at: SigPlace::Decl(def, DeclPart::Name),
                                label_at: Vec::new(),
                                edit_at: vec![vec![SigPlace::Decl(def, DeclPart::Name)]],
                            });
                        } else if let DefKind::Record {
                            type_params: target_params,
                            ..
                        }
                        | DefKind::Enum {
                            type_params: target_params,
                            ..
                        } = &target_sig.kind
                        {
                            let valid = type_params.len() == target_params.len()
                                && type_params
                                    .iter()
                                    .zip(target_params)
                                    .all(|(a, b)| a.name == b.name && a.bounds.is_empty());
                            if !valid {
                                let form = if target_params.is_empty() {
                                    decl.name.to_string()
                                } else {
                                    format!(
                                        "{}<{}>",
                                        decl.name,
                                        target_params
                                            .iter()
                                            .map(|p| &*p.name)
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    )
                                };
                                let replacement = if target_params.is_empty() {
                                    String::new()
                                } else {
                                    format!(
                                        "<{}>",
                                        target_params
                                            .iter()
                                            .map(|p| &*p.name)
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    )
                                };
                                let at = if type_params.is_empty() {
                                    SigPlace::Decl(def, DeclPart::Name)
                                } else {
                                    SigPlace::Decl(def, DeclPart::TypeParam(0))
                                };
                                let mut error = diag(
                                    "impl-type-parameters",
                                    Span::default(),
                                    format!(
                                        "This `impl` writes the type parameters of `{}` as its declaration names them: `{form}`.",
                                        decl.name
                                    ),
                                );
                                error.fixes.push(fix(
                                    input.file,
                                    format!("Write `{form}`"),
                                    false,
                                    vec![(Span::default(), replacement)],
                                ));
                                sigs.errors.push(SigError {
                                    diagnostic: error,
                                    at,
                                    label_at: Vec::new(),
                                    edit_at: vec![vec![SigPlace::Decl(def, DeclPart::Type)]],
                                });
                            }
                        } else {
                            sigs.errors
                                .push(unknown_type(&decl.name, (def, DeclPart::Name)));
                        }
                    }
                    _ => {
                        if !decl.name.is_empty() {
                            sigs.errors
                                .push(unknown_type(&decl.name, (def, DeclPart::Name)));
                        }
                    }
                }
            }
            if let Some(owner_idx) = decl.owner {
                let owner_def = DefId {
                    file: input.file,
                    decl: owner_idx,
                };
                if let Some(&target_def) = impl_targets.get(&owner_def) {
                    let target_name = sigs.defs[&target_def].name.clone();
                    if decl.cfg != CfgExpr::True {
                        sigs.conditions.insert(def, decl.cfg.clone());
                        sigs.own_conditions.insert(def, decl.cfg.clone());
                    }
                    let is_fn = matches!(decl.kind, DeclKind::Fn(_));
                    let list = type_members
                        .entry(target_def)
                        .or_default()
                        .entry(decl.name.to_string())
                        .or_default();
                    let conflict = match list.first() {
                        Some(&(first, part, first_is_fn)) => {
                            if is_fn && first_is_fn && sigs.twin(configs, first, def, decl) {
                                sigs.errors
                                    .extend(configurations::mismatch(sigs, first, def));
                                continue;
                            }
                            Some((first, part))
                        }
                        None => None,
                    };
                    if let Some((first_def, first_part)) = conflict {
                        let mut error = diag(
                            "duplicate-member",
                            Span::default(),
                            format!("`{target_name}` has two members named `{}`.", decl.name),
                        );
                        if first_def != def {
                            error.labels.push(crate::diag::label(
                                first_def.file,
                                Span::default(),
                                "First member.",
                            ));
                        }
                        sigs.errors.push(SigError {
                            diagnostic: error,
                            at: SigPlace::Decl(def, DeclPart::Name),
                            label_at: if first_def != def {
                                vec![SigPlace::Decl(first_def, first_part)]
                            } else {
                                Vec::new()
                            },
                            edit_at: Vec::new(),
                        });
                    }
                    list.push((def, DeclPart::Name, is_fn));
                }
            }
        }
    }
}

/// Native entries are determined by declarations, including types nested in containers.
fn public_signatures(files: &[ResolveInput<'_>], sigs: &mut Signatures) {
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        for index in 0..input.summary.decls.len() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            let signature = &sigs.defs[&def];
            // A member of an `impl` has the visibility of its type.
            if signature.vis != Vis::Public
                || matches!(signature.kind, DefKind::Const(_) | DefKind::Let(_))
            {
                continue;
            }
            let mut errors = Vec::new();
            for (part, ty) in generic_records::signature(&signature.kind) {
                if let Some((code, message)) = public_type_error(ty, sigs) {
                    errors.push((part, diag(code, Span::default(), message)));
                }
            }
            if let DefKind::Fn { params, native, .. } = &signature.kind {
                for (index, param) in params.iter().enumerate() {
                    // `build` reports the pattern of a top-level function at its place.
                    if signature.owner.is_some() && param.name.is_empty() {
                        errors.push((
                            DeclPart::Param(index as u32),
                            diag(
                                "public-pattern-parameter",
                                Span::default(),
                                "A public function parameter has one name. Destructure it inside the body.",
                            ),
                        ));
                    }
                    // `externs` reports an `extern fn`, `public` or not.
                    if native.is_none()
                        && param.written == Written::Mut
                        && externs::is_function(&param.ty)
                    {
                        errors.push((
                            DeclPart::ParamType(index as u32),
                            crate::diag::amp_function_at_boundary(
                                Span::default(),
                                &signature.name,
                                false,
                            ),
                        ));
                    }
                }
            }
            for (part, diagnostic) in errors {
                sigs.errors.push(SigError {
                    diagnostic,
                    at: SigPlace::Decl(def, part),
                    label_at: Vec::new(),
                    edit_at: Vec::new(),
                });
            }
        }
    }
}

/// The path words that Rust takes as no name of an item or a field.
const RUST_PATH_NAMES: &[&str] = &["self", "super", "crate", "Self"];

/// The names of the fields and the variants of a type, each with its place.
fn data_names(kind: &DefKind) -> Vec<(DeclPart, Box<str>)> {
    match kind {
        DefKind::Record { fields, .. } => (0..)
            .zip(fields)
            .map(|(index, field)| (DeclPart::Field(index), field.name.clone()))
            .collect(),
        DefKind::Enum { variants, .. } => (0..)
            .zip(variants)
            .flat_map(|(index, variant)| {
                let fields = (0..).zip(&variant.fields).map(move |(at, field)| {
                    (DeclPart::VariantField(index, at), field.name.clone())
                });
                std::iter::once((DeclPart::Variant(index), variant.name.clone())).chain(fields)
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn public_names(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let mut targets = Vec::new();
    for config in &configs.list {
        if !targets.contains(&config.target) {
            targets.push(config.target);
        }
    }
    // The scope of a native name: its target, its file outside Swift and its owner.
    type NativeName = (Target, Option<FileId>, Box<str>, String);
    let mut names: FxHashMap<NativeName, Vec<DefId>> = FxHashMap::default();
    let mut reported = canoa_base::FxHashSet::default();
    let mut reserved_declarations = canoa_base::FxHashSet::default();
    let mut reserved_members = canoa_base::FxHashSet::default();
    let mut reserved_parameters = canoa_base::FxHashSet::default();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            let is_fn = matches!(declaration.kind, DeclKind::Fn(_));
            let constant =
                declaration.owner.is_none() && matches!(declaration.kind, DeclKind::Const(_));
            if sigs.defs[&def].vis != Vis::Public
                || !is_fn
                    && !constant
                    && !matches!(
                        declaration.kind,
                        DeclKind::Record { .. }
                            | DeclKind::Enum { .. }
                            | DeclKind::Alias { .. }
                            | DeclKind::ExternType { .. }
                    )
            {
                continue;
            }
            // A member shares a name space with the other members of its type.
            let owner = declaration.owner.map_or("".into(), |owner| {
                input.summary.decls[owner.0 as usize].name.clone()
            });
            // Kotlin has an `enum class` for an enum with no payload and no type parameter (kotlin.md, section 5.2).
            let enum_name = if owner.is_empty() {
                &declaration.name
            } else {
                &owner
            };
            let enum_class = input.summary.decls.iter().any(|decl| {
                decl.name == *enum_name
                    && decl.owner.is_none()
                    && matches!(&decl.kind, DeclKind::Enum { type_params, variants, .. }
                        if type_params.is_empty() && variants.iter().all(|variant| variant.fields.is_empty()))
            });
            for &target in &targets {
                let native = if constant && target == Target::Rust {
                    canoa_base::rust_state_name(&declaration.name)
                } else if is_fn || constant {
                    canoa_base::native_member_name(&declaration.name, target)
                } else {
                    declaration.name.to_string()
                };
                let active = configs
                    .list
                    .iter()
                    .enumerate()
                    .filter(|(_, config)| config.target == target)
                    .fold(0, |bits, (index, _)| bits | (1u64 << index));
                if sigs.defs[&def].cfg.0 & active == 0 {
                    continue;
                }
                if target == Target::Rust
                    && RUST_PATH_NAMES.contains(&native.as_str())
                    && reserved_declarations.insert(def)
                {
                    sigs.errors.push(SigError {
                        diagnostic: diag(
                            "rust-reserved-public",
                            Span::default(),
                            format!(
                                "`{}` has the Rust name `{native}`, which cannot be public.",
                                declaration.name
                            ),
                        ),
                        at: SigPlace::Decl(def, DeclPart::Name),
                        label_at: Vec::new(),
                        edit_at: Vec::new(),
                    });
                }
                let reserved = match target {
                    Target::Swift => {
                        canoa_base::SWIFT_STANDARD_NAMES.contains(&native.as_str())
                            || canoa_base::SWIFT_RUNTIME_NAMES.contains(&native.as_str())
                    }
                    Target::Kotlin => canoa_base::KOTLIN_STANDARD_NAMES.contains(&native.as_str()),
                    _ => false,
                };
                let reserved_code = if target == Target::Swift {
                    "swift-reserved-name"
                } else {
                    "kotlin-reserved-name"
                };
                // A member of `Any`, `Object` or `Enum` (kotlin.md, section 5.4).
                let reserved = reserved
                    || target == Target::Kotlin
                        && is_fn
                        && !owner.is_empty()
                        && canoa_base::kotlin_member_reserved(&native, enum_class);
                if reserved && reserved_declarations.insert(def) {
                    sigs.errors.push(SigError { diagnostic: diag(reserved_code, Span::default(), format!("The public native name `{native}` is reserved by the {target:?} runtime.")), at: SigPlace::Decl(def, DeclPart::Name), label_at: Vec::new(), edit_at: Vec::new() });
                }
                let mut fields: Vec<(String, DeclPart, Box<str>)> = Vec::new();
                for (part, name) in data_names(&sigs.defs[&def].kind) {
                    if !matches!(part, DeclPart::Variant(_)) {
                        let native = canoa_base::native_member_name(&name, target);
                        // The fields of one variant share a name space, and so do the fields of a record.
                        let scope = |part: &DeclPart| match part {
                            DeclPart::VariantField(variant, _) => Some(*variant),
                            _ => None,
                        };
                        let first = fields.iter().find(|(other, at, written)| {
                            *other == native && scope(at) == scope(&part) && *written != name
                        });
                        if let Some((_, _, written)) = first
                            && reserved_members.insert((def, part))
                        {
                            let message = format!(
                                "`{written}` and `{name}` have the same {target:?} native name `{native}`."
                            );
                            sigs.errors.push(SigError {
                                diagnostic: diag("public-name-collision", Span::default(), message),
                                at: SigPlace::Decl(def, part),
                                label_at: Vec::new(),
                                edit_at: Vec::new(),
                            });
                        }
                        fields.push((native, part, name.clone()));
                    }
                    let (code, taken) = match target {
                        Target::Rust => ("rust-reserved-public", RUST_PATH_NAMES),
                        Target::Swift => (reserved_code, canoa_base::SWIFT_STANDARD_NAMES),
                        Target::Kotlin => (reserved_code, canoa_base::KOTLIN_STANDARD_NAMES),
                        Target::Ts => continue,
                    };
                    // `Companion`, or a member of `java.lang.Enum` (kotlin.md, section 5.2).
                    let hidden = target == Target::Kotlin
                        && matches!(part, DeclPart::Variant(_))
                        && canoa_base::kotlin_variant_reserved(&name, enum_class);
                    if (hidden || taken.contains(&&*name)) && reserved_members.insert((def, part)) {
                        sigs.errors.push(SigError {
                            diagnostic: diag(code, Span::default(), format!("The public name `{name}` is reserved by {target:?}. Choose another name.")),
                            at: SigPlace::Decl(def, part),
                            label_at: Vec::new(),
                            edit_at: Vec::new(),
                        });
                    }
                }
                if let DefKind::Fn { params, .. } = &sigs.defs[&def].kind {
                    for (index, param) in params.iter().enumerate() {
                        let reserved = match target {
                            Target::Swift => {
                                canoa_base::SWIFT_STANDARD_NAMES.contains(&param.name.as_ref())
                            }
                            Target::Kotlin => {
                                canoa_base::KOTLIN_STANDARD_NAMES.contains(&param.name.as_ref())
                            }
                            _ => false,
                        };
                        if reserved && reserved_parameters.insert((def, index)) {
                            sigs.errors.push(SigError { diagnostic: diag(reserved_code, Span::default(), format!("The public parameter name `{}` is reserved by {target:?}. Choose another name.", param.name)), at: SigPlace::Decl(def, DeclPart::ParamName(index as u32)), label_at: Vec::new(), edit_at: Vec::new() });
                        }
                    }
                }
                let scope = (target != Target::Swift || !owner.is_empty()).then_some(input.file);
                let prior = names
                    .entry((target, scope, owner.clone(), native.clone()))
                    .or_default();
                if let Some(&first) = prior
                    .iter()
                    .find(|first| sigs.defs[first].cfg.0 & sigs.defs[&def].cfg.0 & active != 0)
                    && reported.insert((first, def))
                {
                    let mut diagnostic = diag(
                        "public-name-collision",
                        Span::default(),
                        format!(
                            "`{}` and `{}` have the same {target:?} native name `{native}`.",
                            sigs.defs[&first].name, declaration.name
                        ),
                    );
                    diagnostic.labels.push(crate::diag::label(
                        first.file,
                        Span::default(),
                        "First public declaration with this native name.",
                    ));
                    sigs.errors.push(SigError {
                        diagnostic,
                        at: SigPlace::Decl(def, DeclPart::Name),
                        label_at: vec![SigPlace::Decl(first, DeclPart::Name)],
                        edit_at: Vec::new(),
                    });
                }
                prior.push(def);
            }
        }
    }
}

fn public_type_error(ty: &Ty, sigs: &Signatures) -> Option<(&'static str, String)> {
    let mut pending = vec![ty];
    let mut visited = canoa_base::FxHashSet::default();
    while let Some(current) = pending.pop() {
        match current {
            Ty::Error => return None,
            Ty::Shape(_) => return Some(("inline-record-in-public", "An inline record cannot stand in a public signature. Declare a public named type instead.".into())),
            Ty::Never => return Some(("boundary-type", "`never` has no native boundary form.".into())),
            Ty::TextWriter => return Some(("boundary-type", "`TextWriter` has no native boundary form.".into())),
            Ty::Range => return Some(("boundary-type", "`Range` has no native boundary form.".into())),
            Ty::Named(def, args) => {
                let target = &sigs.defs[def];
                if def.file.is_declaration() && (def.file.0 >= PRELUDE_FILES || target.name.as_ref() == "Task") {
                    return Some(("boundary-type", format!("`{}` has no native boundary form.", target.name)));
                }
                let is_extern = matches!(target.kind, DefKind::ExternType { .. });
                if target.vis != Vis::Public && !def.file.is_declaration() && !is_extern {
                    return Some(("non-public-type-in-public", format!("`{}` is not public and cannot stand in a public signature.", target.name)));
                }
                pending.extend(args.iter().rev());
                if visited.insert(*def) && let DefKind::Alias { ty, .. } = &target.kind { pending.push(ty); }
            }
            Ty::Optional(inner) | Ty::Array(inner) | Ty::Set(inner) => pending.push(inner),
            Ty::Map(key, value) => pending.extend([value.as_ref(), key.as_ref()]),
            Ty::Tuple(parts) => pending.extend(parts.iter().rev()),
            Ty::Fn { params, result, .. } => pending.extend(std::iter::once(result.as_ref()).chain(params.iter().rev())),
            _ => {}
        }
    }
    None
}

fn fields(kind: &DefKind) -> impl Iterator<Item = &FieldTy> {
    let record = match kind {
        DefKind::Record { fields, .. } => Some(fields.as_slice()),
        _ => None,
    };
    let variants = match kind {
        DefKind::Enum { variants, .. } => variants.as_slice(),
        _ => &[],
    };
    record
        .into_iter()
        .flatten()
        .chain(variants.iter().flat_map(|variant| &variant.fields))
}

/// The type parameters that each generic declaration holds by value, by their index.
type HeldParams = FxHashMap<DefId, canoa_base::FxHashSet<u32>>;

/// The named types and the type parameters held by value; collections and function values end a value path (VAL10).
fn held_types(ty: &Ty, held: &HeldParams) -> (Vec<DefId>, Vec<u32>) {
    let (mut found, mut params) = (Vec::new(), Vec::new());
    let mut todo = vec![ty];
    while let Some(ty) = todo.pop() {
        match ty {
            Ty::Named(def, args) => {
                found.push(*def);
                if let Some(held) = held.get(def) {
                    let args = (0..).zip(args).filter(|(index, _)| held.contains(index));
                    todo.extend(args.map(|(_, arg)| arg));
                }
            }
            Ty::Param(index) => params.push(*index),
            Ty::Optional(inner) => todo.push(inner),
            Ty::Tuple(parts) => todo.extend(parts.iter().rev()),
            Ty::Shape(parts) => todo.extend(parts.iter().rev().map(|(_, ty)| ty)),
            _ => {}
        }
    }
    (found, params)
}

fn held_params(sigs: &Signatures, order: &[DefId]) -> HeldParams {
    let generic: Vec<_> = (order.iter())
        .filter(|def| {
            matches!(&sigs.defs[def].kind, DefKind::Record { type_params, .. } | DefKind::Enum { type_params, .. }
                if !type_params.is_empty())
        })
        .collect();
    let mut held = HeldParams::default();
    loop {
        let mut changed = false;
        for def in &generic {
            for field in fields(&sigs.defs[def].kind) {
                let (_, params) = held_types(&field.ty, &held);
                for param in params {
                    changed |= held.entry(**def).or_default().insert(param);
                }
            }
        }
        if !changed {
            return held;
        }
    }
}

/// Iterative Tarjan walk in input order. A deep chain never consumes the machine stack.
fn mark_indirect(sigs: &mut Signatures, order: &[DefId]) {
    let ids: FxHashMap<_, _> = order
        .iter()
        .enumerate()
        .map(|(index, def)| (*def, index))
        .collect();
    let held = held_params(sigs, order);
    let edges: Vec<Vec<usize>> = order
        .iter()
        .map(|def| {
            fields(&sigs.defs[def].kind)
                .flat_map(|field| held_types(&field.ty, &held).0)
                .filter_map(|def| ids.get(&def).copied())
                .collect()
        })
        .collect();
    let mut indices = vec![None; order.len()];
    let mut low = vec![0; order.len()];
    let mut active = vec![false; order.len()];
    let mut components = vec![0; order.len()];
    let mut stack = Vec::new();
    let mut frames = Vec::new();
    let mut next_index = 0;
    let mut next_component = 0;
    for root in 0..order.len() {
        if indices[root].is_some() {
            continue;
        }
        indices[root] = Some(next_index);
        low[root] = next_index;
        next_index += 1;
        active[root] = true;
        stack.push(root);
        frames.push((root, 0));
        while let Some((node, next)) = frames.last_mut() {
            let node = *node;
            if let Some(&to) = edges[node].get(*next) {
                *next += 1;
                if let Some(index) = indices[to] {
                    if active[to] {
                        low[node] = low[node].min(index);
                    }
                } else {
                    indices[to] = Some(next_index);
                    low[to] = next_index;
                    next_index += 1;
                    active[to] = true;
                    stack.push(to);
                    frames.push((to, 0));
                }
                continue;
            }
            frames.pop();
            if low[node] == indices[node].expect("visited node") {
                loop {
                    let member = stack.pop().expect("active component");
                    active[member] = false;
                    components[member] = next_component;
                    if member == node {
                        break;
                    }
                }
                next_component += 1;
            }
            if let Some(&(parent, _)) = frames.last() {
                low[parent] = low[parent].min(low[node]);
            }
        }
    }
    for (node, def) in order.iter().enumerate() {
        let mark = |field: &mut FieldTy| {
            field.indirect = held_types(&field.ty, &held)
                .0
                .iter()
                .filter_map(|def| ids.get(def))
                .any(|&target| components[node] == components[target]);
        };
        match &mut sigs.defs.get_mut(def).expect("record declaration").kind {
            DefKind::Record { fields, .. } => fields.iter_mut().for_each(mark),
            DefKind::Enum { variants, .. } => variants
                .iter_mut()
                .flat_map(|variant| &mut variant.fields)
                .for_each(mark),
            _ => unreachable!("only records and enums enter the value graph"),
        }
    }
}

/// A declaration that names something: not an `impl`, which writes the name of a type, and not a member.
fn names_a_decl(decl: &DeclSig) -> bool {
    decl.owner.is_none() && !matches!(decl.kind, DeclKind::Impl { .. })
}

fn duplicate_name(name: &str, at: SigPlace, first: SigPlace) -> SigError {
    let mut diagnostic = diag(
        "duplicate-name",
        Span::default(),
        format!("`{name}` is declared two times in this scope; the first is on line `<line>`."),
    );
    diagnostic.labels.push(crate::diag::label(
        place_file(at),
        Span::default(),
        "First declaration.",
    ));
    SigError {
        diagnostic,
        at,
        label_at: vec![first],
        edit_at: Vec::new(),
    }
}

/// The top-level names of one file: its own declarations, its imports, then the prelude. The first
/// binding of a name wins.
fn scope(
    input: &ResolveInput<'_>,
    by_file: &FxHashMap<FileId, &ResolveInput<'_>>,
    configs: &Configs,
    sigs: &mut Signatures,
    choices: &mut Vec<Choice>,
) -> FxHashMap<Box<str>, Vec<Binding>> {
    let Signatures {
        twins,
        errors,
        conditions,
        ..
    } = sigs;
    let mut scope: FxHashMap<Box<str>, Vec<Binding>> = FxHashMap::default();
    // The parts of each name in source order, a declaration first.
    let mut parts: Vec<(Box<str>, Vec<Part>)> = Vec::new();
    let mut positions: FxHashMap<Box<str>, usize> = FxHashMap::default();
    let mut part = |name: &str, binding: Binding, cfg: CfgExpr, at: SigPlace| {
        let position = *positions.entry(name.into()).or_insert(parts.len());
        if position == parts.len() {
            parts.push((name.into(), Vec::new()));
        }
        parts[position].1.push(Part { binding, cfg, at });
    };
    fn defs(file: FileId, summary: &Summary) -> Vec<(DefId, &DeclSig)> {
        let decls = summary.decls.iter().enumerate();
        decls
            .map(move |(i, decl)| {
                let def = DefId {
                    file,
                    decl: DeclIndex(i as u32),
                };
                (def, decl)
            })
            .collect::<Vec<_>>()
    }
    for (def, decl) in defs(input.file, input.summary) {
        if names_a_decl(decl) && !twins.contains_key(&def) {
            let cfg = conditions.get(&def).cloned().unwrap_or(CfgExpr::True);
            let at = SigPlace::Decl(def, DeclPart::Name);
            part(&decl.name, Binding::Def(def), cfg, at);
        }
    }
    let imports = input.summary.imports.iter().zip(input.imports).enumerate();
    for (i, (import, target)) in imports {
        let place = |n: usize| SigPlace::ImportLocal(input.file, i as u32, n as u32);
        let mut add = |name: &str, n: usize, binding: Binding, cfg: &CfgExpr| {
            part(name, binding, import.cfg.and(cfg), place(n));
        };
        let rejection = match &import.names {
            ImportNames::Names(_) | ImportNames::ReExport(_) if import.spec.starts_with("std:") => {
                if let ImportNames::Names(names) = &import.names {
                    for (n, (_, local)) in names.iter().enumerate() {
                        add(local, n, Binding::Error, &CfgExpr::True);
                    }
                }
                Some((
                    "std-named-import",
                    format!(
                        "A `std` module is imported as a namespace: `import * as module from \"{}\"`.",
                        import.spec
                    ),
                ))
            }
            ImportNames::Default(local) if !matches!(target, ImportTarget::Foreign { .. }) => {
                add(local, 0, Binding::Error, &CfgExpr::True);
                Some((
                    "ts-import-default",
                    format!(
                        "Canoa has no default import. Import the names: `import {{ {local} }} from \"{}\"`.",
                        import.spec
                    ),
                ))
            }
            ImportNames::ReExportAll(_) if !matches!(target, ImportTarget::Foreign { .. }) => {
                Some((
                    "ts-export-star",
                    format!(
                        "Canoa has no `export *`. List the names: `export {{ names }} from \"{}\"`.",
                        import.spec
                    ),
                ))
            }
            _ => None,
        };
        if let Some((code, message)) = rejection {
            errors.push(SigError {
                diagnostic: diag(code, Span::default(), message),
                at: SigPlace::Import(input.file, i as u32),
                label_at: Vec::new(),
                edit_at: Vec::new(),
            });
            continue;
        }
        let names: &[_] = match &import.names {
            ImportNames::Names(names) => names,
            _ => &[],
        };
        match target {
            ImportTarget::Module(other) => {
                let Some(other) = by_file.get(other) else {
                    continue;
                };
                if let ImportNames::ReExport(names) = &import.names {
                    for (n, name) in names.iter().enumerate() {
                        if let Exported::Missing(private) =
                            exported(by_file, configs, other.file, name)
                        {
                            let error = not_exported(input.file, i, n, &import.spec, name, private);
                            errors.push(error);
                        }
                    }
                }
                if let ImportNames::All(alias) = &import.names {
                    add(alias, 0, Binding::Module(other.file), &CfgExpr::True);
                    let mut seen = canoa_base::FxHashSet::default();
                    for name in exports(other.summary).filter(|name| seen.insert(*name)) {
                        let local = format!("{alias}.{name}");
                        match exported(by_file, configs, other.file, name) {
                            Exported::Defs(defs) => {
                                for (def, cfg) in defs {
                                    add(&local, 0, Binding::Def(def), &cfg);
                                }
                            }
                            _ => add(&local, 0, Binding::Error, &CfgExpr::True),
                        }
                    }
                }
                let ImportNames::Names(names) = &import.names else {
                    continue;
                };
                for (n, (name, local)) in names.iter().enumerate() {
                    match exported(by_file, configs, other.file, name) {
                        Exported::Defs(defs) => {
                            for (def, cfg) in defs {
                                add(local, n, Binding::Def(def), &cfg);
                            }
                        }
                        Exported::Broken => add(local, n, Binding::Error, &CfgExpr::True),
                        Exported::Missing(private) => {
                            errors.push(not_exported(
                                input.file,
                                i,
                                n,
                                &import.spec,
                                name,
                                private,
                            ));
                            add(local, n, Binding::Error, &CfgExpr::True);
                        }
                    }
                }
            }
            ImportTarget::Foreign { target, spec } => {
                for (n, local) in import.names.locals().enumerate() {
                    let binding = Binding::Foreign {
                        target: *target,
                        spec: spec.clone(),
                        name: names.get(n).map_or(local, |(name, _)| name).into(),
                    };
                    add(local, n, binding, &CfgExpr::True);
                }
            }
            ImportTarget::Missing | ImportTarget::LeavesSource | ImportTarget::Ambiguous { .. } => {
                for (n, (_, local)) in names.iter().enumerate() {
                    add(local, n, Binding::Error, &CfgExpr::True);
                }
                if let ImportNames::All(alias) = &import.names {
                    add(alias, 0, Binding::Error, &CfgExpr::True);
                }
            }
        }
    }
    for (name, parts) in parts {
        let mut bindings: Vec<_> = parts.iter().map(|part| part.binding.clone()).collect();
        // A TypeScript name is a value of the language, and a name of another target is not.
        let is_ts = |binding: &Binding| matches!(binding, Binding::Foreign { target, .. } if *target == Target::Ts);
        if matches!(bindings[0], Binding::Foreign { .. })
            && let Some(at) = bindings.iter().position(is_ts)
        {
            bindings.swap(0, at);
        }
        scope.insert(name.clone(), bindings);
        if parts.len() > 1 || parts[0].cfg != CfgExpr::True {
            choices.push(Choice {
                file: Some(input.file),
                name,
                parts,
            });
        }
    }
    for file in (0..PRELUDE_FILES).map(FileId) {
        let Some(prelude) = by_file.get(&file) else {
            continue;
        };
        for (def, decl) in defs(file, prelude.summary) {
            if decl.owner.is_none() {
                let bindings = scope.entry(decl.name.clone()).or_default();
                bindings.push(Binding::Def(def));
            }
        }
    }
    scope
}

/// What a module exports with a name; a re-export leads to the module that declares it (CD-types-10).
enum Exported {
    /// The declarations, each with the condition of the re-exports on the way: more than one when each `#if`
    /// branch exports another.
    Defs(Vec<(DefId, CfgExpr)>),
    /// No export; the private declaration of that name, when there is one.
    Missing(Option<DefId>),
    /// The error of an import or a re-export on the way is the one diagnostic of the mistake.
    Broken,
}

/// The names that a module exports: its declarations, then its re-exports.
fn exports(summary: &Summary) -> impl Iterator<Item = &str> {
    let decls = summary
        .decls
        .iter()
        .filter(|decl| names_a_decl(decl) && decl.vis != Vis::Private)
        .map(|decl| &*decl.name);
    let reexports = summary
        .imports
        .iter()
        .flat_map(|import| match &import.names {
            ImportNames::ReExport(names) => names.as_slice(),
            _ => &[],
        });
    decls.chain(reexports.map(|name| &**name))
}

/// The error of a name that the module scope lacks or that binds to no declaration. It is nothing when the
/// import of the name has the error, and `other` when the name is no name `m.x` of a module alias.
pub(crate) fn missing_name(
    scope: Option<&FxHashMap<Box<str>, Vec<Binding>>>,
    name: &str,
    type_name: bool,
    other: impl FnOnce() -> Diagnostic,
) -> Option<Diagnostic> {
    let binding = |name: &str| scope?.get(name)?.first();
    let first = name.split_once('.').map_or(name, |(first, _)| first);
    if let Some(Binding::Foreign { target, .. }) = binding(first) {
        let language = match target {
            Target::Ts if type_name => {
                return Some(diag(
                    "foreign-name-as-type",
                    Span::default(),
                    format!("`{name}` is a TypeScript type; declare an `extern type` for it."),
                ));
            }
            Target::Ts => unreachable!("a TypeScript name is a value"),
            Target::Rust => "Rust",
            Target::Swift => "Swift",
            Target::Kotlin => "Kotlin",
        };
        return Some(diag(
            "foreign-name-use",
            Span::default(),
            format!("`{first}` is a {language} name; use it in raw text or through `extern`."),
        ));
    }
    if matches!(binding(name), Some(Binding::Error)) {
        return None;
    }
    match name.split_once('.') {
        Some((alias, member)) if binding(name).is_none() => match binding(alias) {
            Some(Binding::Module(_)) => Some(not_exported_by(alias, member)),
            _ => None,
        },
        _ => Some(other()),
    }
}

/// The module after `from` of each re-export of `name` in a file, with its condition.
fn reexported<'a>(
    input: &'a ResolveInput<'_>,
    name: &'a str,
) -> impl Iterator<Item = (&'a ImportTarget, &'a CfgExpr)> {
    let imports = input.summary.imports.iter().zip(input.imports);
    imports.filter_map(move |(import, target)| match &import.names {
        ImportNames::ReExport(names) if names.iter().any(|found| **found == *name) => {
            Some((target, &import.cfg))
        }
        _ => None,
    })
}

fn exported(
    by_file: &FxHashMap<FileId, &ResolveInput<'_>>,
    configs: &Configs,
    file: FileId,
    name: &str,
) -> Exported {
    exported_on(by_file, configs, name, &mut vec![file], &CfgExpr::True)
}

/// The exports of the last file of `path`, which the re-exports of the files before it reach with `under`.
fn exported_on(
    by_file: &FxHashMap<FileId, &ResolveInput<'_>>,
    configs: &Configs,
    name: &str,
    path: &mut Vec<FileId>,
    under: &CfgExpr,
) -> Exported {
    let file = path[path.len() - 1];
    let Some(input) = by_file.get(&file) else {
        return Exported::Broken;
    };
    let mut private = None;
    let mut found = Vec::new();
    // What the module exports so far; the error of two exports that meet stands at the second.
    let mut taken: Vec<&CfgExpr> = Vec::new();
    for (index, decl) in input.summary.decls.iter().enumerate() {
        if !names_a_decl(decl) || *decl.name != *name {
            continue;
        }
        let def = DefId {
            file,
            decl: DeclIndex(index as u32),
        };
        if decl.vis == Vis::Private {
            private = private.or(Some(def));
        } else {
            // A later declaration of the name is a twin of the first one.
            if taken.is_empty() {
                found.push((def, under.clone()));
            }
            taken.push(&decl.cfg);
        }
    }
    let mut reexports = false;
    for (target, cfg) in reexported(input, name) {
        reexports = true;
        if taken
            .iter()
            .any(|other| configurations::meet(configs, other, cfg))
        {
            continue;
        }
        taken.push(cfg);
        let ImportTarget::Module(next) = target else {
            return Exported::Broken;
        };
        if path.contains(next) {
            return Exported::Broken;
        }
        path.push(*next);
        let list = exported_on(by_file, configs, name, path, &under.and(cfg));
        path.pop();
        let Exported::Defs(list) = list else {
            return Exported::Broken;
        };
        found.extend(list);
    }
    if found.is_empty() && !reexports {
        return Exported::Missing(private);
    }
    Exported::Defs(found)
}

/// The errors of the re-exports themselves: their cycles and two exported names that are equal.
fn reexports(
    files: &[ResolveInput<'_>],
    by_file: &FxHashMap<FileId, &ResolveInput<'_>>,
    configs: &Configs,
    choices: &mut Vec<Choice>,
) -> Vec<SigError> {
    let mut errors = Vec::new();
    let mut cycles = canoa_base::FxHashSet::default();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        let mut exports: FxHashMap<&str, Vec<Bound<'_>>> = FxHashMap::default();
        for (index, decl) in input.summary.decls.iter().enumerate() {
            if names_a_decl(decl) && decl.vis != Vis::Private {
                let def = DefId {
                    file: input.file,
                    decl: DeclIndex(index as u32),
                };
                exports.entry(&decl.name).or_default().push(Bound {
                    at: SigPlace::Decl(def, DeclPart::Name),
                    cfg: &decl.cfg,
                    target: None,
                });
            }
        }
        for (index, import) in input.summary.imports.iter().enumerate() {
            let ImportNames::ReExport(names) = &import.names else {
                continue;
            };
            for (position, name) in names.iter().enumerate() {
                let at = SigPlace::ImportName(input.file, index as u32, position as u32);
                let bound = Bound {
                    at,
                    cfg: &import.cfg,
                    target: None,
                };
                let list = exports.entry(name).or_default();
                if let Some(first) = list.iter().find(|first| first.meets(&bound, configs)) {
                    let mut diagnostic = diag(
                        "duplicate-name",
                        Span::default(),
                        format!("This module already exports `{name}`."),
                    );
                    diagnostic.labels.push(crate::diag::label(
                        input.file,
                        Span::default(),
                        "First export of this name.",
                    ));
                    errors.push(SigError {
                        diagnostic,
                        at,
                        label_at: vec![first.at],
                        edit_at: Vec::new(),
                    });
                    continue;
                }
                list.push(bound);
                let Some(cycle) = reexport_cycle(by_file, input.file, name) else {
                    continue;
                };
                if cycle
                    .iter()
                    .all(|file| cycles.insert((*file, name.clone())))
                {
                    let path = cycle
                        .iter()
                        .chain([&input.file])
                        .map(|file| {
                            let path = by_file[file].path;
                            format!("`{}`", path.rsplit_once('.').map_or(path, |(path, _)| path))
                        })
                        .collect::<Vec<_>>()
                        .join(" -> ");
                    errors.push(SigError {
                        diagnostic: diag(
                            "reexport-cycle",
                            Span::default(),
                            format!("The re-exports of `{name}` form a cycle: {path}."),
                        ),
                        at,
                        label_at: Vec::new(),
                        edit_at: Vec::new(),
                    });
                }
            }
        }
        for (name, list) in exports.iter().filter(|(_, list)| list.len() > 1) {
            let mut parts = Vec::new();
            for bound in list {
                let defs = match bound.at {
                    SigPlace::Decl(def, _) => vec![(def, CfgExpr::True)],
                    SigPlace::ImportName(_, index, _) => match input.imports[index as usize] {
                        ImportTarget::Module(next) => {
                            match exported(by_file, configs, next, name) {
                                Exported::Defs(defs) => defs,
                                _ => Vec::new(),
                            }
                        }
                        _ => Vec::new(),
                    },
                    _ => unreachable!("an export is a declaration or a re-export"),
                };
                parts.extend(defs.into_iter().map(|(def, cfg)| Part {
                    binding: Binding::Def(def),
                    cfg: bound.cfg.and(&cfg),
                    at: bound.at,
                }));
            }
            choices.push(Choice {
                file: None,
                name: (*name).into(),
                parts,
            });
        }
    }
    errors
}

/// The files on the cycle of re-exports of `name` that starts and ends at `start`.
fn reexport_cycle(
    by_file: &FxHashMap<FileId, &ResolveInput<'_>>,
    start: FileId,
    name: &str,
) -> Option<Vec<FileId>> {
    fn closes(
        by_file: &FxHashMap<FileId, &ResolveInput<'_>>,
        path: &mut Vec<FileId>,
        name: &str,
    ) -> bool {
        let Some(input) = path.last().and_then(|file| by_file.get(file)) else {
            return false;
        };
        let declared =
            |decl: &DeclSig| names_a_decl(decl) && *decl.name == *name && decl.vis != Vis::Private;
        if input.summary.decls.iter().any(declared) {
            return false;
        }
        for (target, _) in reexported(input, name) {
            let ImportTarget::Module(next) = target else {
                continue;
            };
            if *next == path[0] {
                return true;
            }
            if !path.contains(next) {
                path.push(*next);
                if closes(by_file, path, name) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
    let mut path = vec![start];
    closes(by_file, &mut path, name).then_some(path)
}

fn not_exported(
    file: FileId,
    import: usize,
    name_index: usize,
    spec: &str,
    name: &str,
    private: Option<DefId>,
) -> SigError {
    let mut diagnostic = not_exported_by(spec, name);
    let mut edit_at = Vec::new();
    if let Some(def) = private {
        diagnostic.fixes.push(fix(
            def.file,
            format!("Export `{name}`"),
            false,
            vec![(Span::default(), "export ".into())],
        ));
        edit_at.push(vec![SigPlace::Decl(def, DeclPart::Whole)]);
    }
    SigError {
        diagnostic,
        at: SigPlace::ImportName(file, import as u32, name_index as u32),
        label_at: Vec::new(),
        edit_at,
    }
}

fn not_exported_by(module: &str, name: &str) -> Diagnostic {
    diag(
        "name-not-exported",
        Span::default(),
        format!("`{module}` does not export `{name}`."),
    )
}

/// A use of an alias in a signature, as the alias applied to its arguments.
pub(super) type AliasUse = (DefId, DeclPart, Ty);

/// The type space of one file while its declarations get their types.
struct Types<'a> {
    file: FileId,
    summary: &'a Summary,
    scope: &'a FxHashMap<Box<str>, Vec<Binding>>,
    by_file: &'a FxHashMap<FileId, &'a ResolveInput<'a>>,
    scopes: &'a FxHashMap<FileId, FxHashMap<Box<str>, Vec<Binding>>>,
    /// The aliases that the type being resolved is inside.
    expanding: &'a std::cell::RefCell<Vec<DefId>>,
    /// Each use of an alias with its written arguments: its target does not name them.
    aliases: &'a std::cell::RefCell<Vec<AliasUse>>,
}

impl Types<'_> {
    fn same_file_nominal(&self, name: &str) -> Option<&[TypeParamText]> {
        self.scope
            .get(name)?
            .iter()
            .find_map(|binding| match binding {
                Binding::Def(def) if def.file == self.file => {
                    match &self.summary.decls.get(def.decl.0 as usize)?.kind {
                        DeclKind::Opaque { type_params }
                        | DeclKind::Record { type_params, .. }
                        | DeclKind::Enum { type_params, .. } => Some(type_params.as_slice()),
                        _ => None,
                    }
                }
                _ => None,
            })
    }

    fn def_kind(&self, def: DefId, decl: &DeclSig, errors: &mut Vec<SigError>) -> DefKind {
        let owner_params: Vec<TypeParamText> = decl
            .owner
            .and_then(|owner| self.summary.decls.get(owner.0 as usize))
            .map(|owner| match &owner.kind {
                DeclKind::Impl { type_params } => {
                    if let Some(target_params) = self.same_file_nominal(&owner.name)
                        && type_params.len() == target_params.len()
                        && type_params
                            .iter()
                            .zip(target_params)
                            .all(|(a, b)| a.name == b.name)
                    {
                        target_params.to_vec()
                    } else {
                        type_params.clone()
                    }
                }
                _ => Vec::new(),
            })
            .unwrap_or_default();
        match &decl.kind {
            DeclKind::Opaque { type_params } => DefKind::Opaque {
                intrinsic: decl.intrinsic.clone().expect("opaque intrinsic"),
                type_params: type_params.iter().map(type_param).collect(),
            },
            DeclKind::Fn(sig) | DeclKind::ExternFn { sig, .. } => {
                let names: Vec<&TypeParamText> =
                    owner_params.iter().chain(&sig.type_params).collect();
                let params = sig.params.iter().enumerate().map(|(i, param)| ParamTy {
                    name: param.name.clone().unwrap_or_default(),
                    ty: self.ty(
                        &param.ty,
                        &names,
                        (def, DeclPart::ParamType(i as u32)),
                        errors,
                    ),
                    written: param.written,
                    optional: param.optional,
                    has_default: param.has_default,
                    rest: param.rest,
                    marks: param.marks,
                });
                let params: Vec<ParamTy> = params.collect();
                if !def.file.is_declaration() {
                    let mut seen_default = false;
                    for (i, p) in params.iter().enumerate() {
                        if p.rest {
                            let valid = i + 1 == params.len()
                                && matches!(p.ty, Ty::Array(_) | Ty::Error)
                                && !p.has_default
                                && p.written == Written::Plain;
                            if !valid {
                                errors.push(SigError {
                                    diagnostic: diag(
                                        "rest-parameter",
                                        Span::default(),
                                        "A rest parameter is the last parameter, has an array type, and has no default and no `&`.",
                                    ),
                                    at: SigPlace::Decl(def, DeclPart::ParamType(i as u32)),
                                    label_at: Vec::new(),
                                    edit_at: Vec::new(),
                                });
                            }
                        } else if p.has_default {
                            seen_default = true;
                        } else if seen_default {
                            errors.push(SigError {
                                diagnostic: diag(
                                    "default-order",
                                    Span::default(),
                                    format!(
                                        "`{}` has no default and follows a parameter with one.",
                                        p.name
                                    ),
                                ),
                                at: SigPlace::Decl(def, DeclPart::ParamType(i as u32)),
                                label_at: Vec::new(),
                                edit_at: Vec::new(),
                            });
                        }
                    }
                }
                let result = match &sig.result {
                    Some(result) => self.ty(result, &names, (def, DeclPart::Result), errors),
                    None => Ty::Void,
                };
                let mut type_params: Vec<_> = names.iter().map(|p| type_param(p)).collect();
                if !def.file.is_declaration() {
                    let mut pending: Vec<_> = params
                        .iter()
                        .map(|param| &param.ty)
                        .chain(std::iter::once(&result))
                        .collect();
                    while let Some(ty) = pending.pop() {
                        match ty {
                            Ty::Optional(inner) => {
                                if let Ty::Param(index) = inner.as_ref()
                                    && let Some(parameter) = type_params.get_mut(*index as usize)
                                {
                                    parameter.no_optional = true;
                                }
                                pending.push(inner);
                            }
                            Ty::Array(inner) | Ty::Set(inner) => pending.push(inner),
                            Ty::Map(key, value) => pending.extend([key.as_ref(), value.as_ref()]),
                            Ty::Tuple(parts) | Ty::Named(_, parts) => pending.extend(parts.iter()),
                            Ty::Shape(fields) => pending.extend(fields.iter().map(|(_, ty)| ty)),
                            Ty::Fn { params, result, .. } => {
                                pending.extend(params.iter());
                                pending.push(result);
                            }
                            _ => {}
                        }
                    }
                }
                DefKind::Fn {
                    type_params,
                    receiver: sig.receiver,
                    params,
                    result,
                    is_async: sig.is_async,
                    intrinsic: decl.intrinsic.clone(),
                    marks: sig.marks,
                    native: match &decl.kind {
                        DeclKind::ExternFn { inline, .. } => Some(inline.as_slice().into()),
                        _ => None,
                    },
                }
            }
            DeclKind::Impl { type_params } => DefKind::Impl {
                target: self.builtin(&decl.name, &[]).or_else(|| {
                    self.type_decl(&decl.name).map(|def| {
                        // `impl` on an alias is `impl-on-alias`: no member then belongs to it.
                        if self
                            .summary
                            .decls
                            .get(def.decl.0 as usize)
                            .is_some_and(|target| {
                                def.file == self.file
                                    && matches!(target.kind, DeclKind::Alias { .. })
                            })
                        {
                            Ty::Error
                        } else {
                            Ty::Named(def, Box::new([]))
                        }
                    })
                }),
                type_params: type_params.iter().map(type_param).collect(),
            },
            DeclKind::Const(binding) | DeclKind::Let(binding) => {
                let names: Vec<&TypeParamText> = owner_params.iter().collect();
                let ty = binding.ty.as_ref().map(|ty| match &binding.path[..] {
                    [] => self.ty(ty, &names, (def, DeclPart::Type), errors),
                    path => self.part(ty, path, (def, DeclPart::Type)),
                });
                if matches!(decl.kind, DeclKind::Let(_)) {
                    DefKind::Let(ty)
                } else {
                    DefKind::Const(ty)
                }
            }
            DeclKind::Record {
                type_params,
                fields,
            } => {
                let params: Vec<_> = type_params.iter().collect();
                let fields = self.field_types(
                    def,
                    fields,
                    &params,
                    |index| (DeclPart::Field(index), DeclPart::FieldType(index)),
                    errors,
                );
                DefKind::Record {
                    type_params: type_params.iter().map(type_param).collect(),
                    fields,
                }
            }
            DeclKind::Enum {
                type_params,
                raw,
                variants,
            } => {
                let params: Vec<_> = type_params.iter().collect();
                let mut names = FxHashMap::default();
                let variants = variants
                    .iter()
                    .enumerate()
                    .map(|(index, variant)| {
                        let part = DeclPart::Variant(index as u32);
                        let first = *names.entry(&variant.name).or_insert(index);
                        if first != index {
                            let mut diagnostic = diag(
                                "duplicate-member",
                                Span::default(),
                                format!("Variant `{}` is declared two times.", variant.name),
                            );
                            diagnostic.labels.push(crate::diag::label(
                                def.file,
                                Span::default(),
                                "First variant.",
                            ));
                            errors.push(SigError {
                                diagnostic,
                                at: SigPlace::Decl(def, part),
                                label_at: vec![SigPlace::Decl(
                                    def,
                                    DeclPart::Variant(first as u32),
                                )],
                                edit_at: Vec::new(),
                            });
                        }
                        VariantTy {
                            name: variant.name.clone(),
                            from: variant.from,
                            fields: self.field_types(
                                def,
                                &variant.fields,
                                &params,
                                |field| {
                                    (
                                        DeclPart::VariantField(index as u32, field),
                                        DeclPart::VariantFieldType(index as u32, field),
                                    )
                                },
                                errors,
                            ),
                            raw: variant.raw.clone(),
                        }
                    })
                    .collect();
                DefKind::Enum {
                    type_params: type_params.iter().map(type_param).collect(),
                    raw: raw
                        .as_ref()
                        .map(|ty| self.ty(ty, &params, (def, DeclPart::Type), errors)),
                    variants,
                }
            }
            DeclKind::Alias { type_params, ty } => DefKind::Alias {
                type_params: type_params.iter().map(type_param).collect(),
                ty: {
                    self.expanding.borrow_mut().push(def);
                    let params: Vec<_> = type_params.iter().collect();
                    let target = self.ty(ty, &params, (def, DeclPart::Type), errors);
                    self.expanding.borrow_mut().pop();
                    target
                },
            },
            DeclKind::ExternType { entries } => DefKind::ExternType {
                entries: entries.clone(),
            },
        }
    }

    fn field_types(
        &self,
        def: DefId,
        fields: &[crate::FieldText],
        params: &[&TypeParamText],
        part: impl Fn(u32) -> (DeclPart, DeclPart),
        errors: &mut Vec<SigError>,
    ) -> Vec<FieldTy> {
        let mut names = FxHashMap::default();
        fields
            .iter()
            .enumerate()
            .map(|(index, field)| {
                let (at, type_at) = part(index as u32);
                let first = *names.entry(&field.name).or_insert(index);
                if first != index {
                    let mut diagnostic = diag(
                        "duplicate-member",
                        Span::default(),
                        format!("Field `{}` is declared two times.", field.name),
                    );
                    diagnostic.labels.push(crate::diag::label(
                        def.file,
                        Span::default(),
                        "First field.",
                    ));
                    errors.push(SigError {
                        diagnostic,
                        at: SigPlace::Decl(def, at),
                        label_at: vec![SigPlace::Decl(def, part(first as u32).0)],
                        edit_at: Vec::new(),
                    });
                }
                let ty = self.ty(&field.ty, params, (def, type_at), errors);
                if ty == Ty::Void {
                    errors.push(SigError {
                        diagnostic: diag(
                            "void-value",
                            Span::default(),
                            "`void` cannot be the type of a field.",
                        ),
                        at: SigPlace::Decl(def, type_at),
                        label_at: Vec::new(),
                        edit_at: Vec::new(),
                    });
                }
                FieldTy {
                    name: field.name.clone(),
                    ty: if field.optional {
                        Ty::Optional(Box::new(ty))
                    } else {
                        ty
                    },
                    optional: field.optional,
                    has_default: field.has_default,
                    indirect: false,
                }
            })
            .collect()
    }

    /// A written type with its names resolved. A name that the type space lacks is `unknown-type` at `at`.
    fn ty(
        &self,
        text: &TypeText,
        params: &[&TypeParamText],
        at: (DefId, DeclPart),
        errors: &mut Vec<SigError>,
    ) -> Ty {
        match text {
            TypeText::Missing => Ty::Error,
            TypeText::Shape(fields) => Ty::Shape(
                fields
                    .iter()
                    .map(|field| {
                        let ty = self.ty(&field.ty, params, at, errors);
                        (
                            field.name.clone(),
                            if field.optional {
                                Ty::Optional(Box::new(ty))
                            } else {
                                ty
                            },
                        )
                    })
                    .collect(),
            ),
            TypeText::Optional(inner) => {
                let ty = self.ty(inner, params, at, errors);
                // Two written `?` are an error of the first step; an alias can hide one.
                if matches!(ty, Ty::Optional(_)) && matches!(**inner, TypeText::Named { .. }) {
                    errors.push(SigError {
                        diagnostic: diag(
                            "nested-optional",
                            Span::default(),
                            "An optional type cannot contain another optional type.",
                        ),
                        at: SigPlace::Decl(at.0, at.1),
                        label_at: Vec::new(),
                        edit_at: Vec::new(),
                    });
                    return Ty::Error;
                }
                Ty::Optional(Box::new(ty))
            }
            TypeText::Array(inner) => Ty::Array(Box::new(self.ty(inner, params, at, errors))),
            TypeText::Tuple(parts) => Ty::Tuple(
                parts
                    .iter()
                    .map(|part| self.ty(part, params, at, errors))
                    .collect(),
            ),
            TypeText::Fn {
                params: parts,
                result,
                is_async,
            } => Ty::Fn {
                params: parts
                    .iter()
                    .map(|part| self.ty(part, params, at, errors))
                    .collect(),
                result: Box::new(self.ty(result, params, at, errors)),
                is_async: *is_async,
            },
            TypeText::Named { path, args } => {
                let args: Vec<Ty> = args
                    .iter()
                    .map(|arg| self.ty(arg, params, at, errors))
                    .collect();
                let [name] = &path[..] else {
                    errors.push(unknown_type(&path.join("."), at));
                    return Ty::Error;
                };
                if let Some(i) = params.iter().position(|p| p.name == *name) {
                    if !args.is_empty() {
                        errors.push(SigError {
                            diagnostic: diag(
                                "type-argument-count",
                                Span::default(),
                                format!("Type parameter `{name}` takes no type arguments."),
                            ),
                            at: SigPlace::Decl(at.0, at.1),
                            label_at: Vec::new(),
                            edit_at: Vec::new(),
                        });
                    }
                    return Ty::Param(i as u32);
                }
                // `Array` is the owner of the static members of the prelude; a type is written `T[]`.
                if name.as_ref() == "Array"
                    && !self.file.is_declaration()
                    && self
                        .type_decl(name)
                        .is_none_or(|def| def.file.is_declaration())
                {
                    errors.push(unknown_type(name, at));
                    return Ty::Error;
                }
                if let Some(ty) = self.builtin(name, &args) {
                    let count = match name.as_ref() {
                        "Map" => 2,
                        "Set" => 1,
                        _ => 0,
                    };
                    if args.len() != count {
                        let (key, message) = argument_count(name, count, args.len());
                        errors.push(SigError {
                            diagnostic: diag(key, Span::default(), message),
                            at: SigPlace::Decl(at.0, at.1),
                            label_at: Vec::new(),
                            edit_at: Vec::new(),
                        });
                        return Ty::Error;
                    } else if let Some(key) = args.first()
                        && !matches!(key, Ty::Error)
                        && !self.is_hashable_ty(key, params)
                    {
                        errors.push(SigError {
                            diagnostic: diag(
                                "constraint-not-met",
                                Span::default(),
                                format!("`{name}` needs a `Hashable` key type argument."),
                            ),
                            at: SigPlace::Decl(at.0, at.1),
                            label_at: Vec::new(),
                            edit_at: Vec::new(),
                        });
                    }
                    return ty;
                }
                match self.type_decl(name) {
                    Some(def) if let Some((summary, type_params, target)) = self.alias(def) => {
                        if self.expanding.borrow().contains(&def) {
                            errors.push(SigError {
                                diagnostic: diag(
                                    "alias-cycle",
                                    Span::default(),
                                    format!("The alias `{name}` depends on itself."),
                                ),
                                at: SigPlace::Decl(at.0, at.1),
                                label_at: Vec::new(),
                                edit_at: Vec::new(),
                            });
                            return Ty::Error;
                        }
                        let arguments = args.len() == type_params.len();
                        self.aliases.borrow_mut().push((
                            at.0,
                            at.1,
                            Ty::Named(def, args.clone().into()),
                        ));
                        if !arguments {
                            return Ty::Error;
                        }
                        let types = Types {
                            file: def.file,
                            summary,
                            scope: &self.scopes[&def.file],
                            ..*self
                        };
                        self.expanding.borrow_mut().push(def);
                        let uses = self.aliases.borrow().len();
                        // The errors of the target stand at the alias itself, except its cycle.
                        let mut inner = Vec::new();
                        let expanded = types.ty(
                            target,
                            &type_params.iter().collect::<Vec<_>>(),
                            at,
                            &mut inner,
                        );
                        self.aliases.borrow_mut().truncate(uses);
                        self.expanding.borrow_mut().pop();
                        let cycle = crate::diag::row("alias-cycle").0;
                        errors.extend(
                            inner
                                .into_iter()
                                .filter(|error| error.diagnostic.code == cycle)
                                .take(1),
                        );
                        substitute_ty(&expanded, &args)
                    }
                    Some(def) => {
                        let count = match &self.by_file[&def.file].summary.decls
                            [def.decl.0 as usize]
                            .kind
                        {
                            DeclKind::Opaque { type_params, .. }
                            | DeclKind::Record { type_params, .. }
                            | DeclKind::Enum { type_params, .. } => type_params.len(),
                            _ => 0,
                        };
                        if args.len() == count {
                            return Ty::Named(def, args.into());
                        }
                        let (key, message) = argument_count(name, count, args.len());
                        errors.push(SigError {
                            diagnostic: diag(key, Span::default(), message),
                            at: SigPlace::Decl(at.0, at.1),
                            label_at: Vec::new(),
                            edit_at: Vec::new(),
                        });
                        Ty::Error
                    }
                    None => {
                        let mut error = unknown_type(name, at);
                        let diagnostic = error.diagnostic.clone();
                        if let Some(found) =
                            missing_name(Some(self.scope), name, true, || diagnostic)
                        {
                            error.diagnostic = found;
                            errors.push(error);
                        }
                        Ty::Error
                    }
                }
            }
        }
    }

    /// The type at `path` in a written type; the cell of the pattern has the errors of the type.
    fn part(&self, ty: &TypeText, path: &[PatStep], at: (DefId, DeclPart)) -> Ty {
        let uses = self.aliases.borrow().len();
        let mut ty = self.ty(ty, &[], at, &mut Vec::new());
        for step in path {
            let part = match (&ty, step) {
                (Ty::Tuple(parts), PatStep::Index(index)) => parts.get(*index as usize).cloned(),
                (Ty::Shape(fields), PatStep::Field(name)) => fields
                    .iter()
                    .find(|(field, _)| field == name)
                    .map(|(_, ty)| ty.clone()),
                (Ty::Named(def, arguments), PatStep::Field(name)) => {
                    let summary = self.by_file[&def.file].summary;
                    match &summary.decls[def.decl.0 as usize].kind {
                        DeclKind::Record {
                            type_params,
                            fields,
                        } => fields
                            .iter()
                            .find(|field| field.name == *name)
                            .map(|field| {
                                let types = Types {
                                    file: def.file,
                                    summary,
                                    scope: &self.scopes[&def.file],
                                    ..*self
                                };
                                let params: Vec<_> = type_params.iter().collect();
                                let ty = types.ty(&field.ty, &params, at, &mut Vec::new());
                                let ty = substitute_ty(&ty, arguments);
                                if field.optional {
                                    Ty::Optional(Box::new(ty))
                                } else {
                                    ty
                                }
                            }),
                        _ => None,
                    }
                }
                _ => None,
            };
            ty = part.unwrap_or(Ty::Error);
        }
        self.aliases.borrow_mut().truncate(uses);
        ty
    }

    /// The type parameters and the written target of an alias, with the summary that holds them.
    fn alias(&self, def: DefId) -> Option<(&Summary, &[TypeParamText], &TypeText)> {
        let summary = self.by_file.get(&def.file)?.summary;
        match &summary.decls.get(def.decl.0 as usize)?.kind {
            DeclKind::Alias { type_params, ty } => Some((summary, type_params, ty)),
            _ => None,
        }
    }

    /// The declaration of a type that the file sees by `name`.
    /// A type name of the prelude that no type of the module hides (types 3.3).
    fn builtin(&self, name: &str, args: &[Ty]) -> Option<Ty> {
        let hidden = self
            .type_decl(name)
            .is_some_and(|def| !def.file.is_declaration());
        if hidden { None } else { builtin(name, args) }
    }

    fn type_decl(&self, name: &str) -> Option<DefId> {
        let _ = self.file;
        self.scope
            .get(name)?
            .iter()
            .find_map(|binding| match binding {
                Binding::Def(def) => {
                    let summary = self.by_file.get(&def.file)?.summary;
                    let decl = summary.decls.get(def.decl.0 as usize)?;
                    matches!(
                        decl.kind,
                        DeclKind::Opaque { .. }
                            | DeclKind::Record { .. }
                            | DeclKind::Enum { .. }
                            | DeclKind::Alias { .. }
                            | DeclKind::ExternType { .. }
                    )
                    .then_some(*def)
                }
                _ => None,
            })
    }

    fn is_hashable_ty(&self, ty: &Ty, params: &[&TypeParamText]) -> bool {
        match ty {
            Ty::Never | Ty::Bool | Ty::Int | Ty::Char | Ty::String => true,
            Ty::Fixed(fixed) => !matches!(fixed, crate::Fixed::F32),
            Ty::Param(i) => params
                .get(*i as usize)
                .is_some_and(|p| type_param(p).bounds.0 & (1 << 1) != 0),
            Ty::Named(def, _) => self
                .by_file
                .get(&def.file)
                .and_then(|input| input.summary.decls.get(def.decl.0 as usize))
                .is_some_and(|decl| {
                    matches!(
                        &decl.kind,
                        DeclKind::Enum { variants, .. }
                            if variants.iter().all(|v| v.fields.is_empty())
                    )
                }),
            _ => false,
        }
    }
}

fn type_param(param: &TypeParamText) -> TypeParamTy {
    let order = capabilities(&param.bounds);
    TypeParamTy {
        name: param.name.clone(),
        bounds: Capabilities(order.iter().fold(0, |bits, bit| bits | 1 << bit)),
        order,
        no_optional: false,
    }
}

fn capabilities(bounds: &[TypeText]) -> Box<[u8]> {
    bounds
        .iter()
        .filter_map(|bound| match bound {
            TypeText::Named { path, .. } if path.len() == 1 => {
                CAPABILITIES.iter().position(|c| *c == &*path[0])
            }
            _ => None,
        })
        .map(|bit| bit as u8)
        .collect()
}

/// A type name of the prelude (TYP1), with its type arguments.
fn builtin(name: &str, args: &[Ty]) -> Option<Ty> {
    let arg = |i: usize| Box::new(args.get(i).cloned().unwrap_or(Ty::Error));
    Some(match name {
        "int" => Ty::Int,
        "float" => Ty::Float,
        "bool" => Ty::Bool,
        "string" => Ty::String,
        "char" => Ty::Char,
        "Bytes" => Ty::Bytes,
        "TextWriter" => Ty::TextWriter,
        "Range" => Ty::Range,
        "void" => Ty::Void,
        "never" => Ty::Never,
        "Array" => Ty::Array(arg(0)),
        "Map" => Ty::Map(arg(0), arg(1)),
        "Set" => Ty::Set(arg(0)),
        _ => return Fixed::named(name).map(Ty::Fixed),
    })
}

fn unknown_type(name: &str, (def, part): (DefId, DeclPart)) -> SigError {
    SigError {
        diagnostic: diag(
            "unknown-type",
            Span::default(),
            format!("Cannot find the type `{name}`."),
        ),
        at: SigPlace::Decl(def, part),
        label_at: Vec::new(),
        edit_at: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{check, declaration_files, lower_hir};
    fn sources(texts: &[&str]) -> Vec<FileHir> {
        declaration_files()
            .iter()
            .map(|(_, text)| *text)
            .chain(texts.iter().copied())
            .enumerate()
            .map(|(n, text)| {
                let parsed = canoa_syntax::parse(text);
                assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
                lower_hir(FileId(n as u32), text, &parsed)
            })
            .collect()
    }

    #[test]
    fn export_signatures_name_only_types_an_importer_can_name() {
        for source in [
            "type Hidden<T> = { value: T }; export type Box<T> = { inner: Hidden<T> }",
            "type Hidden = { value: int }; export fn f(value: Hidden[]) { _ = value }",
            "type Hidden = { value: int }; export fn f(): Hidden? { return null }",
            "type Hidden = { value: int }; export enum Event { Data(value: Hidden) }",
            "type Hidden = { value: int }; export const value: Hidden = { value: 1 }",
        ] {
            let hirs = sources(&[source]);
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "api.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: false,
                    twin: None,
                })
                .collect();
            let sigs = resolve(&inputs, &Configs::default());
            let errors: Vec<_> = sigs
                .errors
                .iter()
                .filter(|error| error.diagnostic.code.0 == 2207)
                .collect();
            assert_eq!(errors.len(), 1, "{source}: {:?}", sigs.errors);
            let diagnostic = sig_diagnostic(errors[0], |file| &hirs[file.0 as usize]);
            let marked = &source[diagnostic.span.start as usize..diagnostic.span.end as usize];
            assert!(marked.contains("Hidden"), "{diagnostic:?}");
            assert_eq!(diagnostic.fixes[0].edits[0].span, Span::new(0, 0));
            assert_eq!(diagnostic.fixes[0].edits[0].text, "export ");
        }
        let hirs = sources(&["type Hidden = { value: int }; public fn f(value: Hidden) {}"]);
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "api.cn",
                summary: &hir.summary,
                imports: &[],
                entry: false,
                twin: None,
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        assert!(
            !sigs
                .errors
                .iter()
                .any(|error| error.diagnostic.code.0 == 2207),
            "{:?}",
            sigs.errors
        );
        assert!(
            sigs.errors
                .iter()
                .any(|error| error.diagnostic.code
                    == crate::diag::row("non-public-type-in-public").0),
            "{:?}",
            sigs.errors
        );
    }

    #[test]
    fn swift_source_names_are_unique_only_when_the_configurations_overlap() {
        let swift = Configs {
            list: vec![
                canoa_base::Configuration {
                    target: Target::Swift,
                    platform: canoa_base::Platform::Linux,
                    debug: true,
                },
                canoa_base::Configuration {
                    target: Target::Swift,
                    platform: canoa_base::Platform::Linux,
                    debug: false,
                },
            ],
        };
        for (left, right, collision) in [
            (
                "export type Box<T> = { value: T }",
                "export type Box<T> = { value: T }",
                true,
            ),
            (
                "type Box<T> = { value: T }",
                "export type Box<T> = { value: T }",
                true,
            ),
            (
                "type Box<T> = { value: T }",
                "type Box<T> = { value: T }",
                false,
            ),
        ] {
            let mut hirs = sources(&[left, right]);
            let resolved = |hirs: &[FileHir], configs: &Configs| {
                let inputs: Vec<_> = hirs
                    .iter()
                    .map(|hir| ResolveInput {
                        file: hir.file,
                        path: "api.cn",
                        summary: &hir.summary,
                        imports: &[],
                        entry: false,
                        twin: None,
                    })
                    .collect();
                resolve(&inputs, configs)
            };
            let sigs = resolved(&hirs, &swift);
            assert_eq!(
                sigs.errors
                    .iter()
                    .any(|error| error.diagnostic.code.0 == 4705),
                collision,
                "{:?}",
                sigs.errors
            );
            assert!(
                !resolved(&hirs, &Configs::default())
                    .errors
                    .iter()
                    .any(|error| error.diagnostic.code.0 == 4705)
            );
            hirs[10].summary.decls[0].cfg = canoa_base::CfgExpr::Name(canoa_base::CfgName::Debug);
            hirs[11].summary.decls[0].cfg = canoa_base::CfgExpr::Not(Box::new(
                canoa_base::CfgExpr::Name(canoa_base::CfgName::Debug),
            ));
            assert!(
                !resolved(&hirs, &swift)
                    .errors
                    .iter()
                    .any(|error| error.diagnostic.code.0 == 4705)
            );
        }
    }

    #[test]
    fn generic_binders_check_reserved_prefixes_and_duplicate_names() {
        for name in ["cn_Value", "CnType", "cnType"] {
            let source = format!("type Box<{name}> = {{ value: {name} }}");
            let hirs = sources(&[&source]);
            let errors = &hirs[10].diagnostics;
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0].code, crate::diag::row("reserved-prefix").0);
            assert_eq!(
                &source[errors[0].span.start as usize..errors[0].span.end as usize],
                name
            );
        }
        for source in [
            "type Box<T,T> = { value: T }",
            "fn identity<T,T>(value:T):T { return value }",
        ] {
            let hirs = sources(&[source]);
            assert_eq!(hirs[10].diagnostics.len(), 1, "{:?}", hirs[10].diagnostics);
            assert_eq!(hirs[10].diagnostics[0].code.0, 2001);
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "api.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: false,
                    twin: None,
                })
                .collect();
            assert!(resolve(&inputs, &Configs::default()).errors.is_empty());
        }
    }

    #[test]
    fn public_native_names_reject_collisions_with_current_source_locations() {
        for (target, source, code, marked) in [
            (
                Target::Rust,
                "public fn isOK() {}; public fn isOk() {}",
                4008,
                "isOk",
            ),
            (
                Target::Ts,
                "public fn add_todo() {}; public fn addTodo() {}",
                4008,
                "addTodo",
            ),
            (
                Target::Swift,
                "public fn add_todo() {}; public fn addTodo() {}",
                4008,
                "addTodo",
            ),
            (
                Target::Kotlin,
                "public fn add_todo() {}; public fn addTodo() {}",
                4008,
                "addTodo",
            ),
            (Target::Rust, "public fn crate() {}", 4009, "crate"),
            (
                Target::Swift,
                "public fn fatal_error() {}",
                4706,
                "fatal_error",
            ),
            (
                Target::Swift,
                "public fn reserved(Array: int) {}",
                4706,
                "Array",
            ),
            (Target::Kotlin, "public fn run() {}", 4707, "run"),
            (
                Target::Kotlin,
                "public fn reserved(String: string) {}",
                4707,
                "String",
            ),
        ] {
            let hirs = sources(&[source]);
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "api.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: false,
                    twin: None,
                })
                .collect();
            let configs = Configs {
                list: vec![canoa_base::Configuration {
                    target,
                    platform: canoa_base::Platform::Linux,
                    debug: false,
                }],
            };
            let sigs = resolve(&inputs, &configs);
            assert_eq!(
                sigs.errors
                    .iter()
                    .map(|e| e.diagnostic.code.0)
                    .collect::<Vec<_>>(),
                [code],
                "{source}"
            );
            let diagnostic = sig_diagnostic(&sigs.errors[0], |file| &hirs[file.0 as usize]);
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                marked
            );
            if code == 4008 {
                assert_eq!(diagnostic.labels.len(), 1);
            }
        }
        let hirs = sources(&["public fn shared() {}", "public fn shared() {}"]);
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "api.cn",
                summary: &hir.summary,
                imports: &[],
                entry: false,
                twin: None,
            })
            .collect();
        for target in Target::ALL {
            let configs = Configs {
                list: vec![canoa_base::Configuration {
                    target,
                    platform: canoa_base::Platform::Linux,
                    debug: false,
                }],
            };
            let sigs = resolve(&inputs, &configs);
            assert_eq!(
                sigs.errors.len(),
                usize::from(target == Target::Swift),
                "{target:?}"
            );
        }
    }

    #[test]
    fn public_function_signatures_validate_nested_native_boundaries() {
        for (source, expected, marked) in [
            (
                "public fn greet(name: string): string { return name }",
                None,
                "",
            ),
            (
                "public fn choose(value: int, enabled: bool): float { return 1.0 }",
                None,
                "",
            ),
            (
                "type Hidden = { name: string }; public fn leak(value: Hidden[]) {}",
                Some(4007),
                "Hidden[]",
            ),
            (
                "export type Hidden = { name: string }; public fn leak(value: Hidden?) {}",
                Some(4007),
                "Hidden?",
            ),
            (
                "public fn inline(value: { name: string }[]) {}",
                Some(4006),
                "{ name: string }[]",
            ),
            ("public fn impossible(value: never) {}", Some(4005), "never"),
            ("public fn rows(value: int[][]?) {}", None, ""),
            (
                "public fn store(act: (error: Error) => int, &value: int) {}",
                None,
                "",
            ),
            (
                "public fn same<T>(value: T): T { return value }; public const max_size: int = 1",
                None,
                "",
            ),
            (
                "type Hidden = { name: string }; public fn act(run: (value: Hidden) => int) {}",
                Some(4007),
                "(value: Hidden) => int",
            ),
            (
                "public fn pending(&act: () => int) {}",
                Some(4014),
                "() => int",
            ),
            (
                "public extern fn both(&act: (() => int)?): int",
                Some(4014),
                "(() => int)?",
            ),
        ] {
            let hirs = sources(&[source]);
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "api.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: false,
                    twin: None,
                })
                .collect();
            let sigs = resolve(&inputs, &Configs::default());
            assert_eq!(
                sigs.errors
                    .iter()
                    .map(|e| e.diagnostic.code.0)
                    .collect::<Vec<_>>(),
                expected.into_iter().collect::<Vec<_>>(),
                "{source}"
            );
            if let Some(error) = sigs.errors.first() {
                let diagnostic = sig_diagnostic(error, |file| &hirs[file.0 as usize]);
                assert_eq!(
                    &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                    marked
                );
            } else {
                assert!(
                    hirs.last().unwrap().diagnostics.is_empty(),
                    "{:?}",
                    hirs.last().unwrap().diagnostics
                );
            }
        }
    }

    #[test]
    fn an_amp_function_parameter_cannot_cross_the_boundary() {
        for (source, message) in [
            (
                "public fn retry(&next: () => int): int { return next() }",
                "An `&` parameter of function type cannot cross the boundary: `retry` is `public`. Take the function without `&`, and return the new one.",
            ),
            (
                "extern fn hosted(&next: () => int): int",
                "An `&` parameter of function type cannot cross the boundary: `hosted` is an `extern fn`. Take the function without `&`, and return the new one.",
            ),
            (
                "public extern fn both(&next: () => int): int",
                "An `&` parameter of function type cannot cross the boundary: `both` is an `extern fn`. Take the function without `&`, and return the new one.",
            ),
        ] {
            let hirs = sources(&[source]);
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "api.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: false,
                    twin: None,
                })
                .collect();
            let sigs = resolve(&inputs, &Configs::default());
            let found: Vec<_> = sigs
                .errors
                .iter()
                .map(|error| (error.diagnostic.code.0, error.diagnostic.message.as_str()))
                .collect();
            assert_eq!(found, [(4014, message)], "{source}");
        }
    }

    #[test]
    fn public_entries_reject_patterns_and_impl_visibility() {
        for (source, code) in [
            (
                "public fn identity<T extends Json>(value: T): T { return value }",
                4015,
            ),
            (
                "type User = { name: string }; impl User { public fn label(self): string { return self.name } }",
                2208,
            ),
            (
                "type User = { name: string }; impl User { export fn label(self): string { return self.name } }",
                2208,
            ),
            (
                "public fn first({name}: {name: string}): string { return name }",
                4011,
            ),
            ("public fn ignored(_: int) {}", 4011),
        ] {
            let hirs = sources(&[source]);
            let hir = hirs.last().unwrap();
            assert!(
                hir.diagnostics.iter().any(|d| d.code.0 == code),
                "{source}: {:?}",
                hir.diagnostics
            );
        }
    }

    #[test]
    fn enum_variant_collisions_follow_the_requested_targets_and_visibility() {
        for visibility in ["", "export ", "public "] {
            let source = format!("{visibility}enum Stage {{ Won, won }}");
            let hirs = sources(&[&source]);
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "main.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: false,
                    twin: None,
                })
                .collect();
            for target in Target::ALL {
                let configs = Configs {
                    list: vec![canoa_base::Configuration {
                        target,
                        platform: canoa_base::Platform::Linux,
                        debug: false,
                    }],
                };
                let sigs = resolve(&inputs, &configs);
                assert_eq!(
                    sigs.errors.len(),
                    usize::from(target == Target::Swift),
                    "{visibility} {target:?}"
                );
                if target == Target::Swift {
                    let diagnostic = sig_diagnostic(&sigs.errors[0], |file| &hirs[file.0 as usize]);
                    let code = if visibility == "public " {
                        "public-name-collision"
                    } else {
                        "swift-variant-collision"
                    };
                    assert_eq!(diagnostic.code, crate::diag::row(code).0);
                    assert_eq!(
                        &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                        "won"
                    );
                    let first = diagnostic.labels[0].span;
                    assert_eq!(&source[first.start as usize..first.end as usize], "Won");
                }
            }
        }
    }

    #[test]
    fn enum_payloads_resolve_imports_generics_and_recursive_value_paths() {
        let hirs = sources(&[
            "export type Deal = { title: string }; export enum Status: int { New = -1, Done = 4 }",
            r#"import { Deal as Imported } from "./deal";
                export enum Event<T extends Equatable> {
                    Empty, Data(value: T, deal: Imported)
                }
                enum Tree {
                    Empty, Link(prior: Tree?, history: Tree[])
                }"#,
        ]);
        let imports = [ImportTarget::Module(FileId(10))];
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "module.cn",
                entry: false,
                twin: None,
                summary: &hir.summary,
                imports: if hir.file == FileId(11) {
                    &imports
                } else {
                    &[]
                },
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        let def = DefId {
            file: FileId(11),
            decl: DeclIndex(0),
        };
        let DefKind::Enum {
            type_params,
            raw,
            variants,
        } = &sigs.defs[&def].kind
        else {
            panic!("enum")
        };
        assert_eq!(type_params[0].name.as_ref(), "T");
        assert_eq!(type_params[0].bounds, Capabilities(1));
        assert!(raw.is_none());
        assert_eq!(variants[0].name.as_ref(), "Empty");
        assert!(variants[0].fields.is_empty());
        let fields = &variants[1].fields;
        assert_eq!(fields[0].ty, Ty::Param(0));
        assert_eq!(
            fields[1].ty,
            Ty::Named(
                DefId {
                    file: FileId(10),
                    decl: DeclIndex(0)
                },
                Box::new([])
            )
        );
        let tree = DefId {
            file: FileId(11),
            decl: DeclIndex(1),
        };
        let DefKind::Enum { variants, .. } = &sigs.defs[&tree].kind else {
            panic!("recursive enum")
        };
        let fields = &variants[1].fields;
        let recursive = Ty::Named(tree, Box::new([]));
        assert_eq!(fields[0].ty, Ty::Optional(Box::new(recursive.clone())));
        assert!(fields[0].indirect);
        assert_eq!(fields[1].ty, Ty::Array(Box::new(recursive)));
        assert!(!fields[1].indirect);
        let DefKind::Enum { raw, variants, .. } = &sigs.defs[&DefId {
            file: FileId(10),
            decl: DeclIndex(1),
        }]
            .kind
        else {
            panic!("raw enum")
        };
        assert_eq!(*raw, Some(Ty::Int));
        assert_eq!(variants[0].raw, Some(Lit::Int("-1".into())));
        assert_eq!(variants[1].raw, Some(Lit::Int("4".into())));
    }

    #[test]
    fn enum_signature_diagnostics_map_variant_names_and_payload_types() {
        let source = "enum Event<T>: MissingRaw { A, B(value: int, value: boolean, value: int), A, A, C(value: Missing) }";
        let hirs = sources(&[source]);
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                entry: false,
                twin: None,
                summary: &hir.summary,
                imports: &[],
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        let diagnostics: Vec<_> = sigs
            .errors
            .iter()
            .map(|error| sig_diagnostic(error, |file| &hirs[file.0 as usize]))
            .collect();
        assert_eq!(diagnostics.len(), 7, "{diagnostics:?}");
        let at = |span: Span| &source[span.start as usize..span.end as usize];
        let fields = diagnostics
            .iter()
            .find(|error| error.message.starts_with("Field"))
            .unwrap();
        assert_eq!(at(fields.span), "value");
        assert_eq!(at(fields.labels[0].span), "value");
        assert!(fields.labels[0].span.start < fields.span.start);
        assert!(
            diagnostics
                .iter()
                .filter(|error| error.message.starts_with("Field"))
                .all(|error| error.labels[0].span == fields.labels[0].span)
        );
        let variants = diagnostics
            .iter()
            .find(|error| error.message.starts_with("Variant"))
            .unwrap();
        assert_eq!(at(variants.span), "A");
        assert_eq!(at(variants.labels[0].span), "A");
        assert!(variants.labels[0].span.start < variants.span.start);
        assert!(
            diagnostics
                .iter()
                .filter(|error| error.message.starts_with("Variant"))
                .all(|error| error.labels[0].span == variants.labels[0].span)
        );
        for name in ["boolean", "Missing", "MissingRaw"] {
            assert!(diagnostics.iter().any(|error| at(error.span) == name));
        }
        let def = DefId {
            file: FileId(10),
            decl: DeclIndex(0),
        };
        assert_eq!(
            at(decl_span(&hirs[10], def.decl, DeclPart::TypeParam(0))),
            "T"
        );
    }

    #[test]
    fn record_fields_resolve_imported_nominal_types_in_declaration_order() {
        let hirs = sources(&[
            "export type Deal = { title: string, amount: int, won: bool }",
            "import { Deal as Imported } from \"./deal\"; export type Snapshot = { deal: Imported, revision: int }",
        ]);
        let imports = [ImportTarget::Module(FileId(10))];
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "module.cn",
                entry: false,
                twin: None,
                summary: &hir.summary,
                imports: if hir.file == FileId(11) {
                    &imports
                } else {
                    &[]
                },
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        let deal = DefId {
            file: FileId(10),
            decl: DeclIndex(0),
        };
        let DefKind::Record { fields, .. } = &sigs.defs[&deal].kind else {
            panic!("record")
        };
        assert_eq!(
            fields.iter().map(|f| (&*f.name, &f.ty)).collect::<Vec<_>>(),
            [
                ("title", &Ty::String),
                ("amount", &Ty::Int),
                ("won", &Ty::Bool)
            ]
        );
        let snapshot = DefId {
            file: FileId(11),
            decl: DeclIndex(0),
        };
        let DefKind::Record { fields, .. } = &sigs.defs[&snapshot].kind else {
            panic!("record")
        };
        assert_eq!(fields[0].ty, Ty::Named(deal, Box::new([])));
    }

    #[test]
    fn duplicate_record_fields_retain_both_current_source_spans() {
        let text = "export type Deal = { amount: int, amount: int }";
        let hirs = sources(&[text]);
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "deal.cn",
                entry: false,
                twin: None,
                summary: &hir.summary,
                imports: &[],
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        assert_eq!(sigs.errors.len(), 1);
        let diagnostic = sig_diagnostic(&sigs.errors[0], |file| &hirs[file.0 as usize]);
        assert_eq!(
            &text[diagnostic.span.start as usize..diagnostic.span.end as usize],
            "amount"
        );
        assert!(diagnostic.labels[0].span.start < diagnostic.span.start);
        assert_eq!(diagnostic.code, canoa_base::Code(2006));
    }

    #[test]
    fn cross_module_record_values_keep_field_resolution_and_type_import_uses() {
        let hirs = sources(&[
            "export type Deal = { title: string, amount: int, won: bool }",
            "import { Deal } from \"./deal\"; export fn main() { const original: Deal = { title: \"pipeline\", amount: 10, won: false }; let copy = original; copy.amount = 20; print(original.amount); print(copy.amount) }",
        ]);
        let imports = [ImportTarget::Module(FileId(10))];
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "module.cn",
                entry: hir.file == FileId(11),
                twin: None,
                summary: &hir.summary,
                imports: if hir.file == FileId(11) {
                    &imports
                } else {
                    &[]
                },
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        let typed = check(FileId(11), &hirs[11], &sigs, &Configs::default());
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let expected = DefId {
            file: FileId(10),
            decl: DeclIndex(0),
        };
        assert!(typed.bodies.iter().any(|(_, body)| {
            body.res
                .iter()
                .any(|(_, res)| matches!(res, Some(crate::Res::Field(def, 1)) if *def == expected))
        }));
    }

    #[test]
    fn recursive_fields_are_indirect_but_outgoing_value_fields_are_not() {
        let hirs = sources(&[
            "type Leaf = { value: int }; type A = { b: B, leaf: Leaf }; type B = { a: A }; type SelfCycle = { next: SelfCycle }",
        ]);
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "types.cn",
                entry: false,
                twin: None,
                summary: &hir.summary,
                imports: &[],
            })
            .collect();
        let mut sigs = resolve(&inputs, &Configs::default());
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        let before: Vec<_> = (0..4)
            .map(|decl| {
                fields(
                    &sigs.defs[&DefId {
                        file: FileId(10),
                        decl: DeclIndex(decl),
                    }]
                        .kind,
                )
                .map(|field| field.indirect)
                .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(
            before,
            [vec![false], vec![true, false], vec![true], vec![true]]
        );
        let reverse: Vec<_> = (0..4)
            .rev()
            .map(|decl| DefId {
                file: FileId(10),
                decl: DeclIndex(decl),
            })
            .collect();
        mark_indirect(&mut sigs, &reverse);
        for (decl, expected) in before.iter().enumerate() {
            assert_eq!(
                fields(
                    &sigs.defs[&DefId {
                        file: FileId(10),
                        decl: DeclIndex(decl as u32)
                    }]
                        .kind
                )
                .map(|field| field.indirect)
                .collect::<Vec<_>>(),
                *expected
            );
        }
        let nominal = Ty::Named(reverse[0], Box::new([]));
        assert_eq!(
            held_types(
                &Ty::Optional(Box::new(nominal.clone())),
                &HeldParams::default()
            )
            .0,
            [reverse[0]]
        );
        assert!(
            held_types(&Ty::Array(Box::new(nominal)), &HeldParams::default())
                .0
                .is_empty()
        );
    }

    #[test]
    fn a_long_recursive_layout_uses_an_iterative_walk() {
        let count = 20_000;
        let mut sigs = Signatures::default();
        let order: Vec<_> = (0..count)
            .map(|index| DefId {
                file: FileId(10),
                decl: DeclIndex(index),
            })
            .collect();
        for (index, def) in order.iter().enumerate() {
            sigs.defs.insert(
                *def,
                DefSig {
                    name: format!("Node{index}").into(),
                    vis: Vis::Private,
                    cfg: canoa_base::CfgSet(0),
                    caps: Capabilities::default(),
                    owner: None,
                    kind: DefKind::Record {
                        type_params: Vec::new(),
                        fields: vec![FieldTy {
                            name: "next".into(),
                            ty: Ty::Named(order[(index + 1) % order.len()], Box::new([])),
                            optional: false,
                            has_default: false,
                            indirect: false,
                        }],
                    },
                },
            );
        }
        mark_indirect(&mut sigs, &order);
        assert!(
            order
                .iter()
                .all(|def| fields(&sigs.defs[def].kind).all(|field| field.indirect))
        );
    }
    #[test]
    fn missing_and_escaping_imports_bind_error_without_cascades() {
        let hirs =
            sources(&["import { value } from \"./other\"; export fn main() { print(value) }"]);
        for (target, code) in [
            (ImportTarget::Missing, 2201),
            (ImportTarget::LeavesSource, 2202),
        ] {
            let targets = [target];
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "main.cn",
                    summary: &hir.summary,
                    imports: if hir.file == FileId(10) {
                        &targets
                    } else {
                        &[]
                    },
                    entry: hir.file == FileId(10),
                    twin: None,
                })
                .collect();
            let signatures = resolve(&inputs, &Configs::default());
            assert_eq!(signatures.errors.len(), 1);
            assert_eq!(signatures.errors[0].diagnostic.code, canoa_base::Code(code));
            let diagnostic = sig_diagnostic(&signatures.errors[0], |file| &hirs[file.0 as usize]);
            assert_eq!(
                diagnostic.span,
                Span::new(22, 31),
                "span includes the quoted module specifier"
            );
            let types = check(FileId(10), &hirs[10], &signatures, &Configs::default());
            assert!(types.diagnostics.is_empty(), "{:?}", types.diagnostics);
        }
    }
    #[test]
    fn missing_export_points_to_its_name_in_an_aliased_import() {
        let hirs = sources(&[
            "export fn okay() {}",
            "import { okay, absent as alias } from \"./helper\"; export fn main() { okay(); print(alias) }",
        ]);
        let targets = [ImportTarget::Module(FileId(10))];
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                summary: &hir.summary,
                imports: if hir.file == FileId(11) {
                    &targets
                } else {
                    &[]
                },
                entry: hir.file == FileId(11),
                twin: None,
            })
            .collect();
        let signatures = resolve(&inputs, &Configs::default());
        assert_eq!(signatures.errors.len(), 1);
        let diagnostic = sig_diagnostic(&signatures.errors[0], |file| &hirs[file.0 as usize]);
        assert_eq!(diagnostic.span, Span::new(15, 21));
        let types = check(FileId(11), &hirs[11], &signatures, &Configs::default());
        assert!(types.diagnostics.is_empty(), "{:?}", types.diagnostics);
    }
    #[test]
    fn reserved_top_level_and_import_alias_names_are_errors_of_step_two() {
        for name in ["cn_owned", "CnMap", "cnMain", "plain", "cn", "cnode"] {
            let source = format!("export fn {name}() {{}}");
            let hirs = sources(&[&source]);
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "main.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: false,
                    twin: None,
                })
                .collect();
            let signatures = resolve(&inputs, &Configs::default());
            let reserved = crate::diag::reserved_prefix(name);
            assert_eq!(
                signatures.errors.len(),
                usize::from(reserved),
                "{name}: {:?}",
                signatures.errors
            );
            if reserved {
                let diagnostic =
                    sig_diagnostic(&signatures.errors[0], |file| &hirs[file.0 as usize]);
                assert_eq!(diagnostic.code, canoa_base::Code(2014));
                assert_eq!(
                    &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                    name
                );
            }
        }
        let source = "import { value as cn_alias } from \"./helper\"; export fn main() {}";
        let hirs = sources(&["export const value = 1", source]);
        let targets = [ImportTarget::Module(FileId(10))];
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                summary: &hir.summary,
                imports: if hir.file == FileId(11) {
                    &targets
                } else {
                    &[]
                },
                entry: hir.file == FileId(11),
                twin: None,
            })
            .collect();
        let signatures = resolve(&inputs, &Configs::default());
        assert_eq!(signatures.errors.len(), 1, "{:?}", signatures.errors);
        let diagnostic = sig_diagnostic(&signatures.errors[0], |file| &hirs[file.0 as usize]);
        assert_eq!(diagnostic.code, canoa_base::Code(2014));
        assert_eq!(
            &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
            "cn_alias"
        );
        let typed = check(FileId(11), &hirs[11], &signatures, &Configs::default());
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn source_twins_report_once_at_second_path() {
        let hirs = sources(&["export fn main() {}", "export fn helper() {}"]);
        let inputs: Vec<_> = hirs
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: if hir.file == FileId(10) {
                    "main.cn"
                } else {
                    "main.canoa"
                },
                summary: &hir.summary,
                imports: &[],
                entry: hir.file == FileId(10),
                twin: if hir.file == FileId(10) {
                    Some(FileId(11))
                } else {
                    None
                },
            })
            .collect();
        let signatures = resolve(&inputs, &Configs::default());
        assert_eq!(signatures.errors.len(), 1);
        let error = &signatures.errors[0];
        assert_eq!(error.diagnostic.code, canoa_base::Code(2200));
        assert_eq!(error.at, SigPlace::File(FileId(10)));
        assert_eq!(error.label_at, [SigPlace::File(FileId(11))]);
    }
    #[test]
    fn only_the_entry_main_has_the_entry_signature_rule() {
        let hirs = sources(&["export fn main(n: int): int { return n }"]);
        for entry in [false, true] {
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "main.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: entry && hir.file == FileId(10),
                    twin: None,
                })
                .collect();
            let signatures = resolve(&inputs, &Configs::default());
            assert_eq!(signatures.errors.len(), usize::from(entry));
            if entry {
                assert_eq!(
                    signatures.errors[0].diagnostic.code,
                    crate::diag::row("main-form").0
                );
            }
        }
    }
}
