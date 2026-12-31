//! Pure editor features over compiler results. No filesystem or protocol types.
use canoa_base::{Diagnostic, FileId, Idx, Span, TextEdit};
use canoa_check::{
    BodyId, DeclIndex, DefId, DefKind, FileHir, FileTypes, ItemId, ItemKind, LocalId, Res, Role,
    Signatures, TypeParamTy, Vis,
};
use canoa_project::{Built, FileResult, Snapshot};
use canoa_syntax::{NodeId, Parse, SyntaxKind as K};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

mod completion;
mod foreign;
mod hints;
mod missing;
mod moves;
mod names;
mod navigation;
mod rename;
mod tokens;
pub use completion::{
    Completion, CompletionKind, Completions, completion, import_head, repair, resolve_completion,
};
pub use foreign::{
    ExternFile, ForeignCall, ForeignName, ForeignNames, ForeignPlace, ForeignValue, extern_file,
    foreign_call, foreign_hover, foreign_member, foreign_name, member_alone, raw_word,
    without_errors,
};
pub use hints::{Hint, hints};
pub use missing::missing_name_fixes;
pub use moves::move_imports;
pub use navigation::{Fold, FoldKind, folds, selections, type_definition};
pub use rename::{Reference, prepare_rename, references, rename, same_meaning};
pub use tokens::{TOKEN_MODIFIERS, TOKEN_TYPES, Token, semantic_tokens};

/// The primitive type names of TYP1.
const PRIMITIVES: [&str; 16] = [
    "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16",
    "u32", "u64", "u8", "void",
];

// Tokens and nodes (section 3.1, "The token at an offset").

fn is_trivia(kind: K) -> bool {
    matches!(
        kind,
        K::Whitespace | K::Newline | K::LineComment | K::BlockComment | K::DocComment
    )
}
fn is_word(kind: K) -> bool {
    kind == K::Ident || (K::AsKw..=K::YieldKw).contains(&kind)
}
fn is_type(kind: K) -> bool {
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
fn is_pattern(kind: K) -> bool {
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
fn node_span(parse: &Parse, id: NodeId) -> Span {
    let node = parse.tree.node(id);
    Span::new(
        parse.tokens.starts[node.token_start as usize],
        parse.tokens.starts[node.token_end as usize],
    )
}
fn tokens_of(parse: &Parse, id: NodeId) -> Range<u32> {
    let node = parse.tree.node(id);
    node.token_start..node.token_end
}
/// The children of a node in source order.
fn children(parse: &Parse, id: NodeId) -> Vec<NodeId> {
    let mut children: Vec<_> = parse.tree.children_rev(id).collect();
    children.reverse();
    children
}
fn child(parse: &Parse, id: NodeId, kind: K) -> Option<NodeId> {
    children(parse, id)
        .into_iter()
        .find(|child| parse.tree.node(*child).kind == kind)
}
fn parent(parse: &Parse, id: NodeId) -> Option<NodeId> {
    let nodes = &parse.tree.nodes;
    (id.0 + 1..nodes.len() as u32)
        .find(|&j| j + 1 - nodes[j as usize].subtree_len <= id.0)
        .map(NodeId)
}
/// The nodes that hold `token`, the innermost first.
fn ancestors(parse: &Parse, token: u32) -> Vec<NodeId> {
    let mut found: Vec<_> = (parse.tree.nodes.iter().enumerate())
        .filter(|(_, node)| node.token_start <= token && token < node.token_end)
        .map(|(id, node)| (node.token_end - node.token_start, id as u32))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, id)| NodeId(id)).collect()
}
/// The token whose range holds `offset`.
fn token_at(parse: &Parse, offset: u32) -> Option<u32> {
    let tokens = &parse.tokens;
    let after = tokens.starts[..tokens.len() as usize].partition_point(|start| *start <= offset);
    let token = after.checked_sub(1)? as u32;
    tokens.span(token).contains(offset).then_some(token)
}
/// The left token: the last significant token whose start is before `offset`.
fn left_token(parse: &Parse, offset: u32) -> Option<u32> {
    let tokens = &parse.tokens;
    let before = tokens.starts[..tokens.len() as usize].partition_point(|start| *start < offset);
    (0..before as u32)
        .rev()
        .find(|token| !is_trivia(tokens.kind(*token)))
}
/// The word range at `offset`: the `IDENT` or keyword token that holds it or ends at it.
pub fn word_range(parse: &Parse, offset: u32) -> Span {
    let tokens = &parse.tokens;
    let after = tokens.starts[..tokens.len() as usize].partition_point(|start| *start <= offset);
    (after.saturating_sub(2)..after)
        .rev()
        .map(|token| token as u32)
        .find(|token| {
            let span = tokens.span(*token);
            is_word(tokens.kind(*token)) && span.start <= offset && offset <= span.end
        })
        .map_or(Span::new(offset, offset), |token| tokens.span(token))
}
/// The token ranges of the marks of a node (`@property`, ...).
fn marks(parse: &Parse, id: NodeId) -> Vec<Range<u32>> {
    (parse.tree.children_rev(id))
        .filter(|child| parse.tree.node(*child).kind == K::Mark)
        .map(|child| tokens_of(parse, child))
        .collect()
}
/// The first token of a node after its doc comment, attributes and marks: a name, a keyword or a literal.
fn first_word(parse: &Parse, id: NodeId) -> Option<u32> {
    let marks = marks(parse, id);
    tokens_of(parse, id).find(|token| {
        let kind = parse.tokens.kind(*token);
        !is_trivia(kind)
            && !matches!(kind, K::AttributeText | K::FromKw)
            && !marks.iter().any(|m| m.contains(token))
    })
}
/// The doc comment of the node of a declaration, a field or a variant (`grammar.md`, section 2.4, rule 6):
/// the last one before it, also between its attributes or marks and its first word.
fn doc_span(parse: &Parse, id: NodeId) -> Option<Span> {
    let tokens = &parse.tokens;
    let marks = marks(parse, id);
    let mut doc = None;
    for token in tokens_of(parse, id) {
        let kind = tokens.kind(token);
        if kind == K::DocComment {
            doc = Some(token);
        } else if !is_trivia(kind)
            && kind != K::AttributeText
            && !marks.iter().any(|m| m.contains(&token))
        {
            break;
        }
    }
    let start = parse.tree.node(id).token_start;
    doc.or_else(|| {
        (0..start)
            .rev()
            .take_while(|token| is_trivia(tokens.kind(*token)))
            .find(|token| tokens.kind(*token) == K::DocComment)
    })
    .map(|token| tokens.span(token))
}
/// The text of a doc comment (`grammar.md`, section 2.4, rule 5).
fn doc_text(comment: &str) -> String {
    let inner = comment.strip_prefix("/**").unwrap_or(comment);
    let inner = inner.strip_suffix("*/").unwrap_or(inner);
    let mut lines: Vec<_> = inner
        .lines()
        .map(|line| {
            let line = line.trim_start();
            let line = line
                .strip_prefix('*')
                .map_or(line, |rest| rest.strip_prefix(' ').unwrap_or(rest));
            line.trim_end()
        })
        .collect();
    if lines.first() == Some(&"") {
        lines.remove(0);
    }
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines.join("\n")
}

/// The text of some tokens with each run of trivia that holds white space or a line end as one space and its
/// comments removed (CD-editors-13), with the place of each token in that text.
struct Flat {
    text: String,
    places: Vec<(u32, u32)>,
    first: u32,
}
impl Flat {
    fn new(parse: &Parse, text: &str, tokens: Range<u32>) -> Flat {
        let mut flat = Flat {
            text: String::new(),
            places: Vec::new(),
            first: tokens.start,
        };
        let mut space = false;
        for token in tokens {
            let kind = parse.tokens.kind(token);
            if is_trivia(kind) {
                space |= matches!(kind, K::Whitespace | K::Newline);
            } else {
                if std::mem::take(&mut space) && !flat.text.is_empty() {
                    flat.text.push(' ');
                }
                let span = parse.tokens.span(token);
                flat.text
                    .push_str(&text[span.start as usize..span.end as usize]);
            }
            let end = flat.text.len() as u32;
            let start = if is_trivia(kind) {
                end
            } else {
                end - parse.tokens.span(token).len()
            };
            flat.places.push((start, end));
        }
        flat
    }
    /// The span in the text of the tokens `tokens`.
    fn span(&self, tokens: Range<u32>) -> Span {
        Span::new(
            self.places[(tokens.start - self.first) as usize].0,
            self.places[(tokens.end - 1 - self.first) as usize].1,
        )
    }
}

