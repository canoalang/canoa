//! The structural Equatable rule for the currently implemented data types (TYP7).
use super::*;

// An arena keeps diagnostic paths without recursive walks or recursive drops.
enum Part {
    Field(Box<str>),
    Element(usize),
    Array,
}
impl BodyCheck<'_, '_> {
    pub(super) fn equality_problem(&mut self, ty: TypeId) -> Option<String> {
        self.capability_problem(ty, false)
    }
    pub(super) fn ordering_problem(&mut self, ty: TypeId) -> Option<String> {
        self.capability_problem(ty, true)
    }
    fn fields_of(&mut self, ty: TypeId) -> Vec<(TypeId, Option<Part>)> {
        self.record_fields(ty)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, ty, _)| (ty, Some(Part::Field(name))))
            .collect()
    }
    fn capability_problem(&mut self, ty: TypeId, ordered: bool) -> Option<String> {
        let capability = if ordered { "Comparable" } else { "Equatable" };
        let operation = if ordered { "order" } else { "equality" };
        let mut seen = canoa_base::FxHashSet::default();
        let mut paths: Vec<(Option<usize>, Part)> = Vec::new();
        let mut work = vec![(ty, None)];
        while let Some((ty, mut path)) = work.pop() {
            // Recursive data has a capability under the coinductive assumption
            // that the same type has it (TYP7's greatest solution).
            if !seen.insert(ty) {
                continue;
            }
            if self.is_core_error(ty) {
                if ordered {
                    return Some("Error is not Comparable".into());
                }
                continue;
            }
            if ordered
                && let TypeData::Named(def, _) = self.table.values[ty]
                && self.sigs.is_headers(def)
            {
                return Some("Headers is not Comparable".into());
            }
            if let TypeData::Named(def, _) = self.table.values[ty]
                && self.sigs.growing.contains(&def)
            {
                return Some("a recursive generic record is not supported in this version".into());
            }
            let children: Vec<(TypeId, Option<Part>)> = match self.table.values[ty].clone() {
                TypeData::Error
                | TypeData::Never
                | TypeData::Bool
                | TypeData::Int
                | TypeData::Float
                | TypeData::String
                | TypeData::Char
                | TypeData::Fixed(_) => continue,
                TypeData::Bytes if !ordered => continue,
                TypeData::Param(index)
                    if self.parameter_bound(index, if ordered { 2 } else { 0 }) =>
                {
                    continue;
                }
                TypeData::Optional(inner) if !ordered => vec![(inner, None)],
                TypeData::Array(inner) => vec![(inner, Some(Part::Array))],
                TypeData::Map(_, value) if !ordered => vec![(value, None)],
                TypeData::Set(_) if !ordered => continue,
                TypeData::Tuple(parts) => parts
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| (*ty, Some(Part::Element(index))))
                    .collect(),
                TypeData::Named(def, arguments)
                    if matches!(self.sigs.defs[&def].kind, DefKind::Enum { .. }) =>
                {
                    let DefKind::Enum { variants, .. } = self.sigs.defs[&def].kind.clone() else {
                        unreachable!()
                    };
                    let unit_success = self.sigs.prelude_result == Some(def)
                        && arguments
                            .first()
                            .is_some_and(|ty| matches!(self.table.values[*ty], TypeData::Void));
                    variants
                        .into_iter()
                        .enumerate()
                        .filter(|(index, _)| !unit_success || *index != 0)
                        .flat_map(|(_, variant)| {
                            variant
                                .fields
                                .into_iter()
                                .map(move |field| (variant.name.clone(), field))
                        })
                        .map(|(variant, field)| {
                            let template = self.table.ty(&field.ty);
                            let ty = self.substitute_type(template, &arguments);
                            (
                                ty,
                                Some(Part::Field(format!("{variant}.{}", field.name).into())),
                            )
                        })
                        .collect()
                }
                TypeData::Named(def, _)
                    if !matches!(self.sigs.defs[&def].kind, DefKind::ExternType { .. })
                        && self.sigs.prelude_task != Some(def) =>
                {
                    self.fields_of(ty)
                }
                TypeData::Shape(_) => self.fields_of(ty),
                kind => {
                    let mut reason = match kind {
                        TypeData::Fn { .. } => "it is a function".to_string(),
                        TypeData::Foreign => "it is a foreign value".to_string(),
                        TypeData::Range => "it is a `Range`".to_string(),
                        TypeData::Named(def, _) if self.sigs.prelude_task == Some(def) => {
                            "it is a `Task`".to_string()
                        }
                        TypeData::Named(..) => "it is an `extern type`".to_string(),
                        TypeData::Param(_) => {
                            format!("it is a type parameter without `{capability}`")
                        }
                        TypeData::Optional(_) => "it can be null".to_string(),
                        _ => format!("this type has no {operation}"),
                    };
                    while let Some(index) = path {
                        let (parent, part) = &paths[index];
                        reason = match part {
                            Part::Field(name) => {
                                if let Some(what) = reason.strip_prefix("it is ") {
                                    format!("its field `{name}` is {what}")
                                } else {
                                    format!("its field `{name}` has no {operation}: {reason}")
                                }
                            }
                            Part::Element(index) => {
                                format!("its element {index} has no {operation}: {reason}")
                            }
                            Part::Array => format!("its element has no {operation}: {reason}"),
                        };
                        path = *parent;
                    }
                    return Some(reason);
                }
            };
            // Stack order preserves the first failing field/element in source order.
            for (child, part) in children.into_iter().rev() {
                let child_path = part.map_or(path, |part| {
                    let index = paths.len();
                    paths.push((path, part));
                    Some(index)
                });
                work.push((child, child_path));
            }
        }
        None
    }
}
