//! Step 2: the signatures of the build unit (architecture, section 8).

use canoa_base::{CfgSet, Configs, Diagnostic, FileId, FxHashMap, Span, Target};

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
}

pub struct ResolveInput<'a> {
    pub file: FileId,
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

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fixed {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
}

/// One bit for each capability of TYP7, then one bit for each prelude constraint
/// (`AnyNumber`, `AnyWhole`, `Joinable`: `language/prelude-and-std.md`, section 2.2, point 8).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Capabilities(pub u8);

#[derive(Debug, Default)]
pub struct Signatures {
    pub defs: FxHashMap<DefId, DefSig>,
    /// The top-level names that each file sees: its own declarations, its imports, the prelude.
    pub scopes: FxHashMap<FileId, FxHashMap<Box<str>, Vec<Binding>>>,
    /// The errors of step 2, in input order (CD-types-1 of `language/types-and-checking.md`).
    pub errors: Vec<SigError>,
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
    Import(FileId, u32),
    Test(FileId, u32),
    Decl(DefId, DeclPart),
}

/// A part of a declaration by its position (`language/types-and-checking.md`, section 13.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeclPart {
    Whole,
    Name,
    TypeParam(u32),
    Param(u32),
    ParamType(u32),
    Result,
    Field(u32),
    Variant(u32),
    VariantField(u32, u32),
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
    diagnostic
}

fn place_file(at: SigPlace) -> FileId {
    match at {
        SigPlace::Import(file, _) | SigPlace::Test(file, _) => file,
        SigPlace::Decl(def, _) => def.file,
    }
}

fn place_span<'a>(at: SigPlace, hir_of: &impl Fn(FileId) -> &'a FileHir) -> Span {
    let hir = hir_of(place_file(at));
    match at {
        SigPlace::Import(_, i) => import_span(hir, i as usize),
        SigPlace::Test(_, i) => hir
            .items
            .iter()
            .filter(|(_, item)| matches!(item.kind, ItemKind::Test { .. }))
            .nth(i as usize)
            .map_or(Span::default(), |(id, _)| hir.index.items[id]),
        SigPlace::Decl(def, part) => decl_span(hir, def.decl, part),
    }
}

/// The span of import `i`: the cover of its names. The summary keeps no span, so the names of the
/// imports before it count the occurrences to skip.
// spec gap: `SourceIndex` holds no span of an import and no span of its module specifier, so an import
// with no name has the empty span, and an error of one name of an import covers all its names.
fn import_span(hir: &FileHir, i: usize) -> Span {
    let count = |names: &ImportNames| match names {
        ImportNames::Names(names) => names
            .iter()
            .map(|(name, local)| if name == local { 1 } else { 2 })
            .sum(),
        ImportNames::ReExport(names) => names.len(),
        ImportNames::All(_) | ImportNames::Default(_) | ImportNames::ReExportAll(Some(_)) => 1,
        ImportNames::Bare | ImportNames::ReExportAll(None) => 0,
    };
    let Some(import) = hir.summary.imports.get(i) else {
        return Span::default();
    };
    let skip: usize = hir.summary.imports[..i]
        .iter()
        .map(|import| count(&import.names))
        .sum();
    hir.index
        .occurrences
        .iter()
        .filter(|o| matches!(o.role, Role::ImportName | Role::ImportAlias))
        .skip(skip)
        .take(count(&import.names))
        .map(|o| o.span)
        .reduce(Span::cover)
        .unwrap_or_default()
}

