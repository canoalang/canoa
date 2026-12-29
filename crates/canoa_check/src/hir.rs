//! Step 1: the HIR of one file (architecture, section 7.2).

use canoa_base::{
    CfgExpr, Diagnostic, FileId, FxHashMap, FxHashSet, IdVec, Interner, LineIndex, Span, Symbol,
    Target,
};
use canoa_syntax::Parse;

use crate::{BodyId, DeclIndex, ExprId, ItemId, LocalId, PatId, StmtId, Summary, TypeExprId};

#[derive(Clone, Debug)]
pub struct FileHir {
    pub file: FileId,
    /// Current source for diagnostics whose fixes move existing syntax without rewriting it.
    pub text: std::sync::Arc<str>,
    pub names: Interner,
    pub items: IdVec<ItemId, Item>,
    /// The top-level raw blocks in source order (FFI3).
    pub raw: Vec<RawText>,
    pub bodies: IdVec<BodyId, Body>,
    pub types: IdVec<TypeExprId, TypeExpr>,
    pub summary: Summary,
    pub index: SourceIndex,
    /// The line starts of the text: for the position comments of TOOL11 and for the clients.
    pub lines: LineIndex,
    pub diagnostics: Vec<Diagnostic>,
    pub syntax_errors: Vec<Span>,
    /// Syntax provenance for narrowly suppressing diagnostics on mapped error forms.
    pub syntax_diagnostics: Vec<(canoa_base::Code, Span)>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub name: Symbol,
    pub vis: Vis,
    /// The conjunction of the `#if` conditions around the item, as written.
    pub cfg: CfgExpr,
    /// The index of the item in the summary. `None` for a `test` block.
    pub decl: Option<DeclIndex>,
    /// The `impl` that holds the item.
    pub parent: Option<ItemId>,
    /// `@ts(...)`, `@rust(...)`, `@swift(...)`, `@kotlin(...)` (SYN13).
    pub attrs: Vec<RawText>,
    pub kind: ItemKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Vis {
    Private,
    Export,
    Public,
}

#[derive(Clone, Debug)]
pub enum ItemKind {
    Opaque,
    Fn {
        sig: FnSig,
        body: BodyId,
    },
    Record {
        type_params: Vec<TypeParam>,
        fields: Vec<Field>,
    },
    Enum {
        type_params: Vec<TypeParam>,
        raw: Option<TypeExprId>,
        variants: Vec<Variant>,
    },
    Alias {
        type_params: Vec<TypeParam>,
        ty: TypeExprId,
    },
    /// `impl Name<T> { ... }`: `Item::name` is the name that it writes. `members` are its functions and constants.
    Impl {
        type_params: Vec<TypeParam>,
        members: Vec<ItemId>,
    },
    Const {
        ty: Option<TypeExprId>,
        init: BodyId,
    },
    Let {
        ty: Option<TypeExprId>,
        init: BodyId,
    },
    Test {
        name: Box<str>,
        body: BodyId,
    },
    ExternType {
        entries: Vec<RawText>,
    },
}

/// Target text, byte for byte (FFI3).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct RawText {
    pub target: Target,
    pub text: Box<str>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct FnSig {
    pub type_params: Vec<TypeParam>,
    /// `self` or `&self` (SYN12).
    pub receiver: Option<Written>,
    pub params: Vec<ParamDecl>,
    /// `None`: no result type is written.
    pub result: Option<TypeExprId>,
    pub is_async: bool,
    /// The inline texts of an `extern fn`, whose body is empty; a target with no text uses the host form (FFI2).
    pub native: Option<Box<[RawText]>>,
    /// `from "./file"`: the file that holds the function of each target with no text, without its extension, and the
    /// place of the string (FFI2).
    pub file: Option<(Box<str>, Span)>,
}

#[derive(Clone, Debug)]
pub struct TypeParam {
    pub name: Symbol,
    pub bounds: Vec<TypeExprId>,
}

#[derive(Clone, Debug)]
pub struct ParamDecl {
    /// `None` when the parameter is a pattern; the pattern is in `Body::params`.
    pub name: Option<Symbol>,
    pub ty: TypeExprId,
    pub written: Written,
    pub default: Option<BodyId>,
    pub rest: bool,
}

/// What the source says about a parameter: nothing, or `&` (VAL6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Written {
    Plain,
    Mut,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: Symbol,
    pub ty: TypeExprId,
    pub optional: bool,
    pub default: Option<BodyId>,
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub name: Symbol,
    /// The mark `from`: the variant takes its value without its name (SYN5).
    pub from: bool,
    pub fields: Vec<Field>,
    pub raw: Option<Lit>,
}

