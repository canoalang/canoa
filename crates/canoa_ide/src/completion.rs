//! Completion (`toolchain/editors-and-lsp.md`, section 3.3).
use super::*;
use canoa_base::FxHashSet;
use canoa_check::{
    Arg, ArrayPart, BinOp, Binding, Expr, ExprId, RecordPart, Stmt, Ty, TypeData, TypeId,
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
    /// The head line of the target (section 3.4, part 1); `None` for a keyword and a target with no head.
    pub detail: Option<String>,
    /// The range that the label replaces.
    pub edit: Span,
    /// The text that the editor matches against the typed word, when it differs from the label (row 6).
    pub filter: Option<String>,
    /// The declaration whose doc comment `resolve_completion` gives.
    pub def: Option<DefId>,
}

/// The doc comment of the declaration of an item (CD-editors-16).
pub fn resolve_completion(
    snapshot: &Snapshot,
    built: &Built,
    completion: &Completion,
) -> Option<String> {
    doc(snapshot, built, completion.def?)
}

/// The list of a completion: groups in order, each in the byte order of its labels.
struct List {
    edit: Span,
    items: Vec<Completion>,
    seen: FxHashSet<(String, CompletionKind)>,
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

/// The completions at `at` (CD-editors-14). `file` may be the file of a repaired text (a name after a trailing
/// dot); the word range and the edits come from the text of the snapshot.
pub fn completion(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    at: u32,
) -> Vec<Completion> {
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
    };
    offer(&ctx, &original, &text, word, at, &mut list);
    list.items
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
            if owner.is_some_and(|id| {
                matches!(
                    original.tree.node(id).kind,
                    K::ImportDecl | K::ExportFromDecl
                )
            }) {
                let literal = &text[span.start as usize..span.end as usize];
                let end = if literal.len() > 1 && literal.ends_with('"') {
                    span.end - 1
                } else {
                    span.end
                };
                list.edit = Span::new(span.start + 1, end);
                return module_paths(ctx, list);
            }
            if let Some(def) = raw_enum(ctx, span) {
                list.edit = span;
                return raw_values(ctx, def, list);
            }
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
                if let Some(receiver) = children(parse, owner).first() {
                    members(ctx, node_span(parse, *receiver), list);
                }
                return;
            }
            K::VariantExpr | K::VariantPattern if kind == Some(K::Dot) => {
                let def = if parse.tree.node(owner).kind == K::VariantPattern {
                    pattern_enum(ctx, owner)
                } else {
                    expected_enum(ctx, node_span(parse, owner))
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
    if type_place || in_path() {
        let [params, module, prelude, primitives, aliases] = type_names(ctx, list, pos);
        for group in [params, module, prelude, primitives, aliases] {
            list.group(group);
        }
        return;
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
        expression(ctx, body, kind, statement, pos, list);
    }
}

/// Row 2: the modules of the build unit as MOD1 writes them from this file, then the `std` modules.
fn module_paths(ctx: &Ctx, list: &mut List) {
    let snapshot = ctx.snapshot;
    let file = ctx.file.file;
    let source = snapshot.package_index(file);
    let folder: Vec<_> = (snapshot
        .path(file)
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder))
    .split('/')
    .filter(|part| !part.is_empty())
    .collect();
    let project = snapshot.project();
    let module = |target: FileId| head_line(ctx, &Target::Module(target));
    let mut modules = Vec::new();
    for &target in snapshot.source_files() {
        let path = snapshot.path(target);
        let Some(path) = (path.strip_suffix(".cn")).or_else(|| path.strip_suffix(".canoa")) else {
            continue;
        };
        let package = snapshot.package_index(target);
        let specifier = if target == file {
            continue;
        } else if package == source {
            let to: Vec<_> = path.split('/').collect();
            let common = folder.iter().zip(&to).take_while(|(a, b)| a == b).count();
            let mut parts = vec![".."; folder.len() - common];
            parts.extend_from_slice(&to[common..]);
            let relative = parts.join("/");
            if relative.starts_with('.') {
                relative
            } else {
                format!("./{relative}")
            }
        } else if let (Some(from), Some(to)) = (source, package)
            && let Some((name, _)) = project.packages[from].deps.iter().find(|(_, p)| *p == to)
        {
            let folder = project.packages[to].source.as_ref();
            let module = (path.strip_prefix(folder))
                .and_then(|path| path.strip_prefix('/'))
                .unwrap_or(path);
            format!("{name}/{module}")
        } else {
            continue;
        };
        modules.push(list.item(&specifier, CompletionKind::Module, module(target)));
    }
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
    let Some(canoa_check::ImportTarget::Module(module)) =
        ctx.snapshot.import_target(ctx.file.file, index)
    else {
        return;
    };
    let module = *module;
    let src = ctx.this();
    let listed: FxHashSet<&str> = children(parse, import)
        .into_iter()
        .filter(|spec| {
            let span = node_span(parse, *spec);
            parse.tree.node(*spec).kind == K::ImportSpec
                && (word.is_empty() || !(span.start <= word.start && word.end <= span.end))
        })
        .filter_map(|spec| src.name(spec).map(|(_, name)| name))
        .collect();
    let sigs = ctx.sigs();
    let own = sigs.defs.iter().filter(|(def, sig)| {
        def.file == module
            && sig.owner.is_none()
            && sig.vis != Vis::Private
            && !sigs.twins.contains_key(def)
            && !matches!(sig.kind, DefKind::Impl { .. })
            && !sig.name.starts_with('[')
    });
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

/// Row 4: the members of the receiver (the lookup of `q.name`, `types-and-checking.md`, section 3.7).
fn members(ctx: &Ctx, receiver: Span, list: &mut List) {
    let Some(&(body, expr)) = exprs_at(ctx.file, receiver).first() else {
        return;
    };
    let sigs = ctx.sigs();
    let types = &ctx.file.types;
    let body_types = &types.bodies[body];
    let visible = |def: &DefId, sig: &canoa_check::DefSig| {
        def.file == ctx.file.file || def.file.is_declaration() || sig.vis != Vis::Private
    };
    match body_types.res[expr] {
        // 1. A module alias: the exported declarations of the module.
        Some(Res::Module(_)) => {
            let alias = &ctx.file.hir.text[receiver.start as usize..receiver.end as usize];
            let scope = sigs.scopes.get(&ctx.file.file).into_iter().flatten();
            let group = scope
                .filter_map(|(name, bindings)| {
                    let (module, name) = name.split_once('.')?;
                    let Some(Binding::Def(def)) = bindings.first() else {
                        return None;
                    };
                    let kind = def_kind(&sigs.defs.get(def)?.kind);
                    (module == alias).then(|| list.def(ctx, name, kind, *def))
                })
                .collect();
            list.group(group);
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
                        functions.push(list.def(ctx, &sig.name, CompletionKind::Function, *member));
                    }
                    DefKind::Const(_) | DefKind::Let(_) => {
                        constants.push(list.def(ctx, &sig.name, CompletionKind::Field, *member));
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
            let mut fields = Vec::new();
            match data {
                TypeData::Error | TypeData::Foreign => return,
                TypeData::Named(def, args) => match sigs.defs.get(def).map(|sig| &sig.kind) {
                    Some(DefKind::Record {
                        fields: declared, ..
                    }) => {
                        for (index, field) in declared.iter().enumerate() {
                            let detail = head_line(ctx, &Target::Field(*def, index as u32));
                            fields.push(list.item(&field.name, CompletionKind::Field, detail));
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
                            for (index, field) in declared.fields.iter().enumerate() {
                                if void_success && &*field.name == "value" {
                                    continue;
                                }
                                let target = Target::Payload(*def, variant, index as u32);
                                let detail = head_line(ctx, &target);
                                fields.push(list.item(&field.name, CompletionKind::Field, detail));
                            }
                        }
                        if raw.is_some() {
                            fields.push(list.item("raw", CompletionKind::Field, None));
                        }
                    }
                    _ => {}
                },
                TypeData::Shape(shape) => {
                    for (name, _) in shape {
                        fields.push(list.item(name, CompletionKind::Field, None));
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
                if is_property(&sig.kind) {
                    fields.push(list.def(ctx, &sig.name, CompletionKind::Field, *member));
                } else {
                    methods.push(list.def(ctx, &sig.name, CompletionKind::Function, *member));
                }
            }
            list.group(fields);
            list.group(methods);
        }
    }
}

/// `E` without its outer `?`, when it is an enum.
fn enum_of_ty(sigs: &Signatures, ty: &Ty) -> Option<DefId> {
    let ty = match ty {
        Ty::Optional(inner) => inner,
        ty => ty,
    };
    match ty {
        Ty::Named(def, _) if matches!(sigs.defs.get(def)?.kind, DefKind::Enum { .. }) => Some(*def),
        _ => None,
    }
}
fn enum_of_type(sigs: &Signatures, types: &FileTypes, ty: TypeId) -> Option<DefId> {
    let ty = match types.types[ty] {
        TypeData::Optional(inner) => inner,
        _ => ty,
    };
    match &types.types[ty] {
        TypeData::Named(def, _) if matches!(sigs.defs.get(def)?.kind, DefKind::Enum { .. }) => {
            Some(*def)
        }
        _ => None,
    }
}

/// The function of a body.
fn body_def(ctx: &Ctx, body: BodyId) -> Option<DefId> {
    let hir = &ctx.file.hir;
    let (item, _) = hir
        .items
        .iter()
        .find(|(_, item)| matches!(item.kind, ItemKind::Fn { body: id, .. } if id == body))?;
    ctx.this().def(item)
}

/// The expected enum of the expression at `span` (contexts 1 to 5 and 7 to 9 of CD-editors-15).
fn expected_enum(ctx: &Ctx, span: Span) -> Option<DefId> {
    let (body, e) = *exprs_at(ctx.file, span).first()?;
    let sigs = ctx.sigs();
    let hir = &ctx.file.hir;
    let types = &ctx.file.types;
    let declared = &hir.bodies[body];
    let spans = &hir.index.bodies[body];
    let body_types = &types.bodies[body];
    let of_type = |ty: TypeId| enum_of_type(sigs, types, ty);
    let exprs = || declared.exprs.iter();
    // 1. An argument of a call: parameter `i` of the callee.
    for (_, expr) in exprs() {
        if let Expr::Call { callee, args, .. } = expr
            && let Some(index) = args.iter().position(
                |arg| matches!(arg, Arg::Value(arg) | Arg::Mut(arg) | Arg::Spread(arg) if *arg == e),
            )
        {
            let Some(Res::Def(def)) = body_types.res[*callee] else {
                return None;
            };
            let DefKind::Fn { params, .. } = &sigs.defs.get(&def)?.kind else {
                return None;
            };
            return enum_of_ty(sigs, &params.get(index)?.ty);
        }
    }
    for (_, stmt) in declared.stmts.iter() {
        match stmt {
            // 2. The initializer of a binding with a written type.
            Stmt::Bind {
                pat,
                ty: Some(_),
                init,
                ..
            } if *init == e => return of_type(body_types.pats[*pat]),
            // 4. The value of an assignment.
            Stmt::Assign {
                place,
                op: None,
                value,
            } if *value == e => return of_type(body_types.exprs[*place]),
            _ => {}
        }
    }
    for (id, expr) in exprs() {
        match expr {
            // 3. The value of `return`: the result type of the enclosing lambda or function.
            Expr::Return(Some(value)) if *value == e => {
                let at = spans.exprs[id];
                let lambda = exprs()
                    .filter(|(lambda, expr)| {
                        let span = spans.exprs[*lambda];
                        matches!(expr, Expr::Lambda { .. })
                            && span.start <= at.start
                            && at.end <= span.end
                    })
                    .min_by_key(|(lambda, _)| spans.exprs[*lambda].len());
                return match lambda {
                    Some((lambda, _)) => match &types.types[body_types.exprs[lambda]] {
                        TypeData::Fn { result, .. } => of_type(*result),
                        _ => None,
                    },
                    None => match &sigs.defs.get(&body_def(ctx, body)?)?.kind {
                        DefKind::Fn { result, .. } => enum_of_ty(sigs, result),
                        _ => None,
                    },
                };
            }
            // 5. An operand of `==` or `!=`: the type of the other operand.
            Expr::Binary(BinOp::Eq | BinOp::Ne, left, right) if *left == e || *right == e => {
                return of_type(body_types.exprs[if *left == e { *right } else { *left }]);
            }
            // 7. A field or an entry of a record literal: that field of the record type of the literal, or the payload
            // field of the variant.
            Expr::Record(parts) => {
                let Some((name, quoted)) = parts.iter().find_map(|part| match part {
                    RecordPart::Field {
                        name,
                        value,
                        quoted,
                    } if *value == e => Some((hir.names.name(*name), *quoted)),
                    _ => None,
                }) else {
                    continue;
                };
                let of_field = |ty: &Ty, args: &[TypeId]| {
                    let inner = match ty {
                        Ty::Optional(inner) => inner,
                        ty => ty,
                    };
                    match inner {
                        Ty::Param(index) => of_type(*args.get(*index as usize)?),
                        _ => enum_of_ty(sigs, ty),
                    }
                };
                return match &types.types[body_types.exprs[id]] {
                    TypeData::Named(def, args) => {
                        let DefKind::Record { fields, .. } = &sigs.defs.get(def)?.kind else {
                            return None;
                        };
                        let field = fields.iter().find(|field| *field.name == *name)?;
                        of_field(&field.ty, args)
                    }
                    TypeData::Array(element) => {
                        let TypeData::Named(def, args) = &types.types[*element] else {
                            return None;
                        };
                        let DefKind::Enum { variants, .. } = &sigs.defs.get(def)?.kind else {
                            return None;
                        };
                        let field = match variants.iter().find(|variant| *variant.name == *name) {
                            Some(variant) => match &variant.fields[..] {
                                [field] => field,
                                _ => return None,
                            },
                            None if quoted => {
                                variants.iter().find_map(|variant| variant.open_entry())?
                            }
                            None => return None,
                        };
                        of_field(&field.ty, args)
                    }
                    TypeData::Shape(fields) => {
                        of_type(fields.iter().find(|(field, _)| **field == *name)?.1)
                    }
                    _ => None,
                };
            }
            // 9. An element of an array literal of type `T[]`.
            Expr::Array(parts)
                if parts
                    .iter()
                    .any(|part| matches!(part, ArrayPart::Item(item) if *item == e)) =>
            {
                return match types.types[body_types.exprs[id]] {
                    TypeData::Array(element) => of_type(element),
                    _ => None,
                };
            }
            _ => {}
        }
    }
    // 8. A default value of a parameter or a field.
    if declared.root != e {
        return None;
    }
    hir.items.iter().find_map(|(item, declaration)| {
        let def = ctx.this().def(item)?;
        match (&declaration.kind, &sigs.defs.get(&def)?.kind) {
            (ItemKind::Fn { sig, .. }, DefKind::Fn { params, .. }) => {
                let index = sig
                    .params
                    .iter()
                    .position(|param| param.default == Some(body))?;
                enum_of_ty(sigs, &params.get(index)?.ty)
            }
            (ItemKind::Record { fields, .. }, DefKind::Record { fields: types, .. }) => {
                let index = fields
                    .iter()
                    .position(|field| field.default == Some(body))?;
                enum_of_ty(sigs, &types.get(index)?.ty)
            }
            _ => None,
        }
    })
}

/// Context 6: the type of the matched value for a pattern of a `match` arm, of the left operand for `is`.
fn pattern_enum(ctx: &Ctx, pattern: NodeId) -> Option<DefId> {
    let parse = &ctx.file.parse;
    let mut up = parent(parse, pattern)?;
    while parse.tree.node(up).kind == K::OrPattern {
        up = parent(parse, up)?;
    }
    let up = match parse.tree.node(up).kind {
        K::MatchArm => parent(parse, up)?,
        K::IsExpr => up,
        _ => return None,
    };
    let sigs = ctx.sigs();
    let types = &ctx.file.types;
    exprs_at(ctx.file, node_span(parse, up))
        .into_iter()
        .find_map(|(body, id)| {
            let body_types = &types.bodies[body];
            match &ctx.file.hir.bodies[body].exprs[id] {
                Expr::Match { on, .. } => {
                    let subject = body_types.match_subjects.get(&id).copied();
                    Some(subject.unwrap_or(body_types.exprs[*on]))
                }
                Expr::Is { value, .. } => Some(body_types.exprs[*value]),
                _ => None,
            }
        })
        .and_then(|ty| enum_of_type(sigs, types, ty))
}

/// Row 6: the raw-value enum that the string literal at `span` is expected to be.
fn raw_enum(ctx: &Ctx, span: Span) -> Option<DefId> {
    let def = expected_enum(ctx, span)?;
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
        let target = Target::Variant(def, index as u32);
        group.push(Completion {
            filter: Some(src.flat(eq + 1..tokens.end).text),
            ..list.item(
                &format!(".{}", variant.name),
                CompletionKind::Variant,
                head_line(ctx, &target),
            )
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
/// its lambdas, from the innermost function out.
fn locals(ctx: &Ctx, list: &List, body: BodyId, offset: u32) -> Vec<Vec<Completion>> {
    let parse = &ctx.file.parse;
    let hir = &ctx.file.hir;
    let declared = &hir.bodies[body];
    let spans = &hir.index.bodies[body];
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
        let item = list.item(
            name,
            CompletionKind::Local,
            head_line(ctx, &Target::Local(body, local)),
        );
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
    for group in locals(ctx, list, body, offset) {
        values(list, group);
    }
    let sigs = ctx.sigs();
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
        .map(|word| list.item(word, CompletionKind::Keyword, None))
        .collect();
    list.group(group);
}