/// The span of a part of a declaration in the HIR of its file.
pub(crate) fn decl_span(hir: &FileHir, decl: DeclIndex, part: DeclPart) -> Span {
    let Some((id, item)) = hir.items.iter().find(|(_, item)| item.decl == Some(decl)) else {
        return Span::default();
    };
    let whole = hir.index.items[id];
    let name = || name_span(hir, whole);
    let ItemKind::Fn { sig, .. } = &item.kind else {
        return match part {
            DeclPart::Name => name(),
            _ => whole,
        };
    };
    let type_span = |ty: TypeExprId| hir.index.types[ty];
    match part {
        DeclPart::Whole => whole,
        DeclPart::Name => name(),
        DeclPart::Param(i) | DeclPart::ParamType(i) => sig
            .params
            .get(i as usize)
            .map_or_else(name, |param| type_span(param.ty)),
        DeclPart::Result => sig.result.map_or_else(name, type_span),
        _ => whole,
    }
}

/// The span of the name of the item at `whole`: its first declaring occurrence.
pub(crate) fn name_span(hir: &FileHir, whole: Span) -> Span {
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
    /// The type parameters of a member of an `impl` are those of the `impl`, then its own: `Ty::Param` counts them in that order.
    Fn {
        type_params: Vec<TypeParamTy>,
        receiver: Option<Written>,
        params: Vec<ParamTy>,
        result: Ty,
        is_async: bool,
        intrinsic: Option<Box<str>>,
        marks: Marks,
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
    ExternFn {
        params: Vec<ParamTy>,
        result: Ty,
        is_async: bool,
        inline: Vec<Target>,
    },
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
    pub no_optional: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ParamTy {
    pub name: Box<str>,
    pub ty: Ty,
    pub written: Written,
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

/// Step 2. Small and sequential: it sees all summaries at one time, so import cycles are legal (MOD8).
pub fn resolve(files: &[ResolveInput<'_>], configs: &Configs) -> Signatures {
    let by_file: FxHashMap<FileId, &ResolveInput<'_>> =
        files.iter().map(|input| (input.file, input)).collect();
    let mut sigs = Signatures::default();
    for input in files {
        let scope = scope(input, &by_file, &mut sigs.errors);
        sigs.scopes.insert(input.file, scope);
    }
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
            sigs.defs.insert(def, sig);
        }
    }
    sigs
}

/// A declaration that names something: not an `impl`, which writes the name of a type, and not a member.
fn names_a_decl(decl: &DeclSig) -> bool {
    decl.owner.is_none() && !matches!(decl.kind, DeclKind::Impl { .. })
}

/// The top-level names of one file: its own declarations, its imports, then the prelude. The first
/// binding of a name wins.
fn scope(
    input: &ResolveInput<'_>,
    by_file: &FxHashMap<FileId, &ResolveInput<'_>>,
    errors: &mut Vec<SigError>,
) -> FxHashMap<Box<str>, Vec<Binding>> {
    let mut scope: FxHashMap<Box<str>, Vec<Binding>> = FxHashMap::default();
    let mut add = |name: &str, binding: Binding| scope.entry(name.into()).or_default().push(binding);
    let defs = |file: FileId, summary: &Summary| {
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
    };
    for (def, decl) in defs(input.file, input.summary) {
        if names_a_decl(decl) {
            add(&decl.name, Binding::Def(def));
        }
    }
    let imports = input.summary.imports.iter().zip(input.imports).enumerate();
    for (i, (import, target)) in imports {
        let ImportNames::Names(names) = &import.names else {
            continue;
        };
        match target {
            ImportTarget::Module(other) => {
                let Some(other) = by_file.get(other) else {
                    continue;
                };
                for (name, local) in names {
                    let found = defs(other.file, other.summary)
                        .into_iter()
                        .find(|(_, decl)| names_a_decl(decl) && decl.name == *name);
                    match found {
                        Some((def, decl)) if decl.vis != Vis::Private => {
                            add(local, Binding::Def(def));
                        }
                        found => errors.push(not_exported(
                            input.file,
                            i,
                            &import.spec,
                            name,
                            found.map(|(def, _)| def),
                        )),
                    }
                }
            }
            ImportTarget::Foreign { target, spec } => {
                for (name, local) in names {
                    let binding = Binding::Foreign {
                        target: *target,
                        spec: spec.clone(),
                        name: name.clone(),
                    };
                    add(local, binding);
                }
            }
            ImportTarget::Missing => {}
        }
    }
    for file in (0..PRELUDE_FILES).map(FileId) {
        let Some(prelude) = by_file.get(&file) else {
            continue;
        };
        for (def, decl) in defs(file, prelude.summary) {
            if decl.owner.is_none() {
                add(&decl.name, Binding::Def(def));
            }
        }
    }
    scope
}

fn not_exported(
    file: FileId,
    import: usize,
    spec: &str,
    name: &str,
    private: Option<DefId>,
) -> SigError {
    let mut diagnostic = diag(
        "name-not-exported",
        Span::default(),
        format!("`{spec}` does not export `{name}`."),
    );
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
        at: SigPlace::Import(file, import as u32),
        label_at: Vec::new(),
        edit_at,
    }
}

/// The type space of one file while its declarations get their types.
struct Types<'a> {
    file: FileId,
    summary: &'a Summary,
    scope: &'a FxHashMap<Box<str>, Vec<Binding>>,
    by_file: &'a FxHashMap<FileId, &'a ResolveInput<'a>>,
}

