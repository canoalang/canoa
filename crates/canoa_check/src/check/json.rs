//! The `Json` capability (TYP7; prelude 17.2).
use super::*;

impl BodyCheck<'_, '_> {
    /// The types that the codec of a type reads or writes; or the message for a type without a codec, which names
    /// the first part without one.
    pub(super) fn json_types(
        &mut self,
        ty: TypeId,
    ) -> Result<canoa_base::FxHashSet<TypeId>, String> {
        let mut seen = canoa_base::FxHashSet::default();
        match self.json_part(ty, &mut seen) {
            None => Ok(seen),
            Some(Problem::Whole(text)) => Err(text),
            Some(Problem::Part(what)) => Err(format!(
                "`{}` is not `Json`: it is {what}.",
                self.table.text(ty, self.sigs)
            )),
        }
    }

    /// A decoded record evaluates the default of a field that the text leaves out.
    pub(super) fn json_defaults(
        &mut self,
        types: impl IntoIterator<Item = TypeId>,
        span: canoa_base::Span,
    ) {
        let mut defaults: Vec<_> = types
            .into_iter()
            .filter_map(|ty| match self.table.values[ty] {
                TypeData::Named(def, _) => Some(def),
                _ => None,
            })
            .flat_map(|def| {
                let DefKind::Record { fields, .. } = &self.sigs.defs[&def].kind else {
                    return Vec::new();
                };
                (0..fields.len())
                    .filter(|&index| fields[index].has_default)
                    .map(|index| (def, index as u32))
                    .collect()
            })
            .collect();
        defaults.sort_unstable();
        defaults.dedup();
        for (def, index) in defaults {
            self.call_fact((FnKey::Default(def, index), span));
        }
    }

    fn json_part(
        &mut self,
        ty: TypeId,
        seen: &mut canoa_base::FxHashSet<TypeId>,
    ) -> Option<Problem> {
        // A type that holds itself has the capability under the assumption that it has it.
        if !seen.insert(ty) {
            return None;
        }
        let parts: Vec<(String, TypeId)> = match self.table.values[ty].clone() {
            TypeData::Error
            | TypeData::Bool
            | TypeData::Int
            | TypeData::Float
            | TypeData::String
            | TypeData::Char
            | TypeData::Bytes
            | TypeData::Fixed(_) => return None,
            TypeData::Param(index) if self.parameter_bound(index, 4) => return None,
            TypeData::Param(_) => {
                return Some(Problem::Part("a type parameter without `Json`".into()));
            }
            TypeData::Void => return Some(Problem::Part("`void`".into())),
            TypeData::Never => return Some(Problem::Part("`never`".into())),
            TypeData::Fn { .. } => return Some(Problem::Part("a function".into())),
            TypeData::Foreign => return Some(Problem::Part("a foreign value".into())),
            TypeData::TextWriter => return Some(Problem::Part("a `TextWriter`".into())),
            TypeData::Range => return Some(Problem::Part("a `Range`".into())),
            TypeData::Optional(inner) => vec![("its value".into(), inner)],
            TypeData::Array(inner) | TypeData::Set(inner) => vec![("its element".into(), inner)],
            TypeData::Map(key, value) => {
                vec![("its key".into(), key), ("its value".into(), value)]
            }
            TypeData::Tuple(parts) => parts
                .iter()
                .enumerate()
                .map(|(index, ty)| (format!("its element {index}"), *ty))
                .collect(),
            TypeData::Shape(_) => self.json_fields(ty),
            TypeData::Named(..) if self.is_core_error(ty) => return None,
            TypeData::Named(def, arguments) => {
                if self.sigs.growing.contains(&def) {
                    return Some(Problem::Part("a recursive generic type that grows".into()));
                }
                match self.sigs.defs[&def].kind.clone() {
                    DefKind::Record { .. } => self.json_fields(ty),
                    DefKind::Enum { variants, .. } => variants
                        .iter()
                        .flat_map(|variant| {
                            variant.fields.iter().map(move |field| (variant, field))
                        })
                        .map(|(variant, field)| {
                            let template = self.table.ty(&field.ty);
                            (
                                format!("its field `{}.{}`", variant.name, field.name),
                                self.substitute_type(template, &arguments),
                            )
                        })
                        .collect(),
                    DefKind::ExternType { .. } => {
                        return Some(Problem::Part("an `extern type`".into()));
                    }
                    _ => {
                        let name = &self.sigs.defs[&def].name;
                        return Some(Problem::Part(format!("a `{name}`")));
                    }
                }
            }
        };
        for (place, part) in parts {
            match self.json_part(part, seen) {
                Some(Problem::Part(what)) => {
                    return Some(Problem::Whole(format!(
                        "`{}` is not `Json`: {place} is {what}.",
                        self.table.text(ty, self.sigs)
                    )));
                }
                None => {}
                whole => return whole,
            }
        }
        (!self.inhabited(ty)).then(|| {
            Problem::Whole(format!(
                "`{}` has no finite value, so it is not `Json`.",
                self.table.text(ty, self.sigs)
            ))
        })
    }

    fn json_fields(&mut self, ty: TypeId) -> Vec<(String, TypeId)> {
        self.record_fields(ty)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, ty, _)| (format!("its field `{name}`"), ty))
            .collect()
    }
}

enum Problem {
    /// The whole message.
    Whole(String),
    /// What the part is; the type that holds it gives its place.
    Part(String),
}
