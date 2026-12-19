//! The signature of an `extern fn`: the native types of the boundary (`language/interop.md`, sections 3 and 9).
use super::*;

/// The types of the signature, and the targets that need the host form.
pub(super) fn signatures(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let mut errors = Vec::new();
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
            let hosted = configs
                .list
                .iter()
                .any(|config| config.eval(&declaration.cfg) && !inline.contains(&config.target));
            if hosted {
                refuse(
                    DeclPart::Whole,
                    "not-supported-yet",
                    later("The host form of an `extern fn`"),
                );
            }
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
    let top = match result {
        Ty::Optional(inner) => inner,
        _ => result,
    };
    if holds(result, sigs, &|ty| matches!(ty, Ty::Fn { .. })) {
        Some("A function value at the native boundary")
    } else if is_error_result(result, sigs) {
        Some("An `extern fn` that returns a `Result<T, Error>`")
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
