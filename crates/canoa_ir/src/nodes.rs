//! The IR of one module (`toolchain/ir.md`, section 4), for the language of M1. Each type has the shape
//! that the chapter gives it; a later step adds the fields and variants of its forms.

use canoa_base::{CfgExpr, Diagnostic, Fixed, FxHashSet, IdVec, Idx, Span, Target};

use crate::{DeclId, Intrinsic, ItemId, LabelId, LocalId, OtherId, ShapeId, TypeId};

/// One bit for each target: bit 0 Ts, bit 1 Rust, bit 2 Swift, bit 3 Kotlin.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct TargetSet(pub u8);

impl TargetSet {
    pub const ALL: TargetSet = TargetSet(0b1111);
    pub fn contains(self, target: Target) -> bool {
        self.0 & (1 << target.index()) != 0
    }
}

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
    /// the specifier of the TypeScript import of `host.ts`, or the whole wrapper `cn_x_<name>`.
    Host(Span),
}

/// A name. The printer spells it with the name table of its target (section 12.5).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Name {
    /// A name written in the source, as written.
    User(Box<str>),
    /// A temporary or a scratch local: `cn_<prefix><n>`, for example `cn_t3` (section 9.4).
    Temp {
        prefix: TempPrefix,
        n: u32,
    },
    /// A label that the compiler makes: `cn_l<n>`.
    Label(u32),
    Made(MadeName),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum MadeName {
    Result,
    Error,
    Task,
    /// `json.JsonError`.
    JsonError,
    /// `json.Value`.
    JsonValue,
    /// The parsed text that a made JSON reader walks.
    JsonReader,
    /// A type of `std:http`.
    Http(HttpType),
    /// The made functions of one type for `json.encode` and `json.decode`.
    Json {
        kind: JsonFn,
        number: u32,
    },
    DerivedValue,
    EnumFrom(u32),
    /// The check of a type of a value from native code (interop, section 9.4, rule 6).
    NativeIn(u32),
    /// The wrapper of a function value that crosses the native boundary (interop, section 9.4).
    NativeCall(u32),
    /// The read-only form of a function with an owned parameter (VAL5).
    Adapter(u32),
    Lambda {
        body: u32,
        expr: u32,
    },
    Import(u32),
    Test(u32),
    Inner(u32),
    DerivedArg(u8),
    PatternParam {
        index: u32,
    },
    /// The cell of a top-level binding with a pattern, named after the first name of the pattern.
    StatePattern {
        first: Box<str>,
    },
    DefaultField {
        ty: Box<str>,
        field: Box<str>,
    },
    DefaultParam {
        name: Box<str>,
        index: u32,
    },
    Derived {
        kind: DerivedKind,
        of: DerivedOf,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HttpType {
    Request,
    Response,
    HttpErrorKind,
    HttpError,
    FetchOptions,
    ServeOptions,
    Headers,
}

impl HttpType {
    pub const ALL: [HttpType; 7] = [
        HttpType::Request,
        HttpType::Response,
        HttpType::HttpErrorKind,
        HttpType::HttpError,
        HttpType::FetchOptions,
        HttpType::ServeOptions,
        HttpType::Headers,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum JsonFn {
    Encode,
    Decode,
    /// Decodes a body of `std:http`.
    Body,
    Write,
    Read,
}

impl Name {
    /// Whether the runtime of each target declares the type of this name.
    pub fn in_runtime(&self) -> bool {
        matches!(
            self,
            Name::Made(
                MadeName::Result
                    | MadeName::Error
                    | MadeName::Task
                    | MadeName::JsonError
                    | MadeName::JsonValue
                    | MadeName::JsonReader
                    | MadeName::Http(_)
            )
        )
    }

    /// The name of a type in the names of its derived functions.
    pub fn derived(&self) -> String {
        match self {
            Name::User(name) => name.to_string(),
            Name::Made(name) => name.canonical().replacen("Cn", "cn_", 1),
            _ => unreachable!("the name of a type"),
        }
    }
}

impl MadeName {
    /// The canonical spelling of section 12.5; target name tables spell user names separately.
    pub fn canonical(&self) -> String {
        match self {
            MadeName::Result => "CnResult".into(),
            MadeName::Error => "CnError".into(),
            MadeName::Task => "CnTask".into(),
            MadeName::JsonError => "CnJsonError".into(),
            MadeName::JsonValue => "CnJsonValue".into(),
            MadeName::JsonReader => "CnJsonReader".into(),
            MadeName::Http(ty) => format!("Cn{ty:?}"),
            MadeName::Json { kind, number } => format!(
                "cn_json{}{number}",
                match kind {
                    JsonFn::Encode => "e",
                    JsonFn::Decode => "d",
                    JsonFn::Body => "b",
                    JsonFn::Write => "w",
                    JsonFn::Read => "r",
                }
            ),
            MadeName::Inner(index) => format!("cn_inner_{index}"),
            MadeName::Test(index) => format!("cn_test_{index}"),
            MadeName::Import(index) => format!("cn_import_{index}"),
            MadeName::DerivedValue => "cn_v".into(),
            MadeName::NativeIn(index) => format!("cn_in{index}"),
            MadeName::NativeCall(index) => format!("cn_call{index}"),
            MadeName::Adapter(index) => format!("cn_adapt{index}"),
            MadeName::EnumFrom(index) => format!("cn_enum_from_{index}"),
            MadeName::Lambda { body, expr } => format!("cn_lambda_{body}_{expr}"),
            MadeName::DerivedArg(index) => format!("cn_a{index}"),
            MadeName::PatternParam { index } => format!("cn_arg{index}"),
            MadeName::StatePattern { first } => format!("cn_state_{first}"),
            MadeName::DefaultField { ty, field } => format!("cn_default_{ty}_{field}"),
            MadeName::DefaultParam { name, index } => format!("cn_default_{name}_{index}"),
            MadeName::Derived { kind, of } => format!(
                "cn_{}_{}",
                match kind {
                    DerivedKind::Copy => "copy",
                    DerivedKind::Eq => "eq",
                    DerivedKind::Cmp => "cmp",
                    DerivedKind::Show => "show",
                    DerivedKind::Inner => "inner",
                },
                match of {
                    DerivedOf::Named(name) => name.to_string(),
                    DerivedOf::Numbered(number) => number.to_string(),
                }
            ),
        }
    }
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
    /// `cn_i`: the index of an element loop, a loop over code points or a join into a buffer.
    I,
    /// `cn_w`: the writer of a Swift template value.
    W,
    /// `cn_e`: the element of the loop of a prelude call; a store of it is a store of the call (`language/
    /// values-and-ownership.md`, section 7.7).
    E,
}

// ----- The file (section 4.2) -----

#[derive(Clone, Debug)]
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
    /// Named types mentioned by this module, including imported declarations.
    pub decls: IdVec<DeclId, TypeDecl>,
    pub shapes: IdVec<ShapeId, ShapeDecl>,
    /// The items of other modules that the nodes name, in the order of their first occurrence (rule 6).
    pub others: IdVec<OtherId, OtherItem>,
    pub imports: Vec<Import>,
    /// The names of `export { a } from "./m"`, in source order (MOD1, FFI8). Only TypeScript prints them.
    pub reexports: Vec<ReExport>,
    /// Whether this module starts a task (ASY6).
    pub spawns: bool,
    /// The foreign imports in source order (FFI4).
    pub foreign_imports: Vec<ForeignImport>,
    /// The top-level raw blocks in source order (FFI3).
    pub raw: Vec<RawBlock>,
    /// Items in source order; a made item follows the item that caused it.
    pub items: Vec<Item>,
    pub tests: Vec<Test>,
    /// Every copy that step 5 left, with its reason (VAL9).
    pub copies: Vec<CopySite>,
    pub copy_fns: Vec<CopyFn>,
    /// The spans of the uses of module state or of a shared variable that stand for a tested name, after a call that
    /// ends the proof: by the facts of step 4, nothing changes the place between (V5).
    pub proved_by_facts: FxHashSet<Span>,
    /// The spans of the assignments whose value has to run before the target reads the object of the place, where the
    /// ownership pass can tell: the value may change the variable of the place, by the facts of step 4, or the pass
    /// names the place of the value again and the program can see the order (rows 14 and 26 of
    /// `legalize`).
    pub place_changes: FxHashSet<Span>,
    /// The own types of which `legalize` proved, for TypeScript and Kotlin, that no code changes a part of a value. Their
    /// class is shared heap.
    pub unchanged: FxHashSet<DeclId>,
    /// The functions that give their list in an `Rc` on Rust. Only `legalize` for Rust writes it.
    pub counted_results: FxHashSet<ItemId>,
    /// W1 and W2 of VAL13 and the lints and hints of VAL9 (TOOL2). Never an error.
    pub warnings: Vec<Diagnostic>,
    /// The target that `legalize` prepared this IR for; `None` after step 5.
    pub legal_for: Option<Target>,
}

#[derive(Clone, Debug)]
pub struct Test {
    pub item: ItemId,
    pub name: Box<str>,
    pub line: u32,
}

/// The `u8` of a table of types.
pub fn byte_type(types: &IdVec<TypeId, Type>) -> TypeId {
    types
        .iter()
        .find_map(|(id, ty)| (*ty == Type::Fixed(Fixed::U8)).then_some(id))
        .expect("the type of a byte")
}

impl FileIr {
    /// The type of the value that native code returns for the result of an `extern fn`, and whether a failure of the
    /// native code becomes an `Err`: `T` and `true` for `Result<T, Error>` (ERR5).
    pub fn native_result(&self, func: &Func) -> (TypeId, bool) {
        let result = func.native_back().map_or(func.result, |back| back.result);
        let made = |ty: TypeId, name| match &self.types[ty] {
            Type::Named { decl, args } if self.decls[*decl].name == Name::Made(name) => {
                Some(&args[..])
            }
            _ => None,
        };
        match made(result, MadeName::Result) {
            Some(&[value, error]) if made(error, MadeName::Error).is_some() => (value, true),
            _ => (result, false),
        }
    }

    /// TYP7's greatest solution for Comparable on the implemented data types.
    pub fn comparable_types(&self) -> Vec<bool> {
        self.comparable_types_for(&[])
    }

    pub fn comparable_types_for(&self, type_params: &[TypeParam]) -> Vec<bool> {
        fn eval_ty(
            ir: &FileIr,
            ty: TypeId,
            env: &[bool],
            active: &mut canoa_base::FxHashSet<(DeclId, Vec<bool>)>,
            memo: &mut canoa_base::FxHashMap<(DeclId, Vec<bool>), bool>,
            cycled: &mut bool,
        ) -> bool {
            match &ir.types[ty] {
                Type::Void
                | Type::Never
                | Type::Bool
                | Type::Int
                | Type::Float
                | Type::Fixed(_)
                | Type::String
                | Type::Char => true,
                Type::Array(element) => eval_ty(ir, *element, env, active, memo, cycled),
                Type::Tuple(parts) | Type::Shape { args: parts, .. } => parts
                    .iter()
                    .all(|part| eval_ty(ir, *part, env, active, memo, cycled)),
                Type::Param(index) => env.get(*index as usize).copied().unwrap_or(false),
                Type::Bytes
                | Type::TextWriter
                | Type::Range
                | Type::Optional(_)
                | Type::Map(_, _)
                | Type::Set(_)
                | Type::Fn { .. }
                | Type::Foreign
                | Type::Cell(_) => false,
                Type::Named { decl, args } => {
                    let arg_caps: Vec<bool> = args
                        .iter()
                        .map(|arg| eval_ty(ir, *arg, env, active, memo, cycled))
                        .collect();
                    eval_decl(ir, *decl, arg_caps, active, memo, cycled)
                }
            }
        }

        fn eval_decl(
            ir: &FileIr,
            decl: DeclId,
            arg_caps: Vec<bool>,
            active: &mut canoa_base::FxHashSet<(DeclId, Vec<bool>)>,
            memo: &mut canoa_base::FxHashMap<(DeclId, Vec<bool>), bool>,
            parent_cycled: &mut bool,
        ) -> bool {
            let key = (decl, arg_caps);
            if let Some(&cached) = memo.get(&key) {
                return cached;
            }
            if !active.insert(key.clone()) {
                *parent_cycled = true;
                return true;
            }
            let mut sub_cycled = false;
            let result = match &ir.decls[decl].kind {
                DeclKind::Opaque | DeclKind::Foreign { .. } | DeclKind::Alias(_) => false,
                DeclKind::Record { fields } => fields
                    .iter()
                    .all(|field| eval_ty(ir, field.ty, &key.1, active, memo, &mut sub_cycled)),
                DeclKind::Enum { variants, .. } => variants
                    .iter()
                    .flat_map(|variant| &variant.fields)
                    .all(|field| eval_ty(ir, field.ty, &key.1, active, memo, &mut sub_cycled)),
            };
            active.remove(&key);
            if !sub_cycled || !result {
                memo.insert(key, result);
            } else {
                *parent_cycled = true;
            }
            result
        }

        let env: Vec<bool> = type_params
            .iter()
            .map(|p| p.constraints.comparable)
            .collect();
        let mut active = canoa_base::FxHashSet::default();
        let mut memo = canoa_base::FxHashMap::default();
        self.types
            .iter()
            .map(|(ty, _)| {
                let mut cycled = false;
                eval_ty(self, ty, &env, &mut active, &mut memo, &mut cycled)
            })
            .collect()
    }

    pub fn shape_names(&self) -> Vec<Box<[Box<str>]>> {
        self.shapes
            .iter()
            .map(|(_, shape)| {
                shape
                    .fields
                    .iter()
                    .map(|field| match field {
                        Name::User(name) => name.clone(),
                        _ => unreachable!("a shape has source field names"),
                    })
                    .collect()
            })
            .collect()
    }

    pub fn enum_variants(&self, ty: TypeId) -> Option<&[VariantDecl]> {
        let Type::Named { decl, .. } = self.types[ty] else {
            return None;
        };
        if decl.0 as usize >= self.decls.len() {
            return None;
        }
        let DeclKind::Enum { variants, .. } = &self.decls[decl].kind else {
            return None;
        };
        Some(variants)
    }

    /// The payload type of one applied nominal enum, preserving caller binder ordinals.
    pub fn enum_variant_field(&self, ty: TypeId, variant: usize, field: usize) -> Option<TypeId> {
        let Type::Named { args, .. } = &self.types[ty] else {
            return None;
        };
        let field = self.enum_variants(ty)?.get(variant)?.fields.get(field)?;
        self.substitute_type(field.ty, args)
    }
    /// A target representation needs a structural copy even when the source value is Plain.
    /// The copies of the ownership pass that a listing of a map or a set prints: a part that needs a value copy,
    /// recorded at the receiver (values-and-ownership, section 7.7). The list that the listing makes is new.
    pub fn listing_sites(&self) -> Vec<(Origin, TypeId)> {
        (self.copies.iter())
            .filter(|site| self.needs_value_copy(site.ty))
            .map(|site| (site.origin, site.ty))
            .collect()
    }
    /// Whether this call is a listing of a map or a set that copies the parts it keeps.
    pub fn listing_copy(&self, call: &Call, result: TypeId) -> bool {
        listing_copies(&self.listing_sites(), &self.types, call, result)
    }
    /// Whether TypeScript and Kotlin copy a stored value of the type. No part of a shared type can change: a write to
    /// a payload field replaces the whole value there (VAL3), so two names can hold one object.
    pub fn needs_value_copy(&self, ty: TypeId) -> bool {
        if self.classes[ty] != TypeClass::Owned {
            return false;
        }
        match &self.types[ty] {
            Type::Optional(inner) => self.needs_value_copy(*inner),
            Type::Tuple(_)
            | Type::TextWriter
            | Type::Array(_)
            | Type::Map(_, _)
            | Type::Set(_)
            | Type::Shape { .. }
            | Type::Param(_) => true,
            Type::Named { decl, .. } => match &self.decls[*decl].kind {
                DeclKind::Opaque | DeclKind::Foreign { .. } | DeclKind::Alias(_) => false,
                DeclKind::Record { .. } => true,
                DeclKind::Enum { variants, .. } => {
                    variants.iter().any(|variant| !variant.fields.is_empty())
                }
            },
            _ => false,
        }
    }
    /// Whether a value of the declaration can hold a function value, a writer or a native type, which have no
    /// equality.
    pub fn holds_function(&self, decl: DeclId) -> bool {
        self.holds(decl, |ty| {
            matches!(ty, Type::Fn { .. } | Type::TextWriter | Type::Range)
        }) || self.holds_foreign(decl)
    }
    /// Whether a value of the declaration can hold a value of an `extern type` or a task.
    pub fn holds_foreign(&self, decl: DeclId) -> bool {
        self.holds(decl, |ty| {
            matches!(ty, Type::Named { decl, .. }
                if matches!(self.decls[*decl].kind, DeclKind::Foreign { .. })
                    || self.decls[*decl].name == Name::Made(MadeName::Task))
        })
    }
    fn holds(&self, decl: DeclId, wanted: impl Fn(&Type) -> bool) -> bool {
        let mut seen = canoa_base::FxHashSet::default();
        let mut decls = vec![decl];
        let mut types = Vec::new();
        while let Some(decl) = decls.pop() {
            if !seen.insert(decl) {
                continue;
            }
            match &self.decls[decl].kind {
                DeclKind::Record { fields } => types.extend(fields.iter().map(|field| field.ty)),
                DeclKind::Enum { variants, .. } => types.extend(
                    variants
                        .iter()
                        .flat_map(|variant| &variant.fields)
                        .map(|field| field.ty),
                ),
                DeclKind::Opaque | DeclKind::Foreign { .. } | DeclKind::Alias(_) => {}
            }
            while let Some(ty) = types.pop() {
                if wanted(&self.types[ty]) {
                    return true;
                }
                match &self.types[ty] {
                    Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) => {
                        types.push(*inner)
                    }
                    Type::Map(key, value) => types.extend([*key, *value]),
                    Type::Tuple(parts) | Type::Shape { args: parts, .. } => types.extend(parts),
                    Type::Named { decl, args } => {
                        decls.push(*decl);
                        types.extend(args);
                    }
                    _ => {}
                }
            }
        }
        false
    }
    /// Whether a value of the type `from` becomes a new optional where one of the type `to` stands (TYP4).
    pub fn becomes_optional(&self, from: TypeId, to: TypeId) -> bool {
        matches!(self.types[to], Type::Optional(_))
            && !matches!(self.types[from], Type::Optional(_) | Type::Never)
    }
    /// Whether deriving native Rust Copy is legal, conditionally on generic binders being Copy.
    pub fn rust_enum_copyable(&self, decl: DeclId) -> bool {
        fn value(
            ir: &FileIr,
            ty: TypeId,
            env: &[bool],
            active: &mut canoa_base::FxHashSet<(DeclId, Vec<bool>)>,
        ) -> bool {
            match &ir.types[ty] {
                Type::Param(index) => env.get(*index as usize).copied().unwrap_or(true),
                Type::String
                | Type::Bytes
                | Type::TextWriter
                | Type::Array(_)
                | Type::Map(_, _)
                | Type::Set(_)
                | Type::Fn { .. }
                | Type::Cell(_)
                | Type::Shape { .. } => false,
                Type::Optional(inner) => value(ir, *inner, env, active),
                Type::Tuple(parts) => parts.iter().all(|ty| value(ir, *ty, env, active)),
                Type::Named { decl, args } => {
                    let args = args.iter().map(|ty| value(ir, *ty, env, active)).collect();
                    declaration(ir, *decl, args, active)
                }
                _ => true,
            }
        }
        fn declaration(
            ir: &FileIr,
            decl: DeclId,
            args: Vec<bool>,
            active: &mut canoa_base::FxHashSet<(DeclId, Vec<bool>)>,
        ) -> bool {
            let DeclKind::Enum { variants, .. } = &ir.decls[decl].kind else {
                return false;
            };
            let key = (decl, args);
            if !active.insert(key.clone()) {
                return false;
            }
            let result = variants
                .iter()
                .flat_map(|v| &v.fields)
                .all(|f| !f.indirect && value(ir, f.ty, &key.1, active));
            active.remove(&key);
            result
        }
        declaration(
            self,
            decl,
            vec![true; self.decls[decl].type_params.len()],
            &mut Default::default(),
        )
    }
    pub fn is_plain_enum(&self, ty: TypeId) -> bool {
        self.enum_variants(ty)
            .is_some_and(|variants| variants.iter().all(|variant| variant.fields.is_empty()))
    }

    /// Whether the call counts as one for the narrowing of module state and shared variables (TYP9, point 4): it can
    /// run code of the program, or acts outside its arguments. A derived item and the probe of a test do not count.
    pub fn ends_proofs(&self, call: &Call, derived: impl Fn(ItemRef) -> bool) -> bool {
        match call.callee {
            Callee::Fn(item) => !derived(item),
            Callee::Hidden { .. }
            | Callee::Intrinsic(Intrinsic::CoreProbe | Intrinsic::CoreProbeOn) => false,
            Callee::Local(_) => true,
            Callee::Intrinsic(key) => {
                let takes_function = |arg: &Arg| {
                    arg.as_value().is_some_and(|value| {
                        let ty = match self.types[value.ty] {
                            Type::Optional(inner) => inner,
                            _ => value.ty,
                        };
                        matches!(self.types[ty], Type::Fn { .. })
                    })
                };
                call.args.iter().any(takes_function)
                    || crate::info(key).effect == crate::Effect::Effect
                        && !call.args.iter().any(|arg| matches!(arg, Arg::Mut(..)))
            }
        }
    }

    /// Whether TypeScript and Kotlin pass an `&` value of the type by itself (VAL6).
    pub fn passes_itself(&self, ty: TypeId) -> bool {
        let heap = match &self.types[ty] {
            Type::Array(_)
            | Type::Map(..)
            | Type::Set(_)
            | Type::TextWriter
            | Type::Shape { .. } => true,
            Type::Named { decl, .. } => matches!(self.decls[*decl].kind, DeclKind::Record { .. }),
            _ => false,
        };
        heap && self.classes[ty] != TypeClass::Plain
    }

    pub fn state_type(&self, item: ItemRef) -> TypeId {
        match item {
            ItemRef::Own(id) => match &self.items[id.0 as usize].kind {
                ItemKind::State(state) => state.ty,
                _ => unreachable!("a state item"),
            },
            ItemRef::Other(id) => match self.others[id].kind {
                OtherKind::State { ty, .. } => ty,
                _ => unreachable!("a state item"),
            },
        }
    }

    pub fn record_fields(&self, ty: TypeId) -> Option<Vec<RecordField<'_>>> {
        let count = match &self.types[ty] {
            Type::Named { decl, .. } => {
                let DeclKind::Record { fields } = &self.decls[*decl].kind else {
                    return None;
                };
                fields.len()
            }
            Type::Shape { args, .. } => args.len(),
            _ => return None,
        };
        Some(
            (0..count)
                .map(|index| self.record_field(ty, index).expect("record field"))
                .collect(),
        )
    }

    /// The types that stand directly in `ty`: those of its elements, fields and payload fields.
    pub fn type_parts(&self, ty: TypeId) -> Vec<TypeId> {
        match &self.types[ty] {
            Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) => vec![*inner],
            Type::Map(key, value) => vec![*key, *value],
            Type::Tuple(parts) | Type::Shape { args: parts, .. } => parts.clone(),
            Type::Fn { params, result, .. } => params.iter().copied().chain([*result]).collect(),
            Type::Named { decl, args } => self.decls[*decl]
                .kind
                .fields()
                .map(|field| {
                    self.substitute_type(field.ty, args)
                        .expect("a materialized field type")
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the TypeScript text of a lambda stands where it is a value, and not among the functions of the module.
    pub fn foreign_lambda(&self, func: &Func) -> bool {
        matches!(func.name, Name::Made(MadeName::Lambda { .. }))
            && (self.types[func.result] == Type::Foreign
                || (func.params.iter())
                    .any(|param| self.types[func.locals[param.local].ty] == Type::Foreign))
    }

    /// Whether a value between TypeScript code and Canoa code needs no copy and no check (interop, section 6.4).
    pub fn crosses_as_is(&self, ty: TypeId) -> bool {
        match &self.types[ty] {
            Type::Bool | Type::Float | Type::String | Type::Foreign => true,
            Type::Named { decl, .. } => {
                self.is_plain_enum(ty)
                    || !self.is_error(ty)
                        && matches!(
                            self.decls[*decl].kind,
                            DeclKind::Foreign { .. } | DeclKind::Opaque
                        )
            }
            _ => false,
        }
    }

    /// Whether a function value given to TypeScript code needs a conversion of its arguments (interop, section 6.5).
    pub fn wraps_given(&self, ty: TypeId) -> bool {
        match &self.types[ty] {
            Type::Optional(inner) => self.wraps_given(*inner),
            Type::Fn { params, result, .. } => {
                !params.iter().all(|ty| self.crosses_as_is(*ty)) || self.wraps_given(*result)
            }
            _ => false,
        }
    }

    /// The type parameters of each declaration that are the key of a `Map` or the element of a `Set` in it. Rust
    /// and Swift write the key constraint where these types stand, also when no key is used there.
    pub fn key_parameters(&self) -> Vec<FxHashSet<u32>> {
        let mut keys = vec![FxHashSet::default(); self.decls.len()];
        loop {
            let mut changed = false;
            for (id, declaration) in self.decls.iter() {
                let mut found = FxHashSet::default();
                for field in declaration.kind.fields() {
                    self.type_keys(&keys, field.ty, &mut found);
                }
                let known = &mut keys[id.index()];
                changed |= found.len() > known.len();
                *known = found;
            }
            if !changed {
                return keys;
            }
        }
    }

    /// Adds the type parameters that are a key in `ty`; `keys` is the result of `key_parameters`.
    pub fn type_keys(&self, keys: &[FxHashSet<u32>], ty: TypeId, out: &mut FxHashSet<u32>) {
        let key = |ty: TypeId, out: &mut FxHashSet<u32>| {
            if let Type::Param(index) = self.types[ty] {
                out.insert(index);
            }
        };
        match &self.types[ty] {
            Type::Map(of, value) => {
                key(*of, out);
                self.type_keys(keys, *value, out);
            }
            Type::Set(of) => key(*of, out),
            Type::Optional(inner) | Type::Array(inner) | Type::Cell(inner) => {
                self.type_keys(keys, *inner, out)
            }
            Type::Tuple(parts) | Type::Shape { args: parts, .. } => {
                for part in parts {
                    self.type_keys(keys, *part, out);
                }
            }
            Type::Named { decl, args } => {
                for (index, arg) in args.iter().enumerate() {
                    if keys[decl.index()].contains(&(index as u32)) {
                        key(*arg, out);
                    }
                    self.type_keys(keys, *arg, out);
                }
            }
            Type::Fn { params, result, .. } => {
                for part in params.iter().chain([result]) {
                    self.type_keys(keys, *part, out);
                }
            }
            _ => {}
        }
    }

    /// The phantom type parameters of each record and enum: those that no field type names, or names only as a
    /// phantom type parameter of a named type, this one too. A value holds no data of them (`targets/rust.md`,
    /// section 5.1, point 5), so no derived function needs a function of their type arguments.
    pub fn phantom_parameters(&self) -> Vec<Vec<bool>> {
        let mut phantoms: Vec<_> = self
            .decls
            .iter()
            .map(|(_, declaration)| {
                let generic = matches!(
                    declaration.kind,
                    DeclKind::Record { .. } | DeclKind::Enum { .. }
                );
                vec![generic; declaration.type_params.len()]
            })
            .collect();
        loop {
            let mut changed = false;
            for (id, declaration) in self.decls.iter() {
                let mut held = Vec::new();
                for field in declaration.kind.fields() {
                    self.held_parameters(&phantoms, field.ty, &mut held);
                }
                for index in held {
                    if let Some(phantom) = phantoms[id.index()].get_mut(index as usize) {
                        changed |= *phantom;
                        *phantom = false;
                    }
                }
            }
            if !changed {
                return phantoms;
            }
        }
    }

    /// Adds the type parameters that a value of `ty` holds data of: all in `ty` but the type arguments of phantom
    /// type parameters; `phantoms` is the result of `phantom_parameters`.
    pub fn held_parameters(&self, phantoms: &[Vec<bool>], ty: TypeId, out: &mut Vec<u32>) {
        match &self.types[ty] {
            Type::Param(index) => {
                if !out.contains(index) {
                    out.push(*index);
                }
            }
            Type::Named { decl, args } => {
                for (arg, phantom) in args.iter().zip(&phantoms[decl.index()]) {
                    if !phantom {
                        self.held_parameters(phantoms, *arg, out);
                    }
                }
            }
            _ => {
                for part in self.type_parts(ty) {
                    self.held_parameters(phantoms, part, out);
                }
            }
        }
    }

    pub fn is_task(&self, ty: TypeId) -> bool {
        matches!(&self.types[ty], Type::Named { decl, .. } if self.decls[*decl].name == Name::Made(MadeName::Task))
    }

    pub fn is_error(&self, ty: TypeId) -> bool {
        matches!(&self.types[ty], Type::Named { decl, args } if args.is_empty()
            && self.decls[*decl].name == Name::Made(MadeName::Error)
            && matches!(self.decls[*decl].kind, DeclKind::Opaque))
    }

    /// Whether a type is `http.Headers`.
    pub fn is_headers(&self, ty: TypeId) -> bool {
        matches!(self.types[ty], Type::Named { decl, .. }
            if self.decls[decl].name == Name::Made(MadeName::Http(HttpType::Headers)))
    }

    /// The sole source constructor whose native generic payload is an implicit unit.
    pub fn is_void_result_ok(&self, ty: TypeId, variant: u32) -> bool {
        variant == 0
            && matches!(&self.types[ty], Type::Named { decl, args }
            if self.decls[*decl].name == Name::Made(MadeName::Result)
                && args.len() == 2 && self.types[args[0]] == Type::Void)
    }

    pub fn record_field(&self, ty: TypeId, index: usize) -> Option<RecordField<'_>> {
        match &self.types[ty] {
            Type::Named { decl, args } => {
                let DeclKind::Record { fields } = &self.decls[*decl].kind else {
                    return None;
                };
                let field = fields.get(index)?;
                Some(RecordField {
                    name: &field.name,
                    ty: self.substitute_type(field.ty, args)?,
                    optional: field.optional,
                    default: field.default.as_ref(),
                    indirect: field.indirect,
                })
            }
            Type::Shape { shape, args } => Some(RecordField {
                name: self.shapes[*shape].fields.get(index)?,
                ty: *args.get(index)?,
                optional: false,
                default: None,
                indirect: false,
            }),
            _ => None,
        }
    }

    /// The type of `b[i]` on `Bytes`, which the checker gives to every file that has one.
    pub fn byte_type(&self) -> TypeId {
        byte_type(&self.types)
    }

    /// Whether the part that a step names stands in a `Box`.
    pub fn is_boxed(&self, ty: TypeId, step: &Step) -> bool {
        match step {
            Step::Field(index) => {
                (self.record_field(ty, *index as usize)).is_some_and(|field| field.indirect)
            }
            Step::Payload { variant, field } => (self.enum_variants(ty))
                .is_some_and(|all| all[*variant as usize].fields[*field as usize].indirect),
            _ => false,
        }
    }

    /// Whether the way goes into a `Box` below an unwrap or in a payload.
    pub fn boxed_below(&self, mut ty: TypeId, way: &[Step]) -> bool {
        let mut open = false;
        way.iter().any(|step| {
            open |= matches!(step, Step::Unwrap { .. } | Step::Payload { .. });
            let boxed = open && self.is_boxed(ty, step);
            ty = self.projected_type(ty, std::slice::from_ref(step));
            boxed
        })
    }

    pub fn projected_type(&self, mut ty: TypeId, steps: &[Step]) -> TypeId {
        for step in steps {
            ty = match step {
                Step::Field(index) => {
                    self.record_field(ty, *index as usize)
                        .expect("record field")
                        .ty
                }
                Step::Payload { variant, field } => self
                    .enum_variant_field(ty, *variant as usize, *field as usize)
                    .expect("applied enum payload"),
                Step::Elem(index) => match &self.types[ty] {
                    Type::Tuple(parts) => parts[*index as usize],
                    _ => panic!("tuple element needs a tuple"),
                },
                Step::Index { .. } => match self.types[ty] {
                    Type::Array(element) => element,
                    Type::Bytes => self.byte_type(),
                    _ => panic!("index needs an array"),
                },
                Step::Entry { .. } => match self.types[ty] {
                    Type::Map(_, value) => value,
                    _ => panic!("an entry needs a map"),
                },
                Step::Unwrap { .. } => match self.types[ty] {
                    Type::Optional(inner) => inner,
                    _ => panic!("unwrap place needs an optional"),
                },
                Step::Cell => match self.types[ty] {
                    Type::Cell(inner) => inner,
                    _ => panic!("a cell place needs a cell"),
                },
            };
        }
        ty
    }
}

#[derive(Clone, Debug)]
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
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum TypeClass {
    Plain,
    Handle,
    SharedHeap,
    Owned,
}

/// The names that the file uses from one Canoa module (section 11.3, step 12).
#[derive(Clone, Debug)]
pub struct Import {
    pub module: Box<str>,
    /// Source path, including .cn or .canoa, for target import specifiers.
    pub source: Box<str>,
    pub names: Vec<ImportName>,
}

/// A name that the file exports from the module that declares it (CD-types-10).
#[derive(Clone, Debug)]
pub struct ReExport {
    pub name: Name,
    /// The module that declares the item, also behind other re-exports.
    pub module: Box<str>,
    /// Source path of that module, including its source extension.
    pub source: Box<str>,
    pub kind: ReExportKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReExportKind {
    Value,
    Type,
    /// Module state behind its access functions.
    State {
        is_let: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportName {
    Item(OtherId),
    Type(DeclId),
}

/// An item of another module that a node of this file names (rule 6).
#[derive(Clone, Debug)]
pub struct OtherItem {
    /// Consumer binding; None uses the canonical native export name.
    pub local_name: Option<Name>,
    /// The part of the `#if` around the declaration that the native build resolves.
    pub cfg: Option<NativeCond>,
    /// The module that declares the item (MOD5).
    pub module: Box<str>,
    /// Source path of the declaring module, including its source extension.
    pub source: Box<str>,
    pub kind: OtherKind,
}

#[derive(Clone, Debug)]
pub enum OtherKind {
    /// A function, a method or a hidden default function: its head. `Func::locals` holds the parameters
    /// only, and the body is empty.
    Fn(Func),
    Derived(Derived),
    /// A top-level `const` or `let`; `constant` when it is a plain binding (VAL8), and `literal` when its
    /// initializer has the form that runs no code (TYP9, point 4).
    State {
        name: Name,
        vis: Vis,
        ty: TypeId,
        is_let: bool,
        constant: bool,
        literal: bool,
        owner: Option<DeclId>,
    },
}

// ----- Items (section 4.3) -----

#[derive(Clone, Debug)]
pub struct Item {
    /// The part of the `#if` around the item that the native build resolves.
    pub cfg: Option<NativeCond>,
    /// `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)` (SYN13).
    pub attrs: Vec<TargetAttr>,
    pub kind: ItemKind,
    pub origin: Origin,
}

impl Item {
    /// The texts that stand before the native declaration on this target.
    pub fn attributes(&self, target: Target) -> impl Iterator<Item = &RawText> {
        self.attrs
            .iter()
            .filter(move |attr| attr.target == target)
            .map(|attr| &attr.text)
    }

    /// The origin of the printed item: the wrapper of a host function is a host reference (FFI11).
    pub fn printed_origin(&self, target: Target) -> Origin {
        match (&self.kind, self.origin) {
            (ItemKind::Fn(func), Origin::Source(span)) if func.is_hosted(target) => {
                Origin::Host(span)
            }
            _ => self.origin,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ItemKind {
    Fn(Func),
    Derived(Derived),
    Type(DeclId),
    State(StateCell),
    /// The start function `cn_main` of a program (MOD3).
    Main(MainFn),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vis {
    Private,
    Export,
    Public,
}

// ----- Type declarations (section 4.4) -----

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ShapeDecl {
    pub fields: Vec<Name>,
}

impl ShapeDecl {
    pub fn native_name(&self) -> String {
        shape_name(self.fields.iter().map(|field| match field {
            Name::User(name) => name.as_ref(),
            _ => unreachable!("a shape has source field names"),
        }))
    }
}

/// PRJ7: ordered field names, escaping each underscore with `_0`.
pub fn shape_name<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    let mut name = String::from("CnRec");
    for field in fields {
        name.push('_');
        name.push_str(&field.replace('_', "_0"));
    }
    name
}

#[derive(Clone, Debug)]
pub struct TypeDecl {
    /// Consumer binding of an imported type; its producer name stays unchanged.
    pub local_name: Option<Name>,
    /// The part of the `#if` around the declaration that the native build resolves.
    pub cfg: Option<NativeCond>,
    pub type_params: Vec<TypeParam>,
    pub name: Name,
    pub module: Box<str>,
    /// The source extension is needed by generated imports, as for `OtherItem`.
    pub source: Box<str>,
    pub vis: Vis,
    pub kind: DeclKind,
    /// The names in the source of the fields of `kind.fields()`, when `legalize` gave these their native names.
    pub source_fields: Vec<Name>,
    pub native: NativeDerives,
}

#[derive(Clone, Debug)]
pub enum DeclKind {
    /// Canonical immutable runtime Error, with properties rather than fields.
    Opaque,
    /// An `extern type` (FFI2): a handle of a native type.
    Foreign {
        entries: Vec<ForeignEntry>,
    },
    /// A `public` alias (TYP11): a name for native code. No `Type` of the IR names it.
    Alias(TypeId),
    Record {
        fields: Vec<FieldDecl>,
    },
    Enum {
        variants: Vec<VariantDecl>,
        raw: Option<RawKind>,
        swift_moved_case: bool,
    },
}

impl DeclKind {
    /// The word of the declaration in the recorded API (`language/interop.md`, section 10.2).
    pub fn word(&self) -> &'static str {
        match self {
            Self::Enum { .. } => "enum",
            _ => "type",
        }
    }

    /// Whether the target has the type: an `extern type` needs an entry for it.
    pub fn exists_on(&self, target: Target) -> bool {
        !matches!(self, Self::Foreign { .. }) || self.foreign(target).next().is_some()
    }

    /// The native types of an `extern type` for one target.
    pub fn foreign(&self, target: Target) -> impl Iterator<Item = &ForeignEntry> {
        let entries = match self {
            Self::Foreign { entries } => entries.as_slice(),
            _ => &[],
        };
        entries.iter().filter(move |entry| entry.target == target)
    }
    pub fn fields(&self) -> impl Iterator<Item = &FieldDecl> {
        let record = match self {
            Self::Record { fields } => Some(fields.as_slice()),
            _ => None,
        };
        let variants = match self {
            Self::Enum { variants, .. } => variants.as_slice(),
            _ => &[],
        };
        record
            .into_iter()
            .flatten()
            .chain(variants.iter().flat_map(|variant| &variant.fields))
    }
    pub fn fields_mut(&mut self) -> impl Iterator<Item = &mut FieldDecl> {
        let (record, variants) = match self {
            Self::Record { fields } => (Some(fields.as_mut_slice()), &mut [][..]),
            Self::Enum { variants, .. } => (None, variants.as_mut_slice()),
            Self::Opaque | Self::Foreign { .. } | Self::Alias(_) => (None, &mut [][..]),
        };
        record
            .into_iter()
            .flatten()
            .chain(variants.iter_mut().flat_map(|variant| &mut variant.fields))
    }
}

/// The native type of an `extern type` on one target, for the native configurations of its `#if` branch.
#[derive(Clone, Debug)]
pub struct ForeignEntry {
    pub cfg: Option<NativeCond>,
    pub target: Target,
    pub text: RawText,
}

#[derive(Clone, Debug)]
pub struct VariantDecl {
    pub name: Name,
    pub fields: Vec<FieldDecl>,
    pub raw: Option<Lit>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RawKind {
    String,
    Int,
}

/// A resolved field without copying its name or default expression.
#[derive(Clone, Copy, Debug)]
pub struct RecordField<'a> {
    pub name: &'a Name,
    pub ty: TypeId,
    pub optional: bool,
    pub default: Option<&'a FieldDefault>,
    pub indirect: bool,
}

#[derive(Clone, Debug)]
pub struct FieldDecl {
    pub name: Name,
    pub ty: TypeId,
    pub optional: bool,
    pub default: Option<FieldDefault>,
    pub indirect: bool,
}

#[derive(Clone, Debug)]
pub enum FieldDefault {
    Constant(Expr),
    Hidden(ItemRef),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NativeDerives {
    pub rust_clone: bool,
    pub rust_copy: bool,
    pub rust_partial_eq: bool,
    pub rust_eq_hash: bool,
    /// The record is an `Rc` of its fields.
    pub rust_shared: bool,
    /// Each list field of the record is an `Rc` of the list.
    pub rust_lists: bool,
    /// The `string` fields that are an `Rc` of the text: bit `i` is for the field `i`.
    pub rust_texts: u64,
    pub swift_equatable: bool,
    pub swift_hashable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DerivedKind {
    Copy,
    Eq,
    Cmp,
    Show,
    Inner,
}

impl DerivedKind {
    /// The name of the hidden parameter for the type parameter at `index` (section 12.5).
    pub fn parameter(self, index: usize) -> String {
        let suffix = match self {
            DerivedKind::Copy => "copy",
            DerivedKind::Eq => "eq",
            DerivedKind::Cmp => "cmp",
            DerivedKind::Show => "show",
            DerivedKind::Inner => "inner",
        };
        format!("cn_p{index}_{suffix}")
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum DerivedOf {
    Named(Box<str>),
    Numbered(u32),
}

#[derive(Clone, Debug)]
pub struct Derived {
    pub kind: DerivedKind,
    pub of: TypeId,
    pub func: Func,
    pub native: bool,
}

#[derive(Clone, Debug)]
pub struct CopyFn {
    pub type_args: Vec<TypeId>,
    pub hidden: Vec<HiddenArg>,
    pub of: TypeId,
    pub callee: Callee,
}

#[derive(Clone, Debug)]
pub struct MainFn {
    pub main: ItemId,
    pub takes_args: bool,
    pub returns_int: bool,
    pub is_async: bool,
}

/// A top-level `const` or `let` (VAL8).
#[derive(Clone, Debug)]
pub struct StateCell {
    pub name: Name,
    pub vis: Vis,
    pub ty: TypeId,
    pub is_let: bool,
    pub init: StateInit,
    /// The locals and the labels of a lazy initializer.
    pub locals: IdVec<LocalId, Local>,
    pub labels: IdVec<LabelId, Name>,
    pub owner: Option<DeclId>,
}

impl StateCell {
    /// The cell of a binding with a pattern: a trap names the name whose use found its state.
    pub fn is_pattern(&self) -> bool {
        matches!(self.name, Name::Made(MadeName::StatePattern { .. }))
    }
}

#[derive(Clone, Debug)]
pub enum StateInit {
    /// A constant initializer: a plain binding with no state and no guard (VAL8).
    Constant(Expr),
    /// A lazy cell with four states; the block ends with `return value`.
    Lazy(Block),
}

// ----- Functions (section 4.5) -----

/// The work of the native entry of a `public` function that the printer does not know from the type at the top of
/// a value (`language/interop.md`, section 9.4).
#[derive(Clone, Debug, Default)]
pub struct Entry {
    /// The checks below the top of each parameter.
    pub checks: Block,
    /// Each parameter of function type that needs a wrapper, with the wrapped value.
    pub params: Vec<(LocalId, Expr)>,
    /// The result of the body, and the value that the native caller gets.
    pub result: Option<(LocalId, Box<Expr>)>,
    /// Set where the function gives back the new value of an `&` parameter (VAL6).
    pub back: Option<NativeBack>,
}

impl Entry {
    pub fn is_empty(&self) -> bool {
        self.checks.stmts.is_empty() && self.params.is_empty() && self.result.is_none()
    }
}

/// The name of a field of the holder of VAL6: `p<i>` for the parameter at position `i`.
pub fn holder_field(param: Option<usize>) -> String {
    param.map_or_else(|| "result".into(), |index| format!("p{index}"))
}

#[derive(Clone, Debug)]
pub struct Func {
    pub type_params: Vec<TypeParam>,
    pub name: Name,
    pub vis: Vis,
    pub params: Vec<Param>,
    pub result: TypeId,
    pub is_async: bool,
    pub isolation: Isolation,
    /// Kotlin `inline fun` (TGT5).
    pub kotlin_inline: bool,
    /// The function lies on a cycle of the call graph (MOD7).
    pub recursive: bool,
    pub entry: Entry,
    /// An `extern fn`; the body holds only the checks of the values of the native code (FFI2).
    pub native: Option<Box<Native>>,
    pub owner: Option<DeclId>,
    pub method: bool,
    /// Parameters first, then the other locals of the item in IR order.
    pub locals: IdVec<LocalId, Local>,
    pub labels: IdVec<LabelId, Name>,
    pub body: Block,
}

/// The native side of an `extern fn` (FFI2).
#[derive(Clone, Debug)]
pub struct Native {
    /// The inline text for each target (index `Target as usize`).
    pub texts: [Option<RawText>; 4],
    /// `from "./file"`: the relative path, without an extension, of the file that a target with no text uses in place
    /// of the host file.
    pub file: Option<Box<str>>,
    /// Set by `legalize` when the body wraps the function values around a call of the native function `cn_n_<name>`.
    pub wrapper: bool,
    /// Set by `legalize` when the function returns the values of its `&` parameters (VAL6).
    pub back: Option<NativeBack>,
}

/// The positions of the parameters that the function gives back, and its result without them.
#[derive(Clone, Debug)]
pub struct NativeBack {
    pub params: Vec<usize>,
    pub result: TypeId,
}

/// Target text, byte for byte (FFI3).
#[derive(Clone, Debug)]
pub struct RawText {
    pub text: Box<str>,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub struct TargetAttr {
    pub target: Target,
    pub text: RawText,
}

/// An import of native names for the native texts of one target (FFI4).
#[derive(Clone, Debug)]
pub struct ForeignImport {
    pub cfg: Option<NativeCond>,
    pub target: Target,
    /// The specifier after the prefix: `zod`, `node:fs`, `./host.ts`, `Foundation`.
    pub spec: Box<str>,
    /// `legalize` keeps the names that the file uses. An import that is written without names has none.
    pub names: Vec<ForeignName>,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub struct ForeignName {
    pub form: ForeignForm,
    pub local: Box<str>,
    /// Only `extern type` entries name it, so TypeScript imports a type. `legalize` sets it.
    pub type_only: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ForeignForm {
    /// `import { a as b }`: the native name.
    Named(Box<str>),
    Default,
    Star,
}

/// The names in a native text: its maximal runs of `[A-Za-z0-9_$]` (interop, section 5.3, rule 4).
pub fn raw_names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
}

/// A top-level raw block (FFI3).
#[derive(Clone, Debug)]
pub struct RawBlock {
    pub cfg: Option<NativeCond>,
    pub target: Target,
    pub text: RawText,
}

impl Func {
    /// Whether an `extern fn` calls a hand-written host function on the target (FFI2).
    pub fn is_hosted(&self, target: Target) -> bool {
        self.native.is_some() && self.inline_text(target).is_none()
    }

    /// The relative specifier of the hand-written file that `from "./file"` names for the target. `None` for an inline
    /// text and for a function of the host file.
    pub fn native_file(&self, target: Target) -> Option<String> {
        let file = self.native.as_ref()?.file.as_ref()?;
        self.is_hosted(target)
            .then(|| canoa_base::extern_file_name(file, target))
    }

    /// Whether the function itself holds the native text, or calls the host function.
    pub fn calls_native(&self) -> bool {
        self.native.as_ref().is_some_and(|native| !native.wrapper)
    }

    /// The source name of an `extern fn`.
    pub fn host_name(&self) -> &str {
        let Name::User(name) = &self.name else {
            unreachable!("an `extern fn` has a source name")
        };
        ["cn_b_", "cn_n_"]
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix))
            .unwrap_or(name)
    }

    /// The inline text of an `extern fn` for one target.
    pub fn inline_text(&self, target: Target) -> Option<&RawText> {
        self.native.as_ref()?.texts[target.index()].as_ref()
    }

    /// The values that a `public` function returns: its result, then the new value of each parameter that it gives
    /// back. More than one stand in a holder in its native entry (VAL6).
    pub fn entry_values(&self, types: &IdVec<TypeId, Type>) -> Vec<(Option<usize>, TypeId)> {
        let back = self.entry.back.as_ref();
        let result = back.map_or(self.result, |back| back.result);
        let result = (types[result] != Type::Void).then_some((None, result));
        let params = back.into_iter().flat_map(|back| &back.params);
        result
            .into_iter()
            .chain(params.map(|&index| (Some(index), self.locals[self.params[index].local].ty)))
            .collect()
    }

    /// Whether the function gives back the new value of the parameter.
    pub fn gives_back(&self, param: usize) -> bool {
        let back = self.entry.back.as_ref();
        back.is_some_and(|back| back.params.contains(&param))
    }

    /// What an `extern fn` gives back beside its result.
    pub fn native_back(&self) -> Option<&NativeBack> {
        self.native.as_ref()?.back.as_ref()
    }

    /// The names of its dictionaries in a body with the same type parameters, for TypeScript and
    /// Kotlin: a lambda takes those of the function around it.
    pub fn own_dictionaries(&self) -> impl Iterator<Item = String> {
        hidden_params(&self.type_params).map(|(index, need)| {
            let HiddenKind::Derived(kind) = need.kind;
            kind.parameter(index)
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct TypeParam {
    pub name: Name,
    pub constraints: CapSet,
    pub needs: Vec<HiddenParam>,
}

/// The hidden parameters of these type parameters, each with the position of its own (FFI9): the copy
/// functions first, then the functions of the constraints.
pub fn hidden_params(params: &[TypeParam]) -> impl Iterator<Item = (usize, HiddenParam)> {
    let group = |copies: bool| {
        params.iter().enumerate().flat_map(move |(index, param)| {
            param
                .needs
                .iter()
                .filter(move |need| (need.kind == HiddenKind::Derived(DerivedKind::Copy)) == copies)
                .map(move |need| (index, *need))
        })
    };
    group(true).chain(group(false))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HiddenParam {
    pub kind: HiddenKind,
    pub unused: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct CapSet {
    pub equatable: bool,
    pub hashable: bool,
    pub comparable: bool,
    pub display: bool,
    pub json: bool,
}

impl Func {
    /// The `&` parameters that the target passes by themselves.
    pub fn native_mut(&self) -> Vec<LocalId> {
        self.params
            .iter()
            .filter(|param| param.mode == ParamMode::Mut)
            .map(|param| param.local)
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct Param {
    pub local: LocalId,
    pub mode: ParamMode,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParamMode {
    /// Read-only: a view (VAL5).
    Read,
    /// Stored on every path (VAL5).
    Owned,
    /// `&` (VAL6). `legalize` leaves it only where the target changes the caller's value itself.
    Mut,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Isolation {
    Nonisolated,
    MainActor,
}

// ----- Locals (section 4.6) -----

#[derive(Clone, Debug)]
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
pub enum LocalKind {
    Param,
    Const,
    Let,
    LoopVar,
    PatternBind,
    Temp,
    Scratch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalRepr {
    Plain,
    /// The writer of a legalized Swift template value (IR row 18).
    Builder,
    /// A `const` or a temporary that names a part of a map (VAL4), or a `??` of one, and that nothing takes: Rust
    /// holds a reference. The other targets print a plain local.
    View,
    /// A variable with two parts below one optional or in one payload, where a name holds one while the other changes:
    /// Rust borrows each part by a pattern, not through the whole value around it. The other targets print a plain
    /// local.
    Parts,
    /// A name, or the variable of a loop, that names a part inside a `Box` below an optional or in a payload while the
    /// program changes another part of the same box. No pattern of Rust goes through a box, so Rust copies the part
    /// there. The other targets print a plain local.
    Copied,
    /// An index of the list, which the declaration checks: a Kotlin `Int`. Only `legalize` for Kotlin writes it.
    Position(LocalId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CounterMark {
    Counter32,
    Counter64,
}

// ----- Statements (section 4.7) -----

#[derive(Clone, Debug, Default)]
pub struct Block {
    pub stmts: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub split: bool,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    /// `init` is `None` only for a temporary that every path assigns before a read.
    Let {
        local: LocalId,
        init: Option<Expr>,
    },
    /// `mark` and `scratch` belong to the operation of a compound assignment (`op` is `Some`).
    Assign {
        place: Place,
        op: Option<AssignOp>,
        value: Expr,
        mark: OpMark,
        scratch: Scratch,
    },
    /// A call used as a statement.
    Expr(Expr),
    /// Explicitly discard a value (SYN16).
    Drop(Expr),
    /// A block that preserves lexical scope.
    Scope(Block),
    /// A compiler-made block whose named break exits the block.
    Labeled {
        label: LabelId,
        body: Block,
    },
    If {
        cond: Expr,
        then: Block,
        els: Block,
    },
    Match {
        subject: Expr,
        arms: Vec<Arm>,
        consumed: bool,
    },
    /// The branch that the native condition chooses when Swift or Rust compiles (FFI4).
    NativeIf {
        cond: NativeCond,
        then: Block,
        els: Block,
    },
    While {
        label: Option<LabelId>,
        cond: Expr,
        body: Block,
    },
    ForRange {
        label: Option<LabelId>,
        counter: LocalId,
        range: RangeExpr,
        body: Block,
    },
    ForEach {
        label: Option<LabelId>,
        binding: LoopBinding,
        over: Expr,
        kind: LoopKind,
        body: Block,
        scratch: Scratch,
    },
    Return(Option<Expr>),
    Break(Option<LabelId>),
    Continue(Option<LabelId>),
    /// A point that no execution reaches.
    Unreachable,
}

/// The condition that stays for the native build of Swift and Rust: the names
/// `Platform(Ios | Macos | Linux | Windows)` and `Debug` only (FFI4).
pub type NativeCond = CfgExpr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoopBinding {
    One(LocalId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoopKind {
    /// Mutable access to the elements of the collection.
    Mut(MutPass),
    /// Each binding borrows an element of a stable collection.
    View,
    /// The collection is an independent temporary; each element moves into the binding.
    Consume,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AssignOp {
    Add,
    Sub,
    Mul,
    Rem,
    Div,
}

// ----- Patterns (section 4.10) -----

/// A checked pattern. Variant and record field indices are declaration indices.
#[derive(Clone, PartialEq, Debug)]
pub enum Pattern {
    Wild,
    Bind {
        local: LocalId,
        mark: BindMark,
    },
    Lit(Lit),
    Null,
    /// `None` accepts any payload; `Some` matches every payload field in order.
    Variant {
        variant: u32,
        payload: Option<Vec<Pattern>>,
    },
    Tuple(Vec<Pattern>),
    Record(Vec<(u32, Pattern)>),
    Or(Vec<Pattern>),
}

impl Pattern {
    /// Scalar tests currently implemented by every native match printer.
    pub fn is_scalar(&self) -> bool {
        match self {
            Self::Wild | Self::Null | Self::Lit(Lit::Bool(_) | Lit::Int(_) | Lit::Float(_)) => true,
            Self::Or(parts) => parts.iter().all(|part| {
                matches!(
                    part,
                    Self::Null | Self::Lit(Lit::Bool(_) | Lit::Int(_) | Lit::Float(_))
                )
            }),
            _ => false,
        }
    }
    /// The flat forms of IR4.10, used by the native pattern capability rows.
    pub fn is_flat(&self) -> bool {
        let binding = |part: &Self| matches!(part, Self::Wild | Self::Bind { .. });
        match self {
            Self::Wild | Self::Bind { .. } | Self::Lit(_) | Self::Null => true,
            Self::Variant { payload, .. } => payload
                .as_ref()
                .is_none_or(|parts| parts.iter().all(binding)),
            Self::Tuple(parts) => parts.iter().all(binding),
            Self::Record(fields) => fields.iter().all(|(_, part)| binding(part)),
            Self::Or(parts) => parts.iter().all(|part| {
                matches!(
                    part,
                    Self::Lit(_) | Self::Null | Self::Variant { payload: None, .. }
                )
            }),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Block,
}

#[derive(Clone, Debug)]
pub struct ValueArm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub value: ArmValue,
}

#[derive(Clone, Debug)]
pub enum ArmValue {
    Expr(Expr),
    /// A block arm leaves by return, break, continue or a never call.
    Leave(Block),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BindMark {
    View,
    Moved,
    Copied(CopyReason),
}

// ----- Expressions (section 4.8) -----

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: TypeId,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    /// Unwrap canonical Result, returning Err from the enclosing function.
    Try(Box<Expr>),
    /// Waits for the call of an `async` function (ASY1).
    Await(Box<Expr>),
    /// Starts the call of an `async` function as a task (ASY5). Each argument is a literal or a temporary.
    Spawn(Box<Expr>),
    Lit(Lit),
    /// The only read of a place. `how` is the context and the store decision.
    Use {
        place: Place,
        how: Use,
    },
    Call(Box<Call>),
    /// The value of a noncapturing function item.
    /// A function as a value. The captures are the last parameters of the function, each a local that
    /// does not change; the function may take fewer of the first parameters than its type passes.
    FnRef(ItemRef, Vec<Expr>),
    Variant {
        ty: TypeId,
        variant: u32,
        payload: Vec<Expr>,
    },
    Is {
        operand: Box<Expr>,
        variant: u32,
    },
    /// Field values are in evaluation order, independently of their declaration indices.
    Record {
        ty: TypeId,
        fields: Vec<FieldInit>,
    },
    Array(Vec<ArrayPart>),
    Tuple(Vec<Expr>),
    Unary {
        op: UnOp,
        operand: Box<Expr>,
        mark: OpMark,
        scratch: Scratch,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        mark: OpMark,
        scratch: Scratch,
    },
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Coalesce(Box<Expr>, Box<Expr>),
    Unwrap {
        operand: Box<Expr>,
        proved: bool,
    },
    Cond {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
    },
    Match {
        subject: Box<Expr>,
        arms: Vec<ValueArm>,
        consumed: bool,
    },
    Template(Box<Template>),
    Exit(Exit),
    /// An operation on a foreign value (FFI5a). Only in an IR for TypeScript.
    Foreign(Box<ForeignOp>),
    /// A foreign value where a Canoa type is written (FFI5a, point 3).
    ToCanoa(Box<Expr>),
}

// A node holds its large parts in boxes, so a tree of plain operators stays small (architecture, section 17, point 6).
const _: () = assert!(size_of::<Expr>() <= 64 && size_of::<Stmt>() <= 160);

impl ExprKind {
    pub fn call(call: Call) -> ExprKind {
        ExprKind::Call(Box::new(call))
    }
    pub fn template(template: Template) -> ExprKind {
        ExprKind::Template(Box::new(template))
    }
    pub fn foreign(op: ForeignOp) -> ExprKind {
        ExprKind::Foreign(Box::new(op))
    }
    pub fn callee(&self) -> Option<&Callee> {
        match self {
            ExprKind::Call(call) => Some(&call.callee),
            _ => None,
        }
    }
}

/// The type of each operation is `foreign`, except `Test` and `Absent` (`bool`) and `Assign` (`void`).
#[derive(Clone, Debug)]
pub enum ForeignOp {
    /// A name of a `ts:` import, by its name in Canoa, or `undefined`.
    Name(Box<str>),
    Member {
        object: Box<Expr>,
        name: Box<str>,
        optional: bool,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
        optional: bool,
    },
    Call {
        callee: Box<Expr>,
        type_args: Vec<TypeId>,
        args: Vec<Expr>,
        optional: bool,
    },
    New {
        class: Box<Expr>,
        type_args: Vec<TypeId>,
        args: Vec<Expr>,
    },
    As {
        operand: Box<Expr>,
        name: Box<str>,
    },
    /// `f!`, which traps on `null` and `undefined`.
    Unwrap(Box<Expr>),
    /// A condition, or with `negated` the operator `!`.
    Test {
        operand: Box<Expr>,
        negated: bool,
    },
    /// `f == null`, or with `negated` `f != null`.
    Absent {
        operand: Box<Expr>,
        negated: bool,
    },
    Assign {
        target: Box<Expr>,
        value: Box<Expr>,
    },
    /// A part with no name is a spread.
    Object(Vec<(Option<Box<str>>, Expr)>),
    Array(Vec<ArrayPart>),
    /// `...xs`, the last argument of a call.
    Spread(Box<Expr>),
    /// Parentheses that end an optional chain.
    Group(Box<Expr>),
    /// A Canoa function whose arguments get a conversion when TypeScript code calls it (interop, section 6.5, rule 4).
    Function(Box<Expr>),
}

/// A part of the TypeScript text of a `ForeignOp`.
pub enum ForeignPiece<'a> {
    Text(String),
    /// ` as Name`
    Assertion(&'a str),
    TypeArgs(&'a [TypeId]),
    /// `cn_trapNull`
    TrapNull,
    Operand(&'a Expr),
}

impl ForeignOp {
    /// The operands in evaluation order.
    pub fn operands(&self) -> Vec<&Expr> {
        match self {
            Self::Name(_) => Vec::new(),
            Self::Member {
                object: operand, ..
            }
            | Self::As { operand, .. }
            | Self::Unwrap(operand)
            | Self::Test { operand, .. }
            | Self::Absent { operand, .. }
            | Self::Spread(operand)
            | Self::Group(operand)
            | Self::Function(operand) => vec![operand],
            Self::Index {
                object: first,
                index: second,
                ..
            }
            | Self::Assign {
                target: first,
                value: second,
            } => vec![first, second],
            Self::Call {
                callee: first,
                args,
                ..
            }
            | Self::New {
                class: first, args, ..
            } => std::iter::once(&**first).chain(args).collect(),
            Self::Object(parts) => parts.iter().map(|(_, value)| value).collect(),
            Self::Array(parts) => parts.iter().map(ArrayPart::value).collect(),
        }
    }

    pub fn operands_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            Self::Name(_) => Vec::new(),
            Self::Member {
                object: operand, ..
            }
            | Self::As { operand, .. }
            | Self::Unwrap(operand)
            | Self::Test { operand, .. }
            | Self::Absent { operand, .. }
            | Self::Spread(operand)
            | Self::Group(operand)
            | Self::Function(operand) => vec![operand],
            Self::Index {
                object: first,
                index: second,
                ..
            }
            | Self::Assign {
                target: first,
                value: second,
            } => vec![first, second],
            Self::Call {
                callee: first,
                args,
                ..
            }
            | Self::New {
                class: first, args, ..
            } => std::iter::once(&mut **first).chain(args).collect(),
            Self::Object(parts) => parts.iter_mut().map(|(_, value)| value).collect(),
            Self::Array(parts) => parts.iter_mut().map(ArrayPart::value_mut).collect(),
        }
    }

    /// The printed form (interop, section 6.2).
    pub fn pieces(&self) -> Vec<ForeignPiece<'_>> {
        use ForeignPiece::{Assertion, Operand, Text, TrapNull, TypeArgs};
        fn text<'a>(text: impl Into<String>) -> ForeignPiece<'a> {
            Text(text.into())
        }
        /// An operand before a postfix or an operator.
        fn tight(value: &Expr) -> Vec<ForeignPiece<'_>> {
            let bare = match &value.kind {
                ExprKind::Use { .. } => true,
                ExprKind::Foreign(op) => !matches!(
                    **op,
                    ForeignOp::As { .. } | ForeignOp::Absent { .. } | ForeignOp::Test { .. }
                ),
                _ => false,
            };
            if bare {
                vec![Operand(value)]
            } else {
                vec![text("("), Operand(value), text(")")]
            }
        }
        fn list<'a>(args: &'a [Expr], out: &mut Vec<ForeignPiece<'a>>) {
            for (index, arg) in args.iter().enumerate() {
                if index > 0 {
                    out.push(text(", "));
                }
                out.push(Operand(arg));
            }
            out.push(text(")"));
        }
        match self {
            Self::Name(name) => vec![text(&**name)],
            Self::Member {
                object,
                name,
                optional,
            } => {
                let mut out = tight(object);
                out.push(text(format!(
                    "{}{name}",
                    if *optional { "?." } else { "." }
                )));
                out
            }
            Self::Index {
                object,
                index,
                optional,
            } => {
                let mut out = tight(object);
                out.extend([
                    text(if *optional { "?.[" } else { "[" }),
                    Operand(index),
                    text("]"),
                ]);
                out
            }
            Self::Call {
                callee,
                type_args,
                args,
                optional,
            } => {
                let mut out = tight(callee);
                if *optional {
                    out.push(text("?."));
                }
                out.extend([TypeArgs(type_args), text("(")]);
                list(args, &mut out);
                out
            }
            Self::New {
                class,
                type_args,
                args,
            } => {
                fn path(value: &Expr) -> bool {
                    match &value.kind {
                        ExprKind::Use { .. } => true,
                        ExprKind::Foreign(op) => match &**op {
                            ForeignOp::Name(_) => true,
                            ForeignOp::Member {
                                object,
                                optional: false,
                                ..
                            } => path(object),
                            _ => false,
                        },
                        _ => false,
                    }
                }
                let bare = path(class);
                let mut out = vec![
                    text(if bare { "new " } else { "new (" }),
                    Operand(class),
                    text(if bare { "" } else { ")" }),
                    TypeArgs(type_args),
                    text("("),
                ];
                list(args, &mut out);
                out
            }
            Self::As { operand, name } => {
                let mut out = tight(operand);
                out.push(Assertion(name));
                out
            }
            Self::Unwrap(operand) => {
                let mut out = vec![text("(")];
                out.extend(tight(operand));
                out.extend([text(" ?? "), TrapNull, text("())")]);
                out
            }
            Self::Test { operand, negated } => {
                let mut out = tight(operand);
                out.push(text(format!(
                    " {}== true",
                    if *negated { '!' } else { '=' }
                )));
                out
            }
            Self::Absent { operand, negated } => {
                let mut out = tight(operand);
                out.push(text(format!(" {}= null", if *negated { '!' } else { '=' })));
                out
            }
            Self::Assign { target, value } => vec![Operand(target), text(" = "), Operand(value)],
            Self::Spread(operand) => vec![text("..."), Operand(operand)],
            Self::Object(parts) if parts.is_empty() => vec![text("{}")],
            Self::Object(parts) => {
                let mut out = Vec::new();
                for (index, (name, value)) in parts.iter().enumerate() {
                    let separator = if index == 0 { "{ " } else { ", " };
                    out.push(text(match name.as_deref() {
                        Some("__proto__") => format!("{separator}[\"__proto__\"]: "),
                        Some(name) => format!("{separator}{name}: "),
                        None => format!("{separator}..."),
                    }));
                    out.push(Operand(value));
                }
                out.push(text(" }"));
                out
            }
            Self::Array(parts) => {
                let mut out = vec![text("[")];
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        out.push(text(", "));
                    }
                    if matches!(part, ArrayPart::Spread(_)) {
                        out.push(text("..."));
                    }
                    out.push(Operand(part.value()));
                }
                out.push(text("]"));
                out
            }
            Self::Group(operand) | Self::Function(operand) => {
                vec![text("("), Operand(operand), text(")")]
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum Exit {
    Return(Option<Box<Expr>>),
    Break(Option<LabelId>),
    Continue(Option<LabelId>),
}

#[derive(Clone, Debug)]
pub struct FieldInit {
    pub field: u32,
    pub value: Expr,
    pub from: FieldFrom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldFrom {
    Written,
    Default,
    Absent,
    Spread,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Lit {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(Box<str>),
    Char(char),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

/// The marks of an operation (NUM1; section 6.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OpMark {
    /// On `%`, `In53` says that the dividend comes from a product beyond 32 bits (`../language/numbers-and-text.md`, section 3.4; CD-numtext-38).
    pub proof: Proof,
    pub zero_test: bool,
    pub non_negative: bool,
    /// A `+` or `*` on `int` in index position (NUM1; section 6.4, point 2).
    pub in_index: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Proof {
    NoCheck,
    In32,
    In53,
    Index,
    Checked,
}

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
    /// The index of a mutable element loop, a loop over code points or a join into a buffer.
    pub i: ScratchLocal,
}

/// An `Option<LocalId>` in four bytes: each operator holds six of them.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct ScratchLocal(Option<std::num::NonZeroU32>);

impl ScratchLocal {
    pub fn get(self) -> Option<LocalId> {
        self.0.map(|n| LocalId(n.get() - 1))
    }
}

impl From<LocalId> for ScratchLocal {
    fn from(local: LocalId) -> Self {
        ScratchLocal(std::num::NonZeroU32::new(local.0 + 1))
    }
}

impl std::fmt::Debug for ScratchLocal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.get().fmt(f)
    }
}

#[derive(Clone, Debug)]
pub struct Call {
    pub callee: Callee,
    pub type_args: Vec<TypeId>,
    /// The receiver of a method is argument 0.
    pub args: Vec<Arg>,
    /// Derived functions supplied by type arguments (TYP13; section 8.5).
    pub hidden: Vec<HiddenArg>,
    /// The marks of an intrinsic with a check of NUM1: `int.div`, `%` of `math`, a conversion (section 6.4).
    pub mark: OpMark,
    /// `fitTest` of a conversion (NUM1).
    pub fit_test: bool,
    pub scratch: Scratch,
}

impl Call {
    /// Whether this call of `Result.ok` or `Result.err` is consuming: its receiver is a new value or moves, so the
    /// payload moves into the result (values-and-ownership, section 7.7).
    pub fn takes_payload(&self) -> bool {
        matches!(
            self.callee,
            Callee::Intrinsic(Intrinsic::ResultOk | Intrinsic::ResultErr)
        ) && self.args[0].as_value().is_some_and(|receiver| {
            receiver.is_moved()
                || matches!(
                    receiver.kind.callee(),
                    Some(Callee::Fn(_) | Callee::Local(_))
                )
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HiddenKind {
    Derived(DerivedKind),
}

/// A concrete derived item, or a primitive runtime operation when `item` is absent.
#[derive(Clone, Debug)]
pub struct HiddenArg {
    /// Instantiation of the referenced helper, in its declaration binder order.
    pub type_args: Vec<TypeId>,
    pub kind: HiddenKind,
    pub of: TypeId,
    pub item: Option<ItemRef>,
    pub hidden: Vec<HiddenArg>,
}

#[derive(Clone, Debug)]
pub enum Callee {
    /// A call of a local or parameter that holds a function value.
    Local(LocalId),
    Hidden {
        kind: DerivedKind,
        param: u32,
    },
    Fn(ItemRef),
    Intrinsic(Intrinsic),
}

/// An item of this file, or an item of another module by its entry in `FileIr::others`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ItemRef {
    Own(ItemId),
    Other(OtherId),
}

#[derive(Clone, Debug)]
pub enum Arg {
    Value(Expr),
    Mut(Place, MutPass),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MutPass {
    InPlace,
    CopyInOut,
}

impl Arg {
    pub fn as_value(&self) -> Option<&Expr> {
        match self {
            Self::Value(value) => Some(value),
            Self::Mut(..) => None,
        }
    }
    pub fn children(&self) -> impl Iterator<Item = &Expr> {
        let (value, place) = match self {
            Self::Value(value) => (Some(value), None),
            Self::Mut(place, _) => (None, Some(place)),
        };
        value
            .into_iter()
            .chain(place.into_iter().flat_map(Place::indices))
    }
}

#[derive(Clone, Debug)]
pub enum ArrayPart {
    Elem(Expr),
    Spread(Expr),
}

impl ArrayPart {
    pub fn value(&self) -> &Expr {
        match self {
            Self::Elem(value) | Self::Spread(value) => value,
        }
    }
    pub fn value_mut(&mut self) -> &mut Expr {
        match self {
            Self::Elem(value) | Self::Spread(value) => value,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RangeExpr {
    pub from: Box<Expr>,
    pub to: Box<Expr>,
    pub closed: bool,
}

/// A range value that the head of a loop can print as a native counted loop.
pub struct RangeHead<'a> {
    pub from: &'a Expr,
    pub to: &'a Expr,
    pub closed: bool,
    /// The literal of `.step(n)`; without it the range is `.reversed()`.
    pub step: Option<i128>,
}

impl Expr {
    /// Whether the expression moves the value of a place.
    pub fn is_moved(&self) -> bool {
        matches!(
            self.kind,
            ExprKind::Use {
                how: Use::Store(StoreMark::Move),
                ..
            }
        )
    }

    /// The local that the expression names as a whole.
    pub fn whole_local(&self) -> Option<LocalId> {
        match &self.kind {
            ExprKind::Use {
                place:
                    Place {
                        root: Root::Local(local),
                        steps,
                    },
                ..
            } if steps.is_empty() => Some(*local),
            _ => None,
        }
    }
    /// The listing that a loop of the kind `View` walks in place: nothing changes the map or the set before the loop
    /// ends (values-and-ownership, section 9.8).
    pub fn is_walk(&self) -> bool {
        matches!(self.kind.callee(), Some(&Callee::Intrinsic(key)) if made_listing(key, self.origin))
    }
    /// `(a..<b).reversed()`, and `(a..<b).step(n)` with a literal `n` of 1 or more.
    pub fn range_head(&self) -> Option<RangeHead<'_>> {
        let ExprKind::Call(op) = &self.kind else {
            return None;
        };
        let step = match op.callee {
            Callee::Intrinsic(Intrinsic::RangeReversed) => None,
            Callee::Intrinsic(Intrinsic::RangeStep) => match op.args[1].as_value()?.kind {
                ExprKind::Lit(Lit::Int(step)) if step > 0 => Some(step),
                _ => return None,
            },
            _ => return None,
        };
        let range = op.args[0].as_value()?;
        let (from, to, closed) = range.range_parts()?;
        Some(RangeHead {
            from,
            to,
            closed,
            step,
        })
    }
    /// The bounds of `a..<b` or `a..=b`.
    pub fn range_parts(&self) -> Option<(&Expr, &Expr, bool)> {
        let ExprKind::Call(call) = &self.kind else {
            return None;
        };
        if !matches!(call.callee, Callee::Intrinsic(Intrinsic::RangeNew)) {
            return None;
        }
        let args = &call.args;
        let closed = matches!(args[2].as_value()?.kind, ExprKind::Lit(Lit::Bool(true)));
        Some((args[0].as_value()?, args[1].as_value()?, closed))
    }
}

#[derive(Clone, Debug)]
pub struct Template {
    pub parts: Vec<TemplatePart>,
    pub scratch: Scratch,
}

#[derive(Clone, Debug)]
pub enum TemplatePart {
    Text(Box<str>),
    Hole(Expr),
}

// ----- Places (section 4.9) -----

#[derive(Clone, Debug)]
pub struct Place {
    pub root: Root,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub enum Step {
    Field(u32),
    /// A field of a variant established by flow (V5).
    Payload {
        variant: u32,
        field: u32,
    },
    /// A constant element of a tuple (TYP5).
    Elem(u32),
    Index {
        index: Box<Expr>,
        check: IndexCheck,
    },
    /// `m.get(k)!` as a place that can change (TYP5); traps `null value` for an absent key.
    Entry {
        key: Box<Expr>,
    },
    Unwrap {
        proved: bool,
    },
    /// The value in the cell of a shared variable (VAL7).
    Cell,
}

impl Step {
    /// Whether both steps name one part. Two element accesses count as one.
    pub fn same_part(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Field(a), Self::Field(b)) => a == b,
            (
                Self::Payload { variant, field },
                Self::Payload {
                    variant: other,
                    field: part,
                },
            ) => (variant, field) == (other, part),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct IndexCheck {
    pub elem_may_be_null: bool,
    /// The same index of the same list passed its check just before (TypeScript and Kotlin): the store of `c[i] += v`.
    pub passed: bool,
}

impl Place {
    /// The indices and the keys of the steps.
    pub fn indices(&self) -> impl Iterator<Item = &Expr> {
        self.steps.iter().filter_map(|step| match step {
            Step::Index { index: value, .. } | Step::Entry { key: value } => Some(&**value),
            _ => None,
        })
    }
    pub fn indices_mut(&mut self) -> impl Iterator<Item = &mut Expr> {
        self.steps.iter_mut().filter_map(|step| match step {
            Step::Index { index: value, .. } | Step::Entry { key: value } => Some(&mut **value),
            _ => None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Root {
    Local(LocalId),
    State(ItemRef),
}

/// The context of a read and the decision of a store (section 6.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Read,
    Store(StoreMark),
}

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

impl BindMark {
    /// The mark that lowering writes for a binding of this class: a copy of data, or a view.
    pub fn copy(class: TypeClass) -> Self {
        match StoreMark::copy(class) {
            StoreMark::Copy(reason) => Self::Copied(reason),
            _ => Self::View,
        }
    }
}

impl StoreMark {
    /// The mark that lowering writes for a second value of a place of this class.
    pub fn copy(class: TypeClass) -> Self {
        match class {
            TypeClass::Plain => Self::Plain,
            TypeClass::Handle => Self::Share,
            TypeClass::SharedHeap | TypeClass::Owned => Self::Copy(CopyReason::Unproved),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyReason {
    /// The copy that lowering writes; only `--ownership=off` keeps it (section 6.2).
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

#[derive(Clone, Debug)]
pub struct CopySite {
    pub origin: Origin,
    pub ty: TypeId,
    pub reason: CopyReason,
    pub in_loop: bool,
    /// The targets where the copy exists (all, or the one target of its reason).
    pub targets: TargetSet,
    /// What is copied, in the words of `language/values-and-ownership.md`, section 11.1: `one User`.
    pub what: Box<str>,
    pub note: CopyNote,
    /// The take-over fix (`language/values-and-ownership.md`, section 11.3).
    pub fix: Option<Box<TakeOver>>,
}

/// The take-over fix of a copy of a whole parameter that the function stores on some paths (section 11.3).
#[derive(Clone, Debug, PartialEq)]
pub struct TakeOver {
    /// The title of the fix: "add `const d = draft` as the first line of `orEmpty`, ...".
    pub title: Box<str>,
    /// The function that stores the parameter on some paths, for the explanation.
    pub function: Box<str>,
    /// Each edit: a span of the source file and its new text.
    pub edits: Vec<(Span, Box<str>)>,
}

/// The explanation of a copy (`language/values-and-ownership.md`, section 11.2). A line number is known
/// only after step 5, so the text keeps the byte offset of the source that it names.
#[derive(Clone, Debug, Default)]
pub struct CopyNote {
    pub before: Box<str>,
    /// The text `line <n>` for this offset stands between the two parts.
    pub at: Option<u32>,
    pub after: Box<str>,
}

impl CopyNote {
    pub fn text(text: impl Into<Box<str>>) -> Self {
        Self {
            before: text.into(),
            ..Self::default()
        }
    }

    pub fn line(before: impl Into<Box<str>>, at: u32, after: impl Into<Box<str>>) -> Self {
        Self {
            before: before.into(),
            at: Some(at),
            after: after.into(),
        }
    }

    /// The text, with `line <n>` (from 1) for the offset, given the starts of the lines of the source.
    pub fn render(&self, line_starts: &[u32]) -> String {
        let mut text = self.before.to_string();
        if let Some(at) = self.at {
            let line = line_starts.partition_point(|&start| start <= at).max(1);
            text.push_str(&format!("line {line}"));
        }
        text.push_str(&self.after);
        text
    }
}

impl CopyReason {
    /// The code of `language/values-and-ownership.md`, section 11.2.
    pub fn code(self) -> &'static str {
        match self {
            Self::Unproved => "unproved",
            Self::UsedLater => "used-later",
            Self::CannotMove => "cannot-move",
            Self::ChangesWhileViewed => "changes-while-viewed",
            Self::ParamStored => "param-stored",
            Self::SharedAcrossCall => "shared-across-call",
            Self::CopyInOut => "copy-in-out",
            Self::Capture => "capture",
            Self::FrozenCapture => "frozen-capture",
            Self::SwiftPayload => "swift-payload",
            Self::Boundary => "boundary",
        }
    }

    /// The order of the table of section 11.2.
    pub const ORDER: [CopyReason; 10] = [
        Self::UsedLater,
        Self::CannotMove,
        Self::ChangesWhileViewed,
        Self::ParamStored,
        Self::SharedAcrossCall,
        Self::CopyInOut,
        Self::Capture,
        Self::FrozenCapture,
        Self::SwiftPayload,
        Self::Boundary,
    ];
}

// ----- Types (section 4.10) -----

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    Param(u32),
    Void,
    Never,
    Bool,
    Int,
    Float,
    /// A number of a fixed width (NUM3).
    Fixed(Fixed),
    String,
    Char,
    /// An immutable sequence of `u8` (STR6).
    Bytes,
    /// A text buffer (STR4).
    TextWriter,
    /// A range of `int` values (SYN7).
    Range,
    Optional(TypeId),
    Array(TypeId),
    Map(TypeId, TypeId),
    Set(TypeId),
    Tuple(Vec<TypeId>),
    Shape {
        shape: ShapeId,
        args: Vec<TypeId>,
    },
    Named {
        decl: DeclId,
        args: Vec<TypeId>,
    },
    /// The cell of a local variable that lambda values share (VAL7).
    Cell(TypeId),
    /// A first-class function.
    Fn {
        is_async: bool,
        params: Vec<TypeId>,
        result: TypeId,
    },
    /// The type of a foreign value (FFI5a). Only in an IR for TypeScript.
    Foreign,
}

impl Expr {
    /// The value is `m.get(k)` or `m.get(k)!`, which names an entry of the map.
    pub fn is_entry(&self) -> bool {
        match &self.kind {
            ExprKind::Unwrap { operand, .. } => operand.is_entry(),
            kind => matches!(kind.callee(), Some(Callee::Intrinsic(Intrinsic::MapGet))),
        }
    }

    /// The value is `x ?? d` with `x` an alias: a view of the place of `x`, or of the default.
    pub fn is_default_view(&self) -> bool {
        matches!(&self.kind, ExprKind::Coalesce(left, _) if left.is_alias())
    }

    /// The value is another name of a place, not a value of its own.
    pub fn is_alias(&self) -> bool {
        matches!(
            self.kind,
            ExprKind::Use {
                how: Use::Store(StoreMark::Alias),
                ..
            }
        )
    }

    /// Whether Rust needs the written type of a binding with this value: the value names no type and the uses
    /// of the binding may leave it open. The cell of a captured binding leaves it open as its value does.
    pub fn leaves_type_open(&self) -> bool {
        match &self.kind {
            ExprKind::Lit(Lit::Null) => true,
            ExprKind::Call(call) => match call.callee {
                Callee::Intrinsic(Intrinsic::MapConstruct | Intrinsic::SetConstruct) => true,
                Callee::Intrinsic(Intrinsic::CellNew) => {
                    matches!(&call.args[..], [Arg::Value(value)] if value.leaves_type_open())
                }
                _ => false,
            },
            _ => false,
        }
    }
}

/// Whether `call` is a listing of a map or a set whose parts `sites` (from [`FileIr::listing_sites`]) copies.
pub fn listing_copies(
    sites: &[(Origin, TypeId)],
    types: &IdVec<TypeId, Type>,
    call: &Call,
    result: TypeId,
) -> bool {
    if let Callee::Intrinsic(key) = call.callee
        && is_listing(key)
        && let (Type::Array(element), Some(Arg::Value(receiver))) =
            (&types[result], call.args.first())
    {
        sites.contains(&(receiver.origin, *element))
    } else {
        false
    }
}

/// The calls that list the entries of a map or a set.
pub fn is_listing(key: Intrinsic) -> bool {
    matches!(
        key,
        Intrinsic::MapKeys | Intrinsic::MapValues | Intrinsic::MapEntries | Intrinsic::SetValues
    )
}

/// A listing of a map or a set that lowering makes for a loop, a `forEach`, display, equality or JSON: each round
/// gets a view of the entry, so the call stores no part of its receiver (values-and-ownership, sections 4.1 and 7.7).
pub fn made_listing(key: Intrinsic, origin: Origin) -> bool {
    is_listing(key) && matches!(origin, Origin::Made(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_set_holds_its_bits() {
        let rust_only = TargetSet(1 << Target::Rust.index());
        assert!(rust_only.contains(Target::Rust));
        assert!(!rust_only.contains(Target::Ts));
        assert!(
            Target::ALL
                .into_iter()
                .all(|target| TargetSet::ALL.contains(target))
        );
    }
}
