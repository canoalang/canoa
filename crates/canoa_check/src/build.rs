//! Step 1: the HIR, the summary and the diagnostics of one file, from its tree and its text
//! (architecture, sections 7.1 to 7.3).
//!
//! The diagnostics of step 1 here are the errors that need the syntax: later steps cannot see them.

use canoa_base::{
    CfgExpr, CfgName, Diagnostic, FileId, IdVec, Interner, LineIndex, Platform, Span, Symbol,
};
use canoa_syntax::{NodeId, Parse, SyntaxKind as K};

use crate::PatStep;
use crate::diag::{diag, fix};
use crate::syntax::{El, Syntax};
use crate::{
    Arg, ArrayPart, BinOp, BindingText, Body, BodyId, BodySpans, DeclIndex, DeclKind, DeclSig,
    Expr, ExprId, Field, FieldText, FileHir, FnSig, FnSigText, ImportNames, ImportSig, Item,
    ItemId, ItemKind, Lit, Local, LocalId, LocalKind, Marks, Occurrence, ParamDecl, ParamText, Pat,
    PatId, RecordPart, Role, SourceIndex, Stmt, StmtId, Summary, TemplatePart, TypeExpr,
    TypeExprId, TypeParam, TypeParamText, TypeText, UnOp, Variant, VariantText, Vis, Written,
};

fn unsigned_shift(span: Span, op: &str) -> canoa_base::Diagnostic {
    diag(
        "unsigned-shift",
        span,
        format!(
            "Canoa has no `{op}`. On an unsigned type, `u8` to `u64`, `>>` shifts in zeros: `u32(x) >> n`."
        ),
    )
}

/// The marks of the prelude dialect (`language/prelude-and-std.md`, section 2.2).
const PRELUDE_MARKS: [&str; 6] = [
    "intrinsic",
    "called",
    "stored",
    "view",
    "consuming",
    "property",
];

/// The names that an `impl` of a user file cannot extend: the types and name spaces of the prelude.
const PRELUDE_TYPES: [&str; 13] = [
    "int",
    "float",
    "bool",
    "string",
    "char",
    "void",
    "never",
    "Math",
    "Bytes",
    "TextWriter",
    "Range",
    "Task",
    "Array",
];

fn first_upper(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| {
        format!("{}{}", first.to_ascii_uppercase(), chars.as_str())
    })
}

pub(crate) fn is_prelude_impl_name(name: &str) -> bool {
    PRELUDE_TYPES.contains(&name)
}

pub(crate) fn build(file: FileId, text: &str, parse: &Parse) -> FileHir {
    let mut b = Builder {
        syn: Syntax::new(text, parse),
        file,
        prelude: file.is_declaration(),
        names: Interner::default(),
        items: IdVec::new(),
        raw: Vec::new(),
        item_spans: IdVec::new(),
        bodies: IdVec::new(),
        body_spans: IdVec::new(),
        types: IdVec::new(),
        type_spans: IdVec::new(),
        summary: Summary {
            imports: Vec::new(),
            decls: Vec::new(),
            tests: Vec::new(),
        },
        occurrences: Vec::new(),
        import_sites: Vec::new(),
        diagnostics: Vec::new(),
        top_stmts: Vec::new(),
        module_aliases: Vec::new(),
        cfg: CfgExpr::True,
        regions: Vec::new(),
    };
    b.find_module_aliases(parse.tree.root());
    for node in b.syn.children(parse.tree.root()) {
        b.top(node);
    }
    b.top_level_statements();
    b.occurrences.sort_by_key(|o| (o.span.start, o.span.end));
    let mut hir = FileHir {
        file,
        text: text.into(),
        names: b.names,
        items: b.items,
        raw: b.raw,
        bodies: b.bodies,
        types: b.types,
        summary: b.summary,
        index: SourceIndex {
            imports: b.import_sites,
            items: b.item_spans,
            types: b.type_spans,
            bodies: b.body_spans,
            occurrences: b.occurrences,
            regions: b.regions,
        },
        lines: LineIndex::new(text),
        syntax_errors: parse
            .errors
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error)
            .map(|d| d.span)
            .collect(),
        syntax_diagnostics: parse
            .errors
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error)
            .map(|d| (d.code, d.span))
            .collect(),
        diagnostics: Vec::new(),
    };
    let mut diagnostics = b.diagnostics;
    let dropped = crate::diag::row("dropped-value").0;
    diagnostics.retain(|d| d.code != dropped || !hir.cut_short(d.span));
    hir.diagnostics = diagnostics;
    hir
}

/// One body while it is built: the vectors of `Body` and `BodySpans`.
#[derive(Default)]
struct BodyB {
    parenthesized: canoa_base::FxHashSet<ExprId>,
    self_local: Option<LocalId>,
    fn_name: Option<String>,
    in_impl: bool,
    params: Vec<PatId>,
    exprs: IdVec<ExprId, Expr>,
    expr_spans: IdVec<ExprId, Span>,
    stmts: IdVec<StmtId, Stmt>,
    stmt_spans: IdVec<StmtId, Span>,
    pats: IdVec<PatId, Pat>,
    pat_spans: IdVec<PatId, Span>,
    locals: IdVec<LocalId, Local>,
    local_spans: IdVec<LocalId, Span>,
    local_keywords: IdVec<LocalId, Option<Span>>,
    parens: canoa_base::FxHashMap<ExprId, Span>,
}

impl BodyB {
    fn expr(&mut self, expr: Expr, span: Span) -> ExprId {
        self.expr_spans.push(span);
        self.exprs.push(expr)
    }
    fn stmt(&mut self, stmt: Stmt, span: Span) -> StmtId {
        self.stmt_spans.push(span);
        self.stmts.push(stmt)
    }
    /// A local and the pattern that binds it, both at the span of the name.
    fn bind(&mut self, name: Symbol, kind: LocalKind, span: Span) -> PatId {
        self.local_spans.push(span);
        self.local_keywords.push(None);
        let local = self.locals.push(Local { name, kind });
        self.pat_spans.push(span);
        self.pats.push(Pat::Bind(local))
    }
}

/// A parameter of a function: its pattern, source span, and form.
type ParamPattern = (Option<NodeId>, Span, Written);

struct Builder<'a> {
    syn: Syntax<'a>,
    file: FileId,
    prelude: bool,
    names: Interner,
    items: IdVec<ItemId, Item>,
    raw: Vec<crate::RawText>,
    item_spans: IdVec<ItemId, Span>,
    bodies: IdVec<BodyId, Body>,
    body_spans: IdVec<BodyId, BodySpans>,
    types: IdVec<TypeExprId, TypeExpr>,
    type_spans: IdVec<TypeExprId, Span>,
    summary: Summary,
    occurrences: Vec<Occurrence>,
    import_sites: Vec<crate::ImportSite>,
    diagnostics: Vec<Diagnostic>,
    top_stmts: Vec<NodeId>,
    /// The names `m` of `import * as m`.
    module_aliases: Vec<Symbol>,
    /// The condition of the `#if` branches around the node that is built.
    cfg: CfgExpr,
    regions: Vec<(Span, CfgExpr)>,
}

fn is_type_kind(kind: K) -> bool {
    matches!(
        kind,
        K::PathType
            | K::OptionalType
            | K::ArrayType
            | K::TupleType
            | K::RecordType
            | K::FnType
            | K::ParenType
            | K::UnionType
            | K::IntersectionType
            | K::LiteralType
    )
}

fn is_pattern_kind(kind: K) -> bool {
    matches!(
        kind,
        K::WildcardPattern
            | K::BindPattern
            | K::LiteralPattern
            | K::VariantPattern
            | K::TuplePattern
            | K::RecordPattern
            | K::OrPattern
    )
}

fn comparison(op: BinOp) -> bool {
    matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
}

/// The text between the quotes of a string literal, with its escapes read (`language/grammar.md`, section 2.6).
pub(crate) fn string_value(literal: &str) -> String {
    let inner = literal.strip_prefix('"').unwrap_or(literal);
    unescape(inner.strip_suffix('"').unwrap_or(inner))
}

/// The value of the text of a string literal or a template part. The lexer has reported every bad escape;
/// a bad one gives U+FFFD here.
pub(crate) fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    // A high surrogate of `\uHHHH` that waits for its low half.
    let mut high: Option<u32> = None;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c != '\\' {
            flush(&mut out, &mut high);
            out.push(c);
            continue;
        }
        let Some(e) = rest.chars().next() else {
            break;
        };
        rest = &rest[e.len_utf8()..];
        let unit = match e {
            'n' => '\n' as u32,
            'r' => '\r' as u32,
            't' => '\t' as u32,
            'b' => 0x8,
            'f' => 0xC,
            'v' => 0xB,
            '0' => 0,
            'x' => hex(&mut rest, 2),
            'u' if rest.starts_with('{') => {
                let end = rest.find('}').unwrap_or(rest.len());
                let value = u32::from_str_radix(&rest[1..end], 16).unwrap_or(0xFFFD);
                rest = rest.get(end + 1..).unwrap_or("");
                value
            }
            'u' => hex(&mut rest, 4),
            '\r' => {
                rest = rest.strip_prefix('\n').unwrap_or(rest);
                continue;
            }
            '\n' => continue,
            other => other as u32,
        };
        match unit {
            0xD800..=0xDBFF => {
                flush(&mut out, &mut high);
                high = Some(unit);
            }
            0xDC00..=0xDFFF => match high.take() {
                Some(h) => {
                    let scalar = 0x10000 + ((h - 0xD800) << 10) + (unit - 0xDC00);
                    out.push(char::from_u32(scalar).unwrap_or('\u{FFFD}'));
                }
                None => out.push('\u{FFFD}'),
            },
            _ => {
                flush(&mut out, &mut high);
                out.push(char::from_u32(unit).unwrap_or('\u{FFFD}'));
            }
        }
    }
    flush(&mut out, &mut high);
    out
}

fn flush(out: &mut String, high: &mut Option<u32>) {
    if high.take().is_some() {
        out.push('\u{FFFD}');
    }
}

fn hex(rest: &mut &str, digits: usize) -> u32 {
    let text = rest.get(..digits).unwrap_or("");
    *rest = rest.get(digits..).unwrap_or("");
    u32::from_str_radix(text, 16).unwrap_or(0xFFFD)
}

impl<'a> Builder<'a> {
    // ----- Small readers of the tree -----

    fn span(&self, node: NodeId) -> Span {
        self.syn.span(node)
    }

    fn kind(&self, node: NodeId) -> K {
        self.syn.kind(node)
    }

    /// The first token of `kind` that belongs to the node and to no child. A word reserved for later is read as the
    /// name where a node has no other identifier (grammar 3.4, rule 3).
    fn token(&self, node: NodeId, kind: K) -> Option<u32> {
        let elems = self.syn.elems(node);
        let find = |fits: &dyn Fn(K) -> bool| {
            elems.iter().find_map(|el| match el {
                El::Token(t) if fits(self.syn.tok(*t)) => Some(*t),
                _ => None,
            })
        };
        find(&|found| found == kind).or_else(|| {
            (kind == K::Ident)
                .then(|| find(&|found| (K::ClassKw..=K::WorkerKw).contains(&found)))
                .flatten()
        })
    }

    fn child(&self, node: NodeId, pred: impl Fn(K) -> bool) -> Option<NodeId> {
        self.syn
            .children(node)
            .into_iter()
            .find(|&child| pred(self.kind(child)))
    }

    /// The child node that follows the first token of `kind`.
    fn node_after(&self, node: NodeId, kind: K) -> Option<NodeId> {
        let elems = self.syn.elems(node);
        let at = elems
            .iter()
            .position(|el| matches!(el, El::Token(t) if self.syn.tok(*t) == kind))?;
        elems[at + 1..].iter().find_map(|el| match el {
            El::Node(child) => Some(*child),
            El::Token(_) => None,
        })
    }

    fn sym(&mut self, token: u32) -> Symbol {
        self.names.intern(self.syn.tok_text(token))
    }

    fn occ(&mut self, span: Span, role: Role) {
        self.occurrences.push(Occurrence { span, role });
    }

    /// A diagnostic about `node`, unless the lexer or the parser reported a piece of it.
    fn report(&mut self, node: NodeId, diagnostic: Diagnostic) {
        if !self.syn.broken(node) {
            self.diagnostics.push(diagnostic);
        }
    }

    // ----- Declarations -----

    fn top(&mut self, node: NodeId) {
        match self.kind(node) {
            K::ImportDecl => self.import(node),
            K::ExportFromDecl => self.export_from(node),
            K::FnDecl => {
                self.fn_decl(node, None);
            }
            K::ImplDecl => self.impl_decl(node),
            K::ConstDecl | K::LetDecl => {
                self.binding_decl(node, None);
            }
            K::TypeDecl => self.type_decl(node),
            K::EnumDecl => self.enum_decl(node),
            K::ExternTypeDecl => self.extern_type(node),
            K::TestDecl => self.test_decl(node),
            K::RawBlock => self.raw_block(node),
            K::IfDirective => {
                self.branches(node, Self::top);
            }
            K::Mark => {
                self.marks(node);
            }
            K::ErrorNode | K::TsForm | K::EmptyStmt => {}
            _ => self.top_stmts.push(node),
        }
    }

    fn vis(&mut self, node: NodeId) -> Vis {
        if self.token(node, K::PublicKw).is_some() {
            Vis::Public
        } else if self.token(node, K::ExportKw).is_some() {
            Vis::Export
        } else {
            Vis::Private
        }
    }

    /// Whether a declaration of the prelude carries this mark.
    fn marked(&self, node: NodeId, mark: &str) -> bool {
        self.prelude
            && self.syn.children(node).iter().any(|child| {
                self.kind(*child) == K::Mark
                    && self
                        .token(*child, K::Ident)
                        .is_some_and(|token| self.syn.tok_text(token) == mark)
            })
    }

    /// The marks and attributes of a declaration: the key of `@intrinsic` in a declaration file.
    fn marks(&mut self, node: NodeId) -> Option<Box<str>> {
        let mut key = None;
        let marks: Vec<NodeId> = if self.kind(node) == K::Mark {
            vec![node]
        } else {
            self.syn
                .children(node)
                .into_iter()
                .filter(|&child| self.kind(child) == K::Mark)
                .collect()
        };
        for mark in marks {
            let word = self.token(mark, K::Ident).map(|t| self.syn.tok_text(t));
            if self.prelude && word == Some("intrinsic") {
                key = self
                    .token(mark, K::StringLit)
                    .map(|t| string_value(self.syn.tok_text(t)).into());
            } else if !(self.prelude && word.is_some_and(|w| PRELUDE_MARKS.contains(&w))) {
                let span = self.span(mark);
                let error = diag(
                    "prelude-only-form",
                    span,
                    "Only the prelude text can use this form.",
                );
                self.report(mark, error);
            }
        }
        key
    }

    /// The target attributes before a declaration, in source order (SYN13).
    fn attributes(&self, node: NodeId) -> Vec<crate::RawText> {
        let attribute = |element| {
            let El::Token(token) = element else {
                return None;
            };
            if self.syn.tok(token) != K::AttributeText {
                return None;
            }
            let (tag, text) = self
                .syn
                .tok_text(token)
                .strip_prefix('@')?
                .split_once('(')?;
            let start = self.syn.tok_span(token).start + tag.len() as u32 + 2;
            let text = text.strip_suffix(')')?;
            Some(crate::RawText {
                target: canoa_base::Target::from_word(tag)?,
                text: text.into(),
                span: Span::new(start, start + text.len() as u32),
            })
        };
        self.syn
            .elems(node)
            .into_iter()
            .filter_map(attribute)
            .collect()
    }

    fn push_decl(&mut self, decl: DeclSig) -> DeclIndex {
        let index = DeclIndex(self.summary.decls.len() as u32);
        self.summary.decls.push(decl);
        index
    }

    fn push_item(&mut self, item: Item, span: Span) -> ItemId {
        self.item_spans.push(span);
        self.items.push(item)
    }

    /// The name token of a declaration, with its occurrence.
    fn decl_name(&mut self, node: NodeId) -> (Symbol, Box<str>) {
        // `abstract` and `declare` before the word of the declaration are no names (row `ts-modifier`). A variant
        // has no such word: `abstract(n: int)` and `abstract = 1` are names.
        // The words before `fn` are no names: `server(api) async fn f` (proposal B-06).
        let fn_kw = self
            .token(node, K::FnKw)
            .or_else(|| self.token(node, K::FunctionKw));
        let word = (self.syn.elems(node).into_iter())
            .find(|el| match el {
                El::Token(t) if fn_kw.is_some_and(|fn_kw| *t < fn_kw) => false,
                El::Token(t) => !matches!(self.syn.tok_text(*t), "abstract" | "declare"),
                El::Node(_) => false,
            })
            .filter(|el| {
                matches!(el, El::Token(t) if self.syn.tok_text(*t).starts_with(char::is_alphabetic))
            });
        let after_word = |t: &u32| !matches!(word, Some(El::Token(word)) if *t < word);
        let names = self.syn.elems(node).into_iter().filter_map(|el| match el {
            El::Token(t) if self.syn.tok(t) == K::Ident => Some(t),
            _ => None,
        });
        match names.into_iter().find(after_word).or_else(|| {
            // A function in an `impl` can have a keyword as its name (`grammar.md`, section 3.4, rule 5).
            let fn_kw = self.token(node, K::FnKw)?;
            let next = self.syn.elems(node).into_iter().find_map(|el| match el {
                El::Token(t) if t > fn_kw => Some(t),
                _ => None,
            })?;
            let kind = self.syn.tok(next);
            let keyword = canoa_syntax::KEYWORDS.iter().any(|row| row.1 == kind);
            (keyword && kind != K::Underscore).then_some(next)
        }) {
            Some(t) => {
                let span = self.syn.tok_span(t);
                self.occ(span, Role::Decl);
                (self.sym(t), self.syn.tok_text(t).into())
            }
            None => (self.names.intern(""), "".into()),
        }
    }

    /// `owner`: the `impl` that holds the function, by its entry and its item.
    fn fn_decl(&mut self, node: NodeId, owner: Option<(DeclIndex, ItemId)>) -> ItemId {
        let span = self.span(node);
        let intrinsic = self.marks(node);
        let vis = self.vis(node);
        let (name, name_text) = self.decl_name(node);
        let user = !self.prelude;
        let is_extern = self.token(node, K::ExternKw).is_some();
        if user && is_extern && owner.is_some() {
            self.report(
                node,
                diag(
                    "extern-in-impl",
                    span,
                    "An `extern fn` cannot stand in an `impl`. Declare it at the top level, and call it from a function of the `impl`.",
                ),
            );
        }
        let is_async = self.token(node, K::AsyncKw).is_some();
        let type_params = match self.child(node, |k| k == K::TypeParamList) {
            Some(list) => self.type_params(list),
            None => Vec::new(),
        };
        if user {
            self.check_generic_bounds(&type_params);
        }
        if user && (is_extern || vis == Vis::Public) {
            for bound in type_params.iter().flat_map(|param| &param.bounds) {
                if matches!(self.text(*bound), TypeText::Named { path, .. } if path.len() == 1 && &*path[0] == "Json")
                {
                    self.diagnostics
                        .push(crate::diag::json_constraint_at_boundary(
                            self.type_spans[*bound],
                            &name_text,
                            is_extern,
                        ));
                }
            }
        }
        let list = self.child(node, |k| k == K::ParamList);
        let (receiver, params, texts, patterns) = match list {
            Some(list) => self.params(list, owner.is_some()),
            None => (None, Vec::new(), Vec::new(), Vec::new()),
        };
        if user
            && vis == Vis::Public
            && owner.is_none()
            && let Some(list) = list
        {
            for param in self.syn.children(list) {
                if let Some(pattern) = self.child(param, is_pattern_kind)
                    && self.kind(pattern) != K::BindPattern
                {
                    self.diagnostics.push(diag(
                        "public-pattern-parameter",
                        self.span(pattern),
                        "A public function parameter has one name. Destructure it inside the body.",
                    ));
                }
            }
        }
        let after_params = self
            .syn
            .children(node)
            .into_iter()
            .skip_while(|&c| Some(c) != list);
        let result_node = after_params.skip(1).find(|&c| is_type_kind(self.kind(c)));
        let result = result_node.map(|ty| self.ty(ty));
        let block = self.child(node, |k| k == K::Block);
        if user && block.is_none() && intrinsic.is_none() && !is_extern && !self.error_after(span) {
            let error = diag("missing-body", span, "A function needs a body: `{ ... }`.");
            self.diagnostics.push(error);
        }
        let fn_name = self.names.name(name).to_owned();
        let body = self.body(receiver, &patterns, block, span, owner.is_some(), &fn_name);
        let native = is_extern.then(|| {
            if let Some(list) = list {
                self.extern_parameters(list);
            }
            self.raw_entries(node, "fn", &fn_name)
        });
        let sig_text = FnSigText {
            type_params: type_params.iter().map(|p| self.param_text(p)).collect(),
            receiver,
            params: texts,
            result: result.map(|ty| self.text(ty)),
            is_async,
            marks: if self.marked(node, "property") {
                Marks(1 << 4)
            } else {
                Marks::default()
            },
        };
        let file = (self.child(node, |kind| kind == K::ExternFile))
            .and_then(|file| self.token(file, K::StringLit))
            .map(|token| {
                let path = string_value(self.syn.tok_text(token));
                (Box::<str>::from(path), self.syn.tok_span(token))
            })
            .filter(|_| is_extern);
        if let Some((path, span)) = &file
            && !crate::extern_file_path(path)
        {
            self.diagnostics.push(diag(
                "extern-file-path",
                *span,
                "The path of an `extern fn` starts with `./` or `../` and has no extension: `from \"./file\"`.",
            ));
        }
        let attrs = self.attributes(node);
        // An `extern fn` without a body has the error of its syntax (grammar, section 5.3).
        if let Some(entries) = &native
            && !self.error_after(span)
            && self.child(node, |kind| kind == K::RawBody).is_some()
        {
            for attr in &attrs {
                if entries.iter().all(|entry| entry.target != attr.target) {
                    self.diagnostics.push(diag(
                        "attribute-host-form",
                        attr.span,
                        format!(
                            "An attribute needs a generated declaration; `extern fn {fn_name}` uses {} on target `{}`.",
                            if file.is_some() { "a file" } else { "the host form" },
                            attr.target.word()
                        ),
                    ));
                }
            }
        }
        let decl = self.push_decl(DeclSig {
            name: name_text,
            vis,
            cfg: self.cfg.clone(),
            owner: owner.map(|(decl, _)| decl),
            intrinsic,
            kind: match &native {
                Some(entries) => DeclKind::ExternFn {
                    sig: sig_text,
                    // A body with a syntax error says nothing about the targets that need the host form.
                    inline: if self.error_after(span) {
                        canoa_base::Target::ALL.to_vec()
                    } else {
                        entries.iter().map(|entry| entry.target).collect()
                    },
                    file: file.as_ref().map(|(path, _)| path.clone()),
                },
                None => DeclKind::Fn(sig_text),
            },
        });
        let sig = FnSig {
            type_params,
            receiver,
            params,
            result,
            is_async,
            native,
            file,
        };
        self.push_item(
            Item {
                name,
                vis,
                cfg: self.cfg.clone(),
                decl: Some(decl),
                parent: owner.map(|(_, item)| item),
                attrs,
                kind: ItemKind::Fn { sig, body },
            },
            span,
        )
    }

