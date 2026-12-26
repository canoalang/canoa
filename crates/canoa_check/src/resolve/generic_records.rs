//! Applied nominal fields and signature-level generic contracts.
use super::*;
use canoa_base::FxHashSet;

pub fn substitute_ty(ty: &Ty, arguments: &[Ty]) -> Ty {
    let rec = |ty: &Ty| substitute_ty(ty, arguments);
    match ty {
        Ty::Param(index) => arguments.get(*index as usize).cloned().unwrap_or(Ty::Error),
        Ty::Optional(inner) => Ty::Optional(Box::new(rec(inner))),
        Ty::Array(inner) => Ty::Array(Box::new(rec(inner))),
        Ty::Map(key, value) => Ty::Map(Box::new(rec(key)), Box::new(rec(value))),
        Ty::Set(inner) => Ty::Set(Box::new(rec(inner))),
        Ty::Tuple(parts) => Ty::Tuple(parts.iter().map(rec).collect()),
        Ty::Shape(fields) => Ty::Shape(
            fields
                .iter()
                .map(|(name, ty)| (name.clone(), rec(ty)))
                .collect(),
        ),
        Ty::Named(def, args) => Ty::Named(*def, args.iter().map(rec).collect()),
        Ty::Fn {
            params,
            result,
            is_async,
        } => Ty::Fn {
            params: params.iter().map(rec).collect(),
            result: Box::new(rec(result)),
            is_async: *is_async,
        },
        _ => ty.clone(),
    }
}

pub(crate) fn parameters(kind: &DefKind) -> &[TypeParamTy] {
    match kind {
        DefKind::Fn { type_params, .. }
        | DefKind::Opaque { type_params, .. }
        | DefKind::Record { type_params, .. }
        | DefKind::Enum { type_params, .. }
        | DefKind::Alias { type_params, .. } => type_params,
        _ => &[],
    }
}