/// A type as written. Names are not resolved yet.
#[derive(Clone, Debug)]
pub enum TypeExpr {
    Missing,
    Named {
        path: Vec<Symbol>,
        args: Vec<TypeExprId>,
    },
    Optional(TypeExprId),
    Array(TypeExprId),
    Tuple(Vec<TypeExprId>),
    Shape(Vec<Field>),
    Fn {
        params: Vec<TypeExprId>,
        result: TypeExprId,
        is_async: bool,
    },
}

/// One body: a function, an initializer, a default value or a test. Ids are local to the body.
#[derive(Clone, Debug)]
pub struct Body {
    /// Syntax-only classification of a module binding initializer (TYP9).
    /// False for other bodies; independent of inferred types and constant folding.
    pub initializer_runs_no_code: bool,
    pub self_local: Option<LocalId>,
    pub params: Vec<PatId>,
    /// The pattern of a top-level binding, in the body of its initializer. The module has one binding for each
    /// of its names, so the locals of the pattern only have their types.
    pub pattern: Option<PatId>,
    pub exprs: IdVec<ExprId, Expr>,
    pub stmts: IdVec<StmtId, Stmt>,
    pub pats: IdVec<PatId, Pat>,
    pub locals: IdVec<LocalId, Local>,
    pub root: ExprId,
    /// Parentheses end an optional chain while keeping ordinary expression ids unchanged.
    pub parenthesized: FxHashSet<ExprId>,
    /// The lambdas that stand for a named function used as a value, each with the function and the node that
    /// names it (`adapters.rs`).
    pub adapters: canoa_base::FxHashMap<ExprId, (crate::DefId, ExprId)>,
    /// The nodes that no text writes: they make the variants that values take (`from_variants.rs`), and run no code
    /// of the program.
    pub made: FxHashSet<ExprId>,
}

impl FileHir {
    /// Whether the parser reported an error on the rest of the line of an expression, so that the
    /// expression may be one part of a larger form.
    pub(crate) fn cut_short(&self, span: Span) -> bool {
        let rest = &self.text[span.end as usize..];
        let space = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let next = span.end + space as u32;
        self.syntax_errors
            .iter()
            .any(|error| (span.end..=next).contains(&error.start))
    }
    /// Whether the item is one name of a top-level binding with a pattern.
    pub(crate) fn is_pattern_part(&self, item: &Item) -> bool {
        item.decl.is_some_and(|decl| {
            matches!(&self.summary.decls[decl.0 as usize].kind,
                crate::DeclKind::Const(binding) | crate::DeclKind::Let(binding)
                    if !binding.path.is_empty())
        })
    }
}

impl Body {
    /// The expression that the text writes where `expr` stands: the value that a variant takes, or the name of the
    /// function for which a lambda stands.
    pub fn as_written(&self, mut expr: ExprId) -> ExprId {
        while self.made.contains(&expr) {
            expr = match &self.exprs[expr] {
                Expr::Match { on, .. } => *on,
                Expr::Call { callee, args, .. } => match (&self.exprs[*callee], &args[..]) {
                    (Expr::Member { receiver, .. }, _) => *receiver,
                    (_, [Arg::Value(value)]) => *value,
                    _ => break,
                },
                _ => break,
            };
        }
        self.adapters.get(&expr).map_or(expr, |(_, callee)| *callee)
    }
    pub fn postfix_input(&self, id: ExprId) -> Option<(ExprId, bool)> {
        match self.exprs[id] {
            Expr::Member {
                receiver, optional, ..
            }
            | Expr::Index {
                receiver, optional, ..
            } => Some((receiver, optional)),
            Expr::Call {
                callee, optional, ..
            } => Some((callee, optional)),
            Expr::Force(value) => Some((value, false)),
            _ => None,
        }
    }