    /// A parameter of an `extern fn` is a name of the native signature (interop, section 3.8, rule 7).
    fn extern_parameters(&mut self, list: NodeId) {
        for param in self.syn.children(list) {
            if self.kind(param) != K::Param {
                continue;
            }
            let Some(pattern) = self.child(param, is_pattern_kind) else {
                continue;
            };
            let name = self.syn_text(pattern);
            if self.kind(pattern) != K::BindPattern {
                let what = if name == "_" { "`_`" } else { "a pattern" };
                self.diagnostics.push(diag(
                    "extern-pattern-parameter",
                    self.span(pattern),
                    format!("A parameter of an `extern fn` is a name, not {what}."),
                ));
            }
            if let Some(dots) = self.token(param, K::Dot3) {
                let ty = self
                    .child(param, is_type_kind)
                    .map_or_else(|| "T[]".into(), |ty| self.syn_text(ty));
                let mut error = diag(
                    "extern-rest-parameter",
                    self.span(param),
                    format!("An `extern fn` has no rest parameter; write `{name}: {ty}`."),
                );
                error.fixes.push(fix(
                    self.file,
                    "Write the array parameter",
                    false,
                    vec![(self.syn.tok_span(dots), "".into())],
                ));
                self.diagnostics.push(error);
            }
        }
    }

    fn raw_block(&mut self, node: NodeId) {
        let Some(entry) = self
            .token(node, K::RawText)
            .and_then(|token| self.raw_entry(token))
        else {
            return;
        };
        // Rust writes a native condition on each item, and nothing reads the items of raw text (CD-interop-43).
        let open = self.cfg.resolve(&|name| match name {
            CfgName::Target(target) => Some(target == entry.target),
            CfgName::Platform(
                Platform::Ios | Platform::Macos | Platform::Linux | Platform::Windows,
            )
            | CfgName::Debug => None,
            CfgName::Platform(_) => Some(false),
        });
        if entry.target == canoa_base::Target::Rust
            && !matches!(open, CfgExpr::True | CfgExpr::False)
        {
            self.diagnostics.push(diag(
                "rust-raw-block-condition",
                self.span(node),
                "A Rust raw block cannot stand under a system or `debug` condition; write `#[cfg(...)]` on its items inside the text.",
            ));
        }
        self.raw.push(entry);
    }

    fn syn_text(&self, node: NodeId) -> String {
        let span = self.span(node);
        self.syn.text[span.start as usize..span.end as usize].to_owned()
    }

    /// The entries of the body of an `extern fn` or an `extern type`: one for each target (interop, section 3.1).
    fn raw_entries(&mut self, node: NodeId, kind: &str, name: &str) -> Box<[crate::RawText]> {
        let mut entries: Vec<crate::RawText> = Vec::new();
        for token in self
            .child(node, |kind| kind == K::RawBody)
            .into_iter()
            .flat_map(|body| self.syn.elems(body))
            .filter_map(|element| match element {
                El::Token(token) if self.syn.tok(token) == K::RawText => Some(token),
                _ => None,
            })
        {
            let Some(entry) = self.raw_entry(token) else {
                continue;
            };
            if entries.iter().any(|first| first.target == entry.target) {
                let tag = entry.target.word();
                self.diagnostics.push(diag(
                    "extern-duplicate-entry",
                    self.syn.tok_span(token),
                    format!("`extern {kind}` `{name}` has two `{tag}` entries."),
                ));
            } else {
                entries.push(entry);
            }
        }
        entries.into()
    }

    /// Preserve the exact bytes inside a native fence without interpreting them.
    fn raw_entry(&self, token: u32) -> Option<crate::RawText> {
        let text = self.syn.tok_text(token);
        let fence = text.find('`')?;
        let target = canoa_base::Target::from_word(text[..fence].trim_end())?;
        let width = text[fence..]
            .bytes()
            .take_while(|&byte| byte == b'`')
            .count();
        let start = fence + width;
        let end = text.len().checked_sub(width)?.max(start);
        let offset = self.syn.tok_span(token).start;
        Some(crate::RawText {
            target,
            text: text.get(start..end)?.into(),
            span: Span::new(offset + start as u32, offset + end as u32),
        })
    }

    /// A parse error starts in `span` or after it on its last line: `fn f(): R => e` is reported by the
    /// parser, and `missing-body` would be a second diagnostic for it.
    fn error_after(&self, span: Span) -> bool {
        let text = self.syn.text;
        let line_end = text[span.end as usize..]
            .find('\n')
            .map_or(text.len(), |i| span.end as usize + i) as u32;
        self.syn
            .parse
            .errors
            .iter()
            .any(|error| error.span.start >= span.start && error.span.start <= line_end)
    }

    /// The fix removes the last `?` of the type at `ty`, which gives the same type (types 4.4).
    fn nested_optional(&self, at: Span, ty: Span, message: &str) -> Diagnostic {
        let mut error = diag("nested-optional", at, message);
        if self.syn.text[..ty.end as usize].ends_with('?') {
            error.fixes.push(fix(
                self.file,
                "Remove one `?`",
                true,
                vec![(Span::new(ty.end - 1, ty.end), String::new())],
            ));
        }
        error
    }

    fn type_params(&mut self, list: NodeId) -> Vec<TypeParam> {
        let mut out = Vec::new();
        let mut names = canoa_base::FxHashMap::default();
        for param in self.syn.children(list) {
            let (name, _) = self.decl_name(param);
            let span = self
                .token(param, K::Ident)
                .map_or(self.span(param), |token| self.syn.tok_span(token));
            if !self.prelude && crate::diag::reserved_prefix(self.names.name(name)) {
                self.report(
                    param,
                    crate::diag::reserved_name(self.names.name(name), span),
                );
            }
            if let Some(first) = names.insert(name, span) {
                let mut error = diag(
                    "duplicate-name",
                    span,
                    format!(
                        "Type parameter `{}` is declared two times.",
                        self.names.name(name)
                    ),
                );
                error.labels.push(crate::diag::label(
                    self.file,
                    first,
                    "First type parameter.",
                ));
                self.report(param, error);
            }
            let bounds = self
                .syn
                .children(param)
                .into_iter()
                .filter(|&c| is_type_kind(self.kind(c)))
                .collect::<Vec<_>>();
            let mut pending: Vec<_> = bounds.into_iter().rev().collect();
            let mut bounds = Vec::new();
            while let Some(bound) = pending.pop() {
                if self.kind(bound) == K::IntersectionType {
                    pending.extend(self.syn.children(bound).into_iter().rev());
                } else {
                    bounds.push(self.ty(bound));
                }
            }
            out.push(TypeParam { name, bounds });
        }
        out
    }

    fn check_generic_bounds(&mut self, type_params: &[TypeParam]) {
        for parameter in type_params {
            for &bound in &parameter.bounds {
                let text = self.text(bound);
                if matches!(text, TypeText::Missing) {
                    continue;
                }
                let name = match &text {
                    TypeText::Named { path, args } if path.len() == 1 && args.is_empty() => {
                        Some(path[0].as_ref())
                    }
                    _ => None,
                };
                match name {
                    Some("Equatable" | "Hashable" | "Comparable" | "Display" | "Json") => {}
                    _ => self.diagnostics.push(diag(
                        "constraint-not-met",
                        self.type_spans[bound],
                        "A user type parameter is constrained by Equatable, Hashable, Comparable, Display or Json.",
                    )),
                }
            }
        }
    }

    fn param_text(&self, param: &TypeParam) -> TypeParamText {
        TypeParamText {
            name: self.names.name(param.name).into(),
            bounds: param.bounds.iter().map(|&b| self.text(b)).collect(),
        }
    }

    /// The parameters of a function: the receiver, the HIR and summary forms, and the patterns for the body.
    fn params(
        &mut self,
        list: NodeId,
        in_impl: bool,
    ) -> (
        Option<Written>,
        Vec<ParamDecl>,
        Vec<ParamText>,
        Vec<ParamPattern>,
    ) {
        let mut receiver = None;
        let mut decls = Vec::new();
        let mut texts = Vec::new();
        let mut patterns = Vec::new();
        for (i, param) in self.syn.children(list).into_iter().enumerate() {
            if self.kind(param) != K::Param {
                continue;
            }
            let written = if self.token(param, K::Amp).is_some() {
                Written::Mut
            } else {
                Written::Plain
            };
            if let Some(t) = self.token(param, K::SelfKw) {
                if in_impl && i == 0 {
                    receiver = Some(written);
                } else {
                    let span = self.syn.tok_span(t);
                    let error = diag(
                        "self-position",
                        span,
                        "`self` stands only as the first parameter of a function of an `impl`.",
                    );
                    self.report(param, error);
                }
                continue;
            }
            let rest = self.token(param, K::Dot3).is_some();
            let optional = self.token(param, K::Question).is_some();
            let default = self.node_after(param, K::Eq);
            let pattern = self.child(param, is_pattern_kind);
            let name_token = pattern
                .filter(|&p| self.kind(p) == K::BindPattern)
                .and_then(|p| self.token(p, K::Ident));
            let name = name_token.map(|t| {
                let span = self.syn.tok_span(t);
                (self.sym(t), span)
            });
            let ty = match self.child(param, is_type_kind) {
                Some(ty) => {
                    let ty = self.ty(ty);
                    if optional {
                        if matches!(self.types[ty], TypeExpr::Optional(_)) {
                            let span = self.type_spans[ty];
                            let message =
                                "An optional parameter cannot have an optional inner type.";
                            self.report(param, self.nested_optional(span, span, message));
                        }
                        let span = self.type_spans[ty];
                        self.type_spans.push(span);
                        self.types.push(TypeExpr::Optional(ty))
                    } else {
                        ty
                    }
                }
                None => {
                    if self.token(param, K::Colon).is_none() {
                        let span = pattern.map_or(self.span(param), |pattern| self.span(pattern));
                        let message = name.map_or_else(
                            || "Write the type of this parameter.".into(),
                            |(symbol, _)| {
                                format!("Write the type of `{}`.", self.names.name(symbol))
                            },
                        );
                        self.report(param, diag("missing-parameter-type", span, message));
                    }
                    let span = self.span(param);
                    self.type_spans.push(span);
                    self.types.push(TypeExpr::Missing)
                }
            };
            texts.push(ParamText {
                name: name.map(|(symbol, _)| self.names.name(symbol).into()),
                ty: self.text(ty),
                written,
                optional,
                has_default: optional || default.is_some(),
                rest,
                marks: Marks(
                    u8::from(self.marked(param, "called"))
                        | u8::from(self.marked(param, "stored")) << 1,
                ),
            });
            let default = default.map(|value| {
                let mut body = BodyB::default();
                let root = self.expr(&mut body, value);
                self.finish(body, root)
            });
            decls.push(ParamDecl {
                name: name.map(|(symbol, _)| symbol),
                ty,
                written,
                default,
                rest,
            });
            patterns.push((pattern, self.span(param), written));
        }
        (receiver, decls, texts, patterns)
    }

    /// Whether the file has a type of this name, which then hides the prelude name (types 3.3).
    fn declares_type(&self, name: &str) -> bool {
        self.syn
            .children(self.syn.parse.tree.root())
            .into_iter()
            .any(|item| {
                matches!(self.kind(item), K::TypeDecl | K::EnumDecl)
                    && self
                        .token(item, K::Ident)
                        .is_some_and(|token| self.syn.tok_text(token) == name)
            })
    }

    fn impl_decl(&mut self, node: NodeId) {
        let span = self.span(node);
        self.marks(node);
        let has_impl_for = self.syn.parse.errors.iter().any(|d| {
            d.code == canoa_base::Code(1123) && d.span.start >= span.start && d.span.end <= span.end
        });
        let (name, mut name_text) = self.decl_name(node);
        if has_impl_for {
            name_text = "".into();
        }
        let user = !self.prelude;
        if user
            && let Some(t) = self.token(node, K::Ident)
            && (PRELUDE_TYPES.contains(&&*name_text)
                || canoa_base::Fixed::named(&name_text).is_some())
            && !self.declares_type(&name_text)
        {
            let message = format!(
                "`impl` stands in the module that declares `{name_text}`. Write a plain function."
            );
            let at = self.syn.tok_span(t);
            self.diagnostics
                .push(diag("impl-foreign-type", at, message));
        }
        let type_params = match self.child(node, |k| k == K::TypeParamList) {
            Some(list) => self.type_params(list),
            None => Vec::new(),
        };
        let decl = self.push_decl(DeclSig {
            name: name_text,
            vis: Vis::Private,
            cfg: self.cfg.clone(),
            owner: None,
            intrinsic: None,
            kind: DeclKind::Impl {
                type_params: type_params.iter().map(|p| self.param_text(p)).collect(),
            },
        });
        let item = self.push_item(
            Item {
                name,
                vis: Vis::Private,
                cfg: self.cfg.clone(),
                decl: Some(decl),
                parent: None,
                attrs: Vec::new(),
                kind: ItemKind::Impl {
                    type_params,
                    members: Vec::new(),
                },
            },
            span,
        );
        if user {
            if let Some(token) =
                (self.token(node, K::PublicKw)).or_else(|| self.token(node, K::ExportKw))
            {
                self.diagnostics.push(diag(
                    "visibility-in-impl",
                    self.syn.tok_span(token),
                    "An `impl` has the visibility of its type; remove this visibility word.",
                ));
            }
            for member in self.declarations(node) {
                if matches!(self.kind(member), K::FnDecl | K::ConstDecl | K::LetDecl)
                    && let Some(token) = self
                        .token(member, K::PublicKw)
                        .or_else(|| self.token(member, K::ExportKw))
                {
                    self.diagnostics.push(diag("visibility-in-impl", self.syn.tok_span(token), "A function of an `impl` has the visibility of its type; remove this visibility word."));
                }
            }
        }
        let mut members = Vec::new();
        for member in self.syn.children(node) {
            self.impl_member(member, (decl, item), &mut members);
        }
        if let ItemKind::Impl { members: slot, .. } = &mut self.items[item].kind {
            *slot = members;
        }
    }

    fn impl_member(
        &mut self,
        member: NodeId,
        owner: (DeclIndex, ItemId),
        members: &mut Vec<ItemId>,
    ) {
        match self.kind(member) {
            K::FnDecl => members.push(self.fn_decl(member, Some(owner))),
            K::ConstDecl | K::LetDecl => members.extend(self.binding_decl(member, Some(owner))),
            K::IfDirective => {
                self.branches(member, |b, member| b.impl_member(member, owner, members));
            }
            _ => {}
        }
    }

    /// A top-level `const` or `let`, or a constant of an `impl` of a declaration file.
    fn binding_decl(&mut self, node: NodeId, owner: Option<(DeclIndex, ItemId)>) -> Option<ItemId> {
        let span = self.span(node);
        let intrinsic = self.marks(node);
        let vis = self.vis(node);
        let is_let = self.kind(node) == K::LetDecl;
        let pattern = self.child(node, is_pattern_kind)?;
        if self.kind(pattern) != K::BindPattern {
            if vis == Vis::Public {
                self.report(pattern, crate::diag::public_binding(self.span(pattern)));
            } else {
                self.pattern_decl(node, pattern, vis, is_let);
            }
            return None;
        }
        let (name, name_text) = self.decl_name(pattern);
        let ty = self.child(node, is_type_kind).map(|ty| self.ty(ty));
        let init = self.node_after(node, K::Eq);
        if !self.prelude {
            match init {
                None => self.name_without_value(node, self.span(pattern), ty, is_let),
                Some(lambda) if vis != Vis::Private && self.kind(lambda) == K::LambdaExpr => {
                    self.exported_lambda(node, lambda, &name_text)
                }
                _ => {}
            }
        }
        let mut body = BodyB::default();
        let root = if self.prelude
            || init.is_some_and(|n| vis != Vis::Private && self.kind(n) == K::LambdaExpr)
        {
            body.expr(Expr::Missing, span)
        } else {
            init.map(|node| self.expr(&mut body, node))
                .unwrap_or_else(|| body.expr(Expr::Missing, span))
        };
        let literal_type = match &body.exprs[root] {
            Expr::Lit(Lit::Int(_)) => Some("int"),
            Expr::Lit(Lit::Float(_)) => Some("float"),
            Expr::Lit(Lit::Bool(_)) => Some("bool"),
            Expr::Lit(Lit::Str(_)) => Some("string"),
            Expr::Lit(Lit::Char(_)) => Some("char"),
            Expr::Template(parts) if parts.iter().all(|p| matches!(p, TemplatePart::Text(_))) => {
                Some("string")
            }
            _ => None,
        };
        let inferred = literal_type.map(|name| TypeText::Named {
            path: vec![Box::<str>::from(name)].into(),
            args: Box::new([]),
        });
        let runs_no_code = init.is_some_and(|node| self.initializer_runs_no_code(node));
        let literal = vis != Vis::Private && runs_no_code;
        let init = self.finish(body, root);
        self.bodies[init].initializer_runs_no_code = runs_no_code;
        let binding = BindingText {
            ty: ty.map(|ty| self.text(ty)).or(inferred),
            literal,
            path: Vec::new(),
        };
        let decl = self.push_decl(DeclSig {
            name: name_text,
            vis,
            cfg: self.cfg.clone(),
            owner: owner.map(|(decl, _)| decl),
            intrinsic,
            kind: if is_let {
                DeclKind::Let(binding)
            } else {
                DeclKind::Const(binding)
            },
        });
        let kind = if is_let {
            ItemKind::Let { ty, init }
        } else {
            ItemKind::Const { ty, init }
        };
        Some(self.push_item(
            Item {
                name,
                vis,
                cfg: self.cfg.clone(),
                decl: Some(decl),
                parent: owner.map(|(_, item)| item),
                attrs: self.attributes(node),
                kind,
            },
            span,
        ))
    }

    /// A top-level binding with a pattern: one hidden cell for the value, named `[first]` after the first name of
    /// the pattern, then one binding for each name, which reads its part of the cell (CD-execution-62).
    fn pattern_decl(&mut self, node: NodeId, pattern: NodeId, vis: Vis, is_let: bool) {
        let span = self.span(node);
        let ty = self.child(node, is_type_kind).map(|ty| self.ty(ty));
        let text = ty.map(|ty| self.text(ty));
        let mut body = BodyB::default();
        let init = self.node_after(node, K::Eq);
        if init.is_none() {
            self.pattern_without_value(node, pattern);
        }
        let root = init
            .map(|init| self.expr(&mut body, init))
            .unwrap_or_else(|| body.expr(Expr::Missing, span));
        let kind = if is_let {
            LocalKind::Let
        } else {
            LocalKind::Const
        };
        let pat = self.local_pattern(&mut body, pattern, kind, None);
        let mut names = Vec::new();
        let mut pending = vec![(pat, Vec::new())];
        while let Some((pat, path)) = pending.pop() {
            let step = |step| path.iter().cloned().chain([step]).collect();
            match &body.pats[pat] {
                Pat::Bind(local) => {
                    names.push((body.locals[*local].name, body.local_spans[*local], path));
                }
                Pat::Tuple(parts) => pending.extend(
                    parts
                        .iter()
                        .enumerate()
                        .map(|(index, part)| (*part, step(PatStep::Index(index as u32))))
                        .rev(),
                ),
                Pat::Record(fields) => pending.extend(
                    fields
                        .iter()
                        .map(|(name, part)| {
                            (*part, step(PatStep::Field(self.names.name(*name).into())))
                        })
                        .rev(),
                ),
                _ => {}
            }
        }
        let first = names
            .first()
            .map_or("", |(name, ..)| self.names.name(*name));
        let cell_name: Box<str> = format!("[{first}]").into();
        let cell = self.names.intern(&cell_name);
        let init = self.finish(body, root);
        self.bodies[init].pattern = Some(pat);
        self.pattern_item(
            (cell, cell_name),
            (vis, false),
            (ty, text.clone()),
            Vec::new(),
            init,
            span,
        );
        for (name, at, path) in names {
            let mut body = BodyB::default();
            let mut root = body.expr(Expr::Name(cell), at);
            for step in &path {
                let part = match step {
                    PatStep::Index(index) => Expr::Index {
                        receiver: root,
                        index: body.expr(Expr::Lit(Lit::Int(index.to_string().into())), at),
                        optional: false,
                    },
                    PatStep::Field(name) => Expr::Member {
                        receiver: root,
                        name: self.names.intern(name),
                        optional: false,
                    },
                };
                root = body.expr(part, at);
            }
            let init = self.finish(body, root);
            let text_name = self.names.name(name).into();
            self.pattern_item(
                (name, text_name),
                (vis, is_let),
                (None, text.clone()),
                path,
                init,
                at,
            );
        }
    }

