//! Steps 1 to 4 of TOOL2 (architecture, sections 7 to 10): the HIR and the summary of one file, the
//! signatures of the build unit, the check of one file, and the facts of the build unit. The crate also
//! holds the ten declaration files of the prelude and `std`.

mod adapters;
mod build;
mod check;
mod diag;
mod facts;
mod few;
mod from_variants;
mod hir;
mod local_facts;
mod prelude;
mod resolve;
mod summary;
mod syntax;
mod ts_rows;
mod warnings;

use canoa_base::{FileId, ids};

pub use check::*;
pub use diag::copy_in_loop;
pub use facts::*;
pub use from_variants::name_distance;
pub use hir::*;
pub use local_facts::*;
pub use prelude::declaration_files;
pub use resolve::configurations::{conditional_names, used_choices};
pub use resolve::*;
pub use summary::*;
pub use ts_rows::refine_ts_rows;

ids!(
    ItemId, BodyId, ExprId, StmtId, PatId, LocalId, TypeExprId, DeclIndex, TypeId, BlockId, GateId
);

/// A declaration of the build unit: its file and its index in the summary of that file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct DefId {
    pub file: FileId,
    pub decl: DeclIndex,
}
