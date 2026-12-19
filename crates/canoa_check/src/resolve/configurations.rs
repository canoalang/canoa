//! Declarations in `#if` branches: one name in disjoint branches, and where a name is missing
//! (`language/interop.md`, section 7.3).
use super::*;
use crate::{FileHir, FileTypes, Res, TypeData};
use canoa_base::{CfgName, Configuration, Platform};

impl Signatures {
    /// The configurations where a use of `def` is legal.
    pub(crate) fn available(&self, configs: &Configs, def: DefId) -> CfgSet {
        self.conditions
            .get(&def)
            .map_or(configs.all(), |cond| configs.eval(cond))
    }

    /// Makes `def` a later declaration of the name `first` when no configuration has both.
    pub(super) fn twin(
        &mut self,
        configs: &Configs,
        first: DefId,
        def: DefId,
        decl: &DeclSig,
    ) -> bool {
        let Some(cond) = self.conditions.get(&first) else {
            return false;
        };
        // Two declarations of one branch always overlap, also where no configuration has the branch.
        if decl.cfg == CfgExpr::True
            || *cond == decl.cfg
            || configs.eval(cond).0 & configs.eval(&decl.cfg).0 != 0
        {
            return false;
        }
        let either = CfgExpr::Or(Box::new(cond.clone()), Box::new(decl.cfg.clone()));
        self.conditions.insert(first, either);
        self.twins.insert(def, first);
        true
    }

    /// The place of the first configuration that has both declarations, when one of them is under `#if`.
    pub(super) fn overlap(
        &self,
        configs: &Configs,
        first: DefId,
        cond: &CfgExpr,
    ) -> Option<String> {
        if *cond == CfgExpr::True && !self.conditions.contains_key(&first) {
            return None;
        }
        let both = self.available(configs, first).0 & configs.eval(cond).0;
        let config = configs.list.get(both.trailing_zeros() as usize)?;
        let target = word(CfgName::Target(config.target));
        Some(match config.platform {
            Platform::OtherSystem => format!("target `{target}`"),
            platform => {
                let platform = word(CfgName::Platform(platform));
                format!("target `{target}` with platform `{platform}`")
            }
        })
    }
}

fn word(name: CfgName) -> &'static str {
    CfgName::WORDS
        .iter()
        .find(|(_, other)| *other == name)
        .map_or("other", |(word, _)| word)
}

/// The top-level twins whose signature is not the one of the first declaration.
pub(super) fn signatures(files: &[ResolveInput<'_>], sigs: &mut Signatures) {
    let mut errors = Vec::new();
    for input in files {
        for index in 0..input.summary.decls.len() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            if let Some(&first) = sigs.twins.get(&def) {
                errors.extend(mismatch(sigs, first, def));
            }
        }
    }
    sigs.errors.extend(errors);
}

/// The error of two declarations of one name with different signatures, in the order of CD-types-3.
pub(super) fn mismatch(sigs: &Signatures, first: DefId, def: DefId) -> Option<SigError> {
    let (a, b) = (&sigs.defs[&first], &sigs.defs[&def]);
    let part = if std::mem::discriminant(&a.kind) != std::mem::discriminant(&b.kind) {
        "the kind"
    } else if a.vis != b.vis {
        "the visibility"
    } else {
        different_part(&a.kind, &b.kind)?
    };
    Some(SigError {
        diagnostic: branch_mismatch(&b.name, part, first.file, Span::default(), Span::default()),
        at: SigPlace::Decl(def, DeclPart::Name),
        label_at: vec![SigPlace::Decl(first, DeclPart::Name)],
        edit_at: Vec::new(),
    })
}

pub(crate) fn branch_mismatch(
    name: &str,
    part: &str,
    file: FileId,
    at: Span,
    first: Span,
) -> Diagnostic {
    let mut diagnostic = diag(
        "branch-signature-mismatch",
        at,
        format!("The two declarations of `{name}` in `#if` branches have different signatures."),
    );
    diagnostic
        .notes
        .push(format!("They differ first in {part}."));
    diagnostic
        .labels
        .push(crate::diag::label(file, first, "First declaration."));
    diagnostic
}

fn different_part(a: &DefKind, b: &DefKind) -> Option<&'static str> {
    use DefKind::{Alias, Const, Enum, Fn, Let, Record};
    let params = |list: &[ParamTy]| -> Vec<_> {
        list.iter()
            .map(|p| (p.ty.clone(), p.written, p.optional, p.has_default, p.rest))
            .collect()
    };
    let generic = |kind: &DefKind| match kind {
        Fn { type_params, .. }
        | Record { type_params, .. }
        | Enum { type_params, .. }
        | Alias { type_params, .. } => type_params.clone(),
        _ => Vec::new(),
    };
    if generic(a) != generic(b) {
        return Some("the type parameters");
    }
    match (a, b) {
        (
            Fn {
                receiver,
                params: list,
                result,
                is_async,
                ..
            },
            Fn {
                receiver: other_receiver,
                params: other_list,
                result: other_result,
                is_async: other_async,
                ..
            },
        ) => {
            if receiver != other_receiver || params(list) != params(other_list) {
                Some("the parameters")
            } else {
                (result != other_result || is_async != other_async).then_some("the result type")
            }
        }
        (Record { fields, .. }, Record { fields: other, .. }) => {
            (fields != other).then_some("the fields")
        }
        (
            Enum { raw, variants, .. },
            Enum {
                raw: other_raw,
                variants: other,
                ..
            },
        ) => (raw != other_raw || variants != other).then_some("the variants"),
        (Alias { ty, .. }, Alias { ty: other, .. }) => (ty != other).then_some("the result type"),
        (Const(Some(ty)), Const(Some(other))) | (Let(Some(ty)), Let(Some(other))) => {
            (ty != other).then_some("the result type")
        }
        _ => None,
    }
}