    fn pattern_item(
        &mut self,
        (name, text): (Symbol, Box<str>),
        (vis, is_let): (Vis, bool),
        (ty, ty_text): (Option<TypeExprId>, Option<TypeText>),
        path: Vec<PatStep>,
        init: BodyId,
        span: Span,
    ) {
        let binding = BindingText {
            ty: ty_text,
            literal: false,
            path,
        };
        let (kind, item) = if is_let {
            (DeclKind::Let(binding), ItemKind::Let { ty, init })
        } else {
            (DeclKind::Const(binding), ItemKind::Const { ty, init })
        };
        let hidden = crate::diag::pattern_cell(&text);
        let decl = self.push_decl(DeclSig {
            name: text,
            vis: if hidden { Vis::Private } else { vis },
            cfg: self.cfg.clone(),
            owner: None,
            intrinsic: None,
            kind,
        });
        self.push_item(
            Item {
                name,
                vis,
                cfg: self.cfg.clone(),
                decl: Some(decl),
                parent: None,
                attrs: Vec::new(),
                kind: item,
            },
            span,
        );
    }

    /// TYP9's syntax-only predicate. A named value or a record literal may
    /// initialize a lazy cell or call a field default, even if it later folds.
    fn initializer_runs_no_code(&self, root: NodeId) -> bool {
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            match self.kind(node) {
                K::LiteralExpr | K::VariantExpr => {}
                K::TemplateExpr if self.syn.children(node).is_empty() => {}
                K::ParenExpr
                | K::PrefixExpr
                | K::NonNullExpr
                | K::BinaryExpr
                | K::CondExpr
                | K::RangeExpr
                | K::ArrayExpr
                | K::SpreadExpr => {
                    pending.extend(self.syn.children(node));
                }
                K::CallExpr => {
                    let parts = self.syn.children(node);
                    let [callee, args] = parts.as_slice() else {
                        return false;
                    };
                    if self.kind(*callee) != K::VariantExpr
                        || self.kind(*args) != K::ArgList
                        || self.token(node, K::QuestionDot).is_some()
                    {
                        return false;
                    }
                    pending.extend(self.syn.children(*args));
                }
                _ => return false,
            }
        }
        true
    }

    /// `export const f = (x: int) => ...`: the error `exported-lambda`, with the `fn` form when every
    /// parameter has its type.
    fn exported_lambda(&mut self, node: NodeId, lambda: NodeId, name: &str) {
        let span = self.span(node);
        let message = format!(
            "An exported function is written with `fn`: `export fn {name}(...) {{ ... }}`."
        );
        let mut error = diag("exported-lambda", span, message);
        let params = self.child(lambda, |k| k == K::ParamList);
        // The types that the `const` writes stand for those that the lambda leaves out.
        let written = self.child(node, |kind| kind == K::FnType);
        let parts = written.map(|ty| self.syn.children(ty)).unwrap_or_default();
        let written_result = parts.iter().rfind(|&&part| is_type_kind(self.kind(part)));
        let written_params: Vec<_> = parts
            .iter()
            .find(|&&part| self.kind(part) == K::ParamList)
            .map(|&list| self.syn.children(list))
            .unwrap_or_default()
            .into_iter()
            .map(|param| self.child(param, is_type_kind))
            .collect();
        let typed = params.and_then(|list| {
            let params = self.syn.children(list).into_iter().enumerate();
            let params = params.map(|(index, param)| {
                let text = self.syn.slice(self.span(param));
                if self.child(param, is_type_kind).is_some() {
                    return Some(text.to_owned());
                }
                let ty = (*written_params.get(index)?)?;
                Some(format!("{text}: {}", self.syn.slice(self.span(ty))))
            });
            params.collect::<Option<Vec<_>>>()
        });
        let body = self.syn.children(lambda).last().copied();
        if let (Some(params), Some(body)) = (typed, body) {
            let word = if self.token(node, K::PublicKw).is_some() {
                "public"
            } else {
                "export"
            };
            let result = self
                .syn
                .children(lambda)
                .into_iter()
                .find(|&c| is_type_kind(self.kind(c)) && Some(c) != Some(body))
                .or(written_result.copied())
                .map(|ty| format!(": {}", self.syn.slice(self.span(ty))))
                .unwrap_or_default();
            let body_text = self.syn.slice(self.span(body));
            let body_text = if self.kind(body) == K::Block {
                body_text.to_string()
            } else {
                format!("{{ return {body_text} }}")
            };
            let text = format!(
                "{word} {}fn {name}({}){result} {body_text}",
                if self.token(lambda, K::AsyncKw).is_some() {
                    "async "
                } else {
                    ""
                },
                params.join(", ")
            );
            error.fixes.push(fix(
                self.file,
                "Write the `fn` form",
                false,
                vec![(span, text)],
            ));
        }
        self.report(node, error);
    }

    fn record_type_fields(&mut self, record: NodeId, inline: bool) -> Vec<Field> {
        let mut fields = Vec::new();
        let mut seen = canoa_base::FxHashMap::default();
        for field in self.syn.children(record) {
            if self.kind(field) != K::FieldDecl {
                continue;
            }
            let mut tokens = self
                .syn
                .elems(field)
                .into_iter()
                .filter_map(|element| match element {
                    El::Token(token) => Some(token),
                    El::Node(_) => None,
                })
                .peekable();
            let mut token = tokens.next();
            // A word of the row `ts-modifier` before the name is no name.
            while let Some(word) = token
                && matches!(
                    self.syn.tok(word),
                    K::ReadonlyKw | K::PrivateKw | K::ProtectedKw | K::PublicKw | K::StaticKw
                )
                && let Some(&next) = tokens.peek()
                && !matches!(self.syn.tok(next), K::Colon | K::Question)
            {
                token = tokens.next();
            }
            let name = match token {
                Some(token) => {
                    let span = self.syn.tok_span(token);
                    self.occ(span, if inline { Role::Member } else { Role::Decl });
                    let name = self.sym(token);
                    if inline && let Some(first) = seen.insert(name, span) {
                        let mut error = diag(
                            "duplicate-member",
                            span,
                            format!("Field `{}` is declared two times.", self.names.name(name)),
                        );
                        error.labels.push(crate::diag::label(
                            self.file,
                            first,
                            "First declaration",
                        ));
                        self.report(field, error);
                    }
                    name
                }
                None => self.names.intern(""),
            };
            let optional = self.token(field, K::Question).is_some();
            let mut ty = self
                .child(field, is_type_kind)
                .map(|ty| self.ty(ty))
                .unwrap_or_else(|| self.new_type(TypeExpr::Missing, self.span(field)));
            if optional && matches!(self.types[ty], TypeExpr::Optional(_)) {
                let message = "An optional field cannot have an optional inner type.";
                let error = self.nested_optional(self.span(field), self.type_spans[ty], message);
                self.diagnostics.push(error);
                ty = self.new_type(TypeExpr::Missing, self.span(field));
            }
            let default = self.node_after(field, K::Eq).and_then(|value| {
                if inline {
                    self.report(
                        value,
                        diag(
                            "inline-record-default",
                            self.span(value),
                            "An inline record type has no default values. Declare a named record: `type Name = { ... }`.",
                        ),
                    );
                    None
                } else {
                    let mut body = BodyB::default();
                    let root = self.expr(&mut body, value);
                    Some(self.finish(body, root))
                }
            });
            fields.push(Field {
                name,
                ty,
                optional,
                default,
            });
        }
        fields
    }

    fn type_decl(&mut self, node: NodeId) {
        if self.prelude
            && self.child(node, is_type_kind).is_none()
            && let Some(intrinsic) = self.marks(node)
        {
            let (name, name_text) = self.decl_name(node);
            let type_params = self
                .child(node, |kind| kind == K::TypeParamList)
                .map(|list| self.type_params(list))
                .unwrap_or_default();
            let decl = self.push_decl(DeclSig {
                name: name_text,
                vis: Vis::Private,
                cfg: self.cfg.clone(),
                owner: None,
                intrinsic: Some(intrinsic),
                kind: DeclKind::Opaque {
                    type_params: type_params
                        .iter()
                        .map(|param| self.param_text(param))
                        .collect(),
                },
            });
            self.push_item(
                Item {
                    name,
                    vis: Vis::Private,
                    cfg: self.cfg.clone(),
                    decl: Some(decl),
                    parent: None,
                    attrs: self.attributes(node),
                    kind: ItemKind::Opaque,
                },
                self.span(node),
            );
            return;
        }
        let Some(record) = self.child(node, |kind| kind == K::RecordType) else {
            let target = self.child(node, is_type_kind);
            let span = self.span(node);
            let Some(target) = target.filter(|_| !self.prelude) else {
                return self.type_without_target(node, span);
            };
            let vis = self.vis(node);
            let (name, name_text) = self.decl_name(node);
            let type_params = self
                .child(node, |kind| kind == K::TypeParamList)
                .map(|list| self.type_params(list))
                .unwrap_or_default();
            self.check_generic_bounds(&type_params);
            let ty = if self.kind(target) == K::UnionType {
                self.union_type(target, Some((node, &name_text)))
            } else {
                self.ty(target)
            };
            let decl = self.push_decl(DeclSig {
                name: name_text,
                vis,
                cfg: self.cfg.clone(),
                owner: None,
                intrinsic: None,
                kind: DeclKind::Alias {
                    type_params: type_params
                        .iter()
                        .map(|param| self.param_text(param))
                        .collect(),
                    ty: self.text(ty),
                },
            });
            self.push_item(
                Item {
                    name,
                    vis,
                    cfg: self.cfg.clone(),
                    decl: Some(decl),
                    parent: None,
                    attrs: self.attributes(node),
                    kind: ItemKind::Alias { type_params, ty },
                },
                span,
            );
            return;
        };
        let span = self.span(node);
        let vis = self.vis(node);
        let (name, name_text) = self.decl_name(node);
        let type_params = self
            .child(node, |kind| kind == K::TypeParamList)
            .map(|list| self.type_params(list))
            .unwrap_or_default();
        let fields = self.record_type_fields(record, false);
        if !self.prelude && !type_params.is_empty() {
            self.check_generic_bounds(&type_params);
        }
        let texts = fields
            .iter()
            .map(|field| FieldText {
                name: self.names.name(field.name).into(),
                ty: self.text(field.ty),
                optional: field.optional,
                has_default: field.default.is_some(),
            })
            .collect();
        let decl = self.push_decl(DeclSig {
            name: name_text,
            vis,
            cfg: self.cfg.clone(),
            owner: None,
            intrinsic: None,
            kind: DeclKind::Record {
                type_params: type_params
                    .iter()
                    .map(|param| self.param_text(param))
                    .collect(),
                fields: texts,
            },
        });
        self.push_item(
            Item {
                name,
                vis,
                cfg: self.cfg.clone(),
                decl: Some(decl),
                parent: None,
                attrs: self.attributes(node),
                kind: ItemKind::Record {
                    type_params,
                    fields,
                },
            },
            span,
        );
    }

    fn enum_decl(&mut self, node: NodeId) {
        let span = self.span(node);
        let intrinsic = self.marks(node);
        let vis = self.vis(node);
        let (name, name_text) = self.decl_name(node);
        let type_params = self
            .child(node, |kind| kind == K::TypeParamList)
            .map(|list| self.type_params(list))
            .unwrap_or_default();
        if !self.prelude && !type_params.is_empty() {
            self.check_generic_bounds(&type_params);
        }
        let raw = self.child(node, is_type_kind).map(|ty| self.ty(ty));
        let mut variants = Vec::new();
        let mut raw_nodes = Vec::new();
        for variant in self.syn.children(node) {
            if self.kind(variant) != K::Variant {
                continue;
            }
            let from = self.token(variant, K::FromKw).is_some();
            let (name, _) = self.decl_name(variant);
            let mut fields = Vec::new();
            for field in self.syn.children(variant) {
                if self.kind(field) != K::PayloadField {
                    continue;
                }
                // Payload labels may be keyword tokens, as for record fields.
                let token = self
                    .syn
                    .elems(field)
                    .into_iter()
                    .find_map(|element| match element {
                        El::Token(token) => Some(token),
                        El::Node(_) => None,
                    });
                let name = match token {
                    Some(token) => {
                        self.occ(self.syn.tok_span(token), Role::Decl);
                        self.sym(token)
                    }
                    None => self.names.intern(""),
                };
                if self.names.name(name) == "kind" {
                    let error = diag(
                        "payload-field-kind",
                        self.span(node),
                        "A payload field cannot be named `kind`: the JSON form and the TypeScript form of an enum use `kind` for the variant.",
                    );
                    self.report(node, error);
                }
                let ty = self
                    .child(field, is_type_kind)
                    .map(|ty| self.ty(ty))
                    .unwrap_or_else(|| self.new_type(TypeExpr::Missing, self.span(field)));
                fields.push(Field {
                    name,
                    ty,
                    optional: false,
                    default: None,
                });
            }
            raw_nodes.push((variant, self.token(variant, K::Eq).is_some()));
            let raw = self.node_after(variant, K::Eq).and_then(|value| {
                let mut body = BodyB::default();
                let root = self.expr(&mut body, value);
                match &body.exprs[root] {
                    Expr::Lit(literal) => Some(literal.clone()),
                    Expr::Template(parts)
                        if parts
                            .iter()
                            .all(|part| matches!(part, TemplatePart::Text(_))) =>
                    {
                        Some(Lit::Str(
                            parts
                                .iter()
                                .map(|part| {
                                    let TemplatePart::Text(text) = part else {
                                        unreachable!()
                                    };
                                    text.as_ref()
                                })
                                .collect::<String>()
                                .into(),
                        ))
                    }
                    _ => None,
                }
            });
            variants.push(Variant {
                name,
                from,
                fields,
                raw,
            });
        }
        let has_raw = raw.is_some() || raw_nodes.iter().any(|(_, written)| *written);
        if has_raw {
            let raw_name = raw.and_then(|ty| match self.text(ty) {
                TypeText::Named { path, args }
                    if path.len() == 1
                        && args.is_empty()
                        && matches!(path[0].as_ref(), "string" | "int") =>
                {
                    Some(path[0].clone())
                }
                _ => None,
            });
            if raw_name.is_none() {
                let inferred = variants.first().and_then(|variant| match variant.raw {
                    Some(Lit::Str(_)) => Some("string"),
                    Some(Lit::Int(_)) => Some("int"),
                    _ => None,
                });
                let message = crate::ts_rows::templates("ts-enum-raw")
                    .remove(usize::from(inferred == Some("int")))
                    .replace("<Name>", &name_text);
                let mut diagnostic = diag("raw-value-enum", span, message);
                if raw.is_none()
                    && type_params.is_empty()
                    && let Some(inferred) = inferred
                    && variants.iter().all(|variant| {
                        variant.fields.is_empty()
                            && matches!(
                                (&variant.raw, inferred),
                                (Some(Lit::Str(_)), "string") | (Some(Lit::Int(_)), "int")
                            )
                    })
                    && variants
                        .iter()
                        .filter_map(|variant| match &variant.raw {
                            Some(Lit::Str(value)) => Some(value.to_string()),
                            Some(Lit::Int(value)) => crate::check::integer(value)
                                .filter(|value| {
                                    (-9_007_199_254_740_991..=9_007_199_254_740_991).contains(value)
                                })
                                .map(|value| value.to_string()),
                            _ => None,
                        })
                        .collect::<canoa_base::FxHashSet<_>>()
                        .len()
                        == variants.len()
                    && let Some(token) = self.token(node, K::Ident)
                {
                    let at = self.syn.tok_span(token).end;
                    diagnostic.fixes.push(fix(
                        self.file,
                        "Write the raw type",
                        true,
                        vec![(Span::new(at, at), format!(": {inferred}"))],
                    ));
                }
                self.report(node, diagnostic);
            }
            if !type_params.is_empty() {
                self.report(
                    node,
                    diag(
                        "raw-value-enum",
                        span,
                        "A raw-value enum has no type parameters.",
                    ),
                );
            }
            let mut values = canoa_base::FxHashSet::default();
            for (variant, (syntax, _)) in variants.iter().zip(&raw_nodes) {
                let key = match &variant.raw {
                    Some(Lit::Str(value)) if raw_name.as_deref() == Some("string") => {
                        Some(value.to_string())
                    }
                    Some(Lit::Int(value)) if raw_name.as_deref() == Some("int") => {
                        let value = crate::check::integer(value);
                        if value.is_some_and(|value| {
                            !(-9_007_199_254_740_991..=9_007_199_254_740_991).contains(&value)
                        }) {
                            self.report(
                                *syntax,
                                diag(
                                    "literal-out-of-range",
                                    self.span(*syntax),
                                    "This raw value is outside the range of `int`.",
                                ),
                            );
                            Some(format!("invalid:{value:?}"))
                        } else {
                            value.map(|value| value.to_string())
                        }
                    }
                    _ => None,
                };
                if !variant.fields.is_empty() || (raw_name.is_some() && key.is_none()) {
                    self.report(*syntax, diag("raw-value-enum", self.span(*syntax),
                        "Every variant of a raw-value enum has a literal of its raw type and no payload."));
                } else if let Some(key) = key
                    && !values.insert(key)
                {
                    self.report(
                        *syntax,
                        diag(
                            "raw-value-enum",
                            self.span(*syntax),
                            "Two variants cannot have the same raw value.",
                        ),
                    );
                }
            }
        }
        let texts = variants
            .iter()
            .map(|variant| VariantText {
                name: self.names.name(variant.name).into(),
                from: variant.from,
                fields: variant
                    .fields
                    .iter()
                    .map(|field| FieldText {
                        name: self.names.name(field.name).into(),
                        ty: self.text(field.ty),
                        optional: field.optional,
                        has_default: field.default.is_some(),
                    })
                    .collect(),
                raw: variant.raw.clone(),
            })
            .collect();
        let decl = self.push_decl(DeclSig {
            name: name_text,
            vis,
            cfg: self.cfg.clone(),
            owner: None,
            intrinsic,
            kind: DeclKind::Enum {
                type_params: type_params
                    .iter()
                    .map(|param| self.param_text(param))
                    .collect(),
                raw: raw.map(|ty| self.text(ty)),
                variants: texts,
            },
        });
        self.push_item(
            Item {
                name,
                vis,
                cfg: self.cfg.clone(),
                decl: Some(decl),
                parent: None,
                attrs: self.attributes(node),
                kind: ItemKind::Enum {
                    type_params,
                    raw,
                    variants,
                },
            },
            span,
        );
    }

    /// An `extern type` exists in the configurations of its `#if` branches whose target has an entry
    /// (interop, section 3.10).
    fn extern_type(&mut self, node: NodeId) {
        let span = self.span(node);
        let vis = self.vis(node);
        let (name, name_text) = self.decl_name(node);
        let entries = self.raw_entries(node, "type", &name_text).into_vec();
        let targets = entries
            .iter()
            .map(|entry| CfgExpr::Name(canoa_base::CfgName::Target(entry.target)))
            .reduce(|any, target| CfgExpr::Or(Box::new(any), Box::new(target)));
        let cfg = match targets {
            // A body with no entry of a known target has its own error.
            None => self.cfg.clone(),
            Some(_) if entries.len() == canoa_base::Target::ALL.len() => self.cfg.clone(),
            Some(targets) if self.cfg == CfgExpr::True => targets,
            Some(targets) => CfgExpr::And(Box::new(self.cfg.clone()), Box::new(targets)),
        };
        let decl = self.push_decl(DeclSig {
            name: name_text,
            vis,
            cfg: cfg.clone(),
            owner: None,
            intrinsic: None,
            kind: DeclKind::ExternType {
                entries: entries
                    .iter()
                    .map(|entry| (entry.target, entry.text.clone()))
                    .collect(),
            },
        });
        self.push_item(
            Item {
                name,
                vis,
                cfg,
                decl: Some(decl),
                parent: None,
                attrs: self.attributes(node),
                kind: ItemKind::ExternType { entries },
            },
            span,
        );
    }

    /// `type A` with no `=` is a form of the prelude. The summary keeps the name.
    fn type_without_target(&mut self, node: NodeId, span: Span) {
        let message = "Only the prelude text can use this form.";
        self.report(node, diag("prelude-only-form", span, message));
        let vis = self.vis(node);
        let (name, name_text) = self.decl_name(node);
        let kind = ItemKind::Record {
            type_params: Vec::new(),
            fields: Vec::new(),
        };
        let decl_kind = DeclKind::Record {
            type_params: Vec::new(),
            fields: Vec::new(),
        };
        let decl = self.push_decl(DeclSig {
            name: name_text,
            vis,
            cfg: self.cfg.clone(),
            owner: None,
            intrinsic: None,
            kind: decl_kind,
        });
        self.push_item(
            Item {
                name,
                vis,
                cfg: self.cfg.clone(),
                decl: Some(decl),
                parent: None,
                attrs: Vec::new(),
                kind,
            },
            span,
        );
    }

    fn test_decl(&mut self, node: NodeId) {
        let span = self.span(node);
        let literal = self.token(node, K::StringLit);
        let template = self
            .child(node, |kind| kind == K::TemplateExpr)
            .filter(|template| self.syn.children(*template).is_empty());
        let name = if let Some(literal) = literal {
            string_value(self.syn.tok_text(literal))
        } else if let Some(template) = template {
            self.syn
                .elems(template)
                .into_iter()
                .filter_map(|element| match element {
                    El::Token(token) if self.syn.tok(token) == K::TemplateText => {
                        Some(unescape(self.syn.tok_text(token)))
                    }
                    _ => None,
                })
                .collect::<String>()
        } else {
            String::new()
        };
        if name.is_empty()
            || name.chars().any(|ch| ch <= '\u{1f}' || ch == '\u{7f}')
            || literal.is_none() && template.is_none()
        {
            self.diagnostics.push(diag(
                "test-name",
                span,
                "A test name is a plain, unique string literal.",
            ));
        }
        self.summary.tests.push(name.as_str().into());
        let block = self.child(node, |kind| kind == K::Block);
        let body = self.body(None, &[], block, span, false, "");
        let symbol = self.names.intern(&name);
        self.push_item(
            Item {
                name: symbol,
                vis: Vis::Private,
                cfg: self.cfg.clone(),
                decl: None,
                parent: None,
                attrs: Vec::new(),
                kind: ItemKind::Test {
                    name: name.into(),
                    body,
                },
            },
            span,
        );
    }

    /// An import can follow the uses of its names.
    fn find_module_aliases(&mut self, root: NodeId) {
        for node in self.declarations(root) {
            if self.kind(node) == K::ImportDecl
                && self.token(node, K::Star).is_some()
                && let Some(name) = self.token(node, K::Ident)
            {
                let name = self.sym(name);
                self.module_aliases.push(name);
            }
        }
    }

    /// The path of a qualified name: `m.x` of the module alias `m` is one name.
    fn qualified(&mut self, mut path: Vec<Symbol>) -> Vec<Symbol> {
        if path.len() > 1 && self.module_aliases.contains(&path[0]) {
            let name = format!("{}.{}", self.names.name(path[0]), self.names.name(path[1]));
            path.splice(..2, [self.names.intern(&name)]);
        }
        path
    }

    /// Writes `m.x` as one name where no local hides the module alias `m`.
    fn join_qualified_names(&mut self, body: &mut Body) {
        if self.module_aliases.is_empty() {
            return;
        }
        let aliases: canoa_base::FxHashSet<_> =
            crate::check::lexical_names(body, crate::check::Scopes::new())
                .into_iter()
                .filter(|(_, name, local)| local.is_none() && self.module_aliases.contains(name))
                .map(|(id, ..)| id)
                .collect();
        for index in 0..body.exprs.len() {
            let id = ExprId(index as u32);
            if let Expr::Member {
                receiver,
                name,
                optional: false,
            } = body.exprs[id]
                && aliases.contains(&receiver)
                && let Expr::Name(alias) = body.exprs[receiver]
            {
                body.exprs[id] = Expr::Name(self.qualified(vec![alias, name])[0]);
            }
        }
    }

    fn import(&mut self, node: NodeId) {
        let occurrence_start = self.occurrences.len();
        let spec = self
            .token(node, K::StringLit)
            .map(|t| string_value(self.syn.tok_text(t)))
            .unwrap_or_default();
        let names = if self.token(node, K::LBrace).is_some() {
            ImportNames::Names(self.import_specs(node))
        } else if self.token(node, K::Star).is_some() {
            ImportNames::All(self.alias(node))
        } else if self.token(node, K::Ident).is_some() {
            ImportNames::Default(self.alias(node))
        } else {
            ImportNames::Bare
        };
        if let Some((target, path)) = crate::summary::foreign_specifier(&spec) {
            self.foreign_form(node, target, path, &names);
        }
        self.import_sites.push(crate::ImportSite {
            whole: self.span(node),
            entries: self.import_entries(node),
            specifier: self
                .token(node, K::StringLit)
                .map(|t| self.syn.tok_span(t))
                .unwrap_or(self.span(node)),
            names: self.occurrences[occurrence_start..]
                .iter()
                .filter(|o| o.role == Role::ImportName)
                .map(|o| o.span)
                .collect(),
        });
        self.summary.imports.push(ImportSig {
            spec: spec.into(),
            names,
            cfg: self.cfg.clone(),
        });
    }

    /// `foreign-import-form`: each prefix has its own forms (interop, section 5.1).
    fn foreign_form(
        &mut self,
        node: NodeId,
        target: canoa_base::Target,
        path: &str,
        names: &ImportNames,
    ) {
        use canoa_base::Target;
        let legal = match (target, names) {
            (Target::Ts, ImportNames::Names(_)) => true,
            (Target::Ts, ImportNames::All(_) | ImportNames::Default(_)) => path != "global",
            (Target::Swift, names) => matches!(names, ImportNames::Bare),
            (_, names) => matches!(names, ImportNames::Names(_)),
        };
        if legal {
            return;
        }
        let locals: Vec<_> = names.locals().collect();
        let locals = if locals.is_empty() {
            "name".into()
        } else {
            locals.join(", ")
        };
        let message = match target {
            Target::Ts => format!(
                "A `ts:` import binds names: `import {{ name }} from \"ts:{path}\"`, `import name from \"ts:{path}\"` or `import * as name from \"ts:{path}\"`."
            ),
            Target::Swift => {
                format!("A `swift:` import names a module: `import \"swift:{path}\"`.")
            }
            Target::Kotlin => format!(
                "A `kotlin:` import names its classes and functions: `import {{ {locals} }} from \"kotlin:{path}\"`."
            ),
            Target::Rust => format!(
                "A `rust:` import names its items: `import {{ {locals} }} from \"rust:{path}\"`."
            ),
        };
        let error = diag("foreign-import-form", self.span(node), message);
        self.report(node, error);
    }

    fn export_from(&mut self, node: NodeId) {
        let occurrence_start = self.occurrences.len();
        let spec = self
            .token(node, K::StringLit)
            .map(|t| string_value(self.syn.tok_text(t)))
            .unwrap_or_default();
        let foreign = spec.contains(':') && !spec.starts_with("std:");
        let names = if self.token(node, K::Star).is_some() {
            let alias = self.token(node, K::AsKw).map(|_| self.alias(node));
            ImportNames::ReExportAll(alias)
        } else {
            let names = self.import_specs(node);
            if foreign {
                let name = names.first().map_or("name", |(name, _)| name);
                self.report(
                    node,
                    diag(
                        "foreign-reexport",
                        self.span(node),
                        format!("A foreign name is not re-exported. Import it in each module that uses it: `import {{ {name} }} from \"{spec}\"`."),
                    ),
                );
            }
            ImportNames::ReExport(names.into_iter().map(|(name, _)| name).collect())
        };
        self.import_sites.push(crate::ImportSite {
            whole: self.span(node),
            entries: self.import_entries(node),
            specifier: self
                .token(node, K::StringLit)
                .map(|t| self.syn.tok_span(t))
                .unwrap_or(self.span(node)),
            names: self.occurrences[occurrence_start..]
                .iter()
                .filter(|o| o.role == Role::ImportName)
                .map(|o| o.span)
                .collect(),
        });
        self.summary.imports.push(ImportSig {
            spec: spec.into(),
            names,
            cfg: self.cfg.clone(),
        });
    }

    fn import_entries(&self, node: NodeId) -> Vec<crate::ImportEntrySite> {
        if let (Some(star), Some(alias)) = (self.token(node, K::Star), self.token(node, K::Ident)) {
            let whole = Span::new(self.syn.tok_span(star).start, self.syn.tok_span(alias).end);
            let remove = self.span(node);
            return vec![crate::ImportEntrySite { whole, remove }];
        }
        let entries: Vec<_> = self
            .syn
            .children(node)
            .into_iter()
            .filter(|&entry| self.kind(entry) == K::ImportSpec)
            .map(|entry| self.span(entry))
            .collect();
        entries
            .iter()
            .enumerate()
            .map(|(index, &whole)| {
                let remove = if entries.len() == 1 {
                    self.span(node)
                } else if let Some(next) = entries.get(index + 1) {
                    Span::new(whole.start, next.start)
                } else {
                    Span::new(entries[index - 1].end, whole.end)
                };
                crate::ImportEntrySite { whole, remove }
            })
            .collect()
    }

    /// The names of `{ a, b as c }`, with their occurrences.
    fn import_specs(&mut self, node: NodeId) -> Vec<(Box<str>, Box<str>)> {
        let mut names = Vec::new();
        for spec in self.syn.children(node) {
            let idents: Vec<u32> = self
                .syn
                .elems(spec)
                .into_iter()
                .filter_map(|el| match el {
                    El::Token(t) if self.syn.tok(t) != K::AsKw && self.syn.tok(t) != K::Comma => {
                        Some(t)
                    }
                    _ => None,
                })
                .collect();
            let Some(&first) = idents.first() else {
                continue;
            };
            let span = self.syn.tok_span(first);
            self.occ(span, Role::ImportName);
            let name: Box<str> = self.syn.tok_text(first).into();
            let local = match idents.get(1) {
                Some(&alias) => {
                    let span = self.syn.tok_span(alias);
                    self.occ(span, Role::ImportAlias);
                    self.syn.tok_text(alias).into()
                }
                None => name.clone(),
            };
            names.push((name, local));
        }
        names
    }

    /// The name of `* as m` or of a default import, with its occurrence.
    fn alias(&mut self, node: NodeId) -> Box<str> {
        match self.token(node, K::Ident) {
            Some(t) => {
                let span = self.syn.tok_span(t);
                self.occ(span, Role::ImportAlias);
                self.syn.tok_text(t).into()
            }
            None => "".into(),
        }
    }

    /// `top-level-statement` for each statement at the top level; the first gets the fix that moves them
    /// into `export fn main()` when the module has no `main`.
    fn top_level_statements(&mut self) {
        let stmts = std::mem::take(&mut self.top_stmts);
        let has_main = self
            .summary
            .decls
            .iter()
            .any(|decl| &*decl.name == "main" && decl.owner.is_none());
        let mut moved = false;
        for &stmt in &stmts {
            let span = self.span(stmt);
            let (message, row_fix) = self.statement_row(stmt).unwrap_or_else(|| {
                let move_all = (!moved && !has_main).then(|| self.move_into_main(&stmts));
                moved = true;
                (
                    crate::ts_rows::templates("ts-top-level").remove(0),
                    move_all,
                )
            });
            let mut error = diag("top-level-statement", span, message);
            error.fixes.extend(row_fix);
            self.report(stmt, error);
        }
    }

    /// The fix of `ts-top-level`: every statement goes, in order, into a `main` at the place of the first one.
    fn move_into_main(&self, stmts: &[NodeId]) -> canoa_base::Fix {
        let mut edits = Vec::new();
        let mut lines = String::new();
        for &stmt in stmts {
            let span = self.span(stmt);
            for line in self.syn.slice(span).lines() {
                let indent = if line.trim().is_empty() { "" } else { "  " };
                lines.push_str(&format!("{indent}{line}\n"));
            }
            edits.push((span, String::new()));
        }
        edits[0].1 = format!("export fn main() {{\n{lines}}}");
        let title = "Move the statements into `main`";
        fix(self.file, title, false, edits)
    }

    /// The rows `ts-use-strict` and `ts-test-call`, for a statement at the top level.
    fn statement_row(&self, stmt: NodeId) -> Option<(String, Option<canoa_base::Fix>)> {
        let text = |node: NodeId| self.syn.slice(self.span(node));
        let expr = *self.syn.children(stmt).first()?;
        if matches!(text(expr), "\"use strict\"" | "'use strict'") {
            let remove = crate::ts_rows::remove_line(self.file, self.syn.text, self.span(stmt));
            return Some((
                crate::ts_rows::templates("ts-use-strict").remove(0),
                Some(remove),
            ));
        }
        if self.kind(expr) != K::CallExpr {
            return None;
        }
        let parts = self.syn.children(expr);
        let name = text(*parts.first()?);
        let args = self.syn.children(*parts.last()?);
        let message = |index: usize| crate::ts_rows::templates("ts-test-call").remove(index);
        if matches!(
            name,
            "describe" | "beforeEach" | "afterEach" | "beforeAll" | "afterAll"
        ) {
            return Some((message(1).replace("<name>", name), None));
        }
        let &[title, lambda] = args.as_slice() else {
            return None;
        };
        let block = self.syn.children(lambda).last().copied()?;
        let params = self.child(lambda, |kind| kind == K::ParamList)?;
        if !matches!(name, "test" | "it")
            || self.syn.first_token(title) != Some(K::StringLit)
            || self.kind(lambda) != K::LambdaExpr
            || self.kind(block) != K::Block
            || !self.syn.children(params).is_empty()
        {
            return None;
        }
        let title = format!("\"{}\"", text(title).trim_matches(['"', '\'']));
        let hole = title.trim_matches('"');
        let hole = if hole.chars().count() > 40 {
            "name"
        } else {
            hole
        };
        let write = format!("test {title} {}", text(block));
        let write = fix(
            self.file,
            "Write a `test`",
            true,
            vec![(self.span(stmt), write)],
        );
        Some((message(0).replace("<name>", hole), Some(write)))
    }

    // ----- Types -----

    fn new_type(&mut self, ty: TypeExpr, span: Span) -> TypeExprId {
        self.type_spans.push(span);
        self.types.push(ty)
    }

    /// The rows `ts-nullable`, `ts-literal-union` and `ts-union`; `decl`: the `type` whose right side is the union.
    fn union_type(&mut self, node: NodeId, decl: Option<(NodeId, &str)>) -> TypeExprId {
        let span = self.span(node);
        let members = self.syn.children(node);
        let text = |member: NodeId| self.syn.slice(self.span(member));
        let absent = |member: &NodeId| matches!(text(*member), "null" | "undefined");
        let literal = |member: NodeId| {
            (self.kind(member) == K::LiteralType)
                .then(|| self.syn.first_token(member))
                .flatten()
        };
        let values: Vec<NodeId> = members.iter().copied().filter(|m| !absent(m)).collect();
        let name = decl.map_or("Name", |(_, name)| name);
        let all = |kind: K| members.iter().all(|&member| literal(member) == Some(kind));
        let (message, variants, raw) = match values.as_slice() {
            &[value] if values.len() < members.len() && literal(value).is_none() => {
                let ty = text(value);
                let ty = match self.kind(value) {
                    K::FnType => format!("({ty})?"),
                    K::OptionalType => ty.to_owned(),
                    _ => format!("{ty}?"),
                };
                let error = diag(
                    "union-type",
                    span,
                    crate::ts_rows::templates("ts-nullable")[0].replace("<T>?", &ty),
                );
                let write = fix(self.file, format!("Write `{ty}`"), true, vec![(span, ty)]);
                let mut error = error;
                error.fixes.push(write);
                self.report(node, error);
                return self.new_type(TypeExpr::Missing, span);
            }
            _ if all(K::StringLit) => {
                let variants = members.iter().map(|&member| {
                    let value = text(member).trim_matches(['"', '\'']);
                    let name = value
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .map(first_upper)
                        .collect::<String>();
                    let digit = name.starts_with(|c: char| c.is_ascii_digit());
                    let name = if digit { format!("V{name}") } else { name };
                    Some((name, format!(" = \"{value}\"")))
                });
                let message = format!(
                    "A set of strings is an enum with raw values: `enum {name}: string {{ ... }}`."
                );
                (message, variants.collect::<Option<Vec<_>>>(), ": string")
            }
            _ if all(K::IntLit) => {
                let variants = members.iter().map(|&member| {
                    let value = crate::check::integer(text(member))?;
                    Some((format!("Value{value}"), format!(" = {}", text(member))))
                });
                let message = format!(
                    "A set of numbers is an enum with raw values: `enum {name}: int {{ ... }}`."
                );
                (message, variants.collect(), ": int")
            }
            _ => {
                let variants = members.iter().map(|&member| {
                    if self.kind(member) != K::PathType {
                        return None;
                    }
                    let path = text(member).split('<').next()?;
                    let name = first_upper(path.rsplit('.').next()?.trim());
                    Some((name, format!("(value: {})", text(member))))
                });
                let message =
                    format!("Canoa has no union type. Write an enum: `enum {name} {{ ... }}`.");
                (message, variants.collect(), "")
            }
        };
        let mut error = diag("union-type", span, message);
        if let (Some((decl, name)), Some(variants)) = (decl, variants)
            && self.child(decl, |kind| kind == K::TypeParamList).is_none()
            && let Some(word) = self.token(decl, K::TypeKw)
        {
            let mut names: Vec<_> = variants.iter().map(|(name, _)| name).collect();
            names.sort_unstable();
            names.dedup();
            if names.len() == variants.len() && !names.iter().any(|name| name.is_empty()) {
                let variants: Vec<_> = variants
                    .iter()
                    .map(|(name, rest)| format!("{name}{rest}"))
                    .collect();
                let whole = Span::new(self.syn.tok_span(word).start, span.end);
                let text = format!("enum {name}{raw} {{ {} }}", variants.join(", "));
                error
                    .fixes
                    .push(fix(self.file, "Write an enum", false, vec![(whole, text)]));
            }
        }
        self.report(node, error);
        self.new_type(TypeExpr::Missing, span)
    }

    fn ty(&mut self, node: NodeId) -> TypeExprId {
        let span = self.span(node);
        let user = !self.prelude;
        match self.kind(node) {
            K::ParenType => match self.child(node, is_type_kind) {
                Some(inner) => self.ty(inner),
                None => self.new_type(TypeExpr::Missing, span),
            },
            K::PathType => {
                let idents: Vec<u32> = self
                    .syn
                    .elems(node)
                    .into_iter()
                    .filter_map(|el| match el {
                        El::Token(t) if self.syn.tok(t) == K::Ident => Some(t),
                        _ => None,
                    })
                    .collect();
                let args = self.child(node, |k| k == K::TypeArgList);
                let mut path = Vec::new();
                for t in idents {
                    let at = self.syn.tok_span(t);
                    self.occ(at, Role::Ref);
                    path.push(self.sym(t));
                }
                let path = self.qualified(path);
                if user && path.len() != 1 {
                    let name = self.syn.slice(span);
                    let message = format!("Cannot find the type `{name}`.");
                    self.report(node, diag("unknown-type", span, message));
                    return self.new_type(TypeExpr::Missing, span);
                }
                let args = match args {
                    Some(list) => {
                        let args: Vec<NodeId> = self
                            .syn
                            .children(list)
                            .into_iter()
                            .filter(|&c| is_type_kind(self.kind(c)))
                            .collect();
                        args.into_iter().map(|a| self.ty(a)).collect()
                    }
                    None => Vec::new(),
                };
                self.new_type(TypeExpr::Named { path, args }, span)
            }
            K::RecordType => {
                let fields = self.record_type_fields(node, true);
                self.new_type(TypeExpr::Shape(fields), span)
            }
            K::TupleType => {
                let parts: Vec<_> = self
                    .syn
                    .children(node)
                    .into_iter()
                    .filter(|&child| is_type_kind(self.kind(child)))
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|child| self.ty(child))
                    .collect();
                if !(2..=6).contains(&parts.len()) {
                    self.report(
                        node,
                        diag(
                            "tuple-size",
                            span,
                            "A tuple has two to six elements. Use a record for a larger value.",
                        ),
                    );
                    return self.new_type(TypeExpr::Missing, span);
                }
                self.new_type(TypeExpr::Tuple(parts), span)
            }
            K::OptionalType | K::ArrayType => {
                let inner = match self.child(node, is_type_kind) {
                    Some(inner) => self.ty(inner),
                    None => self.new_type(TypeExpr::Missing, span),
                };
                let ty = if self.kind(node) == K::OptionalType {
                    if self.token(node, K::Question2).is_some()
                        || matches!(self.types[inner], TypeExpr::Optional(_))
                    {
                        let message = "An optional type cannot contain another optional type.";
                        let error = self.nested_optional(span, span, message);
                        self.diagnostics.push(error);
                        return self.new_type(TypeExpr::Missing, span);
                    }
                    TypeExpr::Optional(inner)
                } else {
                    TypeExpr::Array(inner)
                };
                self.new_type(ty, span)
            }
            K::FnType => {
                let list = self.child(node, |k| k == K::ParamList);
                let mut params = Vec::new();
                if let Some(list) = list {
                    for param in self.syn.children(list) {
                        if self.kind(param) != K::Param {
                            continue;
                        }
                        if self.child(param, is_pattern_kind).is_none() {
                            let error = diag(
                                "function-type-names",
                                self.span(param),
                                "A function type names its parameters: `(x: int) => int`.",
                            );
                            self.report(param, error);
                        }
                        params.push(match self.child(param, is_type_kind) {
                            Some(ty) => self.ty(ty),
                            None => self.new_type(TypeExpr::Missing, span),
                        });
                    }
                }
                let result = match self
                    .syn
                    .children(node)
                    .into_iter()
                    .rfind(|&child| is_type_kind(self.kind(child)))
                {
                    Some(result) => self.ty(result),
                    None => self.new_type(TypeExpr::Missing, span),
                };
                let is_async = self.token(node, K::AsyncKw).is_some();
                self.new_type(
                    TypeExpr::Fn {
                        params,
                        result,
                        is_async,
                    },
                    span,
                )
            }
            K::UnionType => self.union_type(node, None),
            // The parser has reported every other type.
            _ => self.new_type(TypeExpr::Missing, span),
        }
    }

    /// The summary form of a type.
    fn text(&self, id: TypeExprId) -> TypeText {
        match &self.types[id] {
            TypeExpr::Named { path, args } => TypeText::Named {
                path: path.iter().map(|&s| self.names.name(s).into()).collect(),
                args: args.iter().map(|&a| self.text(a)).collect(),
            },
            TypeExpr::Shape(fields) => TypeText::Shape(
                fields
                    .iter()
                    .map(|field| FieldText {
                        name: self.names.name(field.name).into(),
                        ty: self.text(field.ty),
                        optional: field.optional,
                        has_default: false,
                    })
                    .collect(),
            ),
            TypeExpr::Optional(inner) => TypeText::Optional(Box::new(self.text(*inner))),
            TypeExpr::Array(inner) => TypeText::Array(Box::new(self.text(*inner))),
            TypeExpr::Tuple(parts) => {
                TypeText::Tuple(parts.iter().map(|part| self.text(*part)).collect())
            }
            TypeExpr::Fn {
                params,
                result,
                is_async,
            } => TypeText::Fn {
                params: params.iter().map(|part| self.text(*part)).collect(),
                result: Box::new(self.text(*result)),
                is_async: *is_async,
            },
            _ => TypeText::Missing,
        }
    }

    // ----- Bodies -----

    fn finish(&mut self, b: BodyB, root: ExprId) -> BodyId {
        self.body_spans.push(BodySpans {
            exprs: b.expr_spans,
            stmts: b.stmt_spans,
            pats: b.pat_spans,
            locals: b.local_spans,
            local_keywords: b.local_keywords,
            parens: b.parens,
        });
        let mut body = Body {
            initializer_runs_no_code: false,
            self_local: b.self_local,
            pattern: None,
            parenthesized: b.parenthesized,
            adapters: Default::default(),
            made: Default::default(),
            params: b.params,
            exprs: b.exprs,
            stmts: b.stmts,
            pats: b.pats,
            locals: b.locals,
            root,
        };
        self.join_qualified_names(&mut body);
        self.bodies.push(body)
    }

    /// The body of a function: its parameters, then its block. With no block, the root is `Missing`.
    fn body(
        &mut self,
        receiver: Option<Written>,
        params: &[ParamPattern],
        block: Option<NodeId>,
        span: Span,
        in_impl: bool,
        fn_name: &str,
    ) -> BodyId {
        let mut b = BodyB {
            in_impl,
            fn_name: Some(fn_name.to_owned()),
            ..BodyB::default()
        };
        if let Some(written) = receiver {
            let self_sym = self.names.intern("self");
            b.local_spans.push(span);
            b.local_keywords.push(None);
            b.self_local = Some(b.locals.push(Local {
                name: self_sym,
                kind: LocalKind::Param(written),
            }));
        }
        for &(pattern, span, written) in params {
            let pat = if let Some(pattern) = pattern {
                self.local_pattern(&mut b, pattern, LocalKind::Param(written), None)
            } else {
                b.pat_spans.push(span);
                b.pats.push(Pat::Missing)
            };
            b.params.push(pat);
        }
        let root = match block {
            Some(block) => {
                let stmts = self.block(&mut b, block);
                b.expr(Expr::Block(stmts), self.span(block))
            }
            None => b.expr(Expr::Missing, span),
        };
        self.finish(b, root)
    }

    fn block(&mut self, b: &mut BodyB, block: NodeId) -> Vec<StmtId> {
        let mut out = Vec::new();
        for stmt in self.syn.children(block) {
            self.stmt(b, stmt, &mut out);
        }
        out
    }

    /// What the two branches of a `#if` hold. A `#else #if` (an error) holds the second directive.
    fn directive_branches(&self, node: NodeId) -> [Vec<NodeId>; 2] {
        let body = |branch: Option<NodeId>| match branch {
            Some(body) if self.kind(body) == K::DirectiveBody => self.syn.children(body),
            other => other.into_iter().collect(),
        };
        let otherwise = self.node_after(node, K::HashElse);
        let then = self
            .syn
            .children(node)
            .into_iter()
            .find(|&child| self.kind(child) == K::DirectiveBody && Some(child) != otherwise);
        [body(then), body(otherwise)]
    }

    /// The declarations of a module or an `impl`, with those that stand in an `#if` there.
    fn declarations(&self, node: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        let mut pending = self.syn.children(node);
        pending.reverse();
        while let Some(node) = pending.pop() {
            if self.kind(node) == K::IfDirective {
                let [then, otherwise] = self.directive_branches(node);
                pending.extend(then.into_iter().chain(otherwise).rev());
            } else {
                found.push(node);
            }
        }
        found
    }

    /// Builds each node of both branches under the condition of its branch.
    fn branches(&mut self, node: NodeId, mut build: impl FnMut(&mut Self, NodeId)) -> CfgExpr {
        let cond = self.directive_condition(node);
        let outer = self.cfg.clone();
        let branches = self.directive_branches(node);
        // `#if (server)` holds where no build unit is chosen: its `#else` is in no build, and is not read.
        let server = cond == CfgExpr::True
            && self.syn.children(node).first().is_some_and(|&first| {
                let mut name = first;
                while self.kind(name) == K::ParenExpr
                    && let Some(&inner) = self.syn.children(name).first()
                {
                    name = inner;
                }
                self.kind(name) == K::NameExpr
                    && self
                        .token(name, K::Ident)
                        .is_some_and(|t| self.syn.tok_text(t) == "server")
            });
        let [then, otherwise] = branches;
        let branches = [then, if server { Vec::new() } else { otherwise }];
        for (nodes, cond) in branches.into_iter().zip([cond.clone(), cond.negated()]) {
            let (Some(&first), Some(&last)) = (nodes.first(), nodes.last()) else {
                continue;
            };
            self.cfg = match &outer {
                CfgExpr::True => cond,
                outer => CfgExpr::And(Box::new(outer.clone()), Box::new(cond)),
            };
            let span = Span::new(self.span(first).start, self.span(last).end);
            self.regions.push((span, self.cfg.clone()));
            for node in nodes {
                build(self, node);
            }
        }
        self.cfg = outer;
        cond
    }

    /// The condition of a `#if` (interop, section 7.1). A part with an error holds everywhere.
    fn directive_condition(&mut self, node: NodeId) -> CfgExpr {
        match self.syn.children(node).first() {
            Some(&cond) if self.kind(cond) != K::DirectiveBody => self.condition(cond),
            _ => CfgExpr::True,
        }
    }

    fn condition(&mut self, node: NodeId) -> CfgExpr {
        let parts = self.syn.children(node);
        let kind = self.kind(node);
        let mut part = |at: usize| match parts.get(at) {
            Some(&child) => Box::new(self.condition(child)),
            None => Box::new(CfgExpr::True),
        };
        match kind {
            K::ParenExpr => *part(0),
            K::PrefixExpr => CfgExpr::Not(part(0)),
            K::BinaryExpr => {
                let (a, b) = (part(0), part(1));
                if self.token(node, K::Amp2).is_some() {
                    CfgExpr::And(a, b)
                } else {
                    CfgExpr::Or(a, b)
                }
            }
            K::NameExpr => {
                let Some(token) = self.token(node, K::Ident) else {
                    return CfgExpr::True;
                };
                let span = self.syn.tok_span(token);
                let word = self.syn.tok_text(token).to_owned();
                // `server` and `server(name)` (proposal B-06): the build takes the branch of its
                // unit before the checker reads the module. Where no unit is chosen, every body stays.
                if word == "server" {
                    return CfgExpr::True;
                }
                match CfgName::parse(&word) {
                    Some(name) => CfgExpr::Name(name),
                    None => {
                        let names: Vec<_> = CfgName::WORDS
                            .iter()
                            .map(|(word, _)| format!("`{word}`"))
                            .collect();
                        let message = format!(
                            "`{word}` is not a condition name. The names are {}.",
                            names.join(", ")
                        );
                        self.report(node, diag("unknown-condition", span, message));
                        CfgExpr::True
                    }
                }
            }
            _ => CfgExpr::True,
        }
    }

    fn missing_stmt(&mut self, b: &mut BodyB, span: Span, out: &mut Vec<StmtId>) {
        let missing = b.expr(Expr::Missing, span);
        out.push(b.stmt(Stmt::Expr(missing), span));
    }

    fn stmt(&mut self, b: &mut BodyB, node: NodeId, out: &mut Vec<StmtId>) {
        let span = self.span(node);
        let stmt = match self.kind(node) {
            K::ConstDecl | K::LetDecl => self.local_binding(b, node),
            K::AssignStmt => self.assign(b, node),
            K::DiscardStmt => {
                let value = self.expr_child(b, node);
                Stmt::Drop(value)
            }
            K::IncrementStmt => {
                let place = self.expr_child(b, node);
                Stmt::Step {
                    place,
                    up: self.token(node, K::Plus2).is_some(),
                }
            }
            K::ExprStmt => self.expr_stmt(b, node),
            K::IfStmt => self.if_stmt(b, node),
            K::WhileStmt => self.while_stmt(b, node, None),
            K::ForStmt => self.for_stmt(b, node, None),
            K::LabeledStmt => return self.labeled(b, node, out),
            K::EmptyStmt => return,
            K::FnDecl => {
                let at = self
                    .token(node, K::Ident)
                    .map_or(span, |t| self.syn.tok_span(t));
                let error = diag(
                    "local-fn",
                    at,
                    "A `fn` inside a function is not part of Canoa yet. Write a lambda in a `const`, or a private function of the module.",
                );
                self.diagnostics.push(error);
                return self.missing_stmt(b, span, out);
            }
            K::IfDirective => {
                let mut then = Vec::new();
                let mut otherwise = Vec::new();
                let second = self.directive_branches(node)[1].first().copied();
                let mut in_second = false;
                let cond = self.branches(node, |builder, child| {
                    in_second |= Some(child) == second;
                    let body = if in_second { &mut otherwise } else { &mut then };
                    builder.stmt(b, child, body);
                });
                Stmt::CfgIf {
                    cond,
                    then,
                    otherwise,
                }
            }
            // The parser has reported every other statement.
            _ => return self.missing_stmt(b, span, out),
        };
        out.push(b.stmt(stmt, span));
    }

    /// The first child of `node` as an expression; `Missing` when there is none.
    fn expr_child(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        match self.syn.children(node).first() {
            Some(&child) => self.expr(b, child),
            None => b.expr(Expr::Missing, self.span(node)),
        }
    }

    fn name_without_value(&mut self, node: NodeId, at: Span, ty: Option<TypeExprId>, is_let: bool) {
        let word = if is_let { "let" } else { "const" };
        let name = self.syn.slice(at);
        let ty = ty.map_or(String::new(), |ty| {
            format!(": {}", self.syn.slice(self.type_spans[ty]))
        });
        let message = format!("`{name}` needs a value: `{word} {name}{ty} = ...`.");
        self.report(node, diag("binding-without-value", at, message));
    }

    fn pattern_without_value(&mut self, node: NodeId, pattern: NodeId) {
        let message = "This binding needs an initializer after `=`.";
        let error = diag("binding-without-value", self.span(pattern), message);
        self.report(node, error);
    }

    fn local_binding(&mut self, b: &mut BodyB, node: NodeId) -> Stmt {
        let span = self.span(node);
        let mutable = self.kind(node) == K::LetDecl;
        let ty = self.child(node, is_type_kind).map(|ty| self.ty(ty));
        let init_node = self.node_after(node, K::Eq);
        let init = match init_node {
            Some(init) => self.expr(b, init),
            None => b.expr(Expr::Missing, span),
        };
        let pattern = self.child(node, is_pattern_kind);
        if let Some(pattern) = pattern
            && self.kind(pattern) != K::BindPattern
        {
            let keyword = if mutable { K::LetKw } else { K::ConstKw };
            let keyword = self
                .token(node, keyword)
                .map(|token| self.syn.tok_span(token));
            let kind = if mutable {
                LocalKind::Let
            } else {
                LocalKind::Const
            };
            let pat = self.local_pattern(b, pattern, kind, keyword);
            if init_node.is_none() {
                self.pattern_without_value(node, pattern);
            }
            return Stmt::Bind {
                pat,
                mutable,
                ty,
                init,
            };
        }
        let name = pattern
            .filter(|&p| self.kind(p) == K::BindPattern)
            .and_then(|p| self.token(p, K::Ident));
        let pat = match name {
            Some(t) => {
                let at = self.syn.tok_span(t);
                self.occ(at, Role::Decl);
                let symbol = self.sym(t);
                if init_node.is_none() {
                    self.name_without_value(node, at, ty, mutable);
                }
                let kind = if mutable {
                    LocalKind::Let
                } else {
                    LocalKind::Const
                };
                let pat = b.bind(symbol, kind, at);
                if let Pat::Bind(local) = b.pats[pat] {
                    let keyword = if mutable { K::LetKw } else { K::ConstKw };
                    b.local_keywords[local] = self
                        .token(node, keyword)
                        .map(|token| self.syn.tok_span(token));
                }
                pat
            }
            None => {
                b.pat_spans.push(span);
                b.pats.push(Pat::Missing)
            }
        };
        Stmt::Bind {
            pat,
            mutable,
            ty,
            init,
        }
    }

    /// The name of `...rest` in a pattern: the opaque `TsForm` declares it (grammar 9.4).
    fn rest_name(&self, node: NodeId) -> Option<u32> {
        (self.kind(node) == K::TsForm)
            .then(|| self.token(node, K::Ident))
            .flatten()
    }

    fn local_bind(
        &mut self,
        b: &mut BodyB,
        token: u32,
        kind: LocalKind,
        keyword: Option<Span>,
    ) -> PatId {
        let span = self.syn.tok_span(token);
        self.occ(span, Role::Decl);
        let name = self.sym(token);
        let pat = b.bind(name, kind, span);
        if let Pat::Bind(local) = b.pats[pat] {
            b.local_keywords[local] = keyword;
        }
        pat
    }

    fn local_pattern(
        &mut self,
        b: &mut BodyB,
        node: NodeId,
        kind: LocalKind,
        keyword: Option<Span>,
    ) -> PatId {
        let pat = match self.kind(node) {
            K::BindPattern => {
                let Some(token) = self.token(node, K::Ident) else {
                    b.pat_spans.push(self.span(node));
                    return b.pats.push(Pat::Missing);
                };
                return self.local_bind(b, token, kind, keyword);
            }
            K::RecordPattern => {
                let mut fields = Vec::new();
                for field in self.syn.children(node) {
                    if self.kind(field) != K::FieldPattern {
                        if let Some(token) = self.rest_name(field) {
                            let pat = self.local_bind(b, token, kind, keyword);
                            fields.push((self.sym(token), pat));
                        }
                        continue;
                    }
                    let Some(token) =
                        self.syn
                            .elems(field)
                            .into_iter()
                            .find_map(|element| match element {
                                El::Token(token) => Some(token),
                                _ => None,
                            })
                    else {
                        continue;
                    };
                    self.occ(self.syn.tok_span(token), Role::Member);
                    let name = self.sym(token);
                    let value = if let Some(child) = self.child(field, is_pattern_kind) {
                        self.local_pattern(b, child, kind, keyword)
                    } else {
                        self.local_bind(b, token, kind, keyword)
                    };
                    fields.push((name, value));
                }
                Pat::Record(fields)
            }
            K::WildcardPattern => Pat::Wild,
            K::TuplePattern => {
                let mut parts = Vec::new();
                for child in self.syn.children(node) {
                    if let Some(token) = self.rest_name(child) {
                        parts.push(self.local_bind(b, token, kind, keyword));
                    } else if is_pattern_kind(self.kind(child)) {
                        parts.push(self.local_pattern(b, child, kind, keyword));
                    }
                }
                Pat::Tuple(parts)
            }
            _ => {
                self.report(
                    node,
                    diag(
                        "refutable-pattern",
                        self.span(node),
                        "This pattern can fail here. Use `match`.",
                    ),
                );
                Pat::Missing
            }
        };
        b.pat_spans.push(self.span(node));
        b.pats.push(pat)
    }

    fn match_binding(
        &mut self,
        b: &mut BodyB,
        token: u32,
        reuse: Option<&canoa_base::FxHashMap<Symbol, LocalId>>,
    ) -> PatId {
        let at = self.syn.tok_span(token);
        let name = self.sym(token);
        self.occ(at, Role::Decl);
        if let Some(local) = reuse.and_then(|names| names.get(&name)) {
            b.pat_spans.push(at);
            b.pats.push(Pat::Bind(*local))
        } else {
            b.bind(name, LocalKind::Bind, at)
        }
    }

    fn match_pattern(
        &mut self,
        b: &mut BodyB,
        node: NodeId,
        reuse: Option<&canoa_base::FxHashMap<Symbol, LocalId>>,
    ) -> PatId {
        let pat = match self.kind(node) {
            K::BindPattern => {
                if let Some(token) = self.token(node, K::Ident) {
                    return self.match_binding(b, token, reuse);
                }
                Pat::Missing
            }
            K::WildcardPattern => Pat::Wild,
            K::LiteralPattern => {
                let literal = if self.token(node, K::Minus).is_some() {
                    self.token(node, K::IntLit)
                        .map(|token| Lit::Int(format!("-{}", self.syn.tok_text(token)).into()))
                        .or_else(|| {
                            self.token(node, K::FloatLit).map(|token| {
                                Lit::Float(format!("-{}", self.syn.tok_text(token)).into())
                            })
                        })
                } else {
                    self.literal(node)
                };
                literal.map(Pat::Lit).unwrap_or(Pat::Missing)
            }
            K::VariantPattern => {
                let mut path = Vec::new();
                for element in self.syn.elems(node) {
                    if let El::Token(token) = element {
                        if self.syn.tok(token) == K::LParen {
                            break;
                        }
                        if self.syn.tok(token) != K::Dot {
                            path.push(token);
                        }
                    }
                }
                let name = path
                    .pop()
                    .map(|token| {
                        self.occ(self.syn.tok_span(token), Role::Member);
                        self.sym(token)
                    })
                    .unwrap_or_else(|| self.names.intern(""));
                let qualifier = path
                    .into_iter()
                    .enumerate()
                    .map(|(index, token)| {
                        self.occ(
                            self.syn.tok_span(token),
                            if index == 0 { Role::Ref } else { Role::Member },
                        );
                        self.sym(token)
                    })
                    .collect();
                let qualifier = self.qualified(qualifier);
                let fields = self.token(node, K::LParen).map(|_| {
                    self.syn
                        .children(node)
                        .into_iter()
                        .filter(|child| is_pattern_kind(self.kind(*child)))
                        .collect::<Vec<_>>()
                        .into_iter()
                        .map(|child| self.match_pattern(b, child, reuse))
                        .collect()
                });
                Pat::Variant {
                    qualifier,
                    name,
                    fields,
                }
            }
            K::TuplePattern => {
                let mut parts = Vec::new();
                for child in self.syn.children(node) {
                    if let Some(token) = self.rest_name(child) {
                        parts.push(self.match_binding(b, token, reuse));
                    } else if is_pattern_kind(self.kind(child)) {
                        parts.push(self.match_pattern(b, child, reuse));
                    }
                }
                Pat::Tuple(parts)
            }
            K::RecordPattern => {
                let mut fields = Vec::new();
                for field in self.syn.children(node) {
                    if self.kind(field) != K::FieldPattern {
                        if let Some(token) = self.rest_name(field) {
                            fields.push((self.sym(token), self.match_binding(b, token, reuse)));
                        }
                        continue;
                    }
                    let Some(token) =
                        self.syn
                            .elems(field)
                            .into_iter()
                            .find_map(|element| match element {
                                El::Token(token) => Some(token),
                                _ => None,
                            })
                    else {
                        continue;
                    };
                    self.occ(self.syn.tok_span(token), Role::Member);
                    let name = self.sym(token);
                    let value = self
                        .child(field, is_pattern_kind)
                        .map(|child| self.match_pattern(b, child, reuse))
                        .unwrap_or_else(|| self.match_binding(b, token, reuse));
                    fields.push((name, value));
                }
                Pat::Record(fields)
            }
            K::OrPattern => {
                let mut parts = Vec::new();
                let mut names = canoa_base::FxHashMap::default();
                for child in self.syn.children(node) {
                    if !is_pattern_kind(self.kind(child)) {
                        continue;
                    }
                    let part = self.match_pattern(
                        b,
                        child,
                        if parts.is_empty() {
                            reuse
                        } else {
                            Some(&names)
                        },
                    );
                    if parts.is_empty() {
                        let mut pending = vec![part];
                        while let Some(pat) = pending.pop() {
                            match &b.pats[pat] {
                                Pat::Bind(local) => {
                                    names.insert(b.locals[*local].name, *local);
                                }
                                Pat::Tuple(parts) | Pat::Or(parts) => pending.extend(parts),
                                Pat::Record(fields) => {
                                    pending.extend(fields.iter().map(|(_, pat)| pat))
                                }
                                Pat::Variant {
                                    fields: Some(fields),
                                    ..
                                } => pending.extend(fields),
                                _ => {}
                            }
                        }
                    }
                    parts.push(part);
                }
                Pat::Or(parts)
            }
            _ => Pat::Missing,
        };
        b.pat_spans.push(self.span(node));
        b.pats.push(pat)
    }

    fn match_expr(&mut self, b: &mut BodyB, node: NodeId) -> Expr {
        let on = self
            .syn
            .children(node)
            .first()
            .copied()
            .map(|subject| self.expr(b, subject))
            .unwrap_or_else(|| b.expr(Expr::Missing, self.span(node)));
        let mut arms = Vec::new();
        for arm in self.syn.children(node) {
            if self.kind(arm) != K::MatchArm {
                continue;
            }
            let pat = self
                .child(arm, is_pattern_kind)
                .map(|pat| self.match_pattern(b, pat, None))
                .unwrap_or_else(|| {
                    b.pat_spans.push(self.span(arm));
                    b.pats.push(Pat::Missing)
                });
            let guard = self
                .child(arm, |kind| kind == K::MatchGuard)
                .map(|guard| self.expr_child(b, guard));
            let body = self
                .syn
                .children(arm)
                .last()
                .copied()
                .map(|value| self.expr(b, value))
                .unwrap_or_else(|| b.expr(Expr::Missing, self.span(arm)));
            arms.push(crate::Arm { pat, guard, body });
        }
        Expr::Match { on, arms }
    }

    fn assign(&mut self, b: &mut BodyB, node: NodeId) -> Stmt {
        let elems = self.syn.elems(node);
        let op_tokens: Vec<u32> = (elems.iter())
            .filter_map(|el| match el {
                El::Token(t) if self.syn.tok(*t) != K::Semicolon => Some(*t),
                _ => None,
            })
            .collect();
        let op_token = op_tokens.first().copied();
        let children = self.syn.children(node);
        let place = match children.first() {
            Some(&place) => self.expr(b, place),
            None => b.expr(Expr::Missing, self.span(node)),
        };
        let value = match children.get(1) {
            Some(&value) => self.expr(b, value),
            None => b.expr(Expr::Missing, self.span(node)),
        };
        let op = match op_token.map(|t| self.syn.tok(t)) {
            Some(K::Eq) | None => None,
            Some(K::PlusEq) => Some(BinOp::Add),
            Some(K::MinusEq) => Some(BinOp::Sub),
            Some(K::StarEq) => Some(BinOp::Mul),
            Some(K::SlashEq) => Some(BinOp::Div),
            Some(K::PercentEq) => Some(BinOp::Rem),
            Some(K::Star2Eq) => Some(BinOp::Pow),
            Some(K::Question2Eq) => Some(BinOp::Coalesce),
            Some(K::AmpEq) => Some(BinOp::BitAnd),
            Some(K::PipeEq) => Some(BinOp::BitOr),
            Some(K::CaretEq) => Some(BinOp::BitXor),
            Some(K::ShlEq) => Some(BinOp::Shl),
            Some(K::Gt) if op_tokens.len() == 3 => Some(BinOp::Shr),
            Some(K::Gt) if op_tokens.len() == 4 => {
                let span = self.span(node);
                self.diagnostics.push(unsigned_shift(span, ">>>="));
                let missing = b.expr(Expr::Missing, span);
                return Stmt::Expr(missing);
            }
            Some(_) => {
                let missing = b.expr(Expr::Missing, self.span(node));
                return Stmt::Expr(missing);
            }
        };
        Stmt::Assign { place, op, value }
    }

    /// An expression statement. A form that is not a call or an exit is `dropped-value`.
    fn expr_stmt(&mut self, b: &mut BodyB, node: NodeId) -> Stmt {
        let Some(&e) = self.syn.children(node).first() else {
            let missing = b.expr(Expr::Missing, self.span(node));
            return Stmt::Expr(missing);
        };
        let kind = self.kind(e);
        let quiet = matches!(
            kind,
            K::CallExpr
                | K::ReturnExpr
                | K::BreakExpr
                | K::ContinueExpr
                | K::AwaitExpr
                | K::SpawnExpr
                | K::TryExpr
                | K::NewExpr
                | K::MatchExpr
                | K::ErrorNode
                | K::TsForm
        );
        let plus = kind == K::PrefixExpr && self.token(e, K::Plus).is_some();
        if !quiet {
            let mut message = "This line computes a value and drops it.".to_string();
            if matches!(
                self.syn.first_token(e),
                Some(K::Plus | K::Minus | K::LParen | K::LBrack)
            ) {
                message.push_str(" To continue the line above, end that line with the operator.");
            }
            let span = self.span(e);
            let mut error = diag("dropped-value", span, message);
            // The fix of `ts-dropped-value`: the operator goes to the end of the line above.
            let above = self.syn.text[..span.start as usize].trim_end();
            let sign = self.syn.text.as_bytes()[span.start as usize];
            let gap = &self.syn.text[above.len()..span.start as usize];
            let end = above.len() as u32;
            if matches!(sign, b'+' | b'-')
                && gap.contains('\n')
                && b.stmt_spans.iter().any(|(_, span)| span.end == end)
            {
                let rest = self.syn.slice(Span::new(span.start + 1, span.end));
                let rest = span.end - rest.trim_start().len() as u32;
                let sign = char::from(sign);
                error.fixes.push(fix(
                    self.file,
                    format!("Move `{sign}` to the end of the line above"),
                    false,
                    vec![
                        (Span::new(end, end), format!(" {sign}")),
                        (Span::new(span.start, rest), String::new()),
                    ],
                ));
            }
            self.report(e, error);
        }
        let value = if plus {
            self.expr_child(b, e)
        } else {
            self.expr(b, e)
        };
        Stmt::Expr(value)
    }

    fn if_stmt(&mut self, b: &mut BodyB, node: NodeId) -> Stmt {
        let children = self.syn.children(node);
        let cond = match children.iter().find(|&&c| self.kind(c) != K::Block) {
            Some(&c) => self.expr(b, c),
            None => b.expr(Expr::Missing, self.span(node)),
        };
        let then = match children.iter().find(|&&c| self.kind(c) == K::Block) {
            Some(&block) => self.block(b, block),
            None => Vec::new(),
        };
        let otherwise = self.node_after(node, K::ElseKw).map(|other| {
            if self.kind(other) == K::Block {
                self.block(b, other)
            } else {
                let mut out = Vec::new();
                self.stmt(b, other, &mut out);
                out
            }
        });
        Stmt::If {
            cond,
            then,
            otherwise,
        }
    }

    fn while_stmt(&mut self, b: &mut BodyB, node: NodeId, label: Option<Symbol>) -> Stmt {
        let children = self.syn.children(node);
        let cond = match children.iter().find(|&&c| self.kind(c) != K::Block) {
            Some(&c) => self.expr(b, c),
            None => b.expr(Expr::Missing, self.span(node)),
        };
        let body = match children.iter().find(|&&c| self.kind(c) == K::Block) {
            Some(&block) => self.block(b, block),
            None => Vec::new(),
        };
        Stmt::While { label, cond, body }
    }

    fn for_stmt(&mut self, b: &mut BodyB, node: NodeId, label: Option<Symbol>) -> Stmt {
        let span = self.span(node);
        let in_place = self.token(node, K::Amp).is_some() && !self.syn.broken(node);
        if let Some(t) = self
            .token(node, K::LetKw)
            .or_else(|| self.token(node, K::VarKw))
        {
            let at = self.syn.tok_span(t);
            let word = self.syn.tok_text(t);
            let mut error = diag(
                "for-let",
                at,
                format!("A loop variable is a copy of the element and cannot be `{word}`."),
            );
            let pattern_start = self
                .child(node, is_pattern_kind)
                .map_or(at.end, |p| self.span(p).start);
            error.fixes.push(fix(
                self.file,
                "Write `const`",
                false,
                vec![(at, "const".into())],
            ));
            if self
                .child(node, is_pattern_kind)
                .is_some_and(|pattern| self.kind(pattern) == K::BindPattern)
            {
                error.fixes.push(fix(
                    self.file,
                    "Write `&` to change the elements",
                    false,
                    vec![(Span::new(at.start, pattern_start), "&".into())],
                ));
            }
            self.report(node, error);
        }
        let over_node = self
            .node_after(node, K::OfKw)
            .filter(|&over| self.kind(over) != K::Block);
        let over = match over_node {
            Some(over) => self.expr(b, over),
            None => b.expr(Expr::Missing, span),
        };
        // Invalid let/var heads bind writable copies to avoid secondary body errors.
        let repaired = self.token(node, K::LetKw).is_some()
            || self.token(node, K::VarKw).is_some()
            || self.syn.broken(node);
        let pat = match self.child(node, is_pattern_kind) {
            Some(pattern) if self.kind(pattern) == K::BindPattern || !self.syn.broken(node) => self
                .local_pattern(
                    b,
                    pattern,
                    LocalKind::LoopVar {
                        in_place: in_place || repaired,
                    },
                    None,
                ),
            _ => {
                b.pat_spans.push(span);
                b.pats.push(Pat::Missing)
            }
        };
        let body = match self.child(node, |k| k == K::Block) {
            Some(block) => self.block(b, block),
            None => Vec::new(),
        };
        Stmt::For {
            label,
            pat,
            in_place,
            over,
            body,
        }
    }

    fn range(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        let children = self.syn.children(node);
        let from = match children.first() {
            Some(&c) => self.expr(b, c),
            None => b.expr(Expr::Missing, self.span(node)),
        };
        let to = match children.get(1) {
            Some(&c) => self.expr(b, c),
            None => b.expr(Expr::Missing, self.span(node)),
        };
        let closed = self.token(node, K::Dot2Eq).is_some();
        b.expr(Expr::Range { from, to, closed }, self.span(node))
    }

    fn labeled(&mut self, b: &mut BodyB, node: NodeId, out: &mut Vec<StmtId>) {
        let span = self.span(node);
        let label_token = self.token(node, K::Ident);
        let label = label_token.map(|t| {
            let at = self.syn.tok_span(t);
            self.occ(at, Role::Decl);
            self.sym(t)
        });
        // An attribute that stands before the label by mistake is a child too.
        let start = label_token.map_or(span.start, |t| self.syn.tok_span(t).end);
        let children = self.syn.children(node);
        let Some(&inner) = (children.iter()).find(|&&child| self.span(child).start >= start) else {
            return;
        };
        let stmt = match self.kind(inner) {
            K::WhileStmt => self.while_stmt(b, inner, label),
            K::ForStmt => self.for_stmt(b, inner, label),
            _ => {
                let at = label_token.map_or(span, |t| self.syn.tok_span(t));
                let mut error = diag(
                    "label-not-on-loop",
                    at,
                    "A label stands only on `for` or `while`.",
                );
                let remove = Span::new(at.start, self.span(inner).start);
                error.fixes.push(fix(
                    self.file,
                    "Remove the label",
                    false,
                    vec![(remove, String::new())],
                ));
                self.diagnostics.push(error);
                return self.stmt(b, inner, out);
            }
        };
        out.push(b.stmt(stmt, span));
    }

    // ----- Expressions -----

    fn expr(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        let span = self.span(node);
        let expr = match self.kind(node) {
            K::LiteralExpr => match self.literal(node) {
                Some(lit) => Expr::Lit(lit),
                None => return b.expr(Expr::Missing, span),
            },
            K::TemplateExpr => self.template(b, node),
            K::NameExpr => match self.token(node, K::Ident) {
                Some(t) => {
                    self.occ(self.syn.tok_span(t), Role::Ref);
                    Expr::Name(self.sym(t))
                }
                None => Expr::Missing,
            },
            K::ParenExpr => {
                let value = self.expr_child(b, node);
                b.parenthesized.insert(value);
                b.parens.insert(value, self.span(node));
                return value;
            }
            K::PrefixExpr => return self.prefix(b, node),
            K::NonNullExpr => Expr::Force(self.expr_child(b, node)),
            K::BinaryExpr => return self.binary(b, node),
            K::MemberExpr => {
                let optional = self.token(node, K::QuestionDot).is_some();
                let receiver = self.expr_child(b, node);
                let name = self.node_member(node);
                match name {
                    Some(t) => {
                        self.occ(self.syn.tok_span(t), Role::Member);
                        Expr::Member {
                            receiver,
                            name: self.sym(t),
                            optional,
                        }
                    }
                    None => Expr::Missing,
                }
            }
            K::CondExpr => {
                let parts = self.syn.children(node);
                if let [cond, then, otherwise] = parts.as_slice() {
                    let cond = self.expr(b, *cond);
                    let then = self.expr(b, *then);
                    let otherwise = self.expr(b, *otherwise);
                    Expr::Cond {
                        cond,
                        then,
                        otherwise,
                    }
                } else {
                    Expr::Missing
                }
            }
            K::TryExpr => Expr::Try(self.expr_child(b, node)),
            K::AwaitExpr => Expr::Await(self.expr_child(b, node)),
            K::SpawnExpr => Expr::Spawn(self.expr_child(b, node)),
            K::ArrayExpr => Expr::Array(
                self.syn
                    .children(node)
                    .into_iter()
                    .map(|child| {
                        if self.kind(child) == K::SpreadExpr {
                            ArrayPart::Spread(self.expr_child(b, child))
                        } else {
                            ArrayPart::Item(self.expr(b, child))
                        }
                    })
                    .collect(),
            ),
            K::IndexExpr => {
                let parts = self.syn.children(node);
                if let [receiver, index] = parts.as_slice() {
                    Expr::Index {
                        receiver: self.expr(b, *receiver),
                        index: self.expr(b, *index),
                        optional: self.token(node, K::QuestionDot).is_some(),
                    }
                } else {
                    Expr::Missing
                }
            }
            K::CallExpr => return self.call(b, node),
            K::RecordExpr => {
                let mut parts = Vec::new();
                for entry in self.syn.children(node) {
                    if self.kind(entry) == K::SpreadExpr {
                        parts.push(RecordPart::Spread(self.expr_child(b, entry)));
                        continue;
                    }
                    if self.kind(entry) != K::RecordField {
                        continue;
                    }
                    let token =
                        self.syn
                            .elems(entry)
                            .into_iter()
                            .find_map(|element| match element {
                                El::Token(token) => Some(token),
                                El::Node(_) => None,
                            });
                    let Some(token) = token else {
                        continue;
                    };
                    let quoted = self.syn.tok(token) == K::StringLit;
                    let name = if quoted {
                        self.names.intern(&string_value(self.syn.tok_text(token)))
                    } else {
                        self.sym(token)
                    };
                    let at = self.syn.tok_span(token);
                    self.occ(at, Role::Member);
                    let value = if self.token(entry, K::Colon).is_some() {
                        self.expr_child(b, entry)
                    } else {
                        self.occ(at, Role::Ref);
                        b.expr(Expr::Name(name), at)
                    };
                    parts.push(RecordPart::Field {
                        name,
                        value,
                        quoted,
                    });
                }
                Expr::Record(parts)
            }
            K::Block => Expr::Block(self.block(b, node)),
            K::MatchExpr => self.match_expr(b, node),
            K::VariantExpr => {
                if let Some(token) = self.node_member(node) {
                    self.occ(self.syn.tok_span(token), Role::Member);
                    Expr::Variant(self.sym(token))
                } else {
                    Expr::Missing
                }
            }
            K::IsExpr => {
                let value = self
                    .syn
                    .children(node)
                    .first()
                    .copied()
                    .map(|child| self.expr(b, child))
                    .unwrap_or_else(|| b.expr(Expr::Missing, self.span(node)));
                let pattern = self.child(node, is_pattern_kind);
                let variant = pattern
                    .filter(|pattern| self.kind(*pattern) == K::VariantPattern)
                    .and_then(|pattern| {
                        let path: Vec<_> = self
                            .syn
                            .elems(pattern)
                            .into_iter()
                            .take_while(|element| {
                                !matches!(element, El::Token(token) if self.syn.tok(*token) == K::LParen)
                            })
                            .filter_map(|element| match element {
                                El::Token(token) if self.syn.tok(token) != K::Dot => Some(token),
                                _ => None,
                            })
                            .collect();
                        (path.len() == 1).then(|| (pattern, path[0]))
                    });
                match variant {
                    Some((pattern, token)) => {
                        self.occ(self.syn.tok_span(token), Role::Member);
                        let name = self.sym(token);
                        if self.token(pattern, K::LParen).is_some() {
                            self.diagnostics.push(crate::diag::diag("is-payload-pattern", self.span(node), "`is` takes a variant with no pattern. Test the variant, then read its fields."));
                        }
                        Expr::Is {
                            value,
                            variant: name,
                        }
                    }
                    _ => {
                        self.diagnostics.push(crate::diag::diag(
                            "pattern-type",
                            self.span(node),
                            "`is` takes an enum variant such as `.Circle`.",
                        ));
                        Expr::Missing
                    }
                }
            }
            K::LambdaExpr => return self.lambda(b, node),
            K::SelfExpr => {
                if let Some(this_tok) = self.token(node, K::ThisKw) {
                    let at = self.syn.tok_span(this_tok);
                    let mut error = diag("this-keyword", at, "Canoa has no `this`. Write `self`.");
                    error.fixes.push(crate::diag::fix(
                        self.file,
                        "Write `self`",
                        b.self_local.is_some(),
                        vec![(at, "self".into())],
                    ));
                    self.diagnostics.push(error);
                    if b.self_local.is_some() {
                        Expr::Name(self.names.intern("self"))
                    } else {
                        Expr::Missing
                    }
                } else if b.self_local.is_some() {
                    Expr::Name(self.names.intern("self"))
                } else if b.in_impl {
                    let name = b.fn_name.as_deref().unwrap_or("function");
                    self.diagnostics.push(diag(
                        "self-in-static",
                        span,
                        format!("`{name}` has no `self` parameter. Write `self` first to make it a method."),
                    ));
                    Expr::Missing
                } else {
                    self.diagnostics
                        .push(diag("unknown-name", span, "`self` is not declared."));
                    Expr::Missing
                }
            }
            K::ReturnExpr => {
                let value = self.syn.children(node).first().map(|&c| self.expr(b, c));
                Expr::Return(value)
            }
            K::AsExpr => {
                // The shape `<T>x` has an error of its own.
                if self.token(node, K::Lt).is_some() {
                    if let Some(value) = (self.syn.children(node).into_iter())
                        .find(|child| !is_type_kind(self.kind(*child)))
                    {
                        self.expr(b, value);
                    }
                    Expr::Missing
                } else {
                    let value = self.expr_child(b, node);
                    let parts = self.syn.children(node);
                    match parts.last().filter(|_| parts.len() == 2) {
                        Some(ty) => Expr::As {
                            value,
                            ty: self.ty(*ty),
                        },
                        None => Expr::Missing,
                    }
                }
            }
            K::NewExpr => return self.new_expr(b, node),
            K::RangeExpr => return self.range(b, node),
            K::BreakExpr => Expr::Break(self.label_ref(node)),
            K::ContinueExpr => Expr::Continue(self.label_ref(node)),
            // The parser has reported every other expression.
            _ => Expr::Missing,
        };
        b.expr(expr, span)
    }

    fn lambda(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        let mut params = Vec::new();
        let mut param_types = Vec::new();
        if let Some(list) = self.child(node, |kind| kind == K::ParamList) {
            for param in self.syn.children(list) {
                let Some(pattern) = self.child(param, is_pattern_kind) else {
                    continue;
                };
                params.push(self.local_pattern(b, pattern, LocalKind::Param(Written::Plain), None));
                param_types.push(self.child(param, is_type_kind).map(|ty| self.ty(ty)));
            }
        }
        let children = self.syn.children(node);
        let body_node = children.last().copied();
        let result = children
            .iter()
            .copied()
            .filter(|child| Some(*child) != body_node)
            .find(|child| is_type_kind(self.kind(*child)))
            .map(|ty| self.ty(ty));
        let body = if let Some(body) = body_node {
            if self.kind(body) == K::Block {
                let statements = self.block(b, body);
                b.expr(Expr::Block(statements), self.span(body))
            } else {
                self.expr(b, body)
            }
        } else {
            b.expr(Expr::Missing, self.span(node))
        };
        b.expr(
            Expr::Lambda {
                params,
                param_types,
                result,
                body,
                is_async: self.token(node, K::AsyncKw).is_some(),
            },
            self.span(node),
        )
    }

    /// The member name of `q.name`: the word after the dot.
    fn node_member(&self, node: NodeId) -> Option<u32> {
        let elems = self.syn.elems(node);
        let dot = elems.iter().position(
            |el| matches!(el, El::Token(t) if matches!(self.syn.tok(*t), K::Dot | K::QuestionDot)),
        )?;
        elems[dot + 1..].iter().find_map(|el| match el {
            El::Token(t) => Some(*t),
            El::Node(_) => None,
        })
    }

    fn label_ref(&mut self, node: NodeId) -> Option<Symbol> {
        let t = self.token(node, K::Ident)?;
        self.occ(self.syn.tok_span(t), Role::Ref);
        Some(self.sym(t))
    }

    fn literal(&mut self, node: NodeId) -> Option<Lit> {
        let t = self.syn.elems(node).into_iter().find_map(|el| match el {
            El::Token(t) => Some(t),
            El::Node(_) => None,
        })?;
        let text = self.syn.tok_text(t);
        Some(match self.syn.tok(t) {
            K::IntLit => Lit::Int(text.into()),
            K::FloatLit => Lit::Float(text.into()),
            K::StringLit => Lit::Str(string_value(text).into()),
            K::TrueKw => Lit::Bool(true),
            K::FalseKw => Lit::Bool(false),
            K::NullKw => Lit::Null,
            K::CharLit => {
                let raw = text.strip_prefix('\'')?.strip_suffix('\'')?;
                let decoded = unescape(raw);
                let mut chars = decoded.chars();
                let value = chars.next()?;
                if chars.next().is_some() {
                    return None;
                }
                Lit::Char(value)
            }
            _ => return None,
        })
    }

    fn template(&mut self, b: &mut BodyB, node: NodeId) -> Expr {
        let mut parts = Vec::new();
        for el in self.syn.elems(node) {
            match el {
                El::Token(t) if self.syn.tok(t) == K::TemplateText => {
                    parts.push(TemplatePart::Text(unescape(self.syn.tok_text(t)).into()));
                }
                El::Node(hole) => {
                    let value = self.expr_child(b, hole);
                    parts.push(TemplatePart::Value(value));
                }
                El::Token(_) => {}
            }
        }
        Expr::Template(parts)
    }

    fn prefix(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        let span = self.span(node);
        let op = self.syn.elems(node).into_iter().find_map(|el| match el {
            El::Token(t) => Some(self.syn.tok(t)),
            El::Node(_) => None,
        });
        let operand = self.syn.children(node).first().copied();
        match op {
            Some(K::Minus) => {
                // A `-` in front of a number literal belongs to it (NUM4).
                if let Some(literal) = operand.filter(|&o| self.kind(o) == K::LiteralExpr)
                    && let Some(lit @ (Lit::Float(_) | Lit::Int(_))) = self.literal_peek(literal)
                {
                    let lit = match lit {
                        Lit::Float(text) => Lit::Float(format!("-{text}").into()),
                        Lit::Int(text) => Lit::Int(format!("-{text}").into()),
                        other => other,
                    };
                    return b.expr(Expr::Lit(lit), span);
                }
                let operand = self.expr_child(b, node);
                b.expr(Expr::Unary(UnOp::Neg, operand), span)
            }
            Some(K::Bang) => {
                let operand = self.expr_child(b, node);
                b.expr(Expr::Unary(UnOp::Not, operand), span)
            }
            Some(K::Tilde) => {
                let operand = self.expr_child(b, node);
                b.expr(Expr::Unary(UnOp::BitNot, operand), span)
            }
            Some(K::Plus) => self.expr_child(b, node),
            _ => b.expr(Expr::Missing, span),
        }
    }

    /// The number literal of a `LiteralExpr`, with no diagnostic.
    fn literal_peek(&self, node: NodeId) -> Option<Lit> {
        let t = self.syn.elems(node).into_iter().find_map(|el| match el {
            El::Token(t) => Some(t),
            El::Node(_) => None,
        })?;
        let text = self.syn.tok_text(t).into();
        match self.syn.tok(t) {
            K::IntLit => Some(Lit::Int(text)),
            K::FloatLit => Some(Lit::Float(text)),
            _ => None,
        }
    }

    /// The operator of a `BinaryExpr`, or `Err` with its text when M1 does not have it.
    fn bin_op(&self, node: NodeId) -> Result<BinOp, String> {
        let tokens: Vec<u32> = self
            .syn
            .elems(node)
            .into_iter()
            .filter_map(|el| match el {
                El::Token(t) => Some(t),
                El::Node(_) => None,
            })
            .collect();
        let first = tokens.first().map(|&t| self.syn.tok(t));
        let second = tokens.get(1).map(|&t| self.syn.tok(t));
        Ok(match (first, second) {
            (Some(K::Plus), _) => BinOp::Add,
            (Some(K::Minus), _) => BinOp::Sub,
            (Some(K::Star), _) => BinOp::Mul,
            (Some(K::Slash), _) => BinOp::Div,
            (Some(K::Percent), _) => BinOp::Rem,
            (Some(K::Star2), _) => BinOp::Pow,
            (Some(K::Eq2 | K::Eq3), _) => BinOp::Eq,
            (Some(K::Neq | K::Neq2), _) => BinOp::Ne,
            (Some(K::Lt), _) => BinOp::Lt,
            (Some(K::LtEq), _) => BinOp::Le,
            (Some(K::Gt), Some(K::Eq)) => BinOp::Ge,
            (Some(K::Gt), None) => BinOp::Gt,
            (Some(K::Amp), _) => BinOp::BitAnd,
            (Some(K::Pipe), _) => BinOp::BitOr,
            (Some(K::Caret), _) => BinOp::BitXor,
            (Some(K::Shl), _) => BinOp::Shl,
            (Some(K::Gt), Some(K::Gt)) if tokens.len() == 2 => BinOp::Shr,
            (Some(K::Amp2), _) => BinOp::And,
            (Some(K::Pipe2), _) => BinOp::Or,
            (Some(K::Question2), _) => BinOp::Coalesce,
            _ => {
                let text: Vec<&str> = tokens.iter().map(|&t| self.syn.tok_text(t)).collect();
                return Err(text.concat());
            }
        })
    }

    fn binary(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        let span = self.span(node);
        let op = match self.bin_op(node) {
            Ok(op) => op,
            Err(text) if text == ">>>" => {
                self.diagnostics.push(unsigned_shift(span, &text));
                return b.expr(Expr::Missing, span);
            }
            Err(_) => return b.expr(Expr::Missing, span),
        };
        let children = self.syn.children(node);
        let (Some(&lhs_node), Some(&rhs_node)) = (children.first(), children.get(1)) else {
            return b.expr(Expr::Missing, span);
        };
        let chained = |side: NodeId| {
            self.kind(side) == K::BinaryExpr && self.bin_op(side).is_ok_and(comparison)
        };
        if comparison(op) && (chained(lhs_node) || chained(rhs_node)) {
            let mut error = diag(
                "chained-comparison",
                span,
                "`a < b < c` compares a `bool`. Write `a < b && b < c`.",
            );
            if chained(lhs_node)
                && let Some(&middle) = self.syn.children(lhs_node).get(1)
            {
                let middle = self.span(middle);
                let text = format!(" && {}", self.syn.slice(middle));
                error.fixes.push(fix(
                    self.file,
                    "Write `a < b && b < c`",
                    false,
                    vec![(Span::new(middle.end, middle.end), text)],
                ));
            }
            self.report(node, error);
            return b.expr(Expr::Missing, span);
        }
        let lhs = self.expr(b, lhs_node);
        let rhs = self.expr(b, rhs_node);
        b.expr(Expr::Binary(op, lhs, rhs), span)
    }

    fn type_args(&mut self, node: NodeId) -> Vec<TypeExprId> {
        let Some(list) = self.child(node, |k| k == K::TypeArgList) else {
            return Vec::new();
        };
        let types: Vec<_> = self
            .syn
            .children(list)
            .into_iter()
            .filter(|child| is_type_kind(self.kind(*child)))
            .collect();
        types.into_iter().map(|ty| self.ty(ty)).collect()
    }

    fn args(&mut self, b: &mut BodyB, node: NodeId) -> Vec<Arg> {
        let Some(list) = self.child(node, |k| k == K::ArgList) else {
            return Vec::new();
        };
        let mut args = Vec::new();
        for arg in self.syn.children(list) {
            args.push(match self.kind(arg) {
                K::AmpExpr => Arg::Mut(self.expr_child(b, arg)),
                K::SpreadExpr => Arg::Spread(self.expr_child(b, arg)),
                _ => Arg::Value(self.expr(b, arg)),
            });
        }
        args
    }

    /// `new a.B<T>(args)`: the type path is an expression.
    fn new_expr(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        let span = self.span(node);
        let Some(path) = self.child(node, |k| k == K::PathType) else {
            return b.expr(Expr::Missing, span);
        };
        let words: Vec<_> = self
            .syn
            .elems(path)
            .into_iter()
            .filter_map(|element| match element {
                El::Token(token) if self.syn.tok(token) != K::Dot => Some(token),
                _ => None,
            })
            .collect();
        let first = self.syn.tok_span(words[0]);
        self.occ(first, Role::Ref);
        let mut class = b.expr(Expr::Name(self.sym(words[0])), first);
        for &word in &words[1..] {
            let at = self.syn.tok_span(word);
            self.occ(at, Role::Member);
            class = b.expr(
                Expr::Member {
                    receiver: class,
                    name: self.sym(word),
                    optional: false,
                },
                Span::new(first.start, at.end),
            );
        }
        let type_args = self.type_args(path);
        let args = self.args(b, node);
        b.expr(
            Expr::New {
                class,
                type_args,
                args,
            },
            span,
        )
    }

    fn call(&mut self, b: &mut BodyB, node: NodeId) -> ExprId {
        let span = self.span(node);
        let optional = self.token(node, K::QuestionDot).is_some();
        let type_args = self.type_args(node);
        let callee = self.expr_child(b, node);
        let args = self.args(b, node);
        b.expr(
            Expr::Call {
                callee,
                type_args,
                args,
                optional,
            },
            span,
        )
    }
}

