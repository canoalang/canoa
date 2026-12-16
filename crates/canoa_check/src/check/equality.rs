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
        let mut seen = canoa_base::FxHashSet::default();
        let mut paths: Vec<(Option<usize>, Part)> = Vec::new();
        let mut work = vec![(ty, None)];
        while let Some((ty, mut path)) = work.pop() {
            // Recursive data has a capability under the coinductive assumption
            // that the same type has it (TYP7's greatest solution).
            if !seen.insert(ty) {
                continue;
            }
            let children: Vec<(TypeId, Option<Part>)> = match self.table.values[ty].clone() {
                TypeData::Error
                | TypeData::Never
                | TypeData::Void
                | TypeData::Bool
                | TypeData::Int
                | TypeData::Float
                | TypeData::String
                | TypeData::Char
                | TypeData::Fixed(_) => continue,
                TypeData::Optional(inner) => vec![(inner, None)],
                TypeData::Array(inner) => vec![(inner, Some(Part::Array))],
                TypeData::Tuple(parts) => parts
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| (*ty, Some(Part::Element(index))))
                    .collect(),
                TypeData::Named(..) | TypeData::Shape(_) => self
                    .record_fields(ty)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(name, ty, _)| (ty, Some(Part::Field(name))))
                    .collect(),
                kind => {
                    let mut reason = match kind {
                        TypeData::Fn { .. } => "it is a function",
                        TypeData::Foreign => "it is a foreign value",
                        TypeData::Param(_) => "it is a type parameter without `Equatable`",
                        _ => "this type has no equality",
                    }
                    .to_string();
                    while let Some(index) = path {
                        let (parent, part) = &paths[index];
                        reason = match part {
                            Part::Field(name) => {
                                if let Some(what) = reason.strip_prefix("it is ") {
                                    format!("its field `{name}` is {what}")
                                } else {
                                    format!("its field `{name}` has no equality: {reason}")
                                }
                            }
                            Part::Element(index) => {
                                format!("its element {index} has no equality: {reason}")
                            }
                            Part::Array => format!("its element has no equality: {reason}"),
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