pub(crate) fn parts(ty: &Ty) -> Vec<&Ty> {
    match ty {
        Ty::Optional(inner) | Ty::Array(inner) | Ty::Set(inner) => vec![inner],
        Ty::Map(key, value) => vec![key, value],
        Ty::Tuple(parts) | Ty::Named(_, parts) => parts.iter().collect(),
        Ty::Shape(fields) => fields.iter().map(|(_, ty)| ty).collect(),
        Ty::Fn { params, result, .. } => params
            .iter()
            .chain(std::iter::once(result.as_ref()))
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn signature(kind: &DefKind) -> Vec<(DeclPart, &Ty)> {
    match kind {
        DefKind::Fn { params, result, .. } => params
            .iter()
            .enumerate()
            .map(|(i, p)| (DeclPart::ParamType(i as u32), &p.ty))
            .chain(std::iter::once((DeclPart::Result, result)))
            .collect(),
        DefKind::Record { fields, .. } => fields
            .iter()
            .enumerate()
            .map(|(i, f)| (DeclPart::FieldType(i as u32), &f.ty))
            .collect(),
        DefKind::Enum { variants, .. } => variants
            .iter()
            .enumerate()
            .flat_map(|(i, v)| {
                v.fields
                    .iter()
                    .enumerate()
                    .map(move |(j, f)| (DeclPart::VariantFieldType(i as u32, j as u32), &f.ty))
            })
            .collect(),
        DefKind::Const(Some(ty)) | DefKind::Let(Some(ty)) | DefKind::Alias { ty, .. } => {
            vec![(DeclPart::Type, ty)]
        }
        _ => Vec::new(),
    }
}

/// The declarations that contain themselves with type arguments that grow at each step, as
/// `type Nest<T> = { next: Nest<T[]>? }` does: such a type has no end of different applications.
fn growing(sigs: &Signatures) -> FxHashSet<DefId> {
    let mut steps = Vec::new();
    for (&def, declaration) in &sigs.defs {
        if def.file.is_declaration()
            || !matches!(
                declaration.kind,
                DefKind::Record { .. } | DefKind::Enum { .. }
            )
        {
            continue;
        }
        let mut pending: Vec<_> = (signature(&declaration.kind).into_iter())
            .map(|(_, ty)| ty)
            .collect();
        while let Some(ty) = pending.pop() {
            if let Ty::Named(target, args) = ty {
                for (to, arg) in args.iter().enumerate() {
                    let mut named = Vec::new();
                    named_parameters(arg, &mut named);
                    let grows = !matches!(arg, Ty::Param(_));
                    steps.extend(
                        (named.into_iter())
                            .map(|from| ((def, from), (*target, to as u32), grows.then_some(def))),
                    );
                }
            }
            pending.extend(parts(ty));
        }
    }
    crate::facts::growing_steps(steps.into_iter())
        .into_iter()
        .collect()
}

pub(crate) fn named_parameters(ty: &Ty, found: &mut Vec<u32>) {
    match ty {
        Ty::Param(index) => found.push(*index),
        ty => (parts(ty).into_iter()).for_each(|part| named_parameters(part, found)),
    }
}

fn can_be_optional(ty: &Ty, owner: &[TypeParamTy]) -> bool {
    match ty {
        Ty::Optional(_) => true,
        Ty::Param(i) => owner
            .get(*i as usize)
            .is_none_or(|p| !p.no_optional && p.bounds.0 & 6 == 0),
        _ => false,
    }
}

fn equatable(ty: &Ty, owner: &[TypeParamTy], sigs: &Signatures, seen: &mut FxHashSet<Ty>) -> bool {
    if let Ty::Named(def, _) = ty
        && sigs.growing.contains(def)
    {
        return true;
    }
    if !seen.insert(ty.clone()) {
        return true;
    }
    if matches!(ty,Ty::Named(def,args) if sigs.prelude_error==Some(*def) && args.is_empty()) {
        return true;
    }
    match ty {
        Ty::Error
        | Ty::Never
        | Ty::Bool
        | Ty::Int
        | Ty::Float
        | Ty::Fixed(_)
        | Ty::Char
        | Ty::String
        | Ty::Bytes => true,
        Ty::Param(i) => owner.get(*i as usize).is_some_and(|p| p.bounds.0 & 7 != 0),
        Ty::Optional(inner) | Ty::Array(inner) => equatable(inner, owner, sigs, seen),
        Ty::Tuple(parts) => parts.iter().all(|ty| equatable(ty, owner, sigs, seen)),
        Ty::Shape(fields) => fields
            .iter()
            .all(|(_, ty)| equatable(ty, owner, sigs, seen)),
        Ty::Named(def, args) => match sigs.defs.get(def).map(|d| &d.kind) {
            Some(DefKind::Record { fields, .. }) => fields
                .iter()
                .all(|f| equatable(&substitute_ty(&f.ty, args), owner, sigs, seen)),
            Some(DefKind::Enum { variants, .. }) => variants
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    sigs.prelude_result != Some(*def)
                        || *index != 0
                        || args.first() != Some(&Ty::Void)
                })
                .flat_map(|(_, v)| &v.fields)
                .all(|f| equatable(&substitute_ty(&f.ty, args), owner, sigs, seen)),
            _ => false,
        },
        _ => false,
    }
}

pub(crate) fn hashable(ty: &Ty, owner: &[TypeParamTy], sigs: &Signatures) -> bool {
    match ty {
        Ty::Error | Ty::Never | Ty::Bool | Ty::Int | Ty::Char | Ty::String => true,
        Ty::Fixed(fixed) => !matches!(fixed, crate::Fixed::F32),
        Ty::Param(i) => owner
            .get(*i as usize)
            .is_some_and(|p| p.bounds.0 & (1 << 1) != 0),
        Ty::Named(def, _) => matches!(
            sigs.defs.get(def).map(|d| &d.kind),
            Some(DefKind::Enum { variants, .. }) if variants.iter().all(|v| v.fields.is_empty())
        ),
        _ => false,
    }
}

