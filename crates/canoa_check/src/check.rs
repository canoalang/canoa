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
    let mut checker = Checker::new(file, hir, signatures, configs);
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
    for item in bindings {
        checker.binding(item);
    }
    for (id, item) in hir.items.iter() {
        if let crate::ItemKind::Fn { sig, body } = &item.kind {
            let def = item.decl.map(|decl| DefId { file, decl });
            let expected = def
                .and_then(|def| signatures.defs.get(&def))
                .and_then(|sig| match &sig.kind {
                    crate::DefKind::Fn { result, .. } => Some(result.clone()),
                    _ => None,
                })
                .unwrap_or(crate::Ty::Void);
            let result = checker.table.ty(&expected);
            checker.body(*body, Some(id), result, sig.result.is_some());
        }
    }
    checker.finish()
}

use crate::diag::{diag, fix, label, unsupported};
use crate::{
    Arg, BinOp, Binding, Body, BodySpans, DefKind, Expr, FnKey, FnLocalFacts, Gate, ItemKind, Lit,
    ParamLocal, Pat, Stmt, StmtId, TemplatePart, Ty, UnOp,
};
use canoa_base::{FxHashMap, Idx, Span, Symbol};

#[derive(Default)]
struct Table {
    values: IdVec<TypeId, TypeData>,
    ids: FxHashMap<TypeData, TypeId>,
}
impl Table {
    fn put(&mut self, ty: TypeData) -> TypeId {
        if let Some(id) = self.ids.get(&ty) {
            return *id;
        }
        let id = self.values.push(ty.clone());
        self.ids.insert(ty, id);
        id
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
            Ty::Fixed(t) => TypeData::Fixed(*t),
            Ty::Optional(t) => TypeData::Optional(self.ty(t)),
            Ty::Array(t) => TypeData::Array(self.ty(t)),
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
            _ => TypeData::Error,
        };
        self.put(value)
    }
    fn text(&self, id: TypeId) -> String {
        match &self.values[id] {
            TypeData::Error => "{error}".into(),
            TypeData::Never => "never".into(),
            TypeData::Void => "void".into(),
            TypeData::Bool => "bool".into(),
            TypeData::Int => "int".into(),
            TypeData::Float => "float".into(),
            TypeData::String => "string".into(),
            TypeData::Optional(t) => format!("{}?", self.text(*t)),
            TypeData::Array(t) => format!("{}[]", self.text(*t)),
            TypeData::Fn { .. } => "function".into(),
            _ => "type".into(),
        }
    }
    fn fits(&self, got: TypeId, want: TypeId) -> bool {
        got == want
            || matches!(self.values[got], TypeData::Error | TypeData::Never)
            || matches!(self.values[want], TypeData::Error)
            || matches!(
                (&self.values[got], &self.values[want]),
                (TypeData::Int, TypeData::Float)
            )
    }
}

