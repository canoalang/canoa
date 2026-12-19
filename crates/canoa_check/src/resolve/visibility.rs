//! Source visibility and Swift's shared top-level namespace.
use super::*;

pub(super) fn exports(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let mut errors = Vec::new();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            if sigs.defs[&def].vis == Vis::Private
                || matches!(declaration.kind, DeclKind::Impl { .. })
            {
                continue;
            }
            let signature = &sigs.defs[&def];
            if !configs.list.is_empty() && signature.cfg.0 == 0 {
                continue;
            }
            for (part, ty) in generic_records::signature(&signature.kind) {
                let mut pending = vec![ty];
                while let Some(ty) = pending.pop() {
                    if let Ty::Named(private, _) = ty
                        && !private.file.is_declaration()
                        && let Some(target) = sigs.defs.get(private)
                        && target.vis == Vis::Private
                        // The public rule has its own error for the other types.
                        && (signature.vis == Vis::Export
                            || matches!(target.kind, DefKind::ExternType { .. }))
                    {
                        let mut diagnostic = diag(
                            "private-type-in-export",
                            Span::default(),
                            format!(
                                "`{}` is private and cannot stand in the signature of exported `{}`.",
                                target.name, declaration.name
                            ),
                        );
                        diagnostic.labels.push(crate::diag::label(
                            private.file,
                            Span::default(),
                            "Private type declared here.",
                        ));
                        diagnostic.fixes.push(fix(
                            private.file,
                            format!("Export `{}`", target.name),
                            false,
                            vec![(Span::default(), "export ".into())],
                        ));
                        errors.push(SigError {
                            diagnostic,
                            at: SigPlace::Decl(def, part),
                            label_at: vec![SigPlace::Decl(*private, DeclPart::Name)],
                            edit_at: vec![vec![SigPlace::Decl(*private, DeclPart::Whole)]],
                        });
                        break;
                    }
                    pending.extend(generic_records::parts(ty).into_iter().rev());
                }
            }
        }
    }
    sigs.errors.extend(errors);
}

/// Whether the host function of an `extern fn` has the name in the Swift module (interop, section 3.2).
fn hosted(signature: &DefSig) -> bool {
    matches!(&signature.kind, DefKind::Fn { native: Some(inline), .. } if !inline.contains(&Target::Swift))
}

pub(super) fn swift_names(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let active = active(configs, Target::Swift);
    if active == 0 {
        return;
    }
    let mut names: FxHashMap<String, Vec<DefId>> = FxHashMap::default();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            if declaration.owner.is_some() || matches!(declaration.kind, DeclKind::Impl { .. }) {
                continue;
            }
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            let signature = &sigs.defs[&def];
            if signature.cfg.0 & active == 0 {
                continue;
            }
            let name = if declaration.vis == Vis::Public
                && matches!(
                    declaration.kind,
                    DeclKind::Fn(_)
                        | DeclKind::ExternFn { .. }
                        | DeclKind::Const(_)
                        | DeclKind::Let(_)
                ) {
                canoa_base::native_camel_name(&declaration.name)
            } else {
                declaration.name.to_string()
            };
            let prior = names.entry(name.clone()).or_default();
            if let Some(&first) = prior.iter().find(|&&first| {
                let other = &sigs.defs[&first];
                first.file != def.file
                    && [other, signature]
                        .iter()
                        .any(|one| one.vis != Vis::Private || hosted(one))
                    // `extern-name-collision` reports two host functions.
                    && !(hosted(other) && hosted(signature))
                    && other.cfg.0 & signature.cfg.0 & active != 0
            }) {
                let other = &sigs.defs[&first];
                let public = signature.vis == Vis::Public && other.vis == Vis::Public;
                // public_names already reports the native function/function case.
                let reported = public
                    && matches!(signature.kind, DefKind::Fn { .. })
                    && matches!(other.kind, DefKind::Fn { .. });
                if !reported {
                    let mut diagnostic = diag(
                        if public {
                            "public-name-collision"
                        } else {
                            "swift-name-collision"
                        },
                        Span::default(),
                        format!(
                            "`{}` and `{}` share the Swift name `{name}` in one build unit.",
                            other.name, signature.name
                        ),
                    );
                    diagnostic.labels.push(crate::diag::label(
                        first.file,
                        Span::default(),
                        "First declaration with this Swift name.",
                    ));
                    sigs.errors.push(SigError {
                        diagnostic,
                        at: SigPlace::Decl(def, DeclPart::Name),
                        label_at: vec![SigPlace::Decl(first, DeclPart::Name)],
                        edit_at: Vec::new(),
                    });
                }
            }
            prior.push(def);
        }
    }
}

