//! Symbolic least type-class, finite-value and layout solutions for nominal applications.
use crate::record_dependencies::{Analysis, solve};
use crate::*;
use canoa_base::{FxHashSet, IdVec};
impl FileIr {
    pub fn finite_values(&self) -> Vec<bool> {
        solve(self, Analysis::Values)
            .into_iter()
            .map(|v| v != 0)
            .collect()
    }
    pub fn type_classes(&self) -> IdVec<TypeId, TypeClass> {
        let mut out = IdVec::new();
        for value in solve(self, Analysis::Class) {
            out.push(match value {
                0 => TypeClass::Plain,
                1 => TypeClass::Handle,
                2 => TypeClass::SharedHeap,
                _ => TypeClass::Owned,
            });
        }
        for ((ty, _), class) in self.types.iter().zip(out.iter_mut()) {
            if self.among(&self.unchanged, ty).is_some() {
                *class = TypeClass::SharedHeap;
            }
        }
        out
    }

    /// The declaration of the type, or of the type inside the optional, when `decls` has it.
    pub fn among(&self, decls: &FxHashSet<DeclId>, ty: TypeId) -> Option<DeclId> {
        match self.types[ty] {
            Type::Named { decl, .. } => decls.contains(&decl).then_some(decl),
            Type::Optional(inner) => self.among(decls, inner),
            _ => None,
        }
    }
}
pub(crate) fn finite_layouts(ir: &FileIr) -> bool {
    solve(ir, Analysis::Layout).into_iter().all(|v| v != 0)
}
