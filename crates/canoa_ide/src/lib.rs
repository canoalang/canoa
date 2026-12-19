//! Pure editor features over compiler results. No filesystem or protocol types.
use canoa_base::{Diagnostic, FileId, Span, TextEdit};
use canoa_check::{
    Binding, DefId, DefKind, FileTypes, Res, Role, Signatures, Ty, TypeData, TypeId,
};
use canoa_project::{Built, FileResult, Snapshot};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Completion {
    pub name: String,
    pub kind: u8,
    pub detail: String,
    pub replace: Span,
}
fn contains(span: Span, at: u32) -> bool {
    span.start <= at && at <= span.end
}
fn ty_name(ty: &Ty, sigs: &Signatures) -> String {
    format_type(ty, sigs, &[])
}
fn format_type(ty: &Ty, sigs: &Signatures, args: &[String]) -> String {
    let rec = |ty| format_type(ty, sigs, args);
    match ty {
        Ty::Error => "{error}".into(),
        Ty::Never => "never".into(),
        Ty::Void => "void".into(),
        Ty::Bool => "bool".into(),
        Ty::Int => "int".into(),
        Ty::Float => "float".into(),
        Ty::Char => "char".into(),
        Ty::Bytes => "Bytes".into(),
        Ty::TextWriter => "TextWriter".into(),
        Ty::String => "string".into(),
        Ty::Fixed(v) => format!("{v:?}").to_lowercase(),
        Ty::Foreign => "{foreign}".into(),
        Ty::Param(i) => args
            .get(*i as usize)
            .cloned()
            .unwrap_or_else(|| format!("T{i}")),
        Ty::Optional(t) => format!("{}?", rec(t)),
        Ty::Array(t) => format!("{}[]", rec(t)),
        Ty::Map(k, v) => format!("Map<{}, {}>", rec(k), rec(v)),
        Ty::Set(t) => format!("Set<{}>", rec(t)),
        Ty::Tuple(ts) => format!("[{}]", ts.iter().map(rec).collect::<Vec<_>>().join(", ")),
        Ty::Shape(fs) => format!(
            "{{ {} }}",
            fs.iter()
                .map(|(n, t)| format!("{n}: {}", rec(t)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Ty::Named(d, ts) => format!(
            "{}{}",
            sigs.defs.get(d).map_or("<unknown>", |d| &d.name),
            if ts.is_empty() {
                String::new()
            } else {
                format!("<{}>", ts.iter().map(rec).collect::<Vec<_>>().join(", "))
            }
        ),
        Ty::Fn {
            params,
            result,
            is_async,
        } => format!(
            "{}fn({}): {}",
            if *is_async { "async " } else { "" },
            params.iter().map(rec).collect::<Vec<_>>().join(", "),
            rec(result)
        ),
    }
}
fn type_name(id: TypeId, types: &FileTypes, sigs: &Signatures) -> String {
    type_name_with(id, types, sigs, &[])
}
fn type_name_with(id: TypeId, types: &FileTypes, sigs: &Signatures, args: &[String]) -> String {
    let rec = |id| type_name_with(id, types, sigs, args);
    match &types.types[id] {
        TypeData::Optional(t) => format!("{}?", rec(*t)),
        TypeData::Array(t) => format!("{}[]", rec(*t)),
        TypeData::Map(k, v) => format!("Map<{}, {}>", rec(*k), rec(*v)),
        TypeData::Set(t) => format!("Set<{}>", rec(*t)),
        TypeData::Tuple(ts) => format!(
            "[{}]",
            ts.iter().map(|t| rec(*t)).collect::<Vec<_>>().join(", ")
        ),
        TypeData::Shape(fs) => format!(
            "{{ {} }}",
            fs.iter()
                .map(|(n, t)| format!("{n}: {}", rec(*t)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        TypeData::Named(d, ts) => format!(
            "{}{}",
            sigs.defs.get(d).map_or("<unknown>", |d| &d.name),
            if ts.is_empty() {
                String::new()
            } else {
                format!(
                    "<{}>",
                    ts.iter().map(|t| rec(*t)).collect::<Vec<_>>().join(", ")
                )
            }
        ),
        TypeData::Fn {
            params,
            result,
            is_async,
        } => format!(
            "{}fn({}): {}",
            if *is_async { "async " } else { "" },
            params
                .iter()
                .map(|t| rec(*t))
                .collect::<Vec<_>>()
                .join(", "),
            rec(*result)
        ),
        TypeData::Fixed(value) => format!("{value:?}").to_lowercase(),
        TypeData::Param(i) => args
            .get(*i as usize)
            .cloned()
            .unwrap_or_else(|| format!("T{i}")),
        TypeData::Error => "{error}".into(),
        other => format!("{other:?}").to_lowercase(),
    }
}
fn def_detail(def: DefId, sigs: &Signatures) -> (u8, String) {
    let d = &sigs.defs[&def];
    let name = &d.name;
    let type_params = if let DefKind::Fn { type_params, .. }
    | DefKind::Record { type_params, .. }
    | DefKind::Enum { type_params, .. } = &d.kind
    {
        type_params
            .iter()
            .map(|param| param.name.to_string())
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let generic = if type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", type_params.join(", "))
    };
    match &d.kind {
        DefKind::Opaque { .. } => (22, format!("type {name}")),
        DefKind::Fn {
            intrinsic: Some(key),
            ..
        } if key.as_ref() == "error.construct" => (3, "fn Error(message: string): Error".into()),
        DefKind::Fn {
            intrinsic: Some(key),
            ..
        } if key.as_ref() == "string.construct" => (3, "fn string<T>(value: T): string".into()),
        DefKind::Fn { marks, result, .. } if marks.0 & (1 << 4) != 0 => {
            let owner = d
                .owner
                .and_then(|owner| sigs.defs.get(&owner))
                .map_or("", |owner| owner.name.as_ref());
            (
                10,
                format!(
                    "{owner}.{name}: {}",
                    format_type(result, sigs, &type_params)
                ),
            )
        }
        DefKind::Fn {
            params,
            result,
            is_async,
            ..
        }
        | DefKind::ExternFn {
            params,
            result,
            is_async,
            ..
        } => (
            3,
            format!(
                "{}{}fn {name}{generic}({}): {}",
                if d.vis == canoa_check::Vis::Public {
                    "public "
                } else {
                    ""
                },
                if *is_async { "async " } else { "" },
                params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, format_type(&p.ty, sigs, &type_params)))
                    .collect::<Vec<_>>()
                    .join(", "),
                format_type(result, sigs, &type_params)
            ),
        ),
        DefKind::Record { .. } | DefKind::Alias { .. } | DefKind::ExternType { .. } => {
            (22, format!("type {name}{generic}"))
        }
        DefKind::Enum { .. } => (13, format!("enum {name}")),
        DefKind::Const(t) | DefKind::Let(t) => (
            6,
            format!(
                "{name}: {}",
                t.as_ref()
                    .map(|t| ty_name(t, sigs))
                    .unwrap_or_else(|| "<inferred>".into())
            ),
        ),
        DefKind::Impl { target, .. } => (if target.is_some() { 22 } else { 9 }, name.to_string()),
    }
}
fn body_args(file: &FileResult, body: canoa_check::BodyId, sigs: &Signatures) -> Vec<String> {
    file.hir
        .items
        .iter()
        .find_map(|(_, item)| {
            if !matches!(item.kind,canoa_check::ItemKind::Fn{body:id,..} if id==body) {
                return None;
            }
            let def = DefId {
                file: file.file,
                decl: item.decl?,
            };
            if let DefKind::Fn { type_params, .. } = &sigs.defs.get(&def)?.kind {
                Some(type_params.iter().map(|p| p.name.to_string()).collect())
            } else {
                None
            }
        })
        .unwrap_or_default()
}
fn receiver_args(
    pattern: &Ty,
    actual: TypeId,
    types: &FileTypes,
    sigs: &Signatures,
    args: &mut Vec<String>,
) -> bool {
    let data = &types.types[actual];
    match (pattern, data) {
        (Ty::Param(index), _) => {
            let index = *index as usize;
            let name = type_name(actual, types, sigs);
            if args.len() <= index {
                args.resize(index + 1, String::new());
            }
            if !args[index].is_empty() && args[index] != name {
                return false;
            }
            args[index] = name;
            true
        }
        (Ty::Array(p), TypeData::Array(a))
        | (Ty::Set(p), TypeData::Set(a))
        | (Ty::Optional(p), TypeData::Optional(a)) => receiver_args(p, *a, types, sigs, args),
        (Ty::Map(pk, pv), TypeData::Map(ak, av)) => {
            receiver_args(pk, *ak, types, sigs, args) && receiver_args(pv, *av, types, sigs, args)
        }
        (Ty::Named(pd, ps), TypeData::Named(ad, as_)) => {
            pd == ad
                && ps.len() == as_.len()
                && ps
                    .iter()
                    .zip(as_)
                    .all(|(p, a)| receiver_args(p, *a, types, sigs, args))
        }
        (Ty::Error, _) | (_, TypeData::Error) => false,
        _ => ty_name(pattern, sigs) == type_name(actual, types, sigs),
    }
}
fn method_detail(
    name: &str,
    kind: &DefKind,
    sigs: &Signatures,
    args: &[String],
) -> Option<(u8, String)> {
    let DefKind::Fn {
        params,
        result,
        is_async,
        marks,
        ..
    } = kind
    else {
        return None;
    };
    if marks.0 & 16 != 0 {
        return Some((10, format!("{name}: {}", format_type(result, sigs, args))));
    }
    Some((
        3,
        format!(
            "{}fn {name}({}): {}",
            if *is_async { "async " } else { "" },
            params
                .iter()
                .map(|p| format!("{}: {}", p.name, format_type(&p.ty, sigs, args)))
                .collect::<Vec<_>>()
                .join(", "),
            format_type(result, sigs, args)
        ),
    ))
}
fn enum_type(ty: TypeId, types: &FileTypes, sigs: &Signatures) -> Option<DefId> {
    match &types.types[ty] {
        TypeData::Optional(inner) => enum_type(*inner, types, sigs),
        TypeData::Named(def, _) if matches!(sigs.defs.get(def)?.kind, DefKind::Enum { .. }) => {
            Some(*def)
        }
        _ => None,
    }
}
fn expected_enum(file: &FileResult, sigs: &Signatures, at: u32) -> Option<DefId> {
    use canoa_check::{Arg, Expr, Stmt};
    for (body_id, body) in file.hir.bodies.iter() {
        let spans = &file.hir.index.bodies[body_id];
        let types = &file.types.bodies[body_id];
        if !contains(spans.exprs[body.root], at) {
            continue;
        }
        for (_, expr) in body.exprs.iter() {
            if let Expr::Call { callee, args, .. } = expr
                && let TypeData::Fn { params, .. } = &file.types.types[types.exprs[*callee]]
            {
                for (index, arg) in args.iter().enumerate() {
                    let (Arg::Value(arg) | Arg::Mut(arg) | Arg::Spread(arg)) = arg;
                    if contains(spans.exprs[*arg], at)
                        && let Some(ty) = params.get(index)
                        && let Some(def) = enum_type(*ty, &file.types, sigs)
                    {
                        return Some(def);
                    }
                }
            }
        }
        for (_, stmt) in body.stmts.iter() {
            if let Stmt::Bind { pat, init, .. } = stmt
                && contains(spans.exprs[*init], at)
                && let Some(def) = enum_type(types.pats[*pat], &file.types, sigs)
            {
                return Some(def);
            }
        }
        if body
            .exprs
            .iter()
            .any(|(_, e)| matches!(e,Expr::Return(Some(value)) if contains(spans.exprs[*value],at)))
        {
            for (_, item) in file.hir.items.iter() {
                if matches!(item.kind,canoa_check::ItemKind::Fn{body,..} if body==body_id)
                    && let Some(decl) = item.decl
                    && let Some(sig) = sigs.defs.get(&DefId {
                        file: file.file,
                        decl,
                    })
                    && let DefKind::Fn { result, .. } = &sig.kind
                {
                    let ty = if let Ty::Optional(inner) = result {
                        inner.as_ref()
                    } else {
                        result
                    };
                    if let Ty::Named(def, _) = ty
                        && matches!(sigs.defs.get(def)?.kind, DefKind::Enum { .. })
                    {
                        return Some(*def);
                    }
                }
            }
        }
        for (_, stmt) in body.stmts.iter() {
            if let Stmt::Assign { place, value, .. } = stmt
                && contains(spans.exprs[*value], at)
                && let Some(def) = enum_type(types.exprs[*place], &file.types, sigs)
            {
                return Some(def);
            }
        }
        for (expr, span) in spans.exprs.iter() {
            if contains(*span, at)
                && let Some(def) = enum_type(types.exprs[expr], &file.types, sigs)
            {
                return Some(def);
            }
        }
    }
    None
}
fn lexical_scopes(file: &FileResult) -> BTreeMap<u32, Option<Span>> {
    use canoa_syntax::SyntaxKind as K;
    let mut events = Vec::new();
    for node in &file.parse.tree.nodes {
        if !matches!(
            node.kind,
            K::Block | K::ForStmt | K::MatchArm | K::LambdaExpr
        ) {
            continue;
        }
        let span = Span::new(
            file.parse.tokens.starts[node.token_start as usize],
            file.parse.tokens.starts[node.token_end as usize],
        );
        events.push((span.start, true, span));
        events.push((span.end, false, span));
    }
    events.sort_by_key(|(at, opening, span)| {
        (*at, *opening, std::cmp::Reverse(span.end - span.start))
    });
    let mut stack: Vec<Span> = Vec::new();
    let mut boundaries = BTreeMap::new();
    for (at, opening, span) in events {
        if opening {
            stack.push(span);
        } else if let Some(index) = stack.iter().rposition(|scope| *scope == span) {
            stack.truncate(index);
        }
        boundaries.insert(at, stack.last().copied());
    }
    boundaries
}
fn import_completions(
    snapshot: &Snapshot,
    file: &FileResult,
    sigs: &Signatures,
    at: u32,
) -> Option<Vec<Completion>> {
    for (index, site) in file.hir.index.imports.iter().enumerate() {
        if contains(site.specifier, at) {
            let text = &file.hir.text;
            let mut span = site.specifier;
            if text.as_bytes().get(span.start as usize) == Some(&b'"') {
                span.start += 1;
            }
            if text.as_bytes().get(span.end.saturating_sub(1) as usize) == Some(&b'"') {
                span.end -= 1;
            }
            if !(span.start <= at && at <= span.end) {
                return Some(Vec::new());
            }
            let typed = &text[span.start as usize..at as usize];
            let mut paths = std::collections::BTreeSet::new();
            let source = snapshot.package_index(file.file);
            for target in snapshot.source_files() {
                if *target == file.file {
                    continue;
                }
                let path = snapshot.path(*target);
                if snapshot.package_index(*target) == source {
                    let from: Vec<_> = snapshot
                        .path(file.file)
                        .rsplit_once('/')
                        .map_or("", |(dir, _)| dir)
                        .split('/')
                        .filter(|part| !part.is_empty())
                        .collect();
                    let to: Vec<_> = path.split('/').collect();
                    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
                    let mut parts = vec![".."; from.len() - common];
                    parts.extend_from_slice(&to[common..]);
                    let relative = parts.join("/");
                    paths.insert(if relative.starts_with('.') {
                        relative
                    } else {
                        format!("./{relative}")
                    });
                } else if let (Some(from), Some(to)) = (source, snapshot.package_index(*target)) {
                    let project = snapshot.project();
                    if let Some((name, _)) = project.packages[from]
                        .deps
                        .iter()
                        .find(|(_, package)| *package == to)
                    {
                        let source = project.packages[to].source.as_ref();
                        let module = path
                            .strip_prefix(source)
                            .and_then(|path| path.strip_prefix('/'))
                            .unwrap_or(path);
                        paths.insert(format!("{name}/{module}"));
                    }
                }
            }
            for module in ["json", "time", "env", "process", "html", "http"] {
                paths.insert(format!("std:{module}"));
            }
            return Some(
                paths
                    .into_iter()
                    .filter(|path| path.starts_with(typed))
                    .map(|path| Completion {
                        name: path.clone(),
                        kind: 9,
                        detail: format!("module {path}"),
                        replace: span,
                    })
                    .collect(),
            );
        }
        if contains(site.whole, at) && at < site.specifier.start {
            let Some(canoa_check::ImportTarget::Module(module)) =
                snapshot.import_target(file.file, index)
            else {
                return Some(Vec::new());
            };
            let word = file
                .parse
                .tokens
                .kinds
                .iter()
                .enumerate()
                .find(|(i, kind)| {
                    **kind == canoa_syntax::SyntaxKind::Ident
                        && file.parse.tokens.starts[*i] <= at
                        && at <= file.parse.tokens.starts[*i + 1]
                })
                .map_or(Span::new(at, at), |(i, _)| {
                    Span::new(file.parse.tokens.starts[i], file.parse.tokens.starts[i + 1])
                });
            let typed = &file.hir.text[word.start as usize..at as usize];
            let mut items: Vec<_> = sigs
                .defs
                .iter()
                .filter(|(def, decl)| {
                    def.file == *module
                        && !sigs.twins.contains_key(def)
                        && decl.owner.is_none()
                        && decl.vis != canoa_check::Vis::Private
                        && decl.name.starts_with(typed)
                })
                .map(|(def, decl)| {
                    let (kind, detail) = def_detail(*def, sigs);
                    Completion {
                        name: decl.name.to_string(),
                        kind,
                        detail,
                        replace: word,
                    }
                })
                .collect();
            items.sort_by(|a, b| a.name.cmp(&b.name));
            return Some(items);
        }
    }
    None
}
pub fn completion(
    snapshot: &Snapshot,
    file: &FileResult,
    sigs: &Signatures,
    at: u32,
) -> Vec<Completion> {
    if let Some(items) = import_completions(snapshot, file, sigs, at) {
        return items;
    }
    let text = &file.hir.text;
    if file.parse.tokens.kinds.iter().enumerate().any(|(i, kind)| {
        matches!(
            kind,
            canoa_syntax::SyntaxKind::LineComment
                | canoa_syntax::SyntaxKind::BlockComment
                | canoa_syntax::SyntaxKind::DocComment
                | canoa_syntax::SyntaxKind::StringLit
                | canoa_syntax::SyntaxKind::CharLit
                | canoa_syntax::SyntaxKind::RawText
                | canoa_syntax::SyntaxKind::TemplateText
        ) && file.parse.tokens.starts[i] < at
            && at < file.parse.tokens.starts[i + 1]
    }) {
        return Vec::new();
    }
    let prefix = &text[..at as usize];
    let word = file
        .parse
        .tokens
        .kinds
        .iter()
        .enumerate()
        .find(|(i, kind)| {
            **kind == canoa_syntax::SyntaxKind::Ident
                && file.parse.tokens.starts[*i] <= at
                && at <= file.parse.tokens.starts[*i + 1]
        })
        .map(|(i, _)| Span::new(file.parse.tokens.starts[i], file.parse.tokens.starts[i + 1]));
    let word_start = word.map_or_else(
        || {
            prefix
                .char_indices()
                .rev()
                .find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
                .map_or(0, |(i, c)| i + c.len_utf8())
        },
        |span| span.start as usize,
    );
    let replace_end = word.map_or(at, |span| {
        if span.start == at && &text[span.start as usize..span.end as usize] == "__completion" {
            at
        } else {
            span.end
        }
    });
    let typed = &prefix[word_start..];
    let before = prefix[..word_start].trim_end();
    let item = |name: &str, kind: u8, detail: String| Completion {
        name: name.to_string(),
        kind,
        detail,
        replace: Span::new(word_start as u32, replace_end),
    };
    let type_context = file.parse.tree.nodes.iter().any(|node| {
        node.kind == canoa_syntax::SyntaxKind::PathType
            && file.parse.tokens.starts[node.token_start as usize] <= word_start as u32
            && at <= file.parse.tokens.starts[node.token_end as usize]
    });
    let mut out = BTreeMap::new();
    if type_context {
        use canoa_syntax::SyntaxKind as K;
        let function = file
            .parse
            .tree
            .nodes
            .iter()
            .filter(|node| {
                node.kind == K::FnDecl
                    && file.parse.tokens.starts[node.token_start as usize] <= at
                    && at <= file.parse.tokens.starts[node.token_end as usize]
            })
            .min_by_key(|node| node.token_end - node.token_start);
        if let Some(function) = function {
            for parameter in file.parse.tree.nodes.iter().filter(|node| {
                node.kind == K::TypeParam
                    && function.token_start <= node.token_start
                    && node.token_end <= function.token_end
            }) {
                if let Some(token) = (parameter.token_start..parameter.token_end)
                    .find(|token| file.parse.tokens.kind(*token) == K::Ident)
                {
                    let span = file.parse.tokens.span(token);
                    let name = &text[span.start as usize..span.end as usize];
                    out.insert(
                        name.to_string(),
                        item(name, 22, format!("type parameter {name}")),
                    );
                }
            }
        }
    }
    if let Some(receiver_end) = before
        .strip_suffix('.')
        .map(|p| p.trim_end_matches('?').trim_end().len() as u32)
    {
        if let Some(def) = expected_enum(file, sigs, at)
            && let DefKind::Enum { variants, .. } = &sigs.defs[&def].kind
        {
            for variant in variants {
                out.insert(
                    variant.name.to_string(),
                    item(
                        &variant.name,
                        20,
                        format!("{}.{}", sigs.defs[&def].name, variant.name),
                    ),
                );
            }
        }
        for (body_id, body) in file.hir.bodies.iter() {
            let spans = &file.hir.index.bodies[body_id];
            let types = &file.types.bodies[body_id];
            if let Some((expr, _)) = spans
                .exprs
                .iter()
                .filter(|(_, s)| s.end == receiver_end)
                .min_by_key(|(_, s)| s.end - s.start)
            {
                let mut ty = types.exprs[expr];
                if let TypeData::Optional(inner) = file.types.types[ty] {
                    ty = inner;
                }
                match &file.types.types[ty] {
                    TypeData::Named(def, args) => {
                        let unit_success = sigs.prelude_result == Some(*def)
                            && args
                                .first()
                                .is_some_and(|ty| matches!(file.types.types[*ty], TypeData::Void));
                        if let Some(d) = sigs.defs.get(def) {
                            let fields = match &d.kind {
                                DefKind::Record { fields, .. } => Some(fields.as_slice()),
                                DefKind::Enum { variants, .. } => types
                                    .narrowed_variants
                                    .get(&expr)
                                    .and_then(|index| variants.get(*index as usize))
                                    .map(|variant| variant.fields.as_slice()),
                                _ => None,
                            };
                            let fields = fields.unwrap_or(&[]);
                            let args: Vec<_> = args
                                .iter()
                                .map(|t| {
                                    type_name_with(
                                        *t,
                                        &file.types,
                                        sigs,
                                        &body_args(file, body_id, sigs),
                                    )
                                })
                                .collect();
                            for f in fields {
                                if unit_success && f.name.as_ref() == "value" {
                                    continue;
                                }
                                out.insert(
                                    f.name.to_string(),
                                    item(
                                        &f.name,
                                        5,
                                        format!(
                                            "{}: {}{}",
                                            f.name,
                                            format_type(&f.ty, sigs, &args),
                                            if f.optional { "?" } else { "" }
                                        ),
                                    ),
                                );
                            }
                        }
                    }
                    TypeData::Shape(fields) => {
                        for (name, t) in fields {
                            out.insert(
                                name.to_string(),
                                item(
                                    name,
                                    5,
                                    format!("{name}: {}", type_name(*t, &file.types, sigs)),
                                ),
                            );
                        }
                    }
                    _ => {}
                }
                let static_def = match types.res[expr] {
                    Some(Res::Def(def))
                        if sigs.defs.get(&def).is_some_and(|d| {
                            matches!(
                                d.kind,
                                DefKind::Record { .. }
                                    | DefKind::Enum { .. }
                                    | DefKind::Alias { .. }
                                    | DefKind::Impl { .. }
                            )
                        }) =>
                    {
                        Some(def)
                    }
                    _ => None,
                };
                for (def, decl) in &sigs.defs {
                    let Some(owner) = decl.owner else {
                        continue;
                    };
                    if def.file != file.file
                        && !def.file.is_declaration()
                        && decl.vis == canoa_check::Vis::Private
                    {
                        continue;
                    }
                    let Some(parent) = sigs.defs.get(&owner) else {
                        continue;
                    };
                    let DefKind::Impl { target, .. } = &parent.kind else {
                        continue;
                    };
                    let DefKind::Fn { receiver, .. } = &decl.kind else {
                        continue;
                    };
                    let builtin_args = if owner.file.is_declaration() {
                        match (parent.name.as_ref(), &file.types.types[ty]) {
                            ("Array", TypeData::Array(inner)) | ("Set", TypeData::Set(inner)) => {
                                Some(vec![type_name(*inner, &file.types, sigs)])
                            }
                            ("Map", TypeData::Map(key, value)) => Some(vec![
                                type_name(*key, &file.types, sigs),
                                type_name(*value, &file.types, sigs),
                            ]),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let mut args = builtin_args.clone().unwrap_or_default();
                    let matches = if static_def.is_some() {
                        receiver.is_none()
                            && (static_def == Some(owner)
                                || target.as_ref().is_some_and(|target| {
                                    receiver_args(target, ty, &file.types, sigs, &mut args)
                                }))
                    } else {
                        receiver.is_some()
                            && (builtin_args.is_some()
                                || target.as_ref().is_some_and(|target| {
                                    receiver_args(target, ty, &file.types, sigs, &mut args)
                                }))
                    };
                    if matches
                        && let Some((kind, detail)) =
                            method_detail(&decl.name, &decl.kind, sigs, &args)
                    {
                        out.insert(decl.name.to_string(), item(&decl.name, kind, detail));
                    }
                }
                if let Some(def) = static_def
                    && let Some(decl) = sigs.defs.get(&def)
                    && let DefKind::Enum { variants, raw, .. } = &decl.kind
                {
                    for variant in variants {
                        out.insert(
                            variant.name.to_string(),
                            item(&variant.name, 20, format!("{}.{}", decl.name, variant.name)),
                        );
                    }
                    if let Some(raw) = raw {
                        out.insert(
                            "from".into(),
                            item(
                                "from",
                                3,
                                format!("fn from(value: {}): {}?", ty_name(raw, sigs), decl.name),
                            ),
                        );
                        out.insert(
                            "all".into(),
                            item("all", 5, format!("all: {}[]", decl.name)),
                        );
                    }
                }
                if static_def.is_none()
                    && let TypeData::Named(def, _) = file.types.types[ty]
                    && let Some(decl) = sigs.defs.get(&def)
                    && let DefKind::Enum { raw: Some(raw), .. } = &decl.kind
                {
                    out.insert(
                        "raw".into(),
                        item("raw", 5, format!("raw: {}", ty_name(raw, sigs))),
                    );
                }
                if let Some(Res::Module(_)) = types.res[expr]
                    && let canoa_check::Expr::Name(alias) = body.exprs[expr]
                {
                    let alias = file.hir.names.name(alias);
                    for (name, bindings) in sigs.scopes.get(&file.file).into_iter().flatten() {
                        if let Some((module, name)) = name.split_once('.')
                            && module == alias
                            && let Some(Binding::Def(def)) = bindings.first()
                        {
                            let (k, v) = def_detail(*def, sigs);
                            out.insert(name.to_string(), item(name, k, v));
                        }
                    }
                }
            }
            let _ = body;
        }
    } else {
        for primitive in [
            "bool", "int", "float", "string", "char", "i8", "i16", "i32", "i64", "u8", "u16",
            "u32", "u64", "f32",
        ] {
            out.insert(primitive.into(), item(primitive, 22, primitive.into()));
        }
        let in_body = file
            .hir
            .bodies
            .iter()
            .any(|(id, body)| contains(file.hir.index.bodies[id].exprs[body.root], at));
        use canoa_syntax::SyntaxKind as K;
        let previous = file
            .parse
            .tokens
            .kinds
            .iter()
            .enumerate()
            .rev()
            .find(|(index, kind)| {
                file.parse.tokens.starts[index + 1] <= word_start as u32
                    && !matches!(
                        kind,
                        K::Whitespace | K::LineComment | K::BlockComment | K::DocComment
                    )
            })
            .map(|(_, kind)| *kind);
        let keywords: &[&str] = if !in_body {
            &[
                "import", "export", "public", "extern", "async", "fn", "type", "enum", "impl",
                "const", "let", "test",
            ]
        } else if matches!(previous, Some(K::Newline | K::Semicolon | K::LBrace)) {
            &[
                "const", "let", "if", "for", "while", "return", "break", "continue", "#if",
                "match", "try", "await", "spawn", "new", "async", "true", "false", "null",
            ]
        } else if previous == Some(K::Question2) {
            &[
                "return", "break", "continue", "match", "try", "await", "spawn", "new", "async",
                "true", "false", "null",
            ]
        } else {
            &[
                "match", "try", "await", "spawn", "new", "async", "true", "false", "null",
            ]
        };
        for keyword in keywords {
            out.insert((*keyword).into(), item(keyword, 14, String::new()));
        }
        if let Some(scope) = sigs.scopes.get(&file.file) {
            for (name, bindings) in scope.iter().filter(|(name, _)| !name.contains(['.', '['])) {
                if let Some(Binding::Module(module)) = bindings.first() {
                    let path = sigs
                        .modules
                        .get(module)
                        .map_or("", |(path, _)| path.as_ref());
                    out.insert(name.to_string(), item(name, 9, format!("module {path}")));
                }
                if let Some(Binding::Foreign { .. }) = bindings.first() {
                    out.insert(
                        name.to_string(),
                        item(name, 6, format!("{name}: {{foreign}}")),
                    );
                }
                if let Some(Binding::Def(def)) = bindings.first() {
                    let (k, mut v) = def_detail(*def, sigs);
                    if def.file == file.file
                        && matches!(
                            sigs.defs[def].kind,
                            DefKind::Const(None) | DefKind::Let(None)
                        )
                        && let Some((id, _)) = file
                            .hir
                            .items
                            .iter()
                            .find(|(_, i)| i.decl == Some(def.decl))
                    {
                        v = format!(
                            "{name}: {}",
                            type_name(file.types.items[id], &file.types, sigs)
                        );
                    }
                    out.insert(name.to_string(), item(name, k, v));
                }
            }
        }
        let scopes = lexical_scopes(file);
        for (body_id, body) in file.hir.bodies.iter() {
            let spans = &file.hir.index.bodies[body_id];
            if !contains(spans.exprs[body.root], at) {
                continue;
            }
            let declarations: BTreeMap<_, _> = body
                .stmts
                .iter()
                .filter_map(|(id, stmt)| match stmt {
                    canoa_check::Stmt::Bind { pat, .. } => Some((
                        spans.pats[*pat].start,
                        (spans.pats[*pat].end, Some(spans.stmts[id].end), None),
                    )),
                    canoa_check::Stmt::For { pat, over, .. } => Some((
                        spans.pats[*pat].start,
                        (spans.pats[*pat].end, None, Some(spans.exprs[*over])),
                    )),
                    _ => None,
                })
                .collect();
            for (local_id, local) in body.locals.iter() {
                let span = spans.locals[local_id];
                if span.start > at {
                    continue;
                }
                let before_declaration_ends = declarations
                    .range(..=span.start)
                    .next_back()
                    .is_some_and(|(_, (end, decl_end, iterable))| {
                        span.end <= *end
                            && (decl_end.is_some_and(|end| at <= end)
                                || iterable.is_some_and(|iterable| contains(iterable, at)))
                    });
                if before_declaration_ends {
                    continue;
                }
                let visible = scopes
                    .range(..=span.start)
                    .next_back()
                    .and_then(|(_, scope)| *scope)
                    .is_none_or(|scope| contains(scope, at));
                if visible {
                    let name = file.hir.names.name(local.name);
                    out.insert(
                        name.to_string(),
                        item(
                            name,
                            6,
                            format!(
                                "{name}: {}",
                                type_name_with(
                                    file.types.bodies[body_id].locals[local_id],
                                    &file.types,
                                    sigs,
                                    &body_args(file, body_id, sigs)
                                )
                            ),
                        ),
                    );
                }
            }
        }
    }
    out.into_iter()
        .filter(|(name, item)| {
            name.starts_with(typed) && (!type_context || matches!(item.kind, 9 | 13 | 22))
        })
        .map(|(_, v)| v)
        .collect()
}
pub fn hover_markdown(
    snapshot: &Snapshot,
    file: &FileResult,
    built: &Built,
    at: u32,
) -> Option<(String, Span)> {
    let (head, span) = hover(file, &built.signatures, at)?;
    let mut markdown = format!("```canoa\n{head}\n```");
    if let Some((target, location)) = definition(file, built, snapshot, at)
        && let Some(def) = declaration_at(snapshot, target, location)
    {
        if let Some(doc) = documentation_of(snapshot, def) {
            markdown.push_str(&format!("\n\n{doc}"));
        }
        if built
            .signatures
            .defs
            .get(&def)
            .is_some_and(|signature| signature.vis == canoa_check::Vis::Public)
        {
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
    Some((markdown, span))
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
pub fn hover(file: &FileResult, sigs: &Signatures, at: u32) -> Option<(String, Span)> {
    let occurrence = file
        .hir
        .index
        .occurrences
        .iter()
        .find(|occurrence| contains(occurrence.span, at))
        .map(|occurrence| occurrence.span);
    for (body_id, body) in file.hir.bodies.iter() {
        let spans = &file.hir.index.bodies[body_id];
        let types = &file.types.bodies[body_id];
        for (local, span) in spans.locals.iter() {
            if contains(*span, at) {
                let name = file.hir.names.name(body.locals[local].name);
                let prefix = match body.locals[local].kind {
                    canoa_check::LocalKind::Const => "const ",
                    canoa_check::LocalKind::Let => "let ",
                    _ => "",
                };
                return Some((
                    format!(
                        "{prefix}{name}: {}",
                        type_name_with(
                            types.locals[local],
                            &file.types,
                            sigs,
                            &body_args(file, body_id, sigs)
                        )
                    ),
                    *span,
                ));
            }
        }
        if let Some((expr, span)) = spans
            .exprs
            .iter()
            .filter(|(_, span)| contains(**span, at))
            .min_by_key(|(_, span)| span.end - span.start)
        {
            let ty = type_name_with(
                types.exprs[expr],
                &file.types,
                sigs,
                &body_args(file, body_id, sigs),
            );
            let head = match types.res[expr] {
                Some(Res::Local(local)) => {
                    let name = file.hir.names.name(body.locals[local].name);
                    let prefix = match body.locals[local].kind {
                        canoa_check::LocalKind::Const => "const ",
                        canoa_check::LocalKind::Let => "let ",
                        _ => "",
                    };
                    format!("{prefix}{name}: {ty}")
                }
                Some(Res::Def(def)) => def_detail(def, sigs).1,
                Some(Res::Field(def, index)) => {
                    let decl = &sigs.defs[&def];
                    if let DefKind::Record { fields, .. } = &decl.kind {
                        format!("{}.{}: {ty}", decl.name, fields[index as usize].name)
                    } else {
                        ty
                    }
                }
                Some(Res::Payload(def, variant, field)) => {
                    let decl = &sigs.defs[&def];
                    if let DefKind::Enum { variants, .. } = &decl.kind {
                        format!(
                            "{}.{}.{}: {ty}",
                            decl.name,
                            variants[variant as usize].name,
                            variants[variant as usize].fields[field as usize].name
                        )
                    } else {
                        ty
                    }
                }
                Some(Res::Variant(def, index)) => {
                    let decl = &sigs.defs[&def];
                    if let DefKind::Enum { variants, .. } = &decl.kind {
                        format!("{}.{}", decl.name, variants[index as usize].name)
                    } else {
                        ty
                    }
                }
                Some(Res::Module(module)) => format!(
                    "module {}",
                    sigs.modules
                        .get(&module)
                        .map_or("", |(path, _)| path.as_ref())
                ),
                Some(Res::Foreign) => format!(
                    "{}: {{foreign}}",
                    occurrence
                        .and_then(|span| file.hir.text.get(span.start as usize..span.end as usize))
                        .unwrap_or("value")
                ),
                _ => ty,
            };
            return Some((head, occurrence.unwrap_or(*span)));
        }
    }
    let span = occurrence?;
    let name = scope_name(&file.hir.text, span)?;
    let def = sigs
        .scopes
        .get(&file.file)?
        .get(name)?
        .iter()
        .find_map(|binding| {
            if let Binding::Def(def) = binding {
                Some(*def)
            } else {
                None
            }
        })?;
    Some((def_detail(def, sigs).1, span))
}
fn declaration_location(
    snapshot: &Snapshot,
    def: DefId,
    member: Option<&str>,
) -> Option<(FileId, Span)> {
    if def.file.is_declaration() {
        return None;
    }
    let hir = snapshot.hir(def.file)?;
    let (id, _) = hir
        .items
        .iter()
        .find(|(_, item)| item.decl == Some(def.decl))?;
    let whole = hir.index.items[id];
    let mut occurrences =
        hir.index.occurrences.iter().filter(|o| {
            o.role == Role::Decl && whole.start <= o.span.start && o.span.end <= whole.end
        });
    let first = occurrences.next().map_or(whole, |o| o.span);
    let span = if let Some(member) = member {
        occurrences
            .find(|o| hir.text.get(o.span.start as usize..o.span.end as usize) == Some(member))
            .map_or(first, |o| o.span)
    } else {
        first
    };
    Some((def.file, span))
}
pub fn definition(
    file: &FileResult,
    built: &Built,
    snapshot: &Snapshot,
    at: u32,
) -> Option<(FileId, Span)> {
    for (body_id, _) in file.hir.bodies.iter() {
        let spans = &file.hir.index.bodies[body_id];
        let Some((expr, _)) = spans
            .exprs
            .iter()
            .filter(|(expr, s)| {
                contains(**s, at) && file.types.bodies[body_id].res[*expr].is_some()
            })
            .min_by_key(|(_, s)| s.end - s.start)
        else {
            continue;
        };
        match file.types.bodies[body_id].res[expr]? {
            Res::Local(local) => return Some((file.file, spans.locals[local])),
            Res::Def(def) => return declaration_location(snapshot, def, None),
            Res::Field(def, index) => {
                let DefKind::Record { fields, .. } = &built.signatures.defs[&def].kind else {
                    return None;
                };
                return declaration_location(snapshot, def, Some(&fields[index as usize].name));
            }
            Res::Variant(def, index) => {
                let DefKind::Enum { variants, .. } = &built.signatures.defs[&def].kind else {
                    return None;
                };
                return declaration_location(snapshot, def, Some(&variants[index as usize].name));
            }
            Res::Module(module) if !module.is_declaration() => {
                return Some((module, Span::default()));
            }
            _ => {}
        }
    }
    let occurrence = file
        .hir
        .index
        .occurrences
        .iter()
        .find(|o| contains(o.span, at))?;
    for (body, _) in file.hir.bodies.iter() {
        for (_, span) in file.hir.index.bodies[body].locals.iter() {
            if *span == occurrence.span {
                return Some((file.file, *span));
            }
        }
    }
    let name = scope_name(&file.hir.text, occurrence.span)?;
    let binding = built
        .signatures
        .scopes
        .get(&file.file)?
        .get(name)?
        .first()?;
    match binding {
        Binding::Def(def) => declaration_location(snapshot, *def, None),
        Binding::Module(module) if !module.is_declaration() => Some((*module, Span::default())),
        _ => None,
    }
}

/// Canonical formatting stays in the pure editor layer.
pub fn format(text: &str, parse: &canoa_syntax::Parse) -> Option<String> {
    canoa_fmt::format(text, parse)
}

#[derive(Debug)]
pub struct SignatureHelp {
    pub label: String,
    pub parameters: Vec<Span>,
    pub active_parameter: u32,
}
pub fn signature_help(file: &FileResult, sigs: &Signatures, at: u32) -> Option<SignatureHelp> {
    let mut calls = Vec::new();
    for (body_id, body) in file.hir.bodies.iter() {
        let spans = &file.hir.index.bodies[body_id];
        for (expr_id, expr) in body.exprs.iter() {
            if let canoa_check::Expr::Call { callee, .. } = expr {
                let span = spans.exprs[expr_id];
                let callee_span = spans.exprs[*callee];
                if callee_span.end < at && contains(span, at) {
                    calls.push((span.end - span.start, body_id, *callee, callee_span));
                }
            }
        }
    }
    let (_, body, callee, callee_span) = calls.into_iter().min_by_key(|call| call.0)?;
    let types = &file.types.bodies[body];
    let TypeData::Fn {
        params,
        result,
        is_async,
    } = &file.types.types[types.exprs[callee]]
    else {
        return None;
    };
    let signature = match types.res[callee] {
        Some(Res::Def(def)) => sigs.defs.get(&def),
        _ => None,
    };
    let generic_names = signature
        .and_then(|declaration| {
            if let DefKind::Fn { type_params, .. } = &declaration.kind {
                Some(
                    type_params
                        .iter()
                        .map(|p| p.name.to_string())
                        .collect::<Vec<_>>(),
                )
            } else {
                None
            }
        })
        .unwrap_or_else(|| body_args(file, body, sigs));
    let inherited = signature
        .and_then(|decl| decl.owner)
        .and_then(|owner| sigs.defs.get(&owner))
        .and_then(|decl| {
            if let DefKind::Impl { type_params, .. } = &decl.kind {
                Some(type_params.len())
            } else {
                None
            }
        })
        .unwrap_or(0);
    let binders = if generic_names.len() > inherited {
        format!("<{}>", generic_names[inherited..].join(", "))
    } else {
        String::new()
    };
    let names = signature.and_then(|d| match &d.kind {
        DefKind::Fn { params, .. } | DefKind::ExternFn { params, .. } => Some(params),
        _ => None,
    });
    let name = signature.map_or("", |d| match &d.kind {
        DefKind::Fn {
            intrinsic: Some(key),
            ..
        } if key.as_ref() == "error.construct" => "Error",
        DefKind::Fn {
            intrinsic: Some(key),
            ..
        } if key.as_ref() == "string.construct" => "string",
        _ => d.name.as_ref(),
    });
    let mut label = format!(
        "{}fn{}(",
        if *is_async { "async " } else { "" },
        if name.is_empty() {
            String::new()
        } else {
            format!(" {name}{binders}")
        }
    );
    let mut parameters = Vec::new();
    for (i, param) in params.iter().enumerate() {
        if i > 0 {
            label.push_str(", ");
        }
        let start = label.len();
        if let Some(name) = names.and_then(|names| names.get(i)) {
            if name.rest {
                label.push_str("...");
            }
            label.push_str(&name.name);
            label.push_str(": ");
        }
        label.push_str(&type_name_with(*param, &file.types, sigs, &generic_names));
        parameters.push(Span::new(start as u32, label.len() as u32));
    }
    label.push_str("): ");
    label.push_str(&type_name_with(*result, &file.types, sigs, &generic_names));
    let mut depth = 0i32;
    let mut active = 0;
    for token in 0..file.parse.tokens.len() {
        let span = file.parse.tokens.span(token);
        if span.start < callee_span.end || span.start >= at {
            continue;
        }
        use canoa_syntax::SyntaxKind as K;
        match file.parse.tokens.kind(token) {
            K::LParen | K::LBrace | K::LBrack => depth += 1,
            K::RParen | K::RBrace | K::RBrack => depth -= 1,
            K::Comma if depth == 1 => active += 1,
            _ => {}
        }
    }
    if names.and_then(|names| names.last()).is_some_and(|p| p.rest) {
        active = active.min(params.len().saturating_sub(1) as u32);
    }
    Some(SignatureHelp {
        label,
        parameters,
        active_parameter: active,
    })
}

#[derive(Debug)]
pub struct DocumentSymbol {
    pub name: String,
    pub kind: u8,
    pub span: Span,
    pub selection: Span,
    pub children: Vec<DocumentSymbol>,
}
pub fn symbols(file: &FileResult) -> Vec<DocumentSymbol> {
    fn item(file: &FileResult, id: canoa_check::ItemId) -> Option<DocumentSymbol> {
        use canoa_check::ItemKind as K;
        let declaration = &file.hir.items[id];
        let span = file.hir.index.items[id];
        let mut name = file.hir.names.name(declaration.name).to_string();
        let selection = if matches!(&declaration.kind, K::Test { .. }) {
            use canoa_syntax::SyntaxKind as S;
            let tokens = &file.parse.tokens;
            let first = tokens.starts.partition_point(|start| *start < span.start) as u32;
            let name = (first + 1..tokens.len())
                .take_while(|i| tokens.span(*i).start < span.end)
                .find(|i| {
                    !matches!(
                        tokens.kind(*i),
                        S::Whitespace
                            | S::Newline
                            | S::LineComment
                            | S::BlockComment
                            | S::DocComment
                    )
                });
            name.and_then(|name| match tokens.kind(name) {
                S::StringLit => Some(tokens.span(name)),
                S::Backtick => (name + 1..tokens.len())
                    .take_while(|i| tokens.span(*i).start < span.end)
                    .find(|i| tokens.kind(*i) == S::Backtick)
                    .map(|end| Span::new(tokens.span(name).start, tokens.span(end).end)),
                _ => None,
            })
            .unwrap_or(Span::new(
                span.start,
                span.start.saturating_add(4).min(span.end),
            ))
        } else {
            file.hir
                .index
                .occurrences
                .iter()
                .find(|o| {
                    o.role == Role::Decl && span.start <= o.span.start && o.span.end <= span.end
                })
                .map_or(span, |o| o.span)
        };
        let mut children = Vec::new();
        let mut named_child = |name: &str, kind| {
            if let Some(occurrence) = file.hir.index.occurrences.iter().find(|o| {
                o.role == Role::Decl
                    && selection.end <= o.span.start
                    && o.span.end <= span.end
                    && file
                        .hir
                        .text
                        .get(o.span.start as usize..o.span.end as usize)
                        == Some(name)
            }) {
                children.push(DocumentSymbol {
                    name: name.into(),
                    kind,
                    span: occurrence.span,
                    selection: occurrence.span,
                    children: Vec::new(),
                });
            }
        };
        let kind = match &declaration.kind {
            K::Fn { .. } | K::ExternFn { .. } => {
                if declaration.parent.is_some() {
                    6
                } else {
                    12
                }
            }
            K::Record { fields, .. } => {
                for field in fields {
                    named_child(file.hir.names.name(field.name), 8);
                }
                23
            }
            K::Enum { variants, .. } => {
                for variant in variants {
                    named_child(file.hir.names.name(variant.name), 22);
                }
                10
            }
            K::Alias { .. } => 26,
            K::Opaque | K::ExternType { .. } => 5,
            K::Impl { members, .. } => {
                name = format!("impl {name}");
                children = members.iter().filter_map(|id| item(file, *id)).collect();
                5
            }
            K::Const { .. } => 14,
            K::Let { .. } => 13,
            K::Test {
                name: test_name, ..
            } => {
                name = format!("test {test_name:?}");
                12
            }
            K::Raw(_) => return None,
        };
        Some(DocumentSymbol {
            name,
            kind,
            span,
            selection,
            children,
        })
    }
    file.hir
        .items
        .iter()
        .filter(|(_, declaration)| declaration.parent.is_none())
        .filter_map(|(id, _)| item(file, id))
        .collect()
}

/// Diagnostics arrive in TOOL12 order; stable sorting preserves that order on ties.
pub fn fix_plans(
    snapshot: &Snapshot,
    diagnostics: &[(FileId, Diagnostic)],
    selected: &std::collections::HashSet<FileId>,
) -> Result<Vec<(FileId, String, usize)>, String> {
    let mut fixes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (file, diagnostic) in diagnostics {
        if selected.contains(file) {
            for fix in diagnostic
                .fixes
                .iter()
                .filter(|fix| fix.safe && !fix.edits.is_empty())
            {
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

/// Documentation attached to a visible declaration, without involving native tools.
pub fn documentation(snapshot: &Snapshot, file: FileId, name: &str) -> Option<String> {
    let sigs = snapshot.signatures();
    let def = sigs
        .scopes
        .get(&file)
        .and_then(|scope| scope.get(name))
        .and_then(|bindings| {
            bindings.iter().find_map(|binding| {
                if let Binding::Def(def) = binding {
                    Some(*def)
                } else {
                    None
                }
            })
        })
        .or_else(|| {
            sigs.defs
                .iter()
                .filter(|(_, decl)| decl.name.as_ref() == name)
                .map(|(id, _)| *id)
                .min()
        })?;
    documentation_of(snapshot, def)
}
pub fn declaration_at(snapshot: &Snapshot, file: FileId, span: Span) -> Option<DefId> {
    let hir = snapshot.hir(file)?;
    hir.items.iter().find_map(|(id, item)| {
        let decl = item.decl?;
        let whole = hir.index.items[id];
        let name = hir.index.occurrences.iter().find(|occurrence| {
            occurrence.role == Role::Decl && contains(whole, occurrence.span.start)
        })?;
        (name.span == span).then_some(DefId { file, decl })
    })
}
pub fn documentation_of(snapshot: &Snapshot, def: DefId) -> Option<String> {
    let hir = snapshot.hir(def.file)?;
    let parse = snapshot.parse(def.file)?;
    let (id, _) = hir
        .items
        .iter()
        .find(|(_, item)| item.decl == Some(def.decl))?;
    let whole = hir.index.items[id];
    let mut comment = None;
    for token in 0..parse.tokens.len() {
        let span = parse.tokens.span(token);
        if span.end > whole.start {
            break;
        }
        use canoa_syntax::SyntaxKind as K;
        match parse.tokens.kind(token) {
            K::DocComment => comment = Some(span),
            K::Whitespace | K::Newline => {}
            _ => comment = None,
        }
    }
    let span = comment?;
    let raw = &hir.text[span.start as usize..span.end as usize];
    let text = raw
        .strip_prefix("/**")
        .unwrap_or(raw)
        .strip_suffix("*/")
        .unwrap_or(raw);
    Some(
        text.lines()
            .map(|line| {
                line.trim()
                    .strip_prefix('*')
                    .unwrap_or(line.trim())
                    .trim_start()
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
    )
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
        let fields = completion(
            &snapshot,
            file,
            &built.signatures,
            (inside + "event.".len()) as u32,
        );
        let nested = completion(
            &snapshot,
            file,
            &built.signatures,
            (inside + "event.value.".len()) as u32,
        );
        let after = completion(
            &snapshot,
            file,
            &built.signatures,
            (outside + "event.".len()) as u32,
        );
        let text = hover(file, &built.signatures, (inside + "event.".len()) as u32)
            .unwrap()
            .0;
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
            let outer = completion(
                &snapshot,
                file,
                &built.signatures,
                (at + "wrapped.".len()) as u32,
            );
            assert!(outer.iter().any(|item| item.detail == "value: Box<User>"));
            let inner = completion(
                &snapshot,
                file,
                &built.signatures,
                (at + "wrapped.value.value.".len()) as u32,
            );
            assert!(
                inner
                    .iter()
                    .any(|item| item.detail == format!("name: {field_type}"))
            );
            let result = hover(
                file,
                &built.signatures,
                (source.rfind("rendered").unwrap() + 1) as u32,
            )
            .unwrap()
            .0;
            assert!(result.contains("rendered: string"), "{result}");
            let call = source.find("text(optional)").unwrap();
            let help =
                signature_help(file, &built.signatures, (call + "text(opt".len()) as u32).unwrap();
            assert!(help.label.contains("value: string?"), "{}", help.label);
            assert!(help.label.ends_with(": string"), "{}", help.label);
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
            completion(&snapshot, file, &built.signatures, at)
                .into_iter()
                .map(|item| item.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(alias + 4), ["Extra", "Item", "make", "top"]);
        let scope = names(alias);
        assert!(scope.contains(&"lib".into()) && !scope.iter().any(|name| name.contains('.')));
        let ty = source.find("lib.Item").unwrap() as u32 + 4;
        for (at, name) in [(ty, "Item"), (alias + 4, "top")] {
            let (target, span) = definition(file, &built, &snapshot, at).unwrap();
            assert_eq!(target, library.file);
            let text = &library.hir.text[span.start as usize..span.end as usize];
            assert_eq!(text, name);
            let text = hover(file, &built.signatures, at).unwrap().0;
            assert!(text.contains(name), "{text}");
        }
        let text = hover(file, &built.signatures, alias).unwrap().0;
        assert_eq!(text, "module lib");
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
            let items = completion(&snapshot, file, &built.signatures, offset);
            if source == canonical {
                for name in ["name", "message"] {
                    assert!(
                        items.iter().any(|item| item.name == name
                            && item.detail == format!("{name}: string")
                            && item.kind == 10),
                        "{name}: {:?}",
                        items
                            .iter()
                            .map(|item| (&item.name, &item.detail, item.kind))
                            .collect::<Vec<_>>()
                    );
                }
                assert!(
                    !items
                        .iter()
                        .any(|item| item.name == "stack" || item.name == "cause")
                );
                let help = signature_help(
                    file,
                    &built.signatures,
                    (source.find("\"x\"").unwrap() + 1) as u32,
                )
                .unwrap();
                assert_eq!(help.label, "fn Error(message: string): Error");
                let description = hover(file, &built.signatures, offset).unwrap().0;
                assert!(
                    description.contains("Error.message: string"),
                    "{description}"
                );
            } else {
                assert!(
                    items
                        .iter()
                        .any(|item| item.name == "own" && item.detail == "own: int")
                );
                assert!(
                    !items
                        .iter()
                        .any(|item| item.name == "name" || item.name == "message")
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
            let items = completion(&snapshot, file, &built.signatures, offset);
            assert_eq!(
                items.iter().any(|item| item.name == "value"),
                success == "int"
            );
            if success == "int" {
                assert!(items.iter().any(|item| item.detail == "value: int"));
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
            assert!(
                fields
                    .iter()
                    .any(|item| item.name == "value" && item.detail == "value: User"),
                "{:?}",
                fields.iter().map(|item| &item.detail).collect::<Vec<_>>()
            );
            assert!(nested.iter().any(|item| item.name == "name" && item.detail == format!("name: {field_type}")));
            assert!(
                nested
                    .iter()
                    .any(|item| item.name == "age" && item.detail == "age: int")
            );
            assert!(!after.iter().any(|item| item.name == "value"));
            assert!(hover.contains("Envelope.Value.value: User"), "{hover}");
        }
    }
}