// Files and declarations.

/// The outputs of steps 1 and 3 of one file: from the build, else from the snapshot (a declaration file).
struct Src {
    file: FileId,
    parse: Arc<Parse>,
    hir: Arc<FileHir>,
    types: Option<Arc<FileTypes>>,
}
impl Src {
    fn of(result: &FileResult) -> Src {
        Src {
            file: result.file,
            parse: result.parse.clone(),
            hir: result.hir.clone(),
            types: Some(result.types.clone()),
        }
    }
    fn text(&self, span: Span) -> &str {
        &self.hir.text[span.start as usize..span.end as usize]
    }
    fn kind(&self, id: NodeId) -> K {
        self.parse.tree.node(id).kind
    }
    fn item(&self, decl: DeclIndex) -> Option<ItemId> {
        let mut items = self.hir.items.iter();
        items
            .find(|(_, item)| item.decl == Some(decl))
            .map(|(id, _)| id)
    }
    /// The node of an item.
    fn node(&self, item: ItemId) -> Option<NodeId> {
        let span = self.hir.index.items[item];
        (self.parse.tree.nodes.iter().enumerate())
            .map(|(id, _)| NodeId(id as u32))
            .find(|id| {
                matches!(
                    self.kind(*id),
                    K::FnDecl
                        | K::TypeDecl
                        | K::EnumDecl
                        | K::ImplDecl
                        | K::ConstDecl
                        | K::LetDecl
                        | K::ExternTypeDecl
                        | K::TestDecl
                ) && node_span(&self.parse, *id) == span
            })
    }
    /// The item of the node of an item.
    fn item_of(&self, id: NodeId) -> Option<ItemId> {
        let span = node_span(&self.parse, id);
        let mut items = self.hir.items.iter();
        items
            .find(|(item, _)| self.hir.index.items[*item] == span)
            .map(|(item, _)| item)
    }
    fn def(&self, item: ItemId) -> Option<DefId> {
        Some(DefId {
            file: self.file,
            decl: self.hir.items[item].decl?,
        })
    }
    /// The name of a field, a variant, a payload field or a type parameter.
    fn name(&self, id: NodeId) -> Option<(Span, &str)> {
        let span = self.parse.tokens.span(first_word(&self.parse, id)?);
        Some((span, self.text(span)))
    }
    fn flat(&self, tokens: Range<u32>) -> Flat {
        Flat::new(&self.parse, &self.hir.text, tokens)
    }
}

/// The inputs of every feature: the snapshot, its build, and the file of the request.
struct Ctx<'a> {
    snapshot: &'a Snapshot,
    built: &'a Built,
    file: &'a FileResult,
}
impl Ctx<'_> {
    fn sigs(&self) -> &Signatures {
        &self.built.signatures
    }
    fn src(&self, file: FileId) -> Option<Src> {
        src(self.snapshot, self.built, file)
    }
    fn this(&self) -> Src {
        Src::of(self.file)
    }
    /// The type parameters of a body's function, which the types of the body name.
    fn body_params(&self, body: BodyId) -> &[TypeParamTy] {
        let hir = &self.file.hir;
        let item = hir
            .items
            .iter()
            .find(|(_, item)| matches!(item.kind, ItemKind::Fn { body: id, .. } if id == body));
        let def = item.and_then(|(id, _)| self.this().def(id));
        match def
            .and_then(|def| self.sigs().defs.get(&def))
            .map(|sig| &sig.kind)
        {
            Some(DefKind::Fn { type_params, .. }) => type_params,
            _ => &[],
        }
    }
}
fn src(snapshot: &Snapshot, built: &Built, file: FileId) -> Option<Src> {
    if let Some(result) = built.files.iter().find(|result| result.file == file) {
        return Some(Src::of(result));
    }
    Some(Src {
        file,
        parse: snapshot.parse(file)?,
        hir: snapshot.hir(file)?,
        types: None,
    })
}
/// The doc comment of a declaration.
fn doc(snapshot: &Snapshot, built: &Built, def: DefId) -> Option<String> {
    let def = built.signatures.declaration(def);
    let src = src(snapshot, built, def.file)?;
    let span = doc_span(&src.parse, src.node(src.item(def.decl)?)?)?;
    Some(doc_text(src.text(span)))
}

/// The head of a declaration (section 3.1, CD-editors-13), and the spans in it of the parameters but `self`.
struct Head {
    text: String,
    params: Vec<Span>,
}
fn head(ctx: &Ctx, def: DefId) -> Option<Head> {
    let def = ctx.sigs().declaration(def);
    let src = ctx.src(def.file)?;
    let item = src.item(def.decl)?;
    let node = src.node(item)?;
    let parse = &src.parse;
    let kids = children(parse, node);
    let start = first_word(parse, node)?;
    let find = |kind: K| kids.iter().copied().find(|id| src.kind(*id) == kind);
    let written = |after: u32| {
        (kids.iter().copied())
            .find(|id| is_type(src.kind(*id)) && tokens_of(parse, *id).start >= after)
    };
    let whole = tokens_of(parse, node);
    let mut typed = true;
    let mut end = match src.kind(node) {
        K::FnDecl => {
            let params = tokens_of(parse, find(K::ParamList)?).end;
            written(params).map_or(params, |ty| tokens_of(parse, ty).end)
        }
        K::ConstDecl | K::LetDecl => {
            let pattern = kids.iter().copied().find(|id| is_pattern(src.kind(*id)))?;
            let pattern = tokens_of(parse, pattern).end;
            let ty = written(pattern);
            typed = ty.is_some();
            ty.map_or(pattern, |ty| tokens_of(parse, ty).end)
        }
        K::ExternTypeDecl => find(K::RawBody).map_or(whole.end, |raw| tokens_of(parse, raw).start),
        K::ImplDecl => (start..whole.end)
            .find(|token| parse.tokens.kind(*token) == K::LBrace)
            .unwrap_or(whole.end),
        K::TypeDecl | K::EnumDecl => whole.end,
        _ => return None,
    };
    while end > start
        && matches!(parse.tokens.kind(end - 1), kind if is_trivia(kind) || kind == K::Semicolon)
    {
        end -= 1;
    }
    let flat = src.flat(start..end);
    let params = find(K::ParamList)
        .map(|list| children(parse, list))
        .unwrap_or_default()
        .into_iter()
        .filter(|param| {
            src.kind(*param) == K::Param
                && !tokens_of(parse, *param).any(|token| parse.tokens.kind(token) == K::SelfKw)
        })
        .filter_map(|param| {
            // A broken parameter can take the blanks after it, which the head does not have.
            let tokens = tokens_of(parse, param);
            let tokens = tokens.start..tokens.end.min(end);
            (!tokens.is_empty()).then(|| flat.span(tokens))
        })
        .collect();
    let mut text = flat.text;
    if !typed && let Some(types) = &src.types {
        let ty = canoa_check::type_text_in(&types.types, types.items[item], &[], ctx.sigs());
        text = format!("{text}: {ty}");
    }
    Some(Head { text, params })
}

// The target of a name (section 3.1).

