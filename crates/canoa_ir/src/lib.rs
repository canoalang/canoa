//! The IR (`toolchain/ir.md`): the nodes of one module after step 5, the intrinsics, the code writer
//! with its span maps, and what a printer gives back.

// M1: `todo!` marks a body that the work on the IR fills. Remove this line with the last one.
#![allow(clippy::todo)]

mod intrinsic;
mod nodes;
mod output;
mod writer;

use canoa_base::ids;

pub use intrinsic::*;
pub use nodes::*;
pub use output::*;
pub use writer::*;

// ItemId, TypeId, OtherId: indexes into tables of the file.
// LocalId, LabelId: indexes into tables of one item.
ids!(ItemId, TypeId, OtherId, LocalId, LabelId);

/// The text form of an IR (`toolchain/ir.md`, section 5): the snapshots of the tests of `canoa_lower`.
pub fn dump(ir: &FileIr) -> String {
    let _ = ir;
    todo!("M1 canoa_ir: the text form")
}

/// The invariants of the IR (`toolchain/ir.md`, section 13). A failed check is a panic with the number
/// of the check and the origin of the node.
pub fn validate(ir: &FileIr) {
    let _ = ir;
    todo!("M1 canoa_ir: the validator")
}
