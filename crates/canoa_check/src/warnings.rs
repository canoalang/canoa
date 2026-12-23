//! The source-use warnings of scalar M1. They read no cross-body facts.
use crate::diag::{diag, fix};
use crate::{
    Binding, DefId, DefKind, Expr, FileHir, FileTypes, ItemKind, Pat, Res, SigPlace, Signatures,
    Ty, TypeData, Vis,
};
use canoa_base::{Diagnostic, FileId, FxHashSet, Severity, Span};

pub(crate) fn module(
    file: FileId,
    hir: &FileHir,
    signatures: &Signatures,
    types: &FileTypes,
) -> Vec<Diagnostic> {
    if file.is_declaration() {
        return Vec::new();
    }
    let mut used = FxHashSet::default();
    let mut imported_names = FxHashSet::default();
    for (id, body) in hir.bodies.iter() {
        for (expr, resolution) in types.bodies[id].res.iter() {
            if let Some(Res::Def(def)) = resolution {
                used.insert(*def);
                used.extend(
                    signatures
                        .choices
                        .get(def)
                        .into_iter()
                        .flatten()
                        .map(|(def, _)| *def),
                );
                if let Expr::Name(name) = body.exprs[expr] {
                    imported_names.insert(hir.names.name(name));
                }
            }
        }
        // A name without a meaning has its own error, also as the module of a member that the module does not have.
        for (expr, node) in body.exprs.iter() {
            if let Expr::Name(name) = node
                && types.bodies[id].res[expr].is_none()
            {
                imported_names.insert(hir.names.name(*name));
            }
        }
        for (_, pat) in body.pats.iter() {
            if let Pat::Variant { qualifier, .. } = pat
                && let Some(name) = qualifier.first()
            {
                imported_names.insert(hir.names.name(*name));
            }
        }
    }
    for (_, ty) in hir.types.iter() {
        if let crate::TypeExpr::Named { path, .. } = ty
            && let Some(name) = path.first()
        {
            let name = hir.names.name(*name);
            let binding = signatures
                .scopes
                .get(&file)
                .and_then(|scope| scope.get(name))
                .and_then(|bindings| bindings.first());
            if let Some(Binding::Def(def)) = binding {
                used.insert(*def);
                imported_names.insert(name);
            } else if name.contains('.') {
                imported_names.insert(name);
            }
        }
    }
    let mut warnings = Vec::new();
    // Code at the top level or with a syntax error has its own error, and can use every declaration and import.
    let top_level = crate::diag::row("top-level-statement").0;
    let unread_code = !hir.syntax_errors.is_empty()
        || hir
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == top_level);
    for (id, item) in hir.items.iter() {
        let Some(decl) = item.decl else {
            continue;
        };
        let def = DefId { file, decl };
        let span = hir.index.items[id];
        if item.parent.is_some()
            || item.vis != Vis::Private
            || !matches!(
                item.kind,
                ItemKind::Fn { .. } | ItemKind::Const { .. } | ItemKind::Let { .. }
            )
            || used.contains(signatures.twins.get(&def).unwrap_or(&def))
            || crate::diag::pattern_cell(hir.names.name(item.name))
        {
            continue;
        }
        if matches!(types.types[types.items[id]], TypeData::Error)
            || unread_code
            || declaration_error(def, span, hir, signatures, types)
        {
            continue;
        }
        let name = hir.names.name(item.name);
        let mut diagnostic = diag(
            "unused-declaration",
            span,
            format!("`{name}` is never used in this module."),
        );
        diagnostic.unnecessary = true;
        diagnostic.fixes.push(fix(
            file,
            format!("Remove `{name}`"),
            false,
            vec![(span, String::new())],
        ));
        warnings.push(diagnostic);
    }
    for (index, import) in hir.summary.imports.iter().enumerate() {
        let Some(site) = hir.index.imports.get(index) else {
            continue;
        };
        if broken(site.whole, hir, types) {
            continue;
        }
        let empty = match &import.names {
            crate::ImportNames::Bare => true,
            crate::ImportNames::Names(names) => names.is_empty(),
            _ => false,
        };
        if empty
            && crate::summary::foreign_specifier(&import.spec).is_none()
            && !signatures.errors.iter().any(
                |error| matches!(error.at, SigPlace::Import(at, i) if at == file && i as usize == index),
            )
        {
            let mut diagnostic = diag(
                "unused-import",
                site.whole,
                "This import names nothing, and a file runs no code when another file imports it.".to_string(),
            );
            diagnostic.unnecessary = true;
            diagnostic.fixes.push(fix(
                file,
                "Remove the import".to_string(),
                true,
                vec![(site.whole, String::new())],
            ));
            warnings.push(diagnostic);
        }
        for (n, local) in import.names.locals().enumerate() {
            if unread_code || imported_names.contains(local) || signatures.errors.iter().any(|error| matches!(error.at, SigPlace::Import(file_id,i) if file_id == file && i as usize == index) || matches!(error.at, SigPlace::ImportName(file_id,i,name)|SigPlace::ImportLocal(file_id,i,name) if file_id == file && i as usize == index && name as usize == n)) {
                continue;
            }
            let binding = signatures
                .scopes
                .get(&file)
                .and_then(|scope| scope.get(local))
                .and_then(|bindings| bindings.first());
            match binding {
                Some(Binding::Def(def))
                    if signatures
                        .defs
                        .get(def)
                        .is_some_and(|signature| !error_type(&signature.kind)) => {}
                Some(Binding::Module(_))
                    if !imported_names.iter().any(|name| {
                        name.split_once('.')
                            .is_some_and(|(alias, _)| alias == local)
                    }) => {}
                _ => continue,
            }
            let Some(entry) = site.entries.get(n) else {
                continue;
            };
            let mut diagnostic = diag(
                "unused-import",
                entry.whole,
                format!("`{local}` is never used."),
            );
            diagnostic.unnecessary = true;
            diagnostic.fixes.push(fix(
                file,
                format!("Remove `{local}` from the import"),
                true,
                vec![(entry.remove, String::new())],
            ));
            warnings.push(diagnostic);
        }
    }
    warnings
}
fn broken(span: Span, hir: &FileHir, types: &FileTypes) -> bool {
    hir.syntax_errors
        .iter()
        .any(|error| span.start <= error.start && error.start <= span.end)
        || hir
            .diagnostics
            .iter()
            .chain(&types.diagnostics)
            .any(|diagnostic| {
                diagnostic.severity == Severity::Error
                    && span.start <= diagnostic.span.start
                    && diagnostic.span.start <= span.end
            })
}
fn declaration_error(
    def: DefId,
    span: Span,
    hir: &FileHir,
    signatures: &Signatures,
    types: &FileTypes,
) -> bool {
    broken(span, hir, types)
        || signatures
            .errors
            .iter()
            .any(|error| matches!(error.at,SigPlace::Decl(target,_) if target == def))
        || signatures
            .defs
            .get(&def)
            .is_some_and(|signature| error_type(&signature.kind))
}
fn error_type(kind: &DefKind) -> bool {
    match kind {
        DefKind::Const(Some(ty)) | DefKind::Let(Some(ty)) => ty_error(ty),
        DefKind::Fn { params, result, .. } => {
            params.iter().any(|param| ty_error(&param.ty)) || ty_error(result)
        }
        _ => false,
    }
}
fn ty_error(ty: &Ty) -> bool {
    match ty {
        Ty::Error => true,
        Ty::Optional(ty) | Ty::Array(ty) => ty_error(ty),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportTarget, ResolveInput, check, declaration_files, lower_hir, resolve};
    use canoa_base::{Code, Configs};
    fn checked(source: &str) -> (FileHir, FileTypes) {
        let mut files: Vec<_> = declaration_files()
            .iter()
            .enumerate()
            .map(|(n, (_, text))| lower_hir(FileId(n as u32), text, &canoa_syntax::parse(text)))
            .collect();
        for (n, text) in [
            "export fn left() {}; export fn right() {}; export fn third() {}",
            source,
        ]
        .iter()
        .enumerate()
        {
            let parsed = canoa_syntax::parse(text);
            assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
            files.push(lower_hir(FileId(10 + n as u32), text, &parsed));
        }
        let targets: Vec<_> = files
            .last()
            .unwrap()
            .summary
            .imports
            .iter()
            .map(|_| ImportTarget::Module(FileId(10)))
            .collect();
        let inputs: Vec<_> = files
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                summary: &hir.summary,
                imports: if hir.file == FileId(11) {
                    &targets
                } else {
                    &[]
                },
                entry: hir.file == FileId(11),
                twin: None,
            })
            .collect();
        let signatures = resolve(&inputs, &Configs::default());
        let hir = files.pop().unwrap();
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let typed = check(hir.file, &hir, &signatures, &Configs::default());
        (hir, typed)
    }
    fn apply(source: &str, diagnostic: &Diagnostic) -> String {
        assert_eq!(diagnostic.fixes.len(), 1);
        let mut text = source.to_owned();
        for edit in diagnostic.fixes[0].edits.iter().rev() {
            text.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
        }
        text
    }
    #[test]
    fn unused_private_declarations_have_whole_spans_and_removal_fixes() {
        let source = "const unused = 1; fn helper() {}; export fn main() {}";
        let (_, typed) = checked(source);
        assert_eq!(typed.diagnostics.len(), 2, "{:?}", typed.diagnostics);
        for (diagnostic, expected) in typed
            .diagnostics
            .iter()
            .zip(["const unused = 1;", "fn helper() {};"])
        {
            assert_eq!(diagnostic.code, Code(9006));
            assert_eq!(diagnostic.severity, Severity::Warning);
            assert!(diagnostic.unnecessary);
            assert!(
                diagnostic
                    .message
                    .ends_with("is never used in this module.")
            );
            assert!(!diagnostic.fixes[0].safe);
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                expected
            );
            let corrected = apply(source, diagnostic);
            let (_, corrected_types) = checked(&corrected);
            assert_eq!(corrected_types.diagnostics.len(), 1);
        }
        let (_, typed) = checked(
            "const used = 1; fn helper() { print(used) }; export fn main() { helper() }; export const API = 2",
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn unused_import_entries_remove_only_that_name_and_its_separator() {
        for (source, entry, expected) in [
            (
                "import { left, right } from \"./helper\"; export fn main() { right() }",
                "left",
                "import { right } from \"./helper\"; export fn main() { right() }",
            ),
            (
                "import { left, right as alias } from \"./helper\"; export fn main() { left() }",
                "right as alias",
                "import { left } from \"./helper\"; export fn main() { left() }",
            ),
            (
                "import { left, right, third } from \"./helper\"; export fn main() { left(); third() }",
                "right",
                "import { left, third } from \"./helper\"; export fn main() { left(); third() }",
            ),
            (
                "import { left as alias } from \"./helper\"; export fn main() {}",
                "left as alias",
                " export fn main() {}",
            ),
            (
                "import { left, right as alias, } from \"./helper\"; export fn main() { left() }",
                "right as alias",
                "import { left, } from \"./helper\"; export fn main() { left() }",
            ),
        ] {
            let (_, typed) = checked(source);
            assert_eq!(
                typed.diagnostics.len(),
                1,
                "{source}: {:?}",
                typed.diagnostics
            );
            let diagnostic = &typed.diagnostics[0];
            assert_eq!(diagnostic.code, Code(9005));
            assert_eq!(diagnostic.severity, Severity::Warning);
            assert!(diagnostic.unnecessary);
            assert!(diagnostic.fixes[0].safe);
            assert_eq!(
                &source[diagnostic.span.start as usize..diagnostic.span.end as usize],
                entry
            );
            assert_eq!(apply(source, diagnostic), expected);
            let (_, typed) = checked(expected);
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        }
    }
    #[test]
    fn shadows_and_duplicate_target_aliases_count_actual_resolved_uses() {
        let source = "import { left as first, left as second } from \"./helper\"; export fn main() { first() }";
        let (_, typed) = checked(source);
        assert_eq!(typed.diagnostics.len(), 1, "{:?}", typed.diagnostics);
        assert_eq!(
            &source
                [typed.diagnostics[0].span.start as usize..typed.diagnostics[0].span.end as usize],
            "left as second"
        );
        let (_, typed) =
            checked("const hidden = 1; export fn main() { const hidden = 2; print(hidden) }");
        assert_eq!(typed.diagnostics.len(), 1);
        assert_eq!(typed.diagnostics[0].code, Code(9006));
        let (_, typed) =
            checked("const broken = absent; fn brokenFn(n: MissingType) {}; export fn main() {}");
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity == Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }
}