pub(crate) fn comparable(
    ty: &Ty,
    owner: &[TypeParamTy],
    sigs: &Signatures,
    seen: &mut FxHashSet<Ty>,
) -> bool {
    if matches!(ty, Ty::Named(def, _) if sigs.growing.contains(def)) {
        return true;
    }
    if !seen.insert(ty.clone()) {
        return true;
    }
    if matches!(ty, Ty::Named(def, args) if sigs.prelude_error == Some(*def) && args.is_empty()) {
        return false;
    }
    match ty {
        Ty::Error
        | Ty::Never
        | Ty::Bool
        | Ty::Int
        | Ty::Float
        | Ty::Fixed(_)
        | Ty::Char
        | Ty::String => true,
        Ty::Param(i) => owner
            .get(*i as usize)
            .is_some_and(|p| p.bounds.0 & (1 << 2) != 0),
        Ty::Array(inner) => comparable(inner, owner, sigs, seen),
        Ty::Tuple(parts) => parts.iter().all(|ty| comparable(ty, owner, sigs, seen)),
        Ty::Shape(fields) => fields
            .iter()
            .all(|(_, ty)| comparable(ty, owner, sigs, seen)),
        Ty::Named(def, args) => match sigs.defs.get(def).map(|d| &d.kind) {
            Some(DefKind::Record { fields, .. }) => fields
                .iter()
                .all(|f| comparable(&substitute_ty(&f.ty, args), owner, sigs, seen)),
            Some(DefKind::Enum { variants, .. }) => variants
                .iter()
                .enumerate()
                .filter(|(index, _)| {
                    sigs.prelude_result != Some(*def)
                        || *index != 0
                        || args.first() != Some(&Ty::Void)
                })
                .flat_map(|(_, v)| &v.fields)
                .all(|f| comparable(&substitute_ty(&f.ty, args), owner, sigs, seen)),
            _ => false,
        },
        _ => false,
    }
}

/// Whether a type has a codec; a type without a finite value is found where a value is encoded or decoded.
fn json(ty: &Ty, owner: &[TypeParamTy], sigs: &Signatures, seen: &mut FxHashSet<Ty>) -> bool {
    if matches!(ty, Ty::Named(def, _) if sigs.growing.contains(def)) {
        return true;
    }
    if !seen.insert(ty.clone()) {
        return true;
    }
    match ty {
        Ty::Error
        | Ty::Bool
        | Ty::Int
        | Ty::Float
        | Ty::Fixed(_)
        | Ty::Char
        | Ty::String
        | Ty::Bytes => true,
        Ty::Param(i) => owner
            .get(*i as usize)
            .is_some_and(|p| p.bounds.0 & (1 << 4) != 0),
        Ty::Optional(_) | Ty::Array(_) | Ty::Map(..) | Ty::Set(_) | Ty::Tuple(_) | Ty::Shape(_) => {
            parts(ty)
                .into_iter()
                .all(|part| json(part, owner, sigs, seen))
        }
        Ty::Named(def, args) => {
            sigs.prelude_error == Some(*def)
                || sigs.defs.get(def).is_some_and(|declaration| {
                    matches!(
                        declaration.kind,
                        DefKind::Record { .. } | DefKind::Enum { .. }
                    ) && signature(&declaration.kind)
                        .into_iter()
                        .all(|(_, part)| json(&substitute_ty(part, args), owner, sigs, seen))
                })
        }
        _ => false,
    }
}

