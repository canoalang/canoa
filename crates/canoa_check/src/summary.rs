//! The summary of one file: syntax only, compared with `==` (architecture, section 7.3).

use canoa_base::{CfgExpr, Target};

use crate::{DeclIndex, Lit, Vis, Written};

/// Every top-level declaration of the file in source order, every import, and the name of each test.
/// No span, no body, no id of the HIR (CD-types-70 of `language/types-and-checking.md`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Summary {
    pub imports: Vec<ImportSig>,
    pub decls: Vec<DeclSig>,
    pub tests: Vec<Box<str>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportSig {
    pub spec: Box<str>,
    pub names: ImportNames,
    pub cfg: CfgExpr,
}

/// The target and the native specifier of a foreign import: `ts:zod` is `zod` of TypeScript (FFI4).
pub fn foreign_specifier(spec: &str) -> Option<(canoa_base::Target, &str)> {
    let (tag, rest) = spec.split_once(':')?;
    Some((canoa_base::Target::from_word(tag)?, rest))
}

/// Whether an `extern fn` can name its file with `path`: relative, and with no extension of a source file (FFI2).
pub fn extern_file_path(path: &str) -> bool {
    (path.starts_with("./") || path.starts_with("../"))
        && !path.ends_with(['/', '.'])
        && !["ts", "rs", "swift", "kt", "cn", "canoa"]
            .iter()
            .any(|extension| {
                path.strip_suffix(extension)
                    .is_some_and(|rest| rest.ends_with('.'))
            })
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ImportNames {
    /// `import { a, b as c } from "m"`: (name, local name).
    Names(Vec<(Box<str>, Box<str>)>),
    /// `import * as m from "m"`.
    All(Box<str>),
    /// `import d from "m"`: legal only for a foreign module.
    Default(Box<str>),
    /// `import "swift:Foundation"`: no name.
    Bare,
    /// `export { a, b } from "m"`.
    ReExport(Vec<Box<str>>),
    /// `export * from "m"` and `export * as m from "m"`: step 2 reports the row of MOD1 (CD-grammar-31).
    ReExportAll(Option<Box<str>>),
}

impl ImportNames {
    /// The names that the import declares in its module.
    pub(crate) fn locals(&self) -> impl Iterator<Item = &str> {
        let (names, alias) = match self {
            Self::Names(names) => (names.as_slice(), None),
            Self::All(alias) | Self::Default(alias) => (&[][..], Some(&**alias)),
            _ => (&[][..], None),
        };
        names.iter().map(|(_, local)| &**local).chain(alias)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeclSig {
    pub name: Box<str>,
    pub vis: Vis,
    pub cfg: CfgExpr,
    /// The entry of the `impl` that holds a function or a constant.
    pub owner: Option<DeclIndex>,
    /// The key of `@intrinsic("key")`: only in a declaration file.
    pub intrinsic: Option<Box<str>>,
    pub kind: DeclKind,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DeclKind {
    /// Opaque prelude type; it has no source fields or structural constructor.
    Opaque {
        type_params: Vec<TypeParamText>,
    },
    Fn(FnSigText),
    Record {
        type_params: Vec<TypeParamText>,
        fields: Vec<FieldText>,
    },
    Enum {
        type_params: Vec<TypeParamText>,
        raw: Option<TypeText>,
        variants: Vec<VariantText>,
    },
    Alias {
        type_params: Vec<TypeParamText>,
        ty: TypeText,
    },
    /// `impl Name<T>`: `DeclSig::name` is the name that it writes.
    Impl {
        type_params: Vec<TypeParamText>,
    },
    Const(BindingText),
    Let(BindingText),
    ExternFn {
        sig: FnSigText,
        inline: Vec<Target>,
        /// The written path of the hand-written file, which the other targets use in place of the host form (FFI2).
        file: Option<Box<str>>,
    },
    /// The native entry of each target, byte for byte (FFI3).
    ExternType {
        entries: Vec<(Target, Box<str>)>,
    },
}

/// One name of a top-level `const` or `let`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BindingText {
    /// The written type of the binding; for a literal of TYP8 without one, the type of the literal; else `None`.
    pub ty: Option<TypeText>,
    /// An `export` or `public` binding whose initializer has the form of TYP9, point 4, which runs no code
    /// (TYP8; `language/types-and-checking.md`, section 13.1).
    pub literal: bool,
    /// The place of the name in the pattern of the binding: empty for a plain name.
    pub path: Vec<PatStep>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PatStep {
    Index(u32),
    Field(Box<str>),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TypeText {
    Missing,
    Named {
        path: Box<[Box<str>]>,
        args: Box<[TypeText]>,
    },
    Optional(Box<TypeText>),
    Array(Box<TypeText>),
    Tuple(Box<[TypeText]>),
    Shape(Box<[FieldText]>),
    Fn {
        params: Box<[TypeText]>,
        result: Box<TypeText>,
        is_async: bool,
    },
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FieldText {
    pub name: Box<str>,
    pub ty: TypeText,
    pub optional: bool,
    pub has_default: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VariantText {
    pub name: Box<str>,
    pub from: bool,
    pub fields: Vec<FieldText>,
    pub raw: Option<Lit>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TypeParamText {
    pub name: Box<str>,
    pub bounds: Vec<TypeText>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FnSigText {
    pub type_params: Vec<TypeParamText>,
    pub receiver: Option<Written>,
    pub params: Vec<ParamText>,
    pub result: Option<TypeText>,
    pub is_async: bool,
    pub marks: Marks,
}

/// `name` is `None` for a pattern parameter.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParamText {
    pub name: Option<Box<str>>,
    pub ty: TypeText,
    pub written: Written,
    pub optional: bool,
    pub has_default: bool,
    pub rest: bool,
    pub marks: Marks,
}

/// The marks of the prelude dialect: `@called`, `@stored`, `@view`, `@consuming`, `@property`. One bit each.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Marks(pub u8);