#[derive(Clone, Debug)]
enum Target {
    Local(BodyId, LocalId),
    Def(DefId),
    Field(DefId, u32),
    Payload(DefId, u32, u32),
    Variant(DefId, u32),
    Module(FileId),
    /// The `TypeParam` node in the file of the request.
    TypeParam(NodeId),
    Primitive(&'static str),
    Foreign(String),
}

fn is_type_def(kind: &DefKind) -> bool {
    matches!(
        kind,
        DefKind::Record { .. }
            | DefKind::Enum { .. }
            | DefKind::Alias { .. }
            | DefKind::ExternType { .. }
            | DefKind::Opaque { .. }
    )
}

/// `resolve(file, o)`: the target of the name at `offset`, with the span of its occurrence.
fn resolve(ctx: &Ctx, offset: u32) -> Option<(Target, Span)> {
    let hir = &ctx.file.hir;
    let occurrences = &hir.index.occurrences;
    let occurrence = (occurrences.iter())
        .find(|o| o.span.contains(offset))
        .or_else(|| occurrences.iter().find(|o| o.span.end == offset))?;
    let span = occurrence.span;
    let in_type =
        || (hir.index.types.iter()).any(|(_, ty)| ty.start <= span.start && span.end <= ty.end);
    let target = match occurrence.role {
        Role::Decl => declared(ctx, span),
        Role::ImportName | Role::ImportAlias => imported(ctx, span),
        _ if in_type() => in_type_space(ctx, span),
        _ => referred(ctx, span),
    }?;
    Some((target, span))
}

/// A `Decl` occurrence: an item, else a local, else a field, a variant, a payload field or a type parameter.
fn declared(ctx: &Ctx, span: Span) -> Option<Target> {
    let src = ctx.this();
    let hir = &src.hir;
    let item = (hir.items.iter())
        .filter(|(id, item)| {
            item.decl.is_some() && canoa_check::name_span(hir, hir.index.items[*id]) == span
        })
        .min_by_key(|(id, _)| hir.index.items[*id].len());
    if let Some((id, _)) = item {
        return src.def(id).map(Target::Def);
    }
    for (body, spans) in hir.index.bodies.iter() {
        if let Some((local, _)) = spans.locals.iter().find(|(_, local)| **local == span) {
            return Some(Target::Local(body, local));
        }
    }
    let token = token_at(&src.parse, span.start)?;
    let node = ancestors(&src.parse, token).into_iter().find(|id| {
        matches!(
            src.kind(*id),
            K::FieldDecl | K::Variant | K::PayloadField | K::TypeParam
        ) && src.name(*id).is_some_and(|(name, _)| name == span)
    })?;
    let name = src.text(span);
    let up = |id| parent(&src.parse, id);
    let def_of = |id| src.item_of(id).and_then(|item| src.def(item));
    let sigs = ctx.sigs();
    match src.kind(node) {
        K::TypeParam => Some(Target::TypeParam(node)),
        K::FieldDecl => {
            let def = def_of(up(up(node)?)?)?;
            let DefKind::Record { fields, .. } = &sigs.defs.get(&def)?.kind else {
                return None;
            };
            let index = fields.iter().position(|field| *field.name == *name)?;
            Some(Target::Field(def, index as u32))
        }
        K::Variant => {
            let def = def_of(up(node)?)?;
            let DefKind::Enum { variants, .. } = &sigs.defs.get(&def)?.kind else {
                return None;
            };
            let index = variants.iter().position(|variant| *variant.name == *name)?;
            Some(Target::Variant(def, index as u32))
        }
        _ => {
            let variant = up(node)?;
            let def = def_of(up(variant)?)?;
            let DefKind::Enum { variants, .. } = &sigs.defs.get(&def)?.kind else {
                return None;
            };
            let (_, variant_name) = src.name(variant)?;
            let index = variants.iter().position(|v| *v.name == *variant_name)?;
            let fields = &variants[index].fields;
            let field = fields.iter().position(|field| *field.name == *name)?;
            Some(Target::Payload(def, index as u32, field as u32))
        }
    }
}

/// A `Ref`, `Member` or `ShorthandField` occurrence in a body: the smallest expression that holds it and has a `res`.
fn referred(ctx: &Ctx, span: Span) -> Option<Target> {
    let file = ctx.file;
    let mut best: Option<(u32, BodyId, Res)> = None;
    let checked = file.types.hir(&file.hir);
    for (body, spans) in checked.index.bodies.iter() {
        let res = &file.types.bodies[body].res;
        let nodes = &checked.bodies[body];
        let written = file.hir.index.bodies[body].exprs.len();
        for (expr, outer) in spans.exprs.iter() {
            // Of the nodes that no text writes, only the variant of an entry stands for a name: `id` in `{ id: "a" }`.
            if expr.index() >= written
                && !matches!(nodes.exprs[expr], canoa_check::Expr::Variant(_))
            {
                continue;
            }
            if outer.start <= span.start
                && span.end <= outer.end
                && let Some(found) = res[nodes.as_written(expr)]
                && best.is_none_or(|(len, ..)| outer.len() < len)
            {
                best = Some((outer.len(), body, found));
            }
        }
    }
    let (_, body, res) = best?;
    Some(match res {
        Res::Local(local) => Target::Local(body, local),
        Res::Def(def) => Target::Def(def),
        Res::Field(def, field) => Target::Field(def, field),
        Res::Payload(def, variant, field) => Target::Payload(def, variant, field),
        Res::Variant(def, variant) => Target::Variant(def, variant),
        Res::Module(module) => Target::Module(module),
        Res::Foreign => {
            Target::Foreign(file.hir.text[span.start as usize..span.end as usize].into())
        }
        Res::ShapeField(_) | Res::EnumRaw(_) | Res::EnumFrom(_) | Res::EnumAll(_) => return None,
    })
}

/// The declaration that a module exports under `name`.
fn exported(sigs: &Signatures, module: FileId, name: &str) -> Option<DefId> {
    let own = sigs.scopes.get(&module)?.get(name).and_then(|bindings| {
        bindings.iter().find_map(|binding| match binding {
            canoa_check::Binding::Def(def)
                if def.file == module
                    && sigs.defs.get(def).is_some_and(|d| d.vis != Vis::Private) =>
            {
                Some(*def)
            }
            _ => None,
        })
    });
    own.or_else(|| {
        let reexports = sigs.reexports.get(&module)?;
        reexports
            .iter()
            .find(|(def, _)| sigs.defs.get(def).is_some_and(|d| *d.name == *name))
            .map(|(def, _)| *def)
    })
}

/// An `ImportName` or `ImportAlias` occurrence.
fn imported(ctx: &Ctx, span: Span) -> Option<Target> {
    use canoa_check::{ImportNames, ImportTarget};
    let hir = &ctx.file.hir;
    let (index, site) = (hir.index.imports.iter().enumerate())
        .find(|(_, site)| site.whole.start <= span.start && span.end <= site.whole.end)?;
    let entry = || {
        (site.entries.iter())
            .position(|entry| entry.whole.start <= span.start && span.end <= entry.whole.end)
    };
    let text = &hir.text[span.start as usize..span.end as usize];
    match (
        ctx.snapshot.import_target(ctx.file.file, index)?,
        &hir.summary.imports.get(index)?.names,
    ) {
        (ImportTarget::Foreign { .. }, _) => Some(Target::Foreign(text.into())),
        (ImportTarget::Module(module), ImportNames::All(_)) => Some(Target::Module(*module)),
        (ImportTarget::Module(module), ImportNames::Names(names)) => {
            exported(ctx.sigs(), *module, &names.get(entry()?)?.0).map(Target::Def)
        }
        (ImportTarget::Module(module), ImportNames::ReExport(names)) => {
            exported(ctx.sigs(), *module, names.get(entry()?)?).map(Target::Def)
        }
        _ => None,
    }
}

/// The `TypeParam` nodes at `offset`: those of the innermost item that holds it, then those of its `impl`.
fn type_params_at(src: &Src, offset: u32) -> Vec<NodeId> {
    let hir = &src.hir;
    let holds = |id: ItemId| {
        let span = hir.index.items[id];
        span.start <= offset && offset <= span.end
    };
    let item = (hir.items.iter())
        .filter(|(id, _)| holds(*id))
        .min_by_key(|(id, _)| hir.index.items[*id].len());
    let items = item
        .into_iter()
        .flat_map(|(id, item)| [Some(id), item.parent])
        .flatten();
    items
        .filter_map(|item| child(&src.parse, src.node(item)?, K::TypeParamList))
        .flat_map(|list| children(&src.parse, list))
        .filter(|id| src.kind(*id) == K::TypeParam)
        .collect()
}

/// The name in the module scope of a name in a type: `m.T` for the `T` after a module alias.
fn scope_name(text: &str, span: Span) -> Option<&str> {
    let before = text.get(..span.start as usize)?;
    let start = before.strip_suffix('.').map_or(before.len(), |alias| {
        alias
            .trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '$')
            .len()
    });
    text.get(start..span.end as usize)
}

