//! Structural Display uses declaration templates and boolean parameter states.
use super::*;
use canoa_base::FxHashSet;
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Slot {
    display: bool,
    void: bool,
}
type Key = (DefId, Vec<Slot>);
#[derive(Default)]
struct Solver {
    values: FxHashMap<Key, bool>,
    visiting: FxHashSet<Key>,
    evaluated: FxHashSet<Key>,
    changed: bool,
}
impl Solver {
    fn ty(&mut self, ty: &Ty, arguments: &[Slot], sigs: &Signatures) -> Slot {
        if let Ty::Param(index) = ty {
            return arguments.get(*index as usize).copied().unwrap_or(Slot {
                display: false,
                void: false,
            });
        }
        let display = match ty {
            Ty::Error
            | Ty::Never
            | Ty::Bool
            | Ty::Int
            | Ty::Float
            | Ty::Fixed(_)
            | Ty::Char
            | Ty::String => true,
            Ty::Optional(inner) | Ty::Array(inner) | Ty::Set(inner) => {
                self.ty(inner, arguments, sigs).display
            }
            Ty::Map(key, value) => {
                self.ty(key, arguments, sigs).display && self.ty(value, arguments, sigs).display
            }
            Ty::Tuple(parts) => parts.iter().all(|ty| self.ty(ty, arguments, sigs).display),
            Ty::Shape(fields) => fields
                .iter()
                .all(|(_, ty)| self.ty(ty, arguments, sigs).display),
            Ty::Named(def, args) => {
                let args = args.iter().map(|ty| self.ty(ty, arguments, sigs)).collect();
                self.named((*def, args), sigs)
            }
            _ => false,
        };
        Slot {
            display,
            void: matches!(ty, Ty::Void),
        }
    }
    fn named(&mut self, key: Key, sigs: &Signatures) -> bool {
        let known = self.values.get(&key).copied().unwrap_or(true);
        if !known || self.evaluated.contains(&key) || !self.visiting.insert(key.clone()) {
            return known;
        }
        let display = if sigs.prelude_error == Some(key.0) {
            true
        } else {
            match sigs.defs.get(&key.0).map(|def| &def.kind) {
                Some(DefKind::Record { fields, .. }) => fields
                    .iter()
                    .all(|field| self.ty(&field.ty, &key.1, sigs).display),
                Some(DefKind::Enum { variants, .. }) => variants
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| {
                        sigs.prelude_result != Some(key.0)
                            || *index != 0
                            || !key.1.first().is_some_and(|slot| slot.void)
                    })
                    .all(|(_, variant)| {
                        variant
                            .fields
                            .iter()
                            .all(|field| self.ty(&field.ty, &key.1, sigs).display)
                    }),
                _ => false,
            }
        };
        self.visiting.remove(&key);
        self.evaluated.insert(key.clone());
        self.values.insert(key, display);
        self.changed |= known && !display;
        display
    }
}
pub(crate) fn displayable(ty: &Ty, owner: &[TypeParamTy], sigs: &Signatures) -> bool {
    let arguments: Vec<_> = owner
        .iter()
        .map(|parameter| Slot {
            display: parameter.bounds.0 & (1 << 3) != 0,
            void: false,
        })
        .collect();
    let mut solver = Solver::default();
    loop {
        solver.changed = false;
        solver.evaluated.clear();
        let display = solver.ty(ty, &arguments, sigs).display;
        if !solver.changed {
            return display;
        }
    }
}

/// ERR1 name of an error type. The name of a declared type has no arguments, so it is known also when they
/// hold a type parameter; a structural name has the written forms of all nested types, which must be closed.
pub fn closed_error_type_name(ty: &Ty, sigs: &Signatures) -> Option<String> {
    fn expand(ty: &Ty, sigs: &Signatures, aliases: &mut FxHashSet<DefId>) -> Option<Ty> {
        let mut ty = ty.clone();
        while let Ty::Named(def, args) = &ty {
            let Some(DefKind::Alias { ty: target, .. }) = sigs.defs.get(def).map(|sig| &sig.kind)
            else {
                break;
            };
            if !aliases.insert(*def) {
                return None;
            }
            ty = super::substitute_ty(target, args);
        }
        Some(ty)
    }
    fn written(ty: &Ty, sigs: &Signatures, aliases: &FxHashSet<DefId>) -> Option<String> {
        let mut aliases = aliases.clone();
        let ty = expand(ty, sigs, &mut aliases)?;
        let rec = |ty: &Ty| written(ty, sigs, &aliases);
        Some(match &ty {
            Ty::Never => "never".into(),
            Ty::Void => "void".into(),
            Ty::Bool => "bool".into(),
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::String => "string".into(),
            Ty::Char => "char".into(),
            Ty::Bytes => "Bytes".into(),
            Ty::TextWriter => "TextWriter".into(),
            Ty::Range => "Range".into(),
            Ty::Fixed(fixed) => format!("{fixed:?}").to_lowercase(),
            Ty::Optional(inner) => format!("{}?", rec(inner)?),
            Ty::Array(inner) => format!("{}[]", rec(inner)?),
            Ty::Set(inner) => format!("Set<{}>", rec(inner)?),
            Ty::Map(key, value) => format!("Map<{}, {}>", rec(key)?, rec(value)?),
            Ty::Tuple(parts) => format!(
                "[{}]",
                parts
                    .iter()
                    .map(rec)
                    .collect::<Option<Vec<_>>>()?
                    .join(", ")
            ),
            Ty::Shape(fields) => {
                if fields.is_empty() {
                    "{}".into()
                } else {
                    format!(
                        "{{ {} }}",
                        fields
                            .iter()
                            .map(|(name, ty)| Some(format!("{name}: {}", rec(ty)?)))
                            .collect::<Option<Vec<_>>>()?
                            .join(", ")
                    )
                }
            }
            Ty::Named(def, args) => {
                let sig = sigs.defs.get(def)?;
                if !matches!(
                    sig.kind,
                    DefKind::Record { .. } | DefKind::Enum { .. } | DefKind::ExternType { .. }
                ) && sigs.prelude_error != Some(*def)
                {
                    return None;
                }
                let args = args.iter().map(rec).collect::<Option<Vec<_>>>()?;
                format!(
                    "{}{}",
                    sig.name,
                    if args.is_empty() {
                        String::new()
                    } else {
                        format!("<{}>", args.join(", "))
                    }
                )
            }
            Ty::Error | Ty::Param(_) | Ty::Fn { .. } | Ty::Foreign => return None,
        })
    }
    let mut aliases = FxHashSet::default();
    let root = expand(ty, sigs, &mut aliases)?;
    if let Ty::Named(def, _) = root {
        return Some(sigs.defs.get(&def)?.name.to_string());
    }
    written(&root, sigs, &aliases)
}