/// `void` is a return type or the success argument of the core Task/Result types.
pub(crate) fn invalid_void_type(ty: &Ty, allow_void: bool, sigs: &Signatures) -> bool {
    let mut pending = vec![(ty, allow_void)];
    while let Some((ty, allow_void)) = pending.pop() {
        match ty {
            Ty::Void if !allow_void => return true,
            Ty::Fn { params, result, .. } => {
                pending.extend(params.iter().map(|ty| (ty, false)));
                pending.push((result, true));
            }
            Ty::Named(def, args) => {
                let success_void = sigs.prelude_result == Some(*def)
                    || def.file == FileId(0)
                        && sigs
                            .defs
                            .get(def)
                            .is_some_and(|definition| definition.name.as_ref() == "Task");
                pending.extend(
                    args.iter()
                        .enumerate()
                        .map(|(index, ty)| (ty, success_void && index == 0)),
                );
            }
            _ => pending.extend(parts(ty).into_iter().map(|ty| (ty, false))),
        }
    }
    false
}

pub(crate) fn argument_errors(
    ty: &Ty,
    owner: &[TypeParamTy],
    sigs: &Signatures,
) -> Vec<(&'static str, String)> {
    let mut errors = Vec::new();
    let mut pending = vec![ty];
    while let Some(ty) = pending.pop() {
        errors.extend(application_errors(ty, owner, sigs));
        pending.extend(parts(ty));
    }
    errors
}

/// The target on which a `Json` type argument shares the codec of another type (TYP7): `i64` and `int` are one
/// Rust type, and `Bytes` and `u8[]` are one Rust type and one Swift type. A field of a named type has its own codec.
pub(crate) fn shared_json(ty: &Ty, sigs: &Signatures) -> Option<&'static str> {
    let target = sigs.shared_json?;
    let mut pending = vec![ty];
    while let Some(ty) = pending.pop() {
        match ty {
            Ty::Bytes => return Some(target.word()),
            Ty::Fixed(super::Fixed::I64) if target == super::Target::Rust => {
                return Some(target.word());
            }
            _ => pending.extend(parts(ty)),
        }
    }
    None
}

pub(crate) fn shared_json_message(text: &str, target: &str) -> String {
    format!("`{text}` cannot be a `Json` type argument on target `{target}`; use a record field.")
}

pub(crate) fn argument_count(name: &str, count: usize, given: usize) -> (&'static str, String) {
    (
        if given == 0 {
            "missing-type-arguments"
        } else {
            "type-argument-count"
        },
        format!("`{name}` takes {count} type arguments; {given} are given."),
    )
}

/// The errors of the type arguments of one named type, without its parts.
pub(crate) fn application_errors(
    ty: &Ty,
    owner: &[TypeParamTy],
    sigs: &Signatures,
) -> Vec<(&'static str, String)> {
    let mut errors = Vec::new();
    if let Ty::Named(def, args) = ty
        && let Some(decl) = sigs.defs.get(def)
    {
        let params = parameters(&decl.kind);
        if args.len() != params.len() {
            errors.push(argument_count(&decl.name, params.len(), args.len()));
        } else {
            for (parameter, argument) in params.iter().zip(args) {
                if matches!(argument, Ty::Error) {
                    continue;
                }
                if parameter.no_optional && can_be_optional(argument, owner) {
                    errors.push(("optional-type-argument",format!("`{}` is written with `?` in `{}`, so its type argument must be nonoptional.",parameter.name,decl.name)));
                }
                if parameter.bounds.0 & (1 << 3) != 0 && !super::displayable(argument, owner, sigs)
                {
                    errors.push((
                        "constraint-not-met",
                        format!(
                            "Type argument for `{}` of `{}` needs `Display`.",
                            parameter.name, decl.name
                        ),
                    ));
                }
                if parameter.bounds.0 & (1 << 4) != 0 {
                    if !json(argument, owner, sigs, &mut FxHashSet::default()) {
                        errors.push((
                            "constraint-not-met",
                            format!(
                                "Type argument for `{}` of `{}` needs `Json`.",
                                parameter.name, decl.name
                            ),
                        ));
                    } else if let Some(target) = shared_json(argument, sigs) {
                        let text = crate::check::type_text(argument, owner, sigs);
                        errors.push(("json-type-argument", shared_json_message(&text, target)));
                    }
                }
                if parameter.bounds.0 & 1 != 0
                    && !equatable(argument, owner, sigs, &mut FxHashSet::default())
                {
                    errors.push((
                        "constraint-not-met",
                        format!(
                            "Type argument for `{}` of `{}` needs `Equatable`.",
                            parameter.name, decl.name
                        ),
                    ));
                }
                if parameter.bounds.0 & (1 << 1) != 0 && !hashable(argument, owner, sigs) {
                    errors.push((
                        "constraint-not-met",
                        format!(
                            "Type argument for `{}` of `{}` needs `Hashable`.",
                            parameter.name, decl.name
                        ),
                    ));
                }
                if parameter.bounds.0 & (1 << 2) != 0
                    && !comparable(argument, owner, sigs, &mut FxHashSet::default())
                {
                    errors.push((
                        "constraint-not-met",
                        format!(
                            "Type argument for `{}` of `{}` needs `Comparable`.",
                            parameter.name, decl.name
                        ),
                    ));
                }
            }
        }
    }
    errors
}