/// The lookup of a name in the type space (`types-and-checking.md`, section 3.2): the type parameters, the module
/// scope, the primitive types, the prelude scope.
fn type_space(ctx: &Ctx, offset: u32, name: &str) -> Option<Target> {
    let src = ctx.this();
    if let Some(node) = (type_params_at(&src, offset).into_iter())
        .find(|id| src.name(*id).is_some_and(|(_, text)| text == name))
    {
        return Some(Target::TypeParam(node));
    }
    let sigs = ctx.sigs();
    let bindings = sigs
        .scopes
        .get(&ctx.file.file)
        .and_then(|scope| scope.get(name));
    let bindings = bindings.map_or(&[][..], |bindings| bindings.as_slice());
    let def = |prelude: bool, kind: fn(&DefKind) -> bool| {
        bindings.iter().find_map(|binding| match binding {
            canoa_check::Binding::Def(def)
                if def.file.is_declaration() == prelude
                    && sigs.defs.get(def).is_some_and(|sig| kind(&sig.kind)) =>
            {
                Some(Target::Def(*def))
            }
            _ => None,
        })
    };
    def(false, is_type_def)
        .or_else(|| {
            bindings.iter().find_map(|binding| match binding {
                canoa_check::Binding::Module(module) => Some(Target::Module(*module)),
                _ => None,
            })
        })
        .or_else(|| {
            let primitive = PRIMITIVES.iter().find(|primitive| **primitive == name);
            primitive.map(|primitive| Target::Primitive(primitive))
        })
        .or_else(|| def(true, is_type_def))
        .or_else(|| def(true, |kind| matches!(kind, DefKind::Impl { .. })))
}

/// An occurrence in a type.
fn in_type_space(ctx: &Ctx, span: Span) -> Option<Target> {
    type_space(ctx, span.start, scope_name(&ctx.file.hir.text, span)?)
}

// The head line of a target (section 3.4, part 1).

/// The node of a field, a variant or a payload field of a declaration, by the names on its way.
fn member_node(ctx: &Ctx, def: DefId, path: &[&str]) -> Option<(Src, NodeId)> {
    let src = ctx.src(def.file)?;
    let mut node = src.node(src.item(def.decl)?)?;
    if src.kind(node) == K::TypeDecl {
        node = child(&src.parse, node, K::RecordType)?;
    }
    for name in path {
        node = children(&src.parse, node).into_iter().find(|id| {
            matches!(src.kind(*id), K::FieldDecl | K::Variant | K::PayloadField)
                && src.name(*id).is_some_and(|(_, text)| text == *name)
        })?;
    }
    Some((src, node))
}
/// The names of a member target on its way from its declaration.
fn member_path(sigs: &Signatures, target: &Target) -> Option<(DefId, Vec<Box<str>>)> {
    match *target {
        Target::Field(def, field) => match &sigs.defs.get(&def)?.kind {
            DefKind::Record { fields, .. } => {
                Some((def, vec![fields.get(field as usize)?.name.clone()]))
            }
            _ => None,
        },
        Target::Variant(def, variant) | Target::Payload(def, variant, _) => {
            let DefKind::Enum { variants, .. } = &sigs.defs.get(&def)?.kind else {
                return None;
            };
            let variant = variants.get(variant as usize)?;
            let mut path = vec![variant.name.clone()];
            if let Target::Payload(.., field) = *target {
                path.push(variant.fields.get(field as usize)?.name.clone());
            }
            Some((def, path))
        }
        _ => None,
    }
}

fn head_line(ctx: &Ctx, target: &Target) -> Option<String> {
    let sigs = ctx.sigs();
    match target {
        Target::Local(body, local) => {
            let hir = &ctx.file.hir;
            let declared = &hir.bodies[*body].locals[*local];
            let prefix = match declared.kind {
                canoa_check::LocalKind::Const => "const ",
                canoa_check::LocalKind::Let => "let ",
                _ => "",
            };
            let types = &ctx.file.types;
            let ty = types.bodies[*body].locals[*local];
            let ty = canoa_check::type_text_in(&types.types, ty, ctx.body_params(*body), sigs);
            Some(format!("{prefix}{}: {ty}", hir.names.name(declared.name)))
        }
        Target::Def(def) => {
            let head = head(ctx, *def)?.text;
            let sig = sigs.defs.get(def)?;
            let owner = sig.owner.and_then(|owner| sigs.defs.get(&owner));
            Some(match owner {
                Some(owner) if matches!(sig.kind, DefKind::Fn { .. }) => {
                    format!("impl {}\n{head}", owner.name)
                }
                _ => head,
            })
        }
        Target::Field(def, field) => {
            let sig = sigs.defs.get(def)?;
            let DefKind::Record {
                type_params,
                fields,
            } = &sig.kind
            else {
                return None;
            };
            let field = fields.get(*field as usize)?;
            let ty = canoa_check::ty_text(&field.ty, type_params, sigs);
            Some(format!("{}.{}: {ty}", sig.name, field.name))
        }
        Target::Payload(def, variant, field) => {
            let sig = sigs.defs.get(def)?;
            let DefKind::Enum {
                type_params,
                variants,
                ..
            } = &sig.kind
            else {
                return None;
            };
            let variant = variants.get(*variant as usize)?;
            let field = variant.fields.get(*field as usize)?;
            let ty = canoa_check::ty_text(&field.ty, type_params, sigs);
            Some(format!(
                "{}.{}.{}: {ty}",
                sig.name, variant.name, field.name
            ))
        }
        Target::Variant(def, _) => {
            let (_, path) = member_path(sigs, target)?;
            let (src, node) = member_node(ctx, *def, &[&path[0]])?;
            let start = first_word(&src.parse, node)?;
            let flat = src.flat(start..tokens_of(&src.parse, node).end);
            Some(format!("{}.{}", sigs.defs.get(def)?.name, flat.text))
        }
        Target::Module(module) => Some(format!("module {}", sigs.modules.get(module)?.0)),
        Target::TypeParam(node) => {
            let src = ctx.this();
            let (_, name) = src.name(*node)?;
            let tokens = tokens_of(&src.parse, *node);
            let extends = tokens
                .clone()
                .find(|token| src.parse.tokens.kind(*token) == K::ExtendsKw);
            Some(match extends {
                Some(extends) => {
                    format!("{name} extends {}", src.flat(extends + 1..tokens.end).text)
                }
                None => name.into(),
            })
        }
        Target::Primitive(name) => Some((*name).into()),
        Target::Foreign(name) => Some(format!("{name}: {{foreign}}")),
    }
}

// Hover (section 3.4).

pub struct Hover {
    pub span: Span,
    pub markdown: String,
}

pub fn hover(snapshot: &Snapshot, built: &Built, file: &FileResult, at: u32) -> Option<Hover> {
    let ctx = Ctx {
        snapshot,
        built,
        file,
    };
    let (target, span) = resolve(&ctx, at)?;
    let mut markdown = format!("```canoa\n{}\n```", head_line(&ctx, &target)?);
    if let Target::Def(def) = target {
        if let Some(doc) = doc(snapshot, built, def) {
            markdown.push_str(&format!("\n\n{doc}"));
        }
        if (built.signatures.defs.get(&def)).is_some_and(|signature| {
            signature.vis == Vis::Public
                || matches!(
                    signature.kind,
                    DefKind::Fn {
                        native: Some(_),
                        ..
                    } | DefKind::ExternType { .. }
                )
        }) {
            if built
                .diagnostics
                .iter()
                .any(|(_, diagnostic)| diagnostic.severity == canoa_base::Severity::Error)
            {
                markdown.push_str("\n\nNative signatures appear when the package has no errors.");
            } else {
                for target in [
                    canoa_base::Target::Ts,
                    canoa_base::Target::Rust,
                    canoa_base::Target::Swift,
                    canoa_base::Target::Kotlin,
                ] {
                    if snapshot
                        .project()
                        .targets
                        .iter()
                        .any(|configuration| configuration.target == target)
                        && let Some(head) = snapshot.native_head(def, target)
                    {
                        let target = canoa_project::target_name(target);
                        markdown.push_str(&format!("\n\n**{target}**\n```{target}\n{head}\n```"));
                    }
                }
            }
        }
    }
    Some(Hover { span, markdown })
}

// Go to definition (section 3.5).

/// The place of the name of a declaration.
fn name_of(ctx: &Ctx, def: DefId) -> Option<(FileId, Span)> {
    let src = ctx.src(def.file)?;
    let whole = src.hir.index.items[src.item(def.decl)?];
    Some((def.file, canoa_check::name_span(&src.hir, whole)))
}

