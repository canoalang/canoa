//! Step 3: the check of one file (architecture, section 9).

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
#[derive(Debug)]
pub struct FileTypes {
    pub types: IdVec<TypeId, TypeData>,
    pub items: IdVec<ItemId, TypeId>,
    pub bodies: IdVec<BodyId, BodyTypes>,
    pub local_facts: Arc<LocalFacts>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
pub struct BodyTypes {
    pub exprs: IdVec<ExprId, TypeId>,
    pub pats: IdVec<PatId, TypeId>,
    pub locals: IdVec<LocalId, TypeId>,
    /// What each name, member, variant and call resolves to.
    pub res: IdVec<ExprId, Option<Res>>,
    pub cfg: Cfg,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Res {
    Local(LocalId),
    Def(DefId),
    Field(DefId, u32),
    Variant(DefId, u32),
    Module(FileId),
    Foreign,
}

/// The control-flow graph of one body (TOOL2, step 3). `language/values-and-ownership.md` defines the events.
#[derive(Debug)]
pub struct Cfg {
    pub blocks: IdVec<BlockId, CfgBlock>,
    pub entry: BlockId,
}

#[derive(Debug)]
pub struct CfgBlock {
    pub events: Vec<Event>,
    pub succ: Vec<BlockId>,
}

#[derive(Debug)]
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
    let _ = (file, hir, signatures, configs);
    todo!("M1 canoa_check: step 3, the check of one file")
}