struct Checker<'a> {
    file: FileId,
    hir: &'a FileHir,
    sigs: &'a Signatures,
    table: Table,
    bodies: Vec<Option<BodyTypes>>,
    item_types: IdVec<ItemId, TypeId>,
    globals: FxHashMap<DefId, TypeId>,
    visiting: Vec<bool>,
    diagnostics: Vec<Diagnostic>,
    facts: Vec<FnLocalFacts>,
}
impl<'a> Checker<'a> {
    fn new(file: FileId, hir: &'a FileHir, sigs: &'a Signatures, _configs: &'a Configs) -> Self {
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
            visiting: vec![false; hir.items.len()],
            diagnostics: Vec::new(),
            facts: Vec::new(),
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
        if self.visiting[id.index()] {
            let name = self.hir.names.name(item.name);
            self.diagnostics.push(diag("inference-cycle", self.hir.index.items[id], format!("The types of `{name}` and `{name}` depend on each other. Write the type of one.")));
            return;
        }
        self.visiting[id.index()] = true;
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
                    && !self.visiting[other.index()]
                {
                    self.binding(other);
                }
            }
        }
        if !self.file.is_declaration()
            && (matches!(item.kind, ItemKind::Let { .. })
                || constant_value(self.hir, &self.hir.bodies[body], self.hir.bodies[body].root)
                    .is_none())
        {
            self.diagnostics
                .push(unsupported(self.hir.index.items[id], "Module state"));
        }
        let expected = written.map(|ty| written_type(self.hir, ty, &mut self.table));
        let error = self.table.put(TypeData::Error);
        let result = self.body(body, Some(id), expected.unwrap_or(error), true);
        self.item_types[id] = result;
        if item.vis == crate::Vis::Export && written.is_none() && item.decl.is_some_and(|decl| matches!(&self.hir.summary.decls[decl.index()].kind, crate::DeclKind::Const(binding) | crate::DeclKind::Let(binding) if binding.ty.is_none())) && !matches!(self.table.values[result], TypeData::Error) {
            let name = self.hir.names.name(item.name);
            let ty = self.table.text(result);
            let span = crate::resolve::decl_span(self.hir, item.decl.expect("a binding declaration"), crate::DeclPart::Name);
            // The missing annotation is known from the summary; its useful fix needs the checked initializer.
            let mut diagnostic = diag("export-needs-type", span, format!("`{name}` is exported. Write its type: `export const {name}: {ty} = ...`."));
            diagnostic.fixes.push(fix(self.file, format!("Write `{ty}`"), true, vec![(Span::new(span.end, span.end), format!(": {ty}"))]));
            self.diagnostics.push(diagnostic);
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
        self.visiting[id.index()] = false;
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
            &mut self.table,
            result,
            written_result,
            item,
        );
        if let Some(item) = item
            && let ItemKind::Fn { sig, .. } = &self.hir.items[item].kind
        {
            for (pat, param) in body.params.iter().zip(&sig.params) {
                let ty = written_type(self.hir, param.ty, check.table);
                check.bind(*pat, ty, None);
            }
        }
        let initializer = item.is_some_and(|item| {
            matches!(
                self.hir.items[item].kind,
                ItemKind::Const { .. } | ItemKind::Let { .. }
            )
        });
        let expected = initializer
            .then_some(result)
            .filter(|t| !matches!(check.table.values[*t], TypeData::Error));
        let found = if initializer {
            check.value(body.root, expected)
        } else {
            check.expr(body.root, expected)
        };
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
        if !initializer
            && !incomplete_body
            && !matches!(check.table.values[result], TypeData::Void | TypeData::Error)
            && !matches!(check.table.values[found], TypeData::Never)
        {
            let name = check.function_name();
            let ty = check.table.text(result);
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
        let fact = item
            .and_then(|item| self.hir.items[item].decl)
            .map(|decl| DefId {
                file: self.file,
                decl,
            });
        if let Some(def) = fact {
            let constant = initializer && constant_value(self.hir, body, body.root).is_some();
            let mut gates = IdVec::new();
            let no = gates.push(Gate::False);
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
            self.facts.push(FnLocalFacts {
                key: FnKey::Def(def),
                gates,
                params: body
                    .params
                    .iter()
                    .map(|_| ParamLocal::Data {
                        every: no,
                        some: no,
                    })
                    .collect(),
                reads: check.reads.clone(),
                writes: check.writes.clone(),
                const_reads: check.const_reads.clone(),
                calls: check.calls.clone(),
                w1_pairs: Vec::new(),
                unknown: no,
                spawns: false,
                copies: Vec::new(),
                public: false,
                constant,
                conservative,
            });
        }
        self.diagnostics.append(&mut check.diagnostics);
        check.out.cfg = crate::cfg::build(body, &check.out, &check.table.values);
        self.bodies[id.index()] = Some(check.out);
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
        };
        result.diagnostics.extend(crate::warnings::module(
            self.file, self.hir, self.sigs, &result,
        ));
        result
            .diagnostics
            .sort_by_key(|d| (d.span.start, d.span.end, d.code));
        result
    }
}
fn empty_body(body: &Body, error: TypeId) -> BodyTypes {
    let mut exprs = IdVec::new();
    let mut res = IdVec::new();
    for _ in body.exprs.iter() {
        exprs.push(error);
        res.push(None);
    }
    let mut pats = IdVec::new();
    for _ in body.pats.iter() {
        pats.push(error);
    }
    let mut locals = IdVec::new();
    for _ in body.locals.iter() {
        locals.push(error);
    }
    let mut blocks = IdVec::new();
    let entry = blocks.push(CfgBlock {
        events: Vec::new(),
        succ: Vec::new(),
    });
    BodyTypes {
        exprs,
        pats,
        locals,
        res,
        cfg: Cfg { blocks, entry },
    }
}
fn written_type(hir: &FileHir, id: crate::TypeExprId, table: &mut Table) -> TypeId {
    let ty = match &hir.types[id] {
        crate::TypeExpr::Named { path, args } if args.is_empty() => match hir.names.name(path[0]) {
            "int" => TypeData::Int,
            "float" => TypeData::Float,
            "bool" => TypeData::Bool,
            "string" => TypeData::String,
            "void" => TypeData::Void,
            "never" => TypeData::Never,
            _ => TypeData::Error,
        },
        crate::TypeExpr::Optional(t) => TypeData::Optional(written_type(hir, *t, table)),
        crate::TypeExpr::Array(t) => TypeData::Array(written_type(hir, *t, table)),
        _ => TypeData::Error,
    };
    table.put(ty)
}