pub fn definition(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    at: u32,
) -> Vec<(FileId, Span)> {
    let ctx = Ctx {
        snapshot,
        built,
        file,
    };
    let Some((target, _)) = resolve(&ctx, at) else {
        return Vec::new();
    };
    let sigs = ctx.sigs();
    let mut locations: Vec<_> = match &target {
        Target::Local(body, local) => {
            vec![(file.file, file.hir.index.bodies[*body].locals[*local])]
        }
        Target::Def(def) => {
            // A name that several `#if` branches import has the declarations of all of them.
            let choice = sigs.choices.get(def).into_iter().flatten();
            let defs: Vec<_> = choice.map(|(def, _)| *def).collect();
            let defs = if defs.is_empty() { vec![*def] } else { defs };
            let firsts: Vec<_> = (defs.iter())
                .map(|def| sigs.twins.get(def).copied().unwrap_or(*def))
                .collect();
            let twins = sigs.twins.iter().filter(|(_, of)| firsts.contains(of));
            (firsts.iter().copied().chain(twins.map(|(twin, _)| *twin)))
                .filter(|def| !def.file.is_declaration())
                .filter_map(|def| name_of(&ctx, def))
                .collect()
        }
        Target::Field(def, ..) | Target::Variant(def, ..) | Target::Payload(def, ..)
            if !def.file.is_declaration() =>
        {
            member_path(sigs, &target)
                .and_then(|(def, path)| {
                    let path: Vec<_> = path.iter().map(|name| &**name).collect();
                    let (src, node) = member_node(&ctx, def, &path)?;
                    Some((def.file, src.name(node)?.0))
                })
                .into_iter()
                .collect()
        }
        Target::Module(module) if !module.is_declaration() => vec![(*module, Span::default())],
        Target::TypeParam(node) => ctx
            .this()
            .name(*node)
            .map(|(span, _)| (file.file, span))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    };
    locations.sort_by(|a, b| (snapshot.path(a.0), a.1.start).cmp(&(snapshot.path(b.0), b.1.start)));
    locations
}

/// Canonical formatting stays in the pure editor layer.
pub fn format(text: &str, parse: &canoa_syntax::Parse) -> Option<String> {
    canoa_fmt::format(text, parse)
}

// Signature help (section 3.6).

#[derive(Debug)]
pub struct SignatureHelp {
    pub label: String,
    pub params: Vec<Span>,
    pub active: u32,
    pub documentation: Option<String>,
}

/// The `construct` of the prelude `impl` of a type, which a call of the type calls (`Error("no file")`).
fn construct(sigs: &Signatures, def: DefId) -> Option<DefId> {
    let ty = sigs.defs.get(&def)?;
    (sigs.defs.iter())
        .find(|(_, sig)| {
            &*sig.name == "construct"
                && matches!(sig.kind, DefKind::Fn { .. })
                && sig
                    .owner
                    .and_then(|owner| sigs.defs.get(&owner))
                    .is_some_and(|owner| {
                        matches!(owner.kind, DefKind::Impl { .. }) && owner.name == ty.name
                    })
                && sig.owner.is_some_and(|owner| owner.file == def.file)
        })
        .map(|(def, _)| *def)
}

/// The argument list of the innermost `CallExpr` that holds `at`: the one with the last `(`.
fn argument_list(parse: &Parse, at: u32) -> Option<NodeId> {
    let tokens = &parse.tokens;
    (parse.tree.nodes.iter().enumerate())
        .map(|(id, _)| NodeId(id as u32))
        .filter(|id| {
            let range = tokens_of(parse, *id);
            if parse.tree.node(*id).kind != K::ArgList
                || range.is_empty()
                || tokens.kind(range.start) != K::LParen
                || tokens.span(range.start).end > at
            {
                return false;
            }
            let last = range.end - 1;
            let closed = last > range.start
                && tokens.kind(last) == K::RParen
                && !children(parse, *id)
                    .iter()
                    .any(|child| tokens_of(parse, *child).contains(&last));
            (!closed || at <= tokens.span(last).start)
                && parent(parse, *id).is_some_and(|call| parse.tree.node(call).kind == K::CallExpr)
        })
        .max_by_key(|id| tokens_of(parse, *id).start)
}

/// The index of the argument at `at`: the separators of the list before it. A separator is a comma, or
/// the line end after an argument with no comma.
fn argument_index(parse: &Parse, list: NodeId, at: u32) -> u32 {
    let tokens = &parse.tokens;
    let children = children(parse, list);
    let mut count = 0;
    let mut line_end = false; // The last argument has a line end after it, and no comma yet.
    let mut argument = false; // An argument stands before the token, with no separator between.
    for token in tokens_of(parse, list) {
        if tokens.span(token).start >= at {
            break;
        }
        if (children.iter()).any(|child| tokens_of(parse, *child).contains(&token)) {
            count += u32::from(line_end);
            (line_end, argument) = (false, true);
            continue;
        }
        match tokens.kind(token) {
            K::Comma => {
                count += 1;
                (line_end, argument) = (false, false);
            }
            K::Newline => line_end |= argument,
            _ => {}
        }
    }
    count + u32::from(line_end)
}

pub fn signature_help(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    at: u32,
) -> Option<SignatureHelp> {
    let ctx = Ctx {
        snapshot,
        built,
        file,
    };
    let parse = &file.parse;
    let list = argument_list(parse, at)?;
    let call = parent(parse, list)?;
    let callee = node_span(parse, *children(parse, call).first()?);
    let (body, res) = file.hir.index.bodies.iter().find_map(|(body, spans)| {
        let res = &file.types.bodies[body].res;
        let mut exprs = spans.exprs.iter();
        exprs
            .find(|(expr, span)| **span == callee && res[*expr].is_some())
            .and_then(|(expr, _)| Some((body, res[expr]?)))
    })?;
    let sigs = ctx.sigs();
    let (label, params, rest, documentation) = match res {
        Res::Def(def) => {
            let def = match sigs.defs.get(&def)?.kind {
                DefKind::Fn { .. } => def,
                _ => construct(sigs, def)?,
            };
            let DefKind::Fn { params, .. } = &sigs.defs.get(&def)?.kind else {
                return None;
            };
            let rest = params.last().is_some_and(|param| param.rest);
            let head = head(&ctx, def)?;
            (head.text, head.params, rest, doc(snapshot, built, def))
        }
        Res::Local(local) => {
            let types = &file.types;
            let canoa_check::TypeData::Fn {
                params,
                result,
                is_async,
            } = &types.types[types.bodies[body].locals[local]]
            else {
                return None;
            };
            let text =
                |ty| canoa_check::type_text_in(&types.types, ty, ctx.body_params(body), sigs);
            let mut label = String::from(if *is_async { "async (" } else { "(" });
            let mut spans = Vec::new();
            for (index, param) in params.iter().enumerate() {
                if index > 0 {
                    label.push_str(", ");
                }
                let start = label.len() as u32;
                label.push_str(&text(*param));
                spans.push(Span::new(start, label.len() as u32));
            }
            label.push_str(&format!(") => {}", text(*result)));
            (label, spans, false, None)
        }
        _ => return None,
    };
    let mut active = argument_index(parse, list, at);
    if rest {
        active = active.min(params.len().saturating_sub(1) as u32);
    }
    Some(SignatureHelp {
        label,
        params,
        active,
        documentation,
    })
}

// Document symbols (section 3.7).