impl Types<'_> {
    fn def_kind(&self, def: DefId, decl: &DeclSig, errors: &mut Vec<SigError>) -> DefKind {
        let owner_params: Vec<TypeParamText> = decl
            .owner
            .and_then(|owner| self.summary.decls.get(owner.0 as usize))
            .map(|owner| match &owner.kind {
                DeclKind::Impl { type_params } => type_params.clone(),
                _ => Vec::new(),
            })
            .unwrap_or_default();
        match &decl.kind {
            DeclKind::Fn(sig) => {
                let names: Vec<&TypeParamText> =
                    owner_params.iter().chain(&sig.type_params).collect();
                let params = sig.params.iter().enumerate().map(|(i, param)| ParamTy {
                    name: param.name.clone().unwrap_or_default(),
                    ty: self.ty(&param.ty, &names, (def, DeclPart::ParamType(i as u32)), errors),
                    written: param.written,
                    has_default: param.has_default,
                    rest: param.rest,
                    marks: param.marks,
                });
                let params = params.collect();
                let result = match &sig.result {
                    Some(result) => self.ty(result, &names, (def, DeclPart::Result), errors),
                    None => Ty::Void,
                };
                DefKind::Fn {
                    type_params: names.iter().map(|p| type_param(p)).collect(),
                    receiver: sig.receiver,
                    params,
                    result,
                    is_async: sig.is_async,
                    intrinsic: decl.intrinsic.clone(),
                    marks: sig.marks,
                }
            }
            DeclKind::Impl { type_params } => DefKind::Impl {
                target: builtin(&decl.name, &[]),
                type_params: type_params.iter().map(type_param).collect(),
            },
            DeclKind::Const(binding) | DeclKind::Let(binding) => {
                let names: Vec<&TypeParamText> = owner_params.iter().collect();
                let ty = binding
                    .ty
                    .as_ref()
                    .map(|ty| self.ty(ty, &names, (def, DeclPart::Type), errors));
                if matches!(decl.kind, DeclKind::Let(_)) {
                    DefKind::Let(ty)
                } else {
                    DefKind::Const(ty)
                }
            }
            DeclKind::Record { .. } => DefKind::Record {
                type_params: Vec::new(),
                fields: Vec::new(),
            },
            DeclKind::Enum { .. } => DefKind::Enum {
                type_params: Vec::new(),
                raw: None,
                variants: Vec::new(),
            },
            DeclKind::Alias { .. } => DefKind::Alias {
                type_params: Vec::new(),
                ty: Ty::Error,
            },
            DeclKind::ExternFn { inline, .. } => DefKind::ExternFn {
                params: Vec::new(),
                result: Ty::Void,
                is_async: false,
                inline: inline.clone(),
            },
            DeclKind::ExternType { entries } => DefKind::ExternType {
                entries: entries.clone(),
            },
        }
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
            TypeText::Optional(inner) => {
                Ty::Optional(Box::new(self.ty(inner, params, at, errors)))
            }
            TypeText::Array(inner) => Ty::Array(Box::new(self.ty(inner, params, at, errors))),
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
                    return Ty::Param(i as u32);
                }
                if let Some(ty) = builtin(name, &args) {
                    return ty;
                }
                match self.type_decl(name) {
                    Some(def) => Ty::Named(def, args.into()),
                    None => {
                        errors.push(unknown_type(name, at));
                        Ty::Error
                    }
                }
            }
            _ => Ty::Error,
        }
    }

    /// The declaration of a type that the file sees by `name`.
    fn type_decl(&self, name: &str) -> Option<DefId> {
        let _ = self.file;
        self.scope.get(name)?.iter().find_map(|binding| match binding {
            Binding::Def(def) => {
                let summary = self.by_file.get(&def.file)?.summary;
                let decl = summary.decls.get(def.decl.0 as usize)?;
                matches!(
                    decl.kind,
                    DeclKind::Record { .. }
                        | DeclKind::Enum { .. }
                        | DeclKind::Alias { .. }
                        | DeclKind::ExternType { .. }
                )
                .then_some(*def)
            }
            _ => None,
        })
    }
}

