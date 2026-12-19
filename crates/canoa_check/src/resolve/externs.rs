//! The signature of an `extern fn`: the native types of the boundary (`language/interop.md`, sections 3 and 9).
use super::*;

/// The types of the signature, and the names of the host functions.
pub(super) fn signatures(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let mut errors = Vec::new();
    let mut hosts: FxHashMap<&str, Vec<DefId>> = FxHashMap::default();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            let DeclKind::ExternFn { inline, .. } = &declaration.kind else {
                continue;
            };
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            let mut refuse = |part, code, message| {
                errors.push(SigError {
                    diagnostic: diag(code, Span::default(), message),
                    at: SigPlace::Decl(def, part),
                    label_at: Vec::new(),
                    edit_at: Vec::new(),
                });
            };
            let DefKind::Fn { params, result, .. } = &sigs.defs[&def].kind else {
                unreachable!("an `extern fn` is a function")
            };
            for (i, param) in params.iter().enumerate() {
                let at = DeclPart::ParamType(i as u32);
                if let Some(message) = no_native_form(&param.ty, sigs) {
                    refuse(at, "boundary-type", message);
                } else if param.written == Written::Mut {
                    refuse(
                        at,
                        "not-supported-yet",
                        later("An `&` parameter of an `extern fn`"),
                    );
                } else if holds(&param.ty, sigs, &|ty| matches!(ty, Ty::Fn { .. })) {
                    refuse(
                        at,
                        "not-supported-yet",
                        later("A function value at the native boundary"),
                    );
                }
            }
            if let Some(message) = no_native_form(result, sigs) {
                refuse(DeclPart::Result, "boundary-type", message);
            } else if let Some(what) = unchecked(result, sigs) {
                refuse(DeclPart::Result, "not-supported-yet", later(what));
            }
            // A host function name is unique in a build unit (types, section 12.4).
            let same = hosts.entry(&declaration.name).or_default();
            let first = same.iter().find(|&&first| {
                let other = &files
                    .iter()
                    .find(|input| input.file == first.file)
                    .expect("a file of the build unit")
                    .summary
                    .decls[first.decl.0 as usize];
                let DeclKind::ExternFn { inline: theirs, .. } = &other.kind else {
                    unreachable!("an `extern fn` is a function")
                };
                configs.list.iter().any(|config| {
                    !inline.contains(&config.target)
                        && !theirs.contains(&config.target)
                        && config.eval(&declaration.cfg)
                        && config.eval(&other.cfg)
                })
            });
            if let Some(&first) = first
                && first.file != def.file
            {
                let path = |file| files.iter().find(|input| input.file == file).unwrap().path;
                let mut diagnostic = diag(
                    "extern-name-collision",
                    Span::default(),
                    format!(
                        "The host-form `extern fn` `{}` is declared in `{}` and in `{}`; a host function name is unique in a build unit.",
                        declaration.name,
                        path(first.file),
                        input.path
                    ),
                );
                diagnostic.labels.push(crate::diag::label(
                    first.file,
                    Span::default(),
                    "First declaration of this host function.",
                ));
                errors.push(SigError {
                    diagnostic,
                    at: SigPlace::Decl(def, DeclPart::Name),
                    label_at: vec![SigPlace::Decl(first, DeclPart::Name)],
                    edit_at: Vec::new(),
                });
            }
            same.push(def);
        }
    }
    sigs.errors.extend(errors);
}

fn later(what: &str) -> String {
    format!("{what} is not supported yet in this version.")
}

/// A result whose entry conversion the printers do not write yet: they check a number or a `char` only at the
/// top of the value (interop, section 9.4).
fn unchecked(result: &Ty, sigs: &Signatures) -> Option<&'static str> {
    let number = |ty: &Ty| matches!(ty, Ty::Int | Ty::Fixed(_) | Ty::Char);
    // A failure of the native code becomes the `Err` of `Result<T, Error>` (ERR5).
    let value = match result {
        Ty::Named(_, args) if is_error_result(result, sigs) => &args[0],
        _ => result,
    };
    let top = match value {
        Ty::Optional(inner) => inner,
        _ => value,
    };
    if holds(result, sigs, &|ty| matches!(ty, Ty::Fn { .. })) {
        Some("A function value at the native boundary")
    } else if !number(top) && holds(top, sigs, &number) {
        Some("A number or a `char` inside the result of an `extern fn`")
    } else {
        None
    }
}

fn is_error_result(ty: &Ty, sigs: &Signatures) -> bool {
    matches!(ty, Ty::Named(def, args)
        if def.file.is_declaration()
            && sigs.defs[def].name.as_ref() == "Result"
            && matches!(args.last(), Some(Ty::Named(error, _)) if sigs.prelude_error == Some(*error)))
}

/// The message of `boundary-type` for a type with no row in the table of interop, section 9.2.
fn no_native_form(ty: &Ty, sigs: &Signatures) -> Option<String> {
    let name = std::cell::RefCell::new(None);
    holds(ty, sigs, &|ty| {
        let found = match ty {
            Ty::Never => "never",
            Ty::TextWriter => "TextWriter",
            Ty::Named(def, _) if def.file.is_declaration() => {
                let name = sigs.defs[def].name.as_ref();
                if def.file.0 < PRELUDE_FILES && !matches!(name, "Task" | "Range") {
                    return false;
                }
                name
            }
            _ => return false,
        };
        *name.borrow_mut() = Some(format!("`{found}` has no native boundary form."));
        true
    });
    name.into_inner()
}

/// Whether `found` holds for the type or for a part of it, the fields of named types included.
fn holds(ty: &Ty, sigs: &Signatures, found: &impl Fn(&Ty) -> bool) -> bool {
    let mut pending = vec![ty];
    let mut visited = canoa_base::FxHashSet::default();
    while let Some(ty) = pending.pop() {
        if found(ty) {
            return true;
        }
        pending.extend(generic_records::parts(ty).into_iter().rev());
        if let Ty::Named(def, _) = ty
            && visited.insert(*def)
            && let Some(signature) = sigs.defs.get(def)
        {
            match &signature.kind {
                DefKind::Alias { ty, .. } => pending.push(ty),
                DefKind::Record { fields, .. } => pending.extend(fields.iter().map(|f| &f.ty)),
                DefKind::Enum { variants, .. } => {
                    pending.extend(variants.iter().flat_map(|v| &v.fields).map(|f| &f.ty));
                }
                _ => {}
            }
        }
    }
    false
}