pub(super) fn validate(sigs: &mut Signatures, aliases: &[AliasUse]) {
    sigs.growing = growing(sigs);
    loop {
        let mut changes = Vec::new();
        for (&def, declaration) in &sigs.defs {
            // Collection intrinsic T? results deliberately allow optional elements (TYP4).
            if def.file.is_declaration()
                && matches!(
                    declaration.kind,
                    DefKind::Fn {
                        intrinsic: Some(_),
                        ..
                    }
                )
            {
                continue;
            }
            let params = parameters(&declaration.kind);
            if params.is_empty() {
                continue;
            }
            let mut optional = FxHashSet::default();
            let mut pending: Vec<_> = signature(&declaration.kind)
                .into_iter()
                .map(|(_, ty)| ty)
                .collect();
            while let Some(ty) = pending.pop() {
                if let Ty::Optional(inner) = ty
                    && let Ty::Param(i) = inner.as_ref()
                {
                    optional.insert(*i);
                }
                if let Ty::Named(target, args) = ty
                    && let Some(target) = sigs.defs.get(target)
                {
                    for (parameter, argument) in parameters(&target.kind).iter().zip(args) {
                        if parameter.no_optional
                            && let Ty::Param(i) = argument
                        {
                            optional.insert(*i);
                        }
                    }
                }
                pending.extend(parts(ty));
            }
            for index in optional {
                if params.get(index as usize).is_some_and(|p| !p.no_optional) {
                    changes.push((def, index));
                }
            }
        }
        if changes.is_empty() {
            break;
        }
        for (def, index) in changes {
            let declaration = sigs.defs.get_mut(&def).unwrap();
            let params = match &mut declaration.kind {
                DefKind::Fn { type_params, .. }
                | DefKind::Record { type_params, .. }
                | DefKind::Enum { type_params, .. }
                | DefKind::Alias { type_params, .. } => type_params,
                _ => continue,
            };
            params[index as usize].no_optional = true;
        }
    }
    let mut errors = Vec::new();
    for (def, part, ty) in aliases {
        let owner = parameters(&sigs.defs[def].kind);
        for (key, message) in application_errors(ty, owner, sigs) {
            errors.push(SigError {
                diagnostic: diag(key, Span::default(), message),
                at: SigPlace::Decl(*def, *part),
                label_at: Vec::new(),
                edit_at: Vec::new(),
            });
        }
    }
    for (&def, declaration) in &sigs.defs {
        if def.file.is_declaration() {
            continue;
        }
        let owner = parameters(&declaration.kind);
        for (part, ty) in signature(&declaration.kind) {
            if invalid_void_type(ty, part == DeclPart::Result, sigs)
                && !sigs.errors.iter().any(|error| {
                    error.diagnostic.code == crate::diag::row("void-value").0
                        && error.at == SigPlace::Decl(def, part)
                })
            {
                errors.push(SigError { diagnostic: diag("void-value",Span::default(),"`void` is allowed only as a function result or the success type of Task or Result."), at:SigPlace::Decl(def,part),label_at:Vec::new(),edit_at:Vec::new() });
            }
            for (key, message) in argument_errors(ty, owner, sigs) {
                errors.push(SigError {
                    diagnostic: diag(key, Span::default(), message),
                    at: SigPlace::Decl(def, part),
                    label_at: Vec::new(),
                    edit_at: Vec::new(),
                });
            }
        }
        let duplicate = (owner.iter().enumerate())
            .any(|(i, param)| owner[..i].iter().any(|earlier| earlier.name == param.name));
        if sigs.growing.contains(&def) && !duplicate {
            errors.push(SigError {
                diagnostic: diag(
                    "growing-type-arguments",
                    Span::default(),
                    format!(
                        "`{}` contains itself with larger type arguments each time, so the list of its types has no end. Use its type parameters as they are.",
                        declaration.name
                    ),
                ),
                at: SigPlace::Decl(def, DeclPart::Whole),
                label_at: Vec::new(),
                edit_at: Vec::new(),
            });
        }
    }
    sigs.errors.extend(errors);
}