fn type_param(param: &&TypeParamText) -> TypeParamTy {
    TypeParamTy {
        name: param.name.clone(),
        bounds: capabilities(&param.bounds),
        no_optional: false,
    }
}

fn capabilities(bounds: &[TypeText]) -> Capabilities {
    let mut bits = 0u8;
    for bound in bounds {
        if let TypeText::Named { path, .. } = bound
            && let [name] = &path[..]
            && let Some(i) = CAPABILITIES.iter().position(|c| c == &&**name)
        {
            bits |= 1 << i;
        }
    }
    Capabilities(bits)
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
        "void" => Ty::Void,
        "never" => Ty::Never,
        "i8" => Ty::Fixed(Fixed::I8),
        "i16" => Ty::Fixed(Fixed::I16),
        "i32" => Ty::Fixed(Fixed::I32),
        "i64" => Ty::Fixed(Fixed::I64),
        "u8" => Ty::Fixed(Fixed::U8),
        "u16" => Ty::Fixed(Fixed::U16),
        "u32" => Ty::Fixed(Fixed::U32),
        "u64" => Ty::Fixed(Fixed::U64),
        "f32" => Ty::Fixed(Fixed::F32),
        "Array" => Ty::Array(arg(0)),
        "Map" => Ty::Map(arg(0), arg(1)),
        "Set" => Ty::Set(arg(0)),
        _ => return None,
    })
}

/// `unknown-type`, with the message and the fixes of the row of SYN14 for a TypeScript type name.
fn unknown_type(name: &str, (def, part): (DefId, DeclPart)) -> SigError {
    let at = SigPlace::Decl(def, part);
    let (message, fixes): (String, Vec<(&str, bool)>) = match name {
        "number" => (
            "Canoa has two number types, `int` for whole numbers and `float` for numbers with a fraction: write `int` or `float`.".into(),
            vec![("int", false), ("float", false)],
        ),
        "boolean" => (
            "The type of `true` and `false` is `bool`.".into(),
            vec![("bool", true)],
        ),
        "undefined" => (
            "Canoa has one absent value, `null`, and an optional type is written `T?`.".into(),
            Vec::new(),
        ),
        _ => (format!("Cannot find the type `{name}`."), Vec::new()),
    };
    let mut diagnostic = diag("unknown-type", Span::default(), message);
    let mut edit_at = Vec::new();
    for (text, safe) in fixes {
        diagnostic.fixes.push(fix(
            def.file,
            format!("Write `{text}`"),
            safe,
            vec![(Span::default(), text.into())],
        ));
        edit_at.push(vec![at]);
    }
    SigError {
        diagnostic,
        at,
        label_at: Vec::new(),
        edit_at,
    }
}