#[cfg(test)]
mod tests {
    use expect_test::{Expect, expect};

    use super::*;
    use crate::diag::name_of;

    fn check(text: &str, expect: Expect) {
        let parse = canoa_syntax::parse(text);
        let hir = build(FileId(10), text, &parse);
        let mut out = String::new();
        for error in &hir.diagnostics {
            let span = error.span;
            out.push_str(&format!(
                "{} {} `{}`: {}\n",
                error.code,
                name_of(error.code),
                &text[span.start as usize..span.end as usize],
                error.message
            ));
            for fix in &error.fixes {
                let edits: Vec<String> = fix
                    .edits
                    .iter()
                    .map(|e| format!("{}..{} {:?}", e.span.start, e.span.end, e.text))
                    .collect();
                out.push_str(&format!("  fix {}: {}\n", fix.title, edits.join(", ")));
            }
        }
        expect.assert_eq(&out);
    }

    fn initializer(source: &str) -> FileHir {
        let parsed = canoa_syntax::parse(source);
        assert!(parsed.errors.is_empty(), "{source}: {:?}", parsed.errors);
        build(FileId(10), source, &parsed)
    }

    #[test]
    fn a_server_function_is_a_function_where_no_unit_is_chosen() {
        let hir = initializer(
            "export server(api) async fn total(): int { return 1 }\n#if (server(api)) { fn here(): int { return 1 } } #else { fn here(): int { return 0 } }\n#if (!server) { fn away() {} }",
        );
        assert_eq!(hir.diagnostics, []);
        let names: Vec<_> = hir.summary.decls.iter().map(|decl| &*decl.name).collect();
        // The `#else` of `#if (server)` is in no build, so it declares nothing.
        assert_eq!(names, ["total", "here", "away"]);
    }