    /// The contiguous postfix path starting at the first `?.`, in evaluation order.
    pub fn optional_chain(&self, id: ExprId) -> Option<(ExprId, Vec<ExprId>)> {
        let mut path = Vec::new();
        let mut current = id;
        while let Some((input, _)) = self.postfix_input(current) {
            path.push(current);
            if self.parenthesized.contains(&input) {
                break;
            }
            current = input;
        }
        path.reverse();
        let start = path
            .iter()
            .position(|&step| self.postfix_input(step).expect("postfix step").1)?;
        let base = self.postfix_input(path[start]).expect("postfix step").0;
        Some((base, path.split_off(start)))
    }
}

#[derive(Clone, Debug)]
pub struct Local {
    pub name: Symbol,
    pub kind: LocalKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalKind {
    Const,
    Let,
    Param(Written),
    LoopVar { in_place: bool },
    Bind,
}

/// The source forms, sugar included. `language/grammar.md` gives the forms.
#[derive(Clone, Debug)]
pub enum Expr {
    Missing,
    Lit(Lit),
    Name(Symbol),
    /// `.Circle`: the enum comes from the expected type (SYN5).
    Variant(Symbol),
    Template(Vec<TemplatePart>),
    Member {
        receiver: ExprId,
        name: Symbol,
        optional: bool,
    },
    Index {
        receiver: ExprId,
        index: ExprId,
        optional: bool,
    },
    Call {
        callee: ExprId,
        type_args: Vec<TypeExprId>,
        args: Vec<Arg>,
        optional: bool,
    },
    Record(Vec<RecordPart>),
    /// An array or a tuple: the expected type decides (step 3).
    Array(Vec<ArrayPart>),
    Lambda {
        params: Vec<PatId>,
        param_types: Vec<Option<TypeExprId>>,
        result: Option<TypeExprId>,
        body: ExprId,
        is_async: bool,
    },
    Unary(UnOp, ExprId),
    Binary(BinOp, ExprId, ExprId),
    Cond {
        cond: ExprId,
        then: ExprId,
        otherwise: ExprId,
    },
    Is {
        value: ExprId,
        variant: Symbol,
    },
    Match {
        on: ExprId,
        arms: Vec<Arm>,
    },
    Range {
        from: ExprId,
        to: ExprId,
        closed: bool,
    },
    Force(ExprId),
    Await(ExprId),
    Spawn(ExprId),
    Try(ExprId),
    /// `new C(args)` and `x as T`: legal only on a foreign value (SYN14).
    New {
        class: ExprId,
        type_args: Vec<TypeExprId>,
        args: Vec<Arg>,
    },
    As {
        value: ExprId,
        ty: TypeExprId,
    },
    Return(Option<ExprId>),
    Break(Option<Symbol>),
    Continue(Option<Symbol>),
    Block(Vec<StmtId>),
}

#[derive(Clone, Debug)]
pub enum Arg {
    Value(ExprId),
    Mut(ExprId),
    Spread(ExprId),
}

#[derive(Clone, Debug)]
pub enum RecordPart {
    /// `quoted`: the name is a string, `"data-id": 3`.
    Field {
        name: Symbol,
        value: ExprId,
        quoted: bool,
    },
    Shorthand(Symbol),
    Spread(ExprId),
}

#[derive(Clone, Debug)]
pub enum ArrayPart {
    Item(ExprId),
    Spread(ExprId),
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: PatId,
    pub guard: Option<ExprId>,
    pub body: ExprId,
}

#[derive(Clone, Debug)]
pub enum TemplatePart {
    Text(Box<str>),
    Value(ExprId),
}

/// A number keeps its text: its type comes from the expected type (NUM4).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Lit {
    Null,
    Bool(bool),
    Int(Box<str>),
    Float(Box<str>),
    Char(char),
    Str(Box<str>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
    And,
    Or,
    Coalesce,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Bind {
        pat: PatId,
        mutable: bool,
        ty: Option<TypeExprId>,
        init: ExprId,
    },
    Assign {
        place: ExprId,
        op: Option<BinOp>,
        value: ExprId,
    },
    /// `x++` and `x--`.
    Step {
        place: ExprId,
        up: bool,
    },
    Expr(ExprId),
    /// `_ = expr` (SYN16).
    Drop(ExprId),
    If {
        cond: ExprId,
        then: Vec<StmtId>,
        otherwise: Option<Vec<StmtId>>,
    },
    While {
        label: Option<Symbol>,
        cond: ExprId,
        body: Vec<StmtId>,
    },
    For {
        label: Option<Symbol>,
        pat: PatId,
        in_place: bool,
        over: ExprId,
        body: Vec<StmtId>,
    },
    CfgIf {
        cond: CfgExpr,
        then: Vec<StmtId>,
        otherwise: Vec<StmtId>,
    },
}

#[derive(Clone, Debug)]
pub enum Pat {
    Missing,
    Wild,
    Bind(LocalId),
    /// A literal pattern, `null` included.
    Lit(Lit),
    /// `.V` has `fields: None`; `.V(p, q)` has every payload field by position.
    Variant {
        /// The owner path of `E.V` (empty for `.V`), retained for nominal type checking.
        qualifier: Vec<Symbol>,
        name: Symbol,
        fields: Option<Vec<PatId>>,
    },
    Tuple(Vec<PatId>),
    Record(Vec<(Symbol, PatId)>),
    Or(Vec<PatId>),
}

/// Spans live here, beside the HIR, so that HIR values hold no position.
#[derive(Clone, Debug)]
pub struct SourceIndex {
    /// One source record for each summary import, in the same order.
    pub imports: Vec<ImportSite>,
    pub items: IdVec<ItemId, Span>,
    pub types: IdVec<TypeExprId, Span>,
    pub bodies: IdVec<BodyId, BodySpans>,
    /// Every occurrence of a name, sorted by span, with its role: rename and references are lookups.
    pub occurrences: Vec<Occurrence>,
    /// The part of the file in each `#if` branch with its whole condition; a branch follows the one around it.
    pub regions: Vec<(Span, CfgExpr)>,
}

impl SourceIndex {
    /// The condition of the `#if` branches around a place; `None` outside every `#if`.
    pub fn region(&self, span: Span) -> Option<&CfgExpr> {
        self.regions
            .iter()
            .rev()
            .find(|(region, _)| region.start <= span.start && span.end <= region.end)
            .map(|(_, cond)| cond)
    }
}

#[derive(Clone, Debug)]
pub struct ImportSite {
    pub whole: Span,
    pub specifier: Span,
    pub names: Vec<Span>,
    /// Each imported entry (`name` or `name as alias`) and a removal that preserves the list.
    pub entries: Vec<ImportEntrySite>,
}

#[derive(Clone, Debug)]
pub struct ImportEntrySite {
    pub whole: Span,
    pub remove: Span,
}

#[derive(Clone, Debug)]
pub struct BodySpans {
    pub exprs: IdVec<ExprId, Span>,
    pub stmts: IdVec<StmtId, Span>,
    pub pats: IdVec<PatId, Span>,
    pub locals: IdVec<LocalId, Span>,
    /// The actual declaration token for a local binding; parameters and loop variables have none.
    pub local_keywords: IdVec<LocalId, Option<Span>>,
    /// The outermost parentheses around an expression.
    pub parens: FxHashMap<ExprId, Span>,
}

impl BodySpans {
    /// The place of an expression with the parentheses around it.
    pub fn whole(&self, id: ExprId) -> Span {
        self.parens.get(&id).copied().unwrap_or(self.exprs[id])
    }
}

/// The place of the name of a field in a record literal: before its value, or the value itself in a shorthand.
pub(crate) fn field_span(occurrences: &[Occurrence], record: Span, value: Span) -> Span {
    let at = occurrences.partition_point(|occ| occ.span.start < value.start);
    let shorthand = occurrences
        .get(at)
        .filter(|occ| occ.role == Role::Member && occ.span == value);
    shorthand
        .or_else(|| at.checked_sub(1).and_then(|at| occurrences.get(at)))
        .filter(|occ| occ.role == Role::Member && record.start <= occ.span.start)
        .map_or(value, |occ| occ.span)
}

#[derive(Clone, Debug)]
pub struct Occurrence {
    pub span: Span,
    pub role: Role,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Decl,
    Ref,
    ImportName,
    ImportAlias,
    ShorthandField,
    Member,
}

/// Step 1, the last part: the HIR and the summary of one file, from its tree and nothing else.
pub fn lower_hir(file: FileId, text: &str, parse: &Parse) -> FileHir {
    crate::build::build(file, text, parse)
}