#[derive(Debug)]
pub struct DocumentSymbol {
    pub name: String,
    pub kind: u8,
    pub span: Span,
    pub selection: Span,
    pub children: Vec<DocumentSymbol>,
}
pub fn symbols(file: &FileResult) -> Vec<DocumentSymbol> {
    /// The span of a node with its doc comment.
    fn ranged(src: &Src, node: NodeId) -> Span {
        let span = node_span(&src.parse, node);
        doc_span(&src.parse, node).map_or(span, |doc| doc.cover(span))
    }
    fn member(src: &Src, node: NodeId, kind: u8) -> Option<DocumentSymbol> {
        let (selection, name) = src.name(node)?;
        Some(DocumentSymbol {
            name: name.into(),
            kind,
            span: ranged(src, node),
            selection,
            children: Vec::new(),
        })
    }
    fn item(src: &Src, id: ItemId) -> Option<DocumentSymbol> {
        let hir = &src.hir;
        let declaration = &hir.items[id];
        let node = src.node(id);
        let whole = hir.index.items[id];
        let span = node.map_or(whole, |node| ranged(src, node));
        let parts = |kind: K| {
            let node = node.and_then(|node| match kind {
                K::FieldDecl => child(&src.parse, node, K::RecordType),
                _ => Some(node),
            });
            let parts = node
                .map(|node| children(&src.parse, node))
                .unwrap_or_default();
            parts
                .into_iter()
                .filter(move |part| src.kind(*part) == kind)
        };
        let mut name = hir.names.name(declaration.name).to_string();
        let mut selection = canoa_check::name_span(hir, whole);
        let mut children = Vec::new();
        use canoa_check::ItemKind as I;
        let kind = match &declaration.kind {
            I::Fn { .. } if declaration.parent.is_some() => 6,
            I::Fn { .. } => 12,
            I::Record { .. } => {
                children = parts(K::FieldDecl)
                    .filter_map(|part| member(src, part, 8))
                    .collect();
                23
            }
            I::Enum { .. } => {
                children = parts(K::Variant)
                    .filter_map(|part| member(src, part, 22))
                    .collect();
                10
            }
            I::Alias { .. } => 26,
            I::Opaque | I::ExternType { .. } => 5,
            I::Impl { members, .. } => {
                name = format!("impl {name}");
                children = members.iter().filter_map(|id| item(src, *id)).collect();
                5
            }
            I::Const { .. } => 14,
            I::Let { .. } => 13,
            I::Test {
                name: test_name, ..
            } => {
                // The name is the token after `test`: a string, or the node of a template.
                let parse = &src.parse;
                let literal = node.and_then(|node| {
                    let tokens = tokens_of(parse, node);
                    let token = (tokens.start + 1..tokens.end)
                        .find(|token| !is_trivia(parse.tokens.kind(*token)))?;
                    let name = parse.tokens.span(token);
                    (crate::children(parse, node).into_iter())
                        .find(|child| parse.tree.node(*child).kind != K::Block)
                        .map(|child| node_span(parse, child))
                        .filter(|span| span.start == name.start)
                        .or(Some(name))
                });
                if let Some(literal) = literal {
                    selection = literal;
                }
                name = format!("test \"{test_name}\"");
                12
            }
        };
        Some(DocumentSymbol {
            name,
            kind,
            span,
            selection,
            children,
        })
    }
    let src = Src::of(file);
    (file.hir.items.iter())
        .filter(|(_, declaration)| declaration.parent.is_none())
        .filter_map(|(id, _)| item(&src, id))
        .collect()
}

/// The parser did not find the token that it needs, or a `return` stands inside an expression, so the tree is a guess.
fn missing_token(code: canoa_base::Code) -> bool {
    [
        "unterminated-string",
        "unterminated-template",
        "unterminated-comment",
        "statement-end",
        "expected-token",
        "expected-expression",
        "expected-type",
        "expected-pattern",
        "exit-place",
    ]
    .contains(&canoa_base::code_info(code).name)
}

/// Whether `name` has the letters of `word`, given in lower case, in their order, as the editors match.
pub fn matches_word(name: &str, word: &str) -> bool {
    let mut letters = name.chars().flat_map(char::to_lowercase);
    (word.chars()).all(|wanted| letters.any(|letter| letter == wanted))
}

/// The start of each top-level item, in source order.
fn item_starts(snapshot: &Snapshot, file: FileId) -> Vec<u32> {
    let Some(hir) = snapshot.hir(file) else {
        return Vec::new();
    };
    let mut starts: Vec<_> = (hir.items.iter())
        .filter(|(_, item)| item.parent.is_none())
        .map(|(id, _)| hir.index.items[id].start)
        .chain(hir.index.imports.iter().map(|site| site.whole.start))
        .collect();
    starts.sort_unstable();
    starts
}

/// The safe fixes of one round (CD-tsforms-8). Diagnostics arrive in TOOL12 order; stable sorting preserves that order on ties.
pub fn fix_plans(
    snapshot: &Snapshot,
    diagnostics: &[(FileId, Diagnostic)],
    selected: &std::collections::HashSet<FileId>,
) -> Result<Vec<(FileId, String, usize)>, String> {
    let items: BTreeMap<_, _> = (selected.iter())
        .map(|&file| (file, item_starts(snapshot, file)))
        .collect();
    let item = |file: FileId, at: u32| {
        let starts = items.get(&file).map_or(&[][..], Vec::as_slice);
        (file, starts.partition_point(|&start| start <= at))
    };
    let mut unread = std::collections::HashSet::new();
    for (file, diagnostic) in diagnostics {
        if missing_token(diagnostic.code) {
            let at = diagnostic.span.start;
            unread.extend([item(*file, at), item(*file, at.saturating_sub(1))]);
        }
    }
    let mut fixes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (file, diagnostic) in diagnostics {
        if selected.contains(file) {
            for fix in diagnostic.fixes.iter().filter(|fix| {
                fix.safe
                    && !fix.edits.is_empty()
                    && !(fix.edits.iter())
                        .any(|edit| unread.contains(&item(*file, edit.span.start)))
            }) {
                fixes.entry(*file).or_default().push(fix);
            }
        }
    }
    let mut plans = Vec::new();
    for (file, mut fixes) in fixes {
        let original = snapshot.text(file);
        fixes.sort_by_key(|fix| fix.edits.iter().map(|edit| edit.span.start).min());
        let mut edits: Vec<&TextEdit> = Vec::new();
        let mut count = 0;
        for fix in fixes {
            for (index, edit) in fix.edits.iter().enumerate() {
                let start = edit.span.start as usize;
                let end = edit.span.end as usize;
                if edit.file != file
                    || start > end
                    || end > original.len()
                    || !original.is_char_boundary(start)
                    || !original.is_char_boundary(end)
                    || fix.edits[..index].iter().any(|other| edit.conflicts(other))
                {
                    return Err(format!("Invalid safe fix in `{}`.", snapshot.path(file)));
                }
            }
            if fix
                .edits
                .iter()
                .any(|edit| edits.iter().any(|taken| edit.conflicts(taken)))
            {
                continue;
            }
            edits.extend(&fix.edits);
            count += 1;
        }
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.span.start));
        let mut text = original.to_string();
        for edit in edits {
            text.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
        }
        if text != *original {
            plans.push((file, text, count));
        }
    }
    plans.sort_by(|a, b| snapshot.path(a.0).cmp(snapshot.path(b.0)));
    Ok(plans)
}