/// Where a name with the set `has` is missing for a use with the set `needs`, by target.
pub(crate) fn missing(configs: &Configs, needs: CfgSet, has: CfgSet) -> String {
    let parts: Vec<_> = Target::ALL
        .into_iter()
        .filter_map(|target| {
            let list: Vec<_> = configs
                .list
                .iter()
                .enumerate()
                .filter(|(_, config)| config.target == target)
                .map(|(at, config)| (*config, has.0 & 1 << at != 0))
                .collect();
            let absent = needs.0 & !has.0;
            configs
                .list
                .iter()
                .enumerate()
                .any(|(at, config)| config.target == target && absent & 1 << at != 0)
                .then(|| {
                    format!(
                        "on target `{}`{}",
                        word(CfgName::Target(target)),
                        when(target, &list)
                    )
                })
        })
        .collect();
    match parts.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [head @ .., last] => format!("{}, and {last}", head.join(", ")),
    }
}

/// The condition on which a target with both kinds of configuration has no declaration.
fn when(target: Target, list: &[(Configuration, bool)]) -> String {
    if !list.iter().any(|(_, has)| *has) {
        return String::new();
    }
    let kind = match target {
        Target::Swift | Target::Rust => "system",
        _ => "platform",
    };
    let same = |debug: Option<bool>| {
        let mut has: Vec<&str> = Vec::new();
        let mut not: Vec<&str> = Vec::new();
        for (config, there) in list {
            if debug.is_some_and(|debug| config.debug != debug) {
                continue;
            }
            let side = if *there { &mut has } else { &mut not };
            let name = word(CfgName::Platform(config.platform));
            if !side.contains(&name) {
                side.push(name);
            }
        }
        (has, not)
    };
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(" or ")
    };
    let by_debug = |debug: bool| {
        list.iter()
            .all(|(config, has)| (config.debug == debug) == *has)
    };
    if by_debug(true) {
        return " in a release build".into();
    }
    if by_debug(false) {
        return " in a debug build".into();
    }
    let (has, not) = same(None);
    if has.iter().any(|name| not.contains(name)) {
        return " in some configurations".into();
    }
    if not.contains(&"other") || has.len() <= not.len() {
        format!(" when the {kind} is not {}", names(&has))
    } else {
        format!(" when the {kind} is {}", names(&not))
    }
}

/// The declarations under `#if` that the types and the names of a file reach, in order.
pub fn conditional_names(hir: &FileHir, types: &FileTypes, sigs: &Signatures) -> Vec<DefId> {
    if sigs.conditions.is_empty() {
        return Vec::new();
    }
    let own = hir
        .summary
        .decls
        .iter()
        .enumerate()
        .map(|(index, _)| DefId {
            file: hir.file,
            decl: DeclIndex(index as u32),
        });
    let typed = types.types.iter().filter_map(|(_, ty)| match ty {
        TypeData::Named(def, _) => Some(*def),
        _ => None,
    });
    let used = types.bodies.iter().flat_map(|(_, body)| {
        body.res.iter().filter_map(|(_, res)| match res {
            Some(Res::Def(def) | Res::Variant(def, _)) => Some(*def),
            _ => None,
        })
    });
    let exported = sigs
        .reexports
        .get(&hir.file)
        .into_iter()
        .flatten()
        .map(|(def, _)| *def);
    let mut pending: Vec<_> = own.chain(typed).chain(used).chain(exported).collect();
    let mut seen = canoa_base::FxHashSet::default();
    while let Some(def) = pending.pop() {
        if !seen.insert(def) {
            continue;
        }
        let Some(sig) = sigs.defs.get(&def) else {
            continue;
        };
        let mut parts: Vec<_> = generic_records::signature(&sig.kind)
            .into_iter()
            .map(|(_, ty)| ty)
            .collect();
        while let Some(ty) = parts.pop() {
            if let Ty::Named(def, _) = ty {
                pending.push(*def);
            }
            parts.extend(generic_records::parts(ty));
        }
    }
    let mut found: Vec<_> = seen
        .into_iter()
        .filter(|def| sigs.conditions.contains_key(def) && !sigs.twins.contains_key(def))
        .collect();
    found.sort_unstable();
    found
}
