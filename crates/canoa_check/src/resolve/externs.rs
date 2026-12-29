//! The signature of an `extern fn`: the native types of the boundary (`language/interop.md`, sections 3 and 9).
use super::*;

/// The types of the signature, and the names of the host functions.
pub(super) fn signatures(files: &[ResolveInput<'_>], configs: &Configs, sigs: &mut Signatures) {
    let mut errors = Vec::new();
    let mut hosts: FxHashMap<&str, Vec<DefId>> = FxHashMap::default();
    for input in files.iter().filter(|input| !input.file.is_declaration()) {
        for (index, declaration) in input.summary.decls.iter().enumerate() {
            let DeclKind::ExternFn { inline, file, .. } = &declaration.kind else {
                continue;
            };
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            let mut refuse = |part, diagnostic| {
                errors.push(SigError {
                    diagnostic,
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
                    refuse(at, diag("boundary-type", Span::default(), message));
                } else if param.written == Written::Mut && is_function(&param.ty) {
                    refuse(
                        at,
                        crate::diag::amp_function_at_boundary(
                            Span::default(),
                            &declaration.name,
                            true,
                        ),
                    );
                }
            }
            if let Some(message) = no_native_form(result, sigs) {
                refuse(
                    DeclPart::Result,
                    diag("boundary-type", Span::default(), message),
                );
            }
            // Two modules can declare one name of the file form: each declaration names its file (interop, section 3.11).
            if file.is_some() {
                continue;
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

/// What the project finds at the path of an `extern fn` for one target.
pub enum NativePath {
    Found,
    LeavesSource,
    /// The path of the file that is not there.
    Missing(String),
}

/// The files that the `extern fn`s of a module name: each target that uses one has it (interop, section 3.11).
/// `find` takes the written path with the extension of the target.
pub fn check_extern_files(
    file: FileId,
    summary: &Summary,
    configs: &Configs,
    find: impl Fn(&str) -> NativePath,
) -> Vec<SigError> {
    let mut errors = Vec::new();
    for (index, declaration) in summary.decls.iter().enumerate() {
        let DeclKind::ExternFn {
            inline,
            file: Some(path),
            ..
        } = &declaration.kind
        else {
            continue;
        };
        if !crate::extern_file_path(path) {
            continue;
        }
        for target in Target::ALL {
            let used = (configs.list.iter())
                .any(|config| config.target == target && config.eval(&declaration.cfg));
            if !used || inline.contains(&target) {
                continue;
            }
            let (code, message) = match find(&format!("{path}.{}", target.extension())) {
                NativePath::Found => continue,
                NativePath::LeavesSource => (
                    "import-leaves-source",
                    format!("`{path}` leaves the source folder of the package."),
                ),
                NativePath::Missing(found) => (
                    "module-not-found",
                    format!(
                        "`{}` has no file for target `{}`: `{found}` does not exist.",
                        declaration.name,
                        target.word()
                    ),
                ),
            };
            let def = DefId {
                file,
                decl: DeclIndex(index as u32),
            };
            errors.push(SigError {
                diagnostic: diag(code, Span::default(), message),
                at: SigPlace::Decl(def, DeclPart::File),
                label_at: Vec::new(),
                edit_at: Vec::new(),
            });
            if code == "import-leaves-source" {
                break;
            }
        }
    }
    errors
}

pub(super) fn is_function(ty: &Ty) -> bool {
    match ty {
        Ty::Optional(inner) => is_function(inner),
        _ => matches!(ty, Ty::Fn { .. }),
    }
}

/// The message of `boundary-type` for a type with no row in the table of interop, section 9.2.
fn no_native_form(ty: &Ty, sigs: &Signatures) -> Option<String> {
    let name = std::cell::RefCell::new(None);
    holds(ty, sigs, &|ty| {
        let found = match ty {
            Ty::Never => "never",
            Ty::TextWriter => "TextWriter",
            Ty::Range => "Range",
            Ty::Named(def, _) if def.file.is_declaration() => {
                let name = sigs.defs[def].name.as_ref();
                if def.file.0 < PRELUDE_FILES && name != "Task" {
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