pub fn code_actions(
    diagnostics: &[(FileId, Diagnostic)],
    file: FileId,
    span: Span,
) -> Vec<(&Diagnostic, &canoa_base::Fix)> {
    diagnostics
        .iter()
        .filter(|(id, diagnostic)| {
            *id == file && diagnostic.span.start <= span.end && span.start <= diagnostic.span.end
        })
        .flat_map(|(_, diagnostic)| diagnostic.fixes.iter().map(move |fix| (diagnostic, fix)))
        .collect()
}
/// One scalar-aligned edit, shared by formatting and fix-all responses.
pub fn minimal_edit(before: &str, after: &str) -> Option<(Span, String)> {
    if before == after {
        return None;
    }
    let mut prefix = before
        .bytes()
        .zip(after.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !before.is_char_boundary(prefix) || !after.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let mut suffix = before[prefix..]
        .bytes()
        .rev()
        .zip(after[prefix..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !before.is_char_boundary(before.len() - suffix)
        || !after.is_char_boundary(after.len() - suffix)
    {
        suffix -= 1;
    }
    Some((
        Span::new(prefix as u32, (before.len() - suffix) as u32),
        after[prefix..after.len() - suffix].to_string(),
    ))
}

#[cfg(test)]
mod generic_enum_tests {
    use super::*;
    use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};
    use std::sync::Arc;
    const SOURCE: &str = "import { Envelope, User } from \"./library\"\nfn inspect(event: Envelope<User>) { if (event is .Value) { print(event.value.name) }; _ = event.value }\n";
    fn details(
        workspace: &mut Workspace,
        field_type: &str,
    ) -> (Vec<Completion>, Vec<Completion>, Vec<Completion>, String) {
        workspace.set_text("src/library.cn", Arc::from(format!("export type User = {{ name: {field_type}, age: int }}; export enum Envelope<T> {{ Value(value: T), Empty }}")));
        let snapshot = workspace.snapshot();
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: canoa_project::FactsMode::Inferred,
                probe: false,
            },
        });
        let file = built
            .files
            .iter()
            .find(|file| snapshot.path(file.file) == "src/main.cn")
            .unwrap();
        let inside = SOURCE.find("event.value.name").unwrap();
        let outside = SOURCE.rfind("event.value").unwrap();
        let fields = completion(&snapshot, &built, file, (inside + "event.".len()) as u32).items;
        let nested = completion(
            &snapshot,
            &built,
            file,
            (inside + "event.value.".len()) as u32,
        )
        .items;
        let after = completion(&snapshot, &built, file, (outside + "event.".len()) as u32).items;
        let text = hover(&snapshot, &built, file, (inside + "event.".len()) as u32)
            .unwrap()
            .markdown;
        (fields, nested, after, text)
    }
    #[test]
    fn generic_display_queries_preserve_optional_arguments_and_nested_record_types() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        let source = "import {Box,User,text} from \"./library\"; export fn inspect(flag:bool,user:User){const wrapped:Box<Box<User>>={value:{value:user}};const optional:string?=flag?\"value\":null;const rendered=text(optional);print(wrapped.value.value.name);print(rendered)}";
        workspace.set_text("src/main.cn", Arc::from(source));
        for field_type in ["string", "int", "string"] {
            workspace.set_text("src/library.cn",Arc::from(format!("export type User={{name:{field_type}}};export type Box<T>={{value:T}};export fn text<T extends Display>(value:T):string{{return string(value)}}")));
            let snapshot = workspace.snapshot();
            let built = snapshot.build(&Request {
                files: Files::All,
                goal: Goal::Check,
                options: BuildOptions {
                    debug: true,
                    ownership: true,
                    facts: canoa_project::FactsMode::Inferred,
                    probe: false,
                },
            });
            let file = built
                .files
                .iter()
                .find(|file| snapshot.path(file.file) == "src/main.cn")
                .unwrap();
            let at = source.find("wrapped.value.value.name").unwrap();
            let outer = completion(&snapshot, &built, file, (at + "wrapped.".len()) as u32).items;
            let detail = |items: &[Completion], text: &str| {
                items
                    .iter()
                    .any(|item| item.detail.as_deref() == Some(text))
            };
            assert!(detail(&outer, "Box.value: Box<User>"));
            let inner = completion(
                &snapshot,
                &built,
                file,
                (at + "wrapped.value.value.".len()) as u32,
            )
            .items;
            assert!(detail(&inner, &format!("User.name: {field_type}")));
            let rendered = (source.rfind("rendered").unwrap() + 1) as u32;
            let result = hover(&snapshot, &built, file, rendered).unwrap().markdown;
            assert_eq!(result, "```canoa\nconst rendered: string\n```");
            let call = source.find("text(optional)").unwrap();
            let at = (call + "text(opt".len()) as u32;
            let help = signature_help(&snapshot, &built, file, at).unwrap();
            assert_eq!(
                help.label,
                "export fn text<T extends Display>(value:T):string"
            );
        }
    }
    #[test]
    fn a_module_alias_completes_and_leads_to_the_exports_of_its_module() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        workspace.set_text(
            "src/other.cn",
            Arc::from("export type Extra = { own: int }"),
        );
        workspace.set_text("src/lib.cn", Arc::from("export { Extra } from \"./other\"; export type Item = { size: int }; export const top = 1; const hidden = 2; export fn make(): Item { return { size: hidden } }"));
        let source = "import * as lib from \"./lib\"; export fn inspect(item: lib.Item): int { return lib.top + item.size }";
        workspace.set_text("src/main.cn", Arc::from(source));
        let snapshot = workspace.snapshot();
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: canoa_project::FactsMode::Inferred,
                probe: false,
            },
        });
        let find = |path: &str| {
            let mut files = built.files.iter();
            files.find(|file| snapshot.path(file.file) == path).unwrap()
        };
        let (file, library) = (find("src/main.cn"), find("src/lib.cn"));
        let alias = source.find("lib.top").unwrap() as u32;
        let names = |at| {
            completion(&snapshot, &built, file, at)
                .items
                .into_iter()
                .map(|item| item.label)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(alias + 4), ["Extra", "Item", "make", "top"]);
        let scope = names(alias);
        assert!(scope.contains(&"lib".into()) && !scope.iter().any(|name| name.contains('.')));
        let ty = source.find("lib.Item").unwrap() as u32 + 4;
        for (at, name) in [(ty, "Item"), (alias + 4, "top")] {
            let (target, span) = definition(&snapshot, &built, file, at)[0];
            assert_eq!(target, library.file);
            let text = &library.hir.text[span.start as usize..span.end as usize];
            assert_eq!(text, name);
            let text = hover(&snapshot, &built, file, at).unwrap().markdown;
            assert!(text.contains(name), "{text}");
        }
        let text = hover(&snapshot, &built, file, alias).unwrap().markdown;
        assert_eq!(text, "```canoa\nmodule lib\n```");
    }
    #[test]
    fn canonical_error_getters_are_properties_and_shadowing_updates_completion() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        let canonical = "export fn inspect(){const failure=Error(\"x\");print(failure.message)}";
        let user = "export type Error={own:int}; export fn inspect(failure:Error){_ = failure.own}";
        for source in [canonical, user, canonical] {
            workspace.set_text("src/main.cn", Arc::from(source));
            let snapshot = workspace.snapshot();
            let built = snapshot.build(&Request {
                files: Files::All,
                goal: Goal::Check,
                options: BuildOptions {
                    debug: true,
                    ownership: true,
                    facts: canoa_project::FactsMode::Inferred,
                    probe: false,
                },
            });
            let file = built
                .files
                .iter()
                .find(|file| snapshot.path(file.file) == "src/main.cn")
                .unwrap();
            let offset = (source.find("failure.").unwrap() + "failure.".len()) as u32;
            let items = completion(&snapshot, &built, file, offset).items;
            if source == canonical {
                for name in ["name", "message"] {
                    let detail = format!("impl Error\nfn {name}(self): string");
                    assert!(
                        items.iter().any(|item| item.label == name
                            && item.detail.as_deref() == Some(&*detail)
                            && item.kind == CompletionKind::Field),
                        "{name}: {items:?}"
                    );
                }
                assert!(
                    !items
                        .iter()
                        .any(|item| item.label == "stack" || item.label == "cause")
                );
                let at = (source.find("\"x\"").unwrap() + 1) as u32;
                let help = signature_help(&snapshot, &built, file, at).unwrap();
                assert_eq!(help.label, "fn construct(message: string): Error");
                let description = hover(&snapshot, &built, file, offset).unwrap().markdown;
                assert!(
                    description.contains("impl Error\nfn message(self): string"),
                    "{description}"
                );
            } else {
                assert!(
                    items.iter().any(|item| item.label == "own"
                        && item.detail.as_deref() == Some("Error.own: int"))
                );
                assert!(
                    !items
                        .iter()
                        .any(|item| item.label == "name" || item.label == "message")
                );
            }
        }
    }
    #[test]
    fn canonical_void_success_has_no_payload_completion_and_updates_after_edits() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        for success in ["void", "int", "void"] {
            let source = format!(
                "export fn inspect(event:Result<{success},string>) {{ if(event is .Ok) {{ _ = event.value }} }}"
            );
            let offset = (source.find("event.value").unwrap() + "event.".len()) as u32;
            workspace.set_text("src/main.cn", Arc::from(source));
            let snapshot = workspace.snapshot();
            let built = snapshot.build(&Request {
                files: Files::All,
                goal: Goal::Check,
                options: BuildOptions {
                    debug: true,
                    ownership: true,
                    facts: canoa_project::FactsMode::Inferred,
                    probe: false,
                },
            });
            let file = built
                .files
                .iter()
                .find(|file| snapshot.path(file.file) == "src/main.cn")
                .unwrap();
            let items = completion(&snapshot, &built, file, offset).items;
            assert_eq!(
                items.iter().any(|item| item.label == "value"),
                success == "int"
            );
            if success == "int" {
                let detail = Some("Result.Ok.value: int");
                assert!(items.iter().any(|item| item.detail.as_deref() == detail));
            }
        }
    }
    #[test]
    fn applied_payload_completion_hover_and_invalidation_follow_variant_proofs() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        workspace.set_text("src/main.cn", Arc::from(SOURCE));
        for field_type in ["string", "int", "string"] {
            let (fields, nested, after, hover) = details(&mut workspace, field_type);
            let has = |items: &[Completion], label: &str, detail: &str| {
                items
                    .iter()
                    .any(|item| item.label == label && item.detail.as_deref() == Some(detail))
            };
            assert!(
                has(&fields, "value", "Envelope.Value.value: User"),
                "{fields:?}"
            );
            assert!(has(&nested, "name", &format!("User.name: {field_type}")));
            assert!(has(&nested, "age", "User.age: int"));
            assert!(!after.iter().any(|item| item.label == "value"));
            assert!(hover.contains("Envelope.Value.value: T"), "{hover}");
        }
    }
}
#[cfg(test)]
mod source_tests {
    use super::*;
    use canoa_project::{BuildOptions, Files, Goal, Request, Workspace};