struct BodyCheck<'a, 'b> {
    file: FileId,
    hir: &'a FileHir,
    body: &'a Body,
    spans: &'a BodySpans,
    sigs: &'a Signatures,
    globals: &'a FxHashMap<DefId, TypeId>,
    table: &'b mut Table,
    out: BodyTypes,
    diagnostics: Vec<Diagnostic>,
    scopes: Vec<FxHashMap<Symbol, LocalId>>,
    declared: Vec<bool>,
    used: Vec<bool>,
    changed: Vec<bool>,
    result: TypeId,
    written_result: bool,
    item: Option<ItemId>,
    loops: Vec<Option<Symbol>>,
    reads: Vec<(DefId, Span)>,
    writes: Vec<(DefId, Span)>,
    const_reads: Vec<DefId>,
    calls: Vec<(FnKey, Span)>,
    callee: Option<ExprId>,
    assignment: Option<(ExprId, LocalId)>,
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
        table: &'b mut Table,
        result: TypeId,
        written_result: bool,
        item: Option<ItemId>,
    ) -> Self {
        let error = table.put(TypeData::Error);
        let n = body.locals.len();
        Self {
            file,
            hir,
            body,
            spans,
            sigs,
            globals,
            table,
            out: empty_body(body, error),
            diagnostics: Vec::new(),
            scopes: vec![FxHashMap::default()],
            declared: vec![false; n],
            used: vec![false; n],
            changed: vec![false; n],
            result,
            written_result,
            item,
            loops: Vec::new(),
            reads: Vec::new(),
            writes: Vec::new(),
            const_reads: Vec::new(),
            calls: Vec::new(),
            callee: None,
            assignment: None,
        }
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
    fn text(&self, id: ExprId) -> String {
        match &self.body.exprs[id] {
            Expr::Name(s) => self.name(*s).into(),
            Expr::Lit(Lit::Int(s) | Lit::Float(s)) => s.to_string(),
            Expr::Lit(Lit::Bool(v)) => v.to_string(),
            Expr::Member { receiver, name, .. } => {
                format!("{}.{}", self.text(*receiver), self.name(*name))
            }
            _ => "this expression".into(),
        }
    }
    fn event(&mut self, id: ExprId, kind: EventKind) {
        self.out.cfg.blocks[self.out.cfg.entry]
            .events
            .push(Event { expr: id, kind });
    }
    fn value(&mut self, id: ExprId, expected: Option<TypeId>) -> TypeId {
        let ty = self.expr(id, expected);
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
        let span = self.spans.exprs[id];
        let expr = self.body.exprs[id].clone();
        let ty = match expr {
            Expr::Missing => self.table.put(TypeData::Error),
            Expr::Lit(lit) => self.literal(lit, id, expected),
            Expr::Name(name) => self.lookup(name, id),
            Expr::Template(parts) => {
                for part in parts {
                    if let TemplatePart::Value(value) = part {
                        let ty = self.value(value, None);
                        if !matches!(
                            self.table.values[ty],
                            TypeData::Int
                                | TypeData::Float
                                | TypeData::Bool
                                | TypeData::String
                                | TypeData::Error
                                | TypeData::Never
                        ) {
                            self.error(
                                "not-display",
                                self.spans.exprs[value],
                                format!("`{}` has no text.", self.table.text(ty)),
                            );
                        }
                    }
                }
                self.table.put(TypeData::String)
            }
            Expr::Unary(op, value) => {
                let t = self.value(
                    value,
                    expected.filter(|t| {
                        matches!(self.table.values[*t], TypeData::Int | TypeData::Float)
                    }),
                );
                match op {
                    UnOp::Not => {
                        self.bool(value, t);
                        self.table.put(TypeData::Bool)
                    }
                    UnOp::Neg
                        if matches!(
                            self.table.values[t],
                            TypeData::Int | TypeData::Float | TypeData::Error | TypeData::Never
                        ) =>
                    {
                        t
                    }
                    _ => {
                        self.error(
                            if op == UnOp::BitNot {
                                "bit-operator-types"
                            } else {
                                "operator-types"
                            },
                            span,
                            format!(
                                "`{}` takes one whole-number type, `i8` to `u64`, and found `{}`.",
                                if op == UnOp::BitNot { "~" } else { "-" },
                                self.table.text(t)
                            ),
                        );
                        self.table.put(TypeData::Error)
                    }
                }
            }
            Expr::Binary(op, left, right) => self.binary(op, left, right, id, expected),
            Expr::Cond {
                cond,
                then,
                otherwise,
            } => {
                let t = self.value(cond, None);
                self.bool(cond, t);
                let a = self.value(then, expected);
                let b = self.value(otherwise, expected);
                if self.table.fits(b, a) {
                    if !matches!(self.table.values[b], TypeData::Never | TypeData::Error) {
                        self.out.exprs[otherwise] = a;
                    }
                    a
                } else if self.table.fits(a, b) {
                    if !matches!(self.table.values[a], TypeData::Never | TypeData::Error) {
                        self.out.exprs[then] = b;
                    }
                    b
                } else {
                    self.error(
                        "branch-types",
                        span,
                        format!(
                            "The branches give `{}` and `{}`.",
                            self.table.text(a),
                            self.table.text(b)
                        ),
                    );
                    self.table.put(TypeData::Error)
                }
            }
            Expr::Member {
                receiver,
                name,
                optional: false,
            } => self.member(receiver, name, id),
            Expr::Call {
                callee,
                args,
                type_args,
                optional: false,
            } => self.call(callee, args, &type_args, id),
            Expr::Range { from, to, .. } => {
                let int = self.table.put(TypeData::Int);
                self.value(from, Some(int));
                self.value(to, Some(int));
                int
            }
            Expr::Return(value) => {
                let name = self.function_name().to_owned();
                let target = self.table.text(self.result);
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
                                let inferred = self.table.text(t);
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
                    && !self.loops.contains(&Some(label))
                {
                    self.error(
                        "unknown-label",
                        span,
                        format!("Cannot find the loop label `{}`.", self.name(label)),
                    );
                }
                self.table.put(TypeData::Never)
            }
            Expr::Block(stmts) => self.block(&stmts, false),
            _ => {
                if !self
                    .hir
                    .diagnostics
                    .iter()
                    .any(|d| d.span.start <= span.start && span.end <= d.span.end)
                {
                    self.diagnostics.push(unsupported(span, "This construct"));
                }
                self.table.put(TypeData::Error)
            }
        };
        let ty = if matches!(self.table.values[ty], TypeData::Fn { .. }) && self.callee != Some(id)
        {
            if matches!(self.body.exprs[id], Expr::Member { .. }) {
                self.error(
                    "method-without-call",
                    span,
                    "A method is used with a call: write `(...)`.",
                );
            } else {
                self.diagnostics.push(unsupported(span, "A function value"));
            }
            self.table.put(TypeData::Error)
        } else {
            ty
        };
        let result = if matches!(self.table.values[ty], TypeData::Void) {
            ty
        } else if let Some(want) = expected {
            if !self.table.fits(ty, want) {
                if matches!(self.table.values[want], TypeData::Int)
                    && matches!(self.table.values[ty], TypeData::Float)
                    && matches!(self.body.exprs[id], Expr::Binary(BinOp::Div, _, _))
                {
                    self.error("division-gives-float",span,"`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down).");
                } else if matches!(self.table.values[want], TypeData::Int)
                    && matches!(self.table.values[ty], TypeData::Float)
                    && self.assignment.is_some_and(|(value, _)| value == id)
                {
                    self.error("start-as-float", span, "Start it as `0.0`.");
                } else {
                    self.error(
                        "type-mismatch",
                        span,
                        format!(
                            "Expected `{}`, found `{}`.",
                            self.table.text(want),
                            self.table.text(ty)
                        ),
                    );
                }
                self.table.put(TypeData::Error)
            } else if matches!(self.table.values[ty], TypeData::Never | TypeData::Error) {
                ty
            } else {
                want
            }
        } else {
            ty
        };
        self.out.exprs[id] = result;
        result
    }
    fn literal(&mut self, lit: Lit, id: ExprId, expected: Option<TypeId>) -> TypeId {
        let span = self.spans.exprs[id];
        if self.hir.syntax_errors.iter().any(|error| {
            error.start < span.end && span.start < error.end
                || error.start == error.end && span.start <= error.start && error.start < span.end
        }) {
            return self.table.put(TypeData::Error);
        }
        match lit {
            Lit::Bool(_) => self.table.put(TypeData::Bool),
            Lit::Str(_) => self.table.put(TypeData::String),
            Lit::Int(text) => {
                let float =
                    expected.is_some_and(|t| matches!(self.table.values[t], TypeData::Float));
                if float {
                    if whole_literal_float(&text).is_some() {
                        self.table.put(TypeData::Float)
                    } else {
                        self.error(
                            "literal-out-of-range",
                            span,
                            format!("`{text}` is not held exactly by `float`."),
                        );
                        self.table.put(TypeData::Error)
                    }
                } else if integer(&text)
                    .is_none_or(|v| !(-9_007_199_254_740_991..=9_007_199_254_740_991).contains(&v))
                {
                    self.error("literal-out-of-range",span,format!("`{text}` does not fit `int`, whose range is `-9007199254740991..=9007199254740991`."));
                    self.table.put(TypeData::Error)
                } else {
                    self.table.put(TypeData::Int)
                }
            }
            Lit::Float(text) => {
                let value = text.replace('_', "").parse::<f64>();
                if value.is_err() || value.is_ok_and(|v| !v.is_finite()) {
                    self.error(
                        "literal-out-of-range",
                        span,
                        format!("`{text}` does not fit `float`, whose range is finite binary64`."),
                    );
                    self.table.put(TypeData::Error)
                } else {
                    self.table.put(TypeData::Float)
                }
            }
            _ => {
                self.diagnostics.push(unsupported(span, "This literal"));
                self.table.put(TypeData::Error)
            }
        }
    }
    fn lookup(&mut self, name: Symbol, id: ExprId) -> TypeId {
        if let Some(local) = self.scopes.iter().rev().find_map(|s| s.get(&name)).copied() {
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
        match binding {
            Some(Binding::Def(def)) => {
                self.out.res[id] = Some(Res::Def(def));
                let sig = &self.sigs.defs[&def];
                match &sig.kind {
                    DefKind::Fn {
                        params,
                        result,
                        is_async,
                        ..
                    } => {
                        let args = params.iter().map(|p| self.table.ty(&p.ty)).collect();
                        let result = self.table.ty(result);
                        self.table.put(TypeData::Fn {
                            params: args,
                            result,
                            is_async: *is_async,
                        })
                    }
                    DefKind::Const(ty) | DefKind::Let(ty) => {
                        self.calls.push((FnKey::Def(def), self.spans.exprs[id]));
                        if matches!(sig.kind, DefKind::Let(_)) {
                            self.reads.push((def, self.spans.exprs[id]));
                        } else {
                            self.const_reads.push(def);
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
            Some(Binding::Module(file)) => {
                self.out.res[id] = Some(Res::Module(file));
                self.table.put(TypeData::Error)
            }
            _ => {
                if let Some((local, _)) = self
                    .body
                    .locals
                    .iter()
                    .find(|(_, local)| local.name == name)
                {
                    let line = self.hir.lines.line(self.spans.locals[local].start) + 1;
                    self.error(
                        "use-before-declaration",
                        self.spans.exprs[id],
                        format!("`{spelling}` is used before its declaration on line `{line}`."),
                    );
                } else {
                    self.error(
                        "unknown-name",
                        self.spans.exprs[id],
                        format!("Cannot find `{spelling}`."),
                    );
                }
                self.table.put(TypeData::Error)
            }
        }
    }
    fn member(&mut self, receiver: ExprId, name: Symbol, id: ExprId) -> TypeId {
        let word = self.name(name).to_owned();
        if let Expr::Name(owner) = self.body.exprs[receiver]
            && self.name(owner) == "Math"
        {
            self.diagnostics
                .push(unsupported(self.spans.exprs[id], "This prelude member"));
            return self.table.put(TypeData::Error);
        }
        let static_type = if let Expr::Name(qual) = self.body.exprs[receiver] {
            match self.name(qual) {
                "int" => Some("int"),
                "float" => Some("float"),
                _ => None,
            }
        } else {
            None
        };
        if let Some(owner) = static_type {
            let primitive = self.table.put(if owner == "int" {
                TypeData::Int
            } else {
                TypeData::Float
            });
            self.out.exprs[receiver] = primitive;
            if (owner == "int" && matches!(word.as_str(), "MAX" | "MIN"))
                || (owner == "float" && matches!(word.as_str(), "NaN" | "Infinity"))
            {
                self.out.res[id] = self.prelude_member(owner, &word).map(Res::Def);
                return primitive;
            }
        }
        let ty = self.value(receiver, None);
        if matches!(self.table.values[ty], TypeData::Error) {
            return ty;
        }
        let owner = match self.table.values[ty] {
            TypeData::Int => "int",
            TypeData::Float => "float",
            TypeData::String => "string",
            TypeData::Bool => "bool",
            _ => "type",
        };
        if (owner == "int" && word == "div") || (owner == "string" && word == "count") {
            self.out.res[id] = self.prelude_member(owner, &word).map(Res::Def);
            let result = self.table.put(TypeData::Int);
            let params = if word == "div" {
                vec![result].into_boxed_slice()
            } else {
                Box::new([])
            };
            return self.table.put(TypeData::Fn {
                params,
                result,
                is_async: false,
            });
        }
        self.error(
            "unknown-member",
            self.spans.exprs[id],
            format!("`{owner}` has no member `{word}`."),
        );
        self.table.put(TypeData::Error)
    }
    fn prelude_member(&self, owner: &str, name: &str) -> Option<DefId> {
        self.sigs.defs.iter().find_map(|(id, sig)| {
            let parent = sig.owner.and_then(|id| self.sigs.defs.get(&id));
            (id.file.is_declaration()
                && sig.name.as_ref() == name
                && parent.is_some_and(|p| p.name.as_ref() == owner))
            .then_some(*id)
        })
    }
    fn call(
        &mut self,
        callee: ExprId,
        args: Vec<Arg>,
        type_args: &[crate::TypeExprId],
        id: ExprId,
    ) -> TypeId {
        let span = self.spans.exprs[id];
        if let Expr::Name(name) = self.body.exprs[callee]
            && matches!(self.name(name), "int" | "float" | "string")
        {
            self.diagnostics.push(unsupported(span, "A conversion"));
            return self.table.put(TypeData::Error);
        }
        let outer_callee = self.callee.replace(callee);
        let ty = self.value(callee, None);
        self.callee = outer_callee;
        if !type_args.is_empty() {
            self.diagnostics
                .push(unsupported(span, "Explicit type arguments"));
        }
        if matches!(self.table.values[ty], TypeData::Error) {
            for a in args {
                self.value(arg_expr(&a), Some(ty));
            }
            return ty;
        }
        let TypeData::Fn { params, result, .. } = self.table.values[ty].clone() else {
            self.error(
                "not-callable",
                self.spans.exprs[callee],
                format!(
                    "`{}` is a `{}` and cannot be called.",
                    self.text(callee),
                    self.table.text(ty)
                ),
            );
            return self.table.put(TypeData::Error);
        };
        let def = match self.out.res[callee] {
            Some(Res::Def(def)) => Some(def),
            _ => None,
        };
        let intrinsic = def.and_then(|def| match &self.sigs.defs[&def].kind {
            DefKind::Fn { intrinsic, .. } => intrinsic.as_deref(),
            _ => None,
        });
        let min = if intrinsic == Some("core.assert") {
            1
        } else {
            params.len()
        };
        if args.len() < min || args.len() > params.len() {
            self.error(
                "argument-count",
                span,
                format!(
                    "This call takes {} arguments, and {} are given.",
                    params.len(),
                    args.len()
                ),
            );
        }
        for (n, arg) in args.iter().enumerate() {
            let value = arg_expr(arg);
            if !matches!(arg, Arg::Value(_)) {
                self.diagnostics
                    .push(unsupported(self.spans.exprs[value], "This argument form"));
            }
            let expected = params
                .get(n)
                .copied()
                .filter(|t| !matches!(self.table.values[*t], TypeData::Param(_)));
            let expected = if intrinsic == Some("core.assert") && n == 1 {
                Some(self.table.put(TypeData::String))
            } else {
                expected
            };
            self.value(value, expected);
        }
        if let Some(def) = def
            && !def.file.is_declaration()
        {
            self.calls.push((FnKey::Def(def), span));
        }
        if intrinsic == Some("int.div")
            && args
                .first()
                .is_some_and(|a| self.literal_int(arg_expr(a)) == Some(0))
        {
            self.error(
                "always-traps",
                span,
                "This always traps with `division by zero`.",
            );
        }
        self.out.res[id] = self.out.res[callee];
        self.event(id, EventKind::Call);
        result
    }
    fn binary(
        &mut self,
        op: BinOp,
        left: ExprId,
        right: ExprId,
        id: ExprId,
        _expected: Option<TypeId>,
    ) -> TypeId {
        if matches!(
            op,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
        ) {
            self.error(
                "bit-operator-types",
                self.spans.exprs[id],
                format!(
                    "`{}` takes one whole-number type, `i8` to `u64`, and found `int`.",
                    op_text(op)
                ),
            );
            return self.table.put(TypeData::Error);
        }
        if op == BinOp::Coalesce {
            self.diagnostics
                .push(unsupported(self.spans.exprs[id], "An optional operator"));
            return self.table.put(TypeData::Error);
        }
        // The surrounding expected type does not reach arithmetic operands (TYP8).
        let (left_ty, right_ty) = if matches!(self.body.exprs[left], Expr::Lit(Lit::Int(_)))
            && !matches!(self.body.exprs[right], Expr::Lit(_))
        {
            let right_ty = self.value(right, None);
            let expected = Some(right_ty)
                .filter(|t| matches!(self.table.values[*t], TypeData::Int | TypeData::Float));
            (self.value(left, expected), right_ty)
        } else {
            let left_ty = self.value(left, None);
            let expected = if matches!(self.body.exprs[right], Expr::Lit(Lit::Int(_))) {
                Some(left_ty)
                    .filter(|t| matches!(self.table.values[*t], TypeData::Int | TypeData::Float))
            } else {
                None
            };
            (left_ty, self.value(right, expected))
        };
        if matches!(self.table.values[left_ty], TypeData::Error)
            || matches!(self.table.values[right_ty], TypeData::Error)
        {
            return self.table.put(TypeData::Error);
        }
        if matches!(op, BinOp::And | BinOp::Or) {
            self.bool(left, left_ty);
            self.bool(right, right_ty);
            return self.table.put(TypeData::Bool);
        }
        if matches!(self.table.values[left_ty], TypeData::Int) {
            let trap = if op == BinOp::Rem && self.literal_int(right) == Some(0) {
                Some("division by zero")
            } else if op == BinOp::Pow && self.literal_int(right).is_some_and(|n| n < 0) {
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
            && matches!(a, TypeData::Bool | TypeData::String)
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
                self.table.text(left_ty),
                self.table.text(right_ty)
            )
        };
        self.error(key, self.spans.exprs[id], message);
        self.table.put(TypeData::Error)
    }
    fn bool(&mut self, id: ExprId, ty: TypeId) {
        if !matches!(
            self.table.values[ty],
            TypeData::Bool | TypeData::Error | TypeData::Never
        ) {
            let text = self.text(id);
            let name = self.table.text(ty);
            let mut d = diag(
                "not-bool",
                self.spans.exprs[id],
                format!("`{text}` is a `{name}`, not a `bool`."),
            );
            if matches!(self.table.values[ty], TypeData::Int | TypeData::Float) {
                d.fixes.push(fix(
                    self.file,
                    "Compare with zero",
                    false,
                    vec![(self.spans.exprs[id], format!("{text} != 0"))],
                ));
            }
            self.diagnostics.push(d);
        }
    }
    fn bind(&mut self, pat: PatId, mut ty: TypeId, mutable: Option<bool>) {
        self.out.pats[pat] = ty;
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
            let previous = self
                .scopes
                .last_mut()
                .expect("a block scope")
                .insert(name, local);
            if let Some(first) = previous {
                let line = self.hir.lines.line(self.spans.locals[first].start) + 1;
                let mut d = diag(
                    "duplicate-name",
                    self.spans.locals[local],
                    format!(
                        "`{}` is declared two times in this scope; the first is on line `{line}`.",
                        self.name(name)
                    ),
                );
                d.labels.push(label(
                    self.file,
                    self.spans.locals[first],
                    "First declaration.",
                ));
                self.diagnostics.push(d);
            }
            self.declared[local.index()] = true;
            self.out.locals[local] = ty;
            let _ = mutable;
        } else if !matches!(self.body.pats[pat], Pat::Wild | Pat::Missing) {
            self.diagnostics
                .push(unsupported(self.spans.pats[pat], "This binding pattern"));
        }
    }
    fn block(&mut self, stmts: &[StmtId], new_scope: bool) -> TypeId {
        if new_scope {
            self.scopes.push(FxHashMap::default());
        }
        let mut leaves = false;
        for &id in stmts {
            if leaves {
                self.error(
                    "unreachable-code",
                    self.spans.stmts[id],
                    "This code is never reached.",
                );
            }
            let next = self.stmt(id);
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
    fn stmt(&mut self, id: StmtId) -> bool {
        match self.body.stmts[id].clone() {
            Stmt::Bind { pat, ty, init, .. } => {
                let expected = ty.map(|t| written_type(self.hir, t, self.table));
                let got = self.value(init, expected);
                self.bind(pat, got, None);
                false
            }
            Stmt::Assign { place, op, value } => {
                let ty = self.value(place, None);
                self.write(place);
                let outer_assignment = self.assignment;
                self.assignment = match self.out.res[place] {
                    Some(Res::Local(local)) if matches!(self.body.locals[local].kind, crate::LocalKind::Let) && self.body.stmts.iter().any(|(_, st)| matches!(st, Stmt::Bind{pat,ty:None,init,..} if matches!(self.body.pats[*pat], Pat::Bind(id) if id == local) && matches!(self.body.exprs[*init], Expr::Lit(Lit::Int(_))))) => Some((value,local)),
                    _ => None,
                };
                if let Some(op) = op {
                    if op == BinOp::Div && matches!(self.table.values[ty], TypeData::Int) {
                        self.error("division-gives-float", self.spans.stmts[id], "`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down).");
                    }
                    let got = self.value(value, Some(ty));
                    if !matches!(self.table.values[got], TypeData::Error) {
                        let a = &self.table.values[ty];
                        if !(matches!(a, TypeData::Int | TypeData::Float)
                            || op == BinOp::Add && matches!(a, TypeData::String))
                        {
                            self.error(
                                "operator-types",
                                self.spans.stmts[id],
                                format!(
                                    "`{}` does not take `{}` and `{}`.",
                                    op_text(op),
                                    self.table.text(ty),
                                    self.table.text(got)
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
                let ty = self.value(place, None);
                if !matches!(
                    self.table.values[ty],
                    TypeData::Int | TypeData::Float | TypeData::Error
                ) {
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
            Stmt::Expr(expr) => {
                let ty = self.expr(expr, None);
                if !matches!(
                    self.body.exprs[expr],
                    Expr::Call { .. }
                        | Expr::Return(_)
                        | Expr::Break(_)
                        | Expr::Continue(_)
                        | Expr::Block(_)
                ) && !matches!(self.table.values[ty], TypeData::Error)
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
                let a = self.block(&then, true);
                let b = otherwise.map(|b| self.block(&b, true));
                matches!(self.table.values[a], TypeData::Never)
                    && b.is_some_and(|b| matches!(self.table.values[b], TypeData::Never))
            }
            Stmt::While { label, cond, body } => {
                self.label_name(label, id);
                let t = self.value(cond, None);
                self.bool(cond, t);
                self.loops.push(label);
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
                if in_place {
                    self.diagnostics
                        .push(unsupported(self.spans.stmts[id], "An in-place loop"));
                }
                if !matches!(self.body.exprs[over], Expr::Range { .. }) {
                    self.diagnostics
                        .push(unsupported(self.spans.exprs[over], "This iteration"));
                }
                let int = self.table.put(TypeData::Int);
                self.value(over, None);
                self.loops.push(label);
                self.scopes.push(FxHashMap::default());
                self.bind(pat, int, None);
                self.block(&body, false);
                self.scopes.pop();
                self.loops.pop();
                false
            }
            Stmt::CfgIf { .. } => {
                self.diagnostics.push(unsupported(
                    self.spans.stmts[id],
                    "A conditional target form",
                ));
                false
            }
        }
    }
    fn label_name(&mut self, label: Option<Symbol>, statement: StmtId) {
        if let Some(label) = label
            && crate::diag::reserved_prefix(self.name(label))
        {
            let start = self.spans.stmts[statement].start;
            let name = self.name(label);
            self.diagnostics.push(crate::diag::reserved_name(
                name,
                Span::new(start, start + name.len() as u32),
            ));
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
        match self.out.res[id] {
            Some(Res::Local(local)) => {
                if !matches!(
                    self.body.locals[local].kind,
                    crate::LocalKind::Let | crate::LocalKind::Param(crate::Written::Mut)
                ) {
                    self.error(
                        "assign-to-read-only",
                        self.spans.exprs[id],
                        format!(
                            "`{}` is read-only.",
                            self.name(self.body.locals[local].name)
                        ),
                    );
                }
                self.changed[local.index()] = true;
                self.event(id, EventKind::Write);
            }
            Some(Res::Def(def)) => {
                if !matches!(self.sigs.defs[&def].kind, DefKind::Let(_)) {
                    self.error(
                        "assign-to-read-only",
                        self.spans.exprs[id],
                        format!("`{}` is read-only.", self.sigs.defs[&def].name),
                    );
                }
                self.writes.push((def, self.spans.exprs[id]));
            }
            _ => self.error(
                "not-a-place",
                self.spans.exprs[id],
                "The left side of `=` is not a place.",
            ),
        }
    }
    fn finish_warnings(&mut self) {
        for (id, local) in self.body.locals.iter() {
            if !self.declared[id.index()]
                || self.name(local.name).starts_with('_')
                || matches!(self.table.values[self.out.locals[id]], TypeData::Error)
            {
                continue;
            }
            let span = self.spans.locals[id];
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
            } else if !self.changed[id.index()] && matches!(local.kind, crate::LocalKind::Let) {
                let mut d = diag(
                    "let-never-changes",
                    span,
                    format!(
                        "`{}` is never changed; write `const`.",
                        self.name(local.name)
                    ),
                );
                if let Some(keyword) = self.spans.local_keywords[id] {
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
        Expr::Lit(lit @ (Lit::Int(_) | Lit::Float(_) | Lit::Bool(_) | Lit::Str(_))) => {
            Some(lit.clone())
        }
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
        Expr::Unary(op, value) => {
            let value = constant_value(hir, body, *value)?;
            match (op, value) {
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

fn integer(text: &str) -> Option<i128> {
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
    fn checked(source: &str) -> (FileHir, Signatures, FileTypes) {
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
        let view = facts.view(&typed.local_facts);
        assert!(view.fns.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(view.constants.len(), 1);
        assert_eq!(view.reach_error.len(), 2);
        assert!(facts.get(FnKey::Test(FileId(10), 99)).unknown);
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
