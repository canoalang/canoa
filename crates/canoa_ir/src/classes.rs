//! VAL3: the least type-class solution, including recursive payload enums.
use crate::*;
use canoa_base::IdVec;

impl FileIr {
    /// Call after declaration/type edges are complete and valid.
    pub fn type_classes(&self) -> IdVec<TypeId, TypeClass> {
        let mut classes = IdVec::new();
        let mut parents = vec![Vec::new(); self.types.len()];
        let mut pending = Vec::new();
        for (ty, kind) in self.types.iter() {
            let (class, parts) = match kind {
                Type::String => (TypeClass::SharedHeap, Vec::new()),
                Type::Optional(inner) => (TypeClass::Plain, vec![*inner]),
                Type::Tuple(parts) => (TypeClass::Plain, parts.clone()),
                Type::Named { decl, .. } => match &self.decls[*decl].kind {
                    DeclKind::Enum { variants, .. } => {
                        let fields: Vec<_> = variants
                            .iter()
                            .flat_map(|variant| &variant.fields)
                            .collect();
                        let class = if fields.iter().any(|field| field.indirect) {
                            TypeClass::SharedHeap
                        } else {
                            TypeClass::Plain
                        };
                        (class, fields.iter().map(|field| field.ty).collect())
                    }
                    DeclKind::Record { .. } => (TypeClass::Owned, Vec::new()),
                },
                Type::Array(_) | Type::Shape { .. } => (TypeClass::Owned, Vec::new()),
                _ => (TypeClass::Plain, Vec::new()),
            };
            classes.push(class);
            if class != TypeClass::Plain {
                pending.push(ty);
            }
            for part in parts {
                parents[part.0 as usize].push(ty);
            }
        }
        while let Some(ty) = pending.pop() {
            for parent in &parents[ty.0 as usize] {
                if classes[*parent] < classes[ty] {
                    classes[*parent] = classes[ty];
                    pending.push(*parent);
                }
            }
        }
        classes
    }
}

/// Arrays/strings and explicitly indirect fields break native size cycles.
pub(crate) fn finite_layouts(ir: &FileIr) -> bool {
    fn visit(ir: &FileIr, ty: TypeId, state: &mut [u8]) -> bool {
        match state[ty.0 as usize] {
            1 => return false,
            2 => return true,
            _ => {}
        }
        state[ty.0 as usize] = 1;
        let finite = match &ir.types[ty] {
            Type::Optional(inner) => visit(ir, *inner, state),
            Type::Tuple(parts) | Type::Shape { args: parts, .. } => {
                parts.iter().all(|part| visit(ir, *part, state))
            }
            Type::Named { decl, .. } => ir.decls[*decl]
                .kind
                .fields()
                .filter(|field| !field.indirect)
                .all(|field| visit(ir, field.ty, state)),
            _ => true,
        };
        state[ty.0 as usize] = 2;
        finite
    }
    let mut state = vec![0; ir.types.len()];
    ir.types.iter().all(|(ty, _)| visit(ir, ty, &mut state))
}