    /// The snapshot and the build of a package whose module `src/main.cn` holds `source`.
    pub(super) fn build(source: &str) -> (Arc<Snapshot>, Built) {
        build_with(&[], source)
    }
    /// The same with other modules: each has a path and a text.
    fn build_with(modules: &[(&str, &str)], source: &str) -> (Arc<Snapshot>, Built) {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        workspace.set_text("src/main.cn", Arc::from(source));
        for (path, text) in modules {
            workspace.set_text(path, Arc::from(*text));
        }
        let snapshot = workspace.snapshot();
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: canoa_project::FactsMode::Inferred,
                probe: false,
            },
        });
        (snapshot, built)
    }
    pub(super) fn main<'a>(snapshot: &Snapshot, built: &'a Built) -> &'a FileResult {
        let mut files = built.files.iter();
        files
            .find(|file| snapshot.path(file.file) == "src/main.cn")
            .unwrap()
    }
    /// The offset right after the first `needle` of `source`.
    fn after(source: &str, needle: &str) -> u32 {
        (source.find(needle).unwrap() + needle.len()) as u32
    }

    #[test]
    fn a_head_is_the_source_text_with_single_spaces_and_no_comments() {
        let source = "/** Adds. */\n@ts(inline)\nexport fn add(\n  a: int, // the first\n  b: int /* second */,\n): int { return a + b }\n\nconst limit = 3\nlet ratio: float = 1.5\n\nexport fn main() { print(add(limit, 2)); print(ratio) }\n";
        let (snapshot, built) = build(source);
        let file = main(&snapshot, &built);
        let markdown = |needle| {
            hover(&snapshot, &built, file, after(source, needle))
                .unwrap()
                .markdown
        };
        assert_eq!(
            markdown("print(ad"),
            "```canoa\nexport fn add( a: int, b: int , ): int\n```\n\nAdds."
        );
        assert_eq!(markdown("(add(lim"), "```canoa\nconst limit: int\n```");
        assert_eq!(markdown("print(rat"), "```canoa\nlet ratio: float\n```");
    }

    #[test]
    fn a_value_that_takes_a_variant_keeps_its_own_target() {
        let source = r#"type User = { name: string, tags: string[] }
enum Css { hover(style: Css[]), width(value: int) }
enum Part { from Words(text: string?), from Live(run: () => string), from Style(style: Css[]) }
fn log(...parts: Part[]): int { return parts.length }
fn now(): string { return "" }
fn row(name: string): string { return name }
export fn main() {
  const user: User = { name: "Ada", tags: [] }
  const maybe: string? = null
  print(log(user.name, maybe, now, ...user.tags, ...user.tags.map(row), { "hover": { width: 1 } }))
}
"#;
        let (snapshot, built) = build(source);
        let file = main(&snapshot, &built);
        assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
        for (needle, head, declared) in [
            ("log(us", "const user: User", "const "),
            ("log(user.na", "User.name: string", "type User = { "),
            (
                ", may",
                "const maybe: string?",
                "User = { name: \"Ada\", tags: [] }\n  const ",
            ),
            (", no", "fn now(): string", "return parts.length }\nfn "),
            (", ...us", "const user: User", "const "),
            (
                ", ...user.ta",
                "User.tags: string[]",
                "type User = { name: string, ",
            ),
            (
                ".map(ro",
                "fn row(name: string): string",
                "return \"\" }\nfn ",
            ),
            ("{ \"hov", "Css.hover(style: Css[])", "enum Css { "),
            ("{ wid", "Css.width(value: int)", "hover(style: Css[]), "),
        ] {
            let at = after(source, needle);
            let hover = hover(&snapshot, &built, file, at).expect(needle).markdown;
            assert_eq!(hover, format!("```canoa\n{head}\n```"), "{needle}");
            let found = definition(&snapshot, &built, file, at);
            assert_eq!(found.len(), 1, "{needle}");
            assert_eq!(found[0].1.start, after(source, declared), "{needle}");
        }
    }

    #[test]
    fn a_broken_parameter_list_has_a_head() {
        let source = "export fn main(() { let value = 2 }\n";
        let (snapshot, built) = build(source);
        let file = &built.files[0];
        for at in 0..source.len() as u32 {
            hover(&snapshot, &built, file, at);
            completion(&snapshot, &built, file, at);
        }
    }

    #[test]
    fn a_loop_without_a_list_has_each_name_of_its_body_once() {
        let source = "export fn main() {\n  for (&value of ) { value++ }\n}\n";
        let (snapshot, built) = build(source);
        let at = source.find("value++").unwrap() as u32;
        let edits = rename(&snapshot, &built, &built.files[0], at, "item", false).unwrap();
        assert_eq!(edits.len(), 2, "{edits:?}");
    }

    #[test]
    fn a_function_of_two_disjoint_branches_has_two_definitions_in_source_order() {
        let source = "#if (ts) {\n  fn now(): int { return 1 }\n}\n#if (!ts) {\n  fn now(): int { return 2 }\n}\nexport fn main() { print(now()) }\n";
        let (snapshot, built) = build(source);
        let file = main(&snapshot, &built);
        let found = definition(&snapshot, &built, file, after(source, "print(no"));
        let first = source.find("now").unwrap() as u32;
        let second = source.rfind("fn now").unwrap() as u32 + 3;
        assert_eq!(
            found,
            [
                (file.file, Span::new(first, first + 3)),
                (file.file, Span::new(second, second + 3)),
            ]
        );
    }

    #[test]
    fn a_name_that_two_branches_import_has_the_declarations_of_both() {
        let source = "#if (ts) {\n  import { save } from \"./web\"\n} #else {\n  import { save } from \"./app\"\n}\nexport fn main() { save(1) }\n";
        let web = "/** Saves. */\nexport fn save(value: int) { print(value) }\n";
        let app = "export fn save(value: int) { print(value) }\n";
        let modules = [("src/app.cn", app), ("src/web.cn", web)];
        let (snapshot, built) = build_with(&modules, source);
        assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
        let file = main(&snapshot, &built);
        let at = after(source, "main() { sa");
        let found = definition(&snapshot, &built, file, at).into_iter();
        let found: Vec<_> = found
            .map(|(file, span)| (snapshot.path(file), span))
            .collect();
        assert_eq!(
            found,
            [
                ("src/app.cn", Span::new(10, 14)),
                ("src/web.cn", Span::new(24, 28)),
            ]
        );
        let shown = hover(&snapshot, &built, file, at).unwrap().markdown;
        assert_eq!(shown, "```canoa\nexport fn save(value: int)\n```\n\nSaves.");
        let help = signature_help(&snapshot, &built, file, after(source, "save(1")).unwrap();
        assert_eq!(help.label, "export fn save(value: int)");
        let list = completion::completion(&snapshot, &built, file, at);
        let item = list.items.iter().find(|item| item.label == "save").unwrap();
        assert_eq!(item.detail.as_deref(), Some("export fn save(value: int)"));
    }

    #[test]
    fn signature_help_holds_the_closing_parenthesis_and_not_the_text_after_it() {
        let source =
            "fn add(a: int, b: int): int { return a + b }\nexport fn main() { print(add(1, 2)) }\n";
        let (snapshot, built) = build(source);
        let file = main(&snapshot, &built);
        let inner = signature_help(&snapshot, &built, file, after(source, "add(1, 2")).unwrap();
        assert_eq!(
            (inner.label.as_str(), inner.active),
            ("fn add(a: int, b: int): int", 1)
        );
        let outer = signature_help(&snapshot, &built, file, after(source, "add(1, 2)")).unwrap();
        assert_eq!(
            (outer.label.as_str(), outer.active),
            ("fn print<T extends Display>(value: T)", 0)
        );
    }

    #[test]
    fn signature_help_counts_the_line_ends_between_arguments() {
        let source = "fn add(a: int, b: int): int { return a + b }\nexport fn main() { print(add(\n  1 \n  22\n)) }\n";
        let (snapshot, built) = build(source);
        assert!(built.diagnostics.is_empty(), "{:?}", built.diagnostics);
        let file = main(&snapshot, &built);
        for (text, active) in [("add(\n  1", 0), ("add(\n  1 \n  2", 1)] {
            let help = signature_help(&snapshot, &built, file, after(source, text)).unwrap();
            assert_eq!(help.active, active);
        }
    }
}
