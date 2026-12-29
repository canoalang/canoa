//! Completion (`toolchain/editors-and-lsp.md`, section 3.3).
use super::*;
use canoa_base::{FxHashMap, FxHashSet, Target as Language};
use canoa_check::{
    BinOp, Binding, ExpectedTypes, Expr, ExprId, LocalId, Stmt, Ty, TypeData, TypeId, UnOp,
    substitute_ty,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CompletionKind {
    Local,
    Function,
    Type,
    Field,
    Variant,
    Module,
    Keyword,
}

#[derive(Debug)]
pub struct Completion {
    pub label: String,
    pub kind: CompletionKind,
    /// The head line of the target (section 3.4, part 1); `None` for a keyword and a target with no head, and for an
    /// item with an import, whose head `import_head` gives: a project can export thousands of names.
    pub detail: Option<String>,
    /// The range that the label replaces.
    pub edit: Span,
    /// The text that the editor matches against the typed word, when it differs from the label (row 6).
    pub filter: Option<String>,
    /// The declaration whose doc comment `resolve_completion` gives.
    pub def: Option<DefId>,
    /// The type of the value that the item gives here, or that a field takes, with its type arguments.
    pub ty: Option<String>,
    /// The import that a name of another module needs (CD-editors-65).
    pub import: Option<Import>,
    /// The types that the order compares with the expected type: that of the value, and that of a function itself.
    values: Vec<Ty>,
}

/// The head line of the declaration that an item imports.
pub fn import_head(snapshot: &Snapshot, built: &Built, completion: &Completion) -> Option<String> {
    let def = completion.import.as_ref().and(completion.def)?;
    let ctx = Ctx {
        snapshot,
        built,
        file: built.files.first()?,
    };
    head_line(&ctx, &Target::Def(def))
}

/// The import that an item adds to the file.
#[derive(Debug)]
pub struct Import {
    /// The module as the import names it: `./todo`.
    pub from: String,
    /// The place in the text of the snapshot, and the text to insert there.
    pub at: u32,
    pub text: String,
}

/// The doc comment of the declaration of an item (CD-editors-16).
pub fn resolve_completion(
    snapshot: &Snapshot,
    built: &Built,
    completion: &Completion,
) -> Option<String> {
    doc(snapshot, built, completion.def?)
}

/// The answer of a completion.
#[derive(Debug, Default)]
pub struct Completions {
    pub items: Vec<Completion>,
    /// Some names of other modules are left out, and another word can bring them.
    pub incomplete: bool,
    /// The names of another language that the place also takes.
    pub foreign: Option<ForeignPlace>,
}

/// How many items with an import a list has at most.
const IMPORTS: usize = 100;

/// The list of a completion: groups in order, each in the byte order of its labels.
struct List {
    edit: Span,
    items: Vec<Completion>,
    seen: FxHashSet<(String, CompletionKind)>,
    /// The expected type of the expression, for the order.
    wanted: Option<Ty>,
    /// The part of the word before the cursor.
    typed: String,
    incomplete: bool,
    foreign: Option<ForeignPlace>,
}
impl List {
    fn item(&self, label: &str, kind: CompletionKind, detail: Option<String>) -> Completion {
        Completion {
            label: label.into(),
            kind,
            detail,
            edit: self.edit,
            filter: None,
            def: None,
            ty: None,
            import: None,
            values: Vec::new(),
        }
    }
    /// A variant with its leading dot, where a value or a pattern stands.
    fn variant(&self, ctx: &Ctx, def: DefId, index: usize, name: &str) -> Completion {
        Completion {
            filter: Some(name.into()),
            ..self.item(
                &format!(".{name}"),
                CompletionKind::Variant,
                head_line(ctx, &Target::Variant(def, index as u32)),
            )
        }
    }
    fn def(&self, ctx: &Ctx, label: &str, kind: CompletionKind, def: DefId) -> Completion {
        Completion {
            def: Some(def),
            ..self.item(label, kind, head_line(ctx, &Target::Def(def)))
        }
    }
    /// Adds one group. An item whose label and kind equal those of an item before it is left out (CD-editors-14).
    fn group(&mut self, mut group: Vec<Completion>) {
        group.sort_by(|a, b| a.label.cmp(&b.label));
        for item in group {
            if self.seen.insert((item.label.clone(), item.kind)) {
                self.items.push(item);
            }
        }
    }
}

fn def_kind(kind: &DefKind) -> CompletionKind {
    match kind {
        DefKind::Fn { .. } => CompletionKind::Function,
        DefKind::Const(_) | DefKind::Let(_) => CompletionKind::Local,
        _ => CompletionKind::Type,
    }
}
fn is_value_def(kind: &DefKind) -> bool {
    matches!(
        kind,
        DefKind::Fn { .. } | DefKind::Const(_) | DefKind::Let(_)
    )
}
fn is_property(kind: &DefKind) -> bool {
    matches!(kind, DefKind::Fn { marks, .. } if marks.0 & (1 << 4) != 0)
}

impl Completion {
    /// The item with the type of its value. A type that is not known, or that a type argument leaves open, is left out.
    fn typed(mut self, ctx: &Ctx, params: &[TypeParamTy], ty: Ty) -> Self {
        let text = canoa_check::ty_text(&ty, params, ctx.sigs());
        if ty != Ty::Void && !text.contains("{error}") && !text.contains("{foreign}") {
            self.ty = Some(text);
            self.values.push(ty);
        }
        self
    }
    /// The item of a declaration with the type of its value: the result of a function, the type of a constant.
    /// `args` are the type arguments of the receiver.
    fn of_def(self, ctx: &Ctx, params: &[TypeParamTy], args: &[Ty]) -> Self {
        let sigs = ctx.sigs();
        let Some((def, sig)) = self.def.and_then(|def| Some((def, sigs.defs.get(&def)?))) else {
            return self;
        };
        match &sig.kind {
            DefKind::Fn {
                params: takes,
                result,
                is_async,
                ..
            } => {
                let function = Ty::Fn {
                    params: takes.iter().map(|param| param.ty.clone()).collect(),
                    result: Box::new(result.clone()),
                    is_async: *is_async,
                };
                // The value of an async call is not yet its result.
                let mut item = if *is_async {
                    self
                } else {
                    self.typed(ctx, params, substitute_ty(result, args))
                };
                if sig.owner.is_none() {
                    item.values.push(substitute_ty(&function, args));
                }
                item
            }
            DefKind::Const(Some(ty)) | DefKind::Let(Some(ty)) => {
                self.typed(ctx, params, ty.clone())
            }
            DefKind::Const(None) | DefKind::Let(None) if def.file == ctx.file.file => {
                let mut items = ctx.file.hir.items.iter();
                let types = &ctx.file.types;
                match items.find(|(_, item)| item.decl == Some(def.decl)) {
                    Some((item, _)) => {
                        let ty = canoa_check::type_tree(&types.types, types.items[item]);
                        self.typed(ctx, params, ty)
                    }
                    None => self,
                }
            }
            _ => self,
        }
    }
}

/// Whether the place of the type `want` takes a value of the type `got` (TYP8), for the order of the list.
fn fits(got: &Ty, want: &Ty) -> bool {
    match (got, want) {
        (Ty::Error | Ty::Never | Ty::Foreign, _) => false,
        (Ty::Int, Ty::Float) => true,
        (Ty::Optional(got), Ty::Optional(want)) => fits(got, want),
        (got, Ty::Optional(want)) => fits(got, want),
        // A function may leave out the last parameters, and a call can leave the result of a callback open.
        (
            Ty::Fn {
                params: takes,
                result,
                is_async,
            },
            Ty::Fn {
                params: gets,
                result: wanted,
                is_async: waits,
            },
        ) => {
            is_async == waits
                && gets.starts_with(takes)
                && (result == wanted || matches!(**wanted, Ty::Error))
        }
        // The place may leave a type argument open, as the error type of the value after `try`.
        (Ty::Named(got, args), Ty::Named(want, wanted)) => {
            got == want
                && (args.iter().zip(wanted)).all(|(arg, want)| arg == want || *want == Ty::Error)
        }
        _ => got == want,
    }
}

/// `ty` without its outer `?`.
fn required(ty: Ty) -> Ty {
    match ty {
        Ty::Optional(inner) => *inner,
        ty => ty,
    }
}

/// The type that the place of the expression at `span` expects (CD-editors-15).
fn expected(ctx: &Ctx, span: Span) -> Option<Ty> {
    expected_and_present(ctx, span).0
}

/// `expected`, and the optional locals that are not `null` there.
fn expected_and_present(ctx: &Ctx, span: Span) -> (Option<Ty>, Vec<(BodyId, LocalId)>) {
    match (ctx.snapshot).expected_types(ctx.built, ctx.file, span) {
        Some(types) => (expected_in(ctx, span, &types), types.present),
        None => (None, Vec::new()),
    }
}

fn expected_in(ctx: &Ctx, span: Span, wanted: &ExpectedTypes) -> Option<Ty> {
    let known = |ty: &Ty| !matches!(ty, Ty::Error | Ty::Void | Ty::Foreign);
    let found = exprs_at(ctx.file, span);
    let from_place = found.iter().find_map(|(body, expr)| {
        let ty = wanted.bodies[*body][*expr]?;
        Some(canoa_check::type_tree(&wanted.types, ty)).filter(known)
    });
    // The checker reads an operand of a comparison and a condition alone. The other operand gives the type of the first,
    // and a condition is a `bool`.
    from_place.or_else(|| {
        found.iter().find_map(|(body, at)| {
            let declared = &ctx.file.hir.bodies[*body];
            let types = &ctx.file.types;
            let ty = |expr: ExprId| {
                Some(canoa_check::type_tree(
                    &types.types,
                    types.bodies[*body].exprs[expr],
                ))
                .filter(known)
            };
            let condition = declared.stmts.iter().any(|(_, stmt)| {
                matches!(stmt, Stmt::If { cond, .. } | Stmt::While { cond, .. } if cond == at)
            });
            if condition {
                return Some(Ty::Bool);
            }
            declared.exprs.iter().find_map(|(_, expr)| match expr {
                Expr::Binary(
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
                    left,
                    right,
                ) if left == at || right == at => ty(if left == at { *right } else { *left }),
                Expr::Binary(BinOp::And | BinOp::Or, left, right) if left == at || right == at => {
                    Some(Ty::Bool)
                }
                Expr::Unary(UnOp::Not, cond) | Expr::Cond { cond, .. } if cond == at => {
                    Some(Ty::Bool)
                }
                _ => None,
            })
        })
    })
}

/// The first operand of an expression, without its parentheses, which the expressions of a body do not have.
fn operand(parse: &Parse, expr: NodeId) -> Option<NodeId> {
    let mut first = children(parse, expr).first().copied()?;
    while parse.tree.node(first).kind == K::ParenExpr {
        first = children(parse, first).first().copied()?;
    }
    Some(first)
}

/// The name that `repair` writes. No item shows it.
pub(super) const MISSING: &str = "__completion";

/// The text that a completion at `at` inserts into a copy of the file, and where, so that the place holds a name: a name
/// where the word is empty, and the dot of a variant after `is`. A pattern above `.Empty` also gets its comma, because
/// the two lines are one path otherwise. The name of a field of a record literal gets a longer name, so that a type
/// that only the literal gives does not look like a type that has the field. `None` inside a comment or a literal, and where nothing
/// is missing.
pub fn repair(parse: &Parse, text: &str, at: u32) -> Option<(u32, &'static str)> {
    if inside(parse, text, at).is_some() {
        // The fences of an empty raw text read as one longer fence.
        return crate::foreign::empty_raw(parse, text, at).then_some((at, MISSING));
    }
    let word = word_range(parse, at);
    let left = left_token(parse, word.start).map(|left| parse.tokens.kind(left));
    let nodes = |token| ancestors(parse, token).into_iter();
    let starts = |token, kind| {
        nodes(token)
            .any(|id| parse.tree.node(id).kind == kind && tokens_of(parse, id).start == token)
    };
    if left != Some(K::IsKw) {
        let next = (0..parse.tokens.len())
            .skip_while(|token| parse.tokens.span(*token).start < word.end.max(at))
            .find(|token| !is_trivia(parse.tokens.kind(*token)))
            .filter(|token| parse.tokens.kind(*token) == K::Dot)
            .filter(|token| parse.tokens.span(*token).start > word.end);
        let named = token_at(parse, word.start).filter(|_| !word.is_empty());
        if next.is_some_and(|dot| starts(named.unwrap_or(dot), K::VariantPattern)) {
            return Some(if named.is_some() {
                (word.end, ",")
            } else {
                (at, "__completion,")
            });
        }
        if named.is_some_and(|name| starts(name, K::RecordField)) {
            return Some((word.end, MISSING));
        }
    }
    match (left == Some(K::IsKw), word.is_empty()) {
        (true, true) => Some((at, ".__completion")),
        (true, false) => Some((word.start, ".")),
        (false, true) => Some((at, MISSING)),
        (false, false) => None,
    }
}

/// The completions at `at` (CD-editors-14). `file` may be the file of a repaired text (`repair`); the word range and the edits come from the text of the snapshot.
pub fn completion(snapshot: &Snapshot, built: &Built, file: &FileResult, at: u32) -> Completions {
    let ctx = Ctx {
        snapshot,
        built,
        file,
    };
    let (original, text) = match snapshot.parse(file.file) {
        Some(parse) => (parse, snapshot.text(file.file)),
        None => (file.parse.clone(), file.hir.text.clone()),
    };
    let word = word_range(&original, at);
    let mut list = List {
        edit: word,
        items: Vec::new(),
        seen: FxHashSet::default(),
        wanted: None,
        typed: text[word.start.min(at) as usize..at as usize].to_owned(),
        incomplete: false,
        foreign: None,
    };
    offer(&ctx, &original, &text, word, at, &mut list);
    // The values of the expected type come first; the order stays inside both parts.
    if let Some(wanted) = &list.wanted {
        // What needs an import stays after all that the file can already name.
        let other = |item: &Completion| {
            let fit = item.values.iter().any(|ty| fits(ty, wanted));
            (item.import.is_some(), !fit)
        };
        list.items.sort_by_key(other);
    }
    // The heads come from the repaired text.
    // After `_` the name of `repair` is longer.
    list.items.retain(|item| !item.label.contains(MISSING));
    for text in (list.items.iter_mut()).flat_map(|item| [&mut item.detail, &mut item.ty]) {
        if let Some(text) = text.as_mut().filter(|text| text.contains(MISSING)) {
            *text = text.replace(MISSING, "").trim_end().into();
        }
    }
    Completions {
        items: list.items,
        incomplete: list.incomplete,
        foreign: list.foreign,
    }
}

/// The token of the original text that `at` stands inside, for rows 1, 2 and 6: a line comment and a literal with
/// no closing quote also hold their end.
fn inside(parse: &Parse, text: &str, at: u32) -> Option<u32> {
    let tokens = &parse.tokens;
    let after = tokens.starts[..tokens.len() as usize].partition_point(|start| *start < at);
    let token = after.checked_sub(1)? as u32;
    let span = tokens.span(token);
    let kind = tokens.kind(token);
    let open = || {
        let literal = &text[span.start as usize..span.end as usize];
        literal.len() < 2 || !literal.ends_with(&literal[..1])
    };
    let held = at < span.end
        || kind == K::LineComment
        || (matches!(kind, K::StringLit | K::CharLit) && open());
    (held
        && matches!(
            kind,
            K::LineComment
                | K::BlockComment
                | K::DocComment
                | K::IntLit
                | K::FloatLit
                | K::CharLit
                | K::StringLit
                | K::TemplateText
                | K::RawText
                | K::AttributeText
        ))
    .then_some(token)
}

/// The context of `at` from the tree (the table of section 3.3), and its offers.
fn offer(ctx: &Ctx, original: &Parse, text: &str, word: Span, at: u32, list: &mut List) {
    if let Some(token) = inside(original, text, at) {
        let tokens = &original.tokens;
        let span = tokens.span(token);
        if tokens.kind(token) == K::StringLit {
            let owner = ancestors(original, token).first().copied();
            let owner_kind = owner.map(|id| original.tree.node(id).kind);
            if matches!(
                owner_kind,
                Some(K::ImportDecl | K::ExportFromDecl | K::ExternFile)
            ) {
                let literal = &text[span.start as usize..span.end as usize];
                let end = if literal.len() > 1 && literal.ends_with('"') {
                    span.end - 1
                } else {
                    span.end
                };
                list.edit = Span::new(span.start + 1, end);
                let typed =
                    &text[list.edit.start as usize..(at as usize).max(list.edit.start as usize)];
                if owner_kind == Some(K::ExternFile) {
                    list.foreign = Some(ForeignPlace {
                        // The files of every target count.
                        target: canoa_base::Target::Ts,
                        edit: list.edit,
                        names: ForeignNames::Files {
                            typed: typed.into(),
                        },
                    });
                    return;
                }
                if let Some((target, typed)) = canoa_check::foreign_specifier(typed) {
                    let prefix = typed.len() as u32;
                    list.foreign = Some(ForeignPlace {
                        target,
                        edit: Span::new(at - prefix, end),
                        names: ForeignNames::Modules {
                            typed: typed.into(),
                        },
                    });
                    return;
                }
                return module_paths(ctx, list);
            }
            if let Some(def) = raw_enum(ctx, span) {
                list.edit = span;
                return raw_values(ctx, def, list);
            }
        }
        if tokens.kind(token) == K::RawText
            && let Some((mut place, names)) = crate::foreign::raw_place(ctx, at)
        {
            if crate::foreign::empty_raw(original, text, at) {
                place.edit = Span::new(at, at);
            }
            list.edit = place.edit;
            let names = names.into_iter();
            let group = names.map(|(name, detail)| list.item(&name, CompletionKind::Local, detail));
            let group = group.collect();
            list.group(group);
            list.foreign = Some(place);
        }
        return;
    }
    let parse = &ctx.file.parse;
    let tokens = &parse.tokens;
    let pos = word.start;
    let left = left_token(parse, pos);
    let kind = left.map(|left| tokens.kind(left));
    let owner = left.and_then(|left| ancestors(parse, left).first().copied());
    let owner_kind = owner.map(|id| parse.tree.node(id).kind);
    // Row 3: inside the braces of an import clause.
    if let Some(import) = left.and_then(|left| {
        let mut nodes = ancestors(parse, left).into_iter();
        nodes.find(|id| parse.tree.node(*id).kind == K::ImportDecl)
    }) {
        let kids = children(parse, import);
        let own = |kind: K| {
            tokens_of(parse, import).find(|token| {
                tokens.kind(*token) == kind
                    && !kids
                        .iter()
                        .any(|child| tokens_of(parse, *child).contains(token))
            })
        };
        if own(K::LBrace).is_some_and(|open| tokens.span(open).end <= at)
            && own(K::RBrace).is_none_or(|close| at <= tokens.span(close).start)
        {
            return import_names(ctx, import, word, list);
        }
    }
    // Rows 4 and 5: after `.` or `?.`.
    if matches!(kind, Some(K::Dot | K::QuestionDot))
        && let Some(owner) = owner
    {
        match parse.tree.node(owner).kind {
            K::MemberExpr => {
                list.wanted = expected(ctx, node_span(parse, owner));
                let receiver = operand(parse, owner);
                if let Some(receiver) = receiver {
                    members(ctx, node_span(parse, receiver), list);
                }
                return;
            }
            K::VariantExpr | K::VariantPattern if kind == Some(K::Dot) => {
                let def = if parse.tree.node(owner).kind == K::VariantPattern {
                    pattern_enum(ctx, owner)
                } else {
                    expected(ctx, node_span(parse, owner)).and_then(|ty| enum_of(ctx, ty))
                };
                if let Some(def) = def
                    && let Some(DefKind::Enum { variants, .. }) =
                        ctx.sigs().defs.get(&def).map(|sig| &sig.kind)
                {
                    let group = (variants.iter().enumerate())
                        .map(|(index, variant)| {
                            let target = Target::Variant(def, index as u32);
                            list.item(
                                &variant.name,
                                CompletionKind::Variant,
                                head_line(ctx, &target),
                            )
                        })
                        .collect();
                    list.group(group);
                }
                return;
            }
            _ => {}
        }
    }
    let named = token_at(parse, pos).map(|token| (token, ancestors(parse, token)));
    // Row 10: the name of a field of a record literal or of a record pattern.
    if let Some((token, nodes)) = &named
        && let Some(&field) = nodes.iter().find(|id| {
            matches!(parse.tree.node(**id).kind, K::RecordField | K::FieldPattern)
                && tokens_of(parse, **id).start == *token
        })
        && let Some(record) = parent(parse, field)
        && record_fields(ctx, record, field, list)
    {
        return;
    }
    // Row 11: a pattern with no dot yet.
    if let Some((_, nodes)) = &named
        && let Some(&pattern) = nodes.first()
        && match parse.tree.node(pattern).kind {
            K::BindPattern => true,
            K::VariantPattern => kind == Some(K::IsKw),
            _ => false,
        }
        && tested(parse, pattern)
        && let Some(def) = pattern_enum(ctx, pattern)
    {
        return patterns(ctx, pattern, def, list);
    }
    // Row 7: a place where the grammar reads a type.
    let in_path = || {
        let token = token_at(parse, pos).filter(|_| !word.is_empty());
        let mut nodes = token
            .map(|token| ancestors(parse, token))
            .unwrap_or_default()
            .into_iter();
        nodes.any(|id| parse.tree.node(id).kind == K::PathType)
    };
    let type_place = match kind {
        Some(K::Colon) => matches!(
            owner_kind,
            Some(
                K::Param
                    | K::FieldDecl
                    | K::PayloadField
                    | K::ConstDecl
                    | K::LetDecl
                    | K::FnDecl
                    | K::LambdaExpr
            )
        ),
        Some(K::ExtendsKw) => true,
        Some(K::AsKw) => owner_kind == Some(K::AsExpr),
        Some(K::Lt | K::Comma) => owner_kind == Some(K::TypeArgList),
        Some(K::Eq) => owner_kind == Some(K::TypeDecl),
        Some(K::Dot) => owner_kind == Some(K::PathType),
        _ => false,
    };
    // After `m.`, the types of the module.
    if let Some(left) = left
        && kind == Some(K::Dot)
        && (type_place || in_path())
    {
        let alias = tokens.span(left - 1);
        let alias = &ctx.file.hir.text[alias.start as usize..alias.end as usize];
        let imports = crate::foreign::foreign_imports(&ctx.file.hir, Language::Ts);
        let mut imports = imports.iter();
        if let Some((module, ..)) = imports.find(|(_, name, local)| *name == "*" && *local == alias)
        {
            list.foreign = Some(ForeignPlace {
                target: Language::Ts,
                edit: word,
                names: ForeignNames::Types {
                    module: module.to_string(),
                },
            });
            return;
        }
        return module_members(ctx, alias, &[], is_type_def, list);
    }
    if type_place || in_path() {
        // Row 7a: after `as`, the names of the TypeScript imports stand for types (interop, section 6.2).
        if kind == Some(K::AsKw) {
            let imports = crate::foreign::foreign_imports(&ctx.file.hir, Language::Ts);
            let named = imports.iter().map(|(module, name, local)| {
                let kind = if *name == "*" {
                    CompletionKind::Module
                } else {
                    CompletionKind::Type
                };
                list.item(local, kind, Some(format!("from \"ts:{module}\"")))
            });
            let named = named.collect();
            list.group(named);
        }
        let [params, module, prelude, primitives, aliases] = type_names(ctx, list, pos);
        for group in [params, module, prelude, primitives, aliases] {
            list.group(group);
        }
        return not_imported(ctx, word, text.len() as u32, &[], false, list);
    }
    // Row 8: the start of an item.
    let newline = |left: Option<u32>| {
        left.is_none_or(|left| {
            tokens.kind(left) == K::Semicolon
                || (left + 1..tokens.len())
                    .take_while(|token| tokens.span(*token).start < pos)
                    .any(|token| tokens.kind(token) == K::Newline)
        })
    };
    let container = (parse.tree.nodes.iter().enumerate())
        .map(|(id, _)| NodeId(id as u32))
        .filter(|id| {
            let span = node_span(parse, *id);
            span.start < pos && pos < span.end
        })
        .min_by_key(|id| (node_span(parse, *id).len(), id.0))
        .unwrap_or(parse.tree.root());
    let in_impl = |id: NodeId| match parse.tree.node(id).kind {
        K::Root => Some(false),
        K::ImplDecl => Some(true),
        K::DirectiveBody => {
            let branch = parent(parse, id)?;
            match parent(parse, branch).map(|id| parse.tree.node(id).kind) {
                Some(K::Root) | None => Some(false),
                Some(K::ImplDecl) => Some(true),
                _ => None,
            }
        }
        _ => None,
    };
    if let Some(in_impl) = in_impl(container) {
        if newline(left) {
            let words: &[&str] = if in_impl {
                &["fn", "async", "#if"]
            } else {
                &[
                    "import", "export", "public", "extern", "async", "fn", "type", "enum", "impl",
                    "const", "let", "test", "#if",
                ]
            };
            let group = words
                .iter()
                .map(|word| list.item(word, CompletionKind::Keyword, None))
                .collect();
            list.group(group);
        }
        return;
    }
    // Row 9: anywhere else in a body.
    let hir = &ctx.file.hir;
    let body = hir.bodies.iter().find_map(|(id, body)| {
        let span = hir.index.bodies[id].exprs[body.root];
        let open = !matches!(body.exprs[body.root], Expr::Block(_))
            || !hir.text[..span.end as usize].ends_with('}');
        (span.start < pos && (pos < span.end || (pos == span.end && open))
            || (pos == span.start && !matches!(body.exprs[body.root], Expr::Block(_))))
        .then_some(id)
    });
    if let Some(body) = body {
        let statement = newline(left) || (kind == Some(K::LBrace) && owner_kind == Some(K::Block));
        let mut present = Vec::new();
        if let Some((token, _)) = named {
            (list.wanted, present) = expected_and_present(ctx, tokens.span(token));
        }
        expression(ctx, body, kind, statement, pos, &present, list);
        not_imported(
            ctx,
            word,
            text.len() as u32,
            ctx.body_params(body),
            true,
            list,
        );
    }
}

/// The names that the modules of the build unit export and that this file does not import yet, and the `std` name
/// spaces, each with its import (CD-editors-65). `word` is the word range in the text of the snapshot, `length`
/// the length of that text. A list has at most `IMPORTS` of them, and where a value stands and no word is typed, only
/// those that fit the expected type.
fn not_imported(
    ctx: &Ctx,
    word: Span,
    length: u32,
    own: &[TypeParamTy],
    values: bool,
    list: &mut List,
) {
    let kind = |kind: &DefKind| is_type_def(kind) || values && is_value_def(kind);
    let sigs = ctx.sigs();
    let file = ctx.file.file;
    // `m.x` of a module alias is no name that the file imports.
    let scope = sigs.scopes.get(&file).into_iter().flatten();
    let scope: Vec<_> = scope
        .filter(|(name, _)| !name.contains(['.', '[']))
        .collect();
    let taken: FxHashSet<String> = (list.items.iter().map(|item| item.label.clone()))
        .chain(scope.iter().map(|(name, _)| name.to_string()))
        .collect();
    let bindings = scope.iter().flat_map(|(_, all)| *all);
    let (mut defs, mut modules) = (FxHashSet::default(), FxHashSet::default());
    for binding in bindings {
        match binding {
            Binding::Def(def) => drop(defs.insert(*def)),
            Binding::Module(module) => drop(modules.insert(*module)),
            _ => {}
        }
    }
    let place = ImportPlace::new(ctx, word, length);
    let braces = place.braces(ctx);
    let sources: FxHashMap<FileId, (String, Option<u32>)> = (ctx.snapshot.source_files().iter())
        .filter_map(|&target| {
            Some((
                target,
                (specifier(ctx, target)?, braces.get(&target).copied()),
            ))
        })
        .collect();
    let mut found = Vec::new();
    for (&def, sig) in &sigs.defs {
        let Some((from, braces)) = sources.get(&def.file) else {
            continue;
        };
        if !exported(sigs, def)
            || !kind(&sig.kind)
            || defs.contains(&def)
            || taken.contains(&*sig.name)
        {
            continue;
        }
        let mut item = Completion {
            def: Some(def),
            ..list.item(&sig.name, def_kind(&sig.kind), None)
        }
        .of_def(ctx, own, &[]);
        item.import = Some(match braces {
            Some(at) => Import {
                from: from.clone(),
                at: *at,
                text: format!(", {}", sig.name),
            },
            None => place.line(from, &format!("{{ {} }}", sig.name)),
        });
        found.push(item);
    }
    for (id, (path, _)) in canoa_check::declaration_files().iter().enumerate() {
        let module = FileId(id as u32);
        let name = (path.strip_prefix("canoa:std/")).and_then(|path| path.strip_suffix(".canoa"));
        let Some(name) = name.filter(|name| !taken.contains(*name) && !modules.contains(&module))
        else {
            continue;
        };
        let mut item = list.item(name, CompletionKind::Module, None);
        item.import = Some(place.line(&format!("std:{name}"), &format!("* as {name}")));
        found.push(item);
    }
    // A name can match the word when it has its letters in their order, as in the editors.
    let all = found.len();
    let typed = list.typed.to_lowercase();
    let fit = |item: &Completion| {
        let wanted = list.wanted.as_ref();
        wanted.is_some_and(|wanted| item.values.iter().any(|ty| fits(ty, wanted)))
    };
    found.retain(|item| {
        if list.typed.is_empty() {
            return !values || fit(item);
        }
        crate::matches_word(&item.label, &typed)
    });
    found.sort_by_cached_key(|item| {
        let start = item.label.to_lowercase().starts_with(&typed);
        let same = item.label.starts_with(&list.typed);
        let from = item.import.as_ref().map(|import| import.from.clone());
        let whole = item.label == list.typed;
        (!whole, !start, !fit(item), !same, item.label.clone(), from)
    });
    found.truncate(IMPORTS);
    list.incomplete = found.len() < all;
    list.items.extend(found);
}

/// Whether other modules can import the declaration by its name.
fn exported(sigs: &Signatures, def: DefId) -> bool {
    sigs.defs.get(&def).is_some_and(|sig| {
        sig.owner.is_none()
            && sig.vis != Vis::Private
            && !sigs.twins.contains_key(&def)
            && !matches!(sig.kind, DefKind::Impl { .. })
            && !sig.name.starts_with('[')
    })
}

/// Where the file takes a new import. The offsets are those of the text of the snapshot.
struct ImportPlace {
    at: u32,
    before: &'static str,
    after: &'static str,
    word: Span,
    /// How much longer the repaired text is.
    longer: u32,
}
impl ImportPlace {
    /// After the last import of the top level, else above the first declaration and its comments.
    fn new(ctx: &Ctx, word: Span, length: u32) -> Self {
        let parse = &ctx.file.parse;
        let text = &ctx.file.hir.text;
        let longer = text.len() as u32 - length;
        let crlf = text.contains("\r\n");
        let mut place = Self {
            at: if text.starts_with('\u{feff}') { 3 } else { 0 },
            before: "",
            after: "",
            word,
            longer,
        };
        let last = children(parse, parse.tree.root())
            .into_iter()
            .rfind(|id| parse.tree.node(*id).kind == K::ImportDecl);
        if let Some(last) = last {
            let end = node_span(parse, last).end;
            let line = text[end as usize..].lines().next().unwrap_or("");
            let rest = line.trim_start();
            let rest = (rest.strip_prefix("/*"))
                .and_then(|comment| comment.split_once("*/"))
                .map_or(rest, |(_, rest)| rest.trim_start());
            let end = if rest.is_empty() || rest.starts_with("//") {
                end + line.len() as u32
            } else {
                place.after = ";";
                end
            };
            place.before = if crlf { "\r\n" } else { "\n" };
            place.at = place.original(end);
        } else {
            place.after = if crlf { "\r\n\r\n" } else { "\n\n" };
        }
        place
    }
    /// The offset in the text of the snapshot of an offset outside the word.
    fn original(&self, offset: u32) -> u32 {
        if offset > self.word.start {
            offset - self.longer
        } else {
            offset
        }
    }
    fn line(&self, from: &str, clause: &str) -> Import {
        let (before, after) = (self.before, self.after);
        Import {
            from: from.into(),
            at: self.at,
            text: format!("{before}import {clause} from \"{from}\"{after}"),
        }
    }
    /// The end of the last name in the braces of each import of a module at the top level.
    fn braces(&self, ctx: &Ctx) -> FxHashMap<FileId, u32> {
        let parse = &ctx.file.parse;
        let imports = ctx.file.hir.index.imports.iter().enumerate();
        let sites: FxHashMap<Span, usize> = imports.map(|(id, site)| (site.whole, id)).collect();
        // The index has the re-exports too.
        let nodes = children(parse, parse.tree.root())
            .into_iter()
            .filter(|id| parse.tree.node(*id).kind == K::ImportDecl);
        let found = nodes.filter_map(|id| {
            let index = *sites.get(&node_span(parse, id))?;
            let target = ctx.snapshot.import_target(ctx.file.file, index)?;
            let canoa_check::ImportTarget::Module(module) = target else {
                return None;
            };
            let mut names = children(parse, id).into_iter();
            let last = names.rfind(|name| parse.tree.node(*name).kind == K::ImportSpec)?;
            Some((*module, self.original(node_span(parse, last).end)))
        });
        found.collect()
    }
}

/// The module `target` as MOD1 writes it from this file; `None` for the file itself and for a module that it cannot
/// import.
fn specifier(ctx: &Ctx, target: FileId) -> Option<String> {
    let snapshot = ctx.snapshot;
    let file = ctx.file.file;
    if target == file {
        return None;
    }
    let source = snapshot.package_index(file);
    let path = snapshot.path(target);
    let path = (path.strip_suffix(".cn")).or_else(|| path.strip_suffix(".canoa"))?;
    let package = snapshot.package_index(target);
    if package == source {
        return Some(crate::moves::relative_module(snapshot.path(file), path));
    }
    let project = snapshot.project();
    let (from, to) = (source?, package?);
    let (name, _) = project.packages[from].deps.iter().find(|(_, p)| *p == to)?;
    let folder = project.packages[to].source.as_ref();
    let module = (path.strip_prefix(folder))
        .and_then(|path| path.strip_prefix('/'))
        .unwrap_or(path);
    Some(format!("{name}/{module}"))
}

/// Row 2: the modules of the build unit as MOD1 writes them from this file, then the `std` modules, and the prefixes of
/// the targets of the project.
fn module_paths(ctx: &Ctx, list: &mut List) {
    let module = |target: FileId| head_line(ctx, &Target::Module(target));
    let modules = (ctx.snapshot.source_files().iter())
        .filter_map(|&target| {
            let specifier = specifier(ctx, target)?;
            Some(list.item(&specifier, CompletionKind::Module, module(target)))
        })
        .collect();
    list.group(modules);
    let files = canoa_check::declaration_files().iter().enumerate();
    let std = files
        .filter_map(|(id, (path, _))| {
            let name = path.strip_prefix("canoa:std/")?.strip_suffix(".canoa")?;
            let detail = module(FileId(id as u32));
            Some(list.item(&format!("std:{name}"), CompletionKind::Module, detail))
        })
        .collect();
    list.group(std);
    let targets = ctx.snapshot.project().targets.iter();
    let targets = targets
        .map(|row| {
            let word = row.target.word();
            let detail = Some(format!("a module of the target `{word}`"));
            list.item(&format!("{word}:"), CompletionKind::Module, detail)
        })
        .collect();
    list.group(targets);
}

/// Row 3: the exported names of the import target that the braces do not list yet; the name at the word is not
/// listed yet.
fn import_names(ctx: &Ctx, import: NodeId, word: Span, list: &mut List) {
    let hir = &ctx.file.hir;
    let parse = &ctx.file.parse;
    let span = node_span(parse, import);
    let Some(index) = (hir.index.imports.iter()).position(|site| site.whole == span) else {
        return;
    };
    let src = ctx.this();
    let listed: FxHashSet<&str> = children(parse, import)
        .into_iter()
        .filter(|spec| {
            let span = node_span(parse, *spec);
            parse.tree.node(*spec).kind == K::ImportSpec
                && (word.is_empty() || !(span.start <= word.start && word.end <= span.end))
        })
        .filter_map(|spec| src.name(spec).map(|(_, name)| name))
        .filter(|name| *name != MISSING)
        .collect();
    // A package that is not installed, and a file that is not there yet, still say which language is asked.
    let spec = hir.summary.imports.get(index).map(|import| &*import.spec);
    if let Some((target, module)) = spec.and_then(canoa_check::foreign_specifier) {
        list.foreign = Some(ForeignPlace {
            target,
            edit: word,
            names: ForeignNames::Module {
                name: module.into(),
                listed: listed.iter().map(|name| name.to_string()).collect(),
            },
        });
        return;
    }
    let Some(canoa_check::ImportTarget::Module(module)) =
        ctx.snapshot.import_target(ctx.file.file, index)
    else {
        return;
    };
    let module = *module;
    let sigs = ctx.sigs();
    let own = (sigs.defs.iter()).filter(|(def, _)| def.file == module && exported(sigs, **def));
    let reexports = sigs.reexports.get(&module).into_iter().flatten();
    let defs = own
        .map(|(def, _)| *def)
        .chain(reexports.map(|(def, _)| *def));
    let group = defs
        .filter_map(|def| {
            let sig = sigs.defs.get(&def)?;
            (!listed.contains(&*sig.name))
                .then(|| list.def(ctx, &sig.name, def_kind(&sig.kind), def))
        })
        .collect();
    list.group(group);
}

/// The expressions of the file whose span is `span`, those with a `res` first.
pub(super) fn exprs_at(file: &FileResult, span: Span) -> Vec<(BodyId, ExprId)> {
    let mut found = Vec::new();
    for (body, spans) in file.hir.index.bodies.iter() {
        for (expr, at) in spans.exprs.iter() {
            if *at == span {
                found.push((body, expr));
            }
        }
    }
    found.sort_by_key(|(body, expr)| file.types.bodies[*body].res[*expr].is_none());
    found
}

/// Whether `owner` is an `impl` of the type or name space `def`.
fn impl_of(sigs: &Signatures, owner: DefId, def: DefId) -> bool {
    let (Some(block), Some(of)) = (sigs.defs.get(&owner), sigs.defs.get(&def)) else {
        return false;
    };
    let DefKind::Impl { target, .. } = &block.kind else {
        return false;
    };
    owner == def
        || matches!(target, Some(Ty::Named(named, _)) if *named == def)
        || (matches!(of.kind, DefKind::Impl { .. })
            && block.name == of.name
            && owner.file.is_declaration() == def.file.is_declaration())
}

/// Whether the `impl` with this target holds the methods of a value of type `ty`.
fn same_head(target: &Ty, ty: &TypeData) -> bool {
    match (target, ty) {
        (Ty::Named(a, _), TypeData::Named(b, _)) => a == b,
        (Ty::Fixed(a), TypeData::Fixed(b)) => a == b,
        (Ty::Array(_), TypeData::Array(_))
        | (Ty::Set(_), TypeData::Set(_))
        | (Ty::Map(..), TypeData::Map(..))
        | (Ty::Bool, TypeData::Bool)
        | (Ty::Int, TypeData::Int)
        | (Ty::Float, TypeData::Float)
        | (Ty::Char, TypeData::Char)
        | (Ty::String, TypeData::String)
        | (Ty::Bytes, TypeData::Bytes)
        | (Ty::TextWriter, TypeData::TextWriter)
        | (Ty::Range, TypeData::Range) => true,
        _ => false,
    }
}

/// The exported declarations of the module that `alias` names.
fn module_members(
    ctx: &Ctx,
    alias: &str,
    own: &[TypeParamTy],
    kind: impl Fn(&DefKind) -> bool,
    list: &mut List,
) {
    let sigs = ctx.sigs();
    let scope = sigs.scopes.get(&ctx.file.file).into_iter().flatten();
    let group = scope
        .filter_map(|(name, bindings)| {
            let (module, name) = name.split_once('.')?;
            let Some(Binding::Def(def)) = bindings.first() else {
                return None;
            };
            let sig = sigs.defs.get(def)?;
            (module == alias && kind(&sig.kind)).then(|| {
                let item = list.def(ctx, name, def_kind(&sig.kind), *def);
                item.of_def(ctx, own, &[])
            })
        })
        .collect();
    list.group(group);
}

/// Row 4: the members of the receiver (the lookup of `q.name`, `types-and-checking.md`, section 3.7).
fn members(ctx: &Ctx, receiver: Span, list: &mut List) {
    let Some(&(body, expr)) = exprs_at(ctx.file, receiver).first() else {
        return;
    };
    let sigs = ctx.sigs();
    let types = &ctx.file.types;
    let body_types = &types.bodies[body];
    let own = ctx.body_params(body);
    let tree = |ty: TypeId| canoa_check::type_tree(&types.types, ty);
    let visible = |def: &DefId, sig: &canoa_check::DefSig| {
        def.file == ctx.file.file || def.file.is_declaration() || sig.vis != Vis::Private
    };
    match body_types.res[expr] {
        // 1. A module alias: the exported declarations of the module.
        Some(Res::Module(_)) => {
            let alias = &ctx.file.hir.text[receiver.start as usize..receiver.end as usize];
            module_members(ctx, alias, own, |_| true, list);
        }
        // 2. A type or a name space: its variants, `from` and `all`, its static functions and constants.
        Some(Res::Def(def))
            if sigs.defs.get(&def).is_some_and(|sig| {
                is_type_def(&sig.kind) || matches!(sig.kind, DefKind::Impl { .. })
            }) =>
        {
            if let DefKind::Enum { variants, raw, .. } = &sigs.defs[&def].kind {
                let group = (variants.iter().enumerate())
                    .map(|(index, variant)| {
                        let target = Target::Variant(def, index as u32);
                        list.item(
                            &variant.name,
                            CompletionKind::Variant,
                            head_line(ctx, &target),
                        )
                    })
                    .collect();
                list.group(group);
                if raw.is_some() {
                    let group = vec![
                        list.item("all", CompletionKind::Field, None),
                        list.item("from", CompletionKind::Function, None),
                    ];
                    list.group(group);
                }
            }
            let (mut functions, mut constants) = (Vec::new(), Vec::new());
            for (member, sig) in &sigs.defs {
                if !sig.owner.is_some_and(|owner| impl_of(sigs, owner, def))
                    || !visible(member, sig)
                {
                    continue;
                }
                match sig.kind {
                    DefKind::Fn { receiver: None, .. } => {
                        let item = list.def(ctx, &sig.name, CompletionKind::Function, *member);
                        functions.push(item.of_def(ctx, own, &[]));
                    }
                    DefKind::Const(_) | DefKind::Let(_) => {
                        let item = list.def(ctx, &sig.name, CompletionKind::Field, *member);
                        constants.push(item.of_def(ctx, own, &[]));
                    }
                    _ => {}
                }
            }
            list.group(functions);
            list.group(constants);
        }
        // 3. A value: its fields, the payload fields of its variant or `raw`, then its methods.
        _ => {
            let mut ty = body_types.exprs[expr];
            if let TypeData::Optional(inner) = types.types[ty] {
                ty = inner;
            }
            let data = &types.types[ty];
            // The type arguments of the receiver, in the order of the type parameters of its `impl` blocks.
            let args: Vec<Ty> = match data {
                TypeData::Named(_, args) => args.iter().map(|ty| tree(*ty)).collect(),
                TypeData::Array(ty) | TypeData::Set(ty) => vec![tree(*ty)],
                TypeData::Map(key, value) => vec![tree(*key), tree(*value)],
                _ => Vec::new(),
            };
            // The detail of a field is its head line with the type arguments written in.
            let field = |list: &List, owner: &str, name: &str, ty: &Ty| {
                let mut item = list.item(name, CompletionKind::Field, None).typed(
                    ctx,
                    own,
                    substitute_ty(ty, &args),
                );
                item.detail = item.ty.as_ref().map(|ty| format!("{owner}{name}: {ty}"));
                item
            };
            let mut fields = Vec::new();
            match data {
                TypeData::Error | TypeData::Foreign => return,
                TypeData::Named(def, args) => match sigs.defs.get(def).map(|sig| &sig.kind) {
                    Some(DefKind::Record {
                        fields: declared, ..
                    }) => {
                        let owner = format!("{}.", sigs.defs[def].name);
                        for part in declared {
                            fields.push(field(list, &owner, &part.name, &part.ty));
                        }
                    }
                    Some(DefKind::Enum { variants, raw, .. }) => {
                        let void_success = sigs.prelude_result == Some(*def)
                            && args
                                .first()
                                .is_some_and(|ty| matches!(types.types[*ty], TypeData::Void));
                        let narrowed = body_types.narrowed_variants.get(&expr);
                        if let Some(&variant) = narrowed
                            && let Some(declared) = variants.get(variant as usize)
                        {
                            let owner = format!("{}.{}.", sigs.defs[def].name, declared.name);
                            for part in &declared.fields {
                                if void_success && &*part.name == "value" {
                                    continue;
                                }
                                fields.push(field(list, &owner, &part.name, &part.ty));
                            }
                        }
                        if let Some(raw) = raw {
                            fields.push(field(list, "", "raw", raw));
                        }
                    }
                    _ => {}
                },
                TypeData::Shape(shape) => {
                    for (name, ty) in shape {
                        let item = list.item(name, CompletionKind::Field, None);
                        let mut item = item.typed(ctx, own, tree(*ty));
                        item.detail = item.ty.as_ref().map(|ty| format!("{name}: {ty}"));
                        fields.push(item);
                    }
                }
                _ => {}
            }
            let mut methods = Vec::new();
            for (member, sig) in &sigs.defs {
                let block = sig.owner.and_then(|owner| sigs.defs.get(&owner));
                let Some(DefKind::Impl {
                    target: Some(target),
                    ..
                }) = block.map(|block| &block.kind)
                else {
                    continue;
                };
                if !matches!(
                    sig.kind,
                    DefKind::Fn {
                        receiver: Some(_),
                        ..
                    }
                ) || !same_head(target, data)
                    || !visible(member, sig)
                {
                    continue;
                }
                let item = |kind| {
                    list.def(ctx, &sig.name, kind, *member)
                        .of_def(ctx, own, &args)
                };
                if is_property(&sig.kind) {
                    fields.push(item(CompletionKind::Field));
                } else {
                    methods.push(item(CompletionKind::Function));
                }
            }
            list.group(fields);
            list.group(methods);
        }
    }
}

/// The enum that `ty` is without its outer `?`.
fn enum_of(ctx: &Ctx, ty: Ty) -> Option<DefId> {
    match required(ty) {
        Ty::Named(def, _) => {
            matches!(ctx.sigs().defs.get(&def)?.kind, DefKind::Enum { .. }).then_some(def)
        }
        _ => None,
    }
}

/// The type of the value that the pattern at `span` tests or takes apart.
fn pattern_type(ctx: &Ctx, span: Span) -> Option<Ty> {
    let mut bodies = ctx.file.hir.index.bodies.iter();
    let (body, pat) = bodies.find_map(|(body, spans)| {
        let (pat, _) = spans.pats.iter().find(|(_, at)| **at == span)?;
        Some((body, pat))
    })?;
    let types = (ctx.snapshot).expected_types(ctx.built, ctx.file, span)?;
    let ty = types.patterns[body].iter().nth(pat.index())?.1;
    Some(canoa_check::type_tree(&types.types, *ty))
}

/// Row 10: the fields of the expected record type that the literal does not write yet, first those that it must write.
/// In a pattern, the fields of the value.
/// In the place of a list of an enum, the variants with one payload field (types 5.5). `false`: no such type is
/// expected.
fn record_fields(ctx: &Ctx, record: NodeId, at: NodeId, list: &mut List) -> bool {
    let parse = &ctx.file.parse;
    let sigs = ctx.sigs();
    let span = node_span(parse, record);
    let literal = parse.tree.node(record).kind == K::RecordExpr;
    let wanted = if literal {
        expected(ctx, span)
    } else {
        pattern_type(ctx, span)
    };
    let Some(wanted) = wanted.map(required) else {
        return false;
    };
    let fields: Vec<(String, &str, Ty, bool)> = match &wanted {
        Ty::Named(def, args) => match sigs.defs.get(def).map(|sig| (&sig.name, &sig.kind)) {
            Some((owner, DefKind::Record { fields, .. })) => (fields.iter())
                .map(|field| {
                    let ty = substitute_ty(&field.ty, args);
                    (format!("{owner}."), &*field.name, ty, field.has_default)
                })
                .collect(),
            _ => return false,
        },
        Ty::Shape(fields) => (fields.iter())
            .map(|(name, ty)| (String::new(), &**name, ty.clone(), false))
            .collect(),
        Ty::Array(element) if literal => match &**element {
            Ty::Named(def, args) => match sigs.defs.get(def).map(|sig| (&sig.name, &sig.kind)) {
                Some((owner, DefKind::Enum { variants, .. })) => (variants.iter())
                    .filter_map(|variant| match &variant.fields[..] {
                        [field] => {
                            let ty = substitute_ty(&field.ty, args);
                            Some((format!("{owner}."), &*variant.name, ty, true))
                        }
                        _ => None,
                    })
                    .collect(),
                _ => return false,
            },
            _ => return false,
        },
        _ => return false,
    };
    let src = ctx.this();
    let written: FxHashSet<&str> = (children(parse, record).into_iter())
        .filter(|field| *field != at)
        .filter(|field| {
            matches!(
                parse.tree.node(*field).kind,
                K::RecordField | K::FieldPattern
            )
        })
        .filter_map(|field| src.name(field).map(|(_, name)| name))
        .collect();
    // The type of a literal that only itself gives, such as in `print({ a: 1 })`, says nothing about its fields. It has
    // the name that `repair` made.
    let itself = src.name(at).map_or("", |(_, name)| name);
    if literal && itself.ends_with(MISSING) && fields.iter().any(|(_, name, ..)| *name == itself) {
        return false;
    }
    // A spread before it already gives every field.
    let spread =
        (children(parse, record).iter()).any(|id| parse.tree.node(*id).kind == K::SpreadExpr);
    let own = exprs_at(ctx.file, span);
    let own = own
        .first()
        .map_or(&[][..], |(body, _)| ctx.body_params(*body));
    let (mut must, mut can) = (Vec::new(), Vec::new());
    for (owner, name, ty, default) in fields {
        if written.contains(name) {
            continue;
        }
        let group = if default || spread || matches!(ty, Ty::Optional(_)) {
            &mut can
        } else {
            &mut must
        };
        let mut item = list
            .item(name, CompletionKind::Field, None)
            .typed(ctx, own, ty);
        item.detail = item.ty.as_ref().map(|ty| format!("{owner}{name}: {ty}"));
        group.push(item);
    }
    list.group(must);
    list.group(can);
    true
}

/// Row 11: the variants of the matched enum, first those that no other arm of the `match` names.
fn patterns(ctx: &Ctx, at: NodeId, def: DefId, list: &mut List) {
    let parse = &ctx.file.parse;
    let whole = matched(parse, at);
    // The last word before the payload: `Circle` of `.Circle(r)` and of `Shape.Circle`.
    let name = |pattern: NodeId| {
        let tokens =
            tokens_of(parse, pattern).take_while(|token| parse.tokens.kind(*token) != K::LParen);
        let word = tokens
            .filter(|token| is_word(parse.tokens.kind(*token)))
            .last()?;
        let span = parse.tokens.span(word);
        Some(&ctx.file.hir.text[span.start as usize..span.end as usize])
    };
    let named: FxHashSet<&str> = (parse.tree.nodes.iter().enumerate())
        .map(|(id, _)| NodeId(id as u32))
        .filter(|id| *id != at && parse.tree.node(*id).kind == K::VariantPattern)
        .filter(|id| whole.is_some() && matched(parse, *id) == whole)
        .filter_map(name)
        .collect();
    let Some(DefKind::Enum { variants, .. }) = ctx.sigs().defs.get(&def).map(|sig| &sig.kind)
    else {
        return;
    };
    let (covered, open): (Vec<_>, Vec<_>) =
        (variants.iter().enumerate()).partition(|(_, variant)| named.contains(&*variant.name));
    for group in [open, covered] {
        let group = group.into_iter();
        list.group(
            group
                .map(|(index, variant)| list.variant(ctx, def, index, &variant.name))
                .collect(),
        );
    }
}

/// Whether a pattern is in an arm of a `match` or after `is`, at any depth. Any other pattern only gives names.
fn tested(parse: &Parse, pattern: NodeId) -> bool {
    let kind = |id: NodeId| parse.tree.node(id).kind;
    let mut up = parent(parse, pattern);
    while let Some(id) = up.filter(|id| (K::WildcardPattern..=K::OrPattern).contains(&kind(*id))) {
        up = parent(parse, id);
    }
    up.is_some_and(|id| matches!(kind(id), K::MatchArm | K::IsExpr))
}

/// The `match` or the `is` whose whole value a pattern tests.
fn matched(parse: &Parse, pattern: NodeId) -> Option<NodeId> {
    let mut up = parent(parse, pattern)?;
    while parse.tree.node(up).kind == K::OrPattern {
        up = parent(parse, up)?;
    }
    match parse.tree.node(up).kind {
        K::MatchArm => parent(parse, up),
        K::IsExpr => Some(up),
        _ => None,
    }
}

/// The enum of a pattern: the type of the part of the value that it tests, else the type of the matched value for a
/// pattern of a `match` arm, and of the left operand for `is`.
fn pattern_enum(ctx: &Ctx, pattern: NodeId) -> Option<DefId> {
    let parse = &ctx.file.parse;
    let own = pattern_type(ctx, node_span(parse, pattern)).and_then(|ty| enum_of(ctx, ty));
    if own.is_some() {
        return own;
    }
    let up = matched(parse, pattern)?;
    let types = &ctx.file.types;
    let (body, id) = (exprs_at(ctx.file, node_span(parse, up)).into_iter()).next()?;
    let body_types = &types.bodies[body];
    let ty = match &ctx.file.hir.bodies[body].exprs[id] {
        Expr::Match { on, .. } => {
            let subject = body_types.match_subjects.get(&id).copied();
            subject.unwrap_or(body_types.exprs[*on])
        }
        Expr::Is { value, .. } => body_types.exprs[*value],
        _ => return None,
    };
    enum_of(ctx, canoa_check::type_tree(&types.types, ty))
}

/// Row 6: the raw-value enum that the string literal at `span` is expected to be.
fn raw_enum(ctx: &Ctx, span: Span) -> Option<DefId> {
    let def = enum_of(ctx, expected(ctx, span)?)?;
    matches!(
        ctx.sigs().defs.get(&def)?.kind,
        DefKind::Enum { raw: Some(_), .. }
    )
    .then_some(def)
}
fn raw_values(ctx: &Ctx, def: DefId, list: &mut List) {
    let Some(DefKind::Enum { variants, .. }) = ctx.sigs().defs.get(&def).map(|sig| &sig.kind)
    else {
        return;
    };
    let mut group = Vec::new();
    for (index, variant) in variants.iter().enumerate() {
        let Some((src, node)) = member_node(ctx, def, &[&variant.name]) else {
            continue;
        };
        let tokens = tokens_of(&src.parse, node);
        let Some(eq) = tokens
            .clone()
            .find(|token| src.parse.tokens.kind(*token) == K::Eq)
        else {
            continue;
        };
        group.push(Completion {
            filter: Some(src.flat(eq + 1..tokens.end).text),
            ..list.variant(ctx, def, index, &variant.name)
        });
    }
    list.group(group);
}

/// The names of the type space at `offset`: the type parameters, the types of the module and the imported types,
/// the prelude types and name spaces, the primitive types; and the module aliases.
fn type_names(ctx: &Ctx, list: &List, offset: u32) -> [Vec<Completion>; 5] {
    let src = ctx.this();
    let params = type_params_at(&src, offset)
        .into_iter()
        .filter_map(|node| {
            let (_, name) = src.name(node)?;
            let detail = head_line(ctx, &Target::TypeParam(node));
            Some(list.item(name, CompletionKind::Type, detail))
        })
        .collect();
    let sigs = ctx.sigs();
    let (mut module, mut prelude, mut aliases) = (Vec::new(), Vec::new(), Vec::new());
    let scope = sigs.scopes.get(&ctx.file.file).into_iter().flatten();
    for (name, bindings) in scope.filter(|(name, _)| !name.contains(['.', '['])) {
        let def = |prelude: bool, kind: fn(&DefKind) -> bool| {
            bindings.iter().find_map(|binding| match binding {
                Binding::Def(def)
                    if def.file.is_declaration() == prelude
                        && sigs.defs.get(def).is_some_and(|sig| kind(&sig.kind)) =>
                {
                    Some(*def)
                }
                _ => None,
            })
        };
        if let Some(def) = def(false, is_type_def) {
            module.push(list.def(ctx, name, CompletionKind::Type, def));
        }
        let space = def(true, is_type_def).or_else(|| {
            def(true, |kind| matches!(kind, DefKind::Impl { .. }))
                .filter(|_| !PRIMITIVES.contains(&&**name))
        });
        if let Some(def) = space {
            prelude.push(list.def(ctx, name, CompletionKind::Type, def));
        }
        if let Some(Binding::Module(module)) = bindings.first() {
            let detail = head_line(ctx, &Target::Module(*module));
            aliases.push(list.item(name, CompletionKind::Module, detail));
        }
    }
    let primitives = PRIMITIVES
        .iter()
        .map(|name| list.item(name, CompletionKind::Type, Some((*name).into())))
        .collect();
    [params, module, prelude, primitives, aliases]
}

/// The locals of a body visible at `offset`, by scope from the innermost out; then its parameters and those of
/// its lambdas, from the innermost function out. The type of a `present` one has no `null`.
fn locals(
    ctx: &Ctx,
    list: &List,
    body: BodyId,
    offset: u32,
    present: &[(BodyId, LocalId)],
) -> Vec<Vec<Completion>> {
    let parse = &ctx.file.parse;
    let hir = &ctx.file.hir;
    let declared = &hir.bodies[body];
    let spans = &hir.index.bodies[body];
    let own = ctx.body_params(body);
    let enclosing = |span: Span, kinds: &[K]| {
        (parse.tree.nodes.iter().enumerate())
            .map(|(id, _)| NodeId(id as u32))
            .filter(|id| {
                let node = node_span(parse, *id);
                kinds.contains(&parse.tree.node(*id).kind)
                    && node.start <= span.start
                    && span.end <= node.end
            })
            .min_by_key(|id| (node_span(parse, *id).len(), id.0))
    };
    // A scope that ends in a block with no `}` yet (a block being typed) holds every later offset; a lambda or an
    // arm with an expression body ends where its expression ends.
    let holds = |id: NodeId| {
        let span = node_span(parse, id);
        let last = tokens_of(parse, id).end.checked_sub(1);
        let tail_block = parse.tree.node(id).kind == K::Block
            || (children(parse, id).last())
                .is_some_and(|child| parse.tree.node(*child).kind == K::Block);
        let open = tail_block && last.is_some_and(|last| parse.tokens.kind(last) != K::RBrace);
        span.start < offset && (offset < span.end || open)
    };
    let mut scopes: BTreeMap<(u32, u32), Vec<Completion>> = BTreeMap::new();
    let mut params: BTreeMap<(u32, u32), Vec<Completion>> = BTreeMap::new();
    for (local, binding) in declared.locals.iter() {
        let span = spans.locals[local];
        if Some(local) == declared.self_local || span.end > offset {
            continue;
        }
        let name = hir.names.name(binding.name);
        let types = &ctx.file.types;
        let ty = canoa_check::type_tree(&types.types, types.bodies[body].locals[local]);
        let ty = if present.contains(&(body, local)) {
            required(ty)
        } else {
            ty
        };
        let detail = head_line(ctx, &Target::Local(body, local));
        let item = (list.item(name, CompletionKind::Local, detail)).typed(ctx, own, ty);
        if let canoa_check::LocalKind::Param(_) = binding.kind {
            let lambda = enclosing(span, &[K::LambdaExpr]);
            if lambda.is_none_or(holds) {
                let key = lambda.map_or((u32::MAX, 0), |id| (node_span(parse, id).len(), id.0));
                params.entry(key).or_default().push(item);
            }
            continue;
        }
        // A binding of a `const` or `let` is declared at the end of its statement; any other at its own end.
        let end = (declared.stmts.iter())
            .filter_map(|(id, stmt)| match stmt {
                Stmt::Bind { pat, .. } => Some((spans.stmts[id], spans.pats[*pat])),
                _ => None,
            })
            .filter(|(_, pat)| pat.start <= span.start && span.end <= pat.end)
            .map(|(stmt, _)| stmt.end)
            .min()
            .unwrap_or(span.end);
        if end > offset {
            continue;
        }
        let kinds = [K::Block, K::ForStmt, K::MatchArm, K::LambdaExpr];
        if let Some(scope) = enclosing(span, &kinds).filter(|scope| holds(*scope)) {
            let key = (node_span(parse, scope).len(), scope.0);
            scopes.entry(key).or_default().push(item);
        }
    }
    scopes.into_values().chain(params.into_values()).collect()
}

/// Row 9: the names of the value space at `offset`, then the names of the type space, then the keywords.
fn expression(
    ctx: &Ctx,
    body: BodyId,
    left: Option<K>,
    statement: bool,
    offset: u32,
    present: &[(BodyId, LocalId)],
    list: &mut List,
) {
    let mut hidden: FxHashSet<String> = FxHashSet::default();
    let mut values = |list: &mut List, group: Vec<Completion>| {
        let group: Vec<_> = group
            .into_iter()
            .filter(|item| !hidden.contains(&item.label))
            .collect();
        hidden.extend(group.iter().map(|item| item.label.clone()));
        list.group(group);
    };
    for group in locals(ctx, list, body, offset, present) {
        values(list, group);
    }
    let sigs = ctx.sigs();
    if let Some(wanted) = &list.wanted
        && let Some(def) = enum_of(ctx, wanted.clone())
        && let DefKind::Enum { variants, .. } = &sigs.defs[&def].kind
    {
        let group = (variants.iter().enumerate())
            .map(|(index, variant)| Completion {
                values: vec![wanted.clone()],
                ..list.variant(ctx, def, index, &variant.name)
            })
            .collect();
        list.group(group);
    }
    let file = ctx.file.file;
    let (mut module, mut imported, mut prelude) = (Vec::new(), Vec::new(), Vec::new());
    let scope = sigs.scopes.get(&file).into_iter().flatten();
    for (name, bindings) in scope.filter(|(name, _)| !name.contains(['.', '['])) {
        let value = bindings.iter().find(|binding| match binding {
            Binding::Def(def) => sigs
                .defs
                .get(def)
                .is_some_and(|sig| is_value_def(&sig.kind)),
            Binding::Module(_) => true,
            Binding::Foreign { target, .. } => *target == canoa_base::Target::Ts,
            Binding::Error => false,
        });
        match value {
            Some(Binding::Def(def)) => {
                let item = list.def(ctx, name, def_kind(&sigs.defs[def].kind), *def);
                let item = item.of_def(ctx, ctx.body_params(body), &[]);
                match def.file {
                    owner if owner == file => module.push(item),
                    owner if owner.is_declaration() => prelude.push(item),
                    _ => imported.push(item),
                }
            }
            Some(Binding::Module(module)) => {
                let detail = head_line(ctx, &Target::Module(*module));
                imported.push(list.item(name, CompletionKind::Module, detail));
            }
            Some(Binding::Foreign { .. }) => {
                let detail = head_line(ctx, &Target::Foreign(name.to_string()));
                imported.push(list.item(name, CompletionKind::Local, detail));
            }
            _ => {}
        }
    }
    values(list, module);
    values(list, imported);
    values(list, prelude);
    let [params, module, prelude, primitives, _] = type_names(ctx, list, offset);
    list.group(
        params
            .into_iter()
            .chain(module)
            .chain(prelude)
            .chain(primitives)
            .collect(),
    );
    let expression = [
        "match", "try", "await", "spawn", "new", "async", "true", "false", "null",
    ];
    let mut words: Vec<&str> = expression.to_vec();
    if statement {
        words.extend([
            "const", "let", "if", "for", "while", "return", "break", "continue", "#if",
        ]);
    } else if left == Some(K::Question2) {
        words.extend(["return", "break", "continue"]);
    }
    let hir = &ctx.file.hir;
    let method = hir.items.iter().any(|(_, item)| {
        matches!(&item.kind, ItemKind::Fn { sig, body: id } if *id == body && sig.receiver.is_some())
            && item.parent.is_some()
    });
    if method {
        words.push("self");
    }
    let group = words
        .into_iter()
        .map(|word| {
            let mut item = list.item(word, CompletionKind::Keyword, None);
            match word {
                "true" | "false" => item.values.push(Ty::Bool),
                "null" => {
                    let wanted = list.wanted.iter();
                    (item.values).extend(wanted.filter(|ty| matches!(ty, Ty::Optional(_))).cloned())
                }
                "self" => {
                    if let Some(local) = hir.bodies[body].self_local {
                        let types = &ctx.file.types;
                        let ty = types.bodies[body].locals[local];
                        let ty = canoa_check::type_tree(&types.types, ty);
                        return item.typed(ctx, ctx.body_params(body), ty);
                    }
                }
                _ => {}
            }
            item
        })
        .collect();
    list.group(group);
}
