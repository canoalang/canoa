//! The IR (`toolchain/ir.md`): the nodes of one module after step 5, the intrinsics, the code writer
//! with its span maps, and what a printer gives back.

mod classes;
mod copies;
mod counted;
mod dump;
mod float_text;
mod intrinsic;
mod literal;
mod map_update;
mod nodes;
mod output;
mod record_dependencies;
mod split_range;
mod split_view;
mod substitution;
mod validate;
pub mod walk;
mod writer;

use canoa_base::ids;
pub use dump::dump;
pub use validate::{validate, validate_pattern};

pub use counted::*;
pub use float_text::{float_literal, float_text};
pub use intrinsic::*;
pub use literal::{fold_data, is_data};
pub use map_update::*;
pub use nodes::*;
pub use output::*;
pub use split_range::*;
pub use split_view::*;
pub use writer::*;

// ItemId, TypeId, OtherId: indexes into tables of the file.
// LocalId, LabelId: indexes into tables of one item.
ids!(ItemId, DeclId, ShapeId, TypeId, OtherId, LocalId, LabelId);

#[cfg(test)]
mod tests;

pub use substitution::substitute_type;
