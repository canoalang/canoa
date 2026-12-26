//! The type of a name, the ranges to fold and the ranges to select (editors and LSP, sections 3.14 to 3.16).
use super::*;
use canoa_check::Ty;

/// The names of the declarations that the type of the name at `at` has: `User` for a `users: User[]`.
pub fn type_definition(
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
    let sigs = ctx.sigs();
    let mut defs = Vec::new();
    match resolve(&ctx, at).map(|(target, _)| target) {
        Some(Target::Local(body, local)) => {
            let types = &file.types;
            let ty = types.bodies[body].locals[local];
            named(&canoa_check::type_tree(&types.types, ty), &mut defs);
        }
        Some(Target::Def(def)) => match sigs.defs.get(&def).map(|sig| &sig.kind) {
            Some(DefKind::Fn { result, .. }) => named(result, &mut defs),
            Some(DefKind::Const(Some(ty)) | DefKind::Let(Some(ty))) => named(ty, &mut defs),
            Some(DefKind::Const(None) | DefKind::Let(None)) => {
                let src = ctx.src(def.file);
                if let Some(src) = &src
                    && let Some(item) = src.item(def.decl)
                    && let Some(types) = &src.types
                {
                    let ty = canoa_check::type_tree(&types.types, types.items[item]);
                    named(&ty, &mut defs);
                }
            }
            Some(kind) if is_type_def(kind) => defs.push(def),
            _ => {}
        },
        Some(Target::Field(def, field)) => {
            if let Some(DefKind::Record { fields, .. }) = sigs.defs.get(&def).map(|sig| &sig.kind)
                && let Some(field) = fields.get(field as usize)
            {
                named(&field.ty, &mut defs);
            }
        }
        Some(Target::Payload(def, variant, field)) => {
            if let Some(DefKind::Enum { variants, .. }) = sigs.defs.get(&def).map(|sig| &sig.kind)
                && let Some(variant) = variants.get(variant as usize)
                && let Some(field) = variant.fields.get(field as usize)
            {
                named(&field.ty, &mut defs);
            }
        }
        Some(Target::Variant(def, _)) => defs.push(def),
        _ => {}
    }
    let mut found = Vec::new();
    for def in defs {
        if !def.file.is_declaration()
            && let Some(place) = name_of(&ctx, def)
            && !found.contains(&place)
        {
            found.push(place);
        }
    }
    found
}

/// The declarations that a type names, in the order of its text.
fn named(ty: &Ty, defs: &mut Vec<DefId>) {
    match ty {
        Ty::Named(def, args) => {
            defs.push(*def);
            args.iter().for_each(|ty| named(ty, defs));
        }
        Ty::Optional(ty) | Ty::Array(ty) | Ty::Set(ty) => named(ty, defs),
        Ty::Map(key, value) => {
            named(key, defs);
            named(value, defs);
        }
        Ty::Tuple(types) => types.iter().for_each(|ty| named(ty, defs)),
        Ty::Shape(fields) => fields.iter().for_each(|(_, ty)| named(ty, defs)),
        Ty::Fn { params, result, .. } => {
            params.iter().for_each(|ty| named(ty, defs));
            named(result, defs);
        }
        _ => {}
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FoldKind {
    Comment,
    Imports,
    Region,
}
/// The lines `first..=last`, of which the first stays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fold {
    pub first: u32,
    pub last: u32,
    pub kind: Option<FoldKind>,
}

/// The parts of a file that an editor can fold, in the order of their first lines; one for each first line.
pub fn folds(parse: &Parse, text: &str) -> Vec<Fold> {
    let lines = canoa_base::LineIndex::new(text);
    let line = |at: u32| lines.line_col(text, at, canoa_base::Encoding::Utf8).line;
    let mut folds: Vec<Fold> = Vec::new();
    let mut add = |first: u32, last: u32, kind: Option<FoldKind>| {
        if first < last {
            folds.push(Fold { first, last, kind });
        }
    };
    let (mut open, mut regions) = (Vec::new(), Vec::new());
    // The line comments, each alone on its line, that follow one another.
    let mut comments: Option<(u32, u32)> = None;
    let mut code = None;
    for token in 0..parse.tokens.len() {
        let kind = parse.tokens.kind(token);
        if matches!(kind, K::Whitespace | K::Newline) {
            continue;
        }
        let span = parse.tokens.span(token);
        let (first, last) = (line(span.start), line(span.end));
        if kind == K::LineComment {
            let words = text[span.start as usize + 2..span.end as usize].trim();
            let word = words.strip_prefix('#').unwrap_or(words);
            let word = word.split_whitespace().next();
            if word == Some("region") {
                regions.push(first);
            } else if word == Some("endregion")
                && let Some(start) = regions.pop()
            {
                add(start, first, Some(FoldKind::Region));
            } else if code != Some(first) {
                comments = match comments {
                    Some((start, end)) if end + 1 == first => Some((start, first)),
                    before => {
                        if let Some((start, end)) = before {
                            add(start, end, Some(FoldKind::Comment));
                        }
                        Some((first, first))
                    }
                };
            }
            continue;
        }
        code = Some(last);
        match kind {
            K::BlockComment | K::DocComment => add(first, last, Some(FoldKind::Comment)),
            K::RawText => add(first, last.saturating_sub(1), None),
            K::LBrace | K::LBrack | K::LParen => open.push((kind, first)),
            K::RBrace | K::RBrack | K::RParen => {
                let pair = match kind {
                    K::RBrace => K::LBrace,
                    K::RBrack => K::LBrack,
                    _ => K::LParen,
                };
                // A bracket with no partner closes nothing, and one that code being typed left open has no fold.
                if let Some(at) = open.iter().rposition(|(kind, _)| *kind == pair) {
                    add(open[at].1, first.saturating_sub(1), None);
                    open.truncate(at);
                }
            }
            _ => {}
        }
    }
    if let Some((start, end)) = comments {
        add(start, end, Some(FoldKind::Comment));
    }
    let mut imports: Option<(u32, u32)> = None;
    for node in children(parse, parse.tree.root()) {
        if parse.tree.node(node).kind == K::ImportDecl {
            let span = node_span(parse, node);
            let first = imports.map_or(line(span.start), |(first, _)| first);
            imports = Some((first, line(span.end)));
        } else if let Some((first, last)) = imports.take() {
            add(first, last, Some(FoldKind::Imports));
        }
    }
    if let Some((first, last)) = imports {
        add(first, last, Some(FoldKind::Imports));
    }
    folds.sort_by_key(|fold| (fold.first, std::cmp::Reverse(fold.last)));
    folds.dedup_by_key(|fold| fold.first);
    folds
}

/// The ranges around `at` that a person can select one after the other, the innermost first.
pub fn selections(parse: &Parse, at: u32) -> Vec<Span> {
    let word = word_range(parse, at);
    let token = token_at(parse, word.start).or_else(|| left_token(parse, at));
    let mut spans = Vec::new();
    if let Some(token) = token {
        if !is_trivia(parse.tokens.kind(token)) || parse.tokens.kind(token) == K::DocComment {
            spans.push(parse.tokens.span(token));
        }
        spans.extend(
            ancestors(parse, token)
                .into_iter()
                .map(|node| node_span(parse, node)),
        );
    }
    let mut found: Vec<Span> = Vec::new();
    for span in spans {
        let last = found.last().copied();
        if span.start <= at
            && at <= span.end
            && last
                .is_none_or(|last| span.start <= last.start && last.end <= span.end && span != last)
        {
            found.push(span);
        }
    }
    found
}
