//! Step 3: the check of one file (architecture, section 9).

mod async_calls;
mod changes;
mod chars;
mod collections;
mod configurations;
mod display;
mod enums;
mod equality;
mod error;
mod foreign;
mod generics;
mod inhabited;
mod json;
mod lambdas;
mod lints;
mod loops;
mod matching;
mod names;
pub(crate) use names::{Scopes, lexical_names};
mod narrow;
mod records;
mod regex;
mod result;
mod rust_functions;
#[cfg(test)]
mod state;
mod stores;
mod taken;
pub use stores::Lent;
mod tests_blocks;

use std::sync::Arc;

use canoa_base::{Configs, Diagnostic, FileId, IdVec};

use crate::{
    BlockId, BodyId, DefId, ExprId, FileHir, Fixed, ItemId, LocalFacts, LocalId, PatId, Signatures,
    TypeId,
};

/// Interned in the table of one `FileTypes`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TypeData {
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
    Optional(TypeId),
    Array(TypeId),
    Map(TypeId, TypeId),
    Set(TypeId),
    Tuple(Box<[TypeId]>),
    Shape(Box<[(Box<str>, TypeId)]>),
    Named(DefId, Box<[TypeId]>),
    Fn {
        params: Box<[TypeId]>,
        result: TypeId,
        is_async: bool,
    },
    Param(u32),
    Foreign,
}

/// Total: every expression, pattern and local has a type; `Error` when it has none.
#[derive(Clone, Debug)]
pub struct FileTypes {
    pub types: IdVec<TypeId, TypeData>,
    pub items: IdVec<ItemId, TypeId>,
    pub bodies: IdVec<BodyId, BodyTypes>,
    pub local_facts: Arc<LocalFacts>,
    pub diagnostics: Vec<Diagnostic>,
    /// The HIR with the adapters of the named functions used as values, when the file has one. The ids of the
    /// written nodes do not change.
    pub adapted: Option<Arc<FileHir>>,
}

impl FileTypes {
    /// The HIR that these types belong to.
    pub fn hir<'a>(&'a self, written: &'a FileHir) -> &'a FileHir {
        self.adapted.as_deref().unwrap_or(written)
    }
}

#[derive(Clone, Debug)]
pub struct BodyTypes {
    /// This source path read excludes null in the least flow solution.
    pub narrowed: IdVec<ExprId, bool>,
    /// Presence of a destination receiver after RHS effects, before the store.
    pub store_narrowed: IdVec<ExprId, bool>,
    /// The part type before the enclosing optional chain lifts its result.
    pub chains: IdVec<ExprId, Option<ChainType>>,
    pub exprs: IdVec<ExprId, TypeId>,
    /// The expression type before its contextual conversion (TYP8).
    pub uncoerced: IdVec<ExprId, TypeId>,
    pub pats: IdVec<PatId, TypeId>,
    /// Enum pattern variants, resolved to declaration indices.
    pub pattern_variants: FxHashMap<PatId, u32>,
    /// Enum tests resolved to declaration variant indices.
    pub variant_tests: FxHashMap<ExprId, u32>,
    /// The single enum variant proven for this read by the settled flow solution.
    pub narrowed_variants: FxHashMap<ExprId, u32>,
    /// Record pattern fields in written order, resolved to declaration indices.
    pub pattern_fields: FxHashMap<PatId, Vec<u32>>,
    /// The expressions that a `from` variant takes (SYN5). `from_variants.rs` writes the variants into the HIR,
    /// so the tables after step 3 hold none.
    pub taken: FxHashMap<ExprId, Taken>,
    /// The record literals that stand for a list of variants, each with its enum.
    pub entries: FxHashMap<ExprId, DefId>,
    /// The declared match subject type, before flow narrowing of its read.
    pub match_subjects: FxHashMap<ExprId, TypeId>,
    pub locals: IdVec<LocalId, TypeId>,
    /// Resolved explicit or inferred type arguments of a generic function or variant call.
    pub type_args: FxHashMap<ExprId, Vec<TypeId>>,
    /// What each name, member, variant and call resolves to.
    pub res: IdVec<ExprId, Option<Res>>,
    /// The lambdas that are function values: something other than a call uses them (VAL7).
    pub lambda_values: canoa_base::FxHashSet<ExprId>,
    /// The function values that the body calls or passes to a call, each with its variable if it has one.
    pub called_values: Vec<(ExprId, Option<LocalId>)>,
    /// The local `let`s that a lambda shares with the code around it (VAL1).
    pub shared: canoa_base::FxHashSet<LocalId>,
    pub cfg: Cfg,
    /// The places that a call or a loop lends while other code may reach their variable.
    pub lent: Vec<Lent>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Taken {
    pub owner: DefId,
    pub variant: u32,
    /// The expression is a spread, and the variant takes each element.
    pub spread: bool,
    /// The spread array can be `null`: the left side of `xs ?? []`.
    pub optional: bool,
    /// What takes `null` when the variant does not, for a value of the type `T?`.
    pub null: Option<TakenNull>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TakenNull {
    /// The place itself: it takes `E?`.
    Place,
    Variant(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ChainType {
    pub inner: TypeId,
    pub nullable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Res {
    Local(LocalId),
    Def(DefId),
    Field(DefId, u32),
    Payload(DefId, u32, u32),
    ShapeField(u32),
    Variant(DefId, u32),
    EnumRaw(DefId),
    EnumFrom(DefId),
    EnumAll(DefId),
    Module(FileId),
    Foreign,
}

/// The control-flow graph of one body (TOOL2, step 3). `language/values-and-ownership.md` defines the events.
#[derive(Clone, Debug)]
pub struct Cfg {
    pub blocks: IdVec<BlockId, CfgBlock>,
    pub entry: BlockId,
}

#[derive(Clone, Debug)]
pub struct CfgBlock {
    pub events: Vec<Event>,
    pub succ: Vec<BlockId>,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub expr: ExprId,
    pub kind: EventKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventKind {
    Read,
    Write,
    Borrow,
    Call,
    Await,
    End(LocalId),
}

/// Step 3. Reads the HIR of its own file and the signatures; never another body, never a fact (G11).
pub fn check(file: FileId, hir: &FileHir, signatures: &Signatures, configs: &Configs) -> FileTypes {
    let mut adapted = crate::adapters::adapted(file, hir, signatures);
    let hir = adapted.as_ref().unwrap_or(hir);
    let mut types = check_hir(file, hir, signatures, configs);
    let failed =
        (types.diagnostics.iter()).any(|error| error.severity == canoa_base::Severity::Error);
    if !failed && let Some(hir) = crate::from_variants::written(hir, signatures, &types.bodies) {
        types = check_hir(file, &hir, signatures, configs);
        adapted = Some(hir);
    }
    types.adapted = adapted.map(Arc::new);
    types
}

/// The type that the place of each expression expects, once inference has settled; `None` where it expects none.
pub struct ExpectedTypes {
    pub types: IdVec<TypeId, TypeData>,
    pub bodies: IdVec<BodyId, IdVec<ExprId, Option<TypeId>>>,
    /// The type of the value that each pattern tests, also where the name of a variant is not written yet.
    pub patterns: IdVec<BodyId, IdVec<PatId, TypeId>>,
    /// The optional locals that are not `null` at the place asked for.
    pub present: Vec<(BodyId, LocalId)>,
}

/// The expected types of a file, for the editor. `check` does not keep them: they name types that no node has, which
/// the later steps must not see. `place` is the span of the expression that `present` is about.
pub fn expected_types(
    file: FileId,
    hir: &FileHir,
    signatures: &Signatures,
    configs: &Configs,
    place: Span,
) -> ExpectedTypes {
    let mut checker = Checker::new(file, hir, signatures, configs);
    checker.place = Some(place);
    let bodies = hir.bodies.iter();
    checker.expected = Some(bodies.fold(IdVec::new(), |mut list, (_, body)| {
        list.push(IdVec::filled(body.exprs.len(), None));
        list
    }));
    checker.items();
    let mut patterns = IdVec::new();
    for body in checker.bodies {
        patterns.push(body.map_or_else(IdVec::new, |body| body.pats));
    }
    ExpectedTypes {
        patterns,
        types: checker.table.values,
        bodies: checker.expected.expect("the expected types"),
        present: checker.present,
    }
}

fn check_hir(file: FileId, hir: &FileHir, signatures: &Signatures, configs: &Configs) -> FileTypes {
    let mut checker = Checker::new(file, hir, signatures, configs);
    checker.items();
    checker.join_choices();
    checker.join_twins();
    checker.twin_bindings();
    checker.missing_names(configs);
    checker.finish()
}

use crate::diag::{diag, fix, label};
use crate::few::Few;
use crate::{
    Arg, BinOp, Binding, Body, BodySpans, DefKind, Expr, FnKey, FnLocalFacts, Gate, ItemKind, Lit,
    ParamLocal, Pat, Stmt, StmtId, TemplatePart, Ty, UnOp,
};
use canoa_base::{FxHashMap, Idx, Span, Symbol};

#[derive(Default)]
struct Table {
    values: IdVec<TypeId, TypeData>,
    ids: FxHashMap<TypeData, TypeId>,
    /// The marked variants of each enum that a value met.
    marks: FxHashMap<TypeId, Option<std::rc::Rc<[taken::Mark]>>>,
}
/// A type as a declaration writes it.
pub(crate) fn type_text(ty: &Ty, parameters: &[crate::TypeParamTy], sigs: &Signatures) -> String {
    let mut table = Table::default();
    let id = table.ty(ty);
    table.text_in(id, sigs, parameters)
}

/// A type of a table of step 3 as a tree: the same type is the same tree in every file.
pub fn type_tree(values: &IdVec<TypeId, TypeData>, id: TypeId) -> Ty {
    let rec = |id: TypeId| type_tree(values, id);
    match &values[id] {
        TypeData::Error => Ty::Error,
        TypeData::Never => Ty::Never,
        TypeData::Void => Ty::Void,
        TypeData::Bool => Ty::Bool,
        TypeData::Int => Ty::Int,
        TypeData::Float => Ty::Float,
        TypeData::Char => Ty::Char,
        TypeData::Bytes => Ty::Bytes,
        TypeData::TextWriter => Ty::TextWriter,
        TypeData::Range => Ty::Range,
        TypeData::String => Ty::String,
        TypeData::Fixed(fixed) => Ty::Fixed(*fixed),
        TypeData::Optional(inner) => Ty::Optional(Box::new(rec(*inner))),
        TypeData::Array(inner) => Ty::Array(Box::new(rec(*inner))),
        TypeData::Set(inner) => Ty::Set(Box::new(rec(*inner))),
        TypeData::Map(key, value) => Ty::Map(Box::new(rec(*key)), Box::new(rec(*value))),
        TypeData::Tuple(parts) => Ty::Tuple(parts.iter().map(|id| rec(*id)).collect()),
        TypeData::Shape(fields) => Ty::Shape(
            fields
                .iter()
                .map(|(name, id)| (name.clone(), rec(*id)))
                .collect(),
        ),
        TypeData::Named(def, args) => Ty::Named(*def, args.iter().map(|id| rec(*id)).collect()),
        TypeData::Fn {
            params,
            result,
            is_async,
        } => Ty::Fn {
            params: params.iter().map(|id| rec(*id)).collect(),
            result: Box::new(rec(*result)),
            is_async: *is_async,
        },
        TypeData::Param(i) => Ty::Param(*i),
        TypeData::Foreign => Ty::Foreign,
    }
}
/// The type that a type expression of a file writes, where `parameters` are the type parameters in scope.
pub fn written_tree(
    hir: &FileHir,
    id: crate::TypeExprId,
    parameters: &[crate::TypeParamTy],
    sigs: &Signatures,
) -> Ty {
    let mut table = Table::default();
    let id = written_type_in(hir, id, &mut table, sigs, parameters);
    table.signature(id)
}

/// A type of a table of step 3 as hover and completion write it (`toolchain/editors-and-lsp.md`, section 3.1).
pub fn type_text_in(
    values: &IdVec<TypeId, TypeData>,
    id: TypeId,
    parameters: &[crate::TypeParamTy],
    sigs: &Signatures,
) -> String {
    write_type(values, id, sigs, parameters, "{foreign}")
}

/// A type of a signature as hover and completion write it (`toolchain/editors-and-lsp.md`, section 3.1).
pub fn ty_text(ty: &Ty, parameters: &[crate::TypeParamTy], sigs: &Signatures) -> String {
    let mut table = Table::default();
    let id = table.ty(ty);
    write_type(&table.values, id, sigs, parameters, "{foreign}")
}

fn write_type(
    values: &IdVec<TypeId, TypeData>,
    id: TypeId,
    sigs: &Signatures,
    parameters: &[crate::TypeParamTy],
    foreign: &str,
) -> String {
    let text = |id: TypeId| write_type(values, id, sigs, parameters, foreign);
    match &values[id] {
        TypeData::Error => "{error}".into(),
        TypeData::Never => "never".into(),
        TypeData::Void => "void".into(),
        TypeData::Bool => "bool".into(),
        TypeData::Int => "int".into(),
        TypeData::Float => "float".into(),
        TypeData::String => "string".into(),
        TypeData::Char => "char".into(),
        TypeData::Bytes => "Bytes".into(),
        TypeData::TextWriter => "TextWriter".into(),
        TypeData::Range => "Range".into(),
        TypeData::Param(index) => parameters.get(*index as usize).map_or_else(
            || format!("T{index}"),
            |parameter| parameter.name.to_string(),
        ),
        TypeData::Optional(t) | TypeData::Array(t) => {
            let part = text(*t);
            let part = match values[*t] {
                TypeData::Fn { .. } => format!("({part})"),
                _ => part,
            };
            match values[id] {
                TypeData::Optional(_) => format!("{part}?"),
                _ => format!("{part}[]"),
            }
        }
        TypeData::Tuple(parts) => format!(
            "[{}]",
            parts
                .iter()
                .map(|part| text(*part))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        TypeData::Named(def, args) => {
            let name = &sigs.defs[def].name;
            if args.is_empty() {
                name.to_string()
            } else {
                format!(
                    "{name}<{}>",
                    args.iter()
                        .map(|ty| text(*ty))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        TypeData::Shape(fields) => format!(
            "{{ {} }}",
            fields
                .iter()
                .map(|(name, ty)| format!("{name}: {}", text(*ty)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        TypeData::Fixed(fixed) => fixed.name().into(),
        TypeData::Fn {
            params,
            result,
            is_async,
        } => {
            let params: Vec<_> = (params.iter()).map(|ty| text(*ty)).collect();
            format!(
                "{}({}) => {}",
                if *is_async { "async " } else { "" },
                params.join(", "),
                text(*result)
            )
        }
        TypeData::Map(key, value) => format!("Map<{}, {}>", text(*key), text(*value)),
        TypeData::Set(element) => {
            format!("Set<{}>", text(*element))
        }
        TypeData::Foreign => foreign.into(),
    }
}

/// The names of the types whose call converts a value: `T.wrap` exists for the eight from `i8`.
const CONVERSIONS: [&str; 12] = [
    "int", "float", "char", "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32",
];

impl Table {
    fn put(&mut self, ty: TypeData) -> TypeId {
        if let Some(id) = self.ids.get(&ty) {
            return *id;
        }
        let id = self.values.push(ty.clone());
        self.ids.insert(ty, id);
        id
    }
    fn signature(&self, id: TypeId) -> Ty {
        type_tree(&self.values, id)
    }
    fn ty(&mut self, ty: &Ty) -> TypeId {
        let value = match ty {
            Ty::Error => TypeData::Error,
            Ty::Never => TypeData::Never,
            Ty::Void => TypeData::Void,
            Ty::Bool => TypeData::Bool,
            Ty::Int => TypeData::Int,
            Ty::Float => TypeData::Float,
            Ty::String => TypeData::String,
            Ty::Char => TypeData::Char,
            Ty::Bytes => TypeData::Bytes,
            Ty::TextWriter => TypeData::TextWriter,
            Ty::Range => TypeData::Range,
            Ty::Fixed(t) => TypeData::Fixed(*t),
            Ty::Optional(t) => TypeData::Optional(self.ty(t)),
            Ty::Array(t) => TypeData::Array(self.ty(t)),
            Ty::Map(k, v) => TypeData::Map(self.ty(k), self.ty(v)),
            Ty::Set(t) => TypeData::Set(self.ty(t)),
            Ty::Tuple(parts) => TypeData::Tuple(parts.iter().map(|part| self.ty(part)).collect()),
            Ty::Named(def, args) => {
                TypeData::Named(*def, args.iter().map(|arg| self.ty(arg)).collect())
            }
            Ty::Shape(fields) => TypeData::Shape(
                fields
                    .iter()
                    .map(|(name, ty)| (name.clone(), self.ty(ty)))
                    .collect(),
            ),
            Ty::Fn {
                params,
                result,
                is_async,
            } => TypeData::Fn {
                params: params.iter().map(|p| self.ty(p)).collect(),
                result: self.ty(result),
                is_async: *is_async,
            },
            Ty::Param(i) => TypeData::Param(*i),
            Ty::Foreign => TypeData::Foreign,
        };
        self.put(value)
    }
    fn function(&mut self, params: &[crate::ParamTy], result: &Ty, is_async: bool) -> TypeId {
        let params = params.iter().map(|p| self.ty(&p.ty)).collect();
        let result = self.ty(result);
        self.put(TypeData::Fn {
            params,
            result,
            is_async,
        })
    }
    fn text(&self, id: TypeId, sigs: &Signatures) -> String {
        self.text_in(id, sigs, &[])
    }
    fn text_in(&self, id: TypeId, sigs: &Signatures, parameters: &[crate::TypeParamTy]) -> String {
        write_type(&self.values, id, sigs, parameters, "TypeScript value")
    }
    fn fits(&self, got: TypeId, want: TypeId) -> bool {
        got == want
            || matches!(self.values[got], TypeData::Error | TypeData::Never)
            || matches!(self.values[want], TypeData::Error)
            || matches!(
                (&self.values[got], &self.values[want]),
                (TypeData::Int, TypeData::Float)
            )
            || matches!(
                (&self.values[got], &self.values[want]),
                (TypeData::Fn { params: a, is_async: waits, .. }, TypeData::Fn { params: b, result, is_async })
                    if a == b && waits == is_async && matches!(self.values[*result], TypeData::Error)
            )
            || matches!(self.values[want], TypeData::Optional(inner)
                if !matches!(self.values[got], TypeData::Optional(_)) && self.fits(got, inner))
    }
    fn optional(&mut self, ty: TypeId) -> TypeId {
        if matches!(self.values[ty], TypeData::Optional(_) | TypeData::Error) {
            ty
        } else {
            self.put(TypeData::Optional(ty))
        }
    }
    fn join(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        if matches!(self.values[a], TypeData::Error) || matches!(self.values[b], TypeData::Error) {
            return Some(self.put(TypeData::Error));
        }
        if matches!(self.values[a], TypeData::Never) {
            return Some(b);
        }
        if matches!(self.values[b], TypeData::Never) {
            return Some(a);
        }
        let (a, optional_a) = match self.values[a] {
            TypeData::Optional(inner) => (inner, true),
            _ => (a, false),
        };
        let (b, optional_b) = match self.values[b] {
            TypeData::Optional(inner) => (inner, true),
            _ => (b, false),
        };
        if optional_a != optional_b && matches!(self.values[a], TypeData::Foreign) {
            return None;
        }
        let base = if a == b {
            a
        } else if matches!(self.values[a], TypeData::Int | TypeData::Float)
            && matches!(self.values[b], TypeData::Int | TypeData::Float)
        {
            self.put(TypeData::Float)
        } else {
            return None;
        };
        Some(if optional_a || optional_b {
            self.optional(base)
        } else {
            base
        })
    }
}

fn initializer_flags(file: FileId, hir: &FileHir) -> canoa_base::FxHashSet<DefId> {
    hir.items
        .iter()
        .filter_map(|(_, item)| match item.kind {
            ItemKind::Const { init, .. } | ItemKind::Let { init, .. }
                if hir.bodies[init].initializer_runs_no_code =>
            {
                item.decl.map(|decl| DefId { file, decl })
            }
            _ => None,
        })
        .collect()
}

struct Checker<'a> {
    file: FileId,
    hir: &'a FileHir,
    sigs: &'a Signatures,
    table: Table,
    bodies: Vec<Option<BodyTypes>>,
    item_types: IdVec<ItemId, TypeId>,
    globals: FxHashMap<DefId, TypeId>,
    initializers_no_code: canoa_base::FxHashSet<DefId>,
    visiting: Vec<ItemId>,
    diagnostics: Vec<Diagnostic>,
    facts: Vec<FnLocalFacts>,
    configs: &'a Configs,
    /// Only for `expected_types`, as the next two.
    expected: Option<IdVec<BodyId, IdVec<ExprId, Option<TypeId>>>>,
    place: Option<Span>,
    present: Vec<(BodyId, LocalId)>,
}
impl<'a> Checker<'a> {
    fn new(file: FileId, hir: &'a FileHir, sigs: &'a Signatures, configs: &'a Configs) -> Self {
        let mut table = Table::default();
        let error = table.put(TypeData::Error);
        let mut item_types = IdVec::new();
        for _ in hir.items.iter() {
            item_types.push(error);
        }
        Self {
            file,
            hir,
            sigs,
            table,
            bodies: (0..hir.bodies.len()).map(|_| None).collect(),
            item_types,
            globals: FxHashMap::default(),
            initializers_no_code: initializer_flags(file, hir),
            visiting: Vec::new(),
            diagnostics: Vec::new(),
            facts: Vec::new(),
            configs,
            expected: None,
            place: None,
            present: Vec::new(),
        }
    }
    /// Types every body of the file.
    fn items(&mut self) {
        let (file, hir, signatures) = (self.file, self.hir, self.sigs);
        // Private binding types are local to this file. A DFS checks an initializer only once.
        let bindings: Vec<_> = hir
            .items
            .iter()
            .filter_map(|(id, item)| {
                matches!(
                    item.kind,
                    crate::ItemKind::Const { .. } | crate::ItemKind::Let { .. }
                )
                .then_some(id)
            })
            .collect();
        for &item in &bindings {
            self.binding(item);
        }
        if self
            .configs
            .list
            .iter()
            .any(|config| config.target == canoa_base::Target::Rust)
        {
            self.rust_local_names(&bindings);
        }
        for (id, item) in hir.items.iter() {
            if let crate::ItemKind::Fn { sig, body } = &item.kind {
                let def = item.decl.map(|decl| DefId { file, decl });
                let fn_sig = def.and_then(|def| signatures.defs.get(&def));
                let expected = fn_sig
                    .and_then(|sig| match &sig.kind {
                        crate::DefKind::Fn { result, .. } => Some(result.clone()),
                        _ => None,
                    })
                    .unwrap_or(crate::Ty::Void);
                let result = self.table.ty(&expected);
                self.body(*body, Some(id), result, sig.result.is_some());
                for (index, param) in sig.params.iter().enumerate() {
                    if let Some(default_body) = param.default {
                        let param_expected = fn_sig
                            .and_then(|sig| match &sig.kind {
                                DefKind::Fn { params, .. } => params.get(index).map(|p| &p.ty),
                                _ => None,
                            })
                            .cloned()
                            .unwrap_or(crate::Ty::Error);
                        let param_ty = self.table.ty(&param_expected);
                        self.body(default_body, Some(id), param_ty, true);
                    }
                }
            } else if let ItemKind::Test { body, .. } = &item.kind {
                let result = self.table.put(TypeData::Void);
                self.body(*body, Some(id), result, false);
            } else if let ItemKind::Record { fields, .. } = &item.kind {
                let def = DefId {
                    file,
                    decl: item.decl.expect("record declaration"),
                };
                for (index, field) in fields.iter().enumerate() {
                    if let Some(body) = field.default {
                        let expected = match &signatures.defs[&def].kind {
                            DefKind::Record { fields, .. } => &fields[index].ty,
                            _ => unreachable!("record signature"),
                        };
                        let result = self.table.ty(expected);
                        self.body(body, Some(id), result, true);
                    }
                }
            }
        }
    }
    /// Rust reads a local with the name of a constant in scope as a constant pattern (rust.md 3.6).
    fn rust_local_names(&mut self, bindings: &[ItemId]) {
        let hir = self.hir;
        let state: FxHashMap<String, &str> = bindings
            .iter()
            .filter(|id| hir.items[**id].parent.is_none())
            .map(|id| {
                let name = hir.names.name(hir.items[*id].name);
                (canoa_base::rust_state_name(name), name)
            })
            .collect();
        if state.is_empty() {
            return;
        }
        for (body, content) in hir.bodies.iter() {
            for (id, local) in content.locals.iter() {
                let name = hir.names.name(local.name);
                let span = hir.index.bodies[body].locals[id];
                // The names of a top-level pattern are bindings: no printed code has a local for them.
                if let Some(binding) = state.get(name)
                    && !bindings.iter().any(|&item| hir.index.items[item] == span)
                {
                    self.diagnostics.push(crate::diag::diag(
                        "rust-local-name",
                        span,
                        format!(
                            "`{name}` has the Rust name of the top-level binding `{binding}`; rename one of them."
                        ),
                    ));
                }
            }
        }
    }
    fn binding(&mut self, id: ItemId) {
        let item = &self.hir.items[id];
        let (body, written) = match item.kind {
            ItemKind::Const { init, ty } | ItemKind::Let { init, ty } => (init, ty),
            _ => return,
        };
        if self.bodies[body.index()].is_some() {
            return;
        }
        self.visiting.push(id);
        for (_, expr) in self.hir.bodies[body].exprs.iter() {
            if let Expr::Name(name) = expr {
                let name = self.hir.names.name(*name);
                if let Some(Binding::Def(def)) = self
                    .sigs
                    .scopes
                    .get(&self.file)
                    .and_then(|s| s.get(name))
                    .and_then(|b| b.first())
                    && def.file == self.file
                    && let Some((other, _)) = self
                        .hir
                        .items
                        .iter()
                        .find(|(_, i)| i.decl == Some(def.decl))
                {
                    if let Some(start) = self.visiting.iter().position(|item| *item == other) {
                        self.inference_cycle(start);
                    } else {
                        self.binding(other);
                    }
                }
            }
        }
        let expected = written.map(|ty| written_type(self.hir, ty, &mut self.table, self.sigs));
        let error = self.table.put(TypeData::Error);
        let errors = self.diagnostics.len();
        let result = self.body(body, Some(id), expected.unwrap_or(error), true);
        if self.hir.is_pattern_part(item) {
            // The cell of the pattern reports what its parts repeat.
            self.diagnostics.truncate(errors);
        }
        self.item_types[id] = result;
        let mut needs_type = item.vis != crate::Vis::Private && !self.hir.is_pattern_part(item);
        if item.vis == crate::Vis::Public && !self.file.is_declaration() {
            let initializer = &self.hir.bodies[body];
            if matches!(initializer.exprs[initializer.root], Expr::Missing)
                || matches!(self.table.values[result], TypeData::Error)
            {
                // The initializer has its own error.
            } else if matches!(item.kind, ItemKind::Let { .. })
                || !self.public_constant(body, result)
            {
                self.diagnostics
                    .push(crate::diag::public_binding(crate::resolve::decl_span(
                        self.hir,
                        item.decl.expect("a binding declaration"),
                        crate::DeclPart::Name,
                    )));
                needs_type = false;
            }
        }
        if needs_type && written.is_none() && item.decl.is_some_and(|decl| matches!(&self.hir.summary.decls[decl.index()].kind, crate::DeclKind::Const(binding) | crate::DeclKind::Let(binding) if binding.ty.is_none())) && !matches!(self.table.values[result], TypeData::Error) {
            let ty = self.table.text(result, self.sigs);
            let span = match self.hir.bodies[body].pattern {
                Some(pattern) => self.hir.index.bodies[body].pats[pattern],
                None => crate::resolve::decl_span(self.hir, item.decl.expect("a binding declaration"), crate::DeclPart::Name),
            };
            let name = &self.hir.text[span.start as usize..span.end as usize];
            // The missing annotation is known from the summary; its useful fix needs the checked initializer.
            self.diagnostics.push(if matches!(self.table.values[result], TypeData::Foreign) {
                diag("export-needs-type", span, format!("`{name}` is exported and holds a TypeScript value, which no type names. Keep it private, or give the value a Canoa type."))
            } else {
                let mut diagnostic = diag("export-needs-type", span, format!("`{name}` is exported. Write its type: `export const {name}: {ty} = ...`."));
                diagnostic.fixes.push(fix(self.file, format!("Write `{ty}`"), true, vec![(Span::new(span.end, span.end), format!(": {ty}"))]));
                diagnostic
            });
        }
        if let Some(decl) = item.decl {
            self.globals.insert(
                DefId {
                    file: self.file,
                    decl,
                },
                result,
            );
        }
        self.visiting.pop();
    }
    /// The bindings from `start` read each other: an error when none of them writes its type (TYP8).
    fn inference_cycle(&mut self, start: usize) {
        let cycle = &self.visiting[start..];
        if cycle.iter().any(|item| {
            matches!(
                self.hir.items[*item].kind,
                ItemKind::Const { ty: Some(_), .. } | ItemKind::Let { ty: Some(_), .. }
            )
        }) {
            return;
        }
        let name = |item: ItemId| {
            let name = self.hir.names.name(self.hir.items[item].name);
            name.trim_matches(['[', ']'])
        };
        let (first, last) = (cycle[0], cycle[cycle.len() - 1]);
        let span = crate::resolve::decl_span(
            self.hir,
            self.hir.items[first].decl.expect("a binding declaration"),
            crate::DeclPart::Name,
        );
        let message = format!(
            "The types of `{}` and `{}` depend on each other. Write the type of one.",
            name(first),
            name(last)
        );
        if !self
            .diagnostics
            .iter()
            .any(|found| found.span == span && found.message == message)
        {
            self.diagnostics
                .push(diag("inference-cycle", span, message));
        }
    }
    /// Whether native code can read the binding as a constant: one literal or one variant of a type
    /// that interop 10.1, rule 11, lists.
    fn public_constant(&self, body: BodyId, ty: TypeId) -> bool {
        let body = &self.hir.bodies[body];
        let literal =
            |id: ExprId| matches!(body.exprs[id], Expr::Lit(ref lit) if !matches!(lit, Lit::Null));
        match &self.table.values[ty] {
            TypeData::Bool
            | TypeData::Int
            | TypeData::Float
            | TypeData::Fixed(_)
            | TypeData::Char
            | TypeData::String => match &body.exprs[body.root] {
                Expr::Unary(crate::UnOp::Neg, value) => literal(*value),
                Expr::Template(parts) => parts
                    .iter()
                    .all(|part| matches!(part, crate::TemplatePart::Text(_))),
                _ => literal(body.root),
            },
            TypeData::Named(def, _) => {
                let signature = &self.sigs.defs[def];
                signature.vis == crate::Vis::Public
                    && matches!(&signature.kind, DefKind::Enum { variants, .. }
                        if variants.iter().all(|variant| variant.fields.is_empty()))
                    && matches!(
                        body.exprs[body.root],
                        Expr::Variant { .. } | Expr::Member { .. }
                    )
            }
            _ => false,
        }
    }
    fn body(
        &mut self,
        id: BodyId,
        item: Option<ItemId>,
        result: TypeId,
        written_result: bool,
    ) -> TypeId {
        let body = &self.hir.bodies[id];
        let mut check = BodyCheck::new(
            self.file,
            self.hir,
            body,
            &self.hir.index.bodies[id],
            self.sigs,
            &self.globals,
            &self.initializers_no_code,
            &mut self.table,
            result,
            written_result,
            item,
        );
        check.expected = self.expected.as_mut().map(|bodies| &mut bodies[id]);
        check.place = self.place;
        if let Some(item) = item
            && let ItemKind::Fn { sig, body: fn_body } = &self.hir.items[item].kind
            && id == *fn_body
        {
            let fn_def = self.hir.items[item].decl.map(|decl| DefId {
                file: self.file,
                decl,
            });
            if let Some(self_local) = body.self_local {
                let self_ty =
                    if let Some(owner_def) = fn_def.and_then(|def| self.sigs.defs[&def].owner)
                        && let DefKind::Impl {
                            target: Some(crate::Ty::Named(target_def, _)),
                            ..
                        } = &self.sigs.defs[&owner_def].kind
                    {
                        let count = match &self.sigs.defs[target_def].kind {
                            DefKind::Record { type_params, .. }
                            | DefKind::Enum { type_params, .. } => type_params.len(),
                            _ => 0,
                        };
                        let args: Box<[TypeId]> = (0..count)
                            .map(|i| check.table.put(TypeData::Param(i as u32)))
                            .collect();
                        check.table.put(TypeData::Named(*target_def, args))
                    } else {
                        check.table.put(TypeData::Error)
                    };
                check.out.locals[self_local] = self_ty;
                check.declared[self_local.index()] = true;
                let self_sym = body.locals[self_local].name;
                check.scopes.insert(self_sym, self_local);
            }
            let parameters =
                fn_def
                    .and_then(|def| self.sigs.defs.get(&def))
                    .and_then(|definition| match &definition.kind {
                        DefKind::Fn { params, .. } => Some(params.as_slice()),
                        _ => None,
                    });
            for (index, (pat, param)) in body.params.iter().zip(&sig.params).enumerate() {
                let ty = if let Some(parameter) = parameters.and_then(|params| params.get(index)) {
                    check.table.ty(&parameter.ty)
                } else {
                    check.local_type(param.ty)
                };
                check.bind(*pat, ty, None);
            }
        }
        let initializer = item.is_some_and(|item| match &self.hir.items[item].kind {
            ItemKind::Const { .. } | ItemKind::Let { .. } | ItemKind::Record { .. } => true,
            ItemKind::Fn { body: fn_body, .. } => id != *fn_body,
            _ => false,
        });
        let expected = initializer
            .then_some(result)
            .filter(|t| !matches!(check.table.values[*t], TypeData::Error));
        check.prepare_control();
        if initializer {
            check.value(body.root, expected)
        } else {
            check.expr(body.root, expected)
        };
        if let Some(pattern) = body.pattern {
            check.bind(pattern, check.out.exprs[body.root], None);
            check.declared.fill(false);
        }
        check.settle_types();
        check.mark_called_on_optionals();
        check.find_lambda_values();
        check.run_narrow();
        (self.present).extend(check.present().into_iter().map(|local| (id, local)));
        // Narrowing resolves more methods, and with them the lambdas that they only call, and the type of a function
        // value in an optional.
        check.find_lambda_values();
        check.find_called_values();
        check.check_initializer_spawns();
        check.check_matches();
        check.check_lambda_names();
        check.out.lent = check.find_lent();
        check.check_accesses();
        let found = check.out.exprs[body.root];
        let incomplete_body = item.is_some_and(|item| {
            let span = self.hir.index.items[item];
            self.hir
                .syntax_errors
                .iter()
                .chain(
                    self.hir
                        .diagnostics
                        .iter()
                        .filter(|error| error.code == canoa_base::Code(1201))
                        .map(|error| &error.span),
                )
                .any(|error| span.start <= error.start && error.start <= span.end)
        });
        let native = item.is_some_and(|item| {
            matches!(&self.hir.items[item].kind, ItemKind::Fn { sig, body } if sig.native.is_some() && id == *body)
        });
        if !initializer
            && !native
            && !incomplete_body
            && !matches!(check.table.values[result], TypeData::Void | TypeData::Error)
            && !matches!(check.table.values[found], TypeData::Never)
        {
            let name = check.function_name();
            let ty = check.table.text(result, self.sigs);
            let key = if matches!(check.table.values[result], TypeData::Never) {
                "never-returns"
            } else {
                "missing-return"
            };
            let message = if key == "never-returns" {
                format!("`{name}` has the result type `never`, and the end of its body is reached.")
            } else {
                format!(
                    "`{name}` must return a `{ty}` on every path, and the end of the body is reached."
                )
            };
            check.error(key, self.hir.index.bodies[id].exprs[body.root], message);
        }
        check.finish_warnings();
        if !incomplete_body {
            check.check_changes();
            check.check_lints();
        }
        let fact = item.and_then(|item| {
            if matches!(self.hir.items[item].kind, ItemKind::Test { .. }) {
                let index = self
                    .hir
                    .items
                    .iter()
                    .take_while(|(id, _)| *id != item)
                    .filter(|(_, item)| matches!(item.kind, ItemKind::Test { .. }))
                    .count();
                Some(FnKey::Test(self.file, index as u32))
            } else {
                self.hir.items[item].decl.map(|decl| {
                    let def = DefId {
                        file: self.file,
                        decl,
                    };
                    match &self.hir.items[item].kind {
                        ItemKind::Record { fields, .. } => FnKey::Default(
                            def,
                            fields
                                .iter()
                                .position(|field| field.default == Some(id))
                                .expect("field default body") as u32,
                        ),
                        ItemKind::Fn { sig, body: fn_body } if *fn_body != id => FnKey::Default(
                            def,
                            sig.params
                                .iter()
                                .position(|param| param.default == Some(id))
                                .expect("param default body") as u32,
                        ),
                        _ => FnKey::Def(def),
                    }
                })
            }
        });
        if let Some(key) = fact {
            let constant = initializer
                && item.is_some_and(|item| {
                    matches!(self.hir.items[item].kind, ItemKind::Const { .. })
                })
                && (constant_value(self.hir, body, body.root).is_some()
                    // A variant with a payload is built at the first use.
                    || matches!(check.out.res[body.root], Some(Res::Variant(..)))
                        && !matches!(body.exprs[body.root], Expr::Call { .. }));
            let (gates, fact_params) = stores::conditions(&check);
            let conservative = !check.diagnostics.is_empty()
                && check
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == canoa_base::Severity::Error)
                || self
                    .hir
                    .syntax_errors
                    .iter()
                    .chain(
                        self.hir
                            .diagnostics
                            .iter()
                            .filter(|d| d.severity == canoa_base::Severity::Error)
                            .map(|d| &d.span),
                    )
                    .any(|span| {
                        self.hir.index.items[item.expect("a declaration")].start <= span.start
                            && span.start < self.hir.index.items[item.expect("a declaration")].end
                    });
            let (no, yes) = (crate::GateId(0), crate::GateId(1));
            let called = &check.out.called_values;
            // An `&` parameter holds a function value that the body may have stored there.
            let unknown = called.iter().any(|(_, value)| {
                !value.is_some_and(|callee| {
                    body.locals[callee].kind != crate::LocalKind::Param(crate::Written::Mut)
                        && body.params.iter().any(
                        |param| matches!(body.pats[*param], Pat::Bind(local) if local == callee),
                    )
                })
            });
            self.facts.push(FnLocalFacts {
                key,
                gates,
                params: fact_params,
                reads: check.reads.clone(),
                writes: check.writes.clone(),
                const_reads: check.const_reads.clone(),
                calls: check.calls.clone(),
                type_flows: check.type_flows(),
                w1_pairs: check.w1_pairs(),
                // A closure runs on the main actor, and a value of a type parameter cannot be sent there.
                unknown: if unknown
                    || native
                    || !check.comparators.is_empty()
                    || check
                        .out
                        .res
                        .iter()
                        .any(|(_, res)| *res == Some(Res::Foreign))
                    || !check.type_parameters().is_empty() && !check.out.lambda_values.is_empty()
                {
                    yes
                } else {
                    no
                },
                spawns: check.spawned,
                codecs: (0..check.type_parameters().len())
                    .any(|index| check.parameter_bound(index as u32, 4)),
                copies: vec![yes; check.type_parameters().len()],
                public: item.is_some_and(|item| {
                    matches!(self.hir.items[item].kind, ItemKind::Fn { .. })
                        && self.hir.items[item].vis == crate::Vis::Public
                }),
                constant,
                conservative,
            });
        }
        check.finish_flow_graph();
        let functions = check.find_rust_functions();
        self.diagnostics.extend(check.diagnostics.finish());
        self.bodies[id.index()] = Some(check.out);
        self.rust_functions(functions);
        if let Some(item) = item
            && !initializer
        {
            self.item_types[item] = result;
        }
        found
    }
    fn finish(mut self) -> FileTypes {
        let error = self.table.put(TypeData::Error);
        let mut bodies = IdVec::new();
        for (i, body) in self.bodies.into_iter().enumerate() {
            bodies
                .push(body.unwrap_or_else(|| empty_body(&self.hir.bodies[BodyId::new(i)], error)));
        }
        self.diagnostics
            .sort_by_key(|d| (d.span.start, d.span.end, d.code));
        self.diagnostics
            .dedup_by(|a, b| a.code == b.code && a.span == b.span);
        let mut result = FileTypes {
            types: self.table.values,
            items: self.item_types,
            bodies,
            local_facts: Arc::new(LocalFacts { fns: self.facts }),
            diagnostics: self.diagnostics,
            adapted: None,
        };
        keep_used_types(&mut result, error);
        result.diagnostics.extend(crate::warnings::module(
            self.file, self.hir, self.sigs, &result,
        ));
        result
            .diagnostics
            .sort_by_key(|d| (d.span.start, d.span.end, d.code));
        result
    }
}

/// Drops the types other than `error` that no node names, such as a shape with an unknown part from the first walk of an argument.
/// The order of the other types stays, so a type comes after its parts.
fn keep_used_types(types: &mut FileTypes, error: TypeId) {
    let mut used = vec![false; types.types.len()];
    used[error.index()] = true;
    each_type(types, |id| used[id.index()] = true);
    for index in (0..used.len()).rev() {
        if used[index] {
            each_part(&mut types.types[TypeId::new(index)], |part| {
                used[part.index()] = true;
            });
        }
    }
    let mut ids = vec![TypeId::new(0); used.len()];
    let mut kept = IdVec::new();
    for (index, data) in types.types.iter_mut().enumerate() {
        if used[index] {
            each_part(data, |part| *part = ids[part.index()]);
            ids[index] = kept.push(std::mem::replace(data, TypeData::Error));
        }
    }
    types.types = kept;
    each_type(types, |id| *id = ids[id.index()]);
}

/// Every type that a node of the file names.
fn each_type(types: &mut FileTypes, mut visit: impl FnMut(&mut TypeId)) {
    types.items.iter_mut().for_each(&mut visit);
    for body in types.bodies.iter_mut() {
        body.exprs.iter_mut().for_each(&mut visit);
        body.uncoerced.iter_mut().for_each(&mut visit);
        body.pats.iter_mut().for_each(&mut visit);
        body.locals.iter_mut().for_each(&mut visit);
        body.match_subjects.values_mut().for_each(&mut visit);
        body.type_args.values_mut().flatten().for_each(&mut visit);
        let chains = body.chains.iter_mut().flatten();
        chains.for_each(|chain| visit(&mut chain.inner));
    }
}

fn each_part(data: &mut TypeData, mut visit: impl FnMut(&mut TypeId)) {
    match data {
        TypeData::Optional(part) | TypeData::Array(part) | TypeData::Set(part) => visit(part),
        TypeData::Map(key, value) => {
            visit(key);
            visit(value);
        }
        TypeData::Tuple(parts) | TypeData::Named(_, parts) => parts.iter_mut().for_each(visit),
        TypeData::Shape(fields) => fields.iter_mut().for_each(|(_, part)| visit(part)),
        TypeData::Fn { params, result, .. } => {
            params.iter_mut().for_each(&mut visit);
            visit(result);
        }
        TypeData::Error
        | TypeData::Never
        | TypeData::Void
        | TypeData::Bool
        | TypeData::Int
        | TypeData::Float
        | TypeData::Fixed(_)
        | TypeData::Char
        | TypeData::String
        | TypeData::Bytes
        | TypeData::TextWriter
        | TypeData::Range
        | TypeData::Param(_)
        | TypeData::Foreign => {}
    }
}

fn empty_body(body: &Body, error: TypeId) -> BodyTypes {
    let count = body.exprs.len();
    let mut blocks = IdVec::new();
    let entry = blocks.push(CfgBlock {
        events: Vec::new(),
        succ: Vec::new(),
    });
    BodyTypes {
        store_narrowed: IdVec::filled(count, false),
        narrowed: IdVec::filled(count, false),
        chains: IdVec::filled(count, None),
        uncoerced: IdVec::filled(count, error),
        exprs: IdVec::filled(count, error),
        pats: IdVec::filled(body.pats.len(), error),
        match_subjects: FxHashMap::default(),
        pattern_variants: FxHashMap::default(),
        variant_tests: FxHashMap::default(),
        narrowed_variants: FxHashMap::default(),
        pattern_fields: FxHashMap::default(),
        taken: FxHashMap::default(),
        entries: FxHashMap::default(),
        locals: IdVec::filled(body.locals.len(), error),
        lambda_values: canoa_base::FxHashSet::default(),
        shared: canoa_base::FxHashSet::default(),
        called_values: Vec::new(),
        lent: Vec::new(),
        type_args: FxHashMap::default(),
        res: IdVec::filled(count, None),
        cfg: Cfg { blocks, entry },
    }
}
fn written_type(
    hir: &FileHir,
    id: crate::TypeExprId,
    table: &mut Table,
    sigs: &Signatures,
) -> TypeId {
    written_type_in(hir, id, table, sigs, &[])
}
fn written_type_in(
    hir: &FileHir,
    id: crate::TypeExprId,
    table: &mut Table,
    sigs: &Signatures,
    params: &[crate::TypeParamTy],
) -> TypeId {
    if let crate::TypeExpr::Named { path, .. } = &hir.types[id]
        && path.len() == 1
        && let Some(index) = params
            .iter()
            .position(|param| param.name.as_ref() == hir.names.name(path[0]))
    {
        return table.put(TypeData::Param(index as u32));
    }
    let ty = match &hir.types[id] {
        crate::TypeExpr::Named { path, args } => {
            let arguments: Box<[_]> = args
                .iter()
                .map(|arg| written_type_in(hir, *arg, table, sigs, params))
                .collect();
            let written = hir.names.name(path[0]);
            let prelude = if sigs.hides_type(hir.file, written) {
                ""
            } else {
                written
            };
            match prelude {
                "int" => TypeData::Int,
                "float" => TypeData::Float,
                "bool" => TypeData::Bool,
                "string" => TypeData::String,
                "char" => TypeData::Char,
                "Bytes" => TypeData::Bytes,
                "TextWriter" => TypeData::TextWriter,
                "Range" => TypeData::Range,
                "void" => TypeData::Void,
                "never" => TypeData::Never,
                name if let Some(fixed) = Fixed::named(name) => TypeData::Fixed(fixed),
                "Map" => {
                    if arguments.len() == 2 {
                        TypeData::Map(arguments[0], arguments[1])
                    } else {
                        TypeData::Error
                    }
                }
                "Set" => {
                    if arguments.len() == 1 {
                        TypeData::Set(arguments[0])
                    } else {
                        TypeData::Error
                    }
                }
                _ => sigs
                    .scopes
                    .get(&hir.file)
                    .and_then(|scope| scope.get(written))
                    .and_then(|bindings| {
                        // An alias is its target, already resolved in the signatures.
                        if let Some(DefKind::Alias { ty, type_params }) = bindings
                            .iter()
                            .find_map(|binding| match binding {
                                Binding::Def(def) => sigs.defs.get(def).map(|sig| &sig.kind),
                                _ => None,
                            })
                            .filter(|kind| matches!(kind, DefKind::Alias { .. }))
                        {
                            if type_params.len() != arguments.len() {
                                return None;
                            }
                            let arguments: Vec<_> =
                                arguments.iter().map(|ty| table.signature(*ty)).collect();
                            let target = table.ty(&crate::resolve::substitute_ty(ty, &arguments));
                            return Some(table.values[target].clone());
                        }
                        bindings.iter().find_map(|binding| match binding {
                            Binding::Def(def)
                                if matches!(
                                    sigs.defs.get(def).map(|sig| &sig.kind),
                                    Some(
                                        DefKind::Opaque { .. }
                                            | DefKind::Record { .. }
                                            | DefKind::Enum { .. }
                                            | DefKind::ExternType { .. }
                                    )
                                ) =>
                            {
                                // A wrong count has its error where the type is written.
                                let count = crate::resolve::parameters(&sigs.defs[def].kind).len();
                                (count == arguments.len())
                                    .then(|| TypeData::Named(*def, arguments.clone()))
                            }
                            _ => None,
                        })
                    })
                    .unwrap_or(TypeData::Error),
            }
        }
        crate::TypeExpr::Shape(fields) => TypeData::Shape(
            fields
                .iter()
                .map(|field| {
                    let ty = written_type_in(hir, field.ty, table, sigs, params);
                    (
                        hir.names.name(field.name).into(),
                        if field.optional {
                            table.optional(ty)
                        } else {
                            ty
                        },
                    )
                })
                .collect(),
        ),
        crate::TypeExpr::Optional(t) => {
            TypeData::Optional(written_type_in(hir, *t, table, sigs, params))
        }
        crate::TypeExpr::Array(t) => TypeData::Array(written_type_in(hir, *t, table, sigs, params)),
        crate::TypeExpr::Tuple(parts) => TypeData::Tuple(
            parts
                .iter()
                .map(|part| written_type_in(hir, *part, table, sigs, params))
                .collect(),
        ),
        crate::TypeExpr::Fn {
            params: parts,
            result,
            is_async,
        } => TypeData::Fn {
            params: parts
                .iter()
                .map(|part| written_type_in(hir, *part, table, sigs, params))
                .collect(),
            result: written_type_in(hir, *result, table, sigs, params),
            is_async: *is_async,
        },
        _ => TypeData::Error,
    };
    table.put(ty)
}

/// Each NARROW node owns its last typing diagnostics; retyping one node
/// replaces only those entries, without scanning or copying another node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TypingNode {
    Expr(ExprId),
    Stmt(StmtId),
}
impl TypingNode {
    fn slot(self, expressions: usize) -> usize {
        match self {
            Self::Expr(id) => id.index(),
            Self::Stmt(id) => expressions + id.index(),
        }
    }
    fn from_slot(slot: usize, expressions: usize) -> Self {
        if slot < expressions {
            Self::Expr(ExprId::new(slot))
        } else {
            Self::Stmt(StmtId::new(slot - expressions))
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct PartialResult {
    error: TypeId,
    group: ExprId,
}
/// The values of an operand of `try`, in the order of their ranks.
#[derive(Default)]
struct Partials {
    values: Vec<PartialPart>,
    /// The join of the success types, and of the error types.
    types: (Option<TypeId>, Option<TypeId>),
    /// The join of the success types of the values with a lower rank, for each rank.
    below: [Option<TypeId>; 6],
}
impl Partials {
    fn place(&self, rank: u8, value: ExprId) -> Result<usize, usize> {
        self.values
            .binary_search_by_key(&(rank, value), |part| (part.rank, part.value))
    }
}
/// One value of an operand of `try`, with the types that it has of its own.
#[derive(PartialEq)]
struct PartialPart {
    /// 0 for a value that never takes the type of another value (see `partial_rank`).
    rank: u8,
    value: ExprId,
    /// Nothing when the value takes the type of the others.
    success: Option<TypeId>,
    /// The success type of the last walk that took no type from the others.
    alone: Option<TypeId>,
    error: Option<TypeId>,
}
#[derive(Clone, Copy, Default, PartialEq)]
struct TypingContext {
    expected: Option<TypeId>,
    partial_result: Option<PartialResult>,
    value: bool,
    callee: Option<ExprId>,
    assignment: Option<(ExprId, LocalId)>,
    /// The type that the place of the called expression expects.
    called_for: Option<TypeId>,
    suppressed: bool,
    unreachable_statement: bool,
}
/// Syntactic facts belong to their typing node too. Flatten in the original
/// postorder, so a replay cannot duplicate a call or reorder initializer effects.
#[derive(Clone, Copy)]
enum BodyFact {
    Read(DefId, Span),
    Write(DefId, Span),
    ConstRead(DefId),
    Call(FnKey, Span),
    Event(Event),
}
#[derive(Default)]
struct NodeFacts {
    nodes: Vec<Few<BodyFact>>,
    outside: Vec<BodyFact>,
}
impl NodeFacts {
    fn new(nodes: usize) -> Self {
        Self {
            nodes: Few::lists(nodes),
            outside: Vec::new(),
        }
    }
    fn clear(&mut self, slot: usize) {
        self.nodes[slot].clear();
    }
    fn push(&mut self, slot: Option<usize>, fact: BodyFact) {
        match slot {
            Some(slot) => self.nodes[slot].push(fact),
            None => self.outside.push(fact),
        }
    }
    fn ordered(&self, order: &[usize]) -> impl Iterator<Item = BodyFact> {
        self.outside
            .iter()
            .chain(order.iter().flat_map(|slot| self.nodes[*slot].iter()))
            .copied()
    }
}
/// The result of a walk of an expression.
#[derive(Clone, Copy)]
struct Walked {
    ty: TypeId,
    uncoerced: TypeId,
    /// A call in the expression left out its last pass (see [`Typing::first_pass`]).
    partial: bool,
    /// The number of replays before the walk. A later replay can change a part, so only its own walks keep the result.
    replays: usize,
}
type Loops = Vec<Option<(Symbol, StmtId)>>;
struct Typing {
    contexts: Vec<TypingContext>,
    /// The labels around each exit and each loop with a label; its replay needs them.
    loops: FxHashMap<usize, Loops>,
    /// The first local of the scope with the name of the key; the replay of its statement needs it.
    duplicates: FxHashMap<LocalId, LocalId>,
    unreachable: FxHashMap<usize, Span>,
    parents: Vec<Few<usize>>,
    local_reads: Vec<Vec<ExprId>>,
    local_of_expr: Vec<Option<LocalId>>,
    record_arguments: Vec<bool>,
    /// The expressions with a block, a `return` or a `try` outside an inner lambda. Their types can depend on the
    /// result type around them.
    exits: Vec<bool>,
    /// The result of the last walk of each expression, until a local that it reads gets another type.
    walked: Vec<Option<Walked>>,
    /// The type that each expression gave its parent, before the parent wrote the type of a join into it.
    results: Vec<Option<TypeId>>,
    /// The own type of each lambda argument that has the type of the parameter now.
    converted: FxHashMap<ExprId, TypeId>,
    /// The expressions that got a second expected type, with their parts, and the statements in them that can read a
    /// parameter with a second type. The parent can need the type for the first one, and the second one can hide that
    /// the type of a part changed, so each of them passes the change on.
    retyped: Vec<bool>,
    /// The walk goes through an expression that got a second expected type.
    retyping: bool,
    /// A local of the lambda around the walk got a second type.
    retyped_local: bool,
    /// The nodes with a part that changed after their last replay.
    below: Vec<bool>,
    /// The expressions whose walk is not at its end.
    walking: Vec<bool>,
    typed_locals: Vec<bool>,
    /// An argument has its first pass, which only finds its type. A call in it leaves out the last pass over its own
    /// arguments, because the argument gets a full walk later.
    first_pass: bool,
    /// Counts the last passes that are left out.
    left_out: usize,
    /// The nodes that wait for a replay, each with its rank.
    pending: std::collections::BinaryHeap<std::cmp::Reverse<(usize, usize)>>,
    queued: Vec<bool>,
    /// The place of each node in the first walk. The parts of a node come before it, so its replay reads only types that
    /// wait for nothing.
    ranks: Vec<usize>,
    /// How often the type of each node changed (see [`Typing::changed`]).
    changes: Vec<u8>,
    leaves: Vec<bool>,
    replay: Option<usize>,
    replays: usize,
    /// A replay walks a part of its node again, because the part gets another expected type.
    again: bool,
    order: Vec<usize>,
    seen: Vec<bool>,
    #[cfg(test)]
    visits: Vec<usize>,
    #[cfg(test)]
    evaluations: usize,
}
impl Typing {
    fn new(body: &Body) -> Self {
        let nodes = body.exprs.len() + body.stmts.len();
        let mut record_arguments = vec![false; body.exprs.len()];
        let mut exits = vec![false; body.exprs.len()];
        for (id, expression) in body.exprs.iter() {
            record_arguments[id.index()] = matches!(expression, Expr::Record(_))
                // The parameters of a lambda get their types first, so its body waits for them.
                || !matches!(expression, Expr::Lambda { .. })
                    && narrow::expression_children(expression)
                        .into_iter()
                        .any(|child| record_arguments[child.index()]);
            exits[id.index()] = match expression {
                Expr::Block(_) | Expr::Return(_) | Expr::Try(_) => true,
                Expr::Lambda { .. } => false,
                _ => (narrow::expression_children(expression).into_iter())
                    .any(|child| exits[child.index()]),
            };
        }
        Self {
            contexts: vec![TypingContext::default(); nodes],
            loops: FxHashMap::default(),
            duplicates: FxHashMap::default(),
            unreachable: FxHashMap::default(),
            parents: Few::lists(nodes),
            local_reads: vec![Vec::new(); body.locals.len()],
            local_of_expr: vec![None; body.exprs.len()],
            record_arguments,
            exits,
            walked: vec![None; body.exprs.len()],
            results: vec![None; body.exprs.len()],
            converted: FxHashMap::default(),
            retyped: vec![false; nodes],
            retyping: false,
            retyped_local: false,
            below: vec![false; nodes],
            walking: vec![false; body.exprs.len()],
            typed_locals: vec![false; body.locals.len()],
            first_pass: false,
            left_out: 0,
            pending: std::collections::BinaryHeap::new(),
            queued: vec![false; nodes],
            ranks: vec![usize::MAX; nodes],
            changes: vec![0; nodes],
            leaves: vec![false; body.stmts.len()],
            replay: None,
            replays: 0,
            again: false,
            order: Vec::new(),
            seen: vec![false; nodes],
            #[cfg(test)]
            visits: vec![0; nodes],
            #[cfg(test)]
            evaluations: 0,
        }
    }
    fn finish(&mut self, slot: usize) {
        if !self.seen[slot] {
            self.seen[slot] = true;
            self.ranks[slot] = self.order.len();
            self.order.push(slot);
            if self.queued[slot] {
                // It asked for a replay in its own walk, when it had no rank.
                self.pending
                    .push(std::cmp::Reverse((self.ranks[slot], slot)));
            }
        }
    }
    fn depend(&mut self, parent: Option<usize>, child: usize) {
        if let Some(parent) = parent
            && parent != child
            && !self.parents[child].contains(&parent)
        {
            self.parents[child].push(parent);
        }
    }
    fn enqueue(&mut self, node: usize) {
        if !self.queued[node] {
            self.queued[node] = true;
            self.pending
                .push(std::cmp::Reverse((self.ranks[node], node)));
        }
    }
    /// Two parents, or two steps of one call, can give a node with an error a different type each time. The bound
    /// ends that exchange; the types of a program without an error settle after a few changes.
    fn changed(&mut self, node: usize) {
        const MOST: u8 = 64;
        if self.changes[node] == MOST {
            return;
        }
        self.changes[node] += 1;
        self.tell_parents(node);
    }
    fn tell_parents(&mut self, node: usize) {
        for index in 0..self.parents[node].len() {
            let parent = self.parents[node][index];
            self.below[parent] = true;
            self.enqueue(parent);
        }
    }
    fn read_local(&mut self, local: LocalId, expression: ExprId) {
        let slot = &mut self.local_of_expr[expression.index()];
        if *slot != Some(local) {
            *slot = Some(local);
            self.local_reads[local.index()].push(expression);
        }
    }
    fn tell_reads(&mut self, local: LocalId) {
        for index in 0..self.local_reads[local.index()].len() {
            let read = self.local_reads[local.index()][index].index();
            self.below[read] = true;
            self.enqueue(read);
        }
    }
    fn local_changed(&mut self, local: LocalId) {
        for index in 0..self.local_reads[local.index()].len() {
            self.enqueue(self.local_reads[local.index()][index].index());
        }
    }
    /// The expressions around each read of the local lose the result of their last walk, up to the walk that goes on.
    fn forget_reads(&mut self, local: LocalId) {
        let mut around: Vec<_> = (self.local_reads[local.index()].iter())
            .map(|read| read.index())
            .collect();
        let mut seen = canoa_base::FxHashSet::default();
        while let Some(node) = around.pop() {
            if self.walking.get(node) == Some(&true) || !seen.insert(node) {
                continue;
            }
            if let Some(walked) = self.walked.get_mut(node) {
                *walked = None;
            }
            around.extend(self.parents[node].iter());
        }
    }
}
struct BodyDiagnostics<'a> {
    spans: &'a BodySpans,
    /// The entries of each node that has one, in the order of the text.
    nodes: std::collections::BTreeMap<(u32, usize), Vec<usize>>,
    entries: Vec<Option<Diagnostic>>,
    current: Option<usize>,
    suppressed: bool,
    expr_count: usize,
}
impl<'a> BodyDiagnostics<'a> {
    fn new(body: &Body, spans: &'a BodySpans) -> Self {
        Self {
            spans,
            nodes: Default::default(),
            entries: Vec::new(),
            current: None,
            suppressed: false,
            expr_count: body.exprs.len(),
        }
    }
    fn span(&self, slot: usize) -> Span {
        match TypingNode::from_slot(slot, self.expr_count) {
            TypingNode::Expr(id) => self.spans.exprs[id],
            TypingNode::Stmt(id) => self.spans.stmts[id],
        }
    }
    fn enter(&mut self, node: TypingNode) -> Option<usize> {
        let slot = node.slot(self.expr_count);
        let key = (self.span(slot).start, slot);
        for index in self.nodes.remove(&key).into_iter().flatten() {
            self.entries[index] = None;
        }
        self.current.replace(slot)
    }
    fn push(&mut self, diagnostic: Diagnostic) {
        if self.suppressed {
            return;
        }
        if let Some(slot) = self.current {
            let key = (self.span(slot).start, slot);
            self.nodes.entry(key).or_default().push(self.entries.len());
        }
        self.entries.push(Some(diagnostic));
    }
    fn iter(&self) -> impl Iterator<Item = &Diagnostic> {
        self.entries.iter().filter_map(Option::as_ref)
    }
    /// The last walk of the expression, or of a part of it, reported an error.
    fn has_error(&self, id: ExprId) -> bool {
        let whole = self.spans.exprs[id];
        let error = |&index: &usize| {
            (self.entries[index].as_ref())
                .is_some_and(|entry| entry.severity == canoa_base::Severity::Error)
        };
        self.nodes
            .range((whole.start, 0)..(whole.end, 0))
            .any(|(&(_, slot), entries)| {
                self.span(slot).end <= whole.end && entries.iter().any(error)
            })
    }
    fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }
    fn finish(self) -> Vec<Diagnostic> {
        self.entries.into_iter().flatten().collect()
    }
}

struct BodyCheck<'a, 'b> {
    file: FileId,
    hir: &'a FileHir,
    body: &'a Body,
    spans: &'a BodySpans,
    sigs: &'a Signatures,
    globals: &'a FxHashMap<DefId, TypeId>,
    initializers_no_code: &'a canoa_base::FxHashSet<DefId>,
    table: &'b mut Table,
    out: BodyTypes,
    diagnostics: BodyDiagnostics<'a>,
    typing: Typing,
    partials: FxHashMap<ExprId, Partials>,
    /// The success and the error that a generic call finds for a value of such an operand, before it takes the join.
    partial_own: FxHashMap<ExprId, (Option<TypeId>, Option<TypeId>)>,
    flow: Option<narrow::Flow>,
    control: Option<narrow::Control>,
    unreachable: Vec<Span>,
    scopes: Scopes,
    /// The calls of `Map` and `Set` whose own key type is not `Hashable`.
    own_unhashable: canoa_base::FxHashSet<ExprId>,
    /// The uses of a local above the end of its declaration, each with the local.
    early_names: FxHashMap<ExprId, LocalId>,
    declared: Vec<bool>,
    used: Vec<bool>,
    changed: Vec<bool>,
    inferred_initializers: Vec<Option<ExprId>>,
    local_lambdas: FxHashMap<LocalId, ExprId>,
    accesses: Vec<loops::Accesses>,
    /// Arguments of the prelude parameters declared `@called` (VAL7).
    called: canoa_base::FxHashSet<ExprId>,
    /// The callbacks, and the values that they choose from or wait for, whose result the call leaves open.
    open_results: canoa_base::FxHashSet<ExprId>,
    /// The comparators: the sort of the target calls them, so each is a value.
    comparators: canoa_base::FxHashSet<ExprId>,
    /// The result type that each `return` and `try` of a lambda leaves with.
    lambda_exits: FxHashMap<ExprId, TypeId>,
    /// The lambda whose body is typed now, and the values that each lambda with an
    /// inferred result returns.
    lambda: Option<ExprId>,
    /// The operands of `await` and `spawn`, and the receivers of `.then`, `.catch` and `.finally`.
    waited: FxHashMap<ExprId, ExprId>,
    /// Each `spawn` of a top-level initializer, judged once the lambda values are known (VAL8).
    initializer_spawns: canoa_base::FxHashSet<ExprId>,
    chained: canoa_base::FxHashSet<ExprId>,
    spawned: bool,
    lambda_returns: FxHashMap<ExprId, Vec<(ExprId, bool)>>,
    regex_callees: canoa_base::FxHashSet<ExprId>,
    /// The names of the body in the order of their places, if it has a lambda.
    placed_names: Vec<ExprId>,
    placed_lambdas: Vec<(ExprId, Option<usize>)>,
    plain_stores: canoa_base::FxHashSet<ExprId>,
    /// The operands of `...` where a list is expected.
    spreads: canoa_base::FxHashSet<ExprId>,
    /// The values that could be a spread: the elements of a list and the arguments of a rest parameter.
    parts: canoa_base::FxHashSet<ExprId>,
    discarded: canoa_base::FxHashSet<ExprId>,
    result: TypeId,
    written_result: bool,
    item: Option<ItemId>,
    /// The label of each loop around the node, with its statement.
    loops: Loops,
    reads: Vec<(DefId, Span)>,
    writes: Vec<(DefId, Span)>,
    const_reads: Vec<DefId>,
    calls: Vec<(FnKey, Span)>,
    facts: NodeFacts,
    callee: Option<ExprId>,
    assignment: Option<(ExprId, LocalId)>,
    /// The type that the place of the called expression expects.
    called_for: Option<TypeId>,
    statement_matches: canoa_base::FxHashSet<ExprId>,
    match_patterns: FxHashMap<PatId, matching::Pattern>,
    /// Only for `expected_types`, as the next one.
    expected: Option<&'b mut IdVec<ExprId, Option<TypeId>>>,
    place: Option<Span>,
}
// Preserve initializer-specific diagnostics for each name of a literal tuple.
// A projection of an arbitrary tuple has no source initializer expression.
fn pattern_initializers(body: &Body, pat: PatId, init: ExprId, out: &mut [Option<ExprId>]) {
    match (&body.pats[pat], &body.exprs[init]) {
        (Pat::Bind(local), _) => out[local.index()] = Some(init),
        (Pat::Tuple(parts), Expr::Array(values)) if parts.len() == values.len() => {
            for (&part, value) in parts.iter().zip(values) {
                if let crate::ArrayPart::Item(value) = value {
                    pattern_initializers(body, part, *value, out);
                }
            }
        }
        _ => {}
    }
}

impl<'a, 'b> BodyCheck<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        file: FileId,
        hir: &'a FileHir,
        body: &'a Body,
        spans: &'a BodySpans,
        sigs: &'a Signatures,
        globals: &'a FxHashMap<DefId, TypeId>,
        initializers_no_code: &'a canoa_base::FxHashSet<DefId>,
        table: &'b mut Table,
        result: TypeId,
        written_result: bool,
        item: Option<ItemId>,
    ) -> Self {
        let error = table.put(TypeData::Error);
        let n = body.locals.len();
        let mut inferred_initializers = vec![None; n];
        let mut discarded = canoa_base::FxHashSet::default();
        let mut local_lambdas = FxHashMap::default();
        for (_, statement) in body.stmts.iter() {
            if let Stmt::Bind {
                pat,
                mutable: false,
                ty: None,
                init,
            } = statement
                && let Pat::Bind(local) = body.pats[*pat]
                && matches!(body.exprs[*init], Expr::Lambda { .. })
            {
                local_lambdas.insert(local, *init);
            }
            if let Stmt::Drop(expression) = statement {
                discarded.insert(*expression);
            }
            if let Stmt::Bind {
                pat,
                ty: None,
                init,
                ..
            } = statement
            {
                pattern_initializers(body, *pat, *init, &mut inferred_initializers);
            }
        }
        Self {
            file,
            hir,
            body,
            spans,
            sigs,
            globals,
            initializers_no_code,
            table,
            statement_matches: matching::statement_matches(body),
            match_patterns: FxHashMap::default(),
            out: empty_body(body, error),
            diagnostics: BodyDiagnostics::new(body, spans),
            typing: Typing::new(body),
            partials: FxHashMap::default(),
            partial_own: FxHashMap::default(),
            flow: None,
            control: None,
            unreachable: Vec::new(),
            scopes: Scopes::new(),
            own_unhashable: canoa_base::FxHashSet::default(),
            early_names: FxHashMap::default(),
            declared: vec![false; n],
            used: vec![false; n],
            changed: vec![false; n],
            inferred_initializers,
            local_lambdas,
            accesses: Vec::new(),
            called: canoa_base::FxHashSet::default(),
            open_results: canoa_base::FxHashSet::default(),
            comparators: canoa_base::FxHashSet::default(),
            lambda_exits: FxHashMap::default(),
            waited: Default::default(),
            initializer_spawns: Default::default(),
            chained: Default::default(),
            spawned: false,
            lambda: None,
            lambda_returns: FxHashMap::default(),
            regex_callees: regex::call_callees(hir, body, spans),
            placed_names: lambdas::placed_names(body, spans),
            placed_lambdas: lambdas::placed_lambdas(body, spans),
            spreads: Default::default(),
            parts: Default::default(),
            plain_stores: body
                .stmts
                .iter()
                .filter_map(|(_, statement)| match statement {
                    Stmt::Assign {
                        place, op: None, ..
                    } if matches!(body.exprs[*place], Expr::Name(_)) => Some(*place),
                    _ => None,
                })
                .collect(),
            discarded,
            result,
            written_result,
            item,
            loops: Vec::new(),
            reads: Vec::new(),
            writes: Vec::new(),
            const_reads: Vec::new(),
            calls: Vec::new(),
            facts: NodeFacts::new(body.exprs.len() + body.stmts.len()),
            callee: None,
            assignment: None,
            called_for: None,
            expected: None,
            place: None,
        }
    }
    fn settle_types(&mut self) {
        self.settle_nodes();
        self.collect_facts();
    }
    /// Types the nodes that wait, and each node that this changes.
    fn settle_nodes(&mut self) {
        while let Some(std::cmp::Reverse((_, slot))) = self.typing.pending.pop() {
            if !std::mem::take(&mut self.typing.queued[slot]) {
                continue;
            }
            #[cfg(test)]
            {
                self.typing.visits[slot] += 1;
            }
            let node = TypingNode::from_slot(slot, self.body.exprs.len());
            let below = std::mem::take(&mut self.typing.below[slot]);
            let context = self.typing.contexts[slot];
            let previous = self.enter_typing(node);
            let suppressed = self.diagnostics.suppressed;
            self.diagnostics.suppressed = context.suppressed;
            let callee = std::mem::replace(&mut self.callee, context.callee);
            let assignment = std::mem::replace(&mut self.assignment, context.assignment);
            let called_for = std::mem::replace(&mut self.called_for, context.called_for);
            let loops = (self.typing.loops.get(&slot).cloned())
                .map(|loops| std::mem::replace(&mut self.loops, loops));
            self.typing.replay = Some(slot);
            self.typing.replays += 1;
            match node {
                TypingNode::Expr(id) => {
                    let old = (
                        self.out.exprs[id],
                        self.out.uncoerced[id],
                        self.out.chains[id],
                        self.typing.results[slot],
                    );
                    let ty = self.expr_inner(id, context.expected);
                    if context.value {
                        self.value_type(id, ty);
                    }
                    if old
                        != (
                            self.out.exprs[id],
                            self.out.uncoerced[id],
                            self.out.chains[id],
                            self.typing.results[slot],
                        )
                    {
                        self.typing.changed(slot);
                        self.flow_type_changed(id);
                    } else if below && self.typing.retyped[slot] {
                        self.typing.tell_parents(slot);
                    }
                }
                TypingNode::Stmt(id) => {
                    let leaves = self.stmt_inner(id);
                    if leaves != self.typing.leaves[id.index()] {
                        self.typing.leaves[id.index()] = leaves;
                        self.typing.changed(slot);
                    }
                    if below
                        && self.typing.retyped[slot]
                        && let Stmt::Bind { pat, .. } | Stmt::For { pat, .. } = self.body.stmts[id]
                    {
                        let mut pending = vec![pat];
                        while let Some(pat) = pending.pop() {
                            match &self.body.pats[pat] {
                                Pat::Bind(local) => self.typing.tell_reads(*local),
                                Pat::Tuple(parts) => pending.extend(parts),
                                Pat::Record(fields) => {
                                    pending.extend(fields.iter().map(|(_, part)| part));
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            if let TypingNode::Stmt(id) = node
                && context.unreachable_statement
            {
                self.unreachable_statement(id);
            }
            self.typing.replay = None;
            self.diagnostics.current = previous;
            self.diagnostics.suppressed = suppressed;
            self.callee = callee;
            self.assignment = assignment;
            self.called_for = called_for;
            if let Some(loops) = loops {
                self.loops = loops;
            }
        }
    }
    fn unreachable_statement(&mut self, id: StmtId) {
        let slot = TypingNode::Stmt(id).slot(self.body.exprs.len());
        self.diagnostics.suppressed = false;
        let span = (self.typing.unreachable.get(&slot).copied()).unwrap_or(self.spans.stmts[id]);
        let mut diagnostic = diag("unreachable-code", span, "This code is never reached.");
        diagnostic.fixes.push(fix(
            self.file,
            "Remove unreachable code",
            !self.repair_needs(span),
            vec![(span, String::new())],
        ));
        self.diagnostics.push(diagnostic);
    }
    fn collect_facts(&mut self) {
        self.reads.clear();
        self.writes.clear();
        self.const_reads.clear();
        self.calls.clear();
        self.out.cfg.blocks[self.out.cfg.entry].events.clear();
        let facts = std::mem::take(&mut self.facts);
        for fact in facts.ordered(&self.typing.order) {
            match fact {
                BodyFact::Read(def, span) => self.reads.push((def, span)),
                BodyFact::Write(def, span) => self.writes.push((def, span)),
                BodyFact::ConstRead(def) => self.const_reads.push(def),
                BodyFact::Call(key, span) => self.calls.push((key, span)),
                BodyFact::Event(event) => {
                    self.out.cfg.blocks[self.out.cfg.entry].events.push(event)
                }
            }
        }
        self.facts = facts;
    }
    /// The code around the unreachable `span` can need it: `span` holds a form with no meaning, such as a `fn` that
    /// TypeScript lifts, or declares a local that the code around it names, such as a `let` that stands too low.
    fn repair_needs(&self, span: Span) -> bool {
        let inside = |other: Span| span.start <= other.start && other.end <= span.end;
        let unread = (self.body.exprs.iter())
            .any(|(id, expr)| matches!(expr, Expr::Missing) && inside(self.spans.exprs[id]));
        let declared: canoa_base::FxHashSet<_> = (self.body.locals.iter())
            .filter(|(id, local)| {
                matches!(local.kind, crate::LocalKind::Const | crate::LocalKind::Let)
                    && inside(self.spans.locals[*id])
            })
            .map(|(_, local)| local.name)
            .collect();
        unread
            || !declared.is_empty()
                && self.body.exprs.iter().any(|(id, expr)| {
                    matches!(expr, Expr::Name(name) if declared.contains(name))
                        && !inside(self.spans.exprs[id])
                })
    }
    fn enter_typing(&mut self, node: TypingNode) -> Option<usize> {
        let slot = node.slot(self.body.exprs.len());
        self.facts.clear(slot);
        self.diagnostics.enter(node)
    }
    fn function_name(&self) -> &str {
        self.item
            .map(|i| self.hir.names.name(self.hir.items[i].name))
            .unwrap_or("function")
    }
    fn error(&mut self, name: &str, span: Span, message: impl Into<String>) {
        self.diagnostics.push(diag(name, span, message));
    }
    fn name(&self, s: Symbol) -> &str {
        self.hir.names.name(s)
    }
    fn payload_needs_narrowing(word: &str, variant: &str, place: &str) -> String {
        format!(
            "`{word}` is a field of `.{variant}`, and `{place}` can be another variant. Test it first: `if ({place} is .{variant}) {{ ... }}`, or use `match`."
        )
    }
    fn text(&self, id: ExprId) -> String {
        match &self.body.exprs[id] {
            Expr::Name(s) => self.name(*s).into(),
            Expr::Lit(Lit::Int(s) | Lit::Float(s)) => s.to_string(),
            Expr::Lit(Lit::Bool(v)) => v.to_string(),
            Expr::Lit(Lit::Str(_) | Lit::Char(_))
                if self.source(self.spans.exprs[id]).len() <= 40 =>
            {
                self.source(self.spans.exprs[id]).into()
            }
            Expr::Member { receiver, name, .. } => {
                format!("{}.{}", self.text(*receiver), self.name(*name))
            }
            _ => "this expression".into(),
        }
    }
    /// The text as written, for a fix.
    fn source(&self, span: Span) -> &str {
        &self.hir.text[span.start as usize..span.end as usize]
    }
    /// The receiver of a member as written, with its parentheses.
    fn receiver_source(&self, member: ExprId) -> &str {
        let text = self.source(self.spans.exprs[member]);
        let end = text.rfind('.').unwrap_or(text.len());
        text[..end].trim_end()
    }
    fn read_fact(&mut self, (def, span): (DefId, Span)) {
        self.facts
            .push(self.diagnostics.current, BodyFact::Read(def, span));
    }
    fn write_fact(&mut self, (def, span): (DefId, Span)) {
        self.facts
            .push(self.diagnostics.current, BodyFact::Write(def, span));
    }
    fn const_read_fact(&mut self, def: DefId) {
        self.facts
            .push(self.diagnostics.current, BodyFact::ConstRead(def));
    }
    fn call_fact(&mut self, (key, span): (FnKey, Span)) {
        self.facts
            .push(self.diagnostics.current, BodyFact::Call(key, span));
    }
    fn event(&mut self, id: ExprId, kind: EventKind) {
        self.facts.push(
            self.diagnostics.current,
            BodyFact::Event(Event { expr: id, kind }),
        );
    }
    fn value(&mut self, id: ExprId, expected: Option<TypeId>) -> TypeId {
        let first_value_use = !self.typing.contexts[id.index()].value;
        self.typing.contexts[id.index()].value = true;
        if self.typing.replay.is_some() {
            if first_value_use {
                self.typing.enqueue(id.index());
            }
            return self.expr(id, expected);
        }
        let previous = self.diagnostics.current;
        let ty = self.expr(id, expected);
        self.diagnostics.current = Some(id.index());
        let ty = self.value_type(id, ty);
        self.diagnostics.current = previous;
        ty
    }
    fn value_type(&mut self, id: ExprId, ty: TypeId) -> TypeId {
        if matches!(self.table.values[ty], TypeData::Void) {
            self.error(
                "void-value",
                self.spans.exprs[id],
                "This expression returns no value.",
            );
            let error = self.table.put(TypeData::Error);
            self.out.exprs[id] = error;
            error
        } else {
            ty
        }
    }

    fn expr(&mut self, id: ExprId, expected: Option<TypeId>) -> TypeId {
        let slot = id.index();
        self.typing.depend(self.diagnostics.current, slot);
        if let Some(replay) = self.typing.replay {
            let left_out = (self.typing.walked[slot])
                .is_some_and(|walked| walked.partial && walked.replays == self.typing.replays);
            if self.typing.contexts[slot].expected != expected
                || left_out && !self.typing.first_pass
            {
                // The type for this expected type is not known, and the parent can need it now: a generic call infers
                // from it, and then checks the same argument against another type.
                self.typing.replay = None;
                self.typing.again = true;
                let ty = self.expr(id, expected);
                self.typing.again = false;
                self.typing.replay = Some(replay);
                if !self.typing.contexts[slot].value {
                    return ty;
                }
                let previous = self.diagnostics.current.replace(slot);
                let ty = self.value_type(id, ty);
                self.diagnostics.current = previous;
                return ty;
            }
            // A join writes its result into its parts. A later round joins their own types again: one of them can be
            // narrowed by now.
            let own = match expected {
                None => Some(self.out.uncoerced[id]),
                Some(_) => self.typing.results[slot],
            };
            return own
                .filter(|&own| !matches!(self.table.values[own], TypeData::Void))
                .unwrap_or(self.out.exprs[id]);
        }
        let again = self.typing.again;
        let context = &mut self.typing.contexts[slot];
        let before = *context;
        let retyping =
            self.typing.retyping || before.expected != expected && self.typing.seen[slot];
        self.typing.retyped[slot] |= retyping;
        context.expected = expected;
        context.callee = self.callee;
        context.assignment = self.assignment;
        // Only the callee itself reads it, not the parts of a callee.
        context.called_for = self.called_for.filter(|_| self.callee == Some(id));
        if !again {
            context.suppressed = self.diagnostics.suppressed;
        }
        // A call types an argument again when it knows more. A part of it that gets nothing new keeps its types: without
        // this, each level of nested calls doubles the work.
        if *context == before
            && context.partial_result.is_none()
            && !self.typing.exits[slot]
            && let Some(Walked {
                ty,
                uncoerced,
                partial,
                replays,
            }) = self.typing.walked[slot]
            && replays == self.typing.replays
            && (!partial || self.typing.first_pass)
            && !matches!(self.table.values[ty], TypeData::Void)
        {
            self.typing.left_out += usize::from(partial);
            self.out.exprs[id] = ty;
            self.out.uncoerced[id] = uncoerced;
            self.typing.results[slot] = Some(ty);
            return ty;
        }
        if !again && matches!(self.body.exprs[id], Expr::Break(_) | Expr::Continue(_)) {
            self.typing.loops.insert(slot, self.loops.clone());
        }
        let old = (self.out.exprs[id], self.out.uncoerced[id]);
        let outer = self.enter_again(slot);
        let previous = self.enter_typing(TypingNode::Expr(id));
        let left_out = self.typing.left_out;
        let outer_retyping = std::mem::replace(&mut self.typing.retyping, retyping);
        self.typing.walking[slot] = true;
        let ty = self.expr_inner(id, expected);
        self.typing.walking[slot] = false;
        self.typing.retyping = outer_retyping;
        self.typing.walked[slot] = Some(Walked {
            ty,
            uncoerced: self.out.uncoerced[id],
            // Outside a first pass, a full walk of each argument follows its first one.
            partial: self.typing.first_pass && self.typing.left_out != left_out,
            replays: self.typing.replays,
        });
        self.typing.finish(slot);
        self.diagnostics.current = previous;
        self.leave_again(outer);
        if again && old != (self.out.exprs[id], self.out.uncoerced[id]) {
            self.flow_type_changed(id);
        }
        ty
    }
    /// A node of a walk in a replay stands in the loops, and in the unreachable code, of its first walk.
    fn enter_again(&mut self, slot: usize) -> Option<(bool, Option<Loops>)> {
        self.typing.again.then(|| {
            let suppressed = self.typing.contexts[slot].suppressed;
            let loops = self.typing.loops.get(&slot).cloned();
            (
                std::mem::replace(&mut self.diagnostics.suppressed, suppressed),
                loops.map(|loops| std::mem::replace(&mut self.loops, loops)),
            )
        })
    }
    fn leave_again(&mut self, outer: Option<(bool, Option<Loops>)>) {
        if let Some((suppressed, loops)) = outer {
            self.diagnostics.suppressed = suppressed;
            if let Some(loops) = loops {
                self.loops = loops;
            }
        }
    }
    fn expr_inner(&mut self, id: ExprId, expected: Option<TypeId>) -> TypeId {
        #[cfg(test)]
        {
            self.typing.evaluations += 1;
        }
        let span = self.spans.exprs[id];
        self.out.chains[id] = None;
        let expr = self.body.exprs[id].clone();
        let taken::Context {
            expected,
            wanted,
            made,
        } = self.context(id, expected);
        if self.expected.is_some() {
            let wanted = expected.or_else(|| self.partial_result_type(id));
            if let Some(types) = &mut self.expected {
                types[id] = wanted;
            }
        }
        // A choice of functions has its own type; the call drops the arguments that it does not take.
        let chosen = self.chosen_callback(id);
        if chosen {
            for choice in self.choices(id) {
                if !self.choices(choice).is_empty() {
                    self.called.insert(choice);
                }
            }
        }
        let expected = expected.filter(|_| !chosen);
        // A foreign place gives its type only to the literals that TypeScript types.
        let expected = expected.filter(|ty| {
            !self.is_foreign(*ty)
                || matches!(
                    expr,
                    Expr::Record(_)
                        | Expr::Array(_)
                        | Expr::Lambda { .. }
                        | Expr::Cond { .. }
                        | Expr::Lit(Lit::Null)
                )
        });
        if let Some(partial) = self.typing.contexts[id.index()].partial_result {
            match &expr {
                Expr::Cond {
                    then, otherwise, ..
                } => {
                    self.expect_partial_result(*then, partial);
                    self.expect_partial_result(*otherwise, partial);
                }
                Expr::Match { arms, .. } => {
                    for arm in arms {
                        self.expect_partial_result(arm.body, partial);
                    }
                }
                Expr::Binary(BinOp::Coalesce, left, right) => {
                    self.expect_partial_result(*left, partial);
                    self.expect_partial_result(*right, partial);
                }
                _ => {}
            }
        }
        let ty = match expr {
            Expr::Missing => self.table.put(TypeData::Error),
            Expr::Await(operand) => self.await_type(id, operand, expected),
            Expr::Spawn(operand) => self.spawn_type(id, operand, expected),
            Expr::Try(value) => {
                let outer = self.enter_exit(id);
                let ty = self.try_result(id, value);
                self.result = outer;
                ty
            }
            Expr::Lit(lit) => self.literal(lit, id, expected),
            Expr::Name(name) => self.lookup(name, id, expected),
            Expr::Variant(name) => self.contextual_variant(name, id, expected),
            Expr::Record(parts) if self.foreign_place(expected) => self.foreign_object(id, &parts),
            Expr::Array(parts) if self.foreign_place(expected) => self.foreign_array(&parts),
            Expr::New {
                class,
                type_args,
                args,
            } => self.new_type(id, class, &args, &type_args),
            Expr::As { value, ty } => self.as_type(id, value, ty),
            Expr::Record(parts) => match self.entry_enum(expected) {
                Some((list, def)) => self.entries(&parts, id, list, def),
                None => self.record(parts, id, expected),
            },
            Expr::Array(parts) => self.collection_literal(parts, id, expected),
            Expr::Lambda {
                params,
                param_types,
                result,
                body,
                is_async,
            } => self.lambda_type(id, &params, &param_types, result, body, is_async, expected),
            Expr::Index {
                receiver,
                index,
                optional,
            } => self.collection_index(receiver, index, id, optional),
            Expr::Template(parts) => {
                for part in parts {
                    if let TemplatePart::Value(value) = part {
                        let ty = self.typed(value, None);
                        self.require_display(value, ty);
                    }
                }
                self.table.put(TypeData::String)
            }
            Expr::Unary(op, value) => self.unary(op, value, span, expected),
            Expr::Binary(BinOp::And, left, right)
                if let Some(wanted) = wanted.filter(|&ty| {
                    // In a `bool?` the result of `&&` is what the program wants.
                    let inner = self.nonoptional(ty);
                    self.takes_null(ty) && !matches!(self.table.values[inner], TypeData::Bool)
                }) =>
            {
                self.value_or_nothing(id, (left, right), wanted)
            }
            Expr::Binary(op, left, right) => self.binary(op, left, right, id, expected),
            Expr::Force(value) => {
                let ty = self.value(value, None);
                let ty = self.chain_input(id, value, ty, false);
                if self.optional_parameter(ty) {
                    self.error("optional-of-type-parameter", span, "This type parameter may be optional; write its optional form in the function signature before using `!`.");
                    self.table.put(TypeData::Error)
                } else {
                    match self.table.values[ty] {
                        TypeData::Optional(inner) => inner,
                        TypeData::Error | TypeData::Never | TypeData::Foreign => ty,
                        _ => {
                            self.error(
                                "redundant-null-check",
                                span,
                                "This value is never `null`; remove `!`.",
                            );
                            ty
                        }
                    }
                }
            }
            Expr::Cond {
                cond,
                then,
                otherwise,
            } => {
                let t = self.value(cond, None);
                self.bool(cond, t);
                self.branches(then, otherwise, id, expected)
            }
            Expr::Member {
                receiver,
                name,
                optional,
            } => self.member(receiver, name, id, optional, expected),
            Expr::Call {
                callee,
                args,
                type_args,
                optional,
            } => {
                if !optional && self.array_filled(callee).is_some() {
                    self.filled_call(callee, args, &type_args, id, expected)
                } else {
                    self.call(callee, args, &type_args, id, optional, expected)
                }
            }
            Expr::Range { from, to, .. } => {
                let int = self.table.put(TypeData::Int);
                self.value(from, Some(int));
                self.value(to, Some(int));
                self.table.put(TypeData::Range)
            }
            Expr::Return(value) if self.inferred_return(id, value) => {
                self.table.put(TypeData::Never)
            }
            Expr::Return(value) => {
                let outer = self.enter_exit(id);
                let name = self.function_name().to_owned();
                let target = self.shown(self.result);
                match value {
                    Some(e) => {
                        let t = self.value(
                            e,
                            (!matches!(
                                self.table.values[self.result],
                                TypeData::Void | TypeData::Never
                            ))
                            .then_some(self.result),
                        );
                        if matches!(self.table.values[self.result], TypeData::Never) {
                            self.error(
                                "return-in-never",
                                span,
                                format!("`{name}` has the result type `never` and never returns."),
                            );
                        } else if matches!(self.table.values[self.result], TypeData::Void)
                            && !matches!(self.table.values[t], TypeData::Error | TypeData::Never)
                        {
                            if !self.written_result {
                                let inferred = self.shown(t);
                                self.error("missing-result-type",span,format!("`{name}` returns a value. Write its result type: `fn {name}(...): {inferred}`."));
                            } else {
                                self.error(
                                    "return-value-in-void",
                                    span,
                                    format!("`{name}` returns no value."),
                                );
                            }
                        }
                    }
                    None => {
                        if matches!(self.table.values[self.result], TypeData::Never) {
                            self.error(
                                "return-in-never",
                                span,
                                format!("`{name}` has the result type `never` and never returns."),
                            );
                        } else if !matches!(
                            self.table.values[self.result],
                            TypeData::Void | TypeData::Error
                        ) {
                            self.error(
                                "missing-return-value",
                                span,
                                format!(
                                    "`{name}` returns a `{target}`, so `return` needs a value."
                                ),
                            );
                        }
                    }
                }
                self.result = outer;
                self.table.put(TypeData::Never)
            }
            Expr::Break(label) | Expr::Continue(label) => {
                if self.loops.is_empty() {
                    self.error(
                        "break-outside-loop",
                        span,
                        "A `break` or `continue` stands inside a loop.",
                    );
                } else if let Some(label) = label
                    && !self.loops.iter().flatten().any(|&(name, _)| name == label)
                {
                    self.error(
                        "unknown-label",
                        span,
                        format!("Cannot find the loop label `{}`.", self.name(label)),
                    );
                }
                self.table.put(TypeData::Never)
            }
            Expr::Is { value, variant } => {
                self.out.variant_tests.remove(&id);
                let ty = self.typed(value, None);
                let base = if let TypeData::Optional(inner) = self.table.values[ty] {
                    inner
                } else {
                    ty
                };
                if let TypeData::Named(def, _) = self.table.values[base]
                    && let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind
                {
                    if let Some(index) = variants
                        .iter()
                        .position(|item| item.name.as_ref() == self.name(variant))
                    {
                        self.out.variant_tests.insert(id, index as u32);
                    } else {
                        self.error(
                            "unknown-variant",
                            span,
                            format!("This enum has no variant `{}`.", self.name(variant)),
                        );
                    }
                } else if !matches!(self.table.values[base], TypeData::Error) {
                    self.error(
                        "pattern-type",
                        span,
                        "`is` tests an enum or an optional enum.",
                    );
                }
                self.table.put(TypeData::Bool)
            }
            Expr::Match { on, arms } => self.match_type(id, on, &arms, expected),
            Expr::Block(stmts) => {
                if self.typing.replay.is_some() {
                    self.out.exprs[id]
                } else {
                    self.block(&stmts, false)
                }
            }
        };
        // Whoever gets a function as a value can call it.
        if self.callee != Some(id)
            && let Some(Res::Def(def)) = self.out.res[id]
            && self.function_value_name(id)
        {
            self.call_fact((FnKey::Def(def), span));
        }
        let ty = if matches!(self.table.values[ty], TypeData::Fn { .. })
            && self.callee != Some(id)
            && match self.out.res[id] {
                Some(Res::Def(def)) => {
                    matches!(self.sigs.defs[&def].kind, DefKind::Fn { .. })
                }
                Some(Res::EnumFrom(_)) => true,
                _ => false,
            }
            && !self.function_value_name(id)
            && !self.body.adapters.contains_key(&id)
        {
            self.not_a_value(id, span, expected);
            self.table.put(TypeData::Error)
        } else {
            ty
        };
        let ty = if let Some(chain) = &mut self.out.chains[id] {
            chain.inner = ty;
            if chain.nullable && !matches!(self.table.values[ty], TypeData::Void) {
                self.table.optional(ty)
            } else {
                ty
            }
        } else {
            ty
        };
        let ty = if self.typing.contexts[id.index()].value
            && !self.discarded.contains(&id)
            && let TypeData::Optional(inner) = self.table.values[ty]
            && self.optional_parameter(inner)
        {
            self.error("optional-of-type-parameter", span, "This result is optional while its type parameter may already be optional. Discard the result, or write its optional form in the function signature.");
            self.table.put(TypeData::Error)
        } else {
            ty
        };
        // A callback of TypeScript code takes and gives foreign values.
        let callback =
            matches!(self.body.exprs[id], Expr::Lambda { .. }) && self.foreign_place(wanted);
        let ty = if !callback && self.foreign_inside(ty) {
            self.error(
                "foreign-needs-type",
                span,
                "This value would hold a TypeScript value with no Canoa type. Give that value a Canoa type first.",
            );
            self.table.put(TypeData::Error)
        } else {
            ty
        };
        let ty = self.narrowed_type(id, ty);
        let ty = self.chosen_result(id, ty);
        self.observe_partial_result(id, ty);
        self.out.uncoerced[id] = ty;
        let result = if matches!(self.table.values[ty], TypeData::Void) {
            ty
        } else if let Some(want) = wanted {
            self.coerce(id, ty, want)
        } else {
            ty
        };
        let result = match made {
            Some(made) if !matches!(self.table.values[result], TypeData::Error) => made,
            _ => result,
        };
        self.out.exprs[id] = result;
        self.typing.results[id.index()] = Some(result);
        result
    }
    /// The error of a function that stands where a value is, and cannot be one.
    fn not_a_value(&mut self, id: ExprId, span: Span, expected: Option<TypeId>) {
        if self.out.res[id].is_some_and(|res| matches!(res, Res::Def(def) if matches!(&self.sigs.defs[&def].kind, DefKind::Fn { type_params, intrinsic: None, .. } if !type_params.is_empty()))) && expected.is_none() {
            self.generic_value(id);
        } else if matches!(self.body.exprs[id], Expr::Member { .. }) {
            let name = match self.body.exprs[id] {
                Expr::Member { name, .. } => self.name(name).to_owned(),
                _ => unreachable!(),
            };
            let mut d = diag(
                "method-without-call",
                span,
                format!("`{name}` is a method. Call it, or write a lambda: `(x) => x.{name}()`."),
            );
            if let Expr::Member { receiver, .. } = self.body.exprs[id]
                && let Some(DefKind::Fn { params, .. }) = self
                    .out
                    .res[id]
                    .and_then(|res| match res {
                        Res::Def(def) => Some(&self.sigs.defs[&def].kind),
                        _ => None,
                    })
                && params.is_empty()
                && matches!(self.body.exprs[receiver], Expr::Name(_))
            {
                let q = self.text(receiver);
                let fix_text = format!("(x) => x.{name}()");
                let _ = q;
                d.fixes.push(fix(self.file, "Write a lambda", false, vec![(span, fix_text)]));
            }
            if !self.hir.cut_short(span) {
                self.diagnostics.push(d);
            }
        } else if let Some(Res::Def(def)) = self.out.res[id]
            && let DefKind::Fn { params, .. } = &self.sigs.defs[&def].kind
            && params
                .iter()
                .any(|param| param.written == crate::Written::Mut)
        {
            let name = &self.sigs.defs[&def].name;
            self.error(
                "amp-function-value",
                span,
                format!("`{name}` has an `&` parameter and cannot be used as a value."),
            );
        } else {
            self.generic_value(id);
        }
    }
    fn unary(&mut self, op: UnOp, value: ExprId, span: Span, expected: Option<TypeId>) -> TypeId {
        let number = expected.filter(|t| self.is_number(*t));
        let t = if op == UnOp::Not {
            self.value(value, number)
        } else {
            self.typed(value, number)
        };
        match op {
            UnOp::Not => {
                self.bool(value, t);
                self.table.put(TypeData::Bool)
            }
            UnOp::Neg
                if self.is_number(t)
                    || matches!(self.table.values[t], TypeData::Error | TypeData::Never) =>
            {
                t
            }
            UnOp::BitNot
                if self.is_fixed_whole(t)
                    || matches!(self.table.values[t], TypeData::Error | TypeData::Never) =>
            {
                t
            }
            UnOp::Neg | UnOp::BitNot if matches!(self.table.values[t], TypeData::Optional(_)) => {
                self.error(
                    "optional-operand",
                    span,
                    format!(
                        "`{}` can be `null`. Test it first, or write `{} ?? 0`.",
                        self.text(value),
                        self.text(value)
                    ),
                );
                self.table.put(TypeData::Error)
            }
            _ => {
                self.error(
                    if op == UnOp::BitNot {
                        "bit-operator-types"
                    } else {
                        "operator-types"
                    },
                    span,
                    if op == UnOp::BitNot {
                        format!(
                            "`~` takes one whole-number type, `i8` to `u64`, and found `{}`.",
                            self.shown(t)
                        )
                    } else {
                        format!("`-` takes a number, and found `{}`.", self.shown(t))
                    },
                );
                self.table.put(TypeData::Error)
            }
        }
    }
    /// The values that a choice gives.
    fn choices(&self, id: ExprId) -> Vec<ExprId> {
        match &self.body.exprs[id] {
            Expr::Cond {
                then, otherwise, ..
            } => vec![*then, *otherwise],
            Expr::Match { arms, .. } => arms.iter().map(|arm| arm.body).collect(),
            Expr::Binary(BinOp::Coalesce, left, right) => vec![*left, *right],
            _ => Vec::new(),
        }
    }
    /// A `@called` argument that chooses between functions, none of them a lambda or a call that takes one.
    fn chosen_callback(&self, id: ExprId) -> bool {
        let choices = self.choices(id);
        self.called.contains(&id)
            && !choices.is_empty()
            && !choices.iter().any(|&id| {
                let lambda = |id| matches!(self.body.exprs[id], Expr::Lambda { .. });
                lambda(id)
                    || matches!(&self.body.exprs[id], Expr::Call { args, .. } if args.iter().any(|arg| lambda(arg_expr(arg))))
                    || self.joins_context(id)
            })
    }
    /// The join of two choices. Where the call leaves the result of the function open, `chosen_result` compares the
    /// results: a second walk finds it known in one choice and still open in the other. The choices of a `@called`
    /// argument have no expected type (`chosen_callback`): the longer function type takes the shorter one.
    fn joined_choices(
        &mut self,
        id: ExprId,
        a: TypeId,
        b: TypeId,
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        if expected.is_none() && self.called.contains(&id) {
            for (short, long) in [(a, b), (b, a)] {
                if self.shorter_function_value(short, long) {
                    return Some(long);
                }
            }
        }
        let kind = |ty: TypeId| &self.table.values[ty];
        let open = expected.filter(|&ty| {
            matches!(kind(ty), TypeData::Fn { result, .. } if matches!(kind(*result), TypeData::Error))
                && [a, b].iter().any(|&ty| matches!(kind(ty), TypeData::Fn { .. }))
                && [a, b].iter().all(|&ty| matches!(kind(ty), TypeData::Fn { .. } | TypeData::Never))
        });
        open.or_else(|| self.table.join(a, b))
    }
    /// The lambdas of a choice give the result that the function type of the call leaves open.
    fn chosen_result(&mut self, id: ExprId, ty: TypeId) -> TypeId {
        let TypeData::Fn {
            params,
            result,
            is_async,
        } = self.table.values[ty].clone()
        else {
            return ty;
        };
        let choices = self.choices(id);
        let failed = |this: &Self, ty: TypeId| matches!(this.table.values[ty], TypeData::Error);
        if choices.is_empty()
            || !failed(self, result)
            || params.iter().any(|&param| failed(self, param))
        {
            return ty;
        }
        let mut found = None;
        for &choice in &choices {
            let TypeData::Fn { result, .. } = self.table.values[self.out.uncoerced[choice]] else {
                continue;
            };
            if failed(self, result) || failed(self, self.out.uncoerced[choice]) {
                return self.table.put(TypeData::Error);
            }
            let first = *found.get_or_insert(result);
            if first != result {
                self.error(
                    "branch-types",
                    self.spans.exprs[id],
                    format!(
                        "The functions give `{}` and `{}`.",
                        self.shown(first),
                        self.shown(result)
                    ),
                );
                return self.table.put(TypeData::Error);
            }
        }
        let Some(result) = found else {
            return self.table.put(TypeData::Error);
        };
        let ty = self.table.put(TypeData::Fn {
            params,
            result,
            is_async,
        });
        for choice in choices {
            if matches!(
                self.table.values[self.out.uncoerced[choice]],
                TypeData::Fn { .. }
            ) {
                self.out.exprs[choice] = ty;
            }
        }
        ty
    }
    /// A function value that takes only the leading parameters of the expected function type, or of the one in the
    /// expected optional type (types 5.1, rule 3, and rule 2 after it); the call passes just those.
    fn shorter_function_value(&self, ty: TypeId, want: TypeId) -> bool {
        let want = match self.table.values[want] {
            TypeData::Optional(inner) => inner,
            _ => want,
        };
        let (
            TypeData::Fn {
                params,
                result,
                is_async,
            },
            TypeData::Fn {
                params: wanted,
                result: wanted_result,
                is_async: wanted_async,
            },
        ) = (&self.table.values[ty], &self.table.values[want])
        else {
            return false;
        };
        is_async == wanted_async
            && params.len() < wanted.len()
            && params
                .iter()
                .zip(wanted.iter())
                .all(|(own, want)| own == want)
            && (result == wanted_result
                || matches!(self.table.values[*wanted_result], TypeData::Error))
    }
    /// A function value that fits an expected function type whose result is still open.
    fn leaves_result_open(&self, ty: TypeId, want: TypeId) -> bool {
        let kind = |ty: TypeId| &self.table.values[ty];
        let (
            TypeData::Fn {
                params, is_async, ..
            },
            TypeData::Fn {
                params: wanted,
                result,
                is_async: wanted_async,
            },
        ) = (kind(ty), kind(want))
        else {
            return false;
        };
        matches!(kind(*result), TypeData::Error)
            && is_async == wanted_async
            && wanted.starts_with(params)
    }
    fn coerce(&mut self, id: ExprId, ty: TypeId, want: TypeId) -> TypeId {
        if let Some(found) = self.foreign_coercion(id, ty, want) {
            return found;
        }
        if let Some(found) = self.taken_value(id, ty, want) {
            return found;
        }
        self.convert(id, ty, want)
    }
    /// The conversions of a Canoa value but the one to an enum, which never follows itself (types 5.1).
    fn convert(&mut self, id: ExprId, ty: TypeId, want: TypeId) -> TypeId {
        let span = self.spans.exprs[id];
        if !self.table.fits(ty, want) && !self.shorter_function_value(ty, want) {
            // The result of a callback can be open until the callback itself gives it.
            let mut open = None;
            if let (
                TypeData::Fn {
                    params: own,
                    is_async,
                    ..
                },
                TypeData::Fn {
                    params,
                    result,
                    is_async: wanted_async,
                },
            ) = (&self.table.values[ty], &self.table.values[want])
            {
                let failed = |ty: &TypeId| matches!(self.table.values[*ty], TypeData::Error);
                // A failed inference has its own error.
                if params.iter().any(failed)
                    || failed(result) && is_async == wanted_async && params == own
                {
                    return self.table.put(TypeData::Error);
                }
                if failed(result) {
                    open = Some(params.clone());
                }
            }
            if self.char_string_mismatch(id, ty, want)
                || self.array_is_tuple(id, ty, want)
                || self.async_mismatch(id, ty, want)
            {
                return self.table.put(TypeData::Error);
            }
            if let Some(params) = open {
                let params: Vec<_> = params.iter().map(|&ty| self.shown(ty)).collect();
                self.error(
                    "type-mismatch",
                    span,
                    format!(
                        "Expected a function that takes `({})`, found `{}`.",
                        params.join(", "),
                        self.shown(ty)
                    ),
                );
                return self.table.put(TypeData::Error);
            }
            if matches!(self.table.values[want], TypeData::Int)
                && matches!(self.table.values[ty], TypeData::Float)
                && matches!(self.body.exprs[id], Expr::Binary(BinOp::Div, _, _))
            {
                self.error("division-gives-float",span,"`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down).");
            } else if matches!(self.table.values[want], TypeData::Int)
                && matches!(self.table.values[ty], TypeData::Float)
                && self.assignment.is_some_and(|(value, _)| value == id)
            {
                self.start_as_float(span);
            } else if self.fixed_width_mismatch(id, ty, want) || self.float_comparator(ty, want) {
            } else if !self.raw_enum_mismatch(id, ty, want) && !self.record_mismatch(id, ty, want) {
                self.error(
                    "type-mismatch",
                    span,
                    format!(
                        "Expected `{}`, found `{}`.",
                        self.shown(want),
                        self.shown(ty)
                    ),
                );
            }
            self.table.put(TypeData::Error)
        } else if matches!(self.table.values[ty], TypeData::Never | TypeData::Error) {
            ty
        } else {
            want
        }
    }
    /// The parser or the lexer reported an error in this place.
    fn malformed(&self, span: Span) -> bool {
        self.hir.syntax_errors.iter().any(|error| {
            error.start < span.end && span.start < error.end
                || error.start == error.end && span.start <= error.start && error.start < span.end
        })
    }
    fn literal(&mut self, lit: Lit, id: ExprId, expected: Option<TypeId>) -> TypeId {
        let span = self.spans.exprs[id];
        if self.malformed(span) {
            return self.table.put(TypeData::Error);
        }
        match lit {
            Lit::Null => match expected {
                Some(ty)
                    if matches!(
                        self.table.values[ty],
                        TypeData::Optional(_) | TypeData::Error | TypeData::Foreign
                    ) =>
                {
                    ty
                }
                Some(ty) => {
                    self.error(
                        "type-mismatch",
                        span,
                        format!("Expected `{}`, found `null`.", self.shown(ty)),
                    );
                    self.table.put(TypeData::Error)
                }
                None => {
                    self.error("null-no-type", span, "Cannot tell the type of `null`. Write the type: `let name: string? = null`.");
                    self.table.put(TypeData::Error)
                }
            },
            Lit::Char(_) => self.table.put(TypeData::Char),
            Lit::Bool(_) => self.table.put(TypeData::Bool),
            Lit::Str(_) => self.table.put(TypeData::String),
            Lit::Int(text) => self.number_literal(&text, false, id, expected),
            Lit::Float(text) => self.number_literal(&text, true, id, expected),
        }
    }
    /// A number literal takes the expected number type when that type holds it (NUM4).
    fn number_literal(
        &mut self,
        text: &str,
        fraction: bool,
        id: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        let base = expected.map(|ty| match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        });
        let own = if fraction {
            TypeData::Float
        } else {
            TypeData::Int
        };
        let ty = match base.map(|base| &self.table.values[base]) {
            Some(TypeData::Fixed(fixed)) => TypeData::Fixed(*fixed),
            Some(TypeData::Float) => TypeData::Float,
            // A literal with a fraction keeps its own type, whose mismatch names the conversion.
            Some(TypeData::Int) if fraction && whole_value(text).is_some() => TypeData::Int,
            _ => own,
        };
        let range = match &ty {
            TypeData::Fixed(fixed) if fixed.is_whole() => Some(fixed.range()),
            TypeData::Int => Some((-9_007_199_254_740_991, 9_007_199_254_740_991)),
            _ => None,
        };
        let message = if let Some((least, greatest)) = range {
            (!whole_value(text).is_some_and(|value| (least..=greatest).contains(&value))).then(
                || {
                    let name = match &ty {
                        TypeData::Fixed(fixed) => fixed.name(),
                        _ => "int",
                    };
                    format!(
                        "`{text}` does not fit `{name}`, whose range is `{least}..={greatest}`."
                    )
                },
            )
        } else {
            let single = matches!(ty, TypeData::Fixed(_));
            let name = if single { "f32" } else { "float" };
            let exact = if fraction {
                let clean = text.replace('_', "");
                let finite = if single {
                    clean.parse::<f32>().is_ok_and(f32::is_finite)
                } else {
                    clean.parse::<f64>().is_ok_and(f64::is_finite)
                };
                finite.then_some(0.0)
            } else {
                whole_literal_float(text)
                    .filter(|value| !single || f64::from(*value as f32) == *value)
            };
            match exact {
                Some(_) => None,
                None if fraction => Some(format!(
                    "`{text}` does not fit `{name}`, whose range is finite binary{}.",
                    if single { 32 } else { 64 }
                )),
                None => Some(format!("`{text}` is not held exactly by `{name}`.")),
            }
        };
        if let Some(message) = message {
            self.error("literal-out-of-range", self.spans.exprs[id], message);
            return self.table.put(TypeData::Error);
        }
        self.table.put(ty)
    }
    fn used_early(&mut self, name: Symbol, id: ExprId, local: LocalId) -> TypeId {
        let line = self.hir.lines.line(self.spans.locals[local].start) + 1;
        let message = format!(
            "`{}` is used before its declaration on line `{line}`.",
            self.name(name)
        );
        self.error("use-before-declaration", self.spans.exprs[id], message);
        self.table.put(TypeData::Error)
    }
    fn lookup(&mut self, name: Symbol, id: ExprId, expected: Option<TypeId>) -> TypeId {
        if let Some(&local) = self.early_names.get(&id) {
            return self.used_early(name, id, local);
        }
        let local = if self.typing.replay.is_some() || self.typing.again {
            match self.out.res[id] {
                Some(Res::Local(local)) => Some(local),
                _ => None,
            }
        } else {
            self.scopes.get(name)
        };
        if let Some(local) = local {
            self.typing.read_local(local, id);
            self.used[local.index()] = true;
            self.out.res[id] = Some(Res::Local(local));
            self.event(id, EventKind::Read);
            return self.out.locals[local];
        }
        let spelling = self.name(name).to_owned();
        let binding = self
            .sigs
            .scopes
            .get(&self.file)
            .and_then(|s| s.get(spelling.as_str()))
            .and_then(|v| v.first())
            .cloned();
        if spelling == "string" && self.callee == Some(id) && binding.as_ref().is_none_or(|binding| matches!(binding,Binding::Def(def) if def.file.is_declaration() && matches!(self.sigs.defs[def].kind,DefKind::Impl {..}))) {
            let def=self.prelude_member("string","construct").expect("string constructor");
            self.out.res[id]=Some(Res::Def(def));
            let DefKind::Fn {params,result,is_async,..}=&self.sigs.defs[&def].kind else {unreachable!()};
            return self.table.function(params,result,*is_async);
        }
        match binding {
            Some(Binding::Def(def)) => {
                self.out.res[id] = Some(Res::Def(def));
                if self.sigs.prelude_error == Some(def) && self.callee == Some(id) {
                    return self.core_error_constructor(id);
                }
                let mut sig = &self.sigs.defs[&def];
                // `http.Headers(...)`.
                if def.file == crate::HTTP_FILE
                    && self.callee == Some(id)
                    && let Some(construct) = self.user_type_member(def, "construct", false)
                {
                    self.out.res[id] = Some(Res::Def(construct));
                    sig = &self.sigs.defs[&construct];
                }
                match &sig.kind {
                    DefKind::Fn {
                        params,
                        result,
                        is_async,
                        ..
                    } => self.table.function(params, result, *is_async),
                    DefKind::Const(ty) | DefKind::Let(ty) => {
                        self.call_fact((FnKey::Def(def), self.spans.exprs[id]));
                        if matches!(sig.kind, DefKind::Let(_)) {
                            if !self.plain_stores.contains(&id) {
                                self.read_fact((def, self.spans.exprs[id]));
                            }
                        } else {
                            self.const_read_fact(def);
                        }
                        self.globals
                            .get(&def)
                            .copied()
                            .or_else(|| ty.as_ref().map(|t| self.table.ty(t)))
                            .unwrap_or_else(|| self.table.put(TypeData::Error))
                    }
                    _ => {
                        self.error(
                            "type-as-value",
                            self.spans.exprs[id],
                            format!("`{spelling}` is a type, not a value."),
                        );
                        self.table.put(TypeData::Error)
                    }
                }
            }
            Some(Binding::Error) => self.table.put(TypeData::Error),
            None | Some(Binding::Foreign { .. }) if self.foreign_binding(&spelling).is_some() => {
                self.out.res[id] = Some(Res::Foreign);
                self.foreign()
            }
            Some(Binding::Module(file)) => {
                self.out.res[id] = Some(Res::Module(file));
                self.error(
                    "unknown-name",
                    self.spans.exprs[id],
                    format!("`{spelling}` is a module, not a value: write `{spelling}.name`."),
                );
                self.table.put(TypeData::Error)
            }
            binding
                if spelling.contains('.') || matches!(binding, Some(Binding::Foreign { .. })) =>
            {
                self.missing_name(&spelling, self.spans.exprs[id], false, || {
                    unreachable!("a qualified or a foreign name")
                });
                self.table.put(TypeData::Error)
            }
            _ => {
                if let Some((local, _)) = self
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| local.name == name)
                {
                    return self.used_early(name, id, local);
                } else if self.item.is_some_and(|item| {
                    matches!(
                        &self.hir.items[item].kind,
                        ItemKind::Fn { sig, body: fn_body }
                            if !std::ptr::eq(self.body, &self.hir.bodies[*fn_body])
                                && sig.params.iter().any(|p| p.name == Some(name))
                    )
                }) {
                    self.error(
                        "default-names-parameter",
                        self.spans.exprs[id],
                        format!("A default value cannot name the parameter `{spelling}`."),
                    );
                } else {
                    let candidates = self.variant_candidates(&spelling);
                    let mut diagnostic = diag(
                        "unknown-name",
                        self.spans.exprs[id],
                        format!("Cannot find `{spelling}`."),
                    );
                    let expected = expected.or(self.called_for.filter(|_| self.callee == Some(id)));
                    let wanted = expected.and_then(|ty| {
                        let ty = match self.table.values[ty] {
                            TypeData::Optional(inner) => inner,
                            _ => ty,
                        };
                        match self.table.values[ty] {
                            TypeData::Named(def, _) => Some(def),
                            _ => None,
                        }
                    });
                    let contextual = candidates.iter().find(|(_, def)| Some(*def) == wanted);
                    let one = candidates.len() == 1;
                    if let Some((name, _)) = contextual.or(candidates.first().filter(|_| one)) {
                        let contextual = contextual.is_some();
                        let suggestion = if contextual {
                            format!(".{spelling}")
                        } else {
                            format!("{name}.{spelling}")
                        };
                        diagnostic.message =
                            format!("`{spelling}` is a variant of `{name}`: write `{suggestion}`.");
                        diagnostic.fixes.push(fix(
                            self.file,
                            format!("Write `{suggestion}`"),
                            one,
                            vec![(self.spans.exprs[id], suggestion)],
                        ));
                    }
                    self.diagnostics.push(diagnostic);
                }
                self.table.put(TypeData::Error)
            }
        }
    }
    /// The row `ts-int-then-float`: the variable of this assignment starts as a whole number.
    fn start_as_float(&mut self, span: Span) {
        let Some((_, local)) = self.assignment else {
            return;
        };
        let start = self.inferred_initializers[local.index()]
            .filter(|&init| collections::numeric_literal(self.body, init).is_some())
            .map(|init| self.spans.exprs[init]);
        let literal = start.map_or("literal", |start| self.source(start));
        let message = crate::ts_rows::templates("ts-int-then-float")[0]
            .replace("<name>", self.name(self.body.locals[local].name))
            .replace("<literal>", literal);
        let mut diagnostic = diag("start-as-float", span, message);
        if let Some(start) = start {
            let text = format!("{literal}.0");
            let title = format!("Write `{text}`");
            diagnostic
                .fixes
                .push(fix(self.file, title, false, vec![(start, text)]));
        }
        self.diagnostics.push(diagnostic);
    }
    fn record_origin(&self, mut id: ExprId) -> Option<(LocalId, ExprId)> {
        for _ in 0..=self.body.locals.len() {
            let Some(Res::Local(local)) = self.out.res[id] else {
                return None;
            };
            let init = self.inferred_initializers[local.index()]?;
            if matches!(self.body.exprs[init], Expr::Record(_)) {
                return Some((local, init));
            }
            id = init;
        }
        None
    }

    fn raw_enum_def(&self, mut ty: TypeId) -> Option<DefId> {
        if let TypeData::Optional(inner) = self.table.values[ty] {
            ty = inner;
        }
        let TypeData::Named(def, _) = self.table.values[ty] else {
            return None;
        };
        matches!(
            &self.sigs.defs[&def].kind,
            DefKind::Enum { raw: Some(_), .. }
        )
        .then_some(def)
    }

    fn raw_enum_mismatch(&mut self, id: ExprId, got: TypeId, want: TypeId) -> bool {
        let Some(def) = self.raw_enum_def(want) else {
            return false;
        };
        let Expr::Lit(literal @ (Lit::Int(_) | Lit::Str(_))) = &self.body.exprs[id] else {
            return false;
        };
        let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind else {
            unreachable!()
        };
        let matched = variants
            .iter()
            .find(|variant| match (&variant.raw, literal) {
                (Some(Lit::Int(a)), Lit::Int(b)) => integer(a) == integer(b),
                (Some(Lit::Str(a)), Lit::Str(b)) => a == b,
                _ => false,
            });
        let mut diagnostic = diag(
            "literal-for-enum",
            self.spans.exprs[id],
            match matched {
                Some(variant) if matches!(literal, Lit::Str(_)) => {
                    crate::ts_rows::templates("ts-enum-text")[0]
                        .replace("<enum>", &self.sigs.defs[&def].name)
                        .replace("<V>", &variant.name)
                }
                _ => format!(
                    "Expected `{}`, found `{}`. Write a variant or use `{}.from(...)`.",
                    self.shown(want),
                    self.shown(got),
                    self.sigs.defs[&def].name
                ),
            },
        );
        if let Some(variant) = matched {
            diagnostic.fixes.push(fix(
                self.file,
                "Write the variant",
                true,
                vec![(self.spans.exprs[id], format!(".{}", variant.name))],
            ));
        }
        self.diagnostics.push(diagnostic);
        true
    }

    fn array_is_tuple(&mut self, id: ExprId, got: TypeId, want: TypeId) -> bool {
        matches!(self.table.values[want], TypeData::Array(_)) && self.tuple_as_array(id, id, got)
    }

    /// A use as an array of a variable whose array literal became a tuple.
    fn tuple_as_array(&mut self, place: ExprId, id: ExprId, got: TypeId) -> bool {
        let Some(Res::Local(local)) = self.out.res[id] else {
            return false;
        };
        let Some(literal) = self.inferred_initializers[local.index()] else {
            return false;
        };
        if !matches!(self.table.values[got], TypeData::Tuple(_))
            || !matches!(self.body.exprs[literal], Expr::Array(_))
        {
            return false;
        }
        let tuple = self.shown(got);
        let mut diagnostic = diag(
            "array-is-tuple",
            self.spans.exprs[place],
            format!(
                "This literal is the tuple `{tuple}`, because its elements have different types."
            ),
        );
        diagnostic.labels.push(canoa_base::Label {
            file: self.file,
            span: self.spans.exprs[literal],
            message: "The literal is here.".into(),
        });
        self.diagnostics.push(diagnostic);
        true
    }

    /// The fixes of `xs.indexOf(x) == -1` and of its ordered forms (SYN14).
    fn index_of_fixes(
        &self,
        op: BinOp,
        left: ExprId,
        right: ExprId,
        id: ExprId,
    ) -> Vec<canoa_base::Fix> {
        let Expr::Call {
            callee, ref args, ..
        } = self.body.exprs[left]
        else {
            return Vec::new();
        };
        let Expr::Member { receiver, name, .. } = self.body.exprs[callee] else {
            return Vec::new();
        };
        let [Arg::Value(item)] = args[..] else {
            return Vec::new();
        };
        let one = self.literal_int(right) == Some(-1);
        let zero = self.literal_int(right) == Some(0);
        let found = match op {
            BinOp::Eq if one => false,
            BinOp::Ne | BinOp::Gt if one => true,
            BinOp::Ge if zero => true,
            BinOp::Lt if zero => false,
            _ => return Vec::new(),
        };
        if !matches!(self.name(name), "indexOf" | "lastIndexOf")
            || !matches!(
                self.table.values[self.out.exprs[receiver]],
                TypeData::Array(_) | TypeData::String
            )
        {
            return Vec::new();
        }
        let tail = Span::new(self.spans.exprs[left].end, self.spans.exprs[id].end);
        let (compare, not) = if found {
            ("!= null", "")
        } else {
            ("== null", "!")
        };
        let includes = format!(
            "{not}{}.includes({})",
            self.receiver_source(callee),
            self.source(self.spans.exprs[item])
        );
        vec![
            fix(
                self.file,
                format!("Write `{compare}`"),
                true,
                vec![(tail, format!(" {compare}"))],
            ),
            fix(
                self.file,
                format!("Write `{includes}`"),
                false,
                vec![(self.spans.exprs[id], includes)],
            ),
        ]
    }

    /// The row `ts-sort-float`: a comparator of `sort` that gives a `float`.
    fn float_comparator(&mut self, ty: TypeId, want: TypeId) -> bool {
        let Some(lambda) = self
            .lambda
            .filter(|lambda| self.comparators.contains(lambda))
        else {
            return false;
        };
        if !matches!(self.table.values[ty], TypeData::Float)
            || !matches!(self.table.values[want], TypeData::Int)
        {
            return false;
        }
        let Some((call, callee)) = self.body.exprs.iter().find_map(|(id, expr)| match expr {
            Expr::Call { callee, args, .. } => args
                .iter()
                .any(|arg| arg_expr(arg) == lambda)
                .then_some((id, *callee)),
            _ => None,
        }) else {
            return false;
        };
        if !matches!(self.body.exprs[callee], Expr::Member { name, .. } if self.name(name) == "sort")
        {
            return false;
        }
        let receiver = self.receiver_source(callee).to_string();
        let text = self.source(self.spans.exprs[call]).to_string();
        let used = |name: &str| {
            text.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word == name)
                || self.scopes.names().any(|symbol| self.name(symbol) == name)
        };
        let name = std::iter::once("p".to_string())
            .chain((2..).map(|n| format!("p{n}")))
            .find(|name| !used(name))
            .expect("a free name");
        let key = self.compared_path(lambda);
        let write = format!(
            "{receiver}.sortBy(({name}) => {})",
            key.as_ref()
                .map_or("...".into(), |path| format!("{name}{path}"))
        );
        let mut diagnostic = diag(
            "type-mismatch",
            self.spans.exprs[lambda],
            format!("A comparator gives an `int`. Sort by a key: `{write}`."),
        );
        if key.is_some() {
            diagnostic.fixes.push(fix(
                self.file,
                "Sort by the key",
                false,
                vec![(self.spans.exprs[call], write)],
            ));
        }
        self.diagnostics.push(diagnostic);
        true
    }

    /// The `.<path>` of a comparator `(a, b) => a.<path> - b.<path>`.
    fn compared_path(&self, lambda: ExprId) -> Option<String> {
        let Expr::Lambda { params, body, .. } = &self.body.exprs[lambda] else {
            return None;
        };
        let Expr::Binary(BinOp::Sub, left, right) = self.body.exprs[*body] else {
            return None;
        };
        let [first, second] = &params[..] else {
            return None;
        };
        let path = |side: ExprId, param: crate::PatId| {
            let mut root = side;
            while let Expr::Member { receiver, .. } = self.body.exprs[root] {
                root = receiver;
            }
            let Some(Res::Local(local)) = self.out.res[root] else {
                return None;
            };
            let whole = self.source(self.spans.exprs[side]);
            let start = self.source(self.spans.exprs[root]);
            matches!(self.body.pats[param], crate::Pat::Bind(own) if own == local)
                .then(|| whole[start.len()..].to_string())
        };
        let (left, right) = (path(left, *first)?, path(right, *second)?);
        (left == right).then_some(left)
    }

    fn index_of_message(&self, left: ExprId) -> String {
        let Expr::Call {
            callee, ref args, ..
        } = self.body.exprs[left]
        else {
            unreachable!("a call with fixes")
        };
        let Expr::Member { name, .. } = self.body.exprs[callee] else {
            unreachable!("a call with fixes")
        };
        format!(
            "`{}` gives `null` when nothing is found: write `{} == null`, or `{}.includes({})`.",
            self.name(name),
            self.source(self.spans.exprs[left]),
            self.receiver_source(callee),
            self.source(self.spans.exprs[arg_expr(&args[0])])
        )
    }

    fn record_mismatch(&mut self, id: ExprId, got: TypeId, want: TypeId) -> bool {
        let TypeData::Shape(actual) = &self.table.values[got] else {
            return false;
        };
        let origin = self.record_origin(id);
        match &self.table.values[want] {
            TypeData::Named(def, arguments)
                if matches!(self.sigs.defs[def].kind, DefKind::Record { .. }) =>
            {
                let name = self.sigs.scopes[&self.file]
                    .iter()
                    .filter_map(|(name, bindings)| {
                        bindings
                            .iter()
                            .any(|binding| matches!(binding, Binding::Def(found) if found == def))
                            .then_some(name.as_ref())
                    })
                    .min();
                let base = name.unwrap_or(&self.sigs.defs[def].name);
                let target = if arguments.is_empty() {
                    base.to_string()
                } else {
                    format!(
                        "{base}<{}>",
                        arguments
                            .iter()
                            .map(|ty| self.table.text_in(*ty, self.sigs, self.type_parameters()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                let binding = origin.map_or("value", |(local, _)| {
                    self.name(self.body.locals[local].name)
                });
                let keyword = if origin
                    .is_some_and(|(local, _)| self.body.locals[local].kind == crate::LocalKind::Let)
                {
                    "let"
                } else {
                    "const"
                };
                let mut diagnostic = diag(
                    "inline-to-named",
                    self.spans.exprs[id],
                    format!(
                        "Write the type where it is made: `{keyword} {binding}: {target} = {{ ... }}`."
                    ),
                );
                if name.is_some()
                    && let Some((local, _)) = origin
                {
                    let span = self.spans.locals[local];
                    diagnostic.fixes.push(fix(
                        self.file,
                        format!("Write `{target}` at the record binding"),
                        false,
                        vec![(Span::new(span.end, span.end), format!(": {target}"))],
                    ));
                }
                self.diagnostics.push(diagnostic);
                true
            }
            TypeData::Shape(expected) => {
                if actual.len() != expected.len() {
                    return false;
                }
                let by_name: FxHashMap<_, _> = actual
                    .iter()
                    .map(|(name, ty)| (name.as_ref(), ty))
                    .collect();
                if !expected
                    .iter()
                    .all(|(name, ty)| by_name.get(name.as_ref()) == Some(&ty))
                {
                    return false;
                }
                let mut diagnostic = diag(
                    "field-order",
                    self.spans.exprs[id],
                    format!("Write the fields in this order: `{}`.", self.shown(want)),
                );
                if let Some((_, literal)) = origin
                    && let Expr::Record(parts) = &self.body.exprs[literal]
                {
                    let occurrences = &self.hir.index.occurrences;
                    let fields: Option<Vec<_>> = parts
                        .iter()
                        .map(|part| {
                            let crate::RecordPart::Field { name, value, .. } = part else {
                                return None;
                            };
                            let value = self.spans.exprs[*value];
                            let at =
                                occurrences.partition_point(|occ| occ.span.start <= value.start);
                            let key = occurrences[..at].iter().rev().find(|occ| {
                                occ.role == crate::Role::Member
                                    && self.spans.exprs[literal].start <= occ.span.start
                            })?;
                            Some((self.name(*name), Span::new(key.span.start, value.end)))
                        })
                        .collect();
                    if let Some(fields) = fields {
                        let by_name: FxHashMap<_, _> =
                            fields.iter().map(|(name, span)| (*name, *span)).collect();
                        let edits: Option<Vec<_>> = fields
                            .iter()
                            .zip(expected.iter())
                            .map(|((_, at), (name, _))| {
                                let span = by_name.get(name.as_ref())?;
                                Some((
                                    *at,
                                    self.hir.text[span.start as usize..span.end as usize]
                                        .to_string(),
                                ))
                            })
                            .collect();
                        if let Some(edits) = edits {
                            diagnostic.fixes.push(fix(
                                self.file,
                                "Reorder the fields where the record is made",
                                false,
                                edits,
                            ));
                        }
                    }
                }
                self.diagnostics.push(diagnostic);
                true
            }
            _ => false,
        }
    }

    fn record_fields(&mut self, ty: TypeId) -> Option<Vec<(Box<str>, TypeId, bool)>> {
        match self.table.values[ty].clone() {
            TypeData::Named(def, arguments) => match &self.sigs.defs[&def].kind {
                DefKind::Record { fields, .. } if !self.sigs.is_headers(def) => Some(
                    fields
                        .iter()
                        .map(|field| {
                            (
                                field.name.clone(),
                                {
                                    let template = self.table.ty(&field.ty);
                                    self.substitute_type(template, &arguments)
                                },
                                field.has_default || matches!(field.ty, Ty::Optional(_)),
                            )
                        })
                        .collect(),
                ),
                _ => None,
            },
            TypeData::Shape(fields) => Some(
                fields
                    .iter()
                    .map(|(name, ty)| {
                        (
                            name.clone(),
                            *ty,
                            matches!(self.table.values[*ty], TypeData::Optional(_)),
                        )
                    })
                    .collect(),
            ),
            _ => None,
        }
    }

    fn field_span(&self, record: ExprId, value: ExprId) -> Span {
        let spans = &self.spans.exprs;
        crate::hir::field_span(&self.hir.index.occurrences, spans[record], spans[value])
    }

    fn record(
        &mut self,
        parts: Vec<crate::RecordPart>,
        id: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        use crate::RecordPart;
        // Resolve spread types first for contextual typing. CFG construction retains source order.
        let mut spreads = FxHashMap::default();
        let mut invalid_spread = false;
        for part in &parts {
            if let RecordPart::Spread(value) = part {
                let ty = self.value(*value, None);
                if self.record_fields(ty).is_none() {
                    invalid_spread = true;
                    if !matches!(self.table.values[ty], TypeData::Error) {
                        self.error(
                            "spread-not-record",
                            self.spans.exprs[*value],
                            "A record spread needs a record value.",
                        );
                    }
                }
                spreads.insert(*value, ty);
            }
        }
        let context = expected
            .map(|ty| match self.table.values[ty] {
                TypeData::Optional(inner) => inner,
                _ => ty,
            })
            .filter(|ty| self.record_fields(*ty).is_some())
            .or_else(|| {
                let first = spreads.values().next().copied()?;
                if !spreads.values().all(|ty| *ty == first) {
                    return None;
                }
                let fields = self.record_fields(first)?;
                let names: canoa_base::FxHashSet<_> =
                    fields.iter().map(|(name, _, _)| name.as_ref()).collect();
                parts
                    .iter()
                    .all(|part| match part {
                        RecordPart::Field { name, .. } | RecordPart::Shorthand(name) => {
                            names.contains(self.name(*name))
                        }
                        RecordPart::Spread(_) => true,
                    })
                    .then_some(first)
            });
        let fields = context.and_then(|ty| self.record_fields(ty));
        let field_ids: FxHashMap<_, _> = fields
            .iter()
            .flatten()
            .enumerate()
            .map(|(index, (name, _, _))| (name.as_ref(), index))
            .collect();
        let mut supplied = canoa_base::FxHashSet::default();
        let mut written = canoa_base::FxHashSet::default();
        let mut inferred = Vec::new();
        for part in parts {
            match part {
                RecordPart::Field {
                    name,
                    value,
                    quoted,
                } => {
                    let name = self.name(name).to_string();
                    let span = self.field_span(id, value);
                    if quoted {
                        self.quoted_field(span, &name);
                    }
                    if !written.insert(name.clone()) {
                        self.error(
                            "duplicate-field",
                            span,
                            format!("Field `{name}` is written two times."),
                        );
                    }
                    let wanted = field_ids
                        .get(name.as_str())
                        .map(|&index| &fields.as_ref().expect("record fields")[index]);
                    if fields.is_some() && wanted.is_none() {
                        self.error(
                            "unknown-field",
                            span,
                            format!("This record has no field `{name}`."),
                        );
                    }
                    let ty = self.value(value, wanted.map(|(_, ty, _)| *ty));
                    supplied.insert(name.clone());
                    inferred.push((name.into_boxed_str(), ty));
                }
                RecordPart::Spread(value) => {
                    let source = self.record_fields(spreads[&value]).unwrap_or_default();
                    let source_types: FxHashMap<_, _> = source
                        .iter()
                        .map(|(name, ty, _)| (name.as_ref(), *ty))
                        .collect();
                    if let Some(fields) = &fields {
                        for (name, want, _) in fields {
                            if let Some(got) = source_types.get(name.as_ref()) {
                                if written.contains(name.as_ref()) {
                                    self.error(
                                        "field-overwritten",
                                        self.spans.exprs[value],
                                        format!("The spread overwrites written field `{name}`."),
                                    );
                                }
                                if !self.table.fits(*got, *want) {
                                    self.error(
                                        "type-mismatch",
                                        self.spans.exprs[value],
                                        format!("The spread field `{name}` has the wrong type."),
                                    );
                                }
                                supplied.insert(name.to_string());
                            }
                        }
                    }
                }
                RecordPart::Shorthand(_) => {
                    unreachable!("the HIR builder gives a shorthand its name expression")
                }
            }
        }
        if invalid_spread {
            return self.table.put(TypeData::Error);
        }
        if let Some(fields) = fields {
            for (index, (name, _, default)) in fields.into_iter().enumerate() {
                if !default && !supplied.contains(name.as_ref()) {
                    self.error(
                        "missing-field",
                        self.spans.exprs[id],
                        format!("Field `{name}` is missing."),
                    );
                }
                if !supplied.contains(name.as_ref())
                    && let Some(context) = context
                    && let TypeData::Named(def, _) = self.table.values[context]
                    && let DefKind::Record { fields, .. } = &self.sigs.defs[&def].kind
                    && fields[index].has_default
                {
                    self.call_fact((FnKey::Default(def, index as u32), self.spans.exprs[id]));
                }
            }
            context.expect("contextual fields")
        } else if !spreads.is_empty() {
            self.error(
                "record-no-type",
                self.spans.exprs[id],
                "Write the type of this record.",
            );
            self.table.put(TypeData::Error)
        } else {
            self.table.put(TypeData::Shape(inferred.into()))
        }
    }

    fn chain_input(&mut self, id: ExprId, input: ExprId, ty: TypeId, optional: bool) -> TypeId {
        if self.is_foreign(ty) {
            return ty;
        }
        let previous = (!self.body.parenthesized.contains(&input))
            .then_some(self.out.chains[input])
            .flatten();
        if !optional && previous.is_none() {
            return ty;
        }
        let mut chain = previous.unwrap_or(ChainType {
            inner: ty,
            nullable: false,
        });
        if optional {
            if let TypeData::Optional(inner) = self.table.values[chain.inner] {
                chain.inner = inner;
                chain.nullable = true;
            } else if !matches!(
                self.table.values[chain.inner],
                TypeData::Error | TypeData::Never
            ) {
                self.error(
                    "redundant-null-check",
                    self.spans.exprs[id],
                    "This value is never `null`; remove `?.`.",
                );
            }
        }
        self.out.chains[id] = Some(chain);
        chain.inner
    }
    fn require_display(&mut self, value: ExprId, ty: TypeId) {
        if self.display_argument_problem(ty).is_some() {
            let mut diagnostic = diag(
                "not-display",
                self.spans.exprs[value],
                "This value has no text; its type needs `Display`.",
            );
            if let Some(fix) = self.constraint_fix(ty, 3, "Display") {
                diagnostic.fixes.push(fix);
            }
            self.diagnostics.push(diagnostic);
        }
    }

    fn generic_value(&mut self, id: ExprId) {
        self.error("generic-value-no-type", self.spans.exprs[id], "A generic function value needs an expected function type. Call the function with arguments instead.");
    }

    fn enum_values_supported(&self, def: DefId) -> bool {
        matches!(&self.sigs.defs[&def].kind,
            DefKind::Enum { raw, variants, .. } if raw.is_some() || variants.iter().all(|variant| variant.raw.is_none()))
    }

    fn enum_variant(
        &mut self,
        def: DefId,
        name: Symbol,
        id: ExprId,
        qualified: bool,
        expected: Option<TypeId>,
    ) -> TypeId {
        if !self.enum_values_supported(def) {
            // `raw-value-enum` stands at the declaration.
            return self.table.put(TypeData::Error);
        }
        let DefKind::Enum {
            variants,
            type_params,
            ..
        } = &self.sigs.defs[&def].kind
        else {
            unreachable!()
        };
        let spelling = self.name(name);
        if let Some(index) = variants
            .iter()
            .position(|variant| variant.name.as_ref() == spelling)
        {
            if !variants[index].fields.is_empty() && self.callee != Some(id) {
                self.error(
                    "variant-args",
                    self.spans.exprs[id],
                    "A variant with a payload needs its arguments in parentheses.",
                );
                return self.table.put(TypeData::Error);
            }
            self.out.res[id] = Some(Res::Variant(def, index as u32));
            let expected = expected.map(|ty| match self.table.values[ty] {
                TypeData::Optional(inner) => inner,
                _ => ty,
            });
            if let Some(expected) = expected
                && match &self.table.values[expected] {
                    TypeData::Named(owner, _) => *owner == def,
                    TypeData::Error => true,
                    _ => false,
                }
            {
                return expected;
            }
            if !type_params.is_empty() && self.callee != Some(id) {
                self.error(
                    "cannot-infer",
                    self.spans.exprs[id],
                    "Cannot infer this variant's type arguments. Write the binding's enum type.",
                );
                return self.table.put(TypeData::Error);
            }
            return self.table.ty(&Ty::Named(def, Box::new([])));
        }
        let (code, kind) = if qualified {
            ("unknown-member", "member")
        } else {
            ("unknown-variant", "variant")
        };
        self.error(
            code,
            self.spans.exprs[id],
            format!(
                "`{}` has no {kind} `{spelling}`.",
                self.sigs.defs[&def].name
            ),
        );
        self.table.put(TypeData::Error)
    }

    fn variant_candidates(&self, variant: &str) -> Vec<(String, DefId)> {
        let mut candidates: Vec<_> = self.sigs.scopes.get(&self.file).into_iter().flat_map(|scope| scope.iter())
            .filter_map(|(name, bindings)| match bindings.first() {
                Some(Binding::Def(def)) if self.enum_values_supported(*def) && matches!(&self.sigs.defs[def].kind, DefKind::Enum { variants, .. } if variants.iter().any(|item| item.name.as_ref() == variant))
                    && !self.scopes.names().any(|local| self.name(local) == name.as_ref()) => Some((name.to_string(), *def)),
                _ => None,
            }).collect();
        candidates.sort();
        let mut seen = canoa_base::FxHashSet::default();
        candidates.retain(|(_, def)| seen.insert(*def));
        candidates
    }

    /// Whether an expression has a leading dot that no part of the expression itself gives an enum: `[.S]`, not
    /// `[Dir.N, .S]` (types 5.3, step 1).
    fn needs_variant_context(&self, id: ExprId) -> bool {
        let join = |parts: &mut dyn Iterator<Item = ExprId>| {
            let (mut dots, mut typed) = (false, false);
            for part in parts {
                if self.leading_dot(part) {
                    dots = true;
                } else if self.needs_variant_context(part) {
                    return true;
                } else {
                    typed |= !self.empty_array(part)
                        && collections::numeric_literal(self.body, part).is_none()
                        && !matches!(
                            self.body.exprs[part],
                            Expr::Lit(Lit::Null) | Expr::Lambda { .. }
                        );
                }
            }
            dots && !typed
        };
        match &self.body.exprs[id] {
            Expr::Array(parts) => join(&mut parts.iter().map(|part| match part {
                crate::ArrayPart::Item(value) | crate::ArrayPart::Spread(value) => *value,
            })),
            Expr::Cond {
                then, otherwise, ..
            } => join(&mut [*then, *otherwise].into_iter()),
            Expr::Record(parts) => parts.iter().any(|part| match part {
                crate::RecordPart::Field { value, .. } | crate::RecordPart::Spread(value) => {
                    self.needs_variant_context(*value)
                }
                crate::RecordPart::Shorthand(_) => false,
            }),
            _ => self.leading_dot(id),
        }
    }

    fn leading_dot(&self, id: ExprId) -> bool {
        match &self.body.exprs[id] {
            Expr::Variant(_) => true,
            Expr::Call { callee, .. } => matches!(self.body.exprs[*callee], Expr::Variant(_)),
            _ => false,
        }
    }

    fn contextual_variant(&mut self, name: Symbol, id: ExprId, expected: Option<TypeId>) -> TypeId {
        let expected = expected.or_else(|| self.partial_result_type(id));
        let expected = expected.map(|ty| match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        });
        if let Some(ty) = expected
            && let TypeData::Named(def, _) = self.table.values[ty]
            && matches!(self.sigs.defs[&def].kind, DefKind::Enum { .. })
        {
            return self.enum_variant(def, name, id, false, Some(ty));
        }
        if expected.is_some_and(|ty| matches!(self.table.values[ty], TypeData::Error)) {
            return self.table.put(TypeData::Error);
        }
        let spelling = self.name(name);
        let candidates = self.variant_candidates(spelling);
        let suggestion = if candidates.len() == 1 {
            format!("{}.{}", candidates[0].0, spelling)
        } else {
            String::new()
        };
        let mut diagnostic = diag(
            "variant-no-type",
            self.spans.exprs[id],
            if candidates.len() == 1 {
                format!("Cannot tell which enum `.{spelling}` belongs to. Write `{suggestion}`.")
            } else {
                format!(
                    "Cannot tell which enum `.{spelling}` belongs to. Write the enum name before the dot."
                )
            },
        );
        if candidates.len() == 1 {
            diagnostic.fixes.push(crate::diag::fix(
                self.file,
                format!("Write `{suggestion}`"),
                true,
                vec![(self.spans.exprs[id], suggestion)],
            ));
        }
        self.diagnostics.push(diagnostic);
        self.table.put(TypeData::Error)
    }

    fn member(
        &mut self,
        receiver: ExprId,
        name: Symbol,
        id: ExprId,
        optional: bool,
        expected: Option<TypeId>,
    ) -> TypeId {
        let word = self.name(name).to_owned();
        if let Expr::Name(owner) = self.body.exprs[receiver]
            && !self.scopes.contains(owner)
            && let Some(Binding::Def(def)) = self
                .sigs
                .scopes
                .get(&self.file)
                .and_then(|scope| scope.get(self.name(owner)))
                .and_then(|bindings| bindings.first())
            && (self.sigs.prelude_task == Some(*def)
                || matches!(
                    self.sigs.defs[def].kind,
                    DefKind::Record { .. } | DefKind::Enum { .. }
                ))
        {
            let def = *def;
            self.out.res[receiver] = Some(Res::Def(def));
            let count = crate::resolve::parameters(&self.sigs.defs[&def].kind).len();
            let ty_args: Box<[Ty]> = (0..count).map(|_| Ty::Error).collect();
            let ty = self.table.ty(&Ty::Named(def, ty_args));
            self.out.exprs[receiver] = ty;
            self.out.uncoerced[receiver] = ty;
            if optional {
                let what = if matches!(self.sigs.defs[&def].kind, DefKind::Enum { .. }) {
                    "An enum type is never `null`; remove `?.`."
                } else {
                    "A type is never `null`; remove `?.`."
                };
                self.error("never-null", self.spans.exprs[id], what);
            }
            if let DefKind::Enum { raw: Some(raw), .. } = &self.sigs.defs[&def].kind {
                if word == "all" {
                    self.out.res[id] = Some(Res::EnumAll(def));
                    return self.table.put(TypeData::Array(ty));
                }
                if word == "from" {
                    self.out.res[id] = Some(Res::EnumFrom(def));
                    let raw = self.table.ty(raw);
                    let result = self.table.optional(ty);
                    return self.table.put(TypeData::Fn {
                        params: vec![raw].into_boxed_slice(),
                        result,
                        is_async: false,
                    });
                }
            }
            if let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind
                && variants.iter().any(|variant| variant.name.as_ref() == word)
            {
                return self.enum_variant(def, name, id, true, expected);
            }
            if let Some(member_def) = self.user_type_member(def, &word, false) {
                match &self.sigs.defs[&member_def].kind {
                    DefKind::Fn {
                        receiver: None,
                        params,
                        result,
                        is_async,
                        ..
                    } => {
                        self.out.res[id] = Some(Res::Def(member_def));
                        return self.table.function(params, result, *is_async);
                    }
                    DefKind::Const(cty) => {
                        self.out.res[id] = Some(Res::Def(member_def));
                        self.call_fact((FnKey::Def(member_def), self.spans.exprs[id]));
                        self.const_read_fact(member_def);
                        return self
                            .globals
                            .get(&member_def)
                            .copied()
                            .or_else(|| cty.as_ref().map(|t| self.table.ty(t)))
                            .unwrap_or_else(|| self.table.put(TypeData::Error));
                    }
                    DefKind::Fn {
                        receiver: Some(_), ..
                    } => {
                        self.error(
                            "unknown-member",
                            self.spans.exprs[id],
                            format!(
                                "`{}` has no static member `{word}`.",
                                self.sigs.defs[&def].name
                            ),
                        );
                        return self.table.put(TypeData::Error);
                    }
                    _ => {}
                }
            }
            if matches!(self.sigs.defs[&def].kind, DefKind::Enum { .. }) {
                return self.enum_variant(def, name, id, true, expected);
            }
            self.error(
                "unknown-member",
                self.spans.exprs[id],
                format!("`{}` has no member `{word}`.", self.sigs.defs[&def].name),
            );
            return self.table.put(TypeData::Error);
        }
        if self.prelude_name(receiver, &["Math"]) {
            let float = self.table.put(TypeData::Float);
            self.out.exprs[receiver] = float;
            let Some(def) = self.prelude_member("Math", &word) else {
                return self.unknown_math(&word, id);
            };
            self.out.res[id] = Some(Res::Def(def));
            return match &self.sigs.defs[&def].kind {
                DefKind::Fn {
                    params,
                    result,
                    is_async,
                    type_params,
                    ..
                } if type_params.is_empty() => self.table.function(params, result, *is_async),
                DefKind::Fn { .. } => {
                    self.generic_value(id);
                    self.table.put(TypeData::Error)
                }
                _ => float,
            };
        }
        let static_type = if let Expr::Name(qual) = self.body.exprs[receiver]
            && !self.scopes.contains(qual)
            && !matches!(self.out.res[receiver], Some(Res::Local(_)))
            && !self.sigs.hides_type(self.file, self.name(qual))
        {
            match self.name(qual) {
                "int" => Some("int"),
                "float" => Some("float"),
                "string" if word == "fromUtf8" => Some("string"),
                "Bytes" if word == "from" => Some("Bytes"),
                name => Fixed::named(name).map(Fixed::name),
            }
        } else {
            None
        };
        if let Some(owner) = static_type {
            let fixed = Fixed::named(owner);
            let primitive = self.table.put(match owner {
                "int" => TypeData::Int,
                "float" => TypeData::Float,
                "string" => TypeData::String,
                "Bytes" => TypeData::Bytes,
                _ => TypeData::Fixed(fixed.expect("a number type")),
            });
            self.out.exprs[receiver] = primitive;
            if matches!(word.as_str(), "parse" | "from" | "fromUtf8")
                && fixed.is_none()
                && let Some(def) = self.prelude_member(owner, &word)
            {
                if optional {
                    self.error(
                        "never-null",
                        self.spans.exprs[id],
                        "A type is never `null`; remove `?.`.",
                    );
                }
                self.out.res[id] = Some(Res::Def(def));
                let DefKind::Fn {
                    params,
                    result,
                    is_async,
                    ..
                } = &self.sigs.defs[&def].kind
                else {
                    unreachable!("a static function");
                };
                return self.table.function(params, result, *is_async);
            }
            if word == "wrap" && fixed.is_some_and(Fixed::is_whole) {
                self.generic_value(id);
                return self.table.put(TypeData::Error);
            }
            if ((owner == "int" || fixed.is_some_and(Fixed::is_whole))
                && matches!(word.as_str(), "MAX" | "MIN"))
                || (owner == "float"
                    && matches!(word.as_str(), "NaN" | "Infinity" | "MAX" | "EPSILON"))
            {
                self.out.res[id] = self.prelude_member(owner, &word).map(Res::Def);
                return primitive;
            }
            self.error(
                "unknown-member",
                self.spans.exprs[id],
                format!("`{owner}` has no member `{word}`."),
            );
            return self.table.put(TypeData::Error);
        }
        if word != "filled" && self.prelude_name(receiver, &["Array"]) {
            self.error(
                "unknown-member",
                self.spans.exprs[id],
                format!("`Array` has no member `{word}`."),
            );
            return self.table.put(TypeData::Error);
        }
        let ty = self.value(receiver, None);
        let ty = self.chain_input(id, receiver, ty, optional);
        if self.is_foreign(ty) {
            self.foreign_effect(id);
            return ty;
        }
        if matches!(self.table.values[ty], TypeData::Error) {
            return ty;
        }
        if matches!(self.table.values[ty], TypeData::Optional(_)) {
            self.error(
                "optional-member",
                self.spans.exprs[id],
                format!(
                    "`{}` can be `null`. Test for `null` before reading `{word}`.",
                    self.text(receiver)
                ),
            );
            return self.table.put(TypeData::Error);
        }
        if self.is_core_error(ty)
            && let Some(property) = self.core_error_property(id, &word)
        {
            return property;
        }
        match self.table.values[ty].clone() {
            TypeData::Array(element)
                if matches!(
                    word.as_str(),
                    "length"
                        | "at"
                        | "push"
                        | "first"
                        | "last"
                        | "pop"
                        | "shift"
                        | "unshift"
                        | "clear"
                        | "swap"
                        | "reverse"
                        | "slice"
                        | "splice"
                        | "concat"
                        | "toReversed"
                        | "entries"
                        | "includes"
                        | "indexOf"
                        | "lastIndexOf"
                        | "sort"
                        | "toSorted"
                        | "min"
                        | "max"
                        | "join"
                        | "forEach"
                        | "some"
                        | "every"
                        | "count"
                        | "findIndex"
                        | "find"
                        | "findLast"
                        | "findLastIndex"
                        | "sortBy"
                        | "map"
                        | "flatMap"
                        | "filter"
                        | "reduce"
                ) =>
            {
                let compared = matches!(word.as_str(), "sort" | "toSorted")
                    && self.body.exprs.iter().any(|(_, expr)| {
                        matches!(expr, Expr::Call { callee, args, .. }
                            if *callee == id && !args.is_empty())
                    });
                let def = if compared {
                    self.comparator_member(&word)
                } else {
                    self.prelude_member("Array", &word)
                };
                self.out.res[id] = def.map(Res::Def);
                if word == "length" {
                    return self.table.put(TypeData::Int);
                }
                let int = self.table.put(TypeData::Int);
                let (params, result) = match word.as_str() {
                    "at" => (vec![int], self.table.optional(element)),
                    "join" => {
                        let string = self.table.put(TypeData::String);
                        (vec![string], string)
                    }
                    "includes" => (vec![element], self.table.put(TypeData::Bool)),
                    "indexOf" | "lastIndexOf" => (vec![element], self.table.optional(int)),
                    "sort" | "toSorted" if compared => {
                        let comparator = self.table.put(TypeData::Fn {
                            params: vec![element, element].into(),
                            result: int,
                            is_async: false,
                        });
                        let result = if word == "sort" {
                            self.table.put(TypeData::Void)
                        } else {
                            ty
                        };
                        (vec![comparator], result)
                    }
                    "sortBy" => {
                        // The lambda decides the type of the key.
                        let error = self.table.put(TypeData::Error);
                        let key = self.table.put(TypeData::Fn {
                            params: vec![element].into(),
                            result: error,
                            is_async: false,
                        });
                        (vec![key], self.table.put(TypeData::Void))
                    }
                    "toReversed" | "toSorted" => (Vec::new(), ty),
                    "entries" => {
                        let pair = self
                            .table
                            .put(TypeData::Tuple(vec![int, element].into_boxed_slice()));
                        (Vec::new(), self.table.put(TypeData::Array(pair)))
                    }
                    "slice" => (vec![int, self.table.optional(int)], ty),
                    "splice" => (vec![int, int, ty], ty),
                    "concat" => (vec![self.table.put(TypeData::Array(ty))], ty),
                    "first" | "last" | "pop" | "shift" | "min" | "max" => {
                        (Vec::new(), self.table.optional(element))
                    }
                    "reduce" => {
                        let error = self.table.put(TypeData::Error);
                        let callback = self.table.put(TypeData::Fn {
                            params: vec![error, element, int].into(),
                            result: error,
                            is_async: false,
                        });
                        (vec![callback, error], error)
                    }
                    "forEach" | "some" | "every" | "count" | "findIndex" | "find" | "findLast"
                    | "findLastIndex" | "map" | "flatMap" | "filter" => {
                        let void = self.table.put(TypeData::Void);
                        let bool_ty = self.table.put(TypeData::Bool);
                        let callback_result = match word.as_str() {
                            "forEach" => void,
                            // The lambda decides: `map` takes the callback's result type.
                            "map" | "flatMap" => self.table.put(TypeData::Error),
                            _ => bool_ty,
                        };
                        let callback = self.table.put(TypeData::Fn {
                            params: vec![element, int].into(),
                            result: callback_result,
                            is_async: false,
                        });
                        let result = match word.as_str() {
                            "forEach" => void,
                            "count" => int,
                            "findIndex" | "findLastIndex" => self.table.optional(int),
                            "find" | "findLast" => self.table.optional(element),
                            "map" | "flatMap" => callback_result,
                            "filter" => ty,
                            _ => bool_ty,
                        };
                        (vec![callback], result)
                    }
                    "push" | "unshift" => (vec![ty], self.table.put(TypeData::Void)),
                    "swap" => (vec![int, int], self.table.put(TypeData::Void)),
                    "clear" | "reverse" | "sort" => (Vec::new(), self.table.put(TypeData::Void)),
                    _ => unreachable!(),
                };
                return self.table.put(TypeData::Fn {
                    params: params.into_boxed_slice(),
                    result,
                    is_async: false,
                });
            }
            TypeData::Map(key, value) => {
                let Some(def) = self.prelude_member("Map", &word) else {
                    self.error(
                        "unknown-member",
                        self.spans.exprs[id],
                        format!("`Map` has no member `{word}`."),
                    );
                    return self.table.put(TypeData::Error);
                };
                self.out.res[id] = Some(Res::Def(def));
                let bool_ty = self.table.put(TypeData::Bool);
                let void_ty = self.table.put(TypeData::Void);
                let int_ty = self.table.put(TypeData::Int);
                if word == "size" {
                    return int_ty;
                }
                let (params, result) = match word.as_str() {
                    "get" => (vec![key], self.table.optional(value)),
                    "set" => (vec![key, value], void_ty),
                    "has" | "delete" => (vec![key], bool_ty),
                    "clear" => (Vec::new(), void_ty),
                    "keys" => (Vec::new(), self.table.put(TypeData::Array(key))),
                    "values" => (Vec::new(), self.table.put(TypeData::Array(value))),
                    "entries" => {
                        let pair = self.table.put(TypeData::Tuple(vec![key, value].into()));
                        (Vec::new(), self.table.put(TypeData::Array(pair)))
                    }
                    "forEach" => {
                        let cb = self.table.put(TypeData::Fn {
                            params: vec![value, key].into(),
                            result: void_ty,
                            is_async: false,
                        });
                        (vec![cb], void_ty)
                    }
                    _ => unreachable!(),
                };
                return self.table.put(TypeData::Fn {
                    params: params.into_boxed_slice(),
                    result,
                    is_async: false,
                });
            }
            TypeData::Set(element) => {
                let Some(def) = self.prelude_member("Set", &word) else {
                    self.error(
                        "unknown-member",
                        self.spans.exprs[id],
                        format!("`Set` has no member `{word}`."),
                    );
                    return self.table.put(TypeData::Error);
                };
                self.out.res[id] = Some(Res::Def(def));
                let bool_ty = self.table.put(TypeData::Bool);
                let void_ty = self.table.put(TypeData::Void);
                let int_ty = self.table.put(TypeData::Int);
                if word == "size" {
                    return int_ty;
                }
                let (params, result) = match word.as_str() {
                    "has" | "add" | "delete" => {
                        (vec![element], if word == "add" { void_ty } else { bool_ty })
                    }
                    "clear" => (Vec::new(), void_ty),
                    "values" => (Vec::new(), self.table.put(TypeData::Array(element))),
                    "forEach" => {
                        let cb = self.table.put(TypeData::Fn {
                            params: vec![element].into(),
                            result: void_ty,
                            is_async: false,
                        });
                        (vec![cb], void_ty)
                    }
                    _ => unreachable!(),
                };
                return self.table.put(TypeData::Fn {
                    params: params.into_boxed_slice(),
                    result,
                    is_async: false,
                });
            }
            TypeData::Named(def, arguments) => {
                if let DefKind::Enum { raw: Some(raw), .. } = &self.sigs.defs[&def].kind
                    && word == "raw"
                {
                    self.out.res[id] = Some(Res::EnumRaw(def));
                    return self.table.ty(raw);
                }
                if let DefKind::Enum { variants, .. } = self.sigs.defs[&def].kind.clone() {
                    if self.sigs.prelude_result == Some(def)
                        && matches!(word.as_str(), "map" | "mapErr")
                        && arguments.len() == 2
                    {
                        self.out.res[id] = self.prelude_member("Result", &word).map(Res::Def);
                        let picked = arguments[usize::from(word == "mapErr")];
                        let error = self.table.put(TypeData::Error);
                        // `Ok` of `Result<void, E>` carries no value for the callback.
                        let params = if matches!(self.table.values[picked], TypeData::Void) {
                            Vec::new()
                        } else {
                            vec![picked]
                        };
                        let callback = self.table.put(TypeData::Fn {
                            params: params.into(),
                            result: error,
                            is_async: false,
                        });
                        return self.table.put(TypeData::Fn {
                            params: vec![callback].into(),
                            result: ty,
                            is_async: false,
                        });
                    }
                    if self.sigs.prelude_result == Some(def)
                        && matches!(word.as_str(), "ok" | "err")
                    {
                        self.out.res[id] = self.prelude_member("Result", &word).map(Res::Def);
                        let picked = if word == "ok" {
                            arguments.first().copied()
                        } else {
                            arguments.get(1).copied()
                        }
                        .unwrap_or_else(|| self.table.put(TypeData::Error));
                        let result = if matches!(
                            self.table.values[picked],
                            TypeData::Void | TypeData::Error
                        ) {
                            self.table.put(TypeData::Error)
                        } else {
                            self.table.optional(picked)
                        };
                        return self.table.put(TypeData::Fn {
                            params: Box::new([]),
                            result,
                            is_async: false,
                        });
                    }
                    if self.sigs.prelude_result == Some(def)
                        && word == "value"
                        && arguments
                            .first()
                            .is_some_and(|ty| matches!(self.table.values[*ty], TypeData::Void))
                    {
                        self.error(
                            "void-value",
                            self.spans.exprs[id],
                            "An `Ok` with void success has no value field.",
                        );
                        return self.table.put(TypeData::Error);
                    }
                    let possible = self
                        .flow
                        .as_ref()
                        .and_then(|flow| flow.possible_variants(receiver));
                    let mut candidates = variants.iter().enumerate().filter(|(_, variant)| {
                        possible
                            .as_ref()
                            .is_some_and(|names| names.contains(&variant.name.as_ref()))
                    });
                    if let Some((variant, declaration)) = candidates.next()
                        && candidates.next().is_none()
                    {
                        if let Some((field, declaration)) = declaration
                            .fields
                            .iter()
                            .enumerate()
                            .find(|(_, field)| field.name.as_ref() == word)
                        {
                            self.out.res[id] =
                                Some(Res::Payload(def, variant as u32, field as u32));
                            let template = self.table.ty(&declaration.ty);
                            return self.substitute_type(template, &arguments);
                        }
                        if self.user_type_member(def, &word, true).is_none() {
                            self.error(
                                "unknown-member",
                                self.spans.exprs[id],
                                format!("`.{}` has no field `{word}`.", declaration.name),
                            );
                            return self.table.put(TypeData::Error);
                        }
                    } else if let Some((variant, field)) =
                        variants.iter().enumerate().find_map(|(variant, item)| {
                            item.fields
                                .iter()
                                .position(|field| field.name.as_ref() == word)
                                .map(|field| (variant, field))
                        })
                    {
                        self.out.res[id] = Some(Res::Payload(def, variant as u32, field as u32));
                        let q = &self.hir.text[self.spans.exprs[receiver].start as usize
                            ..self.spans.exprs[receiver].end as usize];
                        let message =
                            Self::payload_needs_narrowing(&word, &variants[variant].name, q);
                        self.error("payload-needs-narrowing", self.spans.exprs[id], message);
                        return self.table.put(TypeData::Error);
                    }
                }
                if let DefKind::Record { fields, .. } = &self.sigs.defs[&def].kind
                    && !self.sigs.is_headers(def)
                    && let Some((index, field)) = fields
                        .iter()
                        .enumerate()
                        .find(|(_, field)| field.name.as_ref() == word)
                {
                    self.out.res[id] = Some(Res::Field(def, index as u32));
                    let template = self.table.ty(&field.ty);
                    return self.substitute_type(template, &arguments);
                }
                if let Some(member_def) = self.user_type_member(def, &word, true) {
                    match &self.sigs.defs[&member_def].kind {
                        DefKind::Fn {
                            receiver: Some(_),
                            params,
                            result,
                            is_async,
                            ..
                        } => {
                            self.out.res[id] = Some(Res::Def(member_def));
                            let fn_ty = self.table.function(params, result, *is_async);
                            let substituted: Vec<TypeId> = arguments
                                .iter()
                                .copied()
                                .chain(
                                    (arguments.len()..match &self.sigs.defs[&member_def].kind {
                                        DefKind::Fn { type_params, .. } => type_params.len(),
                                        _ => 0,
                                    })
                                        .map(|i| self.table.put(TypeData::Param(i as u32))),
                                )
                                .collect();
                            return self.substitute_type(fn_ty, &substituted);
                        }
                        DefKind::Fn {
                            receiver: None,
                            params,
                            ..
                        } if self.callee == Some(id) => {
                            let type_name = self.sigs.defs[&def].name.as_ref();
                            let same_first = params.first().is_some_and(|first| {
                                let template = self.table.ty(&first.ty);
                                let bound = self.substitute_type(template, &arguments);
                                bound == ty
                            });
                            let receiver_text = self.text(receiver);
                            let d = diag(
                                "static-called-as-method",
                                self.spans.exprs[id],
                                format!(
                                    "`{word}` is a static function. Call it as `{type_name}.{word}(...)`."
                                ),
                            );
                            let _ = (same_first, receiver_text);
                            self.diagnostics.push(d);
                            return self.table.put(TypeData::Error);
                        }
                        _ => {}
                    }
                }
                if matches!(self.sigs.defs[&def].kind, DefKind::Record { .. })
                    && self
                        .user_function_for_value(&word)
                        .filter(|_| self.callee == Some(id))
                        .is_none()
                {
                    let span = self.spans.exprs[id];
                    self.error(
                        "unknown-member",
                        Span::new(span.end - word.len() as u32, span.end),
                        format!("`{}` has no field `{word}`.", self.sigs.defs[&def].name),
                    );
                    return self.table.put(TypeData::Error);
                }
            }
            TypeData::Shape(fields) => {
                if let Some((index, (_, ty))) = fields
                    .iter()
                    .enumerate()
                    .find(|(_, (name, _))| name.as_ref() == word)
                {
                    self.out.res[id] = Some(Res::ShapeField(index as u32));
                    return *ty;
                }
            }
            _ => {}
        }
        if self.tuple_as_array(id, receiver, ty) {
            return self.table.put(TypeData::Error);
        }
        let owner_text;
        let owner = match self.table.values[ty] {
            TypeData::Int => "int",
            TypeData::Float => "float",
            TypeData::String => "string",
            TypeData::Bool => "bool",
            TypeData::Char => "char",
            TypeData::Bytes => "Bytes",
            TypeData::TextWriter => "TextWriter",
            TypeData::Range => "Range",
            TypeData::Named(def, _) => &self.sigs.defs[&def].name,
            TypeData::Fixed(fixed) => fixed.name(),
            _ => {
                owner_text = self.shown(ty);
                &owner_text
            }
        };
        // An `int` has the methods of `float` through the implicit conversion (NUM6).
        let member_owner = match (owner, word.as_str()) {
            ("int", "isNaN" | "isFinite" | "toFixed") => "float",
            _ => owner,
        };
        if !matches!(self.table.values[ty], TypeData::Named(def, _) if !def.file.is_declaration())
            && (matches!(
                owner,
                "int" | "float" | "string" | "char" | "Bytes" | "TextWriter" | "Range"
            ) || Fixed::named(owner).is_some())
            && let Some(def) = self.prelude_member(member_owner, &word)
            && let DefKind::Fn {
                receiver: Some(_),
                params,
                result,
                marks,
                ..
            } = &self.sigs.defs[&def].kind
        {
            self.out.res[id] = Some(Res::Def(def));
            let result = self.table.ty(result);
            if marks.0 & (1 << 4) != 0 {
                return result;
            }
            let params = params
                .iter()
                .map(|param| self.table.ty(&param.ty))
                .collect();
            return self.table.put(TypeData::Fn {
                params,
                result,
                is_async: false,
            });
        }
        if self.callee == Some(id) && self.user_function_for_value(&word).is_some() {
            let receiver_text = self.text(receiver);
            self.error(
                "function-called-as-method",
                self.spans.exprs[id],
                format!(
                    "`{word}` is a function, not a method. Call it as `{word}({receiver_text})`."
                ),
            );
            return self.table.put(TypeData::Error);
        }
        // SYN14 suppresses the called member's diagnostic for a regex operand.
        // The receiver and every argument are still checked, including on replay.
        if !self.regex_callees.contains(&id) {
            self.error(
                "unknown-member",
                self.spans.exprs[id],
                format!("`{owner}` has no member `{word}`."),
            );
        }
        self.table.put(TypeData::Error)
    }
    /// Whether an expression is one of these names of the prelude, with no declaration of the user.
    fn prelude_name(&self, id: ExprId, names: &[&str]) -> bool {
        let Expr::Name(symbol) = self.body.exprs[id] else {
            return false;
        };
        let name = self.name(symbol);
        names.contains(&name)
            && !self.scopes.contains(symbol)
            && self
                .sigs
                .scopes
                .get(&self.file)
                .and_then(|scope| scope.get(name))
                .is_none_or(|bindings| {
                    bindings.iter().all(
                        |binding| matches!(binding, Binding::Def(def) if def.file.is_declaration()),
                    )
                })
    }

    /// `int(x)`, `u8(x)`, `u8.wrap(x)`, `char(x)` (NUM6; prelude-and-std, section 4.1).
    fn conversion(&mut self, callee: ExprId, args: &[Arg], id: ExprId) -> TypeId {
        let (name, member) = match self.body.exprs[callee] {
            Expr::Name(name) => (name, "construct"),
            Expr::Member { receiver, .. } => match self.body.exprs[receiver] {
                Expr::Name(name) => (name, "wrap"),
                _ => unreachable!("a wrap names its type"),
            },
            _ => unreachable!("a conversion names its type"),
        };
        let target = self.name(name).to_owned();
        let word = if member == "wrap" {
            format!("{target}.wrap")
        } else {
            target.clone()
        };
        let fixed = Fixed::named(&target);
        let result = self.table.put(match target.as_str() {
            "int" => TypeData::Int,
            "float" => TypeData::Float,
            "char" => TypeData::Char,
            _ => TypeData::Fixed(fixed.expect("a number type")),
        });
        self.out.exprs[callee] = result;
        self.out.res[callee] = self.prelude_member(&target, member).map(Res::Def);
        if let Expr::Member { receiver, .. } = self.body.exprs[callee] {
            self.out.exprs[receiver] = result;
        }
        let [Arg::Value(value)] = args else {
            for arg in args {
                self.value(arg_expr(arg), None);
            }
            let message = if let [_] = args {
                format!("`{word}` takes one value, without `&` or a spread.")
            } else {
                format!("`{word}` takes 1 argument, and {} are given.", args.len())
            };
            self.error("argument-count", self.spans.exprs[id], message);
            return result;
        };
        if word == "char" {
            let int = self.table.put(TypeData::Int);
            self.value(*value, Some(int));
            self.literal_trap("char.construct", id, *value);
            return result;
        }
        let found = self.value(*value, None);
        let whole = target == "int" || fixed.is_some_and(Fixed::is_whole);
        let source = self.source(self.spans.exprs[*value]).to_owned();
        // The four rounding functions take a `float`, and an `f32` never converts by itself (NUM3).
        let rounded = if self.is_fixed(found) {
            format!("float({source})")
        } else {
            source
        };
        let found_text = self.shown(found);
        let message = match &self.table.values[found] {
            TypeData::Error | TypeData::Never => return result,
            TypeData::Float | TypeData::Fixed(Fixed::F32) if target == "int" => format!(
                "`int(x)` does not round a `{found_text}`. Write `Math.floor({rounded})`, `Math.ceil({rounded})`, `Math.trunc({rounded})` or `Math.round({rounded})`."
            ),
            TypeData::Float | TypeData::Fixed(Fixed::F32) if whole => format!(
                "`{word}(x)` does not round a `{found_text}`. Write `{word}(Math.trunc({rounded}))`."
            ),
            TypeData::Int | TypeData::Float | TypeData::Fixed(_) => {
                if let Some(fixed) = fixed
                    && whole
                    && member == "construct"
                    && let Some(literal) = self.literal_int(*value)
                    && !(fixed.range().0..=fixed.range().1).contains(&literal)
                {
                    self.error(
                        "always-traps",
                        self.spans.exprs[id],
                        "This always traps with `conversion out of range`.",
                    );
                }
                return result;
            }
            TypeData::String if matches!(target.as_str(), "int" | "float") => {
                format!("`{word}(x)` converts a number. To read a text write `{word}.parse(s)`.")
            }
            _ => format!("`{word}(x)` converts a number, and this value is a `{found_text}`."),
        };
        self.error("constraint-not-met", self.spans.exprs[*value], message);
        result
    }

    /// `Math.abs`, `Math.sign`, `Math.min` and `Math.max` on one number type (prelude-and-std, 4.5).
    fn exact_math(
        &mut self,
        receiver: ExprId,
        name: Symbol,
        callee: ExprId,
        args: &[Arg],
        id: ExprId,
    ) -> TypeId {
        let word = self.name(name).to_owned();
        let span = self.spans.exprs[id];
        let error = self.table.put(TypeData::Error);
        self.out.res[callee] = self.prelude_member("Math", &word).map(Res::Def);
        self.out.exprs[receiver] = error;
        self.out.exprs[callee] = error;
        // A literal takes the fixed width of the other arguments.
        let literal = |checker: &Self, arg: &Arg| {
            collections::numeric_literal(checker.body, arg_expr(arg)).is_some()
        };
        let mut found = vec![error; args.len()];
        for (arg, ty) in args.iter().zip(&mut found) {
            if !literal(self, arg) {
                *ty = self.value(arg_expr(arg), None);
            }
            if let Arg::Spread(_) = arg
                && let TypeData::Array(element) = self.table.values[*ty]
            {
                *ty = element;
            }
        }
        let fixed = found.iter().copied().find(|ty| self.is_fixed(*ty));
        for (arg, ty) in args.iter().zip(&mut found) {
            if literal(self, arg) {
                *ty = self.value(arg_expr(arg), fixed);
            }
        }
        let many = matches!(word.as_str(), "min" | "max");
        if many && let [Arg::Spread(array)] = args {
            let write = format!("{}.{word}()", self.text(*array));
            let mut diagnostic = diag(
                "argument-count",
                span,
                "The largest element of an array is `xs.max()`, and the smallest `xs.min()`; both give `null` for an empty array.",
            );
            let title = format!("Write `{write}`");
            diagnostic
                .fixes
                .push(fix(self.file, title, false, vec![(span, write)]));
            self.diagnostics.push(diagnostic);
            return error;
        }
        if args.len() != 1 && !many || many && args.len() < 2 {
            let takes = if many { "at least 2" } else { "1" };
            self.error(
                "argument-count",
                span,
                format!(
                    "This call takes {takes} arguments, and {} are given.",
                    args.len()
                ),
            );
            return error;
        }
        // `(a: N, b: N, ...more: N[])`: a spread stands after the first two arguments.
        for (position, arg) in args.iter().enumerate() {
            let value = arg_expr(arg);
            let (code, message) = match arg {
                Arg::Value(_) => continue,
                Arg::Mut(_) => ("amp-not-expected", "This argument is a value, without `&`."),
                Arg::Spread(_) if !many || position < 2 => (
                    "spread-argument",
                    "This parameter takes one value, without a spread.",
                ),
                Arg::Spread(_) => match self.table.values[self.out.exprs[value]] {
                    TypeData::Array(_) => continue,
                    TypeData::Error => return error,
                    _ => ("type-mismatch", "A spread argument needs an array value."),
                },
            };
            self.error(code, self.spans.exprs[value], message);
            return error;
        }
        let mut result = TypeData::Int;
        for (arg, ty) in args.iter().zip(&found) {
            if let Some(fixed) = fixed
                && *ty != fixed
                && self.is_number(*ty)
            {
                let message = self.fixed_width_message(*ty, fixed);
                self.error(
                    "fixed-width-mismatch",
                    self.spans.exprs[arg_expr(arg)],
                    message,
                );
                return error;
            }
            match self.table.values[*ty] {
                TypeData::Fixed(_) | TypeData::Int | TypeData::Never => {}
                TypeData::Float => result = TypeData::Float,
                TypeData::Error => return error,
                _ => {
                    let message = format!(
                        "`Math.{word}` takes numbers, and this value is a `{}`.",
                        self.shown(*ty)
                    );
                    self.error(
                        "constraint-not-met",
                        self.spans.exprs[arg_expr(arg)],
                        message,
                    );
                    return error;
                }
            }
        }
        let result = fixed.unwrap_or_else(|| self.table.put(result));
        for (arg, ty) in args.iter().zip(found) {
            if let Arg::Value(value) = *arg {
                self.out.exprs[value] = self.coerce(value, ty, result);
            }
        }
        result
    }

    /// A member that `Math` has in TypeScript and not here (SYN14).
    fn unknown_math(&mut self, word: &str, id: ExprId) -> TypeId {
        let (message, note) = match word {
            "pow" => ("A power is the operator `**`: `a ** b`.".to_owned(), None),
            "fround" => (
                "A conversion is a call of the type: `f32(x)`.".to_owned(),
                None,
            ),
            "imul" | "clz32" => (
                "Multiply in a fixed-width type: `i32(a) * i32(b)`. Canoa 0.1 has no bit count."
                    .to_owned(),
                None,
            ),
            "random" => (
                "Canoa 0.1 has no random numbers.".to_owned(),
                Some("`std:random` comes in a later release."),
            ),
            "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "expm1" | "log1p" => (
                format!("Canoa 0.1 has no `Math.{word}`."),
                Some("It comes in a later release."),
            ),
            "f16round" | "sumPrecise" => (
                format!("Canoa 0.1 has no `f16` type and no `Math.{word}`."),
                None,
            ),
            _ => (format!("`Math` has no member `{word}`."), None),
        };
        let mut diagnostic = diag("unknown-member", self.spans.exprs[id], message);
        diagnostic.notes.extend(note.map(Into::into));
        self.diagnostics.push(diagnostic);
        self.table.put(TypeData::Error)
    }

    /// The calls of SYN14 that a method of `string` has in TypeScript and not here.
    fn typescript_text_call(
        &self,
        key: &str,
        call: ExprId,
        callee: ExprId,
        args: &[Arg],
    ) -> Option<Diagnostic> {
        let word = key.strip_prefix("string.")?;
        if !matches!(self.body.exprs[callee], Expr::Member { .. }) {
            return None;
        }
        let text = |arg: &Arg| self.source(self.spans.exprs[arg_expr(arg)]);
        let s = self.receiver_source(callee);
        let (code, message, write) = match (word, args) {
            ("split", [Arg::Value(t)])
                if matches!(&self.body.exprs[*t], Expr::Lit(Lit::Str(value)) if value.is_empty())
                    || matches!(&self.body.exprs[*t], Expr::Template(parts) if parts.is_empty()) =>
            {
                let write = format!("{s}.chars()");
                let message =
                    format!("`split(\"\")` is not the list of scalars in Canoa: write `{write}`.");
                ("ts-string-split-empty", message, Some(write))
            }
            ("split", [t, n]) => {
                let write = format!("{s}.split({}).slice(0, {})", text(t), text(n));
                let message = format!("`split` takes one argument in Canoa: write `{write}`.");
                ("argument-count", message, Some(write))
            }
            ("includes" | "startsWith", [t, p]) => {
                let write = format!("{s}.slice({}).{word}({})", text(p), text(t));
                let message = format!("`{word}` takes one argument in Canoa: write `{write}`.");
                ("argument-count", message, Some(write))
            }
            ("endsWith", [t, p]) => {
                let write = format!("{s}.slice(0, {}).endsWith({})", text(p), text(t));
                let message = format!("`endsWith` takes one argument in Canoa: write `{write}`.");
                ("argument-count", message, Some(write))
            }
            ("indexOf", [t, p]) => {
                let (t, p) = (text(t), text(p));
                let message = format!(
                    "`indexOf` takes one argument in Canoa: write `{s}.slice({p}).indexOf({t})`, whose result counts from `{p}`."
                );
                ("argument-count", message, None)
            }
            ("lastIndexOf", [t, p]) => {
                let (t, p) = (text(t), text(p));
                let message = format!(
                    "`lastIndexOf` takes one argument in Canoa: write `{s}.slice(0, {p} + {t}.count()).lastIndexOf({t})`."
                );
                ("argument-count", message, None)
            }
            _ => return None,
        };
        let span = self.spans.exprs[call];
        let mut diagnostic = diag(code, span, message);
        if let Some(write) = write {
            let title = format!("Write `{write}`");
            diagnostic
                .fixes
                .push(fix(self.file, title, false, vec![(span, write)]));
        }
        Some(diagnostic)
    }
    /// The member `word` of the `impl`s of a type. `std:http` has a static function and a method with one name
    /// (prelude 19.3), and the form of the call chooses.
    fn user_type_member(&self, def: DefId, word: &str, method: bool) -> Option<DefId> {
        if def.file.is_declaration()
            && def.file != crate::HTTP_FILE
            && self.sigs.prelude_task != Some(def)
        {
            return None;
        }
        let found = self.sigs.defs.iter().filter_map(|(id, sig)| {
            let owner = sig.owner?;
            (id.file == def.file
                && sig.name.as_ref() == word
                && !self.sigs.twins.contains_key(id)
                && matches!(
                    &self.sigs.defs.get(&owner)?.kind,
                    DefKind::Impl { target: Some(Ty::Named(target, _)), .. }
                    if *target == def
                ))
            .then_some(*id)
        });
        found.min_by_key(|id| {
            let receiver = matches!(
                self.sigs.defs[id].kind,
                DefKind::Fn {
                    receiver: Some(_),
                    ..
                }
            );
            (receiver != method, *id)
        })
    }
    fn user_function_for_value(&self, word: &str) -> Option<DefId> {
        if self.scopes.names().any(|sym| self.name(sym) == word) {
            return None;
        }
        match self.sigs.scopes.get(&self.file)?.get(word)?.first() {
            Some(Binding::Def(def))
                if matches!(
                    self.sigs.defs[def].kind,
                    DefKind::Fn {
                        receiver: None,
                        intrinsic: None,
                        ..
                    }
                ) =>
            {
                Some(*def)
            }
            _ => None,
        }
    }
    fn prelude_type(&self, name: &str) -> Option<DefId> {
        self.sigs.defs.iter().find_map(|(id, sig)| {
            (id.file.is_declaration()
                && sig.name.as_ref() == name
                && matches!(sig.kind, DefKind::Opaque { .. }))
            .then_some(*id)
        })
    }
    fn prelude_member(&self, owner: &str, name: &str) -> Option<DefId> {
        self.sigs.defs.iter().find_map(|(id, sig)| {
            let parent = sig.owner.and_then(|id| self.sigs.defs.get(&id));
            (id.file.is_declaration()
                && sig.name.as_ref() == name
                && parent.is_some_and(|p| p.name.as_ref() == owner)
                && !matches!(&sig.kind, DefKind::Fn { intrinsic: Some(key), .. }
                    if key.ends_with(".cmp")))
            .then_some(*id)
        })
    }
    /// `sort` or `toSorted` of an array with a comparator.
    fn comparator_member(&self, word: &str) -> Option<DefId> {
        self.sigs.defs.iter().find_map(|(id, sig)| {
            matches!(&sig.kind, DefKind::Fn { intrinsic: Some(key), .. }
                if key.strip_prefix("array.").and_then(|key| key.strip_suffix(".cmp")) == Some(word))
            .then_some(*id)
        })
    }
    fn array_filled(&self, callee: ExprId) -> Option<DefId> {
        let Expr::Member {
            receiver,
            name,
            optional: false,
        } = self.body.exprs[callee]
        else {
            return None;
        };
        let Expr::Name(owner) = self.body.exprs[receiver] else {
            return None;
        };
        if self.name(owner) != "Array"
            || self.name(name) != "filled"
            || self.scopes.contains(owner)
            || matches!(self.out.res[receiver], Some(Res::Local(_)))
        {
            return None;
        }
        let def = self.prelude_member("Array", "filled")?;
        if let Some(bindings) = self
            .sigs
            .scopes
            .get(&self.file)
            .and_then(|scope| scope.get("Array"))
        {
            // Constraint-specific prelude impls share the Array namespace.
            // Any source binding still shadows that namespace.
            if bindings.iter().any(|binding| {
                !matches!(binding,
                    Binding::Def(id) if id.file == def.file
                        && self.sigs.defs[id].name.as_ref() == "Array"
                        && matches!(self.sigs.defs[id].kind, DefKind::Impl { .. })
                )
            }) {
                return None;
            }
        }
        Some(def)
    }
    fn filled_call(
        &mut self,
        callee: ExprId,
        args: Vec<Arg>,
        type_args: &[crate::TypeExprId],
        id: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        let def = self
            .array_filled(callee)
            .expect("static filled constructor");
        let error = self.table.put(TypeData::Error);
        let int = self.table.put(TypeData::Int);
        if args.len() != 2 {
            self.error(
                "argument-count",
                self.spans.exprs[id],
                "Array.filled takes two arguments: count and value.",
            );
        }
        if type_args.len() > 1 {
            self.error(
                "type-argument-count",
                self.spans.exprs[id],
                "Array.filled takes one type argument.",
            );
        }
        let mut element = type_args.first().map(|ty| self.local_type(*ty));
        if element.is_none() {
            let expected = expected.map(|ty| match self.table.values[ty] {
                TypeData::Optional(inner) => inner,
                _ => ty,
            });
            element = expected.and_then(|ty| match self.table.values[ty] {
                TypeData::Array(element) => Some(element),
                TypeData::Error => Some(error),
                _ => None,
            });
        }
        if let Some(count) = args.first() {
            self.literal_trap("array.filled", id, arg_expr(count));
        }
        for (position, argument) in args.iter().enumerate() {
            let value = arg_expr(argument);
            if !matches!(argument, Arg::Value(_)) {
                let (code, message) = if matches!(argument, Arg::Mut(_)) {
                    ("amp-not-expected", "This argument is a value, without `&`.")
                } else {
                    (
                        "spread-argument",
                        "This parameter takes one value, without a spread.",
                    )
                };
                self.error(code, self.spans.exprs[value], message);
                self.value(value, None);
                if position == 1 {
                    element = Some(error);
                }
                continue;
            }
            let want = if position == 0 {
                Some(int)
            } else if position == 1 {
                element
            } else {
                Some(error)
            };
            if position == 1
                && want.is_none()
                && (self.empty_array(value)
                    || matches!(self.body.exprs[value], Expr::Lit(Lit::Null)))
            {
                self.error(
                    "cannot-infer",
                    self.spans.exprs[id],
                    "Cannot infer the element type. Write it: `Array.filled<int>(count, value)`.",
                );
                element = Some(error);
                self.value(value, Some(error));
            } else {
                let ty = self.value(value, want);
                if position == 1 {
                    element = Some(element.unwrap_or(ty));
                }
            }
        }
        let element = element.unwrap_or(error);
        let array = self.table.put(TypeData::Array(element));
        let function = self.table.put(TypeData::Fn {
            params: vec![int, element].into_boxed_slice(),
            result: array,
            is_async: false,
        });
        self.out.exprs[callee] = function;
        self.out.uncoerced[callee] = function;
        self.out.res[callee] = Some(Res::Def(def));
        self.out.res[id] = Some(Res::Def(def));
        self.event(id, EventKind::Call);
        array
    }

    pub(super) fn is_hashable(&self, ty: TypeId) -> bool {
        match &self.table.values[ty] {
            TypeData::Error
            | TypeData::Never
            | TypeData::Bool
            | TypeData::Int
            | TypeData::Char
            | TypeData::String => true,
            TypeData::Fixed(fixed) => !matches!(fixed, crate::Fixed::F32),
            TypeData::Named(def, _) => {
                matches!(
                    &self.sigs.defs[def].kind,
                    DefKind::Enum { variants, .. }
                        if variants.iter().all(|variant| variant.fields.is_empty())
                )
            }
            TypeData::Param(index) => self.parameter_bound(*index, 1),
            _ => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn collection_constructor_call(
        &mut self,
        kind: &str,
        callee: ExprId,
        args: Vec<Arg>,
        type_args: &[crate::TypeExprId],
        id: ExprId,
        optional: bool,
        expected: Option<TypeId>,
    ) -> TypeId {
        let span = self.spans.exprs[id];
        let error = self.table.put(TypeData::Error);
        let expected = expected.map(|ty| match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        });
        if kind == "TextWriter" {
            if !type_args.is_empty() {
                self.error(
                    "type-argument-count",
                    self.spans.exprs[callee],
                    "`TextWriter` takes no type arguments.",
                );
            }
            if !args.is_empty() {
                self.error(
                    "argument-count",
                    span,
                    format!(
                        "`TextWriter` takes 0 arguments, and {} are given.",
                        args.len()
                    ),
                );
            }
            for arg in &args {
                self.value(arg_expr(arg), None);
            }
            let result = self.table.put(TypeData::TextWriter);
            return self.constructed(kind, callee, Box::new([]), result, id);
        }
        let need_targs = if kind == "Map" { 2 } else { 1 };
        if !type_args.is_empty() && type_args.len() != need_targs {
            self.error(
                "type-argument-count",
                self.spans.exprs[callee],
                format!(
                    "`{kind}` takes {need_targs} type arguments; {} are given.",
                    type_args.len()
                ),
            );
        }
        if args.len() > 1 {
            self.error(
                "argument-count",
                span,
                format!(
                    "`{kind}` takes at most 1 argument, and {} are given.",
                    args.len()
                ),
            );
        }
        let resolved_targs: Vec<TypeId> = type_args.iter().map(|&ty| self.local_type(ty)).collect();
        if kind == "Map" {
            let expected_kv = expected.and_then(|t| match self.table.values[t] {
                TypeData::Map(k, v) => Some((k, v)),
                TypeData::Error => Some((error, error)),
                _ => None,
            });
            let (mut k, mut v) = if resolved_targs.len() >= 2 {
                (resolved_targs[0], resolved_targs[1])
            } else if let Some((ek, ev)) = expected_kv {
                (ek, ev)
            } else {
                (error, error)
            };
            if let Some(arg) = args.into_iter().next() {
                let expr_id = arg_expr(&arg);
                if !matches!(arg, Arg::Value(_)) {
                    self.error(
                        if matches!(arg, Arg::Mut(_)) {
                            "amp-not-expected"
                        } else {
                            "spread-argument"
                        },
                        self.spans.exprs[expr_id],
                        "This parameter takes one value, without `&` or spread.",
                    );
                }
                let want = (k != error && v != error).then(|| {
                    let pair = self.table.put(TypeData::Tuple(vec![k, v].into()));
                    self.table.put(TypeData::Array(pair))
                });
                let in_first_pass = self.typing.first_pass;
                self.typing.first_pass |= want.is_none();
                let mut got = self.value(expr_id, want);
                self.typing.first_pass = in_first_pass;
                if want.is_none()
                    && let TypeData::Array(elem) = self.table.values[got]
                    && let TypeData::Array(part) = self.table.values[elem]
                {
                    // `[1, 2]` alone is an `int[]`; as an entry it is the pair `[int, int]`.
                    let pair = self.table.put(TypeData::Tuple(Box::new([part, part])));
                    let pairs = self.table.put(TypeData::Array(pair));
                    if in_first_pass {
                        self.typing.left_out += 1;
                        got = pairs;
                    } else {
                        got = self.value(expr_id, Some(pairs));
                    }
                } else if want.is_none() && !in_first_pass {
                    got = self.value(expr_id, None);
                }
                if k == error && v == error {
                    match self.table.values[got] {
                        TypeData::Array(elem)
                            if let TypeData::Tuple(parts) = &self.table.values[elem]
                                && parts.len() == 2 =>
                        {
                            k = parts[0];
                            v = parts[1];
                        }
                        TypeData::Error => {}
                        _ => self.not_a_collection_source(kind, expr_id, got),
                    }
                }
            } else if resolved_targs.is_empty() && expected_kv.is_none() {
                self.error(
                    "cannot-infer",
                    span,
                    "Cannot infer the type arguments of `Map`. Write `Map<K, V>()`.",
                );
            }
            let given = expected_kv.is_some_and(|(k, _)| k != error) && resolved_targs.is_empty();
            if k != error && self.unhashable(id, k, given) {
                self.error(
                    "constraint-not-met",
                    span,
                    "`Map` needs a `Hashable` key type.",
                );
            }
            let result = self.table.put(TypeData::Map(k, v));
            let pair = self.table.put(TypeData::Tuple(vec![k, v].into()));
            let entries_ty = self.table.put(TypeData::Array(pair));
            let _ = optional;
            return self.constructed(kind, callee, Box::new([entries_ty]), result, id);
        }
        let expected_t = expected.and_then(|t| match self.table.values[t] {
            TypeData::Set(inner) => Some(inner),
            TypeData::Error => Some(error),
            _ => None,
        });
        let mut elem = if !resolved_targs.is_empty() {
            resolved_targs[0]
        } else if let Some(et) = expected_t {
            et
        } else {
            error
        };
        if let Some(arg) = args.into_iter().next() {
            let expr_id = arg_expr(&arg);
            if !matches!(arg, Arg::Value(_)) {
                self.error(
                    if matches!(arg, Arg::Mut(_)) {
                        "amp-not-expected"
                    } else {
                        "spread-argument"
                    },
                    self.spans.exprs[expr_id],
                    "This parameter takes one value, without `&` or spread.",
                );
            }
            let want = (elem != error).then(|| self.table.put(TypeData::Array(elem)));
            let got = self.value(expr_id, want);
            if elem == error {
                match self.table.values[got] {
                    TypeData::Array(inner) => elem = inner,
                    TypeData::Error => {}
                    _ => self.not_a_collection_source(kind, expr_id, got),
                }
            }
        } else if resolved_targs.is_empty() && expected_t.is_none() {
            self.error(
                "cannot-infer",
                span,
                "Cannot infer the type argument of `Set`. Write `Set<T>()`.",
            );
        }
        let given = expected_t.is_some_and(|ty| ty != error) && resolved_targs.is_empty();
        if elem != error && self.unhashable(id, elem, given) {
            self.error(
                "constraint-not-met",
                span,
                "`Set` needs a `Hashable` element type.",
            );
        }
        let result = self.table.put(TypeData::Set(elem));
        let values_ty = self.table.put(TypeData::Array(elem));
        self.constructed(kind, callee, Box::new([values_ty]), result, id)
    }
    /// Whether `Map(...)` or `Set(...)` has a key without `Hashable`. A `given` type has its own error where it is written,
    /// but a generic call also gives back the type that it found in this expression before.
    fn unhashable(&mut self, id: ExprId, key: TypeId, given: bool) -> bool {
        if !given {
            if self.is_hashable(key) {
                self.own_unhashable.remove(&id);
            } else {
                self.own_unhashable.insert(id);
            }
        }
        self.own_unhashable.contains(&id)
    }
    /// `Map(...)` and `Set(...)` with a value that is no array of entries or elements.
    fn not_a_collection_source(&mut self, kind: &str, value: ExprId, got: TypeId) {
        let source = if kind == "Map" {
            "an array of pairs `[key, value]`"
        } else {
            "an array"
        };
        let found = self.shown(got);
        self.error(
            "type-mismatch",
            self.spans.exprs[value],
            format!("`{kind}(...)` takes {source}, found `{found}`."),
        );
    }
    /// The call of the constructor of a prelude type, which gives `result`.
    fn constructed(
        &mut self,
        kind: &str,
        callee: ExprId,
        params: Box<[TypeId]>,
        result: TypeId,
        id: ExprId,
    ) -> TypeId {
        let fn_ty = self.table.put(TypeData::Fn {
            params,
            result,
            is_async: false,
        });
        self.out.exprs[callee] = fn_ty;
        self.out.uncoerced[callee] = fn_ty;
        if let Some(def) = self.prelude_type(kind) {
            self.out.res[callee] = Some(Res::Def(def));
            self.out.res[id] = Some(Res::Def(def));
        }
        self.event(id, EventKind::Call);
        result
    }
    /// A call resolves to its function, but a function that the call gives is another one.
    fn resolve_call(&mut self, id: ExprId, callee: ExprId, result: TypeId) {
        let given = match self.table.values[result] {
            TypeData::Optional(inner) => inner,
            _ => result,
        };
        if !matches!(self.table.values[given], TypeData::Fn { .. }) {
            self.out.res[id] = self.out.res[callee];
        }
    }
    fn call(
        &mut self,
        callee: ExprId,
        args: Vec<Arg>,
        type_args: &[crate::TypeExprId],
        id: ExprId,
        optional: bool,
        expected: Option<TypeId>,
    ) -> TypeId {
        let span = self.spans.exprs[id];
        // The type of the method can stay while the type of the receiver changes, and the call reads both.
        if let Expr::Member { receiver, .. } = self.body.exprs[callee] {
            self.typing.depend(Some(id.index()), receiver.index());
        }
        if self.prelude_name(callee, &CONVERSIONS) {
            return self.conversion(callee, &args, id);
        }
        if let Expr::Member { receiver, name, .. } = self.body.exprs[callee]
            && self.name(name) == "wrap"
            && self.prelude_name(receiver, &CONVERSIONS[3..11])
        {
            return self.conversion(callee, &args, id);
        }
        if let Expr::Member { receiver, name, .. } = self.body.exprs[callee]
            && matches!(self.name(name), "abs" | "sign" | "min" | "max")
            && self.prelude_name(receiver, &["Math"])
        {
            return self.exact_math(receiver, name, callee, &args, id);
        }
        self.note_then(callee);
        let outer_callee = self.callee.replace(callee);
        let expected = expected.or_else(|| self.partial_result_type(id));
        if let Expr::Name(name) = self.body.exprs[callee]
            && matches!(self.name(name), "Map" | "Set" | "TextWriter")
            && !self.scopes.contains(name)
            && self
                .sigs
                .scopes
                .get(&self.file)
                .and_then(|scope| scope.get(self.name(name)))
                .is_none_or(|bindings| {
                    bindings
                        .iter()
                        .all(|b| matches!(b, Binding::Def(def) if def.file.is_declaration()))
                })
        {
            let kind_name = self.name(name).to_owned();
            let result = self.collection_constructor_call(
                &kind_name, callee, args, type_args, id, optional, expected,
            );
            self.callee = outer_callee;
            return result;
        }
        // The value of a variant is the enum itself, also where an optional of it is expected.
        let context = matches!(self.body.exprs[callee], Expr::Variant(_))
            .then_some(expected)
            .flatten()
            .map(|ty| match self.table.values[ty] {
                TypeData::Optional(inner) => inner,
                _ => ty,
            });
        let outer_called = std::mem::replace(&mut self.called_for, expected);
        let ty = self.value(callee, context);
        self.called_for = outer_called;
        let ty = self.chain_input(id, callee, ty, optional);
        self.callee = outer_callee;
        if self.is_foreign(ty) {
            return self.foreign_call(id, &args, type_args);
        }
        let (ty, checked_arguments) = if matches!(self.table.values[ty], TypeData::Error) {
            (ty, FxHashMap::default())
        } else {
            self.instantiate_call(callee, &args, type_args, id, expected, ty)
        };
        let ty = self.waited_call(id, ty);
        if matches!(self.table.values[ty], TypeData::Error) {
            for a in args {
                self.value(arg_expr(&a), Some(ty));
            }
            return ty;
        }
        if let Some(Res::Variant(def, variant)) = self.out.res[callee] {
            let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind else {
                unreachable!()
            };
            let fields = variants[variant as usize].fields.clone();
            let result = match self.table.values[ty] {
                TypeData::Fn { result, .. } => result,
                _ => ty,
            };
            let arguments = match &self.table.values[result] {
                TypeData::Named(_, arguments) => arguments.clone(),
                _ => Box::new([]),
            };
            let unit_success = self.sigs.prelude_result == Some(def)
                && variant == 0
                && arguments
                    .first()
                    .is_some_and(|ty| matches!(self.table.values[*ty], TypeData::Void));
            let fields = if unit_success { Vec::new() } else { fields };
            let generic = matches!(&self.sigs.defs[&def].kind, DefKind::Enum { type_params, .. } if !type_params.is_empty());
            if unit_success
                || !fields.is_empty()
                || generic && !type_args.is_empty() && args.is_empty()
            {
                if args.len() != fields.len() {
                    self.error(
                        "variant-args",
                        span,
                        format!(
                            "This variant takes {} arguments, and {} are given.",
                            fields.len(),
                            args.len()
                        ),
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    let value = arg_expr(arg);
                    if !matches!(arg, Arg::Value(_)) {
                        self.error(
                            if matches!(arg, Arg::Mut(_)) {
                                "amp-not-expected"
                            } else {
                                "spread-argument"
                            },
                            self.spans.exprs[value],
                            "A payload field takes one value argument.",
                        );
                        self.value(value, None);
                        continue;
                    }
                    let expected = fields.get(index).map(|field| {
                        let template = self.table.ty(&field.ty);
                        self.substitute_type(template, &arguments)
                    });
                    if let Some(&found) = checked_arguments.get(&value) {
                        let converted =
                            expected.map_or(found, |want| self.coerce(value, found, want));
                        self.out.exprs[value] = converted;
                    } else {
                        self.value(value, expected);
                    }
                }
                self.out.res[id] = Some(Res::Variant(def, variant));
                return result;
            }
            let mut diagnostic = diag(
                "variant-args",
                span,
                "A variant without a payload is written without parentheses.",
            );
            let suffix = Span::new(self.spans.exprs[callee].end, span.end);
            if args.is_empty()
                && type_args.is_empty()
                && self.hir.text[suffix.start as usize..suffix.end as usize].trim() == "()"
            {
                diagnostic.fixes.push(fix(
                    self.file,
                    "Remove the parentheses",
                    true,
                    vec![(suffix, String::new())],
                ));
            }
            self.diagnostics.push(diagnostic);
            let error = self.table.put(TypeData::Error);
            for arg in args {
                self.value(arg_expr(&arg), Some(error));
            }
            return error;
        }
        let TypeData::Fn { params, result, .. } = self.table.values[ty].clone() else {
            let array_length = if let Expr::Member { receiver, name, .. } = self.body.exprs[callee]
            {
                let receiver = match self.table.values[self.out.exprs[receiver]] {
                    TypeData::Optional(inner) => inner,
                    _ => self.out.exprs[receiver],
                };
                self.name(name) == "length"
                    && matches!(self.table.values[receiver], TypeData::Array(_))
            } else {
                false
            };
            let property = array_length
                || matches!(self.out.res[callee],Some(Res::Def(def)) if matches!(&self.sigs.defs[&def].kind,DefKind::Fn {marks,..} if marks.0 & (1<<4) != 0));
            if property {
                let suffix = Span::new(self.spans.exprs[callee].end, self.spans.exprs[id].end);
                let property_name = match self.body.exprs[callee] {
                    Expr::Member { name, .. } => self.name(name).to_owned(),
                    _ => self.text(callee),
                };
                let mut diagnostic = diag(
                    "property-call",
                    suffix,
                    format!(
                        "`{property_name}` is a property. Write `{}` without `()`.",
                        self.text(callee)
                    ),
                );
                let empty = args.is_empty() && type_args.is_empty();
                if !empty
                    || self.hir.text[suffix.start as usize..suffix.end as usize].trim() == "()"
                {
                    diagnostic.fixes.push(fix(
                        self.file,
                        "Read the property",
                        empty,
                        vec![(suffix, String::new())],
                    ));
                }
                self.diagnostics.push(diagnostic);
            } else {
                self.error(
                    "not-callable",
                    self.spans.exprs[callee],
                    format!(
                        "`{}` is a `{}` and cannot be called.",
                        self.text(callee),
                        self.shown(ty)
                    ),
                );
            }
            let error = self.table.put(TypeData::Error);
            for arg in args {
                self.value(arg_expr(&arg), Some(error));
            }
            return error;
        };
        let def = match self.out.res[callee] {
            Some(Res::Def(def)) => Some(def),
            _ => None,
        };
        let intrinsic = def.and_then(|def| match &self.sigs.defs[&def].kind {
            DefKind::Fn { intrinsic, .. } => intrinsic.as_deref(),
            _ => None,
        });
        if let Some(def) = def
            && let DefKind::Fn { params, .. } = &self.sigs.defs[&def].kind
        {
            for (param, arg) in params.iter().zip(&args) {
                if param.marks.0 & 1 != 0
                    && let Arg::Value(callback) = arg
                {
                    self.called.insert(*callback);
                    if intrinsic.is_some_and(|key| key.ends_with(".cmp")) {
                        self.comparators.insert(*callback);
                    }
                }
            }
        }
        if matches!(
            intrinsic,
            Some(
                "result.map"
                    | "result.mapErr"
                    | "array.reduce"
                    | "array.sortBy"
                    | "array.map"
                    | "array.flatMap"
            )
        ) && args.iter().any(|arg| !matches!(arg, Arg::Value(_)))
        {
            for (n, arg) in args.iter().enumerate() {
                if !matches!(arg, Arg::Value(_)) {
                    self.argument_form(arg);
                }
                self.value(arg_expr(arg), params.get(n).copied());
            }
            if intrinsic == Some("array.sortBy")
                && let Expr::Member { receiver, .. } = self.body.exprs[callee]
            {
                self.write_place(receiver, true);
            }
            self.callee = outer_callee;
            return self.table.put(TypeData::Error);
        }
        if matches!(intrinsic, Some("result.map" | "result.mapErr")) && args.len() == 1 {
            let argument = arg_expr(&args[0]);
            let position = usize::from(intrinsic == Some("result.mapErr"));
            // `try` converts the error itself, so the function does not give the type of the new error.
            let expected = expected.filter(|_| {
                position == 0
                    || self.typing.contexts[id.index()]
                        .partial_result
                        .is_none_or(|partial| !self.is_core_error(partial.error))
            });
            let prelude_result = self.sigs.prelude_result;
            let wanted = self.callback_type(type_args, id, expected, |ty| match ty {
                TypeData::Named(def, arguments) if prelude_result == Some(*def) => {
                    arguments.get(position).copied()
                }
                _ => None,
            });
            let mapped = self.callback_result(argument, params[0], wanted, id, expected);
            self.callee = outer_callee;
            let TypeData::Named(def, mut arguments) = self.table.values[result].clone() else {
                return result;
            };
            if matches!(self.table.values[mapped], TypeData::Error) {
                return mapped;
            }
            if position == 1 && matches!(self.table.values[mapped], TypeData::Void) {
                self.error(
                    "type-mismatch",
                    self.spans.exprs[argument],
                    "The callback of `mapErr` returns the new error, and this one returns nothing.",
                );
                return self.table.put(TypeData::Error);
            }
            arguments[position] = mapped;
            return self.table.put(TypeData::Named(def, arguments));
        }
        if intrinsic == Some("array.reduce") && args.len() == 2 {
            let start = arg_expr(&args[1]);
            let literal = collections::numeric_literal(self.body, start).is_some();
            let expected = expected.filter(|&ty| {
                literal && !self.takes_values(ty) || self.generic_context_form(start)
            });
            let whole = expected;
            let wanted = self.callback_type(type_args, id, expected, |_| whole);
            let found = self.value(start, wanted);
            let start = wanted.unwrap_or(found);
            let TypeData::Fn {
                params: callback, ..
            } = self.table.values[params[0]].clone()
            else {
                unreachable!()
            };
            let wanted = self.table.put(TypeData::Fn {
                params: vec![start, callback[1], callback[2]].into(),
                result: start,
                is_async: false,
            });
            self.value(arg_expr(&args[0]), Some(wanted));
            self.callee = outer_callee;
            return start;
        }
        if intrinsic == Some("array.sortBy") && args.len() == 1 {
            let argument = arg_expr(&args[0]);
            let wanted = self.callback_type(type_args, id, None, |_| None);
            let key = self.callback_result(argument, params[0], wanted, id, None);
            if let Some(reason) = self.ordering_problem(key) {
                self.error(
                    "constraint-not-met",
                    self.spans.exprs[argument],
                    format!("The key needs `Comparable`: {reason}."),
                );
            }
            if let Expr::Member { receiver, .. } = self.body.exprs[callee] {
                self.write_place(receiver, true);
            }
            self.call_accesses(callee, &args, &[], true);
            self.callee = outer_callee;
            return result;
        }
        if matches!(intrinsic, Some("array.map" | "array.flatMap")) && args.len() == 1 {
            let argument = arg_expr(&args[0]);
            let flat = intrinsic == Some("array.flatMap");
            let expected = expected
                .filter(|&ty| !self.spreads.contains(&id) || self.enum_reaches(argument, ty, flat));
            let expected = expected.map(|ty| self.nonoptional(ty));
            let wanted = self.callback_type(type_args, id, expected, |ty| match ty {
                TypeData::Array(element) => Some(*element),
                _ => None,
            });
            let wanted = match wanted {
                Some(element) if flat => Some(self.table.put(TypeData::Array(element))),
                wanted => wanted,
            };
            let mapped = self.callback_result(argument, params[0], wanted, id, expected);
            self.callee = outer_callee;
            if !flat && matches!(self.table.values[mapped], TypeData::Void) {
                let mut diagnostic = diag(
                    "void-value",
                    self.spans.exprs[argument],
                    "The callback of `map` returns nothing, and an array has no `void` elements.",
                );
                let span = self.spans.exprs[callee];
                diagnostic.fixes.push(fix(
                    self.file,
                    "Use `forEach`",
                    false,
                    vec![(Span::new(span.end - 3, span.end), "forEach".into())],
                ));
                self.diagnostics.push(diagnostic);
            }
            let void = matches!(self.table.values[mapped], TypeData::Void);
            return if matches!(self.table.values[mapped], TypeData::Error) || void && !flat {
                self.table.put(TypeData::Error)
            } else if flat {
                if matches!(self.table.values[mapped], TypeData::Array(_)) {
                    mapped
                } else {
                    self.error(
                        "type-mismatch",
                        self.spans.exprs[argument],
                        "The callback of `flatMap` returns an array.",
                    );
                    self.table.put(TypeData::Error)
                }
            } else {
                self.table.put(TypeData::Array(mapped))
            };
        }
        if matches!(
            intrinsic,
            Some("array.push" | "array.unshift" | "array.splice" | "array.concat")
        ) {
            let Expr::Member { receiver, .. } = self.body.exprs[callee] else {
                unreachable!()
            };
            if intrinsic != Some("array.concat") {
                self.write_place(receiver, true);
            }
            let fixed = if intrinsic == Some("array.splice") {
                2
            } else {
                0
            };
            let array = *params.last().expect("array rest parameter");
            let TypeData::Array(element) = self.table.values[array] else {
                unreachable!()
            };
            let count = args.len();
            if fixed != 0 && count == 0 {
                self.error("argument-count", span, "This call needs a start argument.");
            }
            for (position, argument) in args.into_iter().enumerate() {
                if position < fixed {
                    let value = arg_expr(&argument);
                    if matches!(argument, Arg::Value(_)) {
                        self.value(value, Some(params[position]));
                    } else {
                        let (code, message) = if matches!(argument, Arg::Mut(_)) {
                            ("amp-not-expected", "This argument is a value, without `&`.")
                        } else {
                            (
                                "spread-argument",
                                "This parameter takes one value, without a spread.",
                            )
                        };
                        self.error(code, self.spans.exprs[value], message);
                        self.value(value, None);
                    }
                    continue;
                }
                match argument {
                    Arg::Value(value) => {
                        self.parts.insert(value);
                        self.value(value, Some(element));
                    }
                    Arg::Spread(value) => {
                        if position + 1 != count {
                            self.error(
                                "spread-argument",
                                self.spans.exprs[value],
                                "A rest spread must be the last argument.",
                            );
                        }
                        self.spreads.insert(value);
                        self.value(value, Some(array));
                    }
                    Arg::Mut(value) => {
                        self.value(value, Some(element));
                        self.error(
                            "amp-not-expected",
                            self.spans.exprs[value],
                            "This argument is a value, without `&`.",
                        );
                    }
                }
            }
            self.resolve_call(id, callee, result);
            self.event(id, EventKind::Call);
            return result;
        }
        if let Some(def) = def
            && matches!(
                self.sigs.defs[&def].kind,
                DefKind::Fn {
                    receiver: Some(crate::Written::Mut),
                    ..
                }
            )
            && let Expr::Member { receiver, .. } = self.body.exprs[callee]
        {
            self.write_place(receiver, true);
        }
        if matches!(
            intrinsic,
            Some("array.includes" | "array.indexOf" | "array.lastIndexOf")
        ) && let Some(reason) = self.equality_problem(params[0])
        {
            self.error(
                "operator-types",
                span,
                format!("The array element needs `Equatable`: {reason}."),
            );
        }
        if matches!(
            intrinsic,
            Some("array.sort" | "array.toSorted" | "array.min" | "array.max")
        ) && let Expr::Member { receiver, .. } = self.body.exprs[callee]
        {
            let ty = self.out.exprs[receiver];
            let ty = if let TypeData::Optional(inner) = self.table.values[ty] {
                inner
            } else {
                ty
            };
            if let TypeData::Array(element) = self.table.values[ty]
                && let Some(reason) = self.ordering_problem(element)
            {
                self.error(
                    "constraint-not-met",
                    span,
                    format!("The array element needs `Comparable`: {reason}."),
                );
            }
        }
        if intrinsic == Some("array.join")
            && let Expr::Member { receiver, .. } = self.body.exprs[callee]
        {
            let ty = self.out.exprs[receiver];
            let ty = if let TypeData::Optional(inner) = self.table.values[ty] {
                inner
            } else {
                ty
            };
            if let TypeData::Array(element) = self.table.values[ty]
                && !matches!(
                    self.table.values[element],
                    TypeData::Bool
                        | TypeData::Int
                        | TypeData::Float
                        | TypeData::String
                        | TypeData::Char
                        | TypeData::Fixed(_)
                        | TypeData::Error
                        | TypeData::Never
                )
            {
                self.error("constraint-not-met", span, "The array element needs `Joinable`: a string, char, bool or number. Format other values as strings before joining them.");
            }
        }
        let mut invalid_result = false;
        if matches!(intrinsic, Some("result.ok" | "result.err"))
            && let Expr::Member { receiver, .. } = self.body.exprs[callee]
        {
            let receiver_ty = match self.table.values[self.out.exprs[receiver]] {
                TypeData::Optional(inner) => inner,
                _ => self.out.exprs[receiver],
            };
            if let TypeData::Named(def, ref type_args_of_result) =
                self.table.values[receiver_ty].clone()
                && self.sigs.prelude_result == Some(def)
            {
                let is_ok = intrinsic == Some("result.ok");
                let picked = if is_ok {
                    type_args_of_result.first().copied()
                } else {
                    type_args_of_result.get(1).copied()
                };
                if let Some(picked) = picked {
                    if is_ok && matches!(self.table.values[picked], TypeData::Void) {
                        self.error(
                            "void-value",
                            span,
                            "An `Ok` with void success has no value.",
                        );
                        invalid_result = true;
                    } else if matches!(self.table.values[picked], TypeData::Optional(_))
                        || self.optional_parameter(picked)
                    {
                        let (param_name, sig_part) = if is_ok { ("T", "T?") } else { ("E", "E?") };
                        self.error(
                            "optional-type-argument",
                            span,
                            format!(
                                "`{param_name}` is written with `{sig_part}` in this function's signature, so its type argument must be nonoptional."
                            ),
                        );
                        invalid_result = true;
                    }
                }
            }
        }
        let param_sigs = def.and_then(|def| match &self.sigs.defs[&def].kind {
            DefKind::Fn { params, .. } => Some(params.as_slice()),
            _ => None,
        });
        let has_rest = param_sigs.is_some_and(|s| s.last().is_some_and(|p| p.rest));
        let fixed_len = if has_rest && !params.is_empty() {
            params.len() - 1
        } else {
            params.len()
        };
        let min = match intrinsic {
            Some("core.assert") => 1,
            Some("array.slice" | "array.join") => 0,
            _ => param_sigs.map_or(fixed_len, |s| {
                s[..fixed_len].iter().take_while(|p| !p.has_default).count()
            }),
        };
        if let Some(diagnostic) =
            intrinsic.and_then(|key| self.typescript_text_call(key, id, callee, &args))
        {
            self.diagnostics.push(diagnostic);
        } else if args.len() < min || (!has_rest && args.len() > fixed_len) {
            self.error(
                "argument-count",
                span,
                format!(
                    "This call takes {} arguments, and {} are given.",
                    if has_rest {
                        format!("at least {min}")
                    } else {
                        fixed_len.to_string()
                    },
                    args.len()
                ),
            );
        }
        if let Some(def) = def
            && !def.file.is_declaration()
            && let Some(sigs) = param_sigs
        {
            for (index, param) in sigs[..fixed_len].iter().enumerate() {
                if index >= args.len() && param.has_default && !param.optional {
                    self.call_fact((FnKey::Default(def, index as u32), span));
                }
            }
        }
        let rest_array = has_rest.then(|| params[fixed_len]);
        let rest_elem = rest_array.map(|array| match self.table.values[array] {
            TypeData::Array(elem) => elem,
            _ => self.table.put(TypeData::Error),
        });
        for (n, arg) in args.iter().enumerate() {
            let value = arg_expr(arg);
            if has_rest && n >= fixed_len {
                match arg {
                    Arg::Value(v) => {
                        self.parts.insert(*v);
                        if let Some(&found) = checked_arguments.get(v) {
                            let converted =
                                rest_elem.map_or(found, |want| self.coerce(*v, found, want));
                            self.out.exprs[*v] = converted;
                        } else {
                            self.value(*v, rest_elem);
                        }
                    }
                    Arg::Spread(v) => {
                        self.spreads.insert(*v);
                        // An unknown element type hides the error that the inference found in the spread.
                        if !checked_arguments.contains_key(v)
                            || !rest_array.is_some_and(|array| self.holds_error(array))
                        {
                            self.value(*v, rest_array);
                        }
                    }
                    Arg::Mut(v) => {
                        self.value(*v, rest_elem);
                        self.error(
                            "amp-not-expected",
                            self.spans.exprs[*v],
                            "This argument is a value, without `&`.",
                        );
                    }
                }
                continue;
            }
            let by_reference = param_sigs
                .and_then(|sigs| sigs.get(n))
                .filter(|sig| sig.written == crate::Written::Mut);
            if let Some(sig) = by_reference {
                self.mut_argument(arg, &sig.name, params[n]);
                continue;
            }
            if !matches!(arg, Arg::Value(_)) {
                self.argument_form(arg);
                self.value(value, None);
                continue;
            }
            let expected = params
                .get(n)
                .copied()
                .filter(|t| !matches!(self.table.values[*t], TypeData::Param(_)));
            let expected = if intrinsic == Some("core.assert") && n == 1 {
                let string = self.table.put(TypeData::String);
                Some(self.table.optional(string))
            } else {
                expected
            };
            let ty = if let Some(&found) = checked_arguments.get(&value) {
                let converted = expected.map_or(found, |want| self.coerce(value, found, want));
                self.out.exprs[value] = converted;
                converted
            } else {
                self.value(value, expected)
            };
            if self.is_foreign(ty) {
                self.needs_type(value);
            } else if intrinsic == Some("core.print") && self.display_argument_problem(ty).is_some()
            {
                let mut diagnostic = diag(
                    "constraint-not-met",
                    self.spans.exprs[value],
                    "Printing this value needs `Display`.",
                );
                if let Some(fix) = self.constraint_fix(ty, 3, "Display") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
        }
        if let Some(def) = def
            && !def.file.is_declaration()
        {
            self.call_fact((FnKey::Def(def), span));
        }
        let changes_receiver = def.is_some_and(|def| {
            matches!(
                self.sigs.defs[&def].kind,
                DefKind::Fn {
                    receiver: Some(crate::Written::Mut),
                    ..
                }
            )
        });
        self.call_accesses(
            callee,
            &args,
            param_sigs.unwrap_or_default(),
            changes_receiver,
        );
        if let (Some(key), Some(argument)) = (intrinsic, args.first()) {
            self.literal_trap(key, id, arg_expr(argument));
        }
        self.resolve_call(id, callee, result);
        self.event(id, EventKind::Call);
        if invalid_result {
            self.table.put(TypeData::Error)
        } else {
            result
        }
    }
    fn number_context(&mut self, other: TypeId, literal: ExprId) -> Option<TypeId> {
        let (base, optional) = match self.table.values[other] {
            TypeData::Optional(inner) => (inner, true),
            _ => (other, false),
        };
        if matches!(self.table.values[base], TypeData::Error) {
            return Some(base);
        }
        if !self.is_number(base) {
            return None;
        }
        let base = if collections::numeric_literal(self.body, literal) == Some(true)
            && matches!(self.table.values[base], TypeData::Int)
        {
            self.table.put(TypeData::Float)
        } else {
            base
        };
        Some(if optional {
            self.table.optional(base)
        } else {
            base
        })
    }
    fn empty_array(&self, id: ExprId) -> bool {
        matches!(&self.body.exprs[id], Expr::Array(parts) if parts.is_empty())
    }
    /// `Map()` or `Set()` without type arguments: a context form, as `[]` is (types 1.1).
    fn empty_collection(&self, id: ExprId) -> bool {
        matches!(&self.body.exprs[id], Expr::Call { callee, args, type_args, .. }
            if args.is_empty() && type_args.is_empty() && self.prelude_name(*callee, &["Map", "Set"]))
    }
    /// A leading-dot form, a lambda with a parameter without a type, a named generic function or an empty
    /// collection, whose type comes from what stands beside it (types 1.1 and 5.3).
    fn joins_context(&self, id: ExprId) -> bool {
        match self.body.exprs[id] {
            _ if self.empty_collection(id) => true,
            Expr::Variant(_) => true,
            Expr::Lambda {
                ref param_types, ..
            } => match self.body.adapters.get(&id) {
                Some((function, _)) => {
                    !crate::resolve::parameters(&self.sigs.defs[function].kind).is_empty()
                }
                None => param_types.iter().any(Option::is_none),
            },
            Expr::Call { callee, .. } => matches!(self.body.exprs[callee], Expr::Variant(_)),
            _ => false,
        }
    }
    /// The type that such a form takes from the join of the others, if it accepts that type.
    fn joined_context(&self, id: ExprId, ty: TypeId) -> Option<TypeId> {
        // Below a `try` the variants of `Result` find its two types together.
        let scoped = self.typing.contexts[id.index()].partial_result.is_some();
        (!scoped && self.joins_context(id) && self.match_context_accepts(id, ty)).then_some(ty)
    }
    fn array_context(&self, ty: TypeId) -> bool {
        let ty = match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        matches!(self.table.values[ty], TypeData::Array(_) | TypeData::Error)
    }
    fn branches(
        &mut self,
        left: ExprId,
        right: ExprId,
        id: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        let number = |expr: &Expr| matches!(expr, Expr::Lit(Lit::Int(_) | Lit::Float(_)));
        let (a, b) = if expected.is_some() {
            (self.value(left, expected), self.value(right, expected))
        } else if self.match_context(left)
            && self.match_context(right)
            && let Some(first) = self.untyped_context(&[left, right])
        {
            self.value(first, None);
            let error = self.table.put(TypeData::Error);
            self.value(if first == left { right } else { left }, Some(error));
            return error;
        } else if self.empty_array(left) || self.empty_array(right) {
            let left_empty = self.empty_array(left);
            let (empty, other) = if left_empty {
                (left, right)
            } else {
                (right, left)
            };
            let ty = self.value(other, None);
            let empty_ty = if self.array_context(ty) {
                self.value(empty, Some(ty))
            } else if matches!(self.table.values[ty], TypeData::Never) {
                self.value(empty, None)
            } else {
                self.error(
                    "branch-types",
                    self.spans.exprs[id],
                    "An empty array needs an array type from the other branch.",
                );
                let error = self.table.put(TypeData::Error);
                self.value(empty, Some(error));
                return error;
            };
            if left_empty {
                (empty_ty, ty)
            } else {
                (ty, empty_ty)
            }
        } else if matches!(self.body.exprs[left], Expr::Lit(Lit::Null)) {
            let b = self.value(right, None);
            (self.null_beside(left, b), b)
        } else if matches!(self.body.exprs[right], Expr::Lit(Lit::Null)) {
            let a = self.value(left, None);
            (a, self.null_beside(right, a))
        } else if number(&self.body.exprs[left]) && number(&self.body.exprs[right]) {
            let common = self.table.put(
                if matches!(self.body.exprs[left], Expr::Lit(Lit::Float(_)))
                    || matches!(self.body.exprs[right], Expr::Lit(Lit::Float(_)))
                {
                    TypeData::Float
                } else {
                    TypeData::Int
                },
            );
            (
                self.value(left, Some(common)),
                self.value(right, Some(common)),
            )
        } else if number(&self.body.exprs[left]) {
            let b = self.value(right, None);
            let context = self.number_context(b, left);
            (self.value(left, context), b)
        } else if number(&self.body.exprs[right]) {
            let a = self.value(left, None);
            let context = self.number_context(a, right);
            (a, self.value(right, context))
        } else if self.joins_context(left) && !self.joins_context(right) {
            let b = self.value(right, None);
            let context = self.joined_context(left, b);
            (self.value(left, context), b)
        } else {
            let a = self.value(left, None);
            let context = self.joined_context(right, a);
            (a, self.value(right, context))
        };
        let fits = |this: &Self, ty: TypeId, common: TypeId| {
            this.table.fits(ty, common) || this.shorter_function_value(ty, common)
        };
        if let Some(common) = self.joined_choices(id, a, b, expected)
            && fits(self, a, common)
            && fits(self, b, common)
        {
            for (expr, ty) in [(left, a), (right, b)] {
                if !matches!(self.table.values[common], TypeData::Error)
                    && !matches!(self.table.values[ty], TypeData::Error | TypeData::Never)
                {
                    self.out.exprs[expr] = common;
                }
            }
            return common;
        }
        if self.is_foreign(a) || self.is_foreign(b) {
            return self.foreign_branches(id, left, right);
        }
        self.error(
            "branch-types",
            self.spans.exprs[id],
            format!(
                "The branches give `{}` and `{}`.",
                self.shown(a),
                self.shown(b)
            ),
        );
        self.table.put(TypeData::Error)
    }
    fn coalesce(
        &mut self,
        left: ExprId,
        right: ExprId,
        id: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        let left_expected = expected
            .filter(|ty| !matches!(self.table.values[*ty], TypeData::Error))
            .map(|ty| self.table.optional(ty));
        let left_ty = self.value(left, left_expected);
        if self.is_foreign(self.out.uncoerced[left]) {
            let error = self.needs_type(left);
            self.value(right, Some(error));
            return error;
        }
        let original = self.out.uncoerced[left];
        if self.optional_parameter(original) {
            self.error("optional-of-type-parameter", self.spans.exprs[id], "This type parameter may be optional; write its optional form in the function signature before using `??`.");
            let error = self.table.put(TypeData::Error);
            self.value(right, Some(error));
            return error;
        }
        if !matches!(
            self.table.values[original],
            TypeData::Optional(_) | TypeData::Error | TypeData::Never | TypeData::Foreign
        ) {
            self.error(
                "redundant-null-check",
                self.spans.exprs[id],
                "The left value is never `null`; remove `??` and its fallback.",
            );
        }
        let base = match self.table.values[left_ty] {
            TypeData::Optional(inner) => inner,
            _ => left_ty,
        };
        if expected.is_none()
            && self.empty_array(right)
            && !self.array_context(base)
            && !matches!(self.table.values[base], TypeData::Never)
        {
            self.error(
                "branch-types",
                self.spans.exprs[id],
                "An empty array fallback needs an array type from the left value.",
            );
            let error = self.table.put(TypeData::Error);
            self.value(right, Some(error));
            return error;
        }
        let right_expected = if matches!(self.table.values[left_ty], TypeData::Error) {
            Some(left_ty)
        } else {
            expected.or_else(|| match self.body.exprs[right] {
                Expr::Lit(Lit::Null) => Some(self.table.optional(base)),
                Expr::Array(ref parts) if parts.is_empty() => Some(base),
                Expr::Lit(Lit::Int(_) | Lit::Float(_)) => self.number_context(base, right),
                _ => self.joined_context(right, base),
            })
        };
        let right_ty = self.value(right, right_expected);
        if matches!(
            self.table.values[left_ty],
            TypeData::Error | TypeData::Never
        ) {
            return left_ty;
        }
        if let Some(expected) = expected {
            return expected;
        }
        let joined = if self.called.contains(&id) && self.shorter_function_value(right_ty, base) {
            Some(base)
        } else {
            let joined = self.table.join(base, right_ty);
            joined.filter(|&joined| self.table.fits(right_ty, joined))
        };
        if let Some(joined) = joined {
            if !matches!(
                self.table.values[right_ty],
                TypeData::Never | TypeData::Error
            ) {
                self.out.exprs[right] = joined;
            }
            return joined;
        }
        self.error(
            "branch-types",
            self.spans.exprs[id],
            format!(
                "The branches give `{}` and `{}`.",
                self.shown(base),
                self.shown(right_ty)
            ),
        );
        self.table.put(TypeData::Error)
    }
    fn binary(
        &mut self,
        op: BinOp,
        left: ExprId,
        right: ExprId,
        id: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        if op == BinOp::Coalesce {
            return self.coalesce(left, right, id, expected);
        }
        if matches!(op, BinOp::Eq | BinOp::Ne)
            && (matches!(self.body.exprs[left], Expr::Lit(Lit::Null))
                || matches!(self.body.exprs[right], Expr::Lit(Lit::Null)))
        {
            let (value, null) = if matches!(self.body.exprs[left], Expr::Lit(Lit::Null)) {
                (right, left)
            } else {
                (left, right)
            };
            let ty = self.value(value, None);
            self.out.exprs[null] = ty;
            self.out.uncoerced[null] = ty;
            if self.optional_parameter(ty) {
                self.error("optional-of-type-parameter", self.spans.exprs[id], "This type parameter may be optional; write its optional form in the function signature before testing for null.");
            } else if !matches!(
                self.table.values[ty],
                TypeData::Optional(_) | TypeData::Foreign | TypeData::Error
            ) {
                self.error(
                    "never-null",
                    self.spans.exprs[id],
                    format!(
                        "`{}` is a `{}` and is never `null`.",
                        self.text(value),
                        self.shown(ty)
                    ),
                );
            }
            return self.table.put(TypeData::Bool);
        }
        // A context operand gets its type from the standalone operand (TYP8).
        let left_number = collections::numeric_literal(self.body, left).is_some();
        let right_number = collections::numeric_literal(self.body, right).is_some();
        let equality = matches!(op, BinOp::Eq | BinOp::Ne);
        let logic = matches!(op, BinOp::And | BinOp::Or);
        let left_context = left_number
            || self.empty_array(left)
            || self.empty_collection(left)
            || self.needs_variant_context(left)
            || equality && matches!(self.body.exprs[left], Expr::Lit(Lit::Str(_)));
        let right_context = right_number
            || self.empty_array(right)
            || self.empty_collection(right)
            || self.needs_variant_context(right)
            || equality && matches!(self.body.exprs[right], Expr::Lit(Lit::Str(_)));
        let operand = |this: &mut Self, id, expected| {
            if logic {
                this.value(id, expected)
            } else {
                this.typed(id, expected)
            }
        };
        let (left_ty, right_ty) = if matches!(op, BinOp::Shl | BinOp::Shr) {
            (operand(self, left, None), operand(self, right, None))
        } else if left_context && !right_context {
            let right_ty = operand(self, right, None);
            let expected = if equality && self.raw_enum_def(right_ty).is_some() {
                Some(right_ty)
            } else if left_number {
                self.number_context(right_ty, left)
            } else if matches!(self.body.exprs[left], Expr::Lit(Lit::Str(_))) {
                None
            } else {
                Some(right_ty)
            };
            (operand(self, left, expected), right_ty)
        } else if right_context && !left_context {
            let left_ty = operand(self, left, None);
            let expected = if equality && self.raw_enum_def(left_ty).is_some() {
                Some(left_ty)
            } else if right_number {
                self.number_context(left_ty, right)
            } else if matches!(self.body.exprs[right], Expr::Lit(Lit::Str(_))) {
                None
            } else {
                Some(left_ty)
            };
            (left_ty, operand(self, right, expected))
        } else {
            (operand(self, left, None), operand(self, right, None))
        };
        if matches!(self.table.values[left_ty], TypeData::Error)
            || matches!(self.table.values[right_ty], TypeData::Error)
        {
            return self.table.put(TypeData::Error);
        }
        if matches!(op, BinOp::And | BinOp::Or) {
            // `name || "none"` has one error, at the left operand: the form is a default or a guard (SYN14).
            if !self.bool(left, left_ty) {
                self.bool(right, right_ty);
            }
            return self.table.put(TypeData::Bool);
        }
        let index_of = self.index_of_fixes(op, left, right, id);
        if !index_of.is_empty() {
            let key = if matches!(op, BinOp::Eq | BinOp::Ne) {
                "ts-index-of"
            } else {
                "optional-compare"
            };
            let mut diagnostic = diag(key, self.spans.exprs[id], self.index_of_message(left));
            diagnostic.fixes = index_of;
            self.diagnostics.push(diagnostic);
            return self.table.put(TypeData::Bool);
        }
        if !matches!(op, BinOp::Eq | BinOp::Ne)
            && (matches!(self.table.values[left_ty], TypeData::Optional(_))
                || matches!(self.table.values[right_ty], TypeData::Optional(_)))
        {
            let value = if matches!(self.table.values[left_ty], TypeData::Optional(_)) {
                left
            } else {
                right
            };
            let compare = matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
            self.error(
                if compare {
                    "optional-compare"
                } else {
                    "optional-operand"
                },
                self.spans.exprs[value],
                format!(
                    "`{}` can be `null`. Test for `null` first.",
                    self.text(value)
                ),
            );
            return self.table.put(TypeData::Error);
        }
        if matches!(
            op,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        ) {
            let (value, got, want) = if matches!(self.body.exprs[left], Expr::Lit(_))
                && !matches!(self.body.exprs[right], Expr::Lit(_))
            {
                (left, left_ty, right_ty)
            } else {
                (right, right_ty, left_ty)
            };
            if self.char_string_mismatch(value, got, want) {
                return self.table.put(TypeData::Bool);
            }
        }
        if matches!(
            op,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
        ) {
            if !self.bit_operands(op, left_ty, right_ty) {
                let found = self.bit_operand_text(op, left_ty, right_ty);
                self.error(
                    "bit-operator-types",
                    self.spans.exprs[id],
                    format!(
                        "`{}` takes one whole-number type, `i8` to `u64`, and found {found}.",
                        op_text(op)
                    ),
                );
                return self.table.put(TypeData::Error);
            }
            return left_ty;
        }
        if matches!(self.table.values[left_ty], TypeData::Int) || self.is_fixed_whole(left_ty) {
            let trap = if op == BinOp::Rem && self.literal_int(right) == Some(0) {
                Some("division by zero")
            } else if op == BinOp::Pow
                && matches!(self.table.values[left_ty], TypeData::Int)
                && self.literal_int(right).is_some_and(|n| n < 0)
            {
                Some("negative exponent")
            } else {
                None
            };
            if let Some(trap) = trap {
                self.error(
                    "always-traps",
                    self.spans.exprs[id],
                    format!("This always traps with `{trap}`."),
                );
            }
        }
        if (self.is_fixed(left_ty) || self.is_fixed(right_ty))
            && self.is_number(left_ty)
            && self.is_number(right_ty)
        {
            return self.fixed_operator(op, left, right, id, left_ty, right_ty);
        }
        let a = &self.table.values[left_ty];
        let b = &self.table.values[right_ty];
        let numbers = matches!(a, TypeData::Int | TypeData::Float)
            && matches!(b, TypeData::Int | TypeData::Float);
        if numbers {
            let float =
                matches!(a, TypeData::Float) || matches!(b, TypeData::Float) || op == BinOp::Div;
            let common = self.table.put(if float {
                TypeData::Float
            } else {
                TypeData::Int
            });
            if float {
                self.out.exprs[left] = common;
                self.out.exprs[right] = common;
            }
            return self.table.put(
                if matches!(
                    op,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                ) {
                    TypeData::Bool
                } else {
                    if float {
                        TypeData::Float
                    } else {
                        TypeData::Int
                    }
                },
            );
        }
        if left_ty == right_ty
            && matches!(a, TypeData::Bool | TypeData::String | TypeData::Char)
            && matches!(
                op,
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
            )
        {
            return self.table.put(TypeData::Bool);
        }
        if left_ty == right_ty && matches!(a, TypeData::String) && op == BinOp::Add {
            return left_ty;
        }
        if left_ty == right_ty
            && matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
            && matches!(a, TypeData::Param(_))
        {
            if let Some(reason) = self.ordering_problem(left_ty) {
                let mut diagnostic = diag(
                    "not-comparable",
                    self.spans.exprs[id],
                    format!("This type parameter has no order: {reason}."),
                );
                if let Some(fix) = self.constraint_fix(left_ty, 2, "Comparable") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
            return self.table.put(TypeData::Bool);
        }
        if left_ty == right_ty
            && matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
            && matches!(
                a,
                TypeData::Tuple(_) | TypeData::Array(_) | TypeData::Named(..) | TypeData::Shape(_)
            )
        {
            if let Some(reason) = self.ordering_problem(left_ty) {
                let mut diagnostic = diag(
                    "not-comparable",
                    self.spans.exprs[id],
                    format!("`{}` has no order: {reason}.", self.shown(left_ty)),
                );
                if let Some(fix) = self.constraint_fix(left_ty, 2, "Comparable") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
            return self.table.put(TypeData::Bool);
        }
        let equality_type = if self.table.fits(left_ty, right_ty) {
            Some(right_ty)
        } else if self.table.fits(right_ty, left_ty) {
            Some(left_ty)
        } else {
            None
        };
        if matches!(op, BinOp::Eq | BinOp::Ne)
            && let Some(common) = equality_type
        {
            if let Some(reason) = self.equality_problem(common) {
                let mut diagnostic = diag(
                    "not-equatable",
                    self.spans.exprs[id],
                    format!("`{}` has no `==`: {reason}.", self.shown(common)),
                );
                if let Some(fix) = self.constraint_fix(common, 0, "Equatable") {
                    diagnostic.fixes.push(fix);
                }
                self.diagnostics.push(diagnostic);
            }
            self.out.exprs[left] = common;
            self.out.exprs[right] = common;
            return self.table.put(TypeData::Bool);
        }
        let a = &self.table.values[left_ty];
        let b = &self.table.values[right_ty];
        let key = if op == BinOp::Add
            && (matches!(a, TypeData::String) || matches!(b, TypeData::String))
        {
            "string-plus"
        } else {
            "operator-types"
        };
        let message = if key == "string-plus" {
            "`+` never converts a number to text. Write a template `${n}` or `string(n)`.".into()
        } else {
            format!(
                "`{}` does not take `{}` and `{}`.",
                op_text(op),
                self.shown(left_ty),
                self.shown(right_ty)
            )
        };
        let message = if self.raw_enum_def(left_ty).is_some() {
            format!(
                "{message} Read `{}.raw` to use its raw value.",
                self.text(left)
            )
        } else if self.raw_enum_def(right_ty).is_some() {
            format!(
                "{message} Read `{}.raw` to use its raw value.",
                self.text(right)
            )
        } else {
            message
        };
        self.error(key, self.spans.exprs[id], message);
        self.table.put(TypeData::Error)
    }
    fn is_fixed(&self, ty: TypeId) -> bool {
        matches!(self.table.values[ty], TypeData::Fixed(_))
    }
    fn is_fixed_whole(&self, ty: TypeId) -> bool {
        matches!(self.table.values[ty], TypeData::Fixed(fixed) if fixed.is_whole())
    }
    fn is_number(&self, ty: TypeId) -> bool {
        matches!(self.table.values[ty], TypeData::Int | TypeData::Float) || self.is_fixed(ty)
    }
    /// Two whole numbers of one fixed width, or a shift with any whole count (NUM3).
    fn bit_operands(&self, op: BinOp, left: TypeId, right: TypeId) -> bool {
        self.is_fixed_whole(left)
            && if matches!(op, BinOp::Shl | BinOp::Shr) {
                self.is_fixed_whole(right) || matches!(self.table.values[right], TypeData::Int)
            } else {
                left == right
            }
    }
    fn bit_operand_text(&self, op: BinOp, left: TypeId, right: TypeId) -> String {
        let text = |ty| format!("`{}`", self.shown(ty));
        if !self.is_fixed_whole(left) {
            text(left)
        } else if matches!(op, BinOp::Shl | BinOp::Shr) || !self.is_fixed_whole(right) {
            text(right)
        } else {
            format!("{} and {}", text(left), text(right))
        }
    }
    /// An arithmetic operator or a comparison on numbers, one of them of a fixed width (types 6.6).
    fn fixed_operator(
        &mut self,
        op: BinOp,
        left: ExprId,
        right: ExprId,
        id: ExprId,
        left_ty: TypeId,
        right_ty: TypeId,
    ) -> TypeId {
        let span = self.spans.exprs[id];
        if left_ty != right_ty {
            let message = self.fixed_width_message(left_ty, right_ty);
            self.error("fixed-width-mismatch", span, message);
            return self.table.put(TypeData::Error);
        }
        match op {
            BinOp::Div if self.is_fixed_whole(left_ty) => {
                let (a, b) = (
                    self.source(self.spans.exprs[left]).to_owned(),
                    self.source(self.spans.exprs[right]).to_owned(),
                );
                let a = if matches!(
                    self.body.exprs[left],
                    Expr::Binary(..) | Expr::Unary(..) | Expr::Cond { .. }
                ) && !a.starts_with('(')
                {
                    format!("({a})")
                } else {
                    a
                };
                let write = format!("{a}.div({b})");
                let mut diagnostic = diag(
                    "whole-division",
                    span,
                    format!(
                        "`/` is not defined on `{}`. Write `{write}`.",
                        self.shown(left_ty)
                    ),
                );
                let title = format!("Write `{write}`");
                diagnostic
                    .fixes
                    .push(fix(self.file, title, false, vec![(span, write)]));
                self.diagnostics.push(diagnostic);
                left_ty
            }
            BinOp::Pow => {
                let message = format!(
                    "`**` is not defined on `{}`. Convert first: `float({}) ** {}`.",
                    self.shown(left_ty),
                    self.source(self.spans.exprs[left]),
                    self.source(self.spans.exprs[right]),
                );
                self.error("fixed-width-power", span, message);
                self.table.put(TypeData::Error)
            }
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                self.table.put(TypeData::Bool)
            }
            _ => left_ty,
        }
    }
    fn fixed_width_message(&self, left: TypeId, right: TypeId) -> String {
        let (left, right) = (self.shown(left), self.shown(right));
        format!("`{left}` and `{right}` are different number types. Convert one: `{left}(x)`.")
    }
    /// A number where a number of another fixed-width type is expected (types 5.1).
    fn fixed_width_mismatch(&mut self, id: ExprId, got: TypeId, want: TypeId) -> bool {
        let want = match self.table.values[want] {
            TypeData::Optional(inner) => inner,
            _ => want,
        };
        if !(self.is_fixed(got) || self.is_fixed(want))
            || !self.is_number(got)
            || !self.is_number(want)
        {
            return false;
        }
        let span = self.spans.exprs[id];
        let target = self.shown(want);
        let source = self.source(span);
        // A conversion to a whole number takes no fraction (NUM6).
        let write = match (&self.table.values[got], &self.table.values[want]) {
            (_, TypeData::Float | TypeData::Fixed(Fixed::F32)) => format!("{target}({source})"),
            (TypeData::Float, _) => format!("{target}(Math.trunc({source}))"),
            (TypeData::Fixed(Fixed::F32), _) => format!("{target}(Math.trunc(float({source})))"),
            _ => format!("{target}({source})"),
        };
        let mut diagnostic = diag(
            "fixed-width-mismatch",
            span,
            format!(
                "`{}` and `{target}` are different number types. Convert one: `{write}`.",
                self.shown(got)
            ),
        );
        let title = format!("Write `{write}`");
        diagnostic
            .fixes
            .push(fix(self.file, title, false, vec![(span, write)]));
        self.diagnostics.push(diagnostic);
        true
    }
    /// `on && value` where the place takes a value or `null`: one error, which shows `on ? value : null`.
    fn value_or_nothing(
        &mut self,
        id: ExprId,
        (left, right): (ExprId, ExprId),
        wanted: TypeId,
    ) -> TypeId {
        let error = self.table.put(TypeData::Error);
        let on = self.value(left, None);
        let context = self.generic_context_form(right).then_some(wanted);
        let value = self.value(right, context);
        if self.bool(left, on) || [on, value].contains(&error) {
            return error;
        }
        if matches!(
            self.table.values[value],
            TypeData::Bool | TypeData::Never | TypeData::Foreign
        ) {
            return self.table.put(TypeData::Bool);
        }
        if matches!(self.body.exprs[right], Expr::Lit(Lit::Null)) {
            let message = "`&&` takes two `bool` values, and `null` is not one.";
            self.error("not-bool", self.spans.exprs[id], message);
            return error;
        }
        if !self.fits_place(value, wanted) {
            self.bool(right, value);
            return error;
        }
        let span = self.spans.exprs[id];
        let after = self.spans.exprs[left].end;
        let operator = self.find_token(after, span.end, canoa_syntax::SyntaxKind::Amp2);
        let operator = operator.expect("the operator of the expression");
        let before = self
            .source(Span::new(span.start, operator.start))
            .trim_end();
        let after = self.source(Span::new(operator.end, span.end)).trim_start();
        let write = format!("{before} ? {after} : null");
        let shown = if write.contains('\n') {
            "on ? value : null"
        } else {
            &write
        };
        let message = format!("`&&` gives a `bool`. Write `{shown}`.");
        let mut diagnostic = diag("not-bool", span, message);
        let title = format!("Write `{shown}`");
        // Each side keeps its text, also a comment beside the operator.
        let left = if before.len() == (operator.start - span.start) as usize {
            " ?"
        } else {
            "?"
        };
        let right = if after.len() == (span.end - operator.end) as usize {
            " "
        } else {
            ""
        };
        let end = Span::new(span.end, span.end);
        let edits = vec![
            (operator, format!("{left}{right}")),
            (end, " : null".to_owned()),
        ];
        (diagnostic.fixes).push(fix(self.file, title, false, edits));
        self.diagnostics.push(diagnostic);
        error
    }

    /// Whether the expression has the error `not-bool`.
    fn bool(&mut self, id: ExprId, ty: TypeId) -> bool {
        let bad = !matches!(
            self.table.values[ty],
            TypeData::Bool | TypeData::Error | TypeData::Never | TypeData::Foreign
        );
        if bad {
            let text = self.text(id);
            let name = self.shown(ty);
            let mut d = diag(
                "not-bool",
                self.spans.exprs[id],
                format!("`{text}` is a `{name}`, not a `bool`."),
            );
            if matches!(
                self.table.values[ty],
                TypeData::Int | TypeData::Float | TypeData::Fixed(_)
            ) {
                d.fixes.push(fix(
                    self.file,
                    "Compare with zero",
                    false,
                    vec![(self.spans.exprs[id], format!("{text} != 0"))],
                ));
            }
            self.diagnostics.push(d);
        }
        bad
    }
    fn set_local_type(&mut self, local: LocalId, ty: TypeId) {
        if self.out.locals[local] != ty {
            self.typing.retyped_local |=
                self.typing.retyping && self.typing.typed_locals[local.index()];
            self.out.locals[local] = ty;
            // A walk goes through each read of the local after its declaration.
            if !self.typing.again {
                self.typing.local_changed(local);
            }
            if self.typing.typed_locals[local.index()] && self.typing.replay.is_none() {
                self.typing.forget_reads(local);
            }
        }
        self.typing.typed_locals[local.index()] = true;
    }
    fn bind(&mut self, pat: PatId, mut ty: TypeId, mutable: Option<bool>) {
        // A pattern with a syntax error, such as `[first, ...rest]`, has its own diagnostic.
        if !matches!(self.body.pats[pat], Pat::Bind(_)) && self.malformed(self.spans.pats[pat]) {
            ty = self.table.put(TypeData::Error);
        }
        self.out.pats[pat] = ty;
        if let Pat::Tuple(parts) = self.body.pats[pat].clone() {
            let elements = match self.table.values[ty].clone() {
                TypeData::Tuple(elements) if elements.len() == parts.len() => Some(elements),
                TypeData::Error => None,
                TypeData::Array(_) => {
                    self.error(
                        "array-pattern",
                        self.spans.pats[pat],
                        "An array has no pattern; `[...]` matches a tuple.",
                    );
                    None
                }
                TypeData::Optional(_) => {
                    self.error(
                        "refutable-pattern",
                        self.spans.pats[pat],
                        "`null` can make this tuple pattern fail. Use `match`.",
                    );
                    None
                }
                _ => {
                    self.error(
                        "pattern-type",
                        self.spans.pats[pat],
                        "This pattern needs a tuple with the same number of elements.",
                    );
                    None
                }
            };
            let error = self.table.put(TypeData::Error);
            for (index, part) in parts.into_iter().enumerate() {
                let ty = elements.as_ref().map_or(error, |elements| elements[index]);
                self.bind(part, ty, mutable);
            }
            return;
        }
        if let Pat::Record(patterns) = self.body.pats[pat].clone() {
            let fields = self.record_fields(ty);
            let error = self.table.put(TypeData::Error);
            if fields.is_none() && !matches!(self.table.values[ty], TypeData::Error) {
                self.error(
                    if matches!(self.table.values[ty], TypeData::Optional(_)) {
                        "refutable-pattern"
                    } else {
                        "pattern-type"
                    },
                    self.spans.pats[pat],
                    "This binding pattern needs a nonoptional record.",
                );
            }
            let mut indices = Vec::new();
            let mut seen = canoa_base::FxHashSet::default();
            for (name, pattern) in patterns {
                if !seen.insert(name) {
                    self.error(
                        "duplicate-member",
                        self.spans.pats[pattern],
                        "This field occurs twice in the binding pattern.",
                    );
                }
                let field = fields.as_ref().and_then(|fields| {
                    fields
                        .iter()
                        .enumerate()
                        .find(|(_, field)| field.0.as_ref() == self.name(name))
                });
                let found = if let Some((index, field)) = field {
                    indices.push(index as u32);
                    field.1
                } else {
                    if fields.is_some() {
                        self.error(
                            "unknown-member",
                            self.spans.pats[pattern],
                            format!("This record has no field `{}`.", self.name(name)),
                        );
                    }
                    error
                };
                self.bind(pattern, found, mutable);
            }
            self.out.pattern_fields.insert(pat, indices);
            return;
        }
        if let Pat::Bind(local) = self.body.pats[pat] {
            let name = self.body.locals[local].name;
            if crate::diag::reserved_prefix(self.name(name)) {
                self.diagnostics.push(crate::diag::reserved_name(
                    self.name(name),
                    self.spans.locals[local],
                ));
                ty = self.table.put(TypeData::Error);
                self.out.pats[pat] = ty;
            }
            if self.typing.replay.is_none()
                && let Some(first) = self.scopes.insert(name, local)
            {
                self.typing.duplicates.insert(local, first);
            }
            if let Some(&first) = self.typing.duplicates.get(&local) {
                self.duplicate_name(name, self.spans.locals[first], self.spans.locals[local]);
            }
            if self.typing.replay.is_some() {
                self.set_local_type(local, ty);
                return;
            }
            self.declared[local.index()] = true;
            self.set_local_type(local, ty);
            let _ = mutable;
        }
    }
    fn block(&mut self, stmts: &[StmtId], new_scope: bool) -> TypeId {
        if new_scope {
            self.scopes.push();
        }
        let mut leaves = false;
        for &id in stmts {
            if self.typing.again {
                leaves |= self.stmt(id);
                continue;
            }
            let suppressed = self.diagnostics.suppressed;
            if leaves && !suppressed {
                self.unreachable.push(self.spans.stmts[id]);
                self.typing.contexts[TypingNode::Stmt(id).slot(self.body.exprs.len())]
                    .unreachable_statement = true;
            }
            self.diagnostics.suppressed |= leaves;
            let next = self.stmt(id);
            self.diagnostics.suppressed = suppressed;
            if leaves {
                let previous = self.diagnostics.current;
                self.diagnostics.current = Some(self.body.exprs.len() + id.index());
                self.error(
                    "unreachable-code",
                    self.spans.stmts[id],
                    "This code is never reached.",
                );
                self.diagnostics.current = previous;
            }
            leaves |= next;
        }
        if new_scope {
            self.scopes.pop();
        }
        self.table.put(if leaves {
            TypeData::Never
        } else {
            TypeData::Void
        })
    }
    fn missing_name(
        &mut self,
        name: &str,
        span: Span,
        type_name: bool,
        other: impl FnOnce() -> Diagnostic,
    ) {
        let scope = self.sigs.scopes.get(&self.file);
        if let Some(mut error) = crate::resolve::missing_name(scope, name, type_name, other) {
            error.span = span;
            self.diagnostics.push(error);
        }
    }
    /// The declaration of a type that a file names, not a builtin one.
    fn type_named(&self, name: Symbol) -> Option<DefId> {
        self.sigs
            .scopes
            .get(&self.file)?
            .get(self.hir.names.name(name))?
            .iter()
            .find_map(|binding| match binding {
                Binding::Def(def)
                    if matches!(
                        self.sigs.defs.get(def).map(|sig| &sig.kind),
                        Some(
                            DefKind::Alias { .. }
                                | DefKind::Opaque { .. }
                                | DefKind::Record { .. }
                                | DefKind::Enum { .. }
                                | DefKind::ExternType { .. }
                        )
                    ) =>
                {
                    Some(*def)
                }
                _ => None,
            })
    }
    fn local_type(&mut self, id: crate::TypeExprId) -> TypeId {
        self.local_type_with_void(id, false)
    }
    fn local_type_with_void(&mut self, id: crate::TypeExprId, allow_void: bool) -> TypeId {
        let parameters = self.type_parameters().to_vec();
        let ty = written_type_in(self.hir, id, self.table, self.sigs, &parameters);
        for (key, message) in
            crate::resolve::argument_errors(&self.table.signature(ty), &parameters, self.sigs)
        {
            self.error(key, self.hir.index.types[id], message);
        }
        let invalid_void =
            crate::resolve::invalid_void_type(&self.table.signature(ty), allow_void, self.sigs);
        if invalid_void {
            self.error(
                "void-value",
                self.hir.index.types[id],
                "`void` cannot be a binding type or a type argument here.",
            );
        }
        let mut invalid_optional = false;
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            match &self.hir.types[id] {
                crate::TypeExpr::Named { path, args } => {
                    pending.extend(args.iter().copied());
                    let hidden = self
                        .sigs
                        .hides_type(self.file, self.hir.names.name(path[0]));
                    if !args.is_empty() && path.len() == 1 && !hidden {
                        let name = self.hir.names.name(path[0]);
                        if matches!(
                            name,
                            "int" | "float" | "bool" | "string" | "char" | "void" | "never"
                        ) || parameters
                            .iter()
                            .any(|parameter| parameter.name.as_ref() == name)
                        {
                            self.error(
                                "type-argument-count",
                                self.hir.index.types[id],
                                format!("`{name}` takes no type arguments."),
                            );
                        }
                    }
                    if path.len() == 1 {
                        let name = self.hir.names.name(path[0]);
                        if matches!(name, "Map" | "Set") && !hidden {
                            let need = if name == "Map" { 2 } else { 1 };
                            if args.len() != need {
                                self.error(
                                    if args.is_empty() {
                                        "missing-type-arguments"
                                    } else {
                                        "type-argument-count"
                                    },
                                    self.hir.index.types[id],
                                    format!(
                                        "`{name}` takes {need} type arguments; {} are given.",
                                        args.len()
                                    ),
                                );
                            } else {
                                let resolved = written_type_in(
                                    self.hir,
                                    id,
                                    self.table,
                                    self.sigs,
                                    &parameters,
                                );
                                let key_ty = match self.table.values[resolved] {
                                    TypeData::Map(k, _) | TypeData::Set(k) => Some(k),
                                    _ => None,
                                };
                                if let Some(key_ty) = key_ty
                                    && !matches!(self.table.values[key_ty], TypeData::Error)
                                    && !self.is_hashable(key_ty)
                                {
                                    self.error(
                                        "constraint-not-met",
                                        self.hir.index.types[args[0]],
                                        format!("`{name}` needs a `Hashable` key type argument."),
                                    );
                                }
                            }
                            continue;
                        }
                    }
                    if let [name] = path[..]
                        && !parameters
                            .iter()
                            .any(|parameter| *parameter.name == *self.hir.names.name(name))
                        && let Some(def) = self.type_named(name)
                        && let kind = &self.sigs.defs[&def].kind
                        && (matches!(kind, DefKind::Alias { .. })
                            || crate::resolve::parameters(kind).len() != args.len())
                    {
                        let arguments = args
                            .iter()
                            .map(|arg| {
                                let ty = written_type_in(
                                    self.hir,
                                    *arg,
                                    self.table,
                                    self.sigs,
                                    &parameters,
                                );
                                self.table.signature(ty)
                            })
                            .collect();
                        for (key, message) in crate::resolve::application_errors(
                            &crate::resolve::Ty::Named(def, arguments),
                            &parameters,
                            self.sigs,
                        ) {
                            self.error(key, self.hir.index.types[id], message);
                        }
                        continue;
                    }
                    let resolved =
                        written_type_in(self.hir, id, self.table, self.sigs, &parameters);
                    if matches!(self.table.values[resolved], TypeData::Error) {
                        let name = path
                            .iter()
                            .map(|name| self.hir.names.name(*name))
                            .collect::<Vec<_>>()
                            .join(".");
                        let span = self.hir.index.types[id];
                        self.missing_name(&name, span, true, || {
                            diag("unknown-type", span, format!("Unknown type `{name}`."))
                        });
                    }
                }
                crate::TypeExpr::Shape(fields) => {
                    pending.extend(fields.iter().map(|field| field.ty));
                }
                crate::TypeExpr::Optional(inner) => {
                    let resolved =
                        written_type_in(self.hir, *inner, self.table, self.sigs, &parameters);
                    if let TypeData::Param(index) = self.table.values[resolved]
                        && parameters.get(index as usize).is_some_and(|parameter| {
                            !parameter.no_optional
                                && parameter.bounds.0 & ((1 << 1) | (1 << 2)) == 0
                        })
                    {
                        self.error("optional-of-type-parameter", self.hir.index.types[id], "This type parameter may already be optional. Write its optional form in the function signature first.");
                        invalid_optional = true;
                    }
                    if matches!(self.table.values[resolved], TypeData::Optional(_))
                        && matches!(self.hir.types[*inner], crate::TypeExpr::Named { .. })
                    {
                        self.error(
                            "nested-optional",
                            self.hir.index.types[id],
                            "An optional type cannot contain another optional type.",
                        );
                        invalid_optional = true;
                    }
                    pending.push(*inner);
                }
                crate::TypeExpr::Array(inner) => pending.push(*inner),
                crate::TypeExpr::Tuple(parts) => pending.extend(parts.iter().copied()),
                crate::TypeExpr::Fn { params, result, .. } => {
                    pending.extend(params.iter().copied());
                    pending.push(*result);
                }
                _ => {}
            }
        }
        if invalid_optional || invalid_void {
            self.table.put(TypeData::Error)
        } else {
            ty
        }
    }
    fn stmt(&mut self, id: StmtId) -> bool {
        let slot = TypingNode::Stmt(id).slot(self.body.exprs.len());
        self.typing.depend(self.diagnostics.current, slot);
        if self.typing.replay.is_some() {
            return self.typing.leaves[id.index()];
        }
        if !self.typing.again {
            self.typing.contexts[slot].suppressed = self.diagnostics.suppressed;
        }
        self.typing.retyped[slot] |= self.typing.retyped_local;
        let outer = self.enter_again(slot);
        let previous = self.enter_typing(TypingNode::Stmt(id));
        let leaves = self.stmt_inner(id);
        if self.typing.again && self.typing.contexts[slot].unreachable_statement {
            self.unreachable_statement(id);
        }
        self.typing.leaves[id.index()] = leaves;
        self.typing.finish(slot);
        self.diagnostics.current = previous;
        self.leave_again(outer);
        leaves
    }
    fn stmt_inner(&mut self, id: StmtId) -> bool {
        match self.body.stmts[id].clone() {
            Stmt::Bind { pat, ty, init, .. } => {
                let expected = ty.map(|t| self.local_type(t));
                let got = match self.body.pats[pat] {
                    Pat::Tuple(_) | Pat::Record(_) if expected.is_none() => self.typed(init, None),
                    _ => self.value(init, expected),
                };
                self.bind(pat, got, None);
                false
            }
            Stmt::Assign { place, op, value } => {
                let ty = self.value(place, None);
                if self.is_foreign(ty) {
                    self.foreign_assignment(place, op, value);
                    return false;
                }
                self.write(place);
                if op == Some(BinOp::Coalesce) {
                    if self.optional_parameter(ty) {
                        self.error("optional-of-type-parameter", self.spans.exprs[place], "This type parameter may be optional; write its optional form in the function signature before using `??=`.");
                        let error = self.table.put(TypeData::Error);
                        self.value(value, Some(error));
                        return false;
                    }
                    if !matches!(
                        self.table.values[ty],
                        TypeData::Optional(_) | TypeData::Error
                    ) {
                        self.error("never-null", self.spans.exprs[place], "This place is never `null`; use an ordinary assignment instead of `??=`.");
                    }
                    self.value(value, Some(ty));
                    return false;
                }
                let outer_assignment = self.assignment;
                self.assignment = match self.out.res[place] {
                    Some(Res::Local(local))
                        if self.body.locals[local].kind == crate::LocalKind::Let
                            && self.inferred_initializers[local.index()].is_some_and(|init| {
                                matches!(self.body.exprs[init], Expr::Lit(Lit::Int(_)))
                            }) =>
                    {
                        Some((value, local))
                    }
                    _ => None,
                };
                if let Some(op) = op {
                    if op == BinOp::Div && matches!(self.table.values[ty], TypeData::Int) {
                        self.error("division-gives-float", self.spans.stmts[id], "`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down).");
                    }
                    let shift = matches!(op, BinOp::Shl | BinOp::Shr);
                    // An enum has no operator, so a value takes no variant here and the error shows its own type.
                    let own = shift
                        || self.takes_values(ty)
                            && (!self.generic_context_form(value)
                                || collections::numeric_literal(self.body, value).is_some());
                    let got = self.value(value, (!own).then_some(ty));
                    let bits = shift || matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor);
                    if bits
                        && !matches!(self.table.values[got], TypeData::Error)
                        && !matches!(self.table.values[ty], TypeData::Error)
                    {
                        if !self.bit_operands(op, ty, got) {
                            let found = self.bit_operand_text(op, ty, got);
                            self.error(
                                "bit-operator-types",
                                self.spans.stmts[id],
                                format!(
                                    "`{}=` takes one whole-number type, `i8` to `u64`, and found {found}.",
                                    op_text(op)
                                ),
                            );
                        }
                    } else if op == BinOp::Div && self.is_fixed_whole(ty) {
                        let (a, b) = (
                            self.source(self.spans.exprs[place]),
                            self.source(self.spans.exprs[value]),
                        );
                        let write = format!("{a} = {a}.div({b})");
                        let message = format!(
                            "`/` is not defined on `{}`. Write `{write}`.",
                            self.shown(ty)
                        );
                        let span = self.spans.stmts[id];
                        let mut diagnostic = diag("whole-division", span, message);
                        let title = format!("Write `{write}`");
                        diagnostic
                            .fixes
                            .push(fix(self.file, title, false, vec![(span, write)]));
                        self.diagnostics.push(diagnostic);
                    } else if !matches!(self.table.values[got], TypeData::Error)
                        && !matches!(self.table.values[ty], TypeData::Error)
                    {
                        let a = &self.table.values[ty];
                        if !(matches!(a, TypeData::Int | TypeData::Float)
                            || matches!(a, TypeData::Fixed(_)) && op != BinOp::Pow
                            || op == BinOp::Add && matches!(a, TypeData::String))
                        {
                            self.error(
                                "operator-types",
                                self.spans.stmts[id],
                                format!(
                                    "`{}` does not take `{}` and `{}`.",
                                    op_text(op),
                                    self.shown(ty),
                                    self.shown(got)
                                ),
                            );
                        }
                    }
                } else {
                    self.value(value, Some(ty));
                }
                self.assignment = outer_assignment;
                false
            }
            Stmt::Step { place, .. } => {
                let ty = self.typed(place, None);
                if !self.is_number(ty) && !matches!(self.table.values[ty], TypeData::Error) {
                    self.error(
                        "operator-types",
                        self.spans.exprs[place],
                        "`++` and `--` take a number.",
                    );
                }
                self.write(place);
                false
            }
            Stmt::Drop(expr) => {
                self.value(expr, None);
                false
            }
            // `ok && run()` has the error of its statement; `run()` may give no value (row `ts-and-guard`).
            Stmt::Expr(expr)
                if let Expr::Binary(BinOp::And, condition, then) = self.body.exprs[expr] =>
            {
                self.expr(condition, None);
                self.expr(then, None);
                self.out.exprs[expr] = self.table.put(TypeData::Error);
                false
            }
            Stmt::Expr(expr) => {
                let ty = self.expr(expr, None);
                if matches!(
                    self.body.exprs[expr],
                    Expr::Call { .. } | Expr::Try(_) | Expr::Await(_)
                ) && self.result_arguments(ty).is_some()
                {
                    self.dropped_result(expr, false);
                }
                self.dropped_task(expr, ty, false);
                if !matches!(
                    self.body.exprs[expr],
                    Expr::Call { .. }
                        | Expr::New { .. }
                        | Expr::Return(_)
                        | Expr::Try(_)
                        | Expr::Await(_)
                        | Expr::Spawn(_)
                        | Expr::Break(_)
                        | Expr::Continue(_)
                        | Expr::Block(_)
                        | Expr::Match { .. }
                ) && !matches!(self.table.values[ty], TypeData::Error)
                    && !self.malformed(self.spans.exprs[expr])
                    && !self.hir.cut_short(self.spans.exprs[expr])
                {
                    self.error(
                        "dropped-value",
                        self.spans.exprs[expr],
                        "This line computes a value and drops it.",
                    );
                }
                matches!(self.table.values[ty], TypeData::Never)
            }
            Stmt::If {
                cond,
                then,
                otherwise,
            } => {
                let t = self.value(cond, None);
                self.bool(cond, t);
                if self.typing.replay.is_some() {
                    return self.typing.leaves[id.index()];
                }
                let a = self.block(&then, true);
                let b = otherwise.map(|b| self.block(&b, true));
                matches!(self.table.values[a], TypeData::Never)
                    && b.is_some_and(|b| matches!(self.table.values[b], TypeData::Never))
            }
            Stmt::While { label, cond, body } => {
                self.label_name(label, id);
                let t = self.value(cond, None);
                self.bool(cond, t);
                if self.typing.replay.is_some() {
                    return false;
                }
                self.loops.push(label.map(|name| (name, id)));
                self.block(&body, true);
                self.loops.pop();
                false
            }
            Stmt::For {
                label,
                pat,
                over,
                body,
                in_place,
            } => {
                self.label_name(label, id);
                let over_ty = self.typed(over, None);
                if in_place {
                    if matches!(self.table.values[over_ty], TypeData::Array(_)) {
                        self.write_place(over, true);
                    } else if !matches!(self.table.values[over_ty], TypeData::Error) {
                        self.error(
                            "X6",
                            self.spans.exprs[over],
                            "An in-place loop needs an array place that can change.",
                        );
                    }
                }
                let element = if in_place {
                    match self.table.values[over_ty] {
                        TypeData::Array(element) => element,
                        _ => self.table.put(TypeData::Error),
                    }
                } else {
                    match self.table.values[over_ty] {
                        TypeData::Array(element) => element,
                        TypeData::Map(key, value) => {
                            self.table.put(TypeData::Tuple(vec![key, value].into()))
                        }
                        TypeData::Set(element) => element,
                        TypeData::Error | TypeData::Never => over_ty,
                        TypeData::String => self.table.put(TypeData::Char),
                        TypeData::Range => self.table.put(TypeData::Int),
                        _ => {
                            self.error(
                                "not-iterable",
                                self.spans.exprs[over],
                                "This value is not an iterable collection.",
                            );
                            self.table.put(TypeData::Error)
                        }
                    }
                };
                if self.typing.replay.is_some() {
                    self.bind(pat, element, None);
                    return false;
                }
                self.loops.push(label.map(|name| (name, id)));
                self.scopes.push();
                self.bind(pat, element, None);
                self.block(&body, false);
                if in_place {
                    self.accesses
                        .push(loops::Accesses::Loop { over, pat, body });
                }
                self.scopes.pop();
                self.loops.pop();
                false
            }
            Stmt::CfgIf {
                then, otherwise, ..
            } => {
                if self.typing.replay.is_some() {
                    return self.typing.leaves[id.index()];
                }
                let a = self.block(&then, true);
                let b = self.block(&otherwise, true);
                matches!(self.table.values[a], TypeData::Never)
                    && matches!(self.table.values[b], TypeData::Never)
            }
        }
    }
    fn label_name(&mut self, label: Option<Symbol>, statement: StmtId) {
        let Some(label) = label else { return };
        if crate::diag::reserved_prefix(self.name(label)) {
            self.diagnostics.push(crate::diag::reserved_name(
                self.name(label),
                self.label_span(label, statement),
            ));
        }
        // Two nested loops of one body have two names (types, section 3.10).
        if let Some(&(_, first)) = (self.loops.iter().flatten()).find(|outer| outer.0 == label) {
            self.duplicate_name(
                label,
                self.label_span(label, first),
                self.label_span(label, statement),
            );
        }
        if self.typing.replay.is_none() && !self.typing.again {
            let slot = TypingNode::Stmt(statement).slot(self.body.exprs.len());
            self.typing.loops.insert(slot, self.loops.clone());
        }
    }
    fn label_span(&self, label: Symbol, statement: StmtId) -> Span {
        let start = self.spans.stmts[statement].start;
        Span::new(start, start + self.name(label).len() as u32)
    }
    fn duplicate_name(&mut self, name: Symbol, first: Span, second: Span) {
        let line = self.hir.lines.line(first.start) + 1;
        let mut d = diag(
            "duplicate-name",
            second,
            format!(
                "`{}` is declared two times in this scope; the first is on line `{line}`.",
                self.name(name)
            ),
        );
        d.labels.push(label(self.file, first, "First declaration."));
        self.diagnostics.push(d);
    }
    /// `always-traps` for the call `id` of `key` with this literal first argument.
    fn literal_trap(&mut self, key: &str, id: ExprId, argument: ExprId) {
        if let Some(literal) = self.literal_int(argument)
            && let Some(trap) = literal_trap(key, literal)
        {
            self.error(
                "always-traps",
                self.spans.exprs[id],
                format!("This always traps with `{trap}`."),
            );
        }
    }
    fn literal_int(&self, id: ExprId) -> Option<i128> {
        if let Expr::Lit(Lit::Int(text)) = &self.body.exprs[id] {
            integer(text)
        } else {
            None
        }
    }
    fn write(&mut self, id: ExprId) {
        self.write_place(id, false);
    }
    fn write_place(&mut self, id: ExprId, mutating: bool) {
        if matches!(self.table.values[self.out.exprs[id]], TypeData::Error) {
            return;
        }
        if self.out.chains[id].is_some() && !mutating {
            self.error(
                "assign-through-optional-chain",
                self.spans.exprs[id],
                "Test the receiver for `null` before assigning its field.",
            );
            return;
        }
        let mut root = id;
        let mut forced = false;
        loop {
            if self.out.chains[root].is_some() && !mutating {
                break;
            }
            match self.body.exprs[root] {
                Expr::Member { receiver, .. }
                    if matches!(
                        self.out.res[root],
                        Some(Res::Field(..) | Res::ShapeField(_) | Res::Payload(..))
                    ) =>
                {
                    root = receiver
                }
                Expr::Index { receiver, .. }
                    if matches!(
                        self.table.values[self.out.exprs[receiver]],
                        TypeData::Tuple(_)
                    ) =>
                {
                    self.error(if mutating { "X6" } else { "tuple-part-assignment" }, self.spans.exprs[id],
                        "A tuple is replaced as a whole. Construct a new tuple and assign it to a `let` binding.");
                    return;
                }
                Expr::Index { receiver, .. }
                    if matches!(
                        self.table.values[self.out.exprs[receiver]],
                        TypeData::Array(_)
                    ) =>
                {
                    root = receiver;
                }
                Expr::Call { callee, .. }
                    if forced
                        && matches!(self.out.res[callee], Some(Res::Def(def))
                        if matches!(&self.sigs.defs[&def].kind, DefKind::Fn { intrinsic: Some(key), .. } if key.as_ref() == "map.get"))
                        && matches!(self.body.exprs[root], Expr::Call { .. }) =>
                {
                    if let Expr::Member { receiver, .. } = self.body.exprs[callee] {
                        root = receiver;
                    } else {
                        break;
                    }
                }
                Expr::Call { callee, .. }
                    if matches!(self.out.res[callee], Some(Res::Def(def))
                    if matches!(&self.sigs.defs[&def].kind, DefKind::Fn { intrinsic: Some(key), .. } if matches!(key.as_ref(), "array.at" | "array.first" | "array.last" | "array.find" | "map.get"))) =>
                {
                    let Some(Res::Def(def)) = self.out.res[callee] else {
                        unreachable!()
                    };
                    self.error("X6", self.spans.exprs[id], match self.sigs.defs[&def].name.as_ref() {
                        "get" => "`get` gives a view that cannot change. Write `!` after it to change the entry of the map.".into(),
                        name => format!("`{name}` gives a view that cannot change. Find the index, then write the array element."),
                    });
                    return;
                }
                Expr::Force(value) => {
                    forced = true;
                    root = value;
                    continue;
                }
                _ => break,
            }
            forced = false;
        }
        if !matches!(self.body.exprs[root], Expr::Name(_)) {
            self.error(
                if mutating { "X6" } else { "not-a-place" },
                self.spans.exprs[id],
                if mutating {
                    "This value is a temporary. Store it in a `let` first."
                } else {
                    "The left side of `=` is not a place."
                },
            );
            return;
        }
        match self.out.res[root] {
            Some(Res::Local(local)) => {
                if !matches!(
                    self.body.locals[local].kind,
                    crate::LocalKind::Let
                        | crate::LocalKind::Param(crate::Written::Mut)
                        | crate::LocalKind::LoopVar { in_place: true }
                ) {
                    self.error(
                        if mutating { "X6" } else { "assign-to-read-only" },
                        self.spans.exprs[id],
                        if matches!(self.body.locals[local].kind, crate::LocalKind::LoopVar { .. }) {
                            let name = self.name(self.body.locals[local].name);
                            format!("`{name}` is a read-only copy of the element. Use `for (&{name} of ...)` to change the elements.")
                        } else if mutating {
                            let name = self.name(self.body.locals[local].name);
                            match self.body.locals[local].kind {
                                crate::LocalKind::Param(_) => {
                                    if self.body.self_local == Some(local) {
                                        "`self` is read-only. Write `&self` in the signature."
                                            .into()
                                    } else {
                                        format!("`{name}` is a read-only parameter. Copy it into a `let` to change the copy, or write `&{name}` in the signature.")
                                    }
                                }
                                _ => format!("`{name}` is read-only. Declare it with `let` to change it."),
                            }
                        } else if self.body.self_local == Some(local) {
                            "`self` is read-only. Write `&self` in the signature.".into()
                        } else {
                            format!("`{}` is read-only.", self.name(self.body.locals[local].name))
                        },
                    );
                }
                self.changed[local.index()] = true;
                self.event(id, EventKind::Write);
            }
            Some(Res::Def(def)) => {
                if !matches!(self.sigs.defs[&def].kind, DefKind::Let(_)) {
                    self.error(
                        if mutating {
                            "X6"
                        } else {
                            "assign-to-read-only"
                        },
                        self.spans.exprs[id],
                        format!("`{}` is read-only.", self.sigs.defs[&def].name),
                    );
                }
                self.write_fact((def, self.spans.exprs[id]));
            }
            _ => self.error(
                if mutating { "X6" } else { "not-a-place" },
                self.spans.exprs[id],
                "The left side of `=` is not a place.",
            ),
        }
    }
    fn finish_warnings(&mut self) {
        // The code with a syntax error can change every variable.
        let unread_code = self.malformed(self.spans.exprs[self.body.root]);
        // One pattern shares its declaration keyword. Replacing it by `const`
        // is safe only if none of that declaration's bindings changes.
        let changed_keywords: canoa_base::FxHashSet<_> = self
            .body
            .locals
            .iter()
            .filter(|(id, _)| self.changed[id.index()])
            .filter_map(|(id, _)| self.spans.local_keywords[id])
            .collect();
        // Only outermost unreachable statements are recorded, in source order.
        for (id, local) in self.body.locals.iter() {
            if !self.declared[id.index()]
                || self.name(local.name).starts_with('_')
                || matches!(self.table.values[self.out.locals[id]], TypeData::Error)
            {
                continue;
            }
            let span = self.spans.locals[id];
            let at = self
                .unreachable
                .partition_point(|statement| statement.start <= span.start);
            if at > 0 && span.end <= self.unreachable[at - 1].end {
                continue;
            }
            if !self.used[id.index()]
                && matches!(
                    local.kind,
                    crate::LocalKind::Const | crate::LocalKind::Let | crate::LocalKind::Bind
                )
            {
                let mut d = diag(
                    "unused-binding",
                    span,
                    format!("`{}` is never used.", self.name(local.name)),
                );
                d.unnecessary = true;
                d.fixes.push(fix(
                    self.file,
                    "Discard this binding",
                    false,
                    vec![(span, "_".into())],
                ));
                self.diagnostics.push(d);
            } else if !self.changed[id.index()]
                && matches!(local.kind, crate::LocalKind::Let)
                && !unread_code
            {
                let keyword = self.spans.local_keywords[id]
                    .filter(|keyword| !changed_keywords.contains(keyword));
                let message = if keyword.is_some() {
                    format!(
                        "`{}` is never changed; write `const`.",
                        self.name(local.name)
                    )
                } else {
                    format!(
                        "`{}` is never changed; bind it separately with `const`.",
                        self.name(local.name)
                    )
                };
                let mut d = diag("let-never-changes", span, message);
                if let Some(keyword) = keyword {
                    d.fixes.push(fix(
                        self.file,
                        "Write `const`",
                        true,
                        vec![(keyword, "const".into())],
                    ));
                }
                self.diagnostics.push(d);
            }
        }
    }
}
/// The trap of a call of `key` whose first argument is this literal (`language/diagnostics.md`, section 7.2).
fn literal_trap(key: &str, literal: i128) -> Option<&'static str> {
    match key {
        key if key.ends_with(".div") && literal == 0 => Some("division by zero"),
        "string.repeat" | "array.filled" if literal < 0 => Some("invalid argument"),
        "range.step" if literal < 1 => Some("invalid argument"),
        "float.toFixed" if !(0..=100).contains(&literal) => Some("invalid argument"),
        "process.exit" if !(0..=255).contains(&literal) => Some("conversion out of range"),
        "char.construct"
            if u32::try_from(literal)
                .ok()
                .and_then(char::from_u32)
                .is_none() =>
        {
            Some("invalid char")
        }
        _ => None,
    }
}
fn arg_expr(arg: &Arg) -> ExprId {
    match *arg {
        Arg::Value(e) | Arg::Mut(e) | Arg::Spread(e) => e,
    }
}
fn op_text(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Pow => "**",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::Coalesce => "??",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
    }
}

/// Evaluate the scalar constant-initializer subset of VAL8. A trap is not a constant initializer.
pub fn constant_value(hir: &FileHir, body: &Body, id: ExprId) -> Option<Lit> {
    let number = |lit: &Lit| -> Option<f64> {
        match lit {
            Lit::Int(s) => integer(s).map(|n| n as f64),
            Lit::Float(s) => s.parse().ok(),
            _ => None,
        }
    };
    match &body.exprs[id] {
        Expr::Lit(lit) => Some(lit.clone()),
        Expr::Template(parts) if parts.iter().all(|p| matches!(p, TemplatePart::Text(_))) => {
            Some(Lit::Str(
                parts
                    .iter()
                    .filter_map(|p| {
                        if let TemplatePart::Text(s) = p {
                            Some(&**s)
                        } else {
                            None
                        }
                    })
                    .collect::<String>()
                    .into(),
            ))
        }
        Expr::Member { receiver, name, .. } => {
            let Expr::Name(owner) = body.exprs[*receiver] else {
                return None;
            };
            match (hir.names.name(owner), hir.names.name(*name)) {
                ("int", "MAX") => Some(Lit::Int("9007199254740991".into())),
                ("int", "MIN") => Some(Lit::Int("-9007199254740991".into())),
                ("float", "NaN") => Some(Lit::Float("NaN".into())),
                ("float", "Infinity") => Some(Lit::Float("inf".into())),
                _ => None,
            }
        }
        Expr::Unary(op, operand) => {
            let value = constant_value(hir, body, *operand)?;
            match (op, value) {
                // The type of the literal has its own range, and its own `-0`.
                (UnOp::Neg, Lit::Int(s)) if matches!(body.exprs[*operand], Expr::Lit(_)) => {
                    Some(Lit::Int(format!("-{s}").into()))
                }
                (UnOp::Not, Lit::Bool(v)) => Some(Lit::Bool(!v)),
                (UnOp::Neg, Lit::Int(s)) => integer(&s).and_then(|n| checked_int(-n)),
                (UnOp::Neg, Lit::Float(s)) => {
                    Some(Lit::Float((-s.parse::<f64>().ok()?).to_string().into()))
                }
                _ => None,
            }
        }
        Expr::Binary(op, left, right) => {
            let a = constant_value(hir, body, *left)?;
            if let Lit::Bool(v) = a {
                if *op == BinOp::And && !v {
                    return Some(Lit::Bool(false));
                }
                if *op == BinOp::Or && v {
                    return Some(Lit::Bool(true));
                }
            }
            let b = constant_value(hir, body, *right)?;
            if let (Lit::Int(a), Lit::Int(b)) = (&a, &b) {
                let (a, b) = (integer(a)?, integer(b)?);
                let n = match op {
                    BinOp::Add => a.checked_add(b),
                    BinOp::Sub => a.checked_sub(b),
                    BinOp::Mul => a.checked_mul(b),
                    BinOp::Rem => a.checked_rem(b),
                    BinOp::Pow => u32::try_from(b).ok().and_then(|b| a.checked_pow(b)),
                    _ => None,
                };
                if matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Rem | BinOp::Pow
                ) {
                    return n.and_then(checked_int);
                }
            }
            if let (Some(a), Some(b)) = (number(&a), number(&b)) {
                return match op {
                    BinOp::Add => Some(Lit::Float((a + b).to_string().into())),
                    BinOp::Sub => Some(Lit::Float((a - b).to_string().into())),
                    BinOp::Mul => Some(Lit::Float((a * b).to_string().into())),
                    BinOp::Div => Some(Lit::Float((a / b).to_string().into())),
                    BinOp::Rem => Some(Lit::Float((a % b).to_string().into())),
                    BinOp::Pow => Some(Lit::Float(a.powf(b).to_string().into())),
                    BinOp::Eq => Some(Lit::Bool(a == b)),
                    BinOp::Ne => Some(Lit::Bool(a != b)),
                    BinOp::Lt => Some(Lit::Bool(a < b)),
                    BinOp::Le => Some(Lit::Bool(a <= b)),
                    BinOp::Gt => Some(Lit::Bool(a > b)),
                    BinOp::Ge => Some(Lit::Bool(a >= b)),
                    _ => None,
                };
            }
            match (op, a, b) {
                (BinOp::Add, Lit::Str(a), Lit::Str(b)) => Some(Lit::Str(format!("{a}{b}").into())),
                (BinOp::Eq, a, b) => Some(Lit::Bool(a == b)),
                (BinOp::Ne, a, b) => Some(Lit::Bool(a != b)),
                (BinOp::And, Lit::Bool(a), Lit::Bool(b)) => Some(Lit::Bool(a && b)),
                (BinOp::Or, Lit::Bool(a), Lit::Bool(b)) => Some(Lit::Bool(a || b)),
                _ => None,
            }
        }
        _ => None,
    }
}
/// Exact NUM4 interpretation of an arbitrarily long whole literal in a `float` context.
/// Decimal parsing rounds once; comparing its exact integer rendering rejects any rounding.
pub fn whole_literal_float(text: &str) -> Option<f64> {
    let clean = text.replace('_', "");
    let negative = clean.starts_with('-');
    let digits = clean.strip_prefix('-').unwrap_or(&clean);
    let radix = [
        ("0x", 16u32),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ]
    .into_iter()
    .find_map(|(prefix, radix)| digits.strip_prefix(prefix).map(|digits| (digits, radix)));
    if let Some((digits, radix)) = radix {
        let values: Vec<_> = digits
            .chars()
            .map(|c| c.to_digit(radix))
            .collect::<Option<_>>()?;
        if values.is_empty() {
            return None;
        }
        let first = values.iter().position(|&digit| digit != 0);
        let Some(first) = first else {
            return Some(if negative { -0.0 } else { 0.0 });
        };
        let last = values.iter().rposition(|&digit| digit != 0)?;
        let bits = radix.trailing_zeros() as usize;
        let bit_len =
            (values.len() - first - 1) * bits + (32 - values[first].leading_zeros()) as usize;
        let trailing = (values.len() - last - 1) * bits + values[last].trailing_zeros() as usize;
        if bit_len - trailing > 53 {
            return None;
        }
        let value = values
            .iter()
            .fold(0.0, |value, &digit| value * radix as f64 + digit as f64);
        return value
            .is_finite()
            .then_some(if negative { -value } else { value });
    }
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = clean.parse::<f64>().ok()?;
    if !value.is_finite() {
        return None;
    }
    let exact = format!("{value:.0}");
    let exact = exact
        .strip_prefix('-')
        .unwrap_or(&exact)
        .trim_start_matches('0');
    (exact == digits.trim_start_matches('0')).then_some(value)
}

/// The exact value of a number literal, when it is whole and an `i128` holds it.
pub fn whole_value(text: &str) -> Option<i128> {
    integer(text).or_else(|| {
        let text = text.replace('_', "").to_lowercase();
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let fraction = fraction.trim_end_matches('0');
        let digits = format!("{whole}{fraction}");
        if digits.trim_start_matches(['-', '0']).is_empty() {
            return Some(0);
        }
        let zeros = exponent
            .parse::<i64>()
            .ok()?
            .checked_sub(fraction.len() as i64)?;
        let digits = digits.parse::<i128>().ok()?;
        let power = 10i128.checked_pow(u32::try_from(zeros.unsigned_abs()).ok()?)?;
        if zeros >= 0 {
            digits.checked_mul(power)
        } else {
            (digits % power == 0).then(|| digits / power)
        }
    })
}

pub(crate) fn integer(text: &str) -> Option<i128> {
    let text = text.replace('_', "");
    let negative = text.starts_with('-');
    let digits = text.strip_prefix('-').unwrap_or(&text);
    let (s, radix) = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
        .map(|s| (s, 16))
        .or_else(|| {
            digits
                .strip_prefix("0b")
                .or_else(|| digits.strip_prefix("0B"))
                .map(|s| (s, 2))
        })
        .or_else(|| {
            digits
                .strip_prefix("0o")
                .or_else(|| digits.strip_prefix("0O"))
                .map(|s| (s, 8))
        })
        .unwrap_or((digits, 10));
    i128::from_str_radix(s, radix)
        .ok()
        .map(|v| if negative { -v } else { v })
}
fn checked_int(value: i128) -> Option<Lit> {
    (-9_007_199_254_740_991..=9_007_199_254_740_991)
        .contains(&value)
        .then(|| Lit::Int(value.to_string().into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportTarget, ResolveInput, declaration_files, lower_hir, resolve};
    pub(super) fn checked(source: &str) -> (FileHir, Signatures, FileTypes) {
        let mut files: Vec<_> = declaration_files()
            .iter()
            .enumerate()
            .map(|(n, (_, text))| {
                let parse = canoa_syntax::parse(text);
                lower_hir(FileId(n as u32), text, &parse)
            })
            .collect();
        let parse = canoa_syntax::parse(source);
        assert!(parse.errors.is_empty(), "{:?}", parse.errors);
        files.push(lower_hir(FileId(10), source, &parse));
        let inputs: Vec<_> = files
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                summary: &hir.summary,
                imports: &[] as &[ImportTarget],
                entry: hir.file == FileId(10),
                twin: None,
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        let hir = files.pop().unwrap();
        let types = check(FileId(10), &hir, &sigs, &Configs::default());
        (hir, sigs, types)
    }

    /// Four times the count takes less than eight times as long. Another program can take the processor in some of the runs, so
    /// each side keeps its shortest time.
    pub(super) fn assert_linear(count: usize, time: impl Fn(usize) -> std::time::Duration) {
        let (mut short, mut long) = (std::time::Duration::MAX, std::time::Duration::MAX);
        for run in 1..=10 {
            short = short.min(time(count));
            long = long.min(time(4 * count));
            if run >= 3 && long < short * 8 {
                return;
            }
        }
        panic!("{short:?} {long:?}");
    }
    pub(super) fn with_body_checker(source: &str, run: impl FnOnce(&mut BodyCheck<'_, '_>)) {
        let (hir, sigs, _) = checked(source);
        let (item_id, item) = hir.items.iter().last().unwrap();
        let ItemKind::Fn { sig, body } = &item.kind else {
            panic!("function")
        };
        let spans = &hir.index.bodies[*body];
        let body = &hir.bodies[*body];
        let mut table = Table::default();
        let result = match sig.result {
            Some(ty) => written_type(&hir, ty, &mut table, &sigs),
            None => table.put(TypeData::Void),
        };
        let globals = FxHashMap::default();
        let initializers_no_code = initializer_flags(FileId(10), &hir);
        let mut checker = BodyCheck::new(
            FileId(10),
            &hir,
            body,
            spans,
            &sigs,
            &globals,
            &initializers_no_code,
            &mut table,
            result,
            sig.result.is_some(),
            Some(item_id),
        );
        for (pat, param) in body.params.iter().zip(&sig.params) {
            let ty = written_type(&hir, param.ty, checker.table, &sigs);
            checker.bind(*pat, ty, None);
        }
        checker.prepare_control();
        checker.expr(body.root, None);
        checker.settle_types();
        run(&mut checker);
    }

    /// The checker recurses over the tree, so a frame of `BodyCheck` counts once for each level. This nest needed
    /// 1975 KiB of stack before SYN5 and 2006 KiB after it, too much for the 2 MiB of a test thread on Windows. It
    /// needs 1777 KiB now (debug build with debug information, Linux). After an overflow here, move rare paths and the
    /// texts of errors out of `expr_inner`, `call`, `member` and `instantiate_call`; do not raise the number.
    #[test]
    fn deep_nests_keep_the_frames_of_the_checker_small() {
        let mut found = "1".to_owned();
        for level in (0..16).rev() {
            found =
                format!("run({{ f: (q{level}) => q{level} + Map([[1, {found}]]).size, x: 1 }})");
        }
        let source = format!(
            "type Config<T> = {{ f: (v: T) => T, x: T }}; fn run<T>(c: Config<T>): T {{ return c.f(c.x) }}; \
             export fn main() {{ print({found}) }}"
        );
        let types = std::thread::Builder::new()
            .name("a nest of 16 generic calls in 1920 KiB".into())
            .stack_size(1920 << 10)
            .spawn(move || checked(&source).2)
            .expect("a thread starts")
            .join()
            .expect("the types");
        assert!(types.diagnostics.is_empty(), "{:?}", types.diagnostics);
    }

    #[test]
    fn equality_string_literals_only_take_raw_enum_context() {
        let (_, _, typed) = checked(
            r#"export fn invalid(value: int?) { print(value == "wrong"); print("wrong" == value) }"#,
        );
        let errors: Vec<_> = typed
            .diagnostics
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error)
            .map(|d| d.code)
            .collect();
        assert_eq!(errors, [canoa_base::Code(2317), canoa_base::Code(2317)]);
    }

    #[test]
    fn payload_writes_preserve_enclosing_tag_and_distinguish_loop_siblings() {
        let (_, _, typed) = checked(
            r#"
            type Detail = { score: int }
            enum State { Full(count: int, detail: Detail, items: int[], other: int[]), Empty }
            export fn run(input: State) {
                let value = input
                if (value is .Full) {
                    value.count++
                    value.detail.score = 4
                    value.items.push(5)
                    for (&item of value.items) { item += value.other.length }
                    print(value.count)
                }
            }
        "#,
        );
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn payload_writes_keep_readonly_roots_and_loop_overlap_errors() {
        let (_, _, typed) = checked(
            r#"
            enum State { Full(count: int, items: int[], other: int[]), Empty }
            export fn immutable(input: State) {
                if (input is .Full) { input.count = 1 }
                const value = State.Full(1, [2], [3])
                if (value is .Full) { value.count++ }
                match (input) {
                    .Full(count, items, other) => { count++ },
                    .Empty => {},
                }
            }
            export fn overlapping(input: State) {
                let value = input
                if (value is .Full) {
                    for (&item of value.items) { item += value.items.length }
                }
            }
        "#,
        );
        let readonly = crate::diag::row("assign-to-read-only").0;
        let overlap = crate::diag::row("X3").0;
        assert_eq!(
            typed
                .diagnostics
                .iter()
                .filter(|d| d.code == readonly)
                .count(),
            3,
            "{:?}",
            typed.diagnostics
        );
        assert_eq!(
            typed
                .diagnostics
                .iter()
                .filter(|d| d.code == overlap)
                .count(),
            1,
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn match_coverage_reports_the_missing_boolean_case() {
        let (_, _, typed) =
            checked("export fn select(flag: bool): int { return match (flag) { true => 1, } }");
        assert!(
            typed
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == crate::diag::row("non-exhaustive").0),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn collection_literals_use_array_and_tuple_contexts() {
        let source = r#"
            fn accepts(values: float?[]) { print(values.length) }
            export fn run() {
                const empty: int[] = []
                const pair: [string, int] = ["Ada", 2]
                const nested: int[][] = [[1, 2], []]
                print(empty.length)
                print(pair[0])
                print(pair[1])
                print(nested[0].length)
                accepts([null, 1, 2.5])
            }
        "#;
        let (hir, signatures, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn collection_literal_inference_handles_null_and_numeric_order() {
        for literal in ["[null, 1, 2.5]", "[2.5, null, 1]", "[1, 2.5, null]"] {
            let source = format!(
                "fn accepts(values: float?[]) {{ print(values.length) }}; export fn run() {{ const values = {literal}; accepts(values) }}"
            );
            let (hir, signatures, typed) = checked(&source);
            assert!(
                hir.diagnostics.is_empty(),
                "{literal}: {:?}",
                hir.diagnostics
            );
            assert!(
                signatures.errors.is_empty(),
                "{literal}: {:?}",
                signatures.errors
            );
            assert!(
                typed
                    .diagnostics
                    .iter()
                    .all(|d| d.severity != canoa_base::Severity::Error),
                "{literal}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn collection_numeric_context_applies_to_signed_literals() {
        let source = "fn accepts(values: float[]) { print(values.length) }; export fn run() { const values = [-9007199254740992, 1.5]; accepts(values) }";
        let (hir, signatures, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn collection_element_inference_reaches_the_loop_solution() {
        let source = r#"
            export fn run(flag: bool) {
                let current: int? = 1
                while (flag) {
                    const values = [current]
                    current = 1
                    print(current)
                    print(values[0] + 1)
                    current = null
                }
            }
        "#;
        let (hir, signatures, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        let errors: Vec<_> = typed
            .diagnostics
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error)
            .collect();
        assert_eq!(errors.len(), 1, "{:?}", typed.diagnostics);
        assert_eq!(errors[0].code, crate::diag::row("optional-operand").0);
    }

    #[test]
    fn collection_reads_use_optional_receiver_facts_and_literal_spreads() {
        let source = r#"
            export fn run(values: int[]?) {
                if (values == null) { return }
                const joined = [...values, 3]
                print(joined[0])
                const maybe: int?[] = [null, 2]
                print(maybe[1] ?? 0)
            }
        "#;
        let (hir, signatures, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn collection_tuple_inference_keeps_individual_numeric_types() {
        let source = "fn takes_int(value: int) { print(value) }; export fn run() { const pair = [1, \"text\", 2.5]; takes_int(pair[0]); print(pair[2]) }";
        let (hir, signatures, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn collection_index_diagnostics_identify_the_operation() {
        for (source, code) in [
            (
                "export fn run(pair: [int, string], index: int) { print(pair[index]) }",
                "tuple-index",
            ),
            (
                "export fn run(pair: [int, string]) { print(pair[2]) }",
                "tuple-index",
            ),
            (
                "export fn run(pair: [int, string]) { print(pair[0.5]) }",
                "tuple-index",
            ),
            (
                "export fn run(text: string) { print(text[0]) }",
                "string-index",
            ),
            (
                "export fn run(value: int) { print(value[0]) }",
                "not-indexable",
            ),
            (
                "export fn run() { const values = []; _ = values }",
                "empty-array-no-type",
            ),
        ] {
            let (hir, signatures, typed) = checked(source);
            assert!(
                hir.diagnostics.is_empty(),
                "{source}: {:?}",
                hir.diagnostics
            );
            assert!(
                signatures.errors.is_empty(),
                "{source}: {:?}",
                signatures.errors
            );
            let errors: Vec<_> = typed
                .diagnostics
                .iter()
                .filter(|d| d.severity == canoa_base::Severity::Error)
                .collect();
            assert_eq!(errors.len(), 1, "{source}: {:?}", typed.diagnostics);
            assert_eq!(
                errors[0].code,
                crate::diag::row(code).0,
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn control_names_respect_a_nested_shadow_of_a_never_function() {
        let (_, _, typed) = checked(
            "fn stop(): never { trap(\"stop\") }; export fn run(flag: bool) { if (flag) { const stop = 1; stop(); print(1) }; stop(); print(2) }",
        );
        let unreachable: Vec<_> = typed
            .diagnostics
            .iter()
            .filter(|error| error.code == crate::diag::row("unreachable-code").0)
            .collect();
        assert_eq!(unreachable.len(), 1, "{:?}", typed.diagnostics);
        let text = "fn stop(): never { trap(\"stop\") }; export fn run(flag: bool) { if (flag) { const stop = 1; stop(); print(1) }; stop(); print(2) }";
        assert_eq!(
            &text[unreachable[0].span.start as usize..unreachable[0].span.end as usize],
            "print(2)"
        );
    }

    #[test]
    fn a_lost_narrowing_fact_names_the_test_and_assignment() {
        let (_, _, typed) = checked(
            "type Note = { value: int }\nexport fn run(input: Note?) {\n  let current = input\n  if (current != null) {\n    current = null\n    print(current.value)\n  }\n}",
        );
        let error = typed
            .diagnostics
            .iter()
            .find(|error| error.code == crate::diag::row("optional-member").0)
            .unwrap();
        assert_eq!(
            error.notes,
            ["The test on line 4 ends at the assignment on line 5."]
        );
    }

    #[test]
    fn ended_fact_notes_follow_field_paths_and_optional_arguments() {
        for use_value in [
            "print(current.value + 1)",
            "accept(current.value)",
            "print(-current.value)",
        ] {
            let source = format!(
                "type Note = {{ value?: int }}\nfn accept(value: int) {{ print(value) }}\nexport fn run(input: Note) {{\n  let current = input\n  if (current.value != null) {{\n    current.value = null\n    {use_value}\n  }}\n}}"
            );
            let (_, _, typed) = checked(&source);
            let error = typed.diagnostics.iter().find(|error| matches!(error.code, code if code == crate::diag::row("optional-operand").0 || code == crate::diag::row("type-mismatch").0)).unwrap();
            assert_eq!(
                error.notes,
                ["The test on line 5 ends at the assignment on line 6."],
                "{use_value}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn payload_notes_name_the_call_that_ends_the_fact() {
        for (place, access, call) in [
            // A function with `&`, a method of the enum, and a method of the value around it.
            ("own", "own.n = renew(&own)", "renew"),
            ("own", "own.n = own.wipe()", "own.wipe"),
            ("own", "own.xs[own.wipe()] = 1", "own.wipe"),
            ("box.shape", "box.shape.n = box.wipe()", "box.wipe"),
            (
                "box.shape",
                "box.shape.xs[box.shape.wipe()] = 1",
                "box.shape.wipe",
            ),
            // The method is known only after narrowing.
            ("maybe", "maybe.xs[maybe.wipe()] = 1", "maybe.wipe"),
            // A method that changes the shared variable by its name.
            ("shared", "shared.n = box.out()", "box.out"),
        ] {
            let source = format!(
                "export enum Shape {{ Dot(n: int, xs: int[]), Empty }}\nexport type Box = {{ shape: Shape }}\nlet shared: Shape = .Empty\nimpl Shape {{ fn wipe(&self): int {{ self = .Empty; return 0 }} }}\nimpl Box {{\n  fn wipe(&self): int {{ self.shape = .Empty; return 0 }}\n  fn out(&self): int {{ shared = .Empty; return 0 }}\n}}\nfn renew(&shape: Shape): int {{ shape = .Empty; return 0 }}\nexport fn run(&own: Shape, &box: Box, &maybe: Shape?) {{\n  if (maybe != null && {place} is .Dot) {{ {access} }}\n}}"
            );
            let (_, _, typed) = checked(&source);
            let errors: Vec<_> = (typed.diagnostics.iter())
                .filter(|error| error.code == crate::diag::row("payload-needs-narrowing").0)
                .collect();
            assert_eq!(errors.len(), 1, "{access}: {:?}", typed.diagnostics);
            assert_eq!(
                errors[0].notes,
                [format!(
                    "`{place}` can change in the call to `{call}`, which runs before this access. Put its value in a `const` first, and then test `{place}` again."
                )],
            );
        }
    }

    #[test]
    fn shared_root_notes_name_normal_and_hidden_calls() {
        for (setup, effect, expected) in [
            (
                "",
                "touch()",
                "`current` can change in the call to `touch`. Take a `const` first: `const user = current ?? return`.",
            ),
            (
                "const total: int = number();",
                "_ = total",
                "When `total` is first used, its initializer runs and can change `current`.",
            ),
            (
                "type Box = { count: int = number() };",
                "const box: Box = {}; print(box.count)",
                "The default of the field `count` runs here and can change `current`.",
            ),
        ] {
            let source = format!(
                "type Note = {{ value: int }}; let current: Note? = null; fn touch() {{}}; fn number(): int {{ return 3 }}; {setup} export fn run() {{ if (current != null) {{ {effect}; print(current.value) }} }}"
            );
            let (_, _, typed) = checked(&source);
            let error = typed
                .diagnostics
                .iter()
                .find(|error| error.code == crate::diag::row("optional-member").0)
                .unwrap();
            // The row `ts-narrow-lost` gives the message; a hidden call gives a note.
            if effect == "touch()" {
                assert_eq!(error.message, expected);
            } else {
                assert_eq!(error.notes, [expected]);
            }
        }
        let (_, _, typed) = checked(
            "type Note = { value: int }; let current: Note? = null; const total: int = 1 + 2; export fn run() { if (current != null) { _ = total; print(current.value) } }",
        );
        assert!(
            !typed
                .diagnostics
                .iter()
                .any(|error| error.code == crate::diag::row("optional-member").0)
        );
    }

    #[test]
    fn receiver_store_proofs_are_taken_after_rhs_call_effects() {
        for (binding, body, expected) in [
            (
                "",
                "let current = input; if (current != null) { current.value = number() }",
                true,
            ),
            (
                "let current: Note? = null;",
                "if (current != null) { current.value = number() }",
                false,
            ),
        ] {
            // M2-13 enables module-state source programs. Its HIR already lets
            // this control distinguish a shared root from a local root.
            let source = format!(
                "type Note = {{ value: int }}; {binding} fn number(): int {{ return 3 }}; export fn run(input: Note?) {{ {body} }}"
            );
            let (hir, _, typed) = checked(&source);
            let (_, item) = hir.items.iter().last().unwrap();
            let ItemKind::Fn { body, .. } = item.kind else {
                unreachable!()
            };
            let mut receivers = 0;
            for (_, statement) in hir.bodies[body].stmts.iter() {
                if let Stmt::Assign { place, .. } = statement
                    && let Expr::Member { receiver, .. } = hir.bodies[body].exprs[*place]
                {
                    assert!(
                        typed.bodies[body].narrowed[receiver],
                        "the guard proves the receiver before the RHS"
                    );
                    assert_eq!(typed.bodies[body].store_narrowed[receiver], expected);
                    receivers += 1;
                }
            }
            assert_eq!(receivers, 1);
        }
    }

    #[test]
    fn flow_loop_phis_include_mutating_argument_writes() {
        let (mut hir, signatures, _) = checked(
            "fn clear(&value: int?) { print(value ?? 0) }; export fn run(flag: bool) { let value: int? = 1; while (flag) { print(value + 1); clear(value) } }; export fn main() {}",
        );
        // Native & passing has a later owner. Supply its canonical HIR argument
        // directly; the write must be inferred from the contract, not the body.
        for body_index in 0..hir.bodies.len() {
            let body = &mut hir.bodies[BodyId::new(body_index)];
            for index in 0..body.exprs.len() {
                let id = ExprId::new(index);
                let call = matches!(body.exprs[id], Expr::Call { callee, .. } if matches!(body.exprs[callee], Expr::Name(name) if hir.names.name(name) == "clear"));
                if call
                    && let Expr::Call { args, .. } = &mut body.exprs[id]
                    && let Arg::Value(value) = args[0]
                {
                    args[0] = Arg::Mut(value);
                }
            }
        }
        let typed = check(FileId(10), &hir, &signatures, &Configs::default());
        assert!(
            typed
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == crate::diag::row("optional-operand").0),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn a_redundant_optional_call_of_a_named_never_function_still_cuts_flow() {
        let (_, _, typed) = checked("export fn main() { trap?.(\"stop\"); print(1) }");
        let codes: Vec<_> = typed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert!(codes.contains(&crate::diag::row("redundant-null-check").0));
        assert!(codes.contains(&crate::diag::row("unreachable-code").0));
        assert_eq!(codes.len(), 2);
    }

    #[test]
    fn flow_graph_size_does_not_multiply_reads_by_loop_edges() {
        let mut counts = Vec::new();
        for size in [1_000, 16_000] {
            let source = format!(
                "export fn run(flag: bool, value: int?) {{ if (value != null) {{ while (flag) {{ {} }} }} }}",
                "print(value + 1);".repeat(size)
            );
            with_body_checker(&source, |checker| {
                checker.run_narrow();
                assert!(checker.diagnostics.is_empty());
                let (versions, phis) = checker.flow.as_ref().unwrap().version_counts();
                assert_eq!(phis, 0, "a loop with no relevant writes needs no phi");
                counts.push(versions);
            });
        }
        assert_eq!(counts[0], counts[1]);
    }

    #[test]
    fn flow_graph_scoped_bindings_grow_linearly_in_nested_loops() {
        for depth in [8, 32] {
            let mut source = "export fn run(flag: bool) {".to_owned();
            for level in 0..depth {
                source.push_str(&format!("const value{level}: int? = 1; if (flag) {{ while (flag) {{ print(value{level} + 1);"));
            }
            source.push_str(&"}}".repeat(depth));
            source.push('}');
            with_body_checker(&source, |checker| {
                checker.run_narrow();
                assert!(checker.diagnostics.is_empty());
                let (versions, phis) = checker.flow.as_ref().unwrap().version_counts();
                assert_eq!(phis, 0);
                assert!(
                    versions <= depth * 3 + 2,
                    "{versions} versions for {depth} scopes"
                );
            });
        }
    }

    #[test]
    fn flow_retypes_a_conditional_without_poisoning_its_valid_branch() {
        let (hir, _, typed) = checked(
            "type User = { name: string }; export fn choose(value: User?): string { return value == null ? \"missing\" : value.name }; export fn main() {}",
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        for (body, source) in hir.bodies.iter() {
            for (id, expression) in source.exprs.iter() {
                if matches!(expression, Expr::Cond { .. }) {
                    assert_eq!(typed.types[typed.bodies[body].exprs[id]], TypeData::String);
                }
            }
        }
    }

    #[test]
    fn flow_narrows_guards_logic_and_early_exit() {
        for body in [
            "if (value != null) { print(value.name) }",
            "if (value != null && value.name == \"Ada\") { print(value.name) }",
            "if (value == null || value.name == \"Ada\") { print(value?.name) }",
            "_ = value ?? return; print(value.name)",
        ] {
            let source = format!(
                "type User = {{ name: string }}; export fn show(value: User?) {{ {body} }}; export fn main() {{}}"
            );
            let (_, _, typed) = checked(&source);
            assert!(
                typed.diagnostics.is_empty(),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn flow_loop_phis_and_inferred_types_reach_the_least_solution() {
        let (_, _, typed) = checked(
            r#"
fn show(value: int?) { print(value ?? 0) }
export fn count(flag: bool) {
  let x: int? = 1
  while (flag) {
    const y = x
    x = 5
    show(x)
    print(y + 1)
    x = null
  }
}
export fn main() {}
"#,
        );
        let codes: Vec<_> = typed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert_eq!(
            codes,
            [crate::diag::row("optional-operand").0],
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn flow_keeps_parent_and_sibling_facts_but_kills_written_descendants() {
        for (assignment, expected) in [
            ("copy.count = 1", None),
            ("copy = { child: null, count: 0 }", Some("optional-member")),
        ] {
            let source = format!(
                "type User = {{ name: string }}; type Root = {{ child?: User, count: int }}; export fn show(root: Root) {{ let copy = root; if (copy.child != null) {{ {assignment}; print(copy.child.name) }} }}; export fn main() {{}}"
            );
            let (_, _, typed) = checked(&source);
            let codes: Vec<_> = typed
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.code)
                .collect();
            let expected: Vec<_> = expected
                .into_iter()
                .map(|name| crate::diag::row(name).0)
                .collect();
            assert_eq!(codes, expected, "{source}: {:?}", typed.diagnostics);
        }
    }

    #[test]
    fn flow_loop_break_exit_preserves_its_surviving_non_null_fact() {
        let (_, _, typed) = checked(
            r#"
type User = { name: string }
export fn show(value: User?) {
  while (true) {
    if (value == null) { return }
    break
  }
  print(value.name)
}
export fn main() {}
"#,
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn a_bad_callee_still_resolves_its_argument_nodes() {
        let (_, _, typed) = checked("export fn main() { const value = 1; value(unknown) }");
        let codes: Vec<_> = typed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert_eq!(
            codes,
            [
                crate::diag::row("not-callable").0,
                crate::diag::row("unknown-name").0
            ]
        );
    }

    #[test]
    fn exit_retyping_uses_its_saved_loop_context() {
        with_body_checker(
            r#"
export fn run(flag: bool, value: int?): int {
  outer: while (flag) {
    print(value ?? break outer)
  }
  return value ?? 0
}
"#,
            |checker| {
                assert!(checker.diagnostics.is_empty());
                for (id, expression) in checker.body.exprs.iter() {
                    if matches!(expression, Expr::Break(_)) {
                        checker.typing.enqueue(id.index());
                    }
                }
                checker.settle_types();
                assert!(checker.diagnostics.is_empty());
            },
        );
    }

    #[test]
    fn nested_generic_calls_settle_after_a_narrowing_in_linear_work() {
        let mut counts = Vec::new();
        for depth in [8, 16, 32] {
            let calls = (0..depth).fold("k".to_owned(), |inner, _| {
                format!("both(() => {inner}, () => 1)[0]")
            });
            let source = format!(
                "fn both<T>(a: () => T, b: () => T): T[] {{ return [a(), b()] }}
                export fn run(h: float?): float {{ if (h == null) {{ return 0.5 }}; const k = h; const r = {calls}; return r + 0.5 }}"
            );
            with_body_checker(&source, |checker| {
                checker.run_narrow();
                let errors: Vec<_> = checker.diagnostics.iter().collect();
                assert!(errors.is_empty(), "{errors:?}");
                assert!(checker.typing.changes.iter().all(|&changes| changes < 8));
                counts.push(checker.typing.visits.iter().sum::<usize>());
            });
        }
        assert!(counts[2] - counts[1] <= 2 * (counts[1] - counts[0]) + 8);
    }

    #[test]
    fn type_wakeups_do_not_replay_unrelated_loop_statements() {
        let mut counts = Vec::new();
        for size in [1_000, 16_000] {
            let source = format!(
                "export fn run(flag: bool) {{ let x = 1; while (flag) {{ const y = x; x = 5; print(y + 1); {} x = 2 }} }}",
                "print(0);".repeat(size)
            );
            with_body_checker(&source, |checker| {
                let x = checker
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| checker.name(local.name) == "x")
                    .unwrap()
                    .0;
                let optional = checker.table.optional(checker.out.locals[x]);
                checker.set_local_type(x, optional);
                checker.settle_types();
                let errors: Vec<_> = checker.diagnostics.iter().map(|error| error.code).collect();
                assert_eq!(errors, [crate::diag::row("optional-operand").0]);
                for (id, expression) in checker.body.exprs.iter() {
                    if matches!(expression, Expr::Lit(Lit::Int(text)) if text.as_ref() == "0") {
                        assert_eq!(
                            checker.typing.visits[id.index()],
                            0,
                            "unrelated literal was retyped"
                        );
                    }
                }
                counts.push(checker.typing.visits.iter().sum::<usize>());
            });
        }
        assert!(counts[0] > 0);
        assert_eq!(
            counts[0], counts[1],
            "loop size changed the affected dependency graph"
        );
    }

    #[test]
    fn type_wakeups_replace_optional_chain_types_and_redundancy_diagnostics() {
        with_body_checker(
            "export fn run() { let x = \"hi\"; print(x?.count()); x = \"bye\" }",
            |checker| {
                let errors: Vec<_> = checker.diagnostics.iter().map(|error| error.code).collect();
                assert_eq!(errors, [crate::diag::row("redundant-null-check").0]);
                let x = checker
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| checker.name(local.name) == "x")
                    .unwrap()
                    .0;
                let optional = checker.table.optional(checker.out.locals[x]);
                checker.set_local_type(x, optional);
                checker.settle_types();
                assert!(checker.diagnostics.is_empty());
                let call = checker
                    .body
                    .exprs
                    .iter()
                    .find_map(|(id, expression)| match expression {
                        Expr::Call { callee, .. }
                            if matches!(checker.body.exprs[*callee], Expr::Member { .. }) =>
                        {
                            Some(id)
                        }
                        _ => None,
                    })
                    .unwrap();
                assert!(
                    matches!(checker.table.values[checker.out.exprs[call]], TypeData::Optional(inner) if checker.table.values[inner] == TypeData::Int)
                );
            },
        );
    }

    #[test]
    fn inferred_type_changes_wake_transitive_reads_past_an_intervening_write() {
        with_body_checker(
            r#"
export fn run(flag: bool) {
  let x = 1
  while (flag) {
    const y = x
    x = 5
    print(y + 1)
    x = 2
  }
}
"#,
            |checker| {
                assert!(checker.diagnostics.is_empty());
                let x = checker
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| checker.name(local.name) == "x")
                    .unwrap()
                    .0;
                let y = checker
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| checker.name(local.name) == "y")
                    .unwrap()
                    .0;
                let int = checker.out.locals[x];
                let optional = checker.table.optional(int);
                let facts = (
                    checker.calls.clone(),
                    checker.out.cfg.blocks[checker.out.cfg.entry].events.len(),
                );
                checker.set_local_type(x, optional);
                checker.settle_types();
                assert_eq!(checker.out.locals[y], optional);
                let errors: Vec<_> = checker.diagnostics.iter().map(|error| error.code).collect();
                assert_eq!(errors, [crate::diag::row("optional-operand").0]);
                assert_eq!(checker.calls.clone(), facts.0);
                assert_eq!(
                    checker.out.cfg.blocks[checker.out.cfg.entry].events.len(),
                    facts.1
                );
            },
        );
    }

    #[test]
    fn node_retyping_retains_closed_scope_binding_identities() {
        with_body_checker(
            r#"
export fn run() {
  let x = 1
  if (true) { const y = x; print(y + 1) }
  if (true) { const x = "shadow"; print(x) }
  x = 2
}
"#,
            |checker| {
                let x = checker
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| checker.name(local.name) == "x")
                    .unwrap()
                    .0;
                let optional = checker.table.optional(checker.out.locals[x]);
                checker.set_local_type(x, optional);
                checker.settle_types();
                let errors: Vec<_> = checker.diagnostics.iter().collect();
                assert_eq!(errors.len(), 1, "{errors:?}");
                assert_eq!(errors[0].code, crate::diag::row("optional-operand").0);
                let at = errors[0].span;
                assert_eq!(&checker.hir.text[at.start as usize..at.end as usize], "y");
            },
        );
    }

    #[test]
    fn node_retyping_preserves_value_and_callee_contexts_and_reachability() {
        with_body_checker(
            r#"
fn take(value: int) { print(value) }
fn next(): int { return 3 }
export fn run() {
  let x = 1
  take(x)
  print(next())
  x = 2
  return
  print(x + 1)
}
"#,
            |checker| {
                let x = checker
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| checker.name(local.name) == "x")
                    .unwrap()
                    .0;
                let optional = checker.table.optional(checker.out.locals[x]);
                let calls = checker.calls.clone();
                // Force a named callee to be revisited as well as the value reads.
                for (id, expr) in checker.body.exprs.iter() {
                    if matches!(expr, Expr::Name(name) if checker.name(*name) == "take")
                        && matches!(checker.out.res[id], Some(Res::Def(_)))
                    {
                        checker.typing.enqueue(id.index());
                    }
                }
                checker.set_local_type(x, optional);
                checker.settle_types();
                let errors: Vec<_> = checker.diagnostics.iter().map(|error| error.code).collect();
                assert_eq!(errors.len(), 2, "{errors:?}");
                assert!(errors.contains(&crate::diag::row("type-mismatch").0));
                assert!(errors.contains(&crate::diag::row("unreachable-code").0));
                assert_eq!(checker.calls.clone(), calls);
            },
        );
    }

    #[test]
    fn retyping_replaces_only_that_expression_diagnostics() {
        let (hir, sigs, _) = checked("export fn main() { print(null); print(null) }");
        let (body_id, body) = hir.bodies.iter().last().unwrap();
        let nulls: Vec<_> = body
            .exprs
            .iter()
            .filter_map(|(id, expr)| matches!(expr, Expr::Lit(Lit::Null)).then_some(id))
            .collect();
        let mut table = Table::default();
        let int = table.put(TypeData::Int);
        let optional = table.optional(int);
        let globals = FxHashMap::default();
        let initializers_no_code = initializer_flags(FileId(10), &hir);
        let mut checker = BodyCheck::new(
            FileId(10),
            &hir,
            body,
            &hir.index.bodies[body_id],
            &sigs,
            &globals,
            &initializers_no_code,
            &mut table,
            int,
            true,
            None,
        );
        checker.value(nulls[0], None);
        checker.value(nulls[1], None);
        assert_eq!(checker.diagnostics.iter().count(), 2);
        checker.value(nulls[0], Some(optional));
        let errors = checker.diagnostics.finish();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, crate::diag::row("null-no-type").0);
        assert_eq!(errors[0].span, hir.index.bodies[body_id].exprs[nulls[1]]);
    }

    #[test]
    fn an_unreachable_statement_keeps_only_its_reachability_diagnostic() {
        let (hir, _, typed) = checked(
            r#"
export fn main() {
  return
  const missing: int = "wrong"
  if (true) { let unused = 1; print(unknown) }
}
"#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let errors: Vec<_> = typed.diagnostics.iter().map(|error| error.code).collect();
        assert_eq!(
            errors,
            vec![crate::diag::row("unreachable-code").0],
            "{:?}",
            typed.diagnostics
        );
        let edit = &typed.diagnostics[0].fixes[0].edits[0];
        assert!(typed.diagnostics[0].fixes[0].safe);
        let mut repaired = hir.text.to_string();
        repaired.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
        let (_, _, repaired) = checked(&repaired);
        assert!(
            repaired.diagnostics.is_empty(),
            "{:?}",
            repaired.diagnostics
        );
    }

    #[test]
    fn unreachable_parts_of_a_reachable_statement_keep_their_diagnostics() {
        let (_, _, typed) = checked(
            r#"
type User = { name: string }
fn take(first: int, second: string) { print(first); print(second) }
export fn check(value: User?) {
  take(trap("stop"), value.name)
}
export fn main() {}
"#,
        );
        assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
        assert_eq!(
            typed.diagnostics[0].code,
            crate::diag::row("optional-member").0
        );
    }

    #[test]
    fn optional_chain_parts_keep_field_resolutions_and_inner_types() {
        let (hir, _, typed) = checked(
            "type Leaf = { text: string }; type Root = { leaf?: Leaf }; fn root(value: Root?): Root? { return value }; export fn main() { print(root(null)?.leaf!.text) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (body_id, body) = hir.bodies.iter().last().unwrap();
        let checked = &typed.bodies[body_id];
        for (id, expression) in body.exprs.iter() {
            if let Expr::Member { name, .. } = expression {
                assert!(checked.res[id].is_some(), "{id:?}: {expression:?}");
                let chain = checked.chains[id].expect("member belongs to the chain");
                assert!(chain.nullable);
                if hir.names.name(*name) == "text" {
                    assert_eq!(typed.types[chain.inner], TypeData::String);
                    assert_eq!(
                        typed.types[checked.exprs[id]],
                        TypeData::Optional(chain.inner)
                    );
                }
            }
        }
    }

    #[test]
    fn checked_unwrap_places_keep_the_mutability_of_their_root() {
        let (hir, _, typed) = checked(
            "type Note = { text: string }; fn keep(value: Note?): Note? { return value }; export fn main() { let copy = keep({ text: \"original\" }); copy!.text = \"changed\"; print(copy!.text) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, _, readonly) = checked(
            "type Note = { text: string }; export fn main() { const value: Note? = null; value!.text = \"changed\" }",
        );
        assert_eq!(readonly.diagnostics.len(), 1, "{:?}", readonly.diagnostics);
        assert_eq!(
            readonly.diagnostics[0].code,
            crate::diag::row("assign-to-read-only").0
        );
    }

    #[test]
    fn a_null_constant_has_no_lazy_initializer() {
        let (hir, _, typed) =
            checked("export const missing: int? = null; export fn main() { print(missing ?? 7) }");
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let declaration = hir
            .summary
            .decls
            .iter()
            .find(|declaration| declaration.name.as_ref() == "missing")
            .unwrap();
        let crate::DeclKind::Const(binding) = &declaration.kind else {
            panic!("constant summary")
        };
        assert!(
            binding.literal,
            "null cannot execute a shared-state initializer"
        );
        let (_, item) = hir
            .items
            .iter()
            .find(|(_, item)| hir.names.name(item.name) == "missing")
            .unwrap();
        let ItemKind::Const { init, .. } = item.kind else {
            panic!("constant")
        };
        assert_eq!(
            constant_value(&hir, &hir.bodies[init], hir.bodies[init].root),
            Some(Lit::Null)
        );
        assert!(
            typed
                .local_facts
                .fns
                .iter()
                .any(|function| function.constant)
        );
    }

    #[test]
    fn conditional_joins_are_independent_of_branch_order() {
        let source = r#"
export fn choose(flag: bool) {
  const a = flag ? null : 1
  const b = flag ? 1 : null
  const c = flag ? 9007199254740992 : 0.0
  const d = flag ? 0.0 : 9007199254740992
  print(a ?? 0)
  print(b ?? 0)
  print(c)
  print(d)
}
export fn main() {}
"#;
        let (hir, _, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, item) = hir
            .items
            .iter()
            .find(|(_, item)| hir.names.name(item.name) == "choose")
            .unwrap();
        let ItemKind::Fn { body, .. } = item.kind else {
            panic!("function")
        };
        for (local, binding) in hir.bodies[body].locals.iter() {
            let ty = typed.bodies[body].locals[local];
            match hir.names.name(binding.name) {
                "a" | "b" => assert!(
                    matches!(typed.types[ty], TypeData::Optional(inner) if typed.types[inner] == TypeData::Int)
                ),
                "c" | "d" => assert_eq!(typed.types[ty], TypeData::Float),
                _ => {}
            }
        }
    }

    #[test]
    fn optional_record_context_reaches_the_record_literal() {
        let (hir, sigs, typed) = checked(
            "export type User = { name: string }; export fn user(): User? { return { name: \"Ada\" } }; export fn main() {}",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn optional_uses_require_a_non_null_value() {
        for (function, error) in [
            (
                "export fn f(value: User?) { print(value.name) }",
                "optional-member",
            ),
            (
                "export fn f(value: int?) { print(value + 1) }",
                "optional-operand",
            ),
            (
                "export fn f(value: int?) { print(-value) }",
                "optional-operand",
            ),
            (
                "export fn f(value: int?) { print(value < 1) }",
                "optional-compare",
            ),
        ] {
            let source =
                format!("type User = {{ name: string }}; {function}; export fn main() {{}}");
            let (hir, _, typed) = checked(&source);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            assert_eq!(
                typed.diagnostics.len(),
                1,
                "{source}: {:?}",
                typed.diagnostics
            );
            assert_eq!(
                typed.diagnostics[0].code,
                crate::diag::row(error).0,
                "{source}"
            );
        }
    }

    #[test]
    fn optional_operator_errors_and_redundant_checks_do_not_cascade() {
        for (function, error) in [
            (
                "export fn f(value: int): int { return value ?? 7 }",
                "redundant-null-check",
            ),
            (
                "export fn f(value: int): int { return value! }",
                "redundant-null-check",
            ),
            (
                "export fn f(value: int): bool { return value == null }",
                "never-null",
            ),
            (
                "export fn f(): bool { return null == null }",
                "null-no-type",
            ),
            (
                "export fn f(value: int?): int { return value ?? \"wrong\" }",
                "type-mismatch",
            ),
            (
                "export fn f(value: int?): int { return value ?? print(1) }",
                "void-value",
            ),
        ] {
            let source = format!("{function}\nexport fn main() {{}}");
            let (hir, _, typed) = checked(&source);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            assert_eq!(
                typed.diagnostics.len(),
                1,
                "{source}: {:?}",
                typed.diagnostics
            );
            assert_eq!(
                typed.diagnostics[0].code,
                crate::diag::row(error).0,
                "{source}"
            );
        }
    }

    #[test]
    fn optional_operators_use_context_and_null_tests_work_in_both_orders() {
        let source = r#"
export fn fallback(value: int?): int { return value ?? 7 }
export fn unwrap(value: int?): int { return value! }
export fn absent(): int { return null ?? 7 }
export fn stop(value: int?): int { return value ?? trap("missing") }
export fn testLeft(value: int?): bool { return null == value }
export fn testRight(value: int?): bool { return value != null }
export fn main() {}
"#;
        let (hir, sigs, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn optional_conversion_does_not_convert_inside_an_optional() {
        let mut table = Table::default();
        let int = table.put(TypeData::Int);
        let float = table.put(TypeData::Float);
        let string = table.put(TypeData::String);
        let optional_int = table.put(TypeData::Optional(int));
        let optional_float = table.put(TypeData::Optional(float));
        assert!(table.fits(int, optional_int));
        assert!(table.fits(int, optional_float));
        assert!(table.fits(float, optional_float));
        assert!(!table.fits(optional_int, optional_float));
        assert!(!table.fits(optional_int, int));
        assert!(!table.fits(string, optional_int));
    }

    #[test]
    fn null_requires_optional_context_and_reports_one_error_per_literal() {
        let (hir, _, typed) = checked(
            "export fn main() { const missing = null; const bad: int = null; print(missing); print(bad) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let codes: Vec<_> = typed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert_eq!(
            codes,
            [
                crate::diag::row("null-no-type").0,
                crate::diag::row("type-mismatch").0
            ]
        );
    }

    #[test]
    fn optional_literals_take_the_expected_type_and_values_lift_once() {
        let source = r#"
fn keep(value: int?): int? { return value }
fn number(value: float?): float? { return value }
export fn main() {
  let value: int? = null
  value = 1
  keep(value)
  number(1)
  number(null)
}
"#;
        let (hir, sigs, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, main) = hir
            .items
            .iter()
            .find(|(_, item)| hir.names.name(item.name) == "main")
            .unwrap();
        let ItemKind::Fn { body, .. } = main.kind else {
            panic!("main function")
        };
        let body_types = &typed.bodies[body];
        for (id, expr) in hir.bodies[body].exprs.iter() {
            if let Expr::Lit(Lit::Null) = expr {
                assert!(matches!(
                    typed.types[body_types.exprs[id]],
                    TypeData::Optional(_)
                ));
            }
        }
    }

    #[test]
    fn named_records_check_construction_projection_calls_and_nested_writes() {
        let source = r#"
type Deal = { title: string, amount: int, won: bool }
type Snapshot = { deal: Deal }
fn duplicate(value: Deal): Deal { return value }
export fn main() {
  const original: Deal = { title: "pipeline", amount: 10, won: false }
  let copy = duplicate(original)
  copy.amount = 20
  let snapshot: Snapshot = { deal: original }
  snapshot.deal.amount += 1
  print(original.amount)
  print(copy.amount)
  print(snapshot.deal.amount)
}
"#;
        let (hir, signatures, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        assert!(typed.bodies.iter().any(|(_, body)| {
            body.res
                .iter()
                .any(|(_, resolution)| matches!(resolution, Some(Res::Field(_, 1))))
        }));
    }

    #[test]
    fn record_field_errors_point_to_the_written_field() {
        let prefix = "type Deal = { title: string, amount: int, won: bool }; export fn main() { ";
        for (body, code, token) in [
            (
                "const d: Deal = { title: \"p\", amount: 1, won: false, missing: 0 }; print(d.title)",
                "unknown-field",
                "missing",
            ),
            (
                "const d: Deal = { title: \"p\", amount: 1, amount: 2, won: false }; print(d.title)",
                "duplicate-field",
                "amount",
            ),
            (
                "const d: Deal = { title: \"p\", amount: 1, won: false }; print(d.missing)",
                "unknown-member",
                "missing",
            ),
            (
                "const d: Deal = { title: \"p\", amount: 1, won: false }; d.missing = 0; print(d.title)",
                "unknown-member",
                "missing",
            ),
            (
                "const d: Deal = { title: \"p\", amount: 1, won: false }; d.missing += 1; print(d.title)",
                "unknown-member",
                "missing",
            ),
            (
                "const d: Deal = { title: \"p\", amount: 1, won: false }; d.missing++; print(d.title)",
                "unknown-member",
                "missing",
            ),
        ] {
            let source = format!("{prefix}{body} }}");
            let (hir, _, typed) = checked(&source);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
            let diagnostic = &typed.diagnostics[0];
            assert_eq!(diagnostic.code, crate::diag::row(code).0);
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                token
            );
        }
    }

    #[test]
    fn unknown_local_types_point_to_the_annotation() {
        for source in [
            "export fn main() { const value: Missing = 1; print(value) }",
            "type Deal = { amount: int }; export fn main() { const value: Deall = { amount: 1 }; print(value.amount) }",
            "fn Deal(): int { return 1 }; export fn main() { const value: Deal = 1; print(value) }",
        ] {
            let (hir, signatures, typed) = checked(source);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
            let diagnostics: Vec<_> = typed
                .diagnostics
                .iter()
                .filter(|d| d.severity == canoa_base::Severity::Error)
                .collect();
            assert_eq!(diagnostics.len(), 1, "{:?}", typed.diagnostics);
            let diagnostic = diagnostics[0];
            assert_eq!(diagnostic.code, crate::diag::row("unknown-type").0);
            let name = source
                .split("value: ")
                .nth(1)
                .unwrap()
                .split(' ')
                .next()
                .unwrap();
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                name
            );
        }
    }

    #[test]
    fn raw_enum_literal_fixes_use_the_matching_variant_only_in_expected_positions() {
        for expression in [
            "const value: E = 42",
            "const value = input == 42",
            "const value = 0x2a != input",
        ] {
            let source = format!(
                "enum E: int {{ Ready = 42 }}; export fn invalid(input: E) {{ {expression} }}"
            );
            let (_, _, typed) = checked(&source);
            let diagnostic = typed
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.code == crate::diag::row("literal-for-enum").0)
                .expect("literal mismatch");
            assert_eq!(diagnostic.fixes.len(), 1);
            assert_eq!(diagnostic.fixes[0].edits[0].text, ".Ready");
        }
        let (_, _, typed) = checked(
            "enum E: int { Ready = 42 }; export fn invalid(input: E) { const value = input + 42 }",
        );
        let diagnostic = typed
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == crate::diag::row("operator-types").0)
            .unwrap();
        assert!(diagnostic.fixes.is_empty());
        assert!(diagnostic.message.contains("input.raw"));
    }

    #[test]
    fn raw_enum_members_have_precise_types() {
        let source = r#"export enum Status: string { Draft = "draft", Done = "done" }
            enum Code: int { Missing = -1, Ready = 0x2a }
            export fn test(status: Status) {
                const raw: string = status.raw
                const parsed: Status? = Status.from(raw)
                const values: Status[] = Status.all
                const number: int = Code.Ready.raw
                const code: Code? = Code.from(number)
                assert(parsed == status)
                assert(code == Code.Ready)
                assert(values.length == 2)
            }"#;
        let (hir, sigs, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn unused_enum_type_parameters_need_a_type_argument() {
        let (_, sigs, typed) = checked(
            "enum Pending<T> { Empty }; export fn invalid() { const value = Pending.Empty; print(value) }",
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(
            typed
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code.0 == 2308),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn unit_enum_display_accepts_values_and_optionals() {
        let source = "export enum E { A, B }; export fn run(value: E, maybe: E?) { print(value); print(maybe); print(`${value} ${maybe}`) }";
        let (hir, sigs, typed) = checked(source);
        assert!(hir.diagnostics.is_empty() && sigs.errors.is_empty());
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn payload_enum_text_uses_the_derived_display_capability() {
        for expression in ["print(stage)", "print(`${stage}`)"] {
            let source = format!(
                "export enum Stage {{ New(value: int) }}; export fn invalid(stage: Stage) {{ {expression} }}"
            );
            let (hir, sigs, typed) = checked(&source);
            assert!(hir.diagnostics.is_empty() && sigs.errors.is_empty());
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        }
    }

    #[test]
    fn enum_name_fixes_are_contextual_and_ambiguity_stays_explicit() {
        for (source, code, replacement) in [
            (
                "enum Stage { New }; export fn main() { const value = .New; assert(value == Stage.New) }",
                "variant-no-type",
                "Stage.New",
            ),
            (
                "enum Stage { New }; export fn main() { const value: Stage = New; assert(value == Stage.New) }",
                "unknown-name",
                ".New",
            ),
            (
                "enum Stage { New }; export fn main() { const value: Stage = .New(); assert(value == Stage.New) }",
                "variant-args",
                "",
            ),
        ] {
            let (hir, sigs, typed) = checked(source);
            assert!(hir.diagnostics.is_empty() && sigs.errors.is_empty());
            let diagnostics: Vec<_> = typed
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.code == crate::diag::row(code).0)
                .collect();
            assert_eq!(diagnostics.len(), 1, "{:?}", typed.diagnostics);
            let fix = &diagnostics[0].fixes[0];
            assert!(fix.safe);
            assert_eq!(fix.edits[0].text, replacement);
            let mut corrected = source.to_string();
            let edit = &fix.edits[0];
            corrected.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
            let (_, _, typed) = checked(&corrected);
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        }
        let (_, _, typed) = checked(
            "enum A { New }; enum B { New }; export fn main() { const value = .New; print(value) }",
        );
        let diagnostic = typed
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == crate::diag::row("variant-no-type").0)
            .unwrap();
        assert!(diagnostic.fixes.is_empty());
    }

    #[test]
    fn record_mismatch_fixes_change_the_original_literal_and_check_cleanly() {
        for (source, code, safe, corrected) in [
            (
                "type Todo = { title: string }; fn take(value: Todo) { print(value.title) }; export fn main() { const todo = { title: \"milk\" }; const forwarded = todo; take(forwarded) }",
                "inline-to-named",
                false,
                "const todo: Todo = { title: \"milk\" }",
            ),
            (
                "fn take(value: { x: int, y: int }) { print(value.x) }; export fn main() { const x = 1; const p = { y: 2, x }; take(p) }",
                "field-order",
                false,
                "const p = { x, y: 2 }",
            ),
            (
                "fn take(value: { first: string, second: string }) { print(value.first) }; export fn main() { const p = { second: /* keep */ \"café\", first: \"tea\" }; take(p) }",
                "field-order",
                false,
                "const p = { first: \"tea\", second: /* keep */ \"café\" }",
            ),
        ] {
            let (hir, sigs, typed) = checked(source);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
            assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
            let diagnostic = &typed.diagnostics[0];
            assert_eq!(diagnostic.code, crate::diag::row(code).0);
            assert_eq!(diagnostic.fixes.len(), 1);
            let fix = &diagnostic.fixes[0];
            assert_eq!(fix.safe, safe);
            let mut edits = fix.edits.clone();
            edits.sort_by_key(|edit| std::cmp::Reverse(edit.span.start));
            let mut text = source.to_string();
            for edit in edits {
                assert_eq!(edit.file, hir.file);
                text.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
            }
            assert!(text.contains(corrected), "{text}");
            let (hir, sigs, typed) = checked(&text);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        }
    }

    #[test]
    fn records_require_all_fields_and_preserve_deep_read_only_roots() {
        for (source, code) in [
            (
                "type R = { x: int, y: int }; export fn main() { const r: R = { x: 1 }; print(r.x) }",
                "missing-field",
            ),
            (
                "type R = { x: int }; export fn main() { const r: R = { x: 1 }; r.x = 2; print(r.x) }",
                "assign-to-read-only",
            ),
            (
                "type R = { x: int }; fn change(r: R) { r.x = 2 }; export fn main() { change({ x: 1 }) }",
                "assign-to-read-only",
            ),
            (
                "type R = { x: int }; fn make(): R { return { x: 1 } }; export fn main() { make().x = 2 }",
                "not-a-place",
            ),
        ] {
            let (hir, sigs, typed) = checked(source);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
            assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
            assert_eq!(
                typed
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == canoa_base::Severity::Error)
                    .map(|d| d.code)
                    .collect::<Vec<_>>(),
                [crate::diag::row(code).0],
                "{:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn record_defaults_are_checked_and_have_their_own_call_graph_keys() {
        let source = "type R = { x: int = next() }; fn next(): int { print(\"default\"); return 1 }; export fn main() { const r: R = {}; print(r.x) }";
        let (hir, _, typed) = checked(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let def = DefId {
            file: FileId(10),
            decl: crate::DeclIndex(0),
        };
        let key = FnKey::Default(def, 0);
        let default = typed
            .local_facts
            .fns
            .iter()
            .find(|facts| facts.key == key)
            .unwrap();
        assert!(
            default
                .calls
                .iter()
                .any(|(key, _)| matches!(key, FnKey::Def(def) if def.decl == crate::DeclIndex(1)))
        );
        assert!(
            typed
                .local_facts
                .fns
                .iter()
                .any(|facts| facts.calls.iter().any(|(called, _)| *called == key))
        );
        let (_, _, invalid) = checked("type R = { x: int = \"wrong\" }");
        assert_eq!(
            invalid
                .diagnostics
                .iter()
                .map(|d| d.code)
                .collect::<Vec<_>>(),
            [crate::diag::row("type-mismatch").0]
        );
    }

    #[test]
    fn inferred_export_fixes_need_bodies_that_summaries_do_not_contain() {
        let (integer, _, integer_types) = checked("export const VALUE = 1 + 2");
        let (float, _, float_types) = checked("export const VALUE = 1.0 + 2.0");
        assert_eq!(
            integer.summary, float.summary,
            "TYP8 keeps summaries unchanged by initializer-body edits"
        );
        for (typed, expected) in [(&integer_types, ": int"), (&float_types, ": float")] {
            assert_eq!(typed.diagnostics.len(), 1);
            let diagnostic = &typed.diagnostics[0];
            assert_eq!(diagnostic.code, canoa_base::Code(2209));
            assert_eq!(diagnostic.fixes[0].edits[0].text, expected);
        }
    }
    #[test]
    fn reserved_local_parameter_loop_and_label_names_have_exact_spans() {
        for (source, name) in [
            (
                "export fn main() { const cn_value = 1; print(cn_value) }",
                "cn_value",
            ),
            (
                "fn f(cnArg: int) { print(cnArg) }; export fn main() { f(1) }",
                "cnArg",
            ),
            (
                "export fn main() { for (const CnIndex of 0..<2) { print(CnIndex) } }",
                "CnIndex",
            ),
            (
                "export fn main() { cnLoop: while (true) { break cnLoop } }",
                "cnLoop",
            ),
        ] {
            let (_, _, typed) = checked(source);
            assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
            let diagnostic = &typed.diagnostics[0];
            assert_eq!(diagnostic.code, canoa_base::Code(2014));
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                name
            );
            assert!(diagnostic.fixes.is_empty());
        }
    }
    #[test]
    fn lexical_number_errors_do_not_cascade_into_type_errors() {
        for source in [
            "export fn main() { print(0x) }",
            "export fn main() { print(1n) }",
        ] {
            let parsed = canoa_syntax::parse(source);
            assert!(!parsed.errors.is_empty());
            let mut hirs: Vec<_> = declaration_files()
                .iter()
                .enumerate()
                .map(|(n, (_, text))| lower_hir(FileId(n as u32), text, &canoa_syntax::parse(text)))
                .collect();
            hirs.push(lower_hir(FileId(10), source, &parsed));
            let inputs: Vec<_> = hirs
                .iter()
                .map(|hir| ResolveInput {
                    file: hir.file,
                    path: "main.cn",
                    summary: &hir.summary,
                    imports: &[],
                    entry: hir.file == FileId(10),
                    twin: None,
                })
                .collect();
            let signatures = resolve(&inputs, &Configs::default());
            let typed = check(FileId(10), &hirs[10], &signatures, &Configs::default());
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        }
    }
    #[test]
    fn checks_scalar_program_from_source() {
        let (hir, _, types) = checked(
            "fn sum(n: int): int { let total = 0; for (const i of 0..<n) { total += i }; return total }\nexport fn main() { const text = `sum: ${sum(5)}`; print(text); assert(sum(5) == 10) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(types.diagnostics.is_empty(), "{:?}", types.diagnostics);
        assert!(types.types.iter().any(|(_, t)| *t == TypeData::String));
    }
    #[test]
    fn checks_prelude_methods_and_constants() {
        let (hir, _, types) = checked(
            "export fn main() { print(17.div(5)); print(`a😀`.count()); print(int.MAX); print(float.NaN); print(float.Infinity) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(types.diagnostics.is_empty(), "{:?}", types.diagnostics);
    }
    fn reachable_call_count(body: &BodyTypes) -> usize {
        let mut seen = vec![false; body.cfg.blocks.len()];
        let mut pending = vec![body.cfg.entry];
        let mut calls = 0;
        while let Some(block) = pending.pop() {
            if std::mem::replace(&mut seen[block.index()], true) {
                continue;
            }
            calls += body.cfg.blocks[block]
                .events
                .iter()
                .filter(|event| event.kind == EventKind::Call)
                .count();
            pending.extend(&body.cfg.blocks[block].succ);
        }
        calls
    }

    #[test]
    fn the_reused_graph_keeps_syntax_edges_and_literal_true_loop_exits() {
        for (source, calls) in [
            (
                "export fn main() { while (true) { print(1) }; print(2) }",
                1,
            ),
            (
                "export fn main() { while (true) { print(1); break }; print(2) }",
                2,
            ),
            (
                "export fn main() { while (false) { print(1) }; print(2) }",
                2,
            ),
            (
                "export fn main() { if (true) { print(1) } else { print(2) } }",
                2,
            ),
            ("export fn main() { trap(\"stop\"); print(2) }", 1),
            (
                "export fn main() { _ = false && (trap(\"stop\") == 0); print(2) }",
                2,
            ),
        ] {
            let (_, _, typed) = checked(source);
            let (_, body) = typed.bodies.iter().last().unwrap();
            assert_eq!(reachable_call_count(body), calls, "{source}");
        }
    }

    #[test]
    fn inferred_expression_types_do_not_change_source_graph_edges() {
        let source =
            "export fn run(value: int?) { if (value != null) { print(value + 1) }; print(0) }";
        let mut shapes = Vec::new();
        for poison in [false, true] {
            with_body_checker(source, |checker| {
                if poison {
                    let never = checker.table.put(TypeData::Never);
                    for index in 0..checker.body.exprs.len() {
                        checker.out.exprs[ExprId::new(index)] = never;
                        checker.out.uncoerced[ExprId::new(index)] = never;
                    }
                }
                checker.run_narrow();
                checker.finish_flow_graph();
                shapes.push(
                    checker
                        .out
                        .cfg
                        .blocks
                        .iter()
                        .map(|(_, block)| block.succ.clone())
                        .collect::<Vec<_>>(),
                );
            });
        }
        assert_eq!(shapes[0], shapes[1]);
    }

    #[test]
    fn scalar_cfg_has_branches_backedges_and_ordered_writes() {
        let (_, _, typed) = checked(
            "fn value(): int { return 1 }; export fn main() { let n = 0; n = value(); while (n < 4) { n++; if (n == 2) { continue }; if (n == 3) { break } }; print(n) }",
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, body) = typed.bodies.iter().last().unwrap();
        assert!(
            body.cfg
                .blocks
                .iter()
                .any(|(_, block)| block.succ.len() == 2)
        );
        assert!(
            body.cfg
                .blocks
                .iter()
                .any(|(id, block)| block.succ.iter().any(|next| next.0 < id.0))
        );
        let events = &body.cfg.blocks[body.cfg.entry].events;
        let call = events
            .iter()
            .position(|event| matches!(event.kind, EventKind::Call))
            .unwrap();
        let write = events
            .iter()
            .position(|event| matches!(event.kind, EventKind::Write))
            .unwrap();
        assert!(
            call < write,
            "assignment evaluates its RHS before writing the place"
        );
        let (_, _, typed) = checked("fn f(b: bool): int { if (b) { return 1 } else { return 2 } }");
        let (_, body) = typed.bodies.iter().next().unwrap();
        let entry = &body.cfg.blocks[body.cfg.entry];
        assert_eq!(entry.succ.len(), 2);
        assert!(
            entry
                .succ
                .iter()
                .all(|id| body.cfg.blocks[*id].succ.is_empty())
        );
        let (_, _, typed) = checked(
            "fn yes(): bool { return true }; export fn main() { print(false && yes()); for (const n of 0..<3) { print(n) } }",
        );
        let (_, body) = typed.bodies.iter().last().unwrap();
        assert!(
            body.cfg
                .blocks
                .iter()
                .filter(|(_, block)| block.succ.len() == 2)
                .count()
                >= 2
        );
    }
    #[test]
    fn arbitrary_whole_literals_keep_only_exact_floats() {
        let exact = "10715086071862673209484250490600018105614048117055336074437503883703510511249361224931983788156958581275946729175531468251871452856923140435984577574698574803934567774824230985421074605062371141877954182153046474983581941267398767559165543946077062914571196477686542167660429831652624386837205668069376";
        assert_eq!(whole_literal_float(exact), Some(2f64.powi(1000)));
        for (digits, power) in [
            (format!("0x1{}", "0".repeat(250)), 1000),
            (format!("0b1{}", "0".repeat(1000)), 1000),
            (format!("0o1{}", "0".repeat(333)), 999),
        ] {
            assert_eq!(whole_literal_float(&digits), Some(2f64.powi(power)));
            let (_, _, typed) = checked(&format!(
                "export fn main() {{ const x: float = {digits}; print(x) }}"
            ));
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        }
        let (_, _, typed) = checked(&format!(
            "export fn main() {{ const x: float = {exact}; print(x) }}"
        ));
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, _, typed) = checked(&format!(
            "fn f(n: float) {{ print(n) }}; export fn main() {{ const n: float = 0; f({exact}); print({exact} + n); print(n + {exact}) }}"
        ));
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        assert!(whole_literal_float(&format!("{exact}1")).is_none());
        assert!(whole_literal_float(&format!("0x1{}1", "0".repeat(250))).is_none());
        assert!(whole_literal_float(&format!("1{}", "0".repeat(400))).is_none());
        assert_eq!(
            whole_literal_float("-0").unwrap().to_bits(),
            (-0.0f64).to_bits()
        );
    }
    #[test]
    fn array_length_call_fixes_check_cleanly_and_preserve_comments() {
        for (expression, fixable) in [
            ("values.length()", true),
            ("values.length /* keep */ ()", false),
        ] {
            let source = format!("export fn measure(values: int[]) {{ print({expression}) }}");
            let (_, _, typed) = checked(&source);
            assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
            let diagnostic = &typed.diagnostics[0];
            assert_eq!(crate::diag::name_of(diagnostic.code), "property-call");
            assert_eq!(!diagnostic.fixes.is_empty(), fixable);
            if fixable {
                let edit = &diagnostic.fixes[0].edits[0];
                let mut corrected = source;
                corrected
                    .replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
                let (_, _, corrected) = checked(&corrected);
                assert!(
                    corrected.diagnostics.is_empty(),
                    "{:?}",
                    corrected.diagnostics
                );
            }
        }
    }

    #[test]
    fn tuple_pattern_fixes_preserve_mutable_siblings() {
        for (source, safe) in [
            (
                "export fn main() { let [first, second]: [int, int] = [1, 2]; first = 3; print(first); print(second) }",
                false,
            ),
            (
                "export fn main() { let [first, second]: [int, int] = [1, 2]; print(first); print(second) }",
                true,
            ),
        ] {
            let (_, _, typed) = checked(source);
            assert!(!typed.diagnostics.is_empty());
            for diagnostic in &typed.diagnostics {
                assert_eq!(crate::diag::name_of(diagnostic.code), "let-never-changes");
                assert_eq!(!diagnostic.fixes.is_empty(), safe);
                if safe {
                    let edit = &diagnostic.fixes[0].edits[0];
                    let mut corrected = source.to_string();
                    corrected.replace_range(
                        edit.span.start as usize..edit.span.end as usize,
                        &edit.text,
                    );
                    let (_, _, corrected) = checked(&corrected);
                    assert!(
                        corrected.diagnostics.is_empty(),
                        "{:?}",
                        corrected.diagnostics
                    );
                }
            }
        }
    }

    #[test]
    fn tuple_pattern_parts_keep_initializer_diagnostics_and_null_facts() {
        let (_, _, typed) = checked(
            "export fn main() { const [value, _]: [int?, string] = [1, \"one\"]; print(value + 1) }",
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, _, typed) = checked(
            "export fn main() { let [number, _] = [0, \"zero\"]; number = 0.5; print(number) }",
        );
        assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
        assert_eq!(
            crate::diag::name_of(typed.diagnostics[0].code),
            "start-as-float"
        );
    }

    #[test]
    fn let_warning_edits_only_the_declaration_token() {
        for source in [
            "export fn main() { let /* keep this let comment */ value = 1; print(value) }",
            "export fn main() { let\n  value = 1; print(value) }",
        ] {
            let (_, _, typed) = checked(source);
            assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
            let diagnostic = &typed.diagnostics[0];
            assert_eq!(crate::diag::name_of(diagnostic.code), "let-never-changes");
            assert_eq!(diagnostic.fixes.len(), 1);
            let correction = &diagnostic.fixes[0];
            assert!(correction.safe);
            assert_eq!(correction.edits.len(), 1);
            let edit = &correction.edits[0];
            assert_eq!(
                &source[edit.span.start as usize..edit.span.end as usize],
                "let"
            );
            let mut corrected = source.to_string();
            corrected.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
            assert_eq!(corrected, source.replacen("let", "const", 1));
            let (_, _, rechecked) = checked(&corrected);
            assert!(
                rechecked.diagnostics.is_empty(),
                "{:?}",
                rechecked.diagnostics
            );
        }
    }
    #[test]
    fn warnings_and_conservative_facts_from_source() {
        for (source, warning) in [
            ("export fn main() { const unused = 1 }", "unused-binding"),
            (
                "export fn main() { let n = 1; print(n) }",
                "let-never-changes",
            ),
            ("export fn main() { print(1.div(0)) }", "always-traps"),
            ("export fn main() { print(1 % 0) }", "always-traps"),
            ("export fn main() { print(2 ** -1) }", "always-traps"),
        ] {
            let (_, _, typed) = checked(source);
            assert_eq!(
                typed.diagnostics.len(),
                1,
                "{source}: {:?}",
                typed.diagnostics
            );
            assert_eq!(crate::diag::name_of(typed.diagnostics[0].code), warning);
            assert_eq!(typed.diagnostics[0].severity, canoa_base::Severity::Warning);
        }
        let (_, _, typed) = checked(
            "const VALUE = 2 * 3; fn bad() { print(missing) }; export fn main() { bad(); print(VALUE) }",
        );
        let facts = crate::solve_facts(
            &[(FileId(10), &typed.local_facts)],
            crate::FactsMode::Conservative,
        );
        assert_eq!(facts.constants.len(), 1);
        assert_eq!(facts.reach_error.len(), 2);
        assert!(
            facts
                .fns
                .values()
                .filter(|f| f.unknown)
                .all(|f| f.recursive && f.spawns && f.copies == u64::MAX)
        );
        let view = facts.view(&typed.local_facts, &[]);
        assert!(view.fns.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(view.constants.len(), 1);
        assert_eq!(view.reach_error.len(), 2);
        assert!(facts.get(FnKey::Test(FileId(10), 99)).unknown);
    }
    #[test]
    fn a_call_that_repeats_with_larger_type_arguments_is_an_error() {
        for (source, calls) in [
            (
                "fn nest<T>(x: T): int { return nest([x]) }",
                &["nest([x])"][..],
            ),
            (
                "fn a<T>(x: T): int { return b([x]) }; fn b<T>(x: T): int { return a(x) }",
                &["b([x])"],
            ),
            (
                "fn late<A, B>(a: A, b: B): int { return late([b], a) }",
                &["late([b], a)"],
            ),
            (
                "fn turn<A, B>(a: A, b: B): int { return turn([b], 1) }",
                &[],
            ),
            (
                "fn a<T>(x: T): int { return a(x) + b([x]) }; fn b<T>(x: T): int { return a(1) }",
                &[],
            ),
        ] {
            let (hir, _, typed) = checked(source);
            let file = FileId(10);
            let facts = crate::solve_facts(
                &[(file, &typed.local_facts)],
                crate::FactsMode::Conservative,
            );
            let found: Vec<_> = crate::fact_warnings(file, &hir, &typed, &facts)
                .iter()
                .map(|error| &source[error.span.start as usize..error.span.end as usize])
                .collect();
            assert_eq!(found, calls, "{source}");
        }
    }
    #[test]
    fn equality_checks_long_recursive_type_graphs_without_stack_growth() {
        let count = 4096;
        let mut source = String::new();
        for index in 0..count {
            source.push_str(&format!(
                "export type Link{index} = {{ next: Link{}? }}\n",
                (index + 1) % count
            ));
        }
        source.push_str("export fn same(left: Link0, right: Link0): bool { return left == right }\nexport fn main() {}\n");
        let (hir, signatures, typed) = checked(&source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(signatures.errors.is_empty(), "{:?}", signatures.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn reports_errors_without_cascades() {
        for (source, key) in [
            (
                "fn fraction(): float { return 0.5 }; export fn main() { let n = 0; n = fraction(); print(n) }",
                "start-as-float",
            ),
            (
                "export fn main() { const x = 0.5; let n = 0; n = x + 0.25; print(n) }",
                "start-as-float",
            ),
            (
                "export fn main() { const x = 0.5; let n = 0; n = x; print(n) }",
                "start-as-float",
            ),
            (
                "export fn main() { let n: int = 0; n = 0.5; print(n) }",
                "type-mismatch",
            ),
            ("export fn main() { print(noSuchName) }", "unknown-name"),
            ("export fn main() { if (1) { print(1) } }", "not-bool"),
            (
                "export fn main() { const n = 1; n = 2; print(n) }",
                "assign-to-read-only",
            ),
            (
                "export fn main() { const n: int = 1.5; print(n) }",
                "type-mismatch",
            ),
            (
                "export fn main() { print(9007199254740992) }",
                "literal-out-of-range",
            ),
            ("export fn main() { print(1 + true) }", "operator-types"),
            ("export fn main() { print(`a` + 1) }", "string-plus"),
            ("export fn main() { print(`a`.length) }", "unknown-member"),
            ("export fn main() { assert() }", "argument-count"),
            ("export fn main() { print(-true) }", "operator-types"),
            (
                "export const n = 2 * 3; export fn main() { print(n) }",
                "export-needs-type",
            ),
            ("export fn main() { missing() }", "unknown-name"),
            ("export fn main() { print(1 & 2) }", "bit-operator-types"),
            ("export fn main() { print(1); break }", "break-outside-loop"),
            (
                "export fn main() { while (true) { break absent } }",
                "unknown-label",
            ),
            ("fn f(): never { }", "never-returns"),
            (
                "export fn main() { const x = print(1); print(x) }",
                "void-value",
            ),
            (
                "export fn main() { print(true ? 1 : false) }",
                "branch-types",
            ),
            (
                "export fn main() { const n: int = 7 / 2; print(n) }",
                "division-gives-float",
            ),
            (
                "export fn main() { let n = 0; n = 0.5; print(n) }",
                "start-as-float",
            ),
            (
                "export fn main() { const f = `abc`.count; print(f) }",
                "method-without-call",
            ),
            (
                "fn value(): int { return }\nexport fn main() { print(value()) }",
                "missing-return-value",
            ),
            (
                "fn value(): int { }\nexport fn main() { print(value()) }",
                "missing-return",
            ),
            (
                "fn value(): void { return 1 }\nexport fn main() { value() }",
                "return-value-in-void",
            ),
            (
                "fn value() { return 1 }\nexport fn main() { value() }",
                "missing-result-type",
            ),
            (
                "export fn main() { const x = 1; const x = 2; print(x) }",
                "duplicate-name",
            ),
            (
                "export fn main() { print(x); const x = 1; print(x) }",
                "use-before-declaration",
            ),
            ("export fn main() { const x = 1; x() }", "not-callable"),
            (
                "export fn main() { print(1); return; print(2) }",
                "unreachable-code",
            ),
        ] {
            let (_, _, types) = checked(source);
            let errors: Vec<_> = types
                .diagnostics
                .iter()
                .filter(|d| d.severity == canoa_base::Severity::Error)
                .collect();
            assert_eq!(errors.len(), 1, "{key}: {errors:?}");
            assert_eq!(crate::diag::name_of(errors[0].code), key, "{source}");
        }
    }
}