/// The names that Rust gives to module state and modules (rust.md 3.1 and 3.5).
pub(super) fn rust_names(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let active = active(configs, Target::Rust);
    if active == 0 {
        return;
    }
    let mut errors = Vec::new();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        let mut names: FxHashMap<String, Vec<DefId>> = FxHashMap::default();
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            if declaration.owner.is_some() || sigs.defs[&def].cfg.0 & active == 0 {
                continue;
            }
            let name = match declaration.kind {
                DeclKind::Const { .. } | DeclKind::Let { .. } => {
                    canoa_base::rust_state_name(&declaration.name)
                }
                DeclKind::Fn(_) if declaration.vis != Vis::Public => declaration.name.to_string(),
                _ => continue,
            };
            let prior = names.entry(name.clone()).or_default();
            if let Some(&first) = prior.iter().find(|first| {
                let other = &sigs.defs[*first];
                other.name != declaration.name && other.cfg.0 & sigs.defs[&def].cfg.0 & active != 0
            }) {
                let mut diagnostic = diag(
                    "rust-name-collision",
                    Span::default(),
                    format!(
                        "`{}` and `{}` have the same Rust name `{name}`.",
                        sigs.defs[&first].name, declaration.name
                    ),
                );
                diagnostic.labels.push(crate::diag::label(
                    first.file,
                    Span::default(),
                    "First declaration with this Rust name.",
                ));
                errors.push(SigError {
                    diagnostic,
                    at: SigPlace::Decl(def, DeclPart::Name),
                    label_at: vec![SigPlace::Decl(first, DeclPart::Name)],
                    edit_at: Vec::new(),
                });
            }
            prior.push(def);
        }
    }
    child_modules(files, sigs, &mut errors);
    sigs.errors.extend(errors);
}

/// The modules of the folder `ui/` stand in the Rust module of `ui.cn`, where types have the same name space.
fn child_modules(files: &[ResolveInput<'_>], sigs: &Signatures, errors: &mut Vec<SigError>) {
    let module = |input: &ResolveInput<'_>| -> String {
        input
            .path
            .rsplit_once('.')
            .map_or(input.path, |(path, _)| path)
            .to_owned()
    };
    let mut sorted: Vec<_> = files
        .iter()
        .filter(|input| !input.file.is_declaration())
        .map(|input| (module(input), input))
        .collect();
    sorted.sort_by(|a, b| a.1.path.cmp(b.1.path));
    for (parent, input) in &sorted {
        let mut children: Vec<(String, String, FileId)> = Vec::new();
        for (path, child) in &sorted {
            let Some(rest) = path
                .strip_prefix(parent.as_str())
                .and_then(|rest| rest.strip_prefix('/'))
            else {
                continue;
            };
            let part = rest.split('/').next().unwrap_or(rest);
            let name = part.replace('-', "_");
            if !children.iter().any(|(_, other, _)| *other == name) {
                children.push((format!("{parent}/{part}"), name, child.file));
            }
        }
        for (path, name, file) in children {
            let message = format!(
                "`{name}` has the Rust name of the child module `{path}`; rename one of them."
            );
            let mut report = |at| {
                errors.push(SigError {
                    diagnostic: diag("rust-child-module-name", Span::default(), message.clone()),
                    at,
                    label_at: Vec::new(),
                    edit_at: Vec::new(),
                });
            };
            for (index, declaration) in input.summary.decls.iter().enumerate() {
                if *declaration.name == *name
                    && declaration.owner.is_none()
                    && is_type(&declaration.kind)
                {
                    let def = DefId {
                        file: input.file,
                        decl: DeclIndex(index as u32),
                    };
                    report(SigPlace::Decl(def, DeclPart::Name));
                }
            }
            for (index, import) in input.summary.imports.iter().enumerate() {
                let crate::ImportNames::Names(names) = &import.names else {
                    continue;
                };
                for (position, (_, local)) in names.iter().enumerate() {
                    let imported = sigs.scopes[&input.file].get(local).is_some_and(|found| {
                        found.iter().any(|binding| {
                            matches!(binding, Binding::Def(def) if matches!(
                                sigs.defs[def].kind,
                                DefKind::Record { .. }
                                    | DefKind::Enum { .. }
                                    | DefKind::Alias { .. }
                                    | DefKind::ExternType { .. }
                            ))
                        })
                    });
                    if **local == *name && imported {
                        report(SigPlace::ImportLocal(
                            input.file,
                            index as u32,
                            position as u32,
                        ));
                    }
                }
            }
            if name == "std" || canoa_base::RUST_PRELUDE_TYPES.contains(&name.as_str()) {
                let mut diagnostic = diag(
                    "rust-child-module-name",
                    Span::default(),
                    format!(
                        "The module `{path}` has the Rust name `{name}`, which the generated code of `{parent}` uses; rename one of them."
                    ),
                );
                diagnostic.labels.push(crate::diag::label(
                    input.file,
                    Span::default(),
                    "This module holds the child module.",
                ));
                errors.push(SigError {
                    diagnostic,
                    at: SigPlace::File(file),
                    label_at: vec![SigPlace::File(input.file)],
                    edit_at: Vec::new(),
                });
            }
        }
    }
}

fn is_type(kind: &DeclKind) -> bool {
    matches!(
        kind,
        DeclKind::Record { .. }
            | DeclKind::Enum { .. }
            | DeclKind::Alias { .. }
            | DeclKind::ExternType { .. }
    )
}

/// The configurations of `target`, as the bits of a `CfgSet`.
fn active(configs: &Configs, target: Target) -> u64 {
    configs
        .list
        .iter()
        .enumerate()
        .filter(|(_, config)| config.target == target)
        .fold(0, |bits, (index, _)| bits | (1 << index))
}