#[cfg(test)]
mod void_tests {
    use super::*;

    #[test]
    fn void_exceptions_apply_only_to_exact_positions_and_prelude_identities() {
        let mut sigs = Signatures::default();
        let source = DefId {
            file: FileId(10),
            decl: DeclIndex(0),
        };
        let mut task_decl = DefSig {
            name: "Box".into(),
            vis: Vis::Private,
            cfg: CfgSet::default(),
            caps: Capabilities::default(),
            owner: None,
            kind: DefKind::Record {
                type_params: vec![],
                fields: vec![],
            },
        };
        task_decl.name = "Task".into();
        let task = DefId {
            file: FileId(0),
            decl: DeclIndex(1000),
        };
        let result = DefId {
            file: FileId(0),
            decl: DeclIndex(1001),
        };
        sigs.defs.insert(task, task_decl.clone());
        task_decl.name = "Result".into();
        sigs.defs.insert(result, task_decl.clone());
        sigs.prelude_result = Some(result);
        let lookalike = DefId {
            file: source.file,
            decl: DeclIndex(1002),
        };
        sigs.defs.insert(lookalike, task_decl);
        for ty in [
            Ty::Named(task, Box::from([Ty::Void])),
            Ty::Named(result, Box::from([Ty::Void, Ty::String])),
            Ty::Named(
                source,
                Box::from([Ty::Named(result, Box::from([Ty::Void, Ty::String]))]),
            ),
            Ty::Fn {
                params: Box::from([Ty::Int]),
                result: Box::new(Ty::Void),
                is_async: false,
            },
            Ty::Named(source, Box::from([Ty::Never])),
        ] {
            assert!(!invalid_void_type(&ty, false, &sigs), "{ty:?}");
        }
        for ty in [
            Ty::Void,
            Ty::Named(source, Box::from([Ty::Void])),
            Ty::Named(lookalike, Box::from([Ty::Void, Ty::String])),
            Ty::Named(result, Box::from([Ty::String, Ty::Void])),
            Ty::Named(task, Box::from([Ty::Array(Box::new(Ty::Void))])),
            Ty::Fn {
                params: Box::from([Ty::Void]),
                result: Box::new(Ty::Int),
                is_async: false,
            },
        ] {
            assert!(invalid_void_type(&ty, false, &sigs), "{ty:?}");
        }
        assert!(invalid_void_type(
            &Ty::Array(Box::new(Ty::Void)),
            true,
            &sigs
        ));
        assert!(!invalid_void_type(&Ty::Void, true, &sigs));
    }
}