    #[test]
    fn invalid_is_patterns_do_not_declare_bindings() {
        let hir = initializer(
            "export fn test(value: int) { _ = value is .Won(binding); _ = value is other }",
        );
        assert_eq!(hir.diagnostics.len(), 2);
        let (_, body) = hir.bodies.iter().next().expect("function body");
        assert_eq!(body.locals.len(), 1);
    }

    #[test]
    fn match_hir_preserves_subject_patterns_guards_and_source_spans() {
        let source = r#"export fn inspect(value: int) {
            match (value) {
                _ => print(0),
                -12 | 2.5 | "hello\n" | true | false | null => print(1),
                Shapes.Pair(left, _) => print(left),
                .Empty => print(2),
                [a, { field, other: b }] => print(a),
                n if (n > 0) => { print(n) }
            }
        }"#;
        let hir = initializer(source);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let (body_id, body) = hir.bodies.iter().next().expect("function body");
        let (match_id, on, arms) = body
            .exprs
            .iter()
            .find_map(|(id, expr)| match expr {
                Expr::Match { on, arms } => Some((id, *on, arms)),
                _ => None,
            })
            .expect("match survives building");
        assert!(matches!(body.exprs[on], Expr::Name(name) if hir.names.name(name) == "value"));
        assert_eq!(arms.len(), 6);
        assert!(matches!(body.pats[arms[0].pat], Pat::Wild));
        let Pat::Or(parts) = &body.pats[arms[1].pat] else {
            panic!("alternatives")
        };
        let literals: Vec<_> = parts
            .iter()
            .map(|part| match &body.pats[*part] {
                Pat::Lit(literal) => literal.clone(),
                _ => panic!("literal pattern"),
            })
            .collect();
        assert_eq!(
            literals,
            vec![
                Lit::Int("-12".into()),
                Lit::Float("2.5".into()),
                Lit::Str("hello\n".into()),
                Lit::Bool(true),
                Lit::Bool(false),
                Lit::Null
            ]
        );
        let Pat::Variant {
            qualifier,
            name,
            fields: Some(fields),
        } = &body.pats[arms[2].pat]
        else {
            panic!("qualified variant")
        };
        assert_eq!(
            qualifier
                .iter()
                .map(|name| hir.names.name(*name))
                .collect::<Vec<_>>(),
            ["Shapes"]
        );
        assert_eq!(hir.names.name(*name), "Pair");
        assert_eq!(fields.len(), 2);
        assert!(matches!(body.pats[fields[0]], Pat::Bind(_)));
        assert!(matches!(body.pats[fields[1]], Pat::Wild));
        assert!(
            matches!(&body.pats[arms[3].pat], Pat::Variant { qualifier, fields: None, .. } if qualifier.is_empty())
        );
        let Pat::Tuple(parts) = &body.pats[arms[4].pat] else {
            panic!("tuple")
        };
        let Pat::Record(fields) = &body.pats[parts[1]] else {
            panic!("nested record")
        };
        assert_eq!(
            fields
                .iter()
                .map(|(name, _)| hir.names.name(*name))
                .collect::<Vec<_>>(),
            ["field", "other"]
        );
        for (_, pat) in fields {
            assert!(matches!(body.pats[*pat], Pat::Bind(_)));
        }
        assert!(arms[..5].iter().all(|arm| arm.guard.is_none()));
        assert!(matches!(
            body.exprs[arms[5].guard.expect("guard")],
            Expr::Binary { .. }
        ));
        assert!(matches!(body.exprs[arms[5].body], Expr::Block(_)));
        let spans = &hir.index.bodies[body_id];
        let text = |span: Span| &source[span.start as usize..span.end as usize];
        assert!(text(spans.exprs[match_id]).starts_with("match (value)"));
        assert_eq!(text(spans.pats[arms[2].pat]), "Shapes.Pair(left, _)");
        assert_eq!(body.pats.len(), spans.pats.len());
        assert_eq!(body.exprs.len(), spans.exprs.len());
        for (_, local) in body
            .locals
            .iter()
            .filter(|(_, local)| hir.names.name(local.name) != "value")
        {
            assert_eq!(local.kind, LocalKind::Bind);
        }
    }

    #[test]
    fn match_alternatives_share_local_ids_and_separate_arms_do_not() {
        let hir = initializer(
            "export fn f(value: int) { match (value) { .A({ x }) | .B({ x }) => print(x), .C(x) => print(x), } }",
        );
        let (_, body) = hir.bodies.iter().next().unwrap();
        let arms = body
            .exprs
            .iter()
            .find_map(|(_, expr)| match expr {
                Expr::Match { arms, .. } => Some(arms),
                _ => None,
            })
            .unwrap();
        let locals: Vec<_> = body
            .pats
            .iter()
            .filter_map(|(_, pat)| match pat {
                Pat::Bind(local) if hir.names.name(body.locals[*local].name) == "x" => Some(*local),
                _ => None,
            })
            .collect();
        assert_eq!(locals.len(), 3);
        assert_eq!(
            locals[0], locals[1],
            "both alternatives introduce the same local"
        );
        assert_ne!(locals[0], locals[2], "another arm has its own local");
        assert!(matches!(&body.pats[arms[0].pat], Pat::Or(parts) if parts.len() == 2));
        assert_eq!(
            hir.index
                .occurrences
                .iter()
                .filter(|occ| occ.role == Role::Decl
                    && &hir.text[occ.span.start as usize..occ.span.end as usize] == "x")
                .count(),
            3
        );
    }

    #[test]
    fn nested_character_match_patterns_are_preserved() {
        let hir = initializer(
            "export fn f(value: char) { match (value) { _ => match (value) { 'a' => print(1), _ => print(2), }, } }",
        );
        let (_, body) = hir.bodies.iter().next().unwrap();
        assert_eq!(
            body.exprs
                .iter()
                .filter(|(_, expr)| matches!(expr, Expr::Match { .. }))
                .count(),
            2
        );
        assert_eq!(hir.diagnostics.len(), 0, "{:?}", hir.diagnostics);
        assert!(
            body.pats
                .iter()
                .any(|(_, pat)| matches!(pat, Pat::Lit(Lit::Char('a'))))
        );
        for source in [
            "fn f() { match (x) { .A( => 0, } }",
            "fn f() { match () {} }",
        ] {
            let parsed = canoa_syntax::parse(source);
            assert!(!parsed.errors.is_empty());
            build(FileId(10), source, &parsed);
        }
    }

    #[test]
    fn repaired_parameter_bindings_do_not_require_an_identifier_token() {
        for source in [
            "fn f(worker: int) {}",
            "export fn (worker) {}",
            "fn f([worker, x]: [int, int]) {}",
        ] {
            let parsed = canoa_syntax::parse(source);
            let hir = build(FileId(10), source, &parsed);
            assert!(!parsed.errors.is_empty() || !hir.diagnostics.is_empty());
        }
    }

    #[test]
    fn initializer_summaries_recognize_every_syntax_only_no_code_form() {
        for value in [
            "null",
            "true",
            "'a'",
            "-3",
            "1 + 2 * 3",
            "!false",
            "(1 < 2) ? 3 : 4",
            "[]",
            "[1, 2]",
            "[1, true]",
            "[null, [1, 2]]",
            "[...[1, 2], 3]",
            ".All",
            ".Some(1 + 2)",
            ".Pair(.Some(null), [false])",
            "`text`",
        ] {
            let hir = initializer(&format!("export const value: int = {value}"));
            let DeclKind::Const(binding) = &hir.summary.decls[0].kind else {
                panic!("constant")
            };
            assert!(binding.literal, "{value}");
            let ItemKind::Const { init, .. } = hir.items[ItemId(0)].kind else {
                panic!("constant")
            };
            assert!(hir.bodies[init].initializer_runs_no_code, "{value}");
        }
        for value in [
            "other",
            "other + 1",
            "make()",
            "Map<string, int>()",
            "{ field: 1 }",
            ".Some(other)",
            ".Some(make())",
            "[make()]",
            "[...[other]]",
            "Type.All",
            "`value ${1}`",
            "false ? make() : 1",
            "new Item()",
            "[1][0]",
        ] {
            let hir = initializer(&format!("export const value: int = {value}"));
            let DeclKind::Const(binding) = &hir.summary.decls[0].kind else {
                panic!("constant")
            };
            assert!(!binding.literal, "{value}");
            let ItemKind::Const { init, .. } = hir.items[ItemId(0)].kind else {
                panic!("constant")
            };
            assert!(!hir.bodies[init].initializer_runs_no_code, "{value}");
        }
    }

    #[test]
    fn no_code_summaries_ignore_values_but_change_with_calling_forms() {
        let original = initializer("export const value: int = 1 + 2");
        let changed = initializer("export const value: int = (4 * 5)");
        let calling = initializer("export const value: int = make()");
        assert_eq!(original.summary, changed.summary);
        assert_ne!(original.summary, calling.summary);
        let unannotated = initializer("export const value = 1 + 2");
        let DeclKind::Const(binding) = &unannotated.summary.decls[0].kind else {
            panic!("constant")
        };
        assert!(binding.literal);
        assert!(
            binding.ty.is_none(),
            "the no-code flag does not infer exported expression types"
        );
    }

    #[test]
    fn private_initializer_classification_stays_in_hir() {
        let literal = initializer("const value: int = 1");
        let calling = initializer("const value: int = make()");
        assert_eq!(literal.summary, calling.summary);
        assert!(literal.bodies[BodyId(0)].initializer_runs_no_code);
        assert!(!calling.bodies[BodyId(0)].initializer_runs_no_code);
    }

    #[test]
    fn for_var_uses_the_loop_binding_error_and_broken_amp_heads_do_not_cascade() {
        let text = "export fn main() { for (var value of 0..<2) { print(value) } }";
        let parsed = canoa_syntax::parse(text);
        assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
        let hir = crate::lower_hir(FileId(10), text, &parsed);
        assert_eq!(hir.diagnostics.len(), 1, "{:?}", hir.diagnostics);
        let diagnostic = &hir.diagnostics[0];
        assert_eq!(diagnostic.code, crate::diag::row("for-let").0);
        assert_eq!(
            &text[diagnostic.span.start as usize..diagnostic.span.end as usize],
            "var"
        );
        assert!(diagnostic.message.ends_with("`var`."));
        for text in [
            "export fn main() { for (const &value of 0..<2) {} }",
            "export fn main() { for (&value.field of 0..<2) {} }",
        ] {
            let parsed = canoa_syntax::parse(text);
            assert!(!parsed.errors.is_empty(), "{text}");
            let hir = crate::lower_hir(FileId(10), text, &parsed);
            assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        }
    }
    #[test]
    fn malformed_parameter_suppresses_unsupported_cascade() {
        let text = "export fn f( {\n";
        let parsed = canoa_syntax::parse(text);
        assert!(!parsed.errors.is_empty());
        let hir = crate::lower_hir(FileId(10), text, &parsed);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
    }
    #[test]
    fn escapes_give_their_scalars() {
        assert_eq!(unescape(r"a\nb\t\\\x41\u{1F600}é"), "a\nb\t\\A😀é");
        assert_eq!(unescape(r"😀 \uD83D x"), "😀 \u{FFFD} x");
        assert_eq!(unescape("line\\\nnext"), "linenext");
        assert_eq!(string_value(r#""q\"""#), "q\"");
    }

    #[test]
    fn a_function_gives_its_summary_and_body() {
        let text = "export fn add(a: int, b: int): int {\n  let s = a + b\n  return s\n}\n";
        let parse = canoa_syntax::parse(text);
        let hir = build(FileId(10), text, &parse);
        assert!(hir.diagnostics.is_empty());
        expect![[r#"
            [
                DeclSig {
                    name: "add",
                    vis: Export,
                    cfg: True,
                    owner: None,
                    intrinsic: None,
                    kind: Fn(
                        FnSigText {
                            type_params: [],
                            receiver: None,
                            params: [
                                ParamText {
                                    name: Some(
                                        "a",
                                    ),
                                    ty: Named {
                                        path: [
                                            "int",
                                        ],
                                        args: [],
                                    },
                                    written: Plain,
                                    optional: false,
                                    has_default: false,
                                    rest: false,
                                    marks: Marks(
                                        0,
                                    ),
                                },
                                ParamText {
                                    name: Some(
                                        "b",
                                    ),
                                    ty: Named {
                                        path: [
                                            "int",
                                        ],
                                        args: [],
                                    },
                                    written: Plain,
                                    optional: false,
                                    has_default: false,
                                    rest: false,
                                    marks: Marks(
                                        0,
                                    ),
                                },
                            ],
                            result: Some(
                                Named {
                                    path: [
                                        "int",
                                    ],
                                    args: [],
                                },
                            ),
                            is_async: false,
                            marks: Marks(
                                0,
                            ),
                        },
                    ),
                },
            ]
        "#]]
        .assert_debug_eq(&hir.summary.decls);
        let body = &hir.bodies[BodyId(0)];
        assert_eq!(body.params.len(), 2);
        assert_eq!(body.locals.len(), 3);
        assert!(matches!(body.exprs[body.root], Expr::Block(ref stmts) if stmts.len() == 2));
        let roles: Vec<Role> = hir.index.occurrences.iter().map(|o| o.role).collect();
        assert_eq!(roles[..4], [Role::Decl, Role::Decl, Role::Ref, Role::Decl]);
    }

    #[test]
    fn record_fields_keep_order_and_defaults_stay_out_of_the_summary() {
        let source = "export type Deal = { title: string, amount: int = 10, won: bool }";
        let hir = build(FileId(10), source, &canoa_syntax::parse(source));
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let changed = source.replace("= 10", "= 20");
        let changed = build(FileId(10), &changed, &canoa_syntax::parse(&changed));
        assert_eq!(hir.summary, changed.summary);
        let ItemKind::Record { fields, .. } = &hir.items[ItemId(0)].kind else {
            panic!("record")
        };
        assert_eq!(
            fields
                .iter()
                .map(|field| hir.names.name(field.name))
                .collect::<Vec<_>>(),
            ["title", "amount", "won"]
        );
        assert!(fields[0].default.is_none());
        let default = fields[1].default.unwrap();
        assert!(
            matches!(&hir.bodies[default].exprs[hir.bodies[default].root], Expr::Lit(Lit::Int(value)) if &**value == "10")
        );
        let DeclKind::Record { fields, .. } = &hir.summary.decls[0].kind else {
            panic!("record summary")
        };
        assert!(fields[1].has_default);
        assert_eq!(
            fields[2].ty,
            TypeText::Named {
                path: vec!["bool".into()].into(),
                args: Box::new([])
            }
        );
    }

    #[test]
    fn raw_enum_declarations_validate_literals_and_only_fix_unambiguous_types() {
        for source in [
            "enum E: int { A = 0x2a, B = 42 }",
            "enum E: int { A = -0, B = 0 }",
            "enum E: int { A }",
            "enum E: int { A = 1 + 1 }",
            "enum E: string { A = 1 }",
            "enum E<T>: int { A = 1 }",
            "enum E: int { A(value: int) = 1 }",
        ] {
            let hir = build(FileId(10), source, &canoa_syntax::parse(source));
            assert_eq!(hir.diagnostics.len(), 1, "{source}: {:?}", hir.diagnostics);
            assert_eq!(
                hir.diagnostics[0].code,
                crate::diag::row("raw-value-enum").0
            );
        }
        for (source, fixes) in [
            ("enum E { A = 1, B = 2 }", 1),
            ("enum E { A = 1, B = 0x1 }", 0),
        ] {
            let hir = build(FileId(10), source, &canoa_syntax::parse(source));
            assert_eq!(hir.diagnostics[0].fixes.len(), fixes);
        }
        let source = "enum E: int { A = 9007199254740992 }";
        let hir = build(FileId(10), source, &canoa_syntax::parse(source));
        assert_eq!(hir.diagnostics.len(), 1);
        assert_eq!(
            hir.diagnostics[0].code,
            crate::diag::row("literal-out-of-range").0
        );
    }

    #[test]
    fn enum_declarations_keep_variants_payloads_and_raw_values() {
        let source = r#"export enum Event<T extends Equatable> {
            Empty,
            Data(value: T, type: string, history: int[])
        }
        enum Status: int { Low = -2, High = 7 }
        enum Tag: string { Ready = "ready\n", Done = "done" }"#;
        let parse = canoa_syntax::parse(source);
        assert!(parse.errors.is_empty(), "{:?}", parse.errors);
        let hir = build(FileId(10), source, &parse);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let ItemKind::Enum {
            type_params,
            raw,
            variants,
        } = &hir.items[ItemId(0)].kind
        else {
            panic!("enum HIR")
        };
        assert_eq!(hir.names.name(type_params[0].name), "T");
        assert_eq!(type_params[0].bounds.len(), 1);
        assert!(raw.is_none());
        assert_eq!(
            variants
                .iter()
                .map(|variant| hir.names.name(variant.name))
                .collect::<Vec<_>>(),
            ["Empty", "Data"]
        );
        assert!(variants[0].fields.is_empty());
        assert_eq!(
            variants[1]
                .fields
                .iter()
                .map(|field| hir.names.name(field.name))
                .collect::<Vec<_>>(),
            ["value", "type", "history"]
        );
        let DeclKind::Enum {
            type_params,
            raw,
            variants,
        } = &hir.summary.decls[0].kind
        else {
            panic!("enum summary")
        };
        assert!(raw.is_none());
        assert_eq!(type_params[0].name.as_ref(), "T");
        assert_eq!(
            variants[1].fields[0].ty,
            TypeText::Named {
                path: vec!["T".into()].into(),
                args: Box::new([])
            }
        );
        let DeclKind::Enum { raw, variants, .. } = &hir.summary.decls[1].kind else {
            panic!("integer enum")
        };
        assert_eq!(
            *raw,
            Some(TypeText::Named {
                path: vec!["int".into()].into(),
                args: Box::new([])
            })
        );
        assert_eq!(variants[0].raw, Some(Lit::Int("-2".into())));
        assert_eq!(variants[1].raw, Some(Lit::Int("7".into())));
        let DeclKind::Enum { variants, .. } = &hir.summary.decls[2].kind else {
            panic!("string enum")
        };
        assert_eq!(variants[0].raw, Some(Lit::Str("ready\n".into())));
        let changed = source.replace("High = 7", "High = 8");
        let changed = build(FileId(10), &changed, &canoa_syntax::parse(&changed));
        assert_ne!(
            hir.summary, changed.summary,
            "raw values affect dependent modules"
        );
    }

    #[test]
    fn a_declaration_file_keeps_its_intrinsics() {
        let (_, text) = crate::declaration_files()[1];
        let parse = canoa_syntax::parse(text);
        let hir = build(FileId(1), text, &parse);
        assert!(hir.diagnostics.is_empty());
        let decls: Vec<String> = hir
            .summary
            .decls
            .iter()
            .map(|d| format!("{} {:?} {:?}", d.name, d.owner, d.intrinsic))
            .collect();
        expect![[r#"
            [
                "int None None",
                "construct Some(DeclIndex(0)) Some(\"int.construct\")",
                "parse Some(DeclIndex(0)) Some(\"int.parse\")",
                "MIN Some(DeclIndex(0)) Some(\"int.MIN\")",
                "MAX Some(DeclIndex(0)) Some(\"int.MAX\")",
                "div Some(DeclIndex(0)) Some(\"int.div\")",
                "float None None",
                "construct Some(DeclIndex(6)) Some(\"float.construct\")",
                "parse Some(DeclIndex(6)) Some(\"float.parse\")",
                "NaN Some(DeclIndex(6)) Some(\"float.NaN\")",
                "Infinity Some(DeclIndex(6)) Some(\"float.Infinity\")",
                "MAX Some(DeclIndex(6)) Some(\"float.MAX\")",
                "EPSILON Some(DeclIndex(6)) Some(\"float.EPSILON\")",
                "isNaN Some(DeclIndex(6)) Some(\"float.isNaN\")",
                "isFinite Some(DeclIndex(6)) Some(\"float.isFinite\")",
                "toFixed Some(DeclIndex(6)) Some(\"float.toFixed\")",
                "i8 None None",
                "construct Some(DeclIndex(16)) Some(\"i8.construct\")",
                "wrap Some(DeclIndex(16)) Some(\"i8.wrap\")",
                "MIN Some(DeclIndex(16)) Some(\"i8.MIN\")",
                "MAX Some(DeclIndex(16)) Some(\"i8.MAX\")",
                "div Some(DeclIndex(16)) Some(\"i8.div\")",
                "i16 None None",
                "construct Some(DeclIndex(22)) Some(\"i16.construct\")",
                "wrap Some(DeclIndex(22)) Some(\"i16.wrap\")",
                "MIN Some(DeclIndex(22)) Some(\"i16.MIN\")",
                "MAX Some(DeclIndex(22)) Some(\"i16.MAX\")",
                "div Some(DeclIndex(22)) Some(\"i16.div\")",
                "i32 None None",
                "construct Some(DeclIndex(28)) Some(\"i32.construct\")",
                "wrap Some(DeclIndex(28)) Some(\"i32.wrap\")",
                "MIN Some(DeclIndex(28)) Some(\"i32.MIN\")",
                "MAX Some(DeclIndex(28)) Some(\"i32.MAX\")",
                "div Some(DeclIndex(28)) Some(\"i32.div\")",
                "i64 None None",
                "construct Some(DeclIndex(34)) Some(\"i64.construct\")",
                "wrap Some(DeclIndex(34)) Some(\"i64.wrap\")",
                "MIN Some(DeclIndex(34)) Some(\"i64.MIN\")",
                "MAX Some(DeclIndex(34)) Some(\"i64.MAX\")",
                "div Some(DeclIndex(34)) Some(\"i64.div\")",
                "u8 None None",
                "construct Some(DeclIndex(40)) Some(\"u8.construct\")",
                "wrap Some(DeclIndex(40)) Some(\"u8.wrap\")",
                "MIN Some(DeclIndex(40)) Some(\"u8.MIN\")",
                "MAX Some(DeclIndex(40)) Some(\"u8.MAX\")",
                "div Some(DeclIndex(40)) Some(\"u8.div\")",
                "u16 None None",
                "construct Some(DeclIndex(46)) Some(\"u16.construct\")",
                "wrap Some(DeclIndex(46)) Some(\"u16.wrap\")",
                "MIN Some(DeclIndex(46)) Some(\"u16.MIN\")",
                "MAX Some(DeclIndex(46)) Some(\"u16.MAX\")",
                "div Some(DeclIndex(46)) Some(\"u16.div\")",
                "u32 None None",
                "construct Some(DeclIndex(52)) Some(\"u32.construct\")",
                "wrap Some(DeclIndex(52)) Some(\"u32.wrap\")",
                "MIN Some(DeclIndex(52)) Some(\"u32.MIN\")",
                "MAX Some(DeclIndex(52)) Some(\"u32.MAX\")",
                "div Some(DeclIndex(52)) Some(\"u32.div\")",
                "u64 None None",
                "construct Some(DeclIndex(58)) Some(\"u64.construct\")",
                "wrap Some(DeclIndex(58)) Some(\"u64.wrap\")",
                "MIN Some(DeclIndex(58)) Some(\"u64.MIN\")",
                "MAX Some(DeclIndex(58)) Some(\"u64.MAX\")",
                "div Some(DeclIndex(58)) Some(\"u64.div\")",
                "f32 None None",
                "construct Some(DeclIndex(64)) Some(\"f32.construct\")",
                "Math None None",
                "E Some(DeclIndex(66)) Some(\"math.E\")",
                "LN10 Some(DeclIndex(66)) Some(\"math.LN10\")",
                "LN2 Some(DeclIndex(66)) Some(\"math.LN2\")",
                "LOG10E Some(DeclIndex(66)) Some(\"math.LOG10E\")",
                "LOG2E Some(DeclIndex(66)) Some(\"math.LOG2E\")",
                "PI Some(DeclIndex(66)) Some(\"math.PI\")",
                "SQRT1_2 Some(DeclIndex(66)) Some(\"math.SQRT1_2\")",
                "SQRT2 Some(DeclIndex(66)) Some(\"math.SQRT2\")",
                "abs Some(DeclIndex(66)) Some(\"math.abs\")",
                "sign Some(DeclIndex(66)) Some(\"math.sign\")",
                "min Some(DeclIndex(66)) Some(\"math.min\")",
                "max Some(DeclIndex(66)) Some(\"math.max\")",
                "floor Some(DeclIndex(66)) Some(\"math.floor\")",
                "ceil Some(DeclIndex(66)) Some(\"math.ceil\")",
                "trunc Some(DeclIndex(66)) Some(\"math.trunc\")",
                "round Some(DeclIndex(66)) Some(\"math.round\")",
                "sqrt Some(DeclIndex(66)) Some(\"math.sqrt\")",
                "sin Some(DeclIndex(66)) Some(\"math.sin\")",
                "cos Some(DeclIndex(66)) Some(\"math.cos\")",
                "tan Some(DeclIndex(66)) Some(\"math.tan\")",
                "asin Some(DeclIndex(66)) Some(\"math.asin\")",
                "acos Some(DeclIndex(66)) Some(\"math.acos\")",
                "atan Some(DeclIndex(66)) Some(\"math.atan\")",
                "atan2 Some(DeclIndex(66)) Some(\"math.atan2\")",
                "exp Some(DeclIndex(66)) Some(\"math.exp\")",
                "log Some(DeclIndex(66)) Some(\"math.log\")",
                "log2 Some(DeclIndex(66)) Some(\"math.log2\")",
                "log10 Some(DeclIndex(66)) Some(\"math.log10\")",
                "cbrt Some(DeclIndex(66)) Some(\"math.cbrt\")",
                "hypot Some(DeclIndex(66)) Some(\"math.hypot\")",
            ]
        "#]]
        .assert_debug_eq(&decls);
        let core = crate::declaration_files()[0].1;
        let parse = canoa_syntax::parse(core);
        let hir = build(FileId(0), core, &parse);
        let DeclKind::Fn(assert) = &hir.summary.decls[1].kind else {
            panic!("`assert` is a function");
        };
        assert!(assert.params[1].has_default);
        assert!(matches!(assert.params[1].ty, TypeText::Optional(_)));
    }

    #[test]
    fn nested_optionals_are_rejected_in_signatures_fields_and_locals() {
        for source in [
            "export fn f(value: int??) {}",
            "type R = { value: int?? }",
            "export fn main() { const value: int?? = null }",
        ] {
            let parse = canoa_syntax::parse(source);
            assert!(parse.errors.is_empty(), "{:?}", parse.errors);
            let hir = build(FileId(10), source, &parse);
            assert_eq!(hir.diagnostics.len(), 1, "{:?}", hir.diagnostics);
            let diagnostic = &hir.diagnostics[0];
            assert_eq!(diagnostic.code, crate::diag::row("nested-optional").0);
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                "int??"
            );
        }
        for source in [
            "export type Bad = { value?: int? }",
            "export type Bad = { inner: { value?: int? } }",
        ] {
            let parse = canoa_syntax::parse(source);
            assert!(parse.errors.is_empty(), "{:?}", parse.errors);
            let hir = build(FileId(10), source, &parse);
            assert_eq!(hir.diagnostics.len(), 1, "{:?}", hir.diagnostics);
            let diagnostic = &hir.diagnostics[0];
            assert_eq!(diagnostic.code, crate::diag::row("nested-optional").0);
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                "value?: int?"
            );
        }
    }

    #[test]
    fn extern_functions_preserve_host_and_inline_metadata() {
        let source = "extern fn host(value: int): int\nextern fn inline(value: int): int { rust``value + `1` `` ts`value + 1` }";
        let parse = canoa_syntax::parse(source);
        assert!(parse.errors.is_empty(), "{:?}", parse.errors);
        let hir = build(FileId(10), source, &parse);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        for (index, (_, item)) in hir.items.iter().enumerate() {
            let ItemKind::Fn { sig, .. } = &item.kind else {
                panic!("extern identity");
            };
            let inline = sig.native.as_deref().expect("an extern function");
            assert_eq!(sig.params.len(), 1);
            assert!(sig.result.is_some());
            let DeclKind::ExternFn {
                sig,
                inline: targets,
                file: None,
            } = &hir.summary.decls[item.decl.unwrap().0 as usize].kind
            else {
                panic!("extern summary");
            };
            assert_eq!(sig.params.len(), 1);
            assert_eq!(
                *targets,
                inline.iter().map(|entry| entry.target).collect::<Vec<_>>()
            );
            assert_eq!(inline.len(), if index == 0 { 0 } else { 2 });
            for entry in inline {
                assert_eq!(
                    &source[entry.span.start as usize..entry.span.end as usize],
                    &*entry.text
                );
            }
            if index == 1 {
                assert_eq!(&*inline[0].text, "value + `1` ");
                assert_eq!(inline[0].target, canoa_base::Target::Rust);
                assert_eq!(&*inline[1].text, "value + 1");
            }
        }
    }

    #[test]
    fn forms_outside_m1_get_one_diagnostic_each() {
        check(
            "extern fn e<T extends Json>(value: T): int\ntype P = { x: int }\nexport fn f(xs: int[], c: char) {\n  const g = (x: int) => x\n  print(null)\n}\n",
            expect![[r#"
                CN4015 boundary-json-constraint `Json`: A `Json` constraint cannot cross the boundary: `e` is an `extern fn`. Pass the JSON text as a `string`.
            "#]],
        );
    }

    #[test]
    fn errors_of_step_1() {
        check(
            "fn f(a, self) {\n  let z: int\n  for (let i of 0..<3) {}\n  lbl: print(1)\n  if (a < 1 < 2) {}\n  -a\n  fn g() {}\n}\nfn h()\nx = 1\n",
            expect![[r#"
                CN2601 missing-parameter-type `a`: Write the type of `a`.
                CN2606 self-position `self`: `self` stands only as the first parameter of a function of an `impl`.
                CN2338 binding-without-value `z`: `z` needs a value: `let z: int = ...`.
                CN2339 for-let `let`: A loop variable is a copy of the element and cannot be `let`.
                  fix Write `const`: 36..39 "const"
                  fix Write `&` to change the elements: 36..40 "&"
                CN2016 label-not-on-loop `lbl`: A label stands only on `for` or `while`.
                  fix Remove the label: 57..62 ""
                CN2322 chained-comparison `a < 1 < 2`: `a < b < c` compares a `bool`. Write `a < b && b < c`.
                  fix Write `a < b && b < c`: 82..82 " && 1"
                CN2614 dropped-value `-a`: This line computes a value and drops it. To continue the line above, end that line with the operator.
                  fix Move `-` to the end of the line above: 90..90 " -", 93..94 ""
                CN2341 local-fn `g`: A `fn` inside a function is not part of Canoa yet. Write a lambda in a `const`, or a private function of the module.
                CN1201 missing-body `fn h()`: A function needs a body: `{ ... }`.
                CN2211 top-level-statement `x = 1`: A module holds declarations. Put this code in `export fn main()`.
                  fix Move the statements into `main`: 117..122 "export fn main() {\n  x = 1\n}"
            "#]],
        );
    }

    #[test]
    fn errors_of_declarations() {
        check(
            "export const twice = (n: int) => n * 2\n@intrinsic(\"x\") fn f() {}\nimpl int {}\n",
            expect![[r#"
                CN2210 exported-lambda `export const twice = (n: int) => n * 2`: An exported function is written with `fn`: `export fn twice(...) { ... }`.
                  fix Write the `fn` form: 0..38 "export fn twice(n: int) { return n * 2 }"
                CN1202 prelude-only-form `@intrinsic("x")`: Only the prelude text can use this form.
                CN2616 impl-foreign-type `int`: `impl` stands in the module that declares `int`. Write a plain function.
            "#]],
        );
    }

    #[test]
    fn a_parse_error_silences_step_1() {
        check("fn f() {\n  x = y = 1\n}\nfn g(): int => 1\n", expect![""]);
    }
}
