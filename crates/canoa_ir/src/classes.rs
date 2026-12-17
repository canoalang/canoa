//! Symbolic least type-class, finite-value and layout solutions for nominal applications.
use crate::record_dependencies::{Analysis, solve};
use crate::*;
use canoa_base::IdVec;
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
        out
    }
}
pub(crate) fn finite_layouts(ir: &FileIr) -> bool {
    solve(ir, Analysis::Layout).into_iter().all(|v| v != 0)
}
