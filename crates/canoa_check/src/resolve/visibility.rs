//! Source visibility and Swift's shared top-level namespace.
use super::*;

pub(super) fn exports(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let mut errors = Vec::new();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            // Public signatures have their own ordered boundary diagnostics.
            if declaration.vis != Vis::Export || declaration.owner.is_some() {
                continue;
            }
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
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

pub(super) fn swift_names(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let active = configs
        .list
        .iter()
        .enumerate()
        .filter(|(_, config)| config.target == Target::Swift)
        .fold(0u64, |bits, (index, _)| bits | (1u64 << index));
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
                    DeclKind::Fn(_) | DeclKind::ExternFn { .. }
                ) {
                canoa_base::native_camel_name(&declaration.name)
            } else {
                declaration.name.to_string()
            };
            let prior = names.entry(name.clone()).or_default();
            if let Some(&first) = prior.iter().find(|&&first| {
                let other = &sigs.defs[&first];
                first.file != def.file
                    && (other.vis != Vis::Private || signature.vis != Vis::Private)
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
